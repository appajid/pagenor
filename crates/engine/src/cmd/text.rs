//! Text editing (Type tool) and character/paragraph formatting.

use std::borrow::Cow;

mod caret_boundaries;
pub use caret_boundaries::{next_char, next_word, prev_char, prev_word};
use caret_boundaries::{prev_code_point, word_or_spaces_at};

use pagenor_compose as compose;
use pagenor_doc::story::floor_char_boundary;
use pagenor_doc::{CellAddr, CharAttrs, Content, ItemId, ParaAttrs, Selection, StoryId, TextSel};
use pagenor_geom::Point;
use serde_json::{Value, json};

use super::{CommandSpec, bad, bool_or, cmd, has_doc, has_text, has_text_or_frames, id_param, ok, point_param, str_param};
use crate::{Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(noundo "text.placeCaret", "Place Caret", [], None, "{frame, point: [x,y] (spread coords)} — converts empty frames to text frames", has_doc, |s, p| place(s, p, false)),
        cmd!(
            "text.release",
            "Release",
            [],
            None,
            "{frame, point, moved: bool, copy?: bool} — ends a press in text: a drag that started in the selected text moves (copy: duplicates) it to the point; a click places the caret",
            has_doc,
            release
        ),
        cmd!(noundo "text.extendTo", "Extend Text Selection", [], None, "{frame, point}", has_doc, |s, p| place(s, p, true)),
        cmd!(noundo "text.selectLine", "Select Line", [], None, "{frame, point} — the composed line under the point", has_doc, |s, p| select_at(s, p, "line")),
        cmd!(noundo "text.selectWord", "Select Word", [], None, "{frame, point} — the word (or run of spaces) under the point", has_doc, |s, p| {
            select_at(s, p, "word")
        }),
        cmd!(
            noundo "text.selectAt",
            "Select Text Unit",
            [],
            None,
            "{frame, point, unit: word|line|paragraph|story} — what a double, triple, quadruple or quintuple click selects: the word (or run of spaces) under the point, its line, paragraph or the whole story",
            has_doc,
            |s, p| select_at(s, p, str_param(p, "unit").unwrap_or("word"))
        ),
        cmd!(noundo "text.select", "Select Text", [], None, "{story, anchor, focus} (UTF-8 byte offsets into the story text, as find.find reports them: á or — counts 2 or 3)", has_doc, |s, p| {
            let sid = StoryId(p.get("story").and_then(Value::as_u64).unwrap_or(0));
            let st = s.doc_mut()?;
            let text = &st.doc.story(sid).ok_or_else(|| bad("text.select", "no such story"))?.text;
            let a = floor_char_boundary(text, p.get("anchor").and_then(Value::as_u64).unwrap_or(0) as usize);
            let f = floor_char_boundary(text, p.get("focus").and_then(Value::as_u64).map(|v| v as usize).unwrap_or(a));
            st.selection = Selection::text(TextSel { story: sid, anchor: a, focus: f, frame: None, cell: None });
            st.revision += 1;
            ok()
        }),
        cmd!("text.insert", "Type", [], None, "{text, raw?: bool (no typographer's quotes)} — replaces the selected text", has_text, insert),
        cmd!("text.delete", "Delete Text", [], None, "{forward?: bool, word?: bool}", has_text, delete),
        cmd!(noundo "text.move", "Move Caret", [], None, "{dir: left|right|up|down|lineStart|lineEnd|storyStart|storyEnd, extend?, word?}", has_text, move_caret),
        cmd!(noundo "text.exitToFrame", "Select Frame", [], None, "{}", has_doc, |s, _| {
            let st = s.doc_mut()?;
            if let Some(t) = st.selection.text.take() {
                let f = t.frame.or_else(|| st.doc.story(t.story).and_then(|x| x.frames.first().copied()));
                st.selection.items = f.into_iter().collect();
            }
            st.selection.cells = None;
            st.revision += 1;
            ok()
        }),
        cmd!(
            "story.setDirection",
            "Story Column Direction",
            ["Type", "Story Column Direction"],
            None,
            "{story?, direction: leftToRight|rightToLeft} — column progression, independent of paragraph direction",
            has_doc,
            |s, p| {
                let sid = story_of(s, p).ok_or_else(|| bad("story.setDirection", "no story"))?;
                let direction: pagenor_doc::TextDirection =
                    serde_json::from_value(p.get("direction").cloned().ok_or_else(|| bad("story.setDirection", "missing direction"))?)
                        .map_err(|e| bad("story.setDirection", e.to_string()))?;
                s.edit(|d, _| {
                    let st = d.story_mut(sid).ok_or(pagenor_doc::DocError::NoStory(sid))?;
                    st.direction = direction;
                    st.rev = st.rev.wrapping_add(1);
                    ok()
                })
            }
        ),
        cmd!("story.setText", "Set Story Text", [], None, "{story, text} — replace a story's whole text", has_doc, |s, p| {
            let sid = StoryId(p.get("story").and_then(Value::as_u64).ok_or_else(|| bad("story.setText", "missing story"))?);
            let text = super::text_param(p, "text");
            s.edit(|d, sel| {
                d.set_story_text(sid, &text)?;
                if let Some(t) = sel.text.as_mut().filter(|t| t.story == sid) {
                    t.anchor = floor_char_boundary(&text, t.anchor);
                    t.focus = floor_char_boundary(&text, t.focus);
                }
                ok()
            })
        }),
        cmd!(
            "story.replaceRange",
            "Edit Story",
            [],
            None,
            "{story, start, end, text} — replace a byte range keeping surrounding formatting",
            has_doc,
            |s, p| {
                let sid = StoryId(p.get("story").and_then(Value::as_u64).ok_or_else(|| bad("story.replaceRange", "missing story"))?);
                let offset = |v: u64| usize::try_from(v).map_err(|_| bad("story.replaceRange", format!("offset {v} is out of range")));
                let a = offset(p.get("start").and_then(Value::as_u64).unwrap_or(0))?;
                let b = match p.get("end").and_then(Value::as_u64) {
                    Some(v) => offset(v)?,
                    None => a,
                };
                let text = super::text_param(p, "text");
                s.edit(|d, sel| {
                    let st = d.story_mut(sid).ok_or(pagenor_doc::DocError::NoStory(sid))?;
                    let n = st.len();
                    if a > b || b > n || !st.text.is_char_boundary(a) || !st.text.is_char_boundary(b) {
                        let msg = format!("range {a}..{b} must be UTF-8 byte offsets on character boundaries, start <= end; the story is {n} bytes");
                        return Err(bad("story.replaceRange", msg));
                    }
                    replace_preserving_eof(st, a..b, &text, true, false);
                    let len = st.len();
                    if let Some(t) = sel.text.as_mut().filter(|t| t.story == sid) {
                        t.anchor = floor_char_boundary(&st.text, t.anchor);
                        t.focus = floor_char_boundary(&st.text, t.focus);
                    }
                    Ok(json!({"length": len}))
                })
            }
        ),
        cmd!(query "story.get", "Get Story", [], None, "{story? | frame?} → text, frames, paragraphs, vertical, lines, overset (the index in `text` where it stops fitting its frames, null when it all fits) and oversetChars (how many characters that leaves, as preflight reports them)", has_doc, |s, p| {
            let st = s.doc()?;
            let sid = story_of(s, p).ok_or_else(|| bad("story.get", "no story"))?;
            let mut v = st.doc.story_summary(sid).ok_or(pagenor_doc::DocError::NoStory(sid))?;
            let cs = s.cache.get(&st.doc, sid, None);
            // `overset` is where the text stops fitting, not how much is left over: the two were
            // read as the same number and disagreed with preflight's count (#1465).
            v["overset"] = json!(cs.overset_at);
            v["oversetChars"] = json!(cs
                .overset_at
                .map(|at| st.doc.stories.get(&sid).and_then(|story| story.text.get(at..)).unwrap_or("").chars().count()));
            v["lines"] = json!(cs.line_count());
            Ok(v)
        }),
        cmd!("type.fillWithPlaceholder", "Fill with Placeholder Text", ["Type"], None, "{frame?}", has_text_or_frames, fill_placeholder),
        cmd!(
            "type.char",
            "Character Formatting",
            [],
            None,
            "{attrs: {fontFamily?, fontStyle?, size?, leading?: {kind:auto}|{kind:points,value}, tracking?, kerning?, hScale?, vScale?, baselineShift?, fill?, capitalization?, underline?, …}}",
            has_text_or_frames,
            |s, p| format_chars(s, p.get("attrs").unwrap_or(p))
        ),
        cmd!(
            "type.para",
            "Paragraph Formatting",
            [],
            None,
            "{attrs: {align?, leftIndent?, firstLineIndent?, spaceBefore?, spaceAfter?, dropCapLines?, dropCapChars?, dropCapStyle?, dropCapAlignLeft?, dropCapScaleDescenders?, hyphenate?: bool (default true), composer?, tabs?, …}}",
            has_text_or_frames,
            |s, p| format_paras(s, p.get("attrs").unwrap_or(p))
        ),
        cmd!("type.align", "Align", [], None, "{align: left|center|right|leftJustified|…|null} (required)", has_text_or_frames, |s, p| {
            let align = p.get("align").cloned().ok_or_else(|| bad("type.align", "`align` required"))?;
            format_paras(s, &json!({ "align": align }))
        }),
        cmd!("type.alignLeft", "Align Left", [], Some("Cmd+Shift+L"), "{}", has_text_or_frames, |s, _| format_paras(s, &json!({"align": "left"}))),
        cmd!("type.alignCenter", "Align Center", [], Some("Cmd+Shift+C"), "{}", has_text_or_frames, |s, _| format_paras(
            s,
            &json!({"align": "center"})
        )),
        cmd!("type.alignRight", "Align Right", [], Some("Cmd+Shift+R"), "{}", has_text_or_frames, |s, _| format_paras(s, &json!({"align": "right"}))),
        cmd!("type.justify", "Justify Left", [], Some("Cmd+Shift+J"), "{}", has_text_or_frames, |s, _| format_paras(
            s,
            &json!({"align": "leftJustified"})
        )),
        cmd!(
            "type.bold",
            "Bold",
            [],
            Some("Cmd+Shift+B"),
            "{on?: bool} — the family's bold style, keeping italic (style linking); toggles when `on` is left out",
            has_text_or_frames,
            |s, p| link_style(s, p, true)
        ),
        cmd!(
            "type.italic",
            "Italic",
            [],
            Some("Cmd+Shift+I"),
            "{on?: bool} — the family's italic style, keeping the weight (style linking); toggles when `on` is left out",
            has_text_or_frames,
            |s, p| link_style(s, p, false)
        ),
        cmd!("type.underline", "Underline", [], Some("Cmd+Shift+U"), "{}", has_text_or_frames, |s, _| format_chars(s, &json!({"underline": true}))),
        cmd!("type.allCaps", "All Caps", [], Some("Cmd+Shift+K"), "{}", has_text_or_frames, |s, _| format_chars(
            s,
            &json!({"capitalization": "allCaps"})
        )),
        cmd!(
            "type.tateChuYoko",
            "Tate-Chu-Yoko",
            [],
            None,
            "{on?: bool} — set the selected text horizontally within one em of a vertical line (toggles by default)",
            has_text_or_frames,
            |s, p| {
                let on = match p.get("on").and_then(Value::as_bool) {
                    Some(v) => v,
                    None => !format_targets(s).first().is_some_and(|t| {
                        s.doc().ok().and_then(|d| d.doc.text_story(t.story, t.cell)).is_some_and(|st| {
                            let at = if t.range.is_empty() { t.range.start } else { t.range.start + 1 };
                            caret_typing_format(s, st, at, t.cell.is_none() && t.range.is_empty()).over.tate_chu_yoko == Some(true)
                        })
                    }),
                };
                format_chars(s, &json!({"tate_chu_yoko": on}))
            }
        ),
        cmd!(
            "type.ruby",
            "Ruby",
            [],
            None,
            "{text} — the reading set over the selected text (one group); empty removes it",
            has_text_or_frames,
            |s, p| { format_chars(s, &json!({"ruby": str_param(p, "text").unwrap_or("")})) }
        ),
        cmd!(
            "type.kenten",
            "Kenten",
            [],
            None,
            "{on?: bool} — emphasis dots over the selected characters (toggles by default)",
            has_text_or_frames,
            |s, p| {
                let on = match p.get("on").and_then(Value::as_bool) {
                    Some(v) => v,
                    None => !format_targets(s).first().is_some_and(|t| {
                        s.doc().ok().and_then(|d| d.doc.text_story(t.story, t.cell)).is_some_and(|st| {
                            let at = if t.range.is_empty() { t.range.start } else { t.range.start + 1 };
                            caret_typing_format(s, st, at, t.cell.is_none() && t.range.is_empty()).over.kenten == Some(true)
                        })
                    }),
                };
                format_chars(s, &json!({"kenten": on}))
            }
        ),
        cmd!(
            "type.storyDirection",
            "Story Direction",
            [],
            None,
            "{vertical: bool} — the stories of the text selection or the selected frames: vertical lines run top to bottom and follow each other right to left, in every frame of the thread",
            has_text_or_frames,
            story_direction
        ),
        cmd!("type.sizeUp", "Increase Point Size", [], Some("Cmd+Shift+."), "{}", has_text_or_frames, |s, _| step_size(s, 2.0)),
        cmd!("type.sizeDown", "Decrease Point Size", [], Some("Cmd+Shift+,"), "{}", has_text_or_frames, |s, _| step_size(s, -2.0)),
        cmd!(
            "type.leadingStep",
            "Leading Step",
            [],
            None,
            "{amount?: points (default 2; negative tightens)} — step each selected run from its own resolved leading; Auto starts from font size times the paragraph Auto Leading fraction",
            has_text_or_frames,
            |s, p| {
                let amount = match p.get("amount") {
                    None | Some(Value::Null) => 2.0,
                    Some(v) => v.as_f64().ok_or_else(|| bad("type.leadingStep", "amount must be a number"))?,
                };
                leading_step(s, amount)
            }
        ),
        cmd!(
            "type.changeCase",
            "Change Case",
            ["Type"],
            None,
            "{case: upper|lower|title|sentence} — the selected text, or the stories of selected frames (formatting kept)",
            has_text_or_frames,
            change_case
        ),
        cmd!(
            "type.openType",
            "OpenType",
            [],
            None,
            "{feature?: dlig|frac|ordn|swsh|titl|calt|zero|ssNN|any tag, on?: bool (default: toggle), figures?: tabularLining|proportionalOldstyle|proportionalLining|tabularOldstyle|default, stylisticSets?: [1–20]} → {features, figures}",
            has_text_or_frames,
            open_type
        ),
        cmd!(
            "style.breakLink",
            "Break Link to Style",
            [],
            None,
            "{kind: paragraph|character} — the selected text keeps its look as local formatting, with [No Paragraph Style] / [None]",
            has_text_or_frames,
            break_link
        ),
        cmd!(
            query "type.selectionAttrs",
            "Selection Attributes",
            [],
            None,
            "{mixed?: bool} → resolved character/paragraph attributes at the text selection; with mixed, paraMixed lists the paragraph attributes that differ across the selected paragraphs",
            has_doc,
            selection_attrs
        ),
    ]
}

pub(crate) fn story_of(s: &Session, p: &Value) -> Option<StoryId> {
    let st = s.active()?;
    if let Some(v) = p.get("story").and_then(Value::as_u64) {
        return Some(StoryId(v));
    }
    let frame = id_param(p, "frame").or_else(|| st.selection.items.first().copied());
    if let Some(f) = frame {
        return st.doc.item(f).and_then(|i| i.text_frame()).map(|t| t.story);
    }
    st.selection.text.map(|t| t.story)
}

/// Story byte at spread point `pt` in text frame `frame` (in a table cell's story when the point is in a cell).
fn hit_byte(s: &Session, frame: ItemId, pt: Point) -> Option<(StoryId, usize, Option<CellAddr>)> {
    hit_byte_with(s, frame, pt, compose::hit)
}

/// [`hit_byte`] with the hit test: [`compose::hit`] (caret position) or [`compose::hit_char`]
/// (the character under the point).
fn hit_byte_with(
    s: &Session,
    frame: ItemId,
    pt: Point,
    hit: fn(&compose::ComposedStory, usize, Point) -> Option<usize>,
) -> Option<(StoryId, usize, Option<CellAddr>)> {
    let st = s.active()?;
    let loc = st.doc.find(frame)?;
    let it = st.doc.item_at(&loc)?;
    let sid = it.text_frame()?.story;
    let xf = st.doc.parent_xf(&loc) * st.doc.text_xf(it);
    let inner = xf.inverse() * pt;
    let cs = s.cache.get(&st.doc, sid, None);
    let fi = cs.frames.iter().position(|f| f.frame == frame)?;
    if let Some((table, row, col, b)) = compose::hit_cell_with(&cs, fi, inner, hit) {
        return Some((sid, b, Some(CellAddr { table, row, col })));
    }
    if let Some((id, b)) = compose::hit_note_with(&cs, fi, inner, hit) {
        return Some((sid, b, Some(CellAddr::footnote(id))));
    }
    let b = hit(&cs, fi, inner).unwrap_or(0);
    Some((sid, b, None))
}

/// Select the word, line, paragraph or story at `point` in `frame` (multiple clicks).
fn select_at(s: &mut Session, p: &Value, unit: &str) -> Result<Value> {
    const ID: &str = "text.selectAt";
    let frame = id_param(p, "frame").ok_or_else(|| bad(ID, "missing frame"))?;
    let pt = point_param(p, "point").unwrap_or(Point::ZERO);
    let (sid, b, cell) = hit_byte_with(s, frame, pt, compose::hit_char).ok_or_else(|| bad(ID, "not a text frame"))?;
    let st = s.doc()?;
    let story = st.doc.text_story(sid, cell).ok_or(pagenor_doc::DocError::NoStory(sid))?;
    let text = story.text.as_str();
    let b = floor_char_boundary(text, b);
    let (a, e) = match unit {
        "word" => word_or_spaces_at(text, b),
        "line" => {
            let cs = s.cache.get(&st.doc, sid, None);
            line_at(&text_composition(cs, cell), b).unwrap_or((b, b))
        }
        "paragraph" => story.para_ranges().get(story.para_at(b)).map_or((b, b), |r| (r.start, r.end)),
        "story" => (0, text.len()),
        other => return Err(bad(ID, format!("unknown unit `{other}` (word, line, paragraph or story)"))),
    };
    s.text_drag = false;
    let st = s.doc_mut()?;
    st.selection = Selection::text(TextSel { story: sid, anchor: a, focus: e, frame: Some(frame), cell });
    st.revision += 1;
    Ok(json!({"story": sid.0, "anchor": a, "focus": e}))
}

/// The composition whose lines hold a story's text: the story's own, a table cell's or a footnote's.
fn text_composition(cs: std::sync::Arc<compose::ComposedStory>, cell: Option<CellAddr>) -> std::sync::Arc<compose::ComposedStory> {
    match cell {
        Some(c) if c.footnote_id().is_some() => compose::find_note(&cs, c.row as u64).map(|(_, n)| n.text.clone()).unwrap_or(cs),
        Some(c) => compose::find_cell(&cs, c.table, c.row, c.col).map(|(_, _, pc)| pc.text.clone()).unwrap_or(cs),
        None => cs,
    }
}

/// The composed line holding the character at byte `pos`.
fn line_at(cs: &compose::ComposedStory, pos: usize) -> Option<(usize, usize)> {
    let lines = || cs.frames.iter().flat_map(|f| f.lines.iter());
    lines().find(|l| l.range.contains(&pos)).map(|l| (l.range.start, l.range.end)).or_else(|| line_of(cs, pos))
}

fn place(s: &mut Session, p: &Value, extend: bool) -> Result<Value> {
    let frame = id_param(p, "frame").ok_or_else(|| bad("text.placeCaret", "missing frame"))?;
    let pt = point_param(p, "point").unwrap_or(Point::ZERO);
    // Empty frames become text frames.
    let needs_convert = s.doc()?.doc.item(frame).is_some_and(|i| matches!(i.content, Content::Unassigned));
    if needs_convert
        && s.doc()?.doc.item(frame).is_some_and(|it| it.locked || s.doc().is_ok_and(|st| st.doc.layer(it.layer).is_some_and(|l| l.locked)))
    {
        return Err(bad("text.placeCaret", "the frame is locked"));
    }
    if needs_convert {
        s.execute("object.content", &json!({"ids": [frame.0], "type": "text"}))?;
    }
    let (sid, mut b, cell) = hit_byte(s, frame, pt).ok_or_else(|| bad("text.placeCaret", "not a text frame"))?;
    if extend && cell.is_none() {
        let st = s.doc()?;
        let cs = s.cache.get(&st.doc, sid, None);
        if let Some(loc) = st.doc.find(frame)
            && let Some(it) = st.doc.item_at(&loc)
            && let Some(fi) = cs.frames.iter().position(|f| f.frame == frame)
        {
            let inner = (st.doc.parent_xf(&loc) * st.doc.text_xf(it)).inverse() * pt;
            // Only selection extension beyond a hard paragraph end includes its separator.
            // Ordinary caret placement, soft wraps, forced breaks and EOF keep compose::hit's result.
            if extend
                && st.doc.story(sid).is_some_and(|story| story.text.as_bytes().get(b) == Some(&b'\n'))
                && cs.frames.get(fi).is_some_and(|f| {
                    f.lines.iter().any(|l| {
                        if !l.last_in_para || l.range.end != b {
                            return false;
                        }
                        let end = compose::caret_x(l, b);
                        // Glyphs stay in source order: the final source cluster sets the end's direction.
                        let rtl = l.glyphs.iter().rev().find(|g| g.len > 0).map(|g| g.rtl).unwrap_or_else(|| {
                            // Glyphless lines take their effective paragraph direction, including style inheritance.
                            st.doc
                                .story(sid)
                                .and_then(|story| story.paras.get(l.para))
                                .is_some_and(|p| st.doc.styles.resolve_para(p).0.direction == pagenor_doc::TextDirection::RightToLeft)
                        });
                        // Ignore affine forward/inverse noise at an exactly mapped caret.
                        let past = if rtl { end - inner.x } else { inner.x - end };
                        past > pagenor_geom::EPS
                    })
                })
            {
                b = b.saturating_add(1);
            }
        }
    }
    // Drag and drop: a press inside the selected text keeps it (to be dragged).
    if !extend {
        s.text_drag = s.doc()?.selection.text.is_some_and(|t| t.story == sid && t.cell == cell && !t.range().is_empty() && t.range().contains(&b));
        if s.text_drag {
            return Ok(json!({"story": sid.0, "dragging": true}));
        }
    } else if s.text_drag {
        return Ok(json!({"story": sid.0, "dragging": true}));
    }
    let st = s.doc_mut()?;
    // Dragging from one cell into another selects cells.
    if extend
        && let (Some(t), Some(c)) = (st.selection.text, cell)
        && let Some(a) = t.cell
        && t.story == sid
        && a.table == c.table
        && (a.row, a.col) != (c.row, c.col)
    {
        let range = pagenor_doc::CellRange::new(a.row, a.col, c.row, c.col);
        st.selection.cells = Some(pagenor_doc::TableSel { story: sid, table: c.table, range });
        st.revision += 1;
        return Ok(json!({"story": sid.0, "cells": range}));
    }
    let t = match (extend, st.selection.text) {
        (true, Some(t)) if t.story == sid && t.cell == cell => TextSel { focus: b, frame: Some(frame), ..t },
        _ => TextSel { story: sid, anchor: b, focus: b, frame: Some(frame), cell },
    };
    st.selection = Selection::text(t);
    st.revision += 1;
    Ok(json!({"story": sid.0, "pos": b, "cell": cell}))
}

fn release(s: &mut Session, p: &Value) -> Result<Value> {
    if !std::mem::take(&mut s.text_drag) {
        return ok();
    }
    let frame = id_param(p, "frame").ok_or_else(|| bad("text.release", "missing frame"))?;
    let pt = point_param(p, "point").unwrap_or(Point::ZERO);
    if !p.get("moved").and_then(Value::as_bool).unwrap_or(false) {
        // A click in the selection: the caret goes there.
        s.doc_mut()?.selection.text = None;
        return place(s, &json!({"frame": frame.0, "point": [pt.x, pt.y]}), false);
    }
    let copy = p.get("copy").and_then(Value::as_bool).unwrap_or(false);
    let Some(t) = s.doc()?.selection.text else { return ok() };
    let Some((sid, b, cell)) = hit_byte(s, frame, pt) else { return ok() };
    let r = t.range();
    if sid != t.story || cell != t.cell || (r.contains(&b) && !copy) {
        return ok();
    }
    let source = s.doc()?.doc.clone();
    s.edit(|d, sel| {
        let mut piece = d.text_story(sid, cell).ok_or(pagenor_doc::DocError::NoStory(sid))?.extract(r.clone());
        if copy {
            // The originals stay: objects anchored in the copy need ids of their own.
            let (items, stories) = super::object::renumber_slice(d, &source, &mut piece)
                .ok_or_else(|| pagenor_doc::DocError::Invalid("The text nests too deeply to copy".into()))?;
            super::object::settle_copies(d, &source, &items, &stories, super::object::CopyFrom::SameDocument);
        }
        let st = d.text_story_mut(sid, cell).ok_or(pagenor_doc::DocError::NoStory(sid))?;
        piece.slice_has_eof_stage = cell.is_none() && r.end == st.len() && st.text.ends_with('\n');
        let mut at = b;
        let moves_tail_earlier = cell.is_none() && !copy && r.end == st.len() && at < r.start;
        if cell.is_none() {
            prepare_outer_formatted_slice(&mut piece);
            prepare_formatted_insert(st, b, &piece.text);
        }
        if !copy {
            st.delete(r.clone());
            if at > r.start {
                at -= r.len().min(at - r.start);
            }
        }
        let end = st.insert_story(at, &piece);
        if moves_tail_earlier {
            // Stage only the final result, not an EOF temporarily exposed before reinsertion.
            stage_new_eof(st);
        }
        if !copy {
            // Cross-references to the anchors of moved text keep pointing at them.
            st.restore_anchor_ids(at, &piece);
        }
        if cell.is_none() && end.saturating_sub(at) == r.len() {
            drag_text_links(d, sid, r.clone(), at, copy);
        }
        sel.text = Some(TextSel { story: sid, anchor: at, focus: end, frame: Some(frame), cell });
        Ok(json!({"moved": piece.text.len(), "at": at}))
    })
}

/// The hyperlinks on story `sid` after its text `r` was dragged to `at` (counted without the moved
/// text), or copied there: each stays on the words it was on. The dragged part of a link that also
/// covers other text gets a link of its own, and so does a copied part.
fn drag_text_links(d: &mut pagenor_doc::Document, sid: pagenor_doc::StoryId, r: std::ops::Range<usize>, at: usize, copy: bool) {
    use pagenor_doc::HyperlinkSource;
    let len = r.len();
    // Where a position outside the dragged text was before it went in at `at`.
    let left = |p: usize| if copy { p } else { p - p.saturating_sub(r.start).min(len) };
    let mut added = Vec::new();
    for h in &mut d.hyperlinks {
        let HyperlinkSource::Text { story, start, end } = &mut h.source else { continue };
        if *story != sid || *start >= *end {
            continue;
        }
        let (s, e) = (*start, *end);
        let dragged = s.max(r.start)..e.min(r.end);
        let dragged = (!dragged.is_empty()).then(|| at + (dragged.start - r.start)..at + (dragged.end - r.start));
        let (ls, le) = (left(s), left(e));
        if ls >= le {
            // All of it moved.
            if let Some(to) = dragged {
                (*start, *end) = (to.start, to.end);
            }
            continue;
        }
        (*start, *end) = (if ls >= at { ls + len } else { ls }, if le > at { le + len } else { le });
        if let Some(to) = dragged.filter(|to| to.start < *start || to.end > *end) {
            added.push(pagenor_doc::Hyperlink { source: HyperlinkSource::Text { story: sid, start: to.start, end: to.end }, ..h.clone() });
        }
    }
    for mut h in added {
        h.id = d.alloc();
        d.hyperlinks.push(h);
    }
}

pub(super) fn insert(s: &mut Session, p: &Value) -> Result<Value> {
    let text = super::text_param(p, "text");
    // Tab in a table cell moves to the next cell (Shift-Tab: `table.prevCell`).
    if text == "\t" && s.doc()?.selection.text.is_some_and(|t| t.cell.is_some()) {
        return super::table::step_cell(s, true);
    }
    let raw = p.get("raw").and_then(Value::as_bool).unwrap_or(false);
    let text = if s.prefs.typographers_quotes && !raw { smart_quotes(s, &text) } else { text };
    let tracking = s.doc()?.doc.settings.track_changes;
    let autocorrect = (s.prefs.autocorrect && !tracking && !raw).then(|| s.prefs.autocorrect_list.clone());
    let typing = typing_format(s).cloned();
    s.typing_format = None;
    s.edit(|d, sel| {
        let t = sel.text.ok_or_else(|| bad("text.insert", "no insertion point"))?;
        let st = d.text_story_mut(t.story, t.cell).ok_or(pagenor_doc::DocError::NoStory(t.story))?;
        let r = t.range();
        let mut r = r.start.min(st.len())..r.end.min(st.len());
        // Between a break character and its return is the end of that paragraph: typing there goes
        // to the start of the next one.
        if r.is_empty()
            && st.text.get(r.start..).is_some_and(|t| t.starts_with('\n'))
            && st.text.get(..r.start).and_then(|t| t.chars().next_back()).is_some_and(pagenor_doc::is_break_char)
        {
            r = r.start + 1..r.start + 1;
        }
        // Autocorrect: a word ended by a space or punctuation is looked up.
        if let Some(list) = &autocorrect
            && r.is_empty()
            && text.chars().count() == 1
            && text.chars().all(|c| c.is_whitespace() || c.is_ascii_punctuation())
        {
            let before = &st.text[..r.start];
            let ws = before.char_indices().rev().take_while(|(_, c)| c.is_alphabetic()).last().map(|(i, _)| i);
            if let Some(ws) = ws {
                let word = &before[ws..];
                if let Some((_, to)) = list.iter().find(|(from, _)| from.eq_ignore_ascii_case(word)) {
                    let to = if word.chars().next().is_some_and(char::is_uppercase) {
                        let mut c = to.chars();
                        c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
                    } else {
                        to.clone()
                    };
                    replace_preserving_eof(st, ws..r.start, &to, t.cell.is_none(), false);
                    r = ws + to.len()..ws + to.len();
                }
            }
        }
        // A column, frame or page break ends its paragraph.
        let mut text = if text.contains(pagenor_doc::is_break_char) {
            pagenor_doc::end_paragraphs_at_breaks(&text, st.text.get(r.end..).and_then(|t| t.chars().next()))
        } else {
            text.clone()
        };
        // Typing next to a table anchor starts a paragraph of its own.
        let mut trail = 0;
        if t.cell.is_none() && !text.is_empty() && st.table_at(r.start).is_some() {
            let pi = st.para_at(r.start);
            let pr = st.para_ranges()[pi].clone();
            let anchor_at = pr.start + st.text[pr.clone()].find(pagenor_doc::TABLE_ANCHOR).unwrap_or(0);
            if r.start <= anchor_at {
                if !text.ends_with('\n') {
                    text.push('\n');
                    trail = 1;
                }
            } else if !text.starts_with('\n') {
                text.insert(0, '\n');
            }
        }
        let end = replace_preserving_eof(st, r, &text, t.cell.is_none(), tracking);
        if let Some(f) = &typing
            && !text.is_empty()
        {
            st.format_chars(end - text.len()..end, |fmt| apply_typing_format(fmt, f));
            if t.cell.is_none() && end == st.len() && text.ends_with('\n') {
                let mut over = st.char_format_at(end).over.clone();
                over.change = None;
                if let Some(pf) = st.paras.last_mut() {
                    pf.chars = over;
                }
            }
        }
        let pos = end - trail;
        sel.text = Some(TextSel { anchor: pos, focus: pos, ..t });
        Ok(json!({"pos": pos}))
    })
}

// Share the existing typing splice with Story Editor's explicit range edits.
// Callers retain their own selection, quoting, autocorrect and Track Changes policies.
pub(super) fn replace_preserving_eof(st: &mut pagenor_doc::Story, r: std::ops::Range<usize>, text: &str, outer: bool, tracking: bool) -> usize {
    let eof_chars = if outer && r.is_empty() && blank_eof(st, r.start) {
        st.paras.last().filter(|pf| !pf.chars.is_empty() || pf.eof_inherited_chars.is_some()).map(|pf| pf.chars.clone())
    } else {
        None
    };
    let eof_para = st.paras.len().saturating_sub(1);
    let replaces_tail = outer && !r.is_empty() && r.end == st.len();
    // A newly created blank EOF keeps sparse direct attrs and its live named style.
    let continuation = if outer && r.is_empty() && r.start == st.len() && text.ends_with('\n') {
        st.paras.last().map(|pf| {
            let fmt = match &eof_chars {
                Some(a) => eof_typing_format(st, r.start, a),
                None => st.char_format_at(r.start).clone(),
            };
            eof_continuation_chars(pf, &fmt, blank_eof(st, r.start))
        })
    } else {
        None
    };
    if tracking && outer {
        // Track Changes: replaced text is marked deleted, typing inserted after it.
        let at = super::changes::mark_deleted(st, r.clone());
        let mut fmt = match &eof_chars {
            Some(a) => eof_typing_format(st, at, a),
            None => st.char_format_at(at).clone(),
        };
        fmt.over.change = Some(pagenor_doc::ChangeMark::Inserted);
        if !r.is_empty() {
            // Removing tracked insertions may expose an EOF stage that these bytes consume.
            prepare_formatted_insert(st, at, text);
        }
        st.insert_with(at, text, fmt);
        finish_eof_insert(st, eof_para, text, eof_chars.is_some(), continuation);
        if replaces_tail && !text.is_empty() {
            stage_new_eof(st);
        }
        return at + text.len();
    }
    if let Some(a) = &eof_chars {
        let fmt = eof_typing_format(st, r.start, a);
        st.insert_with(r.start, text, fmt);
    } else {
        st.replace(r.clone(), text);
    }
    finish_eof_insert(st, eof_para, text, eof_chars.is_some(), continuation);
    if replaces_tail {
        stage_new_eof(st);
    }
    r.start + text.len()
}

// Named styles remain bound to the LF run; only direct typing attrs live on a blank EOF.
fn eof_typing_format(st: &pagenor_doc::Story, pos: usize, over: &CharAttrs) -> pagenor_doc::CharFormat {
    pagenor_doc::CharFormat { style: st.char_format_at(pos).style.clone(), over: over.clone() }
}

// Read the same typing format for queries and language-sensitive input.
// Ordinary positions and child stories keep borrowing their existing run.
pub(super) fn story_typing_format(st: &pagenor_doc::Story, pos: usize, outer: bool) -> Cow<'_, pagenor_doc::CharFormat> {
    if outer
        && blank_eof(st, pos)
        && let Some(pf) = st.paras.last().filter(|pf| !pf.chars.is_empty() || pf.eof_inherited_chars.is_some())
    {
        Cow::Owned(eof_typing_format(st, pos, &pf.chars))
    } else {
        Cow::Borrowed(st.char_format_at(pos))
    }
}

fn caret_typing_format<'a>(s: &Session, story: &'a pagenor_doc::Story, pos: usize, outer: bool) -> Cow<'a, pagenor_doc::CharFormat> {
    let format = story_typing_format(story, pos, outer);
    if let Some(pending) = typing_format(s) {
        let mut format = format.into_owned();
        apply_typing_format(&mut format, pending);
        Cow::Owned(format)
    } else {
        format
    }
}

fn eof_continuation_chars(pf: &pagenor_doc::ParaFormat, fmt: &pagenor_doc::CharFormat, was_blank_eof: bool) -> (CharAttrs, Option<CharAttrs>) {
    // Paragraph defaults are inherited below the named character style. Keep them
    // separate even when an explicit typing choice happens to have the same value.
    let inherited = pf.eof_inherited_chars.clone().or_else(|| (!was_blank_eof && !pf.chars.is_empty()).then(|| pf.chars.clone()));
    let mut over = fmt.over.clone();
    // Changes describe inserted bytes, not an as-yet empty paragraph.
    over.change = None;
    (over, inherited)
}

// Deletion or selected replacement can expose an ordinary paragraph as a new
// blank EOF. Preserve its genuine defaults below the surviving/inserted LF format.
fn stage_new_eof(st: &mut pagenor_doc::Story) {
    if !blank_eof(st, st.len()) {
        return;
    }
    let fmt = st.char_format_at(st.len()).clone();
    if let Some(pf) = st.paras.last_mut() {
        let (over, inherited) = eof_continuation_chars(pf, &fmt, false);
        pf.chars = over;
        pf.eof_inherited_chars = inherited;
    }
}

pub(super) fn delete_preserving_eof(st: &mut pagenor_doc::Story, range: std::ops::Range<usize>, outer: bool) {
    let old_len = st.len();
    // If the old final LF survives, its existing EOF stage remains authoritative.
    let new_eof = outer && (!blank_eof(st, old_len) || range.end >= old_len);
    st.delete(range);
    if new_eof && st.len() != old_len {
        stage_new_eof(st);
    }
}

// A clipped or child-story slice can end with genuine paragraph defaults. At the
// outer transfer boundary, keep that baseline below the actual copied LF format.
// insert_story restores it if destination bytes consume the new EOF; otherwise
// the existing typing, formatted-insert and table consumers restore it later.
pub(super) fn prepare_outer_formatted_slice(slice: &mut pagenor_doc::Story) {
    if slice.slice_has_eof_stage || !slice.text.ends_with('\n') {
        return;
    }
    let fmt = slice.char_format_at(slice.len()).clone();
    let Some(pf) = slice.paras.last_mut().filter(|pf| !pf.chars.is_empty() && pf.eof_inherited_chars.is_none()) else { return };
    let (over, inherited) = eof_continuation_chars(pf, &fmt, false);
    pf.chars = over;
    pf.eof_inherited_chars = inherited;
    slice.slice_has_eof_stage = true;
}

// Formatted insertion keeps the source runs, so the destination's typing attrs must
// not become paragraph defaults. Call before deletion: replacing ordinary paragraph
// text can also leave a blank EOF, but its paragraph defaults are not a typing stage.
// Callers restrict this to story text; cell/note paragraphs retain their existing policy.
pub(super) fn prepare_formatted_insert(st: &mut pagenor_doc::Story, pos: usize, text: &str) {
    if !text.is_empty()
        && blank_eof(st, pos)
        && let Some(pf) = st.paras.last_mut()
    {
        pf.chars = pf.eof_inherited_chars.take().unwrap_or_default();
    }
}

// Generated markers consume the outer typing stage just like typed bytes.
// Any note body is initialized separately and keeps its own paragraph defaults.
pub(super) fn prepare_eof_marker(st: &mut pagenor_doc::Story, pos: usize, marker: char) -> Option<pagenor_doc::CharFormat> {
    if !blank_eof(st, pos) {
        return None;
    }
    let pf = st.paras.last().filter(|pf| !pf.chars.is_empty() || pf.eof_inherited_chars.is_some())?;
    let fmt = eof_typing_format(st, pos, &pf.chars);
    prepare_formatted_insert(st, pos, &marker.to_string());
    Some(fmt)
}

// Blank-EOF overrides are a persisted typing format. Once a paragraph gains bytes,
// its inserted runs own that format so a range clear can return to the paragraph style.
fn finish_eof_insert(st: &mut pagenor_doc::Story, first: usize, text: &str, staged: bool, continuation: Option<(CharAttrs, Option<CharAttrs>)>) {
    if staged {
        // An LF consumes its former EOF's stage; a trailing blank EOF stays staged below.
        for (k, segment) in text.split_inclusive('\n').enumerate() {
            if !segment.is_empty()
                && let Some(pf) = st.paras.get_mut(first + k)
            {
                pf.chars = pf.eof_inherited_chars.take().unwrap_or_default();
            }
        }
    }
    if let Some((over, inherited)) = continuation
        && let Some(pf) = st.paras.last_mut()
    {
        pf.chars = over;
        pf.eof_inherited_chars = inherited;
    }
}

fn smart_quotes(s: &Session, text: &str) -> String {
    if !text.contains(['"', '\'']) {
        return text.to_string();
    }
    let prev = s
        .active()
        .and_then(|st| {
            let t = st.selection.text?;
            let story = st.doc.text_story(t.story, t.cell)?;
            story.text[..t.range().start.min(story.len())].chars().last()
        })
        .unwrap_or(' ');
    // The language at the insertion point picks the quote marks.
    let language = s
        .active()
        .and_then(|st| {
            let t = st.selection.text?;
            let story = st.doc.text_story(t.story, t.cell)?;
            let pos = t.range().start.min(story.len());
            let pi = story.para_at(pos).min(story.paras.len().saturating_sub(1));
            let base = st.doc.styles.resolve_para(story.paras.get(pi)?).1;
            let mut fmt = story_typing_format(story, pos, t.cell.is_none() && t.is_caret()).into_owned();
            if let Some(f) = typing_format(s) {
                apply_typing_format(&mut fmt, f);
            }
            Some(st.doc.styles.resolve_char(&base, &fmt).language)
        })
        .unwrap_or_default();
    let [dq_open, dq_close, sq_open, sq_close] = quote_marks(&language);
    let mut out = String::with_capacity(text.len());
    let mut last = prev;
    for c in text.chars() {
        let open = last.is_whitespace() || matches!(last, '(' | '[' | '{' | '\u{2014}' | '\u{2013}');
        let r = match c {
            '"' => {
                if open {
                    dq_open
                } else {
                    dq_close
                }
            }
            '\'' => {
                if open {
                    sq_open
                } else {
                    // An apostrophe inside a word stays an apostrophe.
                    if last.is_alphanumeric() { '\u{2019}' } else { sq_close }
                }
            }
            c => c,
        };
        out.push(r);
        last = c;
    }
    out
}

/// Typographer's quotes of a language (a name or locale code, see
/// [`pagenor_doc::language_tag`]): [double open, double close, single open, single close].
pub fn quote_marks(language: &str) -> [char; 4] {
    const ENGLISH: [char; 4] = ['\u{201C}', '\u{201D}', '\u{2018}', '\u{2019}'];
    let Some(tag) = pagenor_doc::language_tag(language) else { return ENGLISH };
    // Swiss German, French and Italian use guillemets.
    if tag.ends_with("-CH") {
        return ['\u{00AB}', '\u{00BB}', '\u{2039}', '\u{203A}'];
    }
    match tag {
        "zh-Hans" => return ENGLISH,
        "zh" | "zh-Hant" => return ['\u{300C}', '\u{300D}', '\u{300E}', '\u{300F}'],
        _ => {}
    }
    match pagenor_doc::language_subtag(tag) {
        "de" | "cs" | "sk" | "bg" | "lt" => ['\u{201E}', '\u{201C}', '\u{201A}', '\u{2018}'],
        "fr" | "ru" | "uk" | "no" | "nb" | "nn" | "el" => ['\u{00AB}', '\u{00BB}', '\u{2039}', '\u{203A}'],
        "es" | "it" | "pt" | "ca" => ['\u{00AB}', '\u{00BB}', '\u{201C}', '\u{201D}'],
        "nl" | "pl" | "ro" | "hu" | "hr" => ['\u{201E}', '\u{201D}', '\u{201A}', '\u{2019}'],
        "sv" | "fi" => ['\u{201D}', '\u{201D}', '\u{2019}', '\u{2019}'],
        "da" => ['\u{00BB}', '\u{00AB}', '\u{203A}', '\u{2039}'],
        "ja" => ['\u{300C}', '\u{300D}', '\u{300E}', '\u{300F}'],
        _ => ENGLISH,
    }
}

pub(crate) fn delete_selection(s: &mut Session) -> Result<Value> {
    let st = s.doc()?;
    let tracking = st.doc.settings.track_changes;
    let t = st.selection.text.ok_or_else(|| bad("text.delete", "no text"))?;
    let start = t.range().start;
    let r = st.doc.text_story(t.story, t.cell).map_or(t.range(), |story| keep_table_return(&story.text, t.range()));
    if r.is_empty() {
        // Only a table's return, or nothing, was to go: the document is not edited.
        return place_caret(s, TextSel { anchor: start, focus: start, ..t });
    }
    s.edit(|d, sel| {
        if let Some(st) = d.text_story_mut(t.story, t.cell) {
            if tracking && t.cell.is_none() {
                super::changes::mark_deleted(st, r.clone());
            } else {
                delete_preserving_eof(st, r.clone(), t.cell.is_none());
            }
        }
        sel.text = Some(TextSel { anchor: r.start, focus: r.start, ..t });
        ok()
    })
}

/// Move the caret without editing the document, so there is nothing to undo.
fn place_caret(s: &mut Session, caret: TextSel) -> Result<Value> {
    let st = s.doc_mut()?;
    st.selection.text = Some(caret);
    st.revision = st.revision.saturating_add(1);
    ok()
}

fn delete(s: &mut Session, p: &Value) -> Result<Value> {
    let forward = bool_or(p, "forward", false);
    let word = bool_or(p, "word", false);
    let st = s.doc()?;
    let tracking = st.doc.settings.track_changes;
    let t = st.selection.text.ok_or_else(|| bad("text.delete", "no text"))?;
    let text = &st.doc.text_story(t.story, t.cell).ok_or(pagenor_doc::DocError::NoStory(t.story))?.text;
    let r = t.range();
    let r = if !r.is_empty() {
        r
    } else if forward {
        let end = if word { next_word(text, r.start) } else { next_char(text, r.start) };
        r.start..end
    } else {
        let start = if word { prev_word(text, r.start) } else { prev_code_point(text, r.start) };
        start..r.start
    };
    let r = with_break_pair(text, r);
    let kept = keep_table_return(text, r.clone());
    if kept.is_empty() && !r.is_empty() {
        // Only the return beside a table was to go: the caret steps over it.
        let pos = if forward && t.is_caret() { r.end } else { r.start };
        return place_caret(s, TextSel { anchor: pos, focus: pos, ..t });
    }
    let r = kept;
    s.edit(|d, sel| {
        let st = d.text_story_mut(t.story, t.cell).ok_or(pagenor_doc::DocError::NoStory(t.story))?;
        if tracking && t.cell.is_none() {
            // Marked, not removed: the caret steps over the deleted text.
            let at = super::changes::mark_deleted(st, r.clone());
            let pos = if forward { at.max(r.end.min(st.len())) } else { r.start.min(at) };
            sel.text = Some(TextSel { anchor: pos, focus: pos, ..t });
            return ok();
        }
        delete_preserving_eof(st, r.clone(), t.cell.is_none());
        sel.text = Some(TextSel { anchor: r.start, focus: r.start, ..t });
        ok()
    })
}

/// `r` without the return that keeps text out of a table's paragraph: only the table is drawn
/// there, so text joined to it would vanish from the page. An empty paragraph beside the table
/// can still go.
fn keep_table_return(text: &str, r: std::ops::Range<usize>) -> std::ops::Range<usize> {
    let Some(del) = text.get(r.clone()).filter(|t| t.contains('\n')) else { return r };
    // What the deletion would join: the rest of the paragraph before it and of the one after it.
    let head = text.get(..r.start).and_then(|t| t.rsplit('\n').next()).unwrap_or_default();
    let tail = text.get(r.end..).and_then(|t| t.split('\n').next()).unwrap_or_default();
    let table = |t: &str| t.contains(pagenor_doc::TABLE_ANCHOR);
    // Two tables that meet get a paragraph each again (`Story::delete`).
    if head.is_empty() || tail.is_empty() || table(head) == table(tail) {
        return r;
    }
    if table(head) && del.starts_with('\n') {
        r.start + 1..r.end
    } else if del.ends_with('\n') {
        r.start..r.end - 1
    } else {
        r
    }
}

/// A break character and the return after it end one paragraph: deleting either deletes both.
fn with_break_pair(text: &str, r: std::ops::Range<usize>) -> std::ops::Range<usize> {
    let Some(del) = text.get(r.clone()) else { return r };
    let mut chars = del.chars();
    match (chars.next(), chars.next()) {
        (Some('\n'), None) => match text.get(..r.start).and_then(|t| t.chars().next_back()) {
            Some(b) if pagenor_doc::is_break_char(b) => r.start.saturating_sub(b.len_utf8())..r.end,
            _ => r,
        },
        (Some(b), None) if pagenor_doc::is_break_char(b) && text.get(r.end..).is_some_and(|t| t.starts_with('\n')) => r.start..r.end + 1,
        _ => r,
    }
}

/// Type ▸ Story Direction.
fn story_direction(s: &mut Session, p: &Value) -> Result<Value> {
    let vertical = p.get("vertical").and_then(Value::as_bool).ok_or_else(|| bad("type.storyDirection", "missing vertical"))?;
    let st = s.doc()?;
    let mut stories: Vec<StoryId> = st.selection.text.map(|t| t.story).into_iter().chain(st.selection.cells.map(|c| c.story)).collect();
    for id in &st.selection.items {
        if let Some(tf) = st.doc.item(*id).and_then(|i| i.text_frame())
            && !stories.contains(&tf.story)
        {
            stories.push(tf.story);
        }
    }
    s.edit(|d, _| {
        set_story_direction(d, &stories, vertical);
        Ok(json!({"stories": stories.len()}))
    })
}

/// Set the direction of `stories` (all their frames turn together).
pub(crate) fn set_story_direction(d: &mut pagenor_doc::Document, stories: &[StoryId], vertical: bool) {
    for sid in stories {
        if let Some(st) = d.story_mut(*sid)
            && st.vertical != vertical
        {
            st.vertical = vertical;
            st.rev = st.rev.wrapping_add(1);
        }
    }
}

fn move_caret(s: &mut Session, p: &Value) -> Result<Value> {
    let dir = str_param(p, "dir").unwrap_or("right").to_string();
    let extend = bool_or(p, "extend", false);
    let word = bool_or(p, "word", false);
    let st = s.doc()?;
    let t = st.selection.text.ok_or_else(|| bad("text.move", "no caret"))?;
    let story = st.doc.text_story(t.story, t.cell).ok_or(pagenor_doc::DocError::NoStory(t.story))?;
    let text = story.text.clone();
    // In a cell, lines come from the cell's own composition.
    let cs = text_composition(s.cache.get(&st.doc, t.story, None), t.cell);
    let pos = t.focus.min(text.len());
    // Vertical lines run top to bottom and follow each other right to left: Down and Up move along
    // the line (Right and Left of horizontal text), Left and Right to the next and previous line.
    let vertical_text = compose::caret(&cs, pos).and_then(|(fi, ..)| cs.frames.get(fi)).is_some_and(|f| f.vertical);
    let dir = match (vertical_text, dir.as_str()) {
        (true, "down") => "right",
        (true, "up") => "left",
        (true, "left") => "down",
        (true, "right") => "up",
        (_, d) => d,
    };
    let collapse_to = |left: bool| if left { t.range().start } else { t.range().end };
    let new = match dir {
        "left" if !extend && !t.is_caret() => collapse_to(true),
        "right" if !extend && !t.is_caret() => collapse_to(false),
        "left" | "right" => {
            // Lines with right-to-left text move as drawn; at a line's edge, or by words, a
            // right-to-left line's "left" is forward in the text.
            let left = dir == "left";
            let visual = if word { None } else { compose::visual_step(&cs, pos, left) };
            match visual {
                Some(p) => p,
                None => {
                    let forward = left == compose::line_rtl(&cs, pos);
                    match (forward, word) {
                        (true, true) => next_word(&text, pos),
                        (true, false) => next_char(&text, pos),
                        (false, true) => prev_word(&text, pos),
                        (false, false) => prev_char(&text, pos),
                    }
                }
            }
        }
        "up" | "down" => vertical(&cs, pos, dir == "up").unwrap_or(pos),
        "lineStart" => line_of(&cs, pos).map(|l| l.0).unwrap_or(0),
        "lineEnd" => line_of(&cs, pos).map(|l| l.1).unwrap_or(text.len()),
        "storyStart" => 0,
        "storyEnd" => text.len(),
        other => return Err(bad("text.move", format!("unknown dir `{other}`"))),
    };
    let stm = s.doc_mut()?;
    stm.selection.text = Some(if extend { TextSel { focus: new, ..t } } else { TextSel { anchor: new, focus: new, ..t } });
    stm.revision += 1;
    Ok(json!({"pos": new}))
}

/// The line the caret at `pos` is on. At a soft wrap, where one line ends and the next starts at
/// `pos`, the caret is on the next line (only a paragraph's last line owns its end).
fn line_of(cs: &compose::ComposedStory, pos: usize) -> Option<(usize, usize)> {
    let lines = || cs.frames.iter().flat_map(|f| f.lines.iter());
    lines()
        .find(|l| pos >= l.range.start && (pos < l.range.end || (pos == l.range.end && l.last_in_para)))
        .or_else(|| lines().find(|l| pos >= l.range.start && pos <= l.range.end))
        .map(|l| (l.range.start, l.range.end))
}

fn vertical(cs: &compose::ComposedStory, pos: usize, up: bool) -> Option<usize> {
    let (fi, x, baseline, _, _) = compose::caret(cs, pos)?;
    let lines: Vec<(usize, &compose::Line)> = cs.frames.iter().enumerate().flat_map(|(i, f)| f.lines.iter().map(move |l| (i, l))).collect();
    let cur = lines.iter().position(|(i, l)| *i == fi && (l.baseline - baseline).abs() < 0.01 && pos >= l.range.start && pos <= l.range.end)?;
    let (_, l) = lines.get(cur)?;
    // The next row: segments of the same line (beside a wrap object) share its baseline.
    let other_row = |(i, t): &&(usize, &compose::Line)| *i != fi || (t.baseline - l.baseline).abs() > 1e-6;
    let (tf, tl) = if up { lines.get(..cur)?.iter().rfind(other_row)? } else { lines.get(cur + 1..)?.iter().find(other_row)? };
    compose::hit(cs, *tf, Point::new(x, tl.baseline - 1.0))
}

/// Where a formatting command applies: a story (or a table cell's story) and a byte range.
#[derive(Clone, Debug)]
pub(crate) struct Target {
    pub story: StoryId,
    pub cell: Option<CellAddr>,
    pub range: std::ops::Range<usize>,
}

/// Ranges and stories a formatting command applies to: selected table cells (whole cells), the
/// text selection, or whole stories of the selected text frames.
pub(crate) fn format_targets(s: &Session) -> Vec<Target> {
    let Some(st) = s.active() else { return vec![] };
    if let Some(ts) = st.selection.cells
        && let Some(t) = st.doc.story(ts.story).and_then(|x| x.tables.get(&ts.table))
    {
        let mut v = Vec::new();
        let owners = t.owners();
        for r in ts.range.r0..=ts.range.r1.min(t.nrows().saturating_sub(1)) {
            for c in ts.range.c0..=ts.range.c1.min(t.ncols().saturating_sub(1)) {
                if owners[r * t.ncols() + c] == (r, c) {
                    let len = t.cell(r, c).map_or(0, |x| x.text.len());
                    v.push(Target { story: ts.story, cell: Some(CellAddr { table: ts.table, row: r, col: c }), range: 0..len });
                }
            }
        }
        return v;
    }
    if let Some(t) = st.selection.text {
        return vec![Target { story: t.story, cell: t.cell, range: t.range() }];
    }
    let mut v: Vec<Target> = Vec::new();
    for id in &st.selection.items {
        if let Some(tf) = st.doc.item(*id).and_then(|i| i.text_frame()) {
            let len = st.doc.story(tf.story).map(|x| x.len()).unwrap_or(0);
            if !v.iter().any(|t| t.story == tf.story) {
                v.push(Target { story: tf.story, cell: None, range: 0..len });
            }
        }
    }
    v
}

/// Character formatting chosen at a bare caret in text: applied to what is typed there next.
#[derive(Clone, Debug)]
pub(crate) struct TypingFormat {
    doc: u64,
    at: TextSel,
    attrs: CharAttrs,
    /// Overrides removed (`null` in `type.char`).
    cleared: Vec<String>,
}

/// The typing format for the active document's caret, if it was chosen at this caret.
fn typing_format(s: &Session) -> Option<&TypingFormat> {
    let st = s.active()?;
    let t = st.selection.text?;
    s.typing_format.as_ref().filter(|f| f.doc == st.uid && f.at.story == t.story && f.at.cell == t.cell && f.at.range() == t.range())
}

pub(crate) fn retain_pending_typing_format(s: &mut Session) {
    // Leaving a caret invalidates its choice; returning later must not revive stale attrs.
    if s.typing_format.is_some() && typing_format(s).is_none() {
        s.typing_format = None;
    }
}

/// A condition renamed (or with `None`, deleted) while it waits at the caret: what is typed next
/// takes the new name, or no condition.
pub(crate) fn rename_typing_condition(s: &mut Session, from: &str, to: Option<&str>) {
    let Some(uid) = s.active().map(|st| st.uid) else { return };
    if let Some(list) = s.typing_format.as_mut().filter(|f| f.doc == uid).and_then(|f| f.attrs.conditions.as_mut()) {
        match to {
            Some(to) => list.iter_mut().filter(|x| *x == from).for_each(|x| *x = to.to_string()),
            None => list.retain(|x| x != from),
        }
    }
}

pub(crate) fn validate_char_fill(document: &pagenor_doc::Document, attrs: &CharAttrs, command_id: &str) -> Result<()> {
    if attrs.stroke_weight.is_some_and(|weight| !(0.0..=800.0).contains(&weight)) {
        return Err(bad(command_id, "strokeWeight must be 0 to 800 pt"));
    }
    if let Some(fill) = &attrs.fill
        && document.swatch(fill).is_none()
    {
        return Err(bad(
            command_id,
            format!("unknown character fill `{fill}`; create a swatch with `swatch.create` and use its returned name as `fill`"),
        ));
    }
    Ok(())
}

fn blank_eof(story: &pagenor_doc::Story, pos: usize) -> bool {
    pos == story.len() && story.text.ends_with('\n')
}

pub(crate) fn format_chars(s: &mut Session, attrs: &Value) -> Result<Value> {
    let mut a = CharAttrs::default();
    if let Some(o) = attrs.as_object() {
        for (k, v) in o {
            a.set_json(k, v).map_err(|e| bad("type.char", e))?;
        }
    }
    validate_char_fill(&s.doc()?.doc, &a, "type.char")?;
    let cleared: Vec<String> = attrs.as_object().map(|o| o.iter().filter(|(_, v)| v.is_null()).map(|(k, _)| k.clone()).collect()).unwrap_or_default();
    let targets = format_targets(s);
    // A caret in text: the format is for the next typing.
    if let [t] = targets.as_slice()
        && t.range.is_empty()
        && let Some(at) = s.doc()?.selection.text
        && s.doc()?.doc.text_story(t.story, t.cell).is_some_and(|st| !st.is_empty() && (t.cell.is_some() || !blank_eof(st, t.range.start)))
    {
        let doc = s.doc()?.uid;
        let mut f = typing_format(s).cloned().unwrap_or(TypingFormat { doc, at, attrs: CharAttrs::default(), cleared: vec![] });
        f.attrs.merge(&a);
        f.cleared.retain(|k| attrs.get(k).is_none_or(|v| v.is_null()) && !cleared.contains(k));
        f.cleared.extend(cleared);
        s.typing_format = Some(f);
        return ok();
    }
    if let [t] = targets.as_slice()
        && t.range.is_empty()
    {
        s.typing_format = None;
    }
    s.edit(|d, _| {
        apply_char_attrs(d, &targets, &a, &cleared);
        ok()
    })
}

/// Character attributes `a` (and the overrides `cleared` removed) over each target's text.
pub(crate) fn apply_char_attrs(d: &mut pagenor_doc::Document, targets: &[Target], a: &CharAttrs, cleared: &[String]) {
    for t in targets {
        let r = &t.range;
        let Some(st) = d.text_story_mut(t.story, t.cell) else { continue };
        if r.is_empty() {
            // An empty story: its one (empty) run is the format typing takes.
            if st.is_empty()
                && let Some(run) = st.chars.first_mut()
            {
                run.format.over.merge(a);
                st.rev = st.rev.wrapping_add(1);
            } else if t.cell.is_none() && blank_eof(st, r.start) {
                let initial = st.paras.last().filter(|pf| pf.chars.is_empty() && pf.eof_inherited_chars.is_none()).map(|_| {
                    let mut over = st.char_format_at(r.start).over.clone();
                    over.change = None;
                    over
                });
                let Some(pf) = st.paras.last_mut() else { continue };
                if let Some(over) = initial {
                    pf.chars = over;
                }
                pf.chars.merge(a);
                for k in cleared {
                    let _ = pf.chars.set_json(k, &Value::Null);
                }
                if pf.chars.is_empty() && !cleared.is_empty() && pf.eof_inherited_chars.is_none() {
                    pf.eof_inherited_chars = Some(CharAttrs::default());
                }
                st.rev = st.rev.wrapping_add(1);
            }
            continue;
        }
        st.format_chars(r.clone(), |f| {
            f.over.merge(a);
            for k in cleared {
                let _ = f.over.set_json(k, &Value::Null);
            }
        });
    }
}

pub(crate) fn format_paras(s: &mut Session, attrs: &Value) -> Result<Value> {
    let empty = serde_json::Map::new();
    let obj = attrs.as_object().unwrap_or(&empty);
    // A rule object changes only the rule fields it names, so each paragraph gets its own attrs
    // over its resolved rule; this pass validates them.
    let mut a = ParaAttrs::default();
    for (k, v) in obj {
        a.set_json_over(k, v, &pagenor_doc::ParaProps::default()).map_err(|e| bad("type.para", e))?;
    }
    // `null` removes the override (back to the style's value).
    let cleared: Vec<String> = obj.iter().filter(|(_, v)| v.is_null()).map(|(k, _)| k.clone()).collect();
    let targets = format_targets(s);
    s.edit(|d, _| {
        let styles = d.styles.clone();
        for t in &targets {
            if let Some(st) = d.text_story_mut(t.story, t.cell) {
                let mut error = None;
                st.format_paras(t.range.clone(), |p| {
                    let (current, _) = styles.resolve_para(p);
                    let mut a = a.clone();
                    for (k, v) in obj {
                        if let Err(e) = a.set_json_over(k, v, &current) {
                            error = Some(e);
                            return;
                        }
                    }
                    p.para.merge(&a);
                    for k in &cleared {
                        let _ = p.para.set_json(k, &Value::Null);
                    }
                });
                if let Some(e) = error {
                    return Err(bad("type.para", e));
                }
            }
        }
        ok()
    })
}

fn step_size(s: &mut Session, delta: f64) -> Result<Value> {
    let cur = selection_attrs(s, &json!({}))?;
    let size = cur["chars"]["size"].as_f64().unwrap_or(12.0);
    format_chars(s, &json!({"size": (size + delta).clamp(0.1, 1296.0)}))
}

fn break_link(s: &mut Session, p: &Value) -> Result<Value> {
    use pagenor_doc::{CharFormat, CharProps, ParaProps};
    let para = match p.get("kind").and_then(Value::as_str).unwrap_or("paragraph") {
        "paragraph" => true,
        "character" => false,
        k => return Err(bad("style.breakLink", format!("unknown kind `{k}`"))),
    };
    let targets = format_targets(s);
    s.edit(|d, _| {
        let styles = d.styles.clone();
        for t in &targets {
            let Some(st) = d.text_story_mut(t.story, t.cell) else { continue };
            let r = t.range.clone();
            if para {
                let eof_para = (t.cell.is_none() && blank_eof(st, st.len())).then_some(st.paras.len() - 1);
                let eof_over = st.char_format_at(st.len()).over.clone();
                let mut pi = st.para_at(r.start);
                st.format_paras(r, |pf| {
                    let at_eof = eof_para == Some(pi);
                    pi += 1;
                    let (pp, pc) = styles.resolve_para(pf);
                    if at_eof || pf.eof_inherited_chars.is_some() {
                        // Flatten the paragraph baseline without promoting it above the
                        // independent live character style or replacing explicit EOF attrs.
                        let mut base = pf.clone();
                        base.chars = CharAttrs::default();
                        if at_eof && pf.chars.is_empty() && pf.eof_inherited_chars.is_none() {
                            // An unstaged EOF still types with the preceding LF run.
                            pf.chars = eof_over.clone();
                        }
                        pf.eof_inherited_chars = Some(CharProps::default().delta(&styles.resolve_para(&base).1));
                    } else {
                        pf.chars = CharProps::default().delta(&pc);
                    }
                    pf.style = pagenor_doc::styles::NO_PARA_STYLE.into();
                    pf.para = ParaProps::default().delta(&pp);
                });
            } else {
                let ranges = st.para_ranges();
                for (pi, pr) in ranges.into_iter().enumerate() {
                    let (a, b) = (pr.start.max(r.start), pr.end.min(r.end));
                    if a >= b {
                        continue;
                    }
                    let (_, pc) = styles.resolve_para(&st.paras[pi]);
                    st.format_chars(a..b, |f| {
                        let cp = styles.resolve_char(&pc, f);
                        *f = CharFormat { style: pagenor_doc::story::NO_CHAR_STYLE.into(), over: pc.delta(&cp) };
                    });
                }
            }
        }
        ok()
    })
}

fn open_type(s: &mut Session, p: &Value) -> Result<Value> {
    use pagenor_doc::otf;
    let cur = selection_attrs(s, &json!({}))?;
    let mut list: Vec<String> =
        cur["chars"]["otfFeatures"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
    if let Some(tag) = p.get("feature").and_then(Value::as_str) {
        if tag.is_empty() || tag.len() > 4 || !tag.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(bad("type.openType", format!("bad feature tag `{tag}`")));
        }
        let on = p.get("on").and_then(Value::as_bool).unwrap_or(!otf::is_on(&list, tag));
        otf::set(&mut list, tag, on);
    }
    if let Some(f) = p.get("figures").and_then(Value::as_str)
        && !otf::set_figures(&mut list, f)
    {
        return Err(bad("type.openType", format!("unknown figure style `{f}`")));
    }
    if let Some(sets) = p.get("stylisticSets").and_then(Value::as_array) {
        let mask = sets.iter().filter_map(Value::as_u64).filter(|n| (1..=20).contains(n)).fold(0u32, |m, n| m | 1 << (n - 1));
        otf::set_stylistic_sets(&mut list, mask);
    }
    format_chars(s, &json!({"otfFeatures": list}))?;
    Ok(json!({"features": list, "figures": otf::figures(&list)}))
}

fn selection_attrs(s: &mut Session, p: &Value) -> Result<Value> {
    let st = s.doc()?;
    let targets = format_targets(s);
    let Some(Target { story: sid, cell, range: r }) = targets.first().cloned() else { return Ok(Value::Null) };
    let story = st.doc.text_story(sid, cell).ok_or(pagenor_doc::DocError::NoStory(sid))?;
    let pi = story.para_at(r.start);
    let pf = &story.paras[pi];
    let (pp, base) = st.doc.styles.resolve_para(pf);
    let mut cf = if r.is_empty() { story_typing_format(story, r.start, cell.is_none()).into_owned() } else { story.format_after(r.start).clone() };
    if let Some(f) = typing_format(s) {
        apply_typing_format(&mut cf, f);
    }
    let cp = st.doc.styles.resolve_char(&base, &cf);
    let (style_para, style_chars) = st.doc.styles.resolve_para_style(&pf.style);
    let mut character_base = base.clone();
    let character_style = st.doc.styles.char_style_attrs(&cf.style);
    character_base.apply(&character_style);
    let char_delta = character_base.delta(&cp);
    let style_keys = character_style.keys();
    let character_style_overrides = char_delta.keys().iter().filter(|key| style_keys.contains(key)).count();
    let selected: String = story
        .text
        .get(r.start..r.end)
        .unwrap_or_default()
        .chars()
        .take(256)
        .map(|c| if c.is_control() || c == pagenor_doc::OBJECT_MARK { ' ' } else { c })
        .skip_while(|c| c.is_whitespace())
        .take(60)
        .collect();
    let mut out = json!({"story": sid.0, "paragraphStyle": pf.style, "characterStyle": cf.style, "para": pp, "chars": cp,
        "paraOverrides": pf.para.count(), "charOverrides": cf.over.count(),
        "effectiveParaOverrides": style_para.delta(&pp).count() + style_chars.delta(&base).count(),
        "effectiveCharOverrides": char_delta.count(), "characterStyleOverrides": character_style_overrides, "selectedText": selected.trim()});
    if bool_or(p, "mixed", false) {
        out["paraMixed"] = json!(mixed_para_attrs(&st.doc, &targets));
    }
    Ok(out)
}

/// The paragraph attributes whose resolved values differ across the paragraphs of `targets`.
fn mixed_para_attrs(doc: &pagenor_doc::Document, targets: &[Target]) -> Vec<String> {
    let mut first: Option<serde_json::Map<String, Value>> = None;
    let mut mixed = std::collections::BTreeSet::new();
    for t in targets {
        let Some(story) = doc.text_story(t.story, t.cell) else { continue };
        let a = story.para_at(t.range.start);
        let b = story.para_at(t.range.end.max(t.range.start));
        for pf in story.paras.get(a..=b).unwrap_or(&[]) {
            let Ok(Value::Object(v)) = serde_json::to_value(doc.styles.resolve_para(pf).0) else { continue };
            match &first {
                None => first = Some(v),
                Some(f) => mixed.extend(v.into_iter().filter(|(k, x)| f.get(k) != Some(x)).map(|(k, _)| k)),
            }
        }
    }
    mixed.into_iter().collect()
}

fn apply_typing_format(cf: &mut pagenor_doc::CharFormat, f: &TypingFormat) {
    cf.over.merge(&f.attrs);
    for k in &f.cleared {
        let _ = cf.over.set_json(k, &Value::Null);
    }
}

/// Bold (`bold`) or italic from the font family (style linking), per run of the selection: on or
/// off as asked, else the opposite of the first selected character.
fn link_style(s: &mut Session, p: &Value, bold: bool) -> Result<Value> {
    let id = if bold { "type.bold" } else { "type.italic" };
    let cur = selection_attrs(s, &json!({}))?;
    let family = cur["chars"]["fontFamily"].as_str().unwrap_or_default().to_string();
    let style = cur["chars"]["fontStyle"].as_str().unwrap_or_default().to_string();
    // The document's own fonts count too.
    let db = pagenor_fonts::FontDb::global().scoped(s.doc()?.doc.font_scope);
    let (weight, italic) = db.traits_of(&family, &style);
    let on = p.get("on").and_then(Value::as_bool).unwrap_or(if bold { weight < 650.0 } else { !italic });
    let (want_bold, want_italic) = if bold { (Some(on), None) } else { (None, Some(on)) };
    let targets = format_targets(s);
    // A caret: the linked style of the format there, for the next typing.
    if let [t] = targets.as_slice()
        && t.range.is_empty()
    {
        let linked = db.linked_style(&family, &style, want_bold, want_italic).ok_or_else(|| bad(id, format!("{family} has no style for that")))?;
        format_chars(s, &json!({"fontStyle": linked}))?;
        return Ok(json!({"on": on, "fontStyle": linked}));
    }
    let mut changed = 0;
    let r = s.edit(|d, _| {
        let styles = d.styles.clone();
        for t in &targets {
            let Some(st) = d.text_story_mut(t.story, t.cell) else { continue };
            for (pi, pr) in st.para_ranges().into_iter().enumerate() {
                let (a, b) = (pr.start.max(t.range.start), pr.end.min(t.range.end));
                if a >= b {
                    continue;
                }
                let Some(pf) = st.paras.get(pi) else { continue };
                let (_, pc) = styles.resolve_para(pf);
                st.format_chars(a..b, |f| {
                    let cp = styles.resolve_char(&pc, f);
                    if let Some(linked) = db.linked_style(&cp.font_family, &cp.font_style, want_bold, want_italic)
                        && linked != cp.font_style
                    {
                        f.over.font_style = Some(linked);
                        changed += 1;
                    }
                });
            }
        }
        ok()
    });
    r?;
    Ok(json!({"on": on, "changed": changed}))
}

/// Our own filler text (not Adobe's).
pub const PLACEHOLDER: &str = "Ovid ellum quisque arcet velut tempora sint, ne veriora pareant laudemque fieri. Lorem novum strata ponet amicos, \
et tamen uti ferrum caelo tempus mollit. Quisque sinat oppida retro, nec tenuere longas animi semper vias. \
Sic erat, ut nostris ceperunt pectora verbis, mitescunt flamma solidos campos venti. Moventur iam nubes, aequora pontus, \
dum sidera fulgent tacito per inane meatu. Arbore sub magna ludunt pueri, linquunt aurea litora fluctus. \
Iamque tibi rursus ponet nova carmina vates, et longas umbras quaerit sub tegmine fagi. Omnia mutantur, nihil interit.";

fn fill_placeholder(s: &mut Session, p: &Value) -> Result<Value> {
    let st = s.doc()?;
    let frame = id_param(p, "frame").or_else(|| st.selection.items.first().copied()).or_else(|| st.selection.text.and_then(|t| t.frame));
    let sid = match frame.and_then(|f| st.doc.item(f)).and_then(|i| i.text_frame()) {
        Some(t) => t.story,
        None => {
            if let Some(f) = frame {
                s.execute("object.content", &json!({"ids": [f.0], "type": "text"}))?;
            }
            story_of(s, p).ok_or_else(|| bad("type.fillWithPlaceholder", "select a text frame"))?
        }
    };
    // Fill until overset: repeat the filler sentences.
    let mut text = String::new();
    let sentences: Vec<&str> = PLACEHOLDER.split_inclusive(". ").collect();
    let doc = s.doc()?.doc.clone();
    let mut d2 = (*doc).clone();
    for i in 0..400 {
        text.push_str(sentences[i % sentences.len()]);
        if i % 3 == 2 {
            d2.set_story_text(sid, &text)?;
            let cs = compose::compose_story(&d2, sid, &compose::ComposeOptions::default());
            if cs.is_overset() {
                // Trim to the last sentence that fits.
                let cut = cs.overset_at.unwrap_or(text.len());
                let keep = text[..cut.min(text.len())].rfind(". ").map(|k| k + 1).unwrap_or(cut);
                text.truncate(keep);
                break;
            }
        }
    }
    s.edit(|d, _| {
        d.set_story_text(sid, text.trim_end())?;
        ok()
    })
}

pub(crate) fn format_targets_pub(s: &Session) -> Vec<Target> {
    format_targets(s)
}

/// The case-changed text of `src`, char by char (a char may map to several, e.g. ß → SS).
pub(crate) fn case_map(src: &str, case: &str) -> Vec<String> {
    use unicode_segmentation::UnicodeSegmentation;

    let mut out = Vec::with_capacity(src.len());
    let mut graphemes = src.grapheme_indices(true).peekable();
    let mut prev = ' ';
    let mut sentence_start = true;
    for (at, c) in src.char_indices() {
        let grapheme_start = graphemes.next_if(|(i, _)| *i == at).is_some();
        let word_start = !(prev.is_alphanumeric() || matches!(prev, '\'' | '\u{2019}'));
        let up = |c: char| c.to_uppercase().collect::<String>();
        let low = |c: char| c.to_lowercase().collect::<String>();
        let m = match case {
            "upper" => up(c),
            "lower" => low(c),
            "title" => {
                if word_start {
                    up(c)
                } else {
                    low(c)
                }
            }
            _ => {
                if sentence_start && c.is_alphanumeric() {
                    up(c)
                } else {
                    low(c)
                }
            }
        };
        if c.is_alphanumeric() {
            sentence_start = false;
        } else if matches!(c, '.' | '!' | '?' | '\n' | '\u{2028}') {
            sentence_start = true;
        }
        out.push(m);
        // Attached marks and joiners must not turn the next letter into a word initial.
        if grapheme_start || c.is_alphanumeric() || matches!(c, '\'' | '\u{2019}') {
            prev = c;
        }
    }
    out
}

fn change_case(s: &mut Session, p: &Value) -> Result<Value> {
    let case = str_param(p, "case").unwrap_or("upper").to_string();
    if !matches!(case.as_str(), "upper" | "lower" | "title" | "sentence") {
        return Err(bad("type.changeCase", format!("unknown case `{case}`")));
    }
    let targets = format_targets(s);
    s.edit(|d, sel| {
        for t in &targets {
            let Some(st) = d.text_story_mut(t.story, t.cell) else { continue };
            let r = t.range.start.min(st.len())..t.range.end.min(st.len());
            // Case mapping preserves the final LF, but run replacement may rebuild its paragraph.
            let eof = if t.cell.is_none() && blank_eof(st, r.end) { st.paras.last().cloned() } else { None };
            let mapped = case_map(st.slice(r.clone()), &case);
            // Replace run by run (from the end) so every run keeps its formatting.
            let segs: Vec<std::ops::Range<usize>> =
                st.runs().map(|(rr, _)| rr.start.max(r.start)..rr.end.min(r.end)).filter(|x| x.start < x.end).collect();
            let starts: Vec<usize> = st.slice(r.clone()).char_indices().map(|(i, _)| r.start + i).collect();
            let mut delta: isize = 0;
            for seg in segs.iter().rev() {
                let old = st.slice(seg.clone()).to_string();
                let new: String = starts.iter().zip(&mapped).filter(|(b, _)| seg.contains(b)).map(|(_, m)| m.as_str()).collect();
                if new != old {
                    delta += new.len() as isize - old.len() as isize;
                    st.replace(seg.clone(), &new);
                }
            }
            if let (Some(eof), Some(pf)) = (eof, st.paras.last_mut()) {
                *pf = eof;
            }
            if let Some(ts) = sel.text.as_mut().filter(|ts| ts.story == t.story && ts.cell == t.cell && !ts.is_caret()) {
                let end = (r.end as isize + delta).max(r.start as isize) as usize;
                if ts.anchor <= ts.focus {
                    ts.focus = end;
                } else {
                    ts.anchor = end;
                }
            }
        }
        Ok(Value::Null)
    })
}

#[cfg(test)]
mod open_type_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn text_selection_stays_on_utf8_boundaries() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [0, 0, 200, 100], "content": "text", "text": "é漢🙂x"})).unwrap();
        let sid = r["story"].clone();
        s.execute("text.select", &json!({"story": sid, "anchor": 1, "focus": 4})).unwrap();
        let t = s.doc().unwrap().selection.text.unwrap();
        assert_eq!((t.anchor, t.focus), (0, 2));
        s.execute("text.select", &json!({"story": sid, "anchor": 4})).unwrap();
        s.execute("text.delete", &json!({"forward": true})).unwrap();
        assert_eq!(s.doc().unwrap().doc.story(t.story).unwrap().text, "é🙂x");
        s.execute("text.select", &json!({"story": sid, "anchor": 2})).unwrap();
        s.execute("story.setText", &json!({"story": sid, "text": "漢字"})).unwrap();
        let t = s.doc().unwrap().selection.text.unwrap();
        assert_eq!((t.anchor, t.focus), (0, 0));
        s.execute("text.move", &json!({"dir": "right"})).unwrap();
        assert_eq!(s.doc().unwrap().selection.text.unwrap().focus, 3);
    }

    #[test]
    fn replacing_a_range_stays_on_utf8_boundaries() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [0, 0, 200, 100], "content": "text", "text": "é漢🙂x"})).unwrap();
        let sid = r["story"].clone();
        let story = pagenor_doc::StoryId(sid.as_u64().unwrap());
        // Offsets inside 漢 (2..5) and 🙂 (5..9), past the end, or reversed are refused and change nothing.
        for (start, end) in [(3, 6), (2, 4), (0, 99), (5, 2)] {
            let r = s.execute("story.replaceRange", &json!({"story": sid, "start": start, "end": end, "text": "字"}));
            assert!(r.is_err_and(|e| e.to_string().contains("10 bytes")), "{start}..{end}");
            assert_eq!(s.doc().unwrap().doc.story(story).unwrap().text, "é漢🙂x");
        }
        s.execute("story.replaceRange", &json!({"story": sid, "start": 2, "end": 5, "text": "字"})).unwrap();
        assert_eq!(s.doc().unwrap().doc.story(story).unwrap().text, "é字🙂x");
        // A caret before 🙂 (byte 5) would land inside it once é (2 bytes) is gone.
        s.execute("text.select", &json!({"story": sid, "anchor": 5})).unwrap();
        s.execute("story.replaceRange", &json!({"story": sid, "start": 0, "end": 2, "text": ""})).unwrap();
        let st = s.doc().unwrap();
        let t = st.selection.text.unwrap();
        let text = &st.doc.story(t.story).unwrap().text;
        assert_eq!(text, "字🙂x");
        assert!(text.is_char_boundary(t.anchor) && text.is_char_boundary(t.focus), "caret {t:?} in {text:?}");
        s.execute("text.move", &json!({"dir": "right"})).unwrap();
    }

    #[test]
    fn open_type_toggles_reach_the_text() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 300, 200], "content": "text", "text": "Office 1/2 0"})).unwrap();
        s.execute("text.select", &json!({"story": r["story"], "anchor": 0, "focus": 12})).unwrap();
        let r = s.execute("type.openType", &json!({"feature": "dlig"})).unwrap();
        assert_eq!(r["features"], json!(["dlig"]));
        let r = s.execute("type.openType", &json!({"feature": "dlig"})).unwrap();
        assert_eq!(r["features"], json!([]), "toggles off");
        let r = s.execute("type.openType", &json!({"figures": "proportionalOldstyle", "stylisticSets": [1, 2]})).unwrap();
        assert_eq!(r["figures"], "proportionalOldstyle");
        let a = s.execute("type.selectionAttrs", &json!({})).unwrap();
        let f: Vec<&str> = a["chars"]["otfFeatures"].as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
        assert!(f.contains(&"onum") && f.contains(&"ss02"), "{f:?}");
        assert!(s.execute("type.openType", &json!({"feature": "bad tag!"})).is_err());
    }

    #[test]
    fn break_link_to_paragraph_and_character_styles() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("style.paragraph.create", &json!({"name": "Head", "para": {"spaceBefore": 6}, "chars": {"size": 24}})).unwrap();
        s.execute("style.character.create", &json!({"name": "Em", "chars": {"fontStyle": "Italic"}})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 400, 200], "content": "text", "text": "Title here"})).unwrap();
        let sid = r["story"].as_u64().unwrap();
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 10})).unwrap();
        s.execute("style.paragraph.apply", &json!({"name": "Head"})).unwrap();
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 5})).unwrap();
        s.execute("style.character.apply", &json!({"name": "Em"})).unwrap();
        let before = s.execute("type.selectionAttrs", &json!({})).unwrap();
        s.execute("style.breakLink", &json!({"kind": "character"})).unwrap();
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 10})).unwrap();
        s.execute("style.breakLink", &json!({"kind": "paragraph"})).unwrap();
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 5})).unwrap();
        let after = s.execute("type.selectionAttrs", &json!({})).unwrap();
        assert_eq!(after["paragraphStyle"], "[No Paragraph Style]");
        assert_eq!(after["characterStyle"], "[None]");
        assert_eq!(after["chars"], before["chars"], "same look");
        assert_eq!(after["para"], before["para"]);
    }

    /// Old-style figures shape to other glyphs than the default lining ones (Source Serif 4).
    #[test]
    fn oldstyle_figures_change_the_glyphs() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 300, 200], "content": "text", "text": "2024"})).unwrap();
        let sid = pagenor_doc::StoryId(r["story"].as_u64().unwrap());
        let gids = |s: &Session| {
            let d = &s.doc().unwrap().doc;
            let cs = pagenor_compose::compose_story(d, sid, &Default::default());
            cs.frames[0].lines[0].glyphs.iter().map(|g| g.gid).collect::<Vec<_>>()
        };
        let lining = gids(&s);
        s.execute("text.select", &json!({"story": sid.0, "anchor": 0, "focus": 4})).unwrap();
        s.execute("type.openType", &json!({"figures": "proportionalOldstyle"})).unwrap();
        assert_ne!(gids(&s), lining);
    }
}

#[cfg(test)]
mod nested_style_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn nested_and_grep_styles_colour_the_text() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("style.character.create", &json!({"name": "Lead", "chars": {"fill": "C=100 M=0 Y=0 K=0"}})).unwrap();
        s.execute("style.character.create", &json!({"name": "Num", "chars": {"fill": "C=0 M=100 Y=0 K=0"}})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 400, 200], "content": "text", "text": "Opening words then 2026 here"})).unwrap();
        let sid = r["story"].as_u64().unwrap();
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 3})).unwrap();
        s.execute(
            "type.para",
            &json!({"attrs": {
                "nestedStyles": [{"style": "Lead", "through": true, "count": 2, "until": {"kind": "words"}}],
                "grepStyles": [{"style": "Num", "pattern": "\\d+"}]
            }}),
        )
        .unwrap();
        let d = s.doc().unwrap().doc.clone();
        let cs = pagenor_compose::compose_story(&d, pagenor_doc::StoryId(sid), &Default::default());
        let text = &d.story(pagenor_doc::StoryId(sid)).unwrap().text;
        let fill_at = |byte: usize| {
            let g = cs.frames[0].lines.iter().flat_map(|l| &l.glyphs).find(|g| g.byte == byte).unwrap();
            cs.styles[g.style as usize].fill.clone()
        };
        assert_eq!(fill_at(0), "C=100 M=0 Y=0 K=0", "nested: first two words");
        assert_eq!(fill_at(text.find("words").unwrap()), "C=100 M=0 Y=0 K=0");
        assert_eq!(fill_at(text.find("then").unwrap()), "[Black]");
        assert_eq!(fill_at(text.find("2026").unwrap()), "C=0 M=100 Y=0 K=0", "GREP: digits");
    }
}

#[cfg(test)]
mod multi_click_tests {
    use serde_json::{Value, json};

    use crate::Session;

    #[test]
    fn clicks_select_words_spaces_lines_paragraphs_and_the_story() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let text = "Hello  brave world.\nSecond paragraph here.";
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 500, 200], "content": "text", "text": text})).unwrap();
        let (fid, sid) = (r["id"].as_u64().unwrap(), r["story"].as_u64().unwrap());
        // Spread point over the right half of the glyph at byte `b`.
        let at = |s: &Session, b: usize| {
            let d = &s.doc().unwrap().doc;
            let cs = pagenor_compose::compose_story(d, pagenor_doc::StoryId(sid), &Default::default());
            let (l, g) = cs.frames[0].lines.iter().find_map(|l| l.glyphs.iter().find(|g| g.byte == b && g.len > 0).map(|g| (l, g))).unwrap();
            json!([g.x + g.adv * 0.75, l.baseline - 3.0])
        };
        let mut select = |unit: &str, b: usize| {
            let p = at(&s, b);
            let r: Value = s.execute("text.selectAt", &json!({"frame": fid, "point": p, "unit": unit})).unwrap();
            (r["anchor"].as_u64().unwrap() as usize, r["focus"].as_u64().unwrap() as usize)
        };
        assert_eq!(select("word", 1), (0, 5), "inside a word");
        assert_eq!(select("word", 4), (0, 5), "its last letter");
        assert_eq!(select("word", 5), (5, 7), "the run of spaces after it");
        assert_eq!(select("word", 18), (18, 19), "punctuation alone");
        assert_eq!(select("line", 9), (0, 19));
        assert_eq!(select("paragraph", 9), (0, 19));
        assert_eq!(select("paragraph", 22), (20, text.len()));
        assert_eq!(select("story", 9), (0, text.len()));
        // A second click inside the selected word selects again rather than starting a text drag.
        s.execute("text.select", &json!({"story": sid, "anchor": 7, "focus": 12})).unwrap();
        let p = at(&s, 9);
        s.execute("text.selectAt", &json!({"frame": fid, "point": p, "unit": "line"})).unwrap();
        let t = s.doc().unwrap().selection.text.unwrap();
        assert_eq!((t.anchor, t.focus), (0, 19));
        s.execute("text.release", &json!({"frame": fid, "point": p, "moved": false})).unwrap();
        let t = s.doc().unwrap().selection.text.unwrap();
        assert_eq!((t.anchor, t.focus), (0, 19), "releasing keeps it");
        // The older word command agrees.
        let p = at(&s, 8);
        s.execute("text.selectWord", &json!({"frame": fid, "point": p})).unwrap();
        let t = s.doc().unwrap().selection.text.unwrap();
        assert_eq!((t.anchor, t.focus), (7, 12));
        assert!(s.execute("text.selectAt", &json!({"frame": fid, "point": p, "unit": "sentence"})).is_err());
    }
}

#[cfg(test)]
mod style_link_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn bold_and_italic_follow_the_family_and_toggle() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 500, 200], "content": "text", "text": "plain words here"})).unwrap();
        let sid = r["story"].as_u64().unwrap();
        let style_at = |s: &mut Session, b: usize| {
            s.execute("text.select", &json!({"story": sid, "anchor": b, "focus": b + 1})).unwrap();
            s.execute("type.selectionAttrs", &json!({})).unwrap()["chars"]["fontStyle"].as_str().unwrap().to_string()
        };
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 5})).unwrap();
        s.execute("type.italic", &json!({})).unwrap();
        assert_eq!(style_at(&mut s, 0), "Italic");
        // Bold over italic and plain text: each run takes its own linked style.
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 11})).unwrap();
        s.execute("type.bold", &json!({})).unwrap();
        assert_eq!(style_at(&mut s, 0), "Bold Italic");
        assert_eq!(style_at(&mut s, 7), "Bold");
        // Again: off, back to each run's regular weight.
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 11})).unwrap();
        s.execute("type.bold", &json!({})).unwrap();
        assert_eq!(style_at(&mut s, 0), "Italic");
        assert_eq!(style_at(&mut s, 7), "Regular");
        // At a caret the style is for what is typed next.
        let end = "plain words here".len();
        s.execute("text.select", &json!({"story": sid, "anchor": end, "focus": end})).unwrap();
        s.execute("type.bold", &json!({})).unwrap();
        assert_eq!(s.execute("type.selectionAttrs", &json!({})).unwrap()["chars"]["fontStyle"], "Bold");
        s.execute("text.insert", &json!({"text": " now"})).unwrap();
        assert_eq!(style_at(&mut s, end + 1), "Bold");
        assert_eq!(style_at(&mut s, end - 1), "Regular", "text before the caret is unchanged");
        // Moving the caret forgets it.
        s.execute("text.select", &json!({"story": sid, "anchor": 2, "focus": 2})).unwrap();
        s.execute("type.char", &json!({"attrs": {"size": 30}})).unwrap();
        s.execute("text.select", &json!({"story": sid, "anchor": 3, "focus": 3})).unwrap();
        s.execute("text.insert", &json!({"text": "x"})).unwrap();
        s.execute("text.select", &json!({"story": sid, "anchor": 3, "focus": 4})).unwrap();
        assert_eq!(s.execute("type.selectionAttrs", &json!({})).unwrap()["chars"]["size"], 12.0);
    }
}

#[cfg(test)]
mod text_color_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn unnamed_colours_go_to_text_when_asked() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 300, 200], "content": "text", "text": "colour me", "caret": false})).unwrap();
        let (fid, sid) = (r["id"].as_u64().unwrap(), r["story"].as_u64().unwrap());
        s.execute("selection.set", &json!({"ids": [fid]})).unwrap();
        let fill_of_frame = |s: &Session| s.doc().unwrap().doc.item(pagenor_doc::ItemId(fid)).unwrap().fill.swatch.clone();
        let before = fill_of_frame(&s);
        let r = s.execute("object.color", &json!({"color": "#ff0000", "text": true})).unwrap();
        let red = r["swatch"].as_str().unwrap().to_string();
        assert_eq!(fill_of_frame(&s), before, "the frame keeps its fill");
        let story = s.doc().unwrap().doc.story(pagenor_doc::StoryId(sid)).unwrap().clone();
        assert_eq!(story.char_format_at(3).over.fill.as_deref(), Some(red.as_str()));
        // A text selection takes it without asking.
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 3})).unwrap();
        let r = s.execute("object.color", &json!({"color": "#00ff00", "target": "stroke"})).unwrap();
        let story = s.doc().unwrap().doc.story(pagenor_doc::StoryId(sid)).unwrap().clone();
        assert_eq!(story.format_after(0).over.stroke.as_deref(), r["swatch"].as_str());
        assert_eq!(s.doc().unwrap().history.undo.len(), 3, "the frame, then one undo step per colour");
    }
}

#[cfg(test)]
mod drag_text_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn drag_selected_text_to_move_or_copy_it() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 500, 200], "content": "text", "text": "Hello brave world"})).unwrap();
        let (fid, sid) = (r["id"].as_u64().unwrap(), r["story"].as_u64().unwrap());
        // Spread point of the glyph at byte `b`.
        let at = |s: &Session, b: usize| {
            let d = &s.doc().unwrap().doc;
            let cs = pagenor_compose::compose_story(d, pagenor_doc::StoryId(sid), &Default::default());
            let l = &cs.frames[0].lines[0];
            let g = l.glyphs.iter().find(|g| g.byte == b).unwrap();
            json!([g.x + g.adv * 0.25, l.baseline - 3.0])
        };
        let end = |s: &Session| {
            let d = &s.doc().unwrap().doc;
            let cs = pagenor_compose::compose_story(d, pagenor_doc::StoryId(sid), &Default::default());
            let l = &cs.frames[0].lines[0];
            json!([l.end_x + 2.0, l.baseline - 3.0])
        };
        s.execute("text.select", &json!({"story": sid, "anchor": 6, "focus": 12})).unwrap();
        let r = s.execute("text.placeCaret", &json!({"frame": fid, "point": at(&s, 8)})).unwrap();
        assert_eq!(r["dragging"], true);
        s.execute("text.extendTo", &json!({"frame": fid, "point": end(&s)})).unwrap();
        s.execute("text.release", &json!({"frame": fid, "point": end(&s), "moved": true})).unwrap();
        let text = |s: &Session| s.doc().unwrap().doc.story(pagenor_doc::StoryId(sid)).unwrap().text.clone();
        assert_eq!(text(&s), "Hello worldbrave ");
        // Alt-drag copies (the moved text is still selected).
        s.execute("text.placeCaret", &json!({"frame": fid, "point": at(&s, 12)})).unwrap();
        s.execute("text.release", &json!({"frame": fid, "point": at(&s, 0), "moved": true, "copy": true})).unwrap();
        assert_eq!(text(&s), "brave Hello worldbrave ");
        // A click inside the selection just places the caret.
        s.execute("text.placeCaret", &json!({"frame": fid, "point": at(&s, 2)})).unwrap();
        s.execute("text.release", &json!({"frame": fid, "point": at(&s, 2), "moved": false})).unwrap();
        let t = s.doc().unwrap().selection.text.unwrap();
        assert_eq!(t.anchor, t.focus);
    }
}

#[cfg(test)]
mod nested_line_style_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn first_line_takes_the_nested_line_style() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("style.character.create", &json!({"name": "Lead", "chars": {"size": 18}})).unwrap();
        let text = "The opening line of this paragraph reads larger, and the lines after it return to the body size again.";
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 300, 400], "content": "text", "text": text})).unwrap();
        s.execute("text.select", &json!({"story": r["story"], "anchor": 0, "focus": 0})).unwrap();
        s.execute("type.para", &json!({"nestedLineStyles": [{"style": "Lead", "lines": 1}]})).unwrap();
        let sid = pagenor_doc::StoryId(r["story"].as_u64().unwrap());
        let cs = s.cache.get(&s.doc().unwrap().doc, sid, None);
        let lines = &cs.frames[0].lines;
        assert!(lines.len() >= 3);
        let size_of = |l: usize| cs.styles[lines[l].glyphs.iter().find(|g| g.visible).unwrap().style as usize].size;
        assert_eq!(size_of(0), 18.0, "the first line");
        assert!(
            lines[0].glyphs.iter().filter(|g| g.visible && g.adv > 0.0).all(|g| cs.styles[g.style as usize].size == 18.0),
            "the whole first line"
        );
        assert_eq!(size_of(1), 12.0, "the next lines");
        let back = pagenor_idml::import_idml(&pagenor_idml::export_idml(&s.doc().unwrap().doc)).unwrap();
        let st = back.stories.values().find(|st| st.text.starts_with("The opening")).unwrap();
        let nl = st.paras[0].para.nested_line_styles.clone().unwrap_or_default();
        assert_eq!((nl.len(), nl.first().map(|n| n.lines)), (1, Some(1)), "IDML AllNestedLineStyles");
        assert_eq!(nl[0].style, "Lead");
    }
}

#[cfg(test)]
mod border_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn paragraph_border_and_shading_follow_each_column() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let text = "word ".repeat(80);
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 400, 160], "content": "text", "text": text, "caret": false})).unwrap();
        s.execute("object.textFrameOptions", &json!({"ids": [r["id"]], "columns": 2})).unwrap();
        s.execute("text.select", &json!({"story": r["story"], "anchor": 0, "focus": 0})).unwrap();
        s.execute("type.para", &json!({"borderOn": true, "borderWeights": [2, 1, 2, 1], "borderOffsets": [4, 4, 4, 4], "borderColor": "[Black]", "shadingOn": true, "shadingOffsets": [4, 4, 4, 4]})).unwrap();
        let sid = pagenor_doc::StoryId(r["story"].as_u64().unwrap());
        let cs = s.cache.get(&s.doc().unwrap().doc, sid, None);
        let decos = &cs.frames[0].decos;
        let shading: Vec<_> = decos.iter().filter(|d| d.tint < 0.5).collect();
        assert_eq!(shading.len(), 2, "one shaded box per column");
        let edges = decos.len() - shading.len();
        assert_eq!(edges, 6, "top on the first part, bottom on the last, sides on both");
        let top = decos.iter().filter(|d| d.tint >= 0.5).map(|d| d.rect).fold(f64::MAX, |a, r| a.min(r.y0));
        let first_line = &cs.frames[0].lines[0];
        assert!((top - (first_line.baseline - first_line.ascent - 4.0 - 2.0)).abs() < 1e-6, "offset 4 + weight 2 above the text");
        let back = pagenor_idml::import_idml(&pagenor_idml::export_idml(&s.doc().unwrap().doc)).unwrap();
        let p = &back.stories.values().find(|st| st.text.starts_with("word")).unwrap().paras[0].para;
        assert_eq!(
            (p.border_on, p.border_weights, p.shading_offsets),
            (Some(true), Some([2.0, 1.0, 2.0, 1.0]), Some([4.0; 4])),
            "IDML paragraph border"
        );
    }
}

#[cfg(test)]
mod autocorrect_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn autocorrect_fixes_the_word_before_a_space() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 400, 200], "content": "text", "text": ""})).unwrap();
        let sid = pagenor_doc::StoryId(r["story"].as_u64().unwrap());
        s.execute("text.select", &json!({"story": sid.0, "anchor": 0, "focus": 0})).unwrap();
        let text = |s: &Session| s.doc().unwrap().doc.stories[&sid].text.clone();
        // Off by default.
        for c in ["t", "e", "h", " "] {
            s.execute("text.insert", &json!({"text": c})).unwrap();
        }
        assert_eq!(text(&s), "teh ");
        s.execute("prefs.set", &json!({"autocorrect": true})).unwrap();
        for c in ["T", "e", "h", " ", "c", "a", "t", "."] {
            s.execute("text.insert", &json!({"text": c})).unwrap();
        }
        assert_eq!(text(&s), "teh The cat.");
        // The caret ends after the inserted punctuation.
        assert_eq!(s.doc().unwrap().selection.text.unwrap().focus, "teh The cat.".len());
    }
}

#[cfg(test)]
mod break_tests {
    use serde_json::json;

    use crate::Session;

    /// Type › Insert Break Character: the break ends its paragraph, the caret starts the next one.
    #[test]
    fn inserted_break_ends_its_paragraph() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 400, 200], "content": "text", "text": "OneTwo\nThree"})).unwrap();
        let sid = pagenor_doc::StoryId(r["story"].as_u64().unwrap());
        let story = |s: &Session| s.doc().unwrap().doc.stories[&sid].clone();
        s.execute("text.select", &json!({"story": sid.0, "anchor": 3, "focus": 3})).unwrap();
        s.execute("text.insert", &json!({"text": "\u{e011}", "raw": true})).unwrap();
        assert_eq!(story(&s).text, "One\u{e011}\nTwo\nThree");
        assert_eq!(s.doc().unwrap().selection.text.unwrap().focus, "One\u{e011}\n".len());
        // At the end of a paragraph the break takes the place of its return.
        let at = story(&s).text.find("\nThree").unwrap();
        s.execute("text.select", &json!({"story": sid.0, "anchor": at, "focus": at})).unwrap();
        s.execute("text.insert", &json!({"text": "\u{e002}", "raw": true})).unwrap();
        let st = story(&s);
        assert_eq!(st.text, "One\u{e011}\nTwo\u{e002}\nThree");
        assert_eq!(st.paras.len(), 3);
        st.check().unwrap();
        // Typing after the break goes to the next paragraph; deleting the break or its return
        // removes both.
        let at = "One\u{e011}".len();
        s.execute("text.select", &json!({"story": sid.0, "anchor": at, "focus": at})).unwrap();
        s.execute("text.insert", &json!({"text": "x"})).unwrap();
        assert_eq!(story(&s).text, "One\u{e011}\nxTwo\u{e002}\nThree");
        s.execute("text.select", &json!({"story": sid.0, "anchor": at + 1, "focus": at + 1})).unwrap();
        s.execute("text.delete", &json!({})).unwrap();
        assert_eq!(story(&s).text, "OnexTwo\u{e002}\nThree");
        s.execute("text.select", &json!({"story": sid.0, "anchor": "OnexTwo".len(), "focus": "OnexTwo".len()})).unwrap();
        s.execute("text.delete", &json!({"forward": true})).unwrap();
        assert_eq!(story(&s).text, "OnexTwoThree");
    }
}

#[cfg(test)]
mod language_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn language_sets_quotes_spelling_and_hyphenation() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 400, 200], "content": "text", "text": ""})).unwrap();
        let sid = r["story"].as_u64().unwrap();
        s.execute("type.char", &json!({"attrs": {"language": "German: 2006 Reform"}})).unwrap();
        s.execute("text.insert", &json!({"text": "\"Wort\" ist's"})).unwrap();
        let text = s.doc().unwrap().doc.stories[&pagenor_doc::StoryId(sid)].text.clone();
        assert_eq!(text, "\u{201E}Wort\u{201C} ist\u{2019}s");
        // German words aren't English misspellings.
        let st = s.execute("spelling.check", &json!({"story": sid})).unwrap();
        assert!(st.as_array().unwrap().is_empty(), "{st}");
    }

    #[test]
    fn cjk_languages_have_their_quotes_and_no_english_rules() {
        use super::quote_marks;
        assert_eq!(quote_marks("Chinese: Simplified"), ['\u{201C}', '\u{201D}', '\u{2018}', '\u{2019}']);
        assert_eq!(quote_marks("Chinese: Traditional"), ['\u{300C}', '\u{300D}', '\u{300E}', '\u{300F}']);
        assert_eq!(quote_marks("Chinese"), ['\u{300C}', '\u{300D}', '\u{300E}', '\u{300F}']);
        assert_eq!(quote_marks("Japanese"), ['\u{300C}', '\u{300D}', '\u{300E}', '\u{300F}']);
        // Other spellings of the language names take the same quotes.
        assert_eq!(quote_marks("Simplified Chinese"), ['\u{201C}', '\u{201D}', '\u{2018}', '\u{2019}']);
        assert_eq!(quote_marks("zh_CN"), ['\u{201C}', '\u{201D}', '\u{2018}', '\u{2019}']);
        assert_eq!(quote_marks("Chinese (Traditional)"), ['\u{300C}', '\u{300D}', '\u{300E}', '\u{300F}']);
        assert_eq!(quote_marks("zh-TW"), ['\u{300C}', '\u{300D}', '\u{300E}', '\u{300F}']);
        assert_eq!(quote_marks("ja_JP"), ['\u{300C}', '\u{300D}', '\u{300E}', '\u{300F}']);
        for l in ["Japanese", "Korean", "Chinese", "Chinese: Simplified", "Chinese: Traditional"] {
            assert!(!pagenor_compose::is_english(l), "{l}: no English hyphenation or spelling");
        }
    }

    #[test]
    fn locale_coded_languages_take_their_quotes_and_rules() {
        use super::quote_marks;
        const GERMAN: [char; 4] = ['\u{201E}', '\u{201C}', '\u{201A}', '\u{2018}'];
        const DUTCH: [char; 4] = ['\u{201E}', '\u{201D}', '\u{201A}', '\u{2019}'];
        const GUILLEMETS: [char; 4] = ['\u{00AB}', '\u{00BB}', '\u{2039}', '\u{203A}'];
        const SPANISH: [char; 4] = ['\u{00AB}', '\u{00BB}', '\u{201C}', '\u{201D}'];
        const ENGLISH: [char; 4] = ['\u{201C}', '\u{201D}', '\u{2018}', '\u{2019}'];
        const CORNERS: [char; 4] = ['\u{300C}', '\u{300D}', '\u{300E}', '\u{300F}'];
        for (language, quotes, english) in [
            ("de_DE_2006", GERMAN, false),
            ("German: 2006 Reform", GERMAN, false),
            ("de_CH_2006", GUILLEMETS, false),
            ("German: Swiss 2006 Reform", GUILLEMETS, false),
            ("nl_NL_2005", DUTCH, false),
            ("Dutch: 2005 Reform", DUTCH, false),
            ("English: USA", ENGLISH, true),
            ("English: UK", ENGLISH, true),
            ("en_GB", ENGLISH, true),
            ("Spanish: Castilian", SPANISH, false),
            ("es_ES", SPANISH, false),
            ("French", GUILLEMETS, false),
            ("fr_FR", GUILLEMETS, false),
            ("nb_NO", GUILLEMETS, false),
            ("ja_JP", CORNERS, false),
            ("[No Language]", ENGLISH, false),
        ] {
            assert_eq!(quote_marks(language), quotes, "{language}");
            assert_eq!(pagenor_compose::is_english(language), english, "{language}");
        }
    }

    #[test]
    fn idml_language_names_keep_their_spelling_and_pick_the_language() {
        use std::io::Read;
        // A stand-in for Songti SC (first in the Simplified Chinese chain; the real one when installed).
        pagenor_fonts::FontDb::global().add_font(pagenor_fonts::testing::font_with("Songti SC", &['直']).unwrap());
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 300, 200], "content": "text", "text": "直"})).unwrap();
        s.execute("text.select", &json!({"story": r["story"], "anchor": 0, "focus": 3})).unwrap();
        s.execute("type.char", &json!({"attrs": {"language": "Simplified Chinese"}})).unwrap();
        let idml = pagenor_idml::export_idml(&s.doc().unwrap().doc);
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(idml.clone())).unwrap();
        let stories: String = (0..z.len())
            .map(|i| {
                let mut f = z.by_index(i).unwrap();
                let mut x = String::new();
                if f.name().starts_with("Stories/") {
                    f.read_to_string(&mut x).unwrap();
                }
                x
            })
            .collect();
        assert!(stories.contains(r#"AppliedLanguage="$ID/Simplified Chinese""#), "{stories}");
        // The name comes back as written and sets the text as Simplified Chinese.
        let mut back = pagenor_idml::import_idml(&idml).unwrap();
        back.settings.glyph_fallback = true;
        let st = back.stories.values().find(|st| st.text.contains('直')).unwrap();
        let (_, base) = back.styles.resolve_para(&st.paras[0]);
        assert_eq!(back.styles.resolve_char(&base, st.char_format_at(0)).language, "Simplified Chinese");
        let cs = pagenor_compose::compose_story(&back, st.id, &Default::default());
        let face = cs.frames[0].lines[0].glyphs.iter().find(|g| g.byte == 0).unwrap().face;
        assert_eq!(face.family, "Songti SC");
    }
}

#[cfg(test)]
mod tcy_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn tate_chu_yoko_toggles_on_the_selection() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 200, 400], "content": "text", "text": "令和12年", "vertical": true})).unwrap();
        let sid = r["story"].as_u64().unwrap();
        let at = "令和".len();
        s.execute("text.select", &json!({"story": sid, "anchor": at, "focus": at + 2})).unwrap();
        let get = |s: &Session| s.doc().unwrap().doc.stories[&pagenor_doc::StoryId(sid)].char_format_at(at + 1).over.tate_chu_yoko;
        s.execute("type.tateChuYoko", &json!({})).unwrap();
        assert_eq!(get(&s), Some(true));
        s.execute("type.tateChuYoko", &json!({})).unwrap();
        assert_eq!(get(&s), Some(false));
        s.execute("type.tateChuYoko", &json!({"on": true})).unwrap();
        assert_eq!(get(&s), Some(true));
    }

    #[test]
    fn ruby_and_kenten_on_the_selection() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 400, 200], "content": "text", "text": "漢字です"})).unwrap();
        let sid = r["story"].as_u64().unwrap();
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": "漢字".len()})).unwrap();
        s.execute("type.ruby", &json!({"text": "かんじ"})).unwrap();
        s.execute("type.kenten", &json!({})).unwrap();
        let f = |s: &Session| s.doc().unwrap().doc.stories[&pagenor_doc::StoryId(sid)].char_format_at(1).over.clone();
        assert_eq!(f(&s).ruby.as_deref(), Some("かんじ"));
        assert_eq!(f(&s).kenten, Some(true));
        s.execute("type.kenten", &json!({})).unwrap();
        s.execute("type.ruby", &json!({"text": ""})).unwrap();
        assert_eq!(f(&s).kenten, Some(false));
        assert_eq!(f(&s).ruby.as_deref(), Some(""));
    }
}

#[cfg(test)]
mod bidi_caret_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn arrow_keys_in_a_right_to_left_paragraph() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 400, 200], "content": "text", "text": "سلام عليكم"})).unwrap();
        let sid = r["story"].as_u64().unwrap();
        s.execute("type.para", &json!({"attrs": {"direction": "rightToLeft"}})).unwrap();
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 0})).unwrap();
        // Left moves forward through right-to-left text, Right back.
        let p = s.execute("text.move", &json!({"dir": "left"})).unwrap()["pos"].as_u64().unwrap();
        assert_eq!(p, 'س'.len_utf8() as u64);
        let p = s.execute("text.move", &json!({"dir": "right"})).unwrap()["pos"].as_u64().unwrap();
        assert_eq!(p, 0);
        // By words too.
        let p = s.execute("text.move", &json!({"dir": "left", "word": true})).unwrap()["pos"].as_u64().unwrap();
        assert!(p >= "سلام".len() as u64, "{p}");
    }
}

#[cfg(test)]
mod arabic_tests {
    use super::*;
    #[test]
    fn arabic_story_direction_command_validates_and_supports_undo() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [0, 0, 300, 200], "content": "text", "text": "abc"})).unwrap();
        let sid = StoryId(r["story"].as_u64().unwrap());
        let before = s.cache.get(&s.doc().unwrap().doc, sid, None);
        s.execute("story.setDirection", &json!({"story": sid.0, "direction": "rightToLeft"})).unwrap();
        assert_eq!(s.doc().unwrap().doc.story(sid).unwrap().direction, pagenor_doc::TextDirection::RightToLeft);
        let after = s.cache.get(&s.doc().unwrap().doc, sid, None);
        assert!(!std::sync::Arc::ptr_eq(&before, &after));
        assert!(s.execute("story.setDirection", &json!({"story": sid.0, "direction": "unknown"})).is_err());
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc.story(sid).unwrap().direction, pagenor_doc::TextDirection::LeftToRight);
    }
}

#[cfg(test)]
mod korean_breaks_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn korean_character_breaks_are_a_paragraph_attribute() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 400, 200], "content": "text", "text": "한국어 문장"})).unwrap();
        let sid = pagenor_doc::StoryId(r["story"].as_u64().unwrap());
        s.execute("type.para", &json!({"attrs": {"koreanCharBreaks": true}})).unwrap();
        assert_eq!(s.doc().unwrap().doc.story(sid).unwrap().paras[0].para.korean_char_breaks, Some(true));
        s.execute("style.paragraph.create", &json!({"name": "Korean", "para": {"koreanCharBreaks": true}})).unwrap();
        assert_eq!(s.doc().unwrap().doc.styles.para("Korean").unwrap().para.korean_char_breaks, Some(true));
    }
}

#[cfg(test)]
mod story_direction_tests {
    use pagenor_doc::{ItemId, StoryId};
    use serde_json::json;

    use crate::Session;

    fn frame(s: &mut Session, rect: [f64; 4], text: &str, vertical: bool) -> (ItemId, StoryId) {
        let r = s.execute("frame.create", &json!({"rect": rect, "content": "text", "text": text, "caret": false, "vertical": vertical})).unwrap();
        (ItemId(r["id"].as_u64().unwrap()), StoryId(r["story"].as_u64().unwrap()))
    }

    /// Which frames of the story are composed vertically, in thread order.
    fn composed(s: &Session, sid: StoryId) -> Vec<bool> {
        s.cache.get(&s.doc().unwrap().doc, sid, None).frames.iter().map(|f| f.vertical).collect()
    }

    #[test]
    fn story_direction_turns_every_frame_of_the_story() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let (a, sid) = frame(&mut s, [72.0, 72.0, 200.0, 400.0], "縦書きの文章です。", false);
        let (b, _) = frame(&mut s, [300.0, 72.0, 428.0, 400.0], "", false);
        s.edit(|d, _| Ok(d.thread(a, b)?)).unwrap();
        assert_eq!(composed(&s, sid), [false, false]);
        // From the second frame selected, through Type ▸ Story Direction.
        s.execute("selection.set", &json!({"ids": [b.0]})).unwrap();
        s.execute("type.storyDirection", &json!({"vertical": true})).unwrap();
        assert_eq!(composed(&s, sid), [true, true]);
        // From a caret in the text.
        s.execute("text.select", &json!({"story": sid.0, "anchor": 0, "focus": 0})).unwrap();
        s.execute("type.storyDirection", &json!({"vertical": false})).unwrap();
        assert_eq!(composed(&s, sid), [false, false]);
        // The frame option sets the frame's story.
        s.execute("object.textFrameOptions", &json!({"ids": [a.0], "vertical": true})).unwrap();
        assert_eq!(composed(&s, sid), [true, true]);
        // Undo puts it back.
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(composed(&s, sid), [false, false]);
    }

    #[test]
    fn a_frame_threaded_onto_a_vertical_story_turns_vertical() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let (a, sid) = frame(&mut s, [72.0, 72.0, 200.0, 400.0], "縦書きの文章です。", true);
        let (b, _) = frame(&mut s, [300.0, 72.0, 428.0, 400.0], "", false);
        let c = s.execute("frame.create", &json!({"rect": [450, 72, 550, 400]})).unwrap();
        let c = ItemId(c["id"].as_u64().unwrap());
        s.edit(|d, _| {
            d.thread(a, b)?;
            Ok(d.thread(b, c)?)
        })
        .unwrap();
        assert_eq!(composed(&s, sid), [true, true, true]);
    }
}

#[cfg(test)]
mod vertical_caret_tests {
    use pagenor_doc::StoryId;
    use serde_json::json;

    use crate::Session;

    /// A story set in three or more lines; returns its id.
    fn story(s: &mut Session, vertical: bool) -> StoryId {
        s.execute("file.new", &json!({})).unwrap();
        let text = "一二三四五六七八九十".repeat(8);
        let rect = if vertical { [72, 72, 200, 400] } else { [72, 72, 400, 200] };
        let r = s.execute("frame.create", &json!({"rect": rect, "content": "text", "text": text, "vertical": vertical})).unwrap();
        StoryId(r["story"].as_u64().unwrap())
    }

    fn mv(s: &mut Session, dir: &str, extend: bool, word: bool) -> usize {
        s.execute("text.move", &json!({"dir": dir, "extend": extend, "word": word})).unwrap()["pos"].as_u64().unwrap() as usize
    }

    /// (line index, position along the line) of the caret at `pos`.
    fn place(s: &Session, sid: StoryId, pos: usize) -> (usize, f64) {
        let cs = s.cache.get(&s.doc().unwrap().doc, sid, None);
        let (_, x, baseline, _, _) = crate::compose::caret(&cs, pos).unwrap();
        let line = cs.frames[0].lines.iter().position(|l| (l.baseline - baseline).abs() < 0.01).unwrap();
        (line, x)
    }

    #[test]
    fn arrow_keys_follow_vertical_lines() {
        let mut s = Session::new();
        let sid = story(&mut s, true);
        assert!(s.cache.get(&s.doc().unwrap().doc, sid, None).frames[0].lines.len() >= 3);
        let c = '一'.len_utf8();
        s.execute("text.select", &json!({"story": sid.0, "anchor": 3 * c, "focus": 3 * c})).unwrap();
        // Down and Up move along the line, a character at a time.
        assert_eq!(mv(&mut s, "down", false, false), 4 * c);
        assert_eq!(mv(&mut s, "up", false, false), 3 * c);
        // Left moves to the next line (lines follow each other right to left), keeping the
        // position along the line; Right comes back.
        let (line, x) = place(&s, sid, 3 * c);
        let next = mv(&mut s, "left", false, false);
        let (nline, nx) = place(&s, sid, next);
        assert_eq!(nline, line + 1);
        assert!((nx - x).abs() < 0.5, "{x} {nx}");
        assert_eq!(mv(&mut s, "right", false, false), 3 * c);
        // Shift extends.
        assert_eq!(mv(&mut s, "down", true, false), 4 * c);
        let t = s.doc().unwrap().selection.text.unwrap();
        assert_eq!((t.anchor, t.focus), (3 * c, 4 * c));
        let p = mv(&mut s, "left", true, false);
        let t = s.doc().unwrap().selection.text.unwrap();
        assert_eq!((t.anchor, t.focus), (3 * c, p));
        assert_eq!(place(&s, sid, p).0, line + 1);
        // With a selection, Up collapses it to its start.
        assert_eq!(mv(&mut s, "up", false, false), 3 * c);
        // By words: Alt+Down is the vertical Alt+Right.
        let text = s.doc().unwrap().doc.story(sid).unwrap().text.clone();
        assert_eq!(mv(&mut s, "down", false, true), super::next_word(&text, 3 * c));
    }

    #[test]
    fn arrow_keys_in_horizontal_lines() {
        let mut s = Session::new();
        let sid = story(&mut s, false);
        let c = '一'.len_utf8();
        s.execute("text.select", &json!({"story": sid.0, "anchor": 3 * c, "focus": 3 * c})).unwrap();
        assert_eq!(mv(&mut s, "right", false, false), 4 * c);
        assert_eq!(mv(&mut s, "left", false, false), 3 * c);
        let (line, x) = place(&s, sid, 3 * c);
        let next = mv(&mut s, "down", false, false);
        let (nline, nx) = place(&s, sid, next);
        assert_eq!(nline, line + 1);
        assert!((nx - x).abs() < 0.5, "{x} {nx}");
        assert_eq!(mv(&mut s, "up", false, false), 3 * c);
    }
}
#[cfg(test)]
#[path = "text/tests_payload.rs"]
mod tests_payload;

#[cfg(test)]
mod story_query_contract_tests {
    use serde_json::json;
    #[test]
    fn missing_story_errors_but_valid_empty_and_selected_stories_succeed() {
        let mut s = crate::Session::new();
        s.execute("file.new", &json!({})).unwrap();
        assert!(s.execute("story.get", &json!({"story":999})).unwrap_err().to_string().contains("no such story"));
        let f = s.execute("frame.create", &json!({"rect":[36,36,300,200],"content":"text"})).unwrap();
        assert_eq!(s.execute("story.get", &json!({"story":f["story"]})).unwrap()["text"], "");
        assert_eq!(s.execute("story.get", &json!({"frame":f["id"]})).unwrap()["text"], "");
        s.execute("text.select", &json!({"story":f["story"],"anchor":0})).unwrap();
        assert_eq!(s.execute("story.get", &json!({})).unwrap()["text"], "");
    }
}

#[cfg(test)]
mod rule_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn a_partial_rule_edit_keeps_the_other_fields() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let rule = json!({"on": true, "weight": 3.0, "color": "[Black]", "tint": 0.5, "columnWidth": false, "offset": 4.0, "leftIndent": 6.0, "rightIndent": 2.0});
        s.execute("style.paragraph.create", &json!({"name": "Ruled", "para": {"ruleBelow": rule}})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 300, 400], "content": "text", "text": "One\nTwo"})).unwrap();
        s.execute("text.select", &json!({"story": r["story"], "anchor": 0, "focus": 0})).unwrap();
        s.execute("style.paragraph.apply", &json!({"name": "Ruled"})).unwrap();
        // Local: only the colour changes; the rest is inherited from the style.
        s.execute("type.para", &json!({"attrs": {"ruleBelow": {"color": "[Registration]"}}})).unwrap();
        let attrs = s.execute("type.selectionAttrs", &json!({})).unwrap();
        let mut want = rule.clone();
        want["color"] = json!("[Registration]");
        assert_eq!(attrs["para"]["ruleBelow"], want);
        assert_eq!(attrs["para"]["ruleAbove"]["on"], false, "the other rule is untouched");
        // Style: only the weight changes.
        s.execute("style.paragraph.edit", &json!({"name": "Ruled", "para": {"ruleBelow": {"weight": 1.5}}})).unwrap();
        let st = s.doc().unwrap().doc.styles.para("Ruled").cloned().unwrap();
        let below = serde_json::to_value(st.para.rule_below.unwrap()).unwrap();
        let mut want = rule.clone();
        want["weight"] = json!(1.5);
        assert_eq!(below, want);
        assert!(s.execute("type.para", &json!({"attrs": {"ruleBelow": {"thickness": 2}}})).is_err(), "unknown rule field");
    }

    #[test]
    fn rule_above_width_follows_column_or_text() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 400, 400], "content": "text", "text": "Short"})).unwrap();
        s.execute("text.select", &json!({"story": r["story"], "anchor": 0, "focus": 0})).unwrap();
        let sid = pagenor_doc::StoryId(r["story"].as_u64().unwrap());
        let mut widths = vec![];
        for column in [true, false] {
            s.execute("type.para", &json!({"ruleAbove": {"on": true, "columnWidth": column}})).unwrap();
            let cs = s.cache.get(&s.doc().unwrap().doc, sid, None);
            widths.push(cs.frames[0].decos[0].rect.width());
        }
        assert!((widths[0] - 328.0).abs() < 1e-6, "column: {widths:?}");
        assert!(widths[1] < 100.0, "text: {widths:?}");
    }
}

#[cfg(test)]
mod double_triple_click_tests {
    use serde_json::json;

    use crate::Session;

    /// Double-click (`text.selectWord`) selects the clicked word; triple-click
    /// (`text.selectLine`) selects the whole composed line.
    #[test]
    fn select_word_and_select_line() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s
            .execute("frame.create", &json!({"rect": [72, 72, 500, 200], "content": "text", "text": "Hello brave world\nSecond line here"}))
            .unwrap();
        let (fid, sid) = (r["id"].as_u64().unwrap(), r["story"].as_u64().unwrap());
        // Spread point of the glyph at byte `b`.
        let at = |s: &Session, b: usize| {
            let d = &s.doc().unwrap().doc;
            let cs = pagenor_compose::compose_story(d, pagenor_doc::StoryId(sid), &Default::default());
            let (l, g) = cs.frames[0].lines.iter().find_map(|l| l.glyphs.iter().find(|g| g.byte == b).map(|g| (l, g))).unwrap();
            json!([g.x + g.adv * 0.25, l.baseline - 3.0])
        };
        let text = s.doc().unwrap().doc.story(pagenor_doc::StoryId(sid)).unwrap().text.clone();

        // Double-click inside "brave" selects just that word.
        let b = text.find("brave").unwrap() + 1;
        s.execute("text.selectWord", &json!({"frame": fid, "point": at(&s, b)})).unwrap();
        let t = s.doc().unwrap().selection.text.unwrap();
        assert_eq!(&text[t.anchor.min(t.focus)..t.anchor.max(t.focus)], "brave");

        // Triple-click anywhere on the first line selects the whole line.
        let b = text.find("world").unwrap() + 1;
        s.execute("text.selectLine", &json!({"frame": fid, "point": at(&s, b)})).unwrap();
        let t = s.doc().unwrap().selection.text.unwrap();
        assert_eq!(&text[t.anchor.min(t.focus)..t.anchor.max(t.focus)], "Hello brave world");

        // Triple-click on the second line selects only that line.
        let b = text.find("Second").unwrap() + 2;
        s.execute("text.selectLine", &json!({"frame": fid, "point": at(&s, b)})).unwrap();
        let t = s.doc().unwrap().selection.text.unwrap();
        assert_eq!(&text[t.anchor.min(t.focus)..t.anchor.max(t.focus)], "Second line here");
    }
}

#[cfg(test)]
mod tests_drag;
#[cfg(test)]
#[path = "text/tests_eof.rs"]
mod tests_eof;
#[cfg(test)]
#[path = "text/tests_eof_consumers_markers.rs"]
mod tests_eof_consumers_markers;
#[cfg(test)]
#[path = "text/tests_eof_consumers_ranges.rs"]
mod tests_eof_consumers_ranges;
#[cfg(test)]
#[path = "text/tests_eof_transport.rs"]
mod tests_eof_transport;
#[cfg(test)]
#[path = "text/tests_inheritance.rs"]
mod tests_inheritance;

#[cfg(test)]
use pagenor_format as fixture_format;
#[cfg(test)]
#[path = "../../tests/support/eof_format.rs"]
mod eof_fixture;

#[cfg(test)]
mod tests_eof_upstream;

/// The selected character/caret format, retaining persisted EOF and pending typing attributes.
pub(crate) fn effective_char_format(s: &Session, t: &Target) -> Result<pagenor_doc::story::CharFormat> {
    let st = s.doc()?;
    let story = st.doc.text_story(t.story, t.cell).ok_or(pagenor_doc::DocError::NoStory(t.story))?;
    let mut cf = if t.range.is_empty() {
        story_typing_format(story, t.range.start, t.cell.is_none()).into_owned()
    } else {
        story.format_after(t.range.start).clone()
    };
    if let Some(f) = typing_format(s) {
        apply_typing_format(&mut cf, f);
    }
    Ok(cf)
}

#[cfg(test)]
mod case_tests {
    use super::case_map;

    #[test]
    fn title_case_keeps_attached_marks_inside_the_word() {
        for (source, expected) in
            [("e\u{301}CLAIR", "E\u{301}clair"), ("a\u{308}\u{301}BC", "A\u{308}\u{301}bc"), ("ÉCLAIR E\u{301}CLAIR", "Éclair E\u{301}clair")]
        {
            let mapped = case_map(source, "title");
            assert_eq!(mapped.len(), source.chars().count(), "one mapping per source character");
            assert_eq!(mapped.concat(), expected);
        }
    }

    #[test]
    fn title_case_preserves_existing_word_boundaries() {
        for (source, expected) in [
            ("don't stop o’NEILL", "Don't Stop O’neill"),
            ("'HELLO' ’WORLD’", "'hello' ’world’"),
            ("alpha-beta.gamma/delta_OMEGA", "Alpha-Beta.Gamma/Delta_Omega"),
            ("123ABC abc123DEF", "123abc Abc123def"),
            ("\u{600}HELLO", "\u{600}Hello"),
            ("\u{600}'HELLO", "\u{600}'hello"),
            ("\u{600}’HELLO", "\u{600}’hello"),
            ("\u{301}HELLO", "\u{301}Hello"),
        ] {
            assert_eq!(case_map(source, "title").concat(), expected);
        }
    }

    #[test]
    fn case_mapping_preserves_other_modes_and_script_policy() {
        assert_eq!(case_map("ßİ", "upper"), ["SS", "İ"]);
        assert_eq!(case_map("ßİ", "lower"), ["ß", "i\u{307}"]);
        assert_eq!(case_map("HELLO. E\u{301}CLAIR!", "sentence").concat(), "Hello. E\u{301}clair!");
    }
}

/// The selection's leading, stepped by `delta` points, each run from its own current leading
/// Starts from the resolved value (size × the paragraph's Auto
/// Leading percentage) when a run's leading was `Auto`, as a plain point value from then on
/// (After Effects and InDesign both leave Auto once it is stepped).
fn leading_step(s: &mut Session, delta: f64) -> Result<Value> {
    use pagenor_doc::Leading;
    if !delta.is_finite() {
        return Err(bad("type.leadingStep", "`amount` must be a number"));
    }
    let targets = format_targets(s);
    if let [t] = targets.as_slice()
        && t.range.is_empty()
    {
        // A caret: step the typing format from its own resolved leading, through the existing typing-format path.
        let cur = selection_attrs(s, &json!({}))?;
        let size = cur["chars"]["size"].as_f64().unwrap_or(12.0);
        let auto_pct = cur["para"]["autoLeading"].as_f64().unwrap_or(1.2);
        let current = match cur["chars"]["leading"]["kind"].as_str() {
            Some("points") => cur["chars"]["leading"]["value"].as_f64().unwrap_or(size * auto_pct),
            _ => size * auto_pct,
        };
        let value = (current + delta).clamp(0.0, 5000.0);
        return format_chars(s, &json!({"leading": {"kind": "points", "value": value}}));
    }
    s.edit(|d, _| {
        let styles = d.styles.clone();
        let mut out = json!({});
        for t in &targets {
            let Some(st) = d.text_story_mut(t.story, t.cell) else { continue };
            let step = |f: &mut pagenor_doc::CharFormat, pc: &pagenor_doc::CharProps, auto_pct: f64, out: &mut Value| {
                let resolved = styles.resolve_char(pc, f);
                let current = match resolved.leading {
                    Leading::Points(v) => v,
                    Leading::Auto => resolved.size * auto_pct,
                };
                let value = (current + delta).clamp(0.0, 5000.0);
                f.over.leading = Some(Leading::Points(value));
                *out = json!({"leading": value});
            };
            if st.is_empty() {
                // An empty story (one of several selected frames): its one run is the format typing takes.
                let (pp, pc) = styles.resolve_para(&st.paras.first().cloned().unwrap_or_default());
                if let Some(run) = st.chars.first_mut() {
                    step(&mut run.format, &pc, pp.auto_leading, &mut out);
                    st.rev = st.rev.wrapping_add(1);
                }
                continue;
            }
            let text_len = st.text.len();
            for (i, pr) in st.para_ranges().into_iter().enumerate() {
                // A selected paragraph return belongs to its paragraph: an empty paragraph's mark alone sets that line's height.
                let end = if pr.end < t.range.end && pr.end < text_len { pr.end + 1 } else { pr.end };
                let r = pr.start.max(t.range.start)..end.min(t.range.end);
                let Some(para) = st.paras.get(i).cloned() else { break };
                if r.is_empty() {
                    continue;
                }
                let (pp, pc) = styles.resolve_para(&para);
                st.format_chars(r, |f| step(f, &pc, pp.auto_leading, &mut out));
            }
        }
        Ok(out)
    })
}

#[cfg(test)]
mod leading_step_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn steps_from_the_auto_leading_value_then_in_plain_points() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 300, 200], "content": "text", "text": "leading"})).unwrap();
        s.execute("text.select", &json!({"story": r["story"], "anchor": 0, "focus": 7})).unwrap();
        // 12pt text at the default Auto Leading (120%) starts at 14.4pt.
        let leading = |s: &mut Session| s.execute("type.selectionAttrs", &json!({})).unwrap()["chars"]["leading"].clone();
        let points = |v: &serde_json::Value| (v["kind"] == "points").then(|| v["value"].as_f64().unwrap());
        assert_eq!(leading(&mut s), json!({"kind": "auto"}));
        s.execute("type.leadingStep", &json!({"amount": 2.0})).unwrap();
        assert!((points(&leading(&mut s)).unwrap() - 16.4).abs() < 1e-9);
        s.execute("type.leadingStep", &json!({"amount": -2.0})).unwrap();
        assert!((points(&leading(&mut s)).unwrap() - 14.4).abs() < 1e-9, "back to the resolved Auto value, now plain points");
        s.execute("type.leadingStep", &json!({"amount": -20.0})).unwrap();
        assert_eq!(leading(&mut s), json!({"kind": "points", "value": 0.0}), "clamped, never negative");
    }

    #[test]
    fn a_mixed_selection_steps_each_run_from_its_own_leading() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 300, 200], "content": "text", "text": "tenptwenty"})).unwrap();
        // "ten" (0..3) at 10pt leading, "pt" (3..5) stays Auto, "wenty" (5..10) at 20pt leading.
        s.execute("text.select", &json!({"story": r["story"], "anchor": 0, "focus": 3})).unwrap();
        s.execute("type.char", &json!({"attrs": {"leading": {"kind": "points", "value": 10.0}}})).unwrap();
        s.execute("text.select", &json!({"story": r["story"], "anchor": 5, "focus": 10})).unwrap();
        s.execute("type.char", &json!({"attrs": {"leading": {"kind": "points", "value": 20.0}}})).unwrap();
        s.execute("text.select", &json!({"story": r["story"], "anchor": 0, "focus": 10})).unwrap();
        s.execute("type.leadingStep", &json!({"amount": 2.0})).unwrap();
        let leading_at = |s: &mut Session, at: usize| {
            s.execute("text.select", &json!({"story": r["story"], "anchor": at, "focus": at + 1})).unwrap();
            s.execute("type.selectionAttrs", &json!({})).unwrap()["chars"]["leading"].clone()
        };
        assert_eq!(leading_at(&mut s, 0), json!({"kind": "points", "value": 12.0}), "the 10pt run moved by 2, not to the first run's 12pt for both");
        assert_eq!(leading_at(&mut s, 3), json!({"kind": "points", "value": 16.4}), "the Auto run resolved (12pt text at 120%) then stepped");
        assert_eq!(leading_at(&mut s, 5), json!({"kind": "points", "value": 22.0}), "the 20pt run moved by 2, keeping its own value");
    }

    #[test]
    fn a_non_numeric_amount_is_refused_not_defaulted() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 300, 200], "content": "text", "text": "leading"})).unwrap();
        s.execute("text.select", &json!({"story": r["story"], "anchor": 0, "focus": 7})).unwrap();
        assert!(s.execute("type.leadingStep", &json!({"amount": "-2"})).is_err());
        let l = s.execute("type.selectionAttrs", &json!({})).unwrap()["chars"]["leading"].clone();
        assert_eq!(l, json!({"kind": "auto"}), "nothing changed");
    }

    #[test]
    fn a_selected_empty_paragraph_and_an_empty_story_step_too() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 300, 200], "content": "text", "text": "a\n\nb"})).unwrap();
        let leading_at = |s: &mut Session, at: usize| {
            s.execute("text.select", &json!({"story": r["story"], "anchor": at, "focus": at + 1})).unwrap();
            s.execute("type.selectionAttrs", &json!({})).unwrap()["chars"]["leading"].clone()
        };
        s.execute("text.select", &json!({"story": r["story"], "anchor": 0, "focus": 4})).unwrap();
        s.execute("type.leadingStep", &json!({"amount": 2.0})).unwrap();
        assert_eq!(leading_at(&mut s, 2), json!({"kind": "points", "value": 16.4}), "the empty paragraph's mark moved with its neighbours");
        // Two empty frames selected together.
        let e1 = s.execute("frame.create", &json!({"rect": [10, 10, 100, 100], "content": "text", "text": ""})).unwrap();
        let e2 = s.execute("frame.create", &json!({"rect": [200, 10, 300, 100], "content": "text", "text": ""})).unwrap();
        s.execute("selection.set", &json!({"ids": [e1["id"], e2["id"]]})).unwrap();
        s.execute("type.leadingStep", &json!({"amount": 2.0})).unwrap();
        for e in [&e1, &e2] {
            s.execute("text.select", &json!({"story": e["story"], "anchor": 0, "focus": 0})).unwrap();
            let l = s.execute("type.selectionAttrs", &json!({})).unwrap()["chars"]["leading"].clone();
            assert_eq!(l, json!({"kind": "points", "value": 16.4}));
        }
    }
}

impl Session {
    /// Every resolved paragraph touched by type.para, including a range's ending paragraph.
    /// Uses the same targets for text, selected frames, notes and table cells as formatting.
    pub fn selection_paras_all(&self, predicate: impl Fn(&pagenor_doc::ParaProps) -> bool) -> bool {
        let targets = format_targets(self);
        !targets.is_empty()
            && self.doc().is_ok_and(|state| {
                targets.iter().all(|target| {
                    state.doc.text_story(target.story, target.cell).is_some_and(|story| {
                        let (first, last) = (story.para_at(target.range.start), story.para_at(target.range.end.max(target.range.start)));
                        story.paras.get(first..=last).is_some_and(|paras| paras.iter().all(|p| predicate(&state.doc.styles.resolve_para(p).0)))
                    })
                })
            })
    }
}

#[cfg(test)]
mod paragraph_scope81_tests {
    use super::*;
    #[test]
    fn paragraph_predicate_matches_the_command_scope_at_end_boundaries() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect":[36,36,400,400],"content":"text","text":"One\nTwo"})).unwrap();
        let sid = r["story"].as_u64().unwrap();
        s.execute("text.select", &json!({"story":sid,"anchor":5,"focus":5})).unwrap();
        s.execute("type.para", &json!({"attrs":{"dropCapChars":2}})).unwrap();
        s.execute("text.select", &json!({"story":sid,"anchor":0,"focus":2})).unwrap();
        assert!(s.selection_paras_all(|p| p.drop_cap_chars == 0));
        s.execute("text.select", &json!({"story":sid,"anchor":0,"focus":4})).unwrap();
        assert!(!s.selection_paras_all(|p| p.drop_cap_chars == 0));
        // Exact engine/import requests do not opt into the UI's one-character convenience.
        s.execute("type.para", &json!({"attrs":{"dropCapLines":3,"dropCapChars":0}})).unwrap();
        assert!(s.selection_paras_all(|p| p.drop_cap_chars == 0));
    }
}

#[cfg(test)]
mod table_return_tests {
    use serde_json::json;

    use crate::Session;

    /// Backspace and Delete at the returns around a table keep the text beside it in its own paragraph.
    #[test]
    fn deleting_keeps_text_out_of_a_tables_paragraph() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"primaryTextFrame": true})).unwrap();
        let sid = s.doc().unwrap().doc.settings.primary_story.unwrap();
        s.execute("text.select", &json!({"story": sid.0, "anchor": 0, "focus": 0})).unwrap();
        s.execute("text.insert", &json!({"text": "ABCDEFGH IJ"})).unwrap();
        // An empty threaded frame: Smart Text Reflow looks for a page to remove after an edit.
        let first = s.doc().unwrap().doc.stories[&sid].frames[0];
        s.execute("text.thread", &json!({"from": first.0, "rect": [72, 72, 400, 200]})).unwrap();
        s.execute("text.select", &json!({"story": sid.0, "anchor": 2, "focus": 2})).unwrap();
        s.execute("table.insert", &json!({"rows": 1, "cols": 1})).unwrap();
        let text = |s: &Session| s.doc().unwrap().doc.stories[&sid].text.clone();
        let caret = |s: &Session| s.doc().unwrap().selection.text.unwrap().focus;
        let before = text(&s);
        let table = before.find(pagenor_doc::TABLE_ANCHOR).unwrap();
        let after = before.find("CDEFGH").unwrap();
        for tracking in [true, false] {
            s.execute("changes.track", &json!({"on": tracking})).unwrap();
            // The start of the paragraph after the table, then of the table's own.
            for start in [after, table] {
                s.execute("text.select", &json!({"story": sid.0, "anchor": start, "focus": start})).unwrap();
                let doc = s.doc().unwrap().doc.clone();
                s.execute("text.delete", &json!({})).unwrap();
                assert_eq!((text(&s), caret(&s)), (before.clone(), start - 1));
                s.execute("text.delete", &json!({"forward": true})).unwrap();
                assert_eq!((text(&s), caret(&s)), (before.clone(), start));
                // Stepping over the return is no edit: nothing to save or undo, and redo stays.
                assert!(std::sync::Arc::ptr_eq(&doc, &s.doc().unwrap().doc));
            }
        }
        // An empty paragraph after the table still goes.
        s.execute("text.select", &json!({"story": sid.0, "anchor": after, "focus": after})).unwrap();
        s.execute("text.insert", &json!({"text": "\n"})).unwrap();
        assert_ne!(text(&s), before);
        s.execute("text.select", &json!({"story": sid.0, "anchor": after, "focus": after})).unwrap();
        s.execute("text.delete", &json!({})).unwrap();
        assert_eq!(text(&s), before);
        // Deleting a word past the return takes the word and leaves the return.
        s.execute("text.select", &json!({"story": sid.0, "anchor": after - 1, "focus": after - 1})).unwrap();
        s.execute("text.delete", &json!({"forward": true, "word": true})).unwrap();
        assert_eq!(text(&s), before.replace("CDEFGH", ""));
    }

    /// Cut and Edit › Clear of a selection over a table's return keep that return.
    #[test]
    fn cut_and_clear_keep_text_out_of_a_tables_paragraph() {
        for id in ["edit.cut", "edit.clear"] {
            let mut s = Session::new();
            s.execute("file.new", &json!({"primaryTextFrame": true})).unwrap();
            let sid = s.doc().unwrap().doc.settings.primary_story.unwrap();
            let story = json!(sid.0);
            s.execute("text.select", &json!({"story": story, "anchor": 0, "focus": 0})).unwrap();
            s.execute("text.insert", &json!({"text": "ABCDEF"})).unwrap();
            // An empty threaded frame: Smart Text Reflow looks for a page to remove after an edit.
            let first = s.doc().unwrap().doc.stories[&sid].frames[0];
            s.execute("text.thread", &json!({"from": first.0, "rect": [72, 72, 400, 200]})).unwrap();
            s.execute("text.select", &json!({"story": story, "anchor": 2, "focus": 2})).unwrap();
            s.execute("table.insert", &json!({"rows": 1, "cols": 1})).unwrap();
            let text = |s: &Session| s.doc().unwrap().doc.stories[&sid].text.clone();
            let before = text(&s);
            let after = before.find("CDEF").unwrap();
            let table = before.find(pagenor_doc::TABLE_ANCHOR).unwrap();
            for tracking in [true, false] {
                s.execute("changes.track", &json!({"on": tracking})).unwrap();
                // Only the return after the table, or the one before it: no edit.
                for r in [after - 1..after, table - 1..table] {
                    s.execute("text.select", &json!({"story": story, "anchor": r.start, "focus": r.end})).unwrap();
                    let doc = s.doc().unwrap().doc.clone();
                    s.execute(id, &json!({})).unwrap();
                    assert!(std::sync::Arc::ptr_eq(&doc, &s.doc().unwrap().doc), "{id}, tracking {tracking}");
                    let t = s.doc().unwrap().selection.text.unwrap();
                    assert_eq!((t.anchor, t.focus), (r.start, r.start));
                }
                // Clear with only a caret is no edit either.
                if id == "edit.clear" {
                    s.execute("text.select", &json!({"story": story, "anchor": after, "focus": after})).unwrap();
                    let doc = s.doc().unwrap().doc.clone();
                    s.execute(id, &json!({})).unwrap();
                    assert!(std::sync::Arc::ptr_eq(&doc, &s.doc().unwrap().doc), "{id}, tracking {tracking}");
                }
                // The return and the text after it: only the text goes.
                s.execute("text.select", &json!({"story": story, "anchor": after - 1, "focus": after + 2})).unwrap();
                s.execute(id, &json!({})).unwrap();
                if tracking {
                    s.execute("changes.acceptAll", &json!({})).unwrap();
                }
                assert_eq!(text(&s), before.replace("CD", ""), "{id}, tracking {tracking}");
                s.execute("edit.undo", &json!({})).unwrap();
                if tracking {
                    s.execute("edit.undo", &json!({})).unwrap();
                }
                assert_eq!(text(&s), before);
            }
        }
    }
}
