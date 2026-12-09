//! Move selected document pages through the existing undoable layout command.
use super::Dialog;
use crate::DesignApp;
use serde_json::{Value, json};
pub(crate) fn dialog(app: &DesignApp, fields: Value) -> Dialog {
    let current = crate::canvas::current_page(app).unwrap_or(0);
    let pages = app
        .session
        .active()
        .and_then(|st| crate::panels::pages::selected_pages(app, &st.doc))
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| vec![current]);
    let mut d = Dialog::new(
        "movePages",
        json!({"pages":super::apply_master::page_ranges(&pages),"insert":"before","page":pages.first().copied().unwrap_or(current)}),
    );
    if let Some(fields) = fields.as_object() {
        for key in ["pages", "insert", "page"] {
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
    let fields = if pages.is_empty() { Value::Null } else { json!({"pages":super::apply_master::page_ranges(pages),"page":pages.first()}) };
    let d = dialog(app, fields);
    super::cancel(app);
    app.ui.dialog = Some(d);
}
pub(super) fn form(app: &DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let Some(st) = app.session.active() else { return };
    let old = (d.fields.get("pages").cloned(), d.fields.get("insert").cloned(), d.fields.get("page").cloned());
    egui::Grid::new("move_pages").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
        let label = ui.label("Move pages:");
        super::text_field_with_label(ui, d, "pages", 260.0, Some(label.id));
        ui.end_row();
        ui.label("Position:");
        super::combo(
            ui,
            d,
            "insert",
            &[("before", "Before Page"), ("after", "After Page"), ("start", "At Start of Document"), ("end", "At End of Document")],
        );
        ui.end_row();
        let label = ui.label("Destination:");
        ui.add_enabled_ui(matches!(d.s("insert").as_str(), "before" | "after"), |ui| {
            let mut page = d.fields.get("page").and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok()).filter(|n| *n < st.doc.page_count());
            let mut changed = false;
            let output = egui::ComboBox::from_id_salt("move_target")
                .selected_text(page.map(|i| app.session.page_label(i)).unwrap_or_else(|| "Choose page".into()))
                .width(260.0)
                .wrap_mode(egui::TextWrapMode::Truncate)
                .show_ui(ui, |ui| {
                    for i in 0..st.doc.page_count() {
                        changed |= ui.selectable_value(&mut page, Some(i), app.session.page_label(i)).changed();
                    }
                });
            let _ = output.response.labelled_by(label.id);
            if changed && let Some(page) = page {
                d.fields.insert("page".into(), json!(page));
            }
        });
        ui.end_row();
    });
    ui.label(format!("Page positions: 1–{}. Use hyphens for ranges, commas between ranges, or all.", st.doc.page_count()));
    if old != (d.fields.get("pages").cloned(), d.fields.get("insert").cloned(), d.fields.get("page").cloned()) {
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
            return Err("The original document is no longer active. Return to it or reopen Move Pages.".into());
        }
        let pages = d.fields.get("pages").filter(|p| p.is_string()).ok_or("Enter page positions or a range.")?;
        let mut p = json!({"pages":pages});
        match d.s("insert").as_str() {
            "start" => p["before"] = json!(0),
            "end" => p["before"] = json!(st.doc.page_count()),
            "before" | "after" => {
                let page = d
                    .fields
                    .get("page")
                    .and_then(Value::as_u64)
                    .and_then(|n| usize::try_from(n).ok())
                    .filter(|n| *n < st.doc.page_count())
                    .ok_or("Choose a destination page.")?;
                p[d.s("insert")] = json!(page);
            }
            _ => return Err("Choose a destination position.".into()),
        }
        app.run("layout.pages.move", p)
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
    #[test]
    fn move_pages_dialog_uses_selection_and_refuses_changed_documents_without_losing_drafts() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"pages":6,"facingPages":false})).unwrap();
        app.run("app.selectPages", json!({"pages":[1,3]})).unwrap();
        let ids: Vec<_> = app.session.active().unwrap().doc.pages().map(|(_, _, p)| p.id).collect();
        let undo = app.session.active().unwrap().history.undo.len();
        crate::menus::activate(&mut app, "layout.pages.move", &Value::Null);
        let d = app.ui.dialog.as_mut().unwrap();
        assert_eq!(d.id, "movePages");
        assert_eq!(d.s("pages"), "2, 4");
        d.fields.insert("insert".into(), json!("end"));
        app.run("file.new", json!({"pages":2})).unwrap();
        assert!(crate::dialogs::confirm(&mut app).is_err());
        assert_eq!(app.ui.dialog.as_ref().unwrap().s("pages"), "2, 4");
        assert_eq!(app.session.active().unwrap().doc.page_count(), 2);
        app.run("file.activate", json!({"index":0})).unwrap();
        crate::dialogs::confirm(&mut app).unwrap();
        let moved: Vec<_> = app.session.active().unwrap().doc.pages().map(|(_, _, p)| p.id).collect();
        assert_eq!(moved, vec![ids[0], ids[2], ids[4], ids[5], ids[1], ids[3]]);
        assert_eq!(app.session.active().unwrap().history.undo.len(), undo + 1);
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(app.session.active().unwrap().doc.pages().map(|(_, _, p)| p.id).collect::<Vec<_>>(), ids);
        open(&mut app, &[0]);
        app.ui.dialog.as_mut().unwrap().fields.insert("pages".into(), json!("1,,2"));
        assert!(crate::dialogs::confirm(&mut app).is_err());
        assert!(!app.ui.dialog.as_ref().unwrap().s("status").is_empty());
        crate::dialogs::cancel(&mut app);
        assert_eq!(app.session.active().unwrap().doc.pages().map(|(_, _, p)| p.id).collect::<Vec<_>>(), ids);
    }
}
