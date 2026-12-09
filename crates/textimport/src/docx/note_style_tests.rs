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
fn note_only_definitions_and_reference_run_format_survive_word_import() {
    let imported = import(&word_note_fixture()).unwrap();
    let note = imported.story.notes.first().unwrap();
    assert_eq!(note.text.text, "నోటు");
    assert_eq!(note.text.paras[0].style, "Note Only");
    assert_eq!(note.text.paras[0].para.space_after, Some(4.0));
    let (_, run) = note.text.runs().next().unwrap();
    assert_eq!(run.style, "Note Emphasis");
    assert_eq!(run.over.size, Some(10.0));
    assert_eq!(run.over.underline, Some(true));
    for name in ["Note Base", "Note Only"] {
        assert!(imported.para_styles.iter().any(|s| s.name == name), "{name}");
    }
    for name in ["Note Char Base", "Note Emphasis", "Note Reference"] {
        assert!(imported.char_styles.iter().any(|s| s.name == name), "{name}");
    }
    assert!(!imported.para_styles.iter().any(|s| s.name == "Unused Note Style"));
    let (range, reference) = imported.story.runs().find(|(_, f)| f.style == "Note Reference").unwrap();
    assert_eq!(imported.story.text.get(range).unwrap(), pagenor_doc::FOOTNOTE_REF.to_string());
    assert_eq!(reference.over.size, Some(8.0));
    assert_eq!(reference.over.underline, Some(true));
}
