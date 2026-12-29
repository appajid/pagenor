//! Paragraph → styled, positioned glyphs (before line breaking).

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use unicode_segmentation::UnicodeSegmentation;

use pagenor_doc::{Capitalization, CharProps, Kerning, Leading, Position, Story, Styles, story};
use pagenor_fonts::{FaceRef, Feature, FontFace, ScopedFonts, ShapedGlyph, feature};

use crate::RunStyle;

/// One glyph with every character attribute applied, in points.
#[derive(Clone, Debug)]
pub struct Glyph {
    pub face: FaceRef,
    pub gid: u32,
    /// Story byte offset of the cluster and its byte length (0 for generated glyphs).
    pub byte: usize,
    pub len: usize,
    /// First source character of the cluster (special characters keep their code).
    pub ch: char,
    /// What a generated glyph (page number, list label) reads as in exported text, since its
    /// `byte..byte + len` holds a marker or nothing: the cluster's text on its first glyph, empty
    /// on the others. `None` for story text, which reads as its source bytes.
    pub generated_text: Option<Box<str>>,
    pub list_label: bool,
    /// Advance in points (tracking and horizontal scale applied).
    pub adv: f64,
    pub dx: f64,
    pub dy: f64,
    /// Font units → points (incl. horizontal / vertical scale).
    pub sx: f64,
    pub sy: f64,
    /// Baseline shift (positive = up), including super/subscript.
    pub shift: f64,
    pub ascent: f64,
    /// The font's typographic ascender, scaled like `ascent`: the Ascent first baseline offset.
    pub typo_ascent: f64,
    pub descent: f64,
    /// The leading this character asks for (absolute, or auto = size × auto %).
    pub leading: f64,
    /// Cap height and x height, scaled like `ascent`: the Cap Height and x Height first baseline
    /// offsets.
    pub cap: f64,
    pub xh: f64,
    pub size: f64,
    /// Index into the composed story's [`RunStyle`] table.
    pub style: u32,
    /// Unbreakable (No Break).
    pub no_break: bool,
    /// A whole editing grapheme ends here; never space or emergency-wrap inside it.
    pub editing_boundary_after: bool,
    /// Source offset at this editing-syllable end, independent of glyph byte ownership.
    pub caret_end: Option<usize>,
    pub locked_advance: bool,
    /// Tate-chu-yoko in a vertical frame: [centre of the group's em along the line from `x`,
    /// this glyph's left edge across the line from that centre, the em] (see [`collapse_tcy`]).
    pub tcy: Option<[f64; 3]>,
    pub tcy_offset: [f64; 2],
    /// Width of a word space (U+0020) in this glyph's font, size and horizontal scale: the unit of
    /// word and letter spacing in justification.
    pub space: f64,
    /// Resolved CJK boundary constraint, independent of glyph outlines.
    pub break_after: Option<bool>,
    pub cjk_hang: f64,
    pub moji: crate::mojikumi::Metrics,
    pub ideographic_space_elastic: bool,
    pub character_alignment: pagenor_doc::cjk::CharacterAlignment,
    pub leading_model: pagenor_doc::cjk::LeadingModel,
    pub character_direction: pagenor_doc::arabic::CharacterDirection,
    pub display_char: char,
    /// Actual shaped character, including generated labels, for glyph diagnostics.
    pub rendered_char: char,
    pub bidi_offset: usize,
    pub bidi_end: usize,
    pub allow_kashidas: bool,
    pub safe_tatweel_before: bool,
    pub shaping_rtl: bool,
    /// The character's language as a BCP 47 tag ([`pagenor_doc::language_tag`]).
    pub lang: Option<&'static str>,
    /// Upright in a vertical frame: shaped top to bottom (`adv` is its vertical advance) and hung
    /// from its vertical origin on the line's centre (see [`crate::PlacedGlyph::vertical_xf`]).
    pub upright: bool,
}

impl Glyph {
    pub fn is_space(&self) -> bool {
        matches!(self.ch, ' ' | '\u{2002}'..='\u{200A}') || (self.ch == '\u{3000}' && self.ideographic_space_elastic)
    }
    /// A space whose width justification and word spacing vary: U+0020, the nonbreaking space
    /// U+00A0 and an elastic ideographic space. Fixed-width spaces (U+2002–U+200A, U+202F) get no
    /// word-space stretch or shrink.
    pub fn is_word_space(&self) -> bool {
        matches!(self.ch, ' ' | NBSP) || (self.ch == '\u{3000}' && self.ideographic_space_elastic)
    }
    /// A space that justification treats as a word space rather than a letter: [`Self::is_space`]
    /// plus U+00A0, which is never a break opportunity.
    pub fn is_justify_space(&self) -> bool {
        self.is_space() || self.ch == NBSP
    }
    pub fn is_letter(&self) -> bool {
        self.ch.is_alphabetic() || matches!(self.ch, '\'' | '’')
    }
}

pub const SOFT_HYPHEN: char = '\u{AD}';
pub const NBSP: char = '\u{A0}';

/// Shaped paragraph.
pub struct ShapedPara {
    pub glyphs: Vec<Glyph>,
    /// Byte range of the paragraph text (without its `\n`).
    pub range: std::ops::Range<usize>,
}

/// A resolved piece of a paragraph: one character format (and overlay) over `range`.
struct Piece {
    range: std::ops::Range<usize>,
    props: CharProps,
    style: u32,
    /// Shaping settings for the style (a missing font turns glyph fallback on).
    env: TypeEnv,
    /// Hidden conditional text or tracked deletions: laid out as zero-width place-holders.
    hidden: bool,
}

/// Byte-to-style mapping for a run shaped across paint changes.
struct StyleRuns<'a> {
    styles: &'a [(usize, u32)],
    switches: &'a [(std::ops::Range<usize>, Feature)],
    cluster_chars: bool,
    boundaries: &'a [usize],
}
impl<'a> StyleRuns<'a> {
    fn of(styles: &'a [(usize, u32)], boundaries: &'a [usize]) -> Self {
        Self { styles, switches: &[], cluster_chars: false, boundaries }
    }
    fn at(&self, byte: usize) -> u32 {
        let k = self.styles.partition_point(|&(start, _)| start <= byte);
        self.styles.get(k.saturating_sub(1)).map_or(0, |&(_, s)| s)
    }
}

/// The attributes that decide how text is shaped: `p` with everything that only paints the
/// glyphs (colour, stroke, underline and strikethrough, skew, markers) reset, so two pieces with
/// equal keys can be shaped as one. Attributes not listed here keep pieces apart.
fn shaping_key(p: &CharProps) -> CharProps {
    let d = CharProps::default();
    CharProps {
        skew: d.skew,
        fill: d.fill,
        fill_tint: d.fill_tint,
        stroke: d.stroke,
        stroke_tint: d.stroke_tint,
        stroke_weight: d.stroke_weight,
        underline: d.underline,
        strikethrough: d.strikethrough,
        underline_weight: d.underline_weight,
        underline_offset: d.underline_offset,
        underline_color: d.underline_color,
        underline_tint: d.underline_tint,
        strikethrough_weight: d.strikethrough_weight,
        strikethrough_offset: d.strikethrough_offset,
        strikethrough_color: d.strikethrough_color,
        strikethrough_tint: d.strikethrough_tint,
        ruby: d.ruby,
        kenten: d.kenten,
        conditions: d.conditions,
        change: d.change,
        xml_tag: d.xml_tag,
        ligatures: d.ligatures,
        // Horizontal Kana also picks the vertical kana of upright text: it keeps pieces apart.
        otf_features: if pagenor_doc::otf::is_on(&p.otf_features, "hkna") { vec!["hkna".into()] } else { d.otf_features },
        ..p.clone()
    }
}

/// Context for substitutions (page number markers).
#[derive(Clone, Debug, Default)]
pub struct SubstCtx {
    pub page_name: Option<String>,
    /// The section marker text of the page being composed (`None` on parent pages: "Section").
    pub section_marker: Option<String>,
    /// Text variable values by index (on the page being composed).
    pub vars: Arc<Vec<String>>,
    /// Footnote reference labels by story byte of the reference character.
    pub notes: HashMap<usize, String>,
    /// Footnote reference formatting: position and character style (`None` = the text's).
    pub note_position: pagenor_doc::Position,
    pub note_style: Option<String>,
    /// Cross-reference texts by story byte of the cross-reference mark.
    pub xrefs: HashMap<usize, String>,
    /// Anchored objects by story byte of their mark.
    pub objects: HashMap<usize, ObjectSpec>,
    /// Conditions currently hidden (conditional text with only these isn't shown).
    pub hidden_conditions: Vec<String>,
    /// Set in a Vertical Type frame: upright runs are shaped top to bottom (vertical forms and
    /// metrics), the rest horizontally to be turned as a whole.
    pub vertical: bool,
}

/// The stand-in character of hidden conditional text: no width, no break, not drawn.
pub const HIDDEN: char = '\u{2060}';

/// Size and placement of an anchored object for line layout.
#[derive(Clone, Copy, Debug, Default)]
pub struct ObjectSpec {
    pub index: usize,
    pub w: f64,
    pub h: f64,
    /// Inline: raise above the baseline. Above line: None.
    pub y_offset: Option<f64>,
    /// Above line: space before + after.
    pub space: f64,
    /// Custom position: takes no space in the text.
    pub custom: bool,
}

pub(crate) struct StyleTable<'a> {
    pub styles: &'a mut Vec<RunStyle>,
    /// Font availability by family (looked up once per composition).
    pub missing: &'a mut HashMap<String, bool>,
}

impl StyleTable<'_> {
    fn intern(&mut self, db: &ScopedFonts<'_>, p: &CharProps) -> u32 {
        let rs = RunStyle {
            font_family: p.font_family.clone(),
            font_style: p.font_style.clone(),
            fill: p.fill.clone(),
            fill_tint: p.fill_tint,
            stroke: p.stroke.clone(),
            stroke_tint: p.stroke_tint,
            stroke_weight: p.stroke_weight,
            underline: p.underline,
            strikethrough: p.strikethrough,
            underline_rule: crate::Rule {
                offset: p.underline_offset.unwrap_or(p.size * 0.12),
                weight: p.underline_weight.unwrap_or(p.size / 14.0),
                color: if p.underline_color.is_empty() { p.fill.clone() } else { p.underline_color.clone() },
                tint: if p.underline_color.is_empty() { p.fill_tint } else { p.underline_tint },
            },
            strike_rule: crate::Rule {
                offset: -p.strikethrough_offset.unwrap_or(p.size * 0.3),
                weight: p.strikethrough_weight.unwrap_or(p.size / 14.0),
                color: if p.strikethrough_color.is_empty() { p.fill.clone() } else { p.strikethrough_color.clone() },
                tint: if p.strikethrough_color.is_empty() { p.fill_tint } else { p.strikethrough_tint },
            },
            skew: p.skew,
            size: p.size,
            missing_font: *self.missing.entry(p.font_family.clone()).or_insert_with(|| !p.font_family.is_empty() && !db.has_family(&p.font_family)),
            custom_tracking: p.tracking.abs() > 1e-9 || matches!(p.kerning, pagenor_doc::Kerning::Manual(_)),
            condition: p.conditions.first().cloned(),
            inserted: p.change == pagenor_doc::ChangeMark::Inserted,
            xml_tag: (!p.xml_tag.is_empty()).then(|| p.xml_tag.clone()),
            ruby: (!p.ruby.is_empty()).then(|| p.ruby.clone()),
            kenten: p.kenten,
            kenten_character: p.kenten_character.clone(),
        };
        if let Some(i) = self.styles.iter().rposition(|s| *s == rs) {
            return i as u32;
        }
        self.styles.push(rs);
        (self.styles.len() - 1) as u32
    }

    /// `env` for text in run style `style`: a missing font's substitute draws the characters it
    /// lacks from fallback fonts whatever the document's setting.
    fn env_for(&self, env: TypeEnv, style: u32) -> TypeEnv {
        let missing = self.styles.get(style as usize).is_some_and(|s| s.missing_font);
        TypeEnv { glyph_fallback: env.glyph_fallback || missing, ..env }
    }
}

pub(crate) struct StyledSegment<'run, 'overlay> {
    pub(crate) range: std::ops::Range<usize>,
    pub(crate) overlays: Vec<&'overlay str>,
    pub(crate) format: &'run pagenor_doc::CharFormat,
}

/// Boundary sweep shared by shaping and the condition-consumer check. Covering
/// styles stay in application order; a later style replaces only attributes it sets.
fn overlay_bands(overlays: &[(std::ops::Range<usize>, String)]) -> Vec<(usize, Vec<usize>)> {
    let mut events = Vec::with_capacity(overlays.len().saturating_mul(2));
    for (i, (range, _)) in overlays.iter().enumerate().filter(|(_, (r, _))| !r.is_empty()) {
        events.push((range.start, true, i));
        events.push((range.end, false, i));
    }
    events.sort_unstable();
    let mut active = std::collections::BTreeSet::new();
    let mut bands = vec![(0, Vec::new())];
    let mut i = 0;
    while let Some(&(at, _, _)) = events.get(i) {
        while let Some(&(position, start, index)) = events.get(i) {
            if position != at {
                break;
            }
            if start {
                active.insert(index);
            } else {
                active.remove(&index);
            }
            i += 1;
        }
        let covering = active.iter().copied().collect();
        if at == 0 {
            bands[0].1 = covering;
        } else {
            bands.push((at, covering));
        }
    }
    bands
}

pub(crate) fn style_segments<'run, 'overlay>(
    runs: impl Iterator<Item = (std::ops::Range<usize>, &'run pagenor_doc::CharFormat)>,
    range: std::ops::Range<usize>,
    overlays: &'overlay [(std::ops::Range<usize>, String)],
) -> Vec<StyledSegment<'run, 'overlay>> {
    let bands = overlay_bands(overlays);
    let mut segments = Vec::new();
    for (rr, fmt) in runs {
        let a = rr.start.max(range.start);
        let b = rr.end.min(range.end);
        if a >= b {
            continue;
        }
        let mut k = bands.partition_point(|(start, _)| *start <= a).saturating_sub(1);
        let mut at = a;
        while at < b {
            let to = bands.get(k + 1).map_or(b, |(next, _)| (*next).min(b));
            let covering = bands[k].1.iter().map(|&i| overlays[i].1.as_str()).collect();
            segments.push(StyledSegment { range: at..to, overlays: covering, format: fmt });
            at = to;
            k += 1;
        }
    }
    segments
}

// Automatic character styles sit beneath the run's explicit style and overrides.
pub(crate) fn overlay_base<'a>(styles: &Styles, para_chars: &'a CharProps, overlays: &[&str]) -> std::borrow::Cow<'a, CharProps> {
    let mut base = std::borrow::Cow::Borrowed(para_chars);
    for style in overlays {
        base = std::borrow::Cow::Owned(
            styles.resolve_char(base.as_ref(), &pagenor_doc::CharFormat { style: (*style).to_owned(), over: Default::default() }),
        );
    }
    base
}

/// Resolve and shape one paragraph. Its drop cap ends at byte `drop.0` (`range.start` without
/// one) and takes the character style `drop.1` ("" = none).
pub(crate) fn shape_para(
    db: &ScopedFonts<'_>,
    styles: &Styles,
    story: &Story,
    pi: usize,
    range: std::ops::Range<usize>,
    para_chars: &CharProps,
    auto_leading: TypeEnv,
    sub: &SubstCtx,
    table: &mut StyleTable<'_>,
    nested: &[pagenor_doc::NestedStyle],
    grep: &[pagenor_doc::GrepStyle],
    lines: &[(std::ops::Range<usize>, String)],
    drop: (usize, &str),
) -> ShapedPara {
    let _ = pi;
    // One bounded segmentation pass per paragraph, shared by all font and paint runs.
    let boundaries: Vec<_> = story
        .text
        .get(range.clone())
        .unwrap_or_default()
        .grapheme_indices(true)
        .map(|(at, _)| range.start + at)
        .chain(std::iter::once(range.end))
        .collect();
    let mut glyphs = Vec::with_capacity(range.len());
    // Nested line styles lie under nested and GREP styles, and the drop cap's style over them all
    // (later overlays win per attribute).
    let mut overlays: Vec<(std::ops::Range<usize>, String)> = lines.to_vec();
    if !nested.is_empty() || !grep.is_empty() {
        overlays.extend(crate::overlay::overlays(&story.text, range.clone(), nested, grep, drop.0));
    }
    if drop.0 > range.start && !drop.1.is_empty() && drop.1 != pagenor_doc::NO_CHAR_STYLE {
        overlays.push((range.start..drop.0, drop.1.to_string()));
    }
    let segments = style_segments(story.runs(), range.clone(), &overlays);
    // Resolve every segment, then shape runs of segments that differ only in how they are
    // painted as one piece, so kerning, ligatures and joining work across a colour change.
    let mut resolved = Vec::new();
    for StyledSegment { range, overlays, format: fmt } in segments {
        let (a, b) = (range.start, range.end);
        let base = overlay_base(styles, para_chars, &overlays);
        let para_chars = base.as_ref();
        let props = styles.resolve_char(para_chars, fmt);
        if let Some(font) = styles.composite_font(&props.font_family) {
            let mut start = a;
            let mut selected = None;
            for (offset, c) in story.text.get(a..b).unwrap_or("").char_indices() {
                let entry = font.entry(c);
                if entry != selected && a + offset > start {
                    resolved.push((start, a + offset, composite_props(db, &props, selected), fmt, para_chars.clone()));
                    start = a + offset;
                }
                selected = entry;
            }
            resolved.push((start, b, composite_props(db, &props, selected), fmt, para_chars.clone()));
        } else {
            resolved.push((a, b, props, fmt, para_chars.clone()));
        }
    }
    let mut pieces: Vec<Piece> = Vec::with_capacity(resolved.len());
    for (a, b, props, fmt, resolved_base) in resolved {
        let style = table.intern(db, &props);
        // A missing font's substitute stands in for the whole font: fallback fonts help it.
        let auto_leading = table.env_for(auto_leading, style);
        let deleted = props.change == pagenor_doc::ChangeMark::Deleted;
        if deleted || (!props.conditions.is_empty() && props.conditions.iter().all(|c| sub.hidden_conditions.contains(c))) {
            pieces.push(Piece { range: a..b, props, style, env: auto_leading, hidden: true });
            continue;
        }
        let is_ref = |c: char| c == pagenor_doc::FOOTNOTE_REF || c == pagenor_doc::ENDNOTE_REF;
        if !story.text[a..b].contains(is_ref) {
            pieces.push(Piece { range: a..b, props, style, env: auto_leading, hidden: false });
            continue;
        }
        // Footnote references take the reference position / character style; endnote references
        // are superscript.
        let mut rf = fmt.clone();
        if let Some(cs) = &sub.note_style {
            rf.style = cs.clone();
        }
        rf.over.position = Some(sub.note_position);
        let rprops = styles.resolve_char(&resolved_base, &rf);
        let rstyle = table.intern(db, &rprops);
        let renv = table.env_for(auto_leading, rstyle);
        let mut ef = fmt.clone();
        ef.over.position = Some(pagenor_doc::Position::Superscript);
        let eprops = styles.resolve_char(&resolved_base, &ef);
        let estyle = table.intern(db, &eprops);
        let eenv = table.env_for(auto_leading, estyle);
        let mut k = a;
        for (i, m) in story.text[a..b].match_indices(is_ref) {
            let i = a + i;
            if k < i {
                pieces.push(Piece { range: k..i, props: props.clone(), style, env: auto_leading, hidden: false });
            }
            let e = i + m.len();
            if m.starts_with(pagenor_doc::ENDNOTE_REF) {
                pieces.push(Piece { range: i..e, props: eprops.clone(), style: estyle, env: eenv, hidden: false });
            } else {
                pieces.push(Piece { range: i..e, props: rprops.clone(), style: rstyle, env: renv, hidden: false });
            }
            k = e;
        }
        if k < b {
            pieces.push(Piece { range: k..b, props, style, env: auto_leading, hidden: false });
        }
    }
    let mut i = 0;
    while i < pieces.len() {
        let first = &pieces[i];
        if first.hidden {
            // Hidden conditional text: zero-width, unbreakable, undrawn place-holders keep every
            // byte addressable (caret, selection) without taking space.
            let face = db.face(&first.props.font_family, &first.props.font_style);
            for (k, c) in story.text[first.range.clone()].char_indices() {
                if c == '\n' {
                    continue;
                }
                let mut g = control_glyph(&face, &first.props, first.env, first.style, first.range.start + k, c);
                g.ch = HIDDEN;
                (g.ascent, g.typo_ascent, g.descent, g.leading, g.cap, g.xh) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
                glyphs.push(g);
            }
            i += 1;
            continue;
        }
        if story.text.get(first.range.clone()) == Some(pagenor_doc::FOOTNOTE_REF.encode_utf8(&mut [0; 4]))
            && let Some(composite) = styles.composite_font(&first.props.font_family)
        {
            let label = sub.notes.get(&first.range.start).map_or("#", String::as_str);
            let begin = glyphs.len();
            let mut segments: Vec<(usize, usize, Option<&pagenor_doc::cjk::CompositeFontEntry>)> = Vec::new();
            for (at, c) in label.char_indices() {
                let entry = composite.entry(c);
                if let Some((_, end, _)) = segments.last_mut().filter(|(_, _, previous)| *previous == entry) {
                    *end = at + c.len_utf8();
                } else {
                    segments.push((at, at + c.len_utf8(), entry));
                }
            }
            for (a, b, entry) in segments {
                let props = composite_props(db, &first.props, entry);
                let style = table.intern(db, &props);
                let env = table.env_for(first.env, style);
                let face = db.face(&props.font_family, &props.font_style);
                shape_segment(
                    db,
                    &story.text,
                    first.range.clone(),
                    label.get(a..b),
                    &props,
                    &face,
                    env,
                    &StyleRuns::of(&[(first.range.start, style)], &boundaries),
                    &mut glyphs,
                    sub.vertical,
                );
            }
            for (index, glyph) in glyphs[begin..].iter_mut().enumerate() {
                glyph.len = if index == 0 { first.range.len() } else { 0 };
                glyph.no_break = true;
            }
            i += 1;
            continue;
        }
        let key = shaping_key(&first.props);
        let mut j = i + 1;
        // Jidori fits its own run into whole ems: such pieces stay apart.
        while j < pieces.len()
            && first.props.jidori == 0
            && !pieces[j].hidden
            && pieces[j].range.start == pieces[j - 1].range.end
            && pieces[j].env.glyph_fallback == first.env.glyph_fallback
            && shaping_key(&pieces[j].props) == key
        {
            j += 1;
        }
        let group = &pieces[i..j];
        let range = group[0].range.start..group[j - i - 1].range.end;
        let runs: Vec<(usize, u32)> = group.iter().map(|p| (p.range.start, p.style)).collect();
        // Pieces that differ in feature switches each take their own, over their own bytes.
        let switches: Vec<(std::ops::Range<usize>, Feature)> =
            if group.iter().any(|p| p.props.ligatures != first.props.ligatures || p.props.otf_features != first.props.otf_features) {
                group.iter().flat_map(|p| switch_features(&p.props).into_iter().map(move |f| (p.range.clone(), f))).collect()
            } else {
                Vec::new()
            };
        let mut spans = StyleRuns { styles: &runs, switches: &switches, cluster_chars: false, boundaries: &boundaries };
        let start = glyphs.len();
        shape_run(db, &story.text, range.clone(), &first.props, first.env, &spans, sub, &mut glyphs);
        // A cluster that spans two styles (a letter with a mark in a colour of its own, a
        // ligature) would paint one of them in the other's colour.
        let cuts = runs.get(1..).unwrap_or_default();
        if glyphs[start..].iter().any(|g| cuts_inside(cuts, g.byte, g.len).next().is_some()) {
            // Every character in a cluster of its own: a mark keeps its colour and still sits on
            // its letter, as in InDesign.
            glyphs.truncate(start);
            spans.cluster_chars = true;
            shape_run(db, &story.text, range, &first.props, first.env, &spans, sub, &mut glyphs);
            // What still spans a cut is a ligature. Between Arabic characters (lam-alif) it
            // stays, in its first character's style, as in InDesign; elsewhere a change of style
            // ends it, so each letter keeps its colour: those pieces are shaped apart.
            if glyphs[start..].iter().any(|g| cuts_inside(cuts, g.byte, g.len).any(|cut| !between_arabic_characters(&story.text, cut))) {
                glyphs.truncate(start);
                for p in group {
                    shape_run(
                        db,
                        &story.text,
                        p.range.clone(),
                        &p.props,
                        p.env,
                        &StyleRuns::of(&[(p.range.start, p.style)], &boundaries),
                        sub,
                        &mut glyphs,
                    );
                }
            }
        }
        i = j;
    }
    // Keep source ownership and paint runs intact. Font clusters may subdivide an Indic
    // orthographic syllable, but editing, letter spacing and wrapping must not.
    for i in 0..glyphs.len() {
        let g = &glyphs[i];
        let end = glyphs.get(i + 1).map_or(range.end, |next| next.byte);
        let boundary = if g.generated_text.is_some() { g.editing_boundary_after } else { end > g.byte && boundaries.binary_search(&end).is_ok() };
        let caret_end = if g.generated_text.is_some() { (g.len > 0).then_some(g.byte.saturating_add(g.len)) } else { boundary.then_some(end) };
        glyphs[i].caret_end = caret_end;
        glyphs[i].editing_boundary_after = boundary;
        if !boundary {
            glyphs[i].break_after = Some(false);
        }
    }
    collapse_tcy(&mut glyphs, sub.vertical);
    ShapedPara { glyphs, range }
}

/// Tate-chu-yoko: in vertical text each run of marked glyphs takes one em along the line, its
/// glyphs set side by side across it; elsewhere the mark is dropped.
pub(crate) fn collapse_tcy(glyphs: &mut [Glyph], vertical: bool) {
    let mut i = 0;
    while i < glyphs.len() {
        if glyphs[i].tcy.is_none() {
            i += 1;
            continue;
        }
        let j = i + glyphs[i..].iter().position(|g| g.tcy.is_none()).unwrap_or(glyphs.len() - i);
        if !vertical {
            glyphs[i..j].iter_mut().for_each(|g| g.tcy = None);
            i = j;
            continue;
        }
        let run = &mut glyphs[i..j];
        let width: f64 = run.iter().map(|g| g.adv).sum();
        let em = run.iter().map(|g| g.size).fold(0.0, f64::max);
        let step = em / run.len() as f64;
        let mut across = -width / 2.0;
        for (k, g) in run.iter_mut().enumerate() {
            g.tcy = Some([em / 2.0 - k as f64 * step + g.tcy_offset[1], across + g.dx + g.tcy_offset[0], em]);
            across += g.adv;
            g.adv = step;
            g.dx = 0.0;
        }
        i = j;
    }
}

/// The feature switches a piece sets on its own text: Ligatures off and its OpenType features.
/// Pieces that differ only in these (and paint) are shaped as one, each switch over its piece's
/// bytes.
fn switch_features(p: &CharProps) -> Vec<Feature> {
    let mut v = Vec::new();
    if !p.ligatures {
        v.extend(feature("-liga"));
        v.extend(feature("-clig"));
    }
    for f in &p.otf_features {
        v.extend(feature(f));
    }
    v
}

/// The features from the rest of `p` (kerning, tracking, capitalization, position, glyph and
/// positional forms): the same over a run shaped as one.
fn common_features(p: &CharProps) -> Vec<Feature> {
    let mut v = Vec::new();
    // Optical kerning replaces the font's pairs with measured ones (`crate::optical`).
    if p.kerning != Kerning::Metrics {
        v.extend(feature("-kern"));
    }
    if p.tracking.abs() > 1e-9 {
        v.extend(feature("-liga"));
        v.extend(feature("-clig"));
    }
    if p.capitalization == Capitalization::AllCaps {
        v.extend(feature("case"));
    }
    if matches!(p.capitalization, Capitalization::SmallCaps | Capitalization::OpenTypeAllSmallCaps) {
        v.extend(feature("smcp"));
    }
    if p.capitalization == Capitalization::OpenTypeAllSmallCaps {
        v.extend(feature("c2sc"));
    }
    match p.position {
        Position::OtSuperscript => v.extend(feature("sups")),
        Position::OtSubscript => v.extend(feature("subs")),
        Position::OtNumerator => v.extend(feature("numr")),
        Position::OtDenominator => v.extend(feature("dnom")),
        _ => {}
    }
    let form = match p.glyph_form.as_str() {
        "ExpertForm" => "expt",
        "TraditionalForm" => "trad",
        "SimplifiedForm" => "smpl",
        "JIS78Form" => "jp78",
        "JIS83Form" => "jp83",
        "JIS90Form" => "jp90",
        "JIS04Form" => "jp04",
        _ => "",
    };
    if !form.is_empty() {
        v.extend(feature(form));
    }
    let positional = match p.positional_form.as_str() {
        "Initial" => Some("init"),
        "Medial" => Some("medi"),
        "Final" => Some("fina"),
        "Isolated" => Some("isol"),
        _ => None,
    };
    if let Some(tag) = positional {
        for form in ["isol", "init", "medi", "fina"] {
            v.extend(feature(&format!("{}{}", if form == tag { "" } else { "-" }, form)));
        }
    }
    v
}

/// Whether the style change at story byte `cut` falls between two Arabic characters (letters or
/// marks), which a ligature such as lam-alif may join across it.
fn between_arabic_characters(text: &str, cut: usize) -> bool {
    let arabic = |c: Option<char>| {
        c.is_some_and(|c| matches!(c, '\u{0600}'..='\u{06FF}' | '\u{0750}'..='\u{077F}' | '\u{08A0}'..='\u{08FF}' | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFC}'))
    };
    arabic(text.get(..cut).and_then(|s| s.chars().next_back())) && arabic(text.get(cut..).and_then(|s| s.chars().next()))
}

fn is_mark(c: char) -> bool {
    unicode_bidi::bidi_class(c) == unicode_bidi::BidiClass::NSM || matches!(c, '\u{200C}' | '\u{200D}')
}

fn is_indic(c: char) -> bool {
    use unicode_script::{Script, UnicodeScript};
    matches!(
        c.script(),
        Script::Bengali
            | Script::Devanagari
            | Script::Gujarati
            | Script::Gurmukhi
            | Script::Kannada
            | Script::Malayalam
            | Script::Oriya
            | Script::Sinhala
            | Script::Tamil
            | Script::Telugu
    )
}

fn ends_in_indic_linker(text: &str) -> bool {
    matches!(
        text.chars().rev().find(|c| !matches!(c, '\u{200C}' | '\u{200D}')),
        Some('\u{094D}' | '\u{09CD}' | '\u{0A4D}' | '\u{0ACD}' | '\u{0B4D}' | '\u{0BCD}' | '\u{0C4D}' | '\u{0CCD}' | '\u{0D4D}' | '\u{0DCA}')
    )
}

fn composite_props(db: &ScopedFonts<'_>, base: &CharProps, entry: Option<&pagenor_doc::cjk::CompositeFontEntry>) -> CharProps {
    let mut p = base.clone();
    if let Some(e) = entry {
        p.font_family.clone_from(&e.family);
        p.font_style.clone_from(&e.style);
        p.size *= e.relative_size.clamp(0.01, 100.0);
        p.h_scale *= e.horizontal_scale.clamp(0.01, 100.0);
        p.v_scale *= e.vertical_scale.clamp(0.01, 100.0);
        p.baseline_shift += base.size * e.baseline_shift;
        if e.scale_option {
            let face = db.face(&p.font_family, &p.font_style);
            let (asc, desc) = face.vertical_metrics();
            let center = (asc - desc) / (2.0 * (asc + desc).max(1e-9));
            p.baseline_shift += (base.size * base.v_scale - p.size * p.v_scale) * center;
        }
    }
    p
}

#[allow(clippy::too_many_arguments)]
fn shape_run(
    db: &ScopedFonts<'_>,
    text: &str,
    range: std::ops::Range<usize>,
    p: &CharProps,
    env: TypeEnv,
    styles: &StyleRuns<'_>,
    sub: &SubstCtx,
    out: &mut Vec<Glyph>,
) {
    let start = out.len();
    shape_run_raw(db, text, range, p, env, styles, sub, out);
    let run = &mut out[start..];
    if p.kerning == Kerning::Optical {
        crate::optical::kern_run(db, run, p.tracking / 1000.0 * p.size);
    }
    let em = p.size * p.h_scale;
    for g in run.iter_mut().filter(|g| g.adv > 0.0 && !g.ch.is_control()) {
        let (mut left, mut right) = (0.0, 0.0);
        if p.tsume > 0.0 && !g.ch.is_whitespace() {
            let outline = db.outline(&g.face, g.gid);
            if !outline.elements().is_empty() {
                let bounds = pagenor_geom::Shape::bounding_box(&*outline);
                left = (g.dx + bounds.x0 * g.sx).clamp(0.0, g.adv);
                right = (g.adv - g.dx - bounds.x1 * g.sx).clamp(0.0, g.adv - left);
            }
        }
        let tsume = p.tsume.clamp(0.0, 1.0);
        let before = p.leading_aki.unwrap_or(0.0).clamp(0.0, 100.0) * em;
        let after = p.trailing_aki.unwrap_or(0.0).clamp(0.0, 100.0) * em;
        g.dx += before - left * tsume;
        g.adv += before + after - (left + right) * tsume;
    }
    if p.jidori > 0 && !run.is_empty() && !run.iter().any(|g| g.ch.is_control()) {
        let clusters: Vec<usize> = run.iter().enumerate().filter(|(_, g)| g.len > 0).map(|(i, _)| i).collect();
        let natural: f64 = run.iter().map(|g| g.adv).sum();
        let target = f64::from(p.jidori.min(10000)) * em;
        if clusters.len() == 1 {
            if let Some(g) = run.first_mut() {
                g.dx += (target - natural) * 0.5;
                g.adv += target - natural;
            }
        } else if clusters.len() > 1 {
            let gap = (target - natural) / (clusters.len() - 1) as f64;
            for &i in clusters.iter().skip(1) {
                if let Some(g) = run.get_mut(i.saturating_sub(1)) {
                    g.adv += gap;
                }
            }
        }
        let end = run.len().saturating_sub(1);
        for g in run.iter_mut().take(end) {
            g.break_after = Some(false);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn shape_run_raw(
    db: &ScopedFonts<'_>,
    text: &str,
    range: std::ops::Range<usize>,
    p: &CharProps,
    auto_leading: TypeEnv,
    styles: &StyleRuns<'_>,
    sub: &SubstCtx,
    out: &mut Vec<Glyph>,
) {
    let primary = db.face(&p.font_family, &p.font_style);
    // The language picks the fallback for CJK characters the primary font lacks. Without
    // fallback, the primary font sets them: the shaper gives its .notdef (glyph 0).
    let lang = pagenor_doc::language_tag(&p.language);
    let fallback = |c: char| {
        if auto_leading.glyph_fallback { db.fallback_for(c, primary.id(), lang).unwrap_or_else(|| primary.clone()) } else { primary.clone() }
    };
    let strong = |c| match unicode_bidi::bidi_class(c) {
        unicode_bidi::BidiClass::AL => Some(true),
        unicode_bidi::BidiClass::L | unicode_bidi::BidiClass::R => Some(false),
        _ => None,
    };
    let mut arabic_context = text.get(..range.start).unwrap_or("").chars().rev().take_while(|c| !matches!(c, '\n' | '\r')).find_map(strong);
    // Split into segments: font coverage changes and special characters (markers, tabs, breaks).
    let mut seg_start = range.start;
    let mut seg_face = primary.clone();
    let flush = |a: usize, b: usize, face: &Arc<FontFace>, out: &mut Vec<Glyph>| {
        if a < b {
            shape_segment(db, text, a..b, None, p, face, auto_leading, styles, out, sub.vertical);
        }
    };
    let run = &text[range.clone()];
    let mut clusters = run.grapheme_indices(true).peekable();
    let mut cluster_face = None;
    for (i, c) in run.char_indices() {
        if clusters.peek().is_some_and(|(start, _)| *start == i) {
            let (start, first) = clusters.next().unwrap_or((i, ""));
            let mut end = start + first.len();
            // Extended grapheme boundaries alone do not join conjuncts in every Indic script
            // (notably Kannada and Tamil). Keep a virama-linked continuation in the same face.
            while ends_in_indic_linker(&run[start..end]) {
                use unicode_script::UnicodeScript;
                let script = run[start..end].chars().find(|&c| is_indic(c)).map(|c| c.script());
                let Some(&(next, part)) = clusters.peek() else { break };
                if !part.chars().next().is_some_and(|c| is_indic(c) && Some(c.script()) == script) {
                    break;
                }
                end = next + part.len();
                clusters.next();
            }
            let cluster = &run[start..end];
            cluster_face = if cluster.chars().any(is_indic) {
                Some(if primary.covers_cluster(cluster) || !auto_leading.glyph_fallback {
                    primary.clone()
                } else {
                    db.fallback_for_cluster(cluster, primary.id(), lang).unwrap_or_else(|| primary.clone())
                })
            } else {
                None
            };
        }
        let i = range.start + i;
        if let Some(context) = strong(c) {
            arabic_context = Some(context);
        }
        // Digits drawn in another script (World-Ready Digits): each is set as its substitute.
        {
            use pagenor_doc::Digits;
            let mode = if p.digits != Digits::Default {
                p.digits
            } else {
                match arabic_context {
                    Some(false) => Digits::Arabic,
                    Some(true) if Digits::Native.map('0', &p.language) == '0' => Digits::Hindi,
                    _ => Digits::Native,
                }
            };
            let d = mode.map(c, &p.language);
            if d != c {
                flush(seg_start, i, &seg_face, out);
                seg_start = i + c.len_utf8();
                let face = if primary.covers(d) { primary.clone() } else { fallback(d) };
                shape_segment(db, text, i..i + c.len_utf8(), Some(d.encode_utf8(&mut [0; 4])), p, &face, auto_leading, styles, out, sub.vertical);
                continue;
            }
        }
        let special = matches!(
            c,
            '\t' | story::FORCED_LINE_BREAK
                | story::PAGE_NUMBER
                | story::NEXT_PAGE_NUMBER
                | story::PREV_PAGE_NUMBER
                | story::SECTION_MARKER
                | story::COLUMN_BREAK
                | story::FRAME_BREAK
                | story::PAGE_BREAK
                | story::ODD_PAGE_BREAK
                | story::EVEN_PAGE_BREAK
                | story::INDENT_HERE
                | story::RIGHT_INDENT_TAB
                | story::TABLE_ANCHOR
                | pagenor_doc::FOOTNOTE_REF
                | pagenor_doc::ENDNOTE_REF
                | pagenor_doc::NOTE_MARK
                | pagenor_doc::XREF_MARK
                | pagenor_doc::ANCHOR_MARK
                | pagenor_doc::INDEX_MARK
                | pagenor_doc::OBJECT_MARK
        ) || pagenor_doc::vars::var_index(c).is_some();
        if special {
            flush(seg_start, i, &seg_face, out);
            seg_start = i + c.len_utf8();
            if let Some(vi) = pagenor_doc::vars::var_index(c) {
                match sub.vars.get(vi).filter(|v| !v.is_empty()) {
                    Some(v) => shape_segment(db, text, i..i + c.len_utf8(), Some(v), p, &primary, auto_leading, styles, out, sub.vertical),
                    None => {
                        let mut g = control_glyph(&primary, p, auto_leading, styles.at(i), i, c);
                        g.adv = 0.0;
                        out.push(g);
                    }
                }
                continue;
            }
            match c {
                story::PAGE_NUMBER | story::NEXT_PAGE_NUMBER | story::PREV_PAGE_NUMBER | story::SECTION_MARKER => {
                    let s = if c == story::SECTION_MARKER {
                        sub.section_marker.clone().unwrap_or_else(|| "Section".into())
                    } else {
                        sub.page_name.clone().unwrap_or_else(|| "#".into())
                    };
                    if s.is_empty() {
                        let mut g = control_glyph(&primary, p, auto_leading, styles.at(i), i, c);
                        g.adv = 0.0;
                        out.push(g);
                    } else {
                        shape_segment(db, text, i..i + c.len_utf8(), Some(&s), p, &primary, auto_leading, styles, out, sub.vertical);
                    }
                }
                pagenor_doc::OBJECT_MARK => {
                    let mut g = control_glyph(&primary, p, auto_leading, styles.at(i), i, c);
                    // Bidi-neutral like U+FFFC (the object replacement character), not a strong
                    // left-to-right character as its private-use mark is: an inline object in
                    // right-to-left text keeps its place in the reading order.
                    g.display_char = '\u{FFFC}';
                    if let Some(o) = sub.objects.get(&i).filter(|o| !o.custom) {
                        let auto = matches!(p.leading, Leading::Auto);
                        match o.y_offset {
                            // Sits on the baseline like a (big) character.
                            Some(y) => {
                                g.adv = o.w;
                                // Inline objects contribute their box, rather than replacement-font ink.
                                g.ascent = (o.h + y).max(0.0);
                                g.typo_ascent = g.ascent;
                                g.cap = g.ascent;
                                g.xh = g.ascent;
                                g.descent = (-y).max(0.0);
                            }
                            // Pushes its line down by its height and spacing.
                            None => {
                                g.ascent += o.h + o.space;
                                g.typo_ascent += o.h + o.space;
                                g.cap += o.h + o.space;
                                g.xh += o.h + o.space;
                            }
                        }
                        if auto || o.y_offset.is_none() {
                            g.leading = g.leading.max(g.ascent + g.descent);
                        }
                    }
                    out.push(g);
                }
                pagenor_doc::XREF_MARK => match sub.xrefs.get(&i).filter(|t| !t.is_empty()) {
                    Some(t) => shape_segment(db, text, i..i + c.len_utf8(), Some(t), p, &primary, auto_leading, styles, out, sub.vertical),
                    None => {
                        let mut g = control_glyph(&primary, p, auto_leading, styles.at(i), i, c);
                        g.adv = 0.0;
                        out.push(g);
                    }
                },
                pagenor_doc::FOOTNOTE_REF | pagenor_doc::ENDNOTE_REF => {
                    let s = sub.notes.get(&i).map_or("#", String::as_str);
                    shape_segment(db, text, i..i + c.len_utf8(), Some(s), p, &primary, auto_leading, styles, out, sub.vertical);
                }
                _ => {
                    // Zero-width control glyph carrying metrics (tabs get their width at line layout).
                    let mut g = control_glyph(&primary, p, auto_leading, styles.at(i), i, c);
                    if c == '\t'
                        || c == story::RIGHT_INDENT_TAB
                        || c == story::TABLE_ANCHOR
                        || c == pagenor_doc::ANCHOR_MARK
                        || c == pagenor_doc::INDEX_MARK
                    {
                        g.adv = 0.0;
                    }
                    out.push(g);
                }
            }
            continue;
        }
        let covered = c.is_whitespace() || c.is_control() || c == SOFT_HYPHEN || primary.covers(c);
        let face = cluster_face
            .clone()
            .unwrap_or_else(|| if covered || is_mark(c) { if is_mark(c) { seg_face.clone() } else { primary.clone() } } else { fallback(c) });
        if face.id() != seg_face.id() {
            flush(seg_start, i, &seg_face, out);
            seg_start = i;
            seg_face = face;
        }
    }
    flush(seg_start, range.end, &seg_face, out);
}

type WordMap = HashMap<Box<str>, Arc<[ShapedGlyph]>>;
type WordKey = (u32, bool, bool, String, Option<&'static str>);

/// Shaped words (font units) by (face, vertical, caps, features, language), then text. Lookups
/// take read locks and misses are shaped outside any lock, so parallel composition doesn't
/// serialize here.
static WORD_CACHE: RwLock<Vec<(WordKey, Arc<RwLock<WordMap>>)>> = RwLock::new(Vec::new());
const WORD_CACHE_MAX: usize = 50_000;

fn word_map(key: WordKey) -> Arc<RwLock<WordMap>> {
    if let Some((_, m)) = WORD_CACHE.read().unwrap_or_else(|e| e.into_inner()).iter().find(|e| e.0 == key) {
        return m.clone();
    }
    let mut w = WORD_CACHE.write().unwrap_or_else(|e| e.into_inner());
    if let Some((_, m)) = w.iter().find(|e| e.0 == key) {
        return m.clone();
    }
    if w.len() > 64 {
        w.clear();
    }
    let m = Arc::new(RwLock::new(HashMap::new()));
    w.push((key, m.clone()));
    m
}

/// Shape `src` word by word through a cache (like a browser's word cache): the text is split
/// after each U+0020 so repeated words are shaped once. Shaping does not cross word spaces in the
/// scripts we lay out, and clusters stay byte offsets into `src`. Text with every character in a
/// cluster of its own is shaped whole.
#[allow(clippy::too_many_arguments)]
fn shape_cached(
    face: &FontFace,
    src: &str,
    feats: &[Feature],
    lang: Option<&'static str>,
    caps: bool,
    vertical: bool,
    (before, after): (&str, &str),
    cluster_chars: bool,
) -> Vec<ShapedGlyph> {
    use pagenor_fonts::ShapeContext;
    let map = |c: char| if caps { c.to_uppercase().next().unwrap_or(c) } else { c };
    let shape = |s: &str, context: ShapeContext<'_>| {
        if vertical {
            pagenor_fonts::shape_vertical(face, s, feats, map, context)
        } else {
            pagenor_fonts::shape_with_context(face, s, feats, map, context)
        }
    };
    let ranged = feats.iter().any(|f| f.start != 0 || f.end != u32::MAX);
    if cluster_chars || ranged || src.len() < 2 || !src.contains(' ') || src.chars().any(pagenor_fonts::is_rtl) {
        return shape(src, ShapeContext { before, after, language: lang, cluster_chars });
    }
    let words = word_map((face.id(), vertical, caps, format!("{feats:?}"), lang));
    let pieces: Vec<&str> = src.split_inclusive(' ').collect();
    let mut found: Vec<Option<Arc<[ShapedGlyph]>>> = {
        let r = words.read().unwrap_or_else(|e| e.into_inner());
        pieces.iter().map(|p| r.get(*p).cloned()).collect()
    };
    let mut fresh: Vec<(Box<str>, Arc<[ShapedGlyph]>)> = Vec::new();
    for (k, f) in found.iter_mut().enumerate() {
        if f.is_none() {
            let g: Arc<[ShapedGlyph]> = shape(pieces[k], ShapeContext { language: lang, ..Default::default() }).into();
            fresh.push((pieces[k].into(), g.clone()));
            *f = Some(g);
        }
    }
    if !fresh.is_empty() {
        let mut w = words.write().unwrap_or_else(|e| e.into_inner());
        if w.len() + fresh.len() > WORD_CACHE_MAX {
            w.clear();
        }
        w.extend(fresh);
    }
    let mut out = Vec::with_capacity(src.len());
    let mut start = 0;
    for (piece, glyphs) in pieces.iter().zip(found) {
        let glyphs = glyphs.unwrap_or_else(|| Arc::from(Vec::new()));
        out.extend(glyphs.iter().map(|g| ShapedGlyph { cluster: g.cluster + start, ..*g }));
        start += piece.len();
    }
    out
}

fn metrics(face: &FontFace, p: &CharProps, auto_leading: TypeEnv) -> (f64, f64, f64, f64, f64, f64, f64, f64) {
    let (size, shift) = effective_size(p, &auto_leading.adv);
    let k = size / face.upem;
    let vs = p.v_scale;
    let leading = match p.leading {
        Leading::Auto => p.size * auto_leading.auto_leading,
        Leading::Points(v) => v,
    };
    (size, k, face.ascent * k * vs, face.descent * k * vs, leading, face.cap_height * k * vs, face.x_height * k * vs, shift)
}

/// Auto leading and the document's Advanced Type settings, for shaping.
#[derive(Clone, Copy, Debug)]
pub struct TypeEnv {
    pub auto_leading: f64,
    pub adv: pagenor_doc::AdvancedType,
    /// Characters the font lacks are drawn from fallback fonts (else as its .notdef glyph).
    pub glyph_fallback: bool,
}

/// Synthesised super/subscript: size and shift from Advanced Type (percent of the font size).
fn effective_size(p: &CharProps, adv: &pagenor_doc::AdvancedType) -> (f64, f64) {
    match p.position {
        Position::Superscript => (p.size * adv.superscript_size / 100.0, p.baseline_shift + p.size * adv.superscript_position / 100.0),
        Position::Subscript => (p.size * adv.subscript_size / 100.0, p.baseline_shift - p.size * adv.subscript_position / 100.0),
        _ => (p.size, p.baseline_shift),
    }
}

fn control_glyph(face: &Arc<FontFace>, p: &CharProps, auto_leading: TypeEnv, style: u32, byte: usize, ch: char) -> Glyph {
    let (size, k, ascent, descent, leading, cap, xh, shift) = metrics(face, p, auto_leading);
    Glyph {
        face: FaceRef::of(face),
        gid: face.glyph_for(' '),
        byte,
        len: ch.len_utf8(),
        ch,
        generated_text: None,
        list_label: false,
        adv: 0.0,
        dx: 0.0,
        dy: 0.0,
        sx: k * p.h_scale,
        sy: k * p.v_scale,
        shift,
        ascent,
        typo_ascent: face.typo_ascent * k * p.v_scale,
        descent,
        leading,
        cap,
        xh,
        size,
        style,
        no_break: p.no_break,
        editing_boundary_after: true,
        caret_end: Some(byte.saturating_add(ch.len_utf8())),
        locked_advance: p.jidori > 0,
        tcy: p.tate_chu_yoko.then_some([0.0; 3]),
        tcy_offset: [p.tate_chu_yoko_x_offset, p.tate_chu_yoko_y_offset],
        space: face.advance(face.glyph_for(' ')) * k * p.h_scale,
        break_after: None,
        cjk_hang: 0.0,
        moji: crate::mojikumi::Metrics { explicit_before: p.leading_aki.is_some(), explicit_after: p.trailing_aki.is_some(), ..Default::default() },
        ideographic_space_elastic: false,
        character_alignment: p.character_alignment,
        leading_model: p.leading_model,
        character_direction: p.character_direction,
        rendered_char: ch,
        display_char: ch,
        bidi_offset: 0,
        bidi_end: 0,
        allow_kashidas: p.allow_kashidas,
        safe_tatweel_before: false,
        shaping_rtl: false,
        lang: pagenor_doc::language_tag(&p.language),
        upright: false,
    }
}

#[allow(clippy::too_many_arguments)]
fn shape_segment(
    db: &ScopedFonts<'_>,
    text: &str,
    range: std::ops::Range<usize>,
    replacement: Option<&str>,
    p: &CharProps,
    face: &Arc<FontFace>,
    auto_leading: TypeEnv,
    styles: &StyleRuns<'_>,
    out: &mut Vec<Glyph>,
    vertical: bool,
) {
    // Generated labels need the same coverage fallback as ordinary text. Keep the
    // original marker address and one carrier even when several faces draw the label.
    if let Some(label) = replacement.filter(|_| auto_leading.glyph_fallback) {
        let lang = pagenor_doc::language_tag(&p.language);
        let mut segments: Vec<(usize, usize, Arc<FontFace>)> = Vec::new();
        for (at, c) in label.char_indices() {
            let selected = if face.covers(c) { face.clone() } else { db.fallback_for(c, face.id(), lang).unwrap_or_else(|| face.clone()) };
            if let Some((_, end, previous)) = segments.last_mut().filter(|(_, _, previous)| previous.id() == selected.id()) {
                *end = at + c.len_utf8();
                let _ = previous;
            } else {
                segments.push((at, at + c.len_utf8(), selected));
            }
        }
        if segments.iter().any(|(_, _, selected)| selected.id() != face.id()) {
            let begin = out.len();
            for (a, b, selected) in segments {
                shape_segment(db, text, range.clone(), label.get(a..b), p, &selected, auto_leading, styles, out, vertical);
            }
            for (i, glyph) in out[begin..].iter_mut().enumerate() {
                glyph.len = if i == 0 { range.len() } else { 0 };
                glyph.no_break = true;
            }
            return;
        }
    }
    let (size, k, ascent, descent, leading, cap, xh, shift) = metrics(face, p, auto_leading);
    let hs = p.h_scale;
    let tracking = p.tracking / 1000.0 * p.size;
    let manual = if let Kerning::Manual(v) = p.kerning { v / 1000.0 * p.size } else { 0.0 };
    let src = replacement.unwrap_or(&text[range.clone()]);
    let caps = p.capitalization == Capitalization::AllCaps;
    let feats = segment_features(p, styles, range.clone(), replacement.is_some());
    let upright_feats = upright_features(&feats, vertical && pagenor_doc::otf::is_on(&p.otf_features, "hkna"));
    let space = face.advance(face.glyph_for(' ')) * k * hs;
    // The language picks the font's localized forms (`locl`); the text around the run lets
    // letters join across a change of style.
    let lang = pagenor_doc::language_tag(&p.language);
    // Vertical frames: upright runs top to bottom, the rest (turned as a whole) horizontally.
    // Tate-chu-yoko is set across the line, so it stays horizontal.
    let mut shaped: Vec<ShapedGlyph> = Vec::new();
    let mut upright: Vec<bool> = Vec::new();
    for (r, up) in upright_runs(src, vertical && !p.tate_chu_yoko) {
        let around = match replacement {
            None => (text.get(..range.start + r.start).unwrap_or(""), text.get(range.start + r.end..).unwrap_or("")),
            Some(_) => ("", ""),
        };
        let piece = pagenor_fonts::features_in(if up { &upright_feats } else { &feats }, r.clone());
        let g = shape_cached(face, &src[r.clone()], &piece, lang, caps, up, around, styles.cluster_chars);
        upright.extend(std::iter::repeat_n(up, g.len()));
        shaped.extend(g.into_iter().map(|g| ShapedGlyph { cluster: g.cluster + r.start, ..g }));
    }
    // Upright glyphs fill the ideographic em box across the line.
    let (em_top, em_bottom) = face.em_box();
    let k_v = k * p.v_scale;
    let n = shaped.len();
    let fref = FaceRef::of(face);
    for (gi, sg) in shaped.iter().enumerate() {
        let up = upright.get(gi).copied().unwrap_or(false);
        let (byte, len, ch) = if replacement.is_some() {
            (range.start, if gi == 0 { range.len() } else { 0 }, text[range.start..].chars().next().unwrap_or(' '))
        } else {
            let cl = range.start + sg.cluster;
            let end = shaped[gi + 1..].iter().map(|r| range.start + r.cluster).find(|&c| c > cl).unwrap_or(range.end);
            (cl, end.saturating_sub(cl), text[cl..].chars().next().unwrap_or(' '))
        };
        let last_in_cluster = gi + 1 == n || shaped[gi + 1].cluster != sg.cluster;
        // Only the first glyph of a cluster owns the bytes (so ranges partition the text).
        let first_in_cluster = gi == 0 || shaped[gi - 1].cluster != sg.cluster;
        let generated_text = replacement.map(|src| {
            if !first_in_cluster {
                return Box::from("");
            }
            let end = shaped[gi + 1..].iter().map(|r| r.cluster).find(|&c| c > sg.cluster).unwrap_or(src.len());
            Box::from(src.get(sg.cluster..end).unwrap_or(""))
        });
        // Upright: down the line is the shaper's -y, across it (text space -y) its x.
        let mut adv = if up { -(sg.y_advance as f64) * k_v } else { sg.x_advance as f64 * k * hs };
        let (dx, dy) = if up {
            (-(sg.y_offset as f64) * k_v, -(sg.x_offset as f64) * k * hs)
        } else {
            (sg.x_offset as f64 * k * hs, -(sg.y_offset as f64) * k * p.v_scale)
        };
        let (ascent, descent) = if up { (em_top * k_v, -em_bottom * k_v) } else { (ascent, descent) };
        let body = adv;
        // Tracking follows a letter with its marks, on the glyph laid out last of them, so it never
        // moves a mark off its letter. A run shaped across styles keeps every character in a
        // cluster of its own, and its glyphs come in text order: left to right a mark follows its
        // letter (the mark takes the tracking, not the letter before it); right to left the
        // shaper sets a mark before its letter, which is laid out last and takes it (a mark,
        // never). Left to right the mark may also start the next segment (a piece shaped apart, a
        // face of its own): the source text after this one says so. A generated label never
        // looks past itself.
        let tracked = last_in_cluster
            && (replacement.is_some() || styles.boundaries.binary_search(&if sg.rtl { byte } else { byte.saturating_add(len) }).is_ok())
            && if sg.rtl {
                !is_mark(ch)
            } else {
                let next = match shaped.get(gi + 1) {
                    Some(x) => src.get(x.cluster..),
                    None => replacement.map_or_else(|| text.get(range.end..), |_| None),
                };
                !starts_with_mark(next)
            };
        if ch == SOFT_HYPHEN {
            adv = 0.0;
        } else if tracked {
            adv += tracking + manual;
        }
        let mark = face.glyph_is_mark(sg.gid);
        let mark_x = if mark { p.diacritic_x_offset.clamp(-1000.0, 1000.0) / 1000.0 * p.size * hs } else { 0.0 };
        let mark_y = if mark { p.diacritic_y_offset.clamp(-1000.0, 1000.0) / 1000.0 * p.size * p.v_scale } else { 0.0 };
        out.push(Glyph {
            face: fref,
            gid: sg.gid,
            byte,
            len: if first_in_cluster || replacement.is_some() { len } else { 0 },
            ch,
            generated_text,
            list_label: false,
            adv,
            dx: dx + mark_x,
            dy: dy - mark_y,
            sx: k * hs,
            sy: k * p.v_scale,
            shift,
            ascent,
            typo_ascent: face.typo_ascent * k * p.v_scale,
            descent,
            leading,
            cap,
            xh,
            size,
            style: styles.at(byte),
            no_break: p.no_break,
            editing_boundary_after: tracked,
            caret_end: None,
            locked_advance: p.jidori > 0,
            tcy: p.tate_chu_yoko.then_some([0.0; 3]),
            tcy_offset: [p.tate_chu_yoko_x_offset, p.tate_chu_yoko_y_offset],
            space,
            break_after: None,
            cjk_hang: 0.0,
            moji: crate::mojikumi::Metrics {
                body,
                explicit_before: p.leading_aki.is_some(),
                explicit_after: p.trailing_aki.is_some(),
                ..Default::default()
            },
            ideographic_space_elastic: false,
            character_alignment: p.character_alignment,
            leading_model: p.leading_model,
            character_direction: p.character_direction,
            rendered_char: src.get(sg.cluster..).and_then(|s| s.chars().next()).unwrap_or(ch),
            display_char: if replacement.is_some() && matches!(ch, '0'..='9' | '\u{0660}'..='\u{0669}' | '\u{06F0}'..='\u{06F9}') {
                src.chars().next().unwrap_or(ch)
            } else {
                ch
            },
            bidi_offset: 0,
            bidi_end: 0,
            allow_kashidas: p.allow_kashidas,
            safe_tatweel_before: sg.safe_tatweel_before,
            shaping_rtl: sg.rtl,
            lang,
            upright: up,
        });
    }
}

/// `src` cut into runs set upright in vertical text (CJK) and runs that turn with the line, as
/// (byte range, upright); combining marks stay with the run they follow. One horizontal run when
/// `vertical` is false.
fn upright_runs(src: &str, vertical: bool) -> Vec<(std::ops::Range<usize>, bool)> {
    let mut runs: Vec<(std::ops::Range<usize>, bool)> = Vec::new();
    for (i, c) in src.char_indices() {
        let up = vertical && crate::upright_in_vertical(c);
        match runs.last_mut() {
            Some((r, u)) if *u == up || is_mark(c) => r.end = i + c.len_utf8(),
            _ => runs.push((i..i + c.len_utf8(), up)),
        }
    }
    runs
}

/// A hyphen glyph in the face/size of `g`, placed after it (zero source length).
pub(crate) fn hyphen_after(g: &Glyph) -> Glyph {
    let gid = pagenor_fonts::first_glyph(&g.face, &['-', '\u{2010}']);
    let mut h = g.clone();
    h.gid = gid;
    h.adv = g.face.advance(gid) * g.sx;
    h.dx = 0.0;
    h.dy = 0.0;
    h.byte = g.byte + g.len;
    h.len = 0;
    h.ch = '-';
    h.rendered_char = '-';
    h.moji = Default::default();
    h.generated_text = None;
    h
}

/// The style cuts strictly inside a glyph's cluster, found by binary search: `cuts` is sorted by
/// story byte (the pieces of a group are contiguous). A ligature can span several cuts.
fn cuts_inside(cuts: &[(usize, u32)], byte: usize, len: usize) -> impl Iterator<Item = usize> + '_ {
    let end = byte.saturating_add(len);
    let from = cuts.partition_point(|&(cut, _)| cut <= byte);
    cuts.get(from..).unwrap_or_default().iter().map(|&(cut, _)| cut).take_while(move |&cut| cut < end)
}

/// Whether `text` starts with a combining mark.
fn starts_with_mark(text: Option<&str>) -> bool {
    text.and_then(|t| t.chars().next()).is_some_and(is_mark)
}

/// The features to shape story bytes `range` with (`p` its properties). A run shaped across
/// pieces that differ in feature switches takes each piece's over its own bytes; generated text
/// (`generated`: a page number, a variable) those of the piece it stands in.
fn segment_features(p: &CharProps, styles: &StyleRuns<'_>, range: std::ops::Range<usize>, generated: bool) -> Vec<Feature> {
    let mut feats = common_features(p);
    if styles.switches.is_empty() {
        feats.extend(switch_features(p));
    } else if generated {
        feats.extend(styles.switches.iter().filter(|(r, _)| r.contains(&range.start)).map(|(_, f)| *f));
    } else {
        let at = |b: usize| u32::try_from(b).unwrap_or(u32::MAX);
        let ranged: Vec<Feature> = styles.switches.iter().map(|(r, f)| Feature { start: at(r.start), end: at(r.end), ..*f }).collect();
        feats.extend(pagenor_fonts::features_in(&ranged, range));
    }
    feats
}

/// The features of upright glyphs in vertical text: with Horizontal Kana on they take the vertical
/// kana alternates instead. A group whose pieces differ in another switch carries hkna per piece
/// (ranged): every hkna entry goes, or a ranged one would still apply over its piece.
fn upright_features(feats: &[Feature], horizontal_kana: bool) -> Vec<Feature> {
    let mut out = feats.to_vec();
    if horizontal_kana {
        let hkna = feature("hkna").map(|h| h.tag);
        out.retain(|f| Some(f.tag) != hkna);
        out.extend(feature("-hkna"));
        out.extend(feature("vkna"));
    }
    out
}

/// Supported Indic scripts split at syllables without an inserted hyphen glyph.
pub(crate) fn breaks_without_hyphen(g: &Glyph) -> bool {
    g.lang.and_then(crate::hyphen::indic::language).is_some() && matches!(g.ch as u32, 0x0900..=0x0dff)
}

#[cfg(test)]
mod queued_cluster_tests {
    use super::cuts_inside;
    /// The binary search finds the same cuts inside a cluster as checking every cut.
    #[test]
    fn cuts_inside_match_a_scan_of_every_cut() {
        let cuts: Vec<(usize, u32)> = [3, 4, 7, 10, 11, 12, 20].into_iter().map(|c| (c, 0)).collect();
        for byte in 0..24 {
            for len in 0..12 {
                let want: Vec<usize> = cuts.iter().map(|c| c.0).filter(|&c| byte < c && c < byte + len).collect();
                assert_eq!(cuts_inside(&cuts, byte, len).collect::<Vec<_>>(), want, "{byte}+{len}");
            }
        }
        assert_eq!(cuts_inside(&cuts, usize::MAX - 1, 5).count(), 0);
    }
}
