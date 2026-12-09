use super::*;
use pagenor_doc::{CharAttrs, CharacterStyle, GrepStyle, NestedLineStyle};

#[test]
fn overlapping_automatic_styles_keep_independent_attributes_and_explicit_overrides() {
    let attrs = ParaAttrs {
        nested_line_styles: Some(vec![NestedLineStyle { style: "Under".into(), lines: 1 }]),
        grep_styles: Some(vec![
            GrepStyle { style: "Red".into(), pattern: "®".into() },
            GrepStyle { style: "Raise".into(), pattern: "®".into() },
            GrepStyle { style: "Blue".into(), pattern: "®".into() },
            GrepStyle { style: pagenor_doc::NO_CHAR_STYLE.into(), pattern: "®".into() },
        ]),
        ..Default::default()
    };
    let (mut d, sid, _) = doc_with("Nori® LED", Rect::new(0.0, 0.0, 400.0, 200.0), attrs);
    for (name, chars) in [
        ("Under", CharAttrs { underline: Some(true), ..Default::default() }),
        ("Red", CharAttrs { fill: Some("Red".into()), ..Default::default() }),
        ("Blue", CharAttrs { fill: Some("Blue".into()), ..Default::default() }),
        ("Raise", CharAttrs { baseline_shift: Some(4.0), ..Default::default() }),
    ] {
        std::sync::Arc::make_mut(&mut d.styles).character.push(CharacterStyle { name: name.into(), based_on: None, chars, shortcut: String::new() });
    }
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let mark = cs.frames[0].lines[0].glyphs.iter().find(|g| g.byte == "Nori".len()).unwrap();
    assert_eq!(cs.styles[mark.style as usize].fill, "Blue");
    assert!(cs.styles[mark.style as usize].underline);
    assert!((mark.y + 4.0).abs() < 1e-6);
    let st = d.story_mut(sid).unwrap();
    st.format_chars("Nori".len().."Nori®".len(), |f| f.over.fill = Some("Explicit".into()));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let mark = cs.frames[0].lines[0].glyphs.iter().find(|g| g.byte == "Nori".len()).unwrap();
    assert_eq!(cs.styles[mark.style as usize].fill, "Explicit");
    assert!(cs.styles[mark.style as usize].underline);
    assert!((mark.y + 4.0).abs() < 1e-6);
}

#[test]
fn automatic_style_bands_keep_all_covering_styles_in_order() {
    let format = pagenor_doc::CharFormat::default();
    let overlays = [(2..9, "a"), (0..4, "b"), (4..4, "empty"), (3..6, "c"), (8..12, "d"), (5..7, "e")]
        .into_iter()
        .map(|(r, n)| (r, n.to_owned()))
        .collect::<Vec<_>>();
    let segments = crate::shape::style_segments(std::iter::once((0..14, &format)), 0..14, &overlays);
    for at in 0..14 {
        let segment = segments.iter().find(|s| s.range.contains(&at)).unwrap();
        let expected = overlays.iter().filter(|(r, _)| r.contains(&at)).map(|(_, n)| n.as_str()).collect::<Vec<_>>();
        assert_eq!(segment.overlays, expected, "at {at}");
    }
}

#[test]
fn many_disjoint_grep_matches_have_one_style_per_segment_and_linear_output() {
    let format = pagenor_doc::CharFormat::default();
    let n = 20_000;
    let overlays = (0..n).map(|i| (i..i + 1, "Ink".to_owned())).collect::<Vec<_>>();
    let segments = crate::shape::style_segments(std::iter::once((0..n, &format)), 0..n, &overlays);
    assert_eq!(segments.len(), n);
    assert!(segments.iter().all(|s| s.overlays == ["Ink"] && s.range.len() == 1));
}
