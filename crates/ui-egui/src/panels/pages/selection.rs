//! Transient, document-scoped Pages panel selection, keyed by stable page ids.
use crate::DesignApp;
use pagenor_doc::{Document, PageId};
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default)]
pub(crate) struct PageSelection {
    ids: BTreeSet<PageId>,
    anchor: Option<PageId>,
}

pub(crate) fn explicit(app: &DesignApp, doc: &Document) -> Option<Vec<usize>> {
    let uid = app.session.active()?.uid;
    let state = app.ui.page_selections.get(&uid)?;
    Some(doc.spreads.iter().flat_map(|s| &s.pages).enumerate().filter_map(|(i, p)| state.ids.contains(&p.id).then_some(i)).collect())
}

pub(crate) fn targets(app: &DesignApp, doc: &Document, clicked: usize) -> Vec<usize> {
    explicit(app, doc).filter(|pages| pages.contains(&clicked)).unwrap_or_else(|| vec![clicked])
}

pub(crate) fn command(app: &mut DesignApp, p: &Value) -> Result<Value, String> {
    let st = app.session.active().ok_or("No document is open.")?;
    let uid = st.uid;
    let doc = st.doc.clone();
    let ids: Vec<_> = doc.spreads.iter().flat_map(|s| s.pages.iter().map(|p| p.id)).collect();
    let parse_index =
        |v: &Value| v.as_u64().and_then(|n| usize::try_from(n).ok()).filter(|n| *n < ids.len()).ok_or_else(|| "No such document page.".to_string());
    let flag = |key: &str| match p.get(key) {
        None => Ok(false),
        Some(Value::Bool(v)) => Ok(*v),
        _ => Err(format!("{key} must be true or false.")),
    };
    let shift = flag("extend")?;
    let toggle = flag("toggle")?;
    let mut state = app.ui.page_selections.get(&uid).cloned().unwrap_or_else(|| {
        let anchor = (!st.editing_parents).then(|| crate::canvas::current_page(app)).flatten().and_then(|i| ids.get(i).copied());
        PageSelection { ids: anchor.into_iter().collect(), anchor }
    });
    if p.get("pages").is_some() && p.get("page").is_some() {
        return Err("Specify pages or a page, not both.".into());
    }
    if let Some(pages) = p.get("pages") {
        let pages = pages.as_array().ok_or("Pages must be an array of 0-based page indices.")?;
        let selected: Vec<_> = pages.iter().map(parse_index).collect::<Result<_, _>>()?;
        state.ids = selected.iter().filter_map(|i| ids.get(*i).copied()).collect();
        state.anchor = selected.first().and_then(|i| ids.get(*i)).copied();
    } else if let Some(page) = p.get("page") {
        let page = parse_index(page)?;
        let id = *ids.get(page).ok_or("No such document page.")?;
        if shift {
            let anchor = state.anchor.and_then(|a| ids.iter().position(|id| *id == a)).unwrap_or(page);
            if !toggle {
                state.ids.clear();
            }
            state.ids.extend(ids.iter().skip(anchor.min(page)).take(anchor.abs_diff(page).saturating_add(1)).copied());
            state.anchor = ids.get(anchor).copied();
        } else {
            if !toggle {
                state.ids.clear();
            }
            if !toggle || !state.ids.remove(&id) {
                state.ids.insert(id);
            }
            state.anchor = Some(id);
        }
    } else {
        return Ok(
            json!({"pages":explicit(app,&doc).unwrap_or_else(||if st.editing_parents {vec![]} else {vec![crate::canvas::current_page(app).unwrap_or(0)]})}),
        );
    }
    // Closed documents release their selections; edits/undo preserve stable ids in open documents.
    let open: BTreeSet<_> = app.session.documents().iter().map(|st| st.uid).collect();
    app.ui.page_selections.retain(|uid, _| open.contains(uid));
    app.ui.page_selections.insert(uid, state);
    Ok(json!({"pages":explicit(app,&doc).unwrap_or_default()}))
}

pub(super) fn prune(app: &mut DesignApp) {
    if app.ui.page_selections.is_empty() {
        return;
    }
    let documents = app.session.documents();
    app.ui.page_selections.retain(|uid, _| documents.iter().any(|st| st.uid == *uid));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Services, test_window};
    use egui::{Event, Modifiers, PointerButton, Pos2};
    use egui_kittest::{Harness, kittest::Queryable};
    fn app(pages: usize) -> DesignApp {
        let mut a = DesignApp::new(pagenor_engine::Session::new(), Services::default());
        a.run("file.new", json!({"pages":pages,"facingPages":false})).unwrap();
        a.run("window.workspace", json!({"name":"Advanced"})).unwrap();
        a.run("window.panel", json!({"panel":"pages"})).unwrap();
        a
    }
    fn open() -> Harness<'static, test_window::Window> {
        test_window::open_with_step_dt(app(6), egui::vec2(1440.0, 900.0), 1.0 / 60.0)
    }
    fn selected(h: &Harness<'static, test_window::Window>) -> Vec<usize> {
        explicit(&h.state().app, &h.state().app.session.active().unwrap().doc).unwrap_or_default()
    }
    fn click(h: &mut Harness<'static, test_window::Window>, label: &str, mods: Modifiers, button: PointerButton) {
        h.get_by_label(label).click_button_modifiers(button, mods);
        h.run_steps(4);
    }

    fn pointer(h: &mut Harness<'static, test_window::Window>, pos: Pos2, pressed: Option<bool>) {
        h.event(Event::PointerMoved(pos));
        if let Some(pressed) = pressed {
            h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        }
        h.run_steps(2);
    }
    #[test]
    fn pages_panel_click_shift_command_and_double_click_are_separate_from_navigation() {
        let mut h = open();
        let view = serde_json::to_value(h.state().app.view().unwrap()).unwrap();
        let undo = h.state().app.session.active().unwrap().history.undo.len();
        click(&mut h, "Page 3", Modifiers::NONE, PointerButton::Primary);
        assert_eq!(selected(&h), vec![2]);
        assert_eq!(serde_json::to_value(h.state().app.view().unwrap()).unwrap(), view);
        click(&mut h, "Page 5", Modifiers::SHIFT, PointerButton::Primary);
        assert_eq!(selected(&h), vec![2, 3, 4]);
        click(&mut h, "Page 1", Modifiers::COMMAND, PointerButton::Primary);
        assert_eq!(selected(&h), vec![0, 2, 3, 4]);
        click(&mut h, "Page 3", Modifiers::COMMAND, PointerButton::Primary);
        assert_eq!(selected(&h), vec![0, 3, 4]);
        assert_eq!(serde_json::to_value(h.state().app.view().unwrap()).unwrap(), view);
        assert_eq!(h.state().app.session.active().unwrap().history.undo.len(), undo);
        h.get_by_label("Page 6").scroll_to_me();
        h.run_steps(4);
        click(&mut h, "Page 6", Modifiers::NONE, PointerButton::Primary);
        assert_eq!(selected(&h), vec![5], "last thumbnail at {:?}", h.get_by_label("Page 6").rect());
        click(&mut h, "Page 6", Modifiers::NONE, PointerButton::Primary);
        assert_eq!(crate::canvas::current_page(&h.state().app), Some(5));
    }
    #[test]
    fn pages_panel_selection_uses_stable_ids_and_isolates_documents_without_dirtying_them() {
        let mut a = app(6);
        let original = a.session.active().unwrap().doc.clone();
        let undo = a.session.active().unwrap().history.undo.len();
        a.run("app.selectPages", json!({"pages":[1,3]})).unwrap();
        assert!(std::sync::Arc::ptr_eq(&original, &a.session.active().unwrap().doc));
        assert_eq!(a.session.active().unwrap().history.undo.len(), undo);
        a.run("layout.pages.insert", json!({"before":0,"count":1})).unwrap();
        assert_eq!(a.run("app.selectPages", json!({})).unwrap()["pages"], json!([2, 4]));
        a.run("edit.undo", json!({})).unwrap();
        assert_eq!(a.run("app.selectPages", json!({})).unwrap()["pages"], json!([1, 3]));
        a.run("file.new", json!({"pages":3})).unwrap();
        a.run("app.selectPages", json!({"pages":[0,2]})).unwrap();
        a.run("file.activate", json!({"index":0})).unwrap();
        assert_eq!(a.run("app.selectPages", json!({})).unwrap()["pages"], json!([1, 3]));
        a.run("file.activate", json!({"index":1})).unwrap();
        assert_eq!(a.run("app.selectPages", json!({})).unwrap()["pages"], json!([0, 2]));
        for p in [
            json!({"pages":[3]}),
            json!({"page":-1}),
            json!({"page":1.5}),
            json!({"pages":false}),
            json!({"page":0,"pages":[0]}),
            json!({"page":0,"extend":"yes"}),
        ] {
            assert!(a.run("app.selectPages", p).is_err());
            assert_eq!(a.run("app.selectPages", json!({})).unwrap()["pages"], json!([0, 2]));
        }
    }
    #[test]
    fn pages_panel_context_master_and_delete_apply_to_the_selection_with_one_undo() {
        let mut h = open();
        h.state_mut().app.run("layout.parents.new", json!({"prefix":"B","name":"Body"})).unwrap();
        h.state_mut().app.run("layout.pages.applyParent", json!({"pages":[1],"parent":"B"})).unwrap();
        h.state_mut().app.run("app.selectPages", json!({"pages":[1,2,4]})).unwrap();
        h.run_steps(4);
        click(&mut h, "Page 3", Modifiers::NONE, PointerButton::Secondary);
        h.get_by_label("Apply Master to Pages…").click();
        h.run_steps(4);
        let d = h.state().app.ui.dialog.as_ref().unwrap();
        assert_eq!(d.s("pages"), "2-3, 5");
        assert_eq!(d.s("parent"), "B");
        crate::dialogs::confirm(&mut h.state_mut().app).unwrap();
        h.run_steps(4);
        let st = h.state().app.session.active().unwrap();
        let b = st.doc.parents[1].id;
        for i in 0..6 {
            assert_eq!(st.doc.page(i).unwrap().parent == Some(b), [1, 2, 4].contains(&i));
        }
        let ids: Vec<_> = st.doc.pages().map(|(_, _, p)| p.id).collect();
        let undo = st.history.undo.len();
        h.get_by_label("Delete selected pages").click();
        h.run_steps(4);
        assert_eq!(h.state().app.session.active().unwrap().doc.page_count(), 3);
        assert_eq!(h.state().app.session.active().unwrap().doc.pages().map(|(_, _, p)| p.id).collect::<Vec<_>>(), vec![ids[0], ids[3], ids[5]]);
        assert_eq!(h.state().app.session.active().unwrap().history.undo.len(), undo + 1);
        h.state_mut().app.run("edit.undo", json!({})).unwrap();
        h.run_steps(4);
        assert_eq!(selected(&h), vec![1, 2, 4]);
    }
    #[test]
    fn pages_panel_drag_moves_the_group_to_the_requested_gap_and_undo_restores_selection() {
        let mut h = open();
        let original: Vec<_> = h.state().app.session.active().unwrap().doc.pages().map(|(_, _, p)| p.id).collect();
        h.state_mut().app.run("app.selectPages", json!({"pages":[1,2]})).unwrap();
        h.run_steps(4);
        let undo = h.state().app.session.active().unwrap().history.undo.len();
        let from = h.get_by_label("Page 2").rect().center();
        let last = h.get_by_label("Page 6").rect();
        let to = egui::pos2(last.right() + 7.0, last.center().y);
        pointer(&mut h, from, Some(true));
        pointer(&mut h, from + egui::vec2(10.0, 0.0), None);
        pointer(&mut h, to, None);
        pointer(&mut h, to, Some(false));
        h.run_steps(4);
        let actual: Vec<_> = h.state().app.session.active().unwrap().doc.pages().map(|(_, _, p)| p.id).collect();
        assert_eq!(actual, vec![original[0], original[3], original[4], original[5], original[1], original[2]]);
        assert_eq!(selected(&h), vec![4, 5]);
        assert_eq!(h.state().app.session.active().unwrap().history.undo.len(), undo + 1);
        h.state_mut().app.run("edit.undo", json!({})).unwrap();
        h.run_steps(4);
        assert_eq!(selected(&h), vec![1, 2]);
    }
    #[test]
    fn pages_panel_single_click_keeps_the_master_view_and_large_ranges_stay_compact() {
        let mut h = open();
        h.state_mut().app.run("app.editMaster", json!({"index":0})).unwrap();
        h.run_steps(4);
        let before = serde_json::to_value(h.state().app.view().unwrap()).unwrap();
        click(&mut h, "Page 4", Modifiers::NONE, PointerButton::Primary);
        assert!(h.state().app.session.active().unwrap().editing_parents);
        assert_eq!(serde_json::to_value(h.state().app.view().unwrap()).unwrap(), before);
        click(&mut h, "Page 4", Modifiers::NONE, PointerButton::Primary);
        assert!(!h.state().app.session.active().unwrap().editing_parents);
        assert_eq!(crate::canvas::current_page(&h.state().app), Some(3));
        let mut a = app(1000);
        a.run("app.selectPages", json!({"pages":(0..1000).collect::<Vec<_>>()})).unwrap();
        crate::menus::activate(&mut a, "layout.pages.applyParent", &Value::Null);
        assert_eq!(a.ui.dialog.as_ref().unwrap().s("pages"), "1-1000");
    }
    #[test]
    fn pages_panel_drop_gaps_distinguish_sides_and_stale_payloads_are_refused() {
        let r = egui::Rect::from_min_size(egui::pos2(20.0, 30.0), egui::vec2(30.0, 40.0));
        let (left, ll) = super::super::insertion_gap(3, r, r.left_center());
        let (right, rr) = super::super::insertion_gap(3, r, r.right_center());
        assert_eq!((left, right), (3, 4));
        assert!(ll.right() < r.left() && rr.left() > r.right());
        assert!(ll.height() > r.height() && rr.height() > r.height());
        let mut a = app(3);
        let uid = a.session.active().unwrap().uid;
        let ids = a.session.active().unwrap().doc.pages().take(2).map(|(_, _, p)| p.id).collect();
        let payload = super::super::PageDrag::Page { document: uid, pages: ids };
        assert_eq!(payload.indices(&a.session.active().unwrap().doc), Some(vec![0, 1]));
        a.run("layout.pages.delete", json!({"pages":[1]})).unwrap();
        assert!(payload.indices(&a.session.active().unwrap().doc).is_none());
        a.run("file.new", json!({"pages":3})).unwrap();
        assert_ne!(payload.document(), a.session.active().unwrap().uid);
    }
    #[test]
    fn pages_panel_size_copy_and_layout_delete_use_selected_sources_and_keep_undo() {
        let mut h = open();
        let original = h.state().app.session.active().unwrap().doc.clone();
        h.state_mut().app.run("app.selectPages", json!({"pages":[1,3]})).unwrap();
        h.run_steps(4);
        h.get_by_label("Edit page size").click();
        h.run_steps(4);
        h.get_by_label("A5").click();
        h.run_steps(4);
        let doc = &h.state().app.session.active().unwrap().doc;
        for n in 0..6 {
            assert_eq!((doc.page(n).unwrap().width - original.page(n).unwrap().width).abs() > 1.0, [1, 3].contains(&n));
        }
        h.state_mut().app.run("edit.undo", json!({})).unwrap();
        h.run_steps(4);
        assert_eq!(selected(&h), vec![1, 3]);
        let undo = h.state().app.session.active().unwrap().history.undo.len();
        click(&mut h, "Page 2", Modifiers::NONE, PointerButton::Secondary);
        h.get_by_label("Duplicate Spreads at End").click();
        h.run_steps(4);
        assert_eq!(h.state().app.session.active().unwrap().doc.page_count(), 8);
        assert_eq!(selected(&h), vec![1, 3]);
        assert_eq!(h.state().app.session.active().unwrap().history.undo.len(), undo + 1);
        for n in 0..6 {
            assert_eq!(h.state().app.session.active().unwrap().doc.page(n).unwrap().id, original.page(n).unwrap().id);
        }
        h.state_mut().app.run("edit.undo", json!({})).unwrap();
        h.run_steps(4);
        assert_eq!(selected(&h), vec![1, 3]);
        h.state_mut().app.run("app.deletePage", Value::Null).unwrap();
        h.run_steps(4);
        assert_eq!(h.state().app.session.active().unwrap().doc.page_count(), 4);
        let remaining: Vec<_> = h.state().app.session.active().unwrap().doc.pages().map(|(_, _, p)| p.id).collect();
        assert_eq!(remaining, [0, 2, 4, 5].map(|i| original.page(i).unwrap().id));
        h.state_mut().app.run("edit.undo", json!({})).unwrap();
        h.run_steps(4);
        assert_eq!(selected(&h), vec![1, 3]);
    }
    #[test]
    fn pages_panel_selection_survives_master_editing_and_prefills_the_chosen_master() {
        let mut h = open();
        h.state_mut().app.run("layout.parents.new", json!({"prefix":"B","name":"Chapter"})).unwrap();
        h.state_mut().app.run("app.selectPages", json!({"pages":[1,3]})).unwrap();
        h.state_mut().app.run("app.editMaster", json!({"index":1})).unwrap();
        h.run_steps(4);
        crate::menus::activate(&mut h.state_mut().app, "layout.pages.applyParent", &Value::Null);
        let d = h.state().app.ui.dialog.as_ref().unwrap();
        assert_eq!(d.s("pages"), "2, 4");
        assert_eq!(d.s("parent"), "B");
        crate::dialogs::confirm(&mut h.state_mut().app).unwrap();
        h.run_steps(4);
        assert!(h.state().app.session.active().unwrap().editing_parents);
        assert_eq!(selected(&h), vec![1, 3]);
        let doc = &h.state().app.session.active().unwrap().doc;
        let b = doc.parents[1].id;
        for i in 0..6 {
            assert_eq!(doc.page(i).unwrap().parent == Some(b), [1, 3].contains(&i));
        }
        assert_ne!(doc.settings.default_parent, Some(b));
    }
}
