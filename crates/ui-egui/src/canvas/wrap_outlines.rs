//! Text-wrap boundaries are editing aids, outside rendered or printed artwork.
use super::*;
use std::{
    collections::HashMap,
    sync::{Arc, Weak},
};
#[derive(Clone)]
struct Entry {
    owner: pagenor_doc::ItemId,
    root: pagenor_doc::ItemId,
    color: Color32,
    rings: Vec<Vec<Point>>,
}
#[derive(Clone, Default)]
struct Cached {
    doc: Weak<Document>,
    font_generation: u64,
    spreads: HashMap<SpreadRef, Arc<Vec<Entry>>>,
}
const MAX_ENTRIES: usize = 4096;
const MAX_POINTS: usize = 262144;
const MAX_SPREADS: usize = 16;
fn collect(
    doc: &Document,
    cache: &compose::Cache,
    it: &Item,
    parent: Affine,
    root: pagenor_doc::ItemId,
    shown_on: Option<usize>,
    depth: usize,
    points: &mut usize,
    visits: &mut usize,
    out: &mut Vec<Entry>,
) {
    if *visits >= 4096
        || depth > 16
        || out.len() >= MAX_ENTRIES
        || *points >= MAX_POINTS
        || it.hidden
        || doc.layer(it.layer).is_some_and(|l| !l.visible)
    {
        return;
    }
    *visits += 1;
    let mut rings = compose::wrap_outline(it, parent);
    rings.extend(compose::graphic_wrap_outline(it, parent));
    let n: usize = rings.iter().map(Vec::len).sum();
    if !rings.is_empty() && n <= MAX_POINTS.saturating_sub(*points) {
        *points += n;
        out.push(Entry { owner: it.id, root, color: layer_color(doc, it), rings });
    }
    for child in it.shown_children().take(4096usize.saturating_sub(*visits)) {
        collect(doc, cache, child, parent * it.xf, root, shown_on, depth + 1, points, visits, out);
    }
    if let Some(tf) = it.text_frame()
        && let Some(story) = doc.story(tf.story)
        && !story.objects.is_empty()
    {
        let cs = cache.get(doc, tf.story, shown_on);
        if let Some(frame) = cs.frame(it.id) {
            for object in frame.objects.iter().take(4096usize.saturating_sub(*visits)) {
                collect(
                    doc,
                    cache,
                    &object.object.item,
                    parent * doc.text_xf(it) * Affine::translate(object.origin.to_vec2()),
                    root,
                    shown_on,
                    depth + 1,
                    points,
                    visits,
                    out,
                );
            }
        }
    }
}
fn entries(app: &DesignApp, doc: &Document, spread: SpreadRef) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut points = 0;
    let mut visits = 0;
    let Some(sp) = doc.spread(spread) else { return out };
    for it in sp.items.iter().take(4096) {
        collect(doc, &app.session.cache, it, Affine::IDENTITY, it.id, None, 0, &mut points, &mut visits, &mut out);
    }
    if let SpreadRef::Doc(si) = spread {
        let first = doc.first_page_of_spread(si);
        for (pi, page) in sp.pages.iter().take(4096).enumerate() {
            if visits >= 4096 {
                break;
            }
            let Some((ppi, ppg)) = doc.parent_page_for(first + pi) else { continue };
            let Some(parent) = doc.parents.get(ppi) else { continue };
            let Some(pp) = parent.pages.get(ppg) else { continue };
            for it in parent.items.iter().take(4096usize.saturating_sub(visits)) {
                if (parent.pages.len() > 1 && parent.page_at_x(it.bounds().center().x) != Some(ppg)) || page.overridden.contains(&it.id) {
                    continue;
                }
                collect(
                    doc,
                    &app.session.cache,
                    it,
                    Affine::translate((page.x - pp.x, 0.)),
                    it.id,
                    Some(first + pi),
                    0,
                    &mut points,
                    &mut visits,
                    &mut out,
                );
            }
        }
    }
    out
}
pub(super) fn paint(app: &DesignApp, painter: &egui::Painter, xf: &Xf, doc: &Arc<Document>, layout: &CanvasLayout) {
    let Some(st) = app.session.active() else { return };
    if app.ui.screen_mode != ScreenMode::Normal || (!app.ui.frame_edges && st.selection.items.is_empty()) {
        return;
    }
    let generation = pagenor_fonts::FontDb::global().scan_generation();
    // One bounded cache per pane; weak document identity does not retain closed documents.
    let key = egui::Id::new(("wrap-outlines", app.pane));
    let mut saved = painter.ctx().data(|d| d.get_temp::<Cached>(key)).unwrap_or_default();
    if saved.font_generation != generation || !saved.doc.upgrade().is_some_and(|d| Arc::ptr_eq(&d, doc)) {
        saved = Cached { doc: Arc::downgrade(doc), font_generation: generation, spreads: HashMap::new() };
    }
    for slot in &layout.slots {
        if !xf.rect(slot.bounds).expand(256.).intersects(painter.clip_rect()) {
            continue;
        }
        if !saved.spreads.contains_key(&slot.spread) {
            if saved.spreads.len() >= MAX_SPREADS {
                saved.spreads.clear();
            }
            saved.spreads.insert(slot.spread, Arc::new(entries(app, doc, slot.spread)));
        }
        let Some(entries) = saved.spreads.get(&slot.spread) else { continue };
        for entry in entries.iter() {
            if !app.ui.frame_edges && !st.selection.items.contains(&entry.owner) && !st.selection.items.contains(&entry.root) {
                continue;
            }
            for ring in &entry.rings {
                let line: Vec<_> = ring.iter().map(|p| xf.to_screen(slot.xf * *p)).collect();
                if line.iter().all(|p| p.x.is_finite() && p.y.is_finite()) {
                    painter.add(egui::Shape::line(line, Stroke::new(hair(painter), entry.color.gamma_multiply(0.65))));
                }
            }
        }
    }
    painter.ctx().data_mut(|d| d.insert_temp(key, saved));
}

#[cfg(test)]
mod tests {
    use super::*;
    use pagenor_doc::{ItemId, LayerId, WrapMode};
    fn fixture() -> DesignApp {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"facingPages":false})).unwrap();
        let f = app.run("frame.create", json!({"rect":[100,100,200,200]})).unwrap();
        app.run("object.textWrap", json!({"ids":[f["id"]],"mode":"contour","offset":12})).unwrap();
        app
    }
    fn paths(app: &DesignApp, ctx: &egui::Context) -> usize {
        let doc = &app.session.active().unwrap().doc;
        let layout = CanvasLayout::new(doc, false);
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(1000., 800.));
        let slot = &layout.slots[0];
        let xf = Xf { min: Pos2::ZERO, origin: Point::new(slot.bounds.x0 - 20., slot.bounds.y0 - 20.), zoom: 1., rot: 0, pivot: rect.center() };
        let mut output =
            ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| paint(app, &ui.painter_at(rect), &xf, doc, &layout));
        output.textures_delta.clear();
        output.shapes.into_iter().filter(|s| matches!(s.shape, egui::Shape::Path(_))).count()
    }
    #[test]
    fn outlines_follow_visibility_selection_and_document_identity_without_editing() {
        let mut app = fixture();
        let ctx = egui::Context::default();
        let before = app.session.active().unwrap().doc.clone();
        let history = app.session.active().unwrap().history.undo.len();
        assert!(paths(&app, &ctx) > 0);
        app.ui.frame_edges = false;
        app.run("edit.deselectAll", json!({})).unwrap();
        assert_eq!(paths(&app, &ctx), 0);
        let id = before.spreads[0].items[0].id;
        app.run("selection.set", json!({"ids":[id.0]})).unwrap();
        assert!(paths(&app, &ctx) > 0);
        for mode in [ScreenMode::Preview, ScreenMode::Bleed, ScreenMode::Slug, ScreenMode::Presentation] {
            app.ui.screen_mode = mode;
            assert_eq!(paths(&app, &ctx), 0);
        }
        app.ui.screen_mode = ScreenMode::Normal;
        assert_eq!(app.session.active().unwrap().doc, before);
        assert_eq!(app.session.active().unwrap().history.undo.len(), history);
        app.run("object.hide", json!({"ids":[id.0]})).unwrap();
        assert_eq!(paths(&app, &ctx), 0);
        app.run("edit.undo", json!({})).unwrap();
        assert!(paths(&app, &ctx) > 0);
        app.ui.frame_edges = true;
        app.run("file.new", json!({"facingPages":false})).unwrap();
        assert_eq!(paths(&app, &ctx), 0, "cached geometry cannot leak into the next document");
        let saved = ctx.data(|d| d.get_temp::<Cached>(egui::Id::new(("wrap-outlines", app.pane)))).unwrap();
        assert!(saved.doc.upgrade().is_some_and(|doc| Arc::ptr_eq(&doc, &app.session.active().unwrap().doc)));
        let weak = Arc::downgrade(&app.session.active().unwrap().doc);
        drop(app);
        assert!(weak.upgrade().is_none(), "overlay cache cannot retain a closed document");
    }
    #[test]
    fn nested_wraps_keep_transforms_roots_and_hard_visit_limits() {
        let app = fixture();
        let doc = &app.session.active().unwrap().doc;
        let mut child =
            Item::new(ItemId(999), LayerId(1), pagenor_doc::Shape::Rectangle, pagenor_geom::shapes::rectangle(DRect::new(0., 0., 20., 20.)));
        child.wrap.mode = WrapMode::BoundingBox;
        child.wrap.offsets = [2.; 4];
        child.xf = Affine::translate((5., 7.));
        let mut group = Item::new(ItemId(1000), LayerId(1), pagenor_doc::Shape::Group, pagenor_geom::PathData::default());
        group.xf = Affine::translate((30., 40.));
        group.content = pagenor_doc::Content::Group { items: vec![Arc::new(child)] };
        let mut out = vec![];
        let mut points = 0;
        let mut visits = 0;
        collect(doc, &app.session.cache, &group, Affine::IDENTITY, group.id, None, 0, &mut points, &mut visits, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].owner, ItemId(999));
        assert_eq!(out[0].root, group.id);
        assert_eq!(out[0].rings[0][0], Point::new(33., 45.));
        out.clear();
        visits = 4096;
        collect(doc, &app.session.cache, &group, Affine::IDENTITY, group.id, None, 0, &mut points, &mut visits, &mut out);
        assert!(out.is_empty());
        visits = 0;
        collect(doc, &app.session.cache, &group, Affine::IDENTITY, group.id, None, 17, &mut points, &mut visits, &mut out);
        assert!(out.is_empty());
    }
}
