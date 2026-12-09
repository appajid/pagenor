//! Book PDF options are mapped to chapter-local page positions without editing the session.
use super::*;

const ID: &str = "book.exportPdf";
const KEYS: &[&str] = &[
    "path",
    "pages",
    "flatten",
    "spreads",
    "fullScreen",
    "bookmarksPanel",
    "pageLayout",
    "view",
    "advanceSeconds",
    "bleed",
    "marks",
    "standard",
    "compressImages",
    "tagged",
    "media",
    "title",
    "author",
];

fn validate_keys(p: &Value) -> Result<()> {
    let map = p.as_object().ok_or_else(|| bad(ID, "parameters must be an object"))?;
    for key in map.keys() {
        if !KEYS.contains(&key.as_str()) {
            return Err(bad(ID, format!("unknown option `{key}`")));
        }
    }
    Ok(())
}
fn refuse_unmergeable(p: &Value) -> Result<()> {
    let on = |k: &str| p.get(k).and_then(Value::as_bool) == Some(true);
    let given = |k: &str| p.get(k).is_some_and(|v| !v.is_null());
    let standard = str_param(p, "standard").and_then(pagenor_pdf::Standard::parse).unwrap_or_default();
    let lost = [
        ("standard", standard != pagenor_pdf::Standard::None),
        ("tagged", on("tagged")),
        ("media", on("media")),
        ("author", given("author")),
        ("view", given("view")),
        ("pageLayout", given("pageLayout")),
        ("fullScreen", on("fullScreen")),
        ("bookmarksPanel", on("bookmarksPanel")),
        ("advanceSeconds", p.get("advanceSeconds").and_then(Value::as_f64).is_some_and(|n| n > 0.0)),
    ];
    if let Some((name, _)) = lost.iter().find(|l| l.1) {
        return Err(bad(ID, format!("`{name}` isn't supported when pages of several chapters are merged")));
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn export(s: &Session, p: &Value) -> Result<(Vec<u8>, usize, Vec<String>)> {
    validate_keys(p)?;
    let b = s.book.as_ref().ok_or_else(no_book)?;
    if b.documents.is_empty() || b.documents.len() > 4096 {
        return Err(bad(ID, "a book requires 1–4096 chapters"));
    }
    super::toc::verify_export(s)?;
    let mut seen = std::collections::HashSet::new();
    let mut counts = Vec::new();
    let mut input_bytes = 0u64;
    for path in &b.documents {
        if !seen.insert(document_path(path)) {
            return Err(bad(ID, "duplicate book chapter"));
        }
        input_bytes = input_bytes.saturating_add(std::fs::metadata(path).map_err(|e| bad(ID, format!("{path}: {e}")))?.len());
        if input_bytes > 128 << 20 {
            return Err(bad(ID, "book inputs exceed 128 MiB"));
        }
        if s.documents().iter().any(|st| {
            st.path.as_deref().is_some_and(|p| document_path(p) == document_path(path))
                && (st.is_dirty() || st.interaction.is_some() || st.preview_stash.is_some())
        }) {
            return Err(bad(ID, format!("save or finish editing the open chapter first: {path}")));
        }
        counts.push(load(path)?.page_count());
    }
    let total = counts.iter().try_fold(0usize, |sum, n| sum.checked_add(*n)).ok_or_else(|| bad(ID, "too many pages"))?;
    let opts = super::super::export::options(p, total)?;
    let mut parts: Vec<(usize, Option<Vec<usize>>)> = Vec::new();
    if let Some(pages) = opts.pages {
        for page in pages {
            let mut local = page;
            let chapter = counts
                .iter()
                .position(|n| {
                    if local < *n {
                        true
                    } else {
                        local -= n;
                        false
                    }
                })
                .ok_or_else(|| bad(ID, "invalid book page"))?;
            match parts.last_mut() {
                Some((last, Some(indices))) if *last == chapter => indices.push(local + 1),
                Some((last, _)) if *last > chapter => return Err(bad(ID, "`pages`: chapters cannot be exported out of book order")),
                _ => parts.push((chapter, Some(vec![local + 1]))),
            }
        }
    } else {
        parts.extend((0..counts.len()).map(|i| (i, None)));
    }
    let merge = parts.len() > 1;
    if merge {
        refuse_unmergeable(p)?;
    }
    let mut warnings = Vec::new();
    let mut files = Vec::new();
    let mut output_bytes = 0usize;
    for (i, pages) in parts {
        let path = b.documents.get(i).ok_or_else(|| bad(ID, "chapter missing"))?;
        let mut d = load(path)?;
        if d.page_count() != counts.get(i).copied().unwrap_or(0) {
            return Err(bad(ID, format!("chapter changed during export; retry: {path}")));
        }
        let (fonts, _, font_warnings) = super::super::file::load_document_fonts(&mut d, path);
        warnings.extend(font_warnings.into_iter().map(|w| format!("{path}: {w}")));
        let transitions = d.spreads.iter().any(|sp| sp.pages.iter().any(|pg| pg.transition.is_some()));
        let mut worker = Session::new();
        let mut state = crate::DocState::new(d, Some(path.clone()));
        state.fonts = fonts;
        worker.add_document(state);
        let mut params = p.clone();
        if let Some(pages) = pages {
            params["pages"] = json!(pages);
        } else if let Some(m) = params.as_object_mut() {
            m.remove("pages");
        }
        if let Some(m) = params.as_object_mut() {
            m.remove("path");
        }
        let r = super::super::export::pdf_export_report(&worker, &params, &mut |_| true)?;
        warnings.extend(r.warnings.into_iter().map(|w| format!("{path}: {w}")));
        if merge && transitions {
            warnings.push(format!("{path}: page transitions are lost when chapters are merged"));
        }
        output_bytes = output_bytes.saturating_add(r.bytes.len());
        if output_bytes > 512 << 20 {
            return Err(bad(ID, "book PDF parts exceed 512 MiB"));
        }
        files.push((r.bytes, r.pages));
    }
    if !merge && let Some((bytes, pages)) = files.pop() {
        return Ok((bytes, pages, warnings));
    }
    let files: Vec<_> = files
        .into_iter()
        .map(|(bytes, _)| {
            let sizes = pagenor_render::pdf_page_sizes(&bytes)
                .ok_or_else(|| bad(ID, "invalid exported PDF"))?
                .into_iter()
                .map(|(w, h)| (w as f32, h as f32))
                .collect::<Vec<_>>();
            Ok((bytes, sizes))
        })
        .collect::<Result<_>>()?;
    let pages = files.iter().map(|(_, sizes)| sizes.len()).sum();
    let bytes = pagenor_pdf::merge_pdfs(&files, str_param(p, "title")).map_err(|e| EngineError::Other(e.to_string()))?;
    Ok((bytes, pages, warnings))
}
#[cfg(target_arch = "wasm32")]
pub(super) fn export(_: &Session, p: &Value) -> Result<(Vec<u8>, usize, Vec<String>)> {
    validate_keys(p)?;
    refuse_unmergeable(p)?;
    Err(bad(ID, "books require a native file system"))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    #[allow(clippy::unwrap_used)]
    fn fixture() -> (tempfile::TempDir, Session, Vec<String>) {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Session::new();
        let mut paths = Vec::new();
        for (title, height) in [("First", 200), ("Second", 300)] {
            let path = dir.path().join(format!("{title}.pgnr")).to_string_lossy().to_string();
            s.execute("file.new", &json!({"title":title,"pages":2,"width":200,"height":height,"facingPages":false,"bleed":9})).unwrap();
            s.execute("frame.create", &json!({"rect":[20,20,30,30],"content":"text","text":format!("{title} overflow. ").repeat(100)})).unwrap();
            s.execute("file.saveAs", &json!({"path":path})).unwrap();
            s.execute("file.close", &json!({})).unwrap();
            paths.push(path);
        }
        s.execute("book.new", &json!({"path":dir.path().join("Book.pbook")})).unwrap();
        for path in &paths {
            s.execute("book.add", &json!({"path":path})).unwrap();
        }
        (dir, s, paths)
    }
    #[test]
    fn book_range_uses_global_positions_and_retains_marks_bleed_and_source_files() {
        let (_dir, mut s, paths) = fixture();
        let before: Vec<_> = paths.iter().map(|p| std::fs::read(p).unwrap()).collect();
        s.execute("file.new", &json!({"title":"Unrelated open work"})).unwrap();
        let doc = s.doc().unwrap().doc.clone();
        let uid = s.doc().unwrap().uid;
        let p = json!({"pages":"2-3","marks":{"crop":true,"weight":0.5,"offset":8},"bleed":true,"compressImages":true,"title":"Collected"});
        let r = s.execute("book.exportPdf", &p).unwrap();
        assert_eq!(r["pages"], 2);
        let bytes = super::super::super::file::base64_decode(r["base64"].as_str().unwrap());
        assert_eq!(pagenor_render::pdf_page_count(&bytes), Some(2));
        for (i, height) in [200.0, 300.0].into_iter().enumerate() {
            let (_, trim) = pagenor_render::pdf_crop_box(&bytes, i, pagenor_doc::PdfCrop::Trim).unwrap();
            assert!((trim.0 - 200.0).abs() < 0.01);
            assert!((trim.1 - height).abs() < 0.01);
            let (_, bleed) = pagenor_render::pdf_crop_box(&bytes, i, pagenor_doc::PdfCrop::Bleed).unwrap();
            assert!((bleed.0 - 218.0).abs() < 0.01);
            assert!((bleed.1 - height - 18.0).abs() < 0.01);
        }
        assert_eq!(s.doc().unwrap().uid, uid);
        assert!(std::sync::Arc::ptr_eq(&doc, &s.doc().unwrap().doc));
        for (path, old) in paths.iter().zip(before) {
            assert_eq!(std::fs::read(path).unwrap(), old);
        }
        assert!(
            r["warnings"].as_array().unwrap().iter().any(|w| w.as_str().unwrap().contains("Second.pgnr")),
            "selected Second page contains overset text"
        );
    }
    #[test]
    fn single_contributing_chapter_keeps_pdf_structure_and_warnings() {
        let (_dir, mut s, paths) = fixture();
        let p = json!({"pages":"3-4","tagged":true,"standard":"a2b","author":"Pagenor test","view":"fitWidth"});
        let (bytes, pages, warnings) = export(&s, &p).unwrap();
        assert_eq!(pages, 2);
        assert!(!warnings.is_empty());
        s.execute("file.open", &json!({"path":paths[1]})).unwrap();
        let mut local = p;
        local["pages"] = json!("1-2");
        let expected = super::super::super::export::pdf_export_report(&s, &local, &mut |_| true).unwrap();
        let syntax = String::from_utf8_lossy(&bytes);
        for key in ["/StructTreeRoot", "/OutputIntents", "/OpenAction", "/Author"] {
            assert!(syntax.contains(key), "single chapter must retain {key}");
        }
        let actual = pagenor_render::render_pdf_page(&bytes, 0, 120).unwrap();
        let expected = pagenor_render::render_pdf_page(&expected.bytes, 0, 120).unwrap();
        assert_eq!(actual.data(), expected.data(), "chapter artwork stays unchanged; timestamps may differ");
    }
    #[test]
    fn chapter_font_scopes_with_identical_family_names_do_not_leak_or_cross_substitute() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Session::new();
        let family = "Pagenor Book Private Face 3739";
        let db = pagenor_fonts::FontDb::global();
        let mut paths = Vec::new();
        assert!(!db.has_family(family));
        for c in ['A', 'B'] {
            let folder = dir.path().join(c.to_string());
            std::fs::create_dir(&folder).unwrap();
            let fonts = folder.join(pagenor_fonts::DOCUMENT_FONTS_FOLDER);
            std::fs::create_dir(&fonts).unwrap();
            std::fs::write(fonts.join("private.ttf"), pagenor_fonts::testing::font_with(family, &[c]).unwrap()).unwrap();
            let path = folder.join("Chapter.pgnr");
            s.execute("file.new", &json!({"width":100,"height":100,"facingPages":false})).unwrap();
            let frame = s.execute("frame.create", &json!({"rect":[10,10,90,90],"content":"text","text":c.to_string()})).unwrap();
            std::sync::Arc::make_mut(&mut s.doc_mut().unwrap().doc)
                .story_mut(pagenor_doc::StoryId(frame["story"].as_u64().unwrap()))
                .unwrap()
                .format_chars(0..1, |f| f.over.font_family = Some(family.into()));
            s.execute("file.saveAs", &json!({"path":path})).unwrap();
            s.execute("file.close", &json!({})).unwrap();
            paths.push(path);
        }
        s.execute("book.new", &json!({"path":dir.path().join("Private.pbook")})).unwrap();
        for path in &paths {
            s.execute("book.add", &json!({"path":path})).unwrap();
        }
        let (bytes, pages, _) = export(&s, &json!({})).unwrap();
        assert_eq!(pages, 2);
        assert!(!db.has_family(family), "the export worker must close each private scope");
        for (i, path) in paths.iter().enumerate() {
            let mut opened = Session::new();
            opened.execute("file.open", &json!({"path":path})).unwrap();
            let expected = super::super::super::export::pdf_export_report(&opened, &json!({}), &mut |_| true).unwrap();
            let actual = pagenor_render::render_pdf_page(&bytes, i, 100).unwrap();
            let expected = pagenor_render::render_pdf_page(&expected.bytes, 0, 100).unwrap();
            assert_eq!(actual.data(), expected.data(), "chapter {i} must use its own same-named font");
            assert!(actual.data().iter().any(|p| p.a > 0 && p.r < 200 && p.g < 200 && p.b < 200), "fixture must draw ink");
        }
        assert!(!db.has_family(family));
    }
    #[test]
    fn unsupported_or_invalid_book_options_do_not_write() {
        let (dir, mut s, paths) = fixture();
        let output = dir.path().join("Untouched.pdf");
        std::fs::write(&output, b"existing").unwrap();
        for mut p in [
            json!({"standard":"x4"}),
            json!({"tagged":true}),
            json!({"author":"Lost"}),
            json!({"view":"fitPage"}),
            json!({"media":true}),
            json!({"fullScreen":true}),
            json!({"advanceSeconds":2}),
            json!({"unknown":true}),
            json!({"pages":"5"}),
            json!({"pages":[3,1]}),
            json!({"flatten":"bad"}),
            json!({"standard":"invalid"}),
        ] {
            p["path"] = json!(output);
            assert!(s.execute("book.exportPdf", &p).is_err(), "{p}");
            assert_eq!(std::fs::read(&output).unwrap(), b"existing");
        }
        s.execute("file.open", &json!({"path":paths[0]})).unwrap();
        s.execute("frame.create", &json!({"rect":[0,0,20,20]})).unwrap();
        assert!(s.execute("book.exportPdf", &json!({"path":output})).unwrap_err().to_string().contains("save or finish"));
        assert_eq!(std::fs::read(output).unwrap(), b"existing");
    }
}
