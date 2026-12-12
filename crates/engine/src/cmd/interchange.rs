//! Interchange formats: IDML (InDesign Markup Language) import and export.

use pagenor_doc::Document;
use serde_json::{Value, json};

use super::file::{base64_decode, base64_encode};
use super::{CommandSpec, always, bad, cmd, has_doc, str_param};
use crate::{DocState, EngineError, Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        // Empty menu: Quick Apply / search use `app.exportIdml` (save dialog). A File › Export
        // path here would list this engine command first and skip the UI handler.
        cmd!(query "file.exportIdml", "Export IDML…", [], None,
            "{path?, embedImages?: true} — writes an IDML package to `path`, or returns {base64} without a path",
            has_doc, export_idml),
        cmd!(noundo "file.openIdml", "Open IDML", [], None,
            "{path | base64, name?} — opens an IDML package as a new document (linked images are read next to the file or from its Links/ folder; the fonts in a `Document Fonts` folder beside it load first) → {index, documentFonts, warnings: package parts missing, font files skipped}",
            always, open_idml),
    ]
}

fn export_idml(s: &mut Session, p: &Value) -> Result<Value> {
    let st = s.doc()?;
    let opts = pagenor_idml::ExportOptions { embed_images: p.get("embedImages").and_then(Value::as_bool).unwrap_or(true) };
    let (boxed, warnings) = with_recorded_boxes(&st.doc);
    let bytes = pagenor_idml::export_idml_with(&boxed, &opts);
    match str_param(p, "path") {
        Some(path) => {
            #[cfg(not(target_arch = "wasm32"))]
            let _ = crate::disk_version::write(st, path, &bytes)?;
            Ok(json!({"path": path, "bytes": bytes.len(),"warnings":warnings}))
        }
        None => Ok(json!({"base64": base64_encode(&bytes), "bytes": bytes.len(),"warnings":warnings})),
    }
}

/// Give legacy crops a recorded user-space box in a private export view, retaining source data.
pub(crate) fn with_recorded_boxes(d: &Document) -> (std::borrow::Cow<'_, Document>, Vec<String>) {
    use pagenor_doc::PdfCrop;
    let used = d.used_assets();
    let mut boxes = Vec::new();
    let mut warnings = Vec::new();
    for a in d.assets.values().filter(|a| {
        used.contains(&a.id)
            && a.mime == "application/pdf"
            && matches!(a.pdf_crop, PdfCrop::ContentVisible | PdfCrop::ContentAll)
            && a.pdf_recorded_box.is_none()
    }) {
        let found = pagenor_render::shown_box(a).and_then(|shown| pagenor_render::pdf_user_box(&a.data, a.page as usize, shown));
        match found{Some(b)=>boxes.push((a.id,b)),None=>warnings.push(format!("{}: the Bounding Box crop is written with only its size because its PDF could not be read; relink and export again to preserve its recorded position",a.name))}
    }
    if boxes.is_empty() {
        return (std::borrow::Cow::Borrowed(d), warnings);
    }
    let mut out = d.clone();
    for (id, b) in boxes {
        if let Some(a) = out.assets.get_mut(&id) {
            std::sync::Arc::make_mut(a).pdf_recorded_box = Some(b);
        }
    }
    (std::borrow::Cow::Owned(out), warnings)
}

/// Import IDML bytes; `dir` is the folder the package came from (for relative link lookup).
pub fn import(bytes: &[u8], dir: Option<&std::path::Path>) -> Result<Document> {
    import_report(bytes, dir).map(|(document, _)| document)
}

/// [`import`], with the problems that did not stop it (parts missing from the package, …).
pub fn import_report(bytes: &[u8], dir: Option<&std::path::Path>) -> Result<(Document, Vec<String>)> {
    import_report_targets(bytes, dir).map(|(d, w, _)| (d, w))
}

fn import_report_targets(
    bytes: &[u8],
    dir: Option<&std::path::Path>,
) -> Result<(Document, Vec<String>, std::collections::HashMap<String, pagenor_doc::StoryId>)> {
    import_report_targets_scoped(bytes, dir, 0)
}
fn import_report_targets_scoped(
    bytes: &[u8],
    dir: Option<&std::path::Path>,
    scope: u32,
) -> Result<(Document, Vec<String>, std::collections::HashMap<String, pagenor_doc::StoryId>)> {
    let glyph_fonts = std::cell::RefCell::new(std::collections::HashSet::new());
    let glyph_char = |family: &str, style: &str, gid| {
        if family.len() > 1024 || style.len() > 1024 {
            return None;
        }
        let key = (family.to_lowercase(), style.to_lowercase());
        {
            let mut fonts = glyph_fonts.borrow_mut();
            if !fonts.contains(&key) {
                // A document with many glyph IDs in one face reuses that face; an
                // excessive set of original faces falls back with import warnings.
                if fonts.len() >= 32 {
                    return None;
                }
                fonts.insert(key);
            }
        }
        glyph_char_in(scope, family, style, gid)
    };

    #[cfg(not(target_arch = "wasm32"))]
    let resolved = std::cell::RefCell::new(std::collections::HashMap::new());
    let read = |link: &str| -> Option<Vec<u8>> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (path, data) = read_packaged_link(link, dir)?;
            resolved.borrow_mut().insert(link.to_string(), path);
            Some(data)
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (link, &dir);
            None
        }
    };
    let pagenor_idml::Imported { mut document, warnings, story_ids } =
        pagenor_idml::import_idml_report_with_fonts(bytes, &read, &glyph_char).map_err(|e| EngineError::Other(e.to_string()))?;
    resolve_pdf_crops(&mut document);
    #[cfg(not(target_arch = "wasm32"))]
    let document = {
        let mut document = document;
        for asset in document.assets.values_mut() {
            if let Some(path) = asset.link.as_ref().and_then(|link| resolved.borrow().get(link).cloned()) {
                // Relocated packages must also use the new path for preflight and link updates.
                std::sync::Arc::make_mut(asset).link = Some(path);
            }
        }
        resolve_packaged_links(&mut document, dir);
        document
    };
    Ok((document, warnings, story_ids))
}

/// Placed PDFs read from IDML name their crop (`PDFCrop`): find where each box sits on its page,
/// which the IDML reader can't (it doesn't parse PDFs). The box spans the graphic's
/// `GraphicBounds`; a graphic without bounds takes the box's size. Bounding Box crops render the
/// page to find the box, so they wait for drawing or export ([`pagenor_render::shown_box`],
/// [`with_pdf_boxes`]) unless a graphic needs the box's size now.
pub(crate) fn resolve_pdf_crops(d: &mut Document) {
    use std::collections::{HashMap, HashSet};
    use std::sync::Arc;

    use pagenor_doc::{AssetId, Content, Item, PdfCrop};
    let mut no_bounds: HashSet<AssetId> = HashSet::new();
    for sp in d.spreads.iter().chain(&d.parents) {
        for it in &sp.items {
            it.walk(&mut |i| {
                if let Content::Graphic(g) = &i.content
                    && !(g.size.0 > 0.0 && g.size.1 > 0.0)
                {
                    no_bounds.insert(g.asset);
                }
            });
        }
    }
    let mut sizes: HashMap<AssetId, (f64, f64)> = HashMap::new();
    for a in d.assets.values_mut() {
        if a.pdf_crop == PdfCrop::Crop || a.pdf_box.is_some() || (a.content_box_pending() && !no_bounds.contains(&a.id)) {
            continue;
        }
        let a = Arc::make_mut(a);
        if let Some(size) = super::file::crop_pdf(a) {
            sizes.insert(a.id, size);
        }
    }
    let no_size = |i: &Item| matches!(&i.content, Content::Graphic(g) if !(g.size.0 > 0.0 && g.size.1 > 0.0) && sizes.contains_key(&g.asset));
    fn fix(it: &mut Arc<Item>, sizes: &HashMap<AssetId, (f64, f64)>, no_size: &dyn Fn(&Item) -> bool) {
        let mut any = false;
        it.walk(&mut |i| any |= no_size(i));
        if !any {
            return;
        }
        let it = Arc::make_mut(it);
        if let Content::Graphic(g) = &mut it.content
            && let Some(size) = sizes.get(&g.asset)
            && !(g.size.0 > 0.0 && g.size.1 > 0.0)
        {
            g.size = *size;
        }
        for k in it.children_mut().into_iter().flatten() {
            fix(k, sizes, no_size);
        }
    }
    if sizes.is_empty() {
        return;
    }
    for sp in d.spreads.iter_mut().chain(d.parents.iter_mut()) {
        for it in &mut Arc::make_mut(sp).items {
            fix(it, &sizes, &no_size);
        }
    }
}

/// `d` with the boxes of its Bounding Box crops measured ([`resolve_pdf_crops`] leaves them for
/// later), for writers that don't render: PDF export places the page by the box.
pub(crate) fn with_pdf_boxes(d: &Document) -> std::borrow::Cow<'_, Document> {
    with_pdf_boxes_for(d, None)
}
/// Resolve only the PDF crops a selected-sheet preview already budgeted. Normal
/// exports retain the original all-assets behavior through `with_pdf_boxes`.
pub(crate) fn with_pdf_boxes_for<'a>(
    d: &'a Document,
    only: Option<&std::collections::HashSet<pagenor_doc::AssetId>>,
) -> std::borrow::Cow<'a, Document> {
    with_pdf_boxes_measured(d, only, &pagenor_render::shown_box)
}
fn with_pdf_boxes_measured<'a>(
    d: &'a Document,
    only: Option<&std::collections::HashSet<pagenor_doc::AssetId>>,
    measure: &dyn Fn(&pagenor_doc::Asset) -> Option<[f64; 4]>,
) -> std::borrow::Cow<'a, Document> {
    let wanted = |a: &pagenor_doc::Asset| a.content_box_pending() && only.is_none_or(|ids| ids.contains(&a.id));
    if !d.assets.values().any(|a| wanted(a)) {
        return std::borrow::Cow::Borrowed(d);
    }
    let mut out = d.clone();
    for asset in out.assets.values_mut() {
        if wanted(asset) {
            std::sync::Arc::make_mut(asset).pdf_box = measure(asset);
        }
    }
    std::borrow::Cow::Owned(out)
}

#[cfg(not(target_arch = "wasm32"))]
const MAX_LINK_PATH_BYTES: usize = 128 * 1024;

#[cfg(not(target_arch = "wasm32"))]
fn packaged_link_candidates(link: &str, dir: Option<&std::path::Path>) -> Vec<std::path::PathBuf> {
    // Enough for a maximum-length Windows path even with four-byte UTF-8 characters.
    // Bound splitting/allocation for link strings supplied by imported documents.
    if link.len() > MAX_LINK_PATH_BYTES {
        return Vec::new();
    }
    let mut candidates = vec![std::path::PathBuf::from(link)];
    if let Some(dir) = dir {
        // IDML may retain Windows paths even when the package is opened on another platform.
        let parts: Vec<&str> = link.split(['/', '\\']).filter(|part| !part.is_empty()).collect();
        let safe_part = |part: &&str| *part != "." && *part != ".." && !part.contains(':');
        if !link.starts_with(['/', '\\']) && parts.iter().all(safe_part) {
            candidates.push(dir.join(parts.iter().collect::<std::path::PathBuf>()));
        }
        // Packagers can keep subfolders under Links (for example, Links/illustrations/logo.ai).
        // Preserve that suffix instead of flattening every resource to its basename.
        if let Some(index) = parts.iter().rposition(|part| part.eq_ignore_ascii_case("Links")) {
            let suffix = &parts[index + 1..];
            if !suffix.is_empty() && suffix.iter().all(safe_part) {
                candidates.push(dir.join("Links").join(suffix.iter().collect::<std::path::PathBuf>()));
            }
        }
        for start in parts.len().saturating_sub(8)..parts.len().saturating_sub(1) {
            if let Some(suffix) = parts.get(start..).filter(|parts| parts.iter().all(safe_part)) {
                candidates.push(dir.join(suffix.iter().collect::<std::path::PathBuf>()));
            }
        }
        if let Some(name) = parts.last().filter(|part| safe_part(part)) {
            candidates.push(dir.join(name));
            candidates.push(dir.join("Links").join(name));
        }
    }
    candidates
}

/// Embedded images do not call the IDML resource loader. Rebind their missing links
/// beside the opened document too, without replacing their embedded image bytes.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn resolve_packaged_links(document: &mut Document, dir: Option<&std::path::Path>) {
    let Some(dir) = dir else { return };
    for asset in document.assets.values_mut() {
        let Some(link) = asset.link.as_deref() else { continue };
        if link.len() > MAX_LINK_PATH_BYTES || std::path::Path::new(link).is_file() {
            continue;
        }
        let Some(path) = packaged_link_candidates(link, Some(dir)).into_iter().find(|p| p.is_file()) else { continue };
        // Preserve ordinary Windows paths rather than canonicalizing to a verbatim URI.
        let path = std::path::absolute(&path).unwrap_or(path);
        std::sync::Arc::make_mut(asset).link = Some(path.to_string_lossy().into_owned());
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn read_packaged_link(link: &str, dir: Option<&std::path::Path>) -> Option<(String, Vec<u8>)> {
    for path in packaged_link_candidates(link, dir) {
        if let Ok(bytes) = super::file::read_asset_file(&path.to_string_lossy(), super::file::MAX_ASSET_FILE_BYTES) {
            // Keep ordinary Windows drive/UNC syntax for IDML URI export; canonicalize
            // would introduce a verbatim prefix that is not an IDML file URI.
            let path = std::path::absolute(&path).unwrap_or(path);
            return Some((path.to_string_lossy().into_owned(), bytes));
        }
    }
    None
}

pub(crate) const INDD_WARNING: &str = "INDD import supports a subset. Check the layout before saving: threading, frame insets/baselines, master items, tables, tracking/kerning, effects, wrap and corner options are not fully imported. Use an IDML export from the source application for broader compatibility.";

pub(crate) fn open_idml(s: &mut Session, p: &Value) -> Result<Value> {
    let (bytes, dir, name) = if let Some(b) = str_param(p, "base64") {
        if b.len() > (super::file::MAX_ASSET_FILE_BYTES as usize).div_ceil(3).saturating_mul(4) {
            return Err(bad("file.openIdml", "input exceeds 256 MiB"));
        }
        (base64_decode(b), None, str_param(p, "name").map(|n| n.trim_end_matches(".idml").trim_end_matches(".indd").to_string()))
    } else if let Some(path) = str_param(p, "path") {
        #[cfg(not(target_arch = "wasm32"))]
        let b = super::file::read_asset_file(
            path,
            p.get("maxBytes").and_then(Value::as_u64).unwrap_or(super::file::MAX_ASSET_FILE_BYTES).min(super::file::MAX_ASSET_FILE_BYTES),
        )?;
        #[cfg(target_arch = "wasm32")]
        let b: Vec<u8> = Vec::new();
        let pp = std::path::Path::new(path);
        (b, pp.parent().map(|d| d.to_path_buf()), pp.file_stem().map(|n| n.to_string_lossy().to_string()))
    } else {
        return Err(bad("file.openIdml", "missing `path` or `base64`"));
    };
    let indd = pagenor_indd::is_indd(&bytes);
    // InDesign documents are converted to an IDML package first.
    let bytes = if pagenor_indd::is_indd(&bytes) {
        let title = name.as_deref().map(|n| format!("{n}.indd")).unwrap_or_else(|| "document.indd".into());
        pagenor_indd::to_idml_named(&bytes, &title).map_err(|e| EngineError::Other(e.to_string()))?
    } else {
        bytes
    };
    // The exact bullet font must be available while parsing paragraph styles.
    // Keep the guard alive through parsing, then transfer it to the opened document.
    let mut font_document = Document::new(&Default::default());
    let (fonts, faces, font_warnings) = match str_param(p, "path").filter(|_| str_param(p, "base64").is_none()) {
        Some(path) => super::file::load_document_fonts(&mut font_document, path),
        None => (None, 0, Vec::new()),
    };
    let (mut d, mut warnings, story_ids) = import_report_targets_scoped(&bytes, dir.as_deref(), font_document.font_scope)?;
    d.font_scope = font_document.font_scope;
    if let Some(n) = name {
        d.title = n;
    }
    warnings.extend(font_warnings);
    let warning_items: Vec<_> = warnings.iter().map(|w| warning_item(&d, &story_ids, w, indd).map(|id| id.0)).collect();
    // Never save over the .idml with the native format: the document starts unsaved.
    let mut st = DocState::new(d, None);
    st.fonts = fonts;
    let i = s.add_document(st);
    Ok(
        json!({"index": i, "documentFonts": faces, "warnings": warnings, "warningItems":warning_items, "importWarnings": if indd { vec![INDD_WARNING] } else { Vec::<&str>::new() }}),
    )
}

fn warning_item(
    d: &Document,
    ids: &std::collections::HashMap<String, pagenor_doc::StoryId>,
    warning: &str,
    indd: bool,
) -> Option<pagenor_doc::ItemId> {
    let name = warning.strip_prefix("story ")?.split([':', ' ']).next()?;
    let source = if indd { name.parse::<u32>().map(|id| format!("u{id}")).unwrap_or_else(|_| name.into()) } else { name.into() };
    let frame = d.story(*ids.get(&source)?)?.frames.first().copied()?;
    d.item(frame).map(|_| frame)
}

/// Glyph IDs are font-specific. The system scope excludes unrelated open-document fonts.
fn glyph_char_in(scope: u32, family: &str, style: &str, gid: u32) -> Option<char> {
    if family.len() > 1024 || style.len() > 1024 || gid == 0 || gid >= 65536 {
        return None;
    }
    let fonts = pagenor_fonts::FontDb::global().scoped(scope);
    if !style.is_empty() {
        return fonts.exact_face(family, style)?.char_for_glyph(gid);
    }
    let styles = fonts.styles(family);
    if styles.len() > 4 {
        return None;
    }
    let mut found = None;
    for style in styles {
        let c = fonts.exact_face(family, &style)?.char_for_glyph(gid)?;
        if found.is_some_and(|old| old != c) {
            return None;
        }
        found = Some(c);
    }
    found
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[test]
    fn review31_warning_navigation_uses_imported_story_identity() {
        let mut session = Session::new();
        session.execute("file.new", &json!({})).unwrap();
        session.execute("frame.create", &json!({"rect":[36,36,300,200],"content":"text","text":"తెలుగు"})).unwrap();
        let idml = pagenor_idml::export_idml(&session.doc().unwrap().doc);
        let (doc, _, ids) = import_report_targets(&idml, None).unwrap();
        for (name, sid) in &ids {
            if let Some(frame) = doc.story(*sid).and_then(|s| s.frames.first()).copied() {
                assert_eq!(warning_item(&doc, &ids, &format!("story {name}: warning"), false), Some(frame));
            }
        }
        assert_eq!(warning_item(&doc, &ids, "story missing: warning", false), None);
        assert_eq!(warning_item(&doc, &ids, "Missing package file", false), None);
    }

    fn linked_idml(link: &str, embed_images: bool) -> Result<(Vec<u8>, Vec<u8>)> {
        let png = pagenor_render::Rendered { width: 2, height: 2, pixels: vec![255; 16] }.to_png();
        let mut session = Session::new();
        session.execute("file.new", &json!({}))?;
        session.execute("file.place", &json!({"base64": base64_encode(&png), "name": "logo.png"}))?;
        session.edit(|doc, _| {
            let asset = doc.assets.values_mut().next().ok_or_else(|| bad("fixture", "missing graphic"))?;
            Arc::make_mut(asset).link = Some(link.into());
            Ok(Value::Null)
        })?;
        let bytes = pagenor_idml::export_idml_with(&session.doc()?.doc, &pagenor_idml::ExportOptions { embed_images });
        Ok((bytes, png))
    }

    #[test]
    fn opens_nested_packaged_links_from_a_different_computer() {
        let dir = std::env::temp_dir().join(format!("dc-idml-nested-links-{}", std::process::id()));
        let path = dir.join("Links").join("illustrations").join("logo.png");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let (idml, png) = linked_idml("C:\\original-computer\\project\\Links\\illustrations\\logo.png", false).unwrap();
        std::fs::write(&path, &png).unwrap();
        std::fs::write(dir.join("logo.png"), b"a different file with the same basename").unwrap();

        let doc = import(&idml, Some(&dir)).unwrap();
        let asset = doc.assets.values().next().unwrap();
        assert_eq!(*asset.data, png, "the packaged graphic must render even when its author-machine path no longer exists");
        let resolved = std::path::absolute(&path).unwrap();
        assert_eq!(asset.link.as_deref(), resolved.to_str(), "remember the resolved link so update and preflight use the packaged file");
        assert_eq!(super::super::links::status(asset), "ok");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn remembers_flat_packaged_link_location() {
        let dir = std::env::temp_dir().join(format!("dc-idml-flat-links-{}", std::process::id()));
        let path = dir.join("Links").join("logo.png");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let (idml, png) = linked_idml("/original-computer/project/logo.png", false).unwrap();
        std::fs::write(&path, &png).unwrap();

        let doc = import(&idml, Some(&dir)).unwrap();
        let asset = doc.assets.values().next().unwrap();
        assert_eq!(*asset.data, png);
        assert_eq!(asset.link.as_deref(), std::path::absolute(&path).unwrap().to_str());
        assert_eq!(super::super::links::status(asset), "ok");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn embedded_link_resolution_preserves_originals_and_image_bytes() {
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("pagenor-embedded-links-{}-{nonce}", std::process::id()));
        let original = dir.join("original").join("logo.png");
        let package = dir.join("package");
        let copy = package.join("Links").join("logo.png");
        std::fs::create_dir_all(original.parent().unwrap()).unwrap();
        std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
        let (idml, png) = linked_idml(original.to_str().unwrap(), true).unwrap();
        std::fs::write(&original, b"modified original").unwrap();
        std::fs::write(&copy, &png).unwrap();
        let doc = import(&idml, Some(&package)).unwrap();
        let asset = doc.assets.values().next().unwrap();
        assert_eq!(std::path::Path::new(asset.link.as_deref().unwrap()), original.as_path(), "an existing original stays authoritative");
        assert_eq!(*asset.data, png);
        assert_eq!(super::super::links::status(asset), "modified");

        std::fs::remove_file(&original).unwrap();
        std::fs::write(&copy, b"modified packaged copy").unwrap();
        let doc = import(&idml, Some(&package)).unwrap();
        let asset = doc.assets.values().next().unwrap();
        assert_eq!(asset.link.as_deref(), copy.to_str());
        assert_eq!(*asset.data, png, "rebinding must not replace embedded pixels");
        assert_eq!(super::super::links::status(asset), "modified");

        std::fs::remove_file(&copy).unwrap();
        for folder in [Some(package.as_path()), None] {
            let doc = import(&idml, folder).unwrap();
            let asset = doc.assets.values().next().unwrap();
            assert_eq!(std::path::Path::new(asset.link.as_deref().unwrap()), original.as_path(), "keep a missing link when there is no candidate");
            assert_eq!(*asset.data, png);
            assert_eq!(super::super::links::status(asset), "missing");
        }
        let oversized = "a/".repeat(MAX_LINK_PATH_BYTES);
        assert!(packaged_link_candidates(&oversized, Some(&package)).is_empty());
        let mut doc = import(&idml, None).unwrap();
        Arc::make_mut(doc.assets.values_mut().next().unwrap()).link = Some(oversized.clone());
        resolve_packaged_links(&mut doc, Some(&package));
        let asset = doc.assets.values().next().unwrap();
        assert_eq!(asset.link.as_deref(), Some(oversized.as_str()));
        assert_eq!(*asset.data, png);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn opens_links_from_a_subfolder_beside_the_package() {
        let dir = std::env::temp_dir().join(format!("pagenor-idml-subfolder-links-{}", std::process::id()));
        let path = dir.join("images").join("logo.png");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        // The author's absolute `/images/…` does not exist here; `images/` beside the .idml does.
        let (idml, png) = linked_idml("/images/logo.png", false).unwrap();
        std::fs::write(&path, &png).unwrap();

        let doc = import(&idml, Some(&dir)).unwrap();
        let asset = doc.assets.values().next().unwrap();
        assert_eq!(*asset.data, png);
        assert_eq!(asset.link.as_deref(), std::path::absolute(&path).unwrap().to_str());
        assert_eq!(super::super::links::status(asset), "ok");
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod recorded_crop_tests;

#[cfg(test)]
mod selected_pdf_crop_regressions {
    use super::*;
    use std::sync::Arc;
    #[test]
    fn selected_preview_crops_never_measure_unselected_pdfs_or_mutate_source_assets() {
        let mut doc = Document::new(&Default::default());
        let first = pagenor_doc::AssetId(doc.alloc());
        let second = pagenor_doc::AssetId(doc.alloc());
        for id in [first, second] {
            doc.assets.insert(
                id,
                Arc::new(pagenor_doc::Asset {
                    id,
                    mime: "application/pdf".into(),
                    pdf_crop: pagenor_doc::PdfCrop::ContentVisible,
                    ..Default::default()
                }),
            );
        }
        let seen = std::cell::RefCell::new(Vec::new());
        let measure = |asset: &pagenor_doc::Asset| {
            seen.borrow_mut().push(asset.id);
            Some([0., 0., 30., 40.])
        };
        let chosen = std::collections::HashSet::from([first]);
        let selected = with_pdf_boxes_measured(&doc, Some(&chosen), &measure);
        assert_eq!(*seen.borrow(), [first]);
        assert_eq!(selected.assets[&first].pdf_box, Some([0., 0., 30., 40.]));
        assert!(selected.assets[&second].content_box_pending());
        assert!(doc.assets.values().all(|asset| asset.content_box_pending()));
        let empty = std::collections::HashSet::new();
        assert!(matches!(with_pdf_boxes_measured(&doc, Some(&empty), &measure), std::borrow::Cow::Borrowed(_)));
        seen.borrow_mut().clear();
        let all = with_pdf_boxes_measured(&doc, None, &measure);
        assert_eq!(seen.borrow().len(), 2);
        assert!(all.assets.values().all(|asset| asset.pdf_box.is_some()));
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod packaged_bullet_regressions {
    use super::*;
    use std::io::{Read, Write};
    #[test]
    fn packaged_original_font_is_available_during_bullet_resolution_and_stays_document_local() {
        let dir = tempfile::tempdir().unwrap();
        let font_dir = dir.path().join("Document Fonts");
        std::fs::create_dir(&font_dir).unwrap();
        let family = "Pagenor Packaged Bullet Original";
        let bytes = pagenor_fonts::testing::font_mapping(family, &[('\u{F041}', 'X')]).unwrap();
        // Read the glyph from a temporary document scope, then remove that scope.
        std::fs::write(font_dir.join("original.ttf"), &bytes).unwrap();
        let db = pagenor_fonts::FontDb::global();
        let before = db.load_document_fonts(&font_dir);
        assert_ne!(before.scope, 0);
        let gid = db.scoped(before.scope).exact_face(family, "Regular").unwrap().glyph_for('\u{F041}');
        db.close_scope(before.scope);
        assert!(db.scoped(0).exact_face(family, "Regular").is_none());
        let mut source = Session::new();
        source.execute("file.new", &json!({})).unwrap();
        source.execute("frame.create", &json!({"rect":[36,36,300,300],"content":"text","text":"Original body"})).unwrap();
        let original = pagenor_idml::export_idml(&source.doc().unwrap().doc);
        let mut input = zip::ZipArchive::new(std::io::Cursor::new(original)).unwrap();
        let mut output = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for i in 0..input.len() {
            let mut part = input.by_index(i).unwrap();
            let name = part.name().to_owned();
            let mut content = String::new();
            part.read_to_string(&mut content).unwrap();
            if name == "Resources/Styles.xml" {
                let bullet = format!(
                    r#"<ParagraphStyle Self="ParagraphStyle/OriginalBullet" Name="OriginalBullet" BulletsAndNumberingListType="BulletList"><Properties><BulletChar BulletCharacterType="GlyphWithFont" BulletCharacterValue="{gid}"/><BulletsFont type="string">{family}</BulletsFont><BulletsFontStyle type="string">Regular</BulletsFontStyle></Properties></ParagraphStyle></RootParagraphStyleGroup>"#
                );
                content = content.replace("</RootParagraphStyleGroup>", &bullet);
            }
            output.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            output.write_all(content.as_bytes()).unwrap();
        }
        let path = dir.path().join("bullet.idml");
        std::fs::write(&path, output.finish().unwrap().into_inner()).unwrap();
        let mut session = Session::new();
        let report = session.execute("file.openIdml", &json!({"path":path})).unwrap();
        assert!(report["documentFonts"].as_u64().unwrap() > 0);
        let d = &session.doc().unwrap().doc;
        assert_ne!(d.font_scope, 0);
        let (props, _) = d.styles.resolve_para_style("OriginalBullet");
        assert_eq!(props.bullet_char, "\u{F041}");
        assert_eq!(props.bullet_font, family);
        assert!(report["warnings"].as_array().unwrap().iter().all(|w| !w.as_str().unwrap().contains("bullet glyph")));
        assert!(d.stories.values().any(|s| s.text == "Original body"));
        assert!(db.scoped(0).exact_face(family, "Regular").is_none());
        let scope = d.font_scope;
        drop(session);
        assert!(db.scoped(scope).exact_face(family, "Regular").is_none());
    }
}
