//! File › Export: Adobe PDF (Print).

use pagenor_pdf::{Marks, PdfOptions, Standard};
use serde_json::{Value, json};
use std::{borrow::Cow, sync::Arc};

use super::{CommandSpec, bad, cmd, has_doc, str_param};
use crate::{EngineError, Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(noundo "file.outputPreview", "Output Preview", [], None,
        "{sheet?: 1-based output sheet, maxSide?: 16..2048, PDF/print options} → {sheet,sheets,width,height,base64,warnings}; read-only; no output-file writes or spooler calls",
        has_doc, super::output_preview::command),
        cmd!(noundo "file.exportPdf", "Export PDF…", ["File"], None,
        "{path?, pages?: \"1-3,5\" | [1,3] (1-based positions; default all), flatten?: high|medium|low|ppi (Transparency Flattener: spreads with transparency are rasterised), spreads?: bool, fullScreen?: bool, bookmarksPanel?: bool, pageLayout?: single|continuous|twoUp|twoUpCover|twoUpContinuous, view?: fitPage|fitWidth|actual, advanceSeconds?: number (interactive PDF), bleed?: bool (document bleed), marks?: bool | {crop?, bleed?, pageInfo?, weight?, offset?}, standard?: \"none\"|\"x4\"|\"a2b\", compressImages?: bool, tagged?: bool (structure tree: stories as paragraphs, figures with alt text), media?: bool (interactive: embed placed video and sound), title?, author?} → {path, bytes, pages, warnings} (no path: {base64, …})",
        has_doc, export_pdf),
        cmd!(noundo "file.exportEpub", "Export EPUB (Reflowable)…", ["File"], None,
        "{path?, title?, author?, language?: BCP47 (default declared-text majority), cover?: bool (the first page as the cover image), fixedLayout?: bool (pre-paginated: each page as an image with its text)} → {path, bytes, warnings} (no path: {base64, bytes, warnings})",
        has_doc, export_epub),
        cmd!(noundo "file.exportFixedEpub", "Export EPUB (Fixed Layout)…", ["File"], None,
        "{path?, title?, author?, language?} — pre-paginated EPUB → {path, bytes} (no path: {base64, bytes})",
        has_doc, |s, p| {
            export_epub(s, &super::with_param(p, "fixedLayout", serde_json::json!(true)))
        }),
        cmd!(noundo "file.printBooklet", "Print Booklet…", ["File"], None,
        "{path?, type?: saddleStitch|twoUpConsecutive, spaceBetween? (pt)} — printer spreads as PDF (pages imposed in booklet order) → {path, bytes, sheets} (no path: {base64, …})",
        has_doc, print_booklet),
        cmd!(noundo "file.exportHtml", "Export HTML…", ["File"], None,
        "{path?, title?, language?} — one self-contained page (styles inline, images embedded), stories and graphics in reading order → {path, bytes, warnings} (no path: {text, bytes, warnings})",
        has_doc, export_html),
        cmd!(noundo "file.exportPptx", "Export PowerPoint…", ["File"], None,
        "{path?, pages?: \"1-3,5\" | [1,3] (1-based positions; default all), lineBreaks?: keep|reflow (keep: Pagenor's lines, spacing and leading; reflow: one box per frame, PowerPoint sets the lines), rasterize?: bool (default true: objects PowerPoint can't show — placed PDF/EPS, type on a path, some effects — go in as 300 ppi images), embedFonts?: bool (default false, as PowerPoint's own save does; true embeds the TrueType fonts whose licences allow it), title?, author?} — every page as a slide of editable shapes, pictures, text boxes and tables → {path, bytes, slides, warnings} (no path: {base64, …})",
        has_doc, export_pptx),
        cmd!(noundo "file.exportText", "Export Text…", ["File"], None,
        "{path?, format?: \"txt\"|\"rtf\"|\"tagged\" (Tagged Text; default from the path, else txt), story?, frame?} — the story being edited or of the selected frame → {path, bytes} (no path: {text, bytes})",
        has_story_target, export_text),
    ]
}

fn print_booklet(s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "file.printBooklet";
    let kind = match str_param(p, "type").unwrap_or("saddleStitch") {
        "saddleStitch" => pagenor_pdf::BookletKind::SaddleStitch,
        "twoUpConsecutive" | "twoUp" => pagenor_pdf::BookletKind::TwoUpConsecutive,
        t => return Err(bad(ID, format!("unknown type `{t}` (saddleStitch, twoUpConsecutive)"))),
    };
    let opts = pagenor_pdf::BookletOptions { kind, space_between: p.get("spaceBetween").and_then(Value::as_f64).unwrap_or(0.0), title: None };
    let st = s.doc()?;
    let r =
        pagenor_pdf::export_booklet(&super::interchange::with_pdf_boxes(&st.doc), &s.cache, &opts).map_err(|e| EngineError::Other(e.to_string()))?;
    match str_param(p, "path") {
        Some(path) => {
            #[cfg(not(target_arch = "wasm32"))]
            crate::write_atomic(std::path::Path::new(path), &r.bytes).map_err(|e| EngineError::Other(format!("{path}: {e}")))?;
            Ok(json!({"path": path, "bytes": r.bytes.len(), "sheets": r.pages, "warnings": r.warnings}))
        }
        None => Ok(json!({"base64": super::file::base64_encode(&r.bytes), "bytes": r.bytes.len(), "sheets": r.pages, "warnings": r.warnings})),
    }
}

/// HTML and reflowable EPUB embed the EPS preview; keep the session's source bytes intact.
fn eps_previews(d: &pagenor_doc::Document) -> (Cow<'_, pagenor_doc::Document>, Vec<String>) {
    // Match the exporter's reading order (including Article exclusions), not every asset
    // in the document: unused or hidden graphics must not prevent an export.
    let mut used = std::collections::BTreeSet::new();
    for block in pagenor_epub::reading_order(d) {
        let pagenor_epub::Block::Image(id) = block else { continue };
        let Some(it) = d.item(id) else { continue };
        let pagenor_doc::Content::Graphic(g) = &it.content else { continue };
        used.insert(g.asset);
        if d.assets.get(&g.asset).is_some_and(|a| pagenor_doc::media_kind(&a.mime).is_some())
            && let Some(poster) = it.media.as_ref().and_then(|m| m.poster)
        {
            used.insert(poster);
        }
    }
    let mut out = Cow::Borrowed(d);
    let mut warnings = Vec::new();
    for id in used {
        let Some(a) = d.assets.get(&id).filter(|a| pagenor_images::is_eps(&a.data)) else { continue };
        let png = pagenor_images::eps_png(&a.data);
        if png.is_none() {
            warnings.push(format!("{}: unusable EPS preview; graphic omitted", a.name));
        }
        if let Some(a) = out.to_mut().assets.get_mut(&id) {
            let a = Arc::make_mut(a);
            a.mime = "image/png".into();
            a.data = Arc::new(png.unwrap_or_default());
        }
    }
    (out, warnings)
}

fn export_html(s: &mut Session, p: &Value) -> Result<Value> {
    let st = s.doc()?;
    let opts = pagenor_epub::HtmlOptions { title: str_param(p, "title").map(str::to_string), language: str_param(p, "language").map(str::to_string) };
    let (doc, warnings) = eps_previews(&st.doc);
    let pages = generated_pages(&st.doc, &s.cache)?;
    let text = pagenor_epub::export_html_with(&doc, &opts, pages.as_ref()).map_err(|e| EngineError::Other(e.to_string()))?;
    match str_param(p, "path") {
        Some(path) => {
            #[cfg(not(target_arch = "wasm32"))]
            crate::write_atomic(std::path::Path::new(path), text.as_bytes()).map_err(|e| EngineError::Other(format!("{path}: {e}")))?;
            Ok(json!({"path": path, "bytes": text.len(), "warnings": warnings}))
        }
        None => Ok(json!({"bytes": text.len(), "text": text, "warnings": warnings})),
    }
}

fn export_pptx(s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "file.exportPptx";
    let st = s.doc()?;
    pagenor_pptx::validate_document(&st.doc).map_err(|e| EngineError::Other(e.to_string()))?;
    let line_breaks = match str_param(p, "lineBreaks") {
        None | Some("keep") => pagenor_pptx::LineBreaks::Keep,
        Some("reflow") => pagenor_pptx::LineBreaks::Reflow,
        Some(x) => return Err(bad(ID, format!("unknown lineBreaks `{x}` (keep, reflow)"))),
    };
    let opts = pagenor_pptx::PptxOptions {
        pages: pages_param(ID, p, st.doc.page_count())?,
        line_breaks,
        title: str_param(p, "title").map(str::to_string),
        author: str_param(p, "author").map(str::to_string),
        created: None,
        embed_fonts: p.get("embedFonts").and_then(Value::as_bool).unwrap_or(false),
    };
    // Object Export Options › Rasterize, and what PowerPoint has no objects for (a threaded frame
    // stays text: a picture of it would drop the rest of its story).
    let auto = p.get("rasterize").and_then(Value::as_bool).unwrap_or(true);
    let (raster, rasterized) = rasterize_where(&st.doc, &s.cache, 300.0, true, |it| {
        !threaded(&st.doc, it) && (it.export_options.rasterize || (auto && pagenor_pptx::needs_raster(&st.doc, it)))
    })?;
    let doc: &pagenor_doc::Document = raster.as_ref().unwrap_or(&st.doc);
    let mut r = pagenor_pptx::export_pptx(doc, &s.cache, &opts).map_err(|e| EngineError::Other(e.to_string()))?;
    if rasterized > 0 {
        r.warnings.push(format!("{rasterized} object(s) went in as images"));
    }
    // A slide has no room for the overset text either (#1465).
    r.warnings.extend(super::preflight::overset_warnings(s, opts.pages.as_deref()));
    match str_param(p, "path") {
        Some(path) => {
            #[cfg(not(target_arch = "wasm32"))]
            crate::write_atomic(std::path::Path::new(path), &r.bytes).map_err(|e| EngineError::Other(format!("{path}: {e}")))?;
            Ok(json!({"path": path, "bytes": r.bytes.len(), "slides": r.slides, "warnings": r.warnings}))
        }
        None => Ok(json!({"base64": super::file::base64_encode(&r.bytes), "bytes": r.bytes.len(), "slides": r.slides, "warnings": r.warnings})),
    }
}

fn has_story_target(s: &Session) -> std::result::Result<(), String> {
    super::text::story_of(s, &Value::Null).map(|_| ()).ok_or_else(|| "edit text or select a text frame".into())
}

fn export_text(s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "file.exportText";
    let sid = super::text::story_of(s, p).ok_or_else(|| bad(ID, "edit text or select a text frame"))?;
    let doc = &s.doc()?.doc;
    let story = doc.stories.get(&sid).ok_or_else(|| bad(ID, format!("no story {}", sid.0)))?;
    let path = str_param(p, "path");
    let format = match str_param(p, "format") {
        Some(f @ ("rtf" | "tagged")) => f,
        Some("txt") | Some("text") => "txt",
        Some(f) => return Err(bad(ID, format!("unknown format `{f}` (txt, rtf, tagged)"))),
        None if path.is_some_and(|x| x.to_ascii_lowercase().ends_with(".rtf")) => "rtf",
        None => "txt",
    };
    let pages = if format == "tagged" { None } else { generated_pages(doc, &s.cache)? };
    let checked = |e: pagenor_doc::generated::GeneratedError| EngineError::Other(e.to_string());
    let text = match format {
        "rtf" => pagenor_textimport::export::rtf_with(doc, story, pages.as_ref()).map_err(checked)?,
        "tagged" => pagenor_textimport::tagged::tagged_text(doc, story),
        _ => pagenor_textimport::export::plain_text_with(doc, story, pages.as_ref()).map_err(checked)?,
    };
    match path {
        Some(path) => {
            #[cfg(not(target_arch = "wasm32"))]
            crate::write_atomic(std::path::Path::new(path), text.as_bytes()).map_err(|e| EngineError::Other(format!("{path}: {e}")))?;
            Ok(json!({"path": path, "bytes": text.len()}))
        }
        None => Ok(json!({"bytes": text.len(), "text": text})),
    }
}

/// Text of the frames on page `abs`, in line order (for fixed-layout pages).
fn page_text(d: &pagenor_doc::Document, cache: &pagenor_compose::Cache, abs: usize) -> String {
    let mut out = String::new();
    for st in d.stories.values() {
        let cs = cache.get(d, st.id, None);
        for ft in &cs.frames {
            if d.page_of_item(ft.frame) != Some(abs) {
                continue;
            }
            for l in &ft.lines {
                let r = l.range.start.min(st.text.len())..l.range.end.min(st.text.len());
                let t: String = st.text[r].chars().filter(|c| !('\u{E000}'..='\u{F8FF}').contains(c)).collect();
                if !t.trim().is_empty() {
                    out.push_str(t.trim_end_matches('\n'));
                    out.push('\n');
                }
            }
        }
    }
    out
}

fn export_epub(s: &mut Session, p: &Value) -> Result<Value> {
    let st = s.doc()?;
    // Object Export Options › Rasterize: those objects go in as images.
    let (raster, _) = rasterize_where(&st.doc, &s.cache, 144.0, false, |it| it.export_options.rasterize && !threaded(&st.doc, it))?;
    let epub_doc: &pagenor_doc::Document = raster.as_ref().unwrap_or(&st.doc);
    let fixed = p.get("fixedLayout").and_then(Value::as_bool).unwrap_or(false);
    let want_cover = p.get("cover").and_then(Value::as_bool).unwrap_or(false);
    let mut rr = pagenor_render::Renderer::new();
    rr.threads = pagenor_render::default_threads();
    let ropts = pagenor_render::RenderOptions { printing_only: true, ..Default::default() };
    let cover = (want_cover && !fixed).then(|| rr.render_page(&st.doc, &s.cache, 0, 2.0, false, &ropts).map(|img| img.to_png())).flatten();
    let opts = pagenor_epub::EpubOptions {
        title: p.get("title").and_then(Value::as_str).map(str::to_string),
        author: p.get("author").and_then(Value::as_str).map(str::to_string),
        language: p.get("language").and_then(Value::as_str).unwrap_or_default().to_string(),
        identifier: None,
        cover,
    };
    if fixed {
        let d = &st.doc;
        let mut pages = Vec::new();
        for i in 0..d.page_count() {
            let Some((si, pi)) = d.page_loc(i) else { continue };
            let b = d.spreads[si].pages[pi].bounds();
            let Some(img) = rr.render_page(d, &s.cache, i, 2.0, false, &ropts) else { continue };
            pages.push(pagenor_epub::FixedPage { png: img.to_png(), width: b.width(), height: b.height(), text: page_text(d, &s.cache, i) });
        }
        let bytes = pagenor_epub::export_fixed_epub(d, &pages, &opts).map_err(|e| crate::EngineError::Other(e.to_string()))?;
        return match p.get("path").and_then(Value::as_str) {
            Some(path) => {
                write_file(path, &bytes)?;
                Ok(serde_json::json!({"path": path, "bytes": bytes.len(), "pages": pages.len()}))
            }
            None => Ok(serde_json::json!({"base64": super::base64_encode(&bytes), "bytes": bytes.len(), "pages": pages.len()})),
        };
    }
    let (epub_doc, warnings) = eps_previews(epub_doc);
    let pages = generated_pages(&st.doc, &s.cache)?;
    let bytes = pagenor_epub::export_epub_with(&epub_doc, &opts, pages.as_ref()).map_err(|e| EngineError::Other(e.to_string()))?;
    match p.get("path").and_then(Value::as_str) {
        Some(path) => {
            #[cfg(not(target_arch = "wasm32"))]
            crate::write_atomic(std::path::Path::new(path), &bytes).map_err(|e| crate::EngineError::Other(format!("{path}: {e}")))?;
            Ok(serde_json::json!({"path": path, "bytes": bytes.len(), "warnings": warnings}))
        }
        None => Ok(serde_json::json!({"base64": super::file::base64_encode(&bytes), "bytes": bytes.len(), "warnings": warnings})),
    }
}

/// The `pages` parameter: a range string ("1-3,5"), a list or a number of 1-based positions.
fn pages_param(id: &str, p: &Value, page_count: usize) -> Result<Option<Vec<usize>>> {
    Ok(match p.get("pages") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(pagenor_pdf::parse_page_range(s, page_count).map_err(|e| bad(id, e.to_string()))?),
        Some(Value::Array(a)) => {
            let mut v = Vec::new();
            let mut seen = std::collections::HashSet::new();
            for x in a {
                let n = x
                    .as_u64()
                    .and_then(|n| usize::try_from(n).ok())
                    .filter(|n| *n >= 1 && *n <= page_count)
                    .ok_or_else(|| bad(id, format!("bad page {x}")))?;
                // A page named twice is one page, as `"2,2"` already is: the list says which
                // pages to export, not how many times. `[2, 2]` exported two copies of page 2
                // while `"2,2"` exported one.
                if seen.insert(n - 1) {
                    v.push(n - 1);
                }
            }
            Some(v)
        }
        Some(Value::Number(n)) => {
            let n = n
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .filter(|n| *n >= 1 && *n <= page_count)
                .ok_or_else(|| bad(id, format!("bad page {n}")))?;
            Some(vec![n - 1])
        }
        Some(v) => return Err(bad(id, format!("bad `pages`: {v}"))),
    })
}

pub(crate) fn options(p: &Value, page_count: usize) -> Result<PdfOptions> {
    const ID: &str = "file.exportPdf";

    let pages = pages_param(ID, p, page_count)?;
    let spreads = p.get("spreads").and_then(Value::as_bool).unwrap_or(false);
    let bleed = p.get("bleed").and_then(Value::as_bool).unwrap_or(false);
    let marks = match p.get("marks") {
        Some(Value::Bool(true)) => Marks::ALL,
        Some(Value::Object(m)) => {
            let b = |k: &str| m.get(k).and_then(Value::as_bool).unwrap_or(false);
            Marks {
                crop: b("crop"),
                bleed: b("bleed"),
                page_info: b("pageInfo"),
                weight: m.get("weight").and_then(Value::as_f64).unwrap_or(0.25),
                offset: m.get("offset").and_then(Value::as_f64).unwrap_or(6.0),
            }
        }
        _ => Marks::NONE,
    };
    let standard = match str_param(p, "standard") {
        Some(s) => Standard::parse(s).ok_or_else(|| bad(ID, format!("unknown standard `{s}` (none, x4, a2b)")))?,
        None => Standard::None,
    };
    Ok(PdfOptions {
        pages,
        spreads,
        bleed,
        marks,
        standard,
        compress_images: p.get("compressImages").and_then(Value::as_bool).unwrap_or(false),
        title: str_param(p, "title").map(str::to_string),
        author: str_param(p, "author").map(str::to_string),
        tagged: p.get("tagged").and_then(Value::as_bool).unwrap_or(false),
        media: p.get("media").and_then(Value::as_bool).unwrap_or(false),
        ..PdfOptions::default()
    })
}

/// Does this object (or anything in it) need the transparency flattener?
fn transparent(it: &pagenor_doc::Item) -> bool {
    it.involves_transparency()
}

/// Transparency Flattener: each object involving transparency becomes an opaque image of its
/// area as it looks over what's beneath it (so the rest stays vector); spreads whose parent items
/// involve transparency are rasterised whole. Works on a copy of the document made for export.
/// Returns the copy and the number of rasterised regions.
fn flatten(d: &pagenor_doc::Document, cache: &pagenor_compose::Cache, ppi: f64) -> (pagenor_doc::Document, usize) {
    flatten_selected(d, cache, ppi, None)
}
fn flatten_selected(d: &pagenor_doc::Document, cache: &pagenor_compose::Cache, ppi: f64, only: Option<usize>) -> (pagenor_doc::Document, usize) {
    use pagenor_doc::{Asset, AssetId, Content, Graphic, Item, ItemId, Shape, SpreadRef};
    let mut out = d.clone();
    let mut n = 0;
    let mut rr = pagenor_render::Renderer::new();
    rr.threads = pagenor_render::default_threads();
    let k = ppi / 72.0;
    let parent_transparent = |pid: Option<pagenor_doc::SpreadId>| {
        pid.and_then(|id| d.parents.iter().find(|p| p.id == id)).is_some_and(|p| p.items.iter().any(|it| transparent(it)))
    };
    // An opaque image item showing `img` over `r`.
    let image_item = |out: &mut pagenor_doc::Document, r: pagenor_geom::Rect, img: pagenor_render::Rendered, layer: pagenor_doc::LayerId| {
        let (w, h) = (img.width, img.height);
        let aid = AssetId(out.alloc());
        out.assets.insert(
            aid,
            std::sync::Arc::new(Asset {
                page: 0,
                id: aid,
                name: format!("flattened-{}.png", aid.0),
                mime: "image/png".into(),
                link: None,
                data: std::sync::Arc::new(img.to_png()),
                pixels: Some((w, h)),
                ..Default::default()
            }),
        );
        let mut it = Item::new(ItemId(out.alloc()), layer, Shape::Rectangle, pagenor_geom::shapes::rectangle(r));
        it.content = Content::Graphic(Graphic {
            clip: None,
            asset: aid,
            size: (w as f64, h as f64),
            xf: pagenor_geom::Affine::translate((r.x0, r.y0)) * pagenor_geom::Affine::scale_non_uniform(r.width() / w as f64, r.height() / h as f64),
            auto_fit: Default::default(),
            fit_align: 4,
            crop: [0.0; 4],
            wrap: Default::default(),
        });
        it.stroke.weight = 0.0;
        it
    };
    for (si, sp) in d.spreads.iter().enumerate() {
        if only.is_some_and(|chosen| chosen != si) {
            continue;
        }
        let whole = sp.pages.iter().any(|pg| pg.show_parent_items && parent_transparent(pg.parent));
        if whole {
            // Parent items involve transparency: every page of the spread as one image.
            let first = d.first_page_of_spread(si);
            let lid = out.default_layer();
            let mut images = Vec::new();
            for (pi, pg) in sp.pages.iter().enumerate() {
                if let Some(img) = rr.render_page(d, cache, first + pi, k, false, &Default::default()) {
                    images.push((pg.bounds(), img));
                }
            }
            let osp = std::sync::Arc::make_mut(&mut out.spreads[si]);
            osp.items.clear();
            for pg in &mut osp.pages {
                pg.show_parent_items = false;
            }
            for (b, img) in images {
                let it = image_item(&mut out, b, img, lid);
                let _ = out.insert_item(SpreadRef::Doc(si), it, None);
                n += 1;
            }
            continue;
        }
        // Region by region, bottom to top.
        for (idx, it) in sp.items.iter().enumerate() {
            if it.hidden || !transparent(it) {
                continue;
            }
            let reach = it
                .bounds()
                .inflate(pagenor_render::effect_outset(it) + it.stroke.extent() + 1.0, pagenor_render::effect_outset(it) + it.stroke.extent() + 1.0);
            // Only the part on the spread's pages and pasteboard that prints.
            let (w, h) = ((reach.width() * k).ceil().max(1.0) as u32, (reach.height() * k).ceil().max(1.0) as u32);
            if w as u64 * h as u64 > 80_000_000 {
                continue;
            }
            // The stack up to and including this object.
            let mut below = d.clone();
            std::sync::Arc::make_mut(&mut below.spreads[si]).items.truncate(idx + 1);
            let view = pagenor_geom::Affine::scale(k) * pagenor_geom::Affine::translate((-reach.x0, -reach.y0));
            let opts = pagenor_render::RenderOptions { printing_only: true, ..Default::default() };
            let img = rr.render(
                &below,
                cache,
                &[pagenor_render::Placed { spread: SpreadRef::Doc(si), xf: pagenor_geom::Affine::translate(pagenor_geom::Vec2::ZERO) }],
                w,
                h,
                view,
                &opts,
            );
            let new = image_item(&mut out, reach, img, it.layer);
            let osp = std::sync::Arc::make_mut(&mut out.spreads[si]);
            let Some(pos) = osp.items.iter().position(|x| x.id == it.id) else { continue };
            if threaded(d, it) {
                // Keep the frame (its story flows on) under the image.
                osp.items.insert(pos + 1, std::sync::Arc::new(new));
            } else {
                osp.items[pos] = std::sync::Arc::new(new);
            }
            n += 1;
        }
    }
    (out, n)
}

/// A text frame in a story that runs through other frames (replacing it would reflow the story).
fn threaded(d: &pagenor_doc::Document, it: &pagenor_doc::Item) -> bool {
    fn any(d: &pagenor_doc::Document, it: &pagenor_doc::Item, depth: usize) -> bool {
        depth >= 64
            || it.text_frame().and_then(|t| d.story(t.story)).is_some_and(|st| st.frames.len() > 1)
            || it.children().iter().any(|child| any(d, child, depth + 1))
    }
    any(d, it, 0)
}

/// Soft effects other than the gradient feather (which PDF export draws itself).
fn raster_effects(it: &pagenor_doc::Item) -> bool {
    let e = &it.effects;
    // Knockout groups too: PDF output here has no knockout transparency groups.
    it.knockout
        || e.drop_shadow.on
        || e.feather > 0.0
        || e.inner_shadow.on
        || e.outer_glow.on
        || e.inner_glow.on
        || e.bevel.on
        || e.satin.on
        || e.directional_feather.on
}

/// A copy of `d` where spread-level objects with soft effects are 300 ppi images of their whole
/// appearance (transparent around them, so they composite over what's behind).
fn rasterize_effects(d: &pagenor_doc::Document, cache: &pagenor_compose::Cache) -> Result<(Option<pagenor_doc::Document>, usize)> {
    rasterize_where(d, cache, 300.0, true, |it| raster_effects(it) && !threaded(d, it))
}

/// A copy of `d` where the spread-level objects `pred` picks are images of their appearance at
/// `ppi` (transparent around them). With `keep_wrap`, each object also stays behind as a
/// nonprinting [`wrap_stand_in`], so text wraps around it as before.
fn rasterize_where(
    d: &pagenor_doc::Document,
    cache: &pagenor_compose::Cache,
    ppi: f64,
    keep_wrap: bool,
    pred: impl Fn(&pagenor_doc::Item) -> bool,
) -> Result<(Option<pagenor_doc::Document>, usize)> {
    rasterize_where_selected(d, cache, ppi, keep_wrap, pred, None)
}
fn rasterize_where_selected(
    d: &pagenor_doc::Document,
    cache: &pagenor_compose::Cache,
    ppi: f64,
    keep_wrap: bool,
    pred: impl Fn(&pagenor_doc::Item) -> bool,
    only: Option<usize>,
) -> Result<(Option<pagenor_doc::Document>, usize)> {
    use pagenor_doc::{Asset, AssetId, Content, Graphic, Item, ItemId, Shape, SpreadRef};
    let todo: Vec<(usize, ItemId)> = d
        .spreads
        .iter()
        .enumerate()
        .filter(|(si, _)| only.is_none_or(|chosen| chosen == *si))
        .flat_map(|(si, sp)| sp.items.iter().filter(|it| !it.hidden && pred(it)).map(move |it| (si, it.id)))
        .collect();
    if todo.is_empty() {
        return Ok((None, 0));
    }
    let mut out = d.clone();
    let mut rr = pagenor_render::Renderer::new();
    rr.threads = pagenor_render::default_threads();
    let k = ppi / 72.0;
    let mut n = 0;
    let mut raster_bytes = 0usize;
    for (si, id) in todo {
        let Some(it) = d.item(id) else { continue };
        let reach = it
            .bounds()
            .inflate(pagenor_render::effect_outset(it) + it.stroke.extent() + 2.0, pagenor_render::effect_outset(it) + it.stroke.extent() + 2.0);
        // Just this object on its spread, no paper.
        let mut solo = d.clone();
        let sp = std::sync::Arc::make_mut(&mut solo.spreads[si]);
        sp.items.retain(|x| x.id == id);
        for pg in &mut sp.pages {
            pg.show_parent_items = false;
        }
        let (w, h) = ((reach.width() * k).ceil().max(1.0) as u32, (reach.height() * k).ceil().max(1.0) as u32);
        if w as u64 * h as u64 > 60_000_000 {
            continue;
        }
        let view = pagenor_geom::Affine::scale(k) * pagenor_geom::Affine::translate((-reach.x0, -reach.y0));
        let opts = pagenor_render::RenderOptions { paper: false, background: None, printing_only: true, ..Default::default() };
        let img = rr.render(
            &solo,
            cache,
            &[pagenor_render::Placed { spread: SpreadRef::Doc(si), xf: pagenor_geom::Affine::translate(pagenor_geom::Vec2::ZERO) }],
            w,
            h,
            view,
            &opts,
        );
        let png = img.to_png();
        raster_bytes = raster_bytes.checked_add(png.len()).ok_or_else(|| EngineError::Other("rasterized export size overflow".into()))?;
        if raster_bytes > 512 * 1024 * 1024 {
            return Err(EngineError::Other("rasterized export exceeds 512 MiB".into()));
        }
        let aid = AssetId(out.alloc());
        out.assets.insert(
            aid,
            std::sync::Arc::new(Asset {
                id: aid,
                name: format!("effects-{}.png", id.0),
                mime: "image/png".into(),
                link: None,
                data: std::sync::Arc::new(png),
                pixels: Some((w, h)),
                ..Default::default()
            }),
        );
        let mut img_item = Item::new(ItemId(out.alloc()), it.layer, Shape::Rectangle, pagenor_geom::shapes::rectangle(reach));
        img_item.content = Content::Graphic(Graphic {
            asset: aid,
            size: (w as f64, h as f64),
            xf: pagenor_geom::Affine::translate((reach.x0, reach.y0)) * pagenor_geom::Affine::scale(1.0 / k),
            clip: None,
            auto_fit: Default::default(),
            fit_align: 4,
            crop: [0.0; 4],
            wrap: Default::default(),
        });
        img_item.stroke.weight = 0.0;
        img_item.alt_text = it.alt_text.clone();
        img_item.export_options = it.export_options.clone();
        // Same place in the stacking order.
        let osp = std::sync::Arc::make_mut(&mut out.spreads[si]);
        if let Some(pos) = osp.items.iter().position(|x| x.id == id) {
            osp.items[pos] = std::sync::Arc::new(img_item);
            if keep_wrap && has_wrap(it, 0) {
                osp.items.insert(pos, std::sync::Arc::new(wrap_stand_in(it, 0)));
            }
            n += 1;
        }
    }
    Ok((Some(out), n))
}

/// Whether `it`, its placed graphic or an item in it wraps text.
fn has_wrap(it: &pagenor_doc::Item, depth: usize) -> bool {
    use pagenor_doc::{Content, WrapMode};
    if depth > MAX_STAND_IN_DEPTH {
        return false;
    }
    it.wrap.mode != WrapMode::None
        || match &it.content {
            Content::Graphic(g) => g.wrap.mode != WrapMode::None,
            Content::Group { items } => items.iter().any(|c| has_wrap(c, depth + 1)),
            _ => false,
        }
}

/// Nesting depth past which groups inside a rasterised object keep no wrap stand-ins.
const MAX_STAND_IN_DEPTH: usize = 64;

/// A nonprinting copy of `it` that keeps its text wrap (and its graphic's and its items') and
/// nothing else that reaches the PDF: no text, form field, button or media. The image of the
/// object stands in for all of that, as it does without the copy.
fn wrap_stand_in(it: &pagenor_doc::Item, depth: usize) -> pagenor_doc::Item {
    use pagenor_doc::Content;
    let mut c = it.clone();
    c.nonprinting = true;
    c.form_field = None;
    c.button = None;
    c.media = None;
    c.content = match &it.content {
        Content::Text(_) => Content::Unassigned,
        Content::Group { items } if depth < MAX_STAND_IN_DEPTH => {
            Content::Group { items: items.iter().map(|i| std::sync::Arc::new(wrap_stand_in(i, depth + 1))).collect() }
        }
        Content::Group { .. } => Content::Group { items: Vec::new() },
        other => other.clone(),
    };
    c
}

/// A copy of `d` where placed PDFs with Object Layer Options hidden layers are 300 ppi images.
fn rasterize_layered(d: &pagenor_doc::Document) -> (Option<pagenor_doc::Document>, usize) {
    rasterize_layered_selected(d, None)
}
fn rasterize_layered_selected(d: &pagenor_doc::Document, only: Option<usize>) -> (Option<pagenor_doc::Document>, usize) {
    let all = match only {
        None => d.all_items(),
        Some(si) => {
            let mut ids = Vec::new();
            if let Some(sp) = d.spreads.get(si) {
                for it in &sp.items {
                    it.walk(&mut |it| ids.push(it.id));
                }
            }
            ids
        }
    };
    let ids: Vec<pagenor_doc::ItemId> =
        all.into_iter().filter(|id| d.item(*id).is_some_and(|it| !it.pdf_hidden_layers.is_empty() && it.graphic().is_some())).collect();
    if ids.is_empty() {
        return (None, 0);
    }
    let mut out = d.clone();
    let mut n = 0;
    for id in ids {
        let Some((g, hidden)) = out.item(id).and_then(|it| Some((it.graphic()?.clone(), it.pdf_hidden_layers.clone()))) else { continue };
        let Some(a) = out.assets.get(&g.asset).cloned() else { continue };
        if !pagenor_render::is_pdf(&a.data) {
            continue;
        }
        // The whole page at 300 ppi (the graphic may show only a box of it).
        let shown = pagenor_render::shown_box(&a);
        let [l, t, r, b] = shown.unwrap_or([0.0, 0.0, 1.0, 1.0]);
        let page_side = (g.size.0 / (r - l)).max(g.size.1 / (b - t));
        let side = (page_side * 300.0 / 72.0).clamp(64.0, 8000.0) as u32;
        let Some(png) = pagenor_render::pdf_page_png(&a.data, a.page as usize, side, &hidden, shown) else { continue };
        let px = pagenor_render::image_size(&png);
        let aid = pagenor_doc::AssetId(out.alloc());
        out.assets.insert(
            aid,
            std::sync::Arc::new(pagenor_doc::Asset {
                id: aid,
                name: format!("{}.png", a.name),
                mime: "image/png".into(),
                data: std::sync::Arc::new(png),
                pixels: px,
                ..Default::default()
            }),
        );
        if let Some(pagenor_doc::Content::Graphic(gg)) = out.item_mut(id).map(|it| &mut it.content) {
            gg.asset = aid;
        }
        n += 1;
    }
    (Some(out), n)
}

/// Object number of the first page of a PDF (its page tree's first kid).
fn first_page_ref(pdf: &[u8]) -> Option<usize> {
    let s = String::from_utf8_lossy(pdf);
    let i = s.find("/Kids[")? + 6;
    s[i..].split_whitespace().next()?.parse().ok()
}

pub use pagenor_pdf::{ExportProgress as PdfExportProgress, ExportReport as PdfExportReport};

pub(super) fn preview_raster_effects(it: &pagenor_doc::Item) -> bool {
    raster_effects(it)
}

/// Validate before composition and obtain one cached index for all exported references.
fn generated_pages(doc: &pagenor_doc::Document, cache: &pagenor_compose::Cache) -> Result<Option<std::collections::HashMap<u64, String>>> {
    pagenor_doc::generated::Context::new(doc, None).map_err(|e| EngineError::Other(e.to_string()))?;
    if !doc.stories.values().any(|st| pagenor_compose::xref::has_xrefs(st)) {
        return Ok(None);
    }
    let index = cache.xref_index(doc);
    let mut pages = std::collections::HashMap::new();
    for st in doc.stories.values() {
        for anchor in &st.anchors {
            if let Some(page) = index.page(anchor.id) {
                pages.insert(anchor.id, page.to_owned());
            }
        }
    }
    Ok(Some(pages))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod font_warning_tests;
mod font_warnings;

/// Shared read-only backend for `file.exportPdf` and native interactive export jobs.
/// The caller retains its immutable document/font scope and composition cache until
/// this returns. Parameters are the command's normal PDF options; `path` is ignored.
/// Reports contain final bytes, output sheet count and all existing export warnings.
/// Invalid options, PDF failures or a progress callback returning false are errors.
/// Writing is the caller's responsibility, so cancellation cannot leave a partial file.
pub fn pdf_export_report(s: &Session, p: &Value, progress: &mut dyn FnMut(PdfExportProgress) -> bool) -> Result<PdfExportReport> {
    pdf_export_report_inner(s, p, progress, None, None)
}
pub(super) fn pdf_export_report_selected(
    s: &Session,
    p: &Value,
    progress: &mut dyn FnMut(PdfExportProgress) -> bool,
    spread: usize,
    assets: &std::collections::HashSet<pagenor_doc::AssetId>,
) -> Result<PdfExportReport> {
    pdf_export_report_inner(s, p, progress, Some(spread), Some(assets))
}
fn pdf_export_report_inner(
    s: &Session,
    p: &Value,
    progress: &mut dyn FnMut(PdfExportProgress) -> bool,
    only: Option<usize>,
    assets: Option<&std::collections::HashSet<pagenor_doc::AssetId>>,
) -> Result<PdfExportReport> {
    let st = s.doc()?;
    let opts = options(p, st.doc.page_count())?;
    // Transparency Flattener presets: High / Medium / Low Resolution, or a ppi.
    let ppi = match p.get("flatten") {
        None | Some(Value::Null) | Some(Value::Bool(false)) => None,
        Some(Value::String(s)) if s == "high" => Some(300.0),
        Some(Value::String(s)) if s == "medium" => Some(150.0),
        Some(Value::String(s)) if s == "low" => Some(72.0),
        Some(Value::Bool(true)) => Some(300.0),
        Some(v) => Some(
            v.as_f64().filter(|v| (36.0..=1200.0).contains(v)).ok_or_else(|| bad("file.exportPdf", "`flatten`: high|medium|low or 36–1200 ppi"))?,
        ),
    };
    let mut preparing = || {
        if progress(PdfExportProgress::Preparing) { Ok(()) } else { Err(EngineError::Other("PDF export cancelled".into())) }
    };
    preparing()?;
    // Export waits for initial metadata publication on its worker before composing final text.
    #[cfg(not(target_arch = "wasm32"))]
    if !pagenor_fonts::FontDb::global().system_fonts_cataloged() {
        let _ = pagenor_fonts::FontDb::global().scan_report();
    }
    preparing()?;
    let font_warnings =
        font_warnings::warnings(&st.doc, &s.cache, &opts, &mut || preparing().is_ok()).map_err(|e| EngineError::Other(e.to_string()))?;
    let flattened = ppi.map(|ppi| match only {
        None => flatten(&st.doc, &s.cache, ppi),
        Some(si) => flatten_selected(&st.doc, &s.cache, ppi, Some(si)),
    });
    preparing()?;
    // Placed PDFs with hidden layers go out as images showing just their visible layers.
    let base: &pagenor_doc::Document = flattened.as_ref().map_or(&st.doc, |f| &f.0);
    let (layered, layer_count) = match only {
        None => rasterize_layered(base),
        Some(si) => rasterize_layered_selected(base, Some(si)),
    };
    let base2: &pagenor_doc::Document = layered.as_ref().unwrap_or(base);
    preparing()?;
    let (fx_doc, fx_count) = match only {
        None => rasterize_effects(base2, &s.cache),
        Some(si) => rasterize_where_selected(base2, &s.cache, 300.0, true, |it| raster_effects(it) && !threaded(base2, it), Some(si)),
    }?;
    let doc: &pagenor_doc::Document = fx_doc.as_ref().unwrap_or(base2);
    let boxed = super::interchange::with_pdf_boxes_for(doc, assets);
    let doc: &pagenor_doc::Document = &boxed;
    preparing()?;
    let r = pagenor_pdf::export_pdf_with_progress(doc, &s.cache, &opts, progress).map_err(|e| EngineError::Other(e.to_string()))?;
    let mut r = r;
    // Transparency Blend Space: the page group of pages with transparency.
    let spreads = pagenor_pdf::sheet_spreads(doc, &opts);
    let blended: Vec<bool> = spreads.iter().map(|si| doc.spreads.get(*si).is_some_and(|sp| sp.items.iter().any(|it| transparent(it)))).collect();
    if blended.iter().any(|b| *b) {
        match pagenor_pdf::add_blend_space(&r.bytes, &blended, doc.settings.blend_space == pagenor_doc::BlendSpace::Cmyk) {
            Some(b) => r.bytes = b,
            None => r.warnings.push("the transparency blend space couldn't be set".into()),
        }
    }
    // Interactive PDF view options.
    let mut cat = String::new();
    if p.get("fullScreen").and_then(Value::as_bool) == Some(true) {
        cat.push_str("/PageMode/FullScreen");
    } else if p.get("bookmarksPanel").and_then(Value::as_bool) == Some(true) {
        cat.push_str("/PageMode/UseOutlines");
    }
    match str_param(p, "pageLayout") {
        Some("single") => cat.push_str("/PageLayout/SinglePage"),
        Some("continuous") => cat.push_str("/PageLayout/OneColumn"),
        Some("twoUp") => cat.push_str("/PageLayout/TwoPageLeft"),
        Some("twoUpCover") => cat.push_str("/PageLayout/TwoPageRight"),
        Some("twoUpContinuous") => cat.push_str("/PageLayout/TwoColumnRight"),
        Some(o) => return Err(bad("file.exportPdf", format!("unknown pageLayout `{o}`"))),
        None => {}
    }
    if let Some(v) = str_param(p, "view") {
        // The first page opens with this view (pages are objects in order, so refer by index 0).
        let dest = match v {
            "fitPage" => "/Fit",
            "fitWidth" => "/FitH null",
            "actual" => "/XYZ null null 1",
            o => return Err(bad("file.exportPdf", format!("unknown view `{o}` (fitPage, fitWidth, actual)"))),
        };
        if let Some(first) = first_page_ref(&r.bytes) {
            cat.push_str(&format!("/OpenAction[{first} 0 R{dest}]"));
        }
    }
    if !cat.is_empty() {
        match pagenor_pdf::add_catalog_entries(&r.bytes, &cat) {
            Some(b) => r.bytes = b,
            None => r.warnings.push("the PDF view options couldn't be set".into()),
        }
    }
    // Flip pages every N seconds (presentation).
    if let Some(secs) = p.get("advanceSeconds").and_then(Value::as_f64).filter(|s| *s > 0.0) {
        let n = pagenor_pdf::sheet_spreads(doc, &opts).len();
        let dur: Vec<Option<String>> = (0..n).map(|_| Some(format!("/Dur {secs:.2}"))).collect();
        match pagenor_pdf::add_page_entries(&r.bytes, &dur) {
            Some(b) => r.bytes = b,
            None => r.warnings.push("page timings couldn't be set".into()),
        }
    }
    // Page transitions (each spread's first page holds them).
    let trans: Vec<Option<pagenor_doc::PageTransition>> =
        spreads.into_iter().map(|si| doc.spreads.get(si).and_then(|sp| sp.pages.first()).and_then(|pg| pg.transition)).collect();
    if trans.iter().any(Option::is_some) {
        match pagenor_pdf::add_transitions(&r.bytes, &trans) {
            Some(b) => r.bytes = b,
            None => r.warnings.push("page transitions couldn't be added to this PDF".into()),
        }
    }
    if fx_count > 0 {
        r.warnings.push(format!("{fx_count} object(s) with soft effects (shadows, glows, feathers, bevels) or knockout groups exported as images"));
    }
    if layer_count > 0 {
        r.warnings.push(format!("{layer_count} placed PDF(s) with hidden layers exported as images"));
    }
    if let Some((_, n)) = &flattened
        && *n > 0
    {
        r.warnings.push(format!("transparency flattened: {n} region(s) rasterised"));
    }
    r.warnings.extend(font_warnings);
    // Text the pages have no room for is not in the file: say so, as preflight does (#1465).
    r.warnings.extend(super::preflight::overset_warnings(s, opts.pages.as_deref()));
    Ok(r)
}

fn export_pdf(s: &mut Session, p: &Value) -> Result<Value> {
    let r = pdf_export_report(s, p, &mut |_| true)?;
    match str_param(p, "path") {
        Some(path) => {
            write_file(path, &r.bytes)?;
            Ok(json!({"path": path, "bytes": r.bytes.len(), "pages": r.pages, "warnings": r.warnings}))
        }
        None => Ok(json!({"base64": super::base64_encode(&r.bytes), "bytes": r.bytes.len(), "pages": r.pages, "warnings": r.warnings})),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn write_file(path: &str, bytes: &[u8]) -> Result<()> {
    crate::write_atomic(std::path::Path::new(path), bytes).map_err(|e| EngineError::Other(format!("{path}: {e}")))
}
#[cfg(target_arch = "wasm32")]
fn write_file(path: &str, _bytes: &[u8]) -> Result<()> {
    Err(EngineError::Other(format!("{path}: no file system on the web; omit `path` to get the bytes")))
}

#[cfg(test)]
mod text_tests {
    use serde_json::json;

    use crate::Session;

    fn unzip(b64: &str) -> zip::ZipArchive<std::io::Cursor<Vec<u8>>> {
        zip::ZipArchive::new(std::io::Cursor::new(super::super::file::base64_decode(b64))).unwrap()
    }

    fn read(z: &mut zip::ZipArchive<std::io::Cursor<Vec<u8>>>, name: &str) -> String {
        let mut s = String::new();
        std::io::Read::read_to_string(&mut z.by_name(name).unwrap(), &mut s).unwrap();
        s
    }

    #[test]
    fn object_export_options() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        // A plain rectangle rasterised for EPUB, centred, after a page break.
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 200, 200], "shape": "ellipse"})).unwrap();
        s.execute("object.fill", &json!({"swatch": "[Black]", "ids": [r["id"]]})).unwrap();
        s.execute(
            "object.exportOptions",
            &json!({"ids": [r["id"]], "rasterize": true, "align": "center", "pageBreakBefore": true, "altText": "A dot"}),
        )
        .unwrap();
        let e = s.execute("file.exportEpub", &json!({})).unwrap();
        let mut z = unzip(e["base64"].as_str().unwrap());
        let x = read(&mut z, "OEBPS/content.xhtml");
        assert!(
            x.contains("<figure style=\"text-align:center;page-break-before:always;break-before:page;\"><img") && x.contains("alt=\"A dot\""),
            "{x}"
        );
        // Tagged PDF: an artifact object adds no figure.
        let pdf = |s: &mut Session| {
            String::from_utf8_lossy(&super::super::file::base64_decode(
                s.execute("file.exportPdf", &json!({"tagged": true})).unwrap()["base64"].as_str().unwrap(),
            ))
            .matches("/S/Figure")
            .count()
        };
        let figures = pdf(&mut s);
        s.execute("object.exportOptions", &json!({"ids": [r["id"]], "artifact": true})).unwrap();
        assert!(pdf(&mut s) < figures);
    }

    #[test]
    fn epub_cover_and_fixed_layout() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages": 2})).unwrap();
        s.execute("frame.create", &json!({"rect": [72, 72, 400, 200], "content": "text", "text": "Page one words", "caret": false})).unwrap();
        let r = s.execute("file.exportEpub", &json!({"cover": true})).unwrap();
        let mut z = unzip(r["base64"].as_str().unwrap());
        let opf = read(&mut z, "OEBPS/content.opf");
        assert!(opf.contains("cover-image") && opf.contains("<itemref idref=\"cover\"/>"));
        assert!(z.by_name("OEBPS/images/cover.png").is_ok());
        let r = s.execute("file.exportFixedEpub", &json!({})).unwrap();
        assert_eq!(r["pages"], 2);
        let mut z = unzip(r["base64"].as_str().unwrap());
        let opf = read(&mut z, "OEBPS/content.opf");
        assert!(opf.contains("rendition:layout\">pre-paginated") && opf.contains("page2.xhtml"));
        let p1 = read(&mut z, "OEBPS/page1.xhtml");
        assert!(p1.contains("width=612, height=792") && p1.contains("Page one words"), "{p1}");
    }

    #[test]
    fn flattener_rasterises_spreads_with_transparency() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages": 3})).unwrap();
        let id = s.execute("frame.create", &json!({"rect": [100, 100, 300, 300]})).unwrap()["id"].clone();
        s.execute("object.fill", &json!({"swatch": "[Black]", "ids": [id]})).unwrap();
        // Opaque: nothing to flatten.
        let r = s.execute("file.exportPdf", &json!({"flatten": "low"})).unwrap();
        assert!(r["warnings"].as_array().unwrap().iter().all(|w| !w.as_str().unwrap().contains("flattened")));
        s.execute("object.opacity", &json!({"ids": [id], "opacity": 0.5})).unwrap();
        // Text away from the transparency stays live text.
        s.execute("frame.create", &json!({"rect": [72, 400, 400, 450], "content": "text", "text": "Still vector", "caret": false})).unwrap();
        let r = s.execute("file.exportPdf", &json!({"flatten": "low"})).unwrap();
        let pdf = super::super::file::base64_decode(r["base64"].as_str().unwrap());
        assert!(String::from_utf8_lossy(&pdf).contains("/FontFile"), "the text is still text");
        assert!(r["warnings"].as_array().unwrap().iter().any(|w| w.as_str().unwrap().contains("flattened: 1 ")), "{r}");
        assert_eq!(r["pages"], 3);
        let bytes = super::super::file::base64_decode(r["base64"].as_str().unwrap());
        assert_eq!(pagenor_render::pdf_page_count(&bytes), Some(3));
        // The document itself is untouched.
        assert!(s.doc().unwrap().doc.item(pagenor_doc::ItemId(id.as_u64().unwrap())).is_some());
        assert!(s.execute("file.exportPdf", &json!({"flatten": 5})).is_err());
        // Interactive view options land in the catalog and on the pages.
        let r = s.execute("file.exportPdf", &json!({"fullScreen": true, "pageLayout": "single", "view": "fitPage", "advanceSeconds": 5})).unwrap();
        let t = String::from_utf8_lossy(&super::super::file::base64_decode(r["base64"].as_str().unwrap())).to_string();
        assert!(
            t.contains("/PageMode/FullScreen") && t.contains("/PageLayout/SinglePage") && t.contains("/OpenAction[") && t.contains("/Dur 5.00"),
            "view options"
        );
        assert!(s.execute("file.exportPdf", &json!({"pageLayout": "sideways"})).is_err());
        // Unflattened, the page blends in the document's blend space (CMYK for print).
        let r = s.execute("file.exportPdf", &json!({})).unwrap();
        let text = String::from_utf8_lossy(&super::super::file::base64_decode(r["base64"].as_str().unwrap())).to_string();
        assert_eq!(text.matches("/S/Transparency/CS/DeviceCMYK").count(), 1, "only the page with transparency");
    }

    #[test]
    fn objects_with_soft_effects_keep_their_text_wrap_in_pdf() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let text = "Words wrap around the objects on this page. ".repeat(60);
        let t = s.execute("frame.create", &json!({"rect": [36, 36, 576, 756], "content": "text", "text": text, "caret": false})).unwrap()["id"]
            .as_u64()
            .unwrap();
        // A feathered frame with a contour wrap of the frame itself.
        let a = s.execute("frame.create", &json!({"rect": [100, 100, 200, 200]})).unwrap()["id"].clone();
        s.execute("object.fill", &json!({"swatch": "[Black]", "ids": [a]})).unwrap();
        s.execute("object.textWrap", &json!({"ids": [a], "mode": "contour", "contour": "sameAsClipping", "offset": 6})).unwrap();
        // A feathered frame whose placed graphic has a bounding-box wrap.
        let png = pagenor_render::Rendered { width: 40, height: 40, pixels: vec![90; 40 * 40 * 4] }.to_png();
        let b = s.execute("frame.create", &json!({"rect": [300, 400, 400, 500]})).unwrap()["id"].as_u64().unwrap();
        s.execute("file.place", &json!({"base64": super::super::file::base64_encode(&png), "name": "a.png", "frame": b})).unwrap();
        s.execute("object.textWrap", &json!({"ids": [b], "content": true, "mode": "boundingBox", "offset": 6})).unwrap();
        s.execute("object.feather", &json!({"ids": [a, b], "width": 14})).unwrap();

        let d = &s.doc().unwrap().doc;
        let sid = d.item(pagenor_doc::ItemId(t)).and_then(|it| it.text_frame()).unwrap().story;
        let before = pagenor_compose::frame_specs(d, sid)[0].exclusions.clone();
        assert_eq!(before.len(), 2);
        let (fx, n) = super::rasterize_effects(d, &s.cache).unwrap();
        assert_eq!(n, 2);
        let fx = fx.unwrap();
        assert_eq!(pagenor_compose::frame_specs(&fx, sid)[0].exclusions, before);
        // The objects that keep the wrap don't print; their images do.
        let sp = &fx.spreads[0];
        assert_eq!(sp.items.iter().filter(|it| it.nonprinting).count(), 2);
        assert_eq!(sp.items.iter().filter(|it| !it.nonprinting && it.graphic().is_some()).count(), 2);
    }

    #[test]
    fn export_story_as_text_and_rtf() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 400, 300], "content": "text", "text": "One\nTwo"})).unwrap();
        assert!(s.execute("file.exportText", &json!({"frame": r["id"]})).unwrap()["text"] == "One\r\nTwo");
        let html = s.execute("file.exportHtml", &json!({})).unwrap();
        assert!(html["text"].as_str().unwrap().contains("One</p>"));
        let tagged = s.execute("file.exportText", &json!({"frame": r["id"], "format": "tagged"})).unwrap();
        assert!(tagged["text"].as_str().unwrap().contains("<ParaStyle:"));
        let rtf = s.execute("file.exportText", &json!({"frame": r["id"], "format": "rtf"})).unwrap();
        assert!(rtf["text"].as_str().unwrap().starts_with("{\\rtf1"));
        let dir = std::env::temp_dir().join(format!("dc-export-text-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("story.rtf");
        s.execute("file.exportText", &json!({"frame": r["id"], "path": path.to_string_lossy()})).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().starts_with("{\\rtf1"));
        std::fs::remove_dir_all(&dir).ok();
    }
}

#[cfg(test)]
mod tagged_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn tagged_pdf_has_structure_and_alt_text() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("frame.create", &json!({"rect": [72, 72, 400, 300], "content": "text", "text": "Hello"})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 320, 200, 420]})).unwrap();
        s.execute("object.altText", &json!({"text": "A plain box", "ids": [r["id"]]})).unwrap();
        let pdf = |s: &mut Session, tagged: bool| {
            let b64 = s.execute("file.exportPdf", &json!({"tagged": tagged})).unwrap()["base64"].as_str().unwrap().to_string();
            String::from_utf8_lossy(&super::super::file::base64_decode(&b64)).into_owned()
        };
        let t = pdf(&mut s, true);
        assert!(t.contains("/StructTreeRoot") && t.contains("/Figure") && t.contains("A plain box"), "tagged");
        assert!(t.contains("/P") && t.contains("/MarkInfo"));
        assert!(!pdf(&mut s, false).contains("/StructTreeRoot"));
    }
}

#[cfg(test)]
mod variable_font_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn variable_font_instance_exports_to_pdf() {
        let Ok(data) = std::fs::read("/System/Library/Fonts/Supplemental/Skia.ttf") else { return };
        pagenor_fonts::FontDb::global().add_font(data);
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 400, 300], "content": "text", "text": "Variable"})).unwrap();
        s.execute("text.select", &json!({"story": r["story"], "anchor": 0, "focus": 8})).unwrap();
        s.execute("type.char", &json!({"fontFamily": "Skia", "fontStyle": "Black"})).unwrap();
        let out = s.execute("file.exportPdf", &json!({})).unwrap();
        assert!(out["bytes"].as_u64().unwrap() > 1000);
        let fonts = s.execute("font.list", &json!({})).unwrap();
        assert!(fonts.to_string().contains("Black"), "{fonts}");
    }
}

#[cfg(test)]
mod booklet_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn booklet_imposes_pages_in_pairs() {
        use pagenor_pdf::{BookletKind, booklet_pairs};
        assert_eq!(booklet_pairs(8, BookletKind::SaddleStitch), [(Some(7), Some(0)), (Some(1), Some(6)), (Some(5), Some(2)), (Some(3), Some(4))]);
        assert_eq!(booklet_pairs(6, BookletKind::SaddleStitch)[0], (None, Some(0)), "padded with blanks");
        assert_eq!(booklet_pairs(3, BookletKind::TwoUpConsecutive), [(Some(0), Some(1)), (Some(2), None)]);
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages": 4})).unwrap();
        let r = s.execute("file.printBooklet", &json!({"spaceBetween": 18})).unwrap();
        assert_eq!(r["sheets"], 2);
        let pdf = String::from_utf8_lossy(&super::super::file::base64_decode(r["base64"].as_str().unwrap())).into_owned();
        let mb = pdf.find("/MediaBox").map(|i| pdf[i..i + 40].to_string()).unwrap_or_default();
        assert!(mb.contains("1242"), "two 612 pt pages and an 18 pt gap: {mb}");
        assert!(s.execute("file.printBooklet", &json!({"type": "perfectBound"})).is_err());
        // Page 1's black box lands on the right half of the first sheet (page 4 is on the left).
        let id = s.execute("frame.create", &json!({"rect": [100, 100, 300, 300]})).unwrap()["id"].clone();
        s.execute("object.fill", &json!({"swatch": "[Black]", "ids": [id]})).unwrap();
        let r = s.execute("file.printBooklet", &json!({})).unwrap();
        let bytes = super::super::file::base64_decode(r["base64"].as_str().unwrap());
        let px = pagenor_render::decode_pixmap_page(&bytes, 0).expect("rasterised");
        let (w, h) = (px.width() as f64, px.height() as f64);
        let at = |x: f64, y: f64| px.sample((x / 1224.0 * w) as u16, (y / 792.0 * h) as u16);
        let (ink, blank) = (at(612.0 + 200.0, 200.0), at(200.0, 200.0));
        assert!(ink.a > 200 && ink.r < 60, "right half has page 1: {ink:?}");
        assert!(blank.a < 30 || blank.r > 200, "left half (page 4) is empty: {blank:?}");
    }
}

#[cfg(test)]
mod placed_pdf_print_tests {
    use serde_json::json;

    use crate::Session;
    use crate::cmd::{base64_decode, base64_encode};

    /// A one-page PDF 1.7 with a black box, as VectorCraft writes a logo.
    fn logo() -> Vec<u8> {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 100, "height": 50})).unwrap();
        s.execute("frame.create", &json!({"rect": [10, 10, 90, 40]})).unwrap();
        s.execute("object.fill", &json!({"swatch": "[Black]"})).unwrap();
        let r = s.execute("file.exportPdf", &json!({})).unwrap();
        base64_decode(r["base64"].as_str().unwrap())
    }

    fn page_with(pdf: &[u8]) -> Session {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("file.place", &json!({"base64": base64_encode(pdf), "name": "logo.pdf", "x": 72, "y": 72})).unwrap();
        s
    }

    /// A placed PDF 1.7 failed the PDF/X-4 (PDF 1.6) export with
    /// "PDF writer error: Pdf(PdfDocument(PdfDocumentRepr { .. }), VersionMismatch(Pdf17), None)".
    #[test]
    fn pdf_17_placed_in_pdfx4() {
        let logo = logo();
        assert!(logo.starts_with(b"%PDF-1.7"));
        let mut s = page_with(&logo);
        let r = s.execute("file.exportPdf", &json!({"standard": "x4"})).unwrap();
        assert!(r["warnings"].to_string().contains("logo.pdf: a PDF 1.7 placed in a PDF 1.6 file"), "{}", r["warnings"]);
        assert!(base64_decode(r["base64"].as_str().unwrap()).starts_with(b"%PDF-1.6"));
        // PDF 2.0 can't simply be relabelled: the export fails and names the file.
        let mut v20 = logo.clone();
        v20[5..8].copy_from_slice(b"2.0");
        let mut s = page_with(&v20);
        let e = s.execute("file.exportPdf", &json!({"standard": "x4"})).unwrap_err().to_string();
        assert!(e.contains("logo.pdf is PDF 2.0") && e.contains("PDF 1.6"), "{e}");
    }
}

#[cfg(test)]
mod print_group_tests {
    use serde_json::json;

    use crate::Session;
    use crate::cmd::{base64_decode, base64_encode};

    /// A one-page PDF 1.7 with a black box, as VectorCraft writes a logo.
    fn logo() -> Vec<u8> {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 100, "height": 50})).unwrap();
        s.execute("frame.create", &json!({"rect": [10, 10, 90, 40]})).unwrap();
        s.execute("object.fill", &json!({"swatch": "[Black]"})).unwrap();
        let r = s.execute("file.exportPdf", &json!({})).unwrap();
        base64_decode(r["base64"].as_str().unwrap())
    }

    fn page_with(pdf: &[u8]) -> Session {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("file.place", &json!({"base64": base64_encode(pdf), "name": "logo.pdf", "x": 72, "y": 72})).unwrap();
        s
    }

    /// The placed PDF's transparency group blended in DeviceRGB in a print document
    /// (`/Group<</Type/Group/S/Transparency/I true/CS/DeviceRGB>>`).
    #[test]
    fn print_transparency_groups_blend_in_cmyk() {
        let mut s = page_with(&logo());
        let text = |s: &mut Session| {
            let r = s.execute("file.exportPdf", &json!({"compress": false})).unwrap();
            String::from_utf8_lossy(&base64_decode(r["base64"].as_str().unwrap())).into_owned()
        };
        let t = text(&mut s);
        assert!(t.contains("/S/Transparency/I true/CS/DeviceCMYK>>"), "CMYK group");
        assert!(!t.contains("DeviceRGB"), "no RGB left");
        assert!(!pagenor_pdf::has_rgb_groups(t.as_bytes()));
        // The file still reads, with the same page.
        let r = s.execute("file.exportPdf", &json!({})).unwrap();
        let bytes = base64_decode(r["base64"].as_str().unwrap());
        assert_eq!(hayro_syntax::Pdf::new(bytes).unwrap().pages().len(), 1);
        // An RGB blend space keeps RGB groups.
        s.execute("edit.transparencyBlendSpace", &json!({"space": "rgb"})).unwrap();
        let t = text(&mut s);
        assert!(t.contains("/CS/DeviceRGB") && pagenor_pdf::has_rgb_groups(t.as_bytes()));
    }
}

#[cfg(test)]
mod pptx_tests {
    use serde_json::json;

    use crate::Session;

    fn unzip(b64: &str) -> zip::ZipArchive<std::io::Cursor<Vec<u8>>> {
        zip::ZipArchive::new(std::io::Cursor::new(super::super::file::base64_decode(b64))).unwrap()
    }

    fn read(z: &mut zip::ZipArchive<std::io::Cursor<Vec<u8>>>, name: &str) -> String {
        let mut s = String::new();
        std::io::Read::read_to_string(&mut z.by_name(name).unwrap(), &mut s).unwrap();
        s
    }

    #[test]
    fn sample_exports_editable_slides() {
        let mut s = Session::new();
        s.execute("file.newSample", &json!({})).unwrap();
        let r = s.execute("file.exportPptx", &json!({})).unwrap();
        assert_eq!(r["slides"], 4);
        let mut z = unzip(r["base64"].as_str().unwrap());
        // The swatch table is a PowerPoint table; the cover picture is embedded; text is text.
        assert!(read(&mut z, "ppt/slides/slide4.xml").contains("<a:tbl>"));
        assert!(read(&mut z, "ppt/slides/slide1.xml").contains("<p:pic>"));
        let text: String = read(&mut z, "ppt/slides/slide2.xml").split("<a:t>").skip(1).filter_map(|t| t.split("</a:t>").next()).collect();
        assert!(text.contains("Notes on the Grid"), "{text}");
        // Fonts are not embedded unless asked (PowerPoint's own default), and the export says so.
        let pres = read(&mut z, "ppt/presentation.xml");
        assert!(!pres.contains("<p:embeddedFontLst>") && !pres.contains("embedTrueTypeFonts=\"1\""), "{pres}");
        assert!(r["warnings"].as_array().unwrap().iter().any(|w| w.as_str().unwrap().contains("fonts are not embedded")));

        // Asking for embedding is what writes the faces.
        let r = s.execute("file.exportPptx", &json!({"pages": "2-3", "embedFonts": true, "lineBreaks": "reflow"})).unwrap();
        assert_eq!(r["slides"], 2);
        let mut z = unzip(r["base64"].as_str().unwrap());
        let pres = read(&mut z, "ppt/presentation.xml");
        assert!(pres.contains("embedTrueTypeFonts=\"1\"") && pres.contains("<p:embeddedFontLst>"), "{pres}");

        let r = s.execute("file.exportPptx", &json!({"pages": "2-3", "lineBreaks": "reflow"})).unwrap();
        assert_eq!(r["slides"], 2);
        assert!(s.execute("file.exportPptx", &json!({"lineBreaks": "wrap"})).is_err());
        assert!(s.execute("file.exportPptx", &json!({"pages": [9]})).is_err());
    }

    #[test]
    fn rasterize_option_places_a_picture() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 200, 200], "shape": "ellipse"})).unwrap();
        s.execute("object.fill", &json!({"swatch": "[Black]", "ids": [r["id"]]})).unwrap();
        let shapes = |s: &mut Session| {
            let r = s.execute("file.exportPptx", &json!({})).unwrap();
            read(&mut unzip(r["base64"].as_str().unwrap()), "ppt/slides/slide1.xml")
        };
        assert!(shapes(&mut s).contains("prst=\"ellipse\""));
        s.execute("object.exportOptions", &json!({"ids": [r["id"]], "rasterize": true})).unwrap();
        let x = shapes(&mut s);
        assert!(x.contains("<p:pic>") && !x.contains("prst=\"ellipse\""), "{x}");
    }
}

#[cfg(test)]
mod overset_tests {
    use serde_json::json;

    use crate::Session;

    /// A page-based export leaves out the text its frames have no room for, and said nothing
    /// about it: an imported 58-page form lost whole sentences — a data-consent clause, a
    /// statutory rule, the last row of two tables — with `warnings` empty while preflight
    /// reported 19 overset stories (#1465).
    #[test]
    fn an_export_warns_about_the_text_the_pages_had_no_room_for() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 300, "height": 200, "pages": 2, "facingPages": false, "margins": 0})).unwrap();
        let text = "First line is visible.\nSecond paragraph does not fit: this sentence carries the legal notice and must not vanish from the PDF without a warning.";
        let frame = s.execute("frame.create", &json!({"rect": [20, 20, 280, 60], "content": "text", "text": text})).unwrap();
        let (id, sid) = (frame["id"].as_u64().unwrap(), frame["story"].clone());

        // What preflight says about the same frame, for the warning to agree with.
        let issues = s.execute("preflight.run", &json!({})).unwrap();
        let overset = issues["issues"].as_array().unwrap().iter().find(|i| i["kind"] == "overset").expect("preflight reports it").clone();
        assert_eq!(overset["message"], "Overset text: 76 characters");

        for command in ["file.exportPdf", "file.exportPptx"] {
            let r = s.execute(command, &json!({})).unwrap();
            let warnings = r["warnings"].as_array().expect("warnings").clone();
            let about: Vec<&str> = warnings.iter().filter_map(|w| w.as_str()).filter(|w| w.contains("not in the export")).collect();
            assert_eq!(about.len(), 1, "{command}: {warnings:?}");
            let w = about[0];
            assert!(w.contains("page 1"), "{command}: the page it is on: {w}");
            assert!(w.contains("76 character"), "{command}: the count preflight gives: {w}");
            assert!(w.contains(&format!("frame {id}")), "{command}: the frame: {w}");
        }

        // The pages being exported are the ones reported on: page 2 has no overset frame.
        let r = s.execute("file.exportPdf", &json!({"pages": [2]})).unwrap();
        assert_eq!(r["warnings"], json!([]), "{r}");

        // A reflowable export carries the whole story, so it has nothing to report.
        let r = s.execute("file.exportHtml", &json!({})).unwrap();
        assert_eq!(r["warnings"], json!([]), "{r}");
        assert!(r["text"].as_str().unwrap().contains("must not vanish"), "the HTML has the text the PDF left out");

        // `overset` is the index where the text stops fitting; `oversetChars` is how much is left,
        // which is the number preflight reports. The two were read as the same thing.
        let story = s.execute("story.get", &json!({"story": sid})).unwrap();
        assert_eq!(story["overset"], json!(68), "{story}");
        assert_eq!(story["oversetChars"], json!(76), "{story}");

        // A frame the text fits: nothing is reported anywhere.
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 300, "height": 200, "pages": 1, "facingPages": false, "margins": 0})).unwrap();
        let frame = s.execute("frame.create", &json!({"rect": [20, 20, 280, 180], "content": "text", "text": "Short."})).unwrap();
        for command in ["file.exportPdf", "file.exportPptx"] {
            let exported = s.execute(command, &json!({})).unwrap();
            assert!(
                !exported["warnings"].as_array().unwrap().iter().any(|w| w.as_str().unwrap_or("").contains("not in the export")),
                "{command}: {exported}"
            );
        }
        let story = s.execute("story.get", &json!({"story": frame["story"].clone()})).unwrap();
        assert!(story["overset"].is_null() && story["oversetChars"].is_null(), "{story}");
    }
}
#[cfg(test)]
mod page_list_tests {
    use serde_json::{Value, json};

    use crate::Session;

    fn doc(pages: u64) -> Session {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 200, "height": 200, "pages": pages, "facingPages": false, "margins": 0})).unwrap();
        s
    }

    /// The same selection written two ways exported different files: `"2,2"` is one page, because
    /// `parse_page_range` keeps the first of a repeat, while `[2, 2]` was two copies of page 2.
    /// The list says which pages to export, not how many times.
    #[test]
    fn a_page_named_twice_is_exported_once_either_way() {
        let mut s = doc(4);
        for (pages, want) in [
            (json!("2,2"), 1),
            (json!([2, 2]), 1),
            (json!([2, 2, 2]), 1),
            (json!("2-2,2"), 1),
            (json!([1, 2, 1]), 2),
            (json!("1,2,1"), 2),
            (json!([4, 1]), 2),
            (json!("4,1"), 2),
            (json!("all"), 4),
        ] {
            let r = s.execute("file.exportPdf", &json!({"pages": pages.clone()})).unwrap();
            assert_eq!(r["pages"].as_u64(), Some(want), "pdf {pages}");
            let r = s.execute("file.exportPptx", &json!({"pages": pages.clone()})).unwrap();
            assert_eq!(r["slides"].as_u64(), Some(want), "pptx {pages}");
        }
        // The two forms now agree byte for byte, and the pages come out in the document's order
        // whichever order the list names them in (which is how the export already behaved).
        let mut file = |pages: Value| {
            let r = s.execute("file.exportPdf", &json!({"pages": pages})).unwrap();
            r["base64"].as_str().unwrap_or_default().to_string()
        };
        assert_eq!(file(json!([4, 1])), file(json!("4,1")), "the array and the string agree");
        assert_eq!(file(json!([4, 1])), file(json!([1, 4])), "pages 1 and 4, in the document's order");
        assert_eq!(file(json!([2, 2])), file(json!("2")), "a repeat is the single page");
        // A page that does not exist is still refused, and an empty list still exports nothing.
        assert!(s.execute("file.exportPdf", &json!({"pages": [5]})).is_err());
        assert!(s.execute("file.exportPdf", &json!({"pages": []})).is_err());
    }
}
#[cfg(test)]
mod grouped_thread_export_tests {
    use super::*;
    use pagenor_doc::{Content, Item, ItemId, ParaFormat, Shape, SpreadRef};
    use pagenor_geom::{Rect, shapes};
    #[test]
    fn grouped_threaded_text_is_kept_as_text_during_powerpoint_export() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let d = std::sync::Arc::make_mut(&mut s.doc_mut().unwrap().doc);
        let lid = d.default_layer();
        let (fid, sid) = d
            .add_text_frame(SpreadRef::Doc(0), Rect::new(36.0, 36.0, 250.0, 130.0), lid, "Threaded words stay editable", ParaFormat::default())
            .unwrap();
        let (second, second_story) =
            d.add_text_frame(SpreadRef::Doc(0), Rect::new(36.0, 200.0, 250.0, 350.0), lid, "", ParaFormat::default()).unwrap();
        if let Content::Text(tf) = &mut d.item_mut(second).unwrap().content {
            tf.story = sid;
        }
        d.stories.remove(&second_story);
        d.story_mut(sid).unwrap().frames.push(second);
        let child = d.item(fid).unwrap().clone();
        let mut group = Item::new(ItemId(d.alloc()), lid, Shape::Group, shapes::rectangle(Rect::new(36.0, 36.0, 250.0, 130.0)));
        group.content = Content::Group { items: vec![std::sync::Arc::new(child)] };
        group.effects.inner_glow.on = true;
        assert!(threaded(d, &group));
        let sp = std::sync::Arc::make_mut(&mut d.spreads[0]);
        sp.items.retain(|it| it.id != fid);
        sp.items.push(std::sync::Arc::new(group));
        let r = s.execute("file.exportPptx", &json!({"embedFonts":false})).unwrap();
        assert!(r["warnings"].as_array().unwrap().iter().filter_map(Value::as_str).any(|x| x.contains("can't be exported")));
        assert!(!r["warnings"].as_array().unwrap().iter().filter_map(Value::as_str).any(|x| x.contains("went in as images")));
        let bytes = super::super::file::base64_decode(r["base64"].as_str().unwrap());
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut xml = String::new();
        std::io::Read::read_to_string(&mut z.by_name("ppt/slides/slide1.xml").unwrap(), &mut xml).unwrap();
        let text: String = xml.split("<a:t>").skip(1).filter_map(|t| t.split("</a:t>").next()).collect();
        assert!(text.contains("Threaded words"), "{xml}");
    }
}

#[cfg(test)]
mod generated_export_regressions {
    use super::*;
    #[test]
    fn story_exports_share_composed_pages_and_preserve_source_and_format_version() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages":2,"facingPages":false})).unwrap();
        let f = s.execute("frame.create", &json!({"rect":[72,72,400,400],"content":"text","text":"One\nNarrative\nTwo\nSee "})).unwrap();
        let sid = pagenor_doc::StoryId(f["story"].as_u64().unwrap());
        s.edit(|doc, _| {
            let st = doc.story_mut(sid).unwrap();
            for pi in [0, 2] {
                st.paras[pi].para.list_type = Some(pagenor_doc::ListType::Numbers);
            }
            let target = doc.paragraph_anchor(sid, 0).unwrap();
            let st = doc.story_mut(sid).unwrap();
            st.insert_xref(st.len(), pagenor_doc::CrossRef { target, format: "Full Paragraph & Page Number".into() });
            Ok(())
        })
        .unwrap();
        let source = s.doc().unwrap().doc.clone();
        let text = s.execute("file.exportText", &json!({"story":sid.0,"format":"txt"})).unwrap()["text"].as_str().unwrap().to_owned();
        assert!(text.contains("2.\tTwo"));
        assert!(text.contains("“1. One” on page 1"), "{text}");
        let html = s.execute("file.exportHtml", &json!({})).unwrap()["text"].as_str().unwrap().to_owned();
        assert!(html.contains("“1. One” on page 1"));
        assert!(html.contains("<li class=\""));
        let rtf = s.execute("file.exportText", &json!({"story":sid.0,"format":"rtf"})).unwrap()["text"].as_str().unwrap().to_owned();
        let back = pagenor_textimport::import("generated.rtf", rtf.as_bytes()).unwrap().story;
        assert!(back.text.contains("“1. One” on page 1"));
        let epub = s.execute("file.exportEpub", &json!({})).unwrap();
        let bytes = super::super::file::base64_decode(epub["base64"].as_str().unwrap());
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut chapter = String::new();
        std::io::Read::read_to_string(&mut zip.by_name("OEBPS/content.xhtml").unwrap(), &mut chapter).unwrap();
        assert!(chapter.contains("“1. One” on page 1"));
        assert_eq!(s.doc().unwrap().doc, source);
    }
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn checked_export_failure_leaves_existing_destination_and_source_unchanged() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let f = s.execute("frame.create", &json!({"rect":[72,72,400,400],"content":"text","text":"One"})).unwrap();
        let sid = pagenor_doc::StoryId(f["story"].as_u64().unwrap());
        s.edit(|doc, _| {
            doc.story_mut(sid).unwrap().paras[0].para.number_expression = Some("^#".repeat(1024));
            Ok(())
        })
        .unwrap();
        let source = s.doc().unwrap().doc.clone();
        let dir = std::env::temp_dir().join(format!("pagenor-generated-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (command, format) in [("file.exportText", "txt"), ("file.exportText", "rtf"), ("file.exportHtml", "html"), ("file.exportEpub", "epub")] {
            let path = dir.join(format!("sentinel.{format}"));
            std::fs::write(&path, b"Existing destination").unwrap();
            let err = s.execute(command, &json!({"story":sid.0,"format":format,"path":path.to_string_lossy()})).unwrap_err();
            assert!(err.to_string().contains("limit"), "{err}");
            assert_eq!(std::fs::read(&path).unwrap(), b"Existing destination");
            assert_eq!(s.doc().unwrap().doc, source);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
