//! Deleting a swatch that is in use (DesignCraft #4623).
use std::sync::Arc;

use pagenor_doc::{Document, ItemId, StoryId};
use pagenor_engine::Session;
use serde_json::json;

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

#[test]
fn deleting_a_swatch_in_use_keeps_or_replaces_its_colour() {
    let mut s = session();
    s.execute("swatch.create", &json!({"name": "Brand", "color": "#c03060"})).unwrap();
    s.execute("swatch.create", &json!({"name": "Sea", "color": "#108080"})).unwrap();
    s.execute("swatch.create", &json!({"name": "Spare", "color": "#808080"})).unwrap();
    let id = s.execute("frame.create", &json!({"rect": [36, 36, 200, 200]})).unwrap()["id"].as_u64().unwrap();
    s.execute("object.fill", &json!({"swatch": "Brand", "ids": [id]})).unwrap();
    let (_, sid) = text_frame(&mut s, "Hello");
    select_text(&mut s, sid, 0, 5);
    s.execute("type.char", &json!({"attrs": {"fill": "Brand"}})).unwrap();
    let before = doc(&s);
    let colour = before.resolve_color("Brand", 1.0).unwrap();
    let uses = |s: &Session| {
        let d = doc(s);
        (d.item(ItemId(id)).unwrap().fill.swatch.clone(), d.story(sid).unwrap().char_format_at(1).over.fill.clone().unwrap())
    };

    let r = s.execute("swatch.delete", &json!({"name": "Brand"})).unwrap();
    assert_eq!(r, json!({"deleted": "Brand", "inUse": true, "kept": true}));
    let d = doc(&s);
    assert!(d.swatch("Brand").unwrap().hidden, "out of the Swatches panel");
    assert_eq!((uses(&s), d.resolve_color("Brand", 1.0)), (("Brand".into(), "Brand".into()), Some(colour)));
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(doc(&s), before);

    s.execute("swatch.delete", &json!({"name": "Brand", "replaceWith": "Sea"})).unwrap();
    assert!(doc(&s).swatch("Brand").is_none() && !doc(&s).swatch_in_use("Brand"));
    assert_eq!(uses(&s), ("Sea".into(), "Sea".into()));
    s.execute("edit.undo", &json!({})).unwrap();

    let r = s.execute("swatch.delete", &json!({"name": "Spare"})).unwrap();
    assert_eq!(r, json!({"deleted": "Spare", "inUse": false, "kept": false}));
    assert!(doc(&s).swatch("Spare").is_none());
    let before = doc(&s);
    for params in [
        json!({"name": "Brand", "replaceWith": "Brand"}),
        json!({"name": "Brand", "replaceWith": "Missing"}),
        json!({"name": "[Black]"}),
        json!({"name": "Missing"}),
    ] {
        assert!(s.execute("swatch.delete", &params).is_err(), "{params}");
        assert_eq!(doc(&s), before);
    }
}
