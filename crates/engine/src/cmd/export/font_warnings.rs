//! Font diagnostics follow the original document's exported glyphs, before flattening.
use pagenor_compose::{Cache, ComposedStory, FrameText, PlacedGlyph, RunStyle};
use pagenor_doc::{Content, Document, Item, ItemId};
use pagenor_fonts::{FontDb, ScopedFonts};
use pagenor_geom::{Affine, Rect, kurbo::Shape as _};
use pagenor_pdf::{PdfOptions, drawn_children, item_exported, layer_exported, shown_parent_items};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub(super) fn warnings(d: &Document, cache: &Cache, opts: &PdfOptions, progress: &mut dyn FnMut() -> bool) -> pagenor_pdf::Result<Vec<String>> {
    let db = FontDb::global().scoped(d.font_scope);
    let mut scan = Scan {
        d,
        cache,
        db,
        page: None,
        area: Rect::ZERO,
        seen: HashSet::new(),
        font_status: HashMap::new(),
        substituted: BTreeSet::new(),
        missing: BTreeMap::new(),
    };
    for (si, area) in pagenor_pdf::sheet_areas(d, opts)? {
        if !progress() {
            return Err(pagenor_pdf::PdfError::Cancelled);
        }
        let Some(sp) = d.spreads.get(si) else { continue };
        scan.area = area;
        scan.seen.clear();
        scan.page = None;
        for it in sp.items.iter().filter(|it| d.layer(it.layer).is_some_and(layer_exported)) {
            scan.item(it, Affine::IDENTITY, 0);
        }
        for pi in 0..sp.pages.len() {
            scan.page = Some(d.first_page_of_spread(si) + pi);
            for (xf, it) in shown_parent_items(d, si, pi) {
                scan.item(it, xf, 0);
            }
        }
    }
    let mut out = scan
        .substituted
        .into_iter()
        .map(|(kind, family, style, actual_family, actual_style)| {
            format!(
                "{}: {} {} (using {} {})",
                if kind { "Missing font" } else { "Missing font style" },
                bounded(&family),
                bounded(&style),
                bounded(&actual_family),
                bounded(&actual_style)
            )
        })
        .collect::<Vec<_>>();
    for ((family, style), chars) in scan.missing {
        let mut labels = chars.iter().take(20).map(|c| format!("{} (U+{:04X})", c.escape_default(), *c as u32)).collect::<Vec<_>>();
        if chars.len() > 20 {
            labels.push(format!("and {} more", chars.len() - 20));
        }
        out.push(format!("Missing glyphs in {} {}: {}", bounded(&family), bounded(&style), labels.join(" ")));
    }
    if out.len() > 512 {
        out.truncate(512);
        out.push("Additional font diagnostics were omitted after 512 warnings.".into());
    }
    Ok(out)
}
fn bounded(s: &str) -> String {
    s.chars().take(160).collect()
}

struct Scan<'a> {
    d: &'a Document,
    cache: &'a Cache,
    db: ScopedFonts<'a>,
    page: Option<usize>,
    area: Rect,
    seen: HashSet<ItemId>,
    font_status: HashMap<(String, String), Option<bool>>,
    substituted: BTreeSet<(bool, String, String, String, String)>,
    missing: BTreeMap<(String, String), BTreeSet<char>>,
}
impl Scan<'_> {
    fn item(&mut self, it: &Item, parent: Affine, depth: usize) {
        if depth >= 64 || !item_exported(it) || !self.seen.insert(it.id) {
            return;
        }
        self.item_inner(it, parent, depth);
        self.seen.remove(&it.id);
    }
    fn item_inner(&mut self, it: &Item, parent: Affine, depth: usize) {
        if parent.transform_rect_bbox(it.bounds()).intersect(self.area).area() <= 0.0 {
            return;
        }
        let xf = parent * it.xf;
        let area = self.area;
        if it.has_nested_items() {
            self.area = self.area.intersect(xf.transform_rect_bbox(it.path.to_bezpath().bounding_box()));
        }
        for child in drawn_children(it) {
            self.item(child, xf, depth + 1);
        }
        self.area = area;
        if it.has_nested_items() {
            return;
        }
        if let Content::Text(tf) = &it.content {
            let cs = self.cache.get(self.d, tf.story, self.page);
            if let Some(frame) = cs.frame(it.id) {
                if let Some(pt) = &tf.options.path {
                    let path = if it.corners.is_none() { it.path.to_bezpath() } else { pagenor_geom::corners::apply(&it.path, &it.corners) };
                    pagenor_compose::visit_path_glyphs(&cs, frame, &path, pt, |g, path| {
                        if let Some(style) = cs.styles.get(g.style as usize)
                            && self.paints(&style.fill)
                        {
                            self.glyph(g, style, xf.transform_rect_bbox(path.bounding_box()));
                        }
                    });
                } else {
                    self.text(&cs, frame, xf * self.d.text_local(it), depth + 1);
                }
            }
        }
    }
    fn text(&mut self, cs: &ComposedStory, frame: &FrameText, xf: Affine, depth: usize) {
        if depth >= 64 {
            return;
        }
        for line in &frame.lines {
            for g in line.glyphs.iter().filter(|g| g.visible && g.sx > 0.0 && g.sy > 0.0) {
                let Some(style) = cs.styles.get(g.style as usize) else { continue };
                let outline = FontDb::global().outline(&g.face, g.gid);
                if outline.elements().is_empty() {
                    continue;
                }
                let skew = Affine::new([1.0, 0.0, -style.skew.to_radians().tan(), 1.0, 0.0, 0.0]);
                let turn = if frame.vertical { g.vertical_xf(line.baseline).unwrap_or(Affine::IDENTITY) } else { Affine::IDENTITY };
                let m = xf * turn * Affine::translate((g.x, line.baseline + g.y)) * skew * Affine::scale_non_uniform(g.sx, g.sy);
                self.glyph(g, style, m.transform_rect_bbox(outline.bounding_box()));
            }
        }
        for note in &frame.notes {
            if let Some(f) = note.text.frames.first() {
                self.text(&note.text, f, xf * Affine::translate(note.origin.to_vec2()), depth + 1);
            }
        }
        for cell in frame.tables.iter().flat_map(|t| &t.cells) {
            if cell.graphic.is_none()
                && let Some(f) = cell.text.frames.first()
            {
                self.text(&cell.text, f, xf * Affine::translate(cell.origin.to_vec2()), depth + 1);
            }
        }
        for object in &frame.objects {
            self.item(&object.object.item, xf * Affine::translate(object.origin.to_vec2()), depth + 1);
        }
    }
    fn paints(&self, name: &str) -> bool {
        self.d.resolve_color(name, 100.0).is_some()
    }
    fn glyph(&mut self, g: &PlacedGlyph, style: &RunStyle, bounds: Rect) {
        if !g.visible || g.sx <= 0.0 || g.sy <= 0.0 || bounds.intersect(self.area).area() <= 0.0 {
            return;
        }
        if !self.paints(&style.fill) && !(style.stroke_weight > 0.0 && self.paints(&style.stroke)) {
            return;
        }
        let key = (style.font_family.clone(), style.font_style.clone());
        let status = *self.font_status.entry(key.clone()).or_insert_with(|| {
            if !self.db.has_family(&key.0) {
                Some(true)
            } else if !self.db.has_style(&key.0, &key.1) {
                Some(false)
            } else {
                None
            }
        });
        if let Some(missing) = status {
            self.substituted.insert((missing, key.0, key.1, g.face.family.clone(), g.face.style.clone()));
        }
        let c = g.rendered_char;
        if (g.gid == 0 || g.face.is_placeholder()) && !c.is_control() && !c.is_whitespace() && !('\u{E000}'..='\u{E1FF}').contains(&c) {
            self.missing.entry((g.face.family.clone(), g.face.style.clone())).or_default().insert(c);
        }
    }
}
