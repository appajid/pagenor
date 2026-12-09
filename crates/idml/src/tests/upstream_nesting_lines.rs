use super::*;

fn package(story: &str, styles: &str, spread: &str) -> Vec<u8> {
    zip_files(&[
        ("designmap.xml", DESIGNMAP),
        ("Resources/Graphic.xml", GRAPHIC),
        ("Resources/Styles.xml", styles),
        ("Resources/Preferences.xml", PREFS),
        ("MasterSpreads/MasterSpread_m1.xml", MASTER),
        ("Spreads/Spread_sp1.xml", spread),
        ("Stories/Story_s1.xml", story),
    ])
}
fn story(content: &str) -> String {
    format!(
        r#"<idPkg:Story xmlns:idPkg="http://ns.adobe.com/AdobeInDesign/idml/1.0/packaging"><Story Self="s1"><ParagraphStyleRange><CharacterStyleRange><Content>Keep ముందు </Content>{content}<Content> తరువాత Keep</Content></CharacterStyleRange></ParagraphStyleRange></Story></idPkg:Story>"#
    )
}

#[test]
fn import_limits_nested_tables_notes_items_and_generic_elements_on_small_stack() {
    std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(|| {
            for (tag, count) in [("Footnote", 12), ("Table", 12), ("Wrapper", 120), ("Group", 40)] {
                let nested = format!("{}<Content>Too deep</Content>{}", format!("<{tag}>").repeat(count), format!("</{tag}>").repeat(count));
                let (text, spread) = if tag == "Group" {
                    (story(""), SPREAD.replace("</Spread>", &format!("{nested}</Spread>")))
                } else {
                    (story(&nested), SPREAD.to_owned())
                };
                let report = import_idml_report(&package(&text, STYLES, &spread), &|_| None).unwrap();
                assert!(report.warnings.iter().any(|w| w.contains("nested too deeply")), "{tag}: {:?}", report.warnings);
                assert!(report.document.stories.values().any(|s| s.text.contains("Keep ముందు")), "{tag}");
                report.document.check().unwrap();
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn ordinary_nesting_and_sibling_notes_are_not_pruned() {
    let wrappers = format!("{}<Content>Safe text</Content>{}", "<Wrapper>".repeat(30), "</Wrapper>".repeat(30));
    let notes = "<Footnote><ParagraphStyleRange><CharacterStyleRange><Content>note</Content></CharacterStyleRange></ParagraphStyleRange></Footnote>"
        .repeat(12);
    let report = import_idml_report(&package(&story(&format!("{wrappers}{notes}")), STYLES, SPREAD), &|_| None).unwrap();
    assert!(!report.warnings.iter().any(|w| w.contains("nested too deeply")));
    assert!(report.document.stories.values().any(|s| s.text.contains("Safe text") && s.notes.len() == 12));
}

#[test]
fn indesign_line_styles_repeat_entries_and_legacy_spelling_roundtrip() {
    let list = r#"<AllLineStyles type="list"><ListItem type="record"><AppliedCharacterStyle type="object">CharacterStyle/Strong</AppliedCharacterStyle><LineCount type="long">2</LineCount><RepeatLast type="long">-1</RepeatLast></ListItem><ListItem type="record"><RepeatLast type="long">1</RepeatLast><LineCount type="long">999</LineCount></ListItem></AllLineStyles>"#;
    let styles = STYLES.replace("<Leading type=\"unit\">13</Leading>", &format!("<Leading type=\"unit\">13</Leading>{list}"));
    let read = import_idml(&package(STORY, &styles, SPREAD)).unwrap();
    let lines = read.styles.para("Text/Body").unwrap().para.nested_line_styles.as_ref().unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!((lines[0].style.as_str(), lines[0].lines), ("Strong", 2));
    let exported = export_idml(&read);
    let xml = zip_text(&exported, "Resources/Styles");
    assert!(xml.contains("AllLineStyles") && xml.contains("RepeatLast") && !xml.contains("AllNestedLineStyles"));
    let again = import_idml(&exported).unwrap();
    assert_eq!(again.styles.para("Text/Body").unwrap().para.nested_line_styles, read.styles.para("Text/Body").unwrap().para.nested_line_styles);
    let legacy = styles.replace("AllLineStyles", "AllNestedLineStyles");
    let old = import_idml(&package(STORY, &legacy, SPREAD)).unwrap();
    assert_eq!(old.styles.para("Text/Body").unwrap().para.nested_line_styles, read.styles.para("Text/Body").unwrap().para.nested_line_styles);
}
