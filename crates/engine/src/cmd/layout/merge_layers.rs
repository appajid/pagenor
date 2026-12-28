//! Merge Layers: every object of the removed layers moves, wherever it is held.
use std::sync::Arc;

use pagenor_doc::{Document, Item, LayerId, Story};

fn item_uses(it: &Item, gone: &[LayerId]) -> bool {
    let mut found = false;
    it.walk(&mut |i| found |= gone.contains(&i.layer));
    found
}

fn story_uses(st: &Story, gone: &[LayerId]) -> bool {
    st.objects.iter().any(|o| item_uses(&o.item, gone))
        || st.tables.values().any(|t| t.cells.iter().any(|c| story_uses(&c.text, gone)))
        || st.notes.iter().chain(&st.endnotes).any(|n| story_uses(&n.text, gone))
}

fn reassign_item(it: &mut Item, gone: &[LayerId], into: LayerId) {
    if gone.contains(&it.layer) {
        it.layer = into;
    }
    for child in it.children_mut().into_iter().flatten() {
        if item_uses(child, gone) {
            reassign_item(Arc::make_mut(child), gone, into);
        }
    }
}

fn reassign_story(st: &mut Story, gone: &[LayerId], into: LayerId) {
    for object in &mut st.objects {
        if item_uses(&object.item, gone) {
            reassign_item(&mut Arc::make_mut(object).item, gone, into);
        }
    }
    for table in st.tables.values_mut() {
        if table.cells.iter().any(|c| story_uses(&c.text, gone)) {
            for cell in &mut Arc::make_mut(table).cells {
                reassign_story(&mut cell.text, gone, into);
            }
        }
    }
    for note in st.notes.iter_mut().chain(st.endnotes.iter_mut()) {
        if story_uses(&note.text, gone) {
            reassign_story(&mut Arc::make_mut(note).text, gone, into);
        }
    }
}

/// Move every object on a layer in `gone` to `into`: group members, inactive states, content
/// pasted into frames and objects anchored in text, cells and notes included. What holds no such
/// object stays shared with the undo history.
pub(super) fn reassign(d: &mut Document, gone: &[LayerId], into: LayerId) {
    for sp in d.spreads.iter_mut().chain(d.parents.iter_mut()) {
        if sp.items.iter().any(|i| item_uses(i, gone)) {
            for it in &mut Arc::make_mut(sp).items {
                if item_uses(it, gone) {
                    reassign_item(Arc::make_mut(it), gone, into);
                }
            }
        }
    }
    for st in d.stories.values_mut() {
        if story_uses(st, gone) {
            reassign_story(Arc::make_mut(st), gone, into);
        }
    }
}
