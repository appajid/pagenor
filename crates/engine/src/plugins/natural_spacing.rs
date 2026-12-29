//! Natural Spacing: when a justified line needs more room than its word spaces should take, its
//! letters open a little too, so the line does not break into wide gaps.
//!
//! It sets five of the paragraph's Justification limits and nothing else. Word spaces stretch
//! first, then letter gaps up to the limit, then the letters' width; a line that still falls
//! short opens its word spaces again. Indic text is spaced between whole syllables only.

use pagenor_doc::{Align, ParaFormat, ParaProps, Styles};
use serde_json::{Value, json};

use crate::cmd::text::{Target, format_targets_pub};
use crate::cmd::{CommandSpec, bad, cmd, has_text_or_frames};
use crate::{Result, Session};

const ID: &str = "plugin.naturalSpacing";
/// The paragraph attributes the plug-in owns.
const KEYS: [&str; 5] = ["letterSpaceMin", "letterSpaceMax", "glyphScaleMin", "glyphScaleMax", "singleWordJustify"];

/// How far letters may move, as fractions of the word space and of the letter's width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strength {
    pub id: &'static str,
    letter_min: f64,
    letter_max: f64,
    glyph: f64,
}

pub const STRENGTHS: [Strength; 3] = [
    Strength { id: "gentle", letter_min: -0.03, letter_max: 0.12, glyph: 0.01 },
    Strength { id: "normal", letter_min: -0.05, letter_max: 0.20, glyph: 0.02 },
    Strength { id: "strong", letter_min: -0.08, letter_max: 0.30, glyph: 0.03 },
];

impl Strength {
    fn matches(&self, p: &ParaProps) -> bool {
        let same = |a: f64, b: f64| (a - b).abs() < 1e-6;
        same(p.letter_space_min, self.letter_min)
            && same(p.letter_space_max, self.letter_max)
            && same(p.glyph_scale_min, 1.0 - self.glyph)
            && same(p.glyph_scale_max, 1.0 + self.glyph)
            && p.single_word_justify == Align::Left
    }
    fn apply(&self, p: &mut ParaFormat) {
        p.para.letter_space_min = Some(self.letter_min);
        p.para.letter_space_max = Some(self.letter_max);
        p.para.glyph_scale_min = Some(1.0 - self.glyph);
        p.para.glyph_scale_max = Some(1.0 + self.glyph);
        // One long word alone on a line stays at the left instead of being spread across it.
        p.para.single_word_justify = Some(Align::Left);
    }
}

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "plugin.naturalSpacing",
        "Natural Spacing",
        ["Plug-ins"],
        None,
        "{strength?: gentle|normal|strong|off (default normal)} → {paragraphs} — justified paragraphs of the selected text or frames share wide word gaps with small letter-spacing and letter-width changes; off returns them to their style's values",
        has_text_or_frames,
        run
    )]
}

fn of(styles: &Styles, p: &ParaFormat) -> Option<Strength> {
    let (props, _) = styles.resolve_para(p);
    STRENGTHS.into_iter().find(|s| s.matches(&props))
}

/// The strength of the first selected paragraph: `"off"` without the plug-in's settings, `None`
/// without selected text.
pub fn current(s: &Session) -> Option<&'static str> {
    let doc = &s.active()?.doc;
    let t = format_targets_pub(s).into_iter().next()?;
    let story = doc.text_story(t.story, t.cell)?;
    let para = story.paras.get(story.para_at(t.range.start))?;
    Some(of(&doc.styles, para).map_or("off", |s| s.id))
}

/// Whether [`run`] changes `p`: turning on concerns justified paragraphs, turning off the ones
/// the plug-in set.
fn concerns(styles: &Styles, on: bool, p: &ParaFormat) -> bool {
    if on { styles.resolve_para(p).0.align.is_justified() } else { of(styles, p).is_some() }
}

fn count(s: &Session, targets: &[Target], on: bool) -> Result<usize> {
    let doc = &s.doc()?.doc;
    let mut n = 0;
    for t in targets {
        let Some(story) = doc.text_story(t.story, t.cell) else { continue };
        let (a, b) = (story.para_at(t.range.start), story.para_at(t.range.end.max(t.range.start)));
        n += story.paras.iter().take(b.saturating_add(1)).skip(a).filter(|p| concerns(&doc.styles, on, p)).count();
    }
    Ok(n)
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let name = match p.get("strength") {
        None | Some(Value::Null) => "normal",
        Some(v) => v.as_str().ok_or_else(|| bad(ID, "`strength` must be gentle, normal, strong or off"))?,
    };
    let strength = STRENGTHS.into_iter().find(|s| s.id == name);
    if strength.is_none() && name != "off" {
        return Err(bad(ID, format!("unknown strength `{name}`: use gentle, normal, strong or off")));
    }
    let targets = format_targets_pub(s);
    let paragraphs = count(s, &targets, strength.is_some())?;
    if paragraphs == 0 {
        return match strength {
            Some(_) => Err(bad(ID, "Natural Spacing works on justified text: choose one of the Justify alignments first")),
            None => Ok(json!({"paragraphs": 0})),
        };
    }
    s.edit(|d, _| {
        let styles = d.styles.clone();
        for t in &targets {
            let Some(story) = d.text_story_mut(t.story, t.cell) else { continue };
            story.format_paras(t.range.clone(), |p| {
                if !concerns(&styles, strength.is_some(), p) {
                    return;
                }
                if let Some(strength) = strength {
                    strength.apply(p);
                    return;
                }
                for key in KEYS {
                    let _ = p.para.set_json(key, &Value::Null);
                }
                // The paragraph style itself has the settings: override it with the defaults.
                if of(&styles, p).is_some() {
                    let plain = ParaProps::default();
                    p.para.letter_space_min = Some(plain.letter_space_min);
                    p.para.letter_space_max = Some(plain.letter_space_max);
                    p.para.glyph_scale_min = Some(plain.glyph_scale_min);
                    p.para.glyph_scale_max = Some(plain.glyph_scale_max);
                    p.para.single_word_justify = Some(plain.single_word_justify);
                }
            });
        }
        Ok(json!({"paragraphs": paragraphs}))
    })
}

#[cfg(test)]
mod tests;
