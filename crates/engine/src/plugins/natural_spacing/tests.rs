use super::*;

const TEXT: &str = "Typography exists to honour content. The even colour of a justified column depends on dozens of small adjustments that nobody should notice: word spaces open slightly, letters relax.";

/// A justified story in a narrow frame, selected.
fn session(text: &str, align: &str) -> (Session, u64) {
    let mut s = Session::new();
    s.execute("file.new", &json!({})).unwrap();
    let r = s.execute("frame.create", &json!({"rect": [36, 36, 236, 400], "content": "text"})).unwrap();
    s.execute("text.insert", &json!({"text": text})).unwrap();
    s.execute("edit.selectAll", &json!({})).unwrap();
    s.execute("type.para", &json!({"align": align, "hyphenate": false})).unwrap();
    (s, r["story"].as_u64().unwrap())
}

fn para(s: &Session, story: u64, i: usize) -> ParaProps {
    let d = &s.doc().unwrap().doc;
    d.styles.resolve_para(&d.story(pagenor_doc::StoryId(story)).unwrap().paras[i]).0
}

/// The widest word gap of the composed story, in points.
fn widest_gap(s: &Session, story: u64) -> f64 {
    let d = &s.doc().unwrap().doc;
    let c = pagenor_compose::compose_story(d, pagenor_doc::StoryId(story), &Default::default());
    let gaps: Vec<f64> = c
        .frames
        .iter()
        .flat_map(|f| &f.lines)
        .flat_map(|line| line.glyphs.windows(2))
        .filter(|pair| pair[0].rendered_char == ' ')
        .map(|pair| pair[1].x - pair[0].x)
        .collect();
    assert!(gaps.len() > 10, "{}", gaps.len());
    gaps.into_iter().fold(0.0, f64::max)
}

#[test]
fn stronger_settings_make_the_widest_word_gap_smaller() {
    let (mut s, story) = session(TEXT, "leftJustified");
    let before = widest_gap(&s, story);
    s.execute(ID, &json!({})).unwrap();
    let normal = widest_gap(&s, story);
    s.execute(ID, &json!({"strength": "strong"})).unwrap();
    let strong = widest_gap(&s, story);
    assert!(normal < before * 0.8 && strong <= normal + 0.01, "{before} {normal} {strong}");
}

#[test]
fn off_and_undo_restore_the_paragraph() {
    let (mut s, story) = session(TEXT, "leftJustified");
    let before = para(&s, story, 0);
    assert_eq!(current(&s), Some("off"));
    for strength in STRENGTHS {
        assert_eq!(s.execute(ID, &json!({"strength": strength.id})).unwrap()["paragraphs"], 1);
        assert_eq!(current(&s), Some(strength.id));
    }
    assert_eq!(s.execute(ID, &json!({"strength": "off"})).unwrap()["paragraphs"], 1);
    assert_eq!(para(&s, story, 0), before);
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(current(&s), Some("strong"));
    assert_eq!(s.execute(ID, &json!({"strength": "off"})).unwrap()["paragraphs"], 1);
    assert_eq!(s.execute(ID, &json!({"strength": "off"})).unwrap()["paragraphs"], 0, "nothing left to turn off");
}

#[test]
fn only_justified_paragraphs_change_and_own_settings_are_kept() {
    let (mut s, story) = session("One paragraph\nAnother paragraph\nLast", "leftJustified");
    s.execute("text.select", &json!({"story": story, "anchor": 0, "focus": 3})).unwrap();
    s.execute("type.para", &json!({"align": "left"})).unwrap();
    assert!(s.execute(ID, &json!({})).is_err(), "ragged text has no line to fill");
    s.execute("text.select", &json!({"story": story, "anchor": 15, "focus": 18})).unwrap();
    s.execute("type.para", &json!({"letterSpaceMax": 0.07})).unwrap();
    s.execute("edit.selectAll", &json!({})).unwrap();
    let (first, second) = (para(&s, story, 0), para(&s, story, 1));
    // Off leaves spacing the plug-in did not set.
    s.execute(ID, &json!({"strength": "off"})).unwrap();
    assert_eq!(para(&s, story, 1), second);
    assert_eq!(s.execute(ID, &json!({})).unwrap()["paragraphs"], 2);
    assert_eq!(para(&s, story, 0), first);
    assert_eq!(para(&s, story, 2).letter_space_max, 0.20);
}

#[test]
fn off_overrides_a_paragraph_style_made_with_it() {
    let (mut s, story) = session(TEXT, "leftJustified");
    s.execute(ID, &json!({})).unwrap();
    s.execute("style.paragraph.create", &json!({"name": "Body", "fromSelection": true})).unwrap();
    s.execute("style.paragraph.apply", &json!({"name": "Body", "clearOverrides": true})).unwrap();
    assert_eq!(current(&s), Some("normal"));
    s.execute(ID, &json!({"strength": "off"})).unwrap();
    assert_eq!(current(&s), Some("off"));
    assert_eq!(para(&s, story, 0).letter_space_max, 0.0);
}

#[test]
fn bad_parameters_and_missing_text_are_errors() {
    let (mut s, story) = session(TEXT, "leftJustified");
    let before = para(&s, story, 0);
    for p in [json!({"strength": "huge"}), json!({"strength": 3}), json!({"strength": ["normal"]}), json!({"strength": ""})] {
        assert!(s.execute(ID, &p).is_err(), "{p}");
    }
    assert_eq!(para(&s, story, 0), before);
    let mut empty = Session::new();
    assert!(empty.execute(ID, &json!({})).is_err());
    assert_eq!(current(&empty), None);
}
