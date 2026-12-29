//! Regression coverage for the DesignCraft fixes adopted on 28 December 2026: copies that keep
//! their links, ids and stories, and stale threads.
use std::collections::HashSet;
use std::sync::Arc;

use pagenor_doc::{AnchoredObject, Document, HyperlinkDest, HyperlinkSource, ItemId, ParaFormat, SpreadRef, StoryId};
use pagenor_engine::Session;
use serde_json::{Value, json};

fn session() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({})).unwrap();
    s
}

fn doc(s: &Session) -> Arc<Document> {
    s.doc().unwrap().doc.clone()
}

fn text_frame(s: &mut Session, text: &str) -> (ItemId, StoryId) {
    let r = s.execute("frame.create", &json!({"rect": [36, 36, 400, 400], "content": "text", "text": text, "caret": false})).unwrap();
    (ItemId(r["id"].as_u64().unwrap()), StoryId(r["story"].as_u64().unwrap()))
}

fn select_text(s: &mut Session, sid: StoryId, anchor: usize, focus: usize) {
    s.execute("text.select", &json!({"story": sid.0, "anchor": anchor, "focus": focus})).unwrap();
}

fn copy_story(s: &mut Session, sid: StoryId) -> Value {
    let len = doc(s).story(sid).unwrap().len();
    select_text(s, sid, 0, len);
    json!({"text": s.execute("edit.copy", &json!({})).unwrap()["text"]})
}

/// A document reopens as it was: nothing in it needed a repair.
fn assert_reopens(d: &Document) {
    d.check().unwrap();
    let back = pagenor_format::load(&pagenor_format::save(d).unwrap()).unwrap();
    assert_eq!(back.stories, d.stories);
    assert_eq!(back.spreads, d.spreads);
}

fn unique_ids(d: &Document) -> usize {
    let ids: Vec<ItemId> = d.anchored_items().iter().map(|(_, i)| i.id).chain(d.all_items()).collect();
    assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len(), "{ids:?}");
    ids.len()
}

/// Anchor a new text frame holding `text` at the start of story `into`, as IDML import makes them.
fn anchor_text_frame(s: &mut Session, into: StoryId, text: &str) -> (ItemId, StoryId) {
    s.edit(|d, _| {
        let layer = d.default_layer();
        let (id, sid) =
            d.add_text_frame(SpreadRef::Doc(0), pagenor_geom::Rect::new(0.0, 0.0, 80.0, 40.0), layer, text, ParaFormat::default()).unwrap();
        let (item, story) = (d.item(id).unwrap().clone(), d.stories.get(&sid).unwrap().clone());
        d.remove_item(id).unwrap();
        d.stories.insert(sid, story);
        d.story_mut(into).unwrap().insert_object(0, AnchoredObject::new(item, Default::default()));
        d.check().unwrap();
        Ok((id, sid))
    })
    .unwrap()
}

/// The text of the text frames anchored in the story of `host`, and in theirs.
fn anchored_texts(d: &Document, host: ItemId) -> Vec<String> {
    let mut out = Vec::new();
    let mut todo = vec![d.item(host).unwrap().text_frame().unwrap().story];
    while let Some(sid) = todo.pop() {
        for o in &d.story(sid).unwrap().objects {
            if let Some(tf) = o.item.text_frame() {
                out.push(d.story(tf.story).unwrap().text.chars().filter(|c| !('\u{E000}'..='\u{E1FF}').contains(c)).collect());
                todo.push(tf.story);
            }
        }
    }
    out
}

// #4895
#[test]
fn duplicated_and_pasted_objects_keep_their_hyperlinks() {
    let mut s = session();
    let r = s.execute("frame.create", &json!({"rect": [36, 36, 100, 100]})).unwrap()["id"].as_u64().unwrap();
    let (f, sid) = text_frame(&mut s, "See the site");
    s.execute("hyperlink.create", &json!({"ids": [r], "url": "https://example.com/a"})).unwrap();
    s.execute("hyperlink.create", &json!({"ids": [r], "page": 1})).unwrap();
    select_text(&mut s, sid, 8, 12);
    s.execute("hyperlink.create", &json!({"url": "https://example.com/b"})).unwrap();
    let before = doc(&s);
    s.execute("selection.set", &json!({"ids": [r, f.0]})).unwrap();
    s.execute("edit.duplicate", &json!({})).unwrap();
    let d = doc(&s);
    assert_eq!(d.hyperlinks.len(), 6);
    assert_eq!(d.hyperlinks[..3], before.hyperlinks[..], "the originals are unchanged");
    let ids: HashSet<u64> = d.hyperlinks.iter().map(|h| h.id).collect();
    assert_eq!(ids.len(), 6);
    let on_copy = |s: &Session, new: &[u64]| {
        let d = doc(s);
        let (item, frame) = (ItemId(new[0]), ItemId(new[1]));
        let story = d.item(frame).unwrap().text_frame().unwrap().story;
        let text: Vec<_> = d.hyperlinks.iter().filter(|h| h.source == HyperlinkSource::Text { story, start: 8, end: 12 }).collect();
        assert_eq!(text.len(), 1);
        d.hyperlinks.iter().filter(|h| h.source == HyperlinkSource::Item { id: item }).map(|h| h.dest.clone()).collect::<Vec<_>>()
    };
    let new: Vec<u64> = s.doc().unwrap().selection.items.iter().map(|i| i.0).collect();
    let url = HyperlinkDest::Url("https://example.com/a".into());
    assert_eq!(on_copy(&s, &new), [url.clone(), HyperlinkDest::Page(0)]);
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(doc(&s), before);
    // Pasted here and into another document, where a page number would mean another page.
    s.execute("selection.set", &json!({"ids": [r, f.0]})).unwrap();
    s.execute("edit.copy", &json!({})).unwrap();
    for (other, expected) in [(false, vec![url.clone(), HyperlinkDest::Page(0)]), (true, vec![url])] {
        if other {
            s.execute("file.new", &json!({})).unwrap();
        }
        let r = s.execute("edit.paste", &json!({})).unwrap();
        let new: Vec<u64> = r["ids"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect();
        assert_eq!(on_copy(&s, &new), expected, "another document: {other}");
    }
}

// #5086
#[test]
fn copied_text_keeps_the_part_of_its_hyperlinks_that_was_copied() {
    let mut s = session();
    let (_, sid) = text_frame(&mut s, "Read the manual now");
    select_text(&mut s, sid, 5, 15);
    s.execute("hyperlink.create", &json!({"url": "https://example.com"})).unwrap();
    select_text(&mut s, sid, 9, 19);
    let text = s.execute("edit.copy", &json!({})).unwrap()["text"].clone();
    for other in [false, true] {
        if other {
            s.execute("file.new", &json!({})).unwrap();
        }
        let (_, to) = text_frame(&mut s, "xy");
        select_text(&mut s, to, 1, 1);
        s.execute("edit.paste", &json!({"text": text})).unwrap();
        let d = doc(&s);
        assert_eq!(d.story(to).unwrap().text, "xmanual nowy");
        let h = d.hyperlinks.last().unwrap();
        assert_eq!(h.source, HyperlinkSource::Text { story: to, start: 1, end: 7 }, "`manual`");
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(doc(&s).hyperlinks.len(), usize::from(!other));
    }
}

// #2295
#[test]
fn text_with_an_anchored_object_pasted_twice_keeps_ids_unique() {
    let mut s = session();
    let (_, sid) = text_frame(&mut s, "Before after.");
    let b = s.execute("frame.create", &json!({"rect": [450, 450, 474, 490]})).unwrap()["id"].clone();
    s.execute("anchored.insert", &json!({"ids": [b], "story": sid.0, "pos": 7})).unwrap();
    let text = copy_story(&mut s, sid);
    let before = unique_ids(&doc(&s));
    for _ in 0..2 {
        let end = doc(&s).story(sid).unwrap().len();
        select_text(&mut s, sid, end, end);
        s.execute("edit.paste", &text).unwrap();
    }
    let d = doc(&s);
    assert_eq!(d.story(sid).unwrap().objects.len(), 3);
    assert_eq!(unique_ids(&d), before + 2);
    assert_reopens(&d);
}

// #2348, #1161
#[test]
fn anchored_text_frames_keep_their_text_through_copies() {
    let mut s = session();
    let (host, sid) = text_frame(&mut s, "Host");
    let (_, inner) = anchor_text_frame(&mut s, sid, "Inner");
    anchor_text_frame(&mut s, inner, "Deepest");
    let expected = ["Inner", "Deepest"];
    assert_eq!(anchored_texts(&doc(&s), host), expected);
    // As an object, here and in another document.
    s.execute("selection.set", &json!({"ids": [host.0]})).unwrap();
    s.execute("edit.copy", &json!({})).unwrap();
    for other in [false, true] {
        if other {
            s.execute("file.new", &json!({})).unwrap();
        }
        let new = ItemId(s.execute("edit.paste", &json!({})).unwrap()["ids"][0].as_u64().unwrap());
        assert_eq!(anchored_texts(&doc(&s), new), expected, "another document: {other}");
        unique_ids(&doc(&s));
        assert_reopens(&doc(&s));
    }
}

#[test]
fn copied_text_brings_its_anchored_text_frames_along() {
    let mut s = session();
    let (_, sid) = text_frame(&mut s, "Host");
    let (_, inner) = anchor_text_frame(&mut s, sid, "Inner");
    anchor_text_frame(&mut s, inner, "Deepest");
    let text = copy_story(&mut s, sid);
    for other in [false, true] {
        if other {
            s.execute("file.new", &json!({})).unwrap();
        }
        let (frame, to) = text_frame(&mut s, "To ");
        select_text(&mut s, to, 3, 3);
        s.execute("edit.paste", &text).unwrap();
        assert_eq!(anchored_texts(&doc(&s), frame), ["Inner", "Deepest"], "another document: {other}");
        unique_ids(&doc(&s));
        assert_reopens(&doc(&s));
    }
}

// #1161
#[test]
fn deleting_and_releasing_anchored_text_frames_leave_no_stale_threads() {
    let mut s = session();
    let (_, sid) = text_frame(&mut s, "Host");
    let (_, inner) = anchor_text_frame(&mut s, sid, "Inner");
    let (_, deepest) = anchor_text_frame(&mut s, inner, "Deepest");
    let before = doc(&s);
    // Deleted, typed over, cut and pasted over with the text it is anchored in.
    let text = copy_story(&mut s, sid);
    for (command, params) in [("text.delete", json!({})), ("text.insert", json!({"text": "New"})), ("edit.cut", json!({}))] {
        let len = doc(&s).story(sid).unwrap().len();
        select_text(&mut s, sid, 0, len);
        s.execute(command, &params).unwrap();
        let d = doc(&s);
        assert!(d.story(inner).is_none() && d.story(deepest).is_none(), "{command}");
        assert_reopens(&d);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(doc(&s), before, "{command} is one undo step");
    }
    let len = before.story(sid).unwrap().len();
    select_text(&mut s, sid, 0, len);
    s.execute("edit.paste", &text).unwrap();
    assert_eq!(doc(&s).stories.len(), 3);
    assert_reopens(&doc(&s));
    s.execute("edit.undo", &json!({})).unwrap();
    // Released: the frame keeps its story, under its new id.
    let id = ItemId(s.execute("anchored.release", &json!({"story": sid.0, "index": 0})).unwrap()["id"].as_u64().unwrap());
    let d = doc(&s);
    assert_eq!(d.item(id).unwrap().text_frame().unwrap().story, inner);
    assert_eq!(d.story(inner).unwrap().frames, [id]);
    assert_reopens(&d);
}

// #5048
#[test]
fn a_frame_given_other_contents_leaves_its_thread() {
    let png = pagenor_render::Rendered { width: 4, height: 4, pixels: vec![200u8; 64] }.to_png();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("p.png");
    std::fs::write(&path, png).unwrap();
    let mut s = session();
    let (a, sid) = text_frame(&mut s, "Threaded text");
    s.execute("text.thread", &json!({"from": a.0, "rect": [36, 420, 400, 700]})).unwrap();
    let b = doc(&s).story(sid).unwrap().frames[1];
    let before = doc(&s);
    assert_eq!(before.story(sid).unwrap().frames, [a, b]);
    for (command, params) in [("file.place", json!({"path": path, "frame": b.0})), ("object.content", json!({"ids": [b.0], "type": "graphic"}))] {
        s.execute(command, &params).unwrap();
        let d = doc(&s);
        assert_eq!(d.story(sid).unwrap().frames, [a], "{command}");
        assert_eq!(d.story(sid).unwrap().text, "Threaded text");
        assert_reopens(&d);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(doc(&s), before);
    }
    // The only frame of a story takes the story with it.
    s.execute("file.place", &json!({"path": path, "frame": b.0})).unwrap();
    s.execute("file.place", &json!({"path": path, "frame": a.0})).unwrap();
    assert!(doc(&s).stories.is_empty());
    assert_reopens(&doc(&s));
}

// #4630
#[test]
fn a_live_caption_follows_a_source_anchored_in_text() {
    let mut s = session();
    let a = s.execute("frame.create", &json!({"rect": [300, 300, 360, 360]})).unwrap()["id"].as_u64().unwrap();
    s.execute("object.altText", &json!({"text": "First", "ids": [a]})).unwrap();
    let r = s.execute("object.caption", &json!({"ids": [a], "text": "Photo: {altText}", "live": true})).unwrap();
    let caption = doc(&s).item(ItemId(r["ids"][0].as_u64().unwrap())).unwrap().text_frame().unwrap().story;
    let (_, sid) = text_frame(&mut s, "Host");
    s.execute("anchored.insert", &json!({"ids": [a], "story": sid.0, "pos": 0})).unwrap();
    s.edit(|d, _| {
        Arc::make_mut(&mut d.story_mut(sid).unwrap().objects[0]).item.alt_text = "Second".into();
        Ok(())
    })
    .unwrap();
    // Any undoable command brings live captions up to date.
    s.execute("frame.create", &json!({"rect": [0, 0, 10, 10]})).unwrap();
    assert_eq!(doc(&s).story(caption).unwrap().text, "Photo: Second");
}
