use pagenor_doc::build::NewDocument;
use pagenor_doc::{Align, Document, ParaAttrs, ParaFormat, SpreadRef};
use pagenor_geom::Rect;

use super::*;
#[test]
fn same_para_style_spacing_replaces_space_between_same_style_paragraphs() {
    let rect = Rect::new(0.0, 0.0, 300.0, 700.0);
    let base = ParaAttrs { space_before: Some(5.0), space_after: Some(10.0), ..Default::default() };
    // `other_last`: the last paragraph gets a different paragraph style.
    let baselines = |para: ParaAttrs, other_last: bool| {
        let (mut d, sid, _) = doc_with("A\n\nB", rect, para);
        if other_last && let Some(st) = d.stories.get_mut(&sid) {
            std::sync::Arc::make_mut(st).paras[2].style = "Other".into();
        }
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        all_lines(&cs).iter().map(|l| l.baseline).collect::<Vec<_>>()
    };
    let tight_attrs = ParaAttrs { same_para_style_spacing: Some(Some(0.0)), ..base.clone() };
    let normal = baselines(base.clone(), false);
    let tight = baselines(tight_attrs.clone(), false);
    let wide = baselines(ParaAttrs { same_para_style_spacing: Some(Some(20.0)), ..base }, false);
    let mixed = baselines(tight_attrs, true);
    assert_eq!(normal.len(), 3);
    // Ordinary spacing: space after (10) + space before (5) between each pair, empty paragraph included.
    assert!((normal[1] - normal[0] - 14.4 - 15.0).abs() < 1e-6, "{normal:?}");
    assert!((tight[1] - tight[0] - 14.4).abs() < 1e-6 && (tight[2] - tight[1] - 14.4).abs() < 1e-6, "{tight:?}");
    assert!((wide[2] - wide[1] - 14.4 - 20.0).abs() < 1e-6, "{wide:?}");
    // A different style keeps the ordinary spacing at its boundary.
    assert!((mixed[1] - mixed[0] - 14.4).abs() < 1e-6 && (mixed[2] - mixed[1] - 14.4 - 15.0).abs() < 1e-6, "{mixed:?}");
}

const LOREM: &str = "Typography is the art and technique of arranging type to make written language legible, readable and appealing when displayed. \
The arrangement of type involves selecting typefaces, point sizes, line lengths, line spacing, and letter spacing, and adjusting the space between pairs of letters.";

fn doc_with(text: &str, rect: Rect, para: ParaAttrs) -> (Document, StoryId, ItemId) {
    let mut d = Document::new(&NewDocument::default());
    let lid = d.default_layer();
    let (fid, sid) = d.add_text_frame(SpreadRef::Doc(0), rect, lid, text, ParaFormat { para, ..Default::default() }).unwrap();
    (d, sid, fid)
}

fn all_lines(cs: &ComposedStory) -> Vec<&Line> {
    cs.frames.iter().flat_map(|f| f.lines.iter()).collect()
}

#[test]
fn composes_simple_paragraph() {
    let (d, sid, _) = doc_with(LOREM, Rect::new(36.0, 36.0, 300.0, 700.0), ParaAttrs::default());
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.is_overset());
    let lines = all_lines(&cs);
    assert!(lines.len() >= 5, "{}", lines.len());
    // Baselines increase by the auto leading (12 × 120% = 14.4).
    for w in lines.windows(2) {
        assert!((w[1].baseline - w[0].baseline - 14.4).abs() < 1e-6);
    }
    // Lines fit their measure.
    for l in &lines {
        assert!(l.end_x <= l.x1 + 0.5, "line overflows: {} > {}", l.end_x, l.x1);
    }
}

#[test]
fn indic_composition_keeps_consonants_vowel_signs_and_conjuncts_in_one_fallback_face() {
    use pagenor_fonts::testing::font_with;
    let cases = [
        ("Telugu", "కి", "క్షి", &['క', '్', 'ష'][..], &['క', '్', 'ష', 'ి'][..]),
        ("Hindi", "कि", "क्षि", &['क', '्', 'ष'][..], &['क', '्', 'ष', 'ि'][..]),
        ("Kannada", "ಕಿ", "ಕ್ಷಿ", &['ಕ', '್', 'ಷ'][..], &['ಕ', '್', 'ಷ', 'ಿ'][..]),
        ("Malayalam", "കി", "ക്ഷി", &['ക', '്', 'ഷ'][..], &['ക', '്', 'ഷ', 'ി'][..]),
    ];
    for (language, vowel, conjunct, bases, full) in cases {
        let db = FontDb::with_font_dirs(vec![]);
        db.set_system_fallback(false);
        db.add_font(font_with("Pagenor Partial Indic", bases).unwrap());
        db.add_font(font_with("Pagenor Whole Indic", full).unwrap());
        for text in [vowel.to_string(), conjunct.to_string(), conjunct.replacen(full[1], &format!("{}\u{200D}", full[1]), 1)] {
            let (mut doc, sid, _) = doc_with(&text, Rect::new(0.0, 0.0, 300.0, 100.0), ParaAttrs::default());
            doc.settings.glyph_fallback = true;
            doc.story_mut(sid).unwrap().format_chars(0..text.len(), |f| {
                f.over.font_family = Some("Pagenor Partial Indic".into());
                f.over.language = Some(language.into());
            });
            let cs = compose_with_db(&doc, doc.story(sid).unwrap(), &frame_specs(&doc, sid), &ComposeOptions::default(), &db, StoryContext::Outer);
            let glyphs: Vec<_> = all_lines(&cs).iter().flat_map(|l| &l.glyphs).collect();
            assert!(!glyphs.is_empty());
            assert!(glyphs.iter().all(|g| g.face.family == "Pagenor Whole Indic"), "{text}: {glyphs:?}");
            assert!(glyphs.iter().all(|g| g.gid != 0), "{text}: {glyphs:?}");
            doc.settings.glyph_fallback = false;
            let cs = compose_with_db(&doc, doc.story(sid).unwrap(), &frame_specs(&doc, sid), &ComposeOptions::default(), &db, StoryContext::Outer);
            assert!(all_lines(&cs).iter().flat_map(|l| &l.glyphs).all(|g| g.face.family == "Pagenor Partial Indic"));
        }
    }
}

#[test]
fn line_ranges_partition_the_story() {
    let text = format!("{LOREM}\n\nSecond paragraph here.\n{LOREM}");
    let (d, sid, _) = doc_with(&text, Rect::new(0.0, 0.0, 200.0, 2000.0), ParaAttrs::default());
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    let mut pos = 0;
    for l in &lines {
        // Each line starts where the previous ended (or after a paragraph separator).
        assert!(l.range.start == pos || l.range.start == pos + 1, "gap at {pos}: {:?}", l.range);
        pos = l.range.end;
    }
    assert_eq!(pos, text.len());
    assert_eq!(lines.iter().filter(|l| l.first_in_para).count(), 4);
}

#[test]
fn justified_lines_fill_the_measure() {
    let (d, sid, _) = doc_with(LOREM, Rect::new(0.0, 0.0, 220.0, 2000.0), ParaAttrs { align: Some(Align::LeftJustified), ..Default::default() });
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    for l in &lines[..lines.len() - 1] {
        assert!((l.end_x - l.x1).abs() < 0.6, "justified line ends at {} not {}", l.end_x, l.x1);
    }
    let last = lines.last().unwrap();
    assert!(last.end_x < last.x1 - 1.0, "last line is ragged");
}

/// A vowelled Arabic word (beh with fatha, lam with kasra) and the byte of each mark.
const VOWELLED: &str = "\u{0628}\u{064E}\u{0644}\u{0650}";
const VOWELLED_MARKS: [usize; 2] = [2, 6];

/// `text` composed in a `width` wide frame with `para`, its marks at `marks` (bytes) in a colour
/// of their own when `colour` (so the runs are shaped with a cluster per character), and the
/// style changes `format` makes. `None` when no installed font has every character (the test
/// can't say anything then).
fn with_coloured_marks(
    text: &str,
    marks: &[usize],
    colour: bool,
    width: f64,
    para: ParaAttrs,
    format: impl Fn(&mut pagenor_doc::CharFormat),
) -> Option<ComposedStory> {
    let (mut d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, width, 400.0), para);
    d.settings.glyph_fallback = true;
    let story = d.story_mut(sid).unwrap();
    story.format_chars(0..text.len(), format);
    if colour {
        for &m in marks {
            let len = text[m..].chars().next().unwrap().len_utf8();
            story.format_chars(m..m + len, |f| f.over.fill = Some("C=100 M=0 Y=0 K=0".into()));
        }
    }
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let missing = all_lines(&cs).iter().flat_map(|l| l.glyphs.iter()).any(|g| g.visible && g.gid == 0);
    (!missing).then_some(cs)
}

/// The glyphs of mark `m` (a story byte) and of its base letter on line `l`: in the letter's
/// cluster (in the font's glyph order) or in a cluster of its own.
fn mark_and_base(l: &Line, m: usize) -> (&PlacedGlyph, &PlacedGlyph) {
    let cluster = l.glyphs.iter().find(|g| g.len > 0 && g.byte <= m && m < g.byte + g.len).map(|g| g.byte).unwrap();
    let is_mark = |g: &PlacedGlyph| g.face.get().glyph_is_mark(g.gid);
    let mark = l.glyphs.iter().find(|g| (g.byte == cluster || g.byte == m) && is_mark(g)).unwrap();
    let base = l.glyphs.iter().filter(|g| g.visible && g.byte <= m && !is_mark(g)).max_by_key(|g| g.byte).unwrap();
    (mark, base)
}

/// Whether mark `m` (a story byte) is drawn on its base letter: the middle of its ink lies within
/// the letter's advance.
fn mark_on_its_base(l: &Line, m: usize) -> Result<(), String> {
    let (mark, base) = mark_and_base(l, m);
    let outline = pagenor_fonts::FontDb::global().outline(mark.face.get(), mark.gid);
    let ink = pagenor_geom::Shape::bounding_box(&*outline);
    let centre = mark.x + (ink.x0 + ink.x1) / 2.0 * mark.sx;
    let (a, b) = (base.x.min(base.x + base.adv), base.x.max(base.x + base.adv));
    if centre > a && centre < b { Ok(()) } else { Err(format!("mark {m} at {centre}, its letter at {a}..{b}")) }
}

/// A combining mark in a colour of its own still sits on its base letter (the runs shape as one)
/// and keeps its colour: colour-coded texts put single vowel marks in their own colour. Both a
/// Latin accent and Arabic vowel marks.
#[test]
fn a_mark_in_its_own_colour_stays_on_its_base() {
    let latin = "Ax\u{301}y";
    for (text, marks) in [(latin, vec![latin.find('\u{301}').unwrap()]), (VOWELLED, VOWELLED_MARKS.to_vec())] {
        let place = |colour: bool| with_coloured_marks(text, &marks, colour, 300.0, ParaAttrs::default(), |_| {});
        let (Some(plain), Some(coloured)) = (place(false), place(true)) else {
            eprintln!("skipped {text:?}: no installed font has its letters and marks");
            continue;
        };
        let (pl, cl) = (all_lines(&plain)[0], all_lines(&coloured)[0]);
        assert_eq!(pl.glyphs.len(), cl.glyphs.len(), "{text:?}");
        for &m in &marks {
            mark_on_its_base(cl, m).unwrap();
            let (mark, base) = mark_and_base(cl, m);
            assert_eq!(coloured.styles[mark.style as usize].fill, "C=100 M=0 Y=0 K=0", "{text:?}: the mark keeps its colour");
            assert_ne!(coloured.styles[base.style as usize].fill, "C=100 M=0 Y=0 K=0", "{text:?}: its letter keeps its own");
            // Where it is without the colour, relative to its letter (the shaper may round the
            // offsets of a mark in a cluster of its own a little differently).
            let offset = |(mark, base): (&PlacedGlyph, &PlacedGlyph)| (mark.x - base.x, mark.y - base.y);
            let ((x, y), (cx, cy)) = (offset(mark_and_base(pl, m)), offset((mark, base)));
            assert!((x - cx).abs() < 0.05 && (y - cy).abs() < 0.05, "{text:?}: the mark moved on its letter: {x},{y} → {cx},{cy}");
        }
    }
}

/// Tracking goes after a letter with its marks, in either direction: a mark in its own colour (a
/// cluster of its own) gets no tracking between itself and its letter, and the next letter is
/// where it is without the colour. Right to left the shaper sets a mark before its letter, which
/// is laid out after it: tracking on the mark there moved the letter off it.
#[test]
fn tracking_never_separates_a_mark_from_its_letter() {
    let latin = "Ax\u{301}y";
    for (text, marks) in [(latin, vec![latin.find('\u{301}').unwrap()]), (VOWELLED, VOWELLED_MARKS.to_vec())] {
        let place = |colour: bool| with_coloured_marks(text, &marks, colour, 300.0, ParaAttrs::default(), |f| f.over.tracking = Some(300.0));
        let (Some(plain), Some(coloured)) = (place(false), place(true)) else {
            eprintln!("skipped {text:?}: no installed font has its letters and marks");
            continue;
        };
        // The letters (not the marks) are where they are without the colour.
        let xs = |cs: &ComposedStory| {
            all_lines(cs)[0].glyphs.iter().filter(|g| !g.face.get().glyph_is_mark(g.gid)).map(|g| (g.gid, g.x, g.adv)).collect::<Vec<_>>()
        };
        let (p, c) = (xs(&plain), xs(&coloured));
        assert_eq!(p.len(), c.len(), "{text:?}");
        for (a, b) in p.iter().zip(&c) {
            assert!(a.0 == b.0 && (a.1 - b.1).abs() < 0.05 && (a.2 - b.2).abs() < 0.05, "{text:?}: {a:?} → {b:?}");
        }
        for &m in &marks {
            mark_on_its_base(all_lines(&coloured)[0], m).unwrap();
        }
    }
}

const VOWELLED_TEXT: &str = "\u{0628}\u{064E}\u{0644}\u{0650} \u{0628}\u{064E}\u{0644}\u{0650} \u{0628}\u{064E}\u{0644}\u{0650} \u{0628}\u{064E}\u{0644}\u{0650} \u{0628}\u{064E}\u{0644}\u{0650} \u{0628}\u{064E}\u{0644}\u{0650} \u{0628}\u{064E}\u{0644}\u{0650} \u{0628}\u{064E}\u{0644}\u{0650}";

fn vowelled_text_marks() -> Vec<usize> {
    VOWELLED_TEXT.char_indices().filter(|(_, c)| matches!(c, '\u{064E}' | '\u{0650}')).map(|(i, _)| i).collect()
}

/// With every character in a cluster of its own (vowel marks in their own colour), lines still
/// break where they do without the colour, never between a letter and its mark, and justified
/// letter spacing keeps each mark on its letter.
#[test]
fn line_breaks_and_justification_keep_marks_on_their_letters() {
    let marks = vowelled_text_marks();
    let para = ParaAttrs {
        align: Some(Align::RightJustified),
        direction: Some(pagenor_doc::TextDirection::RightToLeft),
        kashidas: Some(false),
        word_space_max: Some(1.0),
        letter_space_max: Some(0.5),
        ..Default::default()
    };
    let place = |colour: bool| with_coloured_marks(VOWELLED_TEXT, &marks, colour, 32.0, para.clone(), |_| {});
    let (Some(plain), Some(coloured)) = (place(false), place(true)) else {
        eprintln!("skipped: no installed font has these Arabic letters and marks");
        return;
    };
    let ranges = |cs: &ComposedStory| all_lines(cs).iter().map(|l| l.range.clone()).collect::<Vec<_>>();
    assert!(ranges(&plain).len() > 2, "it wraps: {:?}", ranges(&plain));
    assert_eq!(ranges(&coloured), ranges(&plain));
    for l in all_lines(&coloured) {
        assert!(!marks.contains(&l.range.start), "a line starts with a mark: {:?}", l.range);
        for &m in marks.iter().filter(|m| l.range.contains(m)) {
            mark_on_its_base(l, m).unwrap();
        }
    }
}

/// With every character in a cluster of its own, the caret never stops between a letter and its
/// mark (clicking, or stepping as drawn), and still stops between the letters.
#[test]
fn caret_positions_keep_a_mark_with_its_letter() {
    let marks = VOWELLED_MARKS.to_vec();
    let para = ParaAttrs { direction: Some(pagenor_doc::TextDirection::RightToLeft), ..Default::default() };
    let place = |colour: bool| with_coloured_marks(VOWELLED, &marks, colour, 300.0, para.clone(), |_| {});
    let (Some(plain), Some(coloured)) = (place(false), place(true)) else {
        eprintln!("skipped: no installed font has these Arabic letters and marks");
        return;
    };
    let steps = |cs: &ComposedStory| {
        let mut at = 0;
        let mut seen = vec![at];
        while let Some(next) = crate::visual_step(cs, at, true) {
            if seen.contains(&next) {
                break;
            }
            seen.push(next);
            at = next;
        }
        seen
    };
    let mut stops = steps(&coloured);
    stops.sort_unstable();
    assert_eq!(stops, [0, 4, 8], "between the letters, never before a mark");
    let hits: Vec<usize> = (0..120).filter_map(|i| crate::hit(&coloured, 0, Point::new(f64::from(i) * 0.5, 10.0))).collect();
    assert!(hits.iter().all(|h| !marks.contains(h)), "{hits:?}");
    assert!(plain.frames[0].lines[0].glyphs.iter().all(|g| g.gid != 0));
}

/// A generated label (a text variable) that starts with a combining mark is not a mark of the
/// source: the caret still stops before its marker.
#[test]
fn caret_stops_before_a_label_that_starts_with_a_mark() {
    use pagenor_doc::vars::{TextVariable, VarKind, var_char};
    let marker = var_char(Document::new(&NewDocument::default()).text_variables.len()).unwrap();
    let text = format!("ab{marker}c");
    let (mut d, sid, _) = doc_with(&text, Rect::new(0.0, 0.0, 300.0, 100.0), ParaAttrs::default());
    d.text_variables.push(TextVariable::new("Mark first", VarKind::Custom { text: "\u{301}x".into() }));
    assert_eq!(pagenor_doc::vars::var_index(marker), Some(d.text_variables.len() - 1));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let l = all_lines(&cs)[0];
    let at = text.find(marker).unwrap();
    assert!(l.glyphs.iter().any(|g| g.byte == at && g.generated_text.is_some()), "the label is laid out");
    let stops: Vec<usize> = crate::caret_stops(l).into_iter().map(|(p, _)| p).collect();
    assert!(stops.contains(&at), "{stops:?}");
}

/// Tracking and manual kerning stay off a letter whose mark is shaped apart: a ligature broken by
/// a change of colour ("fi") shapes the group piece by piece, and a mark in a colour of its own is
/// then a piece after its letter's. The letter took the spacing, and the mark took it again.
#[test]
fn tracking_skips_a_letter_whose_mark_is_shaped_apart() {
    let text = "fix\u{301}y";
    let mark = text.find('\u{301}').unwrap();
    let place = |colour: bool| {
        let (mut d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 300.0, 100.0), ParaAttrs::default());
        let story = d.story_mut(sid).unwrap();
        story.format_chars(0..text.len(), |f| f.over.kerning = Some(pagenor_doc::Kerning::Manual(300.0)));
        story.format_chars(1..2, |f| f.over.fill = Some("Cyan".into()));
        if colour {
            story.format_chars(mark..mark + 2, |f| f.over.fill = Some("C=100 M=0 Y=0 K=0".into()));
        }
        compose_story(&d, sid, &ComposeOptions::default())
    };
    let (plain, coloured) = (place(false), place(true));
    // The letters (not the mark) are where they are with the mark in its letter's piece. The
    // broken ligature proves the group was shaped piece by piece (tracking would turn ligatures
    // off: manual kerning adds the same spacing).
    assert!(all_lines(&plain)[0].glyphs.iter().any(|g| g.byte == 0 && g.len == 1), "f and i shaped apart");
    let letters = |cs: &ComposedStory| {
        all_lines(cs)[0].glyphs.iter().filter(|g| !g.face.get().glyph_is_mark(g.gid)).map(|g| (g.gid, g.x, g.adv)).collect::<Vec<_>>()
    };
    let (p, c) = (letters(&plain), letters(&coloured));
    assert_eq!(p.len(), c.len());
    for (a, b) in p.iter().zip(&c) {
        assert!(a.0 == b.0 && (a.1 - b.1).abs() < 0.05 && (a.2 - b.2).abs() < 0.05, "{a:?} → {b:?}");
    }
}

/// Lam-alif stays one ligature when its letters differ only in colour, as in InDesign: it takes
/// the lam's colour. (Outside Arabic a change of style still ends a ligature, see
/// `colour_change_keeps_kerning_and_ligatures_keep_colour`.)
#[test]
fn lam_alif_survives_a_colour_change() {
    let text = "\u{0644}\u{0627}";
    let set = |colour: bool| {
        let (mut d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 300.0, 100.0), ParaAttrs::default());
        d.settings.glyph_fallback = true;
        if colour {
            d.story_mut(sid).unwrap().format_chars(2..4, |f| f.over.fill = Some("Cyan".into()));
        }
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        let glyphs = &cs.frames[0].lines[0].glyphs;
        let fills: Vec<String> = glyphs.iter().map(|g| cs.styles[g.style as usize].fill.clone()).collect();
        (glyphs.iter().map(|g| (g.gid, g.byte, g.len)).collect::<Vec<_>>(), fills)
    };
    let (plain, _) = set(false);
    if plain.len() != 1 || plain[0].0 == 0 {
        eprintln!("skipped: no installed font forms the lam-alif ligature");
        return;
    }
    let (coloured, fills) = set(true);
    assert_eq!(coloured, plain, "one lam-alif");
    assert_ne!(fills[0], "Cyan", "in the lam's colour");
}

#[test]
fn small_frame_oversets() {
    let (d, sid, _) = doc_with(LOREM, Rect::new(0.0, 0.0, 200.0, 40.0), ParaAttrs::default());
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(cs.is_overset());
    let shown = cs.frames[0].range.clone();
    assert_eq!(cs.overset_at.unwrap(), shown.end.max(cs.overset_at.unwrap()).min(cs.overset_at.unwrap()));
    assert!(cs.frames[0].lines.len() <= 3);
}

#[test]
fn text_flows_through_threaded_frames() {
    let mut d = Document::new(&NewDocument::default());
    let lid = d.default_layer();
    let long = [LOREM; 4].join("\n");
    let (a, sid) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 0.0, 200.0, 120.0), lid, &long, ParaFormat::default()).unwrap();
    let (b, _) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(250.0, 0.0, 450.0, 2000.0), lid, "", ParaFormat::default()).unwrap();
    d.thread(a, b).unwrap();
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.is_overset());
    assert!(!cs.frames[0].lines.is_empty() && !cs.frames[1].lines.is_empty());
    assert_eq!(cs.frames[0].range.end, cs.frames[1].range.start.min(cs.frames[0].range.end).max(cs.frames[0].range.end));
    // The second frame's lines start at its top.
    assert!(cs.frames[1].lines[0].baseline < 20.0);
}

#[test]
fn columns_fill_left_to_right() {
    let (mut d, sid, fid) = doc_with(&[LOREM; 3].join(" "), Rect::new(0.0, 0.0, 400.0, 150.0), ParaAttrs::default());
    d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.columns = 2;
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    assert!(lines.iter().any(|l| l.column == 1));
    let c1 = lines.iter().find(|l| l.column == 1).unwrap();
    assert!(c1.x0 > 200.0);
}

#[test]
fn centered_text_is_centered() {
    let (d, sid, _) = doc_with("Hello", Rect::new(0.0, 0.0, 300.0, 100.0), ParaAttrs { align: Some(Align::Center), ..Default::default() });
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let l = &cs.frames[0].lines[0];
    let left = l.glyphs[0].x - l.x0;
    let right = l.x1 - l.end_x;
    assert!((left - right).abs() < 0.5, "{left} vs {right}");
}

#[test]
fn caret_and_hit_roundtrip() {
    let (d, sid, _) = doc_with(LOREM, Rect::new(0.0, 0.0, 200.0, 1000.0), ParaAttrs::default());
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    for pos in [0, 5, 40, 100, LOREM.len()] {
        let (fi, x, b, _, _) = caret(&cs, pos).unwrap();
        let back = hit(&cs, fi, Point::new(x + 0.1, b - 2.0)).unwrap();
        assert!((back as i64 - pos as i64).abs() <= 1, "{pos} -> {back}");
    }
}

#[test]
fn empty_story_has_one_line() {
    let (d, sid, _) = doc_with("", Rect::new(0.0, 0.0, 200.0, 100.0), ParaAttrs::default());
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert_eq!(cs.line_count(), 1);
    assert!(caret(&cs, 0).is_some());
}

#[test]
fn wrap_pushes_text_aside() {
    let (mut d, sid, _) = doc_with(&[LOREM; 2].join(" "), Rect::new(0.0, 0.0, 300.0, 800.0), ParaAttrs::default());
    let lid = d.default_layer();
    let id = ItemId(d.alloc());
    let mut it = pagenor_doc::Item::new(id, lid, pagenor_doc::Shape::Rectangle, pagenor_geom::shapes::rectangle(Rect::new(0.0, 0.0, 120.0, 60.0)));
    it.wrap.mode = WrapMode::BoundingBox;
    it.wrap.offsets = [0.0, 0.0, 6.0, 6.0];
    d.insert_item(SpreadRef::Doc(0), it, None).unwrap();
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let first = &cs.frames[0].lines[0];
    assert!(first.x0 >= 126.0 - 1e-6, "{}", first.x0);
    let below = cs.frames[0].lines.iter().find(|l| l.baseline - l.ascent > 66.0).unwrap();
    assert!(below.x0 < 1.0);
}

/// Insert rectangles with wrap, given as (bounds, [top, left, bottom, right] offsets, mode).
fn add_wrap_objects(d: &mut Document, objects: &[(Rect, [f64; 4], WrapMode)]) {
    let lid = d.default_layer();
    for &(r, offsets, mode) in objects {
        let id = ItemId(d.alloc());
        let mut it = pagenor_doc::Item::new(id, lid, pagenor_doc::Shape::Rectangle, pagenor_geom::shapes::rectangle(r));
        it.wrap.mode = mode;
        it.wrap.offsets = offsets;
        d.insert_item(SpreadRef::Doc(0), it, None).unwrap();
    }
}

/// 10 pt on 12 pt text in a 288 × 528 frame at (36, 36), with wrap objects.
fn wrap_doc(para: ParaAttrs, objects: &[(Rect, [f64; 4], WrapMode)]) -> (Document, StoryId) {
    let text = [LOREM; 6].join(" ");
    let (mut d, sid, _) = doc_with(&text, Rect::new(36.0, 36.0, 324.0, 564.0), para);
    d.story_mut(sid).unwrap().format_chars(0..text.len(), |f| {
        f.over.size = Some(10.0);
        f.over.leading = Some(pagenor_doc::Leading::Points(12.0));
    });
    add_wrap_objects(&mut d, objects);
    (d, sid)
}

/// The first line whose baseline is below the top of `ex`.
fn first_line_below<'a>(cs: &'a ComposedStory, ex: &Exclusion) -> &'a Line {
    cs.frames[0].lines.iter().find(|l| l.baseline > ex.rect.y0).unwrap()
}

/// 14 pt on 18 pt `text` in a frame from y 62.36 to 532.91 with first baseline offset Leading, so lines
/// sit at 80.36 + n × 18 (the setup measured in InDesign), with Jump Object wraps given as
/// (bounds, [top, left, bottom, right] offsets).
fn jump_doc(text: &str, objects: &[(Rect, [f64; 4])]) -> (Document, StoryId, ItemId) {
    let (mut d, sid, fid) = doc_with(text, Rect::new(36.0, 62.36, 324.0, 532.91), ParaAttrs::default());
    d.story_mut(sid).unwrap().format_chars(0..text.len(), |f| {
        f.over.size = Some(14.0);
        f.over.leading = Some(pagenor_doc::Leading::Points(18.0));
    });
    d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.first_baseline = FirstBaseline::Leading;
    let objects: Vec<_> = objects.iter().map(|&(r, o)| (r, o, WrapMode::JumpObject)).collect();
    add_wrap_objects(&mut d, &objects);
    (d, sid, fid)
}

/// Baselines of the last line above the top of the first wrap and of the first line below it.
fn around_wrap(d: &Document, sid: StoryId) -> (Option<f64>, f64) {
    let specs = frame_specs(d, sid);
    let ex = &specs[0].exclusions[0];
    let cs = compose_story(d, sid, &ComposeOptions::default());
    let lines = &cs.frames[0].lines;
    let above = lines.iter().rev().find(|l| l.baseline <= ex.rect.y0 + 1e-6).map(|l| l.baseline);
    (above, first_line_below(&cs, ex).baseline)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn jump_object_moves_the_next_line_down_by_whole_leadings() {
    // As measured: last baseline above 386.41, wrap bottom 472.77 → 494.40 (6 leadings). Here the last
    // line above is at 386.36 and the wrap ends 86.36 below it.
    let text = [LOREM; 8].join(" ");
    let (d, sid, _) = jump_doc(&text, &[(Rect::new(36.0, 395.0, 200.0, 472.72), [0.0; 4])]);
    let (above, below) = around_wrap(&d, sid);
    assert!(near(above.unwrap(), 386.36), "{above:?}");
    assert!(near(below, 386.36 + 6.0 * 18.0), "{below}");
    // The lines after it keep the leading.
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let next = cs.frames[0].lines.iter().find(|l| l.baseline > below + 1.0).unwrap();
    assert!(near(next.baseline, below + 18.0));
}

#[test]
fn jump_object_clears_the_wrap_with_the_leading_not_the_ascent() {
    // As measured: last 152.38, wrap bottom 246.90 → 278.38. Clearing the wrap with the line's ascent
    // instead of its leading would put the line one leading higher (here the wrap ends a little higher,
    // as the test font's ascent is larger).
    let text = [LOREM; 8].join(" ");
    let (d, sid, _) = jump_doc(&text, &[(Rect::new(36.0, 160.0, 324.0, 244.0), [0.0; 4])]);
    let (above, below) = around_wrap(&d, sid);
    assert!(near(above.unwrap(), 152.36), "{above:?}");
    assert!(near(below, 152.36 + 7.0 * 18.0), "{below}");
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let asc = cs.frames[0].lines[0].ascent;
    let by_ascent = (1..).map(|k| 152.36 + k as f64 * 18.0).find(|b| b - asc >= 244.0).unwrap();
    assert!(!near(by_ascent, below), "the case must tell the two rules apart ({asc})");
}

#[test]
fn jump_object_adds_space_before_once() {
    // As measured: a heading at 78.36, then a paragraph with 60 pt space before, wrap bottom 439.71 →
    // 462.36 = 78.36 + 60 + 18 × 18.
    let text = format!("Heading\n{}", [LOREM; 6].join(" "));
    let (mut d, sid, _) = jump_doc(&text, &[(Rect::new(36.0, 90.0, 324.0, 439.71), [0.0; 4])]);
    d.story_mut(sid).unwrap().format_paras(10..10, |p| p.para.space_before = Some(60.0));
    let (above, below) = around_wrap(&d, sid);
    assert!(near(above.unwrap(), 80.36), "{above:?}");
    assert!(near(below, 80.36 + 60.0 + 18.0 * 18.0), "{below}");
}

#[test]
fn jump_object_at_the_frame_top_starts_text_like_a_frame_top() {
    // As measured: wrap bottom 266.83 → first baseline 284.835 (Leading offset: one leading below).
    let text = [LOREM; 8].join(" ");
    let (mut d, sid, fid) = jump_doc(&text, &[(Rect::new(36.0, 50.0, 324.0, 266.83), [0.0; 4])]);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = &cs.frames[0].lines;
    assert!(near(lines[0].baseline, 266.83 + 18.0), "{}", lines[0].baseline);
    assert!(near(lines[1].baseline, 266.83 + 36.0), "{}", lines[1].baseline);
    // Ascent offset: the line's ascent below the wrap.
    d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.first_baseline = FirstBaseline::Ascent;
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let l = &cs.frames[0].lines[0];
    assert!(near(l.baseline, 266.83 + l.ascent), "{} vs {}", l.baseline, l.ascent);
}

#[test]
fn line_above_jump_object_stays_while_its_baseline_is_above_the_wrap() {
    let text = [LOREM; 8].join(" ");
    // The line at 386.36 hangs its descenders into the object and stays.
    let (d, sid, _) = jump_doc(&text, &[(Rect::new(36.0, 386.36, 324.0, 420.0), [0.0; 4])]);
    let (above, below) = around_wrap(&d, sid);
    assert!(near(above.unwrap(), 386.36), "{above:?}");
    assert!(near(below, 440.36), "{below}");
    // A wrap starting just above its baseline makes it jump.
    let (d, sid, _) = jump_doc(&text, &[(Rect::new(36.0, 386.3, 324.0, 420.0), [0.0; 4])]);
    let (above, below) = around_wrap(&d, sid);
    assert!(near(above.unwrap(), 368.36), "{above:?}");
    assert!(near(below, 440.36), "{below}");
}

#[test]
fn negative_jump_offsets_shrink_the_wrap() {
    let text = [LOREM; 8].join(" ");
    let (d, sid, _) = jump_doc(&text, &[(Rect::new(36.0, 300.0, 324.0, 500.0), [-20.0, 0.0, -30.0, 0.0])]);
    let specs = frame_specs(&d, sid);
    let r = specs[0].exclusions[0].rect;
    assert!(near(r.y0, 320.0) && near(r.y1, 470.0), "{r:?}");
    let (above, below) = around_wrap(&d, sid);
    assert!(near(above.unwrap(), 314.36), "{above:?}");
    assert!(near(below, 494.36), "{below}");
}

#[test]
fn jump_object_down_to_the_frame_bottom_sends_text_to_the_next_frame() {
    let text = [LOREM; 8].join(" ");
    let (mut d, sid, a) = jump_doc(&text, &[(Rect::new(36.0, 300.0, 324.0, 540.0), [0.0; 4])]);
    let lid = d.default_layer();
    let (b, _) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(350.0, 62.36, 550.0, 532.91), lid, "", ParaFormat::default()).unwrap();
    d.item_mut(b).unwrap().text_frame_mut().unwrap().options.first_baseline = FirstBaseline::Leading;
    d.thread(a, b).unwrap();
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let last = cs.frames[0].lines.last().unwrap();
    assert!(near(last.baseline, 296.36), "{}", last.baseline);
    assert!(near(cs.frames[1].lines[0].baseline, 62.36 + 18.0), "{}", cs.frames[1].lines[0].baseline);
    assert_eq!(cs.frames[0].range.end, cs.frames[1].range.start);
}

#[test]
fn full_width_bounding_box_wrap_resumes_exactly_below() {
    // A bounding-box wrap across the whole column leaves no slot: the line jumps it like Jump Object.
    let (d, sid) = wrap_doc(ParaAttrs::default(), &[(Rect::new(20.0, 100.0, 340.0, 150.25), [0.0; 4], WrapMode::BoundingBox)]);
    let specs = frame_specs(&d, sid);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let ex = &specs[0].exclusions[0];
    let l = first_line_below(&cs, ex);
    assert!((l.baseline - l.ascent - ex.rect.y1).abs() < 0.01, "{} vs {}", l.baseline - l.ascent, ex.rect.y1);
    // A slot narrower than 1.5 × the size is no slot either.
    let (d, sid) = wrap_doc(ParaAttrs::default(), &[(Rect::new(50.0, 100.0, 340.0, 150.25), [0.0; 4], WrapMode::BoundingBox)]);
    let specs = frame_specs(&d, sid);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let ex = &specs[0].exclusions[0];
    let l = first_line_below(&cs, ex);
    assert!((l.baseline - l.ascent - ex.rect.y1).abs() < 0.01, "{} vs {}", l.baseline - l.ascent, ex.rect.y1);
}

#[test]
fn jump_object_keeps_grid_aligned_lines_on_the_grid() {
    // The wrap ends at 166.5, off the 12 pt grid; a second object blocks the grid line the line jumps
    // to, so the line moves on to the grid line after that object.
    let objects = [
        (Rect::new(36.0, 100.0, 200.0, 160.5), [0.0, 0.0, 6.0, 0.0], WrapMode::JumpObject),
        (Rect::new(250.0, 178.0, 324.0, 190.0), [0.0; 4], WrapMode::JumpObject),
    ];
    let (d, sid) = wrap_doc(ParaAttrs { grid_align: Some(GridAlign::AllLines), ..Default::default() }, &objects);
    let specs = frame_specs(&d, sid);
    let (g0, inc) = specs[0].grid.unwrap();
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let on_grid = |b: f64| (((b - g0) / inc).round() * inc + g0 - b).abs() < 1e-6;
    let lines = &cs.frames[0].lines;
    assert!(lines.iter().all(|l| on_grid(l.baseline)), "{:?}", lines.iter().map(|l| l.baseline).collect::<Vec<_>>());
    let exs = &specs[0].exclusions;
    let l = first_line_below(&cs, &exs[0]);
    // Naive oracle: the first grid line whose leading band clears the objects.
    let clear = |b: f64, exs: &[Exclusion]| exs.iter().all(|e| b <= e.rect.y0 || b - l.leading >= e.rect.y1);
    let want = |exs: &[Exclusion]| (0..).map(|n| g0 + n as f64 * inc).find(|&b| b > exs[0].rect.y0 && clear(b, exs)).unwrap();
    assert!((l.baseline - want(exs)).abs() < 1e-6, "baseline {} should be on grid line {}", l.baseline, want(exs));
    assert!(want(&exs[..1]) < want(exs), "the second object pushed the line again");

    // First line only: a later line of the paragraph jumps by whole leadings from the line above.
    let (d, sid) = wrap_doc(ParaAttrs { grid_align: Some(GridAlign::FirstLineOnly), ..Default::default() }, &objects[..1]);
    let specs = frame_specs(&d, sid);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let ex = &specs[0].exclusions[0];
    let l = first_line_below(&cs, ex);
    assert!(!l.first_in_para);
    let above = cs.frames[0].lines.iter().rev().find(|a| a.baseline <= ex.rect.y0).unwrap().baseline;
    let want = (1..).map(|k| above + k as f64 * 12.0).find(|b| b - 12.0 >= ex.rect.y1).unwrap();
    assert!((l.baseline - want).abs() < 1e-6, "{} vs {want}", l.baseline);
}

#[test]
fn hostile_wrap_geometry_terminates() {
    let (d, sid) = wrap_doc(ParaAttrs { grid_align: Some(GridAlign::AllLines), ..Default::default() }, &[]);
    let mut specs = frame_specs(&d, sid);
    let ex = |x0: f64, y0: f64, x1: f64, y1: f64, mode| Exclusion {
        rect: Rect::new(x0, y0, x1, y1),
        mode,
        side: Default::default(),
        contour: None,
        after: None,
    };
    let f = &mut specs[0];
    f.exclusions.push(ex(f64::NAN, f64::NAN, f64::NAN, f64::NAN, WrapMode::JumpObject));
    f.exclusions.push(ex(-1e308, 300.0, 1e308, f64::INFINITY, WrapMode::JumpObject));
    f.exclusions.push(ex(0.0, f64::NEG_INFINITY, 400.0, 40.0, WrapMode::BoundingBox));
    // A wall of overlapping strips, each ending 0.25 pt below the previous.
    for i in 0..3000 {
        let y = 60.0 + i as f64 * 0.25;
        f.exclusions.push(ex(0.0, y, 400.0, y + 1.0, if i % 2 == 0 { WrapMode::JumpObject } else { WrapMode::BoundingBox }));
    }
    f.grid = Some((0.0, 1e-300));
    let story = d.story(sid).unwrap();
    let cs = compose(&d, story, &specs, &ComposeOptions::default());
    assert!(cs.is_overset());
    for l in &cs.frames[0].lines {
        assert!(l.baseline.is_finite() && l.baseline - l.ascent >= 40.0 && l.baseline + l.descent <= 300.0, "{}", l.baseline);
    }
}

/// A text frame (0,0)-(300,800) with an ellipse (110,100)-(190,200) wrapped as `mode`/`side`.
fn doc_with_ellipse(mode: WrapMode, side: WrapSide) -> (Document, StoryId) {
    let (mut d, sid, _) = doc_with(&[LOREM; 4].join(" "), Rect::new(0.0, 0.0, 300.0, 800.0), ParaAttrs::default());
    let lid = d.default_layer();
    let id = ItemId(d.alloc());
    let mut it = pagenor_doc::Item::new(id, lid, pagenor_doc::Shape::Oval, pagenor_geom::shapes::ellipse(Rect::new(110.0, 100.0, 190.0, 200.0)));
    it.wrap.mode = mode;
    it.wrap.side = side;
    it.wrap.offsets = [4.0; 4];
    d.insert_item(SpreadRef::Doc(0), it, None).unwrap();
    (d, sid)
}

#[test]
fn wrap_on_both_sides_sets_text_left_then_right_of_the_object() {
    let (d, sid) = doc_with_ellipse(WrapMode::Contour, WrapSide::BothSides);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = &cs.frames[0].lines;
    let pairs: Vec<(&Line, &Line)> = lines.windows(2).filter(|w| w[0].baseline == w[1].baseline).map(|w| (&w[0], &w[1])).collect();
    assert!(pairs.len() >= 4, "{} lines share a baseline", pairs.len());
    let ex = &frame_specs(&d, sid)[0].exclusions[0];
    for (l, r) in &pairs {
        // Left segment, then the right one; the text runs on from one to the other.
        assert!(l.x1 < 150.0 && r.x0 > 150.0, "{} {}", l.x1, r.x0);
        assert_eq!(l.range.end, r.range.start);
        // No glyph inside the wrapped outline at its line.
        let (a, b) = ex.contour.as_ref().unwrap().band_extent(l.baseline - l.ascent, l.baseline + l.descent).unwrap();
        let n = l.glyphs.len().saturating_sub(1);
        // The left segment's last glyph may be the space the line breaks at.
        for g in l.glyphs.iter().take(n).chain(&r.glyphs).filter(|g| g.visible) {
            assert!(g.x + g.adv <= a + 0.5 || g.x >= b - 0.5, "glyph at {}..{} in {a}..{b}", g.x, g.x + g.adv);
        }
    }
    // Lines beside the narrow top of the ellipse reach closer to its centre than those at its middle.
    let mid = pairs.iter().map(|(l, _)| l.x1).fold(f64::INFINITY, f64::min);
    let top = pairs.first().unwrap().0.x1;
    assert!(top > mid + 5.0, "top {top}, middle {mid}");
    assert!(!cs.is_overset());
}

#[test]
fn one_sided_wrap_leaves_the_other_side_empty() {
    for (side, right) in [(WrapSide::RightSide, true), (WrapSide::LeftSide, false), (WrapSide::LargestArea, false)] {
        let (d, sid) = doc_with_ellipse(WrapMode::BoundingBox, side);
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        let beside: Vec<&Line> = cs.frames[0].lines.iter().filter(|l| l.baseline - l.ascent < 200.0 && l.baseline + l.descent > 100.0).collect();
        assert!(!beside.is_empty());
        let mut rows: Vec<f64> = beside.iter().map(|l| l.baseline).collect();
        rows.dedup();
        assert_eq!(rows.len(), beside.len(), "{side:?}: one segment per line");
        for l in beside {
            assert!(if right { l.x0 >= 194.0 - 1e-6 } else { l.x1 <= 106.0 + 1e-6 }, "{side:?}: {}..{}", l.x0, l.x1);
        }
    }
}

#[test]
fn contour_wrap_follows_the_outline_band_by_band() {
    let (d, sid) = doc_with_ellipse(WrapMode::Contour, WrapSide::BothSides);
    let ex = &frame_specs(&d, sid)[0].exclusions[0];
    let c = ex.contour.as_ref().unwrap();
    let width = |y0: f64, y1: f64| c.band_extent(y0, y1).map_or(0.0, |(a, b)| b - a);
    let (top, mid, bottom) = (width(100.0, 104.0), width(146.0, 154.0), width(196.0, 200.0));
    // 80 wide plus the 4 pt offset each side at the middle; much narrower at the ends.
    assert!((mid - 88.0).abs() < 0.5, "{mid}");
    assert!(top < mid - 20.0 && bottom < mid - 20.0, "{top} {mid} {bottom}");
    // The band is the line's height, not its baseline: a band reaching the middle is full width.
    assert!((width(120.0, 150.0) - 88.0).abs() < 0.5);
    // Outside the outline and its offset: no block.
    assert!(c.band_extent(205.0, 210.0).is_none());
    // A bounding-box wrap blocks the rectangle at every band.
    let (d, sid) = doc_with_ellipse(WrapMode::BoundingBox, WrapSide::BothSides);
    let ex = &frame_specs(&d, sid)[0].exclusions[0];
    assert!(ex.contour.is_none());
    assert_eq!(ex.rect, Rect::new(106.0, 96.0, 194.0, 204.0));
}

#[test]
fn paragraph_composer_is_no_worse_than_greedy() {
    // Sum of squared slack over lines (excluding last) should not exceed the greedy result.
    let measure = 180.0;
    let mk = |c: pagenor_doc::Composer| {
        let (d, sid, _) = doc_with(
            &[LOREM; 2].join(" "),
            Rect::new(0.0, 0.0, measure, 4000.0),
            ParaAttrs { composer: Some(c), hyphenate: Some(false), ..Default::default() },
        );
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        let lines = all_lines(&cs);
        let n = lines.len();
        lines[..n - 1].iter().map(|l| (l.x1 - l.end_x).powi(2)).sum::<f64>()
    };
    let kp = mk(pagenor_doc::Composer::Paragraph);
    let gr = mk(pagenor_doc::Composer::SingleLine);
    assert!(kp <= gr * 1.05 + 1.0, "kp {kp} greedy {gr}");
}

#[test]
fn tabs_align_to_stops() {
    let pa = ParaAttrs {
        tabs: Some(vec![pagenor_doc::TabStop { position: 100.0, align: TabAlign::Right, leader: String::new(), align_on: String::new() }]),
        ..Default::default()
    };
    let (d, sid, _) = doc_with("Name\t42", Rect::new(0.0, 0.0, 300.0, 100.0), pa);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let l = &cs.frames[0].lines[0];
    assert!((l.end_x - 100.0).abs() < 0.5, "{}", l.end_x);
}

const SWATCH_TEXT: &str = "Color holds it all together. A restrained palette of two or three swatches, applied consistently to headlines, rules and backgrounds, gives a publication its voice. Spot inks, tints and gradients are all just named swatches, so a single change ripples through every page.";

/// Worst word-space ratio (excluding last lines) of `text` in a narrow justified column.
fn narrow_worst(para: ParaAttrs) -> f64 {
    let para = ParaAttrs { align: Some(Align::LeftJustified), first_line_indent: Some(12.0), hyph_min_word: Some(6), ..para };
    let mut d = Document::new(&NewDocument::default());
    let lid = d.default_layer();
    let (_, sid) = d
        .add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 0.0, 170.67, 2000.0), lid, SWATCH_TEXT, ParaFormat { para, ..Default::default() })
        .unwrap();
    d.story_mut(sid).unwrap().format_chars(0..SWATCH_TEXT.len(), |f| f.over.size = Some(9.75));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let mut worst = 0.0f64;
    for l in all_lines(&cs) {
        eprintln!("{:5.2} {}", l.spacing, &SWATCH_TEXT[l.range.clone()]);
        assert!(l.end_x <= l.x1 + 0.5, "overfull line");
        if !l.last_in_para {
            assert!((l.end_x - l.x1).abs() < 0.6, "justified line ends at {} not {}", l.end_x, l.x1);
            worst = worst.max(l.spacing);
        }
    }
    worst
}

#[test]
fn justified_narrow_column_has_no_extreme_lines() {
    // Word spacing only (InDesign's defaults: letter spacing 0%, glyph scaling 100%). The first
    // line can't do better than ~2.7: "…together. A re-" is the longest first line that fits.
    let words_only = narrow_worst(ParaAttrs::default());
    assert!(words_only < 4.5, "loose line ratio {words_only}");
    // A typical magazine body setup: letter spacing −5…10% and glyph scaling 97…103% absorb the rest.
    let full = narrow_worst(ParaAttrs {
        letter_space_min: Some(-0.05),
        letter_space_max: Some(0.10),
        glyph_scale_min: Some(0.97),
        glyph_scale_max: Some(1.03),
        ..Default::default()
    });
    assert!(full < 2.0, "loose line ratio {full}");
}

#[test]
fn glyph_scaling_and_letter_spacing_are_applied() {
    let para = ParaAttrs {
        align: Some(Align::LeftJustified),
        hyphenate: Some(false),
        letter_space_min: Some(-0.05),
        letter_space_max: Some(0.2),
        glyph_scale_min: Some(0.95),
        glyph_scale_max: Some(1.05),
        ..Default::default()
    };
    let text = CORPUS.join(" ");
    let (d, sid, _) = doc_with(&text, Rect::new(0.0, 0.0, 150.0, 20000.0), para.clone());
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    let mut scaled = false;
    let mut sum = 0.0;
    for l in &lines[..lines.len() - 1] {
        assert!((l.end_x - l.x1).abs() < 0.6, "justified line ends at {} not {}", l.end_x, l.x1);
        sum += l.spacing;
        let k = 12.0 / l.glyphs[0].face.upem;
        scaled |= l.glyphs.iter().any(|g| g.visible && (g.sx / k - 1.0).abs() > 1e-3);
    }
    assert!(scaled, "some line uses glyph scaling");
    // Word spaces stay closer to their desired width than with word spacing alone.
    let plain = ParaAttrs { align: Some(Align::LeftJustified), hyphenate: Some(false), ..Default::default() };
    let (d, sid, _) = doc_with(&text, Rect::new(0.0, 0.0, 150.0, 20000.0), plain);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let pl = all_lines(&cs);
    let plain_avg = pl[..pl.len() - 1].iter().map(|l| l.spacing).sum::<f64>() / (pl.len() - 1) as f64;
    let avg = sum / (lines.len() - 1) as f64;
    assert!(avg < plain_avg - 0.1, "with tiers {avg:.3}, words only {plain_avg:.3}");
    // Desired values apply to every line, including ragged text.
    let wide = |ls: f64| {
        let (d, sid, _) =
            doc_with("Hello world", Rect::new(0.0, 0.0, 300.0, 100.0), ParaAttrs { letter_space_desired: Some(ls), ..Default::default() });
        compose_story(&d, sid, &ComposeOptions::default()).frames[0].lines[0].end_x
    };
    assert!(wide(0.5) > wide(0.0) + 10.0 * 0.5 * 2.0);
}

/// Width of `text` set at 48 pt with `kerning`, and the advance of each visible glyph.
fn set_with_kerning(text: &str, kerning: pagenor_doc::Kerning) -> (f64, Vec<(char, f64)>) {
    let (mut d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 2000.0, 200.0), ParaAttrs::default());
    d.story_mut(sid).unwrap().format_chars(0..text.len(), |f| {
        f.over.size = Some(48.0);
        f.over.kerning = Some(kerning);
    });
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let l = &cs.frames[0].lines[0];
    let advs = l.glyphs.iter().filter(|g| g.visible).map(|g| (text[g.byte..].chars().next().unwrap_or(' '), g.adv)).collect();
    (l.end_x - l.x0, advs)
}

#[test]
fn optical_kerning_closes_open_pairs_and_leaves_stems() {
    use pagenor_doc::Kerning;
    // `AV` and `To` set tighter than unkerned; `nn`, the reference pair, stays as the font set it.
    for pair in ["AV", "To", "r."] {
        let (none, _) = set_with_kerning(pair, Kerning::None);
        let (optical, _) = set_with_kerning(pair, Kerning::Optical);
        assert!(optical < none - 0.5, "{pair}: optical {optical:.2} vs none {none:.2}");
    }
    let (none, _) = set_with_kerning("nn", Kerning::None);
    let (optical, _) = set_with_kerning("nn", Kerning::Optical);
    assert!((none - optical).abs() < 48.0 * 0.02, "nn: optical {optical:.2} vs none {none:.2}");
    // Optical is measured, not the font's pairs: `HH` has no kern pair but its gap is wider
    // than `nn`'s, so it closes up under Optical and not under Metrics.
    let (metrics, _) = set_with_kerning("HH", Kerning::Metrics);
    let (optical, _) = set_with_kerning("HH", Kerning::Optical);
    assert!(optical < metrics - 0.5, "HH: optical {optical:.2} vs metrics {metrics:.2}");
}

#[test]
fn optical_kerning_is_bounded_and_skips_spaces() {
    use pagenor_doc::Kerning;
    let text = "Sphinx of black quartz, judge my vow. 1997 “Park” AWAY";
    let (_, none) = set_with_kerning(text, Kerning::None);
    let (_, optical) = set_with_kerning(text, Kerning::Optical);
    assert_eq!(none.len(), optical.len());
    for ((c, a), (_, b)) in none.iter().zip(&optical) {
        let em = (b - a) / 48.0;
        assert!((-0.12 - 1e-6..=0.06 + 1e-6).contains(&em), "{c:?}: {em:.3} em");
        if c.is_whitespace() {
            assert!((a - b).abs() < 1e-9, "space before a word keeps its width");
        }
    }
    // The glyph before a space is not kerned against it either.
    let (_, none) = set_with_kerning("r ", Kerning::None);
    let (_, optical) = set_with_kerning("r ", Kerning::Optical);
    assert!((none[0].1 - optical[0].1).abs() < 1e-9);
}

#[test]
fn optical_kerning_leaves_dash_pairs_alone() {
    use pagenor_doc::Kerning;
    // Two bars end to end have a near-zero ink gap; pulling them towards the stem gap would
    // break `--` and the double em dash `——` that Chinese sets as one continuous rule.
    for text in ["--", "\u{2014}\u{2014}", "a--b", "\u{2013}\u{2013}"] {
        let (none_w, none) = set_with_kerning(text, Kerning::None);
        let (optical_w, optical) = set_with_kerning(text, Kerning::Optical);
        assert!((none_w - optical_w).abs() < 1e-9, "{text:?}: optical {optical_w:.3} vs none {none_w:.3}");
        for ((c, a), (_, b)) in none.iter().zip(&optical) {
            assert!((a - b).abs() < 1e-9, "{text:?} {c:?}: {a:.3} vs {b:.3}");
        }
    }
}

#[test]
fn hyphen_limit_is_a_hard_constraint() {
    let text = CORPUS.join(" ");
    for limit in [1u32, 2] {
        let para = ParaAttrs { align: Some(Align::LeftJustified), hyph_limit: Some(limit), hyph_weight: Some(0.0), ..Default::default() };
        let (d, sid, _) = doc_with(&text, Rect::new(0.0, 0.0, 130.0, 100_000.0), para);
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        let mut run = 0;
        let mut any = false;
        for l in all_lines(&cs) {
            run = if l.hyphenated { run + 1 } else { 0 };
            any |= l.hyphenated;
            assert!(run <= limit, "{run} consecutive hyphens with limit {limit}");
        }
        assert!(any);
    }
}

#[test]
fn hyphenation_zone_limits_ragged_hyphens() {
    let text = CORPUS.join(" ");
    let count = |zone: f64, composer: pagenor_doc::Composer| {
        let para =
            ParaAttrs { align: Some(Align::Left), hyph_zone: Some(zone), composer: Some(composer), hyph_weight: Some(0.0), ..Default::default() };
        let (d, sid, _) = doc_with(&text, Rect::new(0.0, 0.0, 110.0, 100_000.0), para);
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        all_lines(&cs).iter().filter(|l| l.hyphenated).count()
    };
    for c in [pagenor_doc::Composer::Paragraph, pagenor_doc::Composer::SingleLine] {
        let (free, zoned, huge) = (count(0.0, c), count(36.0, c), count(1000.0, c));
        // A huge zone leaves only words that start a line (no space to break at) hyphenable.
        assert!(free > 0 && zoned <= free && huge * 4 <= free, "{c:?}: {free} {zoned} {huge}");
    }
}

#[test]
fn discretionary_hyphen_replaces_automatic_points() {
    let text = "aaaa bbbb cccc extraordi\u{AD}narily dddd eeee";
    let para = ParaAttrs { align: Some(Align::Left), ..Default::default() };
    let (d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 120.0, 1000.0), para);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let soft = text.find('\u{AD}').unwrap();
    for l in all_lines(&cs) {
        if l.hyphenated {
            let last = l.glyphs.iter().rfind(|g| g.len > 0).unwrap();
            assert!(last.byte + last.len >= soft && last.byte <= soft + 2, "{:?}", &text[l.range.clone()]);
        }
    }
    // Hyphenation points of the word itself: none besides the discretionary one.
    let lines = all_lines(&cs);
    assert!(lines.iter().filter(|l| l.hyphenated).count() <= 1);
}

#[test]
fn hyphenation_skips_a_no_break_word_at_the_start() {
    // Used to index before the first glyph and panic.
    let text = "Extraordinarily long words wrap in a narrow column";
    let (mut d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 60.0, 1000.0), ParaAttrs::default());
    d.story_mut(sid).unwrap().format_chars(0..15, |f| f.over.no_break = Some(true));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    // The no-break word stays whole on the first line.
    let first = all_lines(&cs)[0];
    assert!(!first.hyphenated && first.range.end >= 15, "{:?}", &text[first.range.clone()]);
}

/// Natural advance of each glyph of `text` by byte, and a frame width that puts the first three
/// words on a justified line with one word space of extra to share.
fn three_word_measure(text: &str) -> (std::collections::HashMap<usize, f64>, f64) {
    let (d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 1000.0, 100.0), ParaAttrs::default());
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let line = all_lines(&cs)[0];
    let adv = line.glyphs.iter().map(|g| (g.byte, g.adv)).collect::<std::collections::HashMap<_, _>>();
    let third_end = text.find(" dddd").unwrap();
    let gap = line.glyphs.iter().find(|g| g.byte == third_end).unwrap();
    (adv, gap.x - line.x0 + gap.adv + 2.0 * line.x0)
}

fn justified_first_line(text: &str, width: f64, no_break: Option<std::ops::Range<usize>>) -> Line {
    let para = ParaAttrs { align: Some(Align::LeftJustified), word_space_max: Some(4.0), ..Default::default() };
    let (mut d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, width, 1000.0), para);
    if let Some(run) = no_break {
        d.story_mut(sid).unwrap().format_chars(run, |f| f.over.no_break = Some(true));
    }
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let line = all_lines(&cs)[0].clone();
    assert!((line.end_x - line.x1).abs() < 0.1, "line ends at {} not {}", line.end_x, line.x1);
    line
}

#[test]
fn no_break_spaces_stretch_on_justified_lines() {
    let text = "aaaa bbbb cccc dddd eeee ffff gggg hhhh";
    let (natural, width) = three_word_measure(text);
    // The run holds one of the line's two spaces, then both.
    for run in [0..9, 0..14] {
        let line = justified_first_line(text, width, Some(run.clone()));
        assert_eq!(text[line.range.clone()].trim_end(), "aaaa bbbb cccc");
        let words = line.glyphs.iter().filter(|g| g.byte < 14);
        let (spaces, letters): (Vec<_>, Vec<_>) = words.partition(|g| text.as_bytes()[g.byte] == b' ');
        assert_eq!(spaces.len(), 2);
        for s in &spaces {
            assert!(s.adv > natural[&s.byte] + 1.0 && (s.adv - spaces[0].adv).abs() < 1e-6, "run {run:?}: space at {} is {}", s.byte, s.adv);
        }
        for g in letters {
            assert!((g.adv - natural[&g.byte]).abs() < 1e-6, "run {run:?}: letter at {} is {}", g.byte, g.adv);
        }
    }
}

#[test]
fn nonbreaking_space_stretches_and_fixed_width_one_does_not() {
    for (nb, stretches) in [('\u{A0}', true), ('\u{202F}', false)] {
        let text = format!("aaaa{nb}bbbb cccc dddd eeee ffff gggg hhhh");
        let (natural, width) = three_word_measure(&text);
        let line = justified_first_line(&text, width, None);
        let nb_glyph = line.glyphs.iter().find(|g| g.byte == 4).unwrap();
        let space = line.glyphs.iter().find(|g| text.as_bytes()[g.byte] == b' ').unwrap();
        assert!(space.adv > natural[&space.byte] + 1.0);
        if stretches {
            assert!((nb_glyph.adv - space.adv).abs() < 1e-6, "{nb:?}: {} vs {}", nb_glyph.adv, space.adv);
        } else {
            assert!((nb_glyph.adv - natural[&4]).abs() < 1e-6, "{nb:?}: {} vs {}", nb_glyph.adv, natural[&4]);
        }
    }
}

#[test]
fn jidori_run_keeps_its_width_on_a_justified_line() {
    fn first_line(text: &str, width: f64, para: ParaAttrs, run: std::ops::Range<usize>) -> Line {
        let (mut d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, width, 1000.0), para);
        d.story_mut(sid).unwrap().format_chars(run, |f| f.over.jidori = Some(6));
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        all_lines(&cs)[0].clone()
    }
    for sp in ['\u{A0}', ' '] {
        let text = format!("aa{sp}aa bbbb cccc dddd eeee ffff gggg hhhh");
        let run = 0..4 + sp.len_utf8();
        let run_width = |l: &Line| l.glyphs.iter().filter(|g| run.contains(&g.byte)).map(|g| g.adv).sum::<f64>();
        let ragged = first_line(&text, 1000.0, ParaAttrs::default(), run.clone());
        let gap = ragged.glyphs.iter().find(|g| g.byte == text.find(" dddd").unwrap()).unwrap();
        let width = gap.x - ragged.x0 + gap.adv + 2.0 * ragged.x0;
        let para = ParaAttrs { align: Some(Align::LeftJustified), word_space_max: Some(4.0), ..Default::default() };
        let line = first_line(&text, width, para, run.clone());
        assert_eq!(text[line.range.clone()].trim_end(), format!("aa{sp}aa bbbb cccc"));
        assert!((line.end_x - line.x1).abs() < 0.1, "{sp:?}: line ends at {} not {}", line.end_x, line.x1);
        assert!((run_width(&line) - run_width(&ragged)).abs() < 1e-6, "{sp:?}: run is {} not {}", run_width(&line), run_width(&ragged));
    }
}

#[test]
fn nonbreaking_space_alone_fills_a_justified_line() {
    let text = "10\u{A0}km 1234";
    let (d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 1000.0, 100.0), ParaAttrs::default());
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let ragged = all_lines(&cs)[0];
    let natural = ragged.glyphs.iter().map(|g| (g.byte, g.adv)).collect::<std::collections::HashMap<_, _>>();
    let m = ragged.glyphs.iter().find(|g| g.byte == 5).unwrap();
    let width = m.x - ragged.x0 + m.adv + 15.0 + 2.0 * ragged.x0;
    let line = justified_first_line(text, width, None);
    assert_eq!(text[line.range.clone()].trim_end(), "10\u{A0}km");
    for g in line.glyphs.iter().filter(|g| g.byte < 6) {
        if g.byte == 2 {
            assert!((g.adv - natural[&2] - 15.0).abs() < 0.1, "U+00A0 is {}", g.adv);
        } else {
            assert!((g.adv - natural[&g.byte]).abs() < 1e-6, "glyph at {} is {}", g.byte, g.adv);
        }
    }
}

/// Story of `n` one-line filler paragraphs followed by `extra` paragraphs, in a 2-column frame.
fn keep_doc(fillers: usize, extra: &[&str], height: f64) -> (Document, StoryId, Vec<usize>) {
    let mut parts: Vec<String> = (0..fillers).map(|k| format!("Filler {k}")).collect();
    parts.extend(extra.iter().map(|s| s.to_string()));
    let text = parts.join("\n");
    let (mut d, sid, fid) = doc_with(&text, Rect::new(0.0, 0.0, 400.0, height), ParaAttrs::default());
    d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.columns = 2;
    (d, sid, (0..parts.len()).collect())
}

fn column_of_para(cs: &ComposedStory, pi: usize) -> Vec<u32> {
    all_lines(cs).iter().filter(|l| l.para == pi).map(|l| l.column).collect()
}

/// Lines that fit in one column of the keep test frame.
fn lines_per_column(height: f64) -> usize {
    let (d, sid, _) = keep_doc(60, &[], height);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    all_lines(&cs).iter().filter(|l| l.column == 0).count()
}

#[test]
fn keep_with_next_moves_a_heading() {
    let h = 200.0;
    let n = lines_per_column(h);
    let body = "Body text that follows the heading.";
    let (mut d, sid, _) = keep_doc(n - 1, &["Heading", body], h);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert_eq!(column_of_para(&cs, n - 1), vec![0], "without keeps the heading ends column 0");
    d.story_mut(sid).unwrap().paras[n - 1].para.keep_with_next = Some(1);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert_eq!(column_of_para(&cs, n - 1), vec![1]);
    assert_eq!(column_of_para(&cs, n), vec![1]);
    assert_eq!(column_of_para(&cs, n - 2), vec![0]);
}

/// A heading that would end a column moves to the next one when the body after it keeps with it.
#[test]
fn keep_with_previous_moves_the_heading_before_it() {
    let h = 200.0;
    let n = lines_per_column(h);
    let body = "Body text that follows the heading.";
    let (mut d, sid, _) = keep_doc(n - 1, &["Heading", body], h);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert_eq!(column_of_para(&cs, n - 1), vec![0], "without keeps the heading ends column 0");
    d.story_mut(sid).unwrap().paras[n].para.keep_with_previous = Some(true);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert_eq!(column_of_para(&cs, n - 1), vec![1], "the body pulls its heading along");
    assert_eq!(column_of_para(&cs, n), vec![1]);
    assert_eq!(column_of_para(&cs, n - 2), vec![0]);
}

/// Heading, then a description and an example that each keep with the paragraph before them:
/// when the example doesn't fit, all three go to the next column.
#[test]
fn keep_with_previous_chain_moves_together() {
    let h = 200.0;
    let n = lines_per_column(h);
    let (mut d, sid, _) = keep_doc(n - 2, &["Heading", "Description", "Example"], h);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert_eq!(column_of_para(&cs, n), vec![1], "without keeps only the example moves");
    {
        let paras = &mut d.story_mut(sid).unwrap().paras;
        paras[n - 1].para.keep_with_previous = Some(true);
        paras[n].para.keep_with_previous = Some(true);
    }
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    for p in n - 2..=n {
        assert_eq!(column_of_para(&cs, p), vec![1], "paragraph {p} moves with the chain");
    }
    assert_eq!(column_of_para(&cs, n - 3), vec![0]);
}

/// Heading, a paragraph that tracked changes delete, then a body that keeps with the
/// previous paragraph: the deleted paragraph takes no room, so the body keeps with the heading.
#[test]
fn keep_with_previous_skips_a_deleted_paragraph() {
    let h = 200.0;
    let n = lines_per_column(h);
    let (mut d, sid, _) = keep_doc(n - 1, &["Heading", "Removed", "Body text that follows the heading."], h);
    {
        let st = d.story_mut(sid).unwrap();
        let removed = st.para_ranges()[n].clone();
        st.format_chars(removed.start..removed.end + 1, |f| f.over.change = Some(pagenor_doc::ChangeMark::Deleted));
        st.paras[n + 1].para.keep_with_previous = Some(true);
    }
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert_eq!(column_of_para(&cs, n - 1), vec![1], "the body pulls its heading along past the deleted paragraph");
    assert_eq!(column_of_para(&cs, n + 1), vec![1]);
    assert!(all_lines(&cs).iter().all(|l| !l.keep_violation), "the keep is met");
}

/// Fillers, a one-row table, then a body that keeps with the table: find a filler count where
/// the table ends column 0 and the body starts column 1, then the keep moves the table too.
#[test]
fn keep_with_previous_moves_a_table_before_it() {
    let h = 200.0;
    let n = lines_per_column(h);
    let build = |fillers: usize, keep: bool, height: f64| {
        let (mut d, sid, _) = keep_doc(fillers, &[], h);
        let st = d.story_mut(sid).unwrap();
        let mut t = pagenor_doc::Table::new(77, 1, 1, 0, 0, 150.0);
        t.rows[0].mode = pagenor_doc::RowHeightMode::Exactly;
        t.rows[0].height = height;
        st.insert_table(st.len(), t);
        st.insert(st.len(), "Body after the table.");
        let last = st.paras.len() - 1;
        if keep {
            st.paras[last].para.keep_with_previous = Some(true);
        }
        d.check().unwrap();
        (d, sid, last)
    };
    let table_column = |cs: &ComposedStory| cs.frames.iter().flat_map(|f| &f.tables).map(|t| t.column).next().unwrap();
    let (fillers, height) = (n.saturating_sub(6)..=n + 3)
        .flat_map(|k| [4.0, 10.0, 16.0, 22.0, 28.0].map(|height| (k, height)))
        .find(|&(k, height)| {
            let (d, sid, last) = build(k, false, height);
            let cs = compose_story(&d, sid, &ComposeOptions::default());
            table_column(&cs) == 0 && column_of_para(&cs, last) == vec![1]
        })
        .expect("a filler count leaves the table at the bottom of column 0");
    let (d, sid, last) = build(fillers, true, height);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert_eq!(table_column(&cs), 1, "the body pulls the table along");
    assert_eq!(column_of_para(&cs, last), vec![1]);
    assert!(all_lines(&cs).iter().all(|l| !l.keep_violation), "the keep is met");
}

/// Keep with Previous on a story's first paragraph has nothing to keep with and changes nothing.
#[test]
fn keep_with_previous_on_the_first_paragraph_is_harmless() {
    let (mut d, sid, _) = keep_doc(3, &[], 200.0);
    d.story_mut(sid).unwrap().paras[0].para.keep_with_previous = Some(true);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert_eq!(column_of_para(&cs, 0), vec![0]);
}

#[test]
fn keep_lines_together_moves_the_paragraph() {
    let h = 200.0;
    let n = lines_per_column(h);
    let long = [LOREM, LOREM].join(" ");
    let (mut d, sid, _) = keep_doc(n - 3, &[&long], h);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(column_of_para(&cs, n - 3).contains(&0));
    {
        let p = &mut d.story_mut(sid).unwrap().paras[n - 3].para;
        p.keep_lines_together = Some(true);
        p.keep_all_lines = Some(true);
    }
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(column_of_para(&cs, n - 3).iter().all(|&c| c == 1));
}

#[test]
fn keep_first_and_last_lines() {
    let h = 200.0;
    let n = lines_per_column(h);
    // Orphan: one line at the bottom of column 0 → the paragraph moves.
    let (mut d, sid, _) = keep_doc(n - 1, &[LOREM], h);
    {
        let p = &mut d.story_mut(sid).unwrap().paras[n - 1].para;
        p.keep_lines_together = Some(true);
        p.keep_all_lines = Some(false);
    }
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let cols = column_of_para(&cs, n - 1);
    assert!(cols.iter().all(|&c| c == 1), "{cols:?}");
    // Widow: a paragraph whose last line would sit alone in column 1 gives it a companion.
    let para_lines = {
        let (d, sid, _) = keep_doc(0, &[LOREM], 2000.0);
        compose_story(&d, sid, &ComposeOptions::default()).line_count()
    };
    assert!(para_lines >= 4);
    let start = n - (para_lines - 1);
    let (mut d, sid, _) = keep_doc(start, &[LOREM], h);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert_eq!(column_of_para(&cs, start).iter().filter(|&&c| c == 1).count(), 1, "one widowed line without keeps");
    {
        let p = &mut d.story_mut(sid).unwrap().paras[start].para;
        p.keep_lines_together = Some(true);
        p.keep_all_lines = Some(false);
    }
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let cols = column_of_para(&cs, start);
    assert_eq!(cols.iter().filter(|&&c| c == 1).count(), 2, "{cols:?}");
    assert!(cols.iter().filter(|&&c| c == 0).count() >= 2);
}

#[test]
fn balance_ragged_lines_evens_a_headline() {
    let text = "Balanced headlines read better than a stub";
    let widths = |balance: bool| {
        let para = ParaAttrs { balance_ragged: Some(balance), hyphenate: Some(false), ..Default::default() };
        let (mut d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 300.0, 500.0), para);
        d.story_mut(sid).unwrap().format_chars(0..text.len(), |f| f.over.size = Some(18.0));
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        all_lines(&cs).iter().map(|l| l.end_x - l.x0).collect::<Vec<_>>()
    };
    let plain = widths(false);
    let bal = widths(true);
    assert_eq!(plain.len(), bal.len());
    assert!(plain.len() >= 2);
    let spread = |w: &[f64]| w.iter().cloned().fold(f64::MIN, f64::max) - w.iter().cloned().fold(f64::MAX, f64::min);
    assert!(spread(&bal) < spread(&plain), "{bal:?} vs {plain:?}");
}

#[test]
fn optical_margin_hangs_punctuation() {
    let text = "Hanging punctuation, quietly. “Quotes” sit outside the measure, as do commas, periods and hyphens.";
    let run = |optical: bool| {
        let para = ParaAttrs { align: Some(Align::LeftJustified), optical_margin: Some(optical), ..Default::default() };
        let (d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 120.0, 1000.0), para);
        compose_story(&d, sid, &ComposeOptions::default())
    };
    let plain = run(false);
    let hung = run(true);
    for l in all_lines(&plain) {
        assert!(l.end_x <= l.x1 + 0.5);
    }
    // Some justified line ends with punctuation that now protrudes past the right edge.
    let lines = all_lines(&hung);
    assert!(lines[..lines.len() - 1].iter().any(|l| l.end_x > l.x1 + 0.5), "no line hangs");
    assert!(lines.iter().all(|l| l.end_x <= l.x1 + 12.0));
}

// ---------- golden paragraph corpus ----------

/// Original prose (written for this corpus) with a realistic mix of short and long words.
const CORPUS: &[&str] = &[
    "Every printed page is a negotiation between the designer and the reader. The designer proposes an order: a column of type, a picture that interrupts it, a caption that explains the picture. The reader accepts that order only when nothing on the page calls attention to itself for the wrong reasons.",
    "Justified text is especially unforgiving. When the measure is narrow, the composer must choose between loose lines with rivers of white running down the column, tight lines in which words collide, and hyphenated lines that interrupt the rhythm of reading. Good composition balances all three considerations across the whole paragraph instead of one line at a time.",
    "Hyphenation dictionaries record where conventional syllable divisions fall in thousands of ordinary words: international, responsibility, characteristically, misunderstanding, photographer, extraordinarily, administration, comprehensive, establishment, unquestionably and their many relatives.",
    "Magazines often set body copy in two or three columns on a page, with generous gutters and a baseline grid that keeps neighbouring lines aligned. Headlines span the columns, pull quotes break into them, and captions sit beside photographs in a smaller, contrasting typeface.",
    "The typesetter of the nineteenth century worked with metal sorts, composing sticks and wedges of spacing material. Many of the conventions we take for granted today, such as the preference for consistent word spacing over consistent line endings, were established by those craftsmen long before computers automated their decisions.",
    "Readers rarely notice good typography, but they immediately feel the discomfort of bad typography: uneven spacing, awkward breaks, widowed lines stranded at the top of a column, and orphaned headings left at the bottom of a page without the paragraph that follows them.",
];

#[derive(Debug, Default)]
struct CorpusStats {
    lines: usize,
    overfull: usize,
    hyphens: usize,
    sum_spacing: f64,
    worst: f64,
    loose: usize,
}

fn corpus_stats(align: Align, measure: f64, size: f64) -> CorpusStats {
    let text = CORPUS.join("\n");
    let para = ParaAttrs { align: Some(align), ..Default::default() };
    let mut d = Document::new(&NewDocument::default());
    let lid = d.default_layer();
    let (_, sid) =
        d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 0.0, measure, 100_000.0), lid, &text, ParaFormat { para, ..Default::default() }).unwrap();
    d.story_mut(sid).unwrap().format_chars(0..text.len(), |f| f.over.size = Some(size));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.is_overset());
    let mut st = CorpusStats::default();
    for l in all_lines(&cs) {
        if l.end_x > l.x1 + 0.5 {
            st.overfull += 1;
        }
        if l.hyphenated {
            st.hyphens += 1;
        }
        if !l.last_in_para {
            st.lines += 1;
            st.sum_spacing += l.spacing;
            st.worst = st.worst.max(l.spacing);
            if l.spacing > 1.33 + 1e-6 {
                st.loose += 1;
            }
        }
    }
    st
}

#[test]
fn golden_corpus_spacing() {
    let mut total = CorpusStats::default();
    for &(measure, size) in &[(120.0, 9.0), (170.67, 9.75), (240.0, 10.0), (340.0, 11.0)] {
        for align in [Align::LeftJustified, Align::Left] {
            let st = corpus_stats(align, measure, size);
            let avg = st.sum_spacing / st.lines.max(1) as f64;
            eprintln!(
                "{align:?} measure {measure:6.2} size {size:5.2}: lines {:3} hyphens {:2} avg {avg:.3} worst {:.3} loose {:2} overfull {}",
                st.lines, st.hyphens, st.worst, st.loose, st.overfull
            );
            assert_eq!(st.overfull, 0, "overfull lines at {measure}");
            if align == Align::LeftJustified && measure >= 170.0 {
                assert!(st.worst < 3.5, "worst justified line {} at {measure}", st.worst);
                assert!(avg < 1.65, "average justified word-space ratio {avg} at {measure}");
            }
            if align == Align::LeftJustified {
                total.lines += st.lines;
                total.sum_spacing += st.sum_spacing;
                total.worst = total.worst.max(st.worst);
                total.loose += st.loose;
            }
        }
    }
    let avg = total.sum_spacing / total.lines.max(1) as f64;
    eprintln!("justified total: lines {} avg {avg:.3} worst {:.3} loose {}", total.lines, total.worst, total.loose);
    assert!(avg < 1.9, "average justified word-space ratio {avg}");
}

#[test]
#[ignore = "perf: run with --release -- --ignored --nocapture"]
fn perf_compose_300k_story() {
    let mut text = String::new();
    let mut k = 0;
    while text.len() < 300_000 {
        text.push_str(CORPUS[k % CORPUS.len()]);
        text.push('\n');
        k += 1;
    }
    let para = ParaAttrs { align: Some(Align::LeftJustified), ..Default::default() };
    let mut d = Document::new(&NewDocument::default());
    let lid = d.default_layer();
    let (_, sid) =
        d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 0.0, 240.0, 3_000_000.0), lid, &text, ParaFormat { para, ..Default::default() }).unwrap();
    // Cold run (loads hyphenation data, fills the word caches), then the best of a few warm runs.
    let t = std::time::Instant::now();
    let _ = compose_story(&d, sid, &ComposeOptions::default());
    let cold = t.elapsed().as_secs_f64() * 1000.0;
    let mut ms = f64::INFINITY;
    let mut cs = ComposedStory::default();
    for _ in 0..5 {
        let t = std::time::Instant::now();
        cs = compose_story(&d, sid, &ComposeOptions::default());
        ms = ms.min(t.elapsed().as_secs_f64() * 1000.0);
    }
    eprintln!("composed {} chars, {} lines: cold {cold:.1} ms, warm {ms:.1} ms", text.len(), cs.line_count());
    assert!(!cs.is_overset());
    if !cfg!(debug_assertions) {
        assert!(ms < 300.0, "composition took {ms:.1} ms");
    }
}

#[test]
fn column_break_moves_following_text() {
    let text = format!("First column text.{}Second column text.", pagenor_doc::story::COLUMN_BREAK);
    let (mut d, sid, fid) = doc_with(&text, Rect::new(0.0, 0.0, 400.0, 300.0), ParaAttrs::default());
    d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.columns = 2;
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    assert_eq!(lines.len(), 2, "{}", lines.len());
    assert_eq!(lines[0].column, 0);
    assert_eq!(lines[1].column, 1);
    assert!(lines[1].baseline < 20.0, "second column starts at the top");
}

#[test]
fn line_before_a_break_character_is_a_last_line() {
    // As in InDesign: column, frame and page breaks end the paragraph's last line (set with the
    // last-line alignment), while a forced line break inside a justified paragraph is justified.
    use pagenor_doc::story::{COLUMN_BREAK, FORCED_LINE_BREAK, FRAME_BREAK, PAGE_BREAK};
    for (brk, align, justified) in [
        (COLUMN_BREAK, Align::LeftJustified, false),
        (FRAME_BREAK, Align::LeftJustified, false),
        (PAGE_BREAK, Align::LeftJustified, false),
        (PAGE_BREAK, Align::FullyJustified, true),
        (FORCED_LINE_BREAK, Align::LeftJustified, true),
    ] {
        // A space after the break is skipped and does not keep the break from moving the text.
        let text = format!("one two three{brk} four five six");
        let (mut d, sid, fid) = doc_with(&text, Rect::new(0.0, 0.0, 400.0, 300.0), ParaAttrs { align: Some(align), ..Default::default() });
        d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.columns = 2;
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        let l = &cs.frames[0].lines[0];
        let full = (l.end_x - l.x1).abs() < 0.6;
        assert_eq!(full, justified, "{brk:?} {align:?}: line ends at {} of {}", l.end_x, l.x1);
        if brk == COLUMN_BREAK {
            assert_eq!(all_lines(&cs)[1].column, 1, "the text after a column break starts the next column");
        }
    }
}

/// InDesign: a break character ends its paragraph; the next paragraph starts on the next page (odd
/// or even for those breaks), with no empty line where the break was.
#[test]
fn break_characters_end_their_paragraph_and_keep_page_parity() {
    use pagenor_doc::story::{EVEN_PAGE_BREAK, ODD_PAGE_BREAK, PAGE_BREAK};
    let mut d = Document::new(&NewDocument { pages: 4, facing_pages: false, primary_text_frame: true, ..Default::default() });
    let sid = d.settings.primary_story.unwrap();
    let text = format!("one{ODD_PAGE_BREAK}\ntwo{EVEN_PAGE_BREAK}\nthree{PAGE_BREAK}\nfour");
    d.story_mut(sid).unwrap().insert(0, &text);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    // Frame i is on page i + 1: "one" on 1, "two" on the next odd page (3), "three" on the next
    // even page (4), and "four" has no page left.
    let lines: Vec<(usize, usize)> = cs.frames.iter().enumerate().flat_map(|(fi, f)| f.lines.iter().map(move |l| (fi, l.para))).collect();
    assert_eq!(lines, vec![(0, 0), (2, 1), (3, 2)]);
    assert_eq!(cs.overset_at, Some(text.find("four").unwrap()));
}

#[test]
fn tabs_without_stops_use_default_half_inch() {
    let (d, sid, _) = doc_with("A\tB", Rect::new(0.0, 0.0, 300.0, 100.0), ParaAttrs::default());
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let l = &cs.frames[0].lines[0];
    let b = l.glyphs.iter().find(|g| g.byte == 2).expect("B");
    assert!((b.x - 36.0).abs() < 0.5, "B at {}", b.x);
}

// ---------- tables ----------

fn table_doc(frame: Rect, t: pagenor_doc::Table) -> (Document, StoryId, ItemId) {
    let (mut d, sid, fid) = doc_with("Intro", frame, ParaAttrs::default());
    let st = d.story_mut(sid).unwrap();
    let end = st.len();
    st.insert_table(end, t);
    let end = st.len();
    st.insert(end, "After");
    d.check().unwrap();
    (d, sid, fid)
}

fn filled(rows: usize, cols: usize, header: usize, width: f64) -> pagenor_doc::Table {
    let mut t = pagenor_doc::Table::new(77, rows, cols, header, 0, width);
    for r in 0..t.nrows() {
        for c in 0..t.ncols() {
            t.cell_mut(r, c).unwrap().text.insert(0, &format!("R{r}C{c}"));
        }
    }
    t
}

#[test]
fn table_rows_fit_their_content() {
    let mut t = filled(3, 3, 1, 300.0);
    t.cell_mut(2, 1).unwrap().text.insert(0, &format!("{LOREM} "));
    t.rows[3].height = 50.0;
    t.rows[3].mode = pagenor_doc::RowHeightMode::Exactly;
    let (d, sid, _) = table_doc(Rect::new(0.0, 0.0, 400.0, 1000.0), t);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.is_overset());
    let ft = &cs.frames[0];
    assert_eq!(ft.tables.len(), 1);
    let tf = &ft.tables[0];
    assert_eq!(tf.cells.len(), 12);
    let h = |r: usize| tf.cell(r, 0).unwrap().rect.height();
    // One line of 12 pt text + 4 + 4 insets.
    assert!(h(0) > 12.0 && h(0) < 25.0, "{}", h(0));
    // The long cell makes its row taller; all cells in a row share the height.
    assert!(h(2) > 5.0 * h(0), "{} vs {}", h(2), h(0));
    assert!((tf.cell(2, 2).unwrap().rect.height() - h(2)).abs() < 1e-9);
    assert!((h(3) - 50.0).abs() < 1e-9);
    // Cell text sits inside the cell insets.
    let c = tf.cell(1, 1).unwrap();
    let l = &c.text.frames[0].lines[0];
    assert!(c.origin.x + l.x0 >= c.rect.x0 + 3.99);
    assert!(c.origin.y + l.baseline < c.rect.y1);
    // Text after the table is below it.
    let len = d.story(sid).unwrap().len();
    let after = ft.lines.iter().find(|l| l.range.start == len - 5).unwrap();
    assert!(after.baseline > tf.rect.y1);
    // Strokes: outer border + inner edges.
    assert!(tf.strokes.len() >= 4 * 3 + 4);
}

#[test]
fn table_columns_scale_to_the_text_column() {
    let (d, sid, _) = table_doc(Rect::new(0.0, 0.0, 200.0, 1000.0), filled(2, 4, 0, 600.0));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let tf = &cs.frames[0].tables[0];
    assert!((tf.rect.width() - 200.0).abs() < 1e-6, "{}", tf.rect.width());
    assert!((tf.cell(0, 3).unwrap().rect.x1 - 200.0).abs() < 1e-6);
    // A narrow table keeps its widths.
    let (d, sid, _) = table_doc(Rect::new(0.0, 0.0, 400.0, 1000.0), filled(2, 2, 0, 100.0));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!((cs.frames[0].tables[0].rect.width() - 100.0).abs() < 1e-6);
}

#[test]
fn table_rows_break_across_frames_with_header_repeat() {
    let mut d = Document::new(&NewDocument::default());
    let lid = d.default_layer();
    let (f1, sid) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 0.0, 300.0, 150.0), lid, "", ParaFormat::default()).unwrap();
    let (f2, _) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 200.0, 300.0, 350.0), lid, "", ParaFormat::default()).unwrap();
    d.thread(f1, f2).unwrap();
    d.story_mut(sid).unwrap().insert_table(0, filled(9, 2, 1, 300.0));
    d.check().unwrap();
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.is_overset(), "overset at {:?}", cs.overset_at);
    let (a, b) = (&cs.frames[0].tables, &cs.frames[1].tables);
    assert_eq!((a.len(), b.len()), (1, 1));
    // Every body row appears exactly once; the header is repeated in the second frame.
    let body: Vec<usize> = a[0].cells.iter().chain(b[0].cells.iter()).filter(|c| c.row > 0 && c.col == 0).map(|c| c.row).collect();
    assert_eq!(body, (1..10).collect::<Vec<_>>());
    assert!(!a[0].cell(0, 0).unwrap().repeated);
    assert!(b[0].cell(0, 0).unwrap().repeated);
    assert!((b[0].rect.y0 - 200.0).abs() < 1e-6, "{}", b[0].rect.y0);
    assert!(a[0].rect.y1 <= 150.0 + 1e-6);
    assert!(a[0].first && !a[0].last && b[0].last);
    // Without header repeat the second fragment starts with a body row.
    let st = d.story_mut(sid).unwrap();
    st.table_mut(77).unwrap().options.repeat_header = false;
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(cs.frames[1].tables[0].cell(0, 0).is_none());
    // Too little room: overset.
    let st = d.story_mut(sid).unwrap();
    let t = st.table_mut(77).unwrap();
    t.insert_rows(5, 30);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(cs.is_overset());
}

#[test]
fn table_cells_hit_test_and_place_carets() {
    let (d, sid, _) = table_doc(Rect::new(0.0, 0.0, 300.0, 1000.0), filled(2, 3, 0, 300.0));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let c = cs.frames[0].tables[0].cell(1, 2).unwrap().clone();
    let p = Point::new(c.rect.x1 - 2.0, c.rect.center().y);
    let (t, r, col, b) = hit_cell(&cs, 0, p).unwrap();
    assert_eq!((t, r, col), (77, 1, 2));
    assert_eq!(b, "R1C2".len());
    let (fi, x, bl, _, _) = cell_caret(&cs, 77, 1, 2, 0).unwrap();
    assert_eq!(fi, 0);
    assert!(c.rect.contains(Point::new(x + 0.1, bl - 1.0)));
    // Outside every cell: no cell.
    assert!(hit_cell(&cs, 0, Point::new(1.0, 1.0)).is_none());
    // The anchor has a caret position (after the table).
    let a = d.story(sid).unwrap().table_anchor(77).unwrap();
    assert!(caret(&cs, a).is_some());
}

#[test]
fn table_fills_and_merged_cells() {
    let mut t = filled(4, 3, 1, 300.0);
    t.options.alt_rows = Some(pagenor_doc::AltFills { first: 1, next: 1, ..Default::default() });
    t.cell_mut(0, 0).unwrap().fill = "[Black]".into();
    t.merge(pagenor_doc::CellRange::new(1, 1, 2, 2)).unwrap();
    let (d, sid, _) = table_doc(Rect::new(0.0, 0.0, 300.0, 1000.0), t);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let tf = &cs.frames[0].tables[0];
    assert!(tf.cell(0, 0).unwrap().fill.is_some());
    assert!(tf.cell(0, 1).unwrap().fill.is_none(), "header rows don't alternate");
    assert!(tf.cell(1, 0).unwrap().fill.is_some());
    assert!(tf.cell(2, 0).unwrap().fill.is_none());
    let m = tf.cell(1, 1).unwrap();
    let both = tf.cell(1, 0).unwrap().rect.height() + tf.cell(2, 0).unwrap().rect.height();
    assert!((m.rect.height() - both).abs() < 1e-6);
    assert!(tf.cell(2, 2).is_none());
    assert_eq!(tf.cells.len(), 15 - 3);
}

#[test]
fn tab_leaders_fill_the_gap() {
    let mut doc = pagenor_doc::Document::new(&pagenor_doc::build::NewDocument::default());
    let lid = doc.default_layer();
    let pf = pagenor_doc::ParaFormat {
        para: pagenor_doc::ParaAttrs {
            tabs: Some(vec![pagenor_doc::TabStop { position: 200.0, align: TabAlign::Right, leader: ".".into(), align_on: String::new() }]),
            ..Default::default()
        },
        ..Default::default()
    };
    let (_, sid) = doc.add_text_frame(pagenor_doc::SpreadRef::Doc(0), pagenor_geom::Rect::new(0.0, 0.0, 300.0, 100.0), lid, "Intro\t12", pf).unwrap();
    let cs = crate::compose_story(&doc, sid, &Default::default());
    let line = &cs.frames[0].lines[0];
    let dots: Vec<&crate::PlacedGlyph> = line.glyphs.iter().filter(|g| g.len == 0 && g.visible).collect();
    assert!(dots.len() > 20, "{} leader glyphs", dots.len());
    let last_dot = dots.iter().map(|g| g.x).fold(0.0, f64::max);
    let num_x = line.glyphs.iter().find(|g| g.byte == 6).unwrap().x;
    assert!(last_dot < num_x, "leaders stop before the page number");
}

#[test]
fn footnotes_sit_at_the_column_bottom_and_push_text() {
    // A short frame: without footnotes the text fills it; with two footnotes the body text
    // makes room and the footnotes stack against the bottom with a rule above.
    let text = format!("{LOREM} {LOREM} {LOREM}");
    let (mut d, sid, fid) = doc_with(&text, Rect::new(36.0, 36.0, 300.0, 236.0), ParaAttrs::default());
    let plain = compose_story(&d, sid, &ComposeOptions::default());
    let plain_lines = plain.frames[0].lines.len();
    {
        let st = d.story_mut(sid).unwrap();
        st.insert_note(10, "First note, long enough to take two lines in this narrow frame for sure.", ParaFormat::default());
        st.insert_note(40, "Second note.", ParaFormat::default());
        st.check().unwrap();
    }
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let ft = cs.frame(fid).unwrap();
    assert_eq!(ft.notes.len(), 2);
    assert!(ft.lines.len() < plain_lines, "body text makes room: {} vs {plain_lines}", ft.lines.len());
    let (a, b) = (&ft.notes[0], &ft.notes[1]);
    assert_eq!(a.label, "1");
    assert_eq!(b.label, "2");
    assert!(a.rect.y1 <= b.rect.y0 + 1e-6, "stacked in order");
    let area = ft.columns[0];
    assert!((b.rect.y1 - area.y1).abs() < 1e-6, "last footnote ends at the column bottom");
    let last = ft.lines.last().unwrap();
    assert!(last.baseline + last.descent <= a.rect.y0 - d.footnote_options.space_before + 0.01, "text clears the footnotes");
    assert!(a.text.frames[0].lines.len() >= 2);
    // The rule sits above the first footnote.
    assert!(ft.decos.iter().any(|dc| (dc.rect.width() - 72.0).abs() < 1e-6 && dc.rect.y1 <= a.rect.y0 + 1e-6));
    // The reference shows its number as superscript glyphs in the text.
    let refs: Vec<&PlacedGlyph> = ft.lines.iter().flat_map(|l| l.glyphs.iter()).filter(|g| g.byte == 10 && g.len > 0).collect();
    assert_eq!(refs.len(), 1);
    // Numbering continues from options and restarts per page when asked.
    d.footnote_options.start_at = 5;
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert_eq!(cs.frames[0].notes[1].label, "6");
    // Hit testing and carets reach footnote text.
    let n = &cs.frames[0].notes[1];
    let (id, _) = hit_note(&cs, 0, Point::new(n.rect.x0 + 40.0, n.rect.y0 + 5.0)).unwrap();
    assert_eq!(id, n.id);
    assert!(note_caret(&cs, n.id, 0).is_some());
}

#[test]
fn footnote_first_line_wraps_at_the_column_edge_after_its_number() {
    // InDesign sets the footnote number and separator as part of the first line: that line
    // wraps at the same right edge as the others, whatever the separator. A tab separator
    // reaches the footnote style's tab stop.
    let tab_at = |position: f64| {
        let stop = pagenor_doc::TabStop { position, align: TabAlign::Left, leader: String::new(), align_on: String::new() };
        ParaAttrs { tabs: Some(vec![stop]), ..Default::default() }
    };
    let right_edge = |l: &Line, source: &str| {
        let space = |g: &&PlacedGlyph| g.len > 0 && source.get(g.byte..).and_then(|s| s.chars().next()).is_some_and(char::is_whitespace);
        l.glyphs.iter().filter(|g| g.visible && !space(g)).map(|g| g.x + g.adv).fold(0.0, f64::max)
    };
    let cases =
        [("\t", tab_at(100.0)), ("\t", ParaAttrs::default()), (" ", ParaAttrs::default()), (".\u{2003}\u{2003}\u{2003}", ParaAttrs::default())];
    for (sep, para) in cases {
        let (mut d, sid, _) = doc_with("Short text.", Rect::new(36.0, 36.0, 300.0, 400.0), ParaAttrs::default());
        d.footnote_options.separator = sep.into();
        d.footnote_options.start_at = 1234;
        d.story_mut(sid).unwrap().insert_note(5, &LOREM.repeat(2), ParaFormat { para, ..Default::default() });
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        let n = &cs.frames[0].notes[0];
        let width = n.rect.width();
        let lines = &n.text.frames[0].lines;
        assert!(lines.len() >= 3, "{sep:?}: {} lines", lines.len());
        for (i, l) in lines.iter().enumerate() {
            let right = right_edge(l, &n.source);
            assert!(right <= width + 0.01, "{sep:?}: line {i} ends at {right}, past the column's {width}");
        }
        assert!(lines[0].glyphs.first().is_some_and(|g| g.len == 0 && g.x < 1.0), "{sep:?}: the number leads line 0");
    }
    // The same holds for a tab in body text.
    let text = format!("Term\t{LOREM}");
    let (d, sid, _) = doc_with(&text, Rect::new(36.0, 36.0, 300.0, 400.0), tab_at(100.0));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let l = &cs.frames[0].lines[0];
    let edge = cs.frames[0].columns[0].x1;
    assert!(right_edge(l, &text) <= edge + 0.01, "body line 0 ends at {}, past {edge}", right_edge(l, &text));
}

#[test]
fn footnote_line_at_column_top_still_sets() {
    // A note taller than the frame can't push its reference line forever.
    let (mut d, sid, _) = doc_with("Short text.", Rect::new(0.0, 0.0, 200.0, 40.0), ParaAttrs::default());
    let long = LOREM.repeat(3);
    d.story_mut(sid).unwrap().insert_note(5, &long, ParaFormat::default());
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.frames[0].lines.is_empty());
    assert_eq!(cs.frames[0].notes.len(), 1);
}

#[test]
fn hj_severity_shades() {
    use crate::hj_severity;
    assert_eq!(hj_severity(1.0, 0.8, 1.33), 0);
    assert_eq!(hj_severity(1.4, 0.8, 1.33), 1);
    assert_eq!(hj_severity(1.6, 0.8, 1.33), 2);
    assert_eq!(hj_severity(2.5, 0.8, 1.33), 3);
    assert_eq!(hj_severity(0.6, 0.8, 1.33), 3);
}

#[test]
fn right_to_left_runs_are_ordered_visually() {
    // Hebrew between Latin words: the Hebrew letters read right to left.
    let text = "abc \u{5D0}\u{5D1}\u{5D2} def";
    let (d, sid, _) = doc_with(text, Rect::new(36.0, 36.0, 500.0, 200.0), ParaAttrs::default());
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let l = all_lines(&cs)[0];
    let x_of = |byte: usize| l.glyphs.iter().find(|g| g.byte == byte).map(|g| g.x).unwrap();
    let (alef, bet, gimel) = (4, 6, 8);
    assert!(x_of(alef) > x_of(bet) && x_of(bet) > x_of(gimel), "Hebrew reversed");
    assert!(x_of(0) < x_of(gimel) && x_of(alef) < x_of(11), "Latin around it stays in place");
    // A right-to-left paragraph puts its first word on the right.
    let rtl = ParaAttrs { direction: Some(pagenor_doc::TextDirection::RightToLeft), ..Default::default() };
    let (d, sid, _) = doc_with("\u{5D0}\u{5D1} abc", Rect::new(36.0, 36.0, 500.0, 200.0), rtl);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let l = all_lines(&cs)[0];
    let x_of = |byte: usize| l.glyphs.iter().find(|g| g.byte == byte).map(|g| g.x).unwrap();
    assert!(x_of(0) > x_of(5), "the Hebrew word (first in the text) is right of the Latin one");
    // Shaping keeps clusters in text order.
    let face = pagenor_fonts::FontDb::global().face(pagenor_fonts::DEFAULT_FAMILY, "Regular");
    let g = pagenor_fonts::shape(&face, "ab \u{5D0}\u{5D1}", &[], |c| c);
    assert!(g.windows(2).all(|w| w[0].cluster <= w[1].cluster), "{:?}", g.iter().map(|g| g.cluster).collect::<Vec<_>>());
}

#[test]
fn bidi_matches_the_reference_order() {
    use unicode_bidi::{BidiInfo, Level};
    let text = "English then \u{645}\u{631}\u{62D}\u{628}\u{627} \u{628}\u{627}\u{644}\u{639}\u{627}\u{644}\u{645} 123 and \u{5E9}\u{5DC}\u{5D5}\u{5DD} \u{5E2}\u{5D5}\u{5DC}\u{5DD} end.";
    for rtl in [false, true] {
        let dir = if rtl { pagenor_doc::TextDirection::RightToLeft } else { pagenor_doc::TextDirection::LeftToRight };
        let (d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 2000.0, 200.0), ParaAttrs { direction: Some(dir), ..Default::default() });
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        let l = all_lines(&cs)[0];
        // Characters by glyph x (one glyph per character in this text).
        let mut gs: Vec<_> = l.glyphs.iter().filter(|g| g.len > 0).collect();
        gs.sort_by(|a, b| a.x.total_cmp(&b.x));
        let ours: String = gs.iter().map(|g| text[g.byte..].chars().next().unwrap()).collect();
        let info = BidiInfo::new(text, Some(if rtl { Level::rtl() } else { Level::ltr() }));
        let reference = info.reorder_line(&info.paragraphs[0], 0..text.len()).to_string();
        assert_eq!(ours, reference, "rtl={rtl}");
    }
}

#[test]
fn carets_in_right_to_left_text_follow_the_drawing() {
    let mut d = Document::new(&pagenor_doc::build::NewDocument::default());
    let lid = d.default_layer();
    // "abc" then an Arabic word, in a left-to-right paragraph.
    let text = "abc سلام";
    let (_, sid) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(100.0, 100.0, 400.0, 200.0), lid, text, ParaFormat::default()).unwrap();
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let l = &cs.frames[0].lines[0];
    let ar = text.find('س').unwrap();
    assert!(l.glyphs.iter().filter(|g| g.len > 0 && g.byte >= ar).all(|g| g.rtl));
    assert!(l.glyphs.iter().filter(|g| g.byte < 3).all(|g| !g.rtl));
    let x = |p: usize| caret(&cs, p).unwrap().1;
    // The Arabic word starts at its right edge and runs left.
    let after = ar + 'س'.len_utf8();
    assert!(x(after) < x(ar), "{} {}", x(after), x(ar));
    assert!(x(text.len()) < x(ar));
    // Arrow keys move as drawn: the word's start is at its right edge, so Left steps into it.
    assert_eq!(visual_step(&cs, ar, true), Some(after));
    assert_eq!(visual_step(&cs, after, false), Some(ar));
    // Latin text has no right-to-left glyphs.
    let (_, s2) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(100.0, 300.0, 400.0, 400.0), lid, "abc", ParaFormat::default()).unwrap();
    assert_eq!(visual_step(&compose_story(&d, s2, &ComposeOptions::default()), 1, true), None);
    // A click at the word's right edge puts the caret at its start.
    let hx = x(ar) - 0.1;
    assert_eq!(hit(&cs, 0, Point::new(hx, l.baseline)), Some(ar));
}

#[test]
fn kashidas_stretch_justified_arabic_before_spaces() {
    check_kashida_justification(FontDb::global(), false);
}

#[test]
fn kashidas_without_tatweel_fall_back_to_spaces() {
    // A private database excludes host fonts without mutating the global database
    // used by parallel tests. Bundled Latin/Japanese fonts have no tatweel.
    let db = FontDb::with_font_dirs(Vec::new());
    db.set_system_fallback(false);
    check_kashida_justification(&db, true);
}

fn check_kashida_justification(db: &FontDb, require_fallback: bool) {
    let mut d = Document::new(&pagenor_doc::build::NewDocument::default());
    let lid = d.default_layer();
    let text = "بسم الله الرحمن الرحيم الحمد لله رب العالمين الرحمن الرحيم مالك يوم الدين اياك نعبد واياك نستعين";
    let pf = ParaFormat {
        para: ParaAttrs { align: Some(Align::RightJustified), direction: Some(pagenor_doc::TextDirection::RightToLeft), ..Default::default() },
        ..Default::default()
    };
    let (_, sid) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(100.0, 100.0, 260.0, 400.0), lid, text, pf).unwrap();
    // The Arabic is drawn from a fallback font when the database has one.
    d.settings.glyph_fallback = true;
    let composed =
        |d: &Document| compose_with_db(d, d.story(sid).unwrap(), &frame_specs(d, sid), &ComposeOptions::default(), db, StoryContext::Outer);
    let first = |d: &Document| composed(d).frames[0].lines[0].clone();
    let with = first(&d);
    assert!(composed(&d).frames[0].lines.len() > 1);
    let lacks_tatweel = with.glyphs.iter().all(|g| g.face.glyph_for('\u{0640}') == 0);
    if require_fallback {
        assert!(lacks_tatweel);
    }
    // Spaces keep (about) their natural width; the joins took the extra length.
    let space_w = |l: &Line| l.glyphs.iter().filter(|g| g.len > 0 && text[g.byte..].starts_with(' ')).map(|g| g.adv).fold(0.0, f64::max);
    d.story_mut(sid).unwrap().paras[0].para.kashidas = Some(false);
    let without = first(&d);
    if lacks_tatweel {
        // No legal elongation can be drawn: enabling kashidas must preserve
        // the same space justification as disabling them.
        assert_eq!(with.glyphs.len(), without.glyphs.len());
        for (a, b) in with.glyphs.iter().zip(&without.glyphs) {
            assert_eq!((a.byte, a.gid, a.x, a.adv), (b.byte, b.gid, b.x, b.adv));
        }
    } else {
        assert!(space_w(&with) < space_w(&without) - 0.5, "{} {}", space_w(&with), space_w(&without));
    }
    // Both fill the measure: the line's (visually last) glyph reaches the left edge either way.
    let left = |l: &Line| l.glyphs.iter().filter(|g| g.len > 0).map(|g| g.x).fold(f64::MAX, f64::min);
    assert!((left(&with) - left(&without)).abs() < 1.0, "{} {}", left(&with), left(&without));
    // Tatweels are drawn in the gaps when the font has one.
    if with.glyphs.iter().any(|g| g.len == 0 && g.gid != 0) {
        assert!(with.glyphs.len() > without.glyphs.len());
    }
}

#[test]
fn digits_option_draws_figures_in_another_script() {
    let mut d = Document::new(&pagenor_doc::build::NewDocument::default());
    let lid = d.default_layer();
    let (_, sid) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(100.0, 100.0, 400.0, 200.0), lid, "No. 2024", ParaFormat::default()).unwrap();
    let plain = compose_story(&d, sid, &ComposeOptions::default()).frames[0].lines[0].glyphs.clone();
    d.story_mut(sid).unwrap().format_chars(0..8, |f| f.over.digits = Some(pagenor_doc::Digits::Hindi));
    let hindi = compose_story(&d, sid, &ComposeOptions::default()).frames[0].lines[0].glyphs.clone();
    // One glyph per digit, each still mapped to its own source character.
    let digits: Vec<_> = hindi.iter().filter(|g| g.byte >= 4 && g.len > 0).collect();
    assert_eq!(digits.iter().map(|g| (g.byte, g.len)).collect::<Vec<_>>(), [(4, 1), (5, 1), (6, 1), (7, 1)]);
    // The letters are untouched; the digits are other glyphs.
    assert_eq!(plain[0].gid, hindi[0].gid);
    let gid = |gs: &[PlacedGlyph], b: usize| gs.iter().find(|g| g.byte == b).map(|g| g.gid);
    assert_ne!(gid(&plain, 4), gid(&hindi, 4));
}

#[test]
fn ruby_and_kenten_sit_over_their_text() {
    let mut d = Document::new(&pagenor_doc::build::NewDocument::default());
    let lid = d.default_layer();
    let (_, sid) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(100.0, 100.0, 400.0, 200.0), lid, "漢字です", ParaFormat::default()).unwrap();
    let base_n = compose_story(&d, sid, &ComposeOptions::default()).frames[0].lines[0].glyphs.len();
    let kanji = 0.."漢字".len();
    d.story_mut(sid).unwrap().format_chars(kanji.clone(), |f| f.over.ruby = Some("かんじ".into()));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let l = &cs.frames[0].lines[0];
    let ruby: Vec<_> = l.glyphs[base_n..].iter().collect();
    assert_eq!(ruby.len(), 3, "one glyph per kana");
    let size = cs.styles[l.glyphs[0].style as usize].size;
    let (x0, x1) = (l.glyphs[0].x, l.glyphs[1].x + l.glyphs[1].adv);
    // Above the base, half size, within the base's width (shorter: spread 1-2-1).
    assert!(ruby.iter().all(|g| g.y < -size * 0.8 && g.len == 0 && (g.sx - l.glyphs[0].sx * 0.5).abs() < 1e-9));
    assert!(ruby[0].x > x0 && ruby[2].x + ruby[2].adv < x1 + 1e-6, "{x0} {x1} {:?}", ruby.iter().map(|g| g.x).collect::<Vec<_>>());
    // Caret positions ignore them.
    assert_eq!(caret(&cs, "漢字".len()).unwrap().1, l.glyphs[2].x);
    // Kenten: a dot over each character.
    d.story_mut(sid).unwrap().format_chars(kanji.end..kanji.end + "で".len(), |f| f.over.kenten = Some(true));
    let l = compose_story(&d, sid, &ComposeOptions::default()).frames[0].lines[0].clone();
    assert_eq!(l.glyphs.len(), base_n + 4);
    let dot = l.glyphs.last().unwrap();
    let de = &l.glyphs[2];
    assert!((dot.x + dot.adv / 2.0 - (de.x + de.adv / 2.0)).abs() < 1.0 && dot.y < 0.0);
}

#[test]
fn tate_chu_yoko_sets_digits_across_one_em() {
    let mut d = Document::new(&pagenor_doc::build::NewDocument::default());
    let lid = d.default_layer();
    let (_, sid) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(100.0, 100.0, 200.0, 400.0), lid, "令和12年", ParaFormat::default()).unwrap();
    let at = "令和".len();
    d.story_mut(sid).unwrap().format_chars(at..at + 2, |f| f.over.tate_chu_yoko = Some(true));
    let glyphs = |d: &Document| compose_story(d, sid, &ComposeOptions::default()).frames[0].lines[0].glyphs.clone();
    // Horizontal text ignores it.
    assert!(glyphs(&d).iter().all(|g| g.tcy.is_none()));
    d.story_mut(sid).unwrap().vertical = true;
    let gs = glyphs(&d);
    let digits: Vec<_> = gs.iter().filter(|g| g.tcy.is_some()).collect();
    assert_eq!(digits.len(), 2);
    let em = digits[0].tcy.unwrap()[2];
    // The pair takes one em along the line, so the next ideograph follows an em after it.
    assert!((digits.iter().map(|g| g.adv).sum::<f64>() - em).abs() < 1e-6);
    let nen = gs.iter().find(|g| g.byte == at + 2).unwrap();
    assert!((nen.x - (digits[0].x + em)).abs() < 1e-6, "{} {}", nen.x, digits[0].x);
    // Both turn about the same centre and sit side by side across it.
    let [a0, x0, _] = digits[0].tcy.unwrap();
    let [a1, x1, _] = digits[1].tcy.unwrap();
    assert!(((digits[0].x + a0) - (digits[1].x + a1)).abs() < 1e-6);
    assert!(x0 < 0.0 && x1 > x0 && x1 < em, "{x0} {x1}");
    // Offsets move the turned group: the Y offset along the line, the X offset across it.
    let origin = |d: &Document| {
        let cs = compose_story(d, sid, &ComposeOptions::default());
        let line = &cs.frames[0].lines[0];
        let g = line.glyphs.iter().find(|g| g.tcy.is_some()).unwrap();
        g.vertical_xf(line.baseline).unwrap() * Point::new(g.x, line.baseline + g.y)
    };
    let plain = origin(&d);
    d.story_mut(sid).unwrap().format_chars(at..at + 2, |f| {
        f.over.tate_chu_yoko_x_offset = Some(2.0);
        f.over.tate_chu_yoko_y_offset = Some(3.0);
    });
    let moved = origin(&d);
    assert!(((moved.x - plain.x) - 3.0).abs() < 1e-6 && ((moved.y - plain.y).abs() - 2.0).abs() < 1e-6, "{plain:?} {moved:?}");
}

#[test]
fn vertical_frames_compose_in_the_turned_box() {
    let mut d = Document::new(&pagenor_doc::build::NewDocument::default());
    let lid = d.default_layer();
    let (fid, sid) =
        d.add_text_frame(SpreadRef::Doc(0), Rect::new(100.0, 100.0, 200.0, 400.0), lid, "縦書きの文章です。Latin", ParaFormat::default()).unwrap();
    if let Some(tf) = d.item_mut(fid).and_then(|i| i.text_frame_mut()) {
        tf.options.inset = [0.0; 4];
    }
    d.story_mut(sid).unwrap().vertical = true;
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let ft = &cs.frames[0];
    assert!(ft.vertical);
    // The line runs along the frame's height (300 pt), so it all fits on one line.
    assert_eq!(ft.lines.len(), 1);
    let l = &ft.lines[0];
    assert!(l.x1 - l.x0 > 290.0, "{} {}", l.x0, l.x1);
    assert!(l.glyphs.iter().filter(|g| g.len > 0).take(5).all(|g| g.upright));
    assert!(!l.glyphs.iter().rev().find(|g| g.len > 0).unwrap().upright, "Latin turns");
    // Text space → frame: the first line sits at the right edge and runs down.
    let xf = d.text_xf(d.item(fid).unwrap());
    let p0 = xf * pagenor_geom::Point::new(l.glyphs[0].x, l.baseline);
    let p1 = xf * pagenor_geom::Point::new(l.glyphs[3].x, l.baseline);
    assert!(p0.x > 150.0 && p1.y > p0.y && (p1.x - p0.x).abs() < 1e-6, "{p0:?} {p1:?}");
}

#[test]
fn cjk_text_breaks_between_characters_with_kinsoku() {
    use crate::breaker::cjk_break_between;
    assert!(cjk_break_between('日', '本'));
    assert!(!cjk_break_between('す', '。'), "no line starts with a full stop");
    assert!(!cjk_break_between('「', '日'), "no line ends with an opening bracket");
    assert!(!cjk_break_between('a', 'b'));
    let text = "日本語の文章は単語の間に空白を入れずに書くので、文字と文字の間で改行します。";
    let (d, sid, _) = doc_with(text, Rect::new(36.0, 36.0, 156.0, 400.0), ParaAttrs::default());
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    assert!(lines.len() > 1, "wraps");
    for l in &lines {
        assert!(l.end_x <= l.x1 + 0.5, "line fits: {} > {}", l.end_x, l.x1);
        let first = text[l.range.clone()].chars().next().unwrap_or(' ');
        assert!(!"、。".contains(first), "kinsoku: {:?}", &text[l.range.clone()]);
    }
}

#[test]
fn only_english_text_gets_english_hyphenation() {
    let text = "internationalization internationalization internationalization internationalization";
    let narrow = Rect::new(36.0, 36.0, 120.0, 700.0);
    let hyphenated = |d: &Document, sid| all_lines(&compose_story(d, sid, &ComposeOptions::default())).iter().filter(|l| l.hyphenated).count();
    let (d, sid, _) = doc_with(text, narrow, ParaAttrs::default());
    assert!(hyphenated(&d, sid) > 0, "English hyphenates");
    let mut d2 = d.clone();
    let st = d2.story_mut(sid).unwrap();
    let n = st.len();
    st.format_chars(0..n, |f| f.over.language = Some("French".into()));
    assert_eq!(hyphenated(&d2, sid), 0, "French isn't hyphenated with English rules");
}

// A text frame's bottom inset constrains its last baseline. The full font descent
// still belongs to the line metrics, caret geometry and measured content height.
fn baseline_fit_doc(text: &str, height: f64) -> (Document, StoryId, ItemId) {
    let (mut d, sid, fid) = doc_with(text, Rect::new(0.0, 0.0, 200.0, height), ParaAttrs::default());
    let tf = d.item_mut(fid).unwrap().text_frame_mut().unwrap();
    tf.options.first_baseline = FirstBaseline::Fixed;
    tf.options.first_baseline_min = 10.0;
    d.story_mut(sid).unwrap().format_chars(0..text.len(), |f| {
        f.over.font_family = Some("Source Serif 4".into());
        f.over.size = Some(8.0);
        f.over.leading = Some(pagenor_doc::Leading::Points(11.0));
    });
    (d, sid, fid)
}

#[test]
fn horizontal_text_fits_its_baseline_at_the_bottom_inset() {
    // Include spaces, a nonprinting anchor and real descenders, rather than only capitals.
    let text = format!("{}Map gaps ", pagenor_doc::ANCHOR_MARK);
    let (d, sid, _) = baseline_fit_doc(&text, 10.0);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.is_overset());
    let line = &cs.frames[0].lines[0];
    assert_eq!(line.baseline, 10.0);
    assert!(line.descent > 0.0);
    assert!(cs.frames[0].content_height > 10.0, "measured content must retain descenders");
    assert!(line.glyphs.iter().any(|g| g.visible && text[g.byte..].starts_with('g')));
}

#[test]
fn bottom_baseline_fit_preserves_leading_and_paragraph_spacing() {
    let text = "Heading\nFirst line\u{2028}Second line\u{2028}Last line.";
    let (mut d, sid, fid) = baseline_fit_doc(text, 65.5);
    d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.inset = [9.0; 4];
    d.story_mut(sid).unwrap().paras[0].para.space_after = Some(4.5);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.is_overset());
    assert_eq!(cs.frames[0].lines.iter().map(|l| l.baseline).collect::<Vec<_>>(), [19.0, 34.5, 45.5, 56.5]);
    assert_eq!(cs.frames[0].columns[0].y1, 56.5);
    assert_eq!(cs.frames[0].range.end, text.len());
}

#[test]
fn baseline_beyond_bottom_still_oversets_and_threads() {
    let text = "First\u{2028}Second";
    let (mut d, sid, f1) = baseline_fit_doc(text, 20.75);
    let before = compose_story(&d, sid, &ComposeOptions::default());
    assert_eq!(before.line_count(), 1);
    assert_eq!(before.overset_at, Some("First\u{2028}".len()));
    let lid = d.default_layer();
    let (f2, _) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 50.0, 200.0, 60.0), lid, "", ParaFormat::default()).unwrap();
    let options = d.item(f1).unwrap().text_frame().unwrap().options.clone();
    d.item_mut(f2).unwrap().text_frame_mut().unwrap().options = options;
    d.thread(f1, f2).unwrap();
    let after = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!after.is_overset());
    assert_eq!(after.frames.iter().map(|f| f.lines.len()).collect::<Vec<_>>(), [1, 1]);
    assert_eq!(after.frames[0].lines[0].baseline, before.frames[0].lines[0].baseline);
}

#[test]
fn vertical_text_keeps_its_full_cross_line_extent() {
    let (mut d, sid, fid) = baseline_fit_doc("Map", 200.0);
    let it = d.item_mut(fid).unwrap();
    it.path = pagenor_geom::shapes::rectangle(Rect::new(0.0, 0.0, 10.0, 200.0));
    d.story_mut(sid).unwrap().vertical = true;
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(cs.is_overset());
    assert_eq!(cs.line_count(), 0);
}

#[test]
fn inline_objects_still_clear_the_bottom_edge() {
    let (mut d, sid, _) = baseline_fit_doc("Text", 10.0);
    let it = pagenor_doc::Item::new(
        ItemId(d.alloc()),
        d.default_layer(),
        pagenor_doc::Shape::Rectangle,
        pagenor_geom::shapes::rectangle(Rect::new(0.0, 0.0, 6.0, 6.0)),
    );
    d.story_mut(sid).unwrap().insert_object(0, pagenor_doc::AnchoredObject::new(it, pagenor_doc::AnchorPosition::Inline { y_offset: -3.0 }));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(cs.is_overset());
    assert_eq!(cs.line_count(), 0);
}

/// An inline object is bidi-neutral, as U+FFFC is: in a right-to-left paragraph it keeps its place
/// in the reading order between Latin text and the Arabic after it. Its private-use mark is a
/// strong left-to-right character, which joined it to the Latin run before it, so it was drawn on
/// the far side of that run.
#[test]
fn an_inline_object_keeps_its_place_in_right_to_left_text() {
    let text = "ab  \u{0628}";
    let para = ParaAttrs { direction: Some(pagenor_doc::TextDirection::RightToLeft), ..Default::default() };
    let (mut d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 300.0, 100.0), para);
    d.settings.glyph_fallback = true;
    let it = pagenor_doc::Item::new(
        ItemId(d.alloc()),
        d.default_layer(),
        pagenor_doc::Shape::Rectangle,
        pagenor_geom::shapes::rectangle(Rect::new(0.0, 0.0, 6.0, 6.0)),
    );
    let at = 3;
    d.story_mut(sid).unwrap().insert_object(at, pagenor_doc::AnchoredObject::new(it, pagenor_doc::AnchorPosition::Inline { y_offset: 0.0 }));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let line = &cs.frames[0].lines[0];
    let x = |byte: usize| line.glyphs.iter().find(|g| g.byte == byte).map(|g| g.x).unwrap();
    let beh = text.find('\u{0628}').unwrap() + pagenor_doc::OBJECT_MARK.len_utf8();
    let (latin, object, arabic) = (x(0), x(at), x(beh));
    // Read right to left: the Latin text, the object, then the Arabic letter.
    assert!(arabic < object && object < latin, "arabic {arabic}, object {object}, latin {latin}");
}

#[test]
fn custom_anchors_do_not_change_bottom_baseline_fitting() {
    let (mut d, sid, _) = baseline_fit_doc("Text", 10.0);
    let it = pagenor_doc::Item::new(
        ItemId(d.alloc()),
        d.default_layer(),
        pagenor_doc::Shape::Rectangle,
        pagenor_geom::shapes::rectangle(Rect::new(0.0, 0.0, 6.0, 6.0)),
    );
    let pos = pagenor_doc::AnchorPosition::Custom {
        x_relative: Default::default(),
        y_relative: Default::default(),
        x_offset: 0.0,
        y_offset: 0.0,
        object_point: 0,
        ref_point: 0,
        keep_within_column: false,
    };
    d.story_mut(sid).unwrap().insert_object(0, pagenor_doc::AnchoredObject::new(it, pos));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.is_overset());
    assert_eq!(cs.line_count(), 1);
    assert_eq!(cs.frames[0].objects.len(), 1);
}

#[test]
fn baseline_shift_keeps_its_metrics_and_glyph_offset_at_bottom() {
    let (mut d, sid, _) = baseline_fit_doc("Map", 10.0);
    let plain = compose_story(&d, sid, &ComposeOptions::default());
    d.story_mut(sid).unwrap().format_chars(0..3, |f| f.over.baseline_shift = Some(-3.0));
    let shifted = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!plain.is_overset() && !shifted.is_overset());
    let (p, s) = (&plain.frames[0].lines[0], &shifted.frames[0].lines[0]);
    assert_eq!(p.baseline, s.baseline);
    assert!((s.descent - p.descent - 3.0).abs() < 1e-6);
    assert!((s.glyphs[0].y - p.glyphs[0].y - 3.0).abs() < 1e-6);
}

#[test]
fn path_text_keeps_the_original_vertical_fit_limit() {
    // A path's synthetic layout area is not an ordinary text frame: admitting a
    // second line would paint both lines on the same path, regardless of leading.
    for separator in ['\n', pagenor_doc::story::FORCED_LINE_BREAK] {
        for leading in [8.0, 10.0] {
            let text = format!("HELLO{separator}WORLD");
            let (mut d, sid, fid) = doc_with(&text, Rect::new(0.0, 0.0, 200.0, 100.0), ParaAttrs::default());
            let it = d.item_mut(fid).unwrap();
            it.shape = pagenor_doc::Shape::Path;
            it.path = pagenor_geom::shapes::line(Point::ZERO, Point::new(200.0, 0.0));
            it.text_frame_mut().unwrap().options.path =
                Some(pagenor_doc::PathType { start: 0.0, flip: false, align: pagenor_doc::PathAlign::Baseline });
            d.story_mut(sid).unwrap().format_chars(0..text.len(), |f| {
                f.over.font_family = Some("Source Serif 4".into());
                f.over.size = Some(20.0);
                f.over.leading = Some(pagenor_doc::Leading::Points(leading));
            });
            let cs = compose_story(&d, sid, &ComposeOptions::default());
            assert_eq!(cs.line_count(), 1, "{separator:?}, leading {leading}");
            assert_eq!(cs.overset_at, Some("HELLO".len() + separator.len_utf8()));
        }
    }
}

fn two_keep_frames(text: &str) -> (Document, StoryId, ItemId, ItemId) {
    let (mut d, sid, first) = baseline_fit_doc(text, 48.0);
    d.item_mut(first).unwrap().path = pagenor_geom::shapes::rectangle(Rect::new(0.0, 0.0, 75.0, 48.0));
    let lid = d.default_layer();
    let (second, _) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(100.0, 0.0, 210.0, 69.0), lid, "", ParaFormat::default()).unwrap();
    let options = d.item(first).unwrap().text_frame().unwrap().options.clone();
    d.item_mut(second).unwrap().text_frame_mut().unwrap().options = options;
    d.thread(first, second).unwrap();
    (d, sid, first, second)
}

#[test]
fn keep_chain_spanning_frames_does_not_empty_its_top_column() {
    let a = "One\u{2028}Two\u{2028}Three\u{2028}Four\u{2028}Five\u{2028}Six";
    let b = "Seven\u{2028}Eight\u{2028}Nine\u{2028}Ten";
    let text = format!("{a}\n{b}\nEnd");
    let (mut d, sid, first, second) = two_keep_frames(&text);
    let paras = &mut d.story_mut(sid).unwrap().paras;
    paras[0].para.keep_with_next = Some(2);
    paras[0].para.space_after = Some(2.0);
    paras[1].para.keep_with_next = Some(2);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    // The keep chain cannot fit in either column. Fall back to flowing it, rather
    // than moving a paragraph already at a column top and throwing that column away.
    assert_eq!(cs.frame(first).unwrap().lines.len(), 4);
    assert_eq!(cs.frame(second).unwrap().lines.len(), 6);
    assert_eq!(cs.overset_at, Some(a.len() + b.len() + 2));
}

#[test]
fn satisfiable_keep_chain_still_moves_together_to_the_next_frame() {
    let text = "One\u{2028}Two\nHeading\nSubheading\nBody";
    let (mut d, sid, first, second) = two_keep_frames(text);
    let paras = &mut d.story_mut(sid).unwrap().paras;
    paras[1].para.keep_with_next = Some(1);
    paras[2].para.keep_with_next = Some(1);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.is_overset());
    assert_eq!(cs.frame(first).unwrap().lines.len(), 2);
    assert_eq!(cs.frame(second).unwrap().lines.iter().map(|l| l.para).collect::<Vec<_>>(), [1, 2, 3]);
}

/// OS/2 field offsets: sTypoAscender, sxHeight, sCapHeight.
const TYPO_ASCENDER: usize = 68;
const X_HEIGHT: usize = 86;
const CAP_HEIGHT: usize = 88;

/// Source Sans 3 Regular (1000 units per em; OS/2 typo ascender = hhea ascender = 1000, cap height
/// 660, x height 486) renamed to `family` (13 characters, the length of "Source Sans 3"), with the
/// OS/2 fields at the given offsets set, or without an OS/2 table for `None`.
fn test_font(family: &str, os2_fields: Option<&[(usize, i16)]>) -> Vec<u8> {
    let mut b = pagenor_fonts::bundled()[0].to_vec();
    assert_eq!(family.len(), "Source Sans 3".len());
    let utf16 = |s: &str| s.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<u8>>();
    for (from, to) in [(utf16("Source Sans 3"), utf16(family)), (b"Source Sans 3".to_vec(), family.as_bytes().to_vec())] {
        let mut i = 0;
        while let Some(p) = b[i..].windows(from.len()).position(|w| w == from.as_slice()) {
            b[i + p..i + p + to.len()].copy_from_slice(&to);
            i += p + to.len();
        }
    }
    let tables = u16::from_be_bytes([b[4], b[5]]) as usize;
    let rec = (0..tables).map(|t| 12 + 16 * t).find(|&r| &b[r..r + 4] == b"OS/2").unwrap();
    match os2_fields {
        Some(fields) => {
            let os2 = u32::from_be_bytes(b[rec + 8..rec + 12].try_into().unwrap()) as usize;
            for &(at, v) in fields {
                b[os2 + at..os2 + at + 2].copy_from_slice(&v.to_be_bytes());
            }
        }
        // Still sorted between its neighbours, so the table directory stays valid.
        None => b[rec..rec + 4].copy_from_slice(b"OS/1"),
    }
    b
}

/// [`test_font`] with OS/2 `sTypoAscender` set to `typo_ascender`, or without OS/2 for `None`.
fn typo_test_font(family: &str, typo_ascender: Option<i16>) -> Vec<u8> {
    test_font(family, typo_ascender.map(|v| [(TYPO_ASCENDER, v)]).as_ref().map(|f| f.as_slice()))
}

/// First baseline (frame space) of a 20 pt line in `family` in a frame at y = 36 with a 4 pt top
/// inset, set up by `opts`.
fn first_baseline_in(family: &str, opts: impl Fn(&mut pagenor_doc::TextFrameOptions)) -> f64 {
    first_baseline_in_dir(family, false, opts)
}

/// [`first_baseline_in`] in a vertical story when `vertical`.
fn first_baseline_in_dir(family: &str, vertical: bool, opts: impl Fn(&mut pagenor_doc::TextFrameOptions)) -> f64 {
    let (mut d, sid, fid) = doc_with("Hxg Hxg", Rect::new(36.0, 36.0, 300.0, 300.0), ParaAttrs::default());
    d.story_mut(sid).unwrap().format_chars(0..7, |f| {
        f.over.font_family = Some(family.into());
        f.over.font_style = Some("Regular".into());
        f.over.size = Some(20.0);
    });
    d.story_mut(sid).unwrap().vertical = vertical;
    let tf = d.item_mut(fid).unwrap().text_frame_mut().unwrap();
    tf.options.inset = [4.0, 0.0, 0.0, 0.0];
    opts(&mut tf.options);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    cs.frames[0].lines[0].baseline
}

#[test]
fn ascent_first_baseline_uses_the_typographic_ascender() {
    use pagenor_doc::FirstBaseline;
    let db = pagenor_fonts::FontDb::global();
    db.add_font(typo_test_font("TypoAscent 07", Some(700)));
    let face = db.face("TypoAscent 07", "Regular");
    assert_eq!(face.family, "TypoAscent 07");
    assert_eq!((face.ascent, face.typo_ascent), (1000.0, 700.0), "hhea 1 em, typo 0.7 em");
    let top = 36.0 + 4.0;
    let at = |kind: FirstBaseline, min: f64| {
        first_baseline_in("TypoAscent 07", |o| {
            o.first_baseline = kind;
            o.first_baseline_min = min;
        })
    };
    let close = |a: f64, b: f64| (a - b).abs() < 0.01;
    // Ascent: top + typo ascender (0.7 em of 20 pt), not the hhea ascender (1 em).
    assert!(close(at(FirstBaseline::Ascent, 0.0), top + 14.0), "{}", at(FirstBaseline::Ascent, 0.0));
    // The minimum offset still wins when it is larger.
    assert!(close(at(FirstBaseline::Ascent, 18.0), top + 18.0));
    assert!(close(at(FirstBaseline::Ascent, 10.0), top + 14.0));
    // The other kinds don't use it.
    assert!(close(at(FirstBaseline::CapHeight, 0.0), top + 0.660 * 20.0));
    assert!(close(at(FirstBaseline::XHeight, 0.0), top + 0.486 * 20.0));
    assert!(close(at(FirstBaseline::Leading, 0.0), top + 24.0));
    assert!(close(at(FirstBaseline::Fixed, 0.0), top));
    // Vertical scale scales it like the ascent.
    let (mut d, sid, fid) = doc_with("Hxg", Rect::new(36.0, 36.0, 300.0, 300.0), ParaAttrs::default());
    d.story_mut(sid).unwrap().format_chars(0..3, |f| {
        f.over.font_family = Some("TypoAscent 07".into());
        f.over.size = Some(20.0);
        f.over.v_scale = Some(1.5);
    });
    d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.inset = [4.0, 0.0, 0.0, 0.0];
    let l = &compose_story(&d, sid, &ComposeOptions::default()).frames[0].lines[0];
    assert!(close(l.baseline, top + 21.0), "{}", l.baseline);
    // The line box keeps the font's ascent.
    assert!(close(l.ascent, 30.0), "{}", l.ascent);
    // A mixed first line takes its tallest typographic ascender: 0.7 × 20 pt beats 1 em × 10 pt …
    let (mut d, sid, fid) = doc_with("Hxg Hxg", Rect::new(36.0, 36.0, 300.0, 300.0), ParaAttrs::default());
    let st = d.story_mut(sid).unwrap();
    st.format_chars(0..3, |f| {
        f.over.font_family = Some("TypoAscent 07".into());
        f.over.size = Some(20.0);
    });
    st.format_chars(3..7, |f| {
        f.over.font_family = Some("Source Sans 3".into());
        f.over.size = Some(10.0);
    });
    d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.inset = [4.0, 0.0, 0.0, 0.0];
    let first = |d: &Document| compose_story(d, sid, &ComposeOptions::default()).frames[0].lines[0].baseline;
    assert!(close(first(&d), top + 14.0), "{}", first(&d));
    // … and 1 em × 16 pt beats it.
    d.story_mut(sid).unwrap().format_chars(3..7, |f| f.over.size = Some(16.0));
    assert!(close(first(&d), top + 16.0), "{}", first(&d));
}

#[test]
fn ascent_first_baseline_falls_back_to_the_ascent_without_a_usable_typo_ascender() {
    let db = pagenor_fonts::FontDb::global();
    // No OS/2 table, a negative and an absurd typo ascender: the (hhea) ascent, 1 em.
    for (family, typo) in [("TypoAscentNoO", None), ("TypoAscentNeg", Some(-300)), ("TypoAscentBig", Some(i16::MAX))] {
        db.add_font(typo_test_font(family, typo));
        let face = db.face(family, "Regular");
        assert_eq!(face.family, family);
        assert_eq!(face.typo_ascent, face.ascent, "{family}");
        let b = first_baseline_in(family, |_| {});
        assert!((b - (36.0 + 4.0 + 20.0)).abs() < 0.01, "{family}: {b}");
    }
}

#[test]
fn vertical_frames_keep_the_ascent_first_baseline() {
    let db = pagenor_fonts::FontDb::global();
    db.add_font(typo_test_font("TypoAscentVrt", Some(700)));
    let b = first_baseline_in_dir("TypoAscentVrt", true, |o| {
        o.inset = [0.0; 4];
    });
    // Composed in the turned box (no inset): the hhea ascent, 1 em of 20 pt.
    assert!((b - 20.0).abs() < 0.01, "{b}");
}

#[test]
fn cap_height_and_x_height_first_baselines_use_the_fonts_cap_and_x_heights() {
    use pagenor_doc::FirstBaseline;
    let db = pagenor_fonts::FontDb::global();
    db.add_font(test_font("CapXHeight 01", Some(&[(CAP_HEIGHT, 500), (X_HEIGHT, 300)])));
    let face = db.face("CapXHeight 01", "Regular");
    assert_eq!(face.family, "CapXHeight 01");
    assert_eq!((face.ascent, face.cap_height, face.x_height), (1000.0, 500.0, 300.0));
    let top = 36.0 + 4.0;
    let at = |kind: FirstBaseline, min: f64| {
        first_baseline_in("CapXHeight 01", |o| {
            o.first_baseline = kind;
            o.first_baseline_min = min;
        })
    };
    let close = |a: f64, b: f64| (a - b).abs() < 0.01;
    // Cap height 0.5 em and x height 0.3 em of 20 pt, not 0.72 / 0.5 of the 1 em ascent.
    assert!(close(at(FirstBaseline::CapHeight, 0.0), top + 10.0), "{}", at(FirstBaseline::CapHeight, 0.0));
    assert!(close(at(FirstBaseline::XHeight, 0.0), top + 6.0), "{}", at(FirstBaseline::XHeight, 0.0));
    // The minimum offset still wins when it is larger.
    assert!(close(at(FirstBaseline::CapHeight, 12.0), top + 12.0));
    assert!(close(at(FirstBaseline::XHeight, 5.0), top + 6.0));
    // Vertical scale and a raised baseline count, as for the ascent.
    let (mut d, sid, fid) = doc_with("Hxg Hxg", Rect::new(36.0, 36.0, 300.0, 300.0), ParaAttrs::default());
    let st = d.story_mut(sid).unwrap();
    st.format_chars(0..7, |f| {
        f.over.font_family = Some("CapXHeight 01".into());
        f.over.size = Some(20.0);
        f.over.v_scale = Some(1.5);
    });
    st.format_chars(4..5, |f| f.over.baseline_shift = Some(1.0));
    let tf = d.item_mut(fid).unwrap().text_frame_mut().unwrap();
    tf.options.inset = [4.0, 0.0, 0.0, 0.0];
    tf.options.first_baseline = FirstBaseline::CapHeight;
    let first = |d: &Document| compose_story(d, sid, &ComposeOptions::default()).frames[0].lines[0].baseline;
    assert!(close(first(&d), top + 15.0 + 1.0), "{}", first(&d));
    d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.first_baseline = FirstBaseline::XHeight;
    assert!(close(first(&d), top + 9.0 + 1.0), "{}", first(&d));
}

#[test]
fn cap_height_and_x_height_fall_back_without_usable_os2_values() {
    use pagenor_doc::FirstBaseline;
    let db = pagenor_fonts::FontDb::global();
    // No OS/2 table, zero / negative and absurd values: the top of the H (0.656 em) and 0.5 of the
    // (1 em) ascent.
    let zero: &[(usize, i16)] = &[(CAP_HEIGHT, 0), (X_HEIGHT, -40)];
    let big: &[(usize, i16)] = &[(CAP_HEIGHT, i16::MAX), (X_HEIGHT, i16::MAX)];
    for (family, fields) in [("CapXHeightNoO", None), ("CapXHeightNeg", Some(zero)), ("CapXHeightBig", Some(big))] {
        db.add_font(test_font(family, fields));
        let face = db.face(family, "Regular");
        assert_eq!(face.family, family);
        assert_eq!((face.cap_height, face.x_height), (656.0, face.ascent * 0.5), "{family}");
        let cap = first_baseline_in(family, |o| o.first_baseline = FirstBaseline::CapHeight);
        let x = first_baseline_in(family, |o| o.first_baseline = FirstBaseline::XHeight);
        assert!((cap - (40.0 + 13.12)).abs() < 0.01 && (x - (40.0 + 10.0)).abs() < 0.01, "{family}: {cap} {x}");
    }
}

#[test]
fn vertical_frames_keep_the_cap_height_and_x_height_first_baselines() {
    use pagenor_doc::FirstBaseline;
    let db = pagenor_fonts::FontDb::global();
    db.add_font(test_font("CapXHeightVrt", Some(&[(CAP_HEIGHT, 500), (X_HEIGHT, 300)])));
    let at = |kind: FirstBaseline| {
        first_baseline_in_dir("CapXHeightVrt", true, |o| {
            o.first_baseline = kind;
            o.inset = [0.0; 4];
        })
    };
    // 0.72 and 0.5 of the 1 em ascent of 20 pt.
    assert!((at(FirstBaseline::CapHeight) - 14.4).abs() < 0.01, "{}", at(FirstBaseline::CapHeight));
    assert!((at(FirstBaseline::XHeight) - 10.0).abs() < 0.01, "{}", at(FirstBaseline::XHeight));
}

// ---------- drop caps ----------

/// `text` set 10 pt on 12 pt leading in a 300 pt measure, with `para` on top.
fn drop_doc(text: &str, para: ParaAttrs) -> (Document, StoryId, ItemId) {
    drop_doc_in(text, Rect::new(0.0, 0.0, 300.0, 1000.0), para)
}

fn drop_doc_in(text: &str, rect: Rect, para: ParaAttrs) -> (Document, StoryId, ItemId) {
    let (mut d, sid, fid) = doc_with(text, rect, para);
    for p in &mut d.story_mut(sid).unwrap().paras {
        p.chars = pagenor_doc::CharAttrs { size: Some(10.0), leading: Some(pagenor_doc::Leading::Points(12.0)), ..Default::default() };
    }
    (d, sid, fid)
}

fn drop_cap(lines: u32, chars: u32) -> ParaAttrs {
    ParaAttrs { drop_cap_lines: Some(lines), drop_cap_chars: Some(chars), ..Default::default() }
}

/// Cap height of a placed glyph, in points.
fn cap_of(g: &PlacedGlyph) -> f64 {
    g.face.cap_height * g.sy
}

/// x of the first glyph of `l` set from story byte `from` on.
fn text_x(l: &Line, from: usize) -> f64 {
    l.glyphs.iter().find(|g| g.len > 0 && g.byte >= from).map(|g| g.x).unwrap()
}

#[test]
fn drop_cap_spans_lines_and_indents_them() {
    let text = [LOREM; 2].join(" ");
    let (plain, psid, _) = drop_doc(&text, ParaAttrs::default());
    let plain = compose_story(&plain, psid, &ComposeOptions::default());
    let (d, sid, _) = drop_doc(&text, drop_cap(3, 1));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    let pl = all_lines(&plain);
    assert!(lines.len() > 4);
    // Baselines don't move.
    for (k, l) in lines.iter().enumerate() {
        assert!((l.baseline - (pl[0].baseline + 12.0 * k as f64)).abs() < 1e-6, "line {k} at {}", l.baseline);
    }
    // The drop cap: the first glyph, on line 1, its baseline on line 3's and its cap top on line 1's.
    let dc = &lines[0].glyphs[0];
    assert_eq!((dc.byte, dc.len), (0, 1));
    assert!((lines[0].baseline + dc.y - lines[2].baseline).abs() < 1e-6, "drop cap baseline {}", lines[0].baseline + dc.y);
    let body = lines[0].glyphs.iter().find(|g| g.byte == 1).unwrap();
    let top = lines[2].baseline - cap_of(dc);
    assert!((top - (lines[0].baseline - cap_of(body))).abs() < 0.01, "cap top {top}");
    assert!(dc.sy > body.sy * 3.0);
    // Lines 1–3 start after it, line 4 at the frame edge.
    let right = dc.x + dc.adv;
    assert!(right > 20.0);
    for l in &lines[..3] {
        assert!(text_x(l, 1) >= right - 1e-6, "{} < {right}", text_x(l, 1));
        assert!(l.end_x <= l.x1 + 0.5);
    }
    assert!(text_x(lines[3], 1) < 0.5);
    // The text stays in order: the drop cap starts line 1 (exports and caret read it there).
    assert_eq!(lines[0].range.start, 0);
}

#[test]
fn drop_cap_of_two_characters_as_a_local_override() {
    let (d, sid, _) = drop_doc(LOREM, drop_cap(2, 2));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    let (a, b) = (&lines[0].glyphs[0], &lines[0].glyphs[1]);
    assert_eq!((a.byte, b.byte), (0, 1));
    let body = lines[0].glyphs.iter().find(|g| g.byte == 2).unwrap();
    for g in [a, b] {
        assert!((lines[0].baseline + g.y - lines[1].baseline).abs() < 1e-6);
        assert!(g.sy > body.sy * 1.5);
    }
    assert!((b.x - (a.x + a.adv)).abs() < 1e-6, "the drop cap characters sit side by side");
    let right = b.x + b.adv;
    assert!(text_x(lines[0], 2) >= right - 1e-6 && text_x(lines[1], 2) >= right - 1e-6);
    assert!(text_x(lines[2], 2) < 0.5);
}

#[test]
fn short_paragraph_keeps_its_drop_cap_and_the_next_paragraph_is_not_indented() {
    let (mut d, sid, _) = drop_doc(&format!("Short.\n{LOREM}"), drop_cap(3, 1));
    d.story_mut(sid).unwrap().paras[1].para = ParaAttrs::default();
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    assert_eq!(lines.iter().filter(|l| l.para == 0).count(), 1);
    let dc = &lines[0].glyphs[0];
    // Still three lines tall (it may overlap the next paragraph, which isn't indented).
    assert!((dc.y - 24.0).abs() < 1e-6, "{}", dc.y);
    assert!(text_x(lines[1], 7) < 0.5);
}

#[test]
fn drop_cap_counts_code_points_without_splitting_clusters_and_clamps_to_the_paragraph() {
    // Four characters: a letter, its combining mark, another letter and a no-break space.
    let (d, sid, _) = drop_doc("A\u{301}B\u{a0}rest of the words", drop_cap(2, 4));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let l = &cs.frames[0].lines[0];
    let big: Vec<usize> = l.glyphs.iter().filter(|g| g.len > 0 && g.y > 1.0).map(|g| g.byte).collect();
    assert!(big.contains(&0) && big.contains(&3), "{big:?}");
    assert!(big.iter().all(|b| *b < 6), "the r isn't part of it: {big:?}");
    // One character that has a combining mark after it takes the mark too.
    let (d, sid, _) = drop_doc("e\u{301}tude and more words", drop_cap(2, 1));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let l = &cs.frames[0].lines[0];
    let big: Vec<usize> = l.glyphs.iter().filter(|g| g.y > 1.0).map(|g| g.byte).collect();
    assert!(!big.is_empty() && big.iter().all(|b| *b < 3), "{big:?}");
    assert!(l.glyphs.iter().any(|g| g.byte == 0 && g.y > 1.0));
    // More characters than the paragraph has: all of them, and nothing of the next paragraph.
    let (mut d, sid, _) = drop_doc("Hi\nNext", drop_cap(2, 50));
    d.story_mut(sid).unwrap().paras[1].para = ParaAttrs::default();
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    assert!(lines[0].glyphs.iter().filter(|g| g.len > 0).all(|g| g.y > 1.0));
    assert!(lines[1].glyphs.iter().all(|g| g.y.abs() < 1e-6));
}

#[test]
fn hostile_drop_cap_values_do_not_panic() {
    for (lines, chars) in [(u32::MAX, u32::MAX), (1_000_000, 1), (2, 0), (0, 3)] {
        let (d, sid, _) = drop_doc(LOREM, drop_cap(lines, chars));
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        let g = &cs.frames[0].lines[0].glyphs[0];
        assert!(g.y.is_finite() && g.sy.is_finite() && g.y <= 12.0 * 25.0, "{lines}/{chars}: {}", g.y);
    }
    // No lines or no characters: no drop cap.
    let (d, sid, _) = drop_doc(LOREM, drop_cap(0, 3));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(cs.frames[0].lines[0].glyphs[0].y.abs() < 1e-6);
}

#[test]
fn one_line_drop_cap_is_not_enlarged() {
    let (d, sid, _) = drop_doc(LOREM, drop_cap(1, 1));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let l = &cs.frames[0].lines[0];
    let (dc, body) = (&l.glyphs[0], l.glyphs.iter().find(|g| g.byte == 1).unwrap());
    assert!((cap_of(dc) - cap_of(body)).abs() < 0.01 && dc.y.abs() < 1e-6);
}

#[test]
fn drop_cap_stays_with_the_first_line_across_a_column_break() {
    // Two lines fit a column: line 3 starts the second column, at its edge.
    let (mut d, sid, fid) = drop_doc_in(&[LOREM; 2].join(" "), Rect::new(0.0, 0.0, 400.0, 30.0), drop_cap(3, 1));
    d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.columns = 2;
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let ft = &cs.frames[0];
    let col1: Vec<&Line> = ft.lines.iter().filter(|l| l.column == 1).collect();
    assert_eq!(ft.lines.iter().filter(|l| l.column == 0).count(), 2, "{:?}", ft.lines.iter().map(|l| l.column).collect::<Vec<_>>());
    let dc = &ft.lines[0].glyphs[0];
    assert!((dc.y - 24.0).abs() < 1e-6, "{}", dc.y);
    assert!(text_x(&ft.lines[1], 1) >= dc.x + dc.adv - 1e-6);
    assert!((text_x(col1[0], 1) - ft.columns[1].x0).abs() < 0.5);
}

#[test]
fn drop_cap_in_right_to_left_paragraphs_is_on_the_right() {
    let para = ParaAttrs { direction: Some(pagenor_doc::TextDirection::RightToLeft), align: Some(Align::Right), ..drop_cap(2, 1) };
    let (d, sid, _) = drop_doc(LOREM, para);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    let dc = lines[0].glyphs.iter().find(|g| g.byte == 0).unwrap();
    assert!((dc.x + dc.adv - 300.0).abs() < 0.5, "{}", dc.x + dc.adv);
    for l in &lines[..2] {
        assert!(l.glyphs.iter().filter(|g| g.byte > 0 && g.visible).all(|g| g.x + g.adv <= dc.x + 0.5));
    }
    assert!(lines[2].end_x > 299.0 || lines[2].glyphs.iter().any(|g| g.x + g.adv > 299.0));
}

#[test]
fn vertical_frames_set_no_drop_cap() {
    let (mut d, sid, _) = drop_doc(LOREM, drop_cap(3, 1));
    d.story_mut(sid).unwrap().vertical = true;
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(cs.frames[0].lines[0].glyphs[0].y.abs() < 1e-6);
}

#[test]
fn drop_cap_takes_its_character_style_and_nested_styles_count_it() {
    let (mut d, sid, _) = drop_doc(LOREM, ParaAttrs { drop_cap_style: Some("Initial".into()), ..drop_cap(2, 3) });
    for (name, fill) in [("Initial", "Initial Red"), ("Lead", "Lead Blue")] {
        std::sync::Arc::make_mut(&mut d.styles).character.push(pagenor_doc::CharacterStyle {
            name: name.into(),
            based_on: None,
            chars: pagenor_doc::CharAttrs { fill: Some(fill.into()), ..Default::default() },
            shortcut: String::new(),
        });
    }
    let fill = |cs: &ComposedStory, g: &PlacedGlyph| cs.styles[g.style as usize].fill.clone();
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let l = &cs.frames[0].lines[0];
    let at = |b: usize| l.glyphs.iter().find(|g| g.byte == b).unwrap();
    assert_eq!(fill(&cs, at(0)), "Initial Red");
    assert_eq!(fill(&cs, at(2)), "Initial Red");
    assert_eq!(fill(&cs, at(3)), "[Black]");
    // A nested style "through 1 drop cap" covers the drop cap; the next one starts after it.
    let ns = |style: &str, until: pagenor_doc::NestedUntil| pagenor_doc::NestedStyle { style: style.into(), through: true, count: 1, until };
    d.story_mut(sid).unwrap().paras[0].para = ParaAttrs {
        nested_styles: Some(vec![ns("Lead", pagenor_doc::NestedUntil::Dropcap), ns("Initial", pagenor_doc::NestedUntil::Words)]),
        ..drop_cap(2, 3)
    };
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let l = &cs.frames[0].lines[0];
    let at = |b: usize| l.glyphs.iter().find(|g| g.byte == b).unwrap();
    assert_eq!(fill(&cs, at(0)), "Lead Blue");
    assert_eq!(fill(&cs, at(2)), "Lead Blue");
    assert_eq!(fill(&cs, at(3)), "Initial Red", "the second nested style starts after the drop cap");
    let first_space = LOREM.find(' ').unwrap();
    assert_eq!(fill(&cs, at(first_space + 1)), "[Black]");
}

#[test]
fn drop_cap_caret_and_hit_testing() {
    let (d, sid, _) = drop_doc(LOREM, drop_cap(3, 1));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    let dc = lines[0].glyphs[0].clone();
    let drop_box = lines[0].drop_cap.unwrap().rect;
    assert!(drop_box.y1 > lines[2].baseline - 0.01 && drop_box.y0 < lines[0].baseline - 5.0, "{drop_box:?}");
    // A click on the lower half of the big letter (beside line 3) is at the drop cap.
    let y = lines[2].baseline - 2.0;
    assert_eq!(hit(&cs, 0, Point::new(dc.x + dc.adv * 0.25, y)), Some(0));
    assert_eq!(hit(&cs, 0, Point::new(dc.x + dc.adv * 0.75, y)), Some(1));
    // A double click there is on the drop cap's character, not on line 3's text.
    assert_eq!(hit_char(&cs, 0, Point::new(dc.x + dc.adv * 0.5, y)), Some(0));
    // The caret before the drop cap is as tall as it; after it, beside line 1's text.
    let (_, x, bl, asc, _) = caret(&cs, 0).unwrap();
    assert!((x - dc.x).abs() < 1e-6 && (bl - lines[2].baseline).abs() < 1e-6 && asc > 24.0, "{x} {bl} {asc}");
    let (_, x, bl, _, _) = caret(&cs, 1).unwrap();
    assert!(x >= dc.x + dc.adv - 1e-6 && (bl - lines[0].baseline).abs() < 1e-6);
}

#[test]
fn drop_cap_sits_on_its_line_as_set() {
    // Lines on a 15 pt baseline grid (not the 12 pt leading): the drop cap follows line 3.
    let (mut d, sid, _) = drop_doc(LOREM, ParaAttrs { grid_align: Some(pagenor_doc::GridAlign::AllLines), ..drop_cap(3, 1) });
    d.settings.baseline_grid.increment = 15.0;
    d.settings.baseline_grid.start = 0.0;
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    assert!((lines[1].baseline - lines[0].baseline - 15.0).abs() < 1e-6);
    let dc = &lines[0].glyphs[0];
    assert!((lines[0].baseline + dc.y - lines[2].baseline).abs() < 1e-6);
    let b = lines[0].drop_cap.unwrap();
    assert!((b.baseline - lines[2].baseline).abs() < 1e-6 && b.rect.y1 > lines[2].baseline);
    // Scaled to the grid's line pitch: its cap top is still line 1's.
    let body = lines[0].glyphs.iter().find(|g| g.byte == 1).unwrap();
    assert!((lines[2].baseline - cap_of(dc) - (lines[0].baseline - cap_of(body))).abs() < 0.01);
}

/// A rule in Text Color takes the colour of the paragraph's text: the first character's for the
/// rule above, the last character's for the rule below. A swatch colour is used as is.
#[test]
fn text_color_rules_follow_the_text() {
    use pagenor_doc::{CharAttrs, CharFormat, Rule, TEXT_COLOR};
    let rule = Rule { on: true, weight: 2.0, ..Default::default() };
    let para = ParaAttrs { rule_above: Some(rule.clone()), rule_below: Some(rule.clone()), ..Default::default() };
    let (mut d, sid, fid) = doc_with("Red then blue", Rect::new(0.0, 0.0, 300.0, 200.0), para);
    {
        let s = d.story_mut(sid).unwrap();
        s.format_chars(0..3, |f: &mut CharFormat| f.over.merge(&CharAttrs { fill: Some("Red".into()), fill_tint: Some(0.5), ..Default::default() }));
        s.format_chars(9..13, |f: &mut CharFormat| f.over.fill = Some("Blue".into()));
    }
    let decos = |d: &Document| {
        let cs = compose_story(d, sid, &ComposeOptions::default());
        let mut v: Vec<(f64, String, f32)> = cs.frame(fid).unwrap().decos.iter().map(|dc| (dc.rect.y0, dc.color.clone(), dc.tint)).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.into_iter().map(|(_, c, t)| (c, t)).collect::<Vec<_>>()
    };
    assert_eq!(rule.color, TEXT_COLOR);
    assert_eq!(decos(&d), vec![("Red".to_string(), 0.5), ("Blue".to_string(), 1.0)]);
    let swatch = Rule { color: "[Black]".into(), tint: 0.3, ..rule };
    d.story_mut(sid).unwrap().paras[0].para.rule_above = Some(swatch);
    assert_eq!(decos(&d)[0], ("[Black]".to_string(), 0.3));
}

/// Align Left Edge (InDesign's default): the drop cap's origin moves left by its first letter's
/// left side bearing so its ink starts at the indent, and the lines beside it start where its
/// advance ends. Measured case: 14/18 text, two lines, one character.
#[test]
fn drop_cap_aligns_its_left_edge() {
    let text = format!("Once {LOREM}");
    let compose = |align: Option<bool>| {
        let para = ParaAttrs { left_indent: Some(10.0), drop_cap_align_left: align, ..drop_cap(2, 1) };
        let (mut d, sid, _) = doc_with(&text, Rect::new(0.0, 0.0, 300.0, 1000.0), para);
        d.story_mut(sid).unwrap().paras[0].chars =
            pagenor_doc::CharAttrs { size: Some(14.0), leading: Some(pagenor_doc::Leading::Points(18.0)), ..Default::default() };
        compose_story(&d, sid, &ComposeOptions::default())
    };
    use pagenor_geom::Shape as _;
    let ink_left = |g: &PlacedGlyph| g.x + pagenor_fonts::FontDb::global().outline(g.face.get(), g.gid).bounding_box().x0 * g.sx;
    for align in [None, Some(true), Some(false)] {
        let cs = compose(align);
        let lines = all_lines(&cs);
        let dc = &lines[0].glyphs[0];
        assert_eq!(dc.byte, 0);
        let lsb = ink_left(dc) - dc.x;
        assert!(lsb > 0.5, "the O has a visible side bearing at this size: {lsb}");
        if align != Some(false) {
            assert!((ink_left(dc) - 10.0).abs() < 1e-6, "{align:?}: ink at {}", ink_left(dc));
        } else {
            assert!((dc.x - 10.0).abs() < 1e-6, "origin at {}", dc.x);
        }
        for l in &lines[..2] {
            assert!((text_x(l, 1) - (dc.x + dc.adv)).abs() < 1e-6, "{align:?}: {} vs {}", text_x(l, 1), dc.x + dc.adv);
        }
        assert!((text_x(lines[2], 1) - 10.0).abs() < 1e-6);
    }
}

#[test]
fn caret_follows_spaces_typed_at_the_end() {
    let x_at_end = |text: &str| {
        let (d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 300.0, 100.0), ParaAttrs::default());
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        let end_x = cs.frames[0].lines[0].end_x;
        (caret(&cs, text.len()).unwrap().1, end_x)
    };
    let (word, word_end) = x_at_end("Word");
    let (one, one_end) = x_at_end("Word ");
    let (two, _) = x_at_end("Word  ");
    assert!(one > word + 1.0 && two > one + 1.0, "{word} {one} {two}");
    // The spaces don't count for the line's own length (alignment, justification).
    assert!((one_end - word_end).abs() < 1e-9);
    // Wrapped lines keep their spaces too: a caret between two spaces at a line end sits after
    // the first one.
    let text = "Lorem ipsum dolor sit amet  consectetur";
    let (d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 140.0, 100.0), ParaAttrs::default());
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let l0 = &cs.frames[0].lines[0];
    if l0.range.end == text.find("consectetur").unwrap() {
        let mid = text.find("  ").unwrap() + 1;
        assert!(caret(&cs, mid).unwrap().1 > l0.end_x, "between the trailing spaces");
    }
}

#[test]
fn colour_change_keeps_kerning_and_ligatures_keep_colour() {
    let mut d = Document::new(&NewDocument::default());
    let lid = d.default_layer();
    let (_, sid) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(100.0, 100.0, 400.0, 200.0), lid, "ayay", ParaFormat::default()).unwrap();
    d.story_mut(sid).unwrap().format_chars(0..4, |f| f.over.font_style = Some("Bold".into()));
    let line = |d: &Document| compose_story(d, sid, &ComposeOptions::default()).frames[0].lines[0].clone();
    let xs = |l: &Line| l.glyphs.iter().map(|g| (g.x, g.adv)).collect::<Vec<_>>();
    let kerned = line(&d);
    // The font kerns "ay" (otherwise this test proves nothing).
    d.story_mut(sid).unwrap().format_chars(0..4, |f| f.over.kerning = Some(pagenor_doc::Kerning::None));
    assert_ne!(xs(&line(&d)), xs(&kerned), "Source Serif 4 Bold kerns a–y");
    d.story_mut(sid).unwrap().format_chars(0..4, |f| f.over.kerning = Some(pagenor_doc::Kerning::Metrics));
    // Colour the first "a": positions are unchanged, only its style differs.
    d.story_mut(sid).unwrap().format_chars(0..1, |f| f.over.fill = Some("Cyan".into()));
    let coloured = line(&d);
    assert_eq!(xs(&coloured), xs(&kerned), "a colour change must not change spacing");
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let fill = |l: &Line, i: usize| cs.styles[l.glyphs[i].style as usize].fill.clone();
    assert_eq!(fill(&coloured, 0), "Cyan");
    assert_ne!(fill(&coloured, 1), "Cyan");

    // A ligature never swallows a differently coloured letter: the "i" of "fi" keeps its colour.
    let (_, sid) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(100.0, 300.0, 400.0, 400.0), lid, "fifi", ParaFormat::default()).unwrap();
    d.story_mut(sid).unwrap().format_chars(1..2, |f| f.over.fill = Some("Cyan".into()));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let l = &cs.frames[0].lines[0];
    let at = |b: usize| l.glyphs.iter().find(|g| g.len > 0 && g.byte <= b && b < g.byte + g.len).map(|g| cs.styles[g.style as usize].fill.clone());
    assert_eq!(at(1).as_deref(), Some("Cyan"));
    assert_ne!(at(2).as_deref(), Some("Cyan"));
}

#[test]
fn empty_paragraph_takes_its_marks_format() {
    // Paragraph style text is 12 pt (auto leading 14.4); every character, including the empty
    // paragraph's mark, is 6 pt with 8 pt leading: the empty line must advance 8, not 14.4.
    let text = "One\n\nTwo";
    let (mut d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 200.0, 200.0), ParaAttrs::default());
    d.story_mut(sid).unwrap().format_chars(0..text.len(), |f| {
        f.over.size = Some(6.0);
        f.over.leading = Some(pagenor_doc::Leading::Points(8.0));
    });
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    assert_eq!(lines.len(), 3);
    assert!((lines[1].baseline - lines[0].baseline - 8.0).abs() < 1e-6, "{} {}", lines[0].baseline, lines[1].baseline);
    assert!((lines[2].baseline - lines[1].baseline - 8.0).abs() < 1e-6, "{} {}", lines[1].baseline, lines[2].baseline);
}

#[test]
fn empty_paragraph_uses_its_own_mark_not_the_previous_one() {
    // "One\n" is 20 pt; the empty paragraph's mark (byte 4) and "Two" are 6 pt with 8 pt leading.
    // The format run boundary sits exactly at the empty paragraph's start: its line must take the
    // 8 pt leading of its own mark, not the previous paragraph's 20 pt (auto 24) mark.
    let text = "One\n\nTwo";
    let (mut d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 200.0, 200.0), ParaAttrs::default());
    let st = d.story_mut(sid).unwrap();
    st.format_chars(0..4, |f| f.over.size = Some(20.0));
    st.format_chars(4..text.len(), |f| {
        f.over.size = Some(6.0);
        f.over.leading = Some(pagenor_doc::Leading::Points(8.0));
    });
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    assert_eq!(lines.len(), 3);
    assert!((lines[1].baseline - lines[0].baseline - 8.0).abs() < 1e-6, "{} {}", lines[0].baseline, lines[1].baseline);
}

#[test]
fn cjk_aki_adds_space_without_scaling_outlines() {
    let (mut d, sid, _) = doc_with("AB", Rect::new(0.0, 0.0, 300.0, 100.0), ParaAttrs::default());
    let old = compose_story(&d, sid, &ComposeOptions::default());
    d.story_mut(sid).unwrap().format_chars(0..2, |f| {
        f.over.leading_aki = Some(Some(0.25));
        f.over.trailing_aki = Some(Some(0.5));
    });
    let new = compose_story(&d, sid, &ComposeOptions::default());
    let a = &old.frames[0].lines[0];
    let b = &new.frames[0].lines[0];
    assert!((b.end_x - a.end_x - 18.0).abs() < 1e-6);
    assert_eq!(a.glyphs[0].sx, b.glyphs[0].sx);
    assert!((b.glyphs[0].x - a.glyphs[0].x - 3.0).abs() < 1e-6);
}

#[test]
fn cjk_jidori_sets_group_width_and_survives_narrow_frames() {
    for composer in [pagenor_doc::Composer::SingleLine, pagenor_doc::Composer::Paragraph] {
        let (mut d, sid, _) = doc_with(
            "AB",
            Rect::new(0.0, 0.0, 30.0, 150.0),
            ParaAttrs { composer: Some(composer), glyph_scale_desired: Some(1.2), letter_space_desired: Some(0.2), ..Default::default() },
        );
        d.story_mut(sid).unwrap().format_chars(0..2, |f| f.over.jidori = Some(4));
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        let lines = all_lines(&cs);
        assert_eq!(lines.len(), 1, "an indivisible jidori group must not be emergency-split");
        assert!((lines[0].end_x - lines[0].x0 - 48.0).abs() < 1e-6);
        assert_eq!(lines[0].range, 0..2);
    }
}

#[test]
fn cjk_tsume_removes_sidebearings_without_collapsing_ink() {
    let (mut d, sid, _) = doc_with("HH", Rect::new(0.0, 0.0, 300.0, 100.0), ParaAttrs::default());
    let old = compose_story(&d, sid, &ComposeOptions::default());
    d.story_mut(sid).unwrap().format_chars(0..2, |f| f.over.tsume = Some(1.0));
    let new = compose_story(&d, sid, &ComposeOptions::default());
    let a = &old.frames[0].lines[0];
    let b = &new.frames[0].lines[0];
    let g = &b.glyphs[0];
    let outline = pagenor_fonts::FontDb::global().outline(&g.face, g.gid);
    let ink_width = pagenor_geom::Shape::bounding_box(&*outline).width() * g.sx;
    assert!(ink_width > 0.0);
    assert!((b.end_x - b.x0 - 2.0 * ink_width).abs() < 1e-6);
    assert!(b.end_x < a.end_x);
    assert_eq!(a.glyphs[0].sx, g.sx);
}

#[test]
fn cjk_composite_font_selects_entries_before_shaping() {
    use pagenor_doc::cjk::{CompositeFont, CompositeFontEntry};
    let (mut d, sid, _) = doc_with("A1B", Rect::new(0.0, 0.0, 300.0, 100.0), ParaAttrs::default());
    std::sync::Arc::make_mut(&mut d.styles).composite_fonts.push(CompositeFont {
        name: "Mixed".into(),
        entries: vec![
            CompositeFontEntry { family: "Source Serif 4".into(), ..Default::default() },
            CompositeFontEntry { characters: "0123456789".into(), family: "Source Sans 3".into(), relative_size: 0.5, ..Default::default() },
        ],
    });
    d.story_mut(sid).unwrap().format_chars(0..3, |f| f.over.font_family = Some("CompositeFont/Mixed".into()));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let line = &cs.frames[0].lines[0];
    let a = line.glyphs.iter().find(|g| g.byte == 0).unwrap();
    let n = line.glyphs.iter().find(|g| g.byte == 1).unwrap();
    assert_ne!(a.face.id(), n.face.id());
    assert_eq!(cs.styles[a.style as usize].size, 12.0);
    assert_eq!(cs.styles[n.style as usize].size, 6.0);
    assert!(!cs.styles.iter().any(|s| s.missing_font));
}

#[test]
fn cjk_bunri_does_not_split_double_dash() {
    for composer in [pagenor_doc::Composer::SingleLine, pagenor_doc::Composer::Paragraph] {
        let (d, sid, _) =
            doc_with("--", Rect::new(0.0, 0.0, 5.0, 100.0), ParaAttrs { composer: Some(composer), bunri_kinshi: Some(true), ..Default::default() });
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        assert_eq!(all_lines(&cs).len(), 1);
    }
}

#[test]
fn cjk_custom_kinsoku_disables_selected_breaks() {
    let (mut d, sid, _) = doc_with(
        "甲乙丙丁",
        Rect::new(0.0, 0.0, 25.0, 200.0),
        ParaAttrs {
            composer: Some(pagenor_doc::Composer::SingleLine),
            kinsoku: Some(Some(pagenor_doc::cjk::Kinsoku { name: "Test".into(), no_start: "乙丙丁".into(), ..Default::default() })),
            ..Default::default()
        },
    );
    d.story_mut(sid).unwrap().format_chars(0.."甲乙丙丁".len(), |f| f.over.size = Some(12.0));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert_eq!(all_lines(&cs).len(), 1);
}

#[test]
fn cjk_center_leading_measures_em_centers_across_different_sizes() {
    let (mut d, sid, _) = doc_with("A\nB", Rect::new(0.0, 0.0, 300.0, 200.0), ParaAttrs::default());
    d.story_mut(sid).unwrap().format_chars(0..3, |f| {
        f.over.leading = Some(pagenor_doc::Leading::Points(30.0));
        f.over.leading_model = Some(pagenor_doc::cjk::LeadingModel::Center);
    });
    d.story_mut(sid).unwrap().format_chars(0..1, |f| f.over.size = Some(24.0));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    assert_eq!(lines.len(), 2);
    let center = |l: &Line| {
        let g = &l.glyphs[0];
        let (a, b) = g.face.vertical_metrics();
        l.baseline + (b - a) / (2.0 * (a + b)) * g.face.units_per_em() * g.sy
    };
    assert!((center(lines[1]) - center(lines[0]) - 30.0).abs() < 1e-6);
    assert!((lines[1].baseline - lines[0].baseline - 30.0).abs() > 0.1);
}

#[test]
fn cjk_em_center_alignment_moves_small_characters() {
    let (mut d, sid, _) = doc_with("AB", Rect::new(0.0, 0.0, 300.0, 100.0), ParaAttrs::default());
    d.story_mut(sid).unwrap().format_chars(0..1, |f| f.over.size = Some(24.0));
    d.story_mut(sid).unwrap().format_chars(1..2, |f| f.over.character_alignment = Some(pagenor_doc::cjk::CharacterAlignment::EmCenter));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let line = &cs.frames[0].lines[0];
    let center = |g: &PlacedGlyph| {
        let (a, b) = g.face.vertical_metrics();
        g.y + (b - a) / (2.0 * (a + b)) * g.face.units_per_em() * g.sy
    };
    assert!((center(&line.glyphs[0]) - center(&line.glyphs[1])).abs() < 1e-6);
}

#[test]
fn cjk_hanging_punctuation_uses_frame_edge_without_changing_glyph_size() {
    let k = pagenor_doc::cjk::Kinsoku { name: "Test".into(), no_start: ",".into(), hanging: ",".into(), ..Default::default() };
    let (mut d, sid, fid) = doc_with(
        "AB,",
        Rect::new(0.0, 0.0, 300.0, 100.0),
        ParaAttrs {
            composer: Some(pagenor_doc::Composer::SingleLine),
            kinsoku: Some(Some(k)),
            kinsoku_hang: Some(pagenor_doc::cjk::KinsokuHang::Regular),
            ..Default::default()
        },
    );
    let initial = compose_story(&d, sid, &ComposeOptions::default());
    let line = &initial.frames[0].lines[0];
    let text_w = line.glyphs.iter().take(2).map(|g| g.adv).sum::<f64>();
    // A fresh frame whose measure fits the letters, but not the comma.
    let frame = d.item_mut(fid).unwrap();
    frame.path = pagenor_geom::shapes::rectangle(Rect::new(0.0, 0.0, text_w + 1.0, 100.0));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert_eq!(all_lines(&cs).len(), 1);
    assert_eq!(cs.frames[0].lines[0].glyphs.last().unwrap().sx, line.glyphs.last().unwrap().sx);
}

#[test]
fn cjk_fullwidth_space_obeys_the_paragraph_spacing_switch() {
    let text = "A　B";
    let (mut d, sid, _) = doc_with(
        text,
        Rect::new(0.0, 0.0, 300.0, 100.0),
        ParaAttrs { word_space_desired: Some(2.0), treat_ideographic_space_as_space: Some(false), ..Default::default() },
    );
    let fixed = compose_story(&d, sid, &ComposeOptions::default());
    d.story_mut(sid).unwrap().paras[0].para.treat_ideographic_space_as_space = Some(true);
    let elastic = compose_story(&d, sid, &ComposeOptions::default());
    let space = fixed.frames[0].lines[0].glyphs.iter().find(|g| g.byte == 1).unwrap().adv;
    assert!((elastic.frames[0].lines[0].end_x - fixed.frames[0].lines[0].end_x - space).abs() < 1e-6);
}

#[test]
fn arabic_bidi_keeps_paragraph_context_across_forced_lines() {
    let text = "مرحبا\u{2028}123 - 456";
    let (d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 600.0, 200.0), ParaAttrs::default());
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    assert_eq!(lines.len(), 2);
    let mut gs: Vec<_> = lines[1].glyphs.iter().filter(|g| g.len > 0).collect();
    gs.sort_by(|a, b| a.x.total_cmp(&b.x));
    let actual: String = gs.iter().map(|g| text[g.byte..].chars().next().unwrap()).collect();
    let info = unicode_bidi::BidiInfo::new(text, Some(unicode_bidi::Level::ltr()));
    let start = text.find('1').unwrap();
    let expected = info.reorder_line(&info.paragraphs[0], start..text.len()).to_string();
    assert_eq!(actual, expected);
    assert_ne!(actual, "123 - 456", "the previous Arabic strong character affects number ordering");
}

#[test]
fn arabic_character_direction_override_survives_line_layout() {
    let text = "abc 123 def";
    let (mut d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 600.0, 200.0), ParaAttrs::default());
    d.story_mut(sid).unwrap().format_chars(4..7, |f| f.over.character_direction = Some(pagenor_doc::arabic::CharacterDirection::RightToLeft));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let line = all_lines(&cs)[0];
    let x = |byte| line.glyphs.iter().find(|g| g.byte == byte).unwrap().x;
    assert!(x(4) > x(5) && x(5) > x(6));
    assert!(x(0) < x(6) && x(4) < x(8));
}

#[test]
fn arabic_fallback_marks_stay_with_bases_and_custom_offsets_move_only_marks() {
    let db = pagenor_fonts::FontDb::global();
    let Some(face) = db.fallback_for('ب', db.face(pagenor_fonts::DEFAULT_FAMILY, "Regular").id(), None) else { return };
    if !face.covers('ُ') {
        return;
    }
    let text = "بُبَ";
    let (mut d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 600.0, 200.0), ParaAttrs::default());
    d.settings.glyph_fallback = true;
    let plain = compose_story(&d, sid, &ComposeOptions::default()).frames[0].lines[0].glyphs.clone();
    assert!(plain.iter().all(|g| g.face.id() == face.id()), "fallback must not split Arabic marks into the Latin face");
    assert!(plain.iter().all(|g| g.gid != 0));
    d.story_mut(sid).unwrap().format_chars(0..text.len(), |f| {
        f.over.diacritic_x_offset = Some(200.0);
        f.over.diacritic_y_offset = Some(-100.0);
    });
    let shifted = compose_story(&d, sid, &ComposeOptions::default()).frames[0].lines[0].glyphs.clone();
    let mut marks = 0;
    for (a, b) in plain.iter().zip(&shifted) {
        assert_eq!(a.gid, b.gid);
        assert_eq!(a.adv, b.adv);
        if face.glyph_is_mark(a.gid) {
            marks += 1;
            assert!((b.x - a.x - 2.4).abs() < 1e-6);
            assert!((b.y - a.y - 1.2).abs() < 1e-6);
        } else {
            assert!((a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6);
        }
    }
    assert!(marks > 0);
}

#[test]
fn arabic_joining_context_crosses_character_style_boundaries() {
    let text = "ببب";
    let (mut d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 600.0, 200.0), ParaAttrs::default());
    d.settings.glyph_fallback = true;
    let plain = compose_story(&d, sid, &ComposeOptions::default()).frames[0].lines[0].glyphs.clone();
    if plain.iter().any(|g| g.gid == 0) {
        return;
    }
    d.story_mut(sid).unwrap().format_chars(2..4, |f| f.over.fill = Some("Paper".into()));
    let split = compose_story(&d, sid, &ComposeOptions::default()).frames[0].lines[0].glyphs.clone();
    assert_eq!(plain.iter().map(|g| (g.byte, g.gid)).collect::<Vec<_>>(), split.iter().map(|g| (g.byte, g.gid)).collect::<Vec<_>>());
}

#[test]
fn arabic_character_kashida_switch_prevents_insertion() {
    let text = "بسم الله الرحمن الرحيم الحمد لله رب العالمين";
    let (mut d, sid, _) = doc_with(
        text,
        Rect::new(0.0, 0.0, 160.0, 300.0),
        ParaAttrs { direction: Some(pagenor_doc::TextDirection::RightToLeft), align: Some(Align::RightJustified), ..Default::default() },
    );
    d.settings.glyph_fallback = true;
    d.story_mut(sid).unwrap().format_chars(0..text.len(), |f| f.over.allow_kashidas = Some(false));
    let off = compose_story(&d, sid, &ComposeOptions::default());
    assert!(all_lines(&off).iter().all(|l| l.glyphs.iter().all(|g| g.len > 0 || g.face.glyph_for('\u{0640}') != g.gid)));
}

#[test]
fn arabic_indic_digit_conversion_retains_original_utf8_ranges() {
    let text = "١٢٣";
    let (mut d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 200.0, 100.0), ParaAttrs::default());
    d.story_mut(sid).unwrap().format_chars(0..text.len(), |f| f.over.digits = Some(pagenor_doc::Digits::Arabic));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let gs = &cs.frames[0].lines[0].glyphs;
    assert_eq!(gs.iter().map(|g| (g.byte, g.len)).collect::<Vec<_>>(), [(0, 2), (2, 2), (4, 2)]);
    for (g, c) in gs.iter().zip("123".chars()) {
        assert_eq!(g.gid, g.face.glyph_for(c));
    }
}

#[test]
fn arabic_contextual_digits_follow_strong_text_across_style_changes() {
    let text = "ب 12 A 34";
    let (mut d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 300.0, 100.0), ParaAttrs::default());
    d.settings.glyph_fallback = true;
    let arabic_digits = text.find('1').unwrap();
    d.story_mut(sid).unwrap().format_chars(arabic_digits..arabic_digits + 2, |f| f.over.fill = Some("Paper".into()));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let gs = &cs.frames[0].lines[0].glyphs;
    let g = gs.iter().find(|g| g.byte == arabic_digits).unwrap();
    assert_eq!(g.gid, g.face.glyph_for('١'));
    let g = gs.iter().find(|g| g.byte == text.find('3').unwrap()).unwrap();
    assert_eq!(g.gid, g.face.glyph_for('3'));
}

#[test]
fn arabic_story_direction_flows_right_column_first() {
    let text = format!("first{}second", pagenor_doc::story::COLUMN_BREAK);
    let (mut d, sid, fid) = doc_with(&text, Rect::new(0.0, 0.0, 300.0, 200.0), ParaAttrs::default());
    d.story_mut(sid).unwrap().direction = pagenor_doc::TextDirection::RightToLeft;
    d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.columns = 2;
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    assert_eq!(lines.len(), 2);
    assert!(lines[0].x0 > lines[1].x0);
    assert!(cs.frames[0].columns[0].x0 > cs.frames[0].columns[1].x0);
}

#[test]
fn arabic_rtl_table_keeps_logical_indices_and_merged_cell_hit_testing() {
    let mut t = pagenor_doc::Table::new(987, 2, 3, 0, 0, 240.0);
    t.options.direction = pagenor_doc::TextDirection::RightToLeft;
    t.cell_mut(0, 0).unwrap().text = pagenor_doc::Story::with_text(StoryId(0), "Right", ParaFormat::default());
    t.cell_mut(0, 2).unwrap().text = pagenor_doc::Story::with_text(StoryId(0), "Left", ParaFormat::default());
    t.merge(pagenor_doc::CellRange::new(1, 0, 1, 1)).unwrap();
    let (d, sid, _) = table_doc(Rect::new(0.0, 0.0, 400.0, 400.0), t);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let (_, _, right) = table::find_cell(&cs, 987, 0, 0).unwrap();
    let (_, _, left) = table::find_cell(&cs, 987, 0, 2).unwrap();
    assert!(right.rect.x0 > left.rect.x0);
    let (_, _, merged) = table::find_cell(&cs, 987, 1, 0).unwrap();
    assert!((merged.rect.width() - 160.0).abs() < 1e-6);
    assert_eq!(table::hit_cell(&cs, 0, right.rect.center()).map(|(_, r, c, _)| (r, c)), Some((0, 0)));
}

#[test]
fn arabic_kashida_moves_marks_with_their_cluster_and_respects_nonjoiners() {
    let text = "بُسْمِ بُسْمِ";
    let (mut d, sid, _) = doc_with(
        text,
        Rect::new(0.0, 0.0, 180.0, 100.0),
        ParaAttrs { direction: Some(pagenor_doc::TextDirection::RightToLeft), align: Some(Align::FullyJustified), ..Default::default() },
    );
    d.settings.glyph_fallback = true;
    let with = compose_story(&d, sid, &ComposeOptions::default()).frames[0].lines[0].glyphs.clone();
    if with.iter().any(|g| g.gid == 0) {
        return;
    }
    assert!(with.iter().any(|g| g.len == 0 && g.gid == g.face.glyph_for('\u{0640}')));
    d.story_mut(sid).unwrap().paras[0].para.kashidas = Some(false);
    let without = compose_story(&d, sid, &ComposeOptions::default()).frames[0].lines[0].glyphs.clone();
    for (a, b) in with.iter().zip(&without) {
        assert_eq!((a.gid, a.byte), (b.gid, b.byte));
        let first_a = with.iter().find(|g| g.byte == a.byte).unwrap();
        let first_b = without.iter().find(|g| g.byte == b.byte).unwrap();
        assert!(((a.x - first_a.x) - (b.x - first_b.x)).abs() < 1e-6, "marks detached from their cluster");
    }
    let text = "ب\u{200C}ب ب\u{200C}ب";
    let (mut d, sid, _) = doc_with(
        text,
        Rect::new(0.0, 0.0, 180.0, 100.0),
        ParaAttrs { direction: Some(pagenor_doc::TextDirection::RightToLeft), align: Some(Align::FullyJustified), ..Default::default() },
    );
    d.settings.glyph_fallback = true;
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(cs.frames[0].lines[0].glyphs.iter().all(|g| g.gid != g.face.glyph_for('\u{0640}') || g.len > 0));
}

#[test]
fn arabic_explicit_isolated_forms_disable_contextual_joining() {
    let text = "بب";
    let (mut d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 180.0, 100.0), ParaAttrs::default());
    d.settings.glyph_fallback = true;
    d.story_mut(sid).unwrap().format_chars(0..text.len(), |f| f.over.positional_form = Some("Isolated".into()));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let gs = &cs.frames[0].lines[0].glyphs;
    for g in gs {
        assert_eq!(g.gid, g.face.glyph_for('ب'));
    }
}

#[test]
fn arabic_character_overrides_mirror_brackets_using_final_levels() {
    use pagenor_doc::arabic::CharacterDirection as D;
    for (text, direction, mirrored) in [("(123)", D::RightToLeft, true), ("(ب)", D::LeftToRight, false)] {
        let (mut d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 300.0, 100.0), ParaAttrs::default());
        d.story_mut(sid).unwrap().format_chars(0..text.len(), |f| f.over.character_direction = Some(direction));
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        let gs = &cs.frames[0].lines[0].glyphs;
        for (byte, ch) in [(0, '('), (text.len() - 1, ')')] {
            let g = gs.iter().find(|g| g.byte == byte).unwrap();
            let expected = if mirrored { unicode_bidi_mirroring::get_mirrored(ch).unwrap() } else { ch };
            assert_eq!(g.gid, g.face.glyph_for(expected), "{text:?} {direction:?} byte {byte}");
        }
    }
}

#[test]
fn language_picks_localized_forms_through_the_word_cache() {
    // Source Serif 4 has a Turkish `locl` form of `i`; the same words in English and Turkish
    // (both shaped word by word through the cache) keep their own forms.
    let text = "in in in in";
    let (mut d, sid, _) = doc_with(text, Rect::new(36.0, 36.0, 500.0, 200.0), ParaAttrs::default());
    d.story_mut(sid).unwrap().format_chars(6..text.len(), |f| f.over.language = Some("Turkish".into()));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let gid_at = |byte: usize| all_lines(&cs).iter().flat_map(|l| l.glyphs.iter()).find(|g| g.byte == byte).map(|g| g.gid).unwrap();
    assert_eq!(gid_at(0), gid_at(3), "English i");
    assert_eq!(gid_at(6), gid_at(9), "Turkish i");
    assert_ne!(gid_at(0), gid_at(6), "Turkish i takes its localized form");
    // A single word is shaped directly, in its language too.
    let (mut d, sid, _) = doc_with("i", Rect::new(36.0, 36.0, 500.0, 200.0), ParaAttrs::default());
    d.story_mut(sid).unwrap().format_chars(0..1, |f| f.over.language = Some("Turkish".into()));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert_eq!(all_lines(&cs)[0].glyphs[0].gid, gid_at(6), "Turkish i, shaped on its own");
}

#[test]
fn chinese_and_japanese_take_their_localized_forms() {
    // Noto Sans CJK SC (craft-fonts) draws 直 differently for Japanese (`locl`).
    let Some(noto) = pagenor_fonts::CRAFT_FONTS.iter().find(|f| f.family == "Noto Sans CJK SC") else { return };
    FontDb::global().add_font(noto.bytes.to_vec());
    let gid = |language: &str| {
        let (mut d, sid, _) = doc_with("直", Rect::new(36.0, 36.0, 300.0, 100.0), ParaAttrs::default());
        d.story_mut(sid).unwrap().format_chars(0.."直".len(), |f| {
            f.over.font_family = Some(noto.family.into());
            f.over.language = Some(language.into());
        });
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        let g = &all_lines(&cs)[0].glyphs[0];
        assert_eq!(g.face.family, noto.family);
        g.gid
    };
    let chinese = gid("Chinese: Simplified");
    assert_eq!(chinese, FontDb::global().face(noto.family, noto.style).glyph_for('直'));
    assert_ne!(gid("Japanese"), chinese, "Japanese 直");
}

#[test]
fn cjk_fallback_follows_the_language() {
    use pagenor_fonts::testing::font_with;
    // Stand-ins for Hiragino Mincho ProN (the Japanese chain's first system font) and Songti SC
    // (first in the Simplified Chinese chain); the real ones when installed.
    let db = pagenor_fonts::FontDb::global();
    db.add_font(font_with("Hiragino Mincho ProN", &['直']).unwrap());
    db.add_font(font_with("Songti SC", &['直']).unwrap());
    // (face of the Latin letter, face of the ideograph)
    let faces_of = |language: &str| {
        let (mut d, sid, _) = doc_with("a直", Rect::new(36.0, 36.0, 300.0, 100.0), ParaAttrs::default());
        d.settings.glyph_fallback = true;
        d.story_mut(sid).unwrap().format_chars(0..4, |f| f.over.language = Some(language.into()));
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        let face_at = |byte: usize| all_lines(&cs).iter().flat_map(|l| l.glyphs.iter()).find(|g| g.byte == byte).map(|g| g.face).unwrap();
        (face_at(0), face_at(1))
    };
    assert_eq!(faces_of("Chinese: Simplified").1.family, "Songti SC");
    // Japanese: the craft-fonts faces lead the chain (Mincho first), then the system fonts.
    let japanese = pagenor_fonts::japanese_document_fonts().first().map_or("Hiragino Mincho ProN", |f| f.family);
    assert_eq!(faces_of("Japanese").1.family, japanese);
    // Without a CJK language, the language-blind search.
    let (primary, han) = faces_of("English: USA");
    assert_eq!(Some(han.family.clone()), db.fallback_for('直', primary.id(), None).map(|f| f.family.clone()));
}

#[test]
fn malayalam_falls_back_to_a_font_that_forms_its_conjuncts() {
    // Run against the installed fonts: on macOS the first file mapping Malayalam is Arial
    // Unicode MS, which leaves ക്ഷ as three glyphs.
    let db = pagenor_fonts::FontDb::global();
    if !["Malayalam Sangam MN", "Malayalam MN", "Nirmala UI", "Noto Sans Malayalam"].iter().any(|f| db.has_family(f)) {
        return;
    }
    let text = "ക്ഷ";
    let (mut d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 300.0, 100.0), ParaAttrs::default());
    d.settings.glyph_fallback = true;
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let glyphs: Vec<_> = all_lines(&cs).iter().flat_map(|l| l.glyphs.iter()).map(|g| (g.face.family.clone(), g.gid)).collect();
    assert_eq!(glyphs.len(), 1, "one conjunct: {glyphs:?}");
    assert_ne!(glyphs[0].1, 0);
}

#[test]
fn missing_glyphs_are_the_fonts_box_unless_fallback_is_on() {
    use pagenor_fonts::testing::font_with;
    // Some font draws 語 when fallback fonts are allowed (a system CJK font, or this stand-in).
    pagenor_fonts::FontDb::global().add_font(font_with("DC Test Missing Glyph Helper", &['語']).unwrap());
    let text = "a語";
    let (mut d, sid, _) = doc_with(text, Rect::new(36.0, 36.0, 300.0, 100.0), ParaAttrs::default());
    d.story_mut(sid).unwrap().format_chars(0..text.len(), |f| f.over.language = Some("Japanese".into()));
    let glyph_at = |d: &Document, byte: usize| {
        let cs = compose_story(d, sid, &ComposeOptions::default());
        all_lines(&cs).iter().flat_map(|l| l.glyphs.iter()).find(|g| g.byte == byte).map(|g| (g.face, g.gid, g.adv)).unwrap()
    };
    assert!(!d.settings.glyph_fallback, "new documents draw missing glyphs as InDesign does");
    let (face, gid, adv) = glyph_at(&d, 1);
    assert_eq!((face.family.as_str(), gid), (pagenor_fonts::DEFAULT_FAMILY, 0), "Source Serif 4's .notdef");
    assert!((adv - face.advance(0) * 12.0 / face.upem).abs() < 1e-6, "its advance: {adv}");
    d.settings.glyph_fallback = true;
    let (face, gid, _) = glyph_at(&d, 1);
    assert_ne!(face.family, pagenor_fonts::DEFAULT_FAMILY);
    assert_ne!(gid, 0, "a fallback font draws it");
}

#[test]
fn kenten_missing_from_the_font_are_its_box_unless_fallback_is_on() {
    use pagenor_fonts::testing::font_with;
    // Some font draws the sesame dot when fallback fonts are allowed (a system font, or this one).
    pagenor_fonts::FontDb::global().add_font(font_with("DC Test Kenten Helper", &['\u{FE45}']).unwrap());
    let (mut d, sid, _) = doc_with("ab", Rect::new(36.0, 36.0, 300.0, 100.0), ParaAttrs::default());
    let plain = compose_story(&d, sid, &ComposeOptions::default()).frames[0].lines[0].glyphs.len();
    d.story_mut(sid).unwrap().format_chars(0..2, |f| f.over.kenten = Some(true));
    let marks = |d: &Document| {
        let cs = compose_story(d, sid, &ComposeOptions::default());
        cs.frames[0].lines[0].glyphs[plain..].iter().map(|g| (g.face.family.clone(), g.gid)).collect::<Vec<_>>()
    };
    let missing = marks(&d);
    assert_eq!(missing.len(), 2);
    assert!(missing.iter().all(|(family, gid)| family == pagenor_fonts::DEFAULT_FAMILY && *gid == 0), "{missing:?}");
    d.settings.glyph_fallback = true;
    let drawn = marks(&d);
    assert_eq!(drawn.len(), 2);
    assert!(drawn.iter().all(|(family, gid)| family != pagenor_fonts::DEFAULT_FAMILY && *gid != 0), "{drawn:?}");
}

#[test]
fn unicode_family_case_variants_shape_in_the_documents_font() {
    use pagenor_fonts::testing::font_with_glyph;
    let family = "Pagenor École Compose";
    let alias = "pagenor école compose";
    let db = FontDb::global();
    db.add_font(font_with_glyph(family, &['A', ' '], 'X').unwrap());
    let folder = std::env::temp_dir().join(format!("pagenor-unicode-compose-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("own.ttf"), font_with_glyph(alias, &['A', ' '], 'O').unwrap()).unwrap();
    let scope = db.load_document_fonts(&folder).scope;
    let (mut d, sid, _) = doc_with("A A", Rect::new(36.0, 36.0, 300.0, 100.0), ParaAttrs::default());
    d.font_scope = scope;
    d.story_mut(sid).unwrap().format_chars(0..3, |f| f.over.font_family = Some(family.into()));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let letters: Vec<_> = all_lines(&cs).into_iter().flat_map(|l| l.glyphs.iter()).filter(|g| g.byte == 0 || g.byte == 2).collect();
    assert_eq!(letters.len(), 2);
    let expected = db.face(pagenor_fonts::FALLBACK_FAMILY, "Regular").glyph_for('O');
    assert!(letters.iter().all(|g| g.face.family == alias && g.gid == expected));
    assert!(letters.iter().all(|g| matches!(g.face.source, pagenor_fonts::FontSource::Document(_))));
    assert!(!cs.styles.iter().any(|s| s.missing_font));
    assert_eq!(db.face(alias, "Regular").glyph_for('A'), db.face(pagenor_fonts::FALLBACK_FAMILY, "Regular").glyph_for('X'));
    db.close_scope(scope);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn each_document_shapes_words_in_its_own_fonts() {
    use pagenor_fonts::testing::font_with_glyph;
    const FAMILY: &str = "DocFont Word Cache";
    // Two documents' fonts of one name: the same words, drawn as `X` in one and `O` in the other.
    let root = std::env::temp_dir().join(format!("dc-compose-docfonts-{}", std::process::id()));
    let mut scopes = Vec::new();
    for (name, glyph) in [("x", 'X'), ("o", 'O')] {
        let folder = root.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("word.ttf"), font_with_glyph(FAMILY, &['a', 'b', ' '], glyph).unwrap()).unwrap();
        scopes.push((pagenor_fonts::FontDb::global().load_document_fonts(&folder).scope, glyph));
    }
    let text = "ab ab ab ab";
    let mut faces = Vec::new();
    for (scope, glyph) in scopes {
        let (mut d, sid, _) = doc_with(text, Rect::new(36.0, 36.0, 300.0, 100.0), ParaAttrs::default());
        d.font_scope = scope;
        d.story_mut(sid).unwrap().format_chars(0..text.len(), |f| f.over.font_family = Some(FAMILY.into()));
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        let glyphs: Vec<&PlacedGlyph> =
            all_lines(&cs).into_iter().flat_map(|l| l.glyphs.iter()).filter(|g| text[g.byte..].starts_with('a')).collect();
        assert_eq!(glyphs.len(), 4);
        let face = glyphs[0].face;
        let drawn = pagenor_fonts::FontDb::global().face(pagenor_fonts::FALLBACK_FAMILY, "Regular").glyph_for(glyph);
        assert!(glyphs.iter().all(|g| g.face == face && g.gid == drawn), "scope {scope}: {glyph}");
        faces.push(face);
    }
    assert!(faces[0] != faces[1] && faces.iter().all(|f| f.family == FAMILY));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn composite_fonts_draw_from_the_documents_fonts() {
    use pagenor_doc::cjk::{CompositeFont, CompositeFontEntry};
    use pagenor_fonts::testing::font_with_glyph;
    const FAMILY: &str = "DocFont Composite Member";
    // A composite font whose digits come from a font only the document has.
    let folder = std::env::temp_dir().join(format!("dc-compose-composite-docfont-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("digits.ttf"), font_with_glyph(FAMILY, &['1'], 'X').unwrap()).unwrap();
    let scope = FontDb::global().load_document_fonts(&folder).scope;
    let (mut d, sid, _) = doc_with("A1B", Rect::new(0.0, 0.0, 300.0, 100.0), ParaAttrs::default());
    d.font_scope = scope;
    std::sync::Arc::make_mut(&mut d.styles).composite_fonts.push(CompositeFont {
        name: "Mixed".into(),
        entries: vec![
            CompositeFontEntry { family: pagenor_fonts::DEFAULT_FAMILY.into(), ..Default::default() },
            CompositeFontEntry { characters: "0123456789".into(), family: FAMILY.into(), ..Default::default() },
        ],
    });
    d.story_mut(sid).unwrap().format_chars(0..3, |f| f.over.font_family = Some("CompositeFont/Mixed".into()));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let digit = cs.frames[0].lines[0].glyphs.iter().find(|g| g.byte == 1).unwrap();
    assert_eq!(digit.face.family, FAMILY);
    assert_ne!(digit.gid, 0);
    assert!(!cs.styles.iter().any(|s| s.missing_font), "the document's font isn't missing");
    let _ = std::fs::remove_dir_all(&folder);
}

const KO_WORDS: &str = "한국어 문장은 띄어쓰기 단위로 줄을 바꿉니다 한국어 문장은 띄어쓰기 단위로 줄을 바꿉니다";
const KO_HANJA: &str = "大韓民國 憲法은 國民의 權利를 保障한다 大韓民國 憲法은 國民의 權利를 保障한다";
const KO_PUNCT: &str = "가나다라마。바사아자차」카타파하가、나다라마바。사아자차카」타파하가나、다라마바사。아자차카타」파하가나다、";
/// Syllables for words wider than the frame.
const KO_LONG: &str = "가나다라마바사아자차카타파하」";

/// A Korean paragraph in a narrow frame (70 pt), set in a stand-in font covering the samples.
fn korean_doc(text: &str, language: &str, para: ParaAttrs) -> (Document, StoryId) {
    let chars: Vec<char> = [KO_WORDS, KO_HANJA, KO_PUNCT, KO_LONG].concat().chars().collect();
    let font = pagenor_fonts::testing::font_with("DC Test Korean", &chars).unwrap();
    pagenor_fonts::FontDb::global().add_font(font);
    let (mut d, sid, _) = doc_with(text, Rect::new(36.0, 36.0, 106.0, 400.0), para);
    d.story_mut(sid).unwrap().format_chars(0..text.len(), |f| {
        f.over.font_family = Some("DC Test Korean".into());
        f.over.language = Some(language.into());
    });
    (d, sid)
}

/// The lines (after the first) that start inside a space-separated word.
fn lines_starting_mid_word(d: &Document, sid: StoryId, text: &str) -> Vec<String> {
    let cs = compose_story(d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    assert!(lines.len() > 2, "wraps: {} lines", lines.len());
    lines.iter().skip(1).filter(|l| !text[..l.range.start].ends_with(' ')).map(|l| text[l.range.clone()].to_string()).collect()
}

#[test]
fn korean_breaks_at_spaces() {
    for composer in [pagenor_doc::Composer::Paragraph, pagenor_doc::Composer::SingleLine] {
        for align in [Align::Left, Align::LeftJustified] {
            let para = ParaAttrs { composer: Some(composer), align: Some(align), ..Default::default() };
            // By script: Hangul is set word by word whatever the language.
            for language in ["Korean", "English: USA"] {
                let (d, sid) = korean_doc(KO_WORDS, language, para.clone());
                let mid = lines_starting_mid_word(&d, sid, KO_WORDS);
                assert!(mid.is_empty(), "{composer:?} {align:?} {language}: {mid:?}");
            }
        }
    }
}

#[test]
fn korean_breaks_at_spaces_under_a_kinsoku_set() {
    let set = pagenor_doc::cjk::Kinsoku::named("KoreanKinsoku");
    assert!(set.is_some());
    for composer in [pagenor_doc::Composer::Paragraph, pagenor_doc::Composer::SingleLine] {
        let para = ParaAttrs { composer: Some(composer), kinsoku: Some(set.clone()), ..Default::default() };
        let (d, sid) = korean_doc(KO_WORDS, "Korean", para.clone());
        let mid = lines_starting_mid_word(&d, sid, KO_WORDS);
        assert!(mid.is_empty(), "{composer:?}: {mid:?}");
        let (d, sid) = korean_doc(KO_WORDS, "Korean", ParaAttrs { korean_char_breaks: Some(true), ..para });
        assert!(!lines_starting_mid_word(&d, sid, KO_WORDS).is_empty(), "{composer:?}: breaks between syllables on request");
    }
}

#[test]
fn korean_character_breaks_on_request() {
    let para = ParaAttrs { korean_char_breaks: Some(true), composer: Some(pagenor_doc::Composer::SingleLine), ..Default::default() };
    let (d, sid) = korean_doc(KO_WORDS, "Korean", para);
    assert!(!lines_starting_mid_word(&d, sid, KO_WORDS).is_empty(), "breaks between syllables");
}

#[test]
fn korean_by_its_locale_code_breaks_at_spaces() {
    let para = ParaAttrs { composer: Some(pagenor_doc::Composer::SingleLine), ..Default::default() };
    let (d, sid) = korean_doc(KO_HANJA, "ko_KR", para);
    let mid = lines_starting_mid_word(&d, sid, KO_HANJA);
    assert!(mid.is_empty(), "{mid:?}");
}

#[test]
fn hanja_in_korean_text_breaks_at_spaces() {
    let para = ParaAttrs { composer: Some(pagenor_doc::Composer::SingleLine), ..Default::default() };
    let (d, sid) = korean_doc(KO_HANJA, "Korean", para.clone());
    let mid = lines_starting_mid_word(&d, sid, KO_HANJA);
    assert!(mid.is_empty(), "{mid:?}");
    // Han in Japanese text breaks between characters.
    let (d, sid) = korean_doc(KO_HANJA, "Japanese", para);
    assert!(!lines_starting_mid_word(&d, sid, KO_HANJA).is_empty());
}

#[test]
fn korean_lines_keep_kinsoku() {
    // Words of 9 to 14 syllables and a closing bracket: in one of them the bracket is what
    // overflows the frame.
    let syllables: Vec<char> = KO_LONG.chars().collect();
    let long = (9..=14).map(|n| format!("{}」 가나", syllables[..n].iter().collect::<String>()));
    for text in std::iter::once(KO_PUNCT.to_string()).chain(long) {
        let text = text.as_str();
        for char_breaks in [false, true] {
            for composer in [pagenor_doc::Composer::Paragraph, pagenor_doc::Composer::SingleLine] {
                let para = ParaAttrs { korean_char_breaks: Some(char_breaks), composer: Some(composer), ..Default::default() };
                let (d, sid) = korean_doc(text, "Korean", para);
                let cs = compose_story(&d, sid, &ComposeOptions::default());
                let lines = all_lines(&cs);
                assert!(lines.len() > 1, "wraps");
                let texts: Vec<&str> = lines.iter().map(|l| &text[l.range.clone()]).collect();
                assert!(texts.iter().all(|t| !t.starts_with(['、', '。', '」'])), "kinsoku ({char_breaks}, {composer:?}): {texts:?}");
            }
        }
    }
}

/// A synthetic font for vertical text: Source Sans 3 glyphs (CJK characters drawn as Latin ones)
/// with vertical metrics, every glyph one em down the line and 120 units below its vertical
/// origin, except ヸ (drawn as O): 1.024 em. No vertical forms. Added to the global database once.
fn vertical_test_font() -> &'static str {
    use pagenor_fonts::testing::{font_mapping, with_vmtx};
    const FAMILY: &str = "DC Test Vertical";
    static ADDED: std::sync::Once = std::sync::Once::new();
    ADDED.call_once(|| {
        let glyphs = [('一', 'X'), ('二', 'X'), ('日', 'X'), ('本', 'X'), ('ま', 'o'), ('ヸ', 'O'), ('、', ','), ('A', 'A'), ('b', 'b')];
        let base = font_mapping(FAMILY, &glyphs).unwrap();
        let scratch = pagenor_fonts::FontDb::with_font_dirs(vec![]);
        scratch.add_font(base.clone());
        let wi = u16::try_from(scratch.face(FAMILY, "Regular").glyph_for('ヸ')).unwrap();
        pagenor_fonts::FontDb::global().add_font(with_vmtx(&base, (1000, 120), &[(wi, 1024, 100)]).unwrap());
    });
    FAMILY
}

/// Shippori Mincho (vertical forms, `vpal`) when built with craft-fonts; else `None`, with a note.
fn shippori() -> Option<&'static str> {
    if !pagenor_fonts::japanese_fonts().any(|f| f.family == "Shippori Mincho") {
        eprintln!("skipped Shippori Mincho: built without craft-fonts (set CRAFT_FONTS_DIR to a checkout)");
        return None;
    }
    Some("Shippori Mincho")
}

/// The fonts vertical layout is checked in: the synthetic one, and Shippori Mincho with craft-fonts.
fn vertical_families() -> Vec<&'static str> {
    std::iter::once(vertical_test_font()).chain(shippori()).collect()
}

/// A vertical frame (no inset) with `text` in `family` at 20 pt (and `over`), and its first line
/// with the frame's first column.
fn vertical_line(family: &str, text: &str, over: impl Fn(&mut pagenor_doc::CharFormat)) -> (Line, Rect) {
    let mut d = Document::new(&NewDocument::default());
    let lid = d.default_layer();
    let (fid, sid) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(100.0, 100.0, 200.0, 500.0), lid, text, ParaFormat::default()).unwrap();
    if let Some(tf) = d.item_mut(fid).and_then(|i| i.text_frame_mut()) {
        tf.options.inset = [0.0; 4];
    }
    d.story_mut(sid).unwrap().vertical = true;
    d.story_mut(sid).unwrap().format_chars(0..text.len(), |f| {
        f.over.font_family = Some(family.into());
        f.over.size = Some(20.0);
        over(f);
    });
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let ft = &cs.frames[0];
    assert!(ft.vertical);
    let line = ft.lines[0].clone();
    assert!(line.glyphs.iter().all(|g| g.face.family == family), "{family}: {:?}", line.glyphs.iter().map(|g| &g.face.family).collect::<Vec<_>>());
    (line, ft.columns[0])
}

/// Text-space bounds of a glyph's ink as drawn in a vertical frame.
fn vertical_ink(g: &PlacedGlyph, baseline: f64) -> Rect {
    use pagenor_geom::{Affine, Shape};
    let ink = pagenor_fonts::FontDb::global().outline(&g.face, g.gid).bounding_box();
    let mut a = Affine::translate((g.x, baseline + g.y)) * Affine::scale_non_uniform(g.sx, g.sy);
    if let Some(turn) = g.vertical_xf(baseline) {
        a = turn * a;
    }
    a.transform_rect_bbox(ink)
}

/// The em box in text space: along the line from x (page down), across from its top (text -y,
/// page right) to its bottom → (right, left, centre).
fn em_across(l: &Line, g: &PlacedGlyph) -> (f64, f64, f64) {
    let (top, bottom) = g.face.em_box();
    let right = l.baseline + g.y - top * g.sy;
    let left = l.baseline + g.y - bottom * g.sy;
    (right, left, (right + left) / 2.0)
}

#[test]
fn upright_glyphs_hang_on_the_line_centre() {
    for family in vertical_families() {
        let (l, _) = vertical_line(family, "一", |_| {});
        let ichi = &l.glyphs[0];
        assert!(ichi.upright, "{family}");
        // An ideograph is centred across the line and inside its em along it.
        let (_, _, centre) = em_across(&l, ichi);
        let ink = vertical_ink(ichi, l.baseline);
        assert!(((ink.y0 + ink.y1) / 2.0 - centre).abs() < 0.05 * 20.0, "{family}: {ink:?} {centre}");
        assert!(ink.x0 > ichi.x && ink.x1 < ichi.x + ichi.adv, "{family}: {ink:?}");
    }
    // The synthetic glyph's top is its top side bearing (120 units) below its vertical origin.
    let (l, _) = vertical_line(vertical_test_font(), "一", |_| {});
    let ink = vertical_ink(&l.glyphs[0], l.baseline);
    assert!((ink.x0 - l.glyphs[0].x - 2.4).abs() < 1e-6, "{ink:?} {}", l.glyphs[0].x);
}

#[test]
fn upright_punctuation_takes_its_vertical_form_and_place() {
    // A font with vertical forms: Shippori Mincho.
    let Some(family) = shippori() else { return };
    let (l, _) = vertical_line(family, "一、", |_| {});
    let comma = &l.glyphs[1];
    assert!(comma.upright);
    assert_ne!(comma.gid, comma.face.glyph_for('、'), "vertical form (vert)");
    let (right, _, centre) = em_across(&l, comma);
    // The comma's ink sits in the upper right quarter of its em box on the page.
    let ink = vertical_ink(comma, l.baseline);
    assert!(ink.x0 >= comma.x - 1e-6 && ink.x1 < comma.x + comma.adv / 2.0, "upper half: {ink:?} {} {}", comma.x, comma.adv);
    assert!(ink.y0 >= right - 1e-6 && ink.y1 < centre, "right half: {ink:?} {right} {centre}");
}

#[test]
fn latin_in_vertical_text_turns_as_a_run() {
    // Shippori Mincho's `vrt2` has turned Latin forms; a turned run must not use them.
    for family in vertical_families() {
        let (l, _) = vertical_line(family, "日本Ab", |_| {});
        let latin: Vec<_> = l.glyphs.iter().filter(|g| g.byte >= "日本".len()).collect();
        let face = latin[0].face;
        assert_eq!(latin.iter().map(|g| g.gid).collect::<Vec<_>>(), [face.glyph_for('A'), face.glyph_for('b')], "{family}");
        assert!(latin.iter().all(|g| !g.upright && g.vertical_xf(l.baseline).is_none()), "{family}");
        assert!((latin[0].adv - face.advance(latin[0].gid) * latin[0].sx).abs() < 1e-9, "{family}: horizontal advance");
    }
}

#[test]
fn upright_glyphs_advance_by_their_vertical_metrics() {
    // ヸ is 1.024 em tall in both fonts.
    for family in vertical_families() {
        let (l, _) = vertical_line(family, "一ヸ一", |_| {});
        let g = &l.glyphs;
        assert_eq!(g[1].face.v_advance(g[1].gid), 1024.0, "{family}");
        assert!((g[1].x - g[0].x - 20.0).abs() < 1e-9, "{family}");
        assert!((g[2].x - g[1].x - 20.48).abs() < 1e-9, "{family}: {} {}", g[1].x, g[2].x);
    }
    let Some(family) = shippori() else { return };
    // Shippori's ヸ is an em wide.
    let (l, _) = vertical_line(family, "ヸ", |_| {});
    assert_eq!(l.glyphs[0].face.advance(l.glyphs[0].gid), 1000.0);
    // Proportional vertical metrics (`vpal`): ま takes 0.974 em.
    let (l, _) = vertical_line(family, "まま", |f| f.over.otf_features = Some(vec!["vpal".into()]));
    assert!((l.glyphs[1].x - l.glyphs[0].x - 19.48).abs() < 1e-9, "{:?}", l.glyphs.iter().map(|g| g.x).collect::<Vec<_>>());
    let (l, _) = vertical_line(family, "まま", |_| {});
    assert!((l.glyphs[1].x - l.glyphs[0].x - 20.0).abs() < 1e-9);
}

#[test]
fn vertical_lines_fit_the_em_box() {
    // First baseline at the ascent: an upright line's ascent is its em box top, so the em box
    // touches the frame's right edge. The synthetic font's em box is Source Sans 3's BASE one
    // (0.83 em, -0.17 em); Shippori Mincho's its OS/2 typo metrics (0.88 em, -0.12 em).
    let expected = [(vertical_test_font(), 16.6, 3.4)].into_iter().chain(shippori().map(|f| (f, 17.6, 2.4)));
    for (family, ascent, descent) in expected {
        let (l, col) = vertical_line(family, "一二", |_| {});
        assert!((l.ascent - ascent).abs() < 1e-9 && (l.descent - descent).abs() < 1e-9, "{family}: {} {}", l.ascent, l.descent);
        assert!((l.baseline - col.y0 - ascent).abs() < 1e-9, "{family}: {} {}", l.baseline, col.y0);
    }
}

fn ruled(text: &str, rect: Rect, columns: u32, edit: impl FnOnce(&mut Document, StoryId)) -> (Document, ItemId, Vec<Rect>) {
    let (mut d, sid, fid) = doc_with(text, rect, ParaAttrs::default());
    {
        let o = &mut d.item_mut(fid).unwrap().text_frame_mut().unwrap().options;
        o.columns = columns;
        o.gutter = 12.0;
        o.inset = [10.0, 6.0, 20.0, 6.0];
        o.column_rule = true;
        o.column_rule_weight = 2.0;
        o.column_rule_color = "[Black]".into();
    }
    edit(&mut d, sid);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let rules = cs.frames[0].decos.iter().filter(|dc| dc.color == "[Black]").map(|dc| dc.rect).collect();
    (d, fid, rules)
}

#[test]
fn column_rules_sit_in_the_gutters_inside_the_insets() {
    // Two columns in 0..300 with 6 pt side insets: the gutter is centred on 150.
    let (_, _, rules) = ruled("Text", Rect::new(0.0, 0.0, 300.0, 200.0), 2, |_, _| {});
    assert_eq!(rules.len(), 1, "{rules:?}");
    let r = rules[0];
    assert!((r.center().x - 150.0).abs() < 1e-9 && (r.width() - 2.0).abs() < 1e-9, "{r:?}");
    assert!((r.y0 - 10.0).abs() < 1e-9 && (r.y1 - 180.0).abs() < 1e-9, "{r:?}");
    // Three columns: one rule per gutter, each centred between its two columns.
    let (_, _, rules) = ruled("Text", Rect::new(0.0, 0.0, 300.0, 200.0), 3, |_, _| {});
    assert_eq!(rules.len(), 2, "{rules:?}");
    let w = (288.0 - 24.0) / 3.0;
    for (i, r) in rules.iter().enumerate() {
        let edge = 6.0 + w * (i + 1) as f64 + 12.0 * i as f64;
        assert!((r.center().x - (edge + 6.0)).abs() < 1e-9, "{i}: {r:?}");
    }
    // Off, or a single column: no rule.
    let (_, _, rules) = ruled("Text", Rect::new(0.0, 0.0, 300.0, 200.0), 1, |_, _| {});
    assert!(rules.is_empty());
    let (_, _, rules) = ruled("Text", Rect::new(0.0, 0.0, 300.0, 200.0), 2, |d, sid| {
        let fid = d.story(sid).unwrap().frames[0];
        d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.column_rule = false;
    });
    assert!(rules.is_empty());
}

#[test]
fn column_rules_centre_on_unequal_gutters_and_ignore_bad_weights() {
    let cols = [Rect::new(200.0, 0.0, 300.0, 50.0), Rect::new(0.0, 0.0, 100.0, 50.0), Rect::new(110.0, 0.0, 180.0, 50.0)];
    let weight = |w: f64| TextFrameOptions { column_rule_weight: w, ..Default::default() };
    let rules = column_rule_rects(&cols, &[], &weight(1.0));
    let centres: Vec<f64> = rules.iter().map(|r| r.center().x).collect();
    assert_eq!(centres, [105.0, 190.0]);
    assert!(column_rule_rects(&cols, &[], &weight(f64::NAN)).is_empty());
    assert!(column_rule_rects(&cols, &[], &weight(-1.0)).is_empty());
    assert!((column_rule_rects(&cols, &[], &weight(1e12))[0].width() - 1000.0).abs() < 1e-9);
}

#[test]
fn column_rules_in_right_to_left_and_vertical_frames() {
    let (_, _, rules) = ruled("نص", Rect::new(0.0, 0.0, 300.0, 200.0), 2, |d, sid| {
        d.story_mut(sid).unwrap().direction = pagenor_doc::TextDirection::RightToLeft;
    });
    assert_eq!(rules.len(), 1);
    assert!((rules[0].center().x - 150.0).abs() < 1e-9, "{rules:?}");
    // Vertical type: the columns stack top to bottom, so the rule runs across the frame.
    let (d, fid, rules) = ruled("縦書き", Rect::new(100.0, 100.0, 400.0, 300.0), 2, |d, sid| d.story_mut(sid).unwrap().vertical = true);
    assert_eq!(rules.len(), 1);
    let r = d.text_xf(d.item(fid).unwrap()).transform_rect_bbox(rules[0]);
    // Text area: x 106..394, y 110..280; the gutter is centred on y 195.
    assert!((r.x0 - 106.0).abs() < 1e-6 && (r.x1 - 394.0).abs() < 1e-6, "{r:?}");
    assert!((r.center().y - 195.0).abs() < 1e-6 && (r.height() - 2.0).abs() < 1e-6, "{r:?}");
}

#[test]
fn column_rules_break_around_paragraphs_that_span_columns() {
    let text = format!("A heading that spans both columns\n{LOREM} {LOREM}");
    let (d, fid, rules) = ruled(&text, Rect::new(0.0, 0.0, 300.0, 400.0), 2, |d, sid| {
        d.story_mut(sid).unwrap().paras[0].para.span_columns = Some(pagenor_doc::SpanColumns::Span(0));
    });
    let sid = d.item(fid).unwrap().text_frame().unwrap().story;
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let span: Vec<&Line> = cs.frames[0].lines.iter().filter(|l| l.para == 0).collect();
    assert!(!span.is_empty() && span.iter().all(|l| l.x0 < 150.0 && l.x1 > 150.0), "the heading spans");
    let (top, bottom) = (span[0].baseline - span[0].ascent, span[span.len() - 1].baseline + span[span.len() - 1].descent);
    assert!(!rules.is_empty());
    for r in &rules {
        assert!(r.y1 <= top + 1e-9 || r.y0 >= bottom - 1e-9, "rule {r:?} cuts the span {top}..{bottom}");
    }
    // The rule resumes below the span and runs to the bottom of the columns.
    assert!(rules.iter().any(|r| (r.y0 - bottom).abs() < 1e-9 && (r.y1 - 380.0).abs() < 1e-9), "{rules:?}");
}

#[test]
fn column_rules_take_their_offset_insets_and_tint() {
    let (d, fid, rules) = ruled("Text", Rect::new(0.0, 0.0, 300.0, 200.0), 2, |d, sid| {
        let fid = d.story(sid).unwrap().frames[0];
        let o = &mut d.item_mut(fid).unwrap().text_frame_mut().unwrap().options;
        o.column_rule_offset = 3.0;
        o.column_rule_top_inset = 15.0;
        o.column_rule_bottom_inset = 25.0;
        o.column_rule_tint = 0.4;
    });
    // Gutter centre 150 moved 3 pt; columns 10..180 shortened to 25..155.
    assert_eq!(rules.len(), 1, "{rules:?}");
    let r = rules[0];
    assert!((r.center().x - 153.0).abs() < 1e-9 && (r.y0 - 25.0).abs() < 1e-9 && (r.y1 - 155.0).abs() < 1e-9, "{r:?}");
    let sid = d.item(fid).unwrap().text_frame().unwrap().story;
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(cs.frames[0].decos.iter().any(|dc| dc.rect == r && (dc.tint - 0.4).abs() < 1e-6));
    // Insets that meet leave no rule.
    let (_, _, rules) = ruled("Text", Rect::new(0.0, 0.0, 300.0, 200.0), 2, |d, sid| {
        let fid = d.story(sid).unwrap().frames[0];
        let o = &mut d.item_mut(fid).unwrap().text_frame_mut().unwrap().options;
        o.column_rule_top_inset = 100.0;
        o.column_rule_bottom_inset = 100.0;
    });
    assert!(rules.is_empty(), "{rules:?}");
}

#[test]
fn justified_line_with_a_tab_justifies_the_text_after_its_last_tab() {
    // InDesign justifies only the text after a line's last (left) tab; tab stops stay aligned.
    let stop = |align| pagenor_doc::TabStop { position: 100.0, align, leader: String::new(), align_on: String::new() };
    let text = "Name\t42 and some words\u{2028}more";
    let x_of = |l: &Line, byte: usize| l.glyphs.iter().find(|g| g.byte == byte && g.len > 0).map(|g| g.x).unwrap();
    let left = ParaAttrs { align: Some(Align::LeftJustified), tabs: Some(vec![stop(TabAlign::Left)]), ..Default::default() };
    let (d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 300.0, 100.0), left.clone());
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let l = all_lines(&cs)[0];
    assert!((l.end_x - l.x1).abs() < 0.6, "line with a left tab ends at {} not {}", l.end_x, l.x1);
    assert!((x_of(l, 5) - 100.0).abs() < 0.5, "text after the tab starts at the stop: {}", x_of(l, 5));
    let (d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 300.0, 100.0), ParaAttrs { align: Some(Align::Left), ..left });
    let ragged = compose_story(&d, sid, &ComposeOptions::default());
    let r = all_lines(&ragged)[0];
    for byte in 0..4 {
        assert!((x_of(l, byte) - x_of(r, byte)).abs() < 1e-6, "text before the tab keeps its natural position");
    }

    // After a right tab the line stays as set.
    let right = ParaAttrs { align: Some(Align::LeftJustified), tabs: Some(vec![stop(TabAlign::Right)]), ..Default::default() };
    let (d, sid, _) = doc_with("Name\t42\u{2028}more", Rect::new(0.0, 0.0, 300.0, 100.0), right);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let l = all_lines(&cs)[0];
    assert!((l.end_x - 100.0).abs() < 0.5, "right-tab line ends at its stop: {}", l.end_x);

    // A footnote's number and tab separator: its first line is justified like the others.
    let (mut d, sid, fid) = doc_with("Body text.", Rect::new(0.0, 0.0, 200.0, 400.0), ParaAttrs::default());
    let note = ParaFormat { para: ParaAttrs { align: Some(Align::LeftJustified), ..Default::default() }, ..Default::default() };
    d.story_mut(sid).unwrap().insert_note(4, LOREM, note);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let n = &cs.frame(fid).unwrap().notes[0];
    let lines = all_lines(&n.text);
    assert!(lines.len() > 2);
    for l in &lines[..lines.len() - 1] {
        assert!((l.end_x - l.x1).abs() < 0.6, "footnote line ends at {} not {}", l.end_x, l.x1);
    }
    assert!((x_of(lines[0], 0) - 36.0).abs() < 0.5, "note text starts at the default tab stop: {}", x_of(lines[0], 0));
}

#[test]
fn list_first_line_wraps_at_the_column_edge_after_its_label() {
    use pagenor_doc::{ListType, TabStop};
    // A hanging indent (left 18, first line −18): the label sits at the column start, a tab
    // after it reaches the left indent (an implicit stop when no explicit stop comes first), and
    // the first line wraps at the same right edge as the others.
    let right_edge = |l: &Line, source: &str| {
        let space = |g: &&PlacedGlyph| g.len > 0 && source.get(g.byte..).and_then(|s| s.chars().next()).is_some_and(char::is_whitespace);
        l.glyphs.iter().filter(|g| g.visible && !space(g)).map(|g| g.x + g.adv).fold(0.0, f64::max)
    };
    let text_start = |l: &Line| l.glyphs.iter().find(|g| g.len > 0 && g.visible).map_or(f64::NAN, |g| g.x);
    let stop = |position: f64| TabStop { position, align: TabAlign::Left, leader: String::new(), align_on: String::new() };
    let text = format!("{LOREM}\n{LOREM}");
    // (list, separator, explicit tab stops, where line 0's text starts past the column start:
    // None = right after the label, wherever that is).
    let cases = [
        (ListType::Bullets, "\t", None, Some(18.0)),
        (ListType::Numbers, "\t", None, Some(18.0)),
        (ListType::Numbers, "\t", Some(vec![stop(12.0)]), Some(12.0)),
        (ListType::Numbers, "\t", Some(vec![stop(30.0)]), Some(18.0)),
        (ListType::Bullets, " ", None, None),
        (ListType::Numbers, "\u{2003}", None, None),
    ];
    for (list, sep, tabs, first_at) in cases {
        let para = ParaAttrs {
            list_type: Some(list),
            list_separator: Some(sep.into()),
            left_indent: Some(18.0),
            first_line_indent: Some(-18.0),
            tabs: tabs.clone(),
            ..Default::default()
        };
        let (d, sid, _) = doc_with(&text, Rect::new(36.0, 36.0, 300.0, 400.0), para);
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        let col = cs.frames[0].columns[0];
        let lines = &cs.frames[0].lines;
        let what = format!("{list:?} {sep:?} {tabs:?}");
        assert!(lines.len() >= 6, "{what}: {} lines", lines.len());
        for (i, l) in lines.iter().enumerate() {
            let right = right_edge(l, &text);
            assert!(right <= col.x1 + 0.01, "{what}: line {i} ends at {right}, past the column's {}", col.x1);
            let start = text_start(l) - col.x0;
            if !l.first_in_para {
                assert!((start - 18.0).abs() < 0.01, "{what}: line {i} text starts at {start}, not the left indent");
            } else if let Some(at) = first_at {
                assert!((start - at).abs() < 0.01, "{what}: line {i} text starts at {start}, not {at}");
            } else {
                assert!(start > 0.0, "{what}: line {i} text starts at {start}");
            }
            if l.first_in_para {
                assert!(l.glyphs.first().is_some_and(|g| g.len == 0 && (g.x - col.x0).abs() < 0.01), "{what}: the label leads line {i}");
            }
        }
    }
}

// ---------- span columns ----------

/// A story of `before` body paragraphs, a heading spanning all columns, and `after` body
/// paragraphs, in a three-column frame. Returns the heading's paragraph index.
fn span_doc(before: usize, after: usize, rect: Rect) -> (Document, StoryId, ItemId, usize) {
    let mut paras: Vec<&str> = vec![LOREM; before];
    paras.push("A heading across the columns");
    paras.extend(vec![LOREM; after]);
    let (mut d, sid, fid) = doc_with(&paras.join("\n"), rect, ParaAttrs::default());
    d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.columns = 3;
    d.story_mut(sid).unwrap().paras[before].para.span_columns = Some(SpanColumns::Span(0));
    (d, sid, fid, before)
}

/// The line's leading slot (glyph ascent and descent may reach into the neighbouring lines).
fn line_box(l: &Line) -> (f64, f64) {
    (l.baseline - 0.75 * l.leading, l.baseline + 0.25 * l.leading)
}

/// No two lines of a frame share any area.
fn assert_no_overlap(ft: &FrameText) {
    for (i, a) in ft.lines.iter().enumerate() {
        for b in &ft.lines[i + 1..] {
            let ((at, ab), (bt, bb)) = (line_box(a), line_box(b));
            let x_overlap = a.x0 < b.x1 - 0.5 && b.x0 < a.x1 - 0.5;
            let y_overlap = at < bb - 0.5 && bt < ab - 0.5;
            assert!(
                !(x_overlap && y_overlap),
                "lines overlap: para {} col {} y {:.1}..{:.1} and para {} col {} y {:.1}..{:.1}",
                a.para,
                a.column,
                at,
                ab,
                b.para,
                b.column,
                bt,
                bb
            );
        }
    }
}

/// The heading spans the frame; text before it sits above it and text after it below it.
fn assert_span_layout(ft: &FrameText, h: usize) {
    let heading: Vec<&Line> = ft.lines.iter().filter(|l| l.para == h).collect();
    assert!(!heading.is_empty());
    let (c0, cn) = (ft.columns[0], ft.columns[ft.columns.len() - 1]);
    for l in &heading {
        assert!((l.x0 - c0.x0.min(cn.x0)).abs() < 1e-6 && (l.x1 - c0.x1.max(cn.x1)).abs() < 1e-6, "heading spans {}..{}", l.x0, l.x1);
    }
    let top = heading.iter().map(|l| line_box(l).0).fold(f64::INFINITY, f64::min);
    let bottom = heading.iter().map(|l| line_box(l).1).fold(f64::NEG_INFINITY, f64::max);
    for l in ft.lines.iter().filter(|l| l.para < h) {
        assert!(line_box(l).1 <= top + 0.5, "para {} col {} ends at {} below the heading top {top}", l.para, l.column, line_box(l).1);
    }
    for l in ft.lines.iter().filter(|l| l.para > h) {
        assert!(line_box(l).0 >= bottom - 0.5, "para {} col {} starts at {} above the heading bottom {bottom}", l.para, l.column, line_box(l).0);
    }
    assert_no_overlap(ft);
}

#[test]
fn text_after_a_spanning_paragraph_flows_below_it() {
    let (d, sid, _, h) = span_doc(2, 3, Rect::new(0.0, 0.0, 540.0, 300.0));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.is_overset());
    let ft = &cs.frames[0];
    assert_span_layout(ft, h);
    // The text before is balanced across the three columns above the heading.
    let before: Vec<&Line> = ft.lines.iter().filter(|l| l.para < h).collect();
    let per_col = |c: u32| before.iter().filter(|l| l.column == c).count();
    let counts = [per_col(0), per_col(1), per_col(2)];
    assert!(counts.iter().all(|&n| n > 0), "{counts:?}");
    assert!(counts.iter().max().unwrap() - counts.iter().min().unwrap() <= 1, "{counts:?}");
    // The text after starts right below the heading in every column, on the same baseline.
    let bottom = ft.lines.iter().filter(|l| l.para == h).map(|l| l.baseline).fold(f64::NEG_INFINITY, f64::max);
    let firsts: Vec<f64> = (0..3).map(|c| ft.lines.iter().find(|l| l.para > h && l.column == c).map(|l| l.baseline).unwrap()).collect();
    for b in &firsts {
        assert!(*b > bottom && *b < bottom + 40.0, "{firsts:?} after {bottom}");
    }
    assert!((firsts[1] - firsts[2]).abs() < 1e-6, "{firsts:?}");
}

#[test]
fn spanning_heading_kept_with_next_and_spanning_two_of_three_columns() {
    let (mut d, sid, _, h) = span_doc(2, 3, Rect::new(0.0, 0.0, 540.0, 300.0));
    d.story_mut(sid).unwrap().paras[h].para.keep_with_next = Some(2);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.is_overset());
    assert_span_layout(&cs.frames[0], h);
    // Spanning two of three columns: the third column beside the heading stays empty.
    d.story_mut(sid).unwrap().paras[h].para.span_columns = Some(SpanColumns::Span(2));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let ft = &cs.frames[0];
    let heading = ft.lines.iter().find(|l| l.para == h).unwrap();
    assert!((heading.x0 - ft.columns[0].x0).abs() < 1e-6 && (heading.x1 - ft.columns[1].x1).abs() < 1e-6);
    assert_no_overlap(ft);
    let bottom = heading.baseline + 0.25 * heading.leading;
    assert!(ft.lines.iter().filter(|l| l.para > h).all(|l| line_box(l).0 >= bottom - 0.5));
    assert!((0..3).all(|c| ft.lines.iter().any(|l| l.para > h && l.column == c)));
}

#[test]
fn spanning_paragraph_at_the_top_and_end_of_a_frame() {
    let (d, sid, _, h) = span_doc(0, 4, Rect::new(0.0, 0.0, 540.0, 300.0));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.is_overset());
    let ft = &cs.frames[0];
    assert_span_layout(ft, h);
    assert!(ft.lines[0].para == h && ft.lines[0].baseline < 20.0);
    assert!((1..3).all(|c| ft.lines.iter().any(|l| l.column == c)));

    let (d, sid, _, h) = span_doc(3, 0, Rect::new(0.0, 0.0, 540.0, 300.0));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.is_overset());
    assert_span_layout(&cs.frames[0], h);
}

#[test]
fn text_after_a_spanning_paragraph_threads_into_the_next_frame() {
    let (mut d, sid, f1, h) = span_doc(2, 8, Rect::new(0.0, 0.0, 540.0, 200.0));
    let lid = d.default_layer();
    let (f2, _) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 300.0, 540.0, 700.0), lid, "", ParaFormat::default()).unwrap();
    d.item_mut(f2).unwrap().text_frame_mut().unwrap().options.columns = 3;
    d.thread(f1, f2).unwrap();
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.is_overset(), "overset at {:?}", cs.overset_at);
    assert_span_layout(&cs.frames[0], h);
    let (a, b) = (&cs.frames[0], &cs.frames[1]);
    assert!((0..3).all(|c| a.lines.iter().any(|l| l.para > h && l.column == c)));
    assert!(!b.lines.is_empty() && b.lines[0].para > h && b.lines[0].baseline < 320.0);
    assert_no_overlap(b);
    // Every line of the story is set once, in order.
    let lines = all_lines(&cs);
    for w in lines.windows(2) {
        assert!(w[1].range.start >= w[0].range.end, "{:?} then {:?}", w[0].range, w[1].range);
    }
    assert_eq!(lines.last().unwrap().range.end, d.story(sid).unwrap().text.len());
}

#[test]
fn spanning_paragraph_in_rtl_and_vertical_frames() {
    let (mut d, sid, _, h) = span_doc(2, 4, Rect::new(0.0, 0.0, 540.0, 500.0));
    d.story_mut(sid).unwrap().direction = pagenor_doc::TextDirection::RightToLeft;
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.is_overset());
    assert_span_layout(&cs.frames[0], h);

    let (mut d, sid, _, h) = span_doc(2, 4, Rect::new(0.0, 0.0, 540.0, 540.0));
    d.story_mut(sid).unwrap().vertical = true;
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.frames[0].lines.is_empty());
    assert_no_overlap(&cs.frames[0]);
    assert!(cs.frames[0].lines.iter().any(|l| l.para == h));
}

// ---------- split columns ----------

/// A story of a body paragraph, `split` paragraphs in split columns and `after` body paragraphs.
/// Returns the index of the first split paragraph.
fn split_doc(split: usize, after: usize, rect: Rect, cfg: (u32, f64, f64)) -> (Document, StoryId, ItemId, usize) {
    let mut paras: Vec<&str> = vec![LOREM; 1 + split + after];
    paras[0] = "An introduction set at the full measure of the column, before the split block.";
    let (mut d, sid, fid) = doc_with(&paras.join("\n"), rect, ParaAttrs::default());
    let st = d.story_mut(sid).unwrap();
    for p in &mut st.paras[1..=split] {
        p.para.span_columns = Some(SpanColumns::Split(cfg.0));
        p.para.split_inside_gutter = Some(cfg.1);
        p.para.split_outside_gutter = Some(cfg.2);
    }
    (d, sid, fid, 1)
}

/// The sub-columns of `col`: (x0, x1) of each.
fn sub_columns(col: Rect, (n, inside, outside): (u32, f64, f64)) -> Vec<(f64, f64)> {
    let w = (col.width() - 2.0 * outside - inside * (n - 1) as f64) / n as f64;
    (0..n).map(|k| col.x0 + outside + k as f64 * (w + inside)).map(|x| (x, x + w)).collect()
}

/// The split paragraphs' lines, by sub-column.
fn split_lines<'a>(ft: &'a FrameText, paras: std::ops::Range<usize>, subs: &[(f64, f64)]) -> Vec<Vec<&'a Line>> {
    let mut by_sub = vec![Vec::new(); subs.len()];
    for l in ft.lines.iter().filter(|l| paras.contains(&l.para)) {
        let k = subs.iter().position(|&(x0, x1)| (l.x0 - x0).abs() < 1e-6 && (l.x1 - x1).abs() < 1e-6);
        let k = k.unwrap_or_else(|| panic!("line of para {} at {}..{} is in no sub-column of {subs:?}", l.para, l.x0, l.x1));
        by_sub[k].push(l);
    }
    by_sub
}

#[test]
fn split_paragraphs_are_set_in_balanced_sub_columns() {
    for cfg in [(2, 12.0, 10.0), (3, 6.0, 0.0)] {
        let (d, sid, _, s) = split_doc(2, 1, Rect::new(0.0, 0.0, 400.0, 700.0), cfg);
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        assert!(!cs.is_overset());
        let ft = &cs.frames[0];
        assert_no_overlap(ft);
        let by_sub = split_lines(ft, s..s + 2, &sub_columns(ft.columns[0], cfg));
        let counts: Vec<usize> = by_sub.iter().map(Vec::len).collect();
        assert!(counts.iter().all(|&n| n > 0), "{cfg:?}: {counts:?}");
        assert!(counts.iter().max().unwrap() - counts.iter().min().unwrap() <= 1, "{cfg:?}: balanced {counts:?}");
        // Every sub-column starts on the same baseline, below the paragraph before the block.
        let firsts: Vec<f64> = by_sub.iter().map(|v| v[0].baseline).collect();
        assert!(firsts.iter().all(|b| (b - firsts[0]).abs() < 1e-6), "{cfg:?}: {firsts:?}");
        let intro = ft.lines.iter().filter(|l| l.para == 0).map(|l| line_box(l).1).fold(f64::NEG_INFINITY, f64::max);
        assert!(firsts[0] > intro && firsts[0] < intro + 20.0, "{cfg:?}: block at {} after {intro}", firsts[0]);
        // The text after the block continues at the full measure below its deepest sub-column.
        let bottom = by_sub.iter().flatten().map(|l| line_box(l).1).fold(f64::NEG_INFINITY, f64::max);
        let next = ft.lines.iter().find(|l| l.para == s + 2).unwrap();
        assert!(line_box(next).0 >= bottom - 0.5 && line_box(next).0 < bottom + 20.0, "{cfg:?}: {} after {bottom}", line_box(next).0);
        assert!((next.x0 - ft.columns[0].x0).abs() < 1e-6 && (next.x1 - ft.columns[0].x1).abs() < 1e-6);
    }
}

#[test]
fn split_block_in_the_second_column_and_at_the_story_end() {
    let cfg = (2, 12.0, 0.0);
    let (mut d, sid, fid, s) = split_doc(3, 0, Rect::new(0.0, 0.0, 540.0, 400.0), cfg);
    d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.columns = 2;
    d.story_mut(sid).unwrap().paras[s].para.start_paragraph = Some(StartParagraph::NextColumn);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.is_overset());
    let ft = &cs.frames[0];
    assert_no_overlap(ft);
    assert!(ft.lines.iter().filter(|l| l.para >= s).all(|l| l.column == 1));
    let by_sub = split_lines(ft, s..s + 3, &sub_columns(ft.columns[1], cfg));
    // Nothing follows the block: it fills its first sub-column to the bottom of the frame, then
    // the next.
    let (a, b) = (&by_sub[0], &by_sub[1]);
    assert!(!a.is_empty() && !b.is_empty() && a.len() > b.len() + 1, "{} and {} lines", a.len(), b.len());
    let low = a.last().unwrap();
    assert!(low.baseline + low.descent > 400.0 - low.leading, "the first sub-column ends at {}", low.baseline);
    assert!((a[0].baseline - b[0].baseline).abs() < 1e-6);
}

#[test]
fn split_block_flows_into_the_next_column() {
    let cfg = (2, 12.0, 0.0);
    let (mut d, sid, fid, s) = split_doc(6, 1, Rect::new(0.0, 0.0, 540.0, 200.0), cfg);
    d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.columns = 2;
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let ft = &cs.frames[0];
    assert_no_overlap(ft);
    for c in 0..2 {
        let in_col: Vec<&Line> = ft.lines.iter().filter(|l| l.column == c as u32).collect();
        let lines: Vec<&Line> = in_col.iter().copied().filter(|l| (s..s + 6).contains(&l.para)).collect();
        let subs = sub_columns(ft.columns[c], cfg);
        assert!(subs.iter().all(|&(x0, x1)| lines.iter().any(|l| (l.x0 - x0).abs() < 1e-6 && (l.x1 - x1).abs() < 1e-6)), "column {c}");
    }
    // The block continues at the top of the second column.
    let top = ft.lines.iter().find(|l| l.column == 1).unwrap();
    assert!((s..s + 6).contains(&top.para) && top.baseline < 20.0);
}

#[test]
fn embedded_text_frames_compose_and_footnotes_retain_object_sources() {
    use pagenor_doc::{AnchorPosition, AnchoredObject};
    let (mut d, body, _) = doc_with("Body", Rect::new(20.0, 20.0, 400.0, 600.0), ParaAttrs::default());
    let (fid, child) =
        d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 0.0, 80.0, 40.0), d.default_layer(), "Embedded", ParaFormat::default()).unwrap();
    let item = d.item(fid).unwrap().clone();
    d.spread_mut(SpreadRef::Doc(0)).unwrap().items.retain(|i| i.id != fid);
    let story = d.story_mut(body).unwrap();
    story.insert_note(4, "Note", ParaFormat::default());
    Arc::make_mut(&mut story.notes[0]).text.insert_object(0, AnchoredObject::new(item, AnchorPosition::Inline { y_offset: 0.0 }));
    d.check().unwrap();
    let child_cs = compose_story(&d, child, &ComposeOptions::default());
    assert!(!child_cs.is_overset());
    assert!(!child_cs.frame(fid).unwrap().lines.is_empty());
    let cs = compose_story(&d, body, &ComposeOptions::default());
    assert!(!cs.is_overset());
    let note = &cs.frames[0].notes[0];
    assert_eq!(note.text.story, StoryId(0));
    assert_eq!(note.text.frames[0].objects[0].object.item.id, fid);

    let cache = Cache::new();
    assert!(!cache.get(&d, child, None).is_overset());
    let note = Arc::make_mut(&mut d.story_mut(body).unwrap().notes[0]);
    let anchor = Arc::make_mut(&mut note.text.objects[0]);
    let original_path = anchor.item.path.clone();
    anchor.item.path = pagenor_geom::shapes::rectangle(Rect::new(0.0, 0.0, 80.0, 1.0));
    assert!(cache.get(&d, child, None).is_overset(), "embedded frame geometry must invalidate cached composition");
    Arc::make_mut(&mut Arc::make_mut(&mut d.story_mut(body).unwrap().notes[0]).text.objects[0]).item.path = original_path;

    // A reference back into the owning story must be rejected before rendering.
    let mut cycle = d.anchored_item(fid).unwrap().clone();
    cycle.id = ItemId(d.alloc());
    cycle.text_frame_mut().unwrap().story = body;
    d.story_mut(body).unwrap().frames.push(cycle.id);
    d.story_mut(child).unwrap().insert_object(0, AnchoredObject::new(cycle, AnchorPosition::Inline { y_offset: 0.0 }));
    assert!(d.check().unwrap_err().to_string().contains("cyclic"));
}

#[test]
fn inline_object_only_line_does_not_reserve_phantom_font_descent() {
    use pagenor_doc::{AnchorPosition, AnchoredObject, Item, Shape};
    let (mut d, sid, _) = doc_with("", Rect::new(0.0, 0.0, 10.0, 15.0), ParaAttrs::default());
    let item = Item::new(ItemId(d.alloc()), d.default_layer(), Shape::Rectangle, pagenor_geom::shapes::rectangle(Rect::new(0.0, 0.0, 7.0, 9.0)));
    d.story_mut(sid).unwrap().insert_object(0, AnchoredObject::new(item, AnchorPosition::Inline { y_offset: 5.0 }));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.is_overset());
    assert_eq!(cs.frames[0].objects.len(), 1);
    assert_eq!(cs.frames[0].lines[0].descent, 0.0);
    // Genuine geometric overflow must still be reported.
    d.story_mut(sid).unwrap().objects[0] =
        Arc::new(AnchoredObject::new(cs.frames[0].objects[0].object.item.clone(), AnchorPosition::Inline { y_offset: 7.0 }));
    assert!(compose_story(&d, sid, &ComposeOptions::default()).is_overset());
}

#[test]
fn composite_metrics_and_character_mappings_apply_inside_footnotes() {
    use pagenor_doc::cjk::{CompositeFont, CompositeFontEntry};
    let (mut d, sid, _) = doc_with("Body", Rect::new(0.0, 0.0, 300.0, 300.0), ParaAttrs::default());
    d.styles_mut().composite_fonts.push(CompositeFont {
        name: "Mixed".into(),
        entries: vec![
            CompositeFontEntry { family: "Source Serif 4".into(), ..Default::default() },
            CompositeFontEntry {
                characters: "12".into(),
                family: "Source Sans 3".into(),
                relative_size: 0.8,
                horizontal_scale: 0.9,
                vertical_scale: 1.1,
                baseline_shift: 0.1,
                scale_option: false,
                ..Default::default()
            },
            CompositeFontEntry { characters: "2".into(), family: "Inter".into(), ..Default::default() },
        ],
    });
    let story = d.story_mut(sid).unwrap();
    story.insert_note(4, "A12", ParaFormat::default());
    let note = Arc::make_mut(&mut story.notes[0]);
    note.text.format_chars(0..3, |f| f.over.font_family = Some("CompositeFont/Mixed".into()));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let note = &cs.frames[0].notes[0];
    let glyphs = &note.text.frames[0].lines[0].glyphs;
    let a = glyphs.iter().find(|g| g.byte == 0 && g.len > 0).unwrap();
    let one = glyphs.iter().find(|g| g.byte == 1 && g.len > 0).unwrap();
    let two = glyphs.iter().find(|g| g.byte == 2 && g.len > 0).unwrap();
    assert_eq!(a.face.family, "Source Serif 4");
    assert_eq!(one.face.family, "Source Sans 3");
    assert_eq!(two.face.family, "Inter");
    let style = &note.text.styles[one.style as usize];
    assert!((style.size - 9.6).abs() < 1e-8);
    assert!(!note.text.styles.iter().any(|s| s.missing_font));
}

#[test]
fn generated_note_labels_resolve_composite_components_and_keep_one_anchor() {
    use pagenor_doc::cjk::{CompositeFont, CompositeFontEntry};
    let (mut d, sid, _) = doc_with("Body", Rect::new(0.0, 0.0, 300.0, 300.0), ParaAttrs::default());
    d.styles_mut().composite_fonts.push(CompositeFont {
        name: "Generated Mixed".into(),
        entries: vec![
            CompositeFontEntry { family: "Source Serif 4".into(), ..Default::default() },
            CompositeFontEntry { characters: "[]".into(), family: "Inter".into(), relative_size: 0.8, ..Default::default() },
        ],
    });
    d.footnote_options.affix_in = pagenor_doc::notes::AffixIn::Both;
    d.footnote_options.prefix = "[".into();
    d.footnote_options.suffix = "]".into();
    let story = d.story_mut(sid).unwrap();
    story.insert_note(4, "Note", ParaFormat::default());
    story.format_chars(4..7, |f| f.over.font_family = Some("Generated Mixed".into()));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let glyphs: Vec<_> = cs.frames[0].lines.iter().flat_map(|l| &l.glyphs).filter(|g| g.byte == 4).collect();
    assert_eq!(glyphs.iter().filter(|g| g.len > 0).count(), 1);
    assert_eq!(glyphs.iter().map(|g| g.rendered_char).collect::<String>(), "[1]");
    assert!(glyphs.iter().all(|g| g.gid != 0));
    assert!(glyphs.iter().filter(|g| matches!(g.rendered_char, '[' | ']')).all(|g| g.face.family == "Inter"));
    assert_eq!(glyphs.iter().find(|g| g.rendered_char == '1').unwrap().face.family, "Source Serif 4");
    assert_eq!(cs.frames[0].notes.len(), 1);
}

#[test]
fn generated_note_labels_use_coverage_fallback() {
    let font = pagenor_fonts::testing::font_with("Generated Label Coverage", &['\u{E888}']).unwrap();
    pagenor_fonts::FontDb::global().add_font(font);
    let (mut d, sid, _) = doc_with("Body", Rect::new(0.0, 0.0, 300.0, 300.0), ParaAttrs::default());
    d.footnote_options.affix_in = pagenor_doc::notes::AffixIn::Both;
    d.footnote_options.prefix = "\u{E888}".into();
    d.footnote_options.suffix = "".into();
    d.settings.glyph_fallback = true;
    d.story_mut(sid).unwrap().insert_note(4, "Note", ParaFormat::default());
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let glyph = cs.frames[0].lines.iter().flat_map(|l| &l.glyphs).find(|g| g.rendered_char == '\u{E888}').unwrap();
    assert_ne!(glyph.gid, 0);
    assert_eq!(glyph.face.family, "Generated Label Coverage");
}

#[test]
fn mojikumi_custom_pairs_change_positions_and_breaks_without_font_scaling() {
    use pagenor_doc::cjk::{MojikumiAki, MojikumiTable};
    let (mut d, sid, _) = doc_with(
        "A1A1A1",
        Rect::new(0.0, 0.0, 55.0, 300.0),
        ParaAttrs { hyphenate: Some(false), composer: Some(Composer::SingleLine), ..Default::default() },
    );
    let before = compose_story(&d, sid, &ComposeOptions::default());
    Arc::make_mut(&mut d.styles).mojikumi_tables.push(MojikumiTable {
        name: "Synthetic".into(),
        based_on: "SimpChineseDefault".into(),
        overrides: vec![
            MojikumiAki { target_class: 18, side_class: 25, after: true, minimum: 1.0, desired: 1.0, maximum: 1.0, ..Default::default() },
            MojikumiAki { target_class: 25, side_class: 18, after: true, minimum: 1.0, desired: 1.0, maximum: 1.0, ..Default::default() },
        ],
    });
    d.story_mut(sid).unwrap().paras[0].para.mojikumi = Some("MojikumiTable/Synthetic".into());
    let after = compose_story(&d, sid, &ComposeOptions::default());
    assert!(all_lines(&after).len() > all_lines(&before).len());
    let a = &all_lines(&after)[0].glyphs;
    let b = &all_lines(&before)[0].glyphs;
    assert!((a[1].x - b[1].x - 12.0).abs() < 0.001);
    assert_eq!(a[0].sx, b[0].sx);
    assert!(all_lines(&after).iter().all(|l| l.end_x <= l.x1 + 0.01));
}

#[test]
fn mojikumi_paragraph_indent_adds_to_paragraph_settings_and_rounds_no_glyphs() {
    use pagenor_doc::cjk::{MojikumiAki, MojikumiTable};
    let (mut d, sid, _) = doc_with(
        "ABC",
        Rect::new(0.0, 0.0, 200.0, 100.0),
        ParaAttrs { first_line_indent: Some(7.0), mojikumi: Some("MojikumiTable/Indent".into()), ..Default::default() },
    );
    Arc::make_mut(&mut d.styles).mojikumi_tables.push(MojikumiTable {
        name: "Indent".into(),
        based_on: "SimpChineseDefault".into(),
        overrides: vec![MojikumiAki {
            target_class: 18,
            side_class: 23,
            after: false,
            minimum: 2.0,
            desired: 2.0,
            maximum: 2.0,
            ..Default::default()
        }],
    });
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let line = all_lines(&cs)[0];
    assert!((line.glyphs[0].x - 31.0).abs() < 0.001, "{}", line.glyphs[0].x);
    assert_eq!(line.glyphs.len(), 3);
}

#[test]
fn mojikumi_justifies_cjk_without_spaces_and_respects_fixed_spacing() {
    use pagenor_doc::cjk::{MojikumiAki, MojikumiTable};
    let (mut d, sid, _) = doc_with(
        "A1A1",
        Rect::new(0.0, 0.0, 100.0, 100.0),
        ParaAttrs { align: Some(Align::FullyJustified), mojikumi: Some("MojikumiTable/Elastic".into()), ..Default::default() },
    );
    Arc::make_mut(&mut d.styles).mojikumi_tables.push(MojikumiTable {
        name: "Elastic".into(),
        based_on: "SimpChineseDefault".into(),
        overrides: vec![MojikumiAki {
            target_class: 18,
            side_class: 25,
            after: true,
            minimum: 0.0,
            desired: 0.0,
            maximum: 5.0,
            priority: 1,
            ..Default::default()
        }],
    });
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!((all_lines(&cs)[0].end_x - 100.0).abs() < 0.001, "{}", all_lines(&cs)[0].end_x);
}

#[test]
fn mojikumi_fixed_pairs_are_not_stretched_by_single_word_justification() {
    use pagenor_doc::cjk::{MojikumiAki, MojikumiTable};
    let (mut d, sid, _) = doc_with(
        "A1A1",
        Rect::new(0.0, 0.0, 150.0, 100.0),
        ParaAttrs { align: Some(Align::FullyJustified), mojikumi: Some("MojikumiTable/Fixed".into()), ..Default::default() },
    );
    Arc::make_mut(&mut d.styles).mojikumi_tables.push(MojikumiTable {
        name: "Fixed".into(),
        based_on: "SimpChineseDefault".into(),
        overrides: [(18, 25), (25, 18)]
            .into_iter()
            .map(|(target_class, side_class)| MojikumiAki {
                target_class,
                side_class,
                after: true,
                minimum: 0.25,
                desired: 0.25,
                maximum: 0.25,
                ..Default::default()
            })
            .collect(),
    });
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let line = all_lines(&cs)[0];
    assert!(line.end_x < 100.0, "Fixed spacing was stretched: {}", line.end_x);
    d.story_mut(sid).unwrap().paras[0].para.align = Some(Align::Left);
    let ragged = compose_story(&d, sid, &ComposeOptions::default());
    assert_eq!(line.end_x, all_lines(&ragged)[0].end_x);
}

#[test]
fn mojikumi_kinsoku_push_in_and_push_out_select_different_legal_breaks() {
    use pagenor_doc::cjk::{MojikumiAki, MojikumiTable};
    let text = "甲乙丙丁戊己庚辛";
    let (mut d, sid, _) = doc_with(
        text,
        Rect::new(0.0, 0.0, 45.0, 300.0),
        ParaAttrs {
            composer: Some(Composer::SingleLine),
            mojikumi: Some("MojikumiTable/Compress".into()),
            kinsoku_type: Some("KinsokuPushInFirst".into()),
            ..Default::default()
        },
    );
    Arc::make_mut(&mut d.styles).mojikumi_tables.push(MojikumiTable {
        name: "Compress".into(),
        based_on: "SimpChineseDefault".into(),
        overrides: vec![MojikumiAki {
            target_class: 12,
            side_class: 12,
            after: true,
            minimum: 0.0,
            desired: 1.0,
            maximum: 1.0,
            priority: 1,
            ..Default::default()
        }],
    });
    let inside = compose_story(&d, sid, &ComposeOptions::default());
    d.story_mut(sid).unwrap().paras[0].para.kinsoku_type = Some("KinsokuPushOutFirst".into());
    let outside = compose_story(&d, sid, &ComposeOptions::default());
    assert!(all_lines(&inside)[0].range.end > all_lines(&outside)[0].range.end);
    for cs in [&inside, &outside] {
        assert!(all_lines(cs).iter().all(|l| l.end_x <= l.x1 + 0.01));
    }
}

#[test]
fn mojikumi_priority_and_elastic_line_start_are_used_in_placement() {
    use pagenor_doc::cjk::{MojikumiAki, MojikumiTable};
    let (mut d, sid, _) = doc_with("A1B2", Rect::new(0.0, 0.0, 45.0, 100.0), ParaAttrs::default());
    let natural = compose_story(&d, sid, &ComposeOptions::default());
    let middle_gap = all_lines(&natural)[0].glyphs[2].x - all_lines(&natural)[0].glyphs[1].x;
    Arc::make_mut(&mut d.styles).mojikumi_tables.push(MojikumiTable {
        name: "Priority".into(),
        based_on: "SimpChineseDefault".into(),
        overrides: vec![
            MojikumiAki {
                target_class: 18,
                side_class: 25,
                after: true,
                minimum: 0.0,
                desired: 0.0,
                maximum: 10.0,
                priority: 1,
                ..Default::default()
            },
            MojikumiAki {
                target_class: 25,
                side_class: 18,
                after: true,
                minimum: 0.0,
                desired: 0.0,
                maximum: 10.0,
                priority: 2,
                ..Default::default()
            },
        ],
    });
    let para = &mut d.story_mut(sid).unwrap().paras[0].para;
    para.mojikumi = Some("MojikumiTable/Priority".into());
    para.align = Some(Align::FullyJustified);
    let result = compose_story(&d, sid, &ComposeOptions::default());
    let line = all_lines(&result)[0];
    assert!((line.end_x - 45.0).abs() < 0.001);
    assert!((line.glyphs[2].x - line.glyphs[1].x - middle_gap).abs() < 0.001, "Priority 2 was used before priority 1 was exhausted");

    let (mut d, sid, _) = doc_with(
        "A",
        Rect::new(0.0, 0.0, 30.0, 100.0),
        ParaAttrs { mojikumi: Some("MojikumiTable/Start".into()), align: Some(Align::FullyJustified), ..Default::default() },
    );
    Arc::make_mut(&mut d.styles).mojikumi_tables.push(MojikumiTable {
        name: "Start".into(),
        based_on: "SimpChineseDefault".into(),
        overrides: vec![MojikumiAki {
            target_class: 18,
            side_class: 23,
            after: false,
            minimum: 0.0,
            desired: 0.0,
            maximum: 5.0,
            priority: 1,
            ..Default::default()
        }],
    });
    let result = compose_story(&d, sid, &ComposeOptions::default());
    let line = all_lines(&result)[0];
    assert!((line.end_x - 30.0).abs() < 0.001);
    assert!(line.glyphs[0].x > 10.0, "Leading gap must move the first outline too");
}

#[test]
fn mojikumi_equal_priority_shares_leading_and_internal_space() {
    use pagenor_doc::cjk::{MojikumiAki, MojikumiTable};
    let (mut d, sid, _) = doc_with("A1", Rect::new(0.0, 0.0, 40.0, 100.0), ParaAttrs::default());
    let natural = compose_story(&d, sid, &ComposeOptions::default());
    let old = all_lines(&natural)[0];
    let extra = 40.0 - old.end_x;
    let old_second = old.glyphs[1].x;
    Arc::make_mut(&mut d.styles).mojikumi_tables.push(MojikumiTable {
        name: "Shared".into(),
        based_on: "SimpChineseDefault".into(),
        overrides: [(18, 23, false), (18, 25, true)]
            .into_iter()
            .map(|(target_class, side_class, after)| MojikumiAki {
                target_class,
                side_class,
                after,
                maximum: 10.0,
                priority: 1,
                ..Default::default()
            })
            .collect(),
    });
    let para = &mut d.story_mut(sid).unwrap().paras[0].para;
    para.mojikumi = Some("MojikumiTable/Shared".into());
    para.align = Some(Align::FullyJustified);
    let result = compose_story(&d, sid, &ComposeOptions::default());
    let line = all_lines(&result)[0];
    assert!((line.glyphs[0].x - extra / 2.0).abs() < 0.001);
    assert!((line.glyphs[1].x - old_second - extra).abs() < 0.001);
    assert!((line.end_x - 40.0).abs() < 0.001);
}

#[test]
fn mojikumi_nonfloating_and_leading_only_compression_fit_ragged_lines() {
    use pagenor_doc::cjk::{MojikumiAki, MojikumiTable};
    for composer in [Composer::SingleLine, Composer::Paragraph] {
        for leading in [true, false] {
            let (mut d, sid, _) = doc_with(
                "A",
                Rect::new(0.0, 0.0, 15.0, 100.0),
                ParaAttrs { composer: Some(composer), mojikumi: Some("MojikumiTable/Endpoint".into()), ..Default::default() },
            );
            Arc::make_mut(&mut d.styles).mojikumi_tables.push(MojikumiTable {
                name: "Endpoint".into(),
                based_on: "SimpChineseDefault".into(),
                overrides: vec![MojikumiAki {
                    target_class: 18,
                    side_class: if leading { 23 } else { 22 },
                    after: !leading,
                    minimum: 0.0,
                    desired: 1.0,
                    maximum: 1.0,
                    priority: 1,
                    does_not_float: true,
                }],
            });
            let result = compose_story(&d, sid, &ComposeOptions::default());
            let line = all_lines(&result)[0];
            assert!(line.end_x <= 15.0, "{composer:?}, leading={leading}: {}", line.end_x);
            assert!(line.glyphs[0].x.abs() < 0.001, "Discrete leading gap must reach its endpoint");
        }
    }
}

#[test]
fn mojikumi_places_custom_gap_after_combining_marks() {
    use pagenor_doc::cjk::{MojikumiAki, MojikumiTable};
    let (mut d, sid, _) = doc_with("A\u{0323}\u{0301}1", Rect::new(0.0, 0.0, 200.0, 100.0), ParaAttrs::default());
    let natural = compose_story(&d, sid, &ComposeOptions::default());
    let old = &all_lines(&natural)[0].glyphs;
    assert!(old.len() >= 3, "Exercise a cluster with a separate combining glyph");
    Arc::make_mut(&mut d.styles).mojikumi_tables.push(MojikumiTable {
        name: "Clusters".into(),
        based_on: "SimpChineseDefault".into(),
        overrides: vec![MojikumiAki {
            target_class: 18,
            side_class: 25,
            after: true,
            minimum: 1.0,
            desired: 1.0,
            maximum: 1.0,
            ..Default::default()
        }],
    });
    d.story_mut(sid).unwrap().paras[0].para.mojikumi = Some("MojikumiTable/Clusters".into());
    let result = compose_story(&d, sid, &ComposeOptions::default());
    let new = &all_lines(&result)[0].glyphs;
    assert_eq!(new.len(), old.len());
    for (before, after) in old.iter().zip(new) {
        let expected = if before.rendered_char == '1' { 12.0 } else { 0.0 };
        assert!((after.x - before.x - expected).abs() < 0.001, "Glyph {:?} moved incorrectly", before.rendered_char);
    }
}

#[test]
fn mojikumi_does_not_restore_fullwidth_blanks_to_narrow_tracked_punctuation() {
    let family = "Mojikumi Narrow Body";
    let font = pagenor_fonts::testing::font_mapping(family, &[('（', 'i'), ('A', 'A')]).unwrap();
    pagenor_fonts::FontDb::global().add_font(font);
    let (mut d, sid, _) = doc_with("（A", Rect::new(0.0, 0.0, 200.0, 100.0), ParaAttrs::default());
    d.story_mut(sid).unwrap().format_chars(0.."（A".len(), |f| {
        f.over.font_family = Some(family.into());
        f.over.tracking = Some(1000.0);
    });
    let natural = compose_story(&d, sid, &ComposeOptions::default());
    d.story_mut(sid).unwrap().paras[0].para.mojikumi = Some("SimpChineseDefault".into());
    let result = compose_story(&d, sid, &ComposeOptions::default());
    for (a, b) in all_lines(&natural)[0].glyphs.iter().zip(&all_lines(&result)[0].glyphs) {
        assert!((a.x - b.x).abs() < 0.001);
        assert!((a.adv - b.adv).abs() < 0.001);
    }
}

#[test]
fn batched_frame_lookup_preserves_cache_reuse_and_invalidation() {
    // Global font availability is now a cache input. Keep this identity/reuse fixture
    // independent of parallel tests that add fonts; retain every original assertion.
    #[cfg(not(target_arch = "wasm32"))]
    {
        const ISOLATED: &str = "PAGENOR_TEST_CACHE_REUSE_ISOLATED";
        if std::env::var_os(ISOLATED).is_none() {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "tests::batched_frame_lookup_preserves_cache_reuse_and_invalidation", "--nocapture"])
                .env(ISOLATED, "1")
                .output()
                .unwrap();
            assert!(output.status.success(), "{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
            return;
        }
        FontDb::global().load_system_fonts();
    }
    use pagenor_doc::{Content, Item, Shape, WrapMode};
    let (mut d, sid, first) = doc_with(&LOREM.repeat(5), Rect::new(0.0, 0.0, 120.0, 50.0), ParaAttrs::default());
    let lid = d.default_layer();
    let (nested, _) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 60.0, 120.0, 160.0), lid, "", ParaFormat::default()).unwrap();
    let (parent, _) = d.add_text_frame(SpreadRef::Parent(0), Rect::new(0.0, 0.0, 120.0, 150.0), lid, "", ParaFormat::default()).unwrap();
    d.thread(first, nested).unwrap();
    d.thread(nested, parent).unwrap();
    let sp = d.spread_mut(SpreadRef::Doc(0)).unwrap();
    let at = sp.items.iter().position(|i| i.id == nested).unwrap();
    let child = sp.items.remove(at);
    let mut group = Item::new(ItemId(d.alloc()), lid, Shape::Group, child.path.clone());
    group.content = Content::Group { items: vec![child] };
    d.insert_item(SpreadRef::Doc(0), group, None).unwrap();
    d.check().unwrap();
    let original = d.clone();
    let cache = Cache::new();
    let initial = cache.get(&d, sid, None);
    assert_eq!(initial.frames.iter().map(|f| f.frame).collect::<Vec<_>>(), vec![first, nested, parent]);
    assert!(Arc::ptr_eq(&initial, &cache.get(&d, sid, None)));
    assert!(Arc::ptr_eq(&initial, &cache.get(&original, sid, None)));
    let page = cache.get(&d, sid, Some(0));
    assert!(Arc::ptr_eq(&page, &cache.get(&d, sid, Some(0))));

    d.item_mut(nested).unwrap().path = pagenor_geom::shapes::rectangle(Rect::new(0.0, 60.0, 120.0, 70.0));
    let resized = cache.get(&d, sid, None);
    assert!(!Arc::ptr_eq(&initial, &resized));
    assert!(Cache::changed_frames(&initial, &resized).contains(&nested));
    assert!(Arc::ptr_eq(&initial, &cache.composed_for(&original, sid).unwrap()));
    assert!(Arc::ptr_eq(&resized, &cache.composed_for(&d, sid).unwrap()));

    d.item_mut(parent).unwrap().path = pagenor_geom::shapes::rectangle(Rect::new(0.0, 0.0, 120.0, 10.0));
    let parent_resized = cache.get(&d, sid, None);
    assert!(!Arc::ptr_eq(&resized, &parent_resized));
    assert!(Cache::changed_frames(&resized, &parent_resized).contains(&parent));

    let mut wrap = Item::new(ItemId(d.alloc()), lid, Shape::Rectangle, pagenor_geom::shapes::rectangle(Rect::new(0.0, 0.0, 60.0, 50.0)));
    wrap.wrap.mode = WrapMode::BoundingBox;
    d.insert_item(SpreadRef::Doc(0), wrap, None).unwrap();
    let wrapped = cache.get(&d, sid, None);
    assert!(!Arc::ptr_eq(&parent_resized, &wrapped));
    assert!(Cache::changed_frames(&parent_resized, &wrapped).contains(&first));

    d.font_scope = d.font_scope.wrapping_add(1);
    let scoped = cache.get(&d, sid, None);
    assert!(!Arc::ptr_eq(&wrapped, &scoped));
    assert!(Arc::ptr_eq(&scoped, &cache.get(&d, sid, None)));
}

#[test]
fn page_start_options_skip_same_page_frames_and_use_section_numbers() {
    use pagenor_doc::StartParagraph;
    for (start, wanted) in
        [(StartParagraph::NextFrame, 1), (StartParagraph::NextPage, 2), (StartParagraph::NextOddPage, 3), (StartParagraph::NextEvenPage, 2)]
    {
        let mut d = Document::new(&NewDocument { pages: 3, facing_pages: false, ..Default::default() });
        // Two threaded frames on page 1, then one on each following page.
        let mut ids = Vec::new();
        let mut sid = None;
        for (i, page) in [0, 0, 1, 2].into_iter().enumerate() {
            let (fid, story) = d
                .add_text_frame(
                    SpreadRef::Doc(page),
                    Rect::new(30.0, 30.0, 250.0, 300.0),
                    d.default_layer(),
                    if i == 0 { "one\ntwo" } else { "" },
                    ParaFormat::default(),
                )
                .unwrap();
            if let Some(&previous) = ids.last() {
                d.thread(previous, fid).unwrap();
            }
            sid.get_or_insert(story);
            ids.push(fid);
        }
        let sid = sid.unwrap();
        d.story_mut(sid).unwrap().paras[1].para.start_paragraph = Some(start);
        let layout = compose_story(&d, sid, &Default::default());
        let frames: Vec<_> = layout.frames.iter().enumerate().filter(|(_, f)| !f.lines.is_empty()).map(|(i, _)| i).collect();
        assert_eq!(frames, [0, wanted], "{start:?}");
        // Section numbering, rather than physical left/right binding, determines parity.
        d.sections[0].start_number = Some(2);
        if start == StartParagraph::NextOddPage || start == StartParagraph::NextEvenPage {
            let layout = compose_story(&d, sid, &Default::default());
            let target = layout.frames.iter().enumerate().find(|(_, f)| f.lines.iter().any(|l| l.para == 1)).unwrap().0;
            assert_eq!(target, if start == StartParagraph::NextOddPage { 2 } else { 3 });
        }
    }
}

/// Each paragraph's list label as text: its label glyphs (laid before the paragraph's own text)
/// matched back to characters of the label font; tabs and other invisible glyphs are skipped.
fn list_labels(cs: &ComposedStory, alphabet: &str) -> Vec<String> {
    all_lines(cs)
        .iter()
        .filter(|l| l.first_in_para)
        .map(|l| {
            l.glyphs
                .iter()
                .take_while(|g| g.len == 0)
                .filter(|g| g.visible)
                .map(|g| alphabet.chars().find(|c| g.face.glyph_for(*c) == g.gid).unwrap_or('?'))
                .collect()
        })
        .collect()
}

const LABEL_CHARS: &str = "0123456789ABCDIVXabcdivx.\u{2022} Tabel";

fn numbered(style: pagenor_doc::NumberStyle, expression: &str) -> ParaAttrs {
    ParaAttrs {
        list_type: Some(pagenor_doc::ListType::Numbers),
        number_style: Some(style),
        number_expression: Some(expression.into()),
        ..Default::default()
    }
}

#[test]
fn numbered_lists_follow_their_format_and_expression() {
    use pagenor_doc::NumberStyle as N;
    let cases: [(N, &str, [&str; 3]); 4] = [
        (N::UpperLetters, "^#.^t", ["A.", "B.", "C."]),
        (N::LowerRoman, "^#.^t", ["i.", "ii.", "iii."]),
        (N::ArabicThreeDigits, "^#.^t", ["001.", "002.", "003."]),
        (N::Arabic, "Tabel ^#^t", ["Tabel 1", "Tabel 2", "Tabel 3"]),
    ];
    for (style, expression, want) in cases {
        let (d, sid, _) = doc_with("One\nTwo\nThree", Rect::new(0.0, 0.0, 300.0, 300.0), numbered(style, expression));
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        assert_eq!(list_labels(&cs, LABEL_CHARS), want, "{style:?} {expression}");
    }
}

#[test]
fn numbering_from_the_largest_start_number_does_not_overflow() {
    let (mut d, sid, _) = doc_with("One\nTwo", Rect::new(0.0, 0.0, 300.0, 300.0), numbered(pagenor_doc::NumberStyle::Arabic, "^#."));
    d.story_mut(sid).unwrap().paras[0].para.start_at = Some(Some(u32::MAX));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let max = format!("{}.", u32::MAX);
    assert_eq!(list_labels(&cs, LABEL_CHARS), [max.clone(), max]);
}

#[test]
fn empty_paragraphs_get_no_bullet_or_number() {
    let bullets = ParaAttrs { list_type: Some(pagenor_doc::ListType::Bullets), ..Default::default() };
    let (d, sid, _) = doc_with("One\n\nTwo\n", Rect::new(0.0, 0.0, 300.0, 300.0), bullets);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert_eq!(list_labels(&cs, LABEL_CHARS), ["\u{2022}", "", "\u{2022}", ""]);
    // An empty paragraph doesn't use up a number, in a story's own list or a named one.
    for name in ["", "Steps"] {
        let attrs = ParaAttrs { list_name: Some(name.into()), ..numbered(pagenor_doc::NumberStyle::Arabic, "^#.^t") };
        let (mut d, sid, _) = doc_with("One\n\nTwo\n", Rect::new(0.0, 0.0, 300.0, 300.0), attrs);
        if !name.is_empty() {
            d.settings.lists.push(pagenor_doc::NumberedList { name: name.into(), continue_across_stories: false });
        }
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        assert_eq!(list_labels(&cs, LABEL_CHARS), ["1.", "", "2.", ""], "list `{name}`");
    }
}

/// A 100×60 rectangle anchored at `at` in `sid`, custom-positioned with its top-left at
/// (`x`, `y`) from the top-left of the anchor's frame (`y_rel`: from the anchor's baseline).
fn anchor_box(d: &mut Document, sid: StoryId, at: usize, x: f64, y: f64, y_rel: bool, wrap: WrapMode) {
    use pagenor_doc::anchored::AnchorRelative as R;
    let lid = d.default_layer();
    let mut it = pagenor_doc::Item::new(
        ItemId(d.alloc()),
        lid,
        pagenor_doc::Shape::Rectangle,
        pagenor_geom::shapes::rectangle(Rect::new(0.0, 0.0, 100.0, 60.0)),
    );
    it.wrap.mode = wrap;
    let position = pagenor_doc::AnchorPosition::Custom {
        x_relative: R::TextFrame,
        y_relative: if y_rel { R::Anchor } else { R::TextFrame },
        x_offset: x,
        y_offset: y,
        object_point: 0,
        ref_point: 0,
        keep_within_column: false,
    };
    d.story_mut(sid).unwrap().insert_object(at, pagenor_doc::AnchoredObject::new(it, position));
}

/// Lines whose band meets `y0..y1`.
fn lines_in_band(cs: &ComposedStory, y0: f64, y1: f64) -> Vec<&Line> {
    all_lines(cs).into_iter().filter(|l| l.baseline - l.ascent < y1 && l.baseline + l.descent > y0).collect()
}

fn line_layout(cs: &ComposedStory) -> Vec<(Range<usize>, u64, u64, u64)> {
    all_lines(cs).iter().map(|l| (l.range.clone(), l.baseline.to_bits(), l.x0.to_bits(), l.x1.to_bits())).collect()
}

#[test]
fn anchored_object_wraps_another_storys_text() {
    let long = [LOREM; 3].join(" ");
    let (mut d, a, fa) = doc_with("Anchor here.", Rect::new(0.0, 0.0, 300.0, 400.0), ParaAttrs::default());
    let lid = d.default_layer();
    let (_, b) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(320.0, 0.0, 620.0, 400.0), lid, &long, ParaFormat::default()).unwrap();
    let plain = compose_story(&d, b, &ComposeOptions::default());
    let left = all_lines(&plain)[0].x0;
    // Over the left part of B's frame, 100–160 pt down.
    let area = d.item(fa).unwrap().text_area();
    anchor_box(&mut d, a, 0, left - area.x0, 100.0 - area.y0, false, WrapMode::BoundingBox);
    let cs = compose_story(&d, b, &ComposeOptions::default());
    let band = lines_in_band(&cs, 100.0, 160.0);
    assert!(!band.is_empty());
    assert!(band.iter().all(|l| l.x0 >= left + 100.0 - 1e-6), "{:?}", band.iter().map(|l| l.x0).collect::<Vec<_>>());
    assert!(lines_in_band(&cs, 0.0, 80.0).iter().all(|l| (l.x0 - left).abs() < 1e-6));
    // The cache composes the same, and follows the object when it moves.
    let cache = Cache::new();
    assert_eq!(line_layout(&cache.get(&d, b, None)), line_layout(&cs));
    anchor_box(&mut d, a, 0, left - area.x0, 200.0 - area.y0, false, WrapMode::BoundingBox);
    let st = d.story_mut(a).unwrap();
    st.delete(OBJECT_LEN..2 * OBJECT_LEN);
    let moved = cache.get(&d, b, None);
    assert_eq!(line_layout(&moved), line_layout(&compose_story(&d, b, &ComposeOptions::default())));
    assert!(lines_in_band(&moved, 100.0, 160.0).iter().any(|l| (l.x0 - left).abs() < 1e-6));
    assert!(lines_in_band(&moved, 200.0, 260.0).iter().all(|l| l.x0 >= left + 100.0 - 1e-6));
}

const OBJECT_LEN: usize = pagenor_doc::OBJECT_MARK.len_utf8();

#[test]
fn anchored_object_wraps_its_own_storys_later_lines() {
    let text = [LOREM; 4].join(" ");
    let (mut d, sid, _) = doc_with(&text, Rect::new(0.0, 0.0, 300.0, 600.0), ParaAttrs::default());
    let plain = compose_story(&d, sid, &ComposeOptions::default());
    let left = all_lines(&plain)[0].x0;
    // Anchored in the third line, hanging from its baseline over the lines below.
    let at = all_lines(&plain)[2].range.start + 3;
    anchor_box(&mut d, sid, at, 0.0, 0.0, true, WrapMode::BoundingBox);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    let (li, anchor_line) = lines.iter().enumerate().find(|(_, l)| l.range.contains(&at)).unwrap();
    let top = anchor_line.baseline;
    // The anchor line and those above it keep the full measure; the lines under the object move right.
    assert!(lines[..=li].iter().all(|l| (l.x0 - left).abs() < 1e-6));
    let under: Vec<_> = lines[li + 1..].iter().filter(|l| l.baseline - l.ascent < top + 60.0).collect();
    assert!(under.len() >= 2);
    assert!(under.iter().all(|l| l.x0 >= left + 100.0 - 1e-6), "{:?}", under.iter().map(|l| l.x0).collect::<Vec<_>>());
    assert!(lines.iter().filter(|l| l.baseline - l.ascent > top + 61.0).all(|l| (l.x0 - left).abs() < 1e-6));
    // Settled: the object is where the final pass wrapped the text around.
    let o = &cs.frames[0].objects[0];
    assert!((o.origin.y - top).abs() < 1e-6);
}

#[test]
fn anchored_object_without_wrap_leaves_layout_unchanged() {
    let long = [LOREM; 3].join(" ");
    let (mut d, a, _) = doc_with(&long, Rect::new(0.0, 0.0, 300.0, 400.0), ParaAttrs::default());
    let lid = d.default_layer();
    let (_, b) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(320.0, 0.0, 620.0, 400.0), lid, &long, ParaFormat::default()).unwrap();
    anchor_box(&mut d, a, 40, 330.0, 0.0, true, WrapMode::None);
    for sid in [a, b] {
        let direct = compose(&d, d.story(sid).unwrap(), &frame_specs(&d, sid), &ComposeOptions::default());
        assert_eq!(line_layout(&compose_story(&d, sid, &ComposeOptions::default())), line_layout(&direct));
    }
}

#[test]
fn anchored_wrap_that_moves_its_own_anchor_terminates() {
    // Jump Object pushes the lines after the anchor below the object; vertical centring then moves
    // every line, the anchor's too, and the object with it.
    let text = [LOREM; 2].join(" ");
    let (mut d, sid, fid) = doc_with(&text, Rect::new(0.0, 0.0, 300.0, 500.0), ParaAttrs::default());
    d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.vertical_justification = pagenor_doc::VerticalJustification::Center;
    let plain = compose_story(&d, sid, &ComposeOptions::default());
    let at = all_lines(&plain)[1].range.start + 2;
    anchor_box(&mut d, sid, at, 0.0, -20.0, true, WrapMode::JumpObject);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(cs.line_count() > 0);
    assert_eq!(cs.frames[0].objects.len(), 1);
}
// ---------- paragraph border and shading ----------

fn bordered(text: &str, rect: Rect, para: ParaAttrs) -> ComposedStory {
    let para = ParaAttrs { border_on: Some(true), border_weights: Some([1.0; 4]), ..para };
    let (d, sid, _) = doc_with(text, rect, para);
    compose_story(&d, sid, &ComposeOptions::default())
}

fn has_curves(bp: &pagenor_geom::BezPath) -> bool {
    bp.elements().iter().any(|e| matches!(e, pagenor_geom::PathEl::CurveTo(..) | pagenor_geom::PathEl::QuadTo(..)))
}

#[test]
fn rounded_border_corners_are_curves_and_dotted_borders_paint_their_gap_first() {
    use pagenor_geom::corners::{Corner, CornerShape};
    let rounded = [Corner { shape: CornerShape::Rounded, size: 6.0 }; 4];
    let cs = bordered("Boxed text", Rect::new(0.0, 0.0, 300.0, 200.0), ParaAttrs { border_corners: Some(rounded), ..Default::default() });
    let paths: Vec<_> = cs.frames[0].decos.iter().filter_map(|dc| dc.path.as_ref()).collect();
    assert_eq!(paths.len(), 1, "one stroked outline");
    assert!(has_curves(paths[0]));
    // Square corners: plain edges, no curves.
    let cs = bordered("Boxed text", Rect::new(0.0, 0.0, 300.0, 200.0), ParaAttrs::default());
    assert!(cs.frames[0].decos.iter().all(|dc| dc.path.is_none()));
    // A dotted border with a gap colour: the gap under the dots.
    let dotted = ParaAttrs { border_type: Some(pagenor_doc::StrokeType::Dotted), border_gap_color: Some("[Paper]".into()), ..Default::default() };
    let cs = bordered("Boxed text", Rect::new(0.0, 0.0, 300.0, 200.0), dotted);
    let colors: Vec<&str> = cs.frames[0].decos.iter().filter(|dc| dc.path.is_some()).map(|dc| dc.color.as_str()).collect();
    assert_eq!(colors, ["[Paper]", "[Black]"]);
}

/// The width of the widest border edge (the top and bottom edges span the box).
fn border_width(cs: &ComposedStory) -> f64 {
    cs.frames[0].decos.iter().filter(|dc| dc.color == "[Black]").map(|dc| dc.rect.width()).fold(0.0, f64::max)
}

#[test]
fn a_text_width_border_is_narrower_than_a_column_width_one() {
    let rect = Rect::new(0.0, 0.0, 300.0, 200.0);
    let column = border_width(&bordered("Short", rect, ParaAttrs::default()));
    let text = border_width(&bordered("Short", rect, ParaAttrs { border_width: Some(pagenor_doc::BoxWidth::Text), ..Default::default() }));
    assert!((column - 302.0).abs() < 1e-6, "column and both side strokes: {column}");
    assert!(text > 2.0 && text < 60.0, "text: {text}");
}

/// Edges of a plain border by frame column: (column, count).
fn edges_per_column(cs: &ComposedStory) -> Vec<usize> {
    let cols = &cs.frames[0].columns;
    cols.iter()
        .map(|c| {
            cs.frames[0].decos.iter().filter(|dc| dc.color == "[Black]" && dc.rect.center().x > c.x0 - 2.0 && dc.rect.center().x < c.x1 + 2.0).count()
        })
        .collect()
}

#[test]
fn a_split_paragraph_closes_its_border_in_each_column_only_when_set_to() {
    let text = format!("{LOREM} {LOREM}");
    let compose = |display: bool| {
        let para = ParaAttrs { border_on: Some(true), border_weights: Some([1.0; 4]), border_display_if_splits: Some(display), ..Default::default() };
        let (mut d, sid, fid) = doc_with(&text, Rect::new(0.0, 0.0, 400.0, 90.0), para);
        d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.columns = 2;
        compose_story(&d, sid, &ComposeOptions::default())
    };
    let open = compose(false);
    assert!(open.frames[0].lines.iter().any(|l| l.column == 1), "the paragraph reaches the second column");
    // Open at the split: top and sides in the first column, sides and bottom in the second.
    assert_eq!(edges_per_column(&open), [3, 3]);
    assert_eq!(edges_per_column(&compose(true)), [4, 4]);
}

#[test]
fn consecutive_paragraphs_with_the_same_border_share_one_box() {
    let compose = |merge: bool| {
        let para = ParaAttrs { space_after: Some(10.0), border_merge: Some(merge), ..Default::default() };
        bordered("One\nTwo\nThree", Rect::new(0.0, 0.0, 300.0, 300.0), para)
    };
    let merged = compose(true);
    let edges: Vec<Rect> = merged.frames[0].decos.iter().filter(|dc| dc.color == "[Black]").map(|dc| dc.rect).collect();
    assert_eq!(edges.len(), 4, "one box: {edges:?}");
    let lines = &merged.frames[0].lines;
    let (first, last) = (&lines[0], &lines[lines.len() - 1]);
    let left = edges.iter().find(|r| r.height() > r.width()).unwrap();
    assert!((left.y0 - (first.baseline - first.ascent)).abs() < 1e-6 && (left.y1 - (last.baseline + last.descent)).abs() < 1e-6, "{left:?}");
    assert_eq!(compose(false).frames[0].decos.iter().filter(|dc| dc.color == "[Black]").count(), 12, "a box each");
}

#[test]
fn shading_clips_to_the_frame_and_can_stay_off_print() {
    let para = ParaAttrs {
        shading_on: Some(true),
        shading_offsets: Some([50.0; 4]),
        shading_clip: Some(true),
        shading_nonprinting: Some(true),
        ..Default::default()
    };
    let (d, sid, _) = doc_with("Shaded", Rect::new(0.0, 0.0, 300.0, 200.0), para);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let area = cs.frames[0].columns[0];
    let shade = &cs.frames[0].decos[0];
    assert!(shade.nonprinting);
    assert!(shade.rect.x0 >= area.x0 - 1e-6 && shade.rect.y0 >= area.y0 - 1e-6 && shade.rect.x1 <= area.x1 + 1e-6, "{:?} in {area:?}", shade.rect);
}

// ---------- span space, bullets and numbering ----------

#[test]
fn space_before_and_after_a_span_moves_the_span_and_the_text_below() {
    let at = |before: f64, after: f64| {
        let (mut d, sid, _, h) = span_doc(1, 1, Rect::new(0.0, 0.0, 600.0, 800.0));
        let p = &mut d.story_mut(sid).unwrap().paras[h].para;
        p.span_space_before = Some(before);
        p.span_space_after = Some(after);
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        let first = |pi: usize| cs.frames[0].lines.iter().find(|l| l.para == pi).map(|l| l.baseline).unwrap();
        (first(h), first(h + 1))
    };
    let (span0, below0) = at(0.0, 0.0);
    let (span1, below1) = at(24.0, 0.0);
    assert!((span1 - span0 - 24.0).abs() < 0.01, "{span0} → {span1}");
    assert!((below1 - below0 - 24.0).abs() < 0.01, "the text below moves with it");
    let (span2, below2) = at(0.0, 18.0);
    assert!((span2 - span0).abs() < 0.01 && (below2 - below0 - 18.0).abs() < 0.01, "{below0} → {below2}");
}

#[test]
fn span_space_applies_only_where_the_paragraph_spans_columns() {
    // Every paragraph spans with 12 pt span space after; the frame has `columns` columns.
    let tops = |columns: u32, span: bool| {
        let (mut d, sid, fid) = doc_with("One\nTwo\nThree", Rect::new(0.0, 0.0, 400.0, 400.0), ParaAttrs::default());
        d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.columns = columns;
        for p in &mut d.story_mut(sid).unwrap().paras {
            if span {
                p.para.span_columns = Some(SpanColumns::Span(0));
            }
            p.para.span_space_after = Some(12.0);
        }
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        first_lines(&cs).iter().map(|l| l.baseline).collect::<Vec<_>>()
    };
    let plain = tops(1, false);
    assert_eq!(plain.len(), 3);
    assert_eq!(tops(1, true), plain, "a span in a one-column frame adds no space");
    let spread = tops(3, true);
    let gap = |v: &[f64], i: usize| v[i + 1] - v[i];
    assert!((gap(&spread, 0) - gap(&plain, 0) - 12.0).abs() < 0.01, "{spread:?} vs {plain:?}");
}

/// The first line of each paragraph.
fn first_lines(cs: &ComposedStory) -> Vec<&Line> {
    all_lines(cs).into_iter().filter(|l| l.first_in_para).collect()
}

#[test]
fn a_right_aligned_number_ends_at_the_line_start() {
    use pagenor_doc::{ListAlign, ListType};
    let compose = |align: ListAlign| {
        let para = ParaAttrs {
            list_type: Some(ListType::Numbers),
            number_align: Some(align),
            left_indent: Some(36.0),
            first_line_indent: Some(-18.0),
            ..Default::default()
        };
        let (d, sid, _) = doc_with("Item", Rect::new(0.0, 0.0, 300.0, 200.0), para);
        compose_story(&d, sid, &ComposeOptions::default())
    };
    // The label "1.\t": its first two glyphs are the number and the full stop.
    let cs = compose(ListAlign::Left);
    let col = cs.frames[0].columns[0];
    let l = first_lines(&cs)[0];
    assert!((l.glyphs[0].x - (col.x0 + 18.0)).abs() < 0.01, "left: starts at the line start");
    let text_x = l.glyphs.iter().find(|g| g.len > 0).unwrap().x;
    let cs = compose(ListAlign::Right);
    let l = first_lines(&cs)[0];
    let end = l.glyphs[1].x + l.glyphs[1].adv;
    assert!((end - (col.x0 + 18.0)).abs() < 0.01, "right: ends at the line start ({end})");
    assert!((l.glyphs.iter().find(|g| g.len > 0).unwrap().x - text_x).abs() < 0.01, "the text stays at the tab stop");
}

#[test]
fn level_two_numbering_restarts_after_level_one() {
    let para = numbered(pagenor_doc::NumberStyle::Arabic, "^1.^#");
    let (mut d, sid, _) = doc_with("A\nB\nC\nD\nE", Rect::new(0.0, 0.0, 300.0, 300.0), para);
    for (p, level) in d.story_mut(sid).unwrap().paras.iter_mut().zip([1, 2, 2, 1, 2]) {
        p.para.list_level = Some(level);
    }
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    // `^1` is level 1's number, `^#` the paragraph's own level.
    assert_eq!(list_labels(&cs, LABEL_CHARS), ["1.1", "1.1", "1.2", "2.2", "2.1"]);
    // Without the restart, level 2 carries on.
    for p in &mut d.story_mut(sid).unwrap().paras {
        p.para.restart_numbers = Some(false);
    }
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert_eq!(list_labels(&cs, LABEL_CHARS), ["1.1", "1.1", "1.2", "2.2", "2.3"]);
}

#[test]
fn the_tab_position_places_the_text_after_the_label() {
    use pagenor_doc::ListType;
    let compose = |tab: Option<f64>| {
        let para = ParaAttrs { list_type: Some(ListType::Bullets), list_tab: Some(tab), ..Default::default() };
        let (d, sid, _) = doc_with("Item", Rect::new(0.0, 0.0, 300.0, 200.0), para);
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        let col = cs.frames[0].columns[0];
        first_lines(&cs)[0].glyphs.iter().find(|g| g.len > 0).unwrap().x - col.x0
    };
    assert!((compose(Some(50.0)) - 50.0).abs() < 0.01);
    assert!((compose(None) - 36.0).abs() < 0.01, "the default tab stop");
}

#[test]
fn paragraph_mark_size_counts_in_its_line_auto_leading() {
    let gaps = |mark_size: f64| {
        let (mut d, sid, _) = doc_with("One\nTwo\nThree", Rect::new(36.0, 36.0, 300.0, 300.0), ParaAttrs::default());
        d.story_mut(sid).unwrap().format_chars(7..8, |f| f.over.size = Some(mark_size));
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        let b: Vec<f64> = all_lines(&cs).iter().map(|l| l.baseline).collect();
        assert_eq!(b.len(), 3);
        (b[1] - b[0], b[2] - b[1])
    };
    // A 12 pt line ending in a 14 pt return: 14 × 120% above it, the next line unchanged.
    let (above, below) = gaps(14.0);
    assert!((above - 16.8).abs() < 1e-6, "{above}");
    assert!((below - 14.4).abs() < 1e-6, "{below}");
    let (above, below) = gaps(12.0);
    assert!((above - 14.4).abs() < 1e-6, "{above}");
    assert!((below - 14.4).abs() < 1e-6, "{below}");
}

#[test]
fn anchored_wrap_preserves_contours_sides_and_ignore_wrap() {
    let (mut d, sid, fid) = doc_with(LOREM, Rect::new(0.0, 0.0, 300.0, 400.0), ParaAttrs::default());
    anchor_box(&mut d, sid, 0, 90.0, 100.0, false, WrapMode::Contour);
    let item = &mut std::sync::Arc::make_mut(&mut d.story_mut(sid).unwrap().objects[0]).item;
    item.shape = pagenor_doc::Shape::Oval;
    item.path = pagenor_geom::shapes::ellipse(Rect::new(0.0, 0.0, 100.0, 60.0));
    item.wrap.side = pagenor_doc::WrapSide::RightSide;
    let specs = frame_specs(&d, sid);
    let cs = compose(&d, d.story(sid).unwrap(), &specs, &Default::default());
    let obs = wrap::obstacles(&d, d.story(sid).unwrap(), &cs, true);
    let ex = wrap::exclusions(&d, &specs, &obs);
    assert_eq!(ex[0].len(), 1);
    assert!(ex[0][0].contour.is_some());
    assert_eq!(ex[0][0].side, pagenor_doc::WrapSide::RightSide);
    assert_eq!(ex[0][0].after, Some(0));
    d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.ignore_wrap = true;
    assert!(wrap::exclusions(&d, &frame_specs(&d, sid), &obs)[0].is_empty());
}

#[test]
fn mutually_wrapping_anchored_stories_do_not_cycle() {
    let (mut d, a, _) = doc_with(LOREM, Rect::new(0.0, 0.0, 300.0, 400.0), ParaAttrs::default());
    let (_, b) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(320.0, 0.0, 620.0, 400.0), d.default_layer(), LOREM, ParaFormat::default()).unwrap();
    anchor_box(&mut d, a, 0, 330.0, 40.0, false, WrapMode::BoundingBox);
    anchor_box(&mut d, b, 0, -310.0, 60.0, false, WrapMode::BoundingBox);
    let cache = Cache::new();
    for sid in [a, b] {
        let cs = cache.get(&d, sid, None);
        assert!(cs.line_count() > 0);
        assert_eq!(line_layout(&cs), line_layout(&compose_story(&d, sid, &Default::default())));
    }
}

#[test]
fn anchored_wrap_cache_tracks_neighbor_section_marker_edits() {
    let text = format!("{} Anchor", pagenor_doc::story::SECTION_MARKER);
    let (mut d, a, _) = doc_with(&text, Rect::new(0.0, 0.0, 300.0, 500.0), ParaAttrs::default());
    let (_, b) = d
        .add_text_frame(SpreadRef::Doc(0), Rect::new(320.0, 0.0, 620.0, 500.0), d.default_layer(), &[LOREM; 4].join(" "), ParaFormat::default())
        .unwrap();
    anchor_box(&mut d, a, text.len(), 330.0, 0.0, true, WrapMode::BoundingBox);
    d.sections[0].marker = "Short".into();
    let cache = Cache::new();
    let before = cache.get(&d, b, None);
    d.sections[0].marker = [LOREM; 2].join(" ");
    let after = cache.get(&d, b, None);
    assert!(!std::sync::Arc::ptr_eq(&before, &after));
    assert_ne!(line_layout(&before), line_layout(&after));
    assert_eq!(line_layout(&after), line_layout(&compose_story(&d, b, &Default::default())));
}

/// Rule Above's offset runs from the first line's baseline up to the rule's bottom edge, as in
/// InDesign: a rule set clear of the cap height sits between the rows, not across the row above
/// (an INDD project list whose rules crossed the previous paragraph's text).
#[test]
fn rule_above_offset_is_measured_from_the_baseline() {
    use pagenor_doc::Rule;
    let rule = Rule { on: true, weight: 1.5, offset: 10.0, ..Default::default() };
    let para = ParaAttrs { rule_above: Some(rule), ..Default::default() };
    let (d, sid, fid) = doc_with("Row one\nRow two", Rect::new(0.0, 0.0, 300.0, 200.0), para);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    let (first, second) = (lines[0], lines[1]);
    let mut decos: Vec<Rect> = cs.frame(fid).unwrap().decos.iter().map(|dc| dc.rect).collect();
    decos.sort_by(|a, b| a.y0.total_cmp(&b.y0));
    let rule = decos[1];
    assert!((rule.y1 - (second.baseline - 10.0)).abs() < 1e-6, "{rule:?}, baseline {}", second.baseline);
    assert!((rule.height() - 1.5).abs() < 1e-6);
    assert!(rule.y0 > first.baseline, "the rule stays below the row above: {rule:?}, its baseline {}", first.baseline);
}

#[test]
fn spanning_table_uses_all_columns_and_body_resumes_below() {
    let (mut d, sid, fid) = table_doc(Rect::new(0.0, 0.0, 400.0, 700.0), filled(3, 2, 1, 400.0));
    let o = &mut d.item_mut(fid).unwrap().text_frame_mut().unwrap().options;
    o.columns = 2;
    o.gutter = 20.0;
    let st = d.story_mut(sid).unwrap();
    st.insert(0, &format!("{LOREM}\n{LOREM}\n"));
    let pi = st.paras.iter().position(|p| p.table.is_some()).unwrap();
    st.paras[pi].para.span_columns = Some(SpanColumns::Span(0));
    let end = st.len();
    st.insert(end, &format!("\n{}", [LOREM; 6].join("\n")));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.is_overset());
    let ft = &cs.frames[0];
    let t = &ft.tables[0];
    assert!((t.rect.width() - 400.0).abs() < 1e-6, "span width: {}", t.rect.width());
    assert!(ft.lines.iter().filter(|l| l.para < pi).all(|l| l.baseline + l.descent <= t.rect.y0 + 0.01));
    let following: Vec<_> = ft.lines.iter().filter(|l| l.para > pi).collect();
    assert!(following.iter().any(|l| l.column == 1), "exercise both columns below the table");
    assert!(following.iter().all(|l| l.baseline > t.rect.y1), "every column must resume below the table");
}

#[test]
fn spanning_table_continues_in_next_frame_with_repeated_header() {
    let mut d = Document::new(&NewDocument::default());
    let lid = d.default_layer();
    let (first, sid) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 0.0, 400.0, 130.0), lid, "", ParaFormat::default()).unwrap();
    let mut previous = first;
    for i in 0..4 {
        let y = 160.0 * (i + 1) as f64;
        let (next, _) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, y, 400.0, y + 130.0), lid, "", ParaFormat::default()).unwrap();
        d.thread(previous, next).unwrap();
        previous = next;
    }
    for id in d.story(sid).unwrap().frames.clone() {
        d.item_mut(id).unwrap().text_frame_mut().unwrap().options.columns = 2;
    }
    let mut t = filled(8, 2, 1, 400.0);
    for row in &mut t.rows {
        row.height = 30.0;
        row.mode = pagenor_doc::RowHeightMode::Exactly;
    }
    let st = d.story_mut(sid).unwrap();
    st.insert_table(0, t);
    st.paras.iter_mut().find(|p| p.table.is_some()).unwrap().para.span_columns = Some(SpanColumns::Span(2));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.is_overset());
    let fragments: Vec<_> = cs.frames.iter().flat_map(|f| &f.tables).collect();
    assert!(fragments.len() > 1);
    for frag in &fragments {
        assert!((frag.rect.width() - 400.0).abs() < 1e-6, "span width: {}", frag.rect.width());
        assert_eq!(frag.column, 0, "a spanning fragment must not continue in column two");
        assert!(frag.cell(0, 0).is_some(), "repeat the header in each frame");
    }
    let rows: Vec<_> = fragments.iter().flat_map(|f| &f.cells).filter(|c| c.col == 0 && c.row > 0).map(|c| c.row).collect();
    assert_eq!(rows, (1..9).collect::<Vec<_>>());
}

#[test]
fn a_table_in_a_split_block_ends_it_and_the_text_after_stays_below() {
    // A short frame: the second paragraph after the table moves on to the next sub-column, which
    // must start below the table, not at the top of the block before it.
    let cfg = (2, 12.0, 0.0);
    let (mut d, sid, _, first) = split_doc(3, 0, Rect::new(0.0, 0.0, 400.0, 260.0), cfg);
    let st = d.story_mut(sid).unwrap();
    let at = st.para_ranges()[first + 1].start;
    st.insert_table(at, filled(3, 2, 1, 300.0));
    let ti = st.paras.iter().position(|p| p.table.is_some()).unwrap();
    st.paras[ti].para.span_columns = Some(SpanColumns::Split(cfg.0));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let ft = &cs.frames[0];
    let t = &ft.tables[0];
    let after: Vec<_> = ft.lines.iter().filter(|l| l.para > ti).collect();
    assert!(after.len() > 1);
    assert!(after.iter().all(|l| l.baseline > t.rect.y1), "text after the table must stay below it");
}

#[test]
fn kept_table_skips_a_column_too_narrow_for_it() {
    let mut d = Document::new(&NewDocument::default());
    let lid = d.default_layer();
    let filler = (0..8).map(|k| format!("Filler {k}")).collect::<Vec<_>>().join("\n");
    let (first, sid) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 0.0, 400.0, 130.0), lid, &filler, ParaFormat::default()).unwrap();
    let (narrow, _) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 160.0, 150.0, 460.0), lid, "", ParaFormat::default()).unwrap();
    let (wide, _) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 480.0, 400.0, 780.0), lid, "", ParaFormat::default()).unwrap();
    d.thread(first, narrow).unwrap();
    d.thread(narrow, wide).unwrap();
    let st = d.story_mut(sid).unwrap();
    let end = st.len();
    let mut table = pagenor_doc::Table::new(77, 4, 2, 0, 0, 300.0);
    for row in &mut table.rows {
        row.height = 24.0;
    }
    st.insert_table(end, table);
    let i = st.paras.iter().position(|p| p.table.is_some()).unwrap();
    st.paras[i].para.keep_all_lines = Some(true);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let frames: Vec<_> = cs.frames.iter().filter(|f| !f.tables.is_empty()).map(|f| f.frame).collect();
    assert_eq!(frames, vec![wide], "a kept table moves only to a column wide enough for it");
}

#[test]
fn kept_heading_and_table_skip_a_column_that_holds_only_the_table() {
    let mut d = Document::new(&NewDocument::default());
    let lid = d.default_layer();
    let text = [(0..6).map(|k| format!("Filler {k}")).collect::<Vec<_>>().join("\n"), "Synthetic heading".into()].join("\n");
    let (first, sid) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 0.0, 400.0, 130.0), lid, &text, ParaFormat::default()).unwrap();
    let (short, _) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 160.0, 400.0, 210.0), lid, "", ParaFormat::default()).unwrap();
    // Holds the 96 pt table alone, not with the heading above it.
    let (snug, _) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 240.0, 400.0, 340.0), lid, "", ParaFormat::default()).unwrap();
    let (tall, _) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 370.0, 400.0, 670.0), lid, "", ParaFormat::default()).unwrap();
    d.thread(first, short).unwrap();
    d.thread(short, snug).unwrap();
    d.thread(snug, tall).unwrap();
    let st = d.story_mut(sid).unwrap();
    let end = st.len();
    let mut table = pagenor_doc::Table::new(77, 4, 2, 0, 0, 200.0);
    for row in &mut table.rows {
        row.height = 24.0;
    }
    st.insert_table(end, table);
    let i = st.paras.iter().position(|p| p.table.is_some()).unwrap();
    st.paras[i].para.keep_all_lines = Some(true);
    st.paras[i - 1].para.keep_with_next = Some(1);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let table_frames: Vec<_> = cs.frames.iter().filter(|f| !f.tables.is_empty()).map(|f| f.frame).collect();
    let heading_frames: Vec<_> = cs.frames.iter().filter(|f| f.lines.iter().any(|l| l.para == i - 1)).map(|f| f.frame).collect();
    assert_eq!(table_frames, vec![tall]);
    assert_eq!(heading_frames, vec![tall], "heading and table go on together to the first column that holds both");
}

#[test]
fn kept_heading_follows_its_table_past_a_short_frame() {
    let mut d = Document::new(&NewDocument::default());
    let lid = d.default_layer();
    let text = [(0..6).map(|k| format!("Filler {k}")).collect::<Vec<_>>().join("\n"), "Synthetic heading".into()].join("\n");
    let (first, sid) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 0.0, 400.0, 130.0), lid, &text, ParaFormat::default()).unwrap();
    let (short, _) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 160.0, 400.0, 210.0), lid, "", ParaFormat::default()).unwrap();
    let (tall, _) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 240.0, 400.0, 540.0), lid, "", ParaFormat::default()).unwrap();
    d.thread(first, short).unwrap();
    d.thread(short, tall).unwrap();
    let st = d.story_mut(sid).unwrap();
    let end = st.len();
    let mut table = pagenor_doc::Table::new(77, 4, 2, 0, 0, 200.0);
    for row in &mut table.rows {
        row.height = 24.0;
    }
    st.insert_table(end, table);
    let i = st.paras.iter().position(|p| p.table.is_some()).unwrap();
    st.paras[i].para.keep_all_lines = Some(true);
    st.paras[i - 1].para.keep_with_next = Some(1);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let table_frames: Vec<_> = cs.frames.iter().filter(|f| !f.tables.is_empty()).map(|f| f.frame).collect();
    let heading_frames: Vec<_> = cs.frames.iter().filter(|f| f.lines.iter().any(|l| l.para == i - 1)).map(|f| f.frame).collect();
    assert_eq!(table_frames, vec![tall]);
    assert_eq!(heading_frames, vec![tall], "the kept heading goes where its table went");
    let _ = short;
}

#[test]
fn kept_table_skips_a_frame_too_short_for_it() {
    let mut d = Document::new(&NewDocument::default());
    let lid = d.default_layer();
    let filler = (0..8).map(|k| format!("Filler {k}")).collect::<Vec<_>>().join("\n");
    let (first, sid) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 0.0, 400.0, 130.0), lid, &filler, ParaFormat::default()).unwrap();
    let (short, _) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 160.0, 400.0, 210.0), lid, "", ParaFormat::default()).unwrap();
    let (tall, _) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 240.0, 400.0, 540.0), lid, "", ParaFormat::default()).unwrap();
    d.thread(first, short).unwrap();
    d.thread(short, tall).unwrap();
    let st = d.story_mut(sid).unwrap();
    let end = st.len();
    let mut table = pagenor_doc::Table::new(77, 4, 2, 0, 0, 200.0);
    for row in &mut table.rows {
        row.height = 24.0;
    }
    st.insert_table(end, table);
    let i = st.paras.iter().position(|p| p.table.is_some()).unwrap();
    st.paras[i].para.keep_all_lines = Some(true);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let frames: Vec<_> = cs.frames.iter().filter(|f| !f.tables.is_empty()).map(|f| f.frame).collect();
    assert_eq!(frames, vec![tall], "the whole table goes to the first frame that holds it");
    assert!(cs.frames.iter().flat_map(|f| &f.tables).all(|t| t.first && t.last));
}

#[test]
fn kept_table_moves_whole_with_its_heading() {
    let (mut d, sid, _) = keep_doc(6, &["Synthetic heading"], 160.0);
    let st = d.story_mut(sid).unwrap();
    let anchor = st.text.len();
    let mut table = pagenor_doc::Table::new(77, 4, 2, 0, 0, 100.0);
    for row in &mut table.rows {
        row.height = 24.0;
    }
    st.insert_table(anchor, table);
    let i = st.paras.iter().position(|p| p.table.is_some()).unwrap();
    st.paras[i].para.keep_all_lines = Some(true);
    st.paras[i - 1].para.keep_with_next = Some(1);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let fragments: Vec<_> = cs.frames.iter().flat_map(|f| &f.tables).collect();
    assert_eq!(fragments.len(), 1);
    assert!(fragments[0].first && fragments[0].last);
    let cols = column_of_para(&cs, i - 1);
    assert_eq!(cols, vec![fragments[0].column]);
}

fn justified_content_clears_footnotes(mode: pagenor_doc::VerticalJustification, table: bool) {
    for span in [false, true] {
        let (mut d, sid, fid) = doc_with("First paragraph.\nSecond paragraph.", Rect::new(0.0, 0.0, 420.0, 240.0), ParaAttrs::default());
        d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.columns = 2;
        d.footnote_options.span_columns = span;
        d.footnote_options.space_before = 60.0;
        let st = d.story_mut(sid).unwrap();
        st.insert_note(5, "Synthetic footnote.", ParaFormat::default());
        if table {
            let mut t = pagenor_doc::Table::new(77, 1, 1, 0, 0, 180.0);
            t.rows[0].mode = pagenor_doc::RowHeightMode::Exactly;
            t.rows[0].height = 90.0;
            st.insert_table(st.len(), t);
        }
        let top = compose_story(&d, sid, &ComposeOptions::default());
        d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.vertical_justification = mode;

        let cs = compose_story(&d, sid, &ComposeOptions::default());

        assert!(!cs.is_overset());
        let ft = cs.frame(fid).unwrap();
        let original = top.frame(fid).unwrap();
        assert_eq!(ft.notes.len(), 1);
        assert_eq!(ft.notes[0].rect, original.notes[0].rect, "footnotes must not move");
        let limit = ft.notes[0].rect.y0 - d.footnote_options.space_before;
        assert!(ft.lines.iter().all(|l| l.baseline + l.descent <= limit + 0.01), "lines overlap footnotes in {mode:?}, span {span}");
        assert!(ft.tables.iter().flat_map(|t| &t.cells).all(|c| c.rect.y1 <= limit + 0.01), "cells overlap footnotes in {mode:?}, span {span}");
        assert!(ft.lines.last().unwrap().baseline > original.lines.last().unwrap().baseline + 0.01, "content must still move down");
        if table {
            assert_eq!(ft.tables.len(), 1);
            assert!(ft.tables[0].rect.y1 > original.tables[0].rect.y1 + 0.01, "table must still move down");
        }
    }
}

#[test]
fn bottom_justified_paragraphs_clear_footnotes() {
    justified_content_clears_footnotes(pagenor_doc::VerticalJustification::Bottom, false);
}

#[test]
fn bottom_justified_tables_clear_footnotes() {
    justified_content_clears_footnotes(pagenor_doc::VerticalJustification::Bottom, true);
}

#[test]
fn center_justified_tables_clear_footnotes() {
    justified_content_clears_footnotes(pagenor_doc::VerticalJustification::Center, true);
}

#[test]
fn vertically_justified_tables_clear_footnotes() {
    justified_content_clears_footnotes(pagenor_doc::VerticalJustification::Justify, true);
}

#[test]
fn vertical_justification_counts_table_fragment_bottoms() {
    use pagenor_doc::VerticalJustification::{Bottom, Center, Justify};
    let (mut d, sid, fid) = doc_with("Reference.", Rect::new(0.0, 0.0, 200.0, 240.0), ParaAttrs::default());
    let st = d.story_mut(sid).unwrap();
    st.insert_note(5, "Synthetic footnote.", ParaFormat::default());
    let mut table = pagenor_doc::Table::new(77, 1, 1, 0, 0, 180.0);
    table.rows[0].mode = pagenor_doc::RowHeightMode::Exactly;
    table.rows[0].height = 120.0;
    st.insert_table(st.len(), table);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    for mode in [Bottom, Center, Justify] {
        let mut ft = cs.frame(fid).unwrap().clone();
        let t = &ft.tables[0];
        let (anchor, bottom, baseline) = (t.line, t.rect.y1, t.rect.y0);
        // Exercise a fragment extending below its anchor, without a later text line hiding it.
        ft.lines.truncate(anchor + 1);
        ft.lines[anchor].baseline = baseline;
        let mut spec = frame_specs(&d, sid).remove(0);
        spec.opts.vertical_justification = mode;

        vertical_justify(&mut ft, &spec, false, &d.footnote_options);

        let moved = ft.lines[anchor].baseline - baseline;
        let limit = ft.notes[0].rect.y0 - d.footnote_options.space_before;
        assert!(moved > 0.01);
        assert!(bottom + moved <= limit + 0.01, "fragment overlaps footnotes in {mode:?}");
    }
}

#[test]
fn table_rows_clear_footnotes_and_continue_in_the_next_column() {
    for span in [false, true] {
        for row_height in [24.0, 150.0] {
            let (mut d, sid, fid) = doc_with("First paragraph.\nSecond paragraph.", Rect::new(0.0, 0.0, 420.0, 200.0), ParaAttrs::default());
            d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.columns = 2;
            d.footnote_options.span_columns = span;
            let st = d.story_mut(sid).unwrap();
            st.insert_note(5, "First synthetic footnote.", ParaFormat::default());
            st.insert_note(25, "Second synthetic footnote.", ParaFormat::default());
            let mut table = pagenor_doc::Table::new(77, 8, 1, 0, 0, 180.0);
            for row in &mut table.rows {
                row.mode = pagenor_doc::RowHeightMode::Exactly;
                row.height = row_height;
            }
            st.insert_table(st.len(), table);
            let (next, _) =
                d.add_text_frame(SpreadRef::Doc(0), Rect::new(0.0, 220.0, 420.0, 1720.0), d.default_layer(), "", ParaFormat::default()).unwrap();
            d.thread(fid, next).unwrap();

            let cs = compose_story(&d, sid, &ComposeOptions::default());

            assert!(!cs.is_overset());
            let ft = cs.frame(fid).unwrap();
            assert_eq!(ft.notes.len(), 2);
            let top = ft.notes[0].rect.y0 - d.footnote_options.space_before;
            for frag in &ft.tables {
                if span || frag.column == 0 {
                    assert!(frag.cells.iter().all(|c| c.rect.y1 <= top + 0.01), "rows overlap footnotes: {:?}, top {top}", frag.rect);
                }
            }
            assert!(cs.frames.iter().skip(1).any(|f| !f.tables.is_empty()) || ft.tables.iter().any(|t| t.column == 1));
            let rows: Vec<_> = cs.frames.iter().flat_map(|f| &f.tables).flat_map(|t| &t.cells).filter(|c| !c.repeated).map(|c| c.row).collect();
            assert_eq!(rows, (0..8).collect::<Vec<_>>());
            if row_height == 150.0 {
                assert!(!ft.tables.iter().any(|t| t.column == 0), "the whole table moves when no row fits");
            }
        }
    }
}

#[test]
fn table_reports_overset_when_every_remaining_column_has_footnotes() {
    let (mut d, sid, fid) = doc_with("Reference.", Rect::new(0.0, 0.0, 420.0, 200.0), ParaAttrs::default());
    d.item_mut(fid).unwrap().text_frame_mut().unwrap().options.columns = 3;
    d.footnote_options.span_columns = true;
    d.footnote_options.space_before = 40.0;
    let st = d.story_mut(sid).unwrap();
    st.insert_note(5, "Synthetic spanning footnote.", ParaFormat::default());
    let mut table = pagenor_doc::Table::new(77, 2, 1, 0, 0, 100.0);
    for row in &mut table.rows {
        row.mode = pagenor_doc::RowHeightMode::Exactly;
        row.height = 90.0;
    }
    table.cells[0].row_span = 2;
    let anchor = st.insert_table(st.len(), table);

    let cs = compose_story(&d, sid, &ComposeOptions::default());

    assert!(cs.is_overset());
    assert_eq!(cs.overset_at, Some(anchor));
    let ft = cs.frame(fid).unwrap();
    assert_eq!(ft.notes.len(), 1);
    assert!(ft.notes[0].rect.y0 - d.footnote_options.space_before < 180.0);
    assert!(cs.frames.iter().all(|f| f.tables.is_empty()), "the unplaced row group must remain overset");
}

#[test]
fn table_cell_footnotes_fit_inside_the_row() {
    let (mut d, sid, _) = doc_with("", Rect::new(0.0, 0.0, 200.0, 200.0), ParaAttrs::default());
    let mut table = pagenor_doc::Table::new(77, 1, 1, 0, 0, 180.0);
    let cell = &mut table.cells[0];
    cell.text.insert(0, "Cell reference.");
    cell.text.insert_note(5, "Synthetic cell footnote.", ParaFormat::default());
    d.story_mut(sid).unwrap().insert_table(0, table);

    let cs = compose_story(&d, sid, &ComposeOptions::default());

    let cell = &cs.frames[0].tables[0].cells[0];
    assert!(!cell.overset);
    let frame = &cell.text.frames[0];
    assert_eq!(frame.notes.len(), 1);
    let note = &frame.notes[0];
    assert!(cell.origin.y + note.rect.y1 <= cell.clip.y1 + 0.01, "cell footnote must remain within the row");
    assert!(frame.lines.iter().all(|l| l.baseline + l.descent <= note.rect.y0 - d.footnote_options.space_before + 0.01));
}

#[test]
fn selected_indic_marks_and_generated_labels() {
    let text = "కి ఖ";
    let (mut d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, 400.0, 100.0), ParaAttrs::default());
    let family = "Pagenor Selected Telugu Cluster";
    FontDb::global().add_font(pagenor_fonts::testing::font_mapping(family, &[('క', 'a'), ('ి', 'b'), ('ఖ', 'c'), (' ', ' ')]).unwrap());
    d.story_mut(sid).unwrap().format_chars(0..text.len(), |f| f.over.font_family = Some(family.into()));
    let c = compose_story(&d, sid, &ComposeOptions::default());
    let line = &c.frames[0].lines[0];
    let space = text.find(' ').unwrap();
    let chosen = selected_glyphs(line, 0, space);
    assert!(line.glyphs.iter().any(|g| g.byte < space && g.len == 0), "exercise a mark sharing its source cluster");
    assert_eq!(chosen, line.glyphs.iter().enumerate().filter(|(_, g)| g.visible && g.byte < space).map(|(i, _)| i).collect::<Vec<_>>());
    assert!(selected_glyphs(line, space, space).is_empty());
}

/// A click in a drop cap never puts the caret between its letter and a mark in a colour of its
/// own (a cluster of its own), as on the line.
#[test]
fn a_click_in_a_drop_cap_keeps_a_mark_with_its_letter() {
    let text = format!("A\u{301}{LOREM}");
    let (mut d, sid, _) = drop_doc(&text, drop_cap(3, 1));
    d.story_mut(sid).unwrap().format_chars(1..3, |f| f.over.fill = Some("C=100 M=0 Y=0 K=0".into()));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let l = all_lines(&cs)[0];
    let dc = l.drop_cap.unwrap();
    assert!(dc.end >= 3, "the mark is in the drop cap: {dc:?}");
    assert!(l.glyphs.iter().any(|g| g.byte == 1 && g.len > 0), "the mark is a cluster of its own");
    let y = (dc.rect.y0 + dc.rect.y1) / 2.0;
    let hits: Vec<usize> = (0..=40).filter_map(|i| hit(&cs, 0, Point::new(dc.rect.x0 + dc.rect.width() * f64::from(i) / 40.0, y))).collect();
    assert!(hits.contains(&0) && hits.contains(&3), "{hits:?}");
    assert!(!hits.contains(&1), "{hits:?}");
}

#[test]
fn a_feature_switch_keeps_kerning() {
    let (mut d, sid, _) = doc_with("AVAV", Rect::new(0.0, 0.0, 300.0, 100.0), ParaAttrs::default());
    let xs = |d: &Document| all_lines(&compose_story(d, sid, &ComposeOptions::default()))[0].glyphs.iter().map(|g| (g.x, g.adv)).collect::<Vec<_>>();
    let kerned = xs(&d);
    d.story_mut(sid).unwrap().format_chars(0..4, |f| f.over.kerning = Some(pagenor_doc::Kerning::None));
    assert_ne!(xs(&d), kerned, "the bundled font kerns A and V");
    d.story_mut(sid).unwrap().format_chars(0..4, |f| f.over.kerning = Some(pagenor_doc::Kerning::Metrics));
    assert_eq!(xs(&d), kerned);
    d.story_mut(sid).unwrap().format_chars(1..2, |f| f.over.ligatures = Some(false));
    assert_eq!(xs(&d), kerned);
}

#[test]
fn indic_pattern_wraps_keep_graphemes_whole_and_do_not_draw_latin_hyphens() {
    use pagenor_fonts::testing::font_with;
    use unicode_segmentation::UnicodeSegmentation;
    for (language, text) in [("Telugu", "విశ్వవిద్యాలయం విశ్వవిద్యాలయం"), ("Hindi", "विश्वविद्यालय विश्वविद्यालय")]
    {
        let chars: Vec<_> = text.chars().collect();
        let db = FontDb::with_font_dirs(vec![]);
        db.set_system_fallback(false);
        db.add_font(font_with("Pagenor Indic Patterns", &chars).unwrap());
        let (mut doc, sid, _) = doc_with(
            text,
            Rect::new(0.0, 0.0, 35.0, 700.0),
            ParaAttrs {
                hyphenate: Some(true),
                hyph_min_word: Some(2),
                hyph_after_first: Some(1),
                hyph_before_last: Some(1),
                hyph_last_word: Some(true),
                ..Default::default()
            },
        );
        doc.story_mut(sid).unwrap().format_chars(0..text.len(), |f| {
            f.over.font_family = Some("Pagenor Indic Patterns".into());
            f.over.language = Some(language.into());
        });
        let composed = compose_with_db(&doc, doc.story(sid).unwrap(), &frame_specs(&doc, sid), &ComposeOptions::default(), &db, StoryContext::Outer);
        let lines = all_lines(&composed);
        assert!(!composed.is_overset());
        assert!(lines.len() > 2, "{language}: {lines:?}");
        let boundaries: Vec<_> = text.grapheme_indices(true).map(|(i, _)| i).chain(std::iter::once(text.len())).collect();
        for line in lines {
            assert!(boundaries.contains(&line.range.start), "{language}: {:?}", line.range);
            assert!(boundaries.contains(&line.range.end), "{language}: {:?}", line.range);
            assert!(line.glyphs.iter().all(|g| g.rendered_char != '-' && g.rendered_char != '\u{2010}'));
        }
    }
}

/// A group's text wrap acts on other text, not on the text of a frame inside that group: a note
/// grouped with its artwork, the group set to Jump Object, keeps its lines (InDesign sets it as if
/// the group had no wrap). A frame outside the group still jumps the group.
#[test]
fn a_groups_wrap_does_not_push_the_text_of_a_frame_inside_it() {
    let mut d = Document::new(&NewDocument::default());
    let lid = d.default_layer();
    let rect = Rect::new(36.0, 100.0, 236.0, 160.0);
    let (fid, inside) = d.add_text_frame(SpreadRef::Doc(0), rect, lid, "A note in its group", ParaFormat::default()).unwrap();
    let (_, outside) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(36.0, 90.0, 236.0, 400.0), lid, "Other text", ParaFormat::default()).unwrap();
    let mut g = pagenor_doc::Item::new(ItemId(d.alloc()), lid, pagenor_doc::Shape::Group, pagenor_geom::PathData::default());
    g.wrap.mode = WrapMode::JumpObject;
    let sp = Arc::make_mut(&mut d.spreads[0]);
    let at = sp.items.iter().position(|it| it.id == fid).unwrap();
    g.content = pagenor_doc::Content::Group { items: vec![sp.items.remove(at)] };
    sp.items.push(Arc::new(g));
    let own = compose_story(&d, inside, &ComposeOptions::default());
    assert!(!own.is_overset() && own.frames[0].lines.len() == 1, "the note's own group pushed it out: {} lines", own.frames[0].lines.len());
    assert!((own.frames[0].lines[0].baseline - 100.0) < 20.0, "the note starts at the top of its frame");
    // The other frame starts above the group and overlaps it: its first line jumps below the group.
    let other = compose_story(&d, outside, &ComposeOptions::default());
    assert!(other.frames[0].lines[0].baseline > 160.0, "text outside the group still jumps it: {}", other.frames[0].lines[0].baseline);
}

/// The spaces before a forced line break take no room in the line, as the spaces a soft break
/// trims take none: a right-aligned "Total ⏎Eclipse" ends its first line on the `l` at the frame's
/// edge (InDesign sets it so; with the space counted the word stood a space short of the edge).
#[test]
fn spaces_before_a_forced_line_break_do_not_count_in_the_line() {
    let rect = Rect::new(0.0, 0.0, 200.0, 200.0);
    let end_of_first = |text: &str, composer| {
        let para = ParaAttrs { align: Some(Align::Right), composer: Some(composer), ..Default::default() };
        let (d, sid, _) = doc_with(text, rect, para);
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        let l = all_lines(&cs)[0];
        let last = l.glyphs.iter().rev().find(|g| g.visible && g.adv > 0.0 && !g.rendered_char.is_whitespace()).unwrap();
        last.x + last.adv
    };
    for composer in [pagenor_doc::Composer::Paragraph, pagenor_doc::Composer::SingleLine] {
        let plain = end_of_first("Total\u{2028}Eclipse", composer);
        let spaced = end_of_first("Total \u{2028}Eclipse", composer);
        assert!((plain - 200.0).abs() < 0.01, "{composer:?}: the line without a space ends at the edge: {plain}");
        assert!((spaced - plain).abs() < 0.01, "{composer:?}: the space before the break moved the line: {spaced} vs {plain}");
    }
}

/// A frame whose insets fill its height has a text area with no height, and no line fits in it,
/// with a fixed first baseline of 0 as with the other first baselines: the text is overset. A
/// line set there had its baseline on the top inset and its descenders below the frame.
#[test]
fn a_text_area_with_no_height_sets_no_line() {
    use pagenor_doc::FirstBaseline;
    for inset in [[299.0, 0.0, 2.0, 0.0], [270.0, 0.0, 30.0, 0.0], [0.0, 0.0, 310.0, 0.0]] {
        for kind in [FirstBaseline::Fixed, FirstBaseline::Ascent, FirstBaseline::Leading] {
            let (mut d, sid, fid) = doc_with("One", Rect::new(0.0, 0.0, 200.0, 300.0), ParaAttrs::default());
            let o = &mut d.item_mut(fid).unwrap().text_frame_mut().unwrap().options;
            o.inset = inset;
            o.first_baseline = kind;
            o.first_baseline_min = 0.0;
            assert_eq!(d.item(fid).unwrap().text_area().height(), 0.0, "{inset:?}");
            let cs = compose_story(&d, sid, &ComposeOptions::default());
            assert!(
                all_lines(&cs).is_empty(),
                "{inset:?} {kind:?}: {:?}",
                all_lines(&cs).iter().map(|l| (l.baseline, l.descent)).collect::<Vec<_>>()
            );
            assert_eq!(cs.overset_at, Some(0), "{inset:?} {kind:?}");
        }
    }
    // A text area 1 pt tall still holds the line at its top with a fixed first baseline of 0.
    let (mut d, sid, fid) = doc_with("One", Rect::new(0.0, 0.0, 200.0, 300.0), ParaAttrs::default());
    let o = &mut d.item_mut(fid).unwrap().text_frame_mut().unwrap().options;
    o.inset = [289.0, 0.0, 10.0, 0.0];
    o.first_baseline = FirstBaseline::Fixed;
    o.first_baseline_min = 0.0;
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let lines = all_lines(&cs);
    assert_eq!(lines.len(), 1);
    assert!((lines[0].baseline - 289.0).abs() < 1e-6, "baseline {}", lines[0].baseline);
    assert_eq!(cs.overset_at, None);
}

mod upstream3810;

#[test]
fn newly_added_font_invalidates_composition_without_editing_the_document() {
    let family = "Pagenor Compose Font Generation 3459";
    let (mut d, sid, fid) = doc_with("ABC", Rect::new(0.0, 0.0, 300.0, 200.0), ParaAttrs::default());
    d.story_mut(sid).unwrap().format_chars(0..3, |f| f.over.font_family = Some(family.into()));
    let original = d.clone();
    let cache = Cache::new();
    let before = cache.get(&d, sid, None);
    assert_ne!(before.frames[0].lines[0].glyphs[0].face.family, family);
    FontDb::global().add_font(pagenor_fonts::testing::font_with(family, &['A', 'B', 'C']).unwrap());
    let after = cache.get(&d, sid, None);
    assert!(!std::sync::Arc::ptr_eq(&before, &after));
    assert_eq!(after.frames[0].lines[0].glyphs[0].face.family, family);
    assert!(Cache::changed_frames(&before, &after).contains(&fid));
    assert_eq!(d, original);
}

#[test]
fn equal_layout_with_distinct_faces_damages_the_frame() {
    let (d, sid, fid) = doc_with("ABC", Rect::new(0.0, 0.0, 300.0, 200.0), ParaAttrs::default());
    let before = compose_story(&d, sid, &ComposeOptions::default());
    let mut after = before.clone();
    let db = FontDb::with_font_dirs(vec![]);
    db.add_font(pagenor_fonts::testing::font_with("Pagenor Face Identity 3459", &['A']).unwrap());
    let face = pagenor_fonts::FaceRef::of(&db.face("Pagenor Face Identity 3459", "Regular"));
    after.frames[0].lines[0].glyphs[0].face = face;
    assert_eq!(Cache::changed_frames(&before, &after), vec![fid]);
    assert!(Cache::changed_frames(&after, &after).is_empty());
}

#[test]
fn visual_wrap_outline_uses_the_resolved_composition_boundary() {
    let mut it =
        Item::new(ItemId(1), pagenor_doc::LayerId(1), pagenor_doc::Shape::Rectangle, pagenor_geom::shapes::rectangle(Rect::new(0., 0., 100., 50.)));
    it.wrap.mode = WrapMode::BoundingBox;
    it.wrap.offsets = [2., 4., 6., 8.];
    let parent = Affine::translate((30., 40.));
    let ex = exclusion(&it, parent, Affine::IDENTITY, false);
    let outline = wrap_outline(&it, parent);
    let b = outline.iter().flatten().fold(None::<Rect>, |r, p| Some(r.map_or(Rect::from_points(*p, *p), |r| r.union_pt(*p)))).unwrap();
    assert_eq!(b, ex.rect);
    it.wrap.mode = WrapMode::Contour;
    it.wrap.offsets = [4.; 4];
    let c = exclusion(&it, parent, Affine::IDENTITY, false).contour.unwrap();
    assert_eq!(c.offset, 4.0, "editor outline must not change composition clearance semantics");
    let outline = wrap_outline(&it, parent);
    assert!(!outline.is_empty());
    let bounds = outline.iter().flatten().fold(None::<Rect>, |r, p| Some(r.map_or(Rect::from_points(*p, *p), |r| r.union_pt(*p)))).unwrap();
    let expected = c.bounds();
    assert!(
        (bounds.x0 - expected.x0).abs() < 0.3
            && (bounds.x1 - expected.x1).abs() < 0.3
            && (bounds.y0 - expected.y0).abs() < 0.3
            && (bounds.y1 - expected.y1).abs() < 0.3
    );
    it.wrap.path = Some(pagenor_geom::shapes::rectangle(Rect::new(-8., -4., 108., 54.)));
    let resolved = exclusion(&it, parent, Affine::IDENTITY, false);
    assert_eq!(resolved.contour.as_ref().unwrap().offset, 0.0);
    let outline = wrap_outline(&it, parent);
    let bounds = outline.iter().flatten().fold(None::<Rect>, |r, p| Some(r.map_or(Rect::from_points(*p, *p), |r| r.union_pt(*p)))).unwrap();
    assert_eq!(bounds, resolved.rect, "custom boundary clearance must not be applied twice");
    it.wrap.mode = WrapMode::None;
    assert!(wrap_outline(&it, parent).is_empty());
}

/// A page number in a table cell of a frame on a document page shows that page's number, as the
/// frame's own text does. The cell took its page only from a story composed for a page (a parent
/// item), so a footer table on a document page (an overridden parent item) showed `#` (#3730).
#[test]
fn a_page_number_in_a_table_cell_shows_the_page_of_its_frame() {
    let (mut d, sid, _) = doc_with("", Rect::new(0.0, 0.0, 300.0, 100.0), ParaAttrs::default());
    d.sections[0].start_number = Some(7);
    let mut table = pagenor_doc::Table::new(1, 1, 1, 0, 0, 100.0);
    table.cells[0] = pagenor_doc::Cell::with_text(&story::PAGE_NUMBER.to_string(), ParaFormat::default());
    d.story_mut(sid).unwrap().insert_table(0, table);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    let cell = cs.frames[0].tables.first().and_then(|t| t.cells.first()).expect("the table is placed");
    let shown: String =
        cell.text.frames.iter().flat_map(|f| &f.lines).flat_map(|l| &l.glyphs).filter(|g| g.visible).map(|g| g.rendered_char).collect();
    assert_eq!(shown, d.page_name(0));
}

/// A table set on in a frame on another page shows that page's number in its cells: when the
/// whole table moves on, and in the rows and repeated header of a table that breaks across the
/// pages. The cells were composed only for the frame the table starts in (#3730 review).
#[test]
fn a_page_number_in_a_table_cell_follows_the_page_its_row_is_set_on() {
    let marker = story::PAGE_NUMBER.to_string();
    let compose_in = |first_height: f64| {
        let (mut d, sid, _) = doc_with("", Rect::new(36.0, 36.0, 156.0, 36.0 + first_height), ParaAttrs::default());
        let mut table = pagenor_doc::Table::new(1, 6, 1, 1, 0, 100.0);
        for cell in &mut table.cells {
            *cell = pagenor_doc::Cell::with_text(&marker, ParaFormat::default());
        }
        d.story_mut(sid).unwrap().insert_table(0, table);
        let mut specs = frame_specs(&d, sid);
        specs[0].page_name = Some("9".into());
        let mut next = specs[0].clone();
        next.id = ItemId(1 << 40);
        next.area = Rect::new(36.0, 36.0, 156.0, 756.0);
        next.page_name = Some("10".into());
        specs.push(next);
        compose(&d, d.story(sid).unwrap(), &specs, &ComposeOptions::default())
    };
    // (shown text, repeated header) of each cell set in frame `fi`.
    let cells = |cs: &ComposedStory, fi: usize| -> Vec<(String, bool)> {
        cs.frames[fi]
            .tables
            .iter()
            .flat_map(|t| &t.cells)
            .map(|c| {
                let shown =
                    c.text.frames.iter().flat_map(|f| &f.lines).flat_map(|l| &l.glyphs).filter(|g| g.visible).map(|g| g.rendered_char).collect();
                (shown, c.repeated)
            })
            .collect()
    };
    // A frame too short for the header and a row: the table moves on whole.
    let moved = compose_in(10.0);
    assert!(cells(&moved, 0).is_empty());
    let on = cells(&moved, 1);
    assert_eq!(on.len(), 7, "{on:?}");
    assert!(on.iter().all(|(s, _)| s == "10"), "{on:?}");
    // A frame for the header and a row or two: the table breaks, and its header repeats.
    let split = compose_in(70.0);
    let (first, second) = (cells(&split, 0), cells(&split, 1));
    assert!(first.len() >= 2 && second.len() >= 2, "{first:?} {second:?}");
    assert!(first.iter().all(|(s, _)| s == "9"), "{first:?}");
    assert!(second.iter().all(|(s, _)| s == "10"), "{second:?}");
    assert!(second.iter().any(|(_, repeated)| *repeated), "the header repeats: {second:?}");
}

/// A table that moves on to a frame on the other side of the spread sets its page-showing cells
/// for that side, also where the two frames' pages are otherwise alike: a page number aligned
/// towards the spine sits right on a left page and left on a right page.
#[test]
fn a_page_number_in_a_table_cell_follows_the_side_its_table_moves_to() {
    let (mut d, sid, _) = doc_with("", Rect::new(36.0, 36.0, 156.0, 46.0), ParaAttrs::default());
    let mut table = pagenor_doc::Table::new(1, 1, 1, 0, 0, 100.0);
    let para = ParaFormat { para: ParaAttrs { align: Some(Align::TowardsSpine), ..Default::default() }, ..Default::default() };
    table.cells[0] = pagenor_doc::Cell::with_text(&story::PAGE_NUMBER.to_string(), para);
    table.cells[0].insets = [0.0; 4];
    d.story_mut(sid).unwrap().insert_table(0, table);
    let mut specs = frame_specs(&d, sid);
    specs[0].left_page = true;
    let mut next = specs[0].clone();
    next.id = ItemId(1 << 40);
    next.area = Rect::new(36.0, 36.0, 156.0, 756.0);
    next.left_page = false;
    assert_eq!((next.page, &next.page_name, &next.section_marker), (specs[0].page, &specs[0].page_name, &specs[0].section_marker));
    specs.push(next);
    let cs = compose(&d, d.story(sid).unwrap(), &specs, &ComposeOptions::default());
    let cell = cs.frames[1].tables.first().and_then(|t| t.cells.first()).expect("the table moves on to the right page");
    let x = all_lines(&cell.text).iter().flat_map(|l| &l.glyphs).find(|g| g.visible).map(|g| g.x);
    assert!(x.is_some_and(|x| x < 1.0), "flush left, towards the spine of a right page: {x:?}");
}

/// A cell paragraph that starts on the next odd or even page stays in its cell on a page of the
/// other parity: the cell has no other frame to move on to. Its page number still shows its page.
#[test]
fn a_cell_paragraph_starting_on_the_next_odd_or_even_page_stays_in_its_cell() {
    use pagenor_doc::StartParagraph;
    for (page, start) in [(0, StartParagraph::NextEvenPage), (1, StartParagraph::NextOddPage)] {
        let mut d = Document::new(&NewDocument { pages: 2, facing_pages: false, ..Default::default() });
        let lid = d.default_layer();
        let (_, sid) = d.add_text_frame(SpreadRef::Doc(page), Rect::new(36.0, 36.0, 300.0, 300.0), lid, "", ParaFormat::default()).unwrap();
        let mut table = pagenor_doc::Table::new(1, 1, 1, 0, 0, 200.0);
        let para = ParaFormat { para: ParaAttrs { start_paragraph: Some(start), ..Default::default() }, ..Default::default() };
        table.cells[0] = pagenor_doc::Cell::with_text(&format!("Visible {}", story::PAGE_NUMBER), para);
        d.story_mut(sid).unwrap().insert_table(0, table);
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        let cell = cs.frames[0].tables.first().and_then(|t| t.cells.first()).expect("the table is placed");
        let shown: String = all_lines(&cell.text).iter().flat_map(|l| &l.glyphs).filter(|g| g.visible).map(|g| g.rendered_char).collect();
        assert_eq!(shown, format!("Visible {}", page + 1), "{start:?} on page {}", page + 1);
    }
}

/// A page number in the footnote of a table cell follows the table to the page it is set on, as
/// the cell's own text does.
#[test]
fn a_page_number_in_a_cell_footnote_follows_the_table_to_its_page() {
    let (mut d, sid, _) = doc_with("", Rect::new(36.0, 36.0, 156.0, 46.0), ParaAttrs::default());
    let mut table = pagenor_doc::Table::new(1, 1, 1, 0, 0, 100.0);
    table.cells[0] = pagenor_doc::Cell::with_text("x", ParaFormat::default());
    table.cells[0].text.insert_note(1, &story::PAGE_NUMBER.to_string(), ParaFormat::default());
    d.story_mut(sid).unwrap().insert_table(0, table);
    let mut specs = frame_specs(&d, sid);
    specs[0].page_name = Some("9".into());
    let mut next = specs[0].clone();
    next.id = ItemId(1 << 40);
    next.area = Rect::new(36.0, 36.0, 156.0, 756.0);
    next.page_name = Some("10".into());
    specs.push(next);
    let cs = compose(&d, d.story(sid).unwrap(), &specs, &ComposeOptions::default());
    let cell = cs.frames[1].tables.first().and_then(|t| t.cells.first()).expect("the table moves on to page 10");
    let note = cell.text.frames.iter().flat_map(|f| &f.notes).next().expect("the cell's footnote is set");
    let shown: String =
        note.text.frames.iter().flat_map(|f| &f.lines).flat_map(|l| &l.glyphs).filter(|g| g.visible).map(|g| g.rendered_char).collect();
    // The footnote's number, then the page.
    assert_eq!(shown, format!("{}10", note.label), "{shown}");
}

#[test]
fn default_numbering_continues_past_nonlist_paragraphs_and_tables() {
    let (mut d, sid, _) = doc_with("One\nNarrative\nTwo", Rect::new(0., 0., 300., 700.), ParaAttrs::default());
    let st = d.story_mut(sid).unwrap();
    st.paras[0].para.list_type = Some(pagenor_doc::ListType::Numbers);
    st.paras[2].para.list_type = Some(pagenor_doc::ListType::Numbers);
    st.insert_table(4, pagenor_doc::Table::new(77, 1, 1, 0, 0, 100.));
    let labels = d.story_labels(d.story(sid).unwrap());
    assert_eq!(labels.iter().flatten().map(|s| s.trim()).collect::<Vec<_>>(), ["1.", "2."]);
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.is_overset());
    let last = d.story(sid).unwrap().paras.len() - 1;
    d.story_mut(sid).unwrap().paras[last].para.start_at = Some(Some(7));
    assert_eq!(d.paragraph_label(d.story(sid).unwrap(), last).unwrap().trim(), "7.");
}

#[test]
fn named_list_labels_match_composition_across_deleted_empty_and_table_paragraphs() {
    let (mut doc, sid, _) = doc_with("One\nGone\n\nTwo\nThree", Rect::new(0., 0., 300., 700.), ParaAttrs::default());
    doc.settings.lists.push(pagenor_doc::NumberedList { name: "Shared".into(), continue_across_stories: true });
    let st = doc.story_mut(sid).unwrap();
    let at = st.text.find("Three").unwrap();
    st.insert_table(at, pagenor_doc::Table::new(77, 1, 1, 0, 0, 100.));
    for p in &mut st.paras {
        p.para.list_type = Some(pagenor_doc::ListType::Numbers);
        p.para.list_name = Some("Shared".into());
    }
    let gone = st.text.find("Gone").unwrap();
    st.format_chars(gone..gone + 5, |f| f.over.change = Some(pagenor_doc::ChangeMark::Deleted));
    let labels = doc.story_labels(doc.story(sid).unwrap());
    assert_eq!(labels.iter().flatten().map(|s| s.trim()).collect::<Vec<_>>(), ["1.", "2.", "4."]);
    let cs = compose_story(&doc, sid, &ComposeOptions::default());
    assert!(!cs.is_overset());
    assert_eq!(list_labels(&cs, LABEL_CHARS).into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>(), ["1.", "2.", "4."]);
    for (i, label) in labels.into_iter().enumerate() {
        assert_eq!(doc.paragraph_label(doc.story(sid).unwrap(), i), label);
    }
}

#[test]
fn small_round_frame_holds_a_short_number_without_admitting_wrap_slivers() {
    let (mut d, sid, fid) = doc_with("1", Rect::new(0., 0., 28., 28.), ParaAttrs::default());
    let it = d.item_mut(fid).unwrap();
    it.shape = pagenor_doc::Shape::Oval;
    it.path = pagenor_geom::shapes::ellipse(Rect::new(0., 0., 28., 28.));
    d.story_mut(sid).unwrap().format_chars(0..1, |f| f.over.size = Some(18.0));
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    assert!(!cs.is_overset(), "a one-digit paragraph fits the round frame");
    assert_eq!(cs.line_count(), 1);
    let mut specs = frame_specs(&d, sid);
    let frame = &mut specs[0];
    frame.outline = None;
    frame.area = Rect::new(0., 0., 100., 100.);
    frame.exclusions.push(Exclusion {
        rect: Rect::new(15., 0., 100., 100.),
        mode: WrapMode::BoundingBox,
        side: WrapSide::BothSides,
        contour: None,
        after: None,
    });
    assert!(
        compose(&d, d.story(sid).unwrap(), &specs, &ComposeOptions::default()).is_overset(),
        "a short number does not relax a wrap-created sliver"
    );
}

#[test]
fn overly_complex_shaped_frame_refuses_text_instead_of_using_its_bounding_box() {
    let (mut doc, sid, fid) = doc_with("X", Rect::new(0., 0., 100., 100.), ParaAttrs::default());
    let item = doc.item_mut(fid).unwrap();
    item.shape = pagenor_doc::Shape::Oval;
    let ellipse = pagenor_geom::shapes::ellipse(Rect::new(0., 0., 100., 100.));
    item.path.subpaths = vec![ellipse.subpaths[0].clone(); 8193];
    let specs = frame_specs(&doc, sid);
    assert!(specs[0].outline.as_ref().unwrap().rings.is_empty());
    assert!(compose(&doc, doc.story(sid).unwrap(), &specs, &ComposeOptions::default()).is_overset());
}

#[test]
fn world_ready_indic_tracking_and_emergency_breaks_preserve_syllables() {
    use pagenor_fonts::testing::font_with;
    use unicode_segmentation::UnicodeSegmentation;
    for (language, text) in [
        ("Hindi", "क्षिक्षि"),
        ("Telugu", "క్షిక్షి"),
        ("Kannada", "ಕ್ಷಿಕ್ಷಿ"),
        ("Tamil", "கிகி"),
        ("Malayalam", "ക്ഷിക്ഷി"),
        ("Bengali", "ক্ষিক্ষি"),
        ("Gujarati", "ક્ષિક્ષિ"),
        ("Punjabi", "ਕਿਕਿ"),
        ("Odia", "କ୍ଷିକ୍ଷି"),
    ] {
        let db = FontDb::with_font_dirs(vec![]);
        db.set_system_fallback(false);
        db.add_font(font_with("Nor Indic", &text.chars().collect::<Vec<_>>()).unwrap());
        for composer in [pagenor_doc::Composer::WorldReady, pagenor_doc::Composer::WorldReadySingleLine] {
            let (mut doc, sid, _) = doc_with(
                text,
                Rect::new(0.0, 0.0, 18.0, 700.0),
                ParaAttrs { composer: Some(composer), hyphenate: Some(false), letter_space_desired: Some(0.2), ..Default::default() },
            );
            doc.story_mut(sid).unwrap().format_chars(0..text.len(), |f| {
                f.over.font_family = Some("Nor Indic".into());
                f.over.language = Some(language.into());
                f.over.tracking = Some(200.0);
            });
            let composed =
                compose_with_db(&doc, doc.story(sid).unwrap(), &frame_specs(&doc, sid), &ComposeOptions::default(), &db, StoryContext::Outer);
            let boundaries: Vec<_> = text.grapheme_indices(true).map(|(i, _)| i).chain(std::iter::once(text.len())).collect();
            assert!(!composed.is_overset(), "{language} {composer:?}");
            for line in all_lines(&composed) {
                assert!(boundaries.contains(&line.range.start) && boundaries.contains(&line.range.end), "{language} {composer:?}: {:?}", line.range);
            }
        }
    }
}

#[test]
fn indic_tracking_and_desired_letter_spacing_are_applied_once_per_editing_grapheme() {
    use pagenor_fonts::testing::font_with;
    let text = "क्षिक्षि";
    let db = FontDb::with_font_dirs(vec![]);
    db.set_system_fallback(false);
    db.add_font(font_with("Nor Spacing", &text.chars().collect::<Vec<_>>()).unwrap());
    let compose = |tracking, spacing| {
        let (mut doc, sid, _) = doc_with(
            text,
            Rect::new(0.0, 0.0, 400.0, 700.0),
            ParaAttrs { composer: Some(pagenor_doc::Composer::WorldReady), letter_space_desired: Some(spacing), ..Default::default() },
        );
        doc.story_mut(sid).unwrap().format_chars(0..text.len(), |f| {
            f.over.font_family = Some("Nor Spacing".into());
            f.over.tracking = Some(tracking);
        });
        compose_with_db(&doc, doc.story(sid).unwrap(), &frame_specs(&doc, sid), &ComposeOptions::default(), &db, StoryContext::Outer)
    };
    let plain = compose(0.0, 0.0);
    let tracked = compose(200.0, 0.0);
    let spaced = compose(0.0, 0.2);
    let a = all_lines(&plain)[0];
    let b = all_lines(&tracked)[0];
    let c = all_lines(&spaced)[0];
    assert!((b.end_x - a.end_x - 4.8).abs() < 1e-6, "two 12pt syllables get 2.4pt tracking each");
    assert!(c.end_x > a.end_x);
    for byte in [0, "क्षि".len()] {
        let source: Vec<_> = a.glyphs.iter().filter(|g| (byte..byte + "क्षि".len()).contains(&g.byte)).collect();
        let shifted: Vec<_> = c.glyphs.iter().filter(|g| (byte..byte + "क्षि".len()).contains(&g.byte)).collect();
        for (a, b) in source.iter().zip(&shifted) {
            assert!(((a.x - source[0].x) - (b.x - shifted[0].x)).abs() < 1e-6);
        }
    }
}

#[test]
fn indic_mouse_hits_never_enter_a_conjunct_subcluster() {
    use pagenor_fonts::testing::font_with;
    let text = "क्षिक्षि";
    let db = FontDb::with_font_dirs(vec![]);
    db.set_system_fallback(false);
    db.add_font(font_with("Nor Hit", &text.chars().collect::<Vec<_>>()).unwrap());
    let (mut doc, sid, _) =
        doc_with(text, Rect::new(0.0, 0.0, 400.0, 700.0), ParaAttrs { composer: Some(pagenor_doc::Composer::WorldReady), ..Default::default() });
    doc.story_mut(sid).unwrap().format_chars(0..text.len(), |f| f.over.font_family = Some("Nor Hit".into()));
    let cs = compose_with_db(&doc, doc.story(sid).unwrap(), &frame_specs(&doc, sid), &ComposeOptions::default(), &db, StoryContext::Outer);
    let line = all_lines(&cs)[0];
    for step in 0..200 {
        let p = Point::new(line.x0 + (line.end_x - line.x0) * step as f64 / 199.0, line.baseline);
        assert!([0, "क्षि".len(), text.len()].contains(&hit(&cs, 0, p).unwrap()));
        assert!([0, "क्षि".len()].contains(&hit_char(&cs, 0, p).unwrap()));
    }
}

/// A justified line holding one long word is spread between whole syllables, never inside one.
#[test]
fn single_word_justification_keeps_indic_syllables_whole() {
    use pagenor_fonts::testing::font_with;
    use unicode_segmentation::UnicodeSegmentation;
    for word in ["ప్రడుక్షి", "क्षिप्रकु"] {
        let text = format!("{word} {word} {word}");
        let db = FontDb::with_font_dirs(vec![]);
        db.set_system_fallback(false);
        db.add_font(font_with("Nor Single", &text.chars().collect::<Vec<_>>()).unwrap());
        let compose = |text: &str, width, align| {
            let (mut doc, sid, _) =
                doc_with(text, Rect::new(0.0, 0.0, width, 700.0), ParaAttrs { align: Some(align), hyphenate: Some(false), ..Default::default() });
            doc.story_mut(sid).unwrap().format_chars(0..text.len(), |f| f.over.font_family = Some("Nor Single".into()));
            compose_with_db(&doc, doc.story(sid).unwrap(), &frame_specs(&doc, sid), &ComposeOptions::default(), &db, StoryContext::Outer)
        };
        let alone = compose(word, 700.0, Align::Left);
        let width = (all_lines(&alone)[0].end_x - all_lines(&alone)[0].x0) * 1.4;
        let (left, wide) = (compose(&text, width, Align::Left), compose(&text, width, Align::LeftJustified));
        let (a, b) = (all_lines(&left)[0], all_lines(&wide)[0]);
        assert!(a.range.end <= word.len() + 1 && a.range == b.range, "one word on the line: {:?}", b.range);
        let xs =
            |l: &Line, at: usize, s: &str| -> Vec<f64> { l.glyphs.iter().filter(|g| (at..at + s.len()).contains(&g.byte)).map(|g| g.x).collect() };
        for (at, s) in word.grapheme_indices(true) {
            let (p, q) = (xs(a, at, s), xs(b, at, s));
            assert!(p.len() > 1 && p.len() == q.len(), "{s} has several glyphs");
            assert!(at == 0 || q[0] > p[0] + 1.0, "{s} moves with the spread");
            for (p1, q1) in p.iter().zip(&q) {
                assert!(((p1 - p[0]) - (q1 - q[0])).abs() < 1e-6, "{s} stays whole");
            }
        }
    }
}

/// A word wider than the column never leaves an empty line beside it, whatever follows it. Empty
/// lines the text asks for stay.
#[test]
fn words_wider_than_the_column_leave_no_blank_lines() {
    for (text, wanted) in [
        ("extraordinarily internationalisation", 0),
        ("a be internationalisation extraordinarily to it at end now", 0),
        ("so internationalisation\u{2028}extraordinarily so on\u{2028}it is", 0),
        ("so internationalisation  \u{2028}extraordinarily to \u{2028}it is", 0),
        ("internationalisation\u{2028}\u{2028}extraordinarily \u{2028} \u{2028}it is", 2),
    ] {
        for align in [Align::Left, Align::Center, Align::Right, Align::LeftJustified, Align::FullyJustified] {
            for width in (12..160).step_by(4) {
                let (doc, sid, _) = doc_with(
                    text,
                    Rect::new(0.0, 0.0, f64::from(width), 5000.0),
                    ParaAttrs { align: Some(align), hyphenate: Some(false), ..Default::default() },
                );
                let c = compose_story(&doc, sid, &ComposeOptions::default());
                let lines: Vec<&str> = all_lines(&c).iter().map(|l| &text[l.range.clone()]).collect();
                let blank = lines.iter().filter(|l| l.trim().is_empty()).count();
                assert_eq!(blank, wanted, "{align:?} {width}: {lines:?}");
            }
        }
    }
}

/// A space in front of a forced line break is not drawn, so it never pushes its word apart.
#[test]
fn space_before_a_forced_break_takes_no_room() {
    for align in [Align::Left, Align::LeftJustified] {
        for width in (40..160).step_by(2) {
            let ends = |text: &str| -> Vec<String> {
                let (doc, sid, _) =
                    doc_with(text, Rect::new(0.0, 0.0, f64::from(width), 5000.0), ParaAttrs { align: Some(align), ..Default::default() });
                let c = compose_story(&doc, sid, &ComposeOptions::default());
                all_lines(&c).iter().map(|l| text[l.range.clone()].trim().to_owned()).collect()
            };
            assert_eq!(ends("so internationalisation \u{2028}it is"), ends("so internationalisation\u{2028}it is"), "{align:?} {width}");
        }
    }
}
