use super::*;
use pagenor_doc::geom::Rect;
use pagenor_doc::{ParaFormat, SpreadRef, build::NewDocument};
use std::io::Read;

fn text_doc(text: &str) -> (Document, StoryId) {
    let mut d = Document::new(&NewDocument::default());
    let layer = d.default_layer();
    let (_, sid) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(36., 36., 500., 700.), layer, text, ParaFormat::default()).unwrap();
    (d, sid)
}
fn part(bytes: &[u8], path: &str) -> String {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    z.by_name(path).unwrap().read_to_string(&mut s).unwrap();
    s
}

#[test]
fn epub_automatic_language_counts_characters_and_keeps_mixed_run_markup() {
    let (mut d, sid) = text_doc("aaaaaaa తెలుగు");
    let st = d.story_mut(sid).unwrap();
    st.format_chars(0..7, |f| f.over.language = Some("French".into()));
    st.format_chars(8..st.len(), |f| f.over.language = Some("Telugu".into()));
    let before = d.story(sid).unwrap().clone();
    let bytes = export_epub(&d, &EpubOptions::default()).unwrap();
    assert!(part(&bytes, "OEBPS/content.opf").contains("<dc:language>fr</dc:language>"), "Unicode scalar count, not UTF-8 bytes");
    let html = part(&bytes, "OEBPS/content.xhtml");
    assert!(html.contains("xml:lang=\"te\" lang=\"te\""));
    assert!(html.contains("తెలుగు"));
    assert!(html.contains("<p class=\"basic-paragraph\" xml:lang=\"en-US\" lang=\"en-US\">"));
    assert_eq!(d.story(sid).unwrap(), &before);
    let old_html = story_html(&d, sid);
    assert!(!old_html.contains("xml:lang"));
    assert!(old_html.contains("తెలుగు"));
}
#[test]
fn explicit_epub_language_wins_and_default_empty_document_uses_declared_style() {
    let (mut d, sid) = text_doc("తెలుగు");
    let len = d.story(sid).unwrap().len();
    d.story_mut(sid).unwrap().format_chars(0..len, |f| f.over.language = Some("Telugu".into()));
    let options = EpubOptions { language: "de-DE".into(), ..Default::default() };
    let bytes = export_epub(&d, &options).unwrap();
    assert!(part(&bytes, "OEBPS/content.opf").contains("<dc:language>de-DE</dc:language>"));
    assert!(part(&bytes, "OEBPS/content.xhtml").contains("xml:lang=\"te\" lang=\"te\""));
    let empty = Document::new(&NewDocument::default());
    assert_eq!(languages::main_language(&empty, &EpubOptions::default()), "en-US");
    assert_eq!(languages::main_language(&d, &EpubOptions { language: "English (US)".into(), ..Default::default() }), "und");
}
#[test]
fn language_majority_ignores_deleted_hidden_and_unexported_stories() {
    let (mut d, sid) = text_doc("abc скрыто deleted");
    let st = d.story_mut(sid).unwrap();
    st.format_chars(0..3, |f| f.over.language = Some("French".into()));
    st.format_chars(4..16, |f| {
        f.over.language = Some("Russian".into());
        f.over.conditions = Some(vec!["Hidden".into()]);
    });
    st.format_chars(17..st.len(), |f| {
        f.over.language = Some("Spanish".into());
        f.over.change = Some(pagenor_doc::ChangeMark::Deleted);
    });
    d.conditions.push(pagenor_doc::Condition { name: "Hidden".into(), visible: false, color: [0, 0, 0] });
    let layer = d.default_layer();
    let (id, other) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(36., 720., 500., 780.), layer, &"z".repeat(100), ParaFormat::default()).unwrap();
    let n = d.story(other).unwrap().len();
    d.story_mut(other).unwrap().format_chars(0..n, |f| f.over.language = Some("German".into()));
    let item = d.story(sid).unwrap().frames[0];
    d.articles.push(pagenor_doc::Article { name: "Only body".into(), items: vec![item], export: true });
    assert_ne!(id, item);
    assert_eq!(languages::main_language(&d, &EpubOptions::default()), "fr");
    let html = part(&export_epub(&d, &EpubOptions::default()).unwrap(), "OEBPS/content.xhtml");
    assert!(!html.contains("скрыто"));
    assert!(!html.contains("deleted"));
    assert!(!html.contains(&"z".repeat(100)));
}
#[test]
fn fixed_epub_uses_declared_text_language_and_language_tags_stay_safe() {
    let (mut d, sid) = text_doc("తెలుగు");
    let n = d.story(sid).unwrap().len();
    d.story_mut(sid).unwrap().format_chars(0..n, |f| f.over.language = Some("Telugu".into()));
    let page = FixedPage { png: vec![], width: 300., height: 400., text: "తెలుగు".into() };
    let bytes = export_fixed_epub(&d, &[page], &EpubOptions::default()).unwrap();
    assert!(part(&bytes, "OEBPS/content.opf").contains("<dc:language>te</dc:language>"));
    assert!(part(&bytes, "OEBPS/page1.xhtml").contains("xml:lang=\"te\" lang=\"te\""));
    for tag in ["\" onload=\"bad", "<script>", &"x".repeat(300)] {
        assert_eq!(languages::text_tag(tag), "und");
    }
    assert!(languages::attributes("en-us", "en-US").is_empty());
}
