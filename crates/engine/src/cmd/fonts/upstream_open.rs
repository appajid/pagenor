use super::*;
fn source(family: &str) -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({})).unwrap();
    let f = s.execute("frame.create", &json!({"rect":[36,36,300,300],"content":"text","text":"A"})).unwrap();
    let sid = pagenor_doc::StoryId(f["story"].as_u64().unwrap());
    Arc::make_mut(&mut s.doc_mut().unwrap().doc).story_mut(sid).unwrap().format_chars(0..1, |f| {
        f.over.font_family = Some(family.into());
        f.over.font_style = Some("Regular".into());
    });
    s
}
#[test]
fn missing_family_and_legacy_style_are_reported_on_all_three_open_paths() {
    for family in ["Pagenor Missing 3020", "Source Serif 4 Semibold"] {
        let s = source(family);
        let dir = tempfile::tempdir().unwrap();
        let native = dir.path().join("Open.pgnr");
        let idml = dir.path().join("Open.idml");
        let doc = &s.doc().unwrap().doc;
        let bytes = pagenor_format::save(doc).unwrap();
        std::fs::write(&native, &bytes).unwrap();
        std::fs::write(&idml, pagenor_idml::export_idml(doc)).unwrap();
        for (id, params) in [
            ("file.open", json!({"path":native})),
            ("file.openIdml", json!({"path":idml})),
            ("file.openBytes", json!({"name":"Open.pgnr","base64":super::super::file::base64_encode(&bytes)})),
        ] {
            let mut opened = Session::new();
            let r = opened.execute(id, &params).unwrap();
            assert_eq!(r["missingFonts"].as_array().unwrap().len(), 1, "{id}: {r}");
            assert_eq!(r["missingFonts"][0]["family"], family, "{id}: {r}");
            assert_eq!(r["missingFonts"][0]["characters"], 1);
            assert_eq!(r["missingFonts"][0]["styleMissing"], family == "Source Serif 4 Semibold");
            assert_eq!(r["missingFonts"][0]["missing"], family != "Source Serif 4 Semibold");
            assert!(r["missingFonts"][0]["replacementFamily"].is_string());
            assert!(r["warnings"].as_array().unwrap().iter().any(|w| w.as_str().is_some_and(|w| w.contains(family))));
            assert_eq!(opened.doc().unwrap().doc.stories.values().next().unwrap().text, "A");
        }
    }
}
#[test]
fn packaged_fonts_are_checked_after_loading_and_known_fonts_add_no_warning() {
    let family = "Pagenor Packaged Open 3020";
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Packaged.pgnr");
    std::fs::write(&path, pagenor_format::save(&source(family).doc().unwrap().doc).unwrap()).unwrap();
    let mut s = Session::new();
    assert_eq!(s.execute("file.open", &json!({"path":path})).unwrap()["missingFonts"].as_array().unwrap().len(), 1);
    let folder = dir.path().join(pagenor_fonts::DOCUMENT_FONTS_FOLDER);
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("font.ttf"), pagenor_fonts::testing::font_with(family, &['A']).unwrap()).unwrap();
    let r = s.execute("file.open", &json!({"path":path})).unwrap();
    assert_eq!(r["missingFonts"], json!([]));
    assert_eq!(r["warnings"], json!([]));
    assert_ne!(s.doc().unwrap().doc.font_scope, 0);
    let known = source("Source Serif 4");
    let bytes = pagenor_format::save(&known.doc().unwrap().doc).unwrap();
    let r = s.execute("file.openBytes", &json!({"name":"Known.pgnr","base64":super::super::file::base64_encode(&bytes)})).unwrap();
    assert_eq!(r["missingFonts"], json!([]));
    assert!(r["warnings"].is_null());
}
#[test]
fn font_warning_names_six_but_retains_complete_inventory_and_existing_warnings() {
    let mut s = source("Pagenor Missing 0");
    let d = Arc::make_mut(&mut s.doc_mut().unwrap().doc);
    let sid = *d.stories.keys().next().unwrap();
    let st = d.story_mut(sid).unwrap();
    st.insert(1, "BCDEFGH");
    for i in 0..8 {
        st.format_chars(i..i + 1, |f| f.over.font_family = Some(format!("Pagenor Missing {i}")));
    }
    let mut r = json!({"warnings":["Earlier import warning"]});
    add_open_warnings(d, &mut r);
    assert_eq!(r["missingFonts"].as_array().unwrap().len(), 8);
    assert_eq!(r["warnings"][0], "Earlier import warning");
    assert!(r["warnings"][1].as_str().unwrap().contains("and 2 more"));
    assert!(!r["warnings"][1].as_str().unwrap().contains("Missing 7"));
    let original = r.clone();
    add_open_warnings(d, &mut r);
    assert_eq!(r, original);
}
