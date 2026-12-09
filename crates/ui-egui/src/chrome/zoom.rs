//! Editable status-bar zoom, scoped to the document, master view and split pane.
use crate::DesignApp;
use egui::{Key, Modifiers, Ui, vec2};
use serde_json::json;

const PRESETS: &[f64] = &[5.0, 12.5, 25.0, 50.0, 75.0, 100.0, 200.0, 400.0, 800.0, 1600.0];
#[derive(Clone, Default)]
struct Draft {
    text: String,
    editing: bool,
    dirty: bool,
}
fn display(percent: f64) -> String {
    format!("{percent:.2}").trim_end_matches('0').trim_end_matches('.').to_owned() + "%"
}
fn parse(text: &str) -> Option<f64> {
    let text = text.trim();
    let value: f64 = text.strip_suffix('%').unwrap_or(text).trim().parse().ok()?;
    if value.is_finite() { Some(value.clamp(5.0, 4000.0)) } else { None }
}
fn select_all(ctx: &egui::Context, id: egui::Id, text: &str) {
    if let Some(mut state) = egui::TextEdit::load_state(ctx, id) {
        state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(text.chars().count()))));
        state.store(ctx, id);
    }
}
pub(super) fn takes_keyboard(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<egui::Id>(egui::Id::new("status_zoom_target")))
        .is_some_and(|id| ctx.memory(|m| m.had_focus_last_frame(id)) || egui::Popup::is_id_open(ctx, id.with("presets_popup")))
}
pub(super) fn show(app: &mut DesignApp, ui: &mut Ui) {
    let Some(target) = app.view_key() else { return };
    let id = egui::Id::new(("status_zoom", target));
    let draft_id = id.with("draft");
    let previous_id = egui::Id::new("status_zoom_target");
    if let Some(old) = ui.data(|d| d.get_temp::<egui::Id>(previous_id)).filter(|old| *old != id) {
        ui.memory_mut(|m| m.surrender_focus(old));
        ui.data_mut(|d| d.remove::<Draft>(old.with("draft")));
        egui::Popup::close_id(ui.ctx(), old.with("presets_popup"));
    }
    ui.data_mut(|d| d.insert_temp(previous_id, id));
    let percent = app.view().map_or(100.0, |view| view.zoom * 100.0);
    let mut draft = ui.data(|d| d.get_temp::<Draft>(draft_id)).unwrap_or_default();
    if !draft.editing {
        draft.text = display(percent);
        draft.dirty = false;
    }
    let focused = ui.memory(|m| m.has_focus(id) || m.had_focus_last_frame(id));
    let (escape, enter, open, step) = if focused {
        ui.input_mut(|i| {
            let escape = i.consume_key(Modifiers::NONE, Key::Escape);
            let enter = i.consume_key(Modifiers::NONE, Key::Enter);
            let open = i.consume_key(Modifiers::ALT, Key::ArrowDown);
            let up = i.consume_key(Modifiers::SHIFT, Key::ArrowUp) || i.consume_key(Modifiers::NONE, Key::ArrowUp);
            let down = i.consume_key(Modifiers::SHIFT, Key::ArrowDown) || i.consume_key(Modifiers::NONE, Key::ArrowDown);
            (
                escape,
                enter,
                open,
                if up {
                    if i.modifiers.shift { 10.0 } else { 1.0 }
                } else if down {
                    if i.modifiers.shift { -10.0 } else { -1.0 }
                } else {
                    0.0
                },
            )
        })
    } else {
        (false, false, false, 0.0)
    };
    let mut chosen = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let response = ui.add_sized(
            vec2(66.0, crate::widgets::FIELD_H),
            egui::TextEdit::singleline(&mut draft.text).id(id).char_limit(64).return_key(None).font(egui::FontId::proportional(11.0)),
        );
        response.widget_info(|| {
            let mut info = egui::WidgetInfo::text_edit(ui.is_enabled(), &draft.text, &draft.text, "Zoom");
            info.label = Some("Zoom".to_owned());
            info
        });
        if response.gained_focus() {
            draft.editing = true;
            select_all(ui.ctx(), id, &draft.text);
        }
        draft.dirty |= response.changed();
        if escape {
            draft = Draft { text: display(percent), ..Default::default() };
            ui.memory_mut(|m| m.surrender_focus(id));
        } else if step != 0.0 {
            let value = (parse(&draft.text).unwrap_or(percent) + step).clamp(5.0, 4000.0);
            draft.text = display(value);
            draft.dirty = false;
            chosen = Some(value);
            select_all(ui.ctx(), id, &draft.text);
        } else if enter || (response.lost_focus() && draft.dirty) {
            chosen = parse(&draft.text);
            draft.editing = false;
            draft.dirty = false;
            ui.memory_mut(|m| m.surrender_focus(id));
        }
        let button = ui.add_sized(vec2(18.0, crate::widgets::FIELD_H), egui::Button::new("▾"));
        button.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Zoom presets"));
        let popup = egui::Popup::menu(&button).id(id.with("presets_popup"));
        if open {
            egui::Popup::open_id(ui.ctx(), popup.get_id());
            ui.memory_mut(|m| m.surrender_focus(id));
            draft.editing = false;
            draft.dirty = false;
        }
        popup.show(|ui| {
            for value in PRESETS {
                let response = ui.selectable_label((percent - value).abs() < 1e-9, display(*value));
                if open && (*value - 100.0).abs() < 1e-9 {
                    response.request_focus();
                }
                if response.clicked() {
                    chosen = Some(*value);
                    draft.editing = false;
                    draft.dirty = false;
                    ui.close();
                }
            }
        });
    });
    ui.data_mut(|d| d.insert_temp(draft_id, draft));
    if let Some(value) = chosen.filter(|value| (*value - percent).abs() > 1e-9) {
        let _ = app.run("view.zoom", json!({"zoom":value / 100.0}));
    }
}
