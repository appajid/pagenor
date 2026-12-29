//! Edit menu: undo/redo, selection, clear, clipboard.

use std::sync::Arc;

use pagenor_doc::{ItemId, Selection, SpreadRef};
use serde_json::{Value, json};

use super::{CommandSpec, bool_or, cmd, has_doc, has_selection, ids_param, ok};
use crate::{HistoryEntry, Result, Session};

fn can_undo(s: &Session) -> std::result::Result<(), String> {
    s.active().filter(|d| !d.history.undo.is_empty()).map(|_| ()).ok_or_else(|| "nothing to undo".into())
}
fn can_redo(s: &Session) -> std::result::Result<(), String> {
    s.active().filter(|d| !d.history.redo.is_empty()).map(|_| ()).ok_or_else(|| "nothing to redo".into())
}
fn has_clip(s: &Session) -> std::result::Result<(), String> {
    has_doc(s)?;
    let text = s.text_clipboard.is_some() && s.active().is_some_and(|d| d.selection.text.is_some());
    if s.clipboard.is_some() || text { Ok(()) } else { Err("clipboard is empty".into()) }
}

fn has_clip_or_text(s: &Session) -> std::result::Result<(), String> {
    if s.active().is_some_and(|d| d.selection.text.is_some()) {
        return Ok(());
    }
    has_clip(s)
}

fn has_selection_or_text(s: &Session) -> std::result::Result<(), String> {
    if s.active().and_then(|d| d.selection.text).is_some_and(|t| !t.is_caret()) {
        return Ok(());
    }
    has_selection(s)
}

/// Plain text of a story slice: markers and anchored objects dropped, footnote text omitted.
fn plain(st: &pagenor_doc::Story) -> String {
    st.text.chars().filter(|c| !('\u{E000}'..='\u{E1FF}').contains(c)).map(|c| if c == '\u{2028}' { '\n' } else { c }).collect()
}

fn normalized_clipboard_text(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Where copied text comes from: the document as it was then, and the place in it.
#[derive(Clone)]
pub(crate) struct TextSource {
    /// `DocState::uid` of the document.
    uid: u64,
    doc: Arc<pagenor_doc::Document>,
    story: pagenor_doc::StoryId,
    /// The copied range, `None` for text of a table cell or note, which hyperlinks can't be on.
    range: Option<std::ops::Range<usize>>,
}

/// Whether what was copied in document `uid` is pasted into the same document.
fn copied_from(s: &Session, uid: Option<u64>) -> super::object::CopyFrom {
    if uid.is_some() && s.active().map(|st| st.uid) == uid { super::object::CopyFrom::SameDocument } else { super::object::CopyFrom::OtherDocument }
}

/// Give text pasted at `at` of `story` (`slice`, copied from `source`) copies of the hyperlinks its
/// original has, cut to the part that was copied.
fn paste_text_links(
    d: &mut pagenor_doc::Document,
    source: &TextSource,
    slice: &pagenor_doc::Story,
    story: pagenor_doc::StoryId,
    at: usize,
    from: super::object::CopyFrom,
) {
    use pagenor_doc::{HyperlinkDest, HyperlinkSource};
    let Some(range) = &source.range else { return };
    // The links go by position: only text that went in as it was copied can carry them.
    if d.story(story).and_then(|st| st.text.get(at..)).is_none_or(|t| !t.starts_with(&slice.text)) {
        return;
    }
    for h in &source.doc.hyperlinks {
        let HyperlinkSource::Text { story: on, start, end } = h.source else { continue };
        let (start, end) = (start.max(range.start), end.min(range.end));
        if on != source.story || start >= end || (from == super::object::CopyFrom::OtherDocument && matches!(h.dest, HyperlinkDest::Page(_))) {
            continue;
        }
        let id = d.alloc();
        let source = HyperlinkSource::Text { story, start: at + (start - range.start), end: at + (end - range.start) };
        d.hyperlinks.push(pagenor_doc::Hyperlink { id, source, ..h.clone() });
    }
}

/// Copy the selected text with its formatting. Returns its plain text (for the system clipboard).
fn copy_text(s: &mut Session) -> Result<Option<String>> {
    let st = s.doc()?;
    let Some(t) = st.selection.text.filter(|t| !t.is_caret()) else { return Ok(None) };
    let Some(story) = st.doc.text_story(t.story, t.cell) else { return Ok(None) };
    let mut slice = story.extract(t.range());
    slice.slice_has_eof_stage = t.cell.is_none() && t.range().end == story.len() && story.text.ends_with('\n');
    let text = plain(&slice);
    let source = TextSource { uid: st.uid, doc: st.doc.clone(), story: t.story, range: t.cell.is_none().then(|| t.range()) };
    s.text_clipboard = Some((Arc::new(slice), text.clone()));
    s.text_clipboard_source = Some(source);
    s.object_clipboard_marker = None;
    Ok(Some(text))
}

/// Paste text at the insertion point: the formatted copy when the system clipboard still holds
/// what was copied here (or `formatted` is forced), else plain text in the insertion format.
fn paste_text(s: &mut Session, text: Option<String>, formatted: bool) -> Result<Value> {
    let t = s.doc()?.selection.text.ok_or_else(|| super::bad("edit.paste", "no insertion point"))?;
    let clip = s.text_clipboard.clone();
    // The shared UI writes this exact marker on object Copy/Cut. A different supplied
    // string is external text; no-payload commands retain the internal object clipboard.
    let object_marker = text.as_ref().is_some_and(|text| Some(text) == s.object_clipboard_marker.as_ref());
    let object_payload = text.is_none() || object_marker;
    if formatted
        && clip.is_none()
        && object_payload
        && t.cell.is_none()
        && let Some(items) = s.clipboard.clone()
    {
        let list: Vec<pagenor_doc::Item> = items.spreads.first().map(|sp| sp.items.iter().map(|i| (**i).clone()).collect()).unwrap_or_default();
        if !list.is_empty() && list.iter().all(|i| !i.is_text_frame()) {
            let from = copied_from(s, s.clipboard_source);
            return s.edit(|d, sel| {
                let r = t.range();
                let mut copies = list.clone();
                let mut stories = std::collections::HashMap::new();
                for item in &mut copies {
                    if !super::object::renumber(d, &items, item, &mut stories) {
                        return Err(pagenor_doc::DocError::Invalid("Objects nest too deeply to copy".into()).into());
                    }
                }
                let mut ids = std::collections::HashMap::new();
                for (item, copy) in list.iter().zip(&copies) {
                    super::object::map_item_ids(item, copy, &mut ids);
                }
                super::object::settle_copies(d, &items, &ids, &stories, from);
                // Objects from another document keep their colours here too.
                d.adopt_item_swatches(&items.swatches, &copies);
                let end = super::anchored::anchor_items(d, t.story, r, copies, &Default::default())?;
                sel.text = Some(pagenor_doc::TextSel { anchor: end, focus: end, ..t });
                Ok(json!({"pos": end, "anchored": list.len()}))
            });
        }
    }
    // A protocol marker has no plain-text representation. Ineligible objects, plain
    // paste and child targets must reject it before deleting a selection or inserting text.
    if object_marker {
        return Err(super::bad("edit.paste", "object clipboard cannot be pasted as text here"));
    }
    let use_clip = formatted && clip.as_ref().is_some_and(|(_, p)| text.as_ref().is_none_or(|x| x.replace("\r\n", "\n") == *p));
    // Footnotes, cross-references and tables only paste into story text, not cells or footnotes.
    if use_clip && let Some((slice, _)) = clip {
        let mut slice = if t.cell.is_some() { strip_objects(&slice) } else { (*slice).clone() };
        if t.cell.is_none() {
            super::text::prepare_outer_formatted_slice(&mut slice);
        }
        let source = s.text_clipboard_source.clone();
        let from = copied_from(s, source.as_ref().map(|c| c.uid));
        return s.edit(|d, sel| {
            if let Some(source) = &source {
                let Some((items, stories)) = super::object::renumber_slice(d, &source.doc, &mut slice) else {
                    return Err(pagenor_doc::DocError::Invalid("The text nests too deeply to copy".into()).into());
                };
                super::object::settle_copies(d, &source.doc, &items, &stories, from);
                // Text from another document keeps its colours: the swatches it names come along.
                d.adopt_text_swatches(&source.doc.swatches, &slice);
            }
            let st = d.text_story_mut(t.story, t.cell).ok_or(pagenor_doc::DocError::NoStory(t.story))?;
            let r = t.range();
            let r = r.start.min(st.len())..r.end.min(st.len());
            if t.cell.is_none() {
                super::text::prepare_formatted_insert(st, r.start, &slice.text);
            }
            st.delete(r.clone());
            let end = st.insert_story(r.start, &slice);
            if t.cell.is_none()
                && let Some(source) = &source
            {
                paste_text_links(d, source, &slice, t.story, r.start, from);
            }
            sel.text = Some(pagenor_doc::TextSel { anchor: end, focus: end, ..t });
            Ok(json!({"pos": end, "formatted": true}))
        });
    }
    let text = text.or_else(|| clip.map(|(_, p)| p)).ok_or_else(|| super::bad("edit.paste", "clipboard is empty"))?;
    // Reuse the text command's insertion policy without dispatching a second user edit.
    // Paste owns the history/journal entry and its one post-edit reflow/caption refresh.
    let insert = super::find_command("text.insert").ok_or_else(|| super::bad("edit.paste", "text insertion command is unavailable"))?;
    (insert.run)(s, &json!({"text": normalized_clipboard_text(&text), "raw": true}))
}

/// Publish object ownership only after Copy/Cut succeeds. Keep Cut's existing result fields.
fn copy_objects(s: &mut Session, cut: Option<&Value>) -> Result<Value> {
    copy_objects_with_entropy(s, cut, getrandom::fill)
}

fn copy_objects_with_entropy(
    s: &mut Session,
    cut: Option<&Value>,
    fill: impl FnOnce(&mut [u8]) -> std::result::Result<(), getrandom::Error>,
) -> Result<Value> {
    let clipboard = Arc::new(clip_doc(s)?);
    let source = s.doc()?.uid;
    let origin = s
        .doc()?
        .selection
        .items
        .iter()
        .find_map(|id| s.doc().ok()?.doc.find(*id))
        .and_then(|loc| s.doc().ok()?.doc.spread(loc.spread))
        .map_or(0.0, paste_origin);
    // Acquire fallible instance identity before Cut can remove any document content.
    let nonce = if let Some(nonce) = s.object_clipboard_nonce {
        nonce
    } else {
        let mut nonce = [0; 16];
        let command = if cut.is_some() { "edit.cut" } else { "edit.copy" };
        fill(&mut nonce).map_err(|error| super::bad(command, format!("clipboard identity unavailable: {error}")))?;
        nonce
    };
    let id = crate::NEXT_UID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let marker = format!("Pagenor object clipboard {:032x}:{id}", u128::from_be_bytes(nonce));
    let mut result = if let Some(params) = cut { clear(s, params)? } else { Value::Null };
    if result.is_null() {
        result = json!({});
    }
    let fields = result.as_object_mut().ok_or_else(|| super::bad("edit.copy", "invalid clipboard result"))?;
    fields.insert("clipboardText".to_string(), json!(marker));
    s.clipboard = Some(clipboard);
    s.clipboard_source = Some(source);
    s.clipboard_origin = origin;
    s.object_clipboard_nonce = Some(nonce);
    s.object_clipboard_marker = Some(marker);
    s.text_clipboard = None;
    s.text_clipboard_source = None;
    Ok(result)
}

const CHILD_PASTE_STRIPPED_MARKS: [char; 3] = [pagenor_doc::FOOTNOTE_REF, pagenor_doc::XREF_MARK, pagenor_doc::TABLE_ANCHOR];

impl Session {
    /// Whether an empty system string can insert retained formatted text at the current target.
    /// Native hosts query this immediately before delivery; explicit empty Paste is unchanged.
    pub fn has_usable_empty_text_clipboard(&self) -> bool {
        let Some(state) = self.active() else { return false };
        let Some(target) = state.selection.text else { return false };
        if state.doc.text_story(target.story, target.cell).is_none() {
            return false;
        }
        let Some((slice, plain)) = self.text_clipboard.as_ref() else { return false };
        plain.is_empty()
            && if target.cell.is_some() { slice.text.chars().any(|ch| !CHILD_PASTE_STRIPPED_MARKS.contains(&ch)) } else { !slice.text.is_empty() }
    }
}

fn strip_objects(st: &pagenor_doc::Story) -> pagenor_doc::Story {
    let mut out = st.clone();
    if out.slice_has_eof_stage && out.text.ends_with('\n') {
        if let Some(pf) = out.paras.last_mut() {
            pf.chars = pf.eof_inherited_chars.take().unwrap_or_default();
        }
        out.slice_has_eof_stage = false;
    }
    while let Some(i) = out.text.find(CHILD_PASTE_STRIPPED_MARKS) {
        let n = out.text[i..].chars().next().map_or(1, char::len_utf8);
        out.delete(i..i + n);
    }
    out
}

/// Apply removal inside the owning command, so Cut and Clear each record one history entry.
fn clear(s: &mut Session, p: &Value) -> Result<Value> {
    if p.get("ids").is_none() && s.doc()?.selection.has_only_guides() {
        return super::guides::delete_selected(s);
    }
    if s.doc()?.selection.text.is_some() && p.get("ids").is_none() {
        return super::text::delete_selection(s);
    }
    let ids = super::targets(s, p)?;
    s.edit(|d, sel| {
        for id in &ids {
            let _ = d.remove_item(*id);
        }
        *sel = Selection::default();
        Ok(json!({"deleted": ids.len()}))
    })
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(noundo "edit.undo", "Undo", ["Edit"], Some("Cmd+Z"), "{}", can_undo, |s, _| {
            let st = s.doc_mut()?;
            let e = st.history.undo.last().cloned().ok_or_else(|| super::bad("edit.undo", "nothing to undo"))?;
            let mut restored = (*e.doc).clone();
            if !matches!(e.label.as_str(), "New AI Conversation" | "Clear AI Records") {
                super::ai::preserve_records(&mut restored, &st.doc)?;
            }
            Arc::make_mut(&mut st.history.undo).pop();
            Arc::make_mut(&mut st.history.redo).push(HistoryEntry { label: e.label.clone(), doc: st.doc.clone(), selection: st.selection.clone() });
            st.doc = if restored.ai == e.doc.ai { e.doc } else { Arc::new(restored) };
            st.selection = e.selection;
            st.revision += 1;
            Ok(json!({"undone": e.label}))
        }),
        cmd!(noundo "edit.redo", "Redo", ["Edit"], Some("Cmd+Shift+Z"), "{}", can_redo, |s, _| {
            let st = s.doc_mut()?;
            let e = st.history.redo.last().cloned().ok_or_else(|| super::bad("edit.redo", "nothing to redo"))?;
            let mut restored = (*e.doc).clone();
            if !matches!(e.label.as_str(), "New AI Conversation" | "Clear AI Records") {
                super::ai::preserve_records(&mut restored, &st.doc)?;
            }
            Arc::make_mut(&mut st.history.redo).pop();
            Arc::make_mut(&mut st.history.undo).push(HistoryEntry { label: e.label.clone(), doc: st.doc.clone(), selection: st.selection.clone() });
            st.doc = if restored.ai == e.doc.ai { e.doc } else { Arc::new(restored) };
            st.selection = e.selection;
            st.revision += 1;
            Ok(json!({"redone": e.label}))
        }),
        cmd!(noundo "selection.set", "Select", [], None, "{ids: [id], add?: bool, content?: bool}", has_doc, |s, p| {
            let ids = ids_param(p, "ids").unwrap_or_default();
            let add = bool_or(p, "add", false);
            let content = bool_or(p, "content", false);
            let st = s.doc_mut()?;
            let ids: Vec<ItemId> = ids.into_iter().filter(|i| st.doc.item(*i).is_some()).collect();
            if add {
                for i in ids {
                    if !st.selection.items.contains(&i) {
                        st.selection.items.push(i);
                    }
                }
            } else {
                st.selection = Selection { items: ids, content, ..Default::default() };
            }
            st.selection.text = None;
            st.selection.cells = None;
            st.revision += 1;
            ok()
        }),
        cmd!(noundo "selection.toggle", "Toggle Selection", [], None, "{id}", has_doc, |s, p| {
            let id = super::id_param(p, "id").ok_or_else(|| super::bad("selection.toggle", "missing id"))?;
            let st = s.doc_mut()?;
            st.selection.text = None;
            st.selection.cells = None;
            if let Some(i) = st.selection.items.iter().position(|x| *x == id) {
                st.selection.items.remove(i);
            } else {
                st.selection.items.push(id);
            }
            st.revision += 1;
            ok()
        }),
        cmd!(noundo "edit.selectAll", "Select All", ["Edit"], Some("Cmd+A"), "{} — all items on the active spreads, or all text in the story", has_doc, |s, _| {
            let st = s.doc_mut()?;
            if let Some(t) = st.selection.text {
                let len = st.doc.text_story(t.story, t.cell).map(|x| x.len()).unwrap_or(0);
                st.selection.text = Some(pagenor_doc::TextSel { anchor: 0, focus: len, ..t });
            } else {
                let mut ids = Vec::new();
                let parents = st.editing_parents;
                let refs: Vec<SpreadRef> = st.doc.spread_refs().filter(|r| matches!(r, SpreadRef::Parent(_)) == parents).collect();
                for r in refs {
                    if let Some(sp) = st.doc.spread(r) {
                        for it in &sp.items {
                            let locked = it.locked || st.doc.layer(it.layer).is_some_and(|l| l.locked || !l.visible);
                            if !locked && !it.hidden {
                                ids.push(it.id);
                            }
                        }
                    }
                }
                st.selection = Selection::items(ids);
            }
            st.revision += 1;
            ok()
        }),
        cmd!(noundo "edit.deselectAll", "Deselect All", ["Edit"], Some("Cmd+Shift+A"), "{}", has_doc, |s, _| {
            let st = s.doc_mut()?;
            st.selection = Selection::default();
            st.revision += 1;
            ok()
        }),
        cmd!("edit.clear", "Clear", ["Edit"], Some("Delete"), "{ids?} — delete selected items (or the selected text)", has_doc, clear),
        cmd!(noundo "edit.copy", "Copy", ["Edit"], Some("Cmd+C"), "{} → {text} for selected text (with formatting), {clipboardText} for copied objects", has_selection_or_text, |s, _| {
            if let Some(text) = copy_text(s)? {
                return Ok(json!({"text": text}));
            }
            copy_objects(s, None)
        }),
        cmd!(
            "edit.cut",
            "Cut",
            ["Edit"],
            Some("Cmd+X"),
            "{} → {text} for selected text, {deleted, clipboardText} for cut objects",
            has_selection_or_text,
            |s, p| {
                if let Some(text) = copy_text(s)? {
                    super::text::delete_selection(s)?;
                    return Ok(json!({"text": text}));
                }
                copy_objects(s, Some(p))
            }
        ),
        cmd!(
            "edit.pasteWithoutFormatting",
            "Paste without Formatting",
            ["Edit"],
            Some("Cmd+Shift+V"),
            "{text?} — plain text at the insertion point, in the format there",
            super::has_text,
            |s, p| paste_text(s, super::str_param(p, "text").map(str::to_string), false)
        ),
        cmd!(
            "edit.paste",
            "Paste",
            ["Edit"],
            Some("Cmd+V"),
            "{inPlace?: bool, spread?: index (0), text?: the system clipboard's text (pastes it unless it is what was copied here)}",
            has_clip_or_text,
            |s, p| {
                if s.doc()?.selection.text.is_some() {
                    return paste_text(s, super::str_param(p, "text").map(str::to_string), true);
                }
                let Some(clip) = s.clipboard.clone() else {
                    return Err(super::bad("edit.paste", "clipboard is empty"));
                };
                let off = if bool_or(p, "inPlace", false) { 0.0 } else { 12.0 };
                let to = super::spread_param(p, "spread");
                let from = s.clipboard_origin;
                let copied = copied_from(s, s.clipboard_source);
                let ids: Vec<ItemId> = clip.spreads.first().map(|sp| sp.items.iter().map(|i| i.id).collect()).unwrap_or_default();
                s.edit(|d, sel| {
                    // The same place on another spread is the same distance from its spine or left edge.
                    let dx = d.spread(to).map_or(0.0, |sp| paste_origin(sp) - from);
                    let new = super::object::duplicate_from_across(d, &clip, &ids, to, pagenor_geom::Vec2::new(dx + off, off), copied)?;
                    *sel = Selection::items(new.clone());
                    Ok(json!({"ids": new.iter().map(|i| i.0).collect::<Vec<_>>()}))
                })
            }
        ),
        cmd!(
            "edit.pasteInto",
            "Paste Into",
            ["Edit"],
            Some("Cmd+Alt+V"),
            "{id?} — the copied objects become the content of the selected frame (or `id`), clipped by it",
            has_clip,
            paste_into
        ),
        cmd!("edit.pasteInPlace", "Paste in Place", ["Edit"], Some("Cmd+Alt+Shift+V"), "{spread?: index (0)}", has_clip, |s, p| s
            .execute("edit.paste", &json!({"inPlace": true, "spread": p.get("spread")}))),
        cmd!("edit.duplicate", "Duplicate", ["Edit"], Some("Cmd+Alt+Shift+D"), "{}", has_selection, |s, _| s
            .execute("transform.move", &json!({"dx": 12.0, "dy": 12.0, "copy": true}))),
    ]
}

/// The x a pasted object keeps its distance from: the spine, or the left edge of single-sided
/// pages, which have none.
fn paste_origin(sp: &pagenor_doc::Spread) -> f64 {
    if sp.pages.iter().all(|p| p.side == pagenor_doc::PageSide::Single) { sp.bounds().x0 } else { sp.spine_x() }
}

/// A document holding copies of the selected items (and their stories) on spread 0.
pub(crate) fn clip_doc(s: &Session) -> Result<pagenor_doc::Document> {
    let st = s.doc()?;
    let mut d = (*st.doc).clone();
    // A copied object/snippet must not carry the source document's private chat.
    d.ai = None;
    let keep: Vec<ItemId> = st.selection.items.clone();
    // Gather the selected items (keep their spread coordinates) into spread 0.
    let mut items = Vec::new();
    for id in &keep {
        if let Some(it) = st.doc.item(*id) {
            items.push(Arc::new(it.clone()));
        }
    }
    for sp in d.spreads.iter_mut() {
        Arc::make_mut(sp).items.clear();
    }
    // Kept objects and frames (including inside groups).
    let mut copied = std::collections::HashSet::new();
    let mut frames = std::collections::HashSet::new();
    for it in &items {
        it.walk(&mut |i| {
            copied.insert(i.id);
            if i.is_text_frame() {
                frames.insert(i.id);
            }
        });
    }
    if let Some(sp) = d.spreads.first_mut() {
        Arc::make_mut(sp).items = items;
    }
    // Parent spreads aren't part of a clipping; stories keep only the copied frames.
    for p in d.parents.iter_mut() {
        Arc::make_mut(p).items.clear();
    }
    // A text frame anchored in a copied frame's text is in its host's story, not among the items:
    // keep it and its story, and the ones anchored in its text in turn.
    let mut kept: std::collections::HashSet<_> =
        d.stories.iter().filter(|(_, st)| st.frames.iter().any(|f| frames.contains(f))).map(|(id, _)| *id).collect();
    loop {
        let before = kept.len();
        let mut found = Vec::new();
        for (owner, it) in d.anchored_items() {
            if kept.contains(&owner) {
                found.push((it.id, it.text_frame().map(|t| t.story)));
            }
        }
        for (id, story) in found {
            copied.insert(id);
            if let Some(story) = story {
                frames.insert(id);
                kept.insert(story);
            }
        }
        // Each round keeps at least one more story or stops: there are finitely many.
        if kept.len() == before {
            break;
        }
    }
    d.stories.retain(|_, st| st.frames.iter().any(|f| frames.contains(f)));
    for st in d.stories.values_mut() {
        Arc::make_mut(st).frames.retain(|f| frames.contains(f));
    }
    // The files the objects, their anchored graphics and media posters show.
    let assets = d.used_assets();
    d.assets.retain(|k, _| assets.contains(k));
    // The hyperlinks of the copied objects and text come along; a paste copies them with their sources.
    d.hyperlinks.retain(|h| match &h.source {
        pagenor_doc::HyperlinkSource::Item { id } => copied.contains(id),
        pagenor_doc::HyperlinkSource::Text { story, .. } => d.stories.contains_key(story),
    });
    d.bookmarks.clear();
    Ok(d)
}

#[cfg(test)]
mod text_clipboard_tests {
    use super::*;

    fn frame(s: &mut Session, text: &str) -> pagenor_doc::StoryId {
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 400, 300], "content": "text", "text": text})).unwrap();
        s.doc().unwrap().doc.item(ItemId(r["id"].as_u64().unwrap())).unwrap().text_frame().unwrap().story
    }

    #[test]
    fn external_and_plain_paste_are_one_undo_step_and_one_journal_entry() {
        for command in ["edit.paste", "edit.pasteWithoutFormatting"] {
            let mut s = Session::new();
            s.execute("file.new", &json!({})).unwrap();
            let original = "Before हिन्दी after";
            let story = frame(&mut s, original);
            s.execute("text.select", &json!({"story": story.0, "anchor": 7, "focus": 7 + "हिन्दी".len()})).unwrap();
            let before = s.doc().unwrap().doc.clone();
            let undo = s.doc().unwrap().history.undo.len();
            let journal = s.journal.len();
            let text = "தமிழ் 👩‍💻\r\nবাংলা\rاردو";
            s.execute(command, &json!({"text": text})).unwrap();
            assert_eq!(s.doc().unwrap().doc.story(story).unwrap().text, "Before தமிழ் 👩‍💻\nবাংলা\nاردو after");
            assert_eq!(s.doc().unwrap().history.undo.len(), undo + 1, "{command} must create one undo step");
            assert_eq!(s.journal.len(), journal + 1, "a replay must not insert pasted text twice");
            assert_eq!(s.journal.last().unwrap().0, command);
            let mut replay = Session::new();
            replay.execute("file.new", &json!({})).unwrap();
            let target = frame(&mut replay, original);
            replay.execute("text.select", &json!({"story": target.0, "anchor": 7, "focus": 7 + "हिन्दी".len()})).unwrap();
            for (id, params) in &s.journal[journal..] {
                replay.execute(id, params).unwrap();
            }
            assert_eq!(replay.doc().unwrap().doc.story(target).unwrap().text, s.doc().unwrap().doc.story(story).unwrap().text);
            let after = s.doc().unwrap().doc.clone();
            s.execute("edit.undo", &json!({})).unwrap();
            assert!(Arc::ptr_eq(&before, &s.doc().unwrap().doc));
            s.execute("edit.redo", &json!({})).unwrap();
            assert!(Arc::ptr_eq(&after, &s.doc().unwrap().doc));
            s.doc().unwrap().doc.check().unwrap();
        }
    }

    #[test]
    fn undo_restores_the_selection_before_formatted_paste() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let source = frame(&mut s, "தமிழ்");
        s.execute("text.select", &json!({"story": source.0, "anchor": 0, "focus": "தமிழ்".len()})).unwrap();
        s.execute("type.bold", &json!({})).unwrap();
        s.execute("edit.copy", &json!({})).unwrap();
        let target = frame(&mut s, "A界B");
        s.execute("text.select", &json!({"story": target.0, "anchor": 1, "focus": 4})).unwrap();
        let before = s.doc().unwrap().selection.text.unwrap();
        s.execute("edit.paste", &json!({"text": "தமிழ்"})).unwrap();
        let after = s.doc().unwrap().selection.text.unwrap();
        assert_ne!(before, after);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc.story(target).unwrap().text, "A界B");
        assert_eq!(s.doc().unwrap().selection.text, Some(before), "undo must restore the original selected range");
        s.execute("edit.redo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc.story(target).unwrap().text, "Aதமிழ்B");
        assert_eq!(s.doc().unwrap().selection.text, Some(after));
        assert_eq!(s.doc().unwrap().doc.story(target).unwrap().char_format_at(1 + "த".len()).over.font_style.as_deref(), Some("Bold"));
    }

    #[test]
    fn pasted_unicode_and_formatting_survive_copy_save_and_first_recovery() {
        let dir = std::env::temp_dir().join(format!("pagenor-paste-persistence-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let story = frame(&mut s, "A");
        s.execute("text.select", &json!({"story": story.0, "anchor": 0, "focus": 1})).unwrap();
        s.execute("type.bold", &json!({})).unwrap();
        let text = "தமிழ் हिन्दी বাংলা اردو e\u{301} 👩‍💻\r\nSecond\rThird";
        let expected = text.replace("\r\n", "\n").replace('\r', "\n");
        s.execute("edit.pasteWithoutFormatting", &json!({"text": text})).unwrap();
        let copy = dir.join("copy.pagenor");
        let before = s.doc().unwrap().doc.clone();
        s.execute("file.saveACopy", &json!({"path": copy})).unwrap();
        assert!(Arc::ptr_eq(&before, &s.doc().unwrap().doc));
        assert!(s.doc().unwrap().is_dirty() && s.doc().unwrap().path.is_none());
        let copied = super::super::file::from_bytes(&std::fs::read(&copy).unwrap()).unwrap();
        assert_eq!(copied.story(story).unwrap().text, expected);
        assert_eq!(copied.story(story).unwrap().char_format_at(0).over.font_style.as_deref(), Some("Bold"));

        let recovery = dir.join("recovery");
        s.recovery_dir = Some(recovery.clone());
        assert_eq!(s.execute("file.recovery.save", &json!({})).unwrap()["saved"], 1);
        let mut recovered = Session::new();
        recovered.recovery_dir = Some(recovery);
        assert_eq!(recovered.execute("file.recovery.open", &json!({})).unwrap()["opened"].as_array().unwrap().len(), 1);
        assert!(recovered.doc().unwrap().is_dirty());
        assert_eq!(recovered.doc().unwrap().doc.story(story).unwrap().text, expected);
        assert_eq!(recovered.doc().unwrap().doc.story(story).unwrap().char_format_at(0).over.font_style.as_deref(), Some("Bold"));
        let saved = dir.join("saved.pagenor");
        recovered.execute("file.saveAs", &json!({"path": saved})).unwrap();
        assert!(!recovered.doc().unwrap().is_dirty());
        let mut reopened = Session::new();
        reopened.execute("file.open", &json!({"path": saved})).unwrap();
        assert_eq!(reopened.doc().unwrap().doc.story(story).unwrap().text, expected);
        reopened.doc().unwrap().doc.check().unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn external_unicode_and_multiline_paste_is_lossless() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let story = frame(&mut s, "");
        s.execute("text.select", &json!({"story": story.0, "anchor": 0, "focus": 0})).unwrap();
        let external = "English हिन्दी বাংলা অসমীয়া ਪੰਜਾਬੀ ગુજરાતી ଓଡ଼ିଆ தமிழ் తెలుగు ಕನ್ನಡ മലയാളം اردو\r\nSecond line\rThird line";
        s.execute("edit.paste", &json!({"text": external})).unwrap();
        assert_eq!(
            s.doc().unwrap().doc.story(story).unwrap().text,
            "English हिन्दी বাংলা অসমীয়া ਪੰਜਾਬੀ ગુજરાતી ଓଡ଼ିଆ தமிழ் తెలుగు ಕನ್ನಡ മലയാളം اردو\nSecond line\nThird line"
        );
    }

    #[test]
    fn formatted_copy_paste_and_plain_paste() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let a = frame(&mut s, "Bold words here.");
        let b = frame(&mut s, "Target: .");
        s.execute("text.select", &json!({"story": a.0, "anchor": 0, "focus": 4})).unwrap();
        s.execute("type.bold", &json!({})).unwrap();
        // A footnote inside the copied range travels with it.
        s.execute("text.select", &json!({"story": a.0, "anchor": 4, "focus": 4})).unwrap();
        s.execute("footnote.insert", &json!({"text": "n"})).unwrap();
        let fl = pagenor_doc::FOOTNOTE_REF.len_utf8();
        s.execute("text.select", &json!({"story": a.0, "anchor": 0, "focus": 10 + fl})).unwrap();
        let r = s.execute("edit.copy", &json!({})).unwrap();
        assert_eq!(r["text"], "Bold words");
        // Formatted paste when the system clipboard matches.
        s.execute("text.select", &json!({"story": b.0, "anchor": 8, "focus": 8})).unwrap();
        s.execute("edit.paste", &json!({"text": "Bold words"})).unwrap();
        let st = s.doc().unwrap().doc.story(b).unwrap().clone();
        assert_eq!(st.text, format!("Target: Bold{} words.", pagenor_doc::FOOTNOTE_REF));
        assert_eq!(st.char_format_at(9).over.font_style.as_deref(), Some("Bold"));
        assert_eq!(st.notes.len(), 1);
        assert_eq!(st.notes[0].text.text, "n");
        // Other text on the system clipboard pastes as plain text.
        s.execute("edit.paste", &json!({"text": "\"x\""})).unwrap();
        assert!(s.doc().unwrap().doc.story(b).unwrap().text.contains("\"x\""), "no smart quotes on paste");
        // Paste without formatting takes the insertion format.
        s.execute("text.select", &json!({"story": b.0, "anchor": 0, "focus": 0})).unwrap();
        s.execute("edit.pasteWithoutFormatting", &json!({})).unwrap();
        let st = s.doc().unwrap().doc.story(b).unwrap().clone();
        assert!(st.text.starts_with("Bold wordsTarget"), "{:?}", st.text);
        assert_eq!(st.char_format_at(1).over.font_style, None);
        // Cut removes and copies.
        s.execute("text.select", &json!({"story": b.0, "anchor": 0, "focus": 4})).unwrap();
        assert_eq!(s.execute("edit.cut", &json!({})).unwrap()["text"], "Bold");
        assert!(s.doc().unwrap().doc.story(b).unwrap().text.starts_with(" wordsTarget"));
        s.doc().unwrap().doc.check().unwrap();
    }

    #[test]
    fn native_empty_rich_query_matches_child_stripping_and_retained_page_marker() {
        use pagenor_doc::{FOOTNOTE_REF, PAGE_NUMBER, Story, TABLE_ANCHOR, XREF_MARK};

        for note in [false, true] {
            let mut s = Session::new();
            s.execute("file.new", &json!({})).unwrap();
            let sid = frame(&mut s, "OLD");
            s.execute("text.select", &json!({"story": sid.0, "anchor": 3, "focus": 3})).unwrap();
            if note {
                s.execute("footnote.insert", &json!({"text": "CHILD"})).unwrap();
            } else {
                s.execute("table.insert", &json!({"rows": 1, "cols": 1, "width": 160})).unwrap();
                s.execute("text.insert", &json!({"text": "CHILD", "raw": true})).unwrap();
            }
            s.execute("text.move", &json!({"dir": "storyStart"})).unwrap();
            s.execute("text.move", &json!({"dir": "storyEnd", "extend": true})).unwrap();
            let child = s.doc().unwrap().selection.text.unwrap();
            assert!(child.cell.is_some());
            let before = s.doc().unwrap().clone();
            let journal = s.journal.clone();
            // Synthetic slices isolate the exact character-removal policy; the native
            // delivery tests below exercise a real copied footnote and its payload.
            for text in [
                String::new(),
                FOOTNOTE_REF.to_string(),
                XREF_MARK.to_string(),
                TABLE_ANCHOR.to_string(),
                format!("{FOOTNOTE_REF}{XREF_MARK}{TABLE_ANCHOR}"),
                PAGE_NUMBER.to_string(),
                format!("{FOOTNOTE_REF}{PAGE_NUMBER}{TABLE_ANCHOR}"),
            ] {
                let slice = Story::with_text(sid, &text, Default::default());
                let expected = text.contains(PAGE_NUMBER);
                assert_eq!(!strip_objects(&slice).text.is_empty(), expected);
                s.text_clipboard = Some((Arc::new(slice), String::new()));
                assert_eq!(s.has_usable_empty_text_clipboard(), expected, "{note} {text:?}");
                assert!(Arc::ptr_eq(&before.doc, &s.doc().unwrap().doc));
                assert_eq!(s.doc().unwrap().selection, before.selection);
                assert_eq!(s.journal, journal);
            }
            // A retained marker is a real eligible child payload, not a blanket child rejection.
            s.text_clipboard = Some((Arc::new(Story::with_text(sid, &PAGE_NUMBER.to_string(), Default::default())), String::new()));
            let pasted = s.execute("edit.paste", &json!({"text": ""})).unwrap();
            assert_eq!(pasted["formatted"], true);
            assert_eq!(s.doc().unwrap().doc.text_story(sid, child.cell).unwrap().text, PAGE_NUMBER.to_string());
            s.doc().unwrap().doc.check().unwrap();
            s.execute("edit.undo", &json!({})).unwrap();
            assert_eq!(*s.doc().unwrap().doc, *before.doc);
        }
    }

    #[test]
    fn native_empty_rich_query_requires_matching_payload_and_real_target() {
        let mut s = Session::new();
        assert!(!s.has_usable_empty_text_clipboard());
        s.execute("file.new", &json!({})).unwrap();
        let sid = frame(&mut s, "OLD");
        s.execute("text.select", &json!({"story": sid.0, "anchor": 1, "focus": 2})).unwrap();
        assert!(!s.has_usable_empty_text_clipboard());
        s.execute("edit.copy", &json!({})).unwrap();
        assert!(!s.has_usable_empty_text_clipboard(), "ordinary copied text does not match an empty system string");
        let before = s.doc().unwrap().doc.clone();
        s.execute("edit.paste", &json!({"text": ""})).unwrap();
        assert_eq!(s.doc().unwrap().doc.story(sid).unwrap().text, "OD", "the explicit engine empty contract is unchanged");
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(*s.doc().unwrap().doc, *before);
        s.text_clipboard = Some((Arc::new(pagenor_doc::Story::new(sid)), String::new()));
        assert!(!s.has_usable_empty_text_clipboard(), "an empty rich slice cannot authorize native deletion");
        let slice = pagenor_doc::Story::with_text(sid, &pagenor_doc::PAGE_NUMBER.to_string(), Default::default());
        s.text_clipboard = Some((Arc::new(slice), String::new()));
        assert!(s.has_usable_empty_text_clipboard());
        s.doc_mut().unwrap().selection.text.as_mut().unwrap().story = pagenor_doc::StoryId(u64::MAX);
        assert!(!s.has_usable_empty_text_clipboard(), "a missing target is not eligible");
        s.doc_mut().unwrap().selection.text = None;
        assert!(!s.has_usable_empty_text_clipboard());
    }

    #[test]
    fn change_case_keeps_runs() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let a = frame(&mut s, "the quick brown fox. jumps over straße");
        s.execute("text.select", &json!({"story": a.0, "anchor": 4, "focus": 9})).unwrap();
        s.execute("type.italic", &json!({})).unwrap();
        let len = s.doc().unwrap().doc.story(a).unwrap().len();
        s.execute("text.select", &json!({"story": a.0, "anchor": 0, "focus": len})).unwrap();
        s.execute("type.changeCase", &json!({"case": "title"})).unwrap();
        assert_eq!(s.doc().unwrap().doc.story(a).unwrap().text, "The Quick Brown Fox. Jumps Over Straße");
        s.execute("type.changeCase", &json!({"case": "sentence"})).unwrap();
        assert_eq!(s.doc().unwrap().doc.story(a).unwrap().text, "The quick brown fox. Jumps over straße");
        s.execute("type.changeCase", &json!({"case": "upper"})).unwrap();
        let st = s.doc().unwrap().doc.story(a).unwrap().clone();
        assert_eq!(st.text, "THE QUICK BROWN FOX. JUMPS OVER STRASSE");
        assert_eq!(st.char_format_at(5).over.font_style.as_deref(), Some("Italic"));
        assert_eq!(s.doc().unwrap().selection.text.unwrap().range(), 0..st.len());
        st.check().unwrap();
    }
}

fn paste_into(s: &mut Session, p: &Value) -> Result<Value> {
    use super::object::RemoveKeep;
    let clip = s.clipboard.clone().ok_or_else(|| super::bad("edit.pasteInto", "the clipboard holds no objects"))?;
    let target = match super::id_param(p, "id") {
        Some(id) => id,
        None => {
            let st = s.doc()?;
            match st.selection.items.as_slice() {
                [one] => *one,
                _ => return Err(super::bad("edit.pasteInto", "select one frame to paste into")),
            }
        }
    };
    let ids: Vec<ItemId> = clip.spreads.first().map(|sp| sp.items.iter().map(|i| i.id).collect()).unwrap_or_default();
    if ids.is_empty() {
        return Err(super::bad("edit.pasteInto", "the clipboard holds no objects"));
    }
    let from = copied_from(s, s.clipboard_source);
    s.edit(|d, sel| {
        let loc = d.find(target).ok_or(pagenor_doc::DocError::NoItem(target))?;
        let frame = d.item_at(&loc).ok_or(pagenor_doc::DocError::NoItem(target))?.clone();
        if frame.is_group() || frame.is_text_frame() {
            return Err(super::bad("edit.pasteInto", "paste into a graphic or empty frame (not a group or text frame)"));
        }
        let world = d.parent_xf(&loc) * frame.xf;
        // Copies on the frame's spread (stories and images come along), then nested in the frame.
        let new = super::object::duplicate_from_across(d, &clip, &ids, loc.spread, pagenor_geom::Vec2::ZERO, from)?;
        let mut kids = Vec::new();
        for id in &new {
            kids.push(d.remove_item_keep_story(*id)?);
        }
        // Centre the content on the frame when it doesn't overlap it (like InDesign).
        let fb = frame.bounds();
        let cb = kids.iter().map(|k| k.bounds()).reduce(|a, b| a.union(b)).unwrap_or(fb);
        let shift = if cb.intersect(fb).area() > 0.0 { pagenor_geom::Vec2::ZERO } else { fb.center().to_vec2() - cb.center().to_vec2() };
        let inv = world.inverse();
        let kids: Vec<Arc<pagenor_doc::Item>> = kids
            .into_iter()
            .map(|mut k| {
                k.xf = inv * pagenor_geom::Affine::translate(shift) * k.xf;
                Arc::new(k)
            })
            .collect();
        d.replace_content(target, pagenor_doc::Content::Group { items: kids })?;
        *sel = Selection::items(vec![target]);
        Ok(json!({"id": target.0, "items": new.len()}))
    })
}

#[cfg(test)]
mod paste_into_tests {
    use super::*;

    #[test]
    fn paste_into_nests_and_clips() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let a = s.execute("frame.create", &json!({"rect": [100, 100, 300, 300]})).unwrap()["id"].as_u64().unwrap();
        s.execute("object.fill", &json!({"ids": [a], "swatch": "[Black]"})).unwrap();
        let frame = s.execute("frame.create", &json!({"rect": [150, 150, 250, 250]})).unwrap()["id"].as_u64().unwrap();
        s.execute("selection.set", &json!({"ids": [a]})).unwrap();
        s.execute("edit.cut", &json!({})).unwrap();
        s.execute("selection.set", &json!({"ids": [frame]})).unwrap();
        s.execute("edit.pasteInto", &json!({})).unwrap();
        let d = s.doc().unwrap().doc.clone();
        assert_eq!(d.spreads[0].items.len(), 1, "the black square is inside the frame now");
        let f = d.item(ItemId(frame)).unwrap();
        assert!(f.has_nested_items() && !f.is_group());
        assert_eq!(f.bounds(), pagenor_geom::Rect::new(150.0, 150.0, 250.0, 250.0), "bounds stay the frame's");
        // Rendered clipped: black inside the frame, nothing outside it.
        let cache = pagenor_compose::Cache::new();
        let mut r = pagenor_render::Renderer::new();
        let img = r.render_page(&d, &cache, 0, 1.0, false, &Default::default()).unwrap();
        assert!(img.pixel(200, 200)[0] < 90, "{:?}", img.pixel(200, 200));
        assert!(img.pixel(120, 120)[0] > 200, "{:?}", img.pixel(120, 120));
        s.doc().unwrap().doc.check().unwrap();
    }
}

#[cfg(test)]
#[path = "edit_review15_tests.rs"]
mod review15_external_paste_tests;

#[cfg(test)]
#[path = "edit_review16_tests.rs"]
mod review16_clipboard_tests;

#[cfg(test)]
#[path = "edit_clipboard_identity_tests.rs"]
mod clipboard_identity_tests;

#[cfg(test)]
#[path = "edit_clipboard_entropy_tests.rs"]
mod clipboard_entropy_tests;

#[cfg(test)]
mod paste_tests {
    use super::*;
    use pagenor_geom::Rect;

    fn pasted(s: &mut Session, id: &str, p: Value) -> (SpreadRef, Rect) {
        let new = ItemId(s.execute(id, &p).unwrap()["ids"][0].as_u64().unwrap());
        let d = &s.doc().unwrap().doc;
        (d.find(new).unwrap().spread, d.item(new).unwrap().bounds())
    }

    /// Paste and Paste in Place put the objects on the spread they are given (the first without one).
    #[test]
    fn paste_puts_the_objects_on_the_given_spread() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages": 3, "facingPages": false})).unwrap();
        let a = s.execute("frame.create", &json!({"rect": [36, 36, 136, 136]})).unwrap()["id"].as_u64().unwrap();
        s.execute("selection.set", &json!({"ids": [a]})).unwrap();
        s.execute("edit.copy", &json!({})).unwrap();
        assert_eq!(pasted(&mut s, "edit.pasteInPlace", json!({"spread": 2})), (SpreadRef::Doc(2), Rect::new(36.0, 36.0, 136.0, 136.0)));
        assert_eq!(pasted(&mut s, "edit.paste", json!({"spread": 1})), (SpreadRef::Doc(1), Rect::new(48.0, 48.0, 148.0, 148.0)));
        assert_eq!(pasted(&mut s, "edit.pasteInPlace", json!({})).0, SpreadRef::Doc(0));
        // A spread the document doesn't have: an error, and nothing is pasted.
        let before = s.doc().unwrap().doc.clone();
        assert!(s.execute("edit.paste", &json!({"spread": 9})).is_err());
        assert_eq!(s.doc().unwrap().doc, before);
        before.check().unwrap();
    }

    /// With facing pages the first page sits alone, right of the spine. An object keeps its side
    /// of the spine when it is pasted in place on another spread.
    #[test]
    fn paste_in_place_keeps_the_side_of_the_spine() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages": 4, "facingPages": true})).unwrap();
        let w = s.doc().unwrap().doc.settings.page_width;
        // On page 3, the right-hand page of the second spread.
        let a = s.execute("frame.create", &json!({"spread": 1, "rect": [w + 36.0, 36, w + 136.0, 136]})).unwrap()["id"].as_u64().unwrap();
        s.execute("selection.set", &json!({"ids": [a]})).unwrap();
        s.execute("edit.cut", &json!({})).unwrap();
        assert_eq!(pasted(&mut s, "edit.pasteInPlace", json!({"spread": 0})), (SpreadRef::Doc(0), Rect::new(36.0, 36.0, 136.0, 136.0)));
        // And back from page 1.
        s.execute("edit.cut", &json!({})).unwrap();
        assert_eq!(pasted(&mut s, "edit.pasteInPlace", json!({"spread": 1})), (SpreadRef::Doc(1), Rect::new(w + 36.0, 36.0, w + 136.0, 136.0)));
        // Page 4 sits alone left of the spine: the object stays right of it, off the page.
        assert_eq!(pasted(&mut s, "edit.pasteInPlace", json!({"spread": 2})), (SpreadRef::Doc(2), Rect::new(w + 36.0, 36.0, w + 136.0, 136.0)));
    }

    /// A single-sided page has no spine: an object keeps its distance from the page's left edge,
    /// whatever the page widths, and pastes as right-hand content into a facing-pages document.
    #[test]
    fn paste_in_place_from_a_single_sided_page_measures_from_its_left_edge() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages": 2, "facingPages": false})).unwrap();
        s.execute("layout.pageSize", &json!({"pages": [2], "width": 400, "height": 792})).unwrap();
        let a = s.execute("frame.create", &json!({"spread": 1, "rect": [36, 36, 136, 136]})).unwrap()["id"].as_u64().unwrap();
        s.execute("selection.set", &json!({"ids": [a]})).unwrap();
        s.execute("edit.copy", &json!({})).unwrap();
        assert_eq!(pasted(&mut s, "edit.pasteInPlace", json!({"spread": 0})), (SpreadRef::Doc(0), Rect::new(36.0, 36.0, 136.0, 136.0)));
        s.execute("file.new", &json!({"pages": 3, "facingPages": true})).unwrap();
        let w = s.doc().unwrap().doc.settings.page_width;
        assert_eq!(pasted(&mut s, "edit.pasteInPlace", json!({})), (SpreadRef::Doc(0), Rect::new(36.0, 36.0, 136.0, 136.0)));
        assert_eq!(pasted(&mut s, "edit.pasteInPlace", json!({"spread": 1})), (SpreadRef::Doc(1), Rect::new(w + 36.0, 36.0, w + 136.0, 136.0)));
    }

    /// Undo leaves the id of the copy it removed in the selection. Copy measures from the spread
    /// of the first selected object that is still there.
    #[test]
    fn copy_measures_from_the_first_selected_object_that_exists() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages": 3, "facingPages": true})).unwrap();
        let w = s.doc().unwrap().doc.settings.page_width;
        let a = s.execute("frame.create", &json!({"spread": 1, "rect": [w + 36.0, 36, w + 136.0, 136]})).unwrap()["id"].as_u64().unwrap();
        s.execute("selection.set", &json!({"ids": [a]})).unwrap();
        s.execute("edit.copy", &json!({})).unwrap();
        let gone = s.execute("edit.paste", &json!({"spread": 1})).unwrap()["ids"][0].as_u64().unwrap();
        s.execute("edit.undo", &json!({})).unwrap();
        s.doc_mut().unwrap().selection.items = vec![ItemId(gone), ItemId(a)];
        assert_eq!(s.doc().unwrap().selection.items, [ItemId(gone), ItemId(a)]);
        s.execute("edit.copy", &json!({})).unwrap();
        assert_eq!(pasted(&mut s, "edit.pasteInPlace", json!({"spread": 1})), (SpreadRef::Doc(1), Rect::new(w + 36.0, 36.0, w + 136.0, 136.0)));
    }
}

#[cfg(test)]
mod paste_swatch_tests {
    use pagenor_color::{Color, Swatch, SwatchValue};
    use pagenor_doc::ItemId;
    use serde_json::json;

    use crate::Session;

    fn names(s: &Session) -> Vec<String> {
        s.doc().unwrap().doc.swatches.iter().map(|w| w.name.clone()).collect()
    }

    /// Objects pasted into another document keep their colours: the swatches they name come
    /// along, with the base of a tint, and a name the other document has keeps its own colour. Until
    /// now they came without them, and a frame filled with a swatch pasted blank (#1743).
    #[test]
    fn objects_pasted_into_another_document_bring_the_swatches_they_name() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        for (name, color) in [("Brand", "#e05010"), ("Text Green", "#108040"), ("Shared", "#ff0000"), ("Unused", "#123456"), ("Deep Blue", "#102080")]
        {
            s.execute("swatch.create", &json!({"name": name, "color": color})).unwrap();
        }
        s.edit(|d, _| {
            d.swatches.push(Swatch {
                name: "Deep Blue 40%".into(),
                value: SwatchValue::Tint { base: "Deep Blue".into(), tint: 0.4 },
                locked: false,
                named: true,
                hidden: false,
            });
            Ok(())
        })
        .unwrap();
        let rect = s.execute("frame.create", &json!({"rect": [72, 72, 200, 200]})).unwrap()["id"].as_u64().unwrap();
        s.execute("object.fill", &json!({"ids": [rect], "swatch": "Brand"})).unwrap();
        s.execute("object.stroke", &json!({"ids": [rect], "swatch": "Deep Blue 40%", "weight": 2})).unwrap();
        let shared = s.execute("frame.create", &json!({"rect": [72, 220, 200, 300]})).unwrap()["id"].as_u64().unwrap();
        s.execute("object.fill", &json!({"ids": [shared], "swatch": "Shared"})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [220, 72, 400, 200], "content": "text", "text": "Hello"})).unwrap();
        let (text, sid) = (r["id"].as_u64().unwrap(), r["story"].as_u64().unwrap());
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 5})).unwrap();
        s.execute("type.char", &json!({"attrs": {"fill": "Text Green"}})).unwrap();
        s.execute("selection.set", &json!({"ids": [rect, shared, text]})).unwrap();
        s.execute("edit.copy", &json!({})).unwrap();

        s.execute("file.new", &json!({})).unwrap();
        s.execute("swatch.create", &json!({"name": "Shared", "color": "#0000ff"})).unwrap();
        let before = names(&s);
        let pasted: Vec<u64> = s.execute("edit.paste", &json!({})).unwrap()["ids"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect();
        let d = &s.doc().unwrap().doc;
        let added: Vec<String> = names(&s).into_iter().filter(|n| !before.contains(n)).collect();
        assert_eq!(added, ["Brand", "Text Green", "Deep Blue", "Deep Blue 40%"], "the used swatches and the tint's base, in the source's order");
        let it = d.item(ItemId(pasted[0])).unwrap();
        assert_eq!((it.fill.swatch.as_str(), it.stroke.swatch.as_str()), ("Brand", "Deep Blue 40%"));
        assert_eq!(d.resolve_color("Brand", 1.0), Some(Color::rgb(224.0 / 255.0, 80.0 / 255.0, 16.0 / 255.0)), "the source's colour");
        assert_eq!(d.resolve_color("Shared", 1.0), Some(Color::rgb(0.0, 0.0, 1.0)), "a name this document has keeps its colour");
        let story = d.item(ItemId(pasted[2])).unwrap().text_frame().unwrap().story;
        assert!(d.story(story).unwrap().chars.iter().any(|r| r.format.over.fill.as_deref() == Some("Text Green")));
        // One undo step takes the swatches away with the objects.
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(names(&s), before);
        // Pasting again within the source document adds nothing.
        s.execute("file.close", &json!({})).unwrap();
        let before = names(&s);
        s.execute("edit.paste", &json!({})).unwrap();
        assert_eq!(names(&s), before);
    }

    /// Objects pasted at a text insertion point of another document are anchored there instead
    /// of placed on the page, and they bring their swatches too.
    #[test]
    fn objects_pasted_into_text_of_another_document_bring_their_swatches() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("swatch.create", &json!({"name": "Brand", "color": "#e05010"})).unwrap();
        let rect = s.execute("frame.create", &json!({"rect": [72, 72, 100, 100]})).unwrap()["id"].as_u64().unwrap();
        s.execute("object.fill", &json!({"ids": [rect], "swatch": "Brand"})).unwrap();
        s.execute("selection.set", &json!({"ids": [rect]})).unwrap();
        s.execute("edit.copy", &json!({})).unwrap();

        s.execute("file.new", &json!({})).unwrap();
        let sid =
            s.execute("frame.create", &json!({"rect": [72, 72, 400, 200], "content": "text", "text": "ab"})).unwrap()["story"].as_u64().unwrap();
        s.execute("text.select", &json!({"story": sid, "anchor": 1, "focus": 1})).unwrap();
        let before = names(&s);
        let r = s.execute("edit.paste", &json!({})).unwrap();
        assert_eq!(r["anchored"], 1, "{r}");
        let added: Vec<String> = names(&s).into_iter().filter(|n| !before.contains(n)).collect();
        assert_eq!(added, ["Brand"]);
    }

    /// The same for copied text: pasted into another document's text, it brings the swatches it names, with the base of a tint, and a name the
    /// other document has keeps its own colour. Without them the text drew invisible.
    #[test]
    fn text_pasted_into_another_document_brings_the_swatches_it_names() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        for (name, color) in [("Leaf", "#2a9d3a"), ("Shared", "#ff0000"), ("Unused", "#123456"), ("Deep Blue", "#102080")] {
            s.execute("swatch.create", &json!({"name": name, "color": color})).unwrap();
        }
        s.edit(|d, _| {
            d.swatches.push(Swatch {
                name: "Deep Blue 40%".into(),
                value: SwatchValue::Tint { base: "Deep Blue".into(), tint: 0.4 },
                locked: false,
                named: true,
                hidden: false,
            });
            Ok(())
        })
        .unwrap();
        let sid = s.execute("frame.create", &json!({"rect": [72, 72, 400, 200], "content": "text", "text": "one two three"})).unwrap()["story"]
            .as_u64()
            .unwrap();
        for (range, swatch) in [([0, 3], "Leaf"), ([4, 7], "Deep Blue 40%"), ([8, 13], "Shared")] {
            s.execute("text.select", &json!({"story": sid, "anchor": range[0], "focus": range[1]})).unwrap();
            s.execute("type.char", &json!({"attrs": {"fill": swatch}})).unwrap();
        }
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 13})).unwrap();
        let copied = s.execute("edit.copy", &json!({})).unwrap();

        s.execute("file.new", &json!({})).unwrap();
        s.execute("swatch.create", &json!({"name": "Shared", "color": "#0000ff"})).unwrap();
        let before = names(&s);
        {
            let to =
                s.execute("frame.create", &json!({"rect": [72, 72, 400, 200], "content": "text", "text": ""})).unwrap()["story"].as_u64().unwrap();
            s.execute("text.select", &json!({"story": to, "anchor": 0, "focus": 0})).unwrap();
            s.execute("edit.paste", &json!({"text": copied["text"]})).unwrap();
        }
        let d = &s.doc().unwrap().doc;
        let added: Vec<String> = names(&s).into_iter().filter(|n| !before.contains(n)).collect();
        assert_eq!(added, ["Leaf", "Deep Blue", "Deep Blue 40%"]);
        assert_eq!(d.resolve_color("Shared", 1.0), Some(Color::rgb(0.0, 0.0, 1.0)), "a name this document has keeps its colour");
        assert!(d.stories.values().any(|st| st.chars.iter().any(|r| r.format.over.fill.as_deref() == Some("Deep Blue 40%"))));
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(names(&s), before, "undo takes them away");
    }

    /// A bevel's highlight and shadow name swatches too: pasted into another document they come
    /// along, and renaming one renames it there, as for the other effects.
    #[test]
    fn a_bevels_highlight_and_shadow_swatches_come_along_and_follow_a_rename() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("swatch.create", &json!({"name": "Glint", "color": "#f0e070"})).unwrap();
        s.execute("swatch.create", &json!({"name": "Shade", "color": "#302010"})).unwrap();
        let rect = s.execute("frame.create", &json!({"rect": [72, 72, 200, 200]})).unwrap()["id"].as_u64().unwrap();
        s.edit(|d, _| {
            let b = &mut d.item_mut(ItemId(rect)).unwrap().effects.bevel;
            b.highlight = "Glint".into();
            b.shadow = "Shade".into();
            Ok(())
        })
        .unwrap();
        s.execute("swatch.options", &json!({"name": "Glint", "to": "Highlight"})).unwrap();
        let b = &s.doc().unwrap().doc.item(ItemId(rect)).unwrap().effects.bevel;
        assert_eq!((b.highlight.as_str(), b.shadow.as_str()), ("Highlight", "Shade"), "the rename reaches the bevel");
        s.execute("selection.set", &json!({"ids": [rect]})).unwrap();
        s.execute("edit.copy", &json!({})).unwrap();

        s.execute("file.new", &json!({})).unwrap();
        let before = names(&s);
        s.execute("edit.paste", &json!({})).unwrap();
        let added: Vec<String> = names(&s).into_iter().filter(|n| !before.contains(n)).collect();
        assert_eq!(added, ["Highlight", "Shade"]);
    }

    /// Paste brings text swatches along through nested groups and refuses to paste beyond
    /// the existing nesting guard without changing the destination swatches.
    #[test]
    fn nested_frames_bring_their_text_swatches_down_to_the_walks_depth() {
        for (depth, comes) in [(5usize, true), (70, false)] {
            let mut s = Session::new();
            s.execute("file.new", &json!({})).unwrap();
            s.execute("swatch.create", &json!({"name": "Text Green", "color": "#108040"})).unwrap();
            let r = s.execute("frame.create", &json!({"rect": [72, 72, 300, 200], "content": "text", "text": "Hello"})).unwrap();
            let (frame, sid) = (r["id"].as_u64().unwrap(), r["story"].as_u64().unwrap());
            s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 5})).unwrap();
            s.execute("type.char", &json!({"attrs": {"fill": "Text Green"}})).unwrap();
            // The frame inside `depth` groups, each the only member of the next.
            let top = s
                .edit(|d, _| {
                    let sp = std::sync::Arc::make_mut(&mut d.spreads[0]);
                    let at = sp.items.iter().position(|i| i.id == ItemId(frame)).unwrap();
                    let mut inner = (*sp.items.remove(at)).clone();
                    for _ in 0..depth {
                        let mut group = inner.clone();
                        group.id = ItemId(d.alloc());
                        group.content = pagenor_doc::Content::Group { items: vec![std::sync::Arc::new(inner)] };
                        inner = group;
                    }
                    let top = inner.id.0;
                    std::sync::Arc::make_mut(&mut d.spreads[0]).items.push(std::sync::Arc::new(inner));
                    Ok(top)
                })
                .unwrap();
            s.execute("selection.set", &json!({"ids": [top]})).unwrap();
            s.execute("edit.copy", &json!({})).unwrap();
            s.execute("file.new", &json!({})).unwrap();
            let before = names(&s);
            let paste = s.execute("edit.paste", &json!({}));
            if !comes {
                let err = paste.expect_err("paste must refuse nesting beyond its limit");
                assert!(err.to_string().contains("too deeply to copy"), "{err}");
                assert_eq!(names(&s), before, "refused paste must not add swatches");
                continue;
            }
            paste.unwrap();
            let added: Vec<String> = names(&s).into_iter().filter(|n| !before.contains(n)).collect();
            assert!(added.iter().any(|name| name == "Text Green"), "{depth} groups deep: {added:?}");
        }
    }

    /// A pasted frame's text brings the swatches of everything inside it: a table cell's fill and
    /// text, a footnote's text, and the text of a text frame anchored in it (aiongg's
    /// `ce4068b1`; text frames can come anchored from a file even though `anchored.insert`
    /// refuses them).
    #[test]
    fn the_texts_inside_a_pasted_frames_story_bring_their_swatches() {
        use pagenor_doc::{AnchorPosition, AnchoredObject, Content, StoryId};
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        for (name, color) in [("Cell Fill", "#e0c000"), ("Cell Text", "#c000e0"), ("Note Text", "#00a0e0"), ("Inner Text", "#e05000")] {
            s.execute("swatch.create", &json!({"name": name, "color": color})).unwrap();
        }
        let host = s.execute("frame.create", &json!({"rect": [72, 72, 400, 400], "content": "text", "text": "Host"})).unwrap();
        let (host_id, host_sid) = (host["id"].as_u64().unwrap(), host["story"].as_u64().unwrap());
        let inner = s.execute("frame.create", &json!({"rect": [450, 72, 550, 150], "content": "text", "text": "Inner"})).unwrap();
        let (inner_id, inner_sid) = (inner["id"].as_u64().unwrap(), inner["story"].as_u64().unwrap());
        s.execute("text.select", &json!({"story": inner_sid, "anchor": 0, "focus": 5})).unwrap();
        s.execute("type.char", &json!({"attrs": {"fill": "Inner Text"}})).unwrap();
        s.edit(|d, _| {
            // The inner frame anchored at the start of the host's text.
            let sp = std::sync::Arc::make_mut(&mut d.spreads[0]);
            let at = sp.items.iter().position(|i| i.id == ItemId(inner_id)).unwrap();
            let item = (*sp.items.remove(at)).clone();
            assert!(matches!(item.content, Content::Text(_)));
            let st = d.story_mut(StoryId(host_sid)).unwrap();
            st.insert_object(0, AnchoredObject::new(item, AnchorPosition::Inline { y_offset: 0.0 }));
            // A one-cell table: a filled cell with coloured text.
            let mut t = pagenor_doc::Table::new(9001, 1, 1, 0, 0, 100.0);
            t.cells[0] = pagenor_doc::Cell::with_text("cell", pagenor_doc::ParaFormat::default());
            t.cells[0].fill = "Cell Fill".into();
            let n = t.cells[0].text.len();
            t.cells[0].text.format_chars(0..n, |f| f.over.fill = Some("Cell Text".into()));
            let end = st.len();
            st.insert_table(end, t);
            // A footnote whose text is coloured.
            let end = st.len();
            let id = st.insert_note(end, "note", pagenor_doc::ParaFormat::default()).unwrap();
            let note = std::sync::Arc::make_mut(st.notes.iter_mut().find(|n| n.id == id).unwrap());
            let n = note.text.len();
            note.text.format_chars(0..n, |f| f.over.fill = Some("Note Text".into()));
            Ok(())
        })
        .unwrap();
        // From the whole document, as placing one of its pages or a snippet copies: the anchored
        // frame's story is there to be read.
        let src = s.doc().unwrap().doc.clone();
        let mut dst = pagenor_doc::Document::new(&pagenor_doc::build::NewDocument::default());
        let before: Vec<String> = dst.swatches.iter().map(|w| w.name.clone()).collect();
        super::super::object::duplicate_from_across(
            &mut dst,
            &src,
            &[ItemId(host_id)],
            pagenor_doc::SpreadRef::Doc(0),
            pagenor_geom::Vec2::ZERO,
            super::super::object::CopyFrom::OtherDocument,
        )
        .unwrap();
        let mut added: Vec<String> = dst.swatches.iter().map(|w| w.name.clone()).filter(|n| !before.contains(n)).collect();
        added.sort();
        assert_eq!(added, ["Cell Fill", "Cell Text", "Inner Text", "Note Text"]);
        // The clipboard also keeps the stories of anchored frames, so all four names must arrive.
        s.execute("selection.set", &json!({"ids": [host_id]})).unwrap();
        s.execute("edit.copy", &json!({})).unwrap();
        s.execute("file.new", &json!({})).unwrap();
        let before = names(&s);
        s.execute("edit.paste", &json!({})).unwrap();
        let mut added: Vec<String> = names(&s).into_iter().filter(|n| !before.contains(n)).collect();
        added.sort();
        assert_eq!(added, ["Cell Fill", "Cell Text", "Inner Text", "Note Text"]);
    }
}
