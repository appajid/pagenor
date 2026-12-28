//! Dragged text (`text.release`): its hyperlinks, text anchors and anchored objects go with it.
use pagenor_doc::{HyperlinkSource, ItemId, StoryId};
use pagenor_geom::Point;
use serde_json::json;

use crate::Session;

fn session(text: &str) -> (Session, ItemId, StoryId) {
    let mut s = Session::new();
    s.execute("file.new", &json!({})).unwrap();
    let r = s.execute("frame.create", &json!({"rect": [36, 36, 500, 300], "content": "text", "text": text})).unwrap();
    (s, ItemId(r["id"].as_u64().unwrap()), StoryId(r["story"].as_u64().unwrap()))
}

fn select(s: &mut Session, sid: StoryId, r: std::ops::Range<usize>) {
    s.execute("text.select", &json!({"story": sid.0, "anchor": r.start, "focus": r.end})).unwrap();
}

/// Drag the text `r` to just before the glyph at byte `to`.
fn drag(s: &mut Session, fid: ItemId, sid: StoryId, r: std::ops::Range<usize>, to: usize, copy: bool) {
    select(s, sid, r.clone());
    let point = |s: &Session, byte: usize| {
        let d = &s.doc().unwrap().doc;
        let composed = s.cache.get(d, sid, None);
        let line = composed.frames.iter().flat_map(|f| &f.lines).find(|l| l.glyphs.iter().any(|g| g.byte == byte && g.len > 0)).unwrap();
        let g = line.glyphs.iter().find(|g| g.byte == byte && g.len > 0).unwrap();
        d.text_xf(d.item(fid).unwrap()) * Point::new(g.x + g.adv * 0.1, line.baseline - line.ascent * 0.5)
    };
    let (press, drop) = (point(s, r.start), point(s, to));
    let armed = s.execute("text.placeCaret", &json!({"frame": fid.0, "point": [press.x, press.y]})).unwrap();
    assert_eq!(armed["dragging"], true);
    s.execute("text.release", &json!({"frame": fid.0, "point": [drop.x, drop.y], "moved": true, "copy": copy})).unwrap();
}

/// The words the hyperlinks are on, in the order of the links.
fn linked(s: &Session, sid: StoryId) -> Vec<String> {
    let d = &s.doc().unwrap().doc;
    let text = &d.story(sid).unwrap().text;
    let on = |h: &pagenor_doc::Hyperlink| match h.source {
        HyperlinkSource::Text { story, start, end } if story == sid => text.get(start..end).unwrap().to_string(),
        _ => panic!("{h:?}"),
    };
    d.hyperlinks.iter().map(on).collect()
}

#[test]
fn hyperlinks_stay_on_their_words_when_text_is_dragged() {
    // one 0..3, two 4..7, three 8..13, four 14..18
    for (r, to, copy, text, links) in [
        // The linked word itself, back and forth.
        (4..8, 0, false, "two one three four", vec!["two", "three four"]),
        (4..8, 14, false, "one three two four", vec!["two", "three two four"]),
        // Text beside the links.
        (0..4, 8, false, "two one three four", vec!["two", "three four"]),
        // Part of a link, out of the rest of it.
        (8..14, 0, false, "three one two four", vec!["two", "four", "three "]),
        // Copied: the originals keep theirs.
        (4..8, 0, true, "two one two three four", vec!["two", "three four", "two"]),
        (8..14, 0, true, "three one two three four", vec!["two", "three four", "three "]),
    ] {
        let (mut s, fid, sid) = session("one two three four");
        for r in [4..7, 8..18] {
            select(&mut s, sid, r);
            s.execute("hyperlink.create", &json!({"url": "https://a.example"})).unwrap();
        }
        let before = s.doc().unwrap().doc.clone();
        drag(&mut s, fid, sid, r.clone(), to, copy);
        let d = s.doc().unwrap().doc.clone();
        assert_eq!(d.story(sid).unwrap().text, text, "{r:?} to {to}, copy {copy}");
        assert_eq!(linked(&s, sid), links, "{r:?} to {to}, copy {copy}");
        let ids: std::collections::HashSet<_> = d.hyperlinks.iter().map(|h| h.id).collect();
        assert_eq!(ids.len(), d.hyperlinks.len());
        d.check().unwrap();
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc, before);
    }
}

#[test]
fn a_dragged_text_anchor_keeps_its_id_and_a_copy_gets_another() {
    for copy in [false, true] {
        let (mut s, fid, sid) = session("one two three");
        select(&mut s, sid, 5..5);
        s.execute("anchor.create", &json!({"name": "Here"})).unwrap();
        let id = s.doc().unwrap().doc.story(sid).unwrap().anchors[0].id;
        let end = "two ".len() + pagenor_doc::ANCHOR_MARK.len_utf8() + 4;
        drag(&mut s, fid, sid, 4..end, 0, copy);
        let ids: Vec<u64> = s.doc().unwrap().doc.story(sid).unwrap().anchors.iter().map(|a| a.id).collect();
        if copy {
            assert!(ids.len() == 2 && ids[0] != ids[1] && ids[1] == id, "{ids:?}");
        } else {
            assert_eq!(ids, [id]);
        }
        s.doc().unwrap().doc.check().unwrap();
    }
}

#[test]
fn an_object_in_text_copied_by_dragging_gets_an_id_of_its_own() {
    for copy in [false, true] {
        let (mut s, fid, sid) = session("one two three");
        let b = s.execute("frame.create", &json!({"rect": [450, 450, 460, 460]})).unwrap()["id"].as_u64().unwrap();
        s.execute("anchored.insert", &json!({"ids": [b], "story": sid.0, "pos": 5})).unwrap();
        let end = 8 + pagenor_doc::OBJECT_MARK.len_utf8();
        drag(&mut s, fid, sid, 4..end, 0, copy);
        let d = s.doc().unwrap().doc.clone();
        let ids: Vec<ItemId> = d.story(sid).unwrap().objects.iter().map(|o| o.item.id).collect();
        if copy {
            assert!(ids.len() == 2 && ids[0] != ids[1] && ids[1] == ItemId(b), "{ids:?}");
        } else {
            assert_eq!(ids, [ItemId(b)]);
        }
        d.check().unwrap();
    }
}
