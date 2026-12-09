//! Shared leading editor for character styles, paragraph styles and format searches.
use super::{CharFields, Dialog};
use egui::Ui;
use serde_json::{Value, json};
const PRESETS: &[f64] = &[6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 18.0, 24.0, 36.0, 48.0, 60.0, 72.0];
pub(super) fn field(lang: &str, ui: &mut Ui, d: &mut Dialog, cf: &CharFields<'_>) {
    ui.horizontal(|ui| {
        let value = cf.get(d, "leading");
        let number = (value["kind"] == "points").then(|| value["value"].as_f64()).flatten();
        let mut field = crate::widgets::NumField::number("pslead", number, " pt", 2).width(80.0).range(0.0, 5000.0);
        if number.is_none() {
            field = field.named(if value["kind"] == "auto" { crate::i18n::tr(lang, "Auto") } else { "—" });
        }
        let edit = if cf.sparse { field.show_or_clear(ui) } else { field.show(ui).map(Some) };
        if let Some(value) = edit {
            cf.set(d, "leading", value.map_or(Value::Null, |n| json!({"kind":"points","value":n})));
        }
        let opener = crate::widgets::dropdown(ui, "", crate::widgets::SEG_W).on_hover_text("Leading Presets");
        opener.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, ui.is_enabled(), "Leading Presets"));
        egui::Popup::menu(&opener).show(|ui| {
            let mut choices = Vec::new();
            if cf.sparse {
                choices.push((Value::Null, format!("— ({})", crate::i18n::tr(lang, "Clear"))));
            }
            choices.push((json!({"kind":"auto"}), crate::i18n::tr(lang, "Auto").to_owned()));
            choices.extend(PRESETS.iter().map(|n| (json!({"kind":"points","value":n}), format!("{n} pt"))));
            let current = cf.get(d, "leading");
            let key = opener.id.with("leading_choice");
            let frame = ui.ctx().cumulative_frame_nr();
            let previous = ui.data(|d| d.get_temp::<(u64, usize)>(key));
            let initial = choices.iter().position(|c| c.0 == current).unwrap_or(0);
            let mut selected =
                previous.filter(|(last, _)| last.saturating_add(1) >= frame).map_or(initial, |(_, i)| i.min(choices.len().saturating_sub(1)));
            let (up, down, enter, escape) = ui.input_mut(|i| {
                (
                    i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                    i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
                )
            });
            if down {
                selected = (selected + 1) % choices.len();
            }
            if up {
                selected = if selected == 0 { choices.len() - 1 } else { selected - 1 };
            }
            let mut pick = enter.then_some(selected);
            if escape {
                ui.close();
            }
            for (i, (_, label)) in choices.iter().enumerate() {
                let response = ui.selectable_label(i == selected, crate::rtl::widget(ui, label));
                if response.hovered() {
                    selected = i;
                }
                if response.clicked() {
                    pick = Some(i);
                }
            }
            if let Some((value, _)) = pick.and_then(|i| choices.get(i)) {
                cf.set(d, "leading", value.clone());
                ui.close();
            }
            ui.data_mut(|d| d.insert_temp(key, (frame, selected)));
        });
    });
}
