use super::*;
use pagenor_doc::{ParaFormat, Table};

#[test]
fn merged_native_file_omits_sources_unused_columns_and_excluded_records_but_template_remerges() {
    let dir = tempfile::tempdir().unwrap();
    let csv = dir.path().join("Private linked source.csv");
    std::fs::write(&csv, "Name,Private\nAda,UNUSED-COLUMN-SECRET\nEXCLUDED-RECORD,EXCLUDED-SECRET\n").unwrap();
    let mut s = Session::new();
    new_doc(&mut s, 1);
    text_frame(&mut s, [36.0, 36.0, 400.0, 150.0], "<<Name>>", None);
    exec(&mut s, "data.source.select", json!({"path":csv}));
    let source = s.doc().unwrap().doc.data_merge.clone();
    exec(&mut s, "data.merge", json!({"limit":1}));
    assert!(s.doc().unwrap().doc.data_merge.sources.is_empty());
    let encoded = exec(&mut s, "file.serialize", json!({}));
    let bytes = crate::cmd::base64_decode(encoded["base64"].as_str().unwrap());
    let read = pagenor_format::load(&bytes).unwrap();
    assert!(read.data_merge.sources.is_empty());
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
    let mut contents = Vec::new();
    for i in 0..archive.len() {
        std::io::Read::read_to_end(&mut archive.by_index(i).unwrap(), &mut contents).unwrap();
    }
    let contents = String::from_utf8_lossy(&contents);
    for absent in ["UNUSED-COLUMN-SECRET", "EXCLUDED-RECORD", "EXCLUDED-SECRET", csv.to_str().unwrap()] {
        assert!(!contents.contains(absent), "{absent}");
    }
    assert_eq!(s.documents()[0].doc.data_merge, source);
    exec(&mut s, "data.merge", json!({"limit":1}));
    assert!(texts(&s).iter().any(|t| t == "Ada"));
    assert_eq!(s.documents()[0].doc.data_merge, source);
}

#[test]
fn merge_fields_normalize_crlf_cr_and_lf_in_explicit_typed_cell_and_note_text() {
    let mut s = Session::new();
    new_doc(&mut s, 1);
    let value = "ముందు\r\nరెండు\rమూడు\nనాలుగు";
    let csv = format!("Field\n\"{value}\"\n");
    select_csv(&mut s, &csv);
    let frame = text_frame(&mut s, [36.0, 36.0, 450.0, 600.0], "<<Field>> / <<Unknown>>", None);
    let sid = pagenor_doc::StoryId(frame["story"].as_u64().unwrap());
    exec(&mut s, "text.select", json!({"story":sid.0,"anchor":0,"focus":0}));
    exec(&mut s, "data.placeholder.add", json!({"field":"Field"}));
    s.edit(|d, _| {
        let st = d.story_mut(sid).unwrap();
        let mut table = Table::new(1, 1, 1, 0, 0, 200.0);
        table.cells[0].text.insert(0, "<<Field>> / <<Unknown>>");
        table.cells[0].text.format_chars(0.."<<Field>>".len(), |f| f.over.size = Some(18.0));
        st.insert_table(st.len(), table);
        st.insert_note(st.len(), "<<Field>>", ParaFormat::default());
        Ok(())
    })
    .unwrap();
    let template = s.doc().unwrap().doc.clone();
    let source_values = template.data_merge.sources[0].rows.clone();
    exec(&mut s, "data.merge", json!({}));
    let d = &s.doc().unwrap().doc;
    let st = d.stories.values().next().unwrap();
    let normalized = value.replace("\r\n", "\n").replace('\r', "\n").replace('\n', "\u{2028}");
    assert!(st.text.starts_with(&format!("{normalized}{normalized} / <<Unknown>>")));
    let cell = &st.tables.values().next().unwrap().cells[0].text;
    assert_eq!(cell.text, format!("{normalized} / <<Unknown>>"));
    assert_eq!(cell.char_format_at(0).over.size, Some(18.0));
    assert_eq!(st.notes[0].text.text, normalized);
    assert!(!cell.text.contains('\r') && !st.text.contains('\r'));
    d.check().unwrap();
    assert_eq!(*s.documents()[0].doc, *template);
    assert_eq!(s.documents()[0].doc.data_merge.sources[0].rows, source_values);
}

#[test]
fn generated_document_keeps_its_document_font_scope_after_template_closes() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join(pagenor_fonts::DOCUMENT_FONTS_FOLDER);
    std::fs::create_dir(&folder).unwrap();
    let family = "Pagenor Merge Scope 3065";
    std::fs::write(folder.join("Synthetic.ttf"), pagenor_fonts::testing::font_with(family, &['A']).unwrap()).unwrap();
    let path = dir.path().join("Template.pgnr");
    let mut s = Session::new();
    new_doc(&mut s, 1);
    text_frame(&mut s, [36.0, 36.0, 400.0, 150.0], "<<Name>>", None);
    exec(&mut s, "file.saveAs", json!({"path":path}));
    s.close_document(0);
    exec(&mut s, "file.open", json!({"path":path}));
    let scope = s.doc().unwrap().doc.font_scope;
    assert_ne!(scope, 0);
    select_csv(&mut s, "Name\nA\n");
    exec(&mut s, "data.merge", json!({}));
    assert!(s.doc().unwrap().fonts.is_some());
    assert_eq!(s.doc().unwrap().doc.font_scope, scope);
    s.close_document(0);
    assert!(pagenor_fonts::FontDb::global().scoped(scope).has_family(family));
}
