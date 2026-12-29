//! Alternating table fills, using the existing pattern model and table.options command.
use super::Dialog;
use crate::{DesignApp, widgets::NumField};
use pagenor_doc::{AltFills, Document};
use serde_json::{Map, Value, json};
use std::sync::Arc;

pub(crate) const ID: &str = "alternatingFills";

/// Not editable through dialog fields: ids can be reused by undo or another document.
#[derive(Clone, Debug)]
pub(super) struct Target {
    uid: u64,
    document: Arc<Document>,
    story: u64,
    table: u64,
    seed: [Value; 2],
}

const AXES: [(&str, &str, &str, &str); 2] =
    [("rows", "altRows", "Rows", "Alternating Row Fills"), ("cols", "altCols", "Columns", "Alternating Column Fills")];

pub(crate) fn dialog(app: &mut DesignApp, fields: Value) -> Result<Dialog, String> {
    let table = app.session.execute("table.get", &json!({})).map_err(|e| e.to_string())?;
    let st = app.session.active().ok_or("No document is open.")?;
    let target = Target {
        uid: st.uid,
        document: st.doc.clone(),
        story: table["story"].as_u64().ok_or("No table story.")?,
        table: table["table"].as_u64().ok_or("No table.")?,
        seed: [table["options"]["altRows"].clone(), table["options"]["altCols"].clone()],
    };
    let mut d = Dialog::new(ID, Value::Null);
    for ((axis, _, _, _), seed) in AXES.iter().zip(&target.seed) {
        d.fields.insert(format!("{axis}On"), json!(!seed.is_null()));
        d.fields.insert(
            (*axis).into(),
            if seed.is_null() {
                json!({"first":1,"firstColor":"[Black]","firstTint":0.1,"next":1,"nextColor":"[None]","nextTint":1.0,"skipFirst":0,"skipLast":0})
            } else {
                seed.clone()
            },
        );
    }
    // Control-channel callers can supply drafts, never a different target or seed.
    if let Some(fields) = fields.as_object() {
        for key in ["rows", "cols", "rowsOn", "colsOn"] {
            if let Some(value) = fields.get(key) {
                d.fields.insert(key.into(), value.clone());
            }
        }
    }
    d.table_fill_target = Some(target);
    Ok(d)
}

pub(crate) fn open(app: &mut DesignApp) -> Result<Value, String> {
    // Refuse an unavailable command without throwing away another dialog's draft.
    app.session.execute("table.get", &json!({})).map_err(|e| e.to_string())?;
    super::cancel(app);
    app.ui.dialog = Some(dialog(app, Value::Null)?);
    Ok(Value::Null)
}

pub(super) fn form(app: &mut DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    for (axis, _, title, switch) in AXES {
        ui.group(|ui| {
            ui.set_min_width(ui.available_width());
            ui.label(egui::RichText::new(title).font(crate::theme::semibold(12.0)));
            let on_key = format!("{axis}On");
            super::check(ui, d, &on_key, switch);
            ui.add_enabled_ui(d.b(&on_key), |ui| {
                let mut pattern = d.fields.get(axis).and_then(Value::as_object).cloned().unwrap_or_default();
                let before = pattern.clone();
                egui::Grid::new((ID, axis)).num_columns(4).spacing([12.0, 6.0]).show(ui, |ui| {
                    for heading in ["Run", "Count", "Color", "Tint"] {
                        if heading == "Run" {
                            ui.add_sized([110.0, 18.0], egui::Label::new(heading).halign(egui::Align::Min));
                        } else {
                            ui.label(heading);
                        }
                    }
                    ui.end_row();
                    for (run, caption, minimum) in [("first", "First", 1.0), ("next", "Next", 0.0)] {
                        let label = format!("{caption} {title}");
                        ui.add_sized([110.0, 18.0], egui::Label::new(&label).halign(egui::Align::Min));
                        count(ui, &mut pattern, axis, run, &label, minimum);
                        let (color, tint) = if run == "first" { ("firstColor", "firstTint") } else { ("nextColor", "nextTint") };
                        let color_label = format!("{label} Color");
                        let current = pattern.get(color).and_then(Value::as_str).map(str::to_owned);
                        let mut pick = None;
                        if let Some(response) =
                            crate::panels::swatch_picker(app, ui, &format!("{axis}.{color}"), current.clone(), |_, name| pick = Some(name))
                        {
                            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &color_label));
                            response.on_hover_text(current.unwrap_or_default());
                        }
                        if let Some(name) = pick {
                            pattern.insert(color.into(), json!(name));
                        }
                        let label = format!("{label} Tint");
                        let id = format!("{axis}.{tint}");
                        if let Some(value) = NumField::number(&id, pattern.get(tint).and_then(Value::as_f64).map(|n| n * 100.0), "%", 1)
                            .label(&label)
                            .width(78.0)
                            .range(0.0, 100.0)
                            .show(ui)
                        {
                            pattern.insert(tint.into(), json!(value / 100.0));
                        }
                        ui.end_row();
                    }
                    for (key, caption) in [("skipFirst", "Skip First"), ("skipLast", "Skip Last")] {
                        let label = format!("{caption} {title}");
                        ui.add_sized([110.0, 18.0], egui::Label::new(&label).halign(egui::Align::Min));
                        count(ui, &mut pattern, axis, key, &label, 0.0);
                        ui.label("");
                        ui.label("");
                        ui.end_row();
                    }
                });
                if pattern != before {
                    d.fields.insert(axis.into(), Value::Object(pattern));
                }
            });
        });
        ui.add_space(6.0);
    }
    if let Some(status) = d.fields.get("status").and_then(Value::as_str) {
        ui.label(status);
    }
}

fn count(ui: &mut egui::Ui, pattern: &mut Map<String, Value>, axis: &str, key: &str, label: &str, min: f64) {
    let id = format!("{axis}.{key}");
    if let Some(value) =
        NumField::number(&id, pattern.get(key).and_then(Value::as_f64), "", 0).label(label).width(78.0).step(1.0).range(min, 9999.0).show(ui)
    {
        pattern.insert(key.into(), json!(value.round() as u32));
    }
}

fn pattern(d: &Dialog, axis: &str, seed: &Value) -> Result<Value, String> {
    let on = d.fields.get(&format!("{axis}On")).and_then(Value::as_bool).ok_or("Choose whether the pattern is enabled.")?;
    if !on {
        return Ok(Value::Null);
    }
    let value = d.fields.get(axis).ok_or("Enter a fill pattern.")?;
    if value == seed {
        return Ok(value.clone());
    }
    let parsed: AltFills = serde_json::from_value(value.clone()).map_err(|e| format!("Invalid {axis} pattern: {e}"))?;
    if parsed.first == 0
        || !parsed.first_tint.is_finite()
        || !parsed.next_tint.is_finite()
        || !(0.0..=1.0).contains(&parsed.first_tint)
        || !(0.0..=1.0).contains(&parsed.next_tint)
        || parsed.first_color.is_empty()
        || parsed.next_color.is_empty()
    {
        return Err("The first run needs at least one row or column, a color and tints from 0 to 100%.".into());
    }
    // Keep the original numeric representation for untouched patterns (f32 round trips differ).
    Ok(value.clone())
}

pub(super) fn confirm(app: &mut DesignApp, d: &Dialog) -> Result<Value, String> {
    let result = (|| {
        let target = d.table_fill_target.as_ref().ok_or("Reopen Alternating Fills from the Table menu.")?;
        let st = app.session.active().ok_or("The original document is closed.")?;
        if st.uid != target.uid {
            return Err("Return to the original document or reopen Alternating Fills.".into());
        }
        if !Arc::ptr_eq(&st.doc, &target.document) {
            return Err("The document changed. Reopen Alternating Fills before applying it.".into());
        }
        let mut params = Map::new();
        for ((axis, option, _, _), seed) in AXES.iter().zip(&target.seed) {
            let value = pattern(d, axis, seed)?;
            if &value != seed {
                params.insert((*option).into(), value);
            }
        }
        if params.is_empty() {
            return Ok(Value::Null);
        }
        params.insert("story".into(), json!(target.story));
        params.insert("table".into(), json!(target.table));
        app.run("table.options", Value::Object(params))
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
    use egui_kittest::kittest::Queryable;
    fn app() -> DesignApp {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"facingPages":false})).unwrap();
        app.run("frame.create", json!({"rect":[72,72,400,500],"content":"text","caret":true})).unwrap();
        app.run("table.insert", json!({"rows":6,"cols":3})).unwrap();
        app.run("table.options", json!({"altRows":{"first":1,"firstColor":"[Black]","firstTint":0.1234,"next":1,"nextColor":"[None]"}})).unwrap();
        app
    }
    fn options(app: &mut DesignApp) -> Value {
        app.session.execute("table.get", &json!({})).unwrap()["options"].clone()
    }
    #[test]
    fn alternating_fills82_draft_events_commit_once_and_undo() {
        let mut app = app();
        let before = options(&mut app);
        app.run("app.alternatingFillsDialog", json!({})).unwrap();
        let undo = app.session.doc().unwrap().history.undo.len();
        let mut h = crate::test_window::open(app, egui::vec2(1200.0, 1000.0));
        h.run_steps(3);
        let count = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "First Rows").rect();
        crate::test_window::click_at(&mut h, count.center());
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.event(egui::Event::Text("2".into()));
        h.key_press(egui::Key::Tab);
        h.run_steps(3);
        assert!(h.state().app.ui.dialog.is_some(), "editing a field does not confirm the dialog");
        h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Alternating Column Fills").click();
        h.run_steps(3);
        assert_eq!(options(&mut h.state_mut().app), before, "the draft never edits the document");
        h.get_by_role_and_label(egui::accesskit::Role::Button, "  OK  ").click();
        h.run_steps(3);
        assert!(h.state().app.ui.dialog.is_none());
        let after = options(&mut h.state_mut().app);
        assert_eq!(after["altRows"]["first"], 2);
        assert_eq!(after["altRows"]["firstTint"], before["altRows"]["firstTint"], "unedited tint retains full precision");
        assert_eq!(after["altCols"]["first"], 1);
        assert_eq!(h.state().app.session.doc().unwrap().history.undo.len(), undo + 1);
        h.state_mut().app.run("edit.undo", json!({})).unwrap();
        assert_eq!(options(&mut h.state_mut().app), before);
    }
    #[test]
    fn alternating_fills82_cancel_noop_and_only_changed_axis() {
        let mut app = app();
        let before = options(&mut app);
        open(&mut app).unwrap();
        let mut d = app.ui.dialog.clone().unwrap();
        d.fields.insert("rowsOn".into(), json!(false));
        app.ui.dialog = Some(d);
        super::super::cancel(&mut app);
        assert_eq!(options(&mut app), before);
        open(&mut app).unwrap();
        let n = app.session.doc().unwrap().history.undo.len();
        super::super::confirm(&mut app).unwrap();
        assert_eq!(app.session.doc().unwrap().history.undo.len(), n);
        open(&mut app).unwrap();
        app.ui.dialog.as_mut().unwrap().fields.insert("colsOn".into(), json!(true));
        super::super::confirm(&mut app).unwrap();
        assert_eq!(options(&mut app)["altRows"], before["altRows"]);
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(options(&mut app), before);
    }
    #[test]
    fn alternating_fills82_rejects_invalid_drafts_and_changed_documents() {
        let mut app = app();
        open(&mut app).unwrap();
        let original = app.session.doc().unwrap().doc.clone();
        app.ui.dialog.as_mut().unwrap().fields.insert("rows".into(), json!({"first":0}));
        assert!(super::super::confirm(&mut app).is_err());
        assert!(app.ui.dialog.is_some());
        assert!(Arc::ptr_eq(&app.session.doc().unwrap().doc, &original));
        open(&mut app).unwrap();
        app.run("table.options", json!({"headerRows":1})).unwrap();
        let edited = app.session.doc().unwrap().doc.clone();
        assert!(super::super::confirm(&mut app).is_err());
        assert!(app.ui.dialog.is_some());
        assert!(Arc::ptr_eq(&app.session.doc().unwrap().doc, &edited));
        open(&mut app).unwrap();
        app.run("file.new", json!({})).unwrap();
        let other = app.session.doc().unwrap().doc.clone();
        assert!(super::super::confirm(&mut app).is_err());
        assert!(Arc::ptr_eq(&app.session.doc().unwrap().doc, &other));
    }
    #[test]
    fn alternating_fills82_keeps_original_table_when_selection_changes() {
        let mut app = app();
        open(&mut app).unwrap();
        let original = app.ui.dialog.as_ref().unwrap().table_fill_target.clone().unwrap();
        app.ui.dialog.as_mut().unwrap().fields.insert("colsOn".into(), json!(true));
        app.run("selection.set", json!({"ids":[]})).unwrap();
        super::super::confirm(&mut app).unwrap();
        let info = app.run("table.get", json!({"story":original.story,"table":original.table})).unwrap();
        assert!(!info["options"]["altCols"].is_null());
        assert!(app.session.doc().unwrap().selection.text.is_none());
    }
}
