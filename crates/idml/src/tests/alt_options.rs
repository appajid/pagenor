use super::*;

fn options_fixture(spread: &str, styles: &str, story: &str) -> Vec<u8> {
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

#[test]
fn custom_alt_and_decorative_options_round_trip_on_frames_and_groups() {
    let spread = SPREAD
        .replace(
            "<UnknownThing",
            "<ObjectExportOption AltTextSourceType=\"SourceCustom\" CustomAltText=\"తెలుగు &amp; &quot;alt&quot;\"/><UnknownThing",
        )
        .replace("<Oval Self=\"o\"", "<ObjectExportOption AltTextSourceType=\"SourceDecorativeImage\"/><Oval Self=\"o\"");
    let imported = import_idml_report(&options_fixture(&spread, STYLES, STORY), &|_| None).unwrap();
    let frame = imported.document.spreads[0].items.iter().find(|i| matches!(i.content, pagenor_doc::Content::Text(_))).unwrap();
    assert_eq!(frame.alt_text, "తెలుగు & \"alt\"");
    let group = imported.document.spreads[0].items.iter().find(|i| matches!(i.content, pagenor_doc::Content::Group { .. })).unwrap();
    assert!(group.export_options.artifact);
    assert!(!group.children()[0].export_options.artifact);
    let back = import_idml(&export_idml(&imported.document)).unwrap();
    let mut found = false;
    for i in &back.spreads[0].items {
        i.walk(&mut |it| {
            if it.alt_text == "తెలుగు & \"alt\"" {
                found = true;
            }
        });
    }
    assert!(found);
    assert!(back.spreads[0].items.iter().any(|i| matches!(i.content, pagenor_doc::Content::Group { .. }) && i.export_options.artifact));
}

#[test]
fn object_style_alt_inheritance_item_overrides_and_xmp_warning_are_explicit() {
    let styles=STYLES.replace("</RootObjectStyleGroup>",r#"<ObjectStyle Self="ObjectStyle/BaseAlt" Name="BaseAlt"><ObjectExportOption AltTextSourceType="SourceCustom" CustomAltText="Inherited"/></ObjectStyle><ObjectStyle Self="ObjectStyle/ChildAlt" Name="ChildAlt"><Properties><BasedOn type="object">ObjectStyle/BaseAlt</BasedOn></Properties></ObjectStyle></RootObjectStyleGroup>"#);
    let spread = SPREAD.replace(
        "ParentStory=\"s1\" PreviousTextFrame=\"n\"",
        "AppliedObjectStyle=\"ObjectStyle/ChildAlt\" ParentStory=\"s1\" PreviousTextFrame=\"n\"",
    );
    let d = import_idml(&options_fixture(&spread, &styles, STORY)).unwrap();
    assert!(d.spreads[0].items.iter().any(|i| i.alt_text == "Inherited"));
    let override_spread = spread.replace(
        "<UnknownThing",
        r#"<ObjectExportOption AltTextSourceType="SourceCustom" CustomAltText="Override" ApplyTagType="TagArtifact"/><UnknownThing"#,
    );
    let d = import_idml(&options_fixture(&override_spread, &styles, STORY)).unwrap();
    let it = d.spreads[0].items.iter().find(|i| i.alt_text == "Override").unwrap();
    assert!(it.export_options.artifact);
    let back = import_idml(&export_idml(&d)).unwrap();
    assert!(back.spreads[0].items.iter().any(|i| i.alt_text == "Override" && i.export_options.artifact));
    let xmp = SPREAD.replace("<UnknownThing", r#"<ObjectExportOption AltTextSourceType="SourceXMPDescription"/><UnknownThing"#);
    let report = import_idml_report(&options_fixture(&xmp, STYLES, STORY), &|_| None).unwrap();
    assert!(report.warnings.iter().any(|w| w.contains("t1") && w.contains("SourceXMPDescription")));
    assert!(report.document.spreads[0].items.iter().all(|i| i.alt_text.is_empty()));
}
