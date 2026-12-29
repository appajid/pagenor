//! Type › Insert Footnote, Document Footnote Options, footnote inspection and editing.

use pagenor_doc::{CellAddr, FootnoteOptions, ParaFormat, StoryId, TextSel};
use serde_json::{Value, json};

use super::{CommandSpec, bad, cmd, has_doc};
use crate::{Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "footnote.insert",
            "Insert Footnote",
            ["Type"],
            None,
            "{text?} — a footnote reference at the insertion point; the caret moves into the new footnote's text",
            in_story_text,
            insert
        ),
        cmd!(
            "footnote.options",
            "Document Footnote Options…",
            ["Type"],
            None,
            "{style?: arabic|upperRoman|lowerRoman|upperLetters|lowerLetters|symbols, startAt?, restart?: never|page|spread|section, prefix?, suffix?, affixIn?: none|reference|text|both, refPosition?: superscript|subscript|normal|otSuperscript, refCharStyle?, paraStyle?, separator?, spaceBefore?, spaceBetween?, firstBaseline?, firstBaselineMin?, spanColumns?, rule?: {on, weight, color, tint, width, offset, leftIndent}} → the options (no params: just read them)",
            has_doc,
            options
        ),
        cmd!(query "footnote.list", "Footnotes", [], None, "{story?} → [{story, id, index, anchor, text}] in story order", has_doc, list),
        cmd!("footnote.setText", "Set Footnote Text", [], None, "{story, id, text} — replaces the footnote's text", has_doc, set_text),
        cmd!("footnote.delete", "Delete Footnote", [], None, "{story, id} — deletes the reference (and so the footnote)", has_doc, delete),
        cmd!(
            noundo "footnote.goToReference",
            "Go to Footnote Reference",
            ["Type"],
            None,
            "{} — from footnote text, puts the caret after the footnote's reference",
            in_note,
            go_to_reference
        ),
    ]
}

fn in_story_text(s: &Session) -> std::result::Result<(), String> {
    super::has_text(s)?;
    match s.active().and_then(|d| d.selection.text) {
        Some(t) if t.cell.is_some() => Err("footnotes can't be inserted in table cells or other footnotes".into()),
        _ => Ok(()),
    }
}

fn in_note(s: &Session) -> std::result::Result<(), String> {
    super::has_text(s)?;
    match s.active().and_then(|d| d.selection.text) {
        Some(t) if t.cell.is_some_and(|c| c.footnote_id().is_some()) => Ok(()),
        _ => Err("the insertion point is not in footnote text".into()),
    }
}

fn insert(s: &mut Session, p: &Value) -> Result<Value> {
    let text = super::text_param(p, "text");
    s.edit(|d, sel| {
        let t = sel.text.ok_or_else(|| bad("footnote.insert", "no insertion point"))?;
        let para = ParaFormat { style: d.footnote_options.para_style.clone(), ..Default::default() };
        let st = d.story_mut(t.story).ok_or(pagenor_doc::DocError::NoStory(t.story))?;
        let r = t.range();
        let r = r.start.min(st.len())..r.end.min(st.len());
        let fmt = super::text::prepare_eof_marker(st, r.start, pagenor_doc::FOOTNOTE_REF);
        st.delete(r.clone());
        let id = st.insert_note(r.start, &text, para).ok_or_else(|| bad("footnote.insert", "footnote references and payloads do not match"))?;
        if let Some(fmt) = fmt {
            st.format_chars(r.start..r.start + pagenor_doc::FOOTNOTE_REF.len_utf8(), |f| *f = fmt.clone());
        }
        sel.text = Some(TextSel { story: t.story, anchor: text.len(), focus: text.len(), frame: t.frame, cell: Some(CellAddr::footnote(id)) });
        Ok(json!({"story": t.story.0, "id": id}))
    })
}

/// Overlay `p` onto `base` (objects merge key by key).
fn merge(base: &mut Value, p: &Value) {
    match (base, p) {
        (Value::Object(b), Value::Object(o)) => {
            for (k, v) in o {
                match b.get_mut(k) {
                    Some(slot) if slot.is_object() && v.is_object() => merge(slot, v),
                    _ => {
                        b.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (b, v) => *b = v.clone(),
    }
}

const MAX_NOTE_STYLE_DEPTH: usize = 64;
const MAX_NOTE_STYLE_BYTES: usize = 64 * 1024 * 1024;

/// Preflight the traversal before editing and avoid copying branches with no affected notes.
fn note_style_changes(story: &pagenor_doc::Story, name: &str, depth: usize, style_self: bool) -> Result<usize> {
    if depth > MAX_NOTE_STYLE_DEPTH {
        return Err(bad("footnote.options", "note/table nesting exceeds the supported style-edit depth"));
    }
    let add = |a: usize, b: usize| a.checked_add(b).ok_or_else(|| bad("footnote.options", "The note style update is too large."));
    let mut changes = if style_self { story.paras.iter().filter(|p| p.style != name).count() } else { 0 };
    for note in &story.notes {
        changes = add(changes, note_style_changes(&note.text, name, depth + 1, true)?)?;
    }
    for note in &story.endnotes {
        changes = add(changes, note_style_changes(&note.text, name, depth + 1, false)?)?;
    }
    for table in story.tables.values() {
        for cell in &table.cells {
            changes = add(changes, note_style_changes(&cell.text, name, depth + 1, false)?)?;
        }
    }
    Ok(changes)
}

/// Only footnote paragraphs receive the selected style. Paragraph/character overrides, body and
/// endnote styles, source text and font assignments in overrides remain intact.
fn restyle_note_tree(story: &mut pagenor_doc::Story, name: &str, depth: usize, style_self: bool) -> Result<bool> {
    if depth > MAX_NOTE_STYLE_DEPTH {
        return Err(bad("footnote.options", "note/table nesting exceeds the supported style-edit depth"));
    }
    let mut changed = false;
    if style_self {
        for p in &mut story.paras {
            if p.style != name {
                p.style = name.into();
                changed = true;
            }
        }
    }
    for note in &mut story.notes {
        if note_style_changes(&note.text, name, depth + 1, true)? > 0 {
            changed |= restyle_note_tree(&mut std::sync::Arc::make_mut(note).text, name, depth + 1, true)?;
        }
    }
    for note in &mut story.endnotes {
        if note_style_changes(&note.text, name, depth + 1, false)? > 0 {
            changed |= restyle_note_tree(&mut std::sync::Arc::make_mut(note).text, name, depth + 1, false)?;
        }
    }
    for table in story.tables.values_mut() {
        let mut affected = false;
        for cell in &table.cells {
            affected |= note_style_changes(&cell.text, name, depth + 1, false)? > 0;
        }
        if affected {
            for cell in &mut std::sync::Arc::make_mut(table).cells {
                if note_style_changes(&cell.text, name, depth + 1, false)? > 0 {
                    changed |= restyle_note_tree(&mut cell.text, name, depth + 1, false)?;
                }
            }
        }
    }
    if changed {
        story.rev = story.rev.wrapping_add(1);
    }
    Ok(changed)
}

fn options(s: &mut Session, p: &Value) -> Result<Value> {
    let cur = s.doc()?.doc.footnote_options.clone();
    if p.as_object().is_none_or(|o| o.is_empty()) {
        return Ok(serde_json::to_value(&cur).unwrap_or_default());
    }
    let mut v = serde_json::to_value(&cur).unwrap_or_default();
    merge(&mut v, p);
    let next: FootnoteOptions = serde_json::from_value(v).map_err(|e| bad("footnote.options", e.to_string()))?;
    let new_style = (next.para_style != cur.para_style).then(|| next.para_style.clone());
    let mut affected = Vec::new();
    if let Some(name) = &new_style {
        let d = &s.doc()?.doc;
        if d.styles.para(name).is_none() {
            return Err(bad("footnote.options", format!("no paragraph style `{name}`")));
        }
        let mut bytes = 0usize;
        for (id, story) in &d.stories {
            let changes = note_style_changes(story, name, 0, false)?;
            bytes = changes.checked_mul(name.len()).and_then(|n| bytes.checked_add(n)).filter(|n| *n <= MAX_NOTE_STYLE_BYTES).ok_or_else(|| {
                bad("footnote.options", "The note style name would use too much memory across these paragraphs; use a shorter style name.")
            })?;
            if changes > 0 {
                affected.push(*id);
            }
        }
    }
    let out = serde_json::to_value(&next).unwrap_or_default();
    if next != cur {
        s.edit(|d, _| {
            if let Some(name) = &new_style {
                for id in affected {
                    if let Some(story) = d.story_mut(id) {
                        restyle_note_tree(story, name, 0, false)?;
                    }
                }
            }
            d.footnote_options = next;
            Ok(Value::Null)
        })?;
    }
    Ok(out)
}

fn story_id(p: &Value, cmd: &str) -> Result<StoryId> {
    p.get("story").and_then(Value::as_u64).map(StoryId).ok_or_else(|| bad(cmd, "missing story"))
}

fn note_id(p: &Value, cmd: &str) -> Result<u64> {
    p.get("id").and_then(Value::as_u64).ok_or_else(|| bad(cmd, "missing id"))
}

fn list(s: &mut Session, p: &Value) -> Result<Value> {
    let d = &s.doc()?.doc;
    let only = p.get("story").and_then(Value::as_u64).map(StoryId);
    let mut out = Vec::new();
    for st in d.stories.values().filter(|st| only.is_none_or(|o| o == st.id)) {
        for (k, n) in st.notes.iter().enumerate() {
            out.push(json!({"story": st.id.0, "id": n.id, "index": k, "anchor": st.note_anchor(n.id), "text": n.text.text}));
        }
    }
    Ok(Value::Array(out))
}

fn set_text(s: &mut Session, p: &Value) -> Result<Value> {
    let sid = story_id(p, "footnote.setText")?;
    let id = note_id(p, "footnote.setText")?;
    let text = super::text_param(p, "text");
    s.edit(|d, _| {
        let st = d.story_mut(sid).ok_or(pagenor_doc::DocError::NoStory(sid))?;
        let n = st.note_mut(id).ok_or_else(|| bad("footnote.setText", format!("no footnote {id}")))?;
        let len = n.text.len();
        n.text.replace(0..len, &text);
        Ok(Value::Null)
    })
}

fn delete(s: &mut Session, p: &Value) -> Result<Value> {
    let sid = story_id(p, "footnote.delete")?;
    let id = note_id(p, "footnote.delete")?;
    s.edit(|d, sel| {
        let st = d.story_mut(sid).ok_or(pagenor_doc::DocError::NoStory(sid))?;
        let at = st.note_anchor(id).ok_or_else(|| bad("footnote.delete", format!("no footnote {id}")))?;
        super::text::delete_preserving_eof(st, at..at + pagenor_doc::FOOTNOTE_REF.len_utf8(), true);
        if sel.text.is_some_and(|t| t.story == sid && t.cell == Some(CellAddr::footnote(id))) {
            sel.text = Some(TextSel::caret(sid, at));
        }
        Ok(Value::Null)
    })
}

fn go_to_reference(s: &mut Session, _: &Value) -> Result<Value> {
    let st = s.doc_mut()?;
    let t = st.selection.text.ok_or_else(|| bad("footnote.goToReference", "no caret"))?;
    let id = t.cell.and_then(|c| c.footnote_id()).ok_or_else(|| bad("footnote.goToReference", "not in footnote text"))?;
    let at = st.doc.story(t.story).and_then(|x| x.note_anchor(id)).ok_or_else(|| bad("footnote.goToReference", "footnote not found"))?;
    let pos = at + pagenor_doc::FOOTNOTE_REF.len_utf8();
    st.selection.text = Some(TextSel { anchor: pos, focus: pos, cell: None, ..t });
    st.revision += 1;
    Ok(json!({"story": t.story.0, "pos": pos}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session_with_text() -> (Session, StoryId) {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages": 1})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 300, 400], "content": "text", "text": "Body text with a note here."})).unwrap();
        let sid = s.doc().unwrap().doc.item(pagenor_doc::ItemId(r["id"].as_u64().unwrap())).unwrap().text_frame().unwrap().story;
        (s, sid)
    }

    #[test]
    fn insert_type_and_undo_footnotes() {
        let (mut s, sid) = session_with_text();
        s.execute("text.select", &json!({"story": sid.0, "anchor": 16, "focus": 16})).unwrap();
        let r = s.execute("footnote.insert", &json!({})).unwrap();
        let id = r["id"].as_u64().unwrap();
        // Typing goes into the footnote.
        s.execute("text.insert", &json!({"text": "A source."})).unwrap();
        let st = s.doc().unwrap().doc.story(sid).unwrap().clone();
        assert_eq!(st.notes.len(), 1);
        assert_eq!(st.notes[0].text.text, "A source.");
        assert_eq!(st.text.matches(pagenor_doc::FOOTNOTE_REF).count(), 1);
        // The footnote is laid out in the frame.
        let d = s.doc().unwrap().doc.clone();
        let cs = s.cache.get(&d, sid, None);
        assert_eq!(cs.frames[0].notes.len(), 1);
        // Back to the reference.
        let r = s.execute("footnote.goToReference", &json!({})).unwrap();
        assert_eq!(r["pos"], json!(16 + pagenor_doc::FOOTNOTE_REF.len_utf8()));
        // Listing, editing, options.
        let l = s.execute("footnote.list", &json!({})).unwrap();
        assert_eq!(l[0]["text"], "A source.");
        s.execute("footnote.setText", &json!({"story": sid.0, "id": id, "text": "Changed."})).unwrap();
        assert_eq!(s.doc().unwrap().doc.story(sid).unwrap().notes[0].text.text, "Changed.");
        let o = s.execute("footnote.options", &json!({"style": "lowerRoman", "rule": {"width": 100.0}})).unwrap();
        assert_eq!(o["style"], "lowerRoman");
        assert_eq!(o["rule"]["width"], 100.0);
        assert_eq!(o["rule"]["on"], true);
        assert!(s.execute("footnote.options", &json!({"restart": "bogus"})).is_err());
        // Deleting removes the reference; undo brings everything back.
        s.execute("footnote.delete", &json!({"story": sid.0, "id": id})).unwrap();
        assert!(s.doc().unwrap().doc.story(sid).unwrap().notes.is_empty());
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc.story(sid).unwrap().notes.len(), 1);
    }

    #[test]
    fn not_in_cells() {
        let (mut s, sid) = session_with_text();
        s.execute("text.select", &json!({"story": sid.0, "anchor": 0, "focus": 0})).unwrap();
        s.execute("footnote.insert", &json!({"text": "x"})).unwrap();
        // Caret is now in footnote text: no nested footnotes.
        assert!(s.execute("footnote.insert", &json!({})).is_err());
    }
}

#[cfg(test)]
mod restyle83_tests {
    use super::*;
    use pagenor_doc::{ParaAttrs, Story, Table};
    use std::sync::Arc;
    fn app() -> (Session, StoryId) {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages":1})).unwrap();
        let f = s.execute("frame.create", &json!({"rect":[30,30,400,600],"content":"text","text":"Body text."})).unwrap();
        let sid = StoryId(f["story"].as_u64().unwrap());
        s.execute("style.paragraph.create", &json!({"name":"Small Notes","chars":{"size":6}})).unwrap();
        (s, sid)
    }
    #[test]
    fn notes83_existing_notes_restyle_with_overrides_one_undo_and_invalid_style_atomicity() {
        let (mut s, sid) = app();
        s.execute("text.select", &json!({"story":sid.0,"anchor":4,"focus":4})).unwrap();
        let id = s.execute("footnote.insert", &json!({"text":"A source note తెలుగు."})).unwrap()["id"].as_u64().unwrap();
        s.edit(|d, _| {
            let note = d.story_mut(sid).unwrap().note_mut(id).unwrap();
            note.text.format_chars(0..2, |f| f.over.language = Some("Telugu".into()));
            note.text.format_paras(0..1, |p| p.para.left_indent = Some(5.0));
            Ok(())
        })
        .unwrap();
        let before = s.doc().unwrap().doc.story(sid).unwrap().note(id).unwrap().text.clone();
        let tall = s.cache.get(&s.doc().unwrap().doc, sid, None).frames[0].notes[0].rect.height();
        let undo = s.doc().unwrap().history.undo.len();
        s.execute("footnote.options", &json!({"paraStyle":"Small Notes"})).unwrap();
        let after = &s.doc().unwrap().doc.story(sid).unwrap().note(id).unwrap().text;
        assert_eq!(after.text, before.text);
        assert!(after.paras.iter().all(|p| p.style == "Small Notes"));
        assert_eq!(after.paras[0].para, before.paras[0].para);
        assert!(after.runs().map(|(r, f)| (r, f.over.clone())).eq(before.runs().map(|(r, f)| (r, f.over.clone()))));
        assert!(s.cache.get(&s.doc().unwrap().doc, sid, None).frames[0].notes[0].rect.height() < tall);
        assert_eq!(s.doc().unwrap().history.undo.len(), undo + 1);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc.story(sid).unwrap().note(id).unwrap().text.paras, before.paras);
        let before = s.doc().unwrap().doc.clone();
        let steps = s.doc().unwrap().history.undo.len();
        assert!(s.execute("footnote.options", &json!({"paraStyle":"Missing"})).is_err());
        assert!(Arc::ptr_eq(&before, &s.doc().unwrap().doc));
        assert_eq!(s.doc().unwrap().history.undo.len(), steps);
    }
    #[test]
    fn notes83_nested_cell_and_endnote_footnotes_change_without_body_or_font_overrides() {
        let (mut s, sid) = app();
        let other = s.execute("frame.create", &json!({"rect":[420,30,550,300],"content":"text","text":"Unaffected"})).unwrap();
        let other = StoryId(other["story"].as_u64().unwrap());
        s.execute("style.paragraph.create", &json!({"name":"Endnote Body"})).unwrap();
        s.edit(|d, _| {
            let mut table = Table::new(d.alloc(), 1, 1, 0, 0, 250.0);
            let cell = &mut table.cells[0].text;
            cell.insert(0, "Cell body");
            let id = cell
                .insert_note(
                    0,
                    "Private encoded source",
                    ParaFormat { para: ParaAttrs { left_indent: Some(4.0), ..Default::default() }, ..Default::default() },
                )
                .unwrap();
            let note = cell.note_mut(id).unwrap();
            let len = note.text.len();
            note.text.format_chars(0..len, |f| f.over.font_family = Some("Original Anu 6".into()));
            let story = d.story_mut(sid).unwrap();
            story.insert_table(0, table);
            let id = story.insert_endnote(story.len(), "Endnote body", ParaFormat { style: "Endnote Body".into(), ..Default::default() }).unwrap();
            story.endnote_mut(id).unwrap().text.insert_note(0, "Footnote inside endnote", ParaFormat::default());
            Ok(())
        })
        .unwrap();
        let untouched = s.doc().unwrap().doc.stories.get(&other).unwrap().clone();
        let before = s.doc().unwrap().doc.story(sid).unwrap().clone();
        s.execute("footnote.options", &json!({"paraStyle":"Small Notes"})).unwrap();
        let d = &s.doc().unwrap().doc;
        let st = d.story(sid).unwrap();
        assert!(Arc::ptr_eq(&untouched, d.stories.get(&other).unwrap()));
        let cell = &st.tables.values().next().unwrap().cells[0].text;
        let oldcell = &before.tables.values().next().unwrap().cells[0].text;
        assert_eq!(cell.text, oldcell.text);
        assert_eq!(cell.paras, oldcell.paras);
        assert!(cell.notes[0].text.paras.iter().all(|p| p.style == "Small Notes"));
        assert!(cell.notes[0].text.runs().all(|(_, f)| f.over.font_family.as_deref() == Some("Original Anu 6")));
        assert_eq!(cell.notes[0].text.paras[0].para.left_indent, Some(4.0));
        assert_eq!(st.endnotes[0].text.paras[0].style, "Endnote Body");
        assert_eq!(st.endnotes[0].text.notes[0].text.paras[0].style, "Small Notes");
        let steps = s.doc().unwrap().history.undo.len();
        let before = s.doc().unwrap().doc.clone();
        s.execute("footnote.options", &json!({"paraStyle":"Small Notes"})).unwrap();
        assert!(Arc::ptr_eq(&before, &s.doc().unwrap().doc));
        assert_eq!(s.doc().unwrap().history.undo.len(), steps);
    }
    #[test]
    fn notes83_excessive_style_name_expansion_is_refused_before_allocating_paragraph_copies() {
        let (mut s, sid) = app();
        let name = "N".repeat(1024 * 1024);
        s.edit(|d, _| {
            let mut style = d.styles.paragraph[0].clone();
            style.name = name.clone();
            d.styles_mut().paragraph.push(style);
            d.story_mut(sid).unwrap().insert_note(0, &"Line\n".repeat(65), ParaFormat::default());
            Ok(())
        })
        .unwrap();
        let before = s.doc().unwrap().doc.clone();
        let steps = s.doc().unwrap().history.undo.len();
        let err = s.execute("footnote.options", &json!({"paraStyle":name})).unwrap_err().to_string();
        assert!(err.contains("shorter style name"), "{err}");
        assert!(Arc::ptr_eq(&before, &s.doc().unwrap().doc));
        assert_eq!(s.doc().unwrap().history.undo.len(), steps);
    }
    #[test]
    fn notes83_excessive_nesting_is_refused_before_any_style_or_option_changes() {
        let (mut s, sid) = app();
        s.edit(|d, _| {
            let mut inner = Story::new(StoryId(0));
            inner.insert_note(0, "Deep note", ParaFormat::default());
            for _ in 0..66 {
                let mut table = Table::new(d.alloc(), 1, 1, 0, 0, 100.0);
                table.cells[0].text = inner;
                inner = Story::new(StoryId(0));
                inner.insert_table(0, table);
            }
            let story = d.story_mut(sid).unwrap();
            inner.id = sid;
            inner.frames = story.frames.clone();
            *story = inner;
            Ok(())
        })
        .unwrap();
        let before = s.doc().unwrap().doc.clone();
        let steps = s.doc().unwrap().history.undo.len();
        let err = s.execute("footnote.options", &json!({"paraStyle":"Small Notes"})).unwrap_err().to_string();
        assert!(err.contains("nesting"), "{err}");
        assert!(Arc::ptr_eq(&before, &s.doc().unwrap().doc));
        assert_eq!(s.doc().unwrap().history.undo.len(), steps);
    }
}
