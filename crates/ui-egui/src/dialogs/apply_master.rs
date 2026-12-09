//! Apply a master to explicit document pages without changing future-page defaults.
use super::Dialog;
use crate::DesignApp;
use serde_json::{Value, json};

pub(crate) fn dialog(app: &DesignApp, fields: Value) -> Dialog {
    let page = crate::canvas::current_page(app).unwrap_or(0);
    let targets = app
        .session
        .active()
        .and_then(|st| crate::panels::pages::selected_pages(app, &st.doc))
        .filter(|pages| !pages.is_empty())
        .unwrap_or_else(|| vec![page]);
    let page = targets.first().copied().unwrap_or(page);
    let parent = app
        .session
        .active()
        .and_then(|st| {
            let selected = crate::canvas::current_master_page(app).and_then(|(index, _)| st.doc.parents.get(index).map(|sp| sp.id));
            selected
                .or_else(|| st.doc.page(page).and_then(|p| p.parent))
                .and_then(|id| st.doc.parents.iter().find(|sp| sp.id == id))
                .and_then(|sp| sp.parent.as_ref().map(|p| p.prefix.clone()))
        })
        .unwrap_or_default();
    let mut d = Dialog::new("applyMaster", json!({"parent":parent,"pages":page_ranges(&targets)}));
    if let Some(fields) = fields.as_object() {
        for key in ["parent", "pages"] {
            if let Some(value) = fields.get(key) {
                d.fields.insert(key.into(), value.clone());
            }
        }
    }
    d.fields.insert("documentUid".into(), json!(app.session.active().map(|st| st.uid)));
    d
}

pub(crate) fn open(app: &mut DesignApp, pages: &[usize]) {
    if app.session.active().is_none() {
        return;
    }
    let selected = app.session.active().and_then(|st| crate::panels::pages::selected_pages(app, &st.doc)).unwrap_or_default();
    let pages = if pages.is_empty() { selected.as_slice() } else { pages };
    let mut fields = if pages.is_empty() { Value::Null } else { json!({"pages":page_ranges(pages)}) };
    if let Some(st) = app.session.active().filter(|st| !st.editing_parents)
        && let Some(&first) = pages.first()
    {
        let parent = st
            .doc
            .page(first)
            .and_then(|p| p.parent)
            .and_then(|id| st.doc.parents.iter().find(|p| p.id == id))
            .and_then(|p| p.parent.as_ref())
            .map(|p| p.prefix.clone())
            .unwrap_or_default();
        fields["parent"] = json!(parent);
    }
    let d = dialog(app, fields);
    super::cancel(app);
    app.ui.dialog = Some(d);
}

pub(super) fn page_ranges(pages: &[usize]) -> String {
    let mut pages = pages.to_vec();
    pages.sort_unstable();
    pages.dedup();
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for page in pages {
        if let Some(last) = ranges.last_mut().filter(|last| last.1.saturating_add(1) == page) {
            last.1 = page;
        } else {
            ranges.push((page, page));
        }
    }
    ranges
        .into_iter()
        .map(|(a, b)| if a == b { a.saturating_add(1).to_string() } else { format!("{}-{}", a.saturating_add(1), b.saturating_add(1)) })
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn form(app: &DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let Some(st) = app.session.active() else { return };
    let old = (d.fields.get("parent").cloned(), d.fields.get("pages").cloned());
    egui::Grid::new("apply_master").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
        let master_label = ui.label("Master:");
        let mut parent = d.fields.get("parent").and_then(Value::as_str).unwrap_or_default().to_owned();
        let label = st
            .doc
            .parents
            .iter()
            .filter_map(|sp| sp.parent.as_ref())
            .find(|p| p.prefix == parent)
            .map(|p| p.label())
            .unwrap_or_else(|| "[None]".into());
        let mut changed = false;
        let output = egui::ComboBox::from_id_salt("apply_master_parent")
            .selected_text(label)
            .width(260.0)
            .wrap_mode(egui::TextWrapMode::Truncate)
            .show_ui(ui, |ui| {
                changed |= ui.selectable_value(&mut parent, String::new(), "[None]").changed();
                for p in st.doc.parents.iter().filter_map(|sp| sp.parent.as_ref()) {
                    changed |= ui.selectable_value(&mut parent, p.prefix.clone(), p.label()).changed();
                }
            });
        let _ = output.response.labelled_by(master_label.id);
        // Do not coerce malformed control-channel values into a valid selection merely by rendering.
        if changed {
            d.fields.insert("parent".into(), json!(parent));
        }
        ui.end_row();
        let label = ui.label("Pages:");
        super::text_field_with_label(ui, d, "pages", 260.0, Some(label.id));
        ui.end_row();
    });
    ui.label(format!("Page positions: 1–{}. Use hyphens for ranges, commas between ranges, or all.", st.doc.page_count()));
    if old != (d.fields.get("parent").cloned(), d.fields.get("pages").cloned()) {
        d.fields.remove("status");
    }
    if let Some(status) = d.fields.get("status").and_then(Value::as_str) {
        ui.label(status);
    }
}

pub(super) fn confirm(app: &mut DesignApp, d: &Dialog) -> Result<Value, String> {
    let result = (|| {
        let st = app.session.active().ok_or("No document is open.")?;
        if d.fields.get("documentUid").and_then(Value::as_u64) != Some(st.uid) {
            return Err("The original document is no longer active. Return to it or reopen Apply Master to Pages.".into());
        }
        let parent = match d.fields.get("parent") {
            Some(Value::String(p)) if p.is_empty() => Value::Null,
            Some(Value::String(_)) | Some(Value::Null) => d.fields.get("parent").cloned().unwrap_or(Value::Null),
            _ => return Err("Choose a master or [None].".into()),
        };
        let pages = d.fields.get("pages").filter(|p| p.is_string()).ok_or("Enter a page range, such as 1-5, 8, or all.")?;
        app.run("layout.pages.applyParent", json!({"parent":parent,"pages":pages}))
    })();
    if let Err(error) = &result {
        let mut d = d.clone();
        d.fields.insert("status".into(), json!(error));
        app.ui.dialog = Some(d);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app() -> DesignApp {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"pages":6,"facingPages":true})).unwrap();
        app.run("layout.parents.new", json!({"prefix":"B","name":"Body"})).unwrap();
        app
    }
    #[test]
    fn apply_master_dialog_refusals_keep_drafts_and_document_identity() {
        let mut app = app();
        let first = app.session.active().unwrap().uid;
        crate::menus::activate(&mut app, "layout.pages.applyParent", &Value::Null);
        let d = app.ui.dialog.as_mut().unwrap();
        assert_eq!(d.id, "applyMaster");
        assert_eq!(d.fields["documentUid"], first);
        d.fields.insert("pages".into(), json!("1,,3"));
        d.fields.insert("parent".into(), json!("B"));
        let before = app.session.active().unwrap().doc.clone();
        let undo = app.session.active().unwrap().history.undo.len();
        assert!(crate::dialogs::confirm(&mut app).is_err());
        let d = app.ui.dialog.as_ref().unwrap();
        assert_eq!(d.s("pages"), "1,,3");
        assert!(!d.s("status").is_empty());
        assert_eq!(serde_json::to_value(&*app.session.active().unwrap().doc).unwrap(), serde_json::to_value(&*before).unwrap());
        app.ui.dialog.as_mut().unwrap().fields.insert("pages".into(), json!("2-4"));
        app.run("file.new", json!({"pages":2})).unwrap();
        let other = app.session.active().unwrap().doc.clone();
        assert!(crate::dialogs::confirm(&mut app).is_err());
        assert_eq!(app.ui.dialog.as_ref().unwrap().s("pages"), "2-4");
        assert_eq!(serde_json::to_value(&*app.session.active().unwrap().doc).unwrap(), serde_json::to_value(&*other).unwrap());
        app.run("file.activate", json!({"index":0})).unwrap();
        crate::dialogs::confirm(&mut app).unwrap();
        assert!(app.ui.dialog.is_none());
        let st = app.session.active().unwrap();
        let b = st.doc.parents[1].id;
        for i in 1..4 {
            assert_eq!(st.doc.page(i).unwrap().parent, Some(b));
        }
        assert_eq!(st.history.undo.len(), undo + 1);
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(serde_json::to_value(&*app.session.active().unwrap().doc).unwrap(), serde_json::to_value(&*before).unwrap());
    }
    #[test]
    fn apply_master_context_targets_and_cancel_are_read_only() {
        let mut app = app();
        let before = app.session.active().unwrap().doc.clone();
        open(&mut app, &[1, 3, 5]);
        let d = app.ui.dialog.as_ref().unwrap();
        assert_eq!(d.s("pages"), "2, 4, 6");
        crate::dialogs::cancel(&mut app);
        assert!(app.ui.dialog.is_none());
        assert_eq!(serde_json::to_value(&*app.session.active().unwrap().doc).unwrap(), serde_json::to_value(&*before).unwrap());
        let mut h = crate::test_window::open(app, egui::vec2(960.0, 700.0));
        open(&mut h.state_mut().app, &[1]);
        h.state_mut().app.ui.dialog.as_mut().unwrap().fields.insert("parent".into(), json!("B"));
        h.run_steps(4);
        use egui_kittest::kittest::Queryable;
        let field = h.get_by_label("Pages:");
        field.click();
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.event(egui::Event::Text("3-5".into()));
        h.run_steps(4);
        h.get_by_label("  OK  ").click();
        h.run_steps(4);
        assert!(h.state().app.ui.dialog.is_none());
        let st = h.state().app.session.active().unwrap();
        assert_eq!(st.doc.page_count(), 6);
        let b = st.doc.parents[1].id;
        for i in 0..6 {
            assert_eq!(st.doc.page(i).unwrap().parent == Some(b), (2..5).contains(&i));
        }
    }
}
