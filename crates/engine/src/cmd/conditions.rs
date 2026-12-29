//! Window › Type & Tables › Conditional Text: conditions, applying them to text, showing and
//! hiding them.

use std::sync::Arc;

use pagenor_doc::{CharFormat, Condition, Document, ParaFormat, Story, Styles};
use serde_json::{Value, json};

use super::{CommandSpec, bad, cmd, has_doc, has_text, ok, str_param};

/// Indicator colours given to new conditions in turn (light, like the Layers panel's).
const COLORS: [[u8; 3]; 6] = [[79, 153, 255], [255, 79, 79], [79, 255, 79], [255, 179, 79], [179, 79, 255], [79, 230, 230]];

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(query "condition.list", "Conditions", [], None, "{} → [{name, color, visible}]", has_doc, |s, _| {
            Ok(serde_json::to_value(&s.doc()?.doc.conditions).unwrap_or_default())
        }),
        cmd!(
            "condition.new",
            "New Condition…",
            ["Window", "Type & Tables", "Conditional Text"],
            None,
            "{name, color?: [r, g, b], visible?} → {name}",
            has_doc,
            |s, p| {
                let name =
                    str_param(p, "name").map(str::trim).filter(|n| !n.is_empty()).ok_or_else(|| bad("condition.new", "`name` required"))?.to_string();
                let color = color_param(p);
                let visible = p.get("visible").and_then(Value::as_bool).unwrap_or(true);
                s.edit(|d, _| {
                    if d.conditions.iter().any(|c| c.name == name) {
                        return Err(bad("condition.new", format!("a condition named `{name}` exists")));
                    }
                    let color = color.unwrap_or(COLORS[d.conditions.len() % COLORS.len()]);
                    d.conditions.push(Condition { name: name.clone(), color, visible });
                    Ok(json!({"name": name}))
                })
            }
        ),
        cmd!("condition.options", "Condition Options…", [], None, "{name, to?: new name, color?: [r, g, b], visible?: bool}", has_doc, |s, p| {
            let name = str_param(p, "name").unwrap_or("").to_string();
            let to = str_param(p, "to").map(str::trim).filter(|n| !n.is_empty()).map(str::to_string);
            let color = color_param(p);
            let visible = p.get("visible").and_then(Value::as_bool);
            s.edit(|d, _| {
                if let Some(t) = &to
                    && *t != name
                    && d.conditions.iter().any(|c| c.name == *t)
                {
                    return Err(bad("condition.options", format!("a condition named `{t}` exists")));
                }
                let c = d.conditions.iter_mut().find(|c| c.name == name).ok_or_else(|| bad("condition.options", format!("no condition `{name}`")))?;
                if let Some(v) = color {
                    c.color = v;
                }
                if let Some(v) = visible {
                    c.visible = v;
                }
                if let Some(t) = to.as_ref().filter(|t| **t != name) {
                    c.name = t.clone();
                    rename_everywhere(d, &name, Some(t));
                }
                ok()
            })?;
            if let Some(t) = to.filter(|t| *t != name) {
                super::text::rename_typing_condition(s, &name, Some(&t));
            }
            ok()
        }),
        cmd!("condition.delete", "Delete Condition", [], None, "{name} — the text it was applied to stays (shown)", has_doc, |s, p| {
            let name = str_param(p, "name").unwrap_or("").to_string();
            s.edit(|d, _| {
                let n = d.conditions.len();
                d.conditions.retain(|c| c.name != name);
                if d.conditions.len() == n {
                    return Err(bad("condition.delete", format!("no condition `{name}`")));
                }
                rename_everywhere(d, &name, None);
                ok()
            })?;
            super::text::rename_typing_condition(s, &name, None);
            ok()
        }),
        cmd!(
            "condition.apply",
            "Apply Condition",
            [],
            None,
            "{name, on?: bool (default true), only?: bool (remove the others)} — to the selected text; `name: null` with `only` removes all",
            has_text,
            |s, p| {
                let name = str_param(p, "name").map(str::to_string);
                let on = p.get("on").and_then(Value::as_bool).unwrap_or(true);
                let only = p.get("only").and_then(Value::as_bool).unwrap_or(false);
                if let Some(n) = &name
                    && !s.doc()?.doc.conditions.iter().any(|c| c.name == *n)
                {
                    return Err(bad("condition.apply", format!("no condition `{n}`")));
                }
                let targets = super::text::format_targets(s);
                s.edit(|d, _| {
                    for t in &targets {
                        let Some(st) = d.text_story_mut(t.story, t.cell) else { continue };
                        if t.range.is_empty() {
                            continue;
                        }
                        st.format_chars(t.range.clone(), |f| {
                            let mut v = if only { Vec::new() } else { f.over.conditions.clone().unwrap_or_default() };
                            if let Some(n) = &name {
                                v.retain(|x| x != n);
                                if on {
                                    v.push(n.clone());
                                }
                            }
                            f.over.conditions = if v.is_empty() { None } else { Some(v) };
                        });
                    }
                    ok()
                })
            }
        ),
    ]
}

fn color_param(p: &Value) -> Option<[u8; 3]> {
    let a = p.get("color")?.as_array()?;
    let c = |i: usize| a.get(i).and_then(Value::as_f64).map(|v| v.clamp(0.0, 255.0) as u8);
    Some([c(0)?, c(1)?, c(2)?])
}

/// Whether a condition list names `name`.
fn names(conditions: Option<&Vec<String>>, name: &str) -> bool {
    conditions.is_some_and(|v| v.iter().any(|x| x == name))
}

/// Rename (or with `None`, remove) a condition in one list. An emptied list stays `Some([])`.
fn rename_in(conditions: &mut Option<Vec<String>>, from: &str, to: Option<&str>) {
    if let Some(v) = conditions {
        match to {
            Some(t) => v.iter_mut().filter(|x| *x == from).for_each(|x| *x = t.to_string()),
            None => v.retain(|x| x != from),
        }
    }
}

/// Whether the text of `st` itself (not what it contains) names the condition.
fn text_names(st: &Story, name: &str) -> bool {
    st.chars.iter().any(|r| names(r.format.over.conditions.as_ref(), name))
        || st
            .paras
            .iter()
            .any(|p| names(p.chars.conditions.as_ref(), name) || p.eof_inherited_chars.as_ref().is_some_and(|c| names(c.conditions.as_ref(), name)))
}

/// Whether `st`, its table cells, footnotes or endnotes name the condition.
fn story_names(st: &Story, name: &str) -> bool {
    text_names(st, name)
        || st.tables.values().any(|t| t.cells.iter().any(|c| story_names(&c.text, name)))
        || st.notes.iter().chain(&st.endnotes).any(|n| story_names(&n.text, name))
}

/// Whether text in paragraph `para` and character style `style`, with no condition override of
/// its own, takes a condition other than `except` from its styles: from the character style, or
/// else from the paragraph or one of its drop cap, nested, line or GREP styles, wherever in the
/// paragraph that applies.
fn inherits_condition(styles: &Styles, para: &ParaFormat, style: &str, except: &str) -> bool {
    let other = |v: &[String]| v.iter().any(|x| x != except);
    if let Some(own) = styles.char_style_attrs(style).conditions {
        return other(&own);
    }
    let (props, base) = styles.resolve_para(para);
    other(&base.conditions)
        || props
            .nested_styles
            .iter()
            .map(|n| &n.style)
            .chain(props.nested_line_styles.iter().map(|n| &n.style))
            .chain(props.grep_styles.iter().map(|g| &g.style))
            .chain([&props.drop_cap_style])
            .any(|s| styles.char_style_attrs(s).conditions.is_some_and(|v| other(&v)))
}

/// Rename (or with `None`, remove) a condition in every story's text, table cells, footnotes and
/// endnotes included, and in the paragraph and character styles. A style left without conditions
/// keeps the empty list, which hides those of the style it is based on. Text whose last condition
/// is removed drops its override, unless its styles would then give it another condition.
fn rename_everywhere(d: &mut Document, from: &str, to: Option<&str>) {
    fn fix_attrs(attrs: &mut pagenor_doc::CharAttrs, from: &str, to: Option<&str>) -> bool {
        if !names(attrs.conditions.as_ref(), from) {
            return false;
        }
        rename_in(&mut attrs.conditions, from, to);
        if attrs.conditions.as_ref().is_some_and(Vec::is_empty) {
            attrs.conditions = None;
        }
        true
    }
    fn fix_run(f: &mut CharFormat, para: Option<&ParaFormat>, styles: &Styles, from: &str, to: Option<&str>) {
        if names(f.over.conditions.as_ref(), from) {
            rename_in(&mut f.over.conditions, from, to);
            if f.over.conditions.as_ref().is_some_and(Vec::is_empty) && !para.is_some_and(|p| inherits_condition(styles, p, &f.style, from)) {
                f.over.conditions = None;
            }
        }
    }
    fn fix_text(st: &mut Story, styles: &Styles, from: &str, to: Option<&str>) {
        let revision_before = st.rev;
        if st.text.is_empty() {
            // Emptied text keeps the format typing takes in a zero-length run; formatting a range skips it.
            for run in &mut st.chars {
                fix_run(&mut run.format, st.paras.first(), styles, from, to);
            }
        } else if st.chars.iter().any(|r| names(r.format.over.conditions.as_ref(), from)) {
            // Paragraph by paragraph, returns included: each has its own styles to inherit from.
            let len = st.text.len();
            let paras: Vec<_> = st.para_ranges().into_iter().zip(st.paras.iter().cloned()).collect();
            for (r, para) in paras {
                st.format_chars(r.start..r.end.saturating_add(1).min(len), |f| fix_run(f, Some(&para), styles, from, to));
            }
        }
        for pf in &mut st.paras {
            if fix_attrs(&mut pf.chars, from, to) && pf.chars.conditions.is_none() && styles.resolve_para(pf).1.conditions.iter().any(|x| x != from) {
                // Its style has other conditions, which the paragraph's own list left out.
                pf.chars.conditions = Some(Vec::new());
            }
            if let Some(inherited) = &mut pf.eof_inherited_chars {
                fix_attrs(inherited, from, to);
            }
        }
        if st.rev == revision_before {
            st.rev = st.rev.wrapping_add(1);
        }
    }
    fn fix(st: &mut Story, styles: &Styles, from: &str, to: Option<&str>) {
        if text_names(st, from) {
            fix_text(st, styles, from, to);
        }
        for t in st.tables.values_mut() {
            if t.cells.iter().any(|c| story_names(&c.text, from)) {
                for c in &mut Arc::make_mut(t).cells {
                    fix(&mut c.text, styles, from, to);
                }
            }
        }
        for n in st.notes.iter_mut().chain(st.endnotes.iter_mut()) {
            if story_names(&n.text, from) {
                fix(&mut Arc::make_mut(n).text, styles, from, to);
            }
        }
    }
    let styles = Arc::clone(&d.styles);
    for st in d.stories.values_mut().filter(|st| story_names(st, from)) {
        let st = Arc::make_mut(st);
        let revision_before = st.rev;
        let staged_eof = st.text.ends_with('\n') && st.paras.last().is_some_and(|pf| !pf.chars.is_empty() || pf.eof_inherited_chars.is_some());
        fix(st, &styles, from, to);
        if staged_eof && let Some(pf) = st.paras.last_mut().filter(|pf| pf.chars.is_empty() && pf.eof_inherited_chars.is_none()) {
            // Removing the stage's last condition must not revive the preceding LF's overrides.
            pf.eof_inherited_chars = Some(pagenor_doc::CharAttrs::default());
        }
        // A change inside a cell or note shows in the story that holds it.
        if st.rev == revision_before {
            st.rev = st.rev.wrapping_add(1);
        }
    }
    let used = |c: &pagenor_doc::CharAttrs| names(c.conditions.as_ref(), from);
    if d.styles.paragraph.iter().any(|s| used(&s.chars)) || d.styles.character.iter().any(|s| used(&s.chars)) {
        let styles = d.styles_mut();
        styles.paragraph.iter_mut().for_each(|s| rename_in(&mut s.chars.conditions, from, to));
        styles.character.iter_mut().for_each(|s| rename_in(&mut s.chars.conditions, from, to));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;

    use crate::Session;

    #[test]
    fn hidden_condition_removes_text_from_the_layout() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 400, 300], "content": "text", "text": "Price: $10 / €9"})).unwrap();
        let sid = pagenor_doc::StoryId(r["story"].as_u64().unwrap());
        s.execute("condition.new", &json!({"name": "EU"})).unwrap();
        let eu = "Price: $10 / ".len();
        s.execute("text.select", &json!({"story": r["story"], "anchor": eu, "focus": "Price: $10 / €9".len()})).unwrap();
        s.execute("condition.apply", &json!({"name": "EU"})).unwrap();
        let end_x = |s: &Session| s.cache.get(&s.doc().unwrap().doc, sid, None).frames[0].lines[0].end_x;
        let shown = end_x(&s);
        s.execute("condition.options", &json!({"name": "EU", "visible": false})).unwrap();
        let hidden = end_x(&s);
        assert!(hidden < shown - 5.0, "{shown} → {hidden}");
        // Every byte still has a glyph (caret positions survive).
        let cs = s.cache.get(&s.doc().unwrap().doc, sid, None);
        assert!(cs.frames[0].lines[0].glyphs.iter().any(|g| g.byte >= eu && !g.visible));
        let html = s.execute("file.exportHtml", &json!({})).unwrap()["text"].as_str().unwrap().to_string();
        assert!(html.contains("$10") && !html.contains("€9"), "hidden text isn't exported");
        let back = pagenor_idml::import_idml(&pagenor_idml::export_idml(&s.doc().unwrap().doc)).unwrap();
        assert_eq!(back.conditions, s.doc().unwrap().doc.conditions, "IDML Condition");
        let bs = back.stories.values().find(|st| st.text.contains("€9")).unwrap();
        assert!(bs.chars.iter().any(|r| r.format.over.conditions.as_deref() == Some(&["EU".to_string()][..])), "AppliedConditions");
        s.execute("condition.options", &json!({"name": "EU", "to": "Europe"})).unwrap();
        let runs = &s.doc().unwrap().doc.stories[&sid].chars;
        assert!(runs.iter().any(|r| r.format.over.conditions.as_deref() == Some(&["Europe".to_string()][..])));
        s.execute("condition.delete", &json!({"name": "Europe"})).unwrap();
        assert!((end_x(&s) - shown).abs() < 0.01, "text shows again");
        assert!(s.doc().unwrap().doc.stories[&sid].chars.iter().all(|r| r.format.over.conditions.is_none()));
    }

    use pagenor_doc::{Footnote, Story, StoryId};
    /// Condition `Draft` (with `Other` beside it) on the text of a footnote, an endnote and a
    /// footnote in a table cell, and in a paragraph and a character style.
    fn draft_everywhere() -> (Session, StoryId) {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let frame = s.execute("frame.create", &json!({"rect": [36, 36, 300, 300], "content": "text", "text": "Body text."})).unwrap();
        let sid = StoryId(frame["story"].as_u64().unwrap());
        for name in ["Draft", "Other"] {
            s.execute("condition.new", &json!({"name": name})).unwrap();
        }
        s.execute("style.paragraph.create", &json!({"name": "P", "chars": {"conditions": ["Draft", "Other"]}})).unwrap();
        s.execute("style.character.create", &json!({"name": "C", "chars": {"conditions": ["Draft"]}})).unwrap();
        s.execute("text.select", &json!({"story": sid.0, "anchor": 4, "focus": 4})).unwrap();
        s.execute("footnote.insert", &json!({"text": "Footnote."})).unwrap();
        assert!(s.doc().unwrap().selection.text.unwrap().cell.is_some_and(|c| c.footnote_id().is_some()), "the caret is in the footnote");
        s.execute("text.move", &json!({"dir": "storyStart", "extend": true})).unwrap();
        s.execute("condition.apply", &json!({"name": "Draft"})).unwrap();
        s.execute("text.select", &json!({"story": sid.0, "anchor": 0, "focus": 0})).unwrap();
        s.execute("endnote.insert", &json!({"text": "Endnote."})).unwrap();
        let len = s.doc().unwrap().doc.story(sid).unwrap().len();
        s.execute("text.select", &json!({"story": sid.0, "anchor": len, "focus": len})).unwrap();
        s.execute("table.insert", &json!({"rows": 1, "cols": 1})).unwrap();
        s.edit(|d, _| {
            let st = d.story_mut(sid).unwrap();
            let draft = |t: &mut Story| t.format_chars(0..t.len(), |f| f.over.conditions = Some(vec!["Draft".into()]));
            draft(&mut Arc::make_mut(&mut st.endnotes[0]).text);
            let cell = &mut Arc::make_mut(st.tables.values_mut().next().unwrap()).cells[0].text;
            let mut note = Story::new(cell.id);
            note.insert(0, "Cell note.");
            draft(&mut note);
            cell.notes.push(Arc::new(Footnote { id: 1, text: note }));
            Ok(())
        })
        .unwrap();
        (s, sid)
    }

    /// The conditions on the footnote, endnote and cell footnote text, then those of styles P and C.
    fn tags(s: &Session, sid: StoryId) -> Vec<Option<Vec<String>>> {
        let d = &s.doc().unwrap().doc;
        let st = d.story(sid).unwrap();
        let cell = &st.tables.values().next().unwrap().cells[0].text;
        let mut out: Vec<_> =
            [&st.notes[0].text, &st.endnotes[0].text, &cell.notes[0].text].map(|t| t.char_format_at(0).over.conditions.clone()).into();
        out.push(d.styles.paragraph.iter().find(|p| p.name == "P").unwrap().chars.conditions.clone());
        out.push(d.styles.character.iter().find(|c| c.name == "C").unwrap().chars.conditions.clone());
        out
    }

    fn names(v: &[&str]) -> Option<Vec<String>> {
        Some(v.iter().map(|n| n.to_string()).collect())
    }

    #[test]
    fn renaming_a_condition_reaches_notes_cells_and_styles_and_undoes() {
        let (mut s, sid) = draft_everywhere();
        let before = tags(&s, sid);
        assert_eq!(before, [names(&["Draft"]), names(&["Draft"]), names(&["Draft"]), names(&["Draft", "Other"]), names(&["Draft"])]);
        s.execute("condition.options", &json!({"name": "Draft", "to": "Review"})).unwrap();
        let after = tags(&s, sid);
        assert_eq!(after, [names(&["Review"]), names(&["Review"]), names(&["Review"]), names(&["Review", "Other"]), names(&["Review"])]);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(tags(&s, sid), before, "undo brings the old name back everywhere");
    }

    #[test]
    fn deleting_a_condition_removes_it_from_notes_cells_and_styles() {
        let (mut s, sid) = draft_everywhere();
        s.execute("condition.delete", &json!({"name": "Draft"})).unwrap();
        // A new condition that takes the old name must not pick up the text or the styles.
        s.execute("condition.new", &json!({"name": "Draft"})).unwrap();
        assert_eq!(tags(&s, sid), [None, None, None, names(&["Other"]), names(&[])]);
    }

    /// A style's empty list means "no conditions" and hides those of the style it is based on:
    /// renaming or deleting a condition leaves it, and a style whose last condition is deleted
    /// does not fall back to its base's.
    #[test]
    fn a_style_without_conditions_does_not_take_its_bases_after_a_rename_or_delete() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        for name in ["Draft", "Other"] {
            s.execute("condition.new", &json!({"name": name})).unwrap();
        }
        s.execute("style.character.create", &json!({"name": "Base", "chars": {"conditions": ["Other"]}})).unwrap();
        s.execute("style.character.create", &json!({"name": "Clear", "basedOn": "Base", "chars": {"conditions": []}})).unwrap();
        s.execute("style.character.create", &json!({"name": "Last", "basedOn": "Base", "chars": {"conditions": ["Review"]}})).unwrap();
        let own = |s: &Session, n: &str| s.doc().unwrap().doc.styles.character.iter().find(|c| c.name == n).unwrap().chars.conditions.clone();
        assert_eq!(own(&s, "Clear"), names(&[]));
        s.execute("condition.options", &json!({"name": "Draft", "to": "Review"})).unwrap();
        assert_eq!(own(&s, "Clear"), names(&[]), "after a rename");
        s.execute("condition.delete", &json!({"name": "Review"})).unwrap();
        assert_eq!((own(&s, "Clear"), own(&s, "Last")), (names(&[]), names(&[])), "after a delete");
        assert_eq!(own(&s, "Base"), names(&["Other"]));
    }

    #[test]
    fn a_rename_or_delete_keeps_the_empty_list_of_other_text_in_the_same_note() {
        let (mut s, sid) = draft_everywhere();
        s.edit(|d, _| {
            let note = &mut Arc::make_mut(&mut d.story_mut(sid).unwrap().notes[0]).text;
            note.format_chars(0..1, |f| f.over.conditions = Some(vec![]));
            Ok(())
        })
        .unwrap();
        let first = |s: &Session| s.doc().unwrap().doc.story(sid).unwrap().notes[0].text.char_format_at(0).over.conditions.clone();
        s.execute("condition.options", &json!({"name": "Draft", "to": "Review"})).unwrap();
        assert_eq!(first(&s), names(&[]), "after a rename");
        s.execute("condition.delete", &json!({"name": "Review"})).unwrap();
        assert_eq!(first(&s), names(&[]), "after a delete");
    }

    /// A paragraph whose link to a style with conditions was broken keeps them as its own
    /// overrides: a rename or delete reaches them, and an emptied list goes, unless the paragraph's
    /// style would then give it conditions it didn't have.
    #[test]
    fn a_rename_or_delete_reaches_the_overrides_of_an_unlinked_paragraph() {
        let (mut s, sid) = draft_everywhere();
        s.execute("text.select", &json!({"story": sid.0, "anchor": 1, "focus": 1})).unwrap();
        s.execute("style.paragraph.apply", &json!({"name": "P"})).unwrap();
        s.execute("style.breakLink", &json!({"kind": "paragraph"})).unwrap();
        let own = |s: &Session| s.doc().unwrap().doc.story(sid).unwrap().paras[0].chars.conditions.clone();
        assert_eq!(own(&s), names(&["Draft", "Other"]), "the paragraph owns the conditions");
        s.execute("condition.options", &json!({"name": "Draft", "to": "Review"})).unwrap();
        assert_eq!(own(&s), names(&["Review", "Other"]), "after a rename");
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(own(&s), names(&["Draft", "Other"]), "undo");
        s.execute("condition.delete", &json!({"name": "Draft"})).unwrap();
        s.execute("condition.new", &json!({"name": "Draft"})).unwrap();
        assert_eq!(own(&s), names(&["Other"]), "after a delete");
        s.execute("condition.delete", &json!({"name": "Other"})).unwrap();
        assert_eq!(own(&s), None, "an emptied list goes");
        // P keeps Other, which this paragraph's own list left out.
        s.execute("edit.undo", &json!({})).unwrap();
        s.execute("style.paragraph.apply", &json!({"name": "P"})).unwrap();
        s.execute("condition.new", &json!({"name": "Mine"})).unwrap();
        s.edit(|d, _| {
            d.story_mut(sid).unwrap().paras[0].chars.conditions = Some(vec!["Mine".into()]);
            Ok(())
        })
        .unwrap();
        s.execute("condition.delete", &json!({"name": "Mine"})).unwrap();
        assert_eq!(own(&s), names(&[]), "the style's conditions stay off");
    }

    #[test]
    fn a_rename_or_delete_reaches_the_format_typing_takes_in_emptied_text() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let frame = s.execute("frame.create", &json!({"rect": [36, 36, 300, 300], "content": "text", "text": "Body"})).unwrap();
        let sid = StoryId(frame["story"].as_u64().unwrap());
        s.execute("condition.new", &json!({"name": "Draft"})).unwrap();
        s.execute("text.select", &json!({"story": sid.0, "anchor": 0, "focus": 4})).unwrap();
        s.execute("condition.apply", &json!({"name": "Draft"})).unwrap();
        s.execute("text.delete", &json!({})).unwrap();
        assert!(s.doc().unwrap().doc.story(sid).unwrap().text.is_empty());
        s.execute("condition.options", &json!({"name": "Draft", "to": "Review"})).unwrap();
        s.execute("text.insert", &json!({"text": "x"})).unwrap();
        let typed = |s: &Session| s.doc().unwrap().doc.story(sid).unwrap().char_format_at(0).over.conditions.clone();
        assert_eq!(typed(&s), names(&["Review"]), "typing takes the new name");
        s.execute("text.select", &json!({"story": sid.0, "anchor": 0, "focus": 1})).unwrap();
        s.execute("text.delete", &json!({})).unwrap();
        s.execute("condition.delete", &json!({"name": "Review"})).unwrap();
        s.execute("text.insert", &json!({"text": "y"})).unwrap();
        assert_eq!(typed(&s), None, "typing takes no condition after a delete");
    }

    #[test]
    fn deleting_a_runs_last_condition_does_not_give_it_its_styles_conditions() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let frame = s.execute("frame.create", &json!({"rect": [36, 36, 300, 300], "content": "text", "text": "One\nTwo\nSix"})).unwrap();
        let sid = StoryId(frame["story"].as_u64().unwrap());
        s.execute("condition.new", &json!({"name": "Draft"})).unwrap();
        s.execute("condition.new", &json!({"name": "Other", "visible": false})).unwrap();
        s.execute("style.character.create", &json!({"name": "C", "chars": {"conditions": ["Other"]}})).unwrap();
        s.execute("style.paragraph.create", &json!({"name": "P", "chars": {"conditions": ["Other"]}})).unwrap();
        s.execute("style.paragraph.create", &json!({"name": "G", "para": {"grepStyles": [{"style": "C", "pattern": "i"}]}})).unwrap();
        for (at, command, style) in [(0, "style.character.apply", "C"), (4, "style.paragraph.apply", "P"), (8, "style.paragraph.apply", "G")] {
            s.execute("text.select", &json!({"story": sid.0, "anchor": at, "focus": at + 3})).unwrap();
            s.execute(command, &json!({"name": style})).unwrap();
            s.execute("condition.apply", &json!({"name": "Draft"})).unwrap();
        }
        s.execute("condition.delete", &json!({"name": "Draft"})).unwrap();
        let st = s.doc().unwrap().doc.story(sid).unwrap();
        assert_eq!([1, 5, 9].map(|at| st.char_format_at(at).over.conditions.clone()), [names(&[]), names(&[]), names(&[])]);
    }

    #[test]
    fn a_rename_or_delete_reaches_the_conditions_chosen_at_the_caret() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let frame = s.execute("frame.create", &json!({"rect": [36, 36, 300, 300], "content": "text", "text": "Body"})).unwrap();
        let sid = StoryId(frame["story"].as_u64().unwrap());
        for name in ["Draft", "Other"] {
            s.execute("condition.new", &json!({"name": name})).unwrap();
        }
        s.execute("style.character.create", &json!({"name": "C", "chars": {"conditions": ["Other"]}})).unwrap();
        s.execute("text.select", &json!({"story": sid.0, "anchor": 0, "focus": 4})).unwrap();
        s.execute("condition.apply", &json!({"name": "Other"})).unwrap();
        let choose = |s: &mut Session, name: &str| {
            let end = s.doc().unwrap().doc.story(sid).unwrap().len();
            s.execute("text.select", &json!({"story": sid.0, "anchor": end, "focus": end})).unwrap();
            s.execute("type.char", &json!({"conditions": [name]})).unwrap();
        };
        let type_one = |s: &mut Session| {
            s.execute("text.insert", &json!({"text": "x"})).unwrap();
            let st = s.doc().unwrap().doc.story(sid).unwrap();
            st.char_format_at(st.len()).over.conditions.clone()
        };
        choose(&mut s, "Draft");
        s.execute("condition.options", &json!({"name": "Draft", "to": "Review"})).unwrap();
        assert_eq!(type_one(&mut s), names(&["Review"]), "typing takes the new name");
        choose(&mut s, "Review");
        s.execute("condition.delete", &json!({"name": "Review"})).unwrap();
        assert_eq!(type_one(&mut s).unwrap_or_default(), Vec::<String>::new(), "not the deleted name, nor the text's before the caret");
        s.execute("condition.new", &json!({"name": "Draft"})).unwrap();
        choose(&mut s, "Draft");
        s.execute("style.character.apply", &json!({"name": "C"})).unwrap();
        s.execute("condition.delete", &json!({"name": "Draft"})).unwrap();
        assert_eq!(type_one(&mut s), names(&[]), "the chosen style's condition stays off");
    }

    #[test]
    fn a_rename_reaches_every_empty_run_of_emptied_text() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let frame = s.execute("frame.create", &json!({"rect": [36, 36, 300, 300], "content": "text", "text": ""})).unwrap();
        let sid = StoryId(frame["story"].as_u64().unwrap());
        s.execute("condition.new", &json!({"name": "Draft"})).unwrap();
        s.edit(|d, _| {
            let st = d.story_mut(sid).unwrap();
            st.chars[0].format.over.conditions = Some(vec!["Draft".into()]);
            st.chars.push(st.chars[0].clone());
            Ok(())
        })
        .unwrap();
        s.execute("condition.options", &json!({"name": "Draft", "to": "Review"})).unwrap();
        let runs = &s.doc().unwrap().doc.story(sid).unwrap().chars;
        assert!(runs.iter().all(|r| r.format.over.conditions == names(&["Review"])), "{runs:?}");
    }

    #[test]
    fn renaming_a_condition_to_a_name_in_use_changes_nothing() {
        let (mut s, sid) = draft_everywhere();
        let before = tags(&s, sid);
        assert!(s.execute("condition.options", &json!({"name": "Draft", "to": "Other"})).is_err());
        assert_eq!(tags(&s, sid), before);
        assert!(s.doc().unwrap().doc.conditions.iter().any(|c| c.name == "Draft"));
    }
}
