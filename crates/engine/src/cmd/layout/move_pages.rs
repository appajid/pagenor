//! Move page selections atomically; retain the legacy from/to command interface.
use super::{Result, Session, bad, ok};
use serde_json::Value;
const ID: &str = "layout.pages.move";
fn bound(key: &str, value: Option<&Value>, max: usize) -> Result<usize> {
    value
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .filter(|n| *n <= max)
        .ok_or_else(|| bad(ID, format!("`{key}` must be a whole number from 0 to {max}")))
}
pub(super) fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let n = s.doc()?.doc.page_count();
    if let Some(raw) = p.get("pages") {
        if p.get("from").is_some() {
            return Err(bad(ID, "give from or pages, not both"));
        }
        let pages = super::page_targets(ID, &s.doc()?.doc, Some(raw))?;
        if pages.is_empty() {
            return Err(bad(ID, "pages must not be empty"));
        }
        let given = ["before", "after", "to"].iter().filter(|key| p.get(**key).is_some()).count();
        if given != 1 {
            return Err(bad(ID, "give exactly one of before, after or to with pages"));
        }
        let insert_at = if p.get("before").is_some() {
            bound("before", p.get("before"), n)?
        } else if p.get("after").is_some() {
            bound("after", p.get("after"), n.saturating_sub(1))?.saturating_add(1)
        } else {
            let dest = bound("to", p.get("to"), n.saturating_sub(pages.len()))?;
            (0..n).filter(|i| pages.binary_search(i).is_err()).nth(dest).unwrap_or(n)
        };
        if let (Some(&first), Some(&last)) = (pages.first(), pages.last())
            && last.saturating_sub(first).saturating_add(1) == pages.len()
            && (first..=last.saturating_add(1)).contains(&insert_at)
        {
            return ok();
        }
        return s.edit(|doc, _| {
            doc.move_pages(&pages, insert_at)?;
            ok()
        });
    }
    if p.get("before").is_some() || p.get("after").is_some() {
        return Err(bad(ID, "before and after require pages"));
    }
    let from = bound("from", p.get("from"), n.saturating_sub(1))?;
    let to = bound("to", p.get("to"), n.saturating_sub(1))?;
    if from == to {
        return ok();
    }
    s.edit(|doc, _| {
        doc.move_page(from, to)?;
        ok()
    })
}

#[cfg(test)]
mod move_pages_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn move_pages_supports_before_after_and_to_with_single_undo_and_rejects_invalid_params() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages": 6, "facingPages": true})).unwrap();
        let initial_ids: Vec<_> = (0..6).map(|i| s.doc().unwrap().doc.page(i).unwrap().id).collect();
        let ids = |s: &Session| (0..6).map(|i| s.doc().unwrap().doc.page(i).unwrap().id).collect::<Vec<_>>();

        // `before`: move [1, 3] before 5 -> [0, 2, 4, 1, 3, 5]
        s.execute("layout.pages.move", &json!({"pages": [1, 3], "before": 5})).unwrap();
        assert_eq!(ids(&s), [initial_ids[0], initial_ids[2], initial_ids[4], initial_ids[1], initial_ids[3], initial_ids[5]]);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(ids(&s), initial_ids);
        s.execute("edit.redo", &json!({})).unwrap();
        assert_eq!(ids(&s), [initial_ids[0], initial_ids[2], initial_ids[4], initial_ids[1], initial_ids[3], initial_ids[5]]);

        // `after`: move [4, 5] after 0 -> [0, 3, 5, 2, 4, 1]
        s.execute("layout.pages.move", &json!({"pages": [4, 5], "after": 0})).unwrap();
        assert_eq!(ids(&s), [initial_ids[0], initial_ids[3], initial_ids[5], initial_ids[2], initial_ids[4], initial_ids[1]]);

        // `to`: move [0, 2] to final start index 3 -> [3, 2, 4, 0, 5, 1]
        s.execute("layout.pages.move", &json!({"pages": [0, 2], "to": 3})).unwrap();
        assert_eq!(ids(&s), [initial_ids[3], initial_ids[2], initial_ids[4], initial_ids[0], initial_ids[5], initial_ids[1]]);

        // Invalid invocations must error cleanly without mutating document or history.
        let snap = ids(&s);
        let undo_len = s.doc().unwrap().history.undo.len();
        for bad in [
            json!({"pages": [0], "from": 0, "before": 1}),
            json!({"pages": [], "before": 0}),
            json!({"pages": [0]}),
            json!({"pages": [0], "before": 1, "after": 1}),
            json!({"pages": [0], "before": 7}),
            json!({"pages": [0], "after": 6}),
            json!({"pages": [0, 2], "to": 5}),
            json!({"pages": [0], "before": -1}),
            json!({"from": 0, "to": 2, "before": 1}),
            json!({"from": 0, "to": 2, "after": 5}),
        ] {
            assert!(s.execute("layout.pages.move", &bad).is_err(), "{bad}");
            assert_eq!(ids(&s), snap, "{bad}");
            assert_eq!(s.doc().unwrap().history.undo.len(), undo_len, "{bad}");
        }
    }
}

#[cfg(test)]
mod preservation_tests {
    use super::*;
    use pagenor_doc::{ItemId, Section};
    use serde_json::json;
    fn session() -> Session {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages":6,"facingPages":true})).unwrap();
        s
    }
    #[test]
    fn page_group_ranges_use_document_order_for_every_destination() {
        let mut s = session();
        let ids: Vec<_> = s.doc().unwrap().doc.pages().map(|(_, _, p)| p.id).collect();
        s.execute(ID, &json!({"pages":"4, 2, 4","to":3})).unwrap();
        assert_eq!(s.doc().unwrap().doc.pages().map(|(_, _, p)| p.id).collect::<Vec<_>>(), [0, 2, 4, 1, 3, 5].map(|i| ids[i]));
        s.execute("edit.undo", &json!({})).unwrap();
        s.execute(ID, &json!({"pages":"6, 1","to":0})).unwrap();
        assert_eq!(s.doc().unwrap().doc.pages().map(|(_, _, p)| p.id).collect::<Vec<_>>(), [0, 5, 1, 2, 3, 4].map(|i| ids[i]));
    }
    #[test]
    fn page_group_moves_keep_source_items_text_geometry_and_undo() {
        let mut s = session();
        let mut frames = Vec::new();
        for i in 0..6 {
            let d = &s.doc().unwrap().doc;
            let (si, pi) = d.page_loc(i).unwrap();
            let x = d.spreads[si].pages[pi].x;
            let r = s
                .execute(
                    "frame.create",
                    &json!({"spread":si,"rect":[x+24.0,50.0,x+124.0,90.0],"content":"text","text":format!("Page {i} తెలుగు"),"caret":false}),
                )
                .unwrap();
            frames.push(ItemId(r["id"].as_u64().unwrap()));
        }
        let original = s.doc().unwrap().doc.clone();
        let ids: Vec<_> = original.pages().map(|(_, _, p)| p.id).collect();
        let undo = s.doc().unwrap().history.undo.len();
        s.execute(ID, &json!({"pages":[1,3],"before":5})).unwrap();
        let d = &s.doc().unwrap().doc;
        let order = [0, 2, 4, 1, 3, 5];
        for (now, old) in order.into_iter().enumerate() {
            assert_eq!(d.page(now).unwrap().id, ids[old]);
            assert_eq!(d.page_of_item(frames[old]), Some(now));
            let item = d.item(frames[old]).unwrap();
            let x = item.bounds().center().x - d.page(now).unwrap().x;
            assert!((x - 74.0).abs() < 1e-8);
            let story = item.text_frame().unwrap().story;
            assert_eq!(d.story(story).unwrap().text, format!("Page {old} తెలుగు"));
        }
        assert_eq!(s.doc().unwrap().history.undo.len(), undo + 1);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc.pages().map(|(_, _, p)| p.id).collect::<Vec<_>>(), ids);
        for (i, id) in frames.iter().enumerate() {
            assert_eq!(s.doc().unwrap().doc.page_of_item(*id), Some(i));
        }
        let redo = s.doc().unwrap().history.redo.len();
        s.execute(ID, &json!({"pages":[1,2],"before":2})).unwrap();
        assert_eq!(s.doc().unwrap().history.undo.len(), undo);
        assert_eq!(s.doc().unwrap().history.redo.len(), redo);
        s.execute("edit.redo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc.page_of_item(frames[1]), Some(3));
    }
    #[test]
    fn page_group_moves_preserve_whole_numbered_sections_and_refuse_fixed_spreads() {
        let mut s = session();
        s.edit(|d, _| {
            d.sections = vec![
                Section {
                    start: 0,
                    start_number: Some(1),
                    style: Default::default(),
                    prefix: "A-".into(),
                    marker: "First".into(),
                    include_prefix: true,
                },
                Section {
                    start: 3,
                    start_number: Some(101),
                    style: Default::default(),
                    prefix: "B-".into(),
                    marker: "Second".into(),
                    include_prefix: true,
                },
            ];
            Ok(())
        })
        .unwrap();
        s.execute(ID, &json!({"pages":[3,4,5],"before":0})).unwrap();
        let sections = &s.doc().unwrap().doc.sections;
        assert_eq!(sections.len(), 2);
        assert_eq!((sections[0].start, sections[0].prefix.as_str(), sections[0].start_number), (0, "B-", Some(101)));
        assert_eq!((sections[1].start, sections[1].prefix.as_str(), sections[1].start_number), (3, "A-", Some(1)));
        s.execute("layout.spreadShuffle", &json!({"spread":1,"allow":false})).unwrap();
        let before = s.doc().unwrap().doc.clone();
        let undo = s.doc().unwrap().history.undo.len();
        assert!(s.execute(ID, &json!({"pages":[0,2],"before":6})).is_err());
        assert_eq!(s.doc().unwrap().doc, before);
        assert_eq!(s.doc().unwrap().history.undo.len(), undo);
    }
}
