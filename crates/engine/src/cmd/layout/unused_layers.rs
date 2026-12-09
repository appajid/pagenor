//! Layer use includes groups, inactive states and stories nested in notes/cells.
use pagenor_doc::{Document, Item, LayerId, Story};
use std::collections::HashSet;

pub(super) fn used(doc: &Document) -> HashSet<LayerId> {
    let mut layers = HashSet::new();
    let mut items: Vec<&Item> = doc.spreads.iter().chain(&doc.parents).flat_map(|sp| sp.items.iter().map(AsRef::as_ref)).collect();
    let mut stories: Vec<&Story> = doc.stories.values().map(AsRef::as_ref).collect();
    let mut seen = HashSet::new();
    while let Some(story) = stories.pop() {
        if !seen.insert(story as *const Story) {
            continue;
        }
        items.extend(story.objects.iter().map(|object| &object.item));
        stories.extend(story.notes.iter().chain(&story.endnotes).map(|note| &note.text));
        stories.extend(story.tables.values().flat_map(|table| table.cells.iter().map(|cell| &cell.text)));
    }
    while let Some(item) = items.pop() {
        layers.insert(item.layer);
        // children(), unlike shown_children(), includes every object state.
        items.extend(item.children().iter().map(AsRef::as_ref));
    }
    layers
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::Session;
    use pagenor_doc::{AnchorPosition, AnchoredObject, Content, ItemId, ParaFormat, Shape, SpreadRef, Table};
    use pagenor_geom::{Rect, shapes};
    use serde_json::json;
    use std::sync::Arc;

    fn setup() -> (Session, LayerId, LayerId, LayerId) {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let base = s.doc().unwrap().doc.default_layer();
        let used = LayerId(s.execute("layer.new", &json!({"name":"Nested only"})).unwrap()["id"].as_u64().unwrap());
        let empty = LayerId(s.execute("layer.new", &json!({"name":"Unused"})).unwrap()["id"].as_u64().unwrap());
        (s, base, used, empty)
    }
    fn item(d: &mut Document, layer: LayerId) -> Item {
        Item::new(ItemId(d.alloc()), layer, Shape::Rectangle, shapes::rectangle(Rect::new(0.0, 0.0, 20.0, 20.0)))
    }

    #[test]
    fn grouped_and_inactive_state_layers_survive_delete_ungroup_native_roundtrip_and_undo() {
        let (mut s, base, nested, empty) = setup();
        let group = s
            .edit(|d, _| {
                let first = item(d, base);
                let child = item(d, nested);
                let mut group = item(d, base);
                group.shape = Shape::Group;
                group.states = vec!["Active".into(), "Inactive".into()];
                group.active_state = 0;
                group.content = Content::Group { items: vec![Arc::new(first), Arc::new(child)] };
                let id = group.id;
                d.insert_item(SpreadRef::Doc(0), group, None)?;
                Ok(id)
            })
            .unwrap();
        let before = s.doc().unwrap().doc.clone();
        let undo = s.doc().unwrap().history.undo.len();
        let result = s.execute("layer.deleteUnused", &json!({})).unwrap();
        assert_eq!(result["deleted"], 1);
        let d = &s.doc().unwrap().doc;
        assert!(d.layer(nested).is_some() && d.layer(empty).is_none());
        assert_eq!(d.item(group), before.item(group));
        assert!(d.layer(s.doc().unwrap().active_layer).is_some());
        assert_eq!(s.doc().unwrap().history.undo.len(), undo + 1);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(*s.doc().unwrap().doc, *before);
        s.execute("edit.redo", &json!({})).unwrap();
        s.doc_mut().unwrap().selection = pagenor_doc::Selection::items(vec![group]);
        s.execute("object.ungroup", &json!({"ids":[group.0]})).unwrap();
        let encoded = s.execute("file.serialize", &json!({})).unwrap();
        let mut back = Session::new();
        back.execute("file.openBytes", &json!({"base64":encoded["base64"]})).unwrap();
        back.doc().unwrap().doc.check().unwrap();
        assert!(back.doc().unwrap().doc.spreads[0].items.iter().any(|item| item.layer == nested));
    }

    #[test]
    fn layers_referenced_only_by_anchors_in_cells_and_nested_notes_are_used() {
        for place in ["body", "cell", "note", "endnote", "nested-note"] {
            let (mut s, base, nested, empty) = setup();
            s.edit(|d, _| {
                let (_, sid) = d.add_text_frame(SpreadRef::Doc(0), Rect::new(36.0, 36.0, 400.0, 500.0), base, "A", ParaFormat::default())?;
                let object = AnchoredObject::new(item(d, nested), AnchorPosition::default());
                let st = d.story_mut(sid).unwrap();
                match place {
                    "cell" => {
                        let mut table = Table::new(1, 1, 1, 0, 0, 200.0);
                        table.cells[0].text.insert_object(0, object);
                        st.insert_table(st.len(), table);
                    }
                    "note" | "nested-note" => {
                        let id = st.insert_note(st.len(), "Note", ParaFormat::default()).unwrap();
                        let mut target = &mut st.note_mut(id).unwrap().text;
                        if place == "nested-note" {
                            let next = target.insert_note(target.len(), "Inner", ParaFormat::default()).unwrap();
                            target = &mut target.note_mut(next).unwrap().text;
                        }
                        target.insert_object(target.len(), object);
                    }
                    "endnote" => {
                        let id = st.insert_endnote(st.len(), "Endnote", ParaFormat::default()).unwrap();
                        let text = &mut st.endnote_mut(id).unwrap().text;
                        text.insert_object(text.len(), object);
                    }
                    _ => st.insert_object(st.len(), object),
                }
                Ok(())
            })
            .unwrap();
            s.execute("layer.deleteUnused", &json!({})).unwrap();
            let d = &s.doc().unwrap().doc;
            assert!(d.layer(nested).is_some(), "{place}");
            assert!(d.layer(empty).is_none(), "{place}");
            d.check().unwrap();
        }
    }

    #[test]
    fn empty_document_retains_one_layer_and_a_valid_active_layer() {
        let (mut s, _, _, _) = setup();
        s.execute("layer.deleteUnused", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc.layers.len(), 1);
        assert!(s.doc().unwrap().doc.layer(s.doc().unwrap().active_layer).is_some());
    }
}
