//! Read-only exported-sheet preview, shared by the command and background UI worker.
use super::{bad, print::PageOrder};
use crate::{Result, Session};
use serde_json::{Value, json};
const ID: &str = "file.outputPreview";
const MAX_ITEMS: usize = 4096;
const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_PIXELS: u64 = 32_000_000;
pub struct OutputPreview {
    pub image: pagenor_render::Rendered,
    pub sheet: usize,
    pub sheets: usize,
    pub warnings: Vec<String>,
}
pub(super) fn command(s: &mut Session, p: &Value) -> Result<Value> {
    let r = output_preview_report(s, p, &mut || true)?;
    Ok(
        json!({"sheet":r.sheet,"sheets":r.sheets,"width":r.image.width,"height":r.image.height,"base64":super::base64_encode(&r.image.to_png()),"warnings":r.warnings}),
    )
}
fn number(p: &Value, key: &str, default: u64, min: u64, max: u64) -> Result<usize> {
    let n = match p.get(key) {
        None | Some(Value::Null) => default,
        Some(v) => v.as_u64().ok_or_else(|| bad(ID, format!("`{key}` must be a whole number")))?,
    };
    if !(min..=max).contains(&n) {
        return Err(bad(ID, format!("`{key}` must be between {min} and {max}")));
    }
    usize::try_from(n).map_err(|_| bad(ID, "preview index overflow"))
}
pub fn output_preview_report(s: &Session, p: &Value, current: &mut dyn FnMut() -> bool) -> Result<OutputPreview> {
    if !p.is_object() {
        return Err(bad(ID, "preview parameters must be an object"));
    }
    let d = &s.doc()?.doc;
    if d.page_count() > 16384 {
        return Err(bad(ID, "document is too large for preview; export remains available"));
    }
    if p.get("layouts").is_some_and(|v| !v.is_null()) {
        return Err(bad(ID, "layout previews are unavailable; select pages instead"));
    }
    let side = number(p, "maxSide", 800, 16, 2048)? as u32;
    let sheet = number(p, "sheet", 1, 1, usize::MAX as u64)?;
    if p.get("sequence").and_then(Value::as_str).is_some_and(|s| s.len() > 16) {
        return Err(bad(ID, "invalid preview sequence"));
    }
    let gray = match p.get("grayscale") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(v)) => *v,
        Some(_) => return Err(bad(ID, "`grayscale` must be a boolean")),
    };
    let sanitized = preview_params(p)?;
    let mut opts = super::export::options(&sanitized, d.page_count())?;
    let ordered =
        PageOrder::parse(p)?.apply(opts.pages.as_deref(), d.page_count())?.or(opts.pages.clone()).unwrap_or_else(|| (0..d.page_count()).collect());
    let mut seen = std::collections::HashSet::new();
    let pages: Vec<_> = ordered.into_iter().filter(|&page| !opts.spreads || d.page_loc(page).is_some_and(|(si, _)| seen.insert(si))).collect();
    let page = *pages.get(sheet - 1).ok_or_else(|| bad(ID, format!("no sheet {sheet}: there are {}", pages.len())))?;
    let (spread, _) = d.page_loc(page).ok_or_else(|| bad(ID, "missing preview page"))?;
    opts.pages = Some(vec![page]);
    let areas = pagenor_pdf::sheet_areas(d, &opts).map_err(|e| bad(ID, e.to_string()))?;
    for (_, r) in areas {
        if ![r.x0, r.y0, r.x1, r.y1].iter().all(|v| v.is_finite())
            || !(0.25..=1_000_000.0).contains(&r.width())
            || !(0.25..=1_000_000.0).contains(&r.height())
            || r.width() / r.height() > 4096.0
            || r.height() / r.width() > 4096.0
        {
            return Err(bad(ID, "invalid preview sheet dimensions"));
        }
    }
    let selected_assets = check_budget(d, spread, p)?;
    if !current() {
        return Err(bad(ID, "preview cancelled"));
    }
    let mut params = sanitized;
    params["pages"] = json!([page + 1]);
    let report = super::export::pdf_export_report_selected(s, &params, &mut |_| current(), spread, &selected_assets)?;
    if report.bytes.len() > MAX_BYTES {
        return Err(bad(ID, "preview PDF exceeds 64 MiB; export remains available"));
    }
    if !current() {
        return Err(bad(ID, "preview cancelled"));
    }
    let image = pagenor_render::render_pdf_page(&report.bytes, 0, side).ok_or_else(|| bad(ID, "the exported sheet could not be drawn"))?;
    if !current() {
        return Err(bad(ID, "preview cancelled"));
    }
    if image.width() == 0 || image.height() == 0 || u32::from(image.width()) > 2048 || u32::from(image.height()) > 2048 {
        return Err(bad(ID, "invalid preview raster dimensions"));
    }
    let pixels = image
        .data()
        .iter()
        .flat_map(|c| {
            let paper = 255 - c.a;
            let [r, g, b] = [c.r, c.g, c.b].map(|v| v.saturating_add(paper));
            if gray {
                let l = ((u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114) / 1000) as u8;
                [l, l, l, 255]
            } else {
                [r, g, b, 255]
            }
        })
        .collect();
    Ok(OutputPreview {
        image: pagenor_render::Rendered { width: u32::from(image.width()), height: u32::from(image.height()), pixels },
        sheet,
        sheets: pages.len(),
        warnings: report.warnings,
    })
}
/// Inspect only artwork reachable from the selected spread. Header inspection never decodes a
/// raster. Pending pushes are budgeted before allocation, as well as depth and visited counts.
fn check_budget(d: &pagenor_doc::Document, si: usize, p: &Value) -> Result<std::collections::HashSet<pagenor_doc::AssetId>> {
    use pagenor_doc::{Content, Item, Spread, Story};
    enum Work<'a> {
        Spread(&'a Spread, usize),
        Item(&'a Item, usize),
        Story(&'a Story, usize),
    }
    let Some(sp) = d.spreads.get(si) else {
        return Err(bad(ID, "missing spread"));
    };
    let mut pending = vec![Work::Spread(sp, 0)];
    let mut visited = 0usize;
    let mut anchors = 0usize;
    let mut seen = std::collections::HashSet::new();
    let mut stories = std::collections::HashSet::new();
    let mut parents = std::collections::HashSet::new();
    let mut assets = std::collections::HashSet::new();
    let mut items = Vec::new();
    let fail = || bad(ID, "sheet is too complex for preview; export remains available");
    while let Some(work) = pending.pop() {
        visited += 1;
        if visited > MAX_ITEMS {
            return Err(fail());
        }
        let mut push = |w| -> Result<()> {
            if pending.len() >= MAX_ITEMS.saturating_sub(visited) {
                return Err(fail());
            }
            pending.push(w);
            Ok(())
        };
        match work {
            Work::Spread(sp, depth) => {
                if depth > 16 {
                    return Err(fail());
                }
                for pg in &sp.pages {
                    if pg.show_parent_items
                        && let Some(pid) = pg.parent
                        && parents.insert(pid)
                        && let Some(parent) = d.parents.iter().find(|s| s.id == pid)
                    {
                        push(Work::Spread(parent, depth + 1))?;
                    }
                }
                for it in &sp.items {
                    push(Work::Item(it, depth + 1))?;
                }
            }
            Work::Item(it, depth) => {
                if depth > 16 {
                    return Err(fail());
                }
                if !seen.insert(it as *const Item as usize) {
                    continue;
                }
                path_budget(&it.path, &mut anchors)?;
                items.push(it);
                if let Some(g) = it.graphic() {
                    assets.insert(g.asset);
                    if let Some(clip) = &g.clip {
                        path_budget(&clip.path, &mut anchors)?;
                    }
                }
                if let Some(poster) = it.media.as_ref().and_then(|m| m.poster) {
                    assets.insert(poster);
                }
                if let Some(tf) = it.text_frame()
                    && let Some(st) = d.story(tf.story)
                {
                    push(Work::Story(st, depth + 1))?;
                }
                for child in it.children() {
                    push(Work::Item(child, depth + 1))?;
                }
            }
            Work::Story(st, depth) => {
                if depth > 16 {
                    return Err(fail());
                }
                if !stories.insert(st as *const Story as usize) {
                    continue;
                }
                for a in &st.objects {
                    push(Work::Item(&a.item, depth + 1))?;
                }
                for n in st.notes.iter().chain(&st.endnotes) {
                    push(Work::Story(&n.text, depth + 1))?;
                }
                for t in st.tables.values() {
                    for c in &t.cells {
                        if let Some(g) = &c.graphic {
                            assets.insert(g.asset);
                            if let Some(clip) = &g.clip {
                                path_budget(&clip.path, &mut anchors)?;
                            }
                        }
                        push(Work::Story(&c.text, depth + 1))?;
                    }
                }
            }
        }
    }
    let mut bytes = 0usize;
    let mut pixels = 0u64;
    let mut add_pixels = |w: f64, h: f64| -> Result<()> {
        if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 || w.ceil() * h.ceil() > MAX_PIXELS as f64 {
            return Err(fail());
        }
        pixels = pixels.saturating_add((w.ceil() * h.ceil()) as u64);
        if pixels > MAX_PIXELS {
            return Err(fail());
        }
        Ok(())
    };
    for aid in &assets {
        if let Some(a) = d.assets.get(aid) {
            bytes = bytes.checked_add(a.data.len()).ok_or_else(fail)?;
            if bytes > MAX_BYTES {
                return Err(fail());
            }
            if let Some((w, h)) = pagenor_images::pixel_size(&a.data) {
                add_pixels(f64::from(w), f64::from(h))?;
            }
        }
    }
    let flatten = match p.get("flatten") {
        Some(Value::String(s)) => match s.as_str() {
            "high" => Some(300.0),
            "medium" => Some(150.0),
            "low" => Some(72.0),
            _ => None,
        },
        Some(Value::Bool(true)) => Some(300.0),
        Some(v) => v.as_f64(),
        None => None,
    };
    // A flattened transparent master can rasterize every page of this spread.
    if let Some(ppi) = flatten {
        for pg in &sp.pages {
            add_pixels(pg.width * ppi / 72.0, pg.height * ppi / 72.0)?;
        }
    }
    for it in items {
        if let Some(ppi) = flatten
            && it.involves_transparency()
        {
            let r = it.bounds();
            let extra = pagenor_render::effect_outset(it) + it.stroke.extent() + 1.0;
            add_pixels((r.width() + 2.0 * extra) * ppi / 72.0, (r.height() + 2.0 * extra) * ppi / 72.0)?;
        }
        if super::export::preview_raster_effects(it) {
            let r = it.bounds();
            let extra = pagenor_render::effect_outset(it) + it.stroke.extent() + 2.0;
            add_pixels((r.width() + 2.0 * extra) * 300.0 / 72.0, (r.height() + 2.0 * extra) * 300.0 / 72.0)?;
        }
        if !it.pdf_hidden_layers.is_empty()
            && let Content::Graphic(g) = &it.content
            && let Some(a) = d.assets.get(&g.asset)
            && pagenor_render::is_pdf(&a.data)
        {
            let [l, t, r, b] = pagenor_render::shown_box(a).unwrap_or([0.0, 0.0, 1.0, 1.0]);
            let side = (g.size.0 / (r - l)).max(g.size.1 / (b - t)) * 300.0 / 72.0;
            add_pixels(side, side)?;
        }
    }
    Ok(assets)
}

fn path_budget(path: &pagenor_geom::PathData, total: &mut usize) -> Result<()> {
    let count = path.subpaths.iter().try_fold(0usize, |n, p| n.checked_add(p.anchors.len()));
    let fail = || bad(ID, "sheet paths are too complex for preview; export remains available");
    let Some(count) = count.filter(|count| *count <= 65536 && path.subpaths.len() <= 4096) else {
        return Err(fail());
    };
    *total = total.checked_add(count).ok_or_else(fail)?;
    if *total > 262144 {
        return Err(fail());
    }
    Ok(())
}

fn preview_params(p: &Value) -> Result<Value> {
    let mut out = serde_json::Map::new();
    for key in [
        "pages",
        "spreads",
        "bleed",
        "standard",
        "compressImages",
        "title",
        "author",
        "tagged",
        "media",
        "flatten",
        "fullScreen",
        "bookmarksPanel",
        "pageLayout",
        "view",
        "advanceSeconds",
    ] {
        if let Some(v) = p.get(key) {
            if v.as_str().is_some_and(|s| s.len() > 4096)
                || v.as_array().is_some_and(|a| a.len() > 16384 || a.iter().any(|v| !v.is_u64()))
                || v.is_object()
            {
                return Err(bad(ID, format!("invalid preview option `{key}`")));
            }
            out.insert(key.into(), v.clone());
        }
    }
    if let Some(marks) = p.get("marks") {
        if let Some(map) = marks.as_object() {
            let mut m = serde_json::Map::new();
            for k in ["crop", "bleed", "pageInfo", "weight", "offset"] {
                if let Some(v) = map.get(k) {
                    if !(v.is_boolean() || v.is_number() || v.is_null())
                        || (matches!(k, "weight" | "offset") && !v.as_f64().is_some_and(|v| v.is_finite() && (0.0..=14400.0).contains(&v)))
                    {
                        return Err(bad(ID, "invalid preview marks"));
                    }
                    m.insert(k.into(), v.clone());
                }
            }
            out.insert("marks".into(), Value::Object(m));
        } else if marks.is_boolean() || marks.is_null() {
            out.insert("marks".into(), marks.clone());
        } else {
            return Err(bad(ID, "invalid preview marks"));
        }
    }
    Ok(Value::Object(out))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    fn session() -> Result<Session> {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages":5,"facingPages":true}))?;
        Ok(s)
    }
    #[test]
    fn preview_uses_output_order_spreads_and_marks_without_writing_or_editing() {
        let mut s = session().unwrap();
        let original = s.doc().unwrap().doc.clone();
        let root = tempfile::tempdir().unwrap();
        let target = root.path().join("must-not-be-written.pdf");
        let all = s.execute(ID, &json!({"maxSide":64,"path":target})).unwrap();
        assert_eq!(all["sheets"], 5);
        assert!(!target.exists());
        assert!(super::super::base64_decode(all["base64"].as_str().unwrap()).starts_with(b"\x89PNG"));
        let single = output_preview_report(&s, &json!({"pages":"2-3","maxSide":64}), &mut || true).unwrap();
        assert_eq!(single.sheets, 2);
        let spread = output_preview_report(&s, &json!({"pages":"2-3","spreads":true,"maxSide":64}), &mut || true).unwrap();
        assert_eq!(spread.sheets, 1);
        assert!(spread.image.width > single.image.width);
        let marked = s.execute(ID, &json!({"maxSide":64,"marks":true})).unwrap();
        assert_ne!(all["base64"], marked["base64"]);
        assert!(std::sync::Arc::ptr_eq(&original, &s.doc().unwrap().doc));
        for (index, height) in [200, 210, 220, 230, 240].into_iter().enumerate() {
            s.execute("layout.pageSize", &json!({"pages":[index+1],"width":100,"height":height})).unwrap();
        }
        let first =
            output_preview_report(&s, &json!({"pages":"2-5","sequence":"odd","reverseOrder":true,"sheet":1,"maxSide":240}), &mut || true).unwrap();
        assert_eq!(first.sheets, 2);
        assert_eq!(first.image.height, 240);
        assert!((first.image.width as i32 - 100).abs() <= 1);
        let next =
            output_preview_report(&s, &json!({"pages":"2-5","sequence":"odd","reverseOrder":true,"sheet":2,"maxSide":240}), &mut || true).unwrap();
        assert!(next.image.width > first.image.width);
    }
    #[test]
    fn invalid_or_cancelled_previews_do_not_change_the_source() {
        let mut s = session().unwrap();
        let original = s.doc().unwrap().doc.clone();
        for p in [
            json!({"sheet":0}),
            json!({"sheet":6}),
            json!({"sheet":"one"}),
            json!({"maxSide":4096}),
            json!({"maxSide":"big"}),
            json!({"pages":"90"}),
            json!({"sequence":"bad"}),
            json!({"grayscale":1}),
            json!({"marks":{"offset":1e100}}),
            json!(null),
        ] {
            assert!(s.execute(ID, &p).is_err(), "{p}");
        }
        assert!(output_preview_report(&s, &json!({}), &mut || false).is_err());
        assert!(std::sync::Arc::ptr_eq(&original, &s.doc().unwrap().doc));
        {
            let doc = std::sync::Arc::make_mut(&mut s.active_mut().unwrap().doc);
            doc.swatches.push(pagenor_color::Swatch::color("Preview Red", pagenor_color::Color::rgb(1.0, 0.0, 0.0)));
            let mut it = pagenor_doc::Item::new(
                pagenor_doc::ItemId(doc.alloc()),
                doc.default_layer(),
                pagenor_doc::Shape::Rectangle,
                pagenor_geom::shapes::rectangle(pagenor_geom::Rect::new(0.0, 0.0, 300.0, 500.0)),
            );
            it.fill = pagenor_doc::Fill::swatch("Preview Red");
            doc.insert_item(pagenor_doc::SpreadRef::Doc(0), it, None).unwrap();
        }
        let color = output_preview_report(&s, &json!({"maxSide":32}), &mut || true).unwrap();
        assert!(color.image.pixels.as_chunks::<4>().0.iter().any(|p| p[0] != p[1]));
        let gray = output_preview_report(&s, &json!({"maxSide":32,"grayscale":true}), &mut || true).unwrap();
        assert!(gray.image.pixels.as_chunks::<4>().0.iter().all(|p| p[0] == p[1] && p[1] == p[2] && p[3] == 255));
    }
    #[test]
    fn unused_assets_do_not_exhaust_a_selected_sheet_budget() {
        let mut s = session().unwrap();
        let doc = std::sync::Arc::make_mut(&mut s.active_mut().unwrap().doc);
        let id = pagenor_doc::AssetId(doc.alloc());
        doc.assets
            .insert(id, std::sync::Arc::new(pagenor_doc::Asset { id, data: std::sync::Arc::new(vec![0; MAX_BYTES + 1]), ..Default::default() }));
        assert!(output_preview_report(&s, &json!({"maxSide":16}), &mut || true).is_ok());
        let doc = std::sync::Arc::make_mut(&mut s.active_mut().unwrap().doc);
        let mut it = pagenor_doc::Item::new(
            pagenor_doc::ItemId(doc.alloc()),
            doc.default_layer(),
            pagenor_doc::Shape::Rectangle,
            pagenor_geom::shapes::rectangle(pagenor_geom::Rect::new(0.0, 0.0, 100.0, 100.0)),
        );
        it.content = pagenor_doc::Content::Graphic(pagenor_doc::Graphic {
            asset: id,
            size: (100.0, 100.0),
            xf: pagenor_geom::Affine::IDENTITY,
            clip: None,
            auto_fit: Default::default(),
            fit_align: 4,
            crop: [0.0; 4],
            wrap: Default::default(),
        });
        doc.insert_item(pagenor_doc::SpreadRef::Doc(1), it, None).unwrap();
        assert!(check_budget(doc, 0, &json!({})).is_ok());
        assert!(check_budget(doc, 1, &json!({})).is_err());
    }
}
