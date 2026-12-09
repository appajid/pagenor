use super::*;
#[allow(clippy::unwrap_used)]
fn word_note_fixture() -> Vec<u8> {
    use std::io::Write;
    let document = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Body </w:t></w:r><w:r><w:rPr><w:rStyle w:val="Ref"/><w:sz w:val="16"/><w:u w:val="single"/></w:rPr><w:footnoteReference w:id="1"/></w:r></w:p></w:body></w:document>"#;
    let styles = r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
      <w:style w:type="paragraph" w:styleId="Base"><w:name w:val="Note Base"/><w:rPr><w:sz w:val="18"/></w:rPr></w:style>
      <w:style w:type="paragraph" w:styleId="NP"><w:name w:val="Note Only"/><w:basedOn w:val="Base"/></w:style>
      <w:style w:type="character" w:styleId="CB"><w:name w:val="Note Char Base"/><w:rPr><w:rFonts w:ascii="Source Serif 4"/></w:rPr></w:style>
      <w:style w:type="character" w:styleId="NC"><w:name w:val="Note Emphasis"/><w:basedOn w:val="CB"/><w:rPr><w:b/></w:rPr></w:style>
      <w:style w:type="character" w:styleId="Ref"><w:name w:val="Note Reference"/><w:rPr><w:vertAlign w:val="superscript"/></w:rPr></w:style>
      <w:style w:type="paragraph" w:styleId="Unused"><w:name w:val="Unused Note Style"/></w:style>
      </w:styles>"#;
    let notes = r#"<w:footnotes xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:footnote w:id="1"><w:p><w:pPr><w:pStyle w:val="NP"/><w:spacing w:after="80"/></w:pPr><w:r><w:rPr><w:rStyle w:val="NC"/><w:sz w:val="20"/><w:u w:val="single"/></w:rPr><w:t>నోటు</w:t></w:r></w:p></w:footnote></w:footnotes>"#;
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (path, text) in [("word/document.xml", document), ("word/styles.xml", styles), ("word/footnotes.xml", notes)] {
        zip.start_file(path, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}
#[test]
fn word_style_mapping_and_automatic_renames_reach_note_and_reference_stories() {
    let mut s = Session::new();
    s.execute("file.new", &json!({})).unwrap();
    s.execute("style.paragraph.create", &json!({"name":"Placed Notes","chars":{"size":12}})).unwrap();
    s.execute("style.character.create", &json!({"name":"Placed Reference","chars":{"underline":true}})).unwrap();
    s.execute("style.character.create", &json!({"name":"Note Emphasis","chars":{"underline":false}})).unwrap();
    s.execute("frame.create", &json!({"rect":[36,36,500,700],"content":"text"})).unwrap();
    s.execute("file.place",&json!({"name":"Notes.docx","base64":crate::cmd::base64_encode(&word_note_fixture()),"styleMap":{"Note Only":"Placed Notes","Note Reference":"Placed Reference"},"styleConflicts":"autoRename"})).unwrap();
    let d = &s.doc().unwrap().doc;
    let story = d.stories.values().find(|st| !st.notes.is_empty()).unwrap();
    let note = &story.notes[0].text;
    assert_eq!(note.text, "నోటు");
    assert_eq!(note.paras[0].style, "Placed Notes");
    let (_, run) = note.runs().next().unwrap();
    assert_eq!(run.style, "Note Emphasis_wrd_1");
    assert_eq!(run.over.size, Some(10.0));
    assert!(d.styles.char_style("Note Emphasis_wrd_1").is_some());
    assert!(d.styles.para("Note Only").is_none());
    assert!(story.runs().any(|(_, f)| f.style == "Placed Reference" && f.over.size == Some(8.0)));
}
#[test]
fn remove_word_styles_clears_note_formatting_without_changing_unicode_text() {
    let mut s = Session::new();
    s.execute("file.new", &json!({})).unwrap();
    s.execute("frame.create", &json!({"rect":[36,36,500,700],"content":"text"})).unwrap();
    s.execute("file.place", &json!({"name":"Notes.docx","base64":crate::cmd::base64_encode(&word_note_fixture()),"removeStyles":true})).unwrap();
    let d = &s.doc().unwrap().doc;
    let story = d.stories.values().find(|st| !st.notes.is_empty()).unwrap();
    let note = &story.notes[0].text;
    assert_eq!(note.text, "నోటు");
    assert_eq!(note.paras[0].style, pagenor_doc::BASIC_PARAGRAPH);
    let (_, run) = note.runs().next().unwrap();
    assert_eq!(run.style, pagenor_doc::NO_CHAR_STYLE);
    assert_eq!(run.over, Default::default());
    assert!(d.styles.para("Note Only").is_none());
}
#[test]
fn mapped_and_removed_formatting_reaches_endnotes_nested_in_table_cells() {
    use pagenor_doc::{CharFormat, StoryId, Table};
    let mut story = Story::new(StoryId(0));
    let mut table = Table::new(1, 1, 1, 0, 0, 100.0);
    let cell = &mut table.cells[0].text;
    let id = cell.insert_endnote(0, "నోటు", ParaFormat { style: "Imported".into(), ..Default::default() }).unwrap();
    let end = cell.endnote_mut(id).unwrap();
    let n = end.text.len();
    end.text.format_chars(0..n, |f| *f = CharFormat { style: "Imported char".into(), ..Default::default() });
    story.insert_table(0, table);
    let mut imported = pagenor_textimport::Imported { story, para_styles: vec![], char_styles: vec![], warnings: vec![] };
    let d = Document::new(&Default::default());
    map_styles(
        &d,
        &mut imported,
        &[("Imported".into(), "Mapped".into()), ("Imported char".into(), "Mapped char".into())].into(),
        Conflict::UseExisting,
    );
    let note = &imported.story.tables[&1].cells[0].text.endnotes[0].text;
    assert_eq!(note.paras[0].style, "Mapped");
    assert_eq!(note.runs().next().unwrap().1.style, "Mapped char");
    strip(&mut imported.story);
    let note = &imported.story.tables[&1].cells[0].text.endnotes[0].text;
    assert_eq!(note.text, "నోటు");
    assert_eq!(note.paras[0].style, pagenor_doc::BASIC_PARAGRAPH);
    assert_eq!(note.runs().next().unwrap().1.style, pagenor_doc::NO_CHAR_STYLE);
    assert_eq!(imported.story.paras[0].table, Some(1));
}
