//! Modal dialogs. Each dialog keeps its fields in a JSON map so the control channel can set them
//! (`ui.dialog.set {field, value}`) and confirm them (`ui.dialog.confirm`) like a user would.

pub(crate) mod alternating_fills;
mod book_pdf;
mod leading;
mod print_form;
pub(crate) fn open_book_pdf(app: &mut DesignApp) -> Result<Value, String> {
    book_pdf::open(app)
}

use pagenor_geom::{Unit, format_measure, units::parse_measure};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::DesignApp;
use crate::theme::semibold;
/// Dialog values keep their serialized map shape while recording explicit edits. Hydration
/// fills the value map directly, so defaults and current selection values are not edits.
#[derive(Clone, Debug, Serialize)]
#[serde(transparent)]
pub struct DialogFields {
    values: Map<String, Value>,
    #[serde(skip)]
    edited: std::collections::BTreeSet<String>,
}

impl DialogFields {
    pub fn remove(&mut self, key: &str) -> Option<Value> {
        self.edited.remove(key);
        self.values.remove(key)
    }
    pub fn extend(&mut self, values: impl IntoIterator<Item = (String, Value)>) {
        for (key, value) in values {
            self.insert(key, value);
        }
    }
    /// Shared by widgets and ui.dialog.set, including an explicit edit to the initial value.
    pub fn insert(&mut self, key: String, value: Value) -> Option<Value> {
        self.edited.insert(key.clone());
        self.values.insert(key, value)
    }

    pub(crate) fn get_mut(&mut self, key: &str) -> Option<&mut Value> {
        if self.values.contains_key(key) {
            self.edited.insert(key.into());
        }
        self.values.get_mut(key)
    }

    fn was_edited(&self, key: &str) -> bool {
        self.edited.contains(key)
    }
}

impl std::ops::Deref for DialogFields {
    type Target = Map<String, Value>;

    fn deref(&self) -> &Self::Target {
        &self.values
    }
}
impl From<Map<String, Value>> for DialogFields {
    fn from(values: Map<String, Value>) -> Self {
        Self { values, edited: Default::default() }
    }
}

#[derive(Clone, Debug)]
struct TextFrameTargets {
    document_uid: Option<u64>,
    document: Option<std::sync::Arc<pagenor_doc::Document>>,
    ids: Vec<pagenor_doc::ItemId>,
}

mod move_pages;
pub(crate) use move_pages::{dialog as move_pages_dialog, open as open_move_pages};
mod apply_master;
pub(crate) use apply_master::{dialog as apply_master_dialog, open as open_apply_master};
mod masters;
pub(crate) use masters::open as open_master_dialog;
mod options;
pub use options::{open_color_group_options, open_layer_options, open_swatch_options};

#[derive(Clone, Debug, Serialize)]
pub struct Dialog {
    pub id: String,
    pub fields: DialogFields,
    /// Ruler unit captured on open; explicit suffixes always override it.
    #[serde(skip)]
    pub unit: Unit,
    #[serde(skip)]
    text_frame_targets: Option<TextFrameTargets>,
    #[serde(skip)]
    table_fill_target: Option<alternating_fills::Target>,
    #[serde(skip)]
    vertical_unit: Option<Unit>,
}

impl Dialog {
    pub fn new(id: &str, params: Value) -> Self {
        let mut fields = match params {
            Value::Object(m) => m,
            _ => Map::new(),
        };
        let defaults = match id {
            "newDocument" => crate::new_document::defaults(),
            "goToPage" => json!({"page": "1"}),
            "exportPptx" => json!({"pages":"", "lineBreaks":"keep", "rasterize":true, "embedFonts":false, "title":"", "author":""}),
            "qrCode" => json!({"type": "url", "content": "https://", "color": "[Black]"}),
            "insertTable" => json!({"bodyRows": 4, "columns": 4, "headerRows": 0, "footerRows": 0}),
            "insertXref" => json!({"linkTo": "paragraph", "style": "", "target": "", "format": ""}),
            "findChange" => json!({"find": "", "change": "", "grep": false, "wholeWord": false, "scope": "document"}),
            "documentSetup" => json!({}),
            "pdfExport" | "bookPdfExport" => {
                json!({
                    "preset": "High Quality Print",
                    "standard": "none",
                    "compressImages": false,
                    "flatten": "",
                    "spreads": false,
                    "bleed": true,
                    "marksCrop": false,
                    "marksBleed": false,
                    "marksPageInfo": false,
                    "marksWeight": "0.25",
                    "marksOffset": "6",
                    "tagged": true
                })
            }
            _ => json!({}),
        };
        if let Value::Object(d) = defaults {
            for (k, v) in d {
                fields.entry(k).or_insert(v);
            }
        }
        if id == "footnoteOptions" {
            // Flatten the rule and show special characters as InDesign metacharacters.
            if let Some(Value::Object(r)) = fields.remove("rule") {
                for (k, v) in r {
                    fields.insert(format!("rule.{k}"), v);
                }
            }
            let sep = fields.get("separator").and_then(Value::as_str).unwrap_or("").to_string();
            fields.insert("separator".into(), json!(sep.replace('\t', "^t").replace('\u{2003}', "^m").replace('\u{2002}', "^>")));
            fields.entry("tab".to_string()).or_insert(json!("numbering"));
        }
        if id == "paragraphStyleOptions" || id == "characterStyleOptions" {
            fields.entry("section".to_string()).or_insert(json!("general"));
        }
        if id == "characterStyleOptions" {
            fields.entry("section".to_string()).or_insert(json!("general"));
        }
        if id == "textFrameOptions" {
            for key in [
                "gutter",
                "insetTop",
                "insetLeft",
                "insetBottom",
                "insetRight",
                "columnRuleWeight",
                "columnRuleTopInset",
                "columnRuleBottomInset",
                "columnRuleOffset",
            ] {
                if let Some(value) = fields.get(key).and_then(Value::as_f64) {
                    fields.insert(key.into(), json!(format!("{value} pt")));
                }
            }
        }
        if id == "textFrameOptions" {
            for key in [
                "gutter",
                "insetTop",
                "insetLeft",
                "insetBottom",
                "insetRight",
                "columnRuleWeight",
                "columnRuleTopInset",
                "columnRuleBottomInset",
                "columnRuleOffset",
            ] {
                if let Some(value) = fields.get(key).and_then(Value::as_f64) {
                    fields.insert(key.into(), json!(format!("{value} pt")));
                }
            }
        }
        let edited = if id == "textFrameOptions" { fields.keys().cloned().collect() } else { Default::default() };
        Dialog {
            id: id.into(),
            fields: DialogFields { values: fields, edited },
            unit: Unit::Picas,
            text_frame_targets: None,
            table_fill_target: None,
            vertical_unit: None,
        }
    }
    pub(crate) fn s(&self, k: &str) -> String {
        match self.fields.get(k) {
            Some(Value::String(s)) => s.clone(),
            Some(v) => v.to_string(),
            None => String::new(),
        }
    }
    fn m(&self, k: &str) -> Option<f64> {
        self.m_in(k, self.unit)
    }
    fn m_in(&self, k: &str, unit: Unit) -> Option<f64> {
        match self.fields.get(k) {
            Some(Value::Number(n)) => n.as_f64(),
            Some(Value::String(s)) => parse_measure(s, unit).ok(),
            _ => None,
        }
    }
    /// A measure in points ("6", "6 pt", "0p6", "2 mm").
    fn pt(&self, k: &str) -> Option<f64> {
        match self.fields.get(k) {
            Some(Value::Number(n)) => n.as_f64(),
            Some(Value::String(s)) => parse_measure(s, Unit::Points).ok(),
            _ => None,
        }
    }
    pub(crate) fn b(&self, k: &str) -> bool {
        self.fields.get(k).and_then(Value::as_bool).unwrap_or(false)
    }
    pub(crate) fn n(&self, k: &str) -> Option<f64> {
        match self.fields.get(k) {
            Some(Value::Number(n)) => n.as_f64(),
            Some(Value::String(s)) => s.trim().parse().ok(),
            _ => None,
        }
    }
}

/// The UI can target selected text frames or the actual caret frame without widening engine enablement.
pub(crate) fn text_frame_options_targets(app: &DesignApp) -> Vec<pagenor_doc::ItemId> {
    let Some(st) = app.session.active() else { return Vec::new() };
    if st.selection.items.is_empty() {
        if let Some(text) = st.selection.text
            && let Some(id) = text.frame
            && st.doc.item(id).and_then(pagenor_doc::Item::text_frame).is_some_and(|frame| frame.story == text.story)
        {
            return vec![id];
        }
        Vec::new()
    } else {
        st.selection.items.iter().copied().filter(|id| st.doc.item(*id).and_then(pagenor_doc::Item::text_frame).is_some()).collect()
    }
}

/// Hydrate without recording edits and bind the frames represented when the dialog opens.
pub(crate) fn text_frame_options_dialog(app: &DesignApp, seeds: Value) -> Dialog {
    let mut dialog = Dialog::new("textFrameOptions", seeds);
    dialog.unit = doc_unit(app);
    seed_text_frame_options(app, &mut dialog);
    dialog
}

pub(crate) fn open_text_frame_options(app: &mut DesignApp) {
    if text_frame_options_targets(app).is_empty() {
        return;
    }
    app.ui.dialog = Some(text_frame_options_dialog(app, Value::Null));
}

pub(crate) fn open_insert_pages(app: &mut DesignApp, abs: usize) {
    let Some(st) = app.session.active() else { return };
    let abs = abs.min(st.doc.page_count().saturating_sub(1));
    let parent = st.doc.page(abs).and_then(|p| p.parent).map_or_else(String::new, |id| id.0.to_string());
    crate::dialogs::cancel(app);
    let uid = app.session.active().map(|st| st.uid);
    app.ui.dialog = Some(Dialog::new("insertPages", json!({"count": 1, "insert": "after", "page": abs, "parent": parent, "documentUid":uid})));
}

fn insert_pages_dialog(app: &DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let lang = app.ui.language.clone();
    let Some(st) = app.session.active() else { return };
    let pages: Vec<String> = (0..st.doc.page_count()).map(|i| app.session.page_label(i)).collect();
    let mut parents = vec![(String::new(), crate::i18n::tr(&lang, "[None]").to_string())];
    parents.extend(st.doc.parents.iter().map(|p| (p.id.0.to_string(), p.parent.as_ref().map(|i| i.label()).unwrap_or_default())));
    egui::Grid::new("insert_pages").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        crate::rtl::label(ui, crate::i18n::tr(&lang, "Pages:"));
        let mut n = d.n("count").unwrap_or(1.0).clamp(1.0, 9999.0) as u32;
        if ui.add(egui::DragValue::new(&mut n).range(1..=9999)).changed() {
            d.fields.insert("count".into(), json!(n));
        }
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(&lang, "Insert:"));
        ui.horizontal(|ui| {
            let wheres = [("after", "After Page"), ("before", "Before Page"), ("start", "At Start of Document"), ("end", "At End of Document")];
            translated_combo(&lang, ui, d, "insert", &wheres);
            // The page, by name: At Start and At End need none.
            ui.add_enabled_ui(matches!(d.s("insert").as_str(), "after" | "before"), |ui| {
                let cur = (d.n("page").unwrap_or(0.0).max(0.0) as usize).min(pages.len().saturating_sub(1));
                egui::ComboBox::from_id_salt("insert_page").selected_text(pages.get(cur).cloned().unwrap_or_default()).width(64.0).show_ui(
                    ui,
                    |ui| {
                        for (i, name) in pages.iter().enumerate() {
                            if ui.selectable_label(i == cur, name).clicked() {
                                d.fields.insert("page".into(), json!(i));
                            }
                        }
                    },
                );
            });
        });
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(&lang, "Master:"));
        let opts: Vec<(&str, &str)> = parents.iter().map(|(v, l)| (v.as_str(), l.as_str())).collect();
        combo(ui, d, "parent", &opts);
        ui.end_row();
    });
}

fn text_field(ui: &mut egui::Ui, d: &mut Dialog, key: &str, w: f32) {
    text_field_with_label(ui, d, key, w, None);
}

fn text_field_with_label(ui: &mut egui::Ui, d: &mut Dialog, key: &str, w: f32, label: Option<egui::Id>) {
    let mut s = d.s(key);
    let response = ui.add(egui::TextEdit::singleline(&mut s).desired_width(w).horizontal_align(egui::Align::Min));
    let response = if let Some(label) = label { response.labelled_by(label) } else { response };
    if response.changed() {
        d.fields.insert(key.into(), Value::String(s));
    }
}

/// Extract once when opened. Cancel is read-only; confirmation adds exactly these colours.
pub(crate) fn open_color_theme(app: &mut DesignApp, params: Value) {
    cancel(app);
    match app.run("color.extractTheme", params) {
        Ok(mut theme) => {
            theme["name"] = json!("Color Theme");
            app.ui.dialog = Some(Dialog::new("colorTheme", theme));
        }
        Err(message) => app.ui.dialog = Some(Dialog::new("alert", json!({"message": message}))),
    }
}

fn color_theme(app: &DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Name:"));
    text_field(ui, d, "name", 280.0);
    ui.add_space(8.0);
    if let Some(colors) = d.fields.get("colors").and_then(Value::as_array) {
        ui.horizontal(|ui| {
            for hex in colors.iter().filter_map(Value::as_str).take(5) {
                ui.vertical(|ui| {
                    if let Ok(color) = egui::Color32::from_hex(hex) {
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(54.0, 40.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 2.0, color);
                    }
                    ui.label(hex);
                });
            }
        });
    }
    if let Some(status) = d.fields.get("status").and_then(Value::as_str) {
        crate::rtl::label(ui, status);
    }
}

fn find_special_field(ui: &mut egui::Ui, d: &mut Dialog, key: &str, label: egui::Id) {
    ui.horizontal(|ui| {
        let id = ui.make_persistent_id(("find-special-field", key));
        let mut value = d.s(key);
        let output = egui::TextEdit::singleline(&mut value).id(id).desired_width(230.0).show(ui);
        let response = output.response.response.labelled_by(label);
        let range_id = id.with("special-insert-selection");
        // A popup takes keyboard focus before the editor paints. Preserve the last
        // focused selection rather than accepting its unfocused collapsed caret.
        let live = output.cursor_range.or_else(|| output.state.cursor.char_range());
        let cursor_range = if response.has_focus() {
            if let Some(range) = live {
                ui.ctx().data_mut(|d| d.insert_temp(range_id, range));
            }
            live
        } else {
            ui.ctx().data(|d| d.get_temp::<egui::text::CCursorRange>(range_id)).or(live)
        };
        let mut cursor = cursor_range.map(|r| usize::from(r.primary.index)).unwrap_or_else(|| value.chars().count());
        let mut inserted = false;
        let tip = if key == "find" { "Insert Special Character for Find" } else { "Insert Special Character for Change" };
        let picker = crate::menus::menu_button(ui, "▸", |ui| {
            for (label, text, grep) in [
                ("Paragraph Return", "^p", r"\r"),
                ("Forced Line Break", "^n", r"\n"),
                ("Tab", "^t", r"\t"),
                ("Current Page Number", "^N", "~N"),
                ("Column Break", "^M", "~M"),
                ("Frame Break", "^R", "~R"),
                ("Page Break", "^P", "~P"),
                ("Nonbreaking Space", "^s", "~S"),
                ("Em Dash", "^_", "~_"),
                ("En Dash", "^=", "~="),
                ("Discretionary Hyphen", "^-", "~-"),
                ("Bullet", "^8", "~8"),
                ("Nonjoiner", "^j", "~j"),
                ("Literal Caret", "^^", r"\^"),
            ] {
                if ui.button(label).clicked() {
                    let token = if d.b("grep") { grep } else { text };
                    let selected = cursor_range
                        .map(|r| usize::from(r.primary.index.min(r.secondary.index))..usize::from(r.primary.index.max(r.secondary.index)))
                        .unwrap_or(cursor..cursor);
                    let at = value.char_indices().nth(selected.start).map_or(value.len(), |(i, _)| i);
                    let end = value.char_indices().nth(selected.end).map_or(value.len(), |(i, _)| i);
                    if at < end {
                        value.replace_range(at..end, "");
                    }
                    let next = insert_special_token(&mut value, at, token, d.b("grep"));
                    cursor = value.get(..next).map_or(cursor, |s| s.chars().count());
                    inserted = true;
                    ui.close();
                }
            }
        });
        if inserted {
            // Restore only after MenuButton has completed its close/focus handling.
            let range = egui::text::CCursorRange::one(egui::text::CCursor::new(cursor));
            let mut state = output.state;
            state.cursor.set_char_range(Some(range));
            state.store(ui.ctx(), id);
            ui.ctx().data_mut(|d| d.insert_temp(range_id, range));
            ui.memory_mut(|m| m.request_focus(id));
        }
        picker.response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, picker.response.enabled(), tip));
        picker.response.on_hover_text(tip);
        d.fields.insert(key.into(), json!(value));
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GrepTail {
    None,
    Backslash,
    Tilde,
}

/// Whether `head` ends in an unescaped GREP prefix (`\` or unpaired `~`) that would consume the
/// start of a token inserted immediately after it.
fn grep_tail(head: &str) -> GrepTail {
    let mut state = GrepTail::None;
    for c in head.chars() {
        state = match (state, c) {
            (GrepTail::Backslash, _) => GrepTail::None,
            (GrepTail::Tilde, '\\') => GrepTail::Backslash,
            (GrepTail::Tilde, _) => GrepTail::None,
            (GrepTail::None, '\\') => GrepTail::Backslash,
            (GrepTail::None, '~') => GrepTail::Tilde,
            (GrepTail::None, _) => GrepTail::None,
        };
    }
    state
}

/// Inserts a special-character `code` into `text` at byte `caret` (clamped to a char boundary), returning the byte
/// offset right after the inserted token. Escapes a trailing dangling prefix (`^` in Text mode; `\` or unpaired `~`
/// in GREP mode) so existing literal characters do not swallow the inserted token.
fn insert_special_token(text: &mut String, caret: usize, code: &str, grep: bool) -> usize {
    let mut at = pagenor_doc::story::floor_char_boundary(text, caret.min(text.len()));
    if grep {
        match text.get(..at).map_or(GrepTail::None, grep_tail) {
            GrepTail::Backslash => {
                text.insert(at, '\\');
                at += 1;
            }
            GrepTail::Tilde => {
                if let Some(tilde_pos) = at.checked_sub(1).filter(|&i| text.is_char_boundary(i)) {
                    text.insert(tilde_pos, '\\');
                    at += 1;
                }
            }
            GrepTail::None => {}
        }
    } else if code.starts_with('^') && text.get(..at).is_some_and(|head| head.chars().rev().take_while(|&c| c == '^').count() % 2 == 1) {
        text.insert(at, '^');
        at += 1;
    }
    text.insert_str(at, code);
    at + code.len()
}

fn frame_size_valid(d: &Dialog) -> bool {
    d.m("width").is_some_and(|v| v.is_finite()) && d.m_in("height", d.vertical_unit.unwrap_or(d.unit)).is_some_and(|v| v.is_finite())
}

#[cfg(test)]
mod color_theme_tests {
    use super::*;

    #[test]
    fn color_theme_cancel_is_read_only_and_confirm_adds_the_preview() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let before = app.session.active().unwrap().doc.clone();
        let theme = json!({"name":"Fashion", "colors":["#102030", "#f0a020"]});
        app.ui.dialog = Some(Dialog::new("colorTheme", theme.clone()));
        cancel(&mut app);
        assert_eq!(app.session.active().unwrap().doc, before);
        app.ui.dialog = Some(Dialog::new("colorTheme", theme));
        confirm(&mut app).unwrap();
        let doc = &app.session.active().unwrap().doc;
        assert_eq!(doc.color_groups.last().unwrap().name, "Fashion");
        assert_eq!(doc.color_groups.last().unwrap().swatches.len(), 2);
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(app.session.active().unwrap().doc, before);
        app.ui.dialog = Some(Dialog::new("colorTheme", json!({"name":" ","colors":["#102030"]})));
        assert!(confirm(&mut app).is_err());
        assert_eq!(app.ui.dialog.as_ref().unwrap().id, "colorTheme");
        assert_eq!(app.session.active().unwrap().doc, before);
    }
}

/// Edit › Keyboard Shortcuts: every command and its shortcut; click a shortcut, then press the
/// new keys (Esc cancels, Backspace clears).
/// Edit › Spelling › User Dictionary: added words and hyphenation exceptions (applied at once).
fn user_dictionary(app: &mut DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Hyphenation Exceptions")).font(semibold(12.0)));
    ui.label(crate::rtl::widget(
        ui,
        egui::RichText::new(crate::i18n::tr(
            &app.ui.language,
            "Type a word with ~ at each allowed break (ex~am~ple); without ~ the word is never hyphenated.",
        ))
        .size(10.5),
    ));
    ui.horizontal(|ui| {
        text_field(ui, d, "word", 200.0);
        if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Add"))).clicked() {
            let w = d.s("word");
            if !w.trim().is_empty() {
                match app.run("hyphenation.addException", json!({"word": w.trim()})) {
                    Ok(_) => {
                        d.fields.insert("word".into(), json!(""));
                    }
                    Err(e) => app.status(format!("User Dictionary: {e}")),
                }
            }
        }
    });
    let list = app.session.execute("hyphenation.list", &json!({})).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
    egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
        for w in list {
            let w = w.as_str().unwrap_or("").to_string();
            ui.horizontal(|ui| {
                ui.label(&w);
                if ui.small_button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Remove"))).clicked() {
                    let _ = app.run("hyphenation.removeException", json!({"word": w}));
                }
            });
        }
    });
}

fn is_modifier_key(key: egui::Key) -> bool {
    use egui::Key::*;
    matches!(key, ShiftLeft | ShiftRight | ControlLeft | ControlRight | AltLeft | AltRight | SuperLeft | SuperRight)
}

fn keyboard_shortcuts(app: &mut DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let mut q = d.s("query");
    ui.add(
        egui::TextEdit::singleline(&mut q)
            .hint_text(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Search commands")))
            .desired_width(f32::INFINITY),
    );
    d.fields.insert("query".into(), json!(q));
    let recording = d.s("recording");
    // Capture the next key press for the command being recorded.
    if !recording.is_empty() {
        let pressed = ui.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key { key, pressed: true, modifiers, repeat, .. } if !is_modifier_key(*key) => Some((*key, *modifiers, *repeat)),
                _ => None,
            })
        });
        if let Some((key, m, repeat)) = pressed {
            // Captured keys belong to the recorder, including Enter/Escape. Modifier-only
            // events leave recording active; a held key's repeat never chooses a binding.
            ui.input_mut(|i| {
                i.consume_key(m, key);
            });
            if !repeat {
                let sc = match key {
                    egui::Key::Escape => None,
                    egui::Key::Backspace if !m.any() => Some(String::new()),
                    _ => Some(crate::menus::shortcut_string(m, key)),
                };
                if let Some(sc) = sc {
                    let msg = match app.run("window.setShortcut", json!({"id":recording,"shortcut":sc})) {
                        Ok(v) => match v["conflicts"].as_array().filter(|c| !c.is_empty()) {
                            Some(c) => format!("Also used by: {}", c.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")),
                            None => String::new(),
                        },
                        Err(e) => e,
                    };
                    d.fields.insert("message".into(), json!(msg));
                }
                d.fields.insert("recording".into(), json!(""));
            }
        }
    }
    let ql = q.to_lowercase();
    let mut rows: Vec<(String, String, String)> = pagenor_engine::command_specs()
        .iter()
        .filter(|c| !c.menu.is_empty() || c.shortcut.is_some())
        .map(|c| (c.id.to_string(), c.label.to_string(), c.menu.join(" › ")))
        .chain(crate::menus::UI_COMMANDS.iter().map(|c| (c.0.to_string(), c.1.to_string(), String::new())))
        .filter(|(id, l, _)| ql.is_empty() || l.to_lowercase().contains(&ql) || id.to_lowercase().contains(&ql))
        .collect();
    rows.sort_by(|a, b| a.1.cmp(&b.1));
    egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
        egui::Grid::new("shortcuts").num_columns(3).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
            for (id, label, menu) in &rows {
                crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, label.trim_end_matches('…')))
                    .on_hover_text(format!("{id}{}", if menu.is_empty() { String::new() } else { format!("  ({menu})") }));
                let cur = crate::menus::shortcut_of(app, id).map(|s| crate::menus::shortcut_text(&s)).unwrap_or_else(|| "—".into());
                let text = if recording == *id { "Press keys…".to_string() } else { cur };
                if ui.add(egui::Button::new(text).min_size(egui::vec2(110.0, 0.0))).clicked() {
                    d.fields.insert("recording".into(), json!(id));
                    d.fields.insert("message".into(), json!(""));
                }
                if app.ui.shortcuts.contains_key(id) {
                    if ui.small_button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Default"))).clicked() {
                        let _ = app.run("window.setShortcut", json!({"id": id, "shortcut": null}));
                    }
                } else {
                    ui.label("");
                }
                ui.end_row();
            }
        });
    });
    let msg = d.s("message");
    if !msg.is_empty() {
        ui.label(egui::RichText::new(msg).color(egui::Color32::from_rgb(240, 180, 60)));
    }
    if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Reset All to Defaults"))).clicked() {
        let _ = app.run("window.resetShortcuts", json!({}));
    }
}

/// File › Print, with the printers the system knows.
pub fn open_print(app: &mut DesignApp) {
    print_form::open(app);
}

/// File › Export PDF…: the "Export PDF" options dialog, seeded from the persisted settings
/// (`UiState.pdf_export`) and the active document. `pages` is per-job (not persisted); `flatten`
/// falls back to the global flattener preset when the persisted value is empty.
pub fn open_pdf_export(app: &mut DesignApp) {
    let mut fields = serde_json::to_value(&app.ui.pdf_export).unwrap_or_else(|_| json!({}));
    if let Value::Object(m) = &mut fields {
        let title = app.session.active().map(|st| st.doc.title.clone()).unwrap_or_default();
        m.insert("title".into(), json!(title));
        m.insert("_pdfFileName".into(), json!(crate::pdf_export_names::suggested(app, &json!({}))));
        m.insert("uid".into(), json!(app.session.active().map(|st| st.uid)));
        m.insert("pages".into(), json!("all"));
        if app.ui.pdf_export.flatten.is_empty() {
            m.insert("flatten".into(), json!(app.ui.flattener));
        }
    }
    app.ui.dialog = Some(Dialog::new("pdfExport", fields));
}

fn print_dialog(app: &mut DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    print_form::show(app, ui, d);
}

/// The presets offered by the Export PDF dialog, in display order. The stored value is the
/// English name; the caption is translated.
const PDF_EXPORT_PRESETS: &[&str] = &["High Quality Print", "Press Quality", "Smallest File Size", "PDF/X-4", "PDF/A-2b", "Custom"];

/// Apply a preset's dependent fields. Flatten is only touched by "Smallest File Size"; "Custom"
/// (and any unknown value) changes nothing.
fn apply_pdf_preset(d: &mut Dialog, preset: &str) {
    let (standard, compress, crop, bleed, page_info, flatten) = match preset {
        "High Quality Print" => ("none", false, false, false, false, None),
        "Press Quality" => ("none", true, true, true, false, None),
        "Smallest File Size" => ("none", true, false, false, false, Some("low")),
        "PDF/X-4" => ("x4", false, true, true, false, None),
        "PDF/A-2b" => ("a2b", false, false, false, false, None),
        _ => return,
    };
    d.fields.insert("standard".into(), json!(standard));
    d.fields.insert("compressImages".into(), json!(compress));
    d.fields.insert("marksCrop".into(), json!(crop));
    d.fields.insert("marksBleed".into(), json!(bleed));
    d.fields.insert("marksPageInfo".into(), json!(page_info));
    if let Some(f) = flatten {
        d.fields.insert("flatten".into(), json!(f));
    }
}

/// Shared print/export controls keep identical measure parsing and mark semantics.
fn marks_and_bleeds(ui: &mut egui::Ui, d: &mut Dialog, lang: &str) {
    check(ui, d, "bleed", crate::i18n::tr(lang, "Include document bleed"));
    check(ui, d, "marksCrop", crate::i18n::tr(lang, "Crop Marks"));
    check(ui, d, "marksBleed", crate::i18n::tr(lang, "Bleed Marks"));
    check(ui, d, "marksPageInfo", crate::i18n::tr(lang, "Page Information"));
    ui.horizontal(|ui| {
        crate::rtl::label(ui, crate::i18n::tr(lang, "Weight:"));
        text_field(ui, d, "marksWeight", 60.0);
        ui.add_space(8.0);
        crate::rtl::label(ui, crate::i18n::tr(lang, "Offset:"));
        text_field(ui, d, "marksOffset", 60.0);
    });
}

/// File › Export PDF: the "Export PDF" options (General / Compression / Marks and Bleeds /
/// Advanced). Selecting a preset fills the dependent fields; editing any other control flips the
/// preset back to "Custom".
fn pdf_export(app: &mut crate::DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let lang = app.ui.language.as_str();
    let head = |ui: &mut egui::Ui, t: &str| {
        ui.add_space(6.0);
        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(lang, t)).font(semibold(12.0)));
    };
    // Compare values only: recording an explicit edit to the same value keeps the preset.
    let before = d.fields.values.clone();
    let mut preset_clicked = false;

    head(ui, "General");
    ui.horizontal(|ui| {
        crate::rtl::label(ui, crate::i18n::tr(lang, "Preset:"));
        let cur = d.s("preset");
        egui::ComboBox::from_id_salt("pdf_preset").selected_text(crate::rtl::widget(ui, crate::i18n::tr(lang, &cur))).width(200.0).show_ui(
            ui,
            |ui| {
                for p in PDF_EXPORT_PRESETS {
                    if ui.selectable_label(cur == *p, crate::rtl::widget(ui, crate::i18n::tr(lang, p))).clicked() {
                        d.fields.insert("preset".into(), json!(*p));
                        preset_clicked = true;
                    }
                }
            },
        );
    });
    if preset_clicked {
        let p = d.s("preset");
        apply_pdf_preset(d, &p);
    }
    ui.horizontal(|ui| {
        crate::rtl::label(ui, crate::i18n::tr(lang, "Page Range:"));
        text_field(ui, d, "pages", 160.0);
    });
    if d.fields.contains_key("bookIdentity") {
        crate::rtl::label(ui, "Page ranges count positions across the whole book.");
    }
    check(ui, d, "spreads", crate::i18n::tr(lang, "Spreads"));

    head(ui, "Compression");
    check(ui, d, "compressImages", crate::i18n::tr(lang, "Compress images"));

    head(ui, "Marks and Bleeds");
    marks_and_bleeds(ui, d, lang);

    head(ui, "Advanced");
    ui.horizontal(|ui| {
        crate::rtl::label(ui, crate::i18n::tr(lang, "Standard:"));
        translated_combo(lang, ui, d, "standard", &[("none", "None"), ("x4", "PDF/X-4"), ("a2b", "PDF/A-2b")]);
    });
    check(ui, d, "tagged", crate::i18n::tr(lang, "Tagged PDF"));
    if d.b("bookMultiple") {
        crate::rtl::label(ui, "Tagging and conformance standards require pages from one chapter.");
    }
    ui.horizontal(|ui| {
        crate::rtl::label(ui, crate::i18n::tr(lang, "Transparency Flattener:"));
        translated_combo(lang, ui, d, "flatten", &[("", "None"), ("high", "High"), ("medium", "Medium"), ("low", "Low")]);
    });
    if !d.s("error").is_empty() {
        crate::rtl::label(ui, d.s("error"));
    }

    // Any edit other than picking a preset means the settings are no longer that preset.
    if !preset_clicked && d.fields.values != before {
        d.fields.insert("preset".into(), json!("Custom"));
    }
    let params = pdf_export_params(d);
    crate::output_preview::show(app, ui, d, params);
}

/// Validate numeric controls before opening a save dialog. Exporter validates page ranges and standards.
fn pdf_export_params(d: &Dialog) -> Result<Value, String> {
    let measure = |key, label| {
        d.pt(key)
            .filter(|v| v.is_finite() && *v >= 0.0 && *v <= 14400.0)
            .ok_or_else(|| format!("{label} must be a finite measure between 0 and 14400 pt"))
    };
    let mut p = json!({"standard":d.s("standard"),"compressImages":d.b("compressImages"),"spreads":d.b("spreads"),"bleed":d.b("bleed"),"tagged":d.b("tagged"),
        "marks":{"crop":d.b("marksCrop"),"bleed":d.b("marksBleed"),"pageInfo":d.b("marksPageInfo"),"weight":measure("marksWeight","Mark weight")?,"offset":measure("marksOffset","Mark offset")?}});
    for key in ["flatten", "title", "path", "_pdfFileName"] {
        let value = d.s(key);
        if !value.is_empty() {
            p[key] = json!(value);
        }
    }
    let pages = d.s("pages");
    if !pages.trim().is_empty() && !pages.trim().eq_ignore_ascii_case("all") {
        p["pages"] = json!(pages);
    }
    Ok(p)
}

/// Hydrate displayed values once and bind this dialog to its original document and frames.
fn seed_text_frame_options(app: &DesignApp, d: &mut Dialog) {
    if d.text_frame_targets.is_some() {
        return;
    }
    let targets = text_frame_options_targets(app);
    let owner = app.session.active();
    let o = owner
        .and_then(|st| targets.first().and_then(|id| st.doc.item(*id)))
        .and_then(pagenor_doc::Item::text_frame)
        .map(|frame| frame.options.clone())
        .unwrap_or_default();
    let units = app.session.active().map(|s| s.doc.settings.horizontal_units).unwrap_or(Unit::Picas);
    d.unit = units;
    let fm = |v: f64| json!(format_measure(v, units));
    let shown = json!({
        "columns": o.columns, "gutter": fm(o.gutter),
        "insetTop": fm(o.inset[0]), "insetLeft": fm(o.inset[1]), "insetBottom": fm(o.inset[2]), "insetRight": fm(o.inset[3]),
        "verticalJustification": serde_json::to_value(o.vertical_justification).unwrap_or(Value::Null),
        "columnRule": o.column_rule, "columnRuleWeight": format_measure(o.column_rule_weight, Unit::Points), "columnRuleColor": o.column_rule_color,
        "columnRuleTint": percent(o.column_rule_tint), "columnRuleTopInset": fm(o.column_rule_top_inset),
        "columnRuleBottomInset": fm(o.column_rule_bottom_inset), "columnRuleOffset": fm(o.column_rule_offset),
    });
    if let Value::Object(m) = &shown {
        for (k, v) in m {
            d.fields.values.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }
    d.text_frame_targets =
        Some(TextFrameTargets { document_uid: owner.map(|st| st.uid), document: owner.map(|st| std::sync::Arc::clone(&st.doc)), ids: targets });
}

/// A 0..1 tint as a percentage ("40", "12.5").
fn percent(t: f32) -> String {
    let s = format!("{:.2}", f64::from(t) * 100.0);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn show_text_frame_options(app: &DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let lang = app.ui.language.clone();
    let tr = |s: &'static str| crate::i18n::tr(&lang, s);
    egui::Grid::new("tfo").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        let label = crate::rtl::label(ui, tr("Number of columns"));
        ui.horizontal(|ui| {
            // Retain raw edits, including returning to the original mixed value.
            // Confirmation still validates the text before editing the document.
            let mut text = d.s("columns");
            let response = ui.add(egui::TextEdit::singleline(&mut text).desired_width(60.0)).labelled_by(label.id);
            if response.changed() {
                d.fields.insert("columns".into(), json!(text));
            }
            if !d.fields.contains_key("_focusColumns") {
                response.request_focus();
                d.fields.insert("_focusColumns".into(), json!(true));
            }
            let mut delta = 0;
            if response.has_focus() {
                delta = ui.input_mut(|input| {
                    let step = if input.modifiers.shift { 10 } else { 1 };
                    let up =
                        input.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowUp) || input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp);
                    let down = input.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowDown)
                        || input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown);
                    (i32::from(up) - i32::from(down)) * step
                });
            }
            if ui.small_button("+").on_hover_text("Increase number of columns").clicked() {
                delta = 1;
            }
            if ui.small_button("−").on_hover_text("Decrease number of columns").clicked() {
                delta = -1;
            }
            if delta != 0 {
                let value = d.n("columns").filter(|v| v.is_finite()).unwrap_or(1.0);
                d.fields.insert("columns".into(), json!((value + f64::from(delta)).round().clamp(1.0, 216.0).to_string()));
            }
        });
        ui.end_row();
        let label = crate::rtl::label(ui, tr("Gutter"));
        text_field_with_label(ui, d, "gutter", 80.0, Some(label.id));
        ui.end_row();
    });
    ui.add_space(6.0);
    crate::rtl::label(ui, egui::RichText::new(tr("Inset spacing")).font(semibold(12.0)));
    egui::Grid::new("tfo_inset").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        for (label, key) in [("Top", "insetTop"), ("Bottom", "insetBottom"), ("Left", "insetLeft"), ("Right", "insetRight")] {
            let label = crate::rtl::label(ui, tr(label));
            text_field_with_label(ui, d, key, 80.0, Some(label.id));
            ui.end_row();
        }
    });
    ui.add_space(6.0);
    egui::Grid::new("tfo_vj").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        crate::rtl::label(ui, tr("Vertical justification"));
        let cur = d.s("verticalJustification");
        egui::ComboBox::from_id_salt("vj").selected_text(crate::rtl::widget(ui, crate::i18n::tr(&lang, &cur))).show_ui(ui, |ui| {
            for v in ["top", "center", "bottom", "justify"] {
                if ui.selectable_label(cur == v, crate::rtl::widget(ui, crate::i18n::tr(&lang, v))).clicked() {
                    d.fields.insert("verticalJustification".into(), json!(v));
                    ui.close();
                }
            }
        });
        ui.end_row();
    });
    ui.add_space(6.0);
    crate::rtl::label(ui, egui::RichText::new(tr("Column Rules")).font(semibold(12.0)));
    check(ui, d, "columnRule", tr("Insert Column Rule"));
    let swatches: Vec<String> = app
        .session
        .active()
        .map(|s| {
            s.doc
                .swatches
                .iter()
                .filter(|w| !matches!(w.value, pagenor_color::swatch::SwatchValue::Gradient { .. }))
                .map(|w| w.name.clone())
                .collect()
        })
        .unwrap_or_default();
    let opts: Vec<(&str, &str)> = swatches.iter().map(|n| (n.as_str(), n.as_str())).collect();
    egui::Grid::new("tfo_rule").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        let label = crate::rtl::label(ui, tr("Weight"));
        text_field_with_label(ui, d, "columnRuleWeight", 70.0, Some(label.id));
        ui.end_row();
        crate::rtl::label(ui, tr("Color"));
        combo(ui, d, "columnRuleColor", &opts);
        ui.end_row();
        for (label, key) in [
            ("Tint %", "columnRuleTint"),
            ("Top Inset", "columnRuleTopInset"),
            ("Bottom Inset", "columnRuleBottomInset"),
            ("Horizontal Offset", "columnRuleOffset"),
        ] {
            let label = crate::rtl::label(ui, tr(label));
            text_field_with_label(ui, d, key, 70.0, Some(label.id));
            ui.end_row();
        }
    });
}

/// Explicit edits include changing a value back to the initially displayed value.
fn edited(d: &Dialog, key: &str) -> bool {
    d.fields.was_edited(key)
}

fn validate_text_frame_options_owner(app: &DesignApp, d: &Dialog) -> Result<(), String> {
    if let Some(targets) = &d.text_frame_targets {
        let Some(st) = app.session.active().filter(|st| Some(st.uid) == targets.document_uid) else {
            return Err("text frame options document is no longer active".into());
        };
        if !targets.document.as_ref().is_some_and(|document| std::sync::Arc::ptr_eq(document, &st.doc)) {
            return Err("text frame options document changed while the dialog was open".into());
        }
        if targets.ids.is_empty() {
            return Err("no text frame selected".into());
        }
    }
    Ok(())
}

fn confirm_text_frame_options(app: &mut DesignApp, d: &mut Dialog) -> Result<Value, String> {
    seed_text_frame_options(app, d);
    let d = &*d;
    let mut p = Map::new();
    let bad = |what: &str| format!("Text Frame Options: {what}");
    if edited(d, "columns") {
        p.insert("columns".into(), json!(d.n("columns").ok_or_else(|| bad("the number of columns is not a number"))?.max(1.0) as u64));
    }
    if edited(d, "gutter") {
        p.insert("gutter".into(), json!(d.m("gutter").ok_or_else(|| bad("the gutter is not a measure"))?));
    }
    let sides = ["insetTop", "insetLeft", "insetBottom", "insetRight"];
    if edited(d, "inset") {
        p.insert("inset".into(), json!(d.m("inset").ok_or_else(|| bad("the inset is not a measure"))?));
    } else if sides.iter().any(|k| edited(d, k)) {
        // Sides left as shown are null: each selected frame keeps its own.
        let mut inset = [None; 4];
        for (v, k) in inset.iter_mut().zip(sides) {
            if edited(d, k) {
                *v = Some(d.m(k).ok_or_else(|| bad("an inset is not a measure"))?);
            }
        }
        p.insert("inset".into(), json!(inset));
    }
    if edited(d, "verticalJustification") {
        p.insert("verticalJustification".into(), json!(d.s("verticalJustification")));
    }
    if edited(d, "columnRule") {
        p.insert("columnRule".into(), json!(d.b("columnRule")));
    }
    if edited(d, "columnRuleWeight") {
        p.insert("columnRuleWeight".into(), json!(d.pt("columnRuleWeight").ok_or_else(|| bad("the column rule weight is not a measure"))?));
    }
    if edited(d, "columnRuleColor") {
        p.insert("columnRuleColor".into(), json!(d.s("columnRuleColor")));
    }
    if edited(d, "columnRuleTint") {
        p.insert("columnRuleTint".into(), json!(d.n("columnRuleTint").ok_or_else(|| bad("the column rule tint is not a number"))? / 100.0));
    }
    for (key, what) in [
        ("columnRuleTopInset", "the column rule top inset is not a measure"),
        ("columnRuleBottomInset", "the column rule bottom inset is not a measure"),
        ("columnRuleOffset", "the column rule offset is not a measure"),
    ] {
        if edited(d, key) {
            p.insert(key.into(), json!(d.m(key).ok_or_else(|| bad(what))?));
        }
    }
    if p.is_empty() {
        return Ok(Value::Null);
    }
    validate_text_frame_options_owner(app, d)?;
    if let Some(targets) = &d.text_frame_targets {
        p.insert("ids".into(), json!(targets.ids));
    }
    app.run("object.textFrameOptions", Value::Object(p))
}

/// File › Document Setup, filled from the document.
/// The active document's ruler unit (picas without a document).
fn doc_unit(app: &DesignApp) -> Unit {
    app.session.active().map(|s| s.doc.settings.horizontal_units).unwrap_or(Unit::Picas)
}

/// Layout › Create Guides…: guides go on the page in view (or the parent page being edited), not
/// on the first page, and the gutters are typed in the document's ruler unit.
pub fn open_create_guides(app: &mut DesignApp) {
    let unit = doc_unit(app);
    let Some((spread, page)) = crate::canvas::current_spread_page(app) else { return };
    let gutter = json!(format_measure(12.0, unit));
    let where_ = layout_target_description(app, spread, page);
    app.ui.dialog = Some(Dialog::new(
        "createGuides",
        json!({"rows": 0, "columns": 0, "rowGutter": gutter, "columnGutter": gutter, "fitTo": "margins", "removeExisting": false,
            "spread": serde_json::to_value(spread).unwrap_or(json!(0)), "page": page,
            "masterTarget": matches!(spread, pagenor_doc::SpreadRef::Parent(_)), "target": "page", "where": where_}),
    ));
    if let Some(d) = app.ui.dialog.as_mut() {
        d.unit = unit;
    }
}

fn layout_target_description(app: &DesignApp, spread: pagenor_doc::SpreadRef, page: usize) -> String {
    let Some(st) = app.session.active() else { return String::new() };
    match spread {
        pagenor_doc::SpreadRef::Doc(si) => format!("Page {}", app.session.page_label(st.doc.first_page_of_spread(si) + page)),
        pagenor_doc::SpreadRef::Parent(pi) => {
            let Some(master) = st.doc.parents.get(pi) else { return String::new() };
            let name = master.parent.as_ref().map(|i| i.label()).unwrap_or_default();
            let side = master.pages.get(page).map_or("", |p| match p.side {
                pagenor_doc::PageSide::Left => " — left",
                pagenor_doc::PageSide::Right => " — right",
                pagenor_doc::PageSide::Single => "",
            });
            format!("Master {name}{side}")
        }
    }
}

fn layout_target_row(app: &DesignApp, ui: &mut egui::Ui, d: &mut Dialog, all_pages: bool) {
    ui.horizontal(|ui| {
        ui.label(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Apply to")));
        let mut choices = if d.b("masterTarget") {
            vec![("page", "Master page in view"), ("spread", "Master spread")]
        } else {
            vec![("page", "Page in view"), ("spread", "Whole spread")]
        };
        if all_pages {
            choices.push(("all", "All document pages"));
        }
        combo(ui, d, "target", &choices);
    });
    ui.label(egui::RichText::new(d.s("where")).color(crate::theme::Tokens::get(ui.ctx()).text_dim));
}

/// Layout › Margins and Columns…: the margins and columns of the page in view (or of the parent
/// page while parents are edited), shown and typed in the document's ruler unit.
pub fn open_margins_and_columns(app: &mut DesignApp) {
    let unit = doc_unit(app);
    let parent = crate::canvas::current_master_page(app);
    let cur = crate::canvas::current_page(app).unwrap_or(0);
    let Some(st) = app.session.active() else { return };
    let page = match parent {
        Some((pi, qi)) => st.doc.parents.get(pi).and_then(|s| s.pages.get(qi)),
        None => st.doc.page(cur),
    };
    let Some(pg) = page else { return };
    let (spread, page_index) = parent.map_or_else(
        || st.doc.page_loc(cur).map_or((pagenor_doc::SpreadRef::Doc(0), 0), |(si, qi)| (pagenor_doc::SpreadRef::Doc(si), qi)),
        |(pi, qi)| (pagenor_doc::SpreadRef::Parent(pi), qi),
    );
    let spread_pages: Vec<usize> = if let pagenor_doc::SpreadRef::Doc(si) = spread {
        let first = st.doc.first_page_of_spread(si);
        (first..first + st.doc.spreads.get(si).map_or(0, |sp| sp.pages.len())).collect()
    } else {
        Vec::new()
    };
    let where_ = layout_target_description(app, spread, page_index);
    let fm = |v: f64| json!(format_measure(v, unit));
    let mut f = json!({
        "columns": pg.columns.count, "gutter": fm(pg.columns.gutter),
        "marginTop": fm(pg.margins.top), "marginBottom": fm(pg.margins.bottom),
        "marginInside": fm(pg.margins.inside), "marginOutside": fm(pg.margins.outside),
        "adjustLayout": false, "allPages": false, "page": cur, "spreadPages": spread_pages,
        "masterTarget": parent.is_some(), "target": "page", "where": where_,
    });
    if let Some((pi, qi)) = parent {
        f["parent"] = st.doc.parents.get(pi).and_then(|p| p.parent.as_ref()).map_or(Value::Null, |p| json!(p.prefix));
        f["parentPage"] = json!(qi);
        f["parentSide"] = json!(match pg.side {
            pagenor_doc::PageSide::Left => "left",
            pagenor_doc::PageSide::Right => "right",
            pagenor_doc::PageSide::Single => "all",
        });
    }
    app.ui.dialog = Some(Dialog::new("marginsAndColumns", f));
    if let Some(d) = app.ui.dialog.as_mut() {
        d.unit = unit;
    }
}

pub fn open_document_setup(app: &mut DesignApp) {
    let Ok(cur) = app.session.execute("layout.documentSetup", &json!({})) else { return };
    let units = app.session.active().map(|s| s.doc.settings.horizontal_units).unwrap_or(Unit::Picas);
    let fm = |v: &Value| json!(format_measure(v.as_f64().unwrap_or(0.0), units));
    let mut f = json!({"intent": cur["intent"], "pages": cur["pages"], "startPage": cur["startPage"], "facingPages": cur["facingPages"],
        "binding": cur["binding"], "width": fm(&cur["width"]), "height": fm(&cur["height"]), "units": units,
        "primaryTextFrame": cur["primaryTextFrame"]});
    for (k, values) in [
        ("margin", ["top", "bottom", "inside", "outside"].map(|e| cur["margins"][e].clone())),
        ("bleed", [0, 1, 2, 3].map(|i| cur["bleed"][i].clone())),
        ("slug", [0, 1, 2, 3].map(|i| cur["slug"][i].clone())),
    ] {
        for (e, v) in SETUP_EDGES.iter().zip(&values) {
            f[format!("{k}{e}")] = fm(v);
        }
        let first = values[0].as_f64();
        f[format!("{k}Linked")] = json!(values.iter().all(|v| v.as_f64() == first));
    }
    // The margins as shown: OK applies them to every page only when they were edited.
    f["marginsShown"] = json!(SETUP_EDGES.map(|e| f[format!("margin{e}")].clone()));
    // The size as shown: OK sends it only when edited, so resized pages and parents keep theirs.
    f["widthShown"] = f["width"].clone();
    f["heightShown"] = f["height"].clone();
    let mut d = Dialog::new("documentSetup", f);
    d.unit = units;
    app.ui.dialog = Some(d);
}

/// The edges of Document Setup's margins, bleed and slug (field suffixes).
const SETUP_EDGES: [&str; 4] = ["Top", "Bottom", "Inside", "Outside"];

/// The units Document Setup shows its measures in (the document's horizontal units).
fn setup_units(d: &Dialog) -> Unit {
    d.fields.get("units").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or(Unit::Picas)
}

/// A Document Setup measure in points, read as every dialog reads its measures.
fn setup_measure(d: &Dialog, key: &str) -> Option<f64> {
    let value = match d.fields.get(key)? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => parse_measure(s, setup_units(d)).ok(),
        _ => None,
    };
    value.filter(|v| v.is_finite())
}

/// A measure field with up/down arrows (a point, or a millimetre in metric units, a step); true
/// when its value changed.
fn setup_spin(ui: &mut egui::Ui, d: &mut Dialog, key: &str, width: f32, min: f64) -> bool {
    let t = crate::theme::Tokens::get(ui.ctx());
    let h = 22.0;
    let (r, _) = ui.allocate_exact_size(egui::vec2(width, h), egui::Sense::hover());
    ui.painter().rect(r, 2.0, t.input, egui::Stroke::new(1.0, t.field_border), egui::StrokeKind::Inside);
    let seg = egui::Rect::from_min_size(r.min, egui::vec2(18.0, h));
    ui.painter().line_segment([seg.right_top(), seg.right_bottom()], egui::Stroke::new(1.0, t.field_border));
    let units = setup_units(d);
    let step = if matches!(units, Unit::Millimeters | Unit::Centimeters) { pagenor_geom::units::PT_PER_MM } else { 1.0 };
    let mut changed = false;
    for (dir, half) in [
        (1.0, egui::Rect::from_min_max(seg.min, egui::pos2(seg.max.x, seg.center().y))),
        (-1.0, egui::Rect::from_min_max(egui::pos2(seg.min.x, seg.center().y), seg.max)),
    ] {
        let resp = ui.interact(half, ui.id().with((key, dir < 0.0)), egui::Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(half.shrink(1.0), 1.0, t.hover);
        }
        let c = half.center();
        let y = 2.5 * dir as f32;
        ui.painter().add(egui::Shape::line(
            vec![egui::pos2(c.x - 3.5, c.y + y / 2.0), egui::pos2(c.x, c.y - y / 2.0), egui::pos2(c.x + 3.5, c.y + y / 2.0)],
            egui::Stroke::new(1.2, t.icon),
        ));
        if resp.clicked() {
            let v = (setup_measure(d, key).unwrap_or(min) + dir * step).clamp(min, 15552.0);
            d.fields.insert(key.into(), json!(format_measure(v, units)));
            changed = true;
        }
    }
    let text = egui::Rect::from_min_max(egui::pos2(seg.right() + 5.0, r.top() + 1.0), egui::pos2(r.right() - 3.0, r.bottom() - 1.0));
    let mut s = d.s(key);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let resp = child.add(egui::TextEdit::singleline(&mut s).id(ui.id().with((key, "text"))).frame(egui::Frame::NONE).desired_width(text.width()));
    if resp.changed() {
        d.fields.insert(key.into(), Value::String(s));
        changed = true;
    }
    changed
}

/// A caption ending at the field it names (`Width:` [ ]), `width` wide.
fn setup_caption(ui: &mut egui::Ui, text: &str, width: f32) {
    let rtl = ui.layout().prefer_right_to_left();
    let layout = if rtl { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::right_to_left(egui::Align::Center) };
    ui.allocate_ui_with_layout(egui::vec2(width, 22.0), layout, |ui| {
        ui.set_width(width);
        crate::rtl::label(ui, text);
    });
}

/// A row that runs right to left in a right-to-left interface.
fn setup_row<R>(ui: &mut egui::Ui, rtl: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let layout = if rtl { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 24.0), layout, add).inner
}

/// An outlined group of options.
fn setup_group(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let t = crate::theme::Tokens::get(ui.ctx());
    egui::Frame::NONE.stroke(egui::Stroke::new(1.0, t.divider)).corner_radius(3.0).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 6.0;
        add(ui);
    });
}

/// The link beside a group's four edges: keeps them equal (linking makes them the first's).
fn setup_link(ui: &mut egui::Ui, lang: &str, d: &mut Dialog, group: &str, changed: Option<String>) {
    let key = format!("{group}Linked");
    let linked = d.b(&key);
    let mut source = if linked { changed } else { None };
    let icon = if linked { "link" } else { "link-broken" };
    if crate::widgets::icon_toggle_sized(ui, icon, linked, crate::i18n::tr(lang, "Make all settings the same"), egui::vec2(26.0, 26.0)).clicked() {
        d.fields.insert(key, json!(!linked));
        if !linked {
            source = Some(format!("{group}Top"));
        }
    }
    if let Some(v) = source.and_then(|k| d.fields.get(&k).cloned()) {
        for e in SETUP_EDGES {
            d.fields.insert(format!("{group}{e}"), v.clone());
        }
    }
}

/// File › Document Setup, laid out like InDesign's: intent, pages, start page #, facing pages,
/// then Page Size (preset, width, height, orientation), Margins, Bleed and Slug (each edge, linked or
/// not), and Adjust Layout. Returns true when Adjust Layout was clicked (apply now, objects follow).
fn document_setup(app: &crate::DesignApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    let lang = app.ui.language.as_str();
    let tr = |s: &'static str| crate::i18n::tr(lang, s);
    let rtl = crate::i18n::is_rtl(lang);
    let t = crate::theme::Tokens::get(ui.ctx());
    ui.spacing_mut().item_spacing.y = 6.0;
    let label_w = 130.0;
    setup_row(ui, rtl, |ui| {
        setup_caption(ui, tr("Intent:"), label_w);
        let cur = d.s("intent");
        egui::ComboBox::from_id_salt("ds_intent")
            .selected_text(crate::rtl::widget(
                ui,
                tr(match cur.as_str() {
                    "web" => "Web",
                    "mobile" => "Mobile",
                    _ => "Print",
                }),
            ))
            .width(150.0)
            .show_ui(ui, |ui| {
                for (v, l) in [("print", "Print"), ("web", "Web"), ("mobile", "Mobile")] {
                    if ui.selectable_label(cur == v, crate::rtl::widget(ui, tr(l))).clicked() {
                        d.fields.insert("intent".into(), json!(v));
                    }
                }
            });
    });
    setup_row(ui, rtl, |ui| {
        setup_caption(ui, tr("Number of Pages:"), label_w);
        text_field(ui, d, "pages", 90.0);
        ui.add_space(40.0);
        check(ui, d, "facingPages", tr("Facing Pages"));
    });
    setup_row(ui, rtl, |ui| {
        setup_caption(ui, tr("Start Page #:"), label_w);
        text_field(ui, d, "startPage", 90.0);
        ui.add_space(40.0);
        // Set when the document is made (New Document); shown here, as InDesign does.
        ui.add_enabled_ui(false, |ui| check(ui, d, "primaryTextFrame", tr("Primary Text Frame")));
    });
    setup_row(ui, rtl, |ui| {
        setup_caption(ui, tr("Binding:"), label_w);
        let right_to_left = d.s("binding") == "rightToLeft";
        egui::ComboBox::from_id_salt("ds_binding")
            .selected_text(crate::rtl::widget(ui, tr(if right_to_left { "Right to Left" } else { "Left to Right" })))
            .width(150.0)
            .show_ui(ui, |ui| {
                for (v, l) in [("leftToRight", "Left to Right"), ("rightToLeft", "Right to Left")] {
                    if ui.selectable_label((v == "rightToLeft") == right_to_left, crate::rtl::widget(ui, tr(l))).clicked() {
                        d.fields.insert("binding".into(), json!(v));
                    }
                }
            });
    });
    ui.add_space(4.0);
    // Page Size.
    let (w, h) = (setup_measure(d, "width").unwrap_or(612.0), setup_measure(d, "height").unwrap_or(792.0));
    let preset = pagenor_doc::build::PRESETS
        .iter()
        .find(|p| ((p.width - w).abs() < 0.5 && (p.height - h).abs() < 0.5) || ((p.width - h).abs() < 0.5 && (p.height - w).abs() < 0.5))
        .map_or_else(|| tr("Custom").to_string(), |p| tr(p.name).to_string());
    setup_group(ui, |ui| {
        setup_row(ui, rtl, |ui| {
            crate::rtl::label(ui, egui::RichText::new(tr("Page Size:")).color(t.text_strong));
            egui::ComboBox::from_id_salt("ds_preset").selected_text(crate::rtl::widget(ui, &preset)).width(260.0).show_ui(ui, |ui| {
                for p in pagenor_doc::build::PRESETS {
                    if ui.selectable_label(tr(p.name) == preset, crate::rtl::widget(ui, tr(p.name))).clicked() {
                        // Keep the orientation; the preset's size in the document's units.
                        let units = setup_units(d);
                        let (pw, ph) = if w > h { (p.width.max(p.height), p.width.min(p.height)) } else { (p.width, p.height) };
                        d.fields.insert("width".into(), json!(format_measure(pw, units)));
                        d.fields.insert("height".into(), json!(format_measure(ph, units)));
                    }
                }
            });
        });
        setup_row(ui, rtl, |ui| {
            setup_caption(ui, tr("Width:"), 70.0);
            setup_spin(ui, d, "width", 130.0, 1.0);
            ui.add_space(30.0);
            crate::rtl::label(ui, tr("Orientation:"));
            for (icon, tip, portrait) in [("orient-portrait", "Portrait", true), ("orient-landscape", "Landscape", false)] {
                let on = (h >= w) == portrait;
                if crate::widgets::icon_toggle_sized(ui, icon, on, tr(tip), egui::vec2(26.0, 26.0)).clicked() && !on {
                    let (fw, fh) = (d.s("width"), d.s("height"));
                    d.fields.insert("width".into(), json!(fh));
                    d.fields.insert("height".into(), json!(fw));
                }
            }
        });
        setup_row(ui, rtl, |ui| {
            setup_caption(ui, tr("Height:"), 70.0);
            setup_spin(ui, d, "height", 130.0, 1.0);
        });
    });
    ui.add_space(4.0);
    // Margins: two columns beside a link.
    setup_group(ui, |ui| {
        setup_row(ui, rtl, |ui| {
            crate::rtl::label(ui, egui::RichText::new(tr("Margins")).color(t.text_strong));
        });
        let facing = d.b("facingPages");
        let (inside, outside) = if facing { ("Inside:", "Outside:") } else { ("Left:", "Right:") };
        let mut changed = None;
        setup_row(ui, rtl, |ui| {
            ui.vertical(|ui| {
                for (a, b) in [("Top:", "Top"), ("Bottom:", "Bottom")] {
                    setup_row(ui, rtl, |ui| {
                        setup_caption(ui, tr(a), 70.0);
                        if setup_spin(ui, d, &format!("margin{b}"), 120.0, 0.0) {
                            changed = Some(format!("margin{b}"));
                        }
                    });
                }
            });
            ui.add_space(4.0);
            setup_link(ui, lang, d, "margin", changed.take());
            ui.add_space(4.0);
            ui.vertical(|ui| {
                for (a, b) in [(inside, "Inside"), (outside, "Outside")] {
                    setup_row(ui, rtl, |ui| {
                        setup_caption(ui, tr(a), 70.0);
                        if setup_spin(ui, d, &format!("margin{b}"), 120.0, 0.0) {
                            changed = Some(format!("margin{b}"));
                        }
                    });
                }
            });
        });
        if changed.is_some() {
            setup_link_follow(d, "margin", changed);
        }
    });
    ui.add_space(4.0);
    // Bleed and Slug: a column per edge, a row (and a link) each.
    egui::CollapsingHeader::new(crate::rtl::widget(ui, egui::RichText::new(tr("Bleed and Slug")).color(t.text_strong)))
        .id_salt("ds_bleed_slug")
        .default_open(true)
        .show(ui, |ui| {
            egui::Grid::new("ds_bleed").num_columns(6).spacing([8.0, 6.0]).show(ui, |ui| {
                ui.label("");
                for e in SETUP_EDGES {
                    ui.add_sized([96.0, 18.0], egui::Label::new(crate::rtl::widget(ui, egui::RichText::new(tr(e)).color(t.text_strong))));
                }
                ui.end_row();
                for (k, l) in [("bleed", "Bleed:"), ("slug", "Slug:")] {
                    crate::rtl::label(ui, tr(l));
                    let mut changed = None;
                    for e in SETUP_EDGES {
                        let key = format!("{k}{e}");
                        let mut v = d.s(&key);
                        if ui.add_sized([96.0, 22.0], egui::TextEdit::singleline(&mut v)).changed() {
                            d.fields.insert(key.clone(), Value::String(v));
                            changed = Some(key);
                        }
                    }
                    setup_link(ui, lang, d, k, changed);
                    ui.end_row();
                }
            });
        });
    ui.add_space(6.0);
    // Adjust Layout: apply with objects following the new page size and margins.
    let mut adjust = false;
    setup_group(ui, |ui| {
        setup_row(ui, rtl, |ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
            ui.painter().circle_stroke(r.center(), 8.0, egui::Stroke::new(1.2, t.icon));
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "i", egui::FontId::proportional(12.0), t.icon);
            crate::rtl::label(ui, tr("Adjust page elements to document changes"));
            let layout = if rtl { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::right_to_left(egui::Align::Center) };
            ui.with_layout(layout, |ui| {
                let button = egui::Button::new(crate::rtl::widget(ui, tr("Adjust Layout"))).corner_radius(12.0).min_size(egui::vec2(120.0, 24.0));
                if ui.add(button).on_hover_text(tr("Apply the changes; objects follow the new page size and margins")).clicked() {
                    adjust = true;
                }
            });
        });
    });
    if adjust {
        d.fields.insert("adjustLayout".into(), json!(true));
    }
    adjust
}

/// A linked group's edges follow the one that `changed`.
fn setup_link_follow(d: &mut Dialog, group: &str, changed: Option<String>) {
    if !d.b(&format!("{group}Linked")) {
        return;
    }
    if let Some(v) = changed.and_then(|k| d.fields.get(&k).cloned()) {
        for e in SETUP_EDGES {
            d.fields.insert(format!("{group}{e}"), v.clone());
        }
    }
}

/// Document Setup's OK: `layout.documentSetup` with what was typed; a value that can't be read is
/// refused before anything changes. The margins (the first page's, shown) go to every page only
/// when they were edited, so pages keep their own margins otherwise.
fn confirm_document_setup(app: &mut DesignApp, d: &Dialog) -> Result<Value, String> {
    let measure = |key: &str| setup_measure(d, key).ok_or_else(|| format!("{key}: not a measure"));
    let edges = |group: &str| -> Result<Vec<f64>, String> { SETUP_EDGES.iter().map(|e| measure(&format!("{group}{e}"))).collect() };
    let count = |key: &str| {
        d.n(key)
            .filter(|n| n.is_finite() && *n >= 1.0 && n.fract() == 0.0 && *n <= if key == "pages" { 9999.0 } else { 99999.0 })
            .map(|n| n as u64)
            .ok_or_else(|| format!("{key}: a whole number from 1"))
    };
    let margins = edges("margin")?;
    let shown = d.fields.get("marginsShown").and_then(Value::as_array);
    let edited = SETUP_EDGES.iter().enumerate().any(|(i, e)| shown.and_then(|s| s.get(i)) != d.fields.get(&format!("margin{e}")));
    let mut p = json!({"intent": d.s("intent"), "pages": count("pages")?, "startPage": count("startPage")?, "facingPages": d.b("facingPages"),
        "binding": d.s("binding"),
        "bleed": edges("bleed")?, "slug": edges("slug")?, "adjustLayout": d.b("adjustLayout")});
    for key in ["width", "height"] {
        let value = measure(key)?;
        // A different unit or equivalent numeric spelling is not a size edit.
        if setup_measure(d, &format!("{key}Shown")).is_none_or(|shown| (value - shown).abs() > 1e-6) {
            p[key] = json!(value);
        }
    }
    if edited {
        p["margins"] = json!({"top": margins[0], "bottom": margins[1], "inside": margins[2], "outside": margins[3]});
    }
    app.run("layout.documentSetup", p)
}

/// Preferences: a section list and the section's options. Application options always; units and
/// increments when a document is open (InDesign keeps those with the document).
fn preferences(app: &crate::DesignApp, ui: &mut egui::Ui, d: &mut Dialog, max_height: f32) {
    let has_doc = d.fields.contains_key("horizontalUnits");
    let sections: &[(&str, &str)] = if has_doc {
        &[
            ("general", "General"),
            ("interface", "Interface"),
            ("uiScaling", "UI Scaling"),
            ("type", "Type"),
            ("advancedType", "Advanced Type"),
            ("composition", "Composition"),
            ("units", "Units & Increments"),
            ("grids", "Grids"),
            ("guides", "Guides & Pasteboard"),
            ("dictionary", "Dictionary"),
            ("spelling", "Spelling"),
            ("autocorrect", "Autocorrect"),
            ("notes", "Notes"),
            ("trackChanges", "Track Changes"),
            ("storyEditor", "Story Editor Display"),
            ("display", "Display Performance"),
            ("black", "Appearance of Black"),
            ("files", "File Handling"),
        ]
    } else {
        &[
            ("general", "General"),
            ("interface", "Interface"),
            ("uiScaling", "UI Scaling"),
            ("type", "Type"),
            ("composition", "Composition"),
            ("spelling", "Spelling"),
            ("autocorrect", "Autocorrect"),
            ("notes", "Notes"),
            ("trackChanges", "Track Changes"),
            ("storyEditor", "Story Editor Display"),
            ("display", "Display Performance"),
            ("files", "File Handling"),
        ]
    };
    let cur = d.s("section");
    ui.horizontal_top(|ui| {
        // Bound both panes independently so selecting a lower section keeps its options visible.
        let height = max_height.min(440.0);
        ui.set_min_height(240.0_f32.min(height));
        ui.set_max_height(height);
        ui.vertical(|ui| {
            ui.set_width(150.0);
            egui::ScrollArea::vertical().id_salt("preferences_sections").min_scrolled_height(1.0).max_height(height).show(ui, |ui| {
                for (id, label) in sections {
                    if ui.selectable_label(cur == *id, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label))).clicked() {
                        d.fields.insert("section".into(), json!(id));
                    }
                }
            });
        });
        ui.separator();
        ui.vertical(|ui| {
            ui.set_min_width(300.0);
            egui::ScrollArea::vertical().id_salt(("preferences_options", &cur)).min_scrolled_height(1.0).max_height(height).show(ui, |ui| match cur
                .as_str()
            {
                "dictionary" => {
                    ui.label(crate::rtl::widget(
                        ui,
                        egui::RichText::new(crate::i18n::tr(&app.ui.language, "User Dictionary (this document)")).font(semibold(12.0)),
                    ));
                    crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Words, one per line:"));
                    let mut t = d.s("userWords");
                    if egui::ScrollArea::vertical()
                        .max_height(170.0)
                        .show(ui, |ui| ui.add(egui::TextEdit::multiline(&mut t).desired_rows(8).desired_width(280.0)))
                        .inner
                        .changed()
                    {
                        d.fields.insert("userWords".into(), json!(t));
                    }
                }
                "spelling" => {
                    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Dynamic Spelling")).font(semibold(12.0)));
                    check(ui, d, "dynamicSpelling", crate::i18n::tr(&app.ui.language, "Enable Dynamic Spelling (underline misspelled words)"));
                }
                "autocorrect" => {
                    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Options")).font(semibold(12.0)));
                    check(ui, d, "autocorrect", crate::i18n::tr(&app.ui.language, "Enable Autocorrect"));
                    ui.add_space(6.0);
                    crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Misspelled word → Correction (one per line):"));
                    let mut t = d.s("autocorrectText");
                    if egui::ScrollArea::vertical()
                        .max_height(150.0)
                        .show(ui, |ui| ui.add(egui::TextEdit::multiline(&mut t).desired_rows(8).desired_width(280.0)))
                        .inner
                        .changed()
                    {
                        d.fields.insert("autocorrectText".into(), json!(t));
                    }
                }
                "notes" => {
                    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Options")).font(semibold(12.0)));
                    check(ui, d, "showNoteAnchors", crate::i18n::tr(&app.ui.language, "Show Note Anchors in Layout View"));
                }
                "trackChanges" => {
                    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Show")).font(semibold(12.0)));
                    check(ui, d, "showAddedText", crate::i18n::tr(&app.ui.language, "Added Text (highlighted)"));
                }
                "storyEditor" => {
                    ui.label(crate::rtl::widget(
                        ui,
                        egui::RichText::new(crate::i18n::tr(&app.ui.language, "Text Display Options")).font(semibold(12.0)),
                    ));
                    ui.horizontal(|ui| {
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Font Size:"));
                        let mut v = d.n("storyEditorSize").unwrap_or(14.0);
                        if ui.add(egui::Slider::new(&mut v, 8.0..=36.0).step_by(1.0).suffix(" pt")).changed() {
                            d.fields.insert("storyEditorSize".into(), json!(v));
                        }
                    });
                }
                "files" => {
                    ui.label(crate::rtl::widget(
                        ui,
                        egui::RichText::new(crate::i18n::tr(&app.ui.language, "Document Recovery Data")).font(semibold(12.0)),
                    ));
                    ui.horizontal(|ui| {
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Save recovery data every:"));
                        let mut v = d.n("recoveryMinutes").unwrap_or(0.5);
                        if ui.add(egui::DragValue::new(&mut v).range(0.1..=60.0).speed(0.1).suffix(" min")).changed() {
                            d.fields.insert("recoveryMinutes".into(), json!(v));
                        }
                    });
                }
                "type" => {
                    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Type Options")).font(semibold(12.0)));
                    check(ui, d, "typographersQuotes", crate::i18n::tr(&app.ui.language, "Use Typographer's Quotes"));
                    check(ui, d, "showFontNamesInEnglish", crate::i18n::tr(&app.ui.language, "Show Font Names in English"));
                    ui.add_space(6.0);
                    ui.label(crate::rtl::widget(
                        ui,
                        egui::RichText::new(crate::i18n::tr(&app.ui.language, "Smart Text Reflow")).font(semibold(12.0)),
                    ));
                    check(
                        ui,
                        d,
                        "smartTextReflow",
                        crate::i18n::tr(&app.ui.language, "Add and remove pages as the primary text frame's story grows and shrinks"),
                    );
                }
                "composition" => {
                    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Highlight")).font(semibold(12.0)));
                    check(ui, d, "highlightKeeps", crate::i18n::tr(&app.ui.language, "Keep Violations"));
                    check(ui, d, "highlightHj", crate::i18n::tr(&app.ui.language, "H&J Violations"));
                    check(ui, d, "highlightCustomTracking", crate::i18n::tr(&app.ui.language, "Custom Tracking/Kerning"));
                    check(ui, d, "highlightSubstitutedFonts", crate::i18n::tr(&app.ui.language, "Substituted Fonts"));
                    if d.fields.contains_key("glyphFallback") {
                        ui.add_space(6.0);
                        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Missing Glyphs")).font(semibold(12.0)));
                        check(ui, d, "glyphFallback", crate::i18n::tr(&app.ui.language, "Draw Missing Glyphs from Fallback Fonts"));
                    }
                }
                "advancedType" => {
                    ui.label(crate::rtl::widget(
                        ui,
                        egui::RichText::new(crate::i18n::tr(&app.ui.language, "Character Settings")).font(semibold(12.0)),
                    ));
                    egui::Grid::new("pref_adv").num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
                        ui.label("");
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Size"));
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Position"));
                        ui.end_row();
                        for (k, l) in [("superscript", "Superscript:"), ("subscript", "Subscript:")] {
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, l));
                            for f in ["Size", "Position"] {
                                ui.horizontal(|ui| {
                                    text_field(ui, d, &format!("adv.{k}{f}"), 50.0);
                                    ui.label("%");
                                });
                            }
                            ui.end_row();
                        }
                    });
                }
                "black" => {
                    ui.label(crate::rtl::widget(
                        ui,
                        egui::RichText::new(crate::i18n::tr(&app.ui.language, "Options for Black on RGB and Grayscale Devices")).font(semibold(12.0)),
                    ));
                    ui.horizontal(|ui| {
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "On Screen:"));
                        let rich = d.b("richBlack");
                        egui::ComboBox::from_id_salt("pref_black")
                            .selected_text(crate::rtl::widget(
                                ui,
                                crate::i18n::tr(
                                    &app.ui.language,
                                    if rich { "Display All Blacks as Rich Black" } else { "Display All Blacks Accurately" },
                                ),
                            ))
                            .width(240.0)
                            .show_ui(ui, |ui| {
                                for (v, l) in [(false, "Display All Blacks Accurately"), (true, "Display All Blacks as Rich Black")] {
                                    if ui.selectable_label(v == rich, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, l))).clicked() {
                                        d.fields.insert("richBlack".into(), json!(v));
                                    }
                                }
                            });
                    });
                    ui.horizontal(|ui| {
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Printing / Exporting:"));
                        let rich = d.b("richBlackOutput");
                        egui::ComboBox::from_id_salt("pref_black_out")
                            .selected_text(crate::rtl::widget(
                                ui,
                                crate::i18n::tr(
                                    &app.ui.language,
                                    if rich { "Output All Blacks as Rich Black" } else { "Output All Blacks Accurately" },
                                ),
                            ))
                            .width(240.0)
                            .show_ui(ui, |ui| {
                                for (v, l) in [(false, "Output All Blacks Accurately"), (true, "Output All Blacks as Rich Black")] {
                                    if ui.selectable_label(v == rich, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, l))).clicked() {
                                        d.fields.insert("richBlackOutput".into(), json!(v));
                                    }
                                }
                            });
                    });
                    if d.fields.contains_key("overprintBlack") {
                        ui.add_space(6.0);
                        ui.label(crate::rtl::widget(
                            ui,
                            egui::RichText::new(crate::i18n::tr(&app.ui.language, "[Black] Overprint")).font(semibold(12.0)),
                        ));
                        check(ui, d, "overprintBlack", crate::i18n::tr(&app.ui.language, "Overprint [Black] Swatch at 100%"));
                    }
                }
                "interface" => {
                    crate::appearance::preferences_rows(&app.ui.language, ui, d);
                    crate::rtl::label(ui, egui::RichText::new("Panels").font(semibold(12.0)));
                    ui.horizontal(|ui| {
                        crate::rtl::label(ui, "Tools Panel:");
                        translated_combo(&app.ui.language, ui, d, "toolsColumns", &[("single", "Single Column"), ("double", "Double Column")]);
                    });
                    ui.horizontal(|ui| {
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Control panel"));
                        translated_combo(&app.ui.language, ui, d, "controlBarDock", &[("top", "Dock at Top"), ("bottom", "Dock at Bottom")]);
                    });
                }
                "uiScaling" => {
                    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "UI Scaling")).font(semibold(12.0)));
                    ui.horizontal(|ui| {
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "UI Size:"));
                        let mut v = d.n("uiScale").unwrap_or(100.0);
                        if ui.add(egui::Slider::new(&mut v, 50.0..=200.0).step_by(5.0).suffix("%")).changed() {
                            d.fields.insert("uiScale".into(), json!(v));
                        }
                    });
                }
                "grids" => {
                    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Baseline Grid")).font(semibold(12.0)));
                    egui::Grid::new("pref_bg").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Color:"));
                        color_field(ui, d, "bg.color");
                        ui.end_row();
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Start:"));
                        text_field(ui, d, "bg.start", 80.0);
                        ui.end_row();
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Relative To:"));
                        let cur = d.s("bg.relativeTo");
                        egui::ComboBox::from_id_salt("bg_rel")
                            .selected_text(crate::rtl::widget(
                                ui,
                                crate::i18n::tr(&app.ui.language, if cur == "topMargin" { "Top Margin" } else { "Top of Page" }),
                            ))
                            .show_ui(ui, |ui| {
                                for (v, l) in [("topOfPage", "Top of Page"), ("topMargin", "Top Margin")] {
                                    if ui.selectable_label(cur == v, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, l))).clicked() {
                                        d.fields.insert("bg.relativeTo".into(), json!(v));
                                    }
                                }
                            });
                        ui.end_row();
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Increment Every:"));
                        text_field(ui, d, "bg.increment", 80.0);
                        ui.end_row();
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "View Threshold:"));
                        ui.horizontal(|ui| {
                            text_field(ui, d, "bg.viewThreshold", 50.0);
                            ui.label("%");
                        });
                        ui.end_row();
                    });
                    ui.add_space(6.0);
                    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Document Grid")).font(semibold(12.0)));
                    egui::Grid::new("pref_grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Color:"));
                        color_field(ui, d, "grid.color");
                        ui.end_row();
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Horizontal Gridline Every:"));
                        text_field(ui, d, "grid.horizontal", 80.0);
                        ui.end_row();
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Vertical Gridline Every:"));
                        text_field(ui, d, "grid.vertical", 80.0);
                        ui.end_row();
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Subdivisions:"));
                        text_field(ui, d, "grid.subdivisions", 50.0);
                        ui.end_row();
                    });
                    check(ui, d, "grid.inBack", crate::i18n::tr(&app.ui.language, "Grids in Back"));
                }
                "guides" => {
                    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Color")).font(semibold(12.0)));
                    egui::Grid::new("pref_guides").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                        for (k, l) in [("marginColor", "Margins:"), ("columnColor", "Columns:"), ("bleedColor", "Bleed:"), ("slugColor", "Slug:")] {
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, l));
                            color_field(ui, d, k);
                            ui.end_row();
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(crate::rtl::widget(
                        ui,
                        egui::RichText::new(crate::i18n::tr(&app.ui.language, "Pasteboard Options")).font(semibold(12.0)),
                    ));
                    egui::Grid::new("pref_pb").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Horizontal Margins:"));
                        text_field(ui, d, "pasteboard.h", 80.0);
                        ui.end_row();
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Vertical Margins:"));
                        text_field(ui, d, "pasteboard.v", 80.0);
                        ui.end_row();
                    });
                    ui.add_space(6.0);
                    check(ui, d, "snap.alignEdges", "Align to Object Edges");
                    check(ui, d, "snap.alignCenters", "Align to Object Centers");
                    check(ui, d, "snap.dimensions", "Smart Dimensions");
                    check(ui, d, "snap.spacing", "Smart Spacing");
                    ui.horizontal(|ui| {
                        ui.label("Snap to Zone");
                        let mut zone = d.n("snap.zone").filter(|z| z.is_finite()).unwrap_or(4.0);
                        if ui.add(egui::DragValue::new(&mut zone).speed(0.1)).changed() {
                            d.fields.insert("snap.zone".into(), json!(zone));
                        }
                    });
                }
                "display" => {
                    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Options")).font(semibold(12.0)));
                    let cur = d.s("displayQuality");
                    ui.horizontal(|ui| {
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Default View:"));
                        egui::ComboBox::from_id_salt("pref_dq")
                            .selected_text(match cur.as_str() {
                                "fast" => crate::i18n::tr(&app.ui.language, "Fast"),
                                "typical" => crate::i18n::tr(&app.ui.language, "Typical"),
                                _ => crate::i18n::tr(&app.ui.language, "High Quality"),
                            })
                            .show_ui(ui, |ui| {
                                for (v, l) in [("fast", "Fast"), ("typical", "Typical"), ("high", "High Quality")] {
                                    if ui.selectable_label(cur == v, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, l))).clicked() {
                                        d.fields.insert("displayQuality".into(), json!(v));
                                    }
                                }
                            });
                    });
                }
                "units" => {
                    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Ruler Units")).font(semibold(12.0)));
                    egui::Grid::new("pref_units").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                        for (key, label) in [("horizontalUnits", "Horizontal:"), ("verticalUnits", "Vertical:")] {
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, label));
                            let cur: Unit = d.fields.get(key).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
                            egui::ComboBox::from_id_salt(key)
                                .selected_text(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, cur.label())))
                                .width(140.0)
                                .show_ui(ui, |ui| {
                                    for u in Unit::ALL {
                                        if ui
                                            .selectable_label(u == cur, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, u.label())))
                                            .clicked()
                                        {
                                            d.fields.insert(key.into(), json!(u));
                                        }
                                    }
                                });
                            ui.end_row();
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(crate::rtl::widget(
                        ui,
                        egui::RichText::new(crate::i18n::tr(&app.ui.language, "Keyboard Increments")).font(semibold(12.0)),
                    ));
                    ui.horizontal(|ui| {
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Cursor Key:"));
                        text_field(ui, d, "keyboardIncrement", 80.0);
                    });
                }
                _ => {
                    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "When Scaling")).font(semibold(12.0)));
                    check(ui, d, "scaleStrokes", crate::i18n::tr(&app.ui.language, "Include Stroke Weight"));
                    ui.add_space(6.0);
                    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Transform")).font(semibold(12.0)));
                    check(ui, d, "dimensionsIncludeStroke", crate::i18n::tr(&app.ui.language, "Dimensions Include Stroke Weight"));
                    check(ui, d, "transformationsAreTotals", crate::i18n::tr(&app.ui.language, "Transformations are Totals"));
                    ui.add_space(6.0);
                    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Page Numbering")).font(semibold(12.0)));
                    check(ui, d, "absolutePageNumbers", crate::i18n::tr(&app.ui.language, "Absolute Numbering (instead of Section Numbering)"));
                }
            });
        });
    });
}

/// An `[r, g, b]` field edited with a colour button.
fn color_field(ui: &mut egui::Ui, d: &mut Dialog, key: &str) {
    let v: [u8; 3] = d.fields.get(key).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or([128, 128, 128]);
    let mut c = v;
    if egui::color_picker::color_edit_button_srgb(ui, &mut c).changed() {
        d.fields.insert(key.into(), json!(c));
    }
}

fn check(ui: &mut egui::Ui, d: &mut Dialog, key: &str, label: &str) {
    let mut b = d.b(key);
    if ui.checkbox(&mut b, crate::rtl::widget(ui, label)).changed() {
        d.fields.insert(key.into(), Value::Bool(b));
    }
}

pub fn show(app: &mut DesignApp, ctx: &egui::Context) {
    if crate::pdf_export_job::show(app, ctx) {
        return;
    }
    let Some(mut d) = app.ui.dialog.clone() else { return };
    let text_frame_popup_focused = d.id == "textFrameOptions"
        && egui::Popup::is_any_open(ctx)
        && ctx
            .memory(|m| m.focused().zip(m.top_modal_layer()))
            .is_some_and(|(focused, modal)| ctx.read_response(focused).is_some_and(|r| r.layer_id != modal));
    let text_frame_enter =
        d.id == "textFrameOptions" && !text_frame_popup_focused && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    // Enter and Escape belong to an open popup (a menu, a name field) rather than the dialog.
    // Read before the dialog draws: a popup closed by this frame's Escape is still open here.
    let popup_open = egui::Popup::is_any_open(ctx) || d.fields.get(FORMAT_EDIT).is_some_and(Value::is_object);
    let mut result: Option<bool> = None;
    // An open dropdown owns Enter only while focus is in its popup layer.
    // Tab can move focus back to the dialog's checkbox or Cancel button.

    // Otherwise consume Enter before a focused checkbox can toggle again.
    // The footer still lets a focused Cancel button handle that Enter.

    let alert_title = d.s("title");
    let title = match d.id.as_str() {
        "masterNew" => "New Master",
        "masterSettings" => "Master Page Settings",
        "masterText" => "Master Header / Footer",
        "alert" => crate::i18n::tr(&app.ui.language, &alert_title),
        "ruby" => crate::i18n::tr(&app.ui.language, "Ruby"),
        "newDocument" => crate::i18n::tr(&app.ui.language, "New Document"),
        "frameSize" => crate::i18n::tr(&app.ui.language, "Rectangle"),
        "toc" => "Table of Contents",
        "contactSheet" => "Place Contact Sheet",
        "newCover" => "New Book Cover",
        "coverResize" => "Resize Book Cover",
        "movePages" => crate::i18n::tr(&app.ui.language, "Move Pages"),
        "applyMaster" => crate::i18n::tr(&app.ui.language, "Apply Master to Pages"),
        "insertPages" => crate::i18n::tr(&app.ui.language, "Insert Pages"),
        "goToPage" => crate::i18n::tr(&app.ui.language, "Go to Page"),
        "exportPptx" => crate::i18n::tr(&app.ui.language, "Export PowerPoint"),
        "insertTable" => crate::i18n::tr(&app.ui.language, "Create Table"),
        "cellOptions" => crate::i18n::tr(&app.ui.language, "Cell Options"),
        alternating_fills::ID => "Alternating Fills",
        "createGuides" => crate::i18n::tr(&app.ui.language, "Create Guides"),
        "marginsAndColumns" => crate::i18n::tr(&app.ui.language, "Margins and Columns"),
        "textFrameOptions" => crate::i18n::tr(&app.ui.language, "Text Frame Options"),
        "colorTheme" => crate::i18n::tr(&app.ui.language, "Color Theme"),
        "deletePages" => crate::i18n::tr(&app.ui.language, "Warning"),
        "pagesPanelOptions" => crate::i18n::tr(&app.ui.language, "Panel Options"),
        "documentSetup" => crate::i18n::tr(&app.ui.language, "Document Setup"),
        "numberingSection" => crate::i18n::tr(&app.ui.language, "Numbering & Section Options…").trim_end_matches('…'),
        "findChange" => crate::i18n::tr(&app.ui.language, "Find/Change"),
        "paragraphStyleOptions" => crate::i18n::tr(&app.ui.language, "Paragraph Style Options"),
        "deleteParagraphStyle" => crate::i18n::tr(&app.ui.language, "Delete Paragraph Style"),
        "characterStyleOptions" => crate::i18n::tr(&app.ui.language, "Character Style Options"),
        "deleteCharacterStyle" => crate::i18n::tr(&app.ui.language, "Delete Character Style"),
        "footnoteOptions" => crate::i18n::tr(&app.ui.language, "Footnote Options"),
        "paragraphRules" => crate::i18n::tr(&app.ui.language, "Paragraph Rules"),
        "justification" => crate::i18n::tr(&app.ui.language, "Justification"),
        "paragraphLocal" => crate::i18n::tr(
            &app.ui.language,
            match d.s("section").as_str() {
                "span" => "Span Columns",
                "keep" => "Keep Options",
                "bullets" => "Bullets and Numbering",
                _ => "Paragraph Borders and Shading",
            },
        ),
        "insertXref" => crate::i18n::tr(&app.ui.language, "New Cross-Reference"),
        "findFont" => crate::i18n::tr(&app.ui.language, "Find/Replace Font"),
        "fontDiscovery" => crate::i18n::tr(&app.ui.language, "Font Discovery"),
        "polygonSettings" => crate::i18n::tr(&app.ui.language, "Polygon Settings"),
        "userDictionary" => crate::i18n::tr(&app.ui.language, "User Dictionary"),
        "newWorkspace" => crate::i18n::tr(&app.ui.language, "New Workspace"),
        "closeDocument" => crate::i18n::tr(&app.ui.language, "Unsaved Changes"),
        "menus" => crate::i18n::tr(&app.ui.language, "Menu Customization"),
        "importOptions" => crate::i18n::tr(&app.ui.language, "Import Options"),
        "fittingOptions" => crate::i18n::tr(&app.ui.language, "Frame Fitting Options"),
        "qrCode" => crate::i18n::tr(&app.ui.language, "Generate QR Code"),
        "preferences" => crate::i18n::tr(&app.ui.language, "Preferences"),
        "print" => crate::i18n::tr(&app.ui.language, "Print"),
        "pdfImport" => crate::i18n::tr(&app.ui.language, "Place PDF"),
        "bookPdfExport" => crate::i18n::tr(&app.ui.language, "Export Book to PDF"),
        "pdfExport" => crate::i18n::tr(&app.ui.language, "Export PDF"),
        "colorSettings" => crate::i18n::tr(&app.ui.language, "Color Settings"),
        "layerOptions" => crate::i18n::tr(&app.ui.language, "Object Layer Options"),
        crate::effects_dialog::ID => crate::i18n::tr(&app.ui.language, "Effects"),
        "keyboardShortcuts" => crate::i18n::tr(&app.ui.language, "Keyboard Shortcuts"),
        "colorPicker" => crate::i18n::tr(&app.ui.language, "Color Picker"),
        "swatchOptions" => crate::i18n::tr(&app.ui.language, "Swatch Options"),
        "colorGroupOptions" => crate::i18n::tr(&app.ui.language, "Color Group Options"),
        "layerSettings" => crate::i18n::tr(&app.ui.language, "Layer Options"),
        id => match id.strip_prefix("cmd:").and_then(pagenor_engine::find_command) {
            Some(c) => crate::i18n::tr(&app.ui.language, c.label.trim_end_matches('…')),
            None => crate::i18n::tr(&app.ui.language, "Dialog"),
        },
    };
    egui::Modal::new(egui::Id::new("dialog")).show(ctx, |ui| {
        let frame_margin = egui::Frame::popup(ui.style()).total_margin().sum();
        let available = (ctx.content_rect().size() - frame_margin - egui::vec2(16.0, 16.0)).max(egui::Vec2::splat(1.0));
        let preferred_width: f32 = match d.id.as_str() {
            "insertPages" | "applyMaster" | "movePages" => 440.0,
            alternating_fills::ID => 420.0,
            crate::effects_dialog::ID => 680.0,
            "colorPicker" => 580.0,
            "alert" => 440.0,
            "closeDocument" | "deletePages" | "pagesPanelOptions" => 380.0,
            "newDocument" => 960.0,
            "numberingSection" => 560.0,
            _ => 640.0,
        };
        let width = preferred_width.min(available.x);
        ui.set_min_width(if d.id == "footnoteOptions" { width } else { 380.0_f32.min(width) });
        ui.set_max_width(width);
        if crate::i18n::is_rtl(&app.ui.language) {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    crate::rtl::label(ui, egui::RichText::new(title).font(semibold(16.0)));
                });
            });
        } else {
            crate::rtl::label(ui, egui::RichText::new(title).font(semibold(16.0)));
        }
        ui.add_space(10.0);
        // Numbering & Section Options keeps OK and Cancel in a column beside the options, as
        // InDesign does; other dialogs have them in a footer.
        let side_actions = d.id == "numberingSection";
        let footer_height = if side_actions {
            0.0
        } else {
            ui.spacing().interact_size.y.max(ui.text_style_height(&egui::TextStyle::Button) + 2.0 * ui.spacing().button_padding.y)
        };
        let body_height = (available.y - ui.min_size().y - footer_height - 12.0 - 2.0 * ui.spacing().item_spacing.y).max(1.0);
        let mut body_width = width;
        if side_actions {
            // The column is beside the options, not in the layout: keep the window wide enough.
            ui.set_min_width(width);
            body_width = (width - crate::section_options::ACTIONS_W - 12.0).max(1.0);
            let top = ui.cursor().min;
            // On the right in every language, like the other dialogs' OK.
            let column = egui::Rect::from_min_size(
                egui::pos2(top.x + width - crate::section_options::ACTIONS_W, top.y),
                egui::vec2(crate::section_options::ACTIONS_W, 60.0),
            );
            let mut actions = ui.new_child(egui::UiBuilder::new().max_rect(column).layout(egui::Layout::top_down_justified(egui::Align::Center)));
            if let Some(ok) = crate::section_options::actions(app, &mut actions) {
                result = Some(ok);
            }
            if !popup_open && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                result = Some(true);
            }
            if !popup_open && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                result = Some(false);
            }
        }
        // A centred window only offers its body last frame's height: let these grow to their
        // content's height (the screen still caps it). Numbering & Section Options has its
        // options beside its buttons; the Color Picker lays itself out on a fixed canvas, which
        // otherwise shows only its top strip (the field cut off, no values, no hex) behind a
        // scrollbar.
        let min_body = match d.id.as_str() {
            // A stable body keeps the footer fixed when Footnote Options changes tabs.
            "footnoteOptions" => body_height.min(500.0),
            "numberingSection" => body_height.min(crate::section_options::BODY_H),
            "colorPicker" => body_height.min(picker_layout::SIZE.y + 2.0 * ui.spacing().item_spacing.y),
            _ => 1.0,
        };
        egui::ScrollArea::both()
            .id_salt(("dialog_body", &d.id))
            .min_scrolled_width(1.0)
            .min_scrolled_height(min_body)
            .max_width(body_width)
            .max_height(if d.id == "footnoteOptions" { min_body } else { body_height })
            .auto_shrink(if d.id == "footnoteOptions" { [false, false] } else { [true, true] })
            .show(ui, |ui| {
                match d.id.as_str() {
                    "exportPptx" => {
                        for (key, label) in [("pages", "Pages (blank = all):"), ("title", "Title:"), ("author", "Author:")] {
                            ui.horizontal(|ui| {
                                crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, label));
                                text_field(ui, &mut d, key, 230.0);
                            });
                        }
                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Page ranges use positions, for example 1-3,5."));
                        ui.horizontal(|ui| {
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Text layout:"));
                            let cur = d.s("lineBreaks");
                            for (value, label) in [("keep", "Keep Pagenor line breaks"), ("reflow", "Reflow in PowerPoint")] {
                                if ui.selectable_label(cur == value, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label))).clicked() {
                                    d.fields.insert("lineBreaks".into(), json!(value));
                                }
                            }
                        });
                        check(ui, &mut d, "rasterize", crate::i18n::tr(&app.ui.language, "Rasterize unsupported objects"));
                        check(ui, &mut d, "embedFonts", crate::i18n::tr(&app.ui.language, "Embed permitted TrueType fonts"));
                        crate::rtl::label(
                            ui,
                            crate::i18n::tr(&app.ui.language, "Unsupported objects may be approximated; export warnings report the differences."),
                        );
                        if !d.s("error").is_empty() {
                            crate::rtl::label(ui, egui::RichText::new(d.s("error")).color(crate::theme::Tokens::get(ui.ctx()).text_strong));
                        }
                    }
                    "newDocument" => {
                        // A double-clicked preset creates the document at once.
                        let create = crate::new_document::body(app, ui, &mut d, width, body_height);
                        if create {
                            result = Some(true);
                        }
                        if !d.s("error").is_empty() {
                            crate::rtl::label(ui, egui::RichText::new(d.s("error")).color(crate::theme::Tokens::get(ui.ctx()).text_strong));
                        }
                    }
                    "toc" => {
                        ui.horizontal(|ui| {ui.label("Title");text_field(ui,&mut d,"title",260.0);});
                        let scope=d.s("scope");
                        ui.horizontal(|ui| {
                            ui.label("Scope");
                            egui::ComboBox::from_id_salt("toc_scope").selected_text(if scope=="entireBook" {"Entire book"} else {"Current document"}).show_ui(ui,|ui| {
                                for (value,label) in [("currentDocument","Current document"),("entireBook","Entire book")] {
                                    if ui.selectable_label(scope==value,label).clicked() {
                                        d.fields.insert("scope".into(),json!(value));
                                        match app.run("toc.styles",json!({"scope":value})) {Ok(styles)=>{d.fields.insert("styles".into(),styles);d.fields.insert("error".into(),json!(""));},Err(error)=>{d.fields.insert("error".into(),json!(error));}}
                                    }
                                }
                            });
                        });
                        check(ui,&mut d,"pageNumbers","Include page numbers");
                        ui.horizontal(|ui| {ui.label("Page for a new TOC frame");text_field(ui,&mut d,"page",80.0);});
                        ui.label("Choose paragraph styles and their levels:");
                        let styles=d.fields.get("styles").and_then(Value::as_array).cloned().unwrap_or_default();
                        let mut entries:Vec<pagenor_doc::TocEntry>=serde_json::from_value(d.fields.get("entries").cloned().unwrap_or(json!([]))).unwrap_or_default();
                        egui::ScrollArea::vertical().id_salt("toc_styles").max_height(240.0).show(ui,|ui| {
                            for style in styles.iter().filter_map(Value::as_str) {
                                ui.horizontal(|ui| {
                                    let mut checked=entries.iter().any(|e|e.style==style);
                                    if ui.checkbox(&mut checked,style).changed() {if checked {entries.push(pagenor_doc::TocEntry{style:style.into(),level:1});}else{entries.retain(|e|e.style!=style);}}
                                    if let Some(entry)=entries.iter_mut().find(|e|e.style==style) {ui.add(egui::DragValue::new(&mut entry.level).range(1..=9).prefix("Level "));}
                                });
                            }
                        });
                        d.fields.insert("entries".into(),json!(entries));
                        if scope=="entireBook" {ui.label("Save this chapter and add it to an open book. Close other book chapters before generating. Reserve space for the TOC; use the Book panel to refresh closed chapters.");}
                        if !d.s("error").is_empty() {ui.colored_label(crate::theme::Tokens::get(ui.ctx()).text_strong,d.s("error"));}
                    }
                    "contactSheet" => {
                        ui.label("Arrange the loaded images on new pages, in file order.");
                        egui::Grid::new("contact_sheet_options").num_columns(2).spacing([10.0,6.0]).show(ui,|ui| {
                            for (key,label) in [("columns","Columns"),("rows","Rows"),("gutter","Gutter"),("margin","Page margin")] {
                                ui.label(label);text_field(ui,&mut d,key,160.0);ui.end_row();
                            }
                        });
                        if !d.s("error").is_empty(){ui.colored_label(crate::theme::Tokens::get(ui.ctx()).text_strong,d.s("error"));}
                    }
                    "newCover" | "coverResize" => {
                        egui::Grid::new("cover_options").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                            ui.label("Printer");
                            let printer = d.s("printer");
                            egui::ComboBox::from_id_salt("cover_printer").selected_text(match printer.as_str(){"lulu"=>"Lulu paperback (444 PPI)","hardback"=>"Lulu hardback",_=>"Other (enter spine width)"}).show_ui(ui, |ui| {
                                for (id, label) in [("other", "Other (enter spine width)"), ("lulu", "Lulu paperback (444 PPI)"), ("hardback", "Lulu hardback")]
                                {
                                    if ui.selectable_label(printer == id, label).clicked() {
                                        if printer!=id && id!="other" {for key in ["spine","oldSpine","newSpine"] {d.fields.insert(key.into(),json!(""));}}
                                        d.fields.insert("printer".into(), json!(id));
                                    }
                                }
                            });
                            ui.end_row();
                            let fields: &[(&str, &str)] = if d.id == "newCover" {
                                &[
                                    ("trimWidth", "Trim width"),
                                    ("trimHeight", "Trim height"),
                                    ("pages", "Page count"),
                                    ("spine", "Spine width (blank uses printer rule)"),
                                    ("safe", "Safe margin"),
                                    ("bleed", "Bleed"),
                                ]
                            } else {
                                &[("page", "Cover page"), ("oldPages", "Old page count"), ("newPages", "New page count"), ("oldSpine", "Old spine width (optional override)"), ("newSpine", "New spine width (optional override)")]
                            };
                            for (key, label) in fields {
                                ui.label(*label);
                                text_field(ui, &mut d, key, 180.0);
                                ui.end_row();
                            }
                        });
                        ui.label("Lengths accept units, for example 6 in or 150 mm. The cover is arranged back, spine, front.");
                        if !d.s("error").is_empty() {
                            ui.colored_label(crate::theme::Tokens::get(ui.ctx()).text_strong, d.s("error"));
                        }
                    }
                    "frameSize" => {
                        egui::Grid::new("fs").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Width"));
                            text_field(ui, &mut d, "width", 90.0);
                            ui.end_row();
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Height"));
                            text_field(ui, &mut d, "height", 90.0);
                            ui.end_row();
                        });
                        if !frame_size_valid(&d) {ui.label("Enter a valid width and height, e.g. 72 or 2 in.");}
                    }
                    "findChange" => {
                        // Enter, with any modifier, is Find Next, as in InDesign. It is taken before a
                        // field, checkbox or button here sees it: the fields keep focus, a focused
                        // checkbox doesn't toggle, and neither OK nor Change All is ever pressed by it.
                        let enter = !popup_open
                            && ui.input_mut(|i| {
                                let is_enter = |e: &egui::Event| matches!(e, egui::Event::Key { key: egui::Key::Enter, .. });
                                let pressed = i.events.iter().any(|e| is_enter(e) && matches!(e, egui::Event::Key { pressed: true, .. }));
                                i.events.retain(|e| !is_enter(e));
                                pressed
                            });
                        ui.horizontal(|ui| {
                            for (label, grep) in [("Text", false), ("GREP", true)] {
                                if ui
                                    .selectable_label(
                                        !d.b("objectMode") && d.b("grep") == grep,
                                        crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label)),
                                    )
                                    .clicked()
                                {
                                    d.fields.insert("grep".into(), json!(grep));
                                    d.fields.insert("objectMode".into(), json!(false));
                                }
                            }
                            if ui.selectable_label(d.b("objectMode"), crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Object"))).clicked() {
                                d.fields.insert("objectMode".into(), json!(true));
                            }
                        });
                        if d.b("objectMode") {
                            // Find/Change › Object: objects by fill and kind; change their fill or opacity.
                            let swatches: Vec<String> = app
                                .session
                                .active()
                                .map(|st| st.doc.swatches.iter().filter(|w| !w.hidden).map(|w| w.name.clone()).collect())
                                .unwrap_or_default();
                            egui::Grid::new("fco").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                                for (key, label, any) in [("objFill", "Find fill:", "(any)"), ("objChangeFill", "Change fill to:", "(unchanged)")] {
                                    crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, label));
                                    let cur = d.s(key);
                                    egui::ComboBox::from_id_salt(key)
                                        .selected_text(if cur.is_empty() { any } else { cur.as_str() })
                                        .width(180.0)
                                        .show_ui(ui, |ui| {
                                            if ui
                                                .selectable_label(cur.is_empty(), crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, any)))
                                                .clicked()
                                            {
                                                d.fields.insert(key.into(), json!(""));
                                            }
                                            for w in &swatches {
                                                if ui.selectable_label(*w == cur, w).clicked() {
                                                    d.fields.insert(key.into(), json!(w));
                                                }
                                            }
                                        });
                                    ui.end_row();
                                }
                                crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Kind:"));
                                let cur = d.s("objKind");
                                egui::ComboBox::from_id_salt("objKind").selected_text(if cur.is_empty() { "(any)" } else { cur.as_str() }).show_ui(
                                    ui,
                                    |ui| {
                                        for v in ["", "text", "graphic", "shape", "line", "group"] {
                                            if ui
                                                .selectable_label(
                                                    cur == v,
                                                    crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, if v.is_empty() { "(any)" } else { v })),
                                                )
                                                .clicked()
                                            {
                                                d.fields.insert("objKind".into(), json!(v));
                                            }
                                        }
                                    },
                                );
                                ui.end_row();
                            });
                            let mut crit = json!({});
                            if !d.s("objFill").is_empty() {
                                crit["fill"] = json!(d.s("objFill"));
                            }
                            if !d.s("objKind").is_empty() {
                                crit["kind"] = json!(d.s("objKind"));
                            }
                            ui.horizontal(|ui| {
                                // Enter is Find All here, the search Object mode has.
                                if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Find All"))).clicked() || enter {
                                    let n = app.run("find.objects", crit.clone()).ok().and_then(|r| r["ids"].as_array().map(Vec::len)).unwrap_or(0);
                                    d.fields.insert("status".into(), json!(format!("{n} found")));
                                }
                                if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Change All"))).clicked()
                                    && !d.s("objChangeFill").is_empty()
                                {
                                    let mut p = crit.clone();
                                    p["change"] = json!({"fill": d.s("objChangeFill")});
                                    let n = app.run("find.changeObjects", p).ok().and_then(|r| r["changed"].as_u64()).unwrap_or(0);
                                    d.fields.insert("status".into(), json!(format!("{n} changed")));
                                }
                            });
                            ui.label(d.s("status"));
                        } else {
                            egui::Grid::new("fc").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                                let label = crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Find what:"));
                                find_special_field(ui,&mut d,"find",label.id);
                                ui.end_row();
                                let label = crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Change to:"));
                                find_special_field(ui,&mut d,"change",label.id);
                                ui.end_row();
                                crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Search:"));
                                let cur = d.s("scope");
                                egui::ComboBox::from_id_salt("fcscope")
                                    .selected_text(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, &cur)))
                                    .show_ui(ui, |ui| {
                                        for v in ["document", "story", "selection"] {
                                            if ui.selectable_label(cur == v, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, v))).clicked() {
                                                d.fields.insert("scope".into(), json!(v));
                                            }
                                        }
                                    });
                                ui.end_row();
                            });
                            ui.horizontal(|ui| {
                                let mut case_sensitive = find_case_sensitive(&d);
                                if ui.checkbox(&mut case_sensitive, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Case sensitive"))).changed() {
                                    d.fields.insert("caseSensitive".into(), json!(case_sensitive));
                                }
                                check(ui, &mut d, "wholeWord", crate::i18n::tr(&app.ui.language, "Whole word"));
                            });
                            format_box(&app.ui.language, ui, &mut d, true);
                            format_box(&app.ui.language, ui, &mut d, false);
                            ui.horizontal(|ui| {
                                let params0 = find_change_params(&d);
                                let params = || params0.clone();
                                if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Find Next"))).clicked() || enter {
                                    let r = app.run("find.next", params());
                                    let msg = match r {
                                        Ok(Value::Null) => "No matches".to_string(),
                                        Ok(_) => "Found".to_string(),
                                        Err(e) => e,
                                    };
                                    d.fields.insert("status".into(), json!(msg));
                                }
                                if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Change All"))).clicked() {
                                    let msg = match app.run("find.change", params()) {
                                        Ok(v) => format!("{} replacement(s) made", v["count"]),
                                        Err(e) => e,
                                    };
                                    d.fields.insert("status".into(), json!(msg));
                                }
                                for (label, next) in [("Change", false), ("Change/Find", true)] {
                                    let selected = app.session.active().and_then(|st| st.selection.text).is_some_and(|t| !t.is_caret());
                                    if ui.add_enabled(selected, egui::Button::new(label)).clicked() {
                                        let mut p = params();
                                        p["found"] = json!(true);
                                        let result =
                                            app.run("find.change", p).and_then(|v| if next { app.run("find.next", params()) } else { Ok(v) });
                                        let status = match result {
                                            Ok(Value::Null) => "No matches".to_string(),
                                            Ok(v) => {
                                                if next {
                                                    "Found".to_string()
                                                } else {
                                                    format!("{} replacement(s) made", v["count"])
                                                }
                                            }
                                            Err(e) => e,
                                        };
                                        d.fields.insert("status".into(), json!(status));
                                    }
                                }
                                if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Count"))).clicked() {
                                    let msg = match app.run("find.find", params()) {
                                        Ok(v) => format!("{} match(es)", v.as_array().map(|a| a.len()).unwrap_or(0)),
                                        Err(e) => e,
                                    };
                                    d.fields.insert("status".into(), json!(msg));
                                }
                            });
                            if let Some(st) = d.fields.get("status").and_then(Value::as_str) {
                                ui.label(egui::RichText::new(st).color(crate::theme::Tokens::get(ui.ctx()).text_dim));
                            }
                        }
                    }
                    "paragraphStyleOptions" => paragraph_style_options(app, ui, &mut d),
                    "deleteParagraphStyle" => delete_paragraph_style(app, ui, &mut d),
                    "characterStyleOptions" => character_style_options(app, ui, &mut d),
                    "deleteCharacterStyle" => delete_character_style(app, ui, &mut d),
                    "footnoteOptions" => footnote_options(app, ui, &mut d),
                    "paragraphRules" => paragraph_rules_dialog(app, ui, &mut d),
                    "justification" => {
                        let current = d.fields.get("current").cloned().unwrap_or_default();
                        justification(&app.ui.language, ui, &mut d, "", &current);
                    }

                    "paragraphLocal" => paragraph_local(app, ui, &mut d),
                    "insertXref" => insert_xref(app, ui, &mut d),
                    "findFont" => find_font(app, ui, &mut d),
                    "fontDiscovery" => font_discovery(app, ui, &mut d),
                    "colorTheme" => color_theme(app, ui, &mut d),
                    "colorPicker" => color_picker(app, ui, &mut d),
                    "swatchOptions" => options::swatch_options(app, ui, &mut d),
                    "colorGroupOptions" => options::color_group_options(app, ui, &mut d),
                    "layerSettings" => options::layer_options(app, ui, &mut d),
                    "preferences" => preferences(app, ui, &mut d, body_height),
                    "print" => print_dialog(app, ui, &mut d),
                    "pdfImport" => {
                        ui.label(egui::RichText::new(if d.b("async") { d.s("name") } else { d.s("path") }).size(11.0));
                        ui.horizontal(|ui| {
                            crate::rtl::label(
                                ui,
                                crate::i18n::tr(&app.ui.language, "Page (1–{count}):").replace("{count}", &d.n("pages").unwrap_or(1.0).to_string()),
                            );
                            text_field(ui, &mut d, "page", 60.0);
                        });
                        ui.horizontal(|ui| {
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Crop to:"));
                            let cur = d.s("crop");
                            let label = |v: &str| match v {
                                "contentVisible" => crate::i18n::tr(&app.ui.language, "Bounding Box (Visible Layers Only)"),
                                "contentAll" => crate::i18n::tr(&app.ui.language, "Bounding Box (All Layers)"),
                                "trim" => crate::i18n::tr(&app.ui.language, "Trim"),
                                "bleed" => crate::i18n::tr(&app.ui.language, "Bleed"),
                                "art" => crate::i18n::tr(&app.ui.language, "Art"),
                                "media" => crate::i18n::tr(&app.ui.language, "Media"),
                                _ => crate::i18n::tr(&app.ui.language, "Crop"),
                            };
                            egui::ComboBox::from_id_salt("pdf_crop").selected_text(crate::rtl::widget(ui, label(&cur))).show_ui(ui, |ui| {
                                for v in pagenor_doc::PdfCrop::ALL.map(pagenor_doc::PdfCrop::name) {
                                    if ui.selectable_label(label(&cur) == label(v), label(v)).clicked() {
                                        d.fields.insert("crop".into(), json!(v));
                                    }
                                }
                            });
                        });
                    }
                    "layerOptions" => {
                        let mut layers = d.fields.get("layers").and_then(Value::as_array).cloned().unwrap_or_default();
                        if layers.is_empty() {
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "This PDF has no layers."));
                        }
                        for l in &mut layers {
                            let mut on = l["visible"].as_bool().unwrap_or(true);
                            if ui.checkbox(&mut on, l["name"].as_str().unwrap_or("")).changed()
                                && let Some(o) = l.as_object_mut()
                            {
                                o.insert("visible".into(), json!(on));
                            }
                        }
                        d.fields.insert("layers".into(), json!(layers));
                    }
                    "colorSettings" => {
                        let profiles = d.fields.get("profiles").and_then(Value::as_array).cloned().unwrap_or_default();
                        egui::Grid::new("color_settings").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                            for (key, label, kind) in [("rgb", "RGB:", "rgb"), ("cmyk", "CMYK:", "cmyk")] {
                                crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, label));
                                let cur = d.s(key);
                                egui::ComboBox::from_id_salt(("ws", key)).selected_text(&cur).width(260.0).show_ui(ui, |ui| {
                                    for pr in profiles.iter().filter(|p| p["kind"] == kind) {
                                        let name = pr["name"].as_str().unwrap_or("");
                                        if ui.selectable_label(name == cur, name).clicked() {
                                            d.fields.insert(key.into(), json!(name));
                                        }
                                    }
                                });
                                ui.end_row();
                            }
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Intent:"));
                            let cur = d.s("intent");
                            egui::ComboBox::from_id_salt("ws_intent")
                                .selected_text(crate::rtl::widget(
                                    ui,
                                    crate::i18n::tr(&app.ui.language, pagenor_color::cms::Intent::parse(&cur).map_or("", |i| i.label())),
                                ))
                                .show_ui(ui, |ui| {
                                    for i in pagenor_color::cms::Intent::ALL {
                                        if ui
                                            .selectable_label(i.id() == cur, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, i.label())))
                                            .clicked()
                                        {
                                            d.fields.insert("intent".into(), json!(i.id()));
                                        }
                                    }
                                });
                            ui.end_row();
                        });
                        check(ui, &mut d, "bpc", crate::i18n::tr(&app.ui.language, "Use Black Point Compensation"));
                        if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Load Profile…"))).clicked() {
                            let _ = app.ask_open("icc", crate::file_dialogs::Bound::App, |app, path| {
                                app.run("color.loadProfile", json!({"path":path}))?;
                                let settings = app.run("color.settings", json!({}))?;
                                if let Some(dialog) = app.ui.dialog.as_mut().filter(|d| d.id == "colorSettings") {
                                    dialog.fields.insert("profiles".into(), settings["profiles"].clone());
                                }
                                Ok(Value::Null)
                            });
                        }
                    }
                    crate::effects_dialog::ID => crate::effects_dialog::show(app, ui, &mut d),
                    "keyboardShortcuts" => keyboard_shortcuts(app, ui, &mut d),
                    "userDictionary" => user_dictionary(app, ui, &mut d),
                    "menus" => {
                        text_field(ui, &mut d, "query", 260.0);
                        let q = d.s("query").to_lowercase();
                        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                            for (menu, label) in crate::menus::all_menu_items()
                                .into_iter()
                                .filter(|(m, l)| q.is_empty() || m.to_lowercase().contains(&q) || l.to_lowercase().contains(&q))
                            {
                                let key = crate::menus::menu_key(&menu, &label);
                                let mut visible = !app.ui.hidden_menu_items.contains(&key);
                                if ui
                                    .checkbox(
                                        &mut visible,
                                        crate::rtl::widget(
                                            ui,
                                            format!("{} › {}", crate::i18n::tr(&app.ui.language, &menu), crate::i18n::tr(&app.ui.language, &label)),
                                        ),
                                    )
                                    .changed()
                                {
                                    let _ = app.run("window.hideMenuItem", json!({"item": key, "hidden": !visible}));
                                }
                            }
                        });
                    }
                    "importOptions" => {
                        ui.label(egui::RichText::new(d.s("path")).size(10.5));
                        check(ui, &mut d, "removeStyles", crate::i18n::tr(&app.ui.language, "Remove Styles and Formatting from Text and Tables"));
                        if !d.b("removeStyles") {
                            crate::rtl::label(
                                ui,
                                egui::RichText::new(crate::i18n::tr(&app.ui.language, "Style Name Conflicts")).font(semibold(12.0)),
                            );
                            let conflicts: Vec<String> = d
                                .fields
                                .get("conflicts")
                                .and_then(Value::as_array)
                                .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                                .unwrap_or_default();
                            ui.label(if conflicts.is_empty() {
                                crate::i18n::tr(&app.ui.language, "No conflicts").to_string()
                            } else {
                                format!("{} conflict(s): {}", conflicts.len(), conflicts.join(", "))
                            });
                            let cur = d.s("styleConflicts");
                            ui.horizontal(|ui| {
                                for (v, l) in [
                                    ("useExisting", "Use Document Style Definition"),
                                    ("redefine", "Redefine Document Style"),
                                    ("autoRename", "Auto Rename"),
                                ] {
                                    if ui.radio(cur == v, l).clicked() {
                                        d.fields.insert("styleConflicts".into(), json!(v));
                                    }
                                }
                            });
                            crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Style Mapping")).font(semibold(12.0)));
                            let names: Vec<String> =
                                app.session.active().map(|s| s.doc.styles.paragraph.iter().map(|p| p.name.clone()).collect()).unwrap_or_default();
                            let imported: Vec<String> = d
                                .fields
                                .get("styles")
                                .and_then(Value::as_array)
                                .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                                .unwrap_or_default();
                            egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                                egui::Grid::new("imp_map").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                                    for w in &imported {
                                        ui.label(w);
                                        let mapped = d.fields.get("map").and_then(|m| m.get(w)).and_then(Value::as_str).unwrap_or("").to_string();
                                        let shown = if mapped.is_empty() { "(import)".to_string() } else { mapped.clone() };
                                        egui::ComboBox::from_id_salt(("imp_map", w))
                                            .selected_text(crate::rtl::widget(ui, &shown))
                                            .width(170.0)
                                            .show_ui(ui, |ui| {
                                                if ui
                                                    .selectable_label(
                                                        mapped.is_empty(),
                                                        crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "(import)")),
                                                    )
                                                    .clicked()
                                                    && let Some(m) = d.fields.get_mut("map").and_then(Value::as_object_mut)
                                                {
                                                    m.remove(w);
                                                }
                                                for n in &names {
                                                    if ui.selectable_label(*n == mapped, n).clicked()
                                                        && let Some(m) = d.fields.get_mut("map").and_then(Value::as_object_mut)
                                                    {
                                                        m.insert(w.clone(), json!(n));
                                                    }
                                                }
                                            });
                                        ui.end_row();
                                    }
                                });
                            });
                        }
                    }
                    "closeDocument" => {
                        let text = crate::i18n::tr(&app.ui.language, "“{}” has changes that are not saved. Save them before closing?")
                            .replace("{}", &d.s("title"));
                        crate::rtl::label(ui, text);
                    }
                    "newWorkspace" => {
                        ui.horizontal(|ui| {
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Name:"));
                            text_field(ui, &mut d, "name", 220.0);
                        });
                        crate::rtl::label(
                            ui,
                            egui::RichText::new(crate::i18n::tr(&app.ui.language, "Saves which bars show and where the panels are.")).size(10.5),
                        );
                    }
                    "fittingOptions" => {
                        check(ui, &mut d, "autoFit", crate::i18n::tr(&app.ui.language, "Auto-Fit"));
                        ui.add_space(4.0);
                        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Content Fitting")).font(semibold(12.0)));
                        let cur = d.s("fitting");
                        let label = |v: &str| match v {
                            "fillProportionally" => crate::i18n::tr(&app.ui.language, "Fill Frame Proportionally"),
                            "fitProportionally" => crate::i18n::tr(&app.ui.language, "Fit Content Proportionally"),
                            "fitContentToFrame" => crate::i18n::tr(&app.ui.language, "Fit Content to Frame"),
                            "centerContent" => crate::i18n::tr(&app.ui.language, "Center Content"),
                            _ => crate::i18n::tr(&app.ui.language, "None"),
                        };
                        ui.horizontal(|ui| {
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Fitting:"));
                            egui::ComboBox::from_id_salt("ff_fit").selected_text(crate::rtl::widget(ui, label(&cur))).width(200.0).show_ui(
                                ui,
                                |ui| {
                                    for v in ["none", "fillProportionally", "fitProportionally", "fitContentToFrame", "centerContent"] {
                                        if ui.selectable_label(cur == v, crate::rtl::widget(ui, label(v))).clicked() {
                                            d.fields.insert("fitting".into(), json!(v));
                                        }
                                    }
                                },
                            );
                        });
                        ui.horizontal(|ui| {
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Align From:"));
                            let a = d.n("align").unwrap_or(4.0) as u8;
                            egui::Grid::new("ff_align").spacing([2.0, 2.0]).show(ui, |ui| {
                                for row in 0..3u8 {
                                    for col in 0..3u8 {
                                        let i = row * 3 + col;
                                        let (r, resp) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::click());
                                        let c = ui.visuals().text_color();
                                        if a == i {
                                            ui.painter().rect_filled(r.shrink(2.0), 1.0, c);
                                        } else {
                                            ui.painter().rect_stroke(r.shrink(3.0), 1.0, egui::Stroke::new(1.0, c), egui::StrokeKind::Inside);
                                        }
                                        if resp.clicked() {
                                            d.fields.insert("align".into(), json!(i));
                                        }
                                    }
                                    ui.end_row();
                                }
                            });
                        });
                        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Crop Amount")).font(semibold(12.0)));
                        egui::Grid::new("ff_crop").num_columns(4).min_col_width(80.0).spacing([8.0, 6.0]).show(ui, |ui| {
                            for (k, l) in [("cropTop", "Top:"), ("cropLeft", "Left:")] {
                                crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, l));
                                text_field(ui, &mut d, k, 70.0);
                            }
                            ui.end_row();
                            for (k, l) in [("cropBottom", "Bottom:"), ("cropRight", "Right:")] {
                                crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, l));
                                text_field(ui, &mut d, k, 70.0);
                            }
                            ui.end_row();
                        });
                    }
                    "qrCode" => {
                        let cur = d.s("type");
                        ui.horizontal(|ui| {
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Type:"));
                            let label = |v: &str| match v {
                                "text" => crate::i18n::tr(&app.ui.language, "Plain Text"),
                                "sms" => crate::i18n::tr(&app.ui.language, "Text Message"),
                                "email" => crate::i18n::tr(&app.ui.language, "Email"),
                                "vcard" => crate::i18n::tr(&app.ui.language, "Business Card"),
                                _ => crate::i18n::tr(&app.ui.language, "Web Hyperlink"),
                            };
                            egui::ComboBox::from_id_salt("qr_type").selected_text(crate::rtl::widget(ui, label(&cur))).width(160.0).show_ui(
                                ui,
                                |ui| {
                                    for v in ["url", "text", "sms", "email", "vcard"] {
                                        if ui.selectable_label(cur == v, crate::rtl::widget(ui, label(v))).clicked() {
                                            d.fields.insert("type".into(), json!(v));
                                        }
                                    }
                                },
                            );
                        });
                        let fields: &[(&str, &str)] = match cur.as_str() {
                            "sms" => &[("number", "Cell Number:"), ("message", "Message:")],
                            "email" => &[("to", "Email Address:"), ("subject", "Subject:"), ("body", "Message:")],
                            "vcard" => &[("name", "Name:"), ("org", "Organization:"), ("phone", "Phone:"), ("email", "Email:"), ("url", "URL:")],
                            "text" => &[("content", "Text:")],
                            _ => &[("content", "URL:")],
                        };
                        egui::Grid::new("qr_fields").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                            for (k, l) in fields {
                                crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, l));
                                text_field(ui, &mut d, k, 260.0);
                                ui.end_row();
                            }
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Color:"));
                            text_field(ui, &mut d, "color", 160.0);
                            ui.end_row();
                        });
                    }
                    "polygonSettings" => {
                        egui::Grid::new("poly").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Number of Sides:"));
                            text_field(ui, &mut d, "sides", 60.0);
                            ui.end_row();
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Star Inset:"));
                            ui.horizontal(|ui| {
                                text_field(ui, &mut d, "starInset", 60.0);
                                ui.label("%");
                            });
                            ui.end_row();
                        });
                    }
                    "masterNew" | "masterSettings" | "masterText" => masters::form(app, ui, &mut d),
                    id if id.starts_with("cmd:") => command_form(app, ui, &mut d),
                    "movePages" => move_pages::form(app,ui,&mut d),
                    "applyMaster" => apply_master::form(app, ui, &mut d),
                    "insertPages" => {
                        insert_pages_dialog(app, ui, &mut d);
                        if let Some(status) = d.fields.get("status").and_then(Value::as_str) {
                            ui.colored_label(crate::theme::Tokens::get(ui.ctx()).text, status);
                        }
                    }
                    "goToPage" => {
                        ui.horizontal(|ui| {
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Page"));
                            text_field(ui, &mut d, "page", 80.0);
                        });
                    }
                    "ruby" => {
                        ui.horizontal(|ui| {
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Ruby:"));
                            text_field(ui, &mut d, "text", 200.0);
                        });
                        crate::rtl::label(
                            ui,
                            egui::RichText::new(crate::i18n::tr(&app.ui.language, "Set over the selected text; empty removes it.")).size(11.0),
                        );
                    }
                    "insertTable" => {
                        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Table Dimensions")).font(semibold(12.0)));
                        egui::Grid::new("ins_table").num_columns(4).spacing([8.0, 6.0]).show(ui, |ui| {
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Body Rows"));
                            text_field(ui, &mut d, "bodyRows", 60.0);
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Columns"));
                            text_field(ui, &mut d, "columns", 60.0);
                            ui.end_row();
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Header Rows"));
                            text_field(ui, &mut d, "headerRows", 60.0);
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Footer Rows"));
                            text_field(ui, &mut d, "footerRows", 60.0);
                            ui.end_row();
                        });
                    }
                    "cellOptions" => cell_options(app, ui, &mut d),
                    alternating_fills::ID => alternating_fills::form(app, ui, &mut d),
                    "createGuides" => {
                        let u = d.unit.suffix();
                        egui::Grid::new("cg").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                            for (key, label, unit) in [
                                ("rows", "Rows: Number", false),
                                ("rowGutter", "Rows: Gutter", true),
                                ("columns", "Columns: Number", false),
                                ("columnGutter", "Columns: Gutter", true),
                            ] {
                                let text = crate::i18n::tr(&app.ui.language, label);
                                ui.label(crate::rtl::widget(ui, if unit { format!("{text} ({u})") } else { text.to_string() }));
                                text_field(ui, &mut d, key, 80.0);
                                ui.end_row();
                            }
                            ui.label(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Fit Guides to")));
                            combo(ui, &mut d, "fitTo", &[("margins", "Margins"), ("page", "Page")]);
                            ui.end_row();
                        });
                        ui.add_space(4.0);
                        check(ui, &mut d, "removeExisting", crate::i18n::tr(&app.ui.language, "Remove Existing Ruler Guides"));
                        layout_target_row(app, ui, &mut d, false);
                        if let Some(st) = d.fields.get("status").and_then(Value::as_str) {
                            ui.label(egui::RichText::new(st).color(crate::theme::Tokens::get(ui.ctx()).text_dim));
                        }
                    }
                    "marginsAndColumns" => {
                        let u = d.unit.suffix();
                        egui::Grid::new("mac").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                            ui.label(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Columns")));
                            text_field(ui, &mut d, "columns", 80.0);
                            ui.end_row();
                            for (key, label) in [
                                ("gutter", "Gutter"),
                                ("marginTop", "Top"),
                                ("marginBottom", "Bottom"),
                                ("marginInside", "Inside"),
                                ("marginOutside", "Outside"),
                            ] {
                                // The unit is shown next to every measurement so it is never a guess.
                                ui.label(crate::rtl::widget(ui, format!("{} ({})", crate::i18n::tr(&app.ui.language, label), u)));
                                text_field(ui, &mut d, key, 80.0);
                                ui.end_row();
                            }
                        });
                        ui.add_space(4.0);
                        let all_pages = !d.fields.contains_key("parent");
                        layout_target_row(app, ui, &mut d, all_pages);
                        check(ui, &mut d, "adjustLayout", crate::i18n::tr(&app.ui.language, "Adjust Layout"));
                        if let Some(st) = d.fields.get("status").and_then(Value::as_str) {
                            ui.label(egui::RichText::new(st).color(crate::theme::Tokens::get(ui.ctx()).text_dim));
                        }
                    }
                    "textFrameOptions" => {
                        seed_text_frame_options(app, &mut d);
                        show_text_frame_options(app, ui, &mut d);
                    }
                    "deletePages" => {
                        let several = d.fields.get("pages").and_then(Value::as_array).is_some_and(|p| p.len() > 1);
                        crate::rtl::label(
                            ui,
                            crate::i18n::tr(
                                &app.ui.language,
                                if several {
                                    "The affected pages contain objects. Delete the pages anyway?"
                                } else {
                                    "The affected page contains objects. Delete the page anyway?"
                                },
                            ),
                        );
                        ui.add_space(8.0);
                        check(ui, &mut d, "dontShowAgain", crate::i18n::tr(&app.ui.language, "Don't show again"));
                    }
                    "pagesPanelOptions" => {
                        // As InDesign's: Pages, Parents, Panel Layout.
                        use crate::panels::pages::{IconSize, PanelResize};
                        let lang = app.ui.language.clone();
                        let sizes: Vec<(&str, &str)> = IconSize::ALL.iter().map(|s| (s.key(), crate::i18n::tr(&lang, s.label()))).collect();
                        let group = |ui: &mut egui::Ui, title: &str| {
                            ui.add_space(4.0);
                            crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&lang, title)).strong());
                        };
                        group(ui, "Pages");
                        ui.horizontal(|ui| {
                            crate::rtl::label(ui, crate::i18n::tr(&lang, "Size:"));
                            combo(ui, &mut d, "pageSize", &sizes);
                        });
                        // Extra Small pages have no room for a thumbnail.
                        ui.add_enabled_ui(d.s("pageSize") != "extraSmall", |ui| {
                            check(ui, &mut d, "pageThumbnails", crate::i18n::tr(&lang, "Show Thumbnails"))
                        });
                        group(ui, "Parents");
                        ui.horizontal(|ui| {
                            crate::rtl::label(ui, crate::i18n::tr(&lang, "Size:"));
                            combo(ui, &mut d, "parentSize", &sizes);
                        });
                        check(ui, &mut d, "parentsVertical", crate::i18n::tr(&lang, "Show Vertically"));
                        group(ui, "Panel Layout");
                        for (v, label) in [("pagesOnTop", "Pages on Top"), ("parentsOnTop", "Parents on Top")] {
                            if ui.radio(d.s("layout") == v, crate::rtl::widget(ui, crate::i18n::tr(&lang, label))).clicked() {
                                d.fields.insert("layout".into(), json!(v));
                            }
                        }
                        let resizes: Vec<(&str, &str)> = PanelResize::ALL.iter().map(|r| (r.key(), crate::i18n::tr(&lang, r.label()))).collect();
                        ui.horizontal(|ui| {
                            crate::rtl::label(ui, crate::i18n::tr(&lang, "Resize:"));
                            combo(ui, &mut d, "resize", &resizes);
                        });
                    }
                    "documentSetup" => {
                        if document_setup(app, ui, &mut d) {
                            result = Some(true);
                        }
                    }
                    "numberingSection" => crate::section_options::body(app, ui, &mut d),
                    "pdfExport" | "bookPdfExport" => pdf_export(app, ui, &mut d),
                    "alert" => {
                        let file = d.s("file");
                        if !file.is_empty() {
                            crate::rtl::label(ui, egui::RichText::new(crate::rtl::isolate(&file)).font(semibold(13.0)));
                            ui.add_space(4.0);
                        }
                        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                            let lines=d.fields.get("lines").and_then(Value::as_array).cloned().unwrap_or_default();
                            if lines.iter().any(|l|l["item"].as_u64().is_some()) {
                                for line in lines {ui.horizontal_wrapped(|ui| {
                                    if let Some(id)=line["item"].as_u64() && ui.small_button("Show").clicked(){d.fields.insert("show".into(),json!(id));}
                                    ui.label(line["text"].as_str().unwrap_or(""));
                                });}
                            } else {crate::rtl::label(ui,d.s("message"));}
                        });
                    }
                    _ => {}
                }
            });
        if side_actions {
            return;
        }
        if text_frame_popup_focused {
            ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        }
        ui.add_space(12.0);
        if d.id == "colorPicker" {
            match d.fields.remove("_close").as_ref().and_then(Value::as_str) {
                Some("ok") => result = Some(true),
                Some("cancel") => result = Some(false),
                _ => {}
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                result = Some(false);
            } else if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                result = Some(true);
            }
            return;
        }
        let ok_label = match d.id.as_str() {
            "newDocument" => "Create",
            "exportPptx" | "pdfExport" | "bookPdfExport" => "Export…",
            "closeDocument" => "  Save  ",
            "findFont" => "Replace All",
            _ => "  OK  ",
        };
        ui.horizontal(|ui| {
            if matches!(d.id.as_str(), "paragraphStyleOptions" | "characterStyleOptions") && !d.b("new") {
                check(ui, &mut d, "preview", crate::i18n::tr(&app.ui.language, "Preview"));
                app.ui.style_preview = d.b("preview");
                style_options_preview(app, &mut d);
            }
            let can_confirm=d.id!="frameSize" || frame_size_valid(&d);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(can_confirm,
                        egui::Button::new(crate::rtl::widget(
                            ui,
                            egui::RichText::new(crate::i18n::tr(&app.ui.language, ok_label)).color(egui::Color32::WHITE),
                        ))
                        .fill(crate::theme::Tokens::get(ui.ctx()).accent_strong),
                    )
                    .clicked()
                    || (can_confirm && text_frame_enter)
                    || (can_confirm && !popup_open && d.id != "findChange" && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                {
                    result = Some(true);
                }
                // An alert only has OK.
                let cancel = d.id != "alert" && {
                    let response = ui.button(crate::rtl::widget(
                        ui,
                        crate::i18n::tr(
                            &app.ui.language,
                            match d.id.as_str() {
                                "newDocument" => "Close",
                                "findFont" => "Done",
                                _ => "Cancel",
                            },
                        ),
                    ));
                    response.clicked() || (text_frame_enter && response.has_focus())
                };
                if cancel || (!popup_open && ui.input(|i| i.key_pressed(egui::Key::Escape))) {
                    result = Some(false);
                }
                if d.id == "closeDocument" && ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Don't Save"))).clicked() {
                    d.fields.insert("discard".into(), json!(true));
                    result = Some(true);
                }
            });
        });
    });
    if d.id == "alert"
        && let Some(item) = d.fields.remove("show").and_then(|v| v.as_u64())
    {
        let uid = d.fields.get("documentUid").and_then(Value::as_u64);
        if app.session.active().map(|doc| doc.uid) == uid && app.run("selection.set", json!({"ids":[item]})).is_ok() {
            let _ = app.run("view.fitSelection", json!({}));
        }
        app.ui.dialog = None;
        return;
    }
    if let Some(b) = d.fields.remove("applyBrightness")
        && let Err(e) = app.run("window.brightness", json!({"brightness": b}))
    {
        d.fields.insert("status".into(), json!(e));
    }
    if d.id == "findChange" && result.is_none() && d.fields.get(FORMAT_EDIT).is_some_and(Value::is_object) {
        format_settings(app, ctx, &mut d);
    }
    app.ui.dialog = Some(d);
    match result {
        Some(true) => {
            if let Err(e) = confirm(app) {
                app.status(e);
            }
        }
        Some(false) => {
            #[cfg(not(target_arch = "wasm32"))]
            if app.ui.dialog.as_ref().is_some_and(|d| d.id == "closeDocument" && d.b("quitting")) {
                app.cancel_quit();
            }
            cancel(app);
        }
        None => {}
    }
}

/// Cell Options keys (`table.getCellStroke` names) and whether each belongs to the stroke.
const CELL_OPTION_KEYS: [(&str, bool); 8] =
    [("weight", true), ("type", true), ("color", true), ("tint", true), ("gapColor", true), ("gapTint", true), ("fill", false), ("fillTint", false)];

/// Table › Cell Options › Strokes and Fills… for the target cells. The fields start from the
/// cells' values (`seed`); OK applies the fields that differ from it.
pub fn open_cell_options(app: &mut DesignApp) -> Result<Value, String> {
    let edges = crate::panels::cell_stroke::edges_param(&[true; 6]);
    let cur = app.session.execute("table.getCellStroke", &json!({"edges": edges})).map_err(|e| e.to_string())?;
    let mut fields = Map::new();
    for (k, _) in CELL_OPTION_KEYS {
        fields.insert(k.into(), cur[k].clone());
    }
    fields.insert("seed".into(), Value::Object(fields.clone()));
    fields.insert("edges".into(), edges);
    app.ui.dialog = Some(Dialog::new("cellOptions", Value::Object(fields)));
    Ok(Value::Null)
}

/// Cell Options › Strokes and Fills: the edge proxy and stroke fields, then the cell fill.
fn cell_options(app: &mut DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    use crate::panels::cell_stroke;
    let lang = app.ui.language.clone();
    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&lang, "Cell Stroke")).font(semibold(12.0)));
    let mut edges = cell_stroke::edges_from(d.fields.get("edges").unwrap_or(&Value::Null));
    if cell_stroke::edge_proxy(ui, "cell_options", &mut edges, &lang) {
        cell_options_edges_changed(app, d, &edges);
    }
    ui.add_space(6.0);
    let values = Value::Object(d.fields.values.clone());
    let any = edges.iter().any(|on| *on);
    if let Some((k, v)) = ui.add_enabled_ui(any, |ui| cell_stroke::stroke_fields(app, ui, "cell_options", &values)).inner {
        d.fields.insert(k.into(), v);
    }
    ui.add_space(10.0);
    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&lang, "Cell Fill")).font(semibold(12.0)));
    egui::Grid::new("cell_fill").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        crate::rtl::label(ui, crate::i18n::tr(&lang, "Color:"));
        let mut picked = None;
        crate::panels::swatch_picker(app, ui, "cell_fill_color", values["fill"].as_str().map(str::to_string), |_, n| picked = Some(n));
        if let Some(n) = picked {
            d.fields.insert("fill".into(), json!(n));
        }
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(&lang, "Tint:"));
        let tint = values["fillTint"].as_f64().map(|t| (t * 100.0).round());
        if let Some(t) = crate::widgets::NumField::number("cell_fill_tint", tint, "%", 0).width(60.0).range(0.0, 100.0).show(ui) {
            d.fields.insert("fillTint".into(), json!(t / 100.0));
        }
        ui.end_row();
    });
}

/// Cell Options with a new edge choice: the stroke fields the user hasn't changed show the
/// chosen edges' values, and every stroke field's seed becomes those values, so OK applies
/// exactly the fields that differ from what the chosen edges show.
fn cell_options_edges_changed(app: &mut DesignApp, d: &mut Dialog, edges: &crate::panels::cell_stroke::Edges) {
    d.fields.insert("edges".into(), crate::panels::cell_stroke::edges_param(edges));
    let cur = crate::panels::cell_stroke::current(app, edges);
    let mut seed = d.fields.get("seed").and_then(Value::as_object).cloned().unwrap_or_default();
    for (k, stroke) in CELL_OPTION_KEYS {
        if !stroke {
            continue;
        }
        let v = cur.get(k).cloned().unwrap_or(Value::Null);
        // Null shows mixed values; the user can't type it.
        let field = d.fields.get(k).filter(|f| !f.is_null());
        if field.is_none() || field == seed.get(k) {
            d.fields.insert(k.into(), v.clone());
        }
        seed.insert(k.into(), v);
    }
    d.fields.insert("seed".into(), Value::Object(seed));
}

/// Apply the Cell Options fields that differ from the cells' values, as one `table.setCell`.
fn confirm_cell_options(app: &mut DesignApp, d: &Dialog) -> Result<Value, String> {
    let seed = d.fields.get("seed").cloned().unwrap_or(Value::Null);
    let mut stroke = Map::new();
    let mut params = Map::new();
    for (k, is_stroke) in CELL_OPTION_KEYS {
        let Some(v) = d.fields.get(k).filter(|v| !v.is_null() && seed.get(k) != Some(*v)) else { continue };
        match (is_stroke, k) {
            (true, _) => {
                stroke.insert(k.into(), v.clone());
            }
            (false, "fillTint") => {
                params.insert("tint".into(), v.clone());
            }
            _ => {
                params.insert(k.into(), v.clone());
            }
        }
    }
    if !stroke.is_empty() {
        stroke.insert("edges".into(), d.fields.get("edges").cloned().unwrap_or(json!("all")));
        params.insert("stroke".into(), Value::Object(stroke));
    }
    if params.is_empty() {
        return Ok(Value::Null);
    }
    app.run("table.setCell", Value::Object(params))
}

/// Validate every field before changing guide or margin settings.
fn confirm_layout_options(app: &mut DesignApp, d: &Dialog) -> Result<Value, String> {
    let measure = |key: &str| {
        d.m(key).filter(|n| n.is_finite() && (0.0..=14400.0).contains(n)).ok_or_else(|| format!("{key}: enter a measurement from 0 to 200 in"))
    };
    let count = |key: &str, min: f64, max: f64| {
        d.n(key)
            .filter(|n| n.is_finite() && (min..=max).contains(n) && n.fract() == 0.0)
            .map(|n| n as u64)
            .ok_or_else(|| format!("{key}: enter a whole number from {min} to {max}"))
    };
    if d.id == "createGuides" {
        let mut params = json!({
            "rows":count("rows",0.0,100.0)?, "columns":count("columns",0.0,100.0)?,
            "rowGutter":measure("rowGutter")?, "columnGutter":measure("columnGutter")?,
            "fitTo":d.s("fitTo"), "removeExisting":d.b("removeExisting"),
            "spread":d.fields.get("spread").cloned().unwrap_or(json!(0))
        });
        if d.s("target") != "spread" {
            params["page"] = d.fields.get("page").cloned().unwrap_or(json!(0));
        }
        return app.run("layout.createGuides", params);
    }
    let mut params = json!({"margins":{"top":measure("marginTop")?,"bottom":measure("marginBottom")?,
        "inside":measure("marginInside")?,"outside":measure("marginOutside")?},
        "columns":count("columns",1.0,216.0)?,"gutter":measure("gutter")?, "adjustLayout":d.b("adjustLayout")});
    if let Some(parent) = d.fields.get("parent") {
        params["parent"] = parent.clone();
        params["side"] = if d.s("target") == "spread" { json!("all") } else { d.fields.get("parentSide").cloned().unwrap_or(json!("all")) };
    } else if d.s("target") == "spread" {
        params["pages"] = d.fields.get("spreadPages").cloned().unwrap_or(json!([]));
    } else if d.s("target") != "all" && !(d.b("allPages") && !edited(d, "target")) {
        params["pages"] = json!([d.fields.get("page").cloned().unwrap_or(json!(0))]);
    }
    app.run("layout.marginsAndColumns", params)
}

/// Apply the open dialog.
fn check_dialog_selection(app: &DesignApp, d: &Dialog, name: &str) -> Result<(), String> {
    // Legacy/internal dialog callers without a captured target retain their existing behavior.
    let Some(uid) = d.fields.get("document").and_then(Value::as_u64) else { return Ok(()) };
    let st = app.session.doc().map_err(|e| e.to_string())?;
    let selection = serde_json::to_value(&st.selection).map_err(|e| e.to_string())?;
    if uid != st.uid || d.fields.get("selection") != Some(&selection) {
        return Err(format!("the document or selection changed; reopen {name}"));
    }
    Ok(())
}

pub fn confirm(app: &mut DesignApp) -> Result<Value, String> {
    let Some(d) = app.ui.dialog.take() else { return Err("no dialog open".into()) };
    if d.id == "findChange" {
        app.session.reset_find_scope();
    }
    if matches!(d.id.as_str(), "paragraphStyleOptions" | "characterStyleOptions")
        && let Some(uid) = d.fields.get("_styleSourceUid").and_then(Value::as_u64)
        && app.session.active().map(|st| st.uid) != Some(uid)
    {
        return Err("The original document is no longer active.".into());
    }

    if matches!(d.id.as_str(), "paragraphStyleOptions" | "characterStyleOptions") && d.fields.contains_key(STYLE_PREVIEWED) {
        // Restore the original before the ordinary command commits one undoable edit.
        app.session.cancel_interaction();
    }
    if d.id != "pdfImport" || !d.b("async") {
        app.cancel_pdf_import();
    }
    match d.id.as_str() {
        alternating_fills::ID => alternating_fills::confirm(app, &d),
        "colorTheme" => {
            let result = app.run("swatch.addColorTheme", json!({"name": d.s("name"), "colors": d.fields.get("colors")}));
            if let Err(error) = &result {
                let mut d = d;
                d.fields.insert("status".into(), json!(error));
                app.ui.dialog = Some(d);
            }
            result
        }
        "createGuides" | "marginsAndColumns" => {
            let result = confirm_layout_options(app, &d);
            if let Err(error) = &result {
                let mut d = d;
                d.fields.insert("status".into(), json!(error));
                app.ui.dialog = Some(d);
                app.status(error.clone());
            }
            result
        }

        "masterNew" | "masterSettings" | "masterText" => masters::confirm(app, &d),
        "exportPptx" => {
            let mut params = json!({"lineBreaks":d.s("lineBreaks"),"rasterize":d.b("rasterize"),"embedFonts":d.b("embedFonts")});
            for key in ["pages", "title", "author", "path"] { let value = d.s(key); if !value.trim().is_empty() { params[key] = json!(value); } }
            let result = app.run("app.exportPptx", params);
            match &result {
                Err(error) => { let mut d = d; d.fields.insert("error".into(), json!(error)); app.ui.dialog = Some(d); },
                Ok(Value::Null) => app.ui.dialog = Some(d),
                Ok(_) => {},
            }
            result
        },
        "fontDiscovery" => Ok(Value::Null),
        "newDocument" => {
            let p = crate::new_document::params(&d);
            let r = app.run("file.new", p.clone());
            if r.is_ok() {
                crate::new_document::remember(app, &p);
            } else if let Err(error) = &r {
                let mut d = d;
                d.fields.insert("error".into(), json!(error));
                app.ui.dialog = Some(d);
            }
            r
        }
        "toc" => {
            let result=(|| {
                if app.session.active().map(|d|d.uid)!=d.fields.get("documentUid").and_then(Value::as_u64) {return Err("The original document is no longer active".into());}
                app.run("toc.generate",json!({"title":d.s("title"),"scope":d.s("scope"),"pageNumbers":d.b("pageNumbers"),"entries":d.fields.get("entries").cloned().unwrap_or(json!([])),"page":d.s("page").parse::<u64>().map_err(|_|"Enter a whole page number")?}))
            })();
            if let Err(error)=&result {let mut d=d;d.fields.insert("error".into(),json!(error));app.ui.dialog=Some(d);}
            result
        }
        "contactSheet" => {
            let result=(|| {
                if app.session.active().map(|st|st.uid)!=d.fields.get("documentUid").and_then(Value::as_u64){return Err("The original document is no longer active".into());}
                let count=|key:&str|d.s(key).parse::<u32>().map_err(|_|format!("Enter a whole number for {key}"));
                let measure=|key:&str|d.pt(key).ok_or_else(||format!("Enter a valid length for {key}"));
                let page=app.session.active().map_or(0,|st|st.doc.page_count());
                let value=app.run("place.contactSheet",json!({"columns":count("columns")?,"rows":count("rows")?,"gutter":measure("gutter")?,"margin":measure("margin")?}))?;
                crate::canvas::go_to_page(app,page);
                app.run("view.fitPage",json!({}))?;
                Ok(value)
            })();
            if let Err(error)=&result {let mut d=d;d.fields.insert("error".into(),json!(error));app.ui.dialog=Some(d);}
            result
        }
        "newCover" | "coverResize" => {
            let result=(|| {
                let measure=|key:&str| d.pt(key).ok_or_else(|| format!("Enter a valid length for {key}."));
                if d.id=="newCover" {
                    let mut p=json!({"printer":d.s("printer"),"trimWidth":measure("trimWidth")?,"trimHeight":measure("trimHeight")?,"safe":measure("safe")?,"bleed":measure("bleed")?});
                    if !d.s("pages").trim().is_empty() {p["pages"]=json!(d.s("pages").trim().parse::<u32>().map_err(|_| "Enter a whole page count.")?);}
                    if !d.s("spine").trim().is_empty() {p["spine"]=json!(measure("spine")?);}
                    app.run("file.newCover",p)
                } else {
                    let page=d.s("page").trim().parse::<usize>().map_err(|_| "Enter a whole cover page number.")?;
                    let printer=pagenor_engine::cover::Printer::parse(&d.s("printer")).ok_or("Choose a printer")?;
                    let spine=|key:&str,pages:&str| -> Result<f64,String> {
                        let count=if d.s(pages).trim().is_empty(){None}else{Some(d.s(pages).trim().parse::<u32>().map_err(|_|"Enter a whole page count")?)};
                        let typed=if d.s(key).trim().is_empty(){None}else{Some(measure(key)?)};
                        pagenor_engine::cover::spine_pt(printer,count,typed)
                    };
                    app.run("layout.coverResize",json!({"page":page,"oldSpine":spine("oldSpine","oldPages")?,"newSpine":spine("newSpine","newPages")?}))
                }
            })();
            if let Err(error)=&result {let mut d=d;d.fields.insert("error".into(),json!(error));app.ui.dialog=Some(d);}
            result
        }
        "frameSize" => {
            let x = d.fields.get("x").and_then(Value::as_f64).unwrap_or(0.0);
            let y = d.fields.get("y").and_then(Value::as_f64).unwrap_or(0.0);
            let size=d.m("width").filter(|v|v.is_finite()).zip(d.m_in("height",d.vertical_unit.unwrap_or(d.unit)).filter(|v|v.is_finite()));
            let Some((w,h))=size else {
                let message="Enter a valid width and height, e.g. 72 or 2 in.";
                let mut held=d;held.fields.insert("status".into(),json!(message));app.ui.dialog=Some(held);
                return Err(message.into());
            };
            app.run(
                "frame.create",
                json!({"spread": d.fields.get("spread").cloned().unwrap_or(json!(0)), "shape": d.s("shape"), "content": d.s("content"), "rect": [x, y, x + w, y + h]}),
            )
        }
        "ruby" => app.run("type.ruby", json!({"text": d.s("text")})),
        "movePages" => move_pages::confirm(app,&d),
        "applyMaster" => apply_master::confirm(app, &d),
        "insertPages" => {
            let result = confirm_insert_pages(app, &d);
            if let Err(e) = &result {
                let mut d = d;
                d.fields.insert("status".into(),json!(e));
                app.ui.dialog=Some(d);
            }
            result
        }
        "goToPage" => {
            // A page name ("iv", "A-3"), a number, or "+n" for an absolute position.
            let typed = match d.fields.get("page") {
                Some(Value::String(s)) => s.clone(),
                Some(v) => v.to_string(),
                None => "1".into(),
            };
            match app.session.resolve_page(&typed) {
                Some(abs) => {
                    crate::canvas::go_to_page(app, abs);
                    Ok(Value::Null)
                }
                None => Err(format!("no page \"{typed}\"")),
            }
        }
        "insertTable" => app.run(
            "table.insert",
            json!({"rows": d.n("bodyRows").unwrap_or(4.0).max(1.0) as u64, "cols": d.n("columns").unwrap_or(4.0).max(1.0) as u64,
                "headerRows": d.n("headerRows").unwrap_or(0.0).max(0.0) as u64, "footerRows": d.n("footerRows").unwrap_or(0.0).max(0.0) as u64}),
        ),
        "numberingSection" => {
            // On an error the dialog stays open to be corrected.
            let r = crate::section_options::confirm(app, &d);
            if let Err(e) = &r {
                app.status(e.clone());
                app.ui.dialog = Some(d);
            }
            r
        }
        "cellOptions" => {
            // On an error the dialog stays open to be corrected.
            let r = confirm_cell_options(app, &d);
            if let Err(e) = &r {
                app.status(e.clone());
                app.ui.dialog = Some(d);
            }
            r
        }
        "textFrameOptions" => {
            // On an error the dialog stays open to be corrected.
            let mut d = d;
            let r = confirm_text_frame_options(app, &mut d);
            if let Err(e) = &r {
                app.status(e.clone());
                // Correctable input stays open; a stale owner must be reopened and hydrated.
                if validate_text_frame_options_owner(app, &d).is_ok() {
                    app.ui.dialog = Some(d);
                }
            }
            r
        }
        "documentSetup" => {
            let r = confirm_document_setup(app, &d);
            if let Err(e) = &r {
                app.status(e.clone());
                app.ui.dialog = Some(d);
            }
            r
        }
        "paragraphStyleOptions" => {
            let name = d.s("name");
            // What the Justification section showed: the style's own values, or a new style's Based On.
            let shown = if d.b("new") { d.s("basedOn") } else { name.clone() };
            let base = app.session.active().map(|st| serde_json::to_value(st.doc.styles.resolve_para_style(&shown).0).unwrap_or_default()).unwrap_or_default();
            if let Err(e) = check_justification(&d, "p.", &base) {
                app.status(e.clone());
                let mut d = d;
                d.fields.insert("justifyError".into(), json!(e));
                d.fields.insert("section".into(), json!("justify"));
                app.ui.dialog = Some(d);
                return Err(e);
            }
            let mut para = serde_json::Map::new();
            let mut chars = serde_json::Map::new();
            for (k, v) in d.fields.iter() {
                if let Some(a) = k.strip_prefix("p.") {
                    para.insert(a.into(), v.clone());
                } else if let Some(a) = k.strip_prefix("c.") {
                    chars.insert(a.into(), v.clone());
                }
            }
            let based = d.s("basedOn");
            let rename = d.s("rename");
            let (r, style) = if d.b("new") {
                let mut params = json!({"name": if rename.trim().is_empty() { "Paragraph Style 1" } else { rename.trim() }, "para": para, "chars": chars});
                if !based.is_empty() && based != pagenor_doc::NO_PARA_STYLE {
                    params["basedOn"] = json!(based);
                }
                let r = app.run("style.paragraph.create", params)?;
                let style = r["name"].as_str().unwrap_or_default().to_string();
                (r, style)
            } else {
                let mut params = json!({"name": name, "para": para, "chars": chars});
                if !based.is_empty() {
                    params["basedOn"] = if based == pagenor_doc::NO_PARA_STYLE { Value::Null } else { json!(based) };
                }
                if !rename.is_empty() && rename != name {
                    params["rename"] = json!(rename);
                }
                let style = if !rename.is_empty() && rename != name { rename } else { name };
                (app.run("style.paragraph.edit", params)?, style)
            };
            if d.fields.contains_key("x.tag") {
                let tag = d.s("x.tag");
                let tag = if tag == "[Automatic]" { String::new() } else { tag };
                app.run("style.exportTag", json!({"style": style, "tag": tag, "class": d.s("x.class")}))?;
            }
            Ok(r)
        }
        "paragraphLocal" => {
            if d.s("section")=="keep" {check_dialog_selection(app,&d,"Keep Options")?;}
            let attrs: Map<String, Value> = d.fields.iter().filter_map(|(k, v)| k.strip_prefix("p.").map(|a| (a.to_string(), v.clone()))).collect();
            if attrs.is_empty() {
                return Ok(Value::Null);
            }
            app.run("type.para", json!({"attrs": attrs}))
        }
        "deleteParagraphStyle" => {
            let name = d.s("name");
            let replace = d.s("replaceWith");
            app.run(
                "style.paragraph.delete",
                json!({"name": name, "replaceWith": if replace.is_empty() { json!(pagenor_doc::BASIC_PARAGRAPH) } else { json!(replace) }}),
            )
        }
        "characterStyleOptions" => {
            let name = d.s("name");
            let mut chars = Map::new();
            for (k, v) in d.fields.iter() {
                if let Some(a) = k.strip_prefix("c.") {
                    chars.insert(a.into(), v.clone());
                }
            }
            let rename = d.s("rename").trim().to_string();
            let based = d.fields.get("basedOn").and_then(Value::as_str).map(str::to_string);
            let r = if d.b("new") {
                // A new style sets only what was filled in.
                chars.retain(|_, v| !v.is_null());
                let mut params = json!({"name": if rename.is_empty() { "Character Style 1" } else { rename.as_str() }, "chars": chars});
                if let Some(b) = based.filter(|b| b != pagenor_doc::NO_CHAR_STYLE) {
                    params["basedOn"] = json!(b);
                }
                app.run("style.character.create", params)
            } else {
                let mut params = json!({"name": name, "chars": chars});
                if let Some(b) = based {
                    params["basedOn"] = if b == pagenor_doc::NO_CHAR_STYLE { Value::Null } else { json!(b) };
                }
                if !rename.is_empty() && rename != name {
                    params["rename"] = json!(rename);
                }
                app.run("style.character.edit", params)
            };
            if let Err(e) = &r {
                // Keep the dialog open with the reason (a taken name, a based-on loop).
                let mut d = d.clone();
                d.fields.insert("status".into(), json!(e));
                d.fields.insert("section".into(), json!("general"));
                app.ui.dialog = Some(d);
            }
            r
        }
        "deleteCharacterStyle" => {
            let name = d.s("name");
            let replace = d.s("replaceWith");
            app.run(
                "style.character.delete",
                json!({"name": name, "replaceWith": if replace.is_empty() { json!(pagenor_doc::NO_CHAR_STYLE) } else { json!(replace) }}),
            )
        }
        "justification" => {
            let st = app.session.doc().map_err(|e| e.to_string())?;
            let selection = serde_json::to_value(&st.selection).map_err(|e| e.to_string())?;
            if d.fields.get("document").and_then(Value::as_u64) != Some(st.uid) || d.fields.get("selection") != Some(&selection) {
                return Err("the document or text selection changed; reopen Justification".into());
            }
            let current = d.fields.get("current").cloned().unwrap_or_default();
            if let Err(e) = check_justification(&d, "", &current) {
                // The dialog stays open to be corrected.
                app.status(e.clone());
                let mut d = d;
                d.fields.insert("justifyError".into(), json!(e));
                app.ui.dialog = Some(d);
                return Err(e);
            }
            let attrs: Map<String, Value> = JUSTIFY_ATTRS.iter().filter_map(|k| d.fields.get(*k).map(|v| (k.to_string(), v.clone()))).collect();
            if attrs.is_empty() {
                return Ok(Value::Null);
            }
            app.run("type.para", json!({"attrs": attrs}))
        }
        "paragraphRules" => {
            let st = app.session.doc().map_err(|e| e.to_string())?;
            let selection = serde_json::to_value(&st.selection).map_err(|e| e.to_string())?;
            if d.fields.get("document").and_then(Value::as_u64) != Some(st.uid) || d.fields.get("selection") != Some(&selection) {
                return Err("the document or text selection changed; reopen Paragraph Rules".into());
            }
            let attrs = rule_edits(&d, "");
            if attrs.is_empty() { return Ok(Value::Null); }
            app.run("type.para", json!({"attrs":attrs}))
        }
        "swatchOptions" | "colorGroupOptions" | "layerSettings" => {
            let r = match d.id.as_str() {
                "swatchOptions" => options::confirm_swatch_options(app, &d),
                "colorGroupOptions" => options::confirm_color_group_options(app, &d),
                _ => options::confirm_layer_options(app, &d),
            };
            if let Err(e) = &r {
                // Keep the dialog open with the reason (a taken or empty name).
                let mut d = d.clone();
                d.fields.insert("status".into(), json!(e));
                app.ui.dialog = Some(d);
            }
            r
        }
        "colorPicker" => {
            let hex = d.s("hex");
            app.run("object.color", json!({"color": hex, "target": d.s("target"), "text": d.b("text")}))
        }
        "layerOptions" => {
            let hidden: Vec<Value> = d.fields.get("layers").and_then(Value::as_array).map(|a| a.iter().filter(|l| l["visible"] == false).map(|l| l["name"].clone()).collect()).unwrap_or_default();
            app.run("object.layerOptions", json!({"hidden": hidden}))
        }
        "colorSettings" => {
            let r = app.run("color.settings", json!({"rgb": d.s("rgb"), "cmyk": d.s("cmyk"), "intent": d.s("intent"), "bpc": d.b("bpc")}))?;
            app.ui.color_settings = Some(pagenor_color::cms::active_settings());
            app.canvas.shown = None;
            Ok(r)
        }
        "pdfImport" => {
            let crop = d.s("crop");
            if !d.s("page").trim().is_empty() && d.n("page").is_none_or(|p| !p.is_finite() || p < 1.0 || p.fract() != 0.0) {
                // A range or list ("4-5", "2,5") is not a page number: refuse it rather than place page 1.
                let e = "Enter a single page number; one page is placed at a time".to_string();
                let mut d = d;
                d.fields.insert("status".into(), json!(e));
                app.ui.dialog = Some(d);
                return Err(e);
            }
            if d.b("async") {
                return app.confirm_pdf_import(d.n("page").unwrap_or(1.0).max(1.0) as u64, if crop.is_empty() { "crop".into() } else { crop });
            }
            if let Some(target) = d.fields.get("target").and_then(Value::as_u64) {
                app.activate_import_target(&crate::ImportRequest { purpose: "place".into(), target: Some(target) })?;
            }
            app.open_file("file.place", json!({"path": d.s("path"), "pdfPage": d.n("page").unwrap_or(1.0).max(1.0) as u64, "pdfCrop": if crop.is_empty() { "crop".to_string() } else { crop }}))
        }
        "print" => print_form::confirm(app, d),
        "bookPdfExport" => book_pdf::confirm(app,d),
        "pdfExport" => {
            let result = (|| {
                if let Some(uid) = d.fields.get("uid").and_then(Value::as_u64)
                    && app.session.active().map(|st| st.uid) != Some(uid)
                {
                    return Err("The document changed. Reopen Export PDF for the current document.".into());
                }
                let settings = serde_json::from_value(Value::Object(d.fields.values.clone())).map_err(|e| e.to_string())?;
                let params = pdf_export_params(&d)?;
                // Keep the source options with the asynchronous save continuation.
                app.ui.dialog = Some(d.clone());
                let result = crate::menus::export_pdf(app, &params)?;
                if !result.is_null() && result["queued"] != true {
                    app.ui.pdf_export = settings;
                }
                Ok(result)
            })();
            match &result {
                Err(error) => { let mut d = d; d.fields.insert("error".into(), json!(error)); app.ui.dialog = Some(d); }
                Ok(Value::Null) => app.ui.dialog = Some(d),
                Ok(r) if r["queued"] == true => {},
                Ok(r) => crate::pdf_export_job::completed(app, r["path"].as_str().unwrap_or_default(), &r["pages"], &r["warnings"]),
            }
            result
        }
        "preferences" => {
            app.run(
                "prefs.set",
                json!({"scaleStrokes": d.b("scaleStrokes"), "dimensionsIncludeStroke": d.b("dimensionsIncludeStroke"), "transformationsAreTotals": d.b("transformationsAreTotals"), "absolutePageNumbers": d.b("absolutePageNumbers"), "highlightHj": d.b("highlightHj"), "highlightKeeps": d.b("highlightKeeps"), "highlightCustomTracking": d.b("highlightCustomTracking"), "highlightSubstitutedFonts": d.b("highlightSubstitutedFonts"), "richBlackOutput": d.b("richBlackOutput"), "typographersQuotes": d.b("typographersQuotes"), "showFontNamesInEnglish": d.b("showFontNamesInEnglish"), "smartTextReflow": d.b("smartTextReflow"),
                    "autocorrect": d.b("autocorrect"), "showAddedText": d.b("showAddedText"), "showNoteAnchors": d.b("showNoteAnchors"),
                    "recoveryMinutes": d.n("recoveryMinutes").unwrap_or(0.5),
                    "autocorrectList": d.s("autocorrectText").lines().filter_map(|l| {
                        let (a, b) = l.split_once('→').or_else(|| l.split_once("->"))?;
                        let (a, b) = (a.trim().to_lowercase(), b.trim().to_string());
                        (!a.is_empty() && !b.is_empty()).then(|| json!([a, b]))
                    }).collect::<Vec<_>>()}),
            )?;
            app.ui.dynamic_spelling = d.b("dynamicSpelling");
            if d.fields.contains_key("userWords") {
                let words: Vec<String> = d.s("userWords").lines().map(str::to_string).collect();
                app.run("spelling.setWords", json!({"words": words}))?;
            }
            if let Some(size) = d.n("storyEditorSize").filter(|v| v.is_finite()) {
                app.ui.story_editor_size = size.clamp(8.0, 36.0) as f32;
            }
            // Highlight options change the screen view only.
            app.canvas.shown = None;
            let view = match d.s("displayQuality").as_str() {
                "fast" => "view.fastDisplay",
                "typical" => "view.typicalDisplay",
                _ => "view.highQualityDisplay",
            };
            app.run(view, json!({}))?;
            app.run("window.richBlack", json!({"on": d.b("richBlack")}))?;
            // Apply the Tools column choice; the existing theme/favorite path follows below.
            if d.fields.contains_key("controlBarDock") {
                app.run("window.controlBarDock", json!({"dock": d.s("controlBarDock")}))?;
            }
            if d.fields.contains_key("toolsColumns") {
                app.run("window.toolsDoubleColumn", json!({"on": d.s("toolsColumns") == "double"}))?;
            }
            if let Some(v) = d.n("uiScale") {
                app.run("window.uiScale", json!({"scale": v / 100.0}))?;
            }
            if let Some(v) = d.fields.get("themeFavorites") {
                app.ui.theme_favorites = crate::theme_favorites::Favorites::from_value(v);
            }
            if d.fields.contains_key("brightness") {
                app.run("window.brightness", json!({"brightness": d.s("brightness")}))?;
            }
            if d.fields.contains_key("snap.alignEdges") {
                let mut snap = json!({
                    "alignEdges": d.b("snap.alignEdges"),
                    "alignCenters": d.b("snap.alignCenters"),
                    "smartDimensions": d.b("snap.dimensions"),
                    "smartSpacing": d.b("snap.spacing"),
                });
                if let Some(zone) = d.n("snap.zone") {
                    snap["zone"] = json!(zone);
                }
                app.run("view.snapPreferences", snap)?;
            }
            if !d.fields.contains_key("horizontalUnits") {
                return Ok(Value::Null);
            }
            let mut doc = json!({"horizontalUnits": d.fields["horizontalUnits"], "verticalUnits": d.fields["verticalUnits"]});
            let mut bg = json!({"relativeTo": d.s("bg.relativeTo"), "color": d.fields.get("bg.color").cloned().unwrap_or(json!([140, 205, 230]))});
            if let Some(v) = d.m("bg.start") {
                bg["start"] = json!(v.max(0.0));
            }
            if let Some(v) = d.m("bg.increment").filter(|v| *v > 0.0) {
                bg["increment"] = json!(v);
            }
            if let Some(v) = d.n("bg.viewThreshold") {
                bg["viewThreshold"] = json!((v / 100.0).clamp(0.05, 40.0));
            }
            doc["baselineGrid"] = bg;
            let mut grid = json!({"inBack": d.b("grid.inBack"), "color": d.fields.get("grid.color").cloned().unwrap_or(json!([200, 200, 200]))});
            for k in ["horizontal", "vertical"] {
                if let Some(v) = d.m(&format!("grid.{k}")).filter(|v| *v > 0.0) {
                    grid[k] = json!(v);
                }
            }
            if let Some(v) = d.n("grid.subdivisions") {
                grid["subdivisions"] = json!(v.clamp(1.0, 100.0) as u32);
            }
            doc["grid"] = grid;
            for k in ["marginColor", "columnColor", "bleedColor", "slugColor"] {
                if let Some(v) = d.fields.get(k) {
                    doc[k] = v.clone();
                }
            }
            if let (Some(h), Some(v)) = (d.m("pasteboard.h"), d.m("pasteboard.v")) {
                doc["pasteboard"] = json!([h.max(0.0), v.max(0.0)]);
            }
            if let Some(v) = d.fields.get("keyboardIncrement").and_then(Value::as_str).and_then(|s| parse_measure(s, Unit::Points).ok()) {
                doc["keyboardIncrement"] = json!(v.max(0.001));
            }
            let mut adv = json!({});
            for k in ["superscriptSize", "superscriptPosition", "subscriptSize", "subscriptPosition"] {
                if let Some(v) = d.n(&format!("adv.{k}")) {
                    adv[k] = json!(if k.ends_with("Size") { v.clamp(1.0, 200.0) } else { v.clamp(-500.0, 500.0) });
                }
            }
            doc["advancedType"] = adv;
            doc["overprintBlack"] = json!(d.b("overprintBlack"));
            doc["glyphFallback"] = json!(d.b("glyphFallback"));
            app.run("document.preferences", doc)
        }
        "deletePages" => {
            if app.session.active().map(|st| st.uid) != d.fields.get("documentUid").and_then(Value::as_u64) { return Err("The document for this deletion is no longer active.".into()); }
            if d.b("dontShowAgain") {
                app.ui.skip_delete_pages_warning = true;
            }
            app.run("layout.pages.delete", json!({"pages": d.fields.get("pages").cloned().unwrap_or_else(|| json!([]))}))
        }
        "pagesPanelOptions" => {
            use crate::panels::pages::{IconSize, PanelResize};
            let o = &mut app.ui.pages_panel;
            o.page_size = IconSize::from_key(&d.s("pageSize")).unwrap_or(o.page_size);
            o.page_thumbnails = d.b("pageThumbnails");
            o.parent_size = IconSize::from_key(&d.s("parentSize")).unwrap_or(o.parent_size);
            o.parents_vertical = d.b("parentsVertical");
            o.pages_on_top = d.s("layout") == "pagesOnTop";
            o.resize = PanelResize::from_key(&d.s("resize")).unwrap_or(o.resize);
            Ok(Value::Null)
        }
        "newWorkspace" => app.run("window.newWorkspace", json!({"name": d.s("name")})),
        "closeDocument" => {
            // The document may have moved in the tab row (or gone) while the dialog was open.
            let uid = d.fields.get("uid").and_then(Value::as_u64);
            let index = |app: &DesignApp| app.session.documents().iter().position(|doc| Some(doc.uid) == uid);
            let Some(i) = index(app) else { return Ok(Value::Null) };
            if !d.b("discard") {
                app.run("file.activate", json!({"index": i}))?;
                #[cfg(not(target_arch = "wasm32"))]
                if app.services.pick_save.is_none() && app.services.download.is_none() && app.session.active().is_some_and(|doc| doc.path.is_none()) {
                    let name = app.session.active().map(|doc| format!("{}.pgnr", doc.doc.title)).unwrap_or_else(|| "Untitled.pgnr".into());
                    let quitting = d.b("quitting");
                    return app.ask_save(&name, crate::file_dialogs::Bound::Document, move |app, path| {
                        app.run("file.saveAs", json!({"path":path}))?;
                        if let Some(index) = app.session.documents().iter().position(|doc| Some(doc.uid) == uid) { app.run("file.close", json!({"index":index}))?; }
                        if quitting { app.continue_quit(); }
                        Ok(Value::Null)
                    });
                }
                if let Err(error) = app.run("app.save", json!({})) {
                    #[cfg(not(target_arch = "wasm32"))]
                    app.cancel_quit();
                    app.ui.dialog = Some(d);
                    return Err(error);
                }
                // Still unsaved: the save was cancelled (no file chosen). Keep the document open.
                if app.session.documents().get(i).is_none_or(|doc| doc.is_dirty() || (doc.path.is_none() && app.services.download.is_none())) {
                    #[cfg(not(target_arch = "wasm32"))]
                    app.cancel_quit();
                    return Ok(Value::Null);
                }
            }
            let result = match index(app) {
                Some(i) => app.run("file.close", json!({"index": i})),
                None => Ok(Value::Null),
            };
            #[cfg(not(target_arch = "wasm32"))]
            if result.is_ok() && d.b("quitting") {
                app.continue_quit();
            }
            result
        }
        "importOptions" => app.open_file(
            "file.place",
            json!({"path": d.s("path"), "removeStyles": d.b("removeStyles"), "styleConflicts": d.s("styleConflicts"), "styleMap": d.fields.get("map").cloned().unwrap_or(json!({}))}),
        ),
        "fittingOptions" => {
            check_dialog_selection(app,&d,"Frame Fitting Options")?;
            let m = |k: &str| d.m(k).unwrap_or(0.0);
            app.run(
                "object.fittingOptions",
                json!({"autoFit": d.b("autoFit"), "fitting": d.s("fitting"), "align": d.n("align").unwrap_or(4.0) as u64,
                    "crop": [m("cropTop"), m("cropLeft"), m("cropBottom"), m("cropRight")]}),
            )
        }
        "qrCode" => {
            let mut p = Value::Object(d.fields.values.clone());
            // Nothing selected: a 2-inch code at the top left of the page in view.
            if let Some(st) = app.session.active().filter(|s| s.selection.items.is_empty()) {
                let abs = crate::canvas::current_page(app).unwrap_or(0);
                let (si, pi) = st.doc.page_loc(abs).unwrap_or((0, 0));
                let x = st.doc.spreads.get(si).and_then(|sp| sp.pages.get(pi)).map_or(0.0, |pg| pg.x);
                p["rect"] = json!([x + 36.0, 36.0, x + 180.0, 180.0]);
                p["spread"] = json!(si);
            }
            app.run("object.qrCode", p)
        }
        "polygonSettings" => app.run("tool.polygonSettings", json!({"sides": d.n("sides").unwrap_or(6.0) as u64, "starInset": d.n("starInset").unwrap_or(0.0)})),
        "findFont" => {
            let result = app.run("font.replace", json!({"family": d.s("family"), "style": d.s("style"), "toFamily": d.s("toFamily"), "toStyle": d.s("toStyle")}));
            let mut d = d;
            match &result {
                Ok(_) => {
                    d.fields.remove("_fonts");
                    d.fields.remove("family");
                    d.fields.remove("style");
                    d.fields.remove("error");
                }
                Err(error) => { d.fields.insert("error".into(), json!(error)); }
            }
            app.ui.dialog = Some(d);
            result
        }
        "insertXref" => {
            let format = d.s("format");
            let target = d.s("target");
            let params = match target.split_once(':') {
                Some(("a", id)) => json!({"anchor": id.parse::<u64>().unwrap_or(0), "format": format}),
                Some((sid, pi)) => json!({"story": sid.parse::<u64>().unwrap_or(0), "para": pi.parse::<u64>().unwrap_or(0), "format": format}),
                None => {
                    let mut d = d.clone();
                    d.fields.insert("status".into(), json!("Choose a destination paragraph or text anchor."));
                    app.ui.dialog = Some(d);
                    return Err("no destination chosen".into());
                }
            };
            app.run("xref.insert", params)
        }
        "footnoteOptions" => {
            let pt = |k: &str| d.pt(k).map_or(Value::Null, |v| json!(v));
            let mut p = json!({
                "style": d.s("style"), "startAt": d.n("startAt").unwrap_or(1.0).max(0.0) as u32, "restart": d.s("restart"),
                "prefix": d.s("prefix"), "suffix": d.s("suffix"), "affixIn": d.s("affixIn"), "refPosition": d.s("refPosition"),
                "refCharStyle": d.s("refCharStyle"), "paraStyle": d.s("paraStyle"),
                "separator": d.s("separator").replace("^t", "\t").replace("^m", "\u{2003}").replace("^>", "\u{2002}"),
                "spaceBefore": pt("spaceBefore"), "spaceBetween": pt("spaceBetween"), "firstBaseline": d.s("firstBaseline"),
                "firstBaselineMin": pt("firstBaselineMin"), "spanColumns": d.b("spanColumns"),
                "rule": {"on": d.b("rule.on"), "weight": pt("rule.weight"), "color": d.s("rule.color"), "width": pt("rule.width"),
                    "offset": pt("rule.offset"), "leftIndent": pt("rule.leftIndent")},
            });
            // Unparsable measures keep their current values.
            if let Some(o) = p.as_object_mut() {
                o.retain(|_, v| !v.is_null());
            }
            if let Some(r) = p.get_mut("rule").and_then(Value::as_object_mut) {
                r.retain(|_, v| !v.is_null());
            }
            app.run("footnote.options", p)
        }
        crate::effects_dialog::ID => crate::effects_dialog::confirm(app, &d),
        "alert" => Ok(Value::Null),
        "findChange" if d.b("objectMode") => Ok(Value::Null),
        "findChange" => app.run("find.change", json!({"find": d.s("find"), "change": d.s("change"), "grep": d.b("grep"), "caseSensitive": find_case_sensitive(&d), "wholeWord": d.b("wholeWord"), "scope": d.s("scope")})),
        MOVE_PAGES => {
            let r = move_pages_params(app, &d).and_then(|p| app.run("layout.pages.move", p));
            if let Err(e) = &r {
                let mut d = d.clone();
                d.fields.insert("status".into(), json!(e));
                app.ui.dialog = Some(d);
            }
            r
        }
        id if id.starts_with("cmd:") => {
            let cid = &id[4..];
            let doc = pagenor_engine::find_command(cid).map_or("", |c| c.params);
            let mut p = Map::new();
            for f in command_fields(doc) {
                match d.fields.get(&f.key) {
                    Some(Value::String(v)) if !v.trim().is_empty() => {
                        let v = v.trim();
                        // Numbers, booleans, arrays and objects as JSON; anything else is a string.
                        let parsed = serde_json::from_str::<Value>(v).ok().filter(|x| !x.is_string());
                        p.insert(f.key, parsed.unwrap_or_else(|| json!(v)));
                    }
                    Some(Value::String(_)) | None => {}
                    Some(value) => {
                        // Control/MCP callers can supply JSON directly. Preserve its type,
                        // including explicit null, for the command to interpret.
                        p.insert(f.key, value.clone());
                    }
                }
            }
            let r = app.run(cid, Value::Object(p));
            if let Err(e) = &r {
                // Keep the dialog open with the error.
                let mut d = d.clone();
                d.fields.insert("status".into(), json!(e));
                app.ui.dialog = Some(d);
            }
            r
        }
        other => Err(format!("unknown dialog {other}")),
    }
}

/// Paragraph Style Options: sections in a left list (like InDesign), fields on the right.
/// Edited values are stored as `p.<attr>` / `c.<attr>` fields and applied on OK.
/// Is `p` a pattern the GREP styles can use? (Checked as the user types.)
fn regex_ok(p: &str) -> Result<(), ()> {
    if p.is_empty() {
        return Ok(());
    }
    regex::Regex::new(p).map(|_| ()).map_err(|_| ())
}

/// Edit a complete rule so changing one control preserves inherited and previously edited values.
const RULES: [(&str, &str); 2] = [("ruleAbove", "Rule Above"), ("ruleBelow", "Rule Below")];

/// A rule as the dialog shows it: `current[which]` (the resolved rule, inherited values included)
/// with the fields edited in the dialog (`{prefix}{which}.{field}`) on top.
fn shown_rule(d: &Dialog, prefix: &str, which: &str, current: &Value) -> Value {
    let mut r = match current.get(which) {
        Some(Value::Object(m)) => m.clone(),
        _ => Map::new(),
    };
    let edited = format!("{prefix}{which}.");
    for (k, v) in d.fields.iter() {
        if let Some(field) = k.strip_prefix(&edited) {
            r.insert(field.into(), v.clone());
        }
    }
    Value::Object(r)
}

/// The paragraph attributes of the Justification controls.
pub const JUSTIFY_ATTRS: [&str; 12] = [
    "wordSpaceMin",
    "wordSpaceDesired",
    "wordSpaceMax",
    "letterSpaceMin",
    "letterSpaceDesired",
    "letterSpaceMax",
    "glyphScaleMin",
    "glyphScaleDesired",
    "glyphScaleMax",
    "composer",
    "kashidas",
    "koreanCharBreaks",
];

/// The spacing rows of the Justification controls: (label, attribute stem, allowed percent range).
const JUSTIFY_ROWS: [(&str, &str, (f64, f64)); 3] = [
    ("Word Spacing", "wordSpace", (0.0, 1000.0)),
    ("Letter Spacing", "letterSpace", (-100.0, 500.0)),
    ("Glyph Scaling", "glyphScale", (50.0, 200.0)),
];

/// Checks the edited spacing values: each within its range, and minimum ≤ desired ≤ maximum
/// (values left mixed are not compared).
fn check_justification(d: &Dialog, prefix: &str, current: &Value) -> Result<(), String> {
    for (label, stem, (lo, hi)) in JUSTIFY_ROWS {
        let mut edited = false;
        let mut known = Vec::new();
        for suffix in ["Min", "Desired", "Max"] {
            let key = format!("{stem}{suffix}");
            let v = match d.fields.get(&format!("{prefix}{key}")) {
                Some(v) => {
                    edited = true;
                    let pct =
                        v.as_f64().map(|x| x * 100.0).filter(|x| x.is_finite()).ok_or_else(|| format!("Justification: {label} is not a number"))?;
                    // The fields show whole percents; compare what was shown.
                    if pct.round() < lo || pct.round() > hi {
                        return Err(format!("Justification: {label} must be between {lo}% and {hi}%"));
                    }
                    Some(pct)
                }
                None => current[key.as_str()].as_f64().map(|x| x * 100.0),
            };
            known.extend(v);
        }
        if edited && known.windows(2).any(|w| w[0] > w[1] + 1e-9) {
            return Err(format!("Justification: {label} needs Minimum ≤ Desired ≤ Maximum"));
        }
    }
    Ok(())
}

/// The Justification controls (the Justification dialog, and the Paragraph Style Options section).
/// `current` holds the resolved paragraph attributes, `null` where the selected paragraphs differ
/// (the field shows empty); each edit is stored as `{prefix}{attr}`, so OK changes only the fields
/// edited.
fn justification(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, prefix: &str, current: &Value) {
    let cur = |d: &Dialog, k: &str| d.fields.get(&format!("{prefix}{k}")).cloned().unwrap_or_else(|| current[k].clone());
    egui::Grid::new("psj").num_columns(4).spacing([8.0, 6.0]).show(ui, |ui| {
        ui.label("");
        crate::rtl::label(ui, crate::i18n::tr(lang, "Minimum"));
        crate::rtl::label(ui, crate::i18n::tr(lang, "Desired"));
        crate::rtl::label(ui, crate::i18n::tr(lang, "Maximum"));
        ui.end_row();
        for (label, base, _) in JUSTIFY_ROWS {
            crate::rtl::label(ui, crate::i18n::tr(lang, &format!("{label}:")));
            for suffix in ["Min", "Desired", "Max"] {
                let key = format!("{base}{suffix}");
                let v = cur(d, &key).as_f64().map(|x| x * 100.0);
                if let Some(n) = ui.scope(|ui| crate::widgets::number(ui, &format!("ps{key}"), v, "%", 60.0, 0)).inner {
                    d.fields.insert(format!("{prefix}{key}"), json!(n / 100.0));
                }
            }
            ui.end_row();
        }
    });
    ui.horizontal_wrapped(|ui| {
        crate::rtl::label(ui, crate::i18n::tr(lang, "Composer:"));
        let composer = cur(d, "composer");
        for (id, label) in [("worldReady", "World-Ready Paragraph Composer"), ("worldReadySingleLine", "World-Ready Single-line Composer")] {
            if ui.selectable_label(composer.as_str() == Some(id), label).clicked() {
                d.fields.insert(format!("{prefix}composer"), json!(id));
            }
        }

        if ui.selectable_label(composer.as_str() == Some("paragraph"), crate::rtl::widget(ui, crate::i18n::tr(lang, "Paragraph Composer"))).clicked()
        {
            d.fields.insert(format!("{prefix}composer"), json!("paragraph"));
        }
        if ui
            .selectable_label(composer.as_str() == Some("singleLine"), crate::rtl::widget(ui, crate::i18n::tr(lang, "Single-line Composer")))
            .clicked()
        {
            d.fields.insert(format!("{prefix}composer"), json!("singleLine"));
        }
    });
    for (label, key, text, default) in [
        ("Insert Kashidas:", "kashidas", "In justified Arabic text", true),
        ("Korean Line Breaks:", "koreanCharBreaks", "Between syllables (not only at spaces)", false),
    ] {
        ui.horizontal_wrapped(|ui| {
            crate::rtl::label(ui, crate::i18n::tr(lang, label));
            let v = cur(d, key);
            let mut on = v.as_bool().unwrap_or(default);
            if ui.add(egui::Checkbox::new(&mut on, crate::rtl::widget(ui, crate::i18n::tr(lang, text))).indeterminate(v.is_null())).changed() {
                d.fields.insert(format!("{prefix}{key}"), json!(on));
            }
        });
    }
    if let Some(e) = d.fields.get("justifyError").and_then(Value::as_str) {
        ui.add_space(6.0);
        crate::rtl::label(ui, egui::RichText::new(e).color(ui.visuals().error_fg_color));
    }
}

/// The rule fields edited in the dialog, as `type.para` attrs: `{ruleAbove?: {…}, ruleBelow?: {…}}`.
fn rule_edits(d: &Dialog, prefix: &str) -> Map<String, Value> {
    let mut out = Map::new();
    for (which, _) in RULES {
        let edited = format!("{prefix}{which}.");
        let fields: Map<String, Value> = d.fields.iter().filter_map(|(k, v)| k.strip_prefix(&edited).map(|f| (f.to_string(), v.clone()))).collect();
        if !fields.is_empty() {
            out.insert(which.into(), Value::Object(fields));
        }
    }
    out
}

fn paragraph_rules_dialog(app: &DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let which = if d.s("rule") == "ruleBelow" { "ruleBelow" } else { "ruleAbove" };
    egui::ComboBox::from_id_salt("paragraph_rule_choice")
        .selected_text(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, if which == "ruleBelow" { "Rule Below" } else { "Rule Above" })))
        .show_ui(ui, |ui| {
            for (key, label) in RULES {
                if ui.selectable_label(key == which, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label))).clicked() {
                    d.fields.insert("rule".into(), json!(key));
                }
            }
        });
    let current = d.fields.get("current").cloned().unwrap_or_default();
    let shown = shown_rule(d, "", which, &current);
    let rule = match serde_json::from_value::<pagenor_doc::Rule>(shown.clone()) {
        Ok(r) => r,
        Err(e) => {
            crate::rtl::label(ui, format!("Paragraph Rules: {e}"));
            return;
        }
    };
    let Some(st) = app.session.active() else { return };
    let field = format!("p.{which}");
    let mut controls = Dialog::new("", json!({field.clone():shown}));
    paragraph_rule(ui, &mut controls, &app.ui.language, &st.doc, which, if which == "ruleBelow" { "Rule Below" } else { "Rule Above" }, &rule);
    if let Some(Value::Object(changed)) = controls.fields.get(&field) {
        for (key, value) in changed {
            if shown.get(key) != Some(value) {
                d.fields.insert(format!("{which}.{key}"), value.clone());
            }
        }
    }
}

fn paragraph_rule(ui: &mut egui::Ui, d: &mut Dialog, lang: &str, doc: &pagenor_doc::Document, key: &str, label: &str, inherited: &pagenor_doc::Rule) {
    let field = format!("p.{key}");
    let mut rule = match d.fields.get(&field).filter(|v| !v.is_null()) {
        Some(value) => match serde_json::from_value::<pagenor_doc::Rule>(value.clone()) {
            Ok(rule) => rule,
            Err(error) => {
                crate::rtl::label(ui, format!("{label}: {error}"));
                return;
            }
        },
        None => inherited.clone(),
    };
    let before = rule.clone();
    ui.checkbox(&mut rule.on, crate::rtl::widget(ui, egui::RichText::new(crate::i18n::tr(lang, label)).font(semibold(12.0))));
    ui.add_enabled_ui(rule.on, |ui| {
        egui::Grid::new(key).num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            crate::rtl::label(ui, crate::i18n::tr(lang, "Weight:"));
            if let Some(value) = crate::widgets::number(ui, &format!("{key}_weight"), Some(rule.weight), " pt", 70.0, 3) {
                rule.weight = value.clamp(0.0, 14400.0);
            }
            ui.end_row();
            crate::rtl::label(ui, crate::i18n::tr(lang, "Color:"));
            egui::ComboBox::from_id_salt(format!("{key}_color")).selected_text(crate::rtl::widget(ui, &rule.color)).width(150.0).show_ui(ui, |ui| {
                for name in std::iter::once(pagenor_doc::TEXT_COLOR).chain(doc.swatches.iter().map(|sw| sw.name.as_str())) {
                    if ui.selectable_label(rule.color == name, crate::rtl::widget(ui, name)).clicked() {
                        rule.color = name.into();
                    }
                }
            });
            ui.end_row();
            crate::rtl::label(ui, crate::i18n::tr(lang, "Tint:"));
            if let Some(value) = crate::widgets::number(ui, &format!("{key}_tint"), Some(f64::from(rule.tint) * 100.0), "%", 70.0, 1) {
                rule.tint = (value.clamp(0.0, 100.0) / 100.0) as f32;
            }
            ui.end_row();
            crate::rtl::label(ui, crate::i18n::tr(lang, "Width:"));
            egui::ComboBox::from_id_salt(format!("{key}_width"))
                .selected_text(crate::rtl::widget(ui, crate::i18n::tr(lang, if rule.column_width { "Column" } else { "Text" })))
                .show_ui(ui, |ui| {
                    for (value, label) in [(true, "Column"), (false, "Text")] {
                        if ui.selectable_label(rule.column_width == value, crate::rtl::widget(ui, crate::i18n::tr(lang, label))).clicked() {
                            rule.column_width = value;
                        }
                    }
                });
            ui.end_row();
            for (attr, label, value) in [
                ("offset", "Offset:", &mut rule.offset),
                ("leftIndent", "Left Indent:", &mut rule.left_indent),
                ("rightIndent", "Right Indent:", &mut rule.right_indent),
            ] {
                crate::rtl::label(ui, crate::i18n::tr(lang, label));
                if let Some(number) = crate::widgets::number(ui, &format!("{key}_{attr}"), Some(*value), " pt", 70.0, 2) {
                    *value = number.clamp(-14400.0, 14400.0);
                }
                ui.end_row();
            }
        });
    });
    if rule != before
        && let Ok(value) = serde_json::to_value(rule)
    {
        d.fields.insert(field, value);
    }
}

/// Preview the changed style attributes through the same engine commands as OK. Renaming and
/// export tagging have no visual effect and wait for OK, so the dialog can keep looking up the
/// original style while the preview is visible. The interaction restores its starting document
/// before each update, including after a field is cleared or Preview is switched off.
fn style_options_preview(app: &mut DesignApp, d: &mut Dialog) {
    let uid = app.session.active().map(|st| st.uid);
    if let Some(target) = d.fields.get("_styleSourceUid").and_then(Value::as_u64) {
        if uid != Some(target) {
            d.fields.insert("status".into(), json!("The original document is no longer active."));
            return;
        }
    } else {
        d.fields.insert("_styleSourceUid".into(), json!(uid));
    }

    let shown = d.fields.get(STYLE_PREVIEWED).cloned();
    if !d.b("preview") || d.b("new") {
        if shown.is_some() {
            app.session.cancel_interaction();
            d.fields.remove(STYLE_PREVIEWED);
            d.fields.remove("status");
        }
        return;
    }
    let paragraph = d.id == "paragraphStyleOptions";
    let mut params = json!({"name": d.s("name"), "chars": {}});
    if paragraph {
        params["para"] = json!({});
    }
    for (key, value) in &*d.fields {
        if let Some(attr) = key.strip_prefix("c.") {
            params["chars"][attr] = value.clone();
        } else if paragraph && let Some(attr) = key.strip_prefix("p.") {
            if let Some((attr, field)) = attr.split_once('.') {
                if params["para"][attr].is_null() {
                    params["para"][attr] = json!({});
                }
                if let Some(fields) = params["para"][attr].as_object_mut() {
                    fields.insert(field.into(), value.clone());
                }
            } else {
                params["para"][attr] = value.clone();
            }
        }
    }
    if let Some(based) = d.fields.get("basedOn") {
        params["basedOn"] = match based.as_str() {
            Some(pagenor_doc::NO_PARA_STYLE | pagenor_doc::NO_CHAR_STYLE) => Value::Null,
            _ => based.clone(),
        };
    }
    if shown.as_ref() == Some(&params) {
        return;
    }
    if shown.is_none()
        && let Err(error) = app.session.begin_interaction("Style Options")
    {
        d.fields.insert("status".into(), json!(error.to_string()));
        return;
    }
    let command = if paragraph { "style.paragraph.edit" } else { "style.character.edit" };
    match app.session.preview(command, params.clone()) {
        Ok(()) => d.fields.remove("status"),
        Err(error) => d.fields.insert("status".into(), json!(error.to_string())),
    };
    d.fields.insert(STYLE_PREVIEWED.into(), params);
}

fn paragraph_style_options(app: &mut DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let name = d.s("name");
    let new = d.b("new");
    let Some(doc) = app.session.active().map(|st| st.doc.clone()) else { return };
    let style = match doc.styles.para(&name) {
        _ if new => pagenor_doc::ParagraphStyle {
            name: String::new(),
            based_on: None,
            next_style: None,
            para: Default::default(),
            chars: Default::default(),
            shortcut: String::new(),
        },
        Some(s) => s.clone(),
        None => {
            ui.label(format!("No style named {name}"));
            return;
        }
    };
    if new && !d.fields.contains_key("rename") {
        d.fields.insert("rename".into(), json!(next_style_name(&doc.styles, true)));
    }
    let names: Vec<String> = doc.styles.paragraph.iter().map(|p| p.name.clone()).filter(|n| new || *n != name).collect();
    // A new style shows what it would inherit from its Based On.
    let (pp, cp) = doc.styles.resolve_para_style(if new { d.fields.get("basedOn").and_then(Value::as_str).unwrap_or("") } else { &name });
    let units = doc.settings.horizontal_units;
    let pv = serde_json::to_value(&pp).unwrap_or_default();
    let cv = serde_json::to_value(&cp).unwrap_or_default();
    let cur = |d: &Dialog, k: &str, base: &Value| d.fields.get(k).cloned().unwrap_or_else(|| base.clone());
    ui.set_min_width(560.0);
    ui.horizontal_top(|ui| {
        // A fixed height: the separator would otherwise stretch the dialog to the window.
        ui.set_min_height(500.0);
        ui.set_max_height(500.0);

        section_list(
            &app.ui.language,
            ui,
            d,
            &[
                ("general", "General"),
                ("chars", "Basic Character Formats"),
                ("advanced", "Advanced Character Formats"),
                ("indents", "Indents and Spacing"),
                ("tabs", "Tabs"),
                ("rules", "Paragraph Rules"),
                ("border", "Paragraph Border"),
                ("shading", "Paragraph Shading"),
                ("keep", "Keep Options"),
                ("hyph", "Hyphenation"),
                ("justify", "Justification"),
                ("span", "Span Columns"),
                ("nested", "Drop Caps and Nested Styles"),
                ("grep", "GREP Style"),
                ("bullets", "Bullets and Numbering"),
                ("color", "Character Color"),
                ("openType", "OpenType Features"),
                ("underline", "Underline Options"),
                ("strikethrough", "Strikethrough Options"),
                ("export", "Export Tagging"),
            ],
        );
        ui.separator();
        let cnames: Vec<String> = app.session.active().map(|s| s.doc.styles.character.iter().map(|c| c.name.clone()).collect()).unwrap_or_default();
        ui.vertical(|ui| {
            egui::ScrollArea::vertical().id_salt("paragraph-style-section").auto_shrink([false, false]).max_height(480.0).show(ui, |ui| {
                match d.s("section").as_str() {
                    "export" => {
                        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "EPUB and HTML")).font(semibold(12.0)));
                        let et = app.session.active().and_then(|s| s.doc.styles.export_tag(&name, false).cloned()).unwrap_or_default();
                        if !d.fields.contains_key("x.tag") {
                            d.fields.insert("x.tag".into(), json!(if et.tag.is_empty() { "[Automatic]" } else { et.tag.as_str() }));
                            d.fields.insert("x.class".into(), json!(et.class));
                        }
                        ui.horizontal(|ui| {
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Tag:"));
                            let cur = d.s("x.tag");
                            egui::ComboBox::from_id_salt("export_tag")
                                .selected_text(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, &cur)))
                                .show_ui(ui, |ui| {
                                    for t in [
                                        "[Automatic]",
                                        "p",
                                        "h1",
                                        "h2",
                                        "h3",
                                        "h4",
                                        "h5",
                                        "h6",
                                        "blockquote",
                                        "pre",
                                        "li",
                                        "figcaption",
                                        "aside",
                                        "div",
                                    ] {
                                        if ui.selectable_label(cur == t, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, t))).clicked() {
                                            d.fields.insert("x.tag".into(), json!(t));
                                        }
                                    }
                                });
                        });
                        ui.horizontal(|ui| {
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Class:"));
                            text_field(ui, d, "x.class", 160.0);
                        });
                    }
                    "nested" => {
                        let lines_before = cur(d, "p.dropCapLines", &pv["dropCapLines"]);
                        let chars_before = cur(d, "p.dropCapChars", &pv["dropCapChars"]);
                        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Drop Caps")).font(semibold(12.0)));
                        egui::Grid::new("psdc").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                            for (label, key, max) in [
                                ("Lines:", "dropCapLines", pagenor_compose::MAX_DROP_CAP_LINES),
                                ("Characters:", "dropCapChars", pagenor_compose::MAX_DROP_CAP_CHARS),
                            ] {
                                crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, label));
                                let v = cur(d, &format!("p.{key}"), &pv[key]).as_f64();
                                if let Some(n) = crate::widgets::NumField::number(&format!("ps{key}"), v, "", 0)
                                    .label(crate::i18n::tr(&app.ui.language, label))
                                    .width(60.0)
                                    .show(ui)
                                {
                                    d.fields.insert(format!("p.{key}"), json!((n.max(0.0) as u64).min(max as u64)));
                                }
                                ui.end_row();
                            }
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Character Style:"));
                            let style = cur(d, "p.dropCapStyle", &pv["dropCapStyle"]).as_str().unwrap_or("").to_string();
                            let style = if style.is_empty() { pagenor_doc::NO_CHAR_STYLE.to_string() } else { style };
                            egui::ComboBox::from_id_salt("ps_dropcap_style")
                                .selected_text(crate::rtl::widget(ui, crate::i18n::style_name(&app.ui.language, &style)))
                                .width(160.0)
                                .show_ui(ui, |ui| {
                                    for c in &cnames {
                                        if ui
                                            .selectable_label(*c == style, crate::rtl::widget(ui, crate::i18n::style_name(&app.ui.language, c)))
                                            .clicked()
                                        {
                                            d.fields.insert("p.dropCapStyle".into(), json!(c));
                                        }
                                    }
                                });
                            ui.end_row();
                        });
                        const AUTO_CHARS: &str = "byLines.p.dropCapChars";
                        if cur(d, "p.dropCapChars", &pv["dropCapChars"]) != chars_before {
                            d.fields.remove(AUTO_CHARS);
                        }
                        let lines = cur(d, "p.dropCapLines", &pv["dropCapLines"]);
                        if lines != lines_before {
                            if lines.as_u64().is_some_and(|n| n > 0) && cur(d, "p.dropCapChars", &pv["dropCapChars"]).as_f64() == Some(0.0) {
                                let before = d.fields.get("p.dropCapChars").cloned().unwrap_or(Value::Null);
                                d.fields.insert(AUTO_CHARS.into(), before);
                                d.fields.insert("p.dropCapChars".into(), json!(1));
                                app.status(crate::i18n::tr(&app.ui.language, "Characters set to 1").to_owned());
                            } else if lines.as_u64() == Some(0)
                                && let Some(before) = d.fields.remove(AUTO_CHARS)
                            {
                                if before.is_null() {
                                    d.fields.remove("p.dropCapChars");
                                } else {
                                    d.fields.insert("p.dropCapChars".into(), before);
                                }
                            }
                        }
                        for (label, key) in [("Align Left Edge", "dropCapAlignLeft"), ("Scale for Descenders", "dropCapScaleDescenders")] {
                            let mut on = cur(d, &format!("p.{key}"), &pv[key]).as_bool().unwrap_or(false);
                            if ui.checkbox(&mut on, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label))).changed() {
                                d.fields.insert(format!("p.{key}"), json!(on));
                            }
                        }
                        ui.add_space(8.0);
                        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Nested Styles")).font(semibold(12.0)));
                        let mut list: Vec<Value> = cur(d, "p.nestedStyles", &pv["nestedStyles"]).as_array().cloned().unwrap_or_default();
                        let mut changed = false;
                        let mut remove = None;
                        for (i, ns) in list.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                let style = ns["style"].as_str().unwrap_or("[None]").to_string();
                                egui::ComboBox::from_id_salt(("ns_style", i))
                                    .selected_text(crate::rtl::widget(ui, crate::i18n::style_name(&app.ui.language, &style)))
                                    .width(110.0)
                                    .show_ui(ui, |ui| {
                                        for c in &cnames {
                                            if ui
                                                .selectable_label(*c == style, crate::rtl::widget(ui, crate::i18n::style_name(&app.ui.language, c)))
                                                .clicked()
                                            {
                                                ns["style"] = json!(c);
                                                changed = true;
                                            }
                                        }
                                    });
                                let through = ns["through"].as_bool().unwrap_or(true);
                                egui::ComboBox::from_id_salt(("ns_thr", i))
                                    .selected_text(crate::rtl::widget(
                                        ui,
                                        crate::i18n::tr(&app.ui.language, if through { "through" } else { "up to" }),
                                    ))
                                    .width(70.0)
                                    .show_ui(ui, |ui| {
                                        for (v, l) in [(true, "through"), (false, "up to")] {
                                            if ui
                                                .selectable_label(v == through, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, l)))
                                                .clicked()
                                            {
                                                ns["through"] = json!(v);
                                                changed = true;
                                            }
                                        }
                                    });
                                let mut n = ns["count"].as_u64().unwrap_or(1) as u32;
                                let mut count_value = |ui: &mut egui::Ui, ns: &mut Value, changed: &mut bool| {
                                    if ui.add(egui::DragValue::new(&mut n).range(1..=999)).changed() {
                                        ns["count"] = json!(n);
                                        *changed = true;
                                    }
                                };
                                if !crate::i18n::category_first(&app.ui.language) {
                                    count_value(ui, ns, &mut changed);
                                }
                                let kind = ns["until"]["kind"].as_str().unwrap_or("words").to_string();
                                egui::ComboBox::from_id_salt(("ns_until", i))
                                    .selected_text(crate::rtl::widget(
                                        ui,
                                        if crate::i18n::category_first(&app.ui.language) {
                                            format!("{}:", crate::i18n::tr(&app.ui.language, &kind))
                                        } else {
                                            crate::i18n::tr(&app.ui.language, &kind).to_owned()
                                        },
                                    ))
                                    .width(100.0)
                                    .show_ui(ui, |ui| {
                                        for k in [
                                            "sentences",
                                            "words",
                                            "characters",
                                            "letters",
                                            "digits",
                                            "tab",
                                            "forcedLineBreak",
                                            "emSpace",
                                            "enSpace",
                                            "dropcap",
                                            "chars",
                                        ] {
                                            if ui.selectable_label(k == kind, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, k))).clicked()
                                            {
                                                ns["until"] = if k == "chars" { json!({"kind": "chars", "chars": ":"}) } else { json!({"kind": k}) };
                                                changed = true;
                                            }
                                        }
                                    });
                                if crate::i18n::category_first(&app.ui.language) {
                                    count_value(ui, ns, &mut changed);
                                }
                                if kind == "chars" {
                                    let mut c = ns["until"]["chars"].as_str().unwrap_or("").to_string();
                                    if ui.add(egui::TextEdit::singleline(&mut c).desired_width(40.0)).changed() {
                                        ns["until"]["chars"] = json!(c);
                                        changed = true;
                                    }
                                }
                                if ui
                                    .small_button("×")
                                    .on_hover_ui(|ui| {
                                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Delete"));
                                    })
                                    .clicked()
                                {
                                    remove = Some(i);
                                }
                            });
                        }
                        if let Some(i) = remove {
                            list.remove(i);
                            changed = true;
                        }
                        if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "New Nested Style"))).clicked() {
                            list.push(
                                json!({"style": cnames.get(1).cloned().unwrap_or_default(), "through": true, "count": 1, "until": {"kind": "words"}}),
                            );
                            changed = true;
                        }
                        if changed {
                            d.fields.insert("p.nestedStyles".into(), Value::Array(list));
                        }
                        ui.add_space(8.0);
                        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Nested Line Styles")).font(semibold(12.0)));
                        let mut lines: Vec<Value> = cur(d, "p.nestedLineStyles", &pv["nestedLineStyles"]).as_array().cloned().unwrap_or_default();
                        let mut changed = false;
                        let mut remove = None;
                        for (i, l) in lines.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                let style = l["style"].as_str().unwrap_or("").to_string();
                                egui::ComboBox::from_id_salt(("nls_style", i))
                                    .selected_text(crate::rtl::widget(ui, crate::i18n::style_name(&app.ui.language, &style)))
                                    .width(130.0)
                                    .show_ui(ui, |ui| {
                                        for c in &cnames {
                                            if ui
                                                .selectable_label(*c == style, crate::rtl::widget(ui, crate::i18n::style_name(&app.ui.language, c)))
                                                .clicked()
                                            {
                                                l["style"] = json!(c);
                                                changed = true;
                                            }
                                        }
                                    });
                                crate::rtl::label(
                                    ui,
                                    if crate::i18n::category_first(&app.ui.language) {
                                        format!("{}:", crate::i18n::tr(&app.ui.language, "lines"))
                                    } else {
                                        crate::i18n::tr(&app.ui.language, "for").to_owned()
                                    },
                                );
                                let mut n = l["lines"].as_u64().unwrap_or(1) as u32;
                                if ui.add(egui::DragValue::new(&mut n).range(1..=999)).changed() {
                                    l["lines"] = json!(n);
                                    changed = true;
                                }
                                if !crate::i18n::category_first(&app.ui.language) {
                                    crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, if n == 1 { "line" } else { "lines" }));
                                }
                                if ui
                                    .small_button("×")
                                    .on_hover_ui(|ui| {
                                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Delete"));
                                    })
                                    .clicked()
                                {
                                    remove = Some(i);
                                }
                            });
                        }
                        if let Some(i) = remove {
                            lines.remove(i);
                            changed = true;
                        }
                        if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "New Line Style"))).clicked() {
                            lines.push(json!({"style": cnames.get(1).cloned().unwrap_or_default(), "lines": 1}));
                            changed = true;
                        }
                        if changed {
                            d.fields.insert("p.nestedLineStyles".into(), Value::Array(lines));
                        }
                    }
                    "grep" => {
                        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "GREP Styles")).font(semibold(12.0)));
                        let mut list: Vec<Value> = cur(d, "p.grepStyles", &pv["grepStyles"]).as_array().cloned().unwrap_or_default();
                        let mut changed = false;
                        let mut remove = None;
                        for (i, g) in list.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Apply Style:"));
                                let style = g["style"].as_str().unwrap_or("").to_string();
                                egui::ComboBox::from_id_salt(("gs_style", i))
                                    .selected_text(crate::rtl::widget(ui, crate::i18n::style_name(&app.ui.language, &style)))
                                    .width(110.0)
                                    .show_ui(ui, |ui| {
                                        for c in &cnames {
                                            if ui
                                                .selectable_label(*c == style, crate::rtl::widget(ui, crate::i18n::style_name(&app.ui.language, c)))
                                                .clicked()
                                            {
                                                g["style"] = json!(c);
                                                changed = true;
                                            }
                                        }
                                    });
                                crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "To Text:"));
                                let mut pat = g["pattern"].as_str().unwrap_or("").to_string();
                                let bad = regex_ok(&pat).is_err();
                                let r = ui.add(
                                    egui::TextEdit::singleline(&mut pat)
                                        .desired_width(150.0)
                                        .text_color_opt(bad.then_some(egui::Color32::from_rgb(240, 90, 90))),
                                );
                                if r.changed() {
                                    g["pattern"] = json!(pat);
                                    changed = true;
                                }
                                if ui
                                    .small_button("×")
                                    .on_hover_ui(|ui| {
                                        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Delete"));
                                    })
                                    .clicked()
                                {
                                    remove = Some(i);
                                }
                            });
                        }
                        if let Some(i) = remove {
                            list.remove(i);
                            changed = true;
                        }
                        if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "New GREP Style"))).clicked() {
                            list.push(json!({"style": cnames.get(1).cloned().unwrap_or_default(), "pattern": "\\d+"}));
                            changed = true;
                        }
                        if changed {
                            d.fields.insert("p.grepStyles".into(), Value::Array(list));
                        }
                    }
                    "chars" => basic_character_formats(app, ui, d, &CharFields { base: &cv, sparse: false }),
                    "indents" => {
                        egui::Grid::new("psi").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Alignment:"));
                            let a: pagenor_doc::Align = serde_json::from_value(cur(d, "p.align", &pv["align"])).unwrap_or_default();
                            egui::ComboBox::from_id_salt("psalign")
                                .selected_text(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, a.label())))
                                .width(240.0)
                                .show_ui(ui, |ui| {
                                    for al in pagenor_doc::Align::ALL {
                                        if ui
                                            .selectable_label(al == a, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, al.label())))
                                            .clicked()
                                        {
                                            d.fields.insert("p.align".into(), serde_json::to_value(al).unwrap_or_default());
                                        }
                                    }
                                });
                            ui.end_row();
                            for (label, key) in [
                                ("Left Indent:", "leftIndent"),
                                ("First Line Indent:", "firstLineIndent"),
                                ("Right Indent:", "rightIndent"),
                                ("Space Before:", "spaceBefore"),
                                ("Space After:", "spaceAfter"),
                            ] {
                                crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, label));
                                let v = cur(d, &format!("p.{key}"), &pv[key]).as_f64();
                                if let Some(n) = crate::widgets::measure(ui, &format!("ps{key}"), v, units, 80.0) {
                                    d.fields.insert(format!("p.{key}"), json!(n));
                                }
                                ui.end_row();
                            }
                        });
                    }
                    "hyph" => {
                        let mut h = cur(d, "p.hyphenate", &pv["hyphenate"]).as_bool().unwrap_or(true);
                        if ui.checkbox(&mut h, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Hyphenate"))).changed() {
                            d.fields.insert("p.hyphenate".into(), json!(h));
                        }
                        egui::Grid::new("psh").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                            for (label, key) in [
                                ("Words with at Least:", "hyphMinWord"),
                                ("After First:", "hyphAfterFirst"),
                                ("Before Last:", "hyphBeforeLast"),
                                ("Hyphen Limit:", "hyphLimit"),
                            ] {
                                crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, label));
                                let v = cur(d, &format!("p.{key}"), &pv[key]).as_f64();
                                if let Some(n) = crate::widgets::number(ui, &format!("ps{key}"), v, "", 60.0, 0) {
                                    d.fields.insert(format!("p.{key}"), json!(n.max(0.0) as u64));
                                }
                                ui.end_row();
                            }
                        });
                    }
                    "justify" => justification(&app.ui.language, ui, d, "p.", &pv),
                    "tabs" => style_tabs(&app.ui.language, ui, d, &pv, &doc),
                    "rule" | "rules" => {
                        egui::ScrollArea::vertical().max_height(370.0).show(ui, |ui| {
                            paragraph_rule(ui, d, &app.ui.language, &doc, "ruleAbove", "Rule Above", &pp.rule_above);
                            ui.add_space(8.0);
                            paragraph_rule(ui, d, &app.ui.language, &doc, "ruleBelow", "Rule Below", &pp.rule_below);
                        });
                    }
                    "color" => character_color(&app.ui.language, ui, d, &CharFields { base: &cv, sparse: false }, &doc),
                    "advanced" => advanced_character_formats(&app.ui.language, ui, d, &CharFields { base: &cv, sparse: false }),
                    "openType" => open_type_features(&app.ui.language, ui, d, &CharFields { base: &cv, sparse: false }),
                    "underline" => line_options(&app.ui.language, ui, d, &CharFields { base: &cv, sparse: false }, &doc, "underline"),
                    "strikethrough" => line_options(&app.ui.language, ui, d, &CharFields { base: &cv, sparse: false }, &doc, "strikethrough"),
                    "border" => border_shading(&app.ui.language, ui, d, &pv, &doc, true),
                    "shading" => border_shading(&app.ui.language, ui, d, &pv, &doc, false),
                    "keep" => keep_options(&app.ui.language, ui, d, &pv),
                    "span" => span_columns(&app.ui.language, ui, d, &pv, &doc),
                    "bullets" => {
                        let (char_styles, families, fonts, scope) = ListUi::new_parts(app);
                        let lu = ListUi {
                            char_styles: &char_styles,
                            families: &families,
                            fonts: &fonts,
                            scope,
                            family: &cp.font_family,
                            style: &cp.font_style,
                        };
                        bullets_and_numbering(&app.ui.language, ui, d, &pv, &doc, &lu);
                    }
                    _ => {
                        egui::Grid::new("psg").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Style Name:"));
                            if !d.fields.contains_key("rename") {
                                d.fields.insert("rename".into(), json!(name));
                            }
                            let mut rn = d.s("rename");
                            if ui.add(egui::TextEdit::singleline(&mut rn).desired_width(220.0)).changed() {
                                d.fields.insert("rename".into(), json!(rn));
                            }
                            ui.end_row();
                            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Based On:"));
                            let based = d
                                .fields
                                .get("basedOn")
                                .and_then(Value::as_str)
                                .map(str::to_string)
                                .or(style.based_on.clone())
                                .unwrap_or_else(|| "[No Paragraph Style]".into());
                            egui::ComboBox::from_id_salt("psbased")
                                .selected_text(crate::rtl::widget(ui, crate::i18n::style_name(&app.ui.language, &based)))
                                .width(220.0)
                                .show_ui(ui, |ui| {
                                    for n in &names {
                                        if ui
                                            .selectable_label(*n == based, crate::rtl::widget(ui, crate::i18n::style_name(&app.ui.language, n)))
                                            .clicked()
                                        {
                                            d.fields.insert("basedOn".into(), json!(n));
                                        }
                                    }
                                });
                            ui.end_row();
                        });
                        ui.add_space(8.0);
                        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Style Settings:")).font(semibold(12.0)));
                        let summary = paragraph_style_summary(&app.ui.language, d, &style, &doc.styles);
                        egui::ScrollArea::vertical().id_salt("paragraph_style_settings").max_height(220.0).show(ui, |ui| {
                            ui.add(egui::Label::new(egui::RichText::new(summary).color(crate::theme::Tokens::get(ui.ctx()).text_dim)).wrap());
                        });
                    }
                }
            });
        });
    });
}

/// Paragraph Style Options › Tabs: the style's stops on a ruler as wide as the first page's
/// column, edited in `p.tabs` (and the indents in `p.leftIndent`…) until OK.
fn style_tabs(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, pv: &Value, doc: &pagenor_doc::Document) {
    use crate::panels::tabs::{Ruler, RulerEdit, align_buttons, ruler, text_commit};
    use pagenor_engine::cmd::tabs;
    let cur = |d: &Dialog, k: &str| d.fields.get(k).cloned().unwrap_or_else(|| pv[k.trim_start_matches("p.")].clone());
    let mut list: Vec<pagenor_doc::TabStop> = serde_json::from_value(cur(d, "p.tabs")).unwrap_or_default();
    tabs::sort(&mut list);
    let num = |d: &Dialog, k: &str| cur(d, k).as_f64().filter(|v| v.is_finite()).unwrap_or(0.0);
    let (left, first, right) = (num(d, "p.leftIndent"), num(d, "p.firstLineIndent"), num(d, "p.rightIndent"));
    let width = doc.page(0).and_then(|p| p.column_rects().first().map(|r| r.width())).filter(|w| *w > 1.0).unwrap_or(468.0);
    let unit = doc.settings.horizontal_units;
    let mut sel = d.fields.get("tabsSelected").and_then(Value::as_u64).map(|i| i as usize).filter(|i| *i < list.len());
    let mut align = d.fields.get("tabsAlign").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    let stop = sel.and_then(|i| list.get(i)).cloned();
    // Each control's edit, applied to the list below.
    let mut result: Option<Result<Option<usize>, String>> = None;
    let mut indent: Option<(&str, f64)> = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if let Some(a) = align_buttons(ui, lang, stop.as_ref().map_or(align, |s| s.align)) {
            align = a;
            if let Some(i) = sel {
                result = Some(tabs::change(&mut list, i, Some(a), None, None));
            }
        }
        ui.add_space(6.0);
        crate::rtl::label(ui, crate::i18n::tr(lang, "X:"));
        if let Some(x) = crate::widgets::measure(ui, "pstabx", stop.as_ref().map(|s| s.position), unit, 72.0) {
            result = Some(match sel {
                Some(i) => tabs::move_to(&mut list, i, x),
                None => tabs::add(&mut list, pagenor_doc::TabStop { position: x, align, leader: String::new(), align_on: String::new() }),
            });
        }
        crate::rtl::label(ui, crate::i18n::tr(lang, "Leader:"));
        if let (Some(l), Some(i)) = (text_commit(ui, "psleader", stop.as_ref().map_or("", |s| s.leader.as_str()), 36.0, stop.is_some()), sel) {
            result = Some(tabs::leader_value(&l, "tabs").map_err(|e| e.to_string()).and_then(|l| tabs::change(&mut list, i, None, Some(l), None)));
        }
        crate::rtl::label(ui, crate::i18n::tr(lang, "Align On:"));
        let on_char = stop.as_ref().is_some_and(|s| s.align == pagenor_doc::TabAlign::Char);
        if let (Some(c), Some(i)) = (text_commit(ui, "psalignon", stop.as_ref().map_or("", |s| s.align_on.as_str()), 18.0, on_char), sel) {
            result = Some(tabs::align_on_value(&c, "tabs").map_err(|e| e.to_string()).and_then(|c| tabs::change(&mut list, i, None, None, Some(c))));
        }
        ui.add_space(6.0);
        if ui.button(crate::rtl::widget(ui, crate::i18n::tr(lang, "Clear All"))).clicked() {
            list.clear();
            result = Some(Ok(None));
        }
    });
    ui.add_space(6.0);
    let r = Ruler { tabs: &list, left, first, right, width, unit, selected: sel, scale: None };
    match ruler(ui, "style", &r) {
        Some(RulerEdit::Select(i)) => sel = Some(i),
        Some(RulerEdit::Add(x)) => {
            result = Some(tabs::add(&mut list, pagenor_doc::TabStop { position: x, align, leader: String::new(), align_on: String::new() }))
        }
        Some(RulerEdit::Move(i, x)) => result = Some(tabs::move_to(&mut list, i, x)),
        Some(RulerEdit::Remove(i)) => result = Some(tabs::remove(&mut list, i)),
        Some(RulerEdit::Indent(k, x)) => indent = Some((k, x)),
        None => {}
    }
    match result {
        Some(Ok(i)) => {
            sel = i;
            d.fields.insert("p.tabs".into(), serde_json::to_value(&list).unwrap_or_default());
            d.fields.remove("status");
        }
        Some(Err(e)) => {
            d.fields.insert("status".into(), json!(e));
        }
        None => {}
    }
    if let Some((k, x)) = indent {
        d.fields.insert(format!("p.{k}"), json!(x));
    }
    d.fields.insert("tabsSelected".into(), sel.map_or(Value::Null, |i| json!(i)));
    d.fields.insert("tabsAlign".into(), serde_json::to_value(align).unwrap_or_default());
}

/// A paragraph attribute as Paragraph Style Options shows it: the dialog's edit (`p.<key>`), else
/// the style's resolved value in `pv`.
fn para_value(d: &Dialog, pv: &Value, key: &str) -> Value {
    d.fields.get(&format!("p.{key}")).cloned().unwrap_or_else(|| pv.get(key).cloned().unwrap_or(Value::Null))
}

/// Edit paragraph attribute `key`. The value is the whole attribute: `confirm` reads a dotted key
/// as one field of a rule.
fn para_set(d: &mut Dialog, key: &str, v: Value) {
    d.fields.insert(format!("p.{key}"), v);
}

/// A count attribute (lines, columns), rounded and kept in `range`.
fn para_count(ui: &mut egui::Ui, d: &mut Dialog, pv: &Value, key: &str, range: (u32, u32)) {
    let v = para_value(d, pv, key).as_f64();
    if let Some(n) = crate::widgets::number(ui, &format!("ps{key}"), v, "", 50.0, 0) {
        let n = if n.is_finite() { n.round().clamp(f64::from(range.0), f64::from(range.1)) as u32 } else { range.0 };
        para_set(d, key, json!(n));
    }
}

fn para_check(ui: &mut egui::Ui, d: &mut Dialog, pv: &Value, key: &str, label: &str) {
    let mut on = para_value(d, pv, key).as_bool().unwrap_or(false);
    let changed = ui
        .scope(|ui| {
            // Full captions remain readable in the narrow paragraph section viewport.
            let visible = (ui.clip_rect().max.x - ui.cursor().min.x).max(1.0);
            ui.set_max_width(ui.available_width().min(visible));
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            ui.checkbox(&mut on, crate::rtl::widget(ui, label)).changed()
        })
        .inner;
    if changed {
        para_set(d, key, json!(on));
    }
}

fn para_measure(ui: &mut egui::Ui, d: &mut Dialog, pv: &Value, key: &str, unit: Unit) {
    let v = para_value(d, pv, key).as_f64();
    if let Some(n) = crate::widgets::measure(ui, &format!("ps{key}"), v, unit, 80.0) {
        para_set(d, key, json!(n));
    }
}

/// A paragraph attribute chosen from `opts` (serialized value, label).
fn para_choice(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, pv: &Value, key: &str, opts: &[(&str, &str)]) {
    let cur = para_value(d, pv, key);
    let shown = opts.iter().find(|o| cur == o.0).map_or("", |o| crate::i18n::tr(lang, o.1));
    egui::ComboBox::from_id_salt(("pschoice", key)).selected_text(crate::rtl::widget(ui, shown)).width(200.0).show_ui(ui, |ui| {
        for (v, label) in opts {
            if ui.selectable_label(cur == *v, crate::rtl::widget(ui, crate::i18n::tr(lang, label))).clicked() {
                para_set(d, key, json!(v));
            }
        }
    });
}

/// Four per-side values in the order the attribute holds them: top, left, bottom, right. An
/// edited side stores the whole array.
fn para_sides(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, pv: &Value, key: &str, field: &dyn Fn(&mut egui::Ui, &str, Option<f64>) -> Option<f64>) {
    let mut sides: [f64; 4] = serde_json::from_value(para_value(d, pv, key)).unwrap_or_default();
    let linked = linked(d, key, sides.iter().all(|v| (v - sides[0]).abs() < 1e-9));
    let mut changed = false;
    // As InDesign's: Top and Bottom, the link, Left and Right.
    egui::Grid::new(("pssides", key)).num_columns(5).spacing([8.0, 6.0]).show(ui, |ui| {
        for (i, label) in ["Top:", "Left:", "Bottom:", "Right:"].into_iter().enumerate() {
            crate::rtl::label(ui, crate::i18n::tr(lang, label));
            if let Some(v) = field(ui, &format!("ps{key}{i}"), sides.get(i).copied()) {
                // Linked, a side typed in sets all four.
                if linked {
                    sides = [v; 4];
                } else if let Some(side) = sides.get_mut(i) {
                    *side = v;
                }
                changed = true;
            }
            match i {
                // Linked again, the four take Top's value.
                0 if link_toggle(lang, ui, d, key, linked) => {
                    sides = [sides[0]; 4];
                    changed = true;
                }
                0 => {}
                2 => {
                    ui.label("");
                }
                _ => ui.end_row(),
            }
        }
    });
    if changed {
        para_set(d, key, json!(sides));
    }
}

/// Whether the four values of `key` are linked ("Make all settings the same"): as the user left
/// the link, else when the four are the same, as InDesign starts it.
fn linked(d: &Dialog, key: &str, same: bool) -> bool {
    d.fields.get(&format!("_linked.{key}")).and_then(Value::as_bool).unwrap_or(same)
}

/// The link button between a border's or shading's four sides or corners; true when it was
/// clicked to link them, and the caller makes the four the same.
fn link_toggle(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, key: &str, linked: bool) -> bool {
    let tip = crate::i18n::tr(lang, "Make all settings the same");
    let clicked = crate::widgets::icon_toggle_sized(ui, if linked { "link" } else { "link-broken" }, linked, tip, egui::vec2(22.0, 21.0)).clicked();
    if clicked {
        d.fields.insert(format!("_linked.{key}"), json!(!linked));
    }
    clicked && !linked
}

/// A swatch menu with a colour chip per swatch (hidden swatches left out).
pub(crate) fn swatch_menu(ui: &mut egui::Ui, doc: &pagenor_doc::Document, id: impl egui::AsIdSalt, current: &str, width: f32) -> Option<String> {
    let mut picked = None;
    egui::ComboBox::from_id_salt(id).selected_text(current).width(width).show_ui(ui, |ui| {
        for w in doc.swatches.iter().filter(|w| !w.hidden) {
            let (c, g) = crate::widgets::swatch_colors(doc, &w.name, 1.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                crate::widgets::paint_chip(ui.painter(), r, c, g);
                if ui.selectable_label(w.name == current, &w.name).clicked() {
                    picked = Some(w.name.clone());
                }
            });
        }
    });
    picked
}

/// Built-in stroke types of the paragraph border's Type menu (serialized `StrokeType`s).
const BORDER_TYPES: [&str; 11] =
    ["solid", "dashed", "dotted", "thickThin", "thinThick", "thinThin", "thickThick", "thinThickThin", "thickThinThick", "wavy", "hashed"];

/// The border's stroke type: a built-in type or one of the document's stroke styles.
fn border_type_menu(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, pv: &Value, doc: &pagenor_doc::Document) {
    use pagenor_doc::StrokeType;
    let cur: StrokeType = serde_json::from_value(para_value(d, pv, "borderType")).unwrap_or_default();
    let shown = match &cur {
        StrokeType::Style { name } => name.clone(),
        k => crate::i18n::tr(lang, k.label()).to_string(),
    };
    egui::ComboBox::from_id_salt("psbordertype").selected_text(crate::rtl::widget(ui, shown)).width(160.0).show_ui(ui, |ui| {
        for k in BORDER_TYPES {
            let ty = if k == "dashed" { json!({"kind": k, "pattern": []}) } else { json!({"kind": k}) };
            let Ok(t) = serde_json::from_value::<StrokeType>(ty.clone()) else { continue };
            let on = std::mem::discriminant(&t) == std::mem::discriminant(&cur);
            if ui.selectable_label(on, crate::rtl::widget(ui, crate::i18n::tr(lang, t.label()))).clicked() && !on {
                para_set(d, "borderType", ty);
            }
        }
        for st in &doc.stroke_styles {
            let on = matches!(&cur, StrokeType::Style { name } if *name == st.name);
            if ui.selectable_label(on, &st.name).clicked() {
                para_set(d, "borderType", json!({"kind": "style", "name": st.name}));
            }
        }
    });
}

/// Corner size and shape of a border or shading (`key` holds top left, top right, bottom right,
/// bottom left); an edited corner stores all four.
fn para_corners(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, pv: &Value, key: &str, units: Unit) {
    use pagenor_geom::corners::{Corner, CornerShape};
    let mut corners: [Corner; 4] = serde_json::from_value(para_value(d, pv, key)).unwrap_or_default();
    let linked = linked(d, key, corners.iter().all(|c| *c == corners[0]));
    let mut changed = None;
    let mut relinked = false;
    egui::Grid::new(("pscorners", key)).num_columns(4).spacing([8.0, 6.0]).show(ui, |ui| {
        for (i, label) in ["Top Left:", "Top Right:", "Bottom Right:", "Bottom Left:"].into_iter().enumerate() {
            let Some(c) = corners.get_mut(i) else { continue };
            crate::rtl::label(ui, crate::i18n::tr(lang, label));
            if let Some(v) = crate::widgets::measure(ui, &format!("ps{key}{i}"), Some(c.size), units, 70.0) {
                c.size = if v.is_finite() { v.clamp(0.0, 10_000.0) } else { 0.0 };
                changed = Some(i);
            }
            egui::ComboBox::from_id_salt(("pscornershape", key, i))
                .selected_text(crate::rtl::widget(ui, crate::i18n::tr(lang, c.shape.label())))
                .width(130.0)
                .show_ui(ui, |ui| {
                    for shape in CornerShape::ALL {
                        if ui.selectable_label(c.shape == shape, crate::rtl::widget(ui, crate::i18n::tr(lang, shape.label()))).clicked() {
                            c.shape = shape;
                            changed = Some(i);
                        }
                    }
                });
            // Linked again, the four take Top Left's size and shape.
            if i == 0 && link_toggle(lang, ui, d, key, linked) {
                relinked = true;
            }
            ui.end_row();
        }
    });
    if relinked {
        corners = [corners[0]; 4];
        changed = Some(0);
    }
    if let Some(i) = changed {
        // Linked, the corner changed sets all four.
        if linked {
            corners = [corners[i]; 4];
        }
        para_set(d, key, serde_json::to_value(corners).unwrap_or_default());
    }
}

/// The colour and tint rows of a border, its gap or shading (`keys`: colour, tint), in a grid.
fn para_color_tint(
    ui: &mut egui::Ui,
    d: &mut Dialog,
    pv: &Value,
    doc: &pagenor_doc::Document,
    keys: (&str, &str),
    labels: (&str, &str),
    enabled: bool,
) {
    let (color_key, tint_key) = keys;
    crate::rtl::label(ui, labels.0);
    let color = para_value(d, pv, color_key).as_str().unwrap_or("").to_string();
    if let Some(w) = ui.add_enabled_ui(enabled, |ui| swatch_menu(ui, doc, ("pscolor", color_key), &color, 160.0)).inner {
        para_set(d, color_key, json!(w));
    }
    ui.end_row();
    crate::rtl::label(ui, labels.1);
    let tint = para_value(d, pv, tint_key).as_f64().map(|t| t * 100.0);
    if let Some(v) = ui.add_enabled_ui(enabled, |ui| crate::widgets::number(ui, &format!("ps{tint_key}"), tint, "%", 60.0, 0)).inner {
        para_set(d, tint_key, json!(if v.is_finite() { (v / 100.0).clamp(0.0, 1.0) } else { 1.0 }));
    }
    ui.end_row();
}

/// Paragraph Style Options › Paragraph Border / Paragraph Shading (and the Paragraph Borders and
/// Shading dialog): on or off, the stroke (border) or colour (shading), corners, offsets, the
/// edges and width the box follows, and the options for split and consecutive paragraphs.
fn border_shading(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, pv: &Value, doc: &pagenor_doc::Document, border: bool) {
    let key = |field: &str| format!("{}{field}", if border { "border" } else { "shading" });
    let on_key = key("On");
    para_check(ui, d, pv, &on_key, crate::i18n::tr(lang, if border { "Border" } else { "Shading" }));
    let on = para_value(d, pv, &on_key).as_bool().unwrap_or(false);
    let units = doc.settings.horizontal_units;
    let head = |ui: &mut egui::Ui, t: &str| {
        ui.add_space(4.0);
        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(lang, t)).font(semibold(12.0)));
    };
    ui.add_space(4.0);
    egui::ScrollArea::vertical().id_salt(("psbsscroll", border)).max_height(330.0).show(ui, |ui| {
        ui.add_enabled_ui(on, |ui| {
            if border {
                head(ui, "Stroke");
                para_sides(lang, ui, d, pv, &key("Weights"), &|ui: &mut egui::Ui, id: &str, v: Option<f64>| {
                    crate::widgets::number(ui, id, v, " pt", 60.0, 2).map(|w| if w.is_finite() { w.clamp(0.0, 1000.0) } else { 0.0 })
                });
                ui.add_space(4.0);
            } else {
                head(ui, "Color");
            }
            egui::Grid::new(("psbs", border)).num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                if border {
                    crate::rtl::label(ui, crate::i18n::tr(lang, "Type:"));
                    border_type_menu(lang, ui, d, pv, doc);
                    ui.end_row();
                }
                let (color, tint) = (crate::i18n::tr(lang, "Color:"), crate::i18n::tr(lang, "Tint:"));
                para_color_tint(ui, d, pv, doc, (&key("Color"), &key("Tint")), (color, tint), true);
                if border {
                    // The gap colour shows between the dashes, dots or stripes.
                    let solid = para_value(d, pv, "borderType").get("kind").and_then(Value::as_str).is_none_or(|k| k == "solid");
                    let (gap, gap_tint) = (crate::i18n::tr(lang, "Gap Color:"), crate::i18n::tr(lang, "Gap Tint:"));
                    para_color_tint(ui, d, pv, doc, ("borderGapColor", "borderGapTint"), (gap, gap_tint), !solid);
                    crate::rtl::label(ui, crate::i18n::tr(lang, "Cap:"));
                    para_choice(lang, ui, d, pv, "borderCap", &[("butt", "Butt"), ("round", "Round"), ("projecting", "Projecting")]);
                    ui.end_row();
                    crate::rtl::label(ui, crate::i18n::tr(lang, "Join:"));
                    para_choice(lang, ui, d, pv, "borderJoin", &[("miter", "Miter"), ("round", "Round"), ("bevel", "Bevel")]);
                    ui.end_row();
                }
            });
            head(ui, "Corner Size and Shape");
            para_corners(lang, ui, d, pv, &key("Corners"), units);
            head(ui, "Offsets");
            para_sides(lang, ui, d, pv, &key("Offsets"), &|ui: &mut egui::Ui, id: &str, v: Option<f64>| {
                crate::widgets::measure(ui, id, v, units, 60.0)
            });
            ui.add_space(4.0);
            egui::Grid::new(("psbsedges", border)).num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                crate::rtl::label(ui, crate::i18n::tr(lang, "Top Edge:"));
                para_choice(
                    lang,
                    ui,
                    d,
                    pv,
                    &key("Top"),
                    &[("ascent", "Ascent"), ("baseline", "Baseline"), ("emBox", "Em Box Top"), ("leading", "Leading")],
                );
                ui.end_row();
                crate::rtl::label(ui, crate::i18n::tr(lang, "Bottom Edge:"));
                para_choice(lang, ui, d, pv, &key("Bottom"), &[("descent", "Descent"), ("baseline", "Baseline"), ("emBox", "Em Box Bottom")]);
                ui.end_row();
                crate::rtl::label(ui, crate::i18n::tr(lang, "Width:"));
                para_choice(lang, ui, d, pv, &key("Width"), &[("column", "Column"), ("text", "Text")]);
                ui.end_row();
            });
            ui.add_space(4.0);
            if border {
                para_check(ui, d, pv, "borderDisplayIfSplits", crate::i18n::tr(lang, "Display Border if Paragraph Splits Across Frames/Columns"));
                para_check(ui, d, pv, "borderMerge", crate::i18n::tr(lang, "Merge Consecutive Borders and Shading"));
            } else {
                para_check(ui, d, pv, "shadingClip", crate::i18n::tr(lang, "Clip to Frame"));
                para_check(ui, d, pv, "shadingNonprinting", crate::i18n::tr(lang, "Do not Print or Export"));
            }
        });
    });
}

/// Paragraph Style Options › Keep Options: lines kept with the next paragraph, the paragraph's
/// lines kept together (all of them, or its first and last lines), and where it starts.
fn keep_options(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, pv: &Value) {
    ui.horizontal(|ui| {
        crate::rtl::label(ui, crate::i18n::tr(lang, "Keep with Next:"));
        para_count(ui, d, pv, "keepWithNext", (0, 5));
        crate::rtl::label(ui, crate::i18n::tr(lang, "lines"));
    });
    ui.add_space(4.0);
    para_check(ui, d, pv, "keepWithPrevious", crate::i18n::tr(lang, "Keep with Previous"));
    para_check(ui, d, pv, "keepLinesTogether", crate::i18n::tr(lang, "Keep Lines Together"));
    let together = para_value(d, pv, "keepLinesTogether").as_bool().unwrap_or(false);
    ui.add_enabled_ui(together, |ui| {
        ui.indent("pskeepall", |ui| {
            let all = para_value(d, pv, "keepAllLines").as_bool().unwrap_or(true);
            if ui.radio(all, crate::rtl::widget(ui, crate::i18n::tr(lang, "All Lines in Paragraph"))).clicked() {
                para_set(d, "keepAllLines", json!(true));
            }
            if ui.radio(!all, crate::rtl::widget(ui, crate::i18n::tr(lang, "At Start/End of Paragraph"))).clicked() {
                para_set(d, "keepAllLines", json!(false));
            }
            ui.add_enabled_ui(!all, |ui| {
                egui::Grid::new("pskeepends").num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
                    for (label, key) in [("Start:", "keepFirst"), ("End:", "keepLast")] {
                        crate::rtl::label(ui, crate::i18n::tr(lang, label));
                        para_count(ui, d, pv, key, (1, 50));
                        crate::rtl::label(ui, crate::i18n::tr(lang, "lines"));
                        ui.end_row();
                    }
                });
            });
        });
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        crate::rtl::label(ui, crate::i18n::tr(lang, "Start Paragraph:"));
        para_choice(
            lang,
            ui,
            d,
            pv,
            "startParagraph",
            &[
                ("anywhere", "Anywhere"),
                ("nextColumn", "In Next Column"),
                ("nextFrame", "In Next Frame"),
                ("nextPage", "On Next Page"),
                ("nextOddPage", "On Next Odd Page"),
                ("nextEvenPage", "On Next Even Page"),
            ],
        );
    });
}

/// Paragraph Style Options › Span Columns (and the Span Columns dialog): one column, spanning
/// columns (0 = all), or split into sub-columns with inside and outside gutters; the least space
/// before and after a spanning or split paragraph.
fn span_columns(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, pv: &Value, doc: &pagenor_doc::Document) {
    use pagenor_doc::SpanColumns;
    let cur: SpanColumns = serde_json::from_value(para_value(d, pv, "spanColumns")).unwrap_or_default();
    let same = |a: &SpanColumns, b: &SpanColumns| std::mem::discriminant(a) == std::mem::discriminant(b);
    let units = doc.settings.horizontal_units;
    let mut next = None;
    egui::Grid::new("psspan").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        crate::rtl::label(ui, crate::i18n::tr(lang, "Paragraph Layout:"));
        let kinds = [("Single Column", SpanColumns::Single), ("Span Columns", SpanColumns::Span(0)), ("Split Column", SpanColumns::Split(2))];
        // "Span Columns" names both the section and this option, which some languages word differently.
        let kind_label = |k: &'static str| -> &'static str { crate::i18n::tr_context(lang, k, "paragraphLayout") };
        let shown = kinds.iter().find(|k| same(&k.1, &cur)).map_or("", |k| kind_label(k.0));
        egui::ComboBox::from_id_salt("psspankind").selected_text(crate::rtl::widget(ui, shown)).width(200.0).show_ui(ui, |ui| {
            for (label, v) in kinds {
                if ui.selectable_label(same(&v, &cur), crate::rtl::widget(ui, kind_label(label))).clicked() && !same(&v, &cur) {
                    next = Some(v);
                }
            }
        });
        ui.end_row();
        match cur {
            SpanColumns::Single => {}
            SpanColumns::Span(n) => {
                crate::rtl::label(ui, crate::i18n::tr(lang, "Columns:"));
                let shown = if n == 0 { crate::i18n::tr(lang, "All").to_string() } else { n.to_string() };
                egui::ComboBox::from_id_salt("psspann").selected_text(crate::rtl::widget(ui, shown)).width(80.0).show_ui(ui, |ui| {
                    if ui.selectable_label(n == 0, crate::rtl::widget(ui, crate::i18n::tr(lang, "All"))).clicked() {
                        next = Some(SpanColumns::Span(0));
                    }
                    for c in 2..=20u32 {
                        if ui.selectable_label(n == c, c.to_string()).clicked() {
                            next = Some(SpanColumns::Span(c));
                        }
                    }
                });
                ui.end_row();
            }
            SpanColumns::Split(n) => {
                crate::rtl::label(ui, crate::i18n::tr(lang, "Columns:"));
                if let Some(c) = crate::widgets::number(ui, "pssplitn", Some(f64::from(n)), "", 50.0, 0) {
                    next = Some(SpanColumns::Split(if c.is_finite() { c.round().clamp(2.0, 20.0) as u32 } else { 2 }));
                }
                ui.end_row();
            }
        }
        let v_units = doc.settings.vertical_units;
        let spaces = match cur {
            SpanColumns::Single => None,
            SpanColumns::Span(_) => Some(("Space Before Span:", "Space After Span:")),
            SpanColumns::Split(_) => Some(("Space Before Split:", "Space After Split:")),
        };
        if let Some((before, after)) = spaces {
            for (label, key) in [(before, "spanSpaceBefore"), (after, "spanSpaceAfter")] {
                crate::rtl::label(ui, crate::i18n::tr(lang, label));
                para_measure(ui, d, pv, key, v_units);
                ui.end_row();
            }
        }
        if matches!(cur, SpanColumns::Split(_)) {
            for (label, key) in [("Inside Gutter:", "splitInsideGutter"), ("Outside Gutter:", "splitOutsideGutter")] {
                crate::rtl::label(ui, crate::i18n::tr(lang, label));
                para_measure(ui, d, pv, key, units);
                ui.end_row();
            }
        }
    });
    if let Some(v) = next {
        para_set(d, "spanColumns", serde_json::to_value(v).unwrap_or_default());
    }
}

/// Number styles as the list's Format menu shows them (`NumberStyle` values).
const NUMBER_STYLES: [(&str, &str); 9] = [
    ("arabic", "1, 2, 3, 4..."),
    ("upperRoman", "I, II, III, IV..."),
    ("lowerRoman", "i, ii, iii, iv..."),
    ("upperLetters", "A, B, C, D..."),
    ("lowerLetters", "a, b, c, d..."),
    ("arabicLeadingZero", "01, 02, 03..."),
    ("arabicThreeDigits", "001, 002, 003..."),
    ("arabicFourDigits", "0001, 0002, 0003..."),
    ("symbols", "*, †, ‡, §..."),
];

/// A list label text (Text After, Number), shown with its tab as `^t`; labels expand
/// metacharacters, so the typed text is stored as it is.
fn list_text(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, pv: &Value, label: &str, key: &str) {
    crate::rtl::label(ui, crate::i18n::tr(lang, label));
    let mut s = para_value(d, pv, key).as_str().unwrap_or("").replace('\t', "^t");
    if ui.add(egui::TextEdit::singleline(&mut s).desired_width(160.0)).changed() {
        para_set(d, key, json!(s));
    }
    ui.end_row();
}

/// What the Bullets and Numbering section offers besides the paragraph's attributes: the
/// document's character styles, the font families for the bullet, the fonts, and the paragraph's
/// font (the bullet's when it has none of its own).
struct ListUi<'a> {
    char_styles: &'a [String],
    families: &'a [String],
    fonts: &'a pagenor_fonts::ScopedFonts<'static>,
    scope: u32,
    family: &'a str,
    style: &'a str,
}

impl ListUi<'_> {
    fn new_parts(app: &DesignApp) -> (Vec<String>, Vec<String>, pagenor_fonts::ScopedFonts<'static>, u32) {
        let styles = app.session.active().map(|s| s.doc.styles.character.iter().map(|c| c.name.clone()).collect()).unwrap_or_default();
        let families = crate::panels::font_menu(app).into_iter().map(|f| f.family).collect();
        (styles, families, crate::panels::fonts(app), crate::panels::font_scope(app))
    }
}

/// A character style for a bullet or number (`key`), [None] first.
fn list_char_style(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, pv: &Value, key: &str, styles: &[String]) {
    let cur = para_value(d, pv, key).as_str().unwrap_or(pagenor_doc::NO_CHAR_STYLE).to_string();
    egui::ComboBox::from_id_salt(("pslistcs", key)).selected_text(crate::rtl::widget(ui, crate::i18n::style_name(lang, &cur))).width(200.0).show_ui(
        ui,
        |ui| {
            for n in std::iter::once(pagenor_doc::NO_CHAR_STYLE).chain(styles.iter().map(String::as_str).filter(|n| *n != pagenor_doc::NO_CHAR_STYLE))
            {
                if ui.selectable_label(n == cur, crate::rtl::widget(ui, crate::i18n::style_name(lang, n))).clicked() {
                    para_set(d, key, json!(n));
                }
            }
        },
    );
}

/// The bullet character: common bullets, a field, and the font's glyphs in a grid to pick from.
fn bullet_char(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, pv: &Value, lu: &ListUi<'_>) {
    crate::rtl::label(ui, crate::i18n::tr(lang, "Bullet Character:"));
    ui.horizontal(|ui| {
        let cur = para_value(d, pv, "bulletChar").as_str().unwrap_or("").to_string();
        for b in ["\u{2022}", "\u{2013}", "\u{2014}", "\u{00BB}", "*"] {
            if ui.add_sized([24.0, 20.0], egui::Button::selectable(cur == b, b)).clicked() {
                para_set(d, "bulletChar", json!(b));
            }
        }
        let mut s = cur;
        if ui.add(egui::TextEdit::singleline(&mut s).desired_width(36.0)).changed() {
            para_set(d, "bulletChar", json!(s));
        }
        let open = d.b("bulletGlyphs");
        if ui.selectable_label(open, crate::rtl::widget(ui, crate::i18n::tr(lang, "Glyphs…"))).clicked() {
            d.fields.insert("bulletGlyphs".into(), json!(!open));
        }
    });
    ui.end_row();
    if d.b("bulletGlyphs") {
        ui.label("");
        ui.vertical(|ui| {
            ui.set_width(300.0);
            let font = para_value(d, pv, "bulletFont").as_str().unwrap_or("").to_string();
            let (family, style) = if font.is_empty() {
                (lu.family.to_string(), lu.style.to_string())
            } else {
                let st = para_value(d, pv, "bulletFontStyle").as_str().unwrap_or("").to_string();
                let st = if st.is_empty() { lu.fonts.styles(&font).into_iter().next().unwrap_or_else(|| "Regular".into()) } else { st };
                (font, st)
            };
            let mut q = d.s("bulletGlyphQuery");
            if ui
                .add(
                    egui::TextEdit::singleline(&mut q)
                        .hint_text(crate::rtl::widget(ui, crate::i18n::tr(lang, "Search: character or U+code")))
                        .desired_width(300.0),
                )
                .changed()
            {
                d.fields.insert("bulletGlyphQuery".into(), json!(q));
            }
            if let (Some(c), _) = crate::panels::glyphs::grid(ui, lu.fonts, lu.scope, &family, &style, &q, 160.0) {
                para_set(d, "bulletChar", json!(c.to_string()));
            }
        });
        ui.end_row();
    }
}

/// The bullet's font family and style ("" = the paragraph's).
fn bullet_font(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, pv: &Value, lu: &ListUi<'_>) {
    let font = para_value(d, pv, "bulletFont").as_str().unwrap_or("").to_string();
    let inherit = crate::i18n::tr(lang, "(Paragraph Font)");
    crate::rtl::label(ui, crate::i18n::tr(lang, "Font Family:"));
    egui::ComboBox::from_id_salt("psbulletfont").selected_text(if font.is_empty() { inherit } else { font.as_str() }).width(200.0).show_ui(
        ui,
        |ui| {
            if ui.selectable_label(font.is_empty(), inherit).clicked() {
                para_set(d, "bulletFont", json!(""));
                para_set(d, "bulletFontStyle", json!(""));
            }
            for f in lu.families {
                if ui.selectable_label(*f == font, f).clicked() {
                    para_set(d, "bulletFont", json!(f));
                    para_set(d, "bulletFontStyle", json!(lu.fonts.styles(f).into_iter().next().unwrap_or_default()));
                }
            }
        },
    );
    ui.end_row();
    crate::rtl::label(ui, crate::i18n::tr(lang, "Font Style:"));
    let style = para_value(d, pv, "bulletFontStyle").as_str().unwrap_or("").to_string();
    ui.add_enabled_ui(!font.is_empty(), |ui| {
        egui::ComboBox::from_id_salt("psbulletstyle").selected_text(style.as_str()).width(200.0).show_ui(ui, |ui| {
            for st in lu.fonts.styles(&font) {
                if ui.selectable_label(st == style, &st).clicked() {
                    para_set(d, "bulletFontStyle", json!(st));
                }
            }
        });
    });
    ui.end_row();
}

/// Paragraph Style Options › Bullets and Numbering (and the Bullets and Numbering dialog): the
/// list type and level; the bullet, its font and the text after it, or the list, number style,
/// number text and where numbering starts and restarts; the label's character style; then where
/// the label goes (alignment, indents and the tab position of the text after it).
fn bullets_and_numbering(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, pv: &Value, doc: &pagenor_doc::Document, lu: &ListUi<'_>) {
    let units = doc.settings.horizontal_units;
    let kind = para_value(d, pv, "listType").as_str().unwrap_or("none").to_string();
    let level = para_value(d, pv, "listLevel").as_u64().unwrap_or(1).clamp(1, pagenor_doc::LIST_LEVELS as u64) as u32;
    egui::ScrollArea::vertical().id_salt("psbnscroll").max_height(340.0).show(ui, |ui| {
        egui::Grid::new("psbn").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            crate::rtl::label(ui, crate::i18n::tr(lang, "List Type:"));
            para_choice(lang, ui, d, pv, "listType", &[("none", "None"), ("bullets", "Bullets"), ("numbers", "Numbers")]);
            ui.end_row();
            if kind != "none" {
                crate::rtl::label(ui, crate::i18n::tr(lang, "Level:"));
                para_count(ui, d, pv, "listLevel", (1, pagenor_doc::LIST_LEVELS as u32));
                ui.end_row();
            }
            match kind.as_str() {
                "bullets" => {
                    bullet_char(lang, ui, d, pv, lu);
                    bullet_font(lang, ui, d, pv, lu);
                    list_text(lang, ui, d, pv, "Text After:", "listSeparator");
                    crate::rtl::label(ui, crate::i18n::tr(lang, "Character Style:"));
                    list_char_style(lang, ui, d, pv, "bulletCharStyle", lu.char_styles);
                    ui.end_row();
                }
                "numbers" => {
                    crate::rtl::label(ui, crate::i18n::tr(lang, "List:"));
                    let list = para_value(d, pv, "listName").as_str().unwrap_or("").to_string();
                    // "" is the story's own list.
                    let name = |n: &str| if n.is_empty() { crate::i18n::tr(lang, "[Default]").to_string() } else { n.to_string() };
                    egui::ComboBox::from_id_salt("pslist").selected_text(name(&list)).width(200.0).show_ui(ui, |ui| {
                        for n in std::iter::once("").chain(doc.settings.lists.iter().map(|l| l.name.as_str())) {
                            if ui.selectable_label(n == list, name(n)).clicked() {
                                para_set(d, "listName", json!(n));
                            }
                        }
                    });
                    ui.end_row();
                    crate::rtl::label(ui, crate::i18n::tr(lang, "Format:"));
                    para_choice(lang, ui, d, pv, "numberStyle", &NUMBER_STYLES);
                    ui.end_row();
                    list_text(lang, ui, d, pv, "Number:", "numberExpression");
                    crate::rtl::label(ui, crate::i18n::tr(lang, "Character Style:"));
                    list_char_style(lang, ui, d, pv, "numberCharStyle", lu.char_styles);
                    ui.end_row();
                    crate::rtl::label(ui, crate::i18n::tr(lang, "Mode:"));
                    let start = para_value(d, pv, "startAt").as_u64();
                    ui.horizontal(|ui| {
                        let shown = crate::i18n::tr(lang, if start.is_some() { "Start At" } else { "Continue from Previous Number" });
                        egui::ComboBox::from_id_salt("psmode").selected_text(crate::rtl::widget(ui, shown)).width(200.0).show_ui(ui, |ui| {
                            if ui
                                .selectable_label(start.is_none(), crate::rtl::widget(ui, crate::i18n::tr(lang, "Continue from Previous Number")))
                                .clicked()
                            {
                                para_set(d, "startAt", Value::Null);
                            }
                            if ui.selectable_label(start.is_some(), crate::rtl::widget(ui, crate::i18n::tr(lang, "Start At"))).clicked()
                                && start.is_none()
                            {
                                para_set(d, "startAt", json!(1));
                            }
                        });
                        if let Some(n) = start
                            && let Some(v) = crate::widgets::number(ui, "psstartat", Some(n as f64), "", 60.0, 0)
                        {
                            para_set(d, "startAt", json!(if v.is_finite() { v.round().clamp(0.0, 1_000_000.0) as u32 } else { 1 }));
                        }
                    });
                    ui.end_row();
                    // Restart Numbers at This Level After: a higher level (any, or one of them).
                    ui.label("");
                    ui.add_enabled_ui(level > 1, |ui| {
                        ui.horizontal(|ui| {
                            para_check(ui, d, pv, "restartNumbers", crate::i18n::tr(lang, "Restart Numbers at This Level After:"));
                            let after = para_value(d, pv, "restartAfterLevel").as_u64().unwrap_or(0) as u32;
                            let label = |n: u32| if n == 0 { crate::i18n::tr(lang, "Any Previous Level").to_string() } else { n.to_string() };
                            egui::ComboBox::from_id_salt("psrestartafter").selected_text(crate::rtl::widget(ui, label(after))).width(140.0).show_ui(
                                ui,
                                |ui| {
                                    for n in 0..level {
                                        if ui.selectable_label(n == after, crate::rtl::widget(ui, label(n))).clicked() {
                                            para_set(d, "restartAfterLevel", json!(n));
                                        }
                                    }
                                },
                            );
                        });
                    });
                    ui.end_row();
                }
                _ => {}
            }
            if kind != "none" {
                crate::rtl::label(ui, crate::i18n::tr(lang, "Alignment:"));
                let key = if kind == "bullets" { "bulletAlign" } else { "numberAlign" };
                para_choice(lang, ui, d, pv, key, &[("left", "Left"), ("center", "Center"), ("right", "Right")]);
                ui.end_row();
                for (label, key) in [("Left Indent:", "leftIndent"), ("First Line Indent:", "firstLineIndent")] {
                    crate::rtl::label(ui, crate::i18n::tr(lang, label));
                    para_measure(ui, d, pv, key, units);
                    ui.end_row();
                }
                // Tab Position: none, or a stop for the text after the label.
                crate::rtl::label(ui, crate::i18n::tr(lang, "Tab Position:"));
                ui.horizontal(|ui| {
                    let tab = para_value(d, pv, "listTab").as_f64();
                    let mut on = tab.is_some();
                    if ui.checkbox(&mut on, "").changed() {
                        let left = para_value(d, pv, "leftIndent").as_f64().filter(|v| v.is_finite() && *v > 0.0).unwrap_or(18.0);
                        para_set(d, "listTab", if on { json!(left) } else { Value::Null });
                    }
                    if let Some(t) = tab
                        && let Some(v) = crate::widgets::measure(ui, "pslisttab", Some(t), units, 80.0)
                    {
                        para_set(d, "listTab", json!(if v.is_finite() { v.max(0.0) } else { 0.0 }));
                    }
                });
                ui.end_row();
            }
        });
    });
}

/// Paragraph Borders and Shading, Span Columns, and Bullets and Numbering for the selected
/// paragraphs: the Paragraph Style Options sections over the paragraphs' attributes (`current`);
/// OK applies the edits (`p.<key>`) as local formatting.
fn paragraph_local(app: &mut DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let Some(doc) = app.session.active().map(|s| s.doc.clone()) else { return };
    let pv = d.fields.get("current").cloned().unwrap_or_default();
    let lang = app.ui.language.clone();
    ui.set_min_width(480.0);
    match d.s("section").as_str() {
        "span" => span_columns(&lang, ui, d, &pv, &doc),
        "keep" => keep_options(&lang, ui, d, &pv),
        "bullets" => {
            let (char_styles, families, fonts, scope) = ListUi::new_parts(app);
            let (family, style) = (d.s("family"), d.s("style"));
            let lu = ListUi { char_styles: &char_styles, families: &families, fonts: &fonts, scope, family: &family, style: &style };
            bullets_and_numbering(&lang, ui, d, &pv, &doc, &lu);
        }
        section => {
            let border = section != "shading";
            ui.horizontal(|ui| {
                for (tab, label) in [("border", "Border"), ("shading", "Shading")] {
                    if ui.selectable_label(section == tab, crate::rtl::widget(ui, crate::i18n::tr(&lang, label))).clicked() {
                        d.fields.insert("section".into(), json!(tab));
                    }
                }
            });
            ui.separator();
            border_shading(&lang, ui, d, &pv, &doc, border);
        }
    }
}

/// The section list on the left of the style options dialogs.
fn section_list(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, sections: &[(&str, &str)]) {
    ui.vertical(|ui| {
        ui.set_width(170.0);
        for (id, label) in sections {
            if ui.selectable_label(d.s("section") == *id, crate::rtl::widget(ui, crate::i18n::tr(lang, label))).clicked() {
                d.fields.insert("section".into(), json!(id));
            }
        }
    });
}

/// "Paragraph Style n" / "Character Style n": the first name no style has.
fn next_style_name(styles: &pagenor_doc::Styles, para: bool) -> String {
    let (base, count) = if para { ("Paragraph Style", styles.paragraph.len()) } else { ("Character Style", styles.character.len()) };
    let taken = |n: &str| if para { styles.para(n).is_some() } else { styles.char_style(n).is_some() };
    // Among count + 1 numbers at least one is free.
    (1..=count + 1).map(|i| format!("{base} {i}")).find(|n| !taken(n)).unwrap_or_else(|| format!("{base} {}", count + 1))
}

/// Paragraph or Character Style Options for an existing style (a double-click on it in the styles
/// panel, or Edit in its menu). [None] and [No Paragraph Style] have no options.
pub fn open_style_options(app: &mut DesignApp, para: bool, name: &str) {
    cancel(app);
    if name == if para { pagenor_doc::NO_PARA_STYLE } else { pagenor_doc::NO_CHAR_STYLE } {
        return;
    }
    let id = if para { "paragraphStyleOptions" } else { "characterStyleOptions" };
    app.ui.dialog =
        Some(Dialog::new(id, json!({"name": name, "preview": app.ui.style_preview, "_styleSourceUid": app.session.active().map(|st| st.uid)})));
}

/// New Paragraph Style… / New Character Style…: the style options for a style made on OK, named
/// with the next free "Paragraph Style n" / "Character Style n".
pub fn open_new_style(app: &mut DesignApp, para: bool) {
    cancel(app);
    let Some(st) = app.session.active() else { return };
    let name = next_style_name(&st.doc.styles, para);
    let id = if para { "paragraphStyleOptions" } else { "characterStyleOptions" };
    app.ui.dialog = Some(Dialog::new(id, json!({"new": true, "rename": name})));
}

/// Character Style Options: General, then the character sections it shares with Paragraph Style
/// Options. A character style sets only some attributes: the fields show those it and its Based
/// On set and leave the rest blank. Edits are `c.<attr>` fields (`null` = no longer set), applied
/// on OK; `new` makes the style instead of editing `name`.
fn character_style_options(app: &mut DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let name = d.s("name");
    let new = d.b("new");
    let Some(doc) = app.session.active().map(|st| st.doc.clone()) else { return };
    let styles = &doc.styles;
    let style = match styles.char_style(&name) {
        _ if new => pagenor_doc::CharacterStyle { name: String::new(), based_on: None, chars: Default::default(), shortcut: String::new() },
        Some(s) if name != pagenor_doc::NO_CHAR_STYLE => s.clone(),
        _ => {
            crate::rtl::label(ui, format!("No style named {name}"));
            return;
        }
    };
    if !d.fields.contains_key("rename") {
        d.fields.insert("rename".into(), json!(if new { next_style_name(styles, false) } else { name.clone() }));
    }
    let based = d
        .fields
        .get("basedOn")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or(style.based_on.clone())
        .unwrap_or_else(|| pagenor_doc::NO_CHAR_STYLE.into());
    // The fields show the style's own attributes over those its Based On gives it.
    let mut shown = styles.char_style_attrs(&based);
    shown.merge(&style.chars);
    let base = serde_json::to_value(&shown).unwrap_or_default();
    let cf = CharFields { base: &base, sparse: true };
    let lang = app.ui.language.clone();
    ui.set_min_width(560.0);
    ui.horizontal_top(|ui| {
        // A fixed height: the separator would otherwise stretch the dialog to the window.
        ui.set_min_height(380.0);
        ui.set_max_height(380.0);
        section_list(
            &lang,
            ui,
            d,
            &[
                ("general", "General"),
                ("chars", "Basic Character Formats"),
                ("advanced", "Advanced Character Formats"),
                ("color", "Character Color"),
                ("openType", "OpenType Features"),
                ("underline", "Underline Options"),
                ("strikethrough", "Strikethrough Options"),
            ],
        );
        ui.separator();
        ui.vertical(|ui| match d.s("section").as_str() {
            "chars" => basic_character_formats(app, ui, d, &cf),
            "advanced" => advanced_character_formats(&lang, ui, d, &cf),
            "color" => character_color(&lang, ui, d, &cf, &doc),
            "openType" => open_type_features(&lang, ui, d, &cf),
            "underline" => line_options(&lang, ui, d, &cf, &doc, "underline"),
            "strikethrough" => line_options(&lang, ui, d, &cf, &doc, "strikethrough"),
            _ => {
                egui::Grid::new("csg").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                    crate::rtl::label(ui, crate::i18n::tr(&lang, "Style Name:"));
                    text_field(ui, d, "rename", 220.0);
                    ui.end_row();
                    crate::rtl::label(ui, crate::i18n::tr(&lang, "Based On:"));
                    egui::ComboBox::from_id_salt("csbased")
                        .selected_text(crate::rtl::widget(ui, crate::i18n::style_name(&lang, &based)))
                        .width(220.0)
                        .show_ui(ui, |ui| {
                            // Not itself, nor a style based on it.
                            for s in styles.character.iter().filter(|s| new || !styles.char_based_on_cycles(&name, &s.name)) {
                                if ui.selectable_label(s.name == based, crate::rtl::widget(ui, crate::i18n::style_name(&lang, &s.name))).clicked() {
                                    d.fields.insert("basedOn".into(), json!(s.name));
                                }
                            }
                        });
                    ui.end_row();
                });
                let status = d.s("status");
                if !status.is_empty() {
                    crate::rtl::label(ui, egui::RichText::new(status).color(crate::theme::Tokens::get(ui.ctx()).text_strong));
                }
                ui.add_space(8.0);
                crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&lang, "Style Settings:")).font(semibold(12.0)));
                // What OK would leave the style setting, after its Based On.
                let mut own = serde_json::to_value(&style.chars).unwrap_or_default();
                if let Some(o) = own.as_object_mut() {
                    for (k, v) in d.fields.iter().filter_map(|(k, v)| Some((k.strip_prefix("c.")?, v))) {
                        if v.is_null() {
                            o.remove(k);
                        } else {
                            o.insert(k.to_string(), v.clone());
                        }
                    }
                }
                let mut parts = vec![crate::i18n::style_name(&lang, &based).to_string()];
                parts.extend(own.as_object().into_iter().flatten().map(|(k, v)| format!("{}: {}", setting_label(&lang, k), setting_text(v))));
                ui.add(egui::Label::new(egui::RichText::new(parts.join(" + ")).color(crate::theme::Tokens::get(ui.ctx()).text_dim)).wrap());
            }
        });
    });
}

/// An attribute's name as Style Settings shows it: the field's label where the name reads poorly.
fn setting_label(lang: &str, key: &str) -> String {
    match key {
        "hScale" => crate::i18n::tr(lang, "Horizontal Scale:").trim_end_matches([':', '：']).to_string(),
        "vScale" => crate::i18n::tr(lang, "Vertical Scale:").trim_end_matches([':', '：']).to_string(),
        "capitalization" => crate::i18n::tr(lang, "Case:").trim_end_matches([':', '：']).to_string(),
        "otfFeatures" => crate::i18n::tr(lang, "OpenType Features").to_string(),
        _ => crate::i18n::tr(lang, &humanize(key)).to_string(),
    }
}

/// An attribute value as Style Settings shows it.
fn setting_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.as_f64().map_or_else(|| n.to_string(), |x| format!("{}", (x * 1000.0).round() / 1000.0)),
        Value::Bool(b) => if *b { "on" } else { "off" }.into(),
        Value::Array(a) => a.iter().map(setting_text).collect::<Vec<_>>().join(", "),
        Value::Object(o) => o.get("value").or_else(|| o.get("kind")).map(setting_text).unwrap_or_default(),
        Value::Null => String::new(),
    }
}

/// Where the character sections of the style options dialogs get the values they show: `base`
/// holds them by attribute name (resolved values for a paragraph style; for a character style the
/// attributes it sets, the others absent). `sparse` (a character style) lets a field be blank:
/// emptying it, or picking the blank entry, unsets the attribute.
struct CharFields<'a> {
    base: &'a Value,
    sparse: bool,
}

impl CharFields<'_> {
    /// The value shown for attribute `key`: the dialog's edit, else the base value.
    fn get(&self, d: &Dialog, key: &str) -> Value {
        d.fields.get(&format!("c.{key}")).cloned().unwrap_or_else(|| self.base.get(key).cloned().unwrap_or(Value::Null))
    }
    fn set(&self, d: &mut Dialog, key: &str, v: Value) {
        d.fields.insert(format!("c.{key}"), v);
    }
}

/// A number attribute shown multiplied by `scale` (100 for a fraction shown as a percentage).
fn char_number(ui: &mut egui::Ui, d: &mut Dialog, cf: &CharFields, key: &str, suffix: &str, scale: f64, range: (f64, f64)) {
    let v = cf.get(d, key).as_f64().map(|x| x * scale);
    let field = crate::widgets::NumField::number(key, v, suffix, 2).width(80.0).range(range.0, range.1);
    let edit = if cf.sparse { field.show_or_clear(ui) } else { field.show(ui).map(Some) };
    if let Some(n) = edit {
        cf.set(d, key, n.map_or(Value::Null, |n| json!(n / scale)));
    }
}

/// An attribute chosen from `opts` (value, label); a character style also has a blank entry.
fn char_choice(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, cf: &CharFields, key: &str, opts: &[(Value, &str)]) {
    let cur = cf.get(d, key);
    let shown = opts
        .iter()
        .find(|o| o.0 == cur)
        .map(|o| crate::i18n::tr(lang, o.1).to_owned())
        .unwrap_or_else(|| if cf.sparse && cur.is_null() { "—".into() } else { setting_text(&cur) });
    egui::ComboBox::from_id_salt(("cs", key)).selected_text(crate::rtl::widget(ui, shown)).width(200.0).show_ui(ui, |ui| {
        if cf.sparse && ui.selectable_label(cur.is_null(), format!("— ({})", crate::i18n::tr(lang, "Clear"))).clicked() {
            cf.set(d, key, Value::Null);
        }
        for (v, label) in opts {
            if ui.selectable_label(*v == cur, crate::rtl::widget(ui, crate::i18n::tr(lang, label))).clicked() {
                cf.set(d, key, v.clone());
            }
        }
    });
}

/// An on/off attribute; for a character style a third, mixed state leaves it unset (clicks go
/// unset → on → off → unset).
fn char_check(ui: &mut egui::Ui, d: &mut Dialog, cf: &CharFields, key: &str, label: &str) {
    let cur = cf.get(d, key);
    let mut on = cur.as_bool().unwrap_or(false);
    let unset = cf.sparse && cur.is_null();
    if ui.add(egui::Checkbox::new(&mut on, crate::rtl::widget(ui, label)).indeterminate(unset)).clicked() {
        let next = match cur.as_bool() {
            _ if !cf.sparse => json!(on),
            None => json!(true),
            Some(true) => json!(false),
            Some(false) => Value::Null,
        };
        cf.set(d, key, next);
    }
}

/// A swatch attribute from a menu; `text_color` names the "" entry (the text's own colour).
fn char_swatch(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, cf: &CharFields, doc: &pagenor_doc::Document, key: &str, text_color: Option<&str>) {
    let mut opts: Vec<(Value, &str)> = text_color.map(|l| (json!(""), l)).into_iter().collect();
    opts.extend(doc.swatches.iter().map(|w| (json!(w.name), w.name.as_str())));
    char_choice(lang, ui, d, cf, key, &opts);
}

/// Basic Character Formats: font, size, leading, kerning, tracking, case, position and the
/// underline, strikethrough, ligatures and no-break switches.
fn basic_character_formats(app: &mut DesignApp, ui: &mut egui::Ui, d: &mut Dialog, cf: &CharFields) {
    let lang = app.ui.language.clone();
    let fonts = crate::panels::fonts(app);
    egui::Grid::new("psc").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        crate::rtl::label(ui, crate::i18n::tr(&lang, "Font Family:"));
        let fam = cf.get(d, "fontFamily").as_str().unwrap_or("").to_string();
        ui.horizontal(|ui| {
            if let Some(f) = crate::panels::font_combo(app, ui, "psfam", &fam, 200.0) {
                cf.set(d, "fontFamily", json!(f.family));
                if let Some(style) = f.style {
                    cf.set(d, "fontStyle", json!(style));
                }
            }
            if cf.sparse && ui.button("×").on_hover_text("Clear Font Family").clicked() {
                cf.set(d, "fontFamily", Value::Null);
            }
        });
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(&lang, "Font Style:"));
        let sty = cf.get(d, "fontStyle").as_str().unwrap_or("").to_string();
        if cf.sparse && fam.is_empty() {
            // No family to list styles of: type the style ("Italic" in whatever font the text has).
            let mut s = sty.clone();
            if ui.add(egui::TextEdit::singleline(&mut s).hint_text("—").desired_width(200.0)).changed() {
                cf.set(d, "fontStyle", if s.trim().is_empty() { Value::Null } else { json!(s) });
            }
        } else {
            egui::ComboBox::from_id_salt("pssty").selected_text(if cf.sparse && sty.is_empty() { "—" } else { &sty }).width(200.0).show_ui(
                ui,
                |ui| {
                    if cf.sparse && ui.selectable_label(sty.is_empty(), format!("— ({})", crate::i18n::tr(&lang, "Clear"))).clicked() {
                        cf.set(d, "fontStyle", Value::Null);
                    }
                    for s in fonts.styles(&fam) {
                        if ui.selectable_label(s == sty, &s).clicked() {
                            cf.set(d, "fontStyle", json!(s));
                        }
                    }
                },
            );
        }
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(&lang, "Size:"));
        char_number(ui, d, cf, "size", " pt", 1.0, (0.1, 1296.0));
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(&lang, "Leading:"));
        leading::field(&lang, ui, d, cf);
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(&lang, "Kerning:"));
        char_choice(
            &lang,
            ui,
            d,
            cf,
            "kerning",
            &[(json!({"kind": "metrics"}), "Metrics"), (json!({"kind": "optical"}), "Optical"), (json!({"kind": "none"}), "0")],
        );
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(&lang, "Tracking:"));
        char_number(ui, d, cf, "tracking", "", 1.0, (-1000.0, 10000.0));
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(&lang, "Case:"));
        char_choice(
            &lang,
            ui,
            d,
            cf,
            "capitalization",
            &[
                (json!("normal"), "Normal"),
                (json!("allCaps"), "All Caps"),
                (json!("smallCaps"), "Small Caps"),
                (json!("openTypeAllSmallCaps"), "OpenType All Small Caps"),
            ],
        );
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(&lang, "Position:"));
        char_choice(
            &lang,
            ui,
            d,
            cf,
            "position",
            &[
                (json!("normal"), "Normal"),
                (json!("superscript"), "Superscript"),
                (json!("subscript"), "Subscript"),
                (json!("otSuperscript"), "OpenType Superscript"),
                (json!("otSubscript"), "OpenType Subscript"),
                (json!("otNumerator"), "OpenType Numerator"),
                (json!("otDenominator"), "OpenType Denominator"),
            ],
        );
        ui.end_row();
    });
    ui.add_space(4.0);
    egui::Grid::new("pscb").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
        char_check(ui, d, cf, "underline", crate::i18n::tr(&lang, "Underline"));
        char_check(ui, d, cf, "ligatures", crate::i18n::tr(&lang, "Ligatures"));
        ui.end_row();
        char_check(ui, d, cf, "strikethrough", crate::i18n::tr(&lang, "Strikethrough"));
        char_check(ui, d, cf, "noBreak", crate::i18n::tr(&lang, "No Break"));
        ui.end_row();
    });
}

/// Advanced Character Formats: scaling, baseline shift, skew and language.
fn advanced_character_formats(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, cf: &CharFields) {
    egui::Grid::new("csa").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        crate::rtl::label(ui, crate::i18n::tr(lang, "Horizontal Scale:"));
        char_number(ui, d, cf, "hScale", "%", 100.0, (1.0, 1000.0));
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(lang, "Vertical Scale:"));
        char_number(ui, d, cf, "vScale", "%", 100.0, (1.0, 1000.0));
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(lang, "Baseline Shift:"));
        char_number(ui, d, cf, "baselineShift", " pt", 1.0, (-5000.0, 5000.0));
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(lang, "Skew:"));
        char_number(ui, d, cf, "skew", "°", 1.0, (-85.0, 85.0));
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(lang, "Language:"));
        let opts: Vec<(Value, &str)> = crate::panels::properties::LANGUAGES.iter().map(|l| (json!(l), *l)).collect();
        char_choice(lang, ui, d, cf, "language", &opts);
        ui.end_row();
    });
}

/// Character Color: the fill or stroke swatch, its tint and the stroke weight.
fn character_color(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, cf: &CharFields, doc: &pagenor_doc::Document) {
    let stroke = d.s("colorTarget") == "stroke";
    ui.horizontal(|ui| {
        for (target, label) in [("fill", "Fill"), ("stroke", "Stroke")] {
            if ui.selectable_label((target == "stroke") == stroke, crate::rtl::widget(ui, crate::i18n::tr(lang, label))).clicked() {
                d.fields.insert("colorTarget".into(), json!(target));
            }
        }
    });
    let key = if stroke { "stroke" } else { "fill" };
    let cur = cf.get(d, key).as_str().unwrap_or("").to_string();
    egui::ScrollArea::vertical().id_salt(("cscolor", key)).max_height(220.0).show(ui, |ui| {
        for sw in &doc.swatches {
            let (c, g) = crate::widgets::swatch_colors(doc, &sw.name, 1.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                crate::widgets::paint_chip(ui.painter(), r, c, g);
                if ui.selectable_label(sw.name == cur, &sw.name).clicked() {
                    // A character style's chosen swatch, clicked again, is no longer set.
                    cf.set(d, key, if cf.sparse && sw.name == cur { Value::Null } else { json!(sw.name) });
                }
            });
        }
    });
    egui::Grid::new("cscg").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        crate::rtl::label(ui, crate::i18n::tr(lang, "Tint:"));
        char_number(ui, d, cf, if stroke { "strokeTint" } else { "fillTint" }, "%", 100.0, (0.0, 100.0));
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(lang, "Weight:"));
        char_number(ui, d, cf, "strokeWeight", " pt", 1.0, (0.0, 800.0));
        ui.end_row();
    });
}

/// OpenType Features: the feature switches, figure style and stylistic sets (one `otfFeatures`
/// list: changing any feature sets the whole list).
fn open_type_features(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, cf: &CharFields) {
    use pagenor_doc::otf;
    let mut list: Vec<String> =
        cf.get(d, "otfFeatures").as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let mut changed = false;
    egui::Grid::new("csot").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
        for (i, (tag, label, _)) in otf::TOGGLES.iter().enumerate() {
            let mut on = otf::is_on(&list, tag);
            if ui.checkbox(&mut on, crate::rtl::widget(ui, crate::i18n::tr(lang, label))).changed() {
                otf::set(&mut list, tag, on);
                changed = true;
            }
            if i % 2 == 1 {
                ui.end_row();
            }
        }
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        crate::rtl::label(ui, crate::i18n::tr(lang, "Figure Style:"));
        let fig = otf::figures(&list);
        let shown = otf::FIGURES.iter().find(|f| f.0 == fig).map_or("", |f| f.1);
        egui::ComboBox::from_id_salt("csfig").selected_text(crate::rtl::widget(ui, crate::i18n::tr(lang, shown))).width(180.0).show_ui(ui, |ui| {
            for (id, label, ..) in otf::FIGURES {
                if ui.selectable_label(fig == *id, crate::rtl::widget(ui, crate::i18n::tr(lang, label))).clicked() && otf::set_figures(&mut list, id)
                {
                    changed = true;
                }
            }
        });
    });
    ui.add_space(4.0);
    crate::rtl::label(ui, crate::i18n::tr(lang, "Stylistic Sets"));
    let mask = otf::stylistic_sets(&list);
    egui::Grid::new("csss").num_columns(10).spacing([2.0, 2.0]).show(ui, |ui| {
        for n in 1..=20u32 {
            let bit = 1u32 << (n - 1);
            if ui.add_sized([28.0, 20.0], egui::Button::selectable(mask & bit != 0, format!("{n}"))).clicked() {
                otf::set_stylistic_sets(&mut list, mask ^ bit);
                changed = true;
            }
            if n % 10 == 0 {
                ui.end_row();
            }
        }
    });
    if changed {
        cf.set(d, "otfFeatures", json!(list));
    }
}

/// Underline Options / Strikethrough Options (`key` is `underline` or `strikethrough`).
fn line_options(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, cf: &CharFields, doc: &pagenor_doc::Document, key: &str) {
    char_check(ui, d, cf, key, crate::i18n::tr(lang, if key == "underline" { "Underline On" } else { "Strikethrough On" }));
    ui.add_space(4.0);
    egui::Grid::new(("csline", key)).num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        crate::rtl::label(ui, crate::i18n::tr(lang, "Weight:"));
        char_number(ui, d, cf, &format!("{key}Weight"), " pt", 1.0, (0.0, 800.0));
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(lang, "Offset:"));
        char_number(ui, d, cf, &format!("{key}Offset"), " pt", 1.0, (-800.0, 800.0));
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(lang, "Color:"));
        char_swatch(lang, ui, d, cf, doc, &format!("{key}Color"), Some("(Text Color)"));
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(lang, "Tint:"));
        char_number(ui, d, cf, &format!("{key}Tint"), "%", 100.0, (0.0, 100.0));
        ui.end_row();
    });
}

// Iterative traversal also covers text in cells and notes without recursive UI walks.
fn style_in_use(doc: &pagenor_doc::Document, name: &str, paragraph: bool) -> bool {
    let char_refs = |p: &pagenor_doc::ParaAttrs| {
        p.nested_styles.iter().flatten().any(|n| n.style == name)
            || p.nested_line_styles.iter().flatten().any(|n| n.style == name)
            || p.grep_styles.iter().flatten().any(|n| n.style == name)
    };
    if paragraph {
        if doc.styles.paragraph.iter().any(|p| p.based_on.as_deref() == Some(name) || p.next_style.as_deref() == Some(name))
            || doc.styles.object.iter().any(|o| o.paragraph_style.as_deref() == Some(name))
            || doc.footnote_options.para_style == name
        {
            return true;
        }
    } else if doc.styles.character.iter().any(|c| c.based_on.as_deref() == Some(name))
        || doc.styles.paragraph.iter().any(|p| char_refs(&p.para))
        || doc.footnote_options.ref_char_style == name
    {
        return true;
    }
    let mut stack: Vec<&pagenor_doc::Story> = doc.stories.values().map(AsRef::as_ref).collect();
    while let Some(story) = stack.pop() {
        if (paragraph && story.paras.iter().any(|p| p.style == name))
            || (!paragraph && (story.chars.iter().any(|c| c.format.style == name) || story.paras.iter().any(|p| char_refs(&p.para))))
        {
            return true;
        }
        stack.extend(story.tables.values().flat_map(|t| t.cells.iter().map(|c| &c.text)));
        stack.extend(story.notes.iter().chain(&story.endnotes).map(|n| &n.text));
    }
    false
}

fn delete_paragraph_style(app: &mut DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let name = d.s("name");
    ui.set_min_width(380.0);
    crate::rtl::label(
        ui,
        egui::RichText::new(
            crate::i18n::tr(&app.ui.language, "Delete the paragraph style \"{name}\"?")
                .replace("{name}", crate::i18n::style_name(&app.ui.language, &name)),
        )
        .size(12.5),
    );
    ui.add_space(8.0);
    let Some(st) = app.session.active() else { return };
    let in_use = style_in_use(&st.doc, &name, true);
    let names: Vec<String> = st.doc.styles.paragraph.iter().map(|p| p.name.clone()).filter(|n| *n != name).collect();
    if in_use {
        crate::rtl::label(
            ui,
            egui::RichText::new(crate::i18n::tr(&app.ui.language, "This style is in use. Text using it will be reassigned to:"))
                .size(11.0)
                .color(crate::theme::Tokens::get(ui.ctx()).text_dim),
        );
    } else {
        crate::rtl::label(
            ui,
            egui::RichText::new(crate::i18n::tr(&app.ui.language, "Replace with:")).size(11.0).color(crate::theme::Tokens::get(ui.ctx()).text_dim),
        );
    }
    ui.add_space(4.0);
    if !d.fields.contains_key("replaceWith") {
        d.fields.insert("replaceWith".into(), json!(pagenor_doc::BASIC_PARAGRAPH));
    }
    let replace = d.s("replaceWith");
    egui::ComboBox::from_id_salt("del_para_replace")
        .selected_text(crate::rtl::widget(ui, crate::i18n::style_name(&app.ui.language, &replace)))
        .width(260.0)
        .show_ui(ui, |ui| {
            for n in &names {
                if ui.selectable_label(*n == replace, crate::rtl::widget(ui, crate::i18n::style_name(&app.ui.language, n))).clicked() {
                    d.fields.insert("replaceWith".into(), json!(n));
                }
            }
        });
}

fn delete_character_style(app: &mut DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let name = d.s("name");
    ui.set_min_width(380.0);
    crate::rtl::label(
        ui,
        egui::RichText::new(
            crate::i18n::tr(&app.ui.language, "Delete the character style \"{name}\"?")
                .replace("{name}", crate::i18n::style_name(&app.ui.language, &name)),
        )
        .size(12.5),
    );
    ui.add_space(8.0);
    let Some(st) = app.session.active() else { return };
    let in_use = style_in_use(&st.doc, &name, false);
    let names: Vec<String> = st.doc.styles.character.iter().map(|c| c.name.clone()).filter(|n| *n != name).collect();
    if in_use {
        crate::rtl::label(
            ui,
            egui::RichText::new(crate::i18n::tr(&app.ui.language, "This style is in use. Text using it will be reassigned to:"))
                .size(11.0)
                .color(crate::theme::Tokens::get(ui.ctx()).text_dim),
        );
    } else {
        crate::rtl::label(
            ui,
            egui::RichText::new(crate::i18n::tr(&app.ui.language, "Replace with:")).size(11.0).color(crate::theme::Tokens::get(ui.ctx()).text_dim),
        );
    }
    ui.add_space(4.0);
    if !d.fields.contains_key("replaceWith") {
        d.fields.insert("replaceWith".into(), json!(pagenor_doc::NO_CHAR_STYLE));
    }
    let replace = d.s("replaceWith");
    egui::ComboBox::from_id_salt("del_char_replace")
        .selected_text(crate::rtl::widget(ui, crate::i18n::style_name(&app.ui.language, &replace)))
        .width(260.0)
        .show_ui(ui, |ui| {
            for n in [pagenor_doc::NO_CHAR_STYLE].into_iter().chain(names.iter().map(String::as_str)) {
                if ui.selectable_label(n == replace, crate::rtl::widget(ui, crate::i18n::style_name(&app.ui.language, n))).clicked() {
                    d.fields.insert("replaceWith".into(), json!(n));
                }
            }
        });
}

fn combo(ui: &mut egui::Ui, d: &mut Dialog, key: &str, opts: &[(&str, &str)]) {
    let cur = d.s(key);
    let shown = opts.iter().find(|o| o.0 == cur).map_or(cur.as_str(), |o| o.1).to_string();
    egui::ComboBox::from_id_salt(key).selected_text(crate::rtl::widget(ui, &shown)).width(170.0).show_ui(ui, |ui| {
        for (v, label) in opts {
            if ui.selectable_label(cur == *v, crate::rtl::widget(ui, *label)).clicked() {
                d.fields.insert(key.into(), json!(v));
                if d.id == "textFrameOptions" {
                    ui.close();
                }
            }
        }
    });
}

/// Translate enum captions without changing serialized values or user-defined names.
fn translated_combo(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, key: &str, opts: &[(&str, &str)]) {
    let opts: Vec<_> = opts.iter().map(|(value, label)| (*value, crate::i18n::tr(lang, label))).collect();
    combo(ui, d, key, &opts);
}

/// Style name picker (paragraph or character styles of the active document).
fn style_combo(app: &DesignApp, ui: &mut egui::Ui, d: &mut Dialog, key: &str, character: bool) {
    let names: Vec<String> = app
        .session
        .active()
        .map(|st| {
            if character {
                st.doc.styles.character.iter().map(|s| s.name.clone()).collect()
            } else {
                st.doc.styles.paragraph.iter().map(|s| s.name.clone()).collect()
            }
        })
        .unwrap_or_default();
    let mut opts: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), crate::i18n::style_name(&app.ui.language, n))).collect();
    if character && !names.iter().any(|n| n == pagenor_doc::NO_CHAR_STYLE) {
        opts.insert(0, (pagenor_doc::NO_CHAR_STYLE, crate::i18n::style_name(&app.ui.language, pagenor_doc::NO_CHAR_STYLE)));
    }
    combo(ui, d, key, &opts);
}

/// Document Footnote Options: Numbering and Formatting / Layout tabs.
fn footnote_options(app: &mut DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    ui.horizontal(|ui| {
        for (tab, label) in [("numbering", "Numbering and Formatting"), ("layout", "Layout")] {
            if ui.selectable_label(d.s("tab") == tab, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label))).clicked() {
                d.fields.insert("tab".into(), json!(tab));
            }
        }
    });
    ui.separator();
    let head = |ui: &mut egui::Ui, t: &str| {
        ui.add_space(4.0);
        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, t)).font(semibold(12.0)));
    };
    if d.s("tab") == "layout" {
        head(ui, "Spacing Options");
        egui::Grid::new("fn_sp").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Minimum Space Before First Footnote:"));
            text_field(ui, d, "spaceBefore", 70.0);
            ui.end_row();
            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Space Between Footnotes:"));
            text_field(ui, d, "spaceBetween", 70.0);
            ui.end_row();
        });
        head(ui, "First Baseline");
        egui::Grid::new("fn_fb").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Offset:"));
            translated_combo(
                &app.ui.language,
                ui,
                d,
                "firstBaseline",
                &[("ascent", "Ascent"), ("capHeight", "Cap Height"), ("leading", "Leading"), ("xHeight", "x Height"), ("fixed", "Fixed")],
            );
            ui.end_row();
            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Min:"));
            text_field(ui, d, "firstBaselineMin", 70.0);
            ui.end_row();
        });
        check(ui, d, "spanColumns", crate::i18n::tr(&app.ui.language, "Span Footnotes Across Columns"));
        head(ui, "Rule Above");
        check(ui, d, "rule.on", crate::i18n::tr(&app.ui.language, "Rule On"));
        egui::Grid::new("fn_rule").num_columns(4).spacing([8.0, 6.0]).show(ui, |ui| {
            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Weight:"));
            text_field(ui, d, "rule.weight", 60.0);
            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Color:"));
            let swatches: Vec<String> = app.session.active().map(|st| st.doc.swatches.iter().map(|s| s.name.clone()).collect()).unwrap_or_default();
            let opts: Vec<(&str, &str)> = swatches.iter().map(|n| (n.as_str(), n.as_str())).collect();
            combo(ui, d, "rule.color", &opts);
            ui.end_row();
            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Width:"));
            text_field(ui, d, "rule.width", 60.0);
            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Offset:"));
            text_field(ui, d, "rule.offset", 60.0);
            ui.end_row();
            crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Left Indent:"));
            text_field(ui, d, "rule.leftIndent", 60.0);
            ui.end_row();
        });
        return;
    }
    head(ui, "Numbering");
    egui::Grid::new("fn_num").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Style:"));
        translated_combo(
            &app.ui.language,
            ui,
            d,
            "style",
            &[
                ("arabic", "1, 2, 3, 4..."),
                ("upperRoman", "I, II, III, IV..."),
                ("lowerRoman", "i, ii, iii, iv..."),
                ("upperLetters", "A, B, C, D..."),
                ("lowerLetters", "a, b, c, d..."),
                ("arabicLeadingZero", "01, 02, 03..."),
                ("symbols", "*, †, ‡, §..."),
            ],
        );
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Start at:"));
        text_field(ui, d, "startAt", 60.0);
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Restart Numbering Every:"));
        translated_combo(
            &app.ui.language,
            ui,
            d,
            "restart",
            &[("never", "Never (continuous)"), ("page", "Page"), ("spread", "Spread"), ("section", "Section")],
        );
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Show Prefix/Suffix in:"));
        translated_combo(
            &app.ui.language,
            ui,
            d,
            "affixIn",
            &[("none", "None"), ("reference", "Footnote Reference"), ("text", "Footnote Text"), ("both", "Both")],
        );
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Prefix:"));
        text_field(ui, d, "prefix", 60.0);
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Suffix:"));
        text_field(ui, d, "suffix", 60.0);
        ui.end_row();
    });
    head(ui, "Footnote Reference Number in Text");
    egui::Grid::new("fn_ref").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Position:"));
        translated_combo(
            &app.ui.language,
            ui,
            d,
            "refPosition",
            &[
                ("superscript", "Apply Superscript"),
                ("subscript", "Apply Subscript"),
                ("normal", "Apply Normal"),
                ("otSuperscript", "OpenType Superscript"),
            ],
        );
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Character Style:"));
        style_combo(app, ui, d, "refCharStyle", true);
        ui.end_row();
    });
    head(ui, "Footnote Formatting");
    egui::Grid::new("fn_fmt").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Paragraph Style:"));
        style_combo(app, ui, d, "paraStyle", false);
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Separator:"));
        text_field(ui, d, "separator", 60.0);
        ui.end_row();
    });
}

/// One parameter of a command, parsed from its params documentation
/// (`{name, type?: a|b|c, count?, flag?: bool, …}`).
#[derive(Clone, Debug, PartialEq)]
pub struct CommandField {
    pub key: String,
    pub optional: bool,
    /// Enumerated values (`a|b|c`).
    pub choices: Vec<String>,
    pub boolean: bool,
    /// The documented value spec (shown as a hint).
    pub hint: String,
}

/// Parameters of a command from its documentation string: the top-level keys of the first `{…}`.
pub fn command_fields(doc: &str) -> Vec<CommandField> {
    let Some(start) = doc.find('{') else { return vec![] };
    let mut depth = 0i32;
    let mut end = doc.len();
    for (i, c) in doc[start..].char_indices() {
        match c {
            '{' | '[' | '(' => depth += 1,
            '}' | ']' | ')' => {
                depth -= 1;
                if depth == 0 {
                    end = start + i;
                    break;
                }
            }
            _ => {}
        }
    }
    let body = &doc[start + 1..end];
    let mut parts = Vec::new();
    let (mut depth, mut from) = (0i32, 0usize);
    for (i, c) in body.char_indices() {
        match c {
            '{' | '[' | '(' => depth += 1,
            '}' | ']' | ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&body[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&body[from..]);
    let ident = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !s.starts_with(|c: char| c.is_ascii_digit());
    let mut out = Vec::new();
    for part in parts {
        // `key`, `key?`, `key: spec` or `key (spec)`: the key is the leading word.
        let part = part.trim();
        let k_end = part.find(|c: char| c.is_whitespace() || c == ':' || c == '(').unwrap_or(part.len());
        let (k, rest) = part.split_at(k_end);
        let rest = rest.trim_start();
        let spec = match rest.strip_prefix(':') {
            Some(v) => v.trim(),
            None => rest.strip_prefix('(').and_then(|r| r.strip_suffix(')')).unwrap_or(rest).trim(),
        };
        let optional = k.ends_with('?');
        let key = k.trim_end_matches('?');
        if !ident(key) || out.iter().any(|f: &CommandField| f.key == key) {
            continue;
        }
        let word = spec.split_whitespace().next().unwrap_or("");
        let choices: Vec<String> =
            if word.contains('|') && word.split('|').all(ident) { word.split('|').map(str::to_string).collect() } else { vec![] };
        let boolean = spec.starts_with("bool") || spec.starts_with("true|false") || spec.starts_with("true") && spec.len() <= 5;
        out.push(CommandField { key: key.into(), optional, choices: if boolean { vec![] } else { choices }, boolean, hint: spec.into() });
    }
    out
}

fn humanize(key: &str) -> String {
    let mut s = String::new();
    for (i, c) in key.chars().enumerate() {
        if i == 0 {
            s.extend(c.to_uppercase());
        } else if c.is_uppercase() {
            s.push(' ');
            s.extend(c.to_lowercase());
        } else {
            s.push(c);
        }
    }
    s
}

/// A form for any command, from its parameter documentation.
const MOVE_PAGES: &str = "cmd:layout.pages.move";

fn page_range_hint(app: &DesignApp, count: usize) -> String {
    crate::i18n::tr(&app.ui.language, "Page (1–{count}):").replace("{count}", &count.to_string())
}

/// The dialog uses one-based absolute positions; the command's indices stay zero-based.
fn move_pages_params(app: &DesignApp, d: &Dialog) -> Result<Value, String> {
    if let Some(uid) = d.fields.get("documentUid").and_then(Value::as_u64)
        && app.session.active().map(|st| st.uid) != Some(uid)
    {
        return Err("The original document is no longer active. Reopen Move Pages.".into());
    }
    let count = app.session.doc().map_err(|e| e.to_string())?.doc.page_count();
    let index = |key: &str| {
        let position = match d.fields.get(key) {
            Some(Value::Number(n)) => n.as_u64(),
            Some(Value::String(s)) => s.trim().parse::<u64>().ok(),
            _ => None,
        };
        position.and_then(|v| v.checked_sub(1)).filter(|v| *v < count as u64).ok_or_else(|| {
            format!(
                "{}: {}. {}",
                crate::i18n::tr(&app.ui.language, "Invalid value"),
                crate::i18n::tr(&app.ui.language, &humanize(key)),
                page_range_hint(app, count)
            )
        })
    };
    Ok(json!({"from": index("from")?, "to": index("to")?}))
}

fn command_form(app: &crate::DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let doc = pagenor_engine::find_command(&d.id[4..]).map_or("", |c| c.params);
    let fields = command_fields(doc);
    let dim = crate::theme::Tokens::get(ui.ctx()).text_dim;
    egui::Grid::new("cmdform").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        for f in &fields {
            ui.label(crate::rtl::widget(
                ui,
                format!("{}{}", crate::i18n::tr(&app.ui.language, &humanize(&f.key)), if f.optional { "" } else { " *" }),
            ));
            if f.boolean {
                check(ui, d, &f.key, "");
            } else if !f.choices.is_empty() {
                let mut opts: Vec<(&str, &str)> = vec![("", "—")];
                let labels: Vec<_> = f.choices.iter().map(|c| humanize(c)).collect();
                opts.extend(f.choices.iter().zip(&labels).map(|(value, label)| (value.as_str(), crate::i18n::tr(&app.ui.language, label))));
                combo(ui, d, &f.key, &opts);
            } else {
                let mut s = d.s(&f.key);
                let hint =
                    if d.id == MOVE_PAGES { page_range_hint(app, app.session.active().map_or(0, |s| s.doc.page_count())) } else { f.hint.clone() };
                if ui.add(egui::TextEdit::singleline(&mut s).hint_text(egui::RichText::new(hint).color(dim)).desired_width(240.0)).changed() {
                    d.fields.insert(f.key.clone(), Value::String(s));
                }
            }
            ui.end_row();
        }
    });
    if let Some(st) = d.fields.get("status").and_then(Value::as_str) {
        ui.label(egui::RichText::new(st).color(crate::theme::Tokens::get(ui.ctx()).text_dim));
    }
}

/// New Cross-Reference: link to a paragraph (paragraph styles on the left, their paragraphs on
/// the right) or a text anchor, with a cross-reference format.
fn insert_xref(app: &mut DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let Some(st) = app.session.active() else { return };
    let doc = &st.doc;
    let all = "[All Paragraphs]";
    ui.horizontal(|ui| {
        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Link To:"));
        combo(ui, d, "linkTo", &[("paragraph", "Paragraph"), ("anchor", "Text Anchor")]);
    });
    ui.add_space(6.0);
    let dim = crate::theme::Tokens::get(ui.ctx()).text_dim;
    if d.s("linkTo") == "anchor" {
        egui::ScrollArea::vertical().id_salt("xr_anchors").max_height(220.0).max_width(460.0).show(ui, |ui| {
            let mut any = false;
            for st in doc.stories.values() {
                for a in &st.anchors {
                    any = true;
                    let key = format!("a:{}", a.id);
                    if ui.selectable_label(d.s("target") == key, &a.name).clicked() {
                        d.fields.insert("target".into(), json!(key));
                    }
                }
            }
            if !any {
                ui.label(crate::rtl::widget(
                    ui,
                    egui::RichText::new(crate::i18n::tr(&app.ui.language, "No text anchors in this document.")).color(dim),
                ));
            }
        });
    } else {
        let mut styles: Vec<String> = vec![all.to_string()];
        styles.extend(doc.styles.paragraph.iter().map(|s| s.name.clone()));
        let cur_style = if d.s("style").is_empty() { all.to_string() } else { d.s("style") };
        ui.horizontal_top(|ui| {
            let col = |w: f32| (egui::vec2(w, 240.0), egui::Layout::top_down(egui::Align::Min));
            let (sz, lay) = col(180.0);
            ui.allocate_ui_with_layout(sz, lay, |ui| {
                egui::ScrollArea::vertical().id_salt("xr_styles").auto_shrink([false, false]).show(ui, |ui| {
                    for name in &styles {
                        if ui.selectable_label(*name == cur_style, name).clicked() {
                            d.fields.insert("style".into(), json!(name));
                        }
                    }
                })
            });
            ui.add_space(8.0);
            let (sz, lay) = col(330.0);
            ui.allocate_ui_with_layout(sz, lay, |ui| {
                egui::ScrollArea::vertical().id_salt("xr_paras").auto_shrink([false, false]).show(ui, |ui| {
                    for st in doc.stories.values().filter(|s| !s.frames.is_empty()) {
                        for (pi, r) in st.para_ranges().into_iter().enumerate() {
                            if cur_style != all && st.paras[pi].style != cur_style {
                                continue;
                            }
                            let text = pagenor_doc::xref::clean(&st.text[r]);
                            if text.is_empty() {
                                continue;
                            }
                            let short: String = text.chars().take(52).collect();
                            let key = format!("{}:{pi}", st.id.0);
                            if ui.selectable_label(d.s("target") == key, short).clicked() {
                                d.fields.insert("target".into(), json!(key));
                            }
                        }
                    }
                })
            });
        });
    }
    ui.add_space(8.0);
    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Cross-Reference Format")).font(semibold(12.0)));
    let names: Vec<String> = doc.xref_formats.iter().map(|f| f.name.clone()).collect();
    if d.s("format").is_empty() {
        d.fields.insert("format".into(), json!(names.first().cloned().unwrap_or_default()));
    }
    let opts: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), n.as_str())).collect();
    ui.horizontal(|ui| {
        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Format:"));
        combo(ui, d, "format", &opts);
    });
    if let Some(m) = d.fields.get("status").and_then(Value::as_str) {
        ui.label(egui::RichText::new(m).color(dim));
    }
}

/// Color Picker: saturation/brightness field and hue slider, with RGB, CMYK and hex fields.
///
/// Buffer hex input across frames; commit on focus loss or Return, reverting invalid input.
/// Colour changes in another control replace the buffer with the new canonical value.
/// The Color Picker's components: the one picked runs along the slider, the other two of its
/// space across the field (InDesign's, as Photoshop's: R puts B across and G up).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PickComp {
    H,
    S,
    Br,
    L,
    A,
    Lb,
    R,
    G,
    Bl,
}

impl PickComp {
    const ALL: [PickComp; 9] =
        [PickComp::H, PickComp::S, PickComp::Br, PickComp::L, PickComp::A, PickComp::Lb, PickComp::R, PickComp::G, PickComp::Bl];

    fn key(self) -> &'static str {
        match self {
            PickComp::H => "h",
            PickComp::S => "s",
            PickComp::Br => "b",
            PickComp::L => "l",
            PickComp::A => "la",
            PickComp::Lb => "lb",
            PickComp::R => "r",
            PickComp::G => "g",
            PickComp::Bl => "bl",
        }
    }

    fn from_key(k: &str) -> PickComp {
        PickComp::ALL.into_iter().find(|c| c.key() == k).unwrap_or(PickComp::R)
    }

    fn lab(self) -> bool {
        matches!(self, PickComp::L | PickComp::A | PickComp::Lb)
    }
}

/// The colour the picker shows, in each of its spaces (HSB keeps its hue through greys).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Picked {
    pub rgb: [f32; 3],
    pub hsb: [f32; 3],
    pub lab: [f32; 3],
}

impl Picked {
    pub fn from_rgb(rgb: [f32; 3], hue: f32) -> Picked {
        let rgb = rgb.map(|v| v.clamp(0.0, 1.0));
        let c = pagenor_color::Color::Rgb { r: rgb[0], g: rgb[1], b: rgb[2] };
        let mut hsb = c.to_hsb();
        if hsb[1] <= 1e-4 || hsb[2] <= 1e-4 {
            hsb[0] = hue;
        }
        let l = pagenor_color::cms::lab::srgb_to_lab(rgb);
        Picked { rgb, hsb, lab: [l.l, l.a, l.b] }
    }

    fn from_hsb(hsb: [f32; 3]) -> Picked {
        let hsb = [hsb[0].rem_euclid(360.0), hsb[1].clamp(0.0, 1.0), hsb[2].clamp(0.0, 1.0)];
        let mut p = Picked::from_rgb(pagenor_color::Color::from_hsb(hsb[0], hsb[1], hsb[2]).to_rgb_uncalibrated(), hsb[0]);
        p.hsb = hsb;
        p
    }

    fn from_lab(lab: [f32; 3], hue: f32) -> Picked {
        let lab = [lab[0].clamp(0.0, 100.0), lab[1].clamp(-128.0, 127.0), lab[2].clamp(-128.0, 127.0)];
        let mut p = Picked::from_rgb(pagenor_color::cms::lab::lab_to_srgb(pagenor_color::cms::Lab::new(lab[0], lab[1], lab[2])), hue);
        p.lab = lab;
        p
    }

    /// (slider, across, up), each 0..1, for component `c`.
    pub fn coords(&self, c: PickComp) -> (f32, f32, f32) {
        let [r, g, b] = self.rgb;
        let [h, s, v] = self.hsb;
        let [l, la, lb] = self.lab;
        let (a, bb) = ((la + 128.0) / 255.0, (lb + 128.0) / 255.0);
        match c {
            PickComp::R => (r, b, g),
            PickComp::G => (g, b, r),
            PickComp::Bl => (b, r, g),
            PickComp::H => (h / 360.0, s, v),
            PickComp::S => (s, h / 360.0, v),
            PickComp::Br => (v, h / 360.0, s),
            PickComp::L => (l / 100.0, a, bb),
            PickComp::A => (a, bb, l / 100.0),
            PickComp::Lb => (bb, a, l / 100.0),
        }
    }

    /// The colour at (slider `t`, across `u`, up `v`) for component `c`.
    pub fn at(&self, c: PickComp, t: f32, u: f32, v: f32) -> Picked {
        let hue = self.hsb[0];
        let ab = |x: f32| x * 255.0 - 128.0;
        match c {
            PickComp::R => Picked::from_rgb([t, v, u], hue),
            PickComp::G => Picked::from_rgb([v, t, u], hue),
            PickComp::Bl => Picked::from_rgb([u, v, t], hue),
            PickComp::H => Picked::from_hsb([t * 360.0, u, v]),
            PickComp::S => Picked::from_hsb([u * 360.0, t, v]),
            PickComp::Br => Picked::from_hsb([u * 360.0, v, t]),
            PickComp::L => Picked::from_lab([t * 100.0, ab(u), ab(v)], hue),
            PickComp::A => Picked::from_lab([v * 100.0, ab(t), ab(u)], hue),
            PickComp::Lb => Picked::from_lab([v * 100.0, ab(u), ab(t)], hue),
        }
    }

    /// The slider's colour at `t`: the hue slider shows pure hues, the others this colour with
    /// the component at `t`.
    fn slider_at(&self, c: PickComp, t: f32) -> [f32; 3] {
        if c == PickComp::H {
            return pagenor_color::Color::from_hsb(t * 360.0, 1.0, 1.0).to_rgb_uncalibrated();
        }
        let (_, u, v) = self.coords(c);
        self.at(c, t, u, v).rgb
    }

    pub fn hex(&self) -> String {
        let q = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("#{:02x}{:02x}{:02x}", q(self.rgb[0]), q(self.rgb[1]), q(self.rgb[2]))
    }
}

fn color32(rgb: [f32; 3]) -> egui::Color32 {
    let q = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    egui::Color32::from_rgb(q(rgb[0]), q(rgb[1]), q(rgb[2]))
}

/// A `cols` × `rows` grid of quads over `r`, coloured at each vertex by `f(x, y)` (0..1, y up).
fn gradient_mesh(painter: &egui::Painter, r: egui::Rect, cols: usize, rows: usize, f: impl Fn(f32, f32) -> [f32; 3]) {
    let mut mesh = egui::Mesh::default();
    for j in 0..=rows {
        for i in 0..=cols {
            let (x, y) = (i as f32 / cols as f32, j as f32 / rows as f32);
            mesh.colored_vertex(egui::pos2(r.left() + x * r.width(), r.bottom() - y * r.height()), color32(f(x, y)));
        }
    }
    let w = (cols + 1) as u32;
    for j in 0..rows as u32 {
        for i in 0..cols as u32 {
            let a = j * w + i;
            mesh.add_triangle(a, a + 1, a + w);
            mesh.add_triangle(a + 1, a + w + 1, a + w);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// `n` numbers from an array field.
fn nums<const N: usize>(d: &Dialog, key: &str) -> Option<[f64; N]> {
    let a = d.fields.get(key)?.as_array()?;
    let mut out = [0.0; N];
    for (o, v) in out.iter_mut().zip(a) {
        *o = v.as_f64().filter(|v| v.is_finite())?;
    }
    (a.len() == N).then_some(out)
}

/// The colour in the dialog's fields: `hex`, with the HSB hue and the Lab values kept while
/// they round-trip (`_hsb`, `_lab`).
fn picked_of(d: &Dialog) -> Picked {
    let rgb = pagenor_color::Color::from_hex(&d.s("hex")).map_or([0.0; 3], |c| c.to_rgb_uncalibrated());
    let hue = nums::<3>(d, "_hsb").map_or(0.0, |h| h[0] as f32);
    let mut p = Picked::from_rgb(rgb, hue);
    // The exact values the picker last set, while they still give this colour.
    if let Some(h) = nums::<3>(d, "_hsb").map(|h| h.map(|v| v as f32))
        && Picked::from_hsb(h).hex() == p.hex()
    {
        p.hsb = h;
    }
    if let Some(l) = nums::<3>(d, "_lab").map(|l| l.map(|v| v as f32))
        && Picked::from_lab(l, p.hsb[0]).hex() == p.hex()
    {
        p.lab = l;
    }
    p
}

fn store_picked(d: &mut Dialog, p: &Picked) {
    d.fields.insert("hex".into(), json!(p.hex()));
    d.fields.insert("_hsb".into(), json!(p.hsb));
    d.fields.insert("_lab".into(), json!(p.lab));
}

/// The Color Picker, laid out as InDesign's: the field of two components and the slider of the
/// third (the one whose radio button is on, R at first), the new colour over the one it replaces,
/// H/S/B, L/a/b, R/G/B and C/M/Y/K values, the hex code, and Add CMYK Swatch.
mod picker_layout {
    use egui::{Rect, pos2, vec2};
    // InDesign's proportions at this app's density (its 30 px fields are 21 pt here).
    pub const SIZE: egui::Vec2 = vec2(566.0, 350.0);
    pub fn field() -> Rect {
        Rect::from_min_size(pos2(2.0, 31.0), vec2(265.0, 287.0))
    }
    pub fn slider() -> Rect {
        Rect::from_min_size(pos2(285.0, 32.0), vec2(19.0, 282.0))
    }
    pub fn swatch() -> Rect {
        Rect::from_min_size(pos2(319.0, 0.0), vec2(71.0, 90.0))
    }
    /// OK, Cancel, Add … Swatch.
    pub fn button(i: usize) -> Rect {
        Rect::from_min_size(pos2(433.0, [0.0, 39.0, 78.0][i.min(2)]), vec2(132.0, 25.0))
    }
    /// Row centres: H/L, S/a, B/b, (gap), R/C, G/M, B/Y, K, #.
    pub const ROWS: [f32; 8] = [129.0, 157.0, 185.0, 224.0, 252.0, 280.0, 308.0, 320.0];
    /// The radio buttons' columns.
    pub const LEFT: f32 = 326.0;
    pub const RIGHT: f32 = 457.0;
}

fn picker_field(ui: &mut egui::Ui, d: &mut Dialog, r: egui::Rect, key: &str, value: f32, range: (f32, f32)) -> Option<f32> {
    let id = egui::Id::new(("color_picker_field", key));
    let editing = ui.memory(|m| m.has_focus(id));
    let shown = format!("{}", value.round() as i64);
    let edit_key = format!("_edit_{key}");
    let mut text = if editing { d.fields.get(&edit_key).and_then(Value::as_str).map(str::to_string).unwrap_or(shown) } else { shown };
    let resp = ui.put(r, egui::TextEdit::singleline(&mut text).id(id).font(egui::FontId::proportional(11.5)).margin(egui::Margin::symmetric(4, 2)));
    let mut out = None;
    if resp.changed()
        && let Ok(v) = text.trim().parse::<f32>()
        && v.is_finite()
    {
        out = Some(v.clamp(range.0, range.1));
    }
    d.fields.insert(edit_key, json!(text));
    out
}

fn color_picker(app: &mut DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    use picker_layout as at;
    let lang = app.ui.language.clone();
    let tr = |s: &str| crate::i18n::tr(&lang, s).to_string();
    if !d.fields.contains_key("old") {
        let old = d.s("hex");
        d.fields.insert("old".into(), json!(old));
    }
    if !d.fields.contains_key("component") {
        d.fields.insert("component".into(), json!(app.ui.color_picker_component));
    }
    let comp = PickComp::from_key(&d.s("component"));
    let mut p = picked_of(d);
    let before = p;
    let t = crate::theme::Tokens::get(ui.ctx());
    let (area, _) = ui.allocate_exact_size(at::SIZE, egui::Sense::hover());
    let o = area.min.to_vec2();
    let put = |r: egui::Rect| r.translate(o);
    let font = egui::FontId::monospace(12.0);
    let text = |ui: &egui::Ui, pos: egui::Pos2, align: egui::Align2, s: &str| {
        ui.painter().text(pos, align, s, egui::FontId::proportional(11.5), t.text_strong);
    };
    // The colour space view (a label, so screen readers hear which).
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(egui::Rect::from_min_size(area.min, egui::vec2(260.0, 24.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.label(
                egui::RichText::new(tr(if comp.lab() { "Lab Color Space View" } else { "RGB Color Space View" })).size(11.5).color(t.text_strong),
            );
        },
    );
    let fr = put(at::field());
    let fresp = ui.interact(fr, ui.id().with("cp_field"), egui::Sense::click_and_drag());
    let (tv, _, _) = p.coords(comp);
    let cells = if matches!(comp, PickComp::R | PickComp::G | PickComp::Bl | PickComp::H) { 2 } else { 24 };
    gradient_mesh(ui.painter(), fr, cells, cells, |x, y| p.at(comp, tv, x, y).rgb);
    fresp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, "Color field"));
    if let Some(pos) = fresp.interact_pointer_pos().filter(|_| fresp.is_pointer_button_down_on() || fresp.clicked()) {
        let u = ((pos.x - fr.left()) / fr.width()).clamp(0.0, 1.0);
        let v = ((fr.bottom() - pos.y) / fr.height()).clamp(0.0, 1.0);
        p = p.at(comp, tv, u, v);
    }
    // The marker: a cross with an open centre, white over black.
    let (_, u, v) = p.coords(comp);
    let m = egui::pos2(fr.left() + u * fr.width(), fr.bottom() - v * fr.height());
    let painter = ui.painter().with_clip_rect(fr);
    for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        let (a, b) = (m + egui::vec2(dx * 3.0, dy * 3.0), m + egui::vec2(dx * 10.0, dy * 10.0));
        let side = egui::vec2(dy, dx) * 1.2;
        painter.line_segment([a + side, b + side], egui::Stroke::new(1.0, egui::Color32::BLACK));
        painter.line_segment([a - side, b - side], egui::Stroke::new(1.0, egui::Color32::BLACK));
        painter.line_segment([a, b], egui::Stroke::new(1.5, egui::Color32::WHITE));
    }
    // The slider, with a marker on each side.
    let sr = put(at::slider());
    let sresp = ui.interact(sr.expand2(egui::vec2(6.0, 0.0)), ui.id().with("cp_slider"), egui::Sense::click_and_drag());
    gradient_mesh(ui.painter(), sr, 1, 48, |_, y| p.slider_at(comp, y));
    sresp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Slider, true, "Color slider"));
    if let Some(pos) = sresp.interact_pointer_pos().filter(|_| sresp.is_pointer_button_down_on() || sresp.clicked()) {
        let tn = ((sr.bottom() - pos.y) / sr.height()).clamp(0.0, 1.0);
        let (_, u, v) = p.coords(comp);
        p = p.at(comp, tn, u, v);
    }
    let (tn, _, _) = p.coords(comp);
    let y = sr.bottom() - tn * sr.height();
    for (x, dir) in [(sr.left(), 1.0), (sr.right(), -1.0)] {
        let pts = vec![
            egui::pos2(x - 5.0 * dir, y - 4.5),
            egui::pos2(x, y - 4.5),
            egui::pos2(x + 3.5 * dir, y),
            egui::pos2(x, y + 4.5),
            egui::pos2(x - 5.0 * dir, y + 4.5),
        ];
        ui.painter().add(egui::Shape::convex_polygon(pts, egui::Color32::WHITE, egui::Stroke::new(1.0, egui::Color32::from_gray(40))));
    }
    // The new colour over the one it replaces.
    let pr = put(at::swatch());
    let old = pagenor_color::Color::from_hex(&d.s("old")).map_or([0.0; 3], |c| c.to_rgb_uncalibrated());
    ui.painter().rect_filled(egui::Rect::from_min_max(pr.min, egui::pos2(pr.max.x, pr.center().y)), 0.0, color32(p.rgb));
    ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(pr.min.x, pr.center().y), pr.max), 0.0, color32(old));
    ui.painter().rect_stroke(pr, 0.0, egui::Stroke::new(1.0, egui::Color32::from_gray(80)), egui::StrokeKind::Inside);
    // OK, Cancel, Add CMYK Swatch: rounded, OK filled.
    let pill = |ui: &mut egui::Ui, i: usize, label: &str, primary: bool| -> bool {
        let r = put(at::button(i));
        let resp = ui.interact(r, ui.id().with(("cp_button", i)), egui::Sense::click());
        let (fill, fg, stroke) = if primary {
            (t.accent_strong, egui::Color32::WHITE, egui::Stroke::NONE)
        } else {
            (if resp.hovered() { t.hover } else { egui::Color32::TRANSPARENT }, t.text_strong, egui::Stroke::new(1.0, t.text_dim))
        };
        ui.painter().rect(r, r.height() / 2.0, fill, stroke, egui::StrokeKind::Inside);
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(12.0), fg);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
        resp.clicked()
    };
    if pill(ui, 0, &tr("OK"), true) || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        d.fields.insert("_close".into(), json!("ok"));
    }
    if pill(ui, 1, &tr("Cancel"), false) || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        d.fields.insert("_close".into(), json!("cancel"));
    }
    if pill(ui, 2, &tr("Add CMYK Swatch"), false) {
        let [c, m, y, k] = pagenor_color::Color::Rgb { r: p.rgb[0], g: p.rgb[1], b: p.rgb[2] }
            .to_cmyk_managed(pagenor_color::cms::active_settings().intent)
            .map(|v| (v * 100.0).round());
        match app.run("swatch.create", json!({"color": {"c": c, "m": m, "y": y, "k": k}})) {
            Ok(r) => app.status(format!("{} {}", tr("Added swatch"), r["name"].as_str().unwrap_or(""))),
            Err(e) => app.status(e),
        }
    }
    // The values: a radio button, a label, the field, a unit.
    let mut comp_now = comp;
    let mut edited: Option<Picked> = None;
    let cmyk = pagenor_color::Color::Rgb { r: p.rgb[0], g: p.rgb[1], b: p.rgb[2] }
        .to_cmyk_managed(pagenor_color::cms::active_settings().intent)
        .map(|v| v * 100.0);
    // (column x of the radio, row, component, label, key, value, range, unit)
    let rows: [(f32, usize, Option<PickComp>, &str, &str, f32, (f32, f32), &str); 13] = [
        (at::LEFT, 0, Some(PickComp::H), "H:", "h", p.hsb[0], (0.0, 360.0), "°"),
        (at::LEFT, 1, Some(PickComp::S), "S:", "s", p.hsb[1] * 100.0, (0.0, 100.0), "%"),
        (at::LEFT, 2, Some(PickComp::Br), "B:", "b", p.hsb[2] * 100.0, (0.0, 100.0), "%"),
        (at::RIGHT, 0, Some(PickComp::L), "L:", "l", p.lab[0], (0.0, 100.0), ""),
        (at::RIGHT, 1, Some(PickComp::A), "a:", "la", p.lab[1], (-128.0, 127.0), ""),
        (at::RIGHT, 2, Some(PickComp::Lb), "b:", "lb", p.lab[2], (-128.0, 127.0), ""),
        (at::LEFT, 3, Some(PickComp::R), "R:", "r", p.rgb[0] * 255.0, (0.0, 255.0), ""),
        (at::LEFT, 4, Some(PickComp::G), "G:", "g", p.rgb[1] * 255.0, (0.0, 255.0), ""),
        (at::LEFT, 5, Some(PickComp::Bl), "B:", "bl", p.rgb[2] * 255.0, (0.0, 255.0), ""),
        (at::RIGHT, 3, None, "C:", "c", cmyk[0], (0.0, 100.0), "%"),
        (at::RIGHT, 4, None, "M:", "m", cmyk[1], (0.0, 100.0), "%"),
        (at::RIGHT, 5, None, "Y:", "y", cmyk[2], (0.0, 100.0), "%"),
        (at::RIGHT, 6, None, "K:", "k", cmyk[3], (0.0, 100.0), "%"),
    ];
    for (x, row, c, label, key, value, range, unit) in rows {
        let cy = area.min.y + at::ROWS[row];
        let x = area.min.x + x;
        match c {
            Some(c) => {
                let rr = egui::Rect::from_center_size(egui::pos2(x, cy), egui::vec2(14.0, 14.0));
                let resp = ui.interact(rr, ui.id().with(("cp_radio", key)), egui::Sense::click());
                ui.painter().circle(rr.center(), 6.0, t.input, egui::Stroke::new(1.0, t.text_dim));
                if comp_now == c {
                    ui.painter().circle_filled(rr.center(), 2.6, t.text_strong);
                }
                resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, comp_now == c, label));
                if resp.clicked() {
                    comp_now = c;
                }
                text(ui, egui::pos2(x + 11.0, cy), egui::Align2::LEFT_CENTER, label);
            }
            // C/M/Y/K have no radio button: their labels end at the field.
            None => text(ui, egui::pos2(x + 28.0, cy), egui::Align2::RIGHT_CENTER, label),
        }
        let fr = egui::Rect::from_min_size(egui::pos2(x + 35.0, cy - 12.0), egui::vec2(44.0, 24.0));
        if let Some(v) = picker_field(ui, d, fr, key, value, range) {
            edited = Some(match key {
                "h" => Picked::from_hsb([v, p.hsb[1], p.hsb[2]]),
                "s" => Picked::from_hsb([p.hsb[0], v / 100.0, p.hsb[2]]),
                "b" => Picked::from_hsb([p.hsb[0], p.hsb[1], v / 100.0]),
                "l" => Picked::from_lab([v, p.lab[1], p.lab[2]], p.hsb[0]),
                "la" => Picked::from_lab([p.lab[0], v, p.lab[2]], p.hsb[0]),
                "lb" => Picked::from_lab([p.lab[0], p.lab[1], v], p.hsb[0]),
                "r" => Picked::from_rgb([v / 255.0, p.rgb[1], p.rgb[2]], p.hsb[0]),
                "g" => Picked::from_rgb([p.rgb[0], v / 255.0, p.rgb[2]], p.hsb[0]),
                "bl" => Picked::from_rgb([p.rgb[0], p.rgb[1], v / 255.0], p.hsb[0]),
                _ => {
                    let mut c = cmyk;
                    c[["c", "m", "y", "k"].iter().position(|k| *k == key).unwrap_or(0)] = v;
                    let [c, m, y, k] = c.map(|x| x / 100.0);
                    Picked::from_rgb(pagenor_color::Color::Cmyk { c, m, y, k }.to_rgb(), p.hsb[0])
                }
            });
        }
        if !unit.is_empty() {
            text(ui, egui::pos2(fr.right() + 8.0, cy), egui::Align2::LEFT_CENTER, unit);
        }
    }
    if let Some(e) = edited {
        p = e;
    }
    if comp_now != comp {
        d.fields.insert("component".into(), json!(comp_now.key()));
        app.ui.color_picker_component = comp_now.key().to_string();
    }
    // The hex code, and the eyedropper's mark beside it.
    let cy = area.min.y + at::ROWS[7];
    text(ui, egui::pos2(area.min.x + 321.0, cy), egui::Align2::LEFT_CENTER, "#");
    let hr = egui::Rect::from_min_size(egui::pos2(area.min.x + 341.0, cy - 12.0), egui::vec2(70.0, 24.0));
    let id = egui::Id::new("color_picker_hex");
    let editing = ui.memory(|m| m.has_focus(id));
    let mut h = if editing { d.s("hexEdit") } else { p.hex().trim_start_matches('#').to_string() };
    let hex_response = ui.put(hr, egui::TextEdit::singleline(&mut h).id(id).font(font).margin(egui::Margin::symmetric(4, 2)));
    if hex_response.lost_focus()
        && let Some(c) = pagenor_color::Color::from_hex(&h)
    {
        p = Picked::from_rgb(c.to_rgb_uncalibrated(), p.hsb[0]);
    }
    d.fields.insert("hexEdit".into(), json!(h));
    crate::icons::paint(
        ui.painter(),
        egui::Rect::from_center_size(egui::pos2(hr.right() + 16.0, cy), egui::vec2(15.0, 15.0)),
        "tool-eyedropper",
        t.icon,
    );
    if p != before {
        store_picked(d, &p);
    }
}

/// Installed-font diagnostics come from engine commands; the dialog only presents them.
fn font_discovery(app: &mut DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let count = |key: &str| d.fields.get(key).and_then(Value::as_u64).unwrap_or(0);
    ui.label(format!("{} installed families · {} faces · {} files scanned", count("families"), count("faces"), count("filesScanned")));
    ui.label(format!(
        "{} duplicate faces · {} rejected files · {} unavailable paths",
        count("duplicateFaces"),
        count("rejectedFiles"),
        count("unavailablePaths")
    ));
    if count("hostRegisteredFiles") > 0 {
        let source = d.fields.get("hostSource").and_then(Value::as_str).unwrap_or("the operating system");
        ui.label(format!("{} file locations supplied by {source}", count("hostRegisteredFiles")));
    }
    if count("nativeFaces") > 0 {
        ui.label(format!("{} faces supplied through the native font service", count("nativeFaces")));
    }
    if count("hostPathlessFaces") > 0 {
        ui.label(format!("{} registered faces have no file path", count("hostPathlessFaces")));
    }
    ui.label("Newly installed or activated fonts appear automatically after a short delay.");
    ui.add_space(8.0);
    if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Rescan Installed Fonts"))).clicked()
        && let Ok(Value::Object(report)) = app.run("font.rescan", json!({}))
    {
        d.fields = report.into();
    }
    egui::ScrollArea::vertical().id_salt("font_discovery_details").max_height(280.0).show(ui, |ui| {
        ui.strong("Font folders");
        if let Some(roots) = d.fields.get("roots").and_then(Value::as_array) {
            for path in roots {
                ui.label(path.as_str().unwrap_or(""));
            }
        }
        ui.add_space(8.0);
        ui.strong("Skipped files and duplicates");
        if let Some(issues) = d.fields.get("issues").and_then(Value::as_array) {
            if issues.is_empty() {
                ui.label("No scan issues reported.");
            }
            for issue in issues {
                ui.label(issue["path"].as_str().unwrap_or(""));
                ui.label(egui::RichText::new(issue["reason"].as_str().unwrap_or("")).color(crate::theme::Tokens::get(ui.ctx()).text_dim));
                ui.add_space(6.0);
            }
        }
        if let Some(n) = d.fields.get("issuesOmitted").and_then(Value::as_u64).filter(|n| *n > 0) {
            ui.label(format!("{n} additional records omitted (first 256 shown)."));
        }
    });
}

/// Find/Replace Font: the document's fonts (missing ones first, flagged) and a replacement.
fn find_font(app: &mut DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    // Imports can need both font repair and a fidelity warning. Keep the report
    // visible here instead of losing it when Find/Replace Font owns the modal.
    if !d.s("importWarnings").is_empty() {
        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Import Warnings"));
        egui::ScrollArea::vertical().id_salt("find_font_import_warnings").max_height(120.0).show(ui, |ui| {
            crate::rtl::label(ui, d.s("importWarnings"));
        });
        ui.separator();
    }
    // Listed once when the dialog opens (it scans every story).
    if !d.fields.contains_key("_fonts") {
        let list = app.session.execute("font.list", &json!({})).unwrap_or_default();
        d.fields.insert("_fonts".into(), list);
    }
    let fonts = d.fields.get("_fonts").and_then(Value::as_array).cloned().unwrap_or_default();
    if !fonts.iter().any(|font| font["family"] == d.s("family") && font["style"] == d.s("style"))
        && let Some(font) = fonts.first()
    {
        d.fields.insert("family".into(), font["family"].clone());
        d.fields.insert("style".into(), font["style"].clone());
    }
    if d.b("onOpen") && fonts.iter().any(|f| f["missing"] == true || f["styleMissing"] == true) {
        crate::rtl::label(
            ui,
            crate::i18n::tr(
                &app.ui.language,
                "This document uses unavailable fonts. Choose replacements, or select Done to continue with fallback fonts.",
            ),
        );
    }
    if !d.s("error").is_empty() {
        crate::rtl::label(ui, d.s("error"));
    }
    let missing = fonts.iter().filter(|f| f["missing"] == true || f["styleMissing"] == true).count();
    crate::rtl::label(
        ui,
        crate::i18n::tr(&app.ui.language, "Fonts in Document: {count}    Missing: {missing}")
            .replace("{count}", &fonts.len().to_string())
            .replace("{missing}", &missing.to_string()),
    );
    egui::ScrollArea::vertical().id_salt("ff_list").max_height(180.0).show(ui, |ui| {
        for f in &fonts {
            let (fam, st) = (f["family"].as_str().unwrap_or(""), f["style"].as_str().unwrap_or(""));
            let warn = f["missing"] == true || f["styleMissing"] == true;
            let label = format!("{}{fam} {st}", if warn { "\u{26A0} " } else { "" });
            let on = d.s("family") == fam && d.s("style") == st;
            let mut text = egui::RichText::new(label);
            if warn && !on {
                text = text.color(crate::theme::Tokens::get(ui.ctx()).text_strong);
            }
            if ui.selectable_label(on, text).clicked() {
                d.fields.insert("family".into(), json!(fam));
                d.fields.insert("style".into(), json!(st));
            }
        }
    });
    let key = format!("{}\n{}", d.s("family"), d.s("style"));
    if let Some(font) = fonts.iter().find(|f| f["family"] == d.s("family") && f["style"] == d.s("style")) {
        if d.s("_fontKey") != key {
            d.fields.insert("_fontKey".into(), json!(key));
            d.fields.insert("toFamily".into(), font["replacementFamily"].clone());
            d.fields.insert("toStyle".into(), font["replacementStyle"].clone());
        }
        crate::rtl::label(
            ui,
            format!(
                "{}: {} {}",
                crate::i18n::tr(&app.ui.language, "Currently Rendered With"),
                font["resolvedFamily"].as_str().unwrap_or(""),
                font["resolvedStyle"].as_str().unwrap_or("")
            ),
        );
    }
    ui.add_space(8.0);
    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Replace With")).font(semibold(12.0)));
    let db = crate::panels::fonts(app);
    if d.s("toFamily").is_empty() {
        d.fields.insert("toFamily".into(), json!(pagenor_fonts::FALLBACK_FAMILY));
    }
    egui::Grid::new("ff_to").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Font Family:"));
        if let Some(f) = crate::panels::font_combo(app, ui, "toFamily", &d.s("toFamily"), 170.0) {
            let style = crate::panels::pick_style(app, &f);
            d.fields.insert("toFamily".into(), json!(f.family));
            d.fields.insert("toStyle".into(), json!(style));
        }
        ui.end_row();
        let styles = db.styles(&d.s("toFamily"));
        if !styles.iter().any(|style| style == &d.s("toStyle")) {
            let preferred = d.s("style");
            let style = styles
                .iter()
                .find(|s| s.eq_ignore_ascii_case(&preferred))
                .or_else(|| styles.iter().find(|s| s.eq_ignore_ascii_case("Regular")))
                .or_else(|| styles.first());
            if let Some(style) = style {
                d.fields.insert("toStyle".into(), json!(style));
            }
        }
        let st_opts: Vec<(&str, &str)> = styles.iter().map(|s| (s.as_str(), s.as_str())).collect();
        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Font Style:"));
        combo(ui, d, "toStyle", &st_opts);
        ui.end_row();
    });
    ui.label(crate::rtl::widget(
        ui,
        egui::RichText::new(crate::i18n::tr(
            &app.ui.language,
            "Replace All updates this font throughout text and styles. Done keeps remaining fallback fonts.",
        ))
        .color(crate::theme::Tokens::get(ui.ctx()).text_dim)
        .size(11.0),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command_app(id: &str, fields: Value) -> DesignApp {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.ui.dialog = Some(Dialog::new(&format!("cmd:{id}"), fields));
        app
    }

    #[test]
    fn preferences_ok_saves_a_story_editor_size_that_loads_back() {
        // `ui.dialog.set` takes any value; a size that isn't finite is saved as `null`.
        let sizes = [(json!("nan"), 20.0), (json!("inf"), 20.0), (json!(null), 20.0), (json!(1e39), 36.0), (json!(3), 8.0), (json!(11), 11.0)];
        for (size, want) in sizes {
            let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
            app.run("file.new", json!({})).unwrap();
            app.ui.story_editor_size = 20.0;
            app.run("app.preferences", json!({})).unwrap();
            app.ui.dialog.as_mut().unwrap().fields.insert("storyEditorSize".into(), size);
            confirm(&mut app).unwrap();
            let saved = serde_json::to_vec(&app.ui).unwrap();
            assert_eq!(crate::UiState::from_preferences_json(&saved).unwrap().story_editor_size, want);
        }
    }

    #[test]
    fn generic_new_document_preserves_typed_values_and_text_entry() {
        for pages in [json!(2), json!(" 2 ")] {
            let mut app = command_app(
                "file.new",
                json!({
                    "preset": "A4", "pages": pages, "facingPages": false, "gutter": 0,
                    "margins": {"top": 10, "bottom": 20, "inside": 30, "outside": 40},
                    "title": "  ", "status": "internal", "primaryTextFrame": true
                }),
            );
            confirm(&mut app).unwrap();
            let doc = &app.session.active().unwrap().doc;
            assert_eq!(doc.page_count(), 2);
            assert!(!doc.settings.facing_pages);
            assert!(doc.title.starts_with("Untitled-"));
            for page in doc.spreads.iter().flat_map(|s| &s.pages) {
                assert!((page.width - 595.2755905511812).abs() < 0.01);
                assert!((page.height - 841.8897637795277).abs() < 0.01);
                assert_eq!(page.columns.gutter, 0.0);
                assert_eq!(page.margins.top, 10.0);
                assert_eq!(page.margins.outside, 40.0);
            }
            assert!(doc.spreads.iter().all(|s| s.items.is_empty()), "undocumented fields stay excluded");
            assert!(app.ui.dialog.is_none());
        }
    }

    #[test]
    fn numbering_commands_document_their_fields() {
        let names = |id: &str| command_fields(pagenor_engine::find_command(id).unwrap().params).into_iter().map(|f| f.key).collect::<Vec<_>>();
        assert_eq!(names("layout.section"), ["page", "startNumber", "style", "prefix", "includePrefix", "marker", "remove"]);
        assert_eq!(names("layout.chapterNumbering"), ["style", "start", "source"]);
    }

    #[test]
    fn move_pages_dialog_moves_the_displayed_last_page_and_undo_restores_it() {
        for (from, to, source, destination) in
            [(json!(" 19 "), json!("1"), 18, 0), (json!(19), json!(1), 18, 0), (json!("1"), json!("19"), 0, 18), (json!(1), json!(19), 0, 18)]
        {
            let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
            app.run("file.new", json!({"pages": 19})).unwrap();
            let doc = &app.session.doc().unwrap().doc;
            let pages: Vec<_> = doc.spreads.iter().flat_map(|sp| sp.pages.iter().map(|p| p.id)).collect();
            let (si, pi) = doc.page_loc(source).unwrap();
            let x = doc.spreads[si].pages[pi].x;
            let frame = app
                .run(
                    "frame.create",
                    json!({"spread": si, "rect": [x + 36.0, 36.0, x + 236.0, 136.0], "content": "text", "text": "Last page", "caret": false}),
                )
                .unwrap();
            let id = pagenor_doc::ItemId(frame["id"].as_u64().unwrap());
            let story = pagenor_doc::StoryId(frame["story"].as_u64().unwrap());
            let before = app.session.doc().unwrap().history.undo.len();
            app.ui.dialog = Some(Dialog::new("cmd:layout.pages.move", json!({"from": from, "to": to})));
            confirm(&mut app).unwrap();
            let doc = &app.session.doc().unwrap().doc;
            assert_eq!(doc.page_count(), 19);
            let mut expected = pages.clone();
            let moved = expected.remove(source);
            expected.insert(destination, moved);
            assert_eq!(doc.spreads.iter().flat_map(|sp| sp.pages.iter().map(|p| p.id)).collect::<Vec<_>>(), expected);
            assert_eq!(doc.page_of_item(id), Some(destination));
            assert_eq!(doc.story(story).unwrap().text, "Last page");
            let (si, pi) = doc.page_loc(destination).unwrap();
            assert!((doc.item(id).unwrap().bounds().x0 - doc.spreads[si].pages[pi].x - 36.0).abs() < 1e-9);
            assert_eq!(app.session.doc().unwrap().history.undo.len(), before + 1);
            assert!(app.ui.dialog.is_none());
            let serialized = app.run("file.serialize", json!({})).unwrap();
            let mut reopened = pagenor_engine::Session::new();
            reopened.execute("file.openBytes", &json!({"name": "moved.pgnr", "base64": serialized["base64"]})).unwrap();
            let doc = &reopened.doc().unwrap().doc;
            assert_eq!(doc.spreads.iter().flat_map(|sp| sp.pages.iter().map(|p| p.id)).collect::<Vec<_>>(), expected);
            assert_eq!(doc.page_of_item(id), Some(destination));
            assert_eq!(doc.story(story).unwrap().text, "Last page");
            app.run("edit.undo", json!({})).unwrap();
            let doc = &app.session.doc().unwrap().doc;
            assert_eq!(doc.spreads.iter().flat_map(|sp| sp.pages.iter().map(|p| p.id)).collect::<Vec<_>>(), pages);
            assert_eq!(doc.page_of_item(id), Some(source));
            assert_eq!(doc.story(story).unwrap().text, "Last page");
            // Direct engine/control callers keep their existing zero-based API.
            app.run("layout.pages.move", json!({"from": source, "to": destination})).unwrap();
            assert_eq!(app.session.doc().unwrap().doc.page_of_item(id), Some(destination));
        }
    }

    #[test]
    fn move_pages_dialog_shows_the_page_range_and_moves_after_keyboard_entry() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"pages": 19})).unwrap();
        let last = app.session.doc().unwrap().doc.page(18).unwrap().id;
        crate::menus::activate(&mut app, "layout.pages.move", &Value::Null);
        use super::scrolling_dialog_tests::{click_dialog, dialog_context, dialog_frame, visible_label};
        let ctx = dialog_context("en");
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        for _ in 0..3 {
            dialog_frame(&mut app, &ctx, screen, vec![]);
        }
        let labels = dialog_frame(&mut app, &ctx, screen, vec![]);
        let hints: Vec<_> = labels.iter().filter(|(s, _, _)| s == "Page (1–19):").map(|(_, r, _)| *r).collect();
        assert_eq!(hints.len(), 2, "both fields show the one-based page range: {labels:?}");
        for ((field, text), rect) in [("from", "19"), ("to", "1")].into_iter().zip(hints) {
            click_dialog(&mut app, &ctx, screen, rect.center());
            dialog_frame(&mut app, &ctx, screen, vec![egui::Event::Text(text.into())]);
            assert_eq!(app.ui.dialog.as_ref().unwrap().s(field), text);
        }
        let labels = dialog_frame(&mut app, &ctx, screen, vec![]);
        click_dialog(&mut app, &ctx, screen, visible_label(&labels, screen, "OK").center());
        assert!(app.ui.dialog.is_none());
        assert_eq!(app.session.doc().unwrap().doc.page(0).unwrap().id, last);
    }

    #[test]
    fn move_pages_dialog_rejects_invalid_positions_without_changing_the_document() {
        for invalid in [json!(0), json!(20), json!(-1), json!(1.5), json!(true), Value::Null, json!(""), json!("abc"), json!("18446744073709551616")]
        {
            for field in ["from", "to"] {
                let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
                app.run("file.new", json!({"pages": 19})).unwrap();
                let before = serde_json::to_value(&app.session.doc().unwrap().doc).unwrap();
                let undo = app.session.doc().unwrap().history.undo.len();
                let mut fields = json!({"from": 19, "to": 1});
                fields[field] = invalid.clone();
                app.ui.dialog = Some(Dialog::new("cmd:layout.pages.move", fields.clone()));
                assert!(confirm(&mut app).is_err(), "{field}: {invalid}");
                assert_eq!(serde_json::to_value(&app.session.doc().unwrap().doc).unwrap(), before, "{field}: {invalid}");
                assert_eq!(app.session.doc().unwrap().history.undo.len(), undo);
                let dialog = app.ui.dialog.as_ref().unwrap();
                assert_eq!(dialog.fields[field], fields[field]);
                assert!(!dialog.fields["status"].as_str().unwrap().is_empty());
            }
        }
    }

    #[test]
    fn generic_command_preserves_array_geometry() {
        let mut app = command_app("file.new", json!({}));
        confirm(&mut app).unwrap();
        app.ui.dialog = Some(Dialog::new("cmd:frame.create", json!({"rect": [10, 20, 110, 220]})));
        confirm(&mut app).unwrap();
        let doc = &app.session.active().unwrap().doc;
        let item = doc.spreads.iter().flat_map(|s| &s.items).next().unwrap();
        assert_eq!(item.bounds(), pagenor_geom::Rect::new(10.0, 20.0, 110.0, 220.0));
    }

    #[test]
    fn generic_explicit_null_uses_the_commands_existing_semantics() {
        // file.new accepts null width by using the selected preset's width.
        for width in [Value::Null, json!("null")] {
            let mut app = command_app("file.new", json!({"preset": "A4", "width": width, "title": "  Sample layout  "}));
            confirm(&mut app).unwrap();
            let doc = &app.session.active().unwrap().doc;
            assert_eq!(doc.title, "Sample layout");
            assert!((doc.settings.page_width - 595.2755905511812).abs() < 0.01);
        }
    }

    #[test]
    fn generic_invalid_number_retains_dialog_without_creating_document() {
        let mut app = command_app("file.new", json!({"width": 0}));
        assert!(confirm(&mut app).is_err());
        assert!(app.session.active().is_none());
        let dialog = app.ui.dialog.as_ref().unwrap();
        assert_eq!(dialog.fields["width"], 0);
        assert!(dialog.fields["status"].as_str().unwrap().contains("page size out of range"));
    }

    #[test]
    fn text_frame_options_change_only_what_was_edited() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let r = app.run("frame.create", json!({"rect": [36, 36, 336, 236], "content": "text", "text": "Hello"})).unwrap();
        let id = pagenor_doc::ItemId(r["id"].as_u64().unwrap());
        app.run("object.textFrameOptions", json!({"ids": [id.0], "columns": 2, "inset": [1, 2, 3, 4]})).unwrap();
        let opts = |app: &DesignApp| app.session.doc().unwrap().doc.item(id).unwrap().text_frame().unwrap().options.clone();
        let before = opts(&app);
        let open = |app: &mut DesignApp, fields: &[(&str, Value)]| {
            app.ui.dialog = Some(Dialog::new("textFrameOptions", json!({})));
            let mut d = app.ui.dialog.take().unwrap();
            seed_text_frame_options(app, &mut d);
            for (k, v) in fields {
                d.fields.insert((*k).into(), v.clone());
            }
            app.ui.dialog = Some(d);
            confirm(app)
        };
        // OK without edits changes nothing (no undo step either).
        assert_eq!(open(&mut app, &[]).unwrap(), Value::Null);
        assert_eq!(opts(&app), before);
        // The rule's weight is in points; unequal insets the user didn't touch stay.
        open(&mut app, &[("columnRule", json!(true)), ("columnRuleWeight", json!("6"))]).unwrap();
        let o = opts(&app);
        assert!(o.column_rule && o.column_rule_weight == 6.0, "{o:?}");
        assert_eq!((o.inset, o.columns, o.gutter), (before.inset, before.columns, before.gutter));
        // One of the rule's insets edited: the other rule settings stay.
        open(&mut app, &[("columnRuleBottomInset", json!("0p9")), ("columnRuleTint", json!("40"))]).unwrap();
        let o = opts(&app);
        assert_eq!((o.column_rule_bottom_inset, o.column_rule_top_inset, o.column_rule_offset, o.column_rule_weight), (9.0, 0.0, 0.0, 6.0));
        assert!((o.column_rule_tint - 0.4).abs() < 1e-6 && o.column_rule);
        // One inset side edited: the others keep their values.
        open(&mut app, &[("insetLeft", json!("1p0"))]).unwrap();
        assert_eq!(opts(&app).inset, [1.0, 12.0, 3.0, 4.0]);
        // An unknown swatch is an error and the dialog stays open.
        let e = open(&mut app, &[("columnRuleColor", json!("Mauve"))]).unwrap_err();
        assert!(e.contains("Mauve") && app.ui.dialog.is_some(), "{e}");
        assert_eq!(opts(&app).column_rule_color, pagenor_color::swatch::BLACK);
        // Each OK is one undo step.
        for _ in 0..3 {
            app.run("edit.undo", json!({})).unwrap();
        }
        assert_eq!(opts(&app), before);
    }

    #[test]
    fn parses_command_params() {
        let f = command_fields("{name, type: custom|lastPageNumber|chapterNumber, text?, rule?: {on, weight}, flag?: bool} — creates");
        let keys: Vec<&str> = f.iter().map(|f| f.key.as_str()).collect();
        assert_eq!(keys, ["name", "type", "text", "rule", "flag"]);
        assert_eq!(f[1].choices, ["custom", "lastPageNumber", "chapterNumber"]);
        assert!(!f[0].optional && f[2].optional);
        assert!(f[4].boolean);
        assert!(command_fields("{}").is_empty());
        assert!(command_fields("no params").is_empty());
        // A parenthetical after the key describes the value.
        let f = command_fields("{angle (degrees, CCW), ids?}");
        let keys: Vec<&str> = f.iter().map(|f| f.key.as_str()).collect();
        assert_eq!(keys, ["angle", "ids"]);
        assert!(!f[0].optional && f[1].optional);
        assert_eq!(f[0].hint, "degrees, CCW");
        let f = command_fields("{scaleX? (%), ref?: 0..8, ids?: parent items (default: all)}");
        let keys: Vec<&str> = f.iter().map(|f| f.key.as_str()).collect();
        assert_eq!(keys, ["scaleX", "ref", "ids"]);
        assert!(f.iter().all(|f| f.optional));
        assert_eq!(f[0].hint, "%");
        assert_eq!(f[2].hint, "parent items (default: all)");
        // Every command with a "…" label parses without panicking.
        for c in pagenor_engine::command_specs() {
            let _ = command_fields(c.params);
        }
    }

    use pagenor_doc::{CharAttrs, CharacterStyle};

    /// A document with character styles Base (bold) and Emphasis (italic) on the first two letters.
    fn styled_app() -> DesignApp {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("style.character.create", json!({"name": "Base", "chars": {"fontStyle": "Bold"}})).unwrap();
        app.run("style.character.create", json!({"name": "Emphasis", "chars": {"fontStyle": "Italic"}})).unwrap();
        let r = app.run("frame.create", json!({"rect": [72, 72, 300, 200], "content": "text", "text": "Hi there"})).unwrap();
        app.run("text.select", json!({"story": r["story"], "anchor": 0, "focus": 2})).unwrap();
        app.run("style.character.apply", json!({"name": "Emphasis"})).unwrap();
        app
    }

    /// One control-channel request, as the control port or MCP would send it.
    fn ctl(app: &mut DesignApp, method: &str, params: Value) -> Value {
        let (req, _reply) = crate::control::ControlRequest::new(method, params);
        match crate::control::handle(app, &egui::Context::default(), &req) {
            crate::control::Outcome::Done(v) => v,
            crate::control::Outcome::Screenshot { .. } => Value::Null,
        }
    }

    fn char_style(app: &DesignApp, name: &str) -> Option<CharacterStyle> {
        app.session.active().and_then(|st| st.doc.styles.char_style(name).cloned())
    }

    #[test]
    fn character_style_options_set_exactly_the_edited_attributes() {
        let mut app = styled_app();
        assert_eq!(ctl(&mut app, "ui.dialog.open", json!({"id": "characterStyleOptions", "fields": {"name": "Emphasis"}}))["ok"], true);
        ctl(&mut app, "ui.dialog.set", json!({"field": "c.size", "value": 14}));
        ctl(&mut app, "ui.dialog.set", json!({"field": "c.fill", "value": "[Paper]"}));
        ctl(&mut app, "ui.dialog.set", json!({"field": "basedOn", "value": "Base"}));
        assert_eq!(ctl(&mut app, "ui.dialog.confirm", json!({}))["ok"], true);
        assert!(app.ui.dialog.is_none());
        let st = char_style(&app, "Emphasis").unwrap();
        assert_eq!(st.based_on.as_deref(), Some("Base"));
        assert_eq!(st.chars, CharAttrs { font_style: Some("Italic".into()), size: Some(14.0), fill: Some("[Paper]".into()), ..Default::default() });
    }

    #[test]
    fn character_style_options_unset_cleared_fields_and_rename_every_use() {
        let mut app = styled_app();
        ctl(&mut app, "ui.dialog.open", json!({"id": "characterStyleOptions", "fields": {"name": "Emphasis"}}));
        ctl(&mut app, "ui.dialog.set", json!({"field": "c.fontStyle", "value": null}));
        ctl(&mut app, "ui.dialog.set", json!({"field": "rename", "value": "Strong"}));
        assert_eq!(ctl(&mut app, "ui.dialog.confirm", json!({}))["ok"], true);
        assert!(char_style(&app, "Emphasis").is_none());
        assert!(char_style(&app, "Strong").unwrap().chars.is_empty());
        let st = app.session.active().unwrap();
        let story = st.doc.stories.values().next().unwrap();
        assert!(story.chars.iter().any(|r| r.format.style == "Strong"));
        // A taken name keeps the dialog open with the reason.
        ctl(&mut app, "ui.dialog.open", json!({"id": "characterStyleOptions", "fields": {"name": "Strong"}}));
        ctl(&mut app, "ui.dialog.set", json!({"field": "rename", "value": "Base"}));
        assert_eq!(ctl(&mut app, "ui.dialog.confirm", json!({}))["ok"], false);
        assert!(app.ui.dialog.as_ref().is_some_and(|d| !d.s("status").is_empty()));
        assert!(char_style(&app, "Strong").is_some());
    }

    #[test]
    fn new_character_style_opens_its_options_and_creates_the_style() {
        let mut app = styled_app();
        crate::menus::activate(&mut app, "style.character.create", &Value::Null);
        let d = app.ui.dialog.clone().unwrap();
        assert_eq!((d.id.as_str(), d.b("new"), d.s("rename").as_str()), ("characterStyleOptions", true, "Character Style 1"));
        ctl(&mut app, "ui.dialog.set", json!({"field": "c.size", "value": 9}));
        assert_eq!(ctl(&mut app, "ui.dialog.confirm", json!({}))["ok"], true);
        let st = char_style(&app, "Character Style 1").unwrap();
        assert_eq!((st.based_on, st.chars), (None, CharAttrs { size: Some(9.0), ..Default::default() }));
        crate::menus::activate(&mut app, "style.character.create", &Value::Null);
        assert_eq!(app.ui.dialog.as_ref().unwrap().s("rename"), "Character Style 2");
    }

    #[test]
    fn new_paragraph_style_opens_its_options_and_creates_the_style() {
        let mut app = styled_app();
        crate::menus::activate(&mut app, "style.paragraph.create", &Value::Null);
        let d = app.ui.dialog.clone().unwrap();
        assert_eq!((d.id.as_str(), d.b("new"), d.s("rename").as_str()), ("paragraphStyleOptions", true, "Paragraph Style 1"));
        ctl(&mut app, "ui.dialog.set", json!({"field": "c.size", "value": 20}));
        ctl(&mut app, "ui.dialog.set", json!({"field": "basedOn", "value": pagenor_doc::BASIC_PARAGRAPH}));
        assert_eq!(ctl(&mut app, "ui.dialog.confirm", json!({}))["ok"], true);
        let st = app.session.active().unwrap().doc.styles.para("Paragraph Style 1").cloned().unwrap();
        assert_eq!(st.based_on.as_deref(), Some(pagenor_doc::BASIC_PARAGRAPH));
        assert_eq!(st.chars, CharAttrs { size: Some(20.0), ..Default::default() });
    }

    #[test]
    fn style_rows_open_their_options_except_none() {
        let mut app = styled_app();
        open_style_options(&mut app, false, "Emphasis");
        let d = app.ui.dialog.take().unwrap();
        assert_eq!((d.id.as_str(), d.s("name").as_str()), ("characterStyleOptions", "Emphasis"));
        open_style_options(&mut app, false, pagenor_doc::NO_CHAR_STYLE);
        assert!(app.ui.dialog.is_none());
        open_style_options(&mut app, true, pagenor_doc::BASIC_PARAGRAPH);
        assert_eq!(app.ui.dialog.take().unwrap().id, "paragraphStyleOptions");
    }

    #[test]
    fn style_options_sections_draw() {
        let mut app = styled_app();
        let ctx = egui::Context::default();
        let frame = |app: &mut DesignApp| {
            for _ in 0..2 {
                let raw = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 900.0))),
                    max_texture_side: Some(8192),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(raw, |ui| {
                    app.logic(&ui.ctx().clone());
                    app.ui(ui);
                });
                out.textures_delta.clear();
            }
        };
        for lang in ["", "ar"] {
            app.run("app.language", json!({"lang": lang})).unwrap();
            for fields in [json!({"name": "Emphasis"}), json!({"new": true}), json!({"name": "Emphasis", "c.size": null, "c.underline": false})] {
                for section in ["general", "chars", "advanced", "color", "openType", "underline", "strikethrough"] {
                    let mut f = fields.clone();
                    f["section"] = json!(section);
                    app.ui.dialog = Some(Dialog::new("characterStyleOptions", f));
                    frame(&mut app);
                    assert!(app.ui.dialog.is_some(), "{section} stays open");
                }
            }
            for section in ["general", "chars", "color"] {
                app.ui.dialog = Some(Dialog::new("paragraphStyleOptions", json!({"new": true, "section": section})));
                frame(&mut app);
            }
        }
    }

    fn test_app() -> crate::DesignApp {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.session.execute("file.new", &json!({"pages": 1})).unwrap();
        app
    }

    #[test]
    fn paragraph_style_options_dialog_saves_edits() {
        let mut app = test_app();
        let name = app.session.execute("style.paragraph.create", &json!({"name": "Body Copy"})).unwrap()["name"].as_str().unwrap().to_string();
        app.ui.dialog = Some(Dialog::new("paragraphStyleOptions", json!({"name": name, "p.align": "center"})));
        confirm(&mut app).expect("OK saves the style edit");
        let st = app.session.active().unwrap();
        assert_eq!(st.doc.styles.para(&name).unwrap().para.align, Some(pagenor_doc::Align::Center));
    }

    #[test]
    fn delete_paragraph_style_dialog_removes_the_style_and_reassigns_text() {
        let mut app = test_app();
        let name = app.session.execute("style.paragraph.create", &json!({"name": "Caption"})).unwrap()["name"].as_str().unwrap().to_string();
        let sid = app.session.execute("frame.create", &json!({"rect": [36, 36, 300, 200], "content": "text"})).unwrap()["story"].as_u64().unwrap();
        app.session.execute("text.insert", &json!({"text": "Hello"})).unwrap();
        app.session.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 0})).unwrap();
        app.session.execute("style.paragraph.apply", &json!({"name": name})).unwrap();
        app.ui.dialog = Some(Dialog::new("deleteParagraphStyle", json!({"name": name, "replaceWith": pagenor_doc::BASIC_PARAGRAPH})));
        confirm(&mut app).expect("OK deletes the style");
        let st = app.session.active().unwrap();
        assert!(st.doc.styles.para(&name).is_none(), "style removed");
        let story = st.doc.stories.get(&pagenor_doc::StoryId(sid)).unwrap();
        assert_eq!(story.paras[0].style, pagenor_doc::BASIC_PARAGRAPH, "text reassigned to the replacement style");
    }

    #[test]
    fn delete_paragraph_style_dialog_defaults_replacement_to_basic_paragraph() {
        let mut app = test_app();
        let name = app.session.execute("style.paragraph.create", &json!({"name": "Caption"})).unwrap()["name"].as_str().unwrap().to_string();
        // No `replaceWith` set — the dialog's default field.
        app.ui.dialog = Some(Dialog::new("deleteParagraphStyle", json!({"name": name})));
        confirm(&mut app).expect("OK deletes the style with the default replacement");
        let st = app.session.active().unwrap();
        assert!(st.doc.styles.para(&name).is_none());
    }

    #[test]
    fn character_style_options_dialog_saves_edits() {
        let mut app = test_app();
        let name = app.session.execute("style.character.create", &json!({"name": "Key Term"})).unwrap()["name"].as_str().unwrap().to_string();
        app.ui.dialog = Some(Dialog::new("characterStyleOptions", json!({"name": name, "c.tracking": 20.0})));
        confirm(&mut app).expect("OK saves the style edit");
        let st = app.session.active().unwrap();
        assert_eq!(st.doc.styles.char_style(&name).unwrap().chars.tracking, Some(20.0));
    }

    #[test]
    fn delete_character_style_dialog_removes_the_style_and_reassigns_text() {
        let mut app = test_app();
        let name = app.session.execute("style.character.create", &json!({"name": "Key Term"})).unwrap()["name"].as_str().unwrap().to_string();
        let sid = app.session.execute("frame.create", &json!({"rect": [36, 36, 300, 200], "content": "text"})).unwrap()["story"].as_u64().unwrap();
        app.session.execute("text.insert", &json!({"text": "Hello"})).unwrap();
        app.session.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 5})).unwrap();
        app.session.execute("style.character.apply", &json!({"name": name})).unwrap();
        app.ui.dialog = Some(Dialog::new("deleteCharacterStyle", json!({"name": name, "replaceWith": pagenor_doc::NO_CHAR_STYLE})));
        confirm(&mut app).expect("OK deletes the style");
        let st = app.session.active().unwrap();
        assert!(st.doc.styles.char_style(&name).is_none(), "style removed");
        let story = st.doc.stories.get(&pagenor_doc::StoryId(sid)).unwrap();
        assert_eq!(story.chars[0].format.style, pagenor_doc::NO_CHAR_STYLE, "text reassigned to the replacement style");
    }

    #[test]
    fn delete_character_style_dialog_defaults_replacement_to_none() {
        let mut app = test_app();
        let name = app.session.execute("style.character.create", &json!({"name": "Key Term"})).unwrap()["name"].as_str().unwrap().to_string();
        // No `replaceWith` set — the dialog's default field.
        app.ui.dialog = Some(Dialog::new("deleteCharacterStyle", json!({"name": name})));
        confirm(&mut app).expect("OK deletes the style with the default replacement");
        let st = app.session.active().unwrap();
        assert!(st.doc.styles.char_style(&name).is_none());
    }
}

#[cfg(test)]
mod pptx_options_tests {
    use super::*;
    #[test]
    fn options_forward_page_and_font_choices_and_preserve_failed_exports() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"pages":2,"title":"Presentation"})).unwrap();
        app.run("frame.create", json!({"rect":[36,36,300,200],"content":"text","text":"Editable text"})).unwrap();
        let writes = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = writes.clone();
        app.services.write = Some(Box::new(move |path, bytes| {
            sink.lock().unwrap().push((path.to_string(), bytes.to_vec()));
            Ok(())
        }));
        app.services.pick_save = Some(Box::new(|name| Some(name.to_string())));
        app.run("app.exportPptx", json!({})).unwrap();
        let d = app.ui.dialog.as_mut().unwrap();
        assert_eq!(d.id, "exportPptx");
        assert_eq!(d.fields["embedFonts"], false);
        d.fields.insert("pages".into(), json!("0"));
        assert!(confirm(&mut app).is_err());
        assert_eq!(app.ui.dialog.as_ref().unwrap().id, "exportPptx");
        assert!(!app.ui.dialog.as_ref().unwrap().s("error").is_empty());
        assert!(writes.lock().unwrap().is_empty());
        let d = app.ui.dialog.as_mut().unwrap();
        d.fields.insert("pages".into(), json!("1"));
        d.fields.insert("lineBreaks".into(), json!("reflow"));
        d.fields.insert("rasterize".into(), json!(false));
        d.fields.insert("embedFonts".into(), json!(false));
        let r = confirm(&mut app).unwrap();
        assert_eq!(r["slides"], 1);
        let bytes = writes.lock().unwrap();
        assert_eq!(bytes.len(), 1);
        assert_eq!(bytes[0].0, "Presentation.pptx");
        assert!(bytes[0].1.starts_with(b"PK"));
        assert_eq!(app.ui.dialog.as_ref().unwrap().id, "alert");
        assert!(app.ui.dialog.as_ref().unwrap().s("message").contains("fonts are not embedded"));
        assert_eq!(app.session.active().unwrap().doc.page_count(), 2);
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod pdf_export_tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    fn app() -> DesignApp {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.session.execute("file.new", &json!({"pages":2})).unwrap();
        app
    }
    #[test]
    fn pdf_export_persistence_and_per_job_defaults() {
        let mut app = app();
        let old: crate::UiState = serde_json::from_value(json!({"language":"en"})).unwrap();
        assert_eq!(old.pdf_export, crate::PdfExportSettings::default());
        app.ui.pdf_export.marks_crop = true;
        app.ui.flattener = "medium".into();
        let parsed: crate::UiState = serde_json::from_value(serde_json::to_value(&app.ui).unwrap()).unwrap();
        assert!(parsed.pdf_export.marks_crop);
        open_pdf_export(&mut app);
        let d = app.ui.dialog.as_ref().unwrap();
        assert_eq!(d.s("flatten"), "medium");
        assert_eq!(d.s("pages"), "all");
        assert_eq!(d.fields["uid"], app.session.active().unwrap().uid);
    }
    #[test]
    fn pdf_export_cancel_and_invalid_fields_keep_options_without_writes() {
        let mut app = app();
        let writes = Arc::new(Mutex::new(0));
        let sink = writes.clone();
        app.services.write = Some(Box::new(move |_, _| {
            *sink.lock().unwrap() += 1;
            Ok(())
        }));
        app.services.pick_save = Some(Box::new(|_| None));
        open_pdf_export(&mut app);
        app.ui.dialog.as_mut().unwrap().fields.insert("marksCrop".into(), json!(true));
        assert!(confirm(&mut app).unwrap().is_null());
        assert!(app.ui.dialog.is_some());
        assert!(!app.ui.pdf_export.marks_crop);
        app.ui.dialog.as_mut().unwrap().fields.insert("marksWeight".into(), json!("NaN"));
        assert!(confirm(&mut app).is_err());
        assert!(!app.ui.dialog.as_ref().unwrap().s("error").is_empty());
        assert_eq!(*writes.lock().unwrap(), 0);
    }
    #[test]
    fn pdf_export_browser_and_desktop_use_same_options() {
        for browser in [false, true] {
            let mut app = app();
            let writes = Arc::new(Mutex::new(Vec::new()));
            let sink = writes.clone();
            if browser {
                app.services.download = Some(Box::new(move |_, bytes| sink.lock().unwrap().push(bytes.to_vec())));
            } else {
                app.services.pick_save = Some(Box::new(|_| Some("/tmp/pagenor-export-test.pdf".into())));
                app.services.write = Some(Box::new(move |_, bytes| {
                    sink.lock().unwrap().push(bytes.to_vec());
                    Ok(())
                }));
            }
            app.run("app.exportPdf", json!({})).unwrap();
            let d = app.ui.dialog.as_mut().unwrap();
            apply_pdf_preset(d, "Press Quality");
            d.fields.insert("preset".into(), json!("Press Quality"));
            d.fields.insert("pages".into(), json!("2"));
            d.fields.insert("marksWeight".into(), json!("0p1"));
            let mut r = confirm(&mut app).unwrap();
            if !browser {
                assert_eq!(r["queued"], true);
                assert_eq!(app.ui.dialog.as_ref().unwrap().id, "pdfExportProgress");
                crate::pdf_export_job::tests::finish(&mut app);
                r = app.pdf_export_job.last.clone().unwrap();
            }
            assert_eq!(r["pages"], 1);
            assert_eq!(app.ui.dialog.as_ref().unwrap().id, "alert");
            assert!(app.ui.dialog.as_ref().unwrap().s("message").contains("PDF export completed."));
            assert_eq!(app.ui.pdf_export.preset, "Press Quality");
            assert!(app.ui.pdf_export.marks_crop);
            let bytes = writes.lock().unwrap();
            assert_eq!(bytes.len(), 1);
            assert!(bytes[0].starts_with(b"%PDF"));
            open_pdf_export(&mut app);
            assert_eq!(app.ui.dialog.as_ref().unwrap().s("pages"), "all");
        }
    }
    #[test]
    fn pdf_export_failure_and_document_switch_do_not_export_or_persist() {
        let mut app = app();
        app.services.pick_save = Some(Box::new(|_| Some("/tmp/pagenor-export-test.pdf".into())));
        app.services.write = Some(Box::new(|_, _| Err("disk full".into())));
        open_pdf_export(&mut app);
        app.ui.dialog.as_mut().unwrap().fields.insert("marksCrop".into(), json!(true));
        assert_eq!(confirm(&mut app).unwrap()["queued"], true);
        crate::pdf_export_job::tests::finish(&mut app);
        assert_eq!(app.pdf_export_job.last.as_ref().unwrap()["error"], "disk full");
        assert_eq!(app.ui.dialog.as_ref().unwrap().s("error"), "disk full");
        assert!(!app.ui.pdf_export.marks_crop);
        app.session.execute("file.new", &json!({})).unwrap();
        assert!(confirm(&mut app).unwrap_err().contains("document changed"));
    }
}

#[cfg(test)]
mod paragraph_rule_tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};
    #[test]
    fn rule_controls_preserve_inherited_fields_other_rule_and_one_undo() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let above = json!({"on":true,"weight":2.5,"color":"[Black]","tint":0.75,"columnWidth":true,"offset":6.0,"leftIndent":3.0,"rightIndent":9.0});
        let below = json!({"on":true,"weight":4.0,"color":"[Paper]","columnWidth":false});
        app.run("style.paragraph.create", json!({"name":"Rules Parent","para":{"ruleAbove":above,"ruleBelow":below}})).unwrap();
        app.run("style.paragraph.create", json!({"name":"Rules Child","basedOn":"Rules Parent"})).unwrap();
        let before = app.session.active().unwrap().doc.clone();
        app.ui.dialog = Some(Dialog::new("paragraphStyleOptions", json!({"name":"Rules Child","section":"rule"})));
        let mut h = Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut DesignApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
        h.run_steps(4);
        h.get_by_label("Rule Above").click();
        h.run_steps(2);
        assert_eq!(h.state().ui.dialog.as_ref().unwrap().fields["p.ruleAbove"]["on"], false);
        h.get_by_label("Rule Above").click();
        h.run_steps(2);
        h.get_by_value("Column").click();
        h.run_steps(2);
        h.get_by_label("Text").click();
        h.run_steps(2);
        let changed = &h.state().ui.dialog.as_ref().unwrap().fields["p.ruleAbove"];
        assert_eq!(changed["weight"], 2.5);
        assert_eq!(changed["color"], "[Black]");
        assert_eq!(changed["offset"], 6.0);
        assert_eq!(changed["leftIndent"], 3.0);
        assert_eq!(changed["rightIndent"], 9.0);
        assert_eq!(changed["tint"], 0.75);
        assert_eq!(changed["columnWidth"], false);
        confirm(h.state_mut()).unwrap();
        let attrs = h.state().session.active().unwrap().doc.styles.resolve_para_style("Rules Child").0;
        assert!(!attrs.rule_above.column_width);
        assert_eq!(attrs.rule_below.weight, 4.0);
        h.state_mut().run("edit.undo", json!({})).unwrap();
        assert_eq!(h.state().session.active().unwrap().doc, before);
    }
}

#[cfg(test)]
mod shortcut_recording_tests {
    use super::*;
    use egui_kittest::Harness;
    fn harness() -> Harness<'static, DesignApp> {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.ui.dialog = Some(Dialog::new("keyboardShortcuts", json!({"recording":"view.guides","query":"guides"})));
        let mut h = Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut DesignApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
        h.run_steps(4);
        h
    }
    fn key(h: &mut Harness<'_, DesignApp>, key: egui::Key, modifiers: egui::Modifiers, repeat: bool) {
        for pressed in [true, false] {
            h.event(egui::Event::Key { key, physical_key: None, pressed, repeat, modifiers });
        }
        h.run_steps(2);
    }
    #[test]
    fn modifier_only_and_repeat_wait_then_record_control_combination() {
        let mut h = harness();
        let modifiers = egui::Modifiers { ctrl: true, command: !cfg!(target_os = "macos"), shift: true, ..Default::default() };
        h.event(egui::Event::ModifiersChanged(modifiers));
        h.run_steps(1);
        assert_eq!(h.state().ui.dialog.as_ref().unwrap().s("recording"), "view.guides");
        // A key held before recording starts: egui derives repeat from its down state.
        h.state_mut().ui.dialog.as_mut().unwrap().fields.insert("recording".into(), json!(""));
        h.event(egui::Event::Key { key: egui::Key::Q, physical_key: None, pressed: true, repeat: false, modifiers });
        h.run_steps(1);
        h.state_mut().ui.dialog.as_mut().unwrap().fields.insert("recording".into(), json!("view.guides"));
        key(&mut h, egui::Key::Q, modifiers, true);
        assert!(!h.state().ui.shortcuts.contains_key("view.guides"));
        key(&mut h, egui::Key::K, modifiers, false);
        assert_eq!(h.state().ui.shortcuts["view.guides"], if cfg!(target_os = "macos") { "Ctrl+Shift+K" } else { "Cmd+Shift+K" });
        assert_eq!(h.state().ui.dialog.as_ref().unwrap().s("recording"), "");
    }
    #[test]
    fn escape_cancels_only_recording_and_enter_can_be_recorded() {
        let mut h = harness();
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE, false);
        assert_eq!(h.state().ui.dialog.as_ref().unwrap().s("recording"), "");
        assert!(!h.state().ui.shortcuts.contains_key("view.guides"));
        h.state_mut().ui.dialog.as_mut().unwrap().fields.insert("recording".into(), json!("view.guides"));
        key(&mut h, egui::Key::Enter, egui::Modifiers::COMMAND, false);
        assert!(h.state().ui.dialog.is_some());
        assert_eq!(h.state().ui.shortcuts["view.guides"], "Cmd+Enter");
    }
    #[test]
    fn shortcut_recorder_waits_for_the_key_after_its_modifiers() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        let mut d = Dialog::new("keyboardShortcuts", json!({"query": "", "recording": "app.palette"}));
        let ctx = egui::Context::default();
        let key = |key, modifiers| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        // Holding Ctrl reports Ctrl itself as a key press, then Ctrl+K arrives.
        for event in [key(egui::Key::ControlLeft, egui::Modifiers::COMMAND), key(egui::Key::K, egui::Modifiers::COMMAND)] {
            let input = egui::RawInput { events: vec![event], ..Default::default() };
            ctx.run_ui(input, |ui| keyboard_shortcuts(&mut app, ui, &mut d)).textures_delta.clear();
        }
        assert_eq!(crate::menus::shortcut_of(&app, "app.palette").as_deref(), Some("Cmd+K"));
        assert_eq!(d.s("recording"), "", "recording ends with the recorded shortcut");
    }
}

#[cfg(test)]
mod paragraph_rules_dialog_tests {
    use super::*;
    #[test]
    fn justification_refuses_edits_after_the_selection_changes() {
        let (mut app, story) = two_paragraphs();
        app.run("app.justificationDialog", json!({})).unwrap();
        app.ui.dialog.as_mut().unwrap().fields.insert("wordSpaceDesired".into(), json!(1.1));
        app.run("text.select", json!({"story": story, "anchor": 4, "focus": 4})).unwrap();
        let before = undo_steps(&app);
        assert!(confirm(&mut app).unwrap_err().contains("selection changed"));
        assert_eq!(undo_steps(&app), before);
        assert_eq!(para_attr(&mut app, &story, 4, "wordSpaceDesired"), 1.0);
    }

    /// A frame with two paragraphs of [Basic Paragraph]; the first has a local Word Spacing minimum.
    fn two_paragraphs() -> (DesignApp, Value) {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let r = app.run("frame.create", json!({"rect": [72, 72, 300, 400], "content": "text", "text": "One\nTwo"})).unwrap();
        app.run("text.select", json!({"story": r["story"], "anchor": 0, "focus": 0})).unwrap();
        app.run("type.para", json!({"attrs": {"wordSpaceMin": 0.7}})).unwrap();
        (app, r["story"].clone())
    }

    /// The resolved paragraph attribute `key` of the paragraph at byte `at`.
    fn para_attr(app: &mut DesignApp, story: &Value, at: usize, key: &str) -> Value {
        app.run("text.select", json!({"story": story, "anchor": at, "focus": at})).unwrap();
        app.run("type.selectionAttrs", json!({})).unwrap()["para"][key].clone()
    }

    #[test]
    fn justification_dialog_applies_to_a_local_paragraph_and_cancel_changes_nothing() {
        let (mut app, story) = two_paragraphs();
        let ctx = egui::Context::default();
        assert!(crate::menus::menu_enabled(&app, "app.justificationDialog"));
        app.run("app.justificationDialog", json!({})).unwrap();
        draw(&mut app, &ctx);
        let d = app.ui.dialog.clone().unwrap();
        assert_eq!(d.id, "justification");
        assert_eq!(d.fields["current"]["wordSpaceMin"], 0.7);
        assert_eq!(d.fields["current"]["wordSpaceDesired"], 1.0);
        app.ui.dialog.as_mut().unwrap().fields.insert("wordSpaceDesired".into(), json!(1.1));
        draw(&mut app, &ctx);
        let before = undo_steps(&app);
        confirm(&mut app).unwrap();
        assert_eq!(undo_steps(&app), before + 1, "one undo step");
        assert_eq!(para_attr(&mut app, &story, 0, "wordSpaceDesired"), 1.1);
        assert_eq!(para_attr(&mut app, &story, 0, "wordSpaceMin"), 0.7, "unedited fields stay");
        assert_eq!(para_attr(&mut app, &story, 4, "wordSpaceDesired"), 1.0, "only the selected paragraph");
        let style = app.session.doc().unwrap().doc.styles.resolve_para_style(pagenor_doc::story::BASIC_PARAGRAPH).0.word_space_desired;
        assert_eq!(style, 1.0, "the paragraph style keeps its value");

        // Cancel (Escape) leaves the paragraph alone.
        app.run("text.select", json!({"story": story, "anchor": 0, "focus": 0})).unwrap();
        app.run("app.justificationDialog", json!({})).unwrap();
        app.ui.dialog.as_mut().unwrap().fields.insert("wordSpaceDesired".into(), json!(1.2));
        let before = undo_steps(&app);
        let escape = egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))),
            events: vec![escape],
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        });
        out.textures_delta.clear();
        assert!(app.ui.dialog.is_none(), "cancelled");
        assert_eq!(undo_steps(&app), before);
        assert_eq!(para_attr(&mut app, &story, 0, "wordSpaceDesired"), 1.1);

        app.run("edit.deselectAll", json!({})).unwrap();
        assert!(!crate::menus::menu_enabled(&app, "app.justificationDialog"), "nothing to justify");
        assert!(app.run("app.justificationDialog", json!({})).is_err());
    }

    #[test]
    fn justification_dialog_leaves_mixed_fields_alone_and_refuses_bad_values() {
        let (mut app, story) = two_paragraphs();
        let ctx = egui::Context::default();
        app.run("text.select", json!({"story": story, "anchor": 0, "focus": 7})).unwrap();
        app.run("app.justificationDialog", json!({})).unwrap();
        draw(&mut app, &ctx);
        let d = app.ui.dialog.clone().unwrap();
        assert_eq!(d.fields["current"]["wordSpaceMin"], Value::Null, "mixed shows empty");
        assert_eq!(d.fields["current"]["wordSpaceMax"], 1.33);

        // Out of range, and minimum above desired: an error, the dialog stays open, nothing changes.
        let before = undo_steps(&app);
        for (key, v) in [("wordSpaceMax", 20.0), ("glyphScaleMin", 0.2), ("letterSpaceDesired", f64::NAN)] {
            app.ui.dialog = Some(d.clone());
            app.ui.dialog.as_mut().unwrap().fields.insert(key.into(), json!(v));
            assert!(confirm(&mut app).is_err(), "{key} = {v}");
            assert!(app.ui.dialog.as_ref().is_some_and(|d| d.fields.contains_key("justifyError")), "{key}: the dialog shows why");
        }
        app.ui.dialog = Some(d.clone());
        app.ui.dialog.as_mut().unwrap().fields.insert("letterSpaceMin".into(), json!(0.1));
        assert!(confirm(&mut app).is_err(), "letter spacing minimum above desired");
        draw(&mut app, &ctx);
        assert_eq!(undo_steps(&app), before);

        app.ui.dialog = Some(d);
        app.ui.dialog.as_mut().unwrap().fields.insert("wordSpaceMax".into(), json!(1.5));
        confirm(&mut app).unwrap();
        assert_eq!(undo_steps(&app), before + 1);
        for (at, min) in [(0, 0.7), (4, 0.8)] {
            assert_eq!(para_attr(&mut app, &story, at, "wordSpaceMax"), 1.5);
            assert_eq!(para_attr(&mut app, &story, at, "wordSpaceMin"), min, "each paragraph keeps its own minimum");
        }
    }

    fn draw(app: &mut DesignApp, ctx: &egui::Context) {
        let input =
            egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        });
        out.textures_delta.clear();
    }

    /// A paragraph styled "Ruled Child", whose Rule Below comes from its parent "Ruled".
    pub(super) fn ruled_paragraph() -> (DesignApp, Value) {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let rule = json!({"on": true, "weight": 3.0, "color": "[Black]", "tint": 0.5, "columnWidth": false, "offset": 4.0, "leftIndent": 6.0, "rightIndent": 2.0});
        app.run("style.paragraph.create", json!({"name": "Ruled", "para": {"ruleBelow": rule}})).unwrap();
        app.run("style.paragraph.create", json!({"name": "Ruled Child", "basedOn": "Ruled"})).unwrap();
        let r = app.run("frame.create", json!({"rect": [72, 72, 300, 400], "content": "text", "text": "One"})).unwrap();
        app.run("text.select", json!({"story": r["story"], "anchor": 0, "focus": 0})).unwrap();
        app.run("style.paragraph.apply", json!({"name": "Ruled Child"})).unwrap();
        (app, rule)
    }

    fn undo_steps(app: &DesignApp) -> usize {
        app.session.doc().map_or(0, |st| st.history.undo.len())
    }

    #[test]
    fn paragraph_rules_dialog_shows_the_rule_and_applies_one_field() {
        let (mut app, rule) = ruled_paragraph();
        let ctx = egui::Context::default();
        app.run("app.paragraphRulesDialog", json!({"rule": "ruleBelow"})).unwrap();
        draw(&mut app, &ctx);
        let d = app.ui.dialog.clone().unwrap();
        assert_eq!(d.id, "paragraphRules");
        let current = d.fields["current"].clone();
        assert_eq!(shown_rule(&d, "", "ruleBelow", &current), rule, "the inherited rule");
        assert_eq!(shown_rule(&d, "", "ruleAbove", &current)["on"], false);
        // Pick a colour, as the Color menu does.
        app.ui.dialog.as_mut().unwrap().fields.insert("ruleBelow.color".into(), json!("[Registration]"));
        draw(&mut app, &ctx);
        let before = undo_steps(&app);
        confirm(&mut app).unwrap();
        assert_eq!(undo_steps(&app), before + 1, "one undo step");
        let mut want = rule.clone();
        want["color"] = json!("[Registration]");
        assert_eq!(app.run("type.selectionAttrs", json!({})).unwrap()["para"]["ruleBelow"], want);
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(app.run("type.selectionAttrs", json!({})).unwrap()["para"]["ruleBelow"], rule);
    }

    #[test]
    fn paragraph_rules_refuses_a_changed_document_or_selection() {
        let (mut app, _) = ruled_paragraph();
        app.run("app.paragraphRulesDialog", json!({})).unwrap();
        app.ui.dialog.as_mut().unwrap().fields.insert("ruleAbove.on".into(), json!(true));
        app.run("file.new", json!({})).unwrap();
        assert!(confirm(&mut app).unwrap_err().contains("document or text selection changed"));
        let (mut app, _) = ruled_paragraph();
        app.run("app.paragraphRulesDialog", json!({})).unwrap();
        app.ui.dialog.as_mut().unwrap().fields.insert("ruleAbove.on".into(), json!(true));
        let story = app.session.doc().unwrap().selection.text.unwrap().story;
        app.run("text.select", json!({"story":story.0,"anchor":0,"focus":1})).unwrap();
        assert!(confirm(&mut app).unwrap_err().contains("document or text selection changed"));
    }
    #[test]
    fn paragraph_style_options_tabs_section_adds_a_stop_on_its_ruler() {
        use egui_kittest::kittest::Queryable;
        let (app, _) = ruled_paragraph();
        let mut h = crate::test_window::open(app, egui::vec2(1400.0, 900.0));
        h.state_mut().app.ui.dialog = Some(Dialog::new("paragraphStyleOptions", json!({"name": "Ruled Child", "section": "tabs"})));
        // Let the expanded modal finish its sizing passes before taking pointer coordinates.
        h.run_steps(12);
        h.get_by_label("Clear All");
        // The ruler sits below the row of alignment buttons; its strip takes the click.
        h.get_by_label("Right-aligned tab").click();
        h.run_steps(2);
        let ruler = h.get_by_label("Tab ruler").rect();
        let at = egui::pos2(ruler.min.x + crate::panels::tabs::PAD + 100.0, ruler.min.y + 7.0);
        crate::test_window::click_at(&mut h, at);
        let d = h.state().app.ui.dialog.clone().unwrap();
        let tabs = d.fields.get("p.tabs").cloned().unwrap_or_default();
        assert_eq!(tabs.as_array().map(Vec::len), Some(1), "{tabs}");
        assert_eq!(tabs[0]["align"], "right");
        confirm(&mut h.state_mut().app).unwrap();
        let app = &mut h.state_mut().app;
        let style = app.session.execute("type.tabs.get", &json!({"style": "Ruled Child"})).unwrap();
        assert_eq!(style["tabs"], tabs);
        assert_eq!(app.session.execute("type.tabs.get", &json!({})).unwrap()["tabs"], tabs, "the paragraph follows its style");
    }
    fn style_section_edit(sections: &[&str], fields: Value) -> Value {
        let (mut app, _) = ruled_paragraph();
        let ctx = egui::Context::default();
        app.ui.dialog = Some(Dialog::new("paragraphStyleOptions", json!({"name": "Ruled Child"})));
        for section in sections {
            app.ui.dialog.as_mut().unwrap().fields.insert("section".into(), json!(section));
            draw(&mut app, &ctx);
        }
        for (k, v) in fields.as_object().unwrap() {
            app.ui.dialog.as_mut().unwrap().fields.insert(k.clone(), v.clone());
        }
        draw(&mut app, &ctx);
        let before = undo_steps(&app);
        confirm(&mut app).unwrap();
        assert_eq!(undo_steps(&app), before + 1, "one undo step");
        let style = app.session.doc().unwrap().doc.styles.para("Ruled Child").cloned().unwrap();
        let own = serde_json::to_value(&style.para).unwrap();
        for (k, v) in fields.as_object().unwrap() {
            assert_eq!(own[k.trim_start_matches("p.")], *v, "the style sets {k}");
        }
        app.run("type.selectionAttrs", json!({})).unwrap()["para"].clone()
    }

    #[test]
    fn paragraph_style_options_keep_and_border_sections_reach_the_styled_paragraph() {
        let para = style_section_edit(
            &["keep", "border"],
            json!({"p.keepWithNext": 2, "p.keepWithPrevious": true, "p.keepLinesTogether": true, "p.keepAllLines": false, "p.keepFirst": 3,
            "p.startParagraph": "nextPage", "p.borderOn": true, "p.borderWeights": [2.0, 0.0, 2.0, 0.0]}),
        );
        assert_eq!(para["keepWithNext"], 2);
        assert_eq!(para["keepWithPrevious"], true);
        assert_eq!(para["keepLinesTogether"], true);
        assert_eq!(para["keepAllLines"], false);
        assert_eq!(para["keepFirst"], 3);
        assert_eq!(para["startParagraph"], "nextPage");
        assert_eq!(para["borderOn"], true);
        assert_eq!(para["borderWeights"], json!([2.0, 0.0, 2.0, 0.0]));
        // Fields not edited keep the resolved value.
        assert_eq!(para["keepLast"], 2);
        assert_eq!(para["ruleBelow"]["weight"], 3.0);
    }

    #[test]
    fn paragraph_style_options_bullets_and_span_sections_reach_the_styled_paragraph() {
        let para = style_section_edit(
            &["bullets", "span"],
            json!({"p.listType": "numbers", "p.numberStyle": "upperRoman", "p.numberExpression": "^#)^t", "p.startAt": 3,
                "p.spanColumns": {"kind": "split", "columns": 3}}),
        );
        assert_eq!(para["listType"], "numbers");
        assert_eq!(para["numberStyle"], "upperRoman");
        assert_eq!(para["numberExpression"], "^#)^t");
        assert_eq!(para["startAt"], 3);
        assert_eq!(para["spanColumns"], json!({"kind": "split", "columns": 3}));
        let props: pagenor_doc::ParaProps = serde_json::from_value(para).unwrap();
        assert_eq!(props.number_label(3), "III)\t");
    }
}

#[cfg(test)]
mod scrolling_dialog_tests {
    use super::*;
    /// #323: the hex field's text is kept in the dialog, so a code typed one
    /// keystroke per frame (each followed by an idle frame) is not wiped.
    /// Typed as a user copies it: `#` prefix, uppercase — `from_hex` takes both.
    #[test]
    fn typing_hex_one_keystroke_at_a_time_survives_frames() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.ui.dialog = Some(Dialog::new("colorPicker", json!({"target": "fill", "hex": "#ffffff"})));
        let ctx = dialog_context("en");
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 500.0));
        for _ in 0..3 {
            dialog_frame(&mut app, &ctx, screen, vec![]);
        }
        let labels = dialog_frame(&mut app, &ctx, screen, vec![]);
        click_dialog(&mut app, &ctx, screen, visible_label(&labels, screen, "ffffff").center());
        dialog_frame(
            &mut app,
            &ctx,
            screen,
            vec![egui::Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers { ctrl: true, command: true, ..Default::default() },
            }],
        );
        for ch in ["#", "C", "0", "F", "F", "E", "E"] {
            dialog_frame(&mut app, &ctx, screen, vec![egui::Event::Text(ch.into())]);
            // An idle frame between keystrokes: the half-typed text must survive it.
            dialog_frame(&mut app, &ctx, screen, vec![]);
        }
        let d = app.ui.dialog.as_ref().unwrap();
        assert_eq!(d.s("hexEdit"), "#C0FFEE", "the half-typed hex text survives idle frames");
        assert_eq!(d.s("hex"), "#ffffff", "typing does not commit a partial shorthand colour");
        let labels = dialog_frame(&mut app, &ctx, screen, vec![]);
        click_dialog(&mut app, &ctx, screen, visible_label(&labels, screen, "#").center());
        assert_eq!(app.ui.dialog.as_ref().unwrap().s("hex"), "#c0ffee", "the complete colour commits on focus loss");
    }

    /// #323: a number typed into an RGB field commits (on defocus) without being reset.
    /// (Return can't be used to commit here: the dialog framework OKs on any Enter.)
    #[test]
    fn typing_an_rgb_value_commits_it() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.ui.dialog = Some(Dialog::new("colorPicker", json!({"target": "fill", "hex": "#010203"})));
        let ctx = dialog_context("en");
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 500.0));
        for _ in 0..3 {
            dialog_frame(&mut app, &ctx, screen, vec![]);
        }
        dialog_frame(&mut app, &ctx, screen, vec![]);
        // R, G and B read 1, 2 and 3 for #010203, so each field's text is unambiguous.
        click_dialog(&mut app, &ctx, screen, ctx.read_response(egui::Id::new(("color_picker_field", "r"))).unwrap().rect.center());
        let select = egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers { ctrl: true, command: true, ..Default::default() },
        };
        dialog_frame(&mut app, &ctx, screen, vec![select]);
        dialog_frame(&mut app, &ctx, screen, vec![egui::Event::Text("128".into())]);
        // DragValue commits on defocus; Return would OK the whole dialog (line ~1715),
        // so move focus away by clicking the static "#" label next to the hex field.
        let labels = dialog_frame(&mut app, &ctx, screen, vec![]);
        click_dialog(&mut app, &ctx, screen, visible_label(&labels, screen, "#").center());
        assert!(app.ui.dialog.is_some(), "the dialog stays open: no Enter was pressed");
        assert_eq!(app.ui.dialog.as_ref().unwrap().s("hex"), "#800203", "the typed RGB value commits on defocus");
    }

    #[test]
    fn cell_options_dialog_draws_and_applies_only_changed_values_to_the_chosen_edges() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect": [72, 72, 400, 400], "content": "text", "caret": true})).unwrap();
        let tid = app.run("table.insert", json!({"rows": 2, "cols": 2})).unwrap()["table"].as_u64().unwrap();
        app.run("table.select", json!({"what": "table"})).unwrap();
        app.run("app.cellOptionsDialog", json!({})).unwrap();
        let ctx = dialog_context("");
        dialog_frame(&mut app, &ctx, egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 700.0)), vec![]);
        let d = app.ui.dialog.as_mut().unwrap();
        assert_eq!(d.id, "cellOptions");
        assert_eq!(d.fields["weight"], json!(1.0));
        d.fields.insert("edges".into(), json!(["top", "bottom", "left", "right"]));
        d.fields.insert("gapColor".into(), json!("[Paper]"));
        d.fields.insert("fill".into(), json!("[Black]"));
        d.fields.insert("fillTint".into(), json!(0.2));
        confirm(&mut app).unwrap();
        let st = app.session.active().unwrap();
        let t = st.doc.stories.values().find_map(|s| s.tables.get(&tid)).unwrap();
        let gap = |r: usize, c: usize, side: usize| t.cell(r, c).unwrap().strokes[side].gap_color.clone();
        assert_eq!([gap(0, 0, 0), gap(0, 0, 1), gap(1, 1, 2), gap(1, 1, 3)], ["[Paper]"; 4].map(String::from), "outer edges");
        assert_eq!([gap(0, 0, 2), gap(0, 0, 3)], ["[None]"; 2].map(String::from), "inner edges keep theirs");
        assert!(t.cells.iter().all(|c| c.fill == "[Black]" && (c.fill_tint - 0.2).abs() < 1e-6));
        assert!(t.cells.iter().all(|c| c.strokes.iter().all(|e| e.weight == 1.0)), "unchanged values are not applied");
    }

    #[test]
    fn cell_options_edge_changes_reseed_every_stroke_field_and_survive_a_bad_seed() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect": [72, 72, 400, 400], "content": "text", "caret": true})).unwrap();
        let tid = app.run("table.insert", json!({"rows": 2, "cols": 2})).unwrap()["table"].as_u64().unwrap();
        app.run("table.select", json!({"what": "table"})).unwrap();
        app.run("table.setCell", json!({"stroke": {"weight": 3, "edges": "innerHorizontal"}})).unwrap();
        app.run("app.cellOptionsDialog", json!({})).unwrap();
        let mut d = app.ui.dialog.take().unwrap();
        d.fields.insert("seed".into(), json!(5));
        let outer = [true, true, true, true, false, false];
        cell_options_edges_changed(&mut app, &mut d, &outer);
        assert_eq!((&d.fields["weight"], &d.fields["seed"]["weight"]), (&json!(1.0), &json!(1.0)));
        // A weight typed for the outer edges, then the inner horizontal edges (3 pt) chosen
        // and 1 pt typed: 1 pt differs from what those edges show, so OK applies it.
        d.fields.insert("weight".into(), json!(5.0));
        cell_options_edges_changed(&mut app, &mut d, &[false, false, false, false, true, false]);
        assert_eq!((&d.fields["weight"], &d.fields["seed"]["weight"]), (&json!(5.0), &json!(3.0)));
        d.fields.insert("weight".into(), json!(1.0));
        app.ui.dialog = Some(d);
        confirm(&mut app).unwrap();
        let st = app.session.active().unwrap();
        let t = st.doc.stories.values().find_map(|s| s.tables.get(&tid)).unwrap();
        assert_eq!([t.cell(0, 0).unwrap().strokes[2].weight, t.cell(1, 1).unwrap().strokes[0].weight], [1.0; 2]);
    }

    pub(super) fn dialog_context(language: &str) -> egui::Context {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx, language);
        crate::theme::apply(&ctx, &crate::theme::Tokens::for_brightness(crate::theme::Brightness::default()));
        ctx
    }

    pub(super) fn dialog_frame(
        app: &mut DesignApp,
        ctx: &egui::Context,
        screen: egui::Rect,
        events: Vec<egui::Event>,
    ) -> Vec<(String, egui::Rect, egui::Rect)> {
        let time = ctx.input(|i| i.time) + 1.0 / 60.0;
        let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), time: Some(time), events, ..Default::default() }, |ui| {
            show(app, ui.ctx());
        });
        output.textures_delta.clear();
        fn collect(shape: &egui::Shape, clip: egui::Rect, labels: &mut Vec<(String, egui::Rect, egui::Rect)>) {
            match shape {
                egui::Shape::Text(t) => labels.push((t.galley.job.text.clone(), t.visual_bounding_rect(), clip)),
                egui::Shape::Vec(shapes) => {
                    for s in shapes {
                        collect(s, clip, labels);
                    }
                }
                _ => {}
            }
        }
        let mut labels = Vec::new();
        for shape in output.shapes {
            collect(&shape.shape, shape.clip_rect, &mut labels);
        }
        labels
    }

    pub(super) fn visible_label(labels: &[(String, egui::Rect, egui::Rect)], screen: egui::Rect, expected: &str) -> egui::Rect {
        let (_, rect, clip) = labels.iter().find(|(text, _, _)| text.trim() == expected).unwrap_or_else(|| panic!("{expected} is painted"));
        assert!(screen.contains_rect(*rect), "{expected} must stay on screen: {rect:?}");
        assert!(clip.contains_rect(*rect), "{expected} must not be clipped: {rect:?}, {clip:?}");
        *rect
    }

    pub(super) fn click_dialog(app: &mut DesignApp, ctx: &egui::Context, screen: egui::Rect, pos: egui::Pos2) {
        for pressed in [true, false] {
            dialog_frame(
                app,
                ctx,
                screen,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE },
                ],
            );
        }
    }

    fn scroll_dialog(app: &mut DesignApp, ctx: &egui::Context, screen: egui::Rect, pos: egui::Pos2, delta: egui::Vec2) {
        dialog_frame(
            app,
            ctx,
            screen,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta, phase: egui::TouchPhase::Move, modifiers: egui::Modifiers::NONE },
            ],
        );
        // Let smooth wheel scrolling and scrollbar visibility settle before clicking.
        for _ in 0..30 {
            dialog_frame(app, ctx, screen, vec![]);
        }
    }

    /// A three-page document in `units` with Document Setup open.
    fn document_setup_app(units: &str) -> DesignApp {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"pages": 3})).unwrap();
        app.run("document.preferences", json!({"horizontalUnits": units, "verticalUnits": units})).unwrap();
        crate::menus::activate(&mut app, "layout.documentSetup", &Value::Null);
        app
    }

    fn setup_fields(app: &mut DesignApp, fields: Value) {
        let d = app.ui.dialog.as_mut().unwrap();
        for (k, v) in fields.as_object().unwrap() {
            d.fields.insert(k.clone(), v.clone());
        }
    }

    #[test]
    fn document_setup_ok_applies_margins_bleed_and_size_in_one_step() {
        let mut app = document_setup_app("millimeters");
        let d = app.ui.dialog.as_ref().unwrap();
        assert_eq!(d.id, "documentSetup");
        assert_eq!((d.s("marginTop"), d.b("marginLinked")), ("12.7 mm".to_string(), true), "the document's margins, in its units");
        setup_fields(
            &mut app,
            json!({"marginTop": "20 mm", "marginBottom": "20 mm", "marginInside": "20 mm", "marginOutside": "20 mm", "bleedTop": "3 mm",
            "bleedBottom": "3 mm", "bleedInside": "3 mm", "bleedOutside": "3 mm", "width": "210 mm", "height": "297 mm"}),
        );
        confirm(&mut app).unwrap();
        assert!(app.ui.dialog.is_none());
        let mm = pagenor_geom::units::PT_PER_MM;
        let doc = &app.session.active().unwrap().doc;
        assert!((doc.settings.page_width - 210.0 * mm).abs() < 1e-6 && (doc.settings.bleed[2] - 3.0 * mm).abs() < 1e-6);
        assert!(doc.spreads.iter().flat_map(|s| &s.pages).all(|p| (p.margins.top - 20.0 * mm).abs() < 1e-6), "every page");
        app.run("edit.undo", json!({})).unwrap();
        let doc = &app.session.active().unwrap().doc;
        assert!((doc.settings.page_width - 612.0).abs() < 1e-6 && doc.settings.bleed[0] == 0.0, "one undo step");
    }

    #[test]
    fn document_setup_reads_a_bare_number_in_the_documents_units() {
        let mut app = document_setup_app("millimeters");
        setup_fields(&mut app, json!({"bleedTop": "5", "bleedBottom": "5", "bleedInside": "5", "bleedOutside": "5", "width": "210"}));
        confirm(&mut app).unwrap();
        let mm = pagenor_geom::units::PT_PER_MM;
        let settings = &app.session.active().unwrap().doc.settings;
        assert!(settings.bleed.iter().all(|b| (b - 5.0 * mm).abs() < 1e-6), "5 mm, not 5 picas: {:?}", settings.bleed);
        assert!((settings.page_width - 210.0 * mm).abs() < 1e-6, "{}", settings.page_width);
    }

    #[test]
    fn document_setup_keeps_each_pages_margins_unless_they_are_edited() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"pages": 3, "margins": 36})).unwrap();
        app.run("layout.marginsAndColumns", json!({"pages": [1], "margins": 90})).unwrap();
        let margins =
            |app: &DesignApp| app.session.active().unwrap().doc.spreads.iter().flat_map(|s| &s.pages).map(|p| p.margins.top).collect::<Vec<_>>();
        // Only the page count changes: every page keeps its own margins.
        crate::menus::activate(&mut app, "layout.documentSetup", &Value::Null);
        setup_fields(&mut app, json!({"pages": "4"}));
        confirm(&mut app).unwrap();
        assert_eq!(margins(&app), [36.0, 90.0, 36.0, 36.0]);
        // Edited margins go to every page.
        crate::menus::activate(&mut app, "layout.documentSetup", &Value::Null);
        setup_fields(&mut app, json!({"marginTop": "1p0"}));
        confirm(&mut app).unwrap();
        assert_eq!(margins(&app), [12.0; 4]);
    }

    #[test]
    fn document_setup_keeps_a_value_it_cannot_read_and_changes_nothing() {
        for (key, value) in [("width", "wide"), ("marginTop", "-"), ("pages", "0"), ("bleedTop", "x")] {
            let mut app = document_setup_app("points");
            setup_fields(&mut app, json!({key: value, "bleedInside": "9"}));
            assert!(confirm(&mut app).is_err(), "{key}");
            assert!(app.ui.dialog.is_some(), "{key}: the dialog stays open");
            assert_eq!(app.session.active().unwrap().doc.settings.bleed, [0.0; 4], "{key}: nothing changed");
        }
    }

    #[test]
    fn document_setup_links_edges_and_adjust_layout_applies() {
        let mut app = document_setup_app("points");
        let f = app.run("frame.create", json!({"rect": [36, 36, 576, 756], "content": "text"})).unwrap();
        crate::menus::activate(&mut app, "layout.documentSetup", &Value::Null);
        let ctx = dialog_context("en");
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1178.0, 900.0));
        for _ in 0..3 {
            dialog_frame(&mut app, &ctx, screen, vec![]);
        }
        // Typing in a linked margin sets all four.
        let labels = dialog_frame(&mut app, &ctx, screen, vec![]);
        let top = labels.iter().filter(|(t, _, _)| t == "36 pt").map(|(_, r, _)| *r).next().expect("the top margin");
        click_dialog(&mut app, &ctx, screen, top.center());
        let select_all =
            egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND };
        dialog_frame(&mut app, &ctx, screen, vec![select_all, egui::Event::Text("72 pt".into())]);
        dialog_frame(&mut app, &ctx, screen, vec![]);
        let d = app.ui.dialog.as_ref().unwrap();
        assert!(["Top", "Bottom", "Inside", "Outside"].iter().all(|e| d.s(&format!("margin{e}")) == "72 pt"), "linked: {:?}", d.fields);
        // Adjust Layout applies at once, and the frame follows the margins.
        let labels = dialog_frame(&mut app, &ctx, screen, vec![]);
        click_dialog(&mut app, &ctx, screen, visible_label(&labels, screen, "Adjust Layout").center());
        assert!(app.ui.dialog.is_none(), "applied");
        let doc = &app.session.active().unwrap().doc;
        let b = doc.item(pagenor_doc::ItemId(f["id"].as_u64().unwrap())).unwrap().bounds();
        assert!((b.y0 - 72.0).abs() < 1e-6 && doc.page(0).unwrap().margins.outside == 72.0, "{b:?}");
    }

    #[test]
    fn dialog_title_and_actions_fit_scaled_viewports() {
        for language in ["en", "ar"] {
            for size in [egui::vec2(1178.0, 814.0), egui::vec2(589.0, 407.0), egui::vec2(392.0, 271.0), egui::vec2(450.0, 280.0)] {
                for (command, title, ok, cancel) in
                    [("app.preferences", "Preferences", "OK", "Cancel"), ("app.newDocumentDialog", "New Document", "Create", "Close")]
                {
                    let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
                    app.ui.language = language.into();
                    app.run("file.new", json!({})).unwrap();
                    app.run(command, json!({})).unwrap();
                    let ctx = dialog_context(language);
                    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                    for _ in 0..3 {
                        dialog_frame(&mut app, &ctx, screen, vec![]);
                    }
                    let labels = dialog_frame(&mut app, &ctx, screen, vec![]);
                    for expected in [title, ok, cancel] {
                        visible_label(&labels, screen, crate::i18n::tr(language, expected));
                    }
                }
            }
        }
    }

    #[test]
    fn numbering_and_section_options_keep_their_actions_in_view() {
        for language in ["en", "ar"] {
            for size in [egui::vec2(1178.0, 814.0), egui::vec2(392.0, 271.0)] {
                let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
                app.ui.language = language.into();
                app.run("file.new", json!({"pages": 2})).unwrap();
                crate::menus::activate(&mut app, "layout.section", &Value::Null);
                let ctx = dialog_context(language);
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                for _ in 0..3 {
                    dialog_frame(&mut app, &ctx, screen, vec![]);
                }
                let labels = dialog_frame(&mut app, &ctx, screen, vec![]);
                let tr = |s| crate::i18n::tr(language, s);
                for expected in [tr("Numbering & Section Options…").trim_end_matches('…'), tr("OK"), tr("Cancel"), tr("Start Section")] {
                    visible_label(&labels, screen, expected);
                }
                if size.x > 1000.0 {
                    // Every option fits without scrolling, and choosing one then OK applies it.
                    visible_label(&labels, screen, &format!("{} {}", tr("Book Name:"), tr("N/A")));
                    click_dialog(&mut app, &ctx, screen, visible_label(&labels, screen, tr("Automatic Page Numbering")).center());
                    let labels = dialog_frame(&mut app, &ctx, screen, vec![]);
                    click_dialog(&mut app, &ctx, screen, visible_label(&labels, screen, tr("OK")).center());
                    assert!(app.ui.dialog.is_none(), "{language}: OK closes the dialog");
                    let doc = &app.session.active().unwrap().doc;
                    assert!(doc.sections.iter().all(|s| s.start != 0 || s.start_number.is_none()), "{language}: page 1 numbers automatically");
                }
            }
        }
    }

    #[test]
    fn preferences_sidebar_scroll_keeps_selected_options_visible() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("app.preferences", json!({})).unwrap();
        let ctx = dialog_context("en");
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(589.0, 407.0));
        for _ in 0..3 {
            dialog_frame(&mut app, &ctx, screen, vec![]);
        }
        let labels = dialog_frame(&mut app, &ctx, screen, vec![]);
        let sidebar = visible_label(&labels, screen, "General").center();
        assert!(
            !labels.iter().any(|(text, rect, clip)| text == "File Handling" && clip.contains_rect(*rect)),
            "last section starts below the sidebar"
        );
        scroll_dialog(&mut app, &ctx, screen, sidebar, egui::vec2(0.0, -600.0));
        let labels = dialog_frame(&mut app, &ctx, screen, vec![]);
        let files = visible_label(&labels, screen, "File Handling").center();
        click_dialog(&mut app, &ctx, screen, files);
        assert_eq!(app.ui.dialog.as_ref().unwrap().s("section"), "files");
        let labels = dialog_frame(&mut app, &ctx, screen, vec![]);
        for expected in ["Document Recovery Data", "Save recovery data every:", "OK", "Cancel"] {
            visible_label(&labels, screen, expected);
        }
    }

    #[test]
    fn preferences_horizontal_scroll_reaches_clipped_options() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("app.preferences", json!({})).unwrap();
        let ctx = dialog_context("en");
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(450.0, 280.0));
        for _ in 0..3 {
            dialog_frame(&mut app, &ctx, screen, vec![]);
        }
        let labels = dialog_frame(&mut app, &ctx, screen, vec![]);
        let body = visible_label(&labels, screen, "When Scaling").center();
        let option = "Absolute Numbering (instead of Section Numbering)";
        let (_, rect, clip) = labels.iter().find(|(text, _, _)| text == option).unwrap();
        assert!(rect.right() > clip.right(), "rightmost option starts horizontally clipped: {rect:?}, {clip:?}");
        scroll_dialog(&mut app, &ctx, screen, body, egui::vec2(-600.0, 0.0));
        let labels = dialog_frame(&mut app, &ctx, screen, vec![]);
        for expected in [option, "Preferences", "OK", "Cancel"] {
            visible_label(&labels, screen, expected);
        }
        click_dialog(&mut app, &ctx, screen, visible_label(&labels, screen, option).center());
        assert!(app.ui.dialog.as_ref().unwrap().b("absolutePageNumbers"));
    }

    /// Scroll the dialog body down at `at` until `text` is painted unclipped on screen.
    fn scroll_to_label(app: &mut DesignApp, ctx: &egui::Context, screen: egui::Rect, at: egui::Pos2, text: &str) -> egui::Rect {
        for _ in 0..40 {
            let labels = dialog_frame(app, ctx, screen, vec![]);
            if let Some((_, rect, _)) = labels.iter().find(|(t, r, clip)| t.trim() == text && screen.contains_rect(*r) && clip.contains_rect(*r)) {
                return *rect;
            }
            scroll_dialog(app, ctx, screen, at, egui::vec2(0.0, -60.0));
        }
        panic!("{text} never scrolled into view");
    }

    #[test]
    fn new_document_vertical_scroll_reaches_every_field_and_preset() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("app.newDocumentDialog", json!({})).unwrap();
        let ctx = dialog_context("en");
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(392.0, 271.0));
        for _ in 0..3 {
            dialog_frame(&mut app, &ctx, screen, vec![]);
        }
        let labels = dialog_frame(&mut app, &ctx, screen, vec![]);
        let body = visible_label(&labels, screen, "Width").center();
        let shown =
            |labels: &[(String, egui::Rect, egui::Rect)]| labels.iter().any(|(t, r, clip)| t == "Primary Text Frame" && clip.contains_rect(*r));
        assert!(!shown(&labels), "the details start vertically clipped");
        let ptf = scroll_to_label(&mut app, &ctx, screen, body, "Primary Text Frame");
        let labels = dialog_frame(&mut app, &ctx, screen, vec![]);
        for expected in ["New Document", "Create", "Close"] {
            visible_label(&labels, screen, expected);
        }
        click_dialog(&mut app, &ctx, screen, ptf.center());
        assert!(app.ui.dialog.as_ref().unwrap().b("primaryTextFrame"), "the caption toggles its checkbox");
        // Below the details: the preset tabs and cards.
        scroll_to_label(&mut app, &ctx, screen, body, "[Default]");
    }

    #[test]
    fn arabic_new_document_fields_remain_reachable_and_editable() {
        for size in [egui::vec2(392.0, 271.0), egui::vec2(450.0, 280.0), egui::vec2(1178.0, 814.0)] {
            let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
            app.ui.language = "ar".into();
            app.run("app.newDocumentDialog", json!({})).unwrap();
            let fields = [("height", "66p1"), ("gutter", "1p2"), ("marginBottom", "3p3"), ("marginOutside", "3p4")];
            for (field, value) in fields {
                app.ui.dialog.as_mut().unwrap().fields.insert(field.into(), json!(value));
            }
            let ctx = dialog_context("ar");
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            for _ in 0..3 {
                dialog_frame(&mut app, &ctx, screen, vec![]);
            }
            let height = visible_label(&dialog_frame(&mut app, &ctx, screen, vec![]), screen, "66p1");
            click_dialog(&mut app, &ctx, screen, height.center());
            dialog_frame(
                &mut app,
                &ctx,
                screen,
                vec![
                    egui::Event::Key {
                        key: egui::Key::A,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers { ctrl: true, command: true, ..Default::default() },
                    },
                    egui::Event::Text("88p8".into()),
                ],
            );
            assert_eq!(app.ui.dialog.as_ref().unwrap().s("height"), "88p8", "numeric fields accept edits");
            let caption = scroll_to_label(&mut app, &ctx, screen, height.center(), crate::i18n::tr("ar", "Primary Text Frame"));
            click_dialog(&mut app, &ctx, screen, caption.center());
            assert!(app.ui.dialog.as_ref().unwrap().b("primaryTextFrame"), "checkboxes remain clickable");
            for (_, value) in &fields[1..] {
                scroll_to_label(&mut app, &ctx, screen, height.center(), value);
            }
        }
    }

    #[test]
    fn resized_dialogs_cancel_and_reopen_without_applying_edits() {
        for (command, title, field, ok, cancel) in [
            ("app.preferences", "Preferences", "recoveryMinutes", "OK", "Cancel"),
            ("app.newDocumentDialog", "New Document", "pages", "Create", "Close"),
        ] {
            let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
            app.run(command, json!({})).unwrap();
            let original = app.ui.dialog.as_ref().unwrap().fields[field].clone();
            app.ui.dialog.as_mut().unwrap().fields.insert(field.into(), json!(42));
            let ctx = dialog_context("en");
            for size in [egui::vec2(1178.0, 814.0), egui::vec2(392.0, 271.0), egui::vec2(589.0, 407.0)] {
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                for _ in 0..3 {
                    dialog_frame(&mut app, &ctx, screen, vec![]);
                }
                let labels = dialog_frame(&mut app, &ctx, screen, vec![]);
                for expected in [title, ok, cancel] {
                    visible_label(&labels, screen, expected);
                }
            }
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(589.0, 407.0));
            let labels = dialog_frame(&mut app, &ctx, screen, vec![]);
            click_dialog(&mut app, &ctx, screen, visible_label(&labels, screen, cancel).center());
            assert!(app.ui.dialog.is_none());
            assert!(app.session.active().is_none(), "cancelling must not create a document");
            app.run(command, json!({})).unwrap();
            assert_eq!(app.ui.dialog.as_ref().unwrap().fields[field], original, "cancelled edits must not survive reopening");
            for _ in 0..3 {
                dialog_frame(&mut app, &ctx, screen, vec![]);
            }
            let labels = dialog_frame(&mut app, &ctx, screen, vec![]);
            visible_label(&labels, screen, title);
            dialog_frame(
                &mut app,
                &ctx,
                screen,
                vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }],
            );
            assert!(app.ui.dialog.is_none(), "Escape must also close the reopened dialog");
        }
    }
}

#[cfg(test)]
mod layout_units_review_tests {
    use super::*;

    fn app() -> DesignApp {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"pages": 4})).unwrap();
        app.run("document.preferences", json!({"horizontalUnits": "millimeters"})).unwrap();
        app.canvas_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0)));
        app.view_mut().unwrap().zoom = 1.0;
        app
    }

    #[test]
    fn margin_dialog_targets_visible_page_and_uses_document_units() {
        let mut app = app();
        crate::canvas::go_to_page(&mut app, 2);
        open_margins_and_columns(&mut app);
        let d = app.ui.dialog.as_mut().unwrap();
        assert_eq!(d.fields["page"], 2);
        d.fields.insert("marginTop".into(), json!("10"));
        let before = app.session.active().unwrap().doc.clone();
        confirm(&mut app).unwrap();
        let doc = &app.session.active().unwrap().doc;
        assert!((doc.page(2).unwrap().margins.top - 10.0 * 72.0 / 25.4).abs() < 1e-8);
        for i in [0, 1, 3] {
            assert_eq!(doc.page(i).unwrap().margins, before.page(i).unwrap().margins);
        }
    }

    #[test]
    fn master_margins_only_change_the_master_side_being_edited() {
        let mut app = app();
        crate::canvas::go_to_master(&mut app, 0, Some(1)).unwrap();
        open_margins_and_columns(&mut app);
        let d = app.ui.dialog.as_mut().unwrap();
        assert_eq!(d.fields["parentSide"], "right");
        d.fields.insert("marginTop".into(), json!("10"));
        let before = app.session.active().unwrap().doc.clone();
        confirm(&mut app).unwrap();
        let doc = &app.session.active().unwrap().doc;
        assert_eq!(doc.parents[0].pages[0].margins, before.parents[0].pages[0].margins);
        assert!((doc.parents[0].pages[1].margins.top - 10.0 * 72.0 / 25.4).abs() < 1e-8);
    }

    #[test]
    fn guides_capture_visible_spread_and_reject_fractional_counts_without_edits() {
        let mut app = app();
        crate::canvas::go_to_page(&mut app, 3);
        let expected = crate::canvas::current_spread_page(&app).unwrap();
        open_create_guides(&mut app);
        let d = app.ui.dialog.as_mut().unwrap();
        assert_eq!(d.fields["spread"], serde_json::to_value(expected.0).unwrap());
        assert_eq!(d.fields["page"], json!(expected.1));
        assert!((d.m("rowGutter").unwrap() - 12.0).abs() < 0.02);
        d.fields.insert("rows".into(), json!(1.5));
        let before = app.session.active().unwrap().doc.clone();
        assert!(confirm(&mut app).is_err());
        assert!(std::sync::Arc::ptr_eq(&before, &app.session.active().unwrap().doc));
        assert!(app.ui.dialog.is_some());
    }
}

#[cfg(test)]
mod layout_target_tests {
    use super::*;
    fn ctl(app: &mut DesignApp, method: &str, params: Value) -> Value {
        let (req, _reply) = crate::control::ControlRequest::new(method, params);
        match crate::control::handle(app, &egui::Context::default(), &req) {
            crate::control::Outcome::Done(v) => v,
            crate::control::Outcome::Screenshot { .. } => Value::Null,
        }
    }
    #[test]
    fn margins_dialog_reads_bare_numbers_in_the_ruler_unit() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("document.preferences", json!({"horizontalUnits": "millimeters"})).unwrap();
        crate::menus::activate(&mut app, "layout.marginsAndColumns", &Value::Null);
        for k in ["marginTop", "marginBottom", "marginInside", "marginOutside"] {
            ctl(&mut app, "ui.dialog.set", json!({"field": k, "value": "15"}));
        }
        assert_eq!(ctl(&mut app, "ui.dialog.confirm", json!({}))["ok"], true);
        let top = app.session.active().unwrap().doc.page(0).unwrap().margins.top;
        assert!((top - 15.0 * 72.0 / 25.4).abs() < 0.01, "top margin was {top} pt");
    }
    fn facing_app(pages: u64) -> DesignApp {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"pages": pages, "facingPages": true})).unwrap();
        app.canvas_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0)));
        app
    }

    fn guide_counts(app: &DesignApp) -> Vec<usize> {
        let doc = &app.session.active().unwrap().doc;
        (0..doc.page_count()).map(|abs| doc.page(abs).unwrap().guides.len()).collect()
    }

    /// Document Setup's Bleed and Slug fields show a whole value ("0.125 in"); they took the width
    /// of the captions above them and cut it to "0.12".
    #[test]
    fn document_setup_bleed_fields_fit_their_values() {
        use egui_kittest::kittest::{NodeT, Queryable};
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"bleed": 9.0})).unwrap();
        std::sync::Arc::make_mut(&mut app.session.doc_mut().unwrap().doc).settings.horizontal_units = Unit::Inches;
        open_document_setup(&mut app);
        let mut h = crate::test_window::open(app, egui::vec2(1400.0, 900.0));
        h.run_steps(4);
        let fields: Vec<egui::Rect> =
            h.get_all_by_value("0.125 in").filter(|n| n.accesskit_node().role() == egui::accesskit::Role::TextInput).map(|n| n.rect()).collect();
        assert_eq!(fields.len(), 4, "the four bleed edges");
        let font = egui::FontId::proportional(13.0);
        let text = h.ctx.fonts_mut(|f| f.layout_no_wrap("0.125 in".into(), font, egui::Color32::WHITE)).size().x;
        for r in fields {
            assert!(r.width() >= text + 8.0, "{} wide for {text}", r.width());
        }
    }

    /// The Color Picker laid out as InDesign's: a field and a slider for the component whose radio
    /// is on, the new colour over the old one, and the values in every space.
    #[test]
    fn the_color_picker_picks_on_its_field_and_slider_and_adds_a_cmyk_swatch() {
        use egui_kittest::kittest::Queryable;
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect": [72, 72, 200, 200], "shape": "rectangle"})).unwrap();
        app.ui.dialog = Some(Dialog::new("colorPicker", json!({"target": "fill", "hex": "#7c1315", "text": false})));
        let mut h = crate::test_window::open(app, egui::vec2(1400.0, 900.0));
        h.run_steps(3);
        // R at first: R up the slider, B across and G up the field.
        let _ = h.get_by_label("RGB Color Space View");
        let field = h.get_by_label("Color field").rect();
        crate::test_window::click_at(&mut h, egui::pos2(field.right() - 1.0, field.top() + 1.0));
        h.run_steps(2);
        let p = picked_of(h.state().app.ui.dialog.as_ref().unwrap());
        assert!((p.rgb[0] - 124.0 / 255.0).abs() < 0.01 && p.rgb[1] > 0.97 && p.rgb[2] > 0.97, "{p:?}: R kept, G and B full");
        // The slider sets R alone.
        let slider = h.get_by_label("Color slider").rect();
        crate::test_window::click_at(&mut h, egui::pos2(slider.center().x, slider.bottom() - 1.0));
        h.run_steps(2);
        let p = picked_of(h.state().app.ui.dialog.as_ref().unwrap());
        assert!(p.rgb[0] < 0.02 && p.rgb[1] > 0.97, "{p:?}");
        // Hue on the slider: the field is saturation across, brightness up.
        h.state_mut().app.ui.dialog.as_mut().unwrap().fields.insert("hex".into(), json!("#7c1315"));
        h.state_mut().app.ui.dialog.as_mut().unwrap().fields.insert("component".into(), json!("h"));
        h.run_steps(2);
        crate::test_window::click_at(&mut h, egui::pos2(field.left() + 1.0, field.top() + 1.0));
        h.run_steps(2);
        let p = picked_of(h.state().app.ui.dialog.as_ref().unwrap());
        assert!(p.hsb[1] < 0.02 && p.hsb[2] > 0.98 && (p.hsb[0] - 359.0).abs() < 2.0, "{p:?}: no saturation, full brightness, the hue kept");
        // Lab shows its own view.
        h.state_mut().app.ui.dialog.as_mut().unwrap().fields.insert("component".into(), json!("l"));
        h.run_steps(2);
        let _ = h.get_by_label("Lab Color Space View");
        // Add CMYK Swatch adds the colour as a CMYK swatch; OK applies it.
        h.state_mut().app.ui.dialog.as_mut().unwrap().fields.insert("hex".into(), json!("#7c1315"));
        h.run_steps(2);
        let before = h.state().app.session.active().unwrap().doc.swatches.len();
        h.get_by_label("Add CMYK Swatch").click();
        h.run_steps(3);
        let doc = &h.state().app.session.active().unwrap().doc;
        assert_eq!(doc.swatches.len(), before + 1);
        assert!(matches!(
            doc.swatches.last().unwrap().value,
            pagenor_color::swatch::SwatchValue::Color { color: pagenor_color::Color::Cmyk { .. }, .. }
        ));
        confirm(&mut h.state_mut().app).unwrap();
        let st = h.state().app.session.active().unwrap();
        let id = st.selection.items[0];
        let fill = st.doc.item(id).unwrap().fill.swatch.clone();
        assert_eq!(st.doc.resolve_color(&fill, 1.0).unwrap().to_hex(), "#7c1315");
    }

    #[test]
    fn create_guides_dialog_targets_the_page_in_view() {
        let mut app = facing_app(6);
        crate::canvas::go_to_page(&mut app, 4);
        crate::menus::activate(&mut app, "layout.createGuides", &Value::Null);
        ctl(&mut app, "ui.dialog.set", json!({"field": "columns", "value": "3"}));
        assert_eq!(ctl(&mut app, "ui.dialog.confirm", json!({}))["ok"], true);
        assert_eq!(guide_counts(&app), vec![0, 0, 0, 0, 4, 0]);
        // "Both pages of the spread" covers the facing pair.
        crate::canvas::go_to_page(&mut app, 1);
        crate::menus::activate(&mut app, "layout.createGuides", &Value::Null);
        ctl(&mut app, "ui.dialog.set", json!({"field": "columns", "value": "2"}));
        ctl(&mut app, "ui.dialog.set", json!({"field": "target", "value": "spread"}));
        assert_eq!(ctl(&mut app, "ui.dialog.confirm", json!({}))["ok"], true);
        assert_eq!(guide_counts(&app), vec![0, 2, 2, 0, 4, 0]);
    }

    #[test]
    fn other_dialogs_keep_reading_bare_numbers_as_picas() {
        let mut app = facing_app(2);
        app.run("document.preferences", json!({"horizontalUnits": "millimeters"})).unwrap();
        app.ui.dialog = Some(Dialog::new("newDocument", json!({"width": "15"})));
        assert_eq!(app.ui.dialog.as_ref().unwrap().m("width"), Some(180.0));
    }
    #[test]
    fn master_targets_keep_left_and_right_independent_until_spread_is_chosen() {
        let mut app = facing_app(4);
        crate::canvas::go_to_master(&mut app, 0, Some(0)).unwrap();
        open_margins_and_columns(&mut app);
        assert_eq!(app.ui.dialog.as_ref().unwrap().s("target"), "page");
        for k in ["marginTop", "marginBottom", "marginInside", "marginOutside"] {
            ctl(&mut app, "ui.dialog.set", json!({"field": k, "value": "20 pt"}));
        }
        assert_eq!(ctl(&mut app, "ui.dialog.confirm", json!({}))["ok"], true);
        let pages = &app.session.active().unwrap().doc.parents[0].pages;
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].margins.top, 20.0);
        assert_eq!(pages[1].margins.top, 36.0);
        open_margins_and_columns(&mut app);
        ctl(&mut app, "ui.dialog.set", json!({"field": "target", "value": "spread"}));
        assert_eq!(ctl(&mut app, "ui.dialog.confirm", json!({}))["ok"], true);
        assert!(app.session.active().unwrap().doc.parents[0].pages.iter().all(|p| p.margins.top == 20.0));
    }
}

/// Cancel through either the editor buttons or the control channel.
const STYLE_PREVIEWED: &str = "_stylePreviewed";

pub fn cancel(app: &mut DesignApp) {
    if let Some(d) = app.ui.dialog.take() {
        if d.id == "findChange" {
            app.session.reset_find_scope();
        }
        if d.id == "preferences"
            && let Some(b) = d.fields.get("openedBrightness").and_then(Value::as_str).filter(|b| *b != app.ui.brightness.id())
        {
            let _ = app.run("window.brightness", json!({"brightness": b}));
        }
        if matches!(d.id.as_str(), "paragraphStyleOptions" | "characterStyleOptions") {
            let mut d = d.clone();
            suspend_style_preview(app, &mut d);
        }
        if d.id == crate::effects_dialog::ID {
            crate::effects_dialog::cancel(app, &d);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if d.id == "closeDocument" && d.b("quitting") {
            app.cancel_quit();
        }
    }
    app.cancel_pdf_import();
}

#[test]
fn paragraph_style_settings_show_captured_color_and_pending_spacing_without_changing_the_document() {
    let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    let f = app.run("frame.create", json!({"rect":[36,36,300,200],"content":"text","text":"Heading"})).unwrap();
    app.run("text.select", json!({"story":f["story"],"anchor":0,"focus":7})).unwrap();
    app.run("type.char", json!({"fontFamily":"Source Sans 3","fontStyle":"Bold","size":16,"fill":"[Paper]"})).unwrap();
    app.run("style.paragraph.create", json!({"name":"Header","fromSelection":true})).unwrap();
    let doc = app.session.doc().unwrap().doc.clone();
    let style = doc.styles.para("Header").unwrap();
    let mut d = Dialog::new("paragraphStyleOptions", json!({"name":"Header"}));
    let summary = paragraph_style_summary("", &d, style, &doc.styles);
    for value in ["Source Sans 3", "Bold", "16 pt", "[Paper]"] {
        assert!(summary.contains(value), "{summary}");
    }
    assert!(summary.len() < 250, "default attributes do not swamp the captured settings: {summary}");
    d.fields.insert("c.fill".into(), json!("[Registration]"));
    d.fields.insert("p.spaceAfter".into(), json!(4.5));
    let summary = paragraph_style_summary("", &d, style, &doc.styles);
    assert!(summary.contains("[Registration]") && !summary.contains("[Paper]"), "{summary}");
    assert!(summary.contains("4.5 pt"), "{summary}");
    assert_eq!(app.session.doc().unwrap().doc, doc);
}

#[test]
fn paragraph_style_settings_compare_with_the_chosen_parent() {
    let mut styles = pagenor_doc::Styles::default();
    styles.paragraph.push(pagenor_doc::ParagraphStyle {
        name: "Parent".into(),
        chars: pagenor_doc::CharAttrs { size: Some(20.0), ..Default::default() },
        based_on: None,
        next_style: None,
        para: Default::default(),
        shortcut: String::new(),
    });
    let style = pagenor_doc::ParagraphStyle {
        name: "Child".into(),
        based_on: Some("Parent".into()),
        next_style: None,
        para: Default::default(),
        chars: Default::default(),
        shortcut: String::new(),
    };
    let d = Dialog::new("paragraphStyleOptions", json!({"name":"Child"}));
    assert_eq!(paragraph_style_summary("", &d, &style, &styles), "Parent");
}

/// Delete absolute pages `pages` as the Pages panel and Layout › Pages › Delete Page do: when
/// they hold objects, InDesign's warning asks first, unless it was told not to.
pub fn delete_pages(app: &mut DesignApp, pages: Vec<usize>) -> Result<Value, String> {
    let has_items = app.session.active().is_some_and(|st| pages.iter().any(|&abs| st.doc.page_has_items(abs)));
    if has_items && !app.ui.skip_delete_pages_warning {
        app.ui.dialog = Some(Dialog::new("deletePages", json!({"pages": pages, "documentUid": app.session.active().map(|st| st.uid)})));
        return Ok(Value::Null);
    }
    app.run("layout.pages.delete", json!({"pages": pages, "documentUid": app.session.active().map(|st| st.uid)}))
}

fn paragraph_style_summary(lang: &str, d: &Dialog, style: &pagenor_doc::ParagraphStyle, styles: &pagenor_doc::Styles) -> String {
    let based = d.fields.get("basedOn").and_then(Value::as_str).or(style.based_on.as_deref()).unwrap_or(pagenor_doc::NO_PARA_STYLE);
    let (base_para, base_chars) = styles.resolve_para_style(based);
    let (mut para, mut chars) = (base_para.clone(), base_chars.clone());
    para.apply(&style.para);
    chars.apply(&style.chars);
    for (key, value) in &*d.fields {
        if let Some(key) = key.strip_prefix("c.") {
            let mut delta = pagenor_doc::CharAttrs::default();
            if delta.set_json(key, value).is_ok() {
                chars.apply(&delta);
            }
        } else if let Some(key) = key.strip_prefix("p.") {
            let (key, value) = key.split_once('.').map_or((key, value.clone()), |(attr, field)| (attr, json!({field:value})));
            let mut delta = pagenor_doc::ParaAttrs::default();
            if delta.set_json_over(key, &value, &para).is_ok() {
                para.apply(&delta);
            }
        }
    }
    let mut char_delta = base_chars.delta(&chars);
    if base_chars.font_family != chars.font_family {
        char_delta.font_style = Some(chars.font_style.clone());
    }
    let mut parts = vec![crate::i18n::style_name(lang, based).to_string()];
    for value in [serde_json::to_value(base_para.delta(&para)), serde_json::to_value(char_delta)] {
        if let Ok(Value::Object(attrs)) = value {
            for (key, value) in attrs {
                let suffix = if matches!(
                    key.as_str(),
                    "size" | "spaceBefore" | "spaceAfter" | "leftIndent" | "rightIndent" | "firstLineIndent" | "lastLineIndent"
                ) {
                    " pt"
                } else {
                    ""
                };
                parts.push(format!("{}: {}{suffix}", setting_label(lang, &key), setting_text(&value)));
            }
        }
    }
    parts.join(" + ")
}

/// Remove a style preview before switching documents; another document's transaction is untouched.
pub(crate) fn suspend_style_preview(app: &mut DesignApp, d: &mut Dialog) {
    if d.fields.contains_key(STYLE_PREVIEWED)
        && d.fields.get("_styleSourceUid").and_then(Value::as_u64).is_none_or(|uid| app.session.active().is_some_and(|st| st.uid == uid))
    {
        app.session.cancel_interaction();
    }
    d.fields.remove(STYLE_PREVIEWED);
}

#[cfg(test)]
mod style_preview_regressions {
    use super::*;
    #[test]
    fn style_options_preview_updates_all_uses_cancels_and_commits_once() {
        use egui_kittest::{Harness, kittest::Queryable};
        for paragraph in [true, false] {
            let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
            app.run("file.new", json!({})).unwrap();
            let f = app.run("frame.create", json!({"rect":[36,36,300,300],"content":"text","text":"First\nSecond"})).unwrap();
            app.run("text.select", json!({"story":f["story"],"anchor":0,"focus":12})).unwrap();
            let kind = if paragraph { "paragraph" } else { "character" };
            app.run(&format!("style.{kind}.create"), json!({"name":"Tutorial","chars":{"size":10}})).unwrap();
            app.run(&format!("style.{kind}.apply"), json!({"name":"Tutorial"})).unwrap();
            let before = app.session.doc().unwrap().doc.clone();
            let undo = app.session.doc().unwrap().history.undo.len();
            let journal = app.session.journal.len();
            open_style_options(&mut app, paragraph, "Tutorial");
            let mut h = Harness::builder().with_size(egui::vec2(1000.0, 800.0)).build_ui_state(
                |ui, app: &mut DesignApp| {
                    let key = egui::Id::new("style_preview_test_fonts");
                    if ui.data(|d| d.get_temp::<bool>(key)).is_none() {
                        crate::theme::install_fonts(ui.ctx(), "");
                        ui.data_mut(|d| d.insert_temp(key, true));
                        return;
                    }
                    show(app, ui.ctx());
                },
                app,
            );
            h.run_steps(3);
            h.get_by_label("Preview").click();
            h.run_steps(3);
            h.state_mut().ui.dialog.as_mut().unwrap().fields.insert("c.size".into(), json!(18));
            h.run_steps(3);
            let app = h.state_mut();
            assert_eq!(app.run("type.selectionAttrs", json!({})).unwrap()["chars"]["size"], 18.0);
            assert_eq!(app.session.doc().unwrap().history.undo.len(), undo);
            assert_eq!(app.session.journal.len(), journal);
            // Repeated previews replace each other, never accumulate undo entries.
            app.ui.dialog.as_mut().unwrap().fields.insert("c.size".into(), json!(20));
            h.run_steps(3);
            assert_eq!(h.state_mut().run("type.selectionAttrs", json!({})).unwrap()["chars"]["size"], 20.0);
            h.get_by_label("Preview").click();
            h.run_steps(3);
            assert_eq!(h.state().session.doc().unwrap().doc, before);
            h.get_by_label("Preview").click();
            h.run_steps(3);
            cancel(h.state_mut());
            assert_eq!(h.state().session.doc().unwrap().doc, before);
            assert_eq!(h.state().session.doc().unwrap().history.undo.len(), undo);
            open_style_options(h.state_mut(), paragraph, "Tutorial");
            let d = h.state_mut().ui.dialog.as_mut().unwrap();
            d.fields.insert("preview".into(), json!(true));
            d.fields.insert("c.size".into(), json!(24));
            h.run_steps(3);
            confirm(h.state_mut()).unwrap();
            assert_eq!(h.state().session.doc().unwrap().history.undo.len(), undo + 1);
            // Both paragraphs/character runs still use the globally edited definition.
            for pos in [0, 6] {
                h.state_mut().run("text.select", json!({"story":f["story"],"anchor":pos,"focus":pos+1})).unwrap();
                assert_eq!(h.state_mut().run("type.selectionAttrs", json!({})).unwrap()["chars"]["size"], 24.0);
            }
            h.state_mut().run("edit.undo", json!({})).unwrap();
            assert_eq!(h.state().session.doc().unwrap().doc, before);
        }
    }

    #[test]
    fn invalid_style_preview_leaves_the_starting_document_and_can_be_cancelled() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("style.character.create", json!({"name":"Emphasis"})).unwrap();
        let before = app.session.doc().unwrap().doc.clone();
        let mut d = Dialog::new("characterStyleOptions", json!({"name":"Emphasis","preview":true,"basedOn":"Emphasis"}));
        style_options_preview(&mut app, &mut d);
        assert!(d.fields.contains_key("status"));
        assert_eq!(app.session.doc().unwrap().doc, before);
        app.ui.dialog = Some(d);
        cancel(&mut app);
        assert_eq!(app.session.doc().unwrap().doc, before);
        assert!(app.session.doc().unwrap().interaction.is_none());
    }

    #[test]
    fn style_preview_rejects_conflicting_scalar_and_nested_rule_fields_without_panicking() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let before = app.session.doc().unwrap().doc.clone();
        let mut dialog = Dialog::new(
            "paragraphStyleOptions",
            json!({
                "name": pagenor_doc::BASIC_PARAGRAPH, "preview": true,
                "p.ruleAbove": false, "p.ruleAbove.weight": 2
            }),
        );
        style_options_preview(&mut app, &mut dialog);
        assert!(dialog.fields.contains_key("status"));
        assert_eq!(app.session.doc().unwrap().doc, before);
        app.ui.dialog = Some(dialog);
        cancel(&mut app);
        assert!(app.session.doc().unwrap().interaction.is_none());
    }
    #[test]
    fn style_options_preview_choice_is_remembered_on_reopen() {
        use egui_kittest::{Harness, kittest::Queryable};
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("style.paragraph.create", json!({"name":"Tutorial","chars":{"size":10}})).unwrap();
        open_style_options(&mut app, true, "Tutorial");
        let mut h = Harness::builder().with_size(egui::vec2(1000.0, 800.0)).build_ui_state(
            |ui, app: &mut DesignApp| {
                let key = egui::Id::new("style_preview_remember_fonts");
                if ui.data(|d| d.get_temp::<bool>(key)).is_none() {
                    crate::theme::install_fonts(ui.ctx(), "");
                    ui.data_mut(|d| d.insert_temp(key, true));
                    return;
                }
                show(app, ui.ctx());
            },
            app,
        );
        h.run_steps(3);
        h.get_by_label("Preview").click();
        h.run_steps(3);
        cancel(h.state_mut());
        open_style_options(h.state_mut(), true, "Tutorial");
        assert!(h.state().ui.dialog.as_ref().unwrap().b("preview"), "Preview stays checked on reopen");
    }
}

#[cfg(test)]
mod preview_document_regressions {
    use super::*;
    #[test]
    fn switching_documents_restores_the_style_preview_and_rejects_stale_confirmation() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect":[36,36,300,200],"content":"text","text":"Preview sample"})).unwrap();
        let before = app.session.doc().unwrap().doc.clone();
        open_style_options(&mut app, true, pagenor_doc::BASIC_PARAGRAPH);
        let mut d = app.ui.dialog.take().unwrap();
        d.fields.insert("preview".into(), json!(true));
        d.fields.insert("c.size".into(), json!(24));
        style_options_preview(&mut app, &mut d);
        assert_ne!(app.session.doc().unwrap().doc, before);
        app.ui.dialog = Some(d);
        app.run("file.new", json!({})).unwrap();
        let second = app.session.doc().unwrap().doc.clone();
        assert!(confirm(&mut app).is_err());
        assert_eq!(app.session.doc().unwrap().doc, second);
        app.run("file.activate", json!({"index":0})).unwrap();
        assert_eq!(app.session.doc().unwrap().doc, before);
        assert!(app.session.doc().unwrap().interaction.is_none());
    }
}

#[cfg(test)]
mod appearance_preferences_tests {
    use super::*;
    #[test]
    fn appearance_preview_cancel_and_explicit_tool_columns() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), Default::default());
        app.run("window.brightness", json!({"brightness":"system"})).unwrap();
        app.run("app.preferences", json!({})).unwrap();
        let d = app.ui.dialog.as_mut().unwrap();
        d.fields.insert("section".into(), json!("interface"));
        d.fields.insert("brightness".into(), json!("light"));
        d.fields.insert("applyBrightness".into(), json!("light"));
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx, "en");
        let input =
            egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1100.0, 760.0))), ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| show(&mut app, ui.ctx()));
        output.textures_delta.clear();
        assert_eq!(app.ui.brightness.id(), "light");
        cancel(&mut app);
        assert_eq!(app.ui.brightness.id(), "system");
        app.run("app.preferences", json!({})).unwrap();
        let d = app.ui.dialog.as_mut().unwrap();
        d.fields.insert("brightness".into(), json!("dark"));
        d.fields.insert("toolsColumns".into(), json!("double"));
        confirm(&mut app).unwrap();
        assert_eq!(app.ui.brightness.id(), "dark");
        assert!(app.ui.tools_double_column);
        assert_eq!(app.run("window.toolsDoubleColumn", json!({"on":false})).unwrap(), json!(false));
        assert_eq!(app.run("window.toolsDoubleColumn", json!({"on":false})).unwrap(), json!(false));
        assert_eq!(app.run("window.toolsDoubleColumn", json!({})).unwrap(), json!(true));
    }
}

#[cfg(test)]
mod linked_border_tests {
    #[test]
    fn linked_border_preview_cancel_and_confirm_preserve_history() {
        let (mut app, _) = ruled_paragraph();
        let before = app.session.doc().unwrap().doc.clone();
        let undo = app.session.doc().unwrap().history.undo.len();
        open_style_options(&mut app, true, "Ruled Child");
        let d = app.ui.dialog.as_mut().unwrap();
        d.fields.insert("section".into(), json!("border"));
        d.fields.insert("preview".into(), json!(true));
        d.fields.insert("p.borderOn".into(), json!(true));
        let mut h = crate::test_window::open(app, egui::vec2(1400.0, 900.0));
        retype_beside(&mut h, "Top:", 0, "7");
        assert_eq!(h.state().app.session.doc().unwrap().doc.styles.para("Ruled Child").unwrap().para.border_weights, Some([7.0; 4]));
        cancel(&mut h.state_mut().app);
        h.run_steps(3);
        assert_eq!(h.state().app.session.doc().unwrap().doc, before);
        assert_eq!(h.state().app.session.doc().unwrap().history.undo.len(), undo);
        open_style_options(&mut h.state_mut().app, true, "Ruled Child");
        let d = h.state_mut().app.ui.dialog.as_mut().unwrap();
        d.fields.insert("section".into(), json!("shading"));
        d.fields.insert("preview".into(), json!(true));
        d.fields.insert("p.shadingOn".into(), json!(true));
        h.run_steps(4);
        retype_beside(&mut h, "Top:", 0, "0p6");
        confirm(&mut h.state_mut().app).unwrap();
        assert_eq!(h.state().app.session.doc().unwrap().history.undo.len(), undo + 1);
        assert_eq!(h.state().app.session.doc().unwrap().doc.styles.para("Ruled Child").unwrap().para.shading_offsets, Some([6.0; 4]));
        h.state_mut().app.run("edit.undo", Value::Null).unwrap();
        assert_eq!(h.state().app.session.doc().unwrap().doc, before);
    }
    use super::paragraph_rules_dialog_tests::ruled_paragraph;
    use super::*;
    /// Replace the text of the field beside the `nth` label `label` (on its row, to its right) with
    /// `new`, and leave the field.
    fn retype_beside(h: &mut egui_kittest::Harness<'static, crate::test_window::Window>, label: &str, nth: usize, new: &str) {
        use egui_kittest::kittest::Queryable;
        let l = h.get_all_by_label(label).nth(nth).unwrap_or_else(|| panic!("no label {label} #{nth}")).rect();
        let field = h
            .get_all_by(|n| n.role() == egui::accesskit::Role::TextInput)
            .map(|n| n.rect())
            .filter(|r| r.center().x > l.max.x && (r.center().y - l.center().y).abs() < l.height().max(8.0))
            .min_by(|a, b| a.min.x.total_cmp(&b.min.x))
            .unwrap_or_else(|| panic!("no field beside {label} #{nth}"))
            .center();
        crate::test_window::click_at(h, field);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.event(egui::Event::Text(new.into()));
        h.run_steps(1);
        // Tab leaves the field (Enter would be the dialog's OK).
        h.key_press(egui::Key::Tab);
        h.run_steps(3);
    }

    /// The course's chapter 40: Paragraph Border's four weights are linked as InDesign's, so a
    /// side typed in sets all four; with the link off ("Make all settings the same") a side is set
    /// alone, as the lesson gives the border only a thick left side. The corners link the same way.
    #[test]
    fn paragraph_border_sides_and_corners_link_as_indesigns() {
        use egui_kittest::kittest::Queryable;
        let (app, _) = ruled_paragraph();
        let mut h = crate::test_window::open(app, egui::vec2(1400.0, 900.0));
        h.state_mut().app.ui.dialog =
            Some(Dialog::new("paragraphStyleOptions", json!({"name": "Ruled Child", "section": "border", "p.borderOn": true})));
        h.run_steps(4);
        let field = |h: &egui_kittest::Harness<'static, crate::test_window::Window>, key: &str| {
            h.state().app.ui.dialog.as_ref().and_then(|d| d.fields.get(&format!("p.{key}")).cloned()).unwrap_or_default()
        };
        // The four weights start the same, so linked: Top sets them all.
        retype_beside(&mut h, "Top:", 0, "3");
        assert_eq!(field(&h, "borderWeights"), json!([3.0, 3.0, 3.0, 3.0]));
        // Unlinked, Left alone takes 10 pt.
        // The link of the weights (0), corners (1) or offsets (2), where it is now: the dialog
        // scrolls as fields take focus.
        let link = |h: &egui_kittest::Harness<'static, crate::test_window::Window>, n: usize| {
            let links: Vec<egui::Rect> = h.get_all_by_label("Make all settings the same").map(|n| n.rect()).collect();
            assert_eq!(links.len(), 3, "weights, corners and offsets each have a link");
            links[n].center()
        };
        let at = link(&h, 0);
        crate::test_window::click_at(&mut h, at);
        retype_beside(&mut h, "Left:", 0, "10");
        assert_eq!(field(&h, "borderWeights"), json!([3.0, 10.0, 3.0, 3.0]));
        // Linked again, the four take Top's weight; unlinked once more for the thick left side.
        let at = link(&h, 0);
        crate::test_window::click_at(&mut h, at);
        assert_eq!(field(&h, "borderWeights"), json!([3.0, 3.0, 3.0, 3.0]));
        let at = link(&h, 0);
        crate::test_window::click_at(&mut h, at);
        retype_beside(&mut h, "Left:", 0, "10");
        assert_eq!(field(&h, "borderWeights"), json!([3.0, 10.0, 3.0, 3.0]));
        // The corners start the same too: Top Left's size goes to all four.
        retype_beside(&mut h, "Top Left:", 0, "0p4");
        let corners = field(&h, "borderCorners");
        assert!((0..4).all(|i| corners[i]["size"] == json!(4.0)), "{corners}");
        // Unlinked, Top Right alone takes 0p8; linked again, all four take Top Left's 4 pt.
        let at = link(&h, 1);
        crate::test_window::click_at(&mut h, at);
        retype_beside(&mut h, "Top Right:", 0, "0p8");
        assert_eq!(field(&h, "borderCorners")[1]["size"], json!(8.0));
        assert_eq!(field(&h, "borderCorners")[0]["size"], json!(4.0));
        let at = link(&h, 1);
        crate::test_window::click_at(&mut h, at);
        let corners = field(&h, "borderCorners");
        assert!((0..4).all(|i| corners[i] == corners[0] && corners[i]["size"] == json!(4.0)), "{corners}");
        confirm(&mut h.state_mut().app).unwrap();
        let style = h.state().app.session.doc().unwrap().doc.styles.para("Ruled Child").cloned().unwrap();
        assert_eq!(style.para.border_weights, Some([3.0, 10.0, 3.0, 3.0]));
    }
}

fn confirm_insert_pages(app: &mut DesignApp, d: &Dialog) -> Result<Value, String> {
    let st = app.session.active().ok_or("no document")?;
    if d.fields.get("documentUid").and_then(Value::as_u64) != Some(st.uid) {
        return Err("The original document is no longer active. Reopen Insert Pages.".into());
    }
    let count = d
        .n("count")
        .filter(|n| n.is_finite() && n.fract() == 0.0 && (1.0..=9999.0).contains(n))
        .ok_or("Pages: enter a whole number from 1 to 9999")? as u64;
    let n = st.doc.page_count();
    let page = d
        .n("page")
        .filter(|v| v.is_finite() && *v >= 0.0 && v.fract() == 0.0)
        .map(|v| (v as usize).min(n.saturating_sub(1)))
        .ok_or("Choose a page")?;
    let mut p = json!({"count":count});
    match d.s("insert").as_str() {
        "before" => p["before"] = json!(page),
        "after" => p["after"] = json!(page),
        "start" => p["before"] = json!(0),
        "end" => p["after"] = json!(n.saturating_sub(1)),
        _ => return Err("Choose where to insert pages".into()),
    }
    let parent = d.s("parent");
    p["parent"] = if parent.is_empty() { Value::Null } else { json!(parent.parse::<u64>().map_err(|_| "Choose a master")?) };
    app.run("layout.pages.insert", p)
}

#[cfg(test)]
mod insert_pages_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    #[test]
    fn insert_dialog_cancel_validation_and_owner_guard() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"pages":3})).unwrap();
        let before = app.session.doc().unwrap().doc.clone();
        crate::menus::activate(&mut app, "layout.pages.insert", &Value::Null);
        assert_eq!(app.ui.dialog.as_ref().unwrap().id, "insertPages");
        cancel(&mut app);
        assert_eq!(app.session.doc().unwrap().doc, before);
        open_insert_pages(&mut app, 2);
        app.ui.dialog.as_mut().unwrap().fields.insert("count".into(), json!(1.5));
        assert!(confirm(&mut app).is_err());
        assert!(app.ui.dialog.is_some());
        assert_eq!(app.session.doc().unwrap().doc, before);
        app.ui.dialog.as_mut().unwrap().fields.insert("count".into(), json!(2));
        app.ui.dialog.as_mut().unwrap().fields.insert("insert".into(), json!("start"));
        confirm(&mut app).unwrap();
        assert_eq!(app.session.doc().unwrap().doc.page_count(), 5);
        app.run("edit.undo", Value::Null).unwrap();
        assert_eq!(app.session.doc().unwrap().doc, before);
        open_insert_pages(&mut app, 0);
        let d = app.ui.dialog.clone().unwrap();
        app.run("file.new", json!({})).unwrap();
        let other = app.session.doc().unwrap().doc.clone();
        assert!(confirm_insert_pages(&mut app, &d).is_err());
        assert_eq!(app.session.doc().unwrap().doc, other);
    }
    #[test]
    fn insert_dialog_offers_start_end_and_stable_master_choices() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"pages":3})).unwrap();
        let master = app.run("layout.parents.new", json!({"prefix":"B","name":"Book"})).unwrap()["id"].as_u64().unwrap();
        open_insert_pages(&mut app, 1);
        let mut h = crate::test_window::open(app, egui::vec2(1440.0, 900.0));
        h.get_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.value().as_deref() == Some("After Page")).click();
        h.run_steps(2);
        h.get_by_label("At Start of Document").click();
        h.run_steps(2);
        h.get_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.value().as_deref() == Some("A-Master")).click();
        h.run_steps(2);
        h.get_by_label("B-Book").click();
        h.run_steps(2);
        assert_eq!(h.state().app.ui.dialog.as_ref().unwrap().s("parent"), master.to_string());
        h.get_by_label("  OK  ").click();
        h.run_steps(4);
        assert!(h.state().app.ui.dialog.is_none());
        let st = h.state().app.session.doc().unwrap();
        assert_eq!(st.doc.page_count(), 4);
        assert_eq!(st.doc.page(0).unwrap().parent, Some(pagenor_doc::SpreadId(master)));
    }
}

fn find_case_sensitive(d: &Dialog) -> bool {
    d.fields.get("caseSensitive").and_then(Value::as_bool).unwrap_or_else(|| d.b("grep"))
}

fn find_change_params(d: &Dialog) -> Value {
    let mut p = json!({
        "find": d.s("find"), "change": d.s("change"), "grep": d.b("grep"),
        "caseSensitive": find_case_sensitive(d), "wholeWord": d.b("wholeWord"), "scope": d.s("scope"),
    });
    if let Some(story) = d.fields.get("story") {
        p["story"] = story.clone();
    }
    // Find Format: only text with it is found (with nothing in Find what, all text with it).
    if let Some(f) = d.fields.get(FIND_FORMAT).and_then(Value::as_object).filter(|f| !f.is_empty()) {
        p["findFormat"] = Value::Object(f.clone());
    }
    // Change Format: find.change applies it to the changed text (the other commands ignore it).
    if let Some(f) = d.fields.get(CHANGE_FORMAT) {
        for key in ["charStyle", "paraStyle"] {
            if let Some(v) = f.get(key).filter(|v| v.is_string()) {
                p[key] = v.clone();
            }
        }
        if let Some(chars) = f.get("chars").filter(|c| c.as_object().is_some_and(|o| !o.is_empty())) {
            p["attrs"] = chars.clone();
        }
    }
    p
}

/// Find/Change's Find Format and Change Format ({charStyle?, paraStyle?, chars?}), as their
/// settings set them; absent when there is none.
const FIND_FORMAT: &str = "findFormat";
const CHANGE_FORMAT: &str = "changeFormat";
/// The fields of Find or Change Format Settings while it is open (`for`: find|change, its
/// section, `charStyle`, `paraStyle` and `c.<attr>`), until OK makes them the format.
const FORMAT_EDIT: &str = "formatEdit";

/// Whether the dialog has a Find (`FIND_FORMAT`) or Change Format.
fn format_set(d: &Dialog, key: &str) -> bool {
    d.fields.get(key).and_then(Value::as_object).is_some_and(|f| !f.is_empty())
}

/// The sections of Find and Change Format Settings: Style Options, then those of Character Style
/// Options.
const FORMAT_SECTIONS: &[(&str, &str)] = &[
    ("style", "Style Options"),
    ("chars", "Basic Character Formats"),
    ("advanced", "Advanced Character Formats"),
    ("color", "Character Color"),
    ("openType", "OpenType Features"),
    ("underline", "Underline Options"),
    ("strikethrough", "Strikethrough Options"),
];

/// A small ⓘ whose tooltip is `tip`.
fn info_icon(ui: &mut egui::Ui, tip: &str) {
    let (r, resp) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
    crate::icons::paint(ui.painter(), r, "info", crate::theme::Tokens::get(ui.ctx()).icon);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, tip));
    resp.on_hover_text(tip);
}

/// What a Find or Change Format box shows: "Character Style: eggs + …".
fn format_summary(lang: &str, format: Option<&Value>) -> String {
    let Some(f) = format else { return String::new() };
    let mut parts = Vec::new();
    for (key, label) in [("charStyle", "Character Style:"), ("paraStyle", "Paragraph Style:")] {
        if let Some(name) = f.get(key).and_then(Value::as_str) {
            parts.push(format!("{} {}", crate::i18n::tr(lang, label), crate::i18n::style_name(lang, name)));
        }
    }
    parts.extend(
        f.get("chars").and_then(Value::as_object).into_iter().flatten().map(|(k, v)| format!("{}: {}", setting_label(lang, k), setting_text(v))),
    );
    parts.join(" + ")
}

/// Find/Change's Find Format (`find`) or Change Format, as InDesign's: a box with what the found
/// text must have or what Change All also gives the changed text, a button that opens its
/// settings and one that clears it.
fn format_box(lang: &str, ui: &mut egui::Ui, d: &mut Dialog, find: bool) {
    let (key, label, specify) = if find {
        (FIND_FORMAT, "Find Format:", "Specify attributes to find")
    } else {
        (CHANGE_FORMAT, "Change Format:", "Specify attributes to change")
    };
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        crate::rtl::label(ui, crate::i18n::tr(lang, label));
        if format_set(d, key) {
            info_icon(
                ui,
                if find {
                    "Only text matching these attributes is found; an empty search finds formatted text."
                } else {
                    "An empty replacement preserves the text and applies these attributes."
                },
            );
        }
    });
    ui.horizontal_top(|ui| {
        let t = crate::theme::Tokens::get(ui.ctx());
        egui::Frame::new().fill(t.input).stroke(egui::Stroke::new(1.0, t.input_border)).inner_margin(6.0).show(ui, |ui| {
            ui.set_width(340.0);
            ui.set_min_height(40.0);
            let summary = format_summary(lang, d.fields.get(key));
            ui.add(egui::Label::new(egui::RichText::new(summary).color(t.text)).wrap());
        });
        ui.vertical(|ui| {
            if crate::icons::button(ui, "find-format", 22.0, false, crate::i18n::tr(lang, specify)).clicked() {
                let f = d.fields.get(key).cloned().unwrap_or_default();
                let mut edit = Map::new();
                edit.insert("for".into(), json!(if find { "find" } else { "change" }));
                edit.insert("section".into(), json!("style"));
                for key in ["charStyle", "paraStyle"] {
                    if let Some(v) = f.get(key) {
                        edit.insert(key.into(), v.clone());
                    }
                }
                for (k, v) in f.get("chars").and_then(Value::as_object).into_iter().flatten() {
                    edit.insert(format!("c.{k}"), v.clone());
                }
                d.fields.insert(FORMAT_EDIT.into(), Value::Object(edit));
            }
            if crate::icons::button(ui, "trash", 22.0, false, crate::i18n::tr(lang, "Clear specified attributes")).clicked() {
                d.fields.remove(key);
            }
        });
    });
}

/// Find/Change › Find or Change Format Settings, over Find/Change as InDesign's: Style Options
/// (the character and paragraph style the found text has or the changed text gets, [Any Style]
/// for none), then the character sections of Character Style Options with every field blank (any
/// value, or left as it is). OK makes it the Find or Change Format.
fn format_settings(app: &mut DesignApp, ctx: &egui::Context, d: &mut Dialog) {
    let lang = app.ui.language.clone();
    let Some(doc) = app.session.active().map(|st| st.doc.clone()) else {
        d.fields.remove(FORMAT_EDIT);
        return;
    };
    let mut fd = Dialog {
        id: "changeFormat".into(),
        fields: d.fields.get(FORMAT_EDIT).and_then(Value::as_object).cloned().unwrap_or_default().into(),
        unit: d.unit,
        text_frame_targets: None,
        table_fill_target: None,
        vertical_unit: None,
    };
    let base = json!({});
    let cf = CharFields { base: &base, sparse: true };
    let find = fd.s("for") == "find";
    let popup_open = egui::Popup::is_any_open(ctx);
    let mut result = None;
    let host = egui::Id::new("format_settings");
    egui::Modal::new(host).backdrop_color(egui::Color32::TRANSPARENT).show(ctx, |ui| {
        let title = if find { "Find Format Settings" } else { "Change Format Settings" };
        ui.label(egui::RichText::new(title).font(semibold(16.0)));
        ui.add_space(10.0);
        ui.horizontal_top(|ui| {
            // A fixed height: the separator would otherwise stretch the dialog to the window.
            ui.set_min_height(380.0);
            ui.set_max_height(380.0);
            section_list(&lang, ui, &mut fd, FORMAT_SECTIONS);
            ui.separator();
            ui.vertical(|ui| {
                ui.set_min_width(440.0);
                match fd.s("section").as_str() {
                    "chars" => basic_character_formats(app, ui, &mut fd, &cf),
                    "advanced" => advanced_character_formats(&lang, ui, &mut fd, &cf),
                    "color" => character_color(&lang, ui, &mut fd, &cf, &doc),
                    "openType" => open_type_features(&lang, ui, &mut fd, &cf),
                    "underline" => line_options(&lang, ui, &mut fd, &cf, &doc, "underline"),
                    "strikethrough" => line_options(&lang, ui, &mut fd, &cf, &doc, "strikethrough"),
                    _ => format_style_options(&lang, ui, &mut fd, &doc.styles),
                }
            });
        });
        ui.add_space(12.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(crate::rtl::widget(ui, egui::RichText::new(crate::i18n::tr(&lang, "  OK  ")).color(egui::Color32::WHITE)))
                        .fill(crate::theme::Tokens::get(ui.ctx()).accent_strong),
                )
                .clicked()
                || (!popup_open && ui.input(|i| i.key_pressed(egui::Key::Enter)))
            {
                result = Some(true);
            }
            if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&lang, "Cancel"))).clicked()
                || (!popup_open && ui.input(|i| i.key_pressed(egui::Key::Escape)))
            {
                result = Some(false);
            }
        });
    });
    match result {
        Some(true) => {
            d.fields.remove(FORMAT_EDIT);
            let mut f = Map::new();
            for key in ["charStyle", "paraStyle"] {
                if let Some(v) = fd.fields.get(key).filter(|v| v.is_string()) {
                    f.insert(key.into(), v.clone());
                }
            }
            let chars: Map<String, Value> =
                fd.fields.iter().filter(|(_, v)| !v.is_null()).filter_map(|(k, v)| Some((k.strip_prefix("c.")?.to_string(), v.clone()))).collect();
            if !chars.is_empty() {
                f.insert("chars".into(), Value::Object(chars));
            }
            let key = if find { FIND_FORMAT } else { CHANGE_FORMAT };
            if f.is_empty() {
                d.fields.remove(key);
            } else {
                d.fields.insert(key.into(), Value::Object(f));
            }
        }
        Some(false) => {
            d.fields.remove(FORMAT_EDIT);
        }
        None => {
            d.fields.insert(FORMAT_EDIT.into(), Value::Object(fd.fields.values));
        }
    }
}

/// Find or Change Format Settings › Style Options: the character and paragraph style the found
/// text has or the changed text gets ([Any Style]: any, or as it is).
fn format_style_options(lang: &str, ui: &mut egui::Ui, fd: &mut Dialog, styles: &pagenor_doc::Styles) {
    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(lang, "Style Options")).font(semibold(13.0)));
    ui.add_space(6.0);
    let any = crate::i18n::tr(lang, "[Any Style]");
    let chars: Vec<&str> = styles.character.iter().map(|s| s.name.as_str()).collect();
    let paras: Vec<&str> = styles.paragraph.iter().map(|s| s.name.as_str()).collect();
    egui::Grid::new("format_style_options").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        for (key, label, names) in [("charStyle", "Character Style:", &chars), ("paraStyle", "Paragraph Style:", &paras)] {
            crate::rtl::label(ui, crate::i18n::tr(lang, label));
            let cur = fd.fields.get(key).and_then(Value::as_str).map(str::to_string);
            let shown = cur.as_deref().map_or_else(|| any.to_string(), |n| crate::i18n::style_name(lang, n).to_string());
            egui::ComboBox::from_id_salt(("format_style", key)).selected_text(crate::rtl::widget(ui, shown)).width(240.0).show_ui(ui, |ui| {
                if ui.selectable_label(cur.is_none(), crate::rtl::widget(ui, any)).clicked() {
                    fd.fields.remove(key);
                }
                for n in names.iter() {
                    if ui.selectable_label(cur.as_deref() == Some(*n), crate::rtl::widget(ui, crate::i18n::style_name(lang, n))).clicked() {
                        fd.fields.insert(key.into(), json!(n));
                    }
                }
            });
            ui.end_row();
        }
    });
}

/// Rectangle dimensions follow the respective horizontal and vertical document rulers.
pub fn frame_size_dialog(app: &DesignApp, params: Value) -> Dialog {
    let mut d = Dialog::new("frameSize", params);
    let (horizontal, vertical) =
        app.session.active().map(|st| (st.doc.settings.horizontal_units, st.doc.settings.vertical_units)).unwrap_or((Unit::Picas, Unit::Picas));
    for (key, unit) in [("width", horizontal), ("height", vertical)] {
        if let Some(value) = d.fields.get(key).and_then(Value::as_f64) {
            d.fields.insert(key.into(), json!(format_measure(value, unit)));
        }
    }
    d.unit = horizontal;
    d.vertical_unit = Some(vertical);
    d
}

#[cfg(test)]
mod ruler_review31_tests {
    use super::*;
    #[test]
    fn rectangle_bare_dimensions_use_separate_rulers() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let settings = &mut std::sync::Arc::make_mut(&mut app.session.doc_mut().unwrap().doc).settings;
        settings.horizontal_units = Unit::Millimeters;
        settings.vertical_units = Unit::Inches;
        let mut dialog = frame_size_dialog(&app, json!({"width":72,"height":72,"shape":"rectangle","content":"unassigned"}));
        assert!((dialog.m("width").unwrap() - 72.).abs() < 0.01);
        assert!((dialog.m_in("height", dialog.vertical_unit.unwrap()).unwrap() - 72.).abs() < 0.01);
        dialog.fields.insert("width".into(), json!("10"));
        dialog.fields.insert("height".into(), json!("2"));
        app.ui.dialog = Some(dialog);
        let created = confirm(&mut app).unwrap();
        let item = app.session.doc().unwrap().doc.item(pagenor_doc::ItemId(created["id"].as_u64().unwrap())).unwrap();
        assert!((item.bounds().width() - 10. * pagenor_geom::units::PT_PER_MM).abs() < 0.01);
        assert!((item.bounds().height() - 144.).abs() < 0.01);
    }
}

#[cfg(test)]
mod contact_sheet_review31_tests {
    use super::*;
    #[test]
    fn file_actions_are_reachable_and_contact_sheet_is_undoable() {
        let file = crate::menus::MENUS.iter().find(|(name, _)| *name == "File").unwrap().1;
        for item in ["ui:app.newCover", "ui:app.contactSheet"] {
            assert!(file.contains(&item));
        }
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        assert!(!crate::menus::enabled(&app, "app.contactSheet"));
        app.run("file.new", json!({})).unwrap();
        let bytes = pagenor_render::Rendered { width: 8, height: 8, pixels: [30, 80, 140, 255].repeat(64) }.to_png();
        let source = json!({"name":"owned.png","base64":pagenor_engine::cmd::base64_encode(&bytes)});
        app.run("place.load", json!({"files":[source.clone(),source.clone(),source]})).unwrap();
        app.canvas_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0)));
        assert!(crate::menus::enabled(&app, "app.contactSheet"));
        app.run("app.contactSheet", json!({})).unwrap();
        app.ui.dialog.as_mut().unwrap().fields.insert("columns".into(), json!("2"));
        app.ui.dialog.as_mut().unwrap().fields.insert("rows".into(), json!("1"));
        confirm(&mut app).unwrap();
        assert_eq!(app.session.doc().unwrap().doc.page_count(), 3);
        assert_eq!(crate::canvas::current_page(&app), Some(1));
        assert!(app.session.loaded.is_none());
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(app.session.doc().unwrap().doc.page_count(), 1);
    }
}

#[cfg(test)]
mod upstream_review11_color_tests {
    use super::*;
    /// The Color Picker reopens on the component it was left on, and the choice survives the
    /// preferences file; an opener that names a component still gets it.
    #[test]
    fn the_color_picker_remembers_its_component() {
        use egui_kittest::kittest::Queryable;
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect": [72, 72, 200, 200], "shape": "rectangle"})).unwrap();
        assert_eq!(app.ui.color_picker_component, "r", "R at first, as before");
        app.ui.dialog = Some(Dialog::new("colorPicker", json!({"target": "fill", "hex": "#7c1315", "text": false})));
        let mut h = crate::test_window::open(app, egui::vec2(1400.0, 900.0));
        h.run_steps(3);
        assert_eq!(h.state().app.ui.dialog.as_ref().unwrap().s("component"), "r");
        h.get_by_role_and_label(egui::accesskit::Role::RadioButton, "H:").click();
        h.run_steps(2);
        assert_eq!(h.state().app.ui.dialog.as_ref().unwrap().s("component"), "h");
        assert_eq!(h.state().app.ui.color_picker_component, "h", "the choice is kept outside the dialog");
        h.get_by_label("Cancel").click();
        h.run_steps(2);
        assert!(h.state().app.ui.dialog.is_none());
        // Reopened: H, not R.
        h.state_mut().app.ui.dialog = Some(Dialog::new("colorPicker", json!({"target": "fill", "hex": "#7c1315", "text": false})));
        h.run_steps(3);
        assert_eq!(h.state().app.ui.dialog.as_ref().unwrap().s("component"), "h");
        h.get_by_label("Cancel").click();
        h.run_steps(2);
        // An opener's own choice wins.
        h.state_mut().app.ui.dialog = Some(Dialog::new("colorPicker", json!({"target": "fill", "hex": "#7c1315", "text": false, "component": "l"})));
        h.run_steps(3);
        assert_eq!(h.state().app.ui.dialog.as_ref().unwrap().s("component"), "l");
        // Saved with the preferences, and read back; a file without it is R.
        let saved = serde_json::to_vec(&h.state().app.ui).unwrap();
        assert_eq!(crate::UiState::from_preferences_json(&saved).unwrap().color_picker_component, "h");
        assert_eq!(crate::UiState::from_preferences_json(b"{}").unwrap().color_picker_component, "r");
    }
}

#[cfg(test)]
mod upstream_review11_setup_units_tests {
    use super::*;
    #[test]
    fn equivalent_size_units_preserve_mixed_page_sizes() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"pages":3})).unwrap();
        app.run("layout.pageSize", json!({"pages":[2],"width":300,"height":400})).unwrap();
        let before = app.session.active().unwrap().doc.spreads.iter().flat_map(|s| s.pages.iter().map(|p| (p.width, p.height))).collect::<Vec<_>>();
        open_document_setup(&mut app);
        let mut d = app.ui.dialog.take().unwrap();
        for key in ["width", "height"] {
            let pts = setup_measure(&d, key).unwrap();
            d.fields.insert(key.into(), json!(format!("{} mm", pts * 25.4 / 72.0)));
        }
        confirm_document_setup(&mut app, &d).unwrap();
        let after = app.session.active().unwrap().doc.spreads.iter().flat_map(|s| s.pages.iter().map(|p| (p.width, p.height))).collect::<Vec<_>>();
        assert_eq!(before, after);
    }
}

#[cfg(test)]
mod queued_find_tests {
    use super::scrolling_dialog_tests::{dialog_context, dialog_frame};
    use super::*;

    #[test]
    fn find_next_brings_the_text_it_found_into_view() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"preset": "A4", "pages": 5, "facingPages": false})).unwrap();
        app.canvas_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 800.0)));
        app.run("frame.create", json!({"spread": 4, "rect": [72, 72, 300, 200], "content": "text", "text": "zebra"})).unwrap();
        app.run("selection.set", json!({"ids": []})).unwrap();
        crate::canvas::go_to_page(&mut app, 0);
        let spread = |app: &DesignApp| crate::canvas::current_spread(app);
        assert_eq!(spread(&app), Some(pagenor_doc::SpreadRef::Doc(0)));
        let hit = app.run("find.next", json!({"find": "zebra", "scope": "document"})).unwrap();
        assert_eq!(hit["start"], 0);
        assert_eq!(spread(&app), Some(pagenor_doc::SpreadRef::Doc(4)), "the view went to the page with the match");
    }

    #[test]
    fn enter_in_find_change_finds_the_next_match_and_changes_nothing() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let sid = app.run("frame.create", json!({"rect": [36, 36, 300, 200], "content": "text", "text": "red and red"})).unwrap()["story"].clone();
        app.run("selection.set", json!({"ids": []})).unwrap();
        app.run("app.findChange", json!({})).unwrap();
        app.ui.dialog.as_mut().unwrap().fields.insert("find".into(), json!("red"));
        let ctx = dialog_context("en");
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1178.0, 814.0));
        dialog_frame(&mut app, &ctx, screen, vec![]);
        let enter = egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        dialog_frame(&mut app, &ctx, screen, vec![enter]);
        assert_eq!(app.ui.dialog.as_ref().map(|d| d.id.as_str()), Some("findChange"), "the dialog stays open");
        let st = app.session.doc().unwrap();
        assert_eq!(st.doc.story(pagenor_doc::StoryId(sid.as_u64().unwrap())).unwrap().text, "red and red", "nothing changed");
        assert_eq!(st.selection.text.map(|t| t.range()), Some(0..3), "the first match is selected");
        // With a modifier, Enter is Find Next too, never OK (Change All).
        for (modifiers, range) in [(egui::Modifiers::COMMAND, 8..11), (egui::Modifiers::SHIFT, 8..11)] {
            let enter = egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers };
            dialog_frame(&mut app, &ctx, screen, vec![enter]);
            assert!(app.ui.dialog.is_some(), "{modifiers:?}+Enter does not confirm the dialog");
            assert_eq!(app.session.doc().unwrap().selection.text.map(|t| t.range()), Some(range), "{modifiers:?}+Enter");
        }
        let text = &app.session.doc().unwrap().doc.story(pagenor_doc::StoryId(sid.as_u64().unwrap())).unwrap().text;
        assert_eq!(text, "red and red", "nothing changed");
    }

    #[test]
    fn find_next_shows_a_match_on_a_parent_page_with_its_selection() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"pages": 2})).unwrap();
        app.canvas_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 800.0)));
        let r = app
            .run("frame.create", json!({"spread": {"kind": "parent", "index": 0}, "rect": [72, 72, 300, 200], "content": "text", "text": "zebra"}))
            .unwrap();
        let sid = r["story"].as_u64().unwrap();
        app.run("selection.set", json!({"ids": []})).unwrap();
        assert!(!app.session.doc().unwrap().editing_parents);
        app.run("find.next", json!({"find": "zebra"})).unwrap();
        let st = app.session.doc().unwrap();
        assert!(st.editing_parents, "the parent page is shown");
        assert_eq!(st.selection.text.map(|t| (t.story.0, t.range())), Some((sid, 0..5)), "the match stays selected");
        // Back on a document page's text, parent editing ends and that match stays selected.
        let r = app.run("frame.create", json!({"spread": 0, "rect": [72, 72, 300, 200], "content": "text", "text": "zebra"})).unwrap();
        let doc_sid = r["story"].as_u64().unwrap();
        app.run("selection.set", json!({"ids": []})).unwrap();
        app.run("layout.parents.edit", json!({"on": true})).unwrap();
        app.run("text.select", json!({"story": sid, "anchor": 5, "focus": 5})).unwrap();
        app.run("find.next", json!({"find": "zebra"})).unwrap();
        let st = app.session.doc().unwrap();
        assert!(!st.editing_parents);
        assert_eq!(st.selection.text.map(|t| (t.story.0, t.range())), Some((doc_sid, 0..5)));
    }

    /// Showing a match on a parent page (or back on a document page) keeps the search's place: each
    /// match is found once, then Find Next reports no more.
    #[test]
    fn find_next_goes_on_after_switching_to_and_from_the_parent_pages() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"pages": 2})).unwrap();
        app.canvas_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 800.0)));
        let r = app
            .run("frame.create", json!({"spread": {"kind": "parent", "index": 0}, "rect": [72, 72, 300, 200], "content": "text", "text": "zebra"}))
            .unwrap();
        let parent_sid = r["story"].as_u64().unwrap();
        app.run("selection.set", json!({"ids": []})).unwrap();
        let found = |app: &mut DesignApp| {
            let mut stories = vec![];
            for _ in 0..4 {
                if app.run("find.next", json!({"find": "zebra"})).unwrap().is_null() {
                    break;
                }
                stories.push(app.session.doc().unwrap().selection.text.unwrap().story.0);
            }
            stories
        };
        assert_eq!(found(&mut app), vec![parent_sid], "a lone match on a parent page is found once");

        app.run("layout.parents.edit", json!({"on": false})).unwrap();
        let r = app.run("frame.create", json!({"spread": 0, "rect": [72, 72, 300, 200], "content": "text", "text": "zebra"})).unwrap();
        let doc_sid = r["story"].as_u64().unwrap();
        app.run("selection.set", json!({"ids": []})).unwrap();
        let mut stories = found(&mut app);
        stories.sort_unstable();
        let mut both = vec![parent_sid, doc_sid];
        both.sort_unstable();
        assert_eq!(stories, both, "matches on a parent and a document page are each found once, then no more");
    }

    /// Enter in Object mode runs Find All, the search that mode has.
    #[test]
    fn enter_in_find_change_object_mode_finds_all() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect": [36, 36, 200, 200], "content": "text", "text": "a"})).unwrap();
        app.run("selection.set", json!({"ids": []})).unwrap();
        app.run("app.findChange", json!({})).unwrap();
        app.ui.dialog.as_mut().unwrap().fields.insert("objectMode".into(), json!(true));
        let ctx = dialog_context("en");
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1178.0, 814.0));
        dialog_frame(&mut app, &ctx, screen, vec![]);
        let enter = egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        dialog_frame(&mut app, &ctx, screen, vec![enter]);
        let d = app.ui.dialog.as_ref().expect("the dialog stays open");
        assert_eq!(d.s("status"), "1 found");
    }

    /// Enter in Find what finds the next match and leaves the field focused, to refine the search.
    #[test]
    fn enter_in_find_what_keeps_the_field_focused() {
        use egui_kittest::{Harness, kittest::Queryable};
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect": [36, 36, 400, 300], "content": "text", "text": "red and red"})).unwrap();
        app.run("selection.set", json!({"ids": []})).unwrap();
        app.run("app.findChange", json!({})).unwrap();
        if let Some(d) = app.ui.dialog.as_mut() {
            d.fields.insert("find".into(), json!("red"));
        }
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 900.0)).build_ui_state(
            |ui, app: &mut DesignApp| {
                let key = egui::Id::new("find_focus_test_fonts");
                if ui.data(|d| d.get_temp::<bool>(key)).is_none() {
                    crate::theme::install_fonts(ui.ctx(), "");
                    ui.data_mut(|d| d.insert_temp(key, true));
                    return;
                }
                show(app, ui.ctx());
            },
            app,
        );
        h.run_steps(4);
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Find what:").click();
        h.run_steps(2);
        assert!(h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Find what:").is_focused());
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        assert_eq!(h.state().session.doc().unwrap().selection.text.map(|t| t.range()), Some(0..3), "Enter found the first match");
        assert!(h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Find what:").is_focused(), "the field keeps focus");
    }
}

#[cfg(test)]
mod queued_dialog_tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};
    fn fixture(app: DesignApp) -> Harness<'static, DesignApp> {
        let builder = Harness::builder().with_size(egui::vec2(1100.0, 850.0));
        let builder = if std::env::var_os("PAGENOR_QUEUED_VISUALS").is_some() { builder.wgpu() } else { builder };
        let mut ready = false;
        let mut h = builder.build_ui_state(
            move |ui, app: &mut DesignApp| {
                if !ready {
                    crate::theme::install_fonts(ui.ctx(), "");
                    crate::theme::apply(ui.ctx(), &crate::theme::Tokens::for_brightness(Default::default()));
                    ready = true;
                    return;
                }
                show(app, ui.ctx());
            },
            app,
        );
        h.input_mut().max_texture_side = Some(8192);
        h.run_steps(4);
        h
    }
    fn capture(h: &mut Harness<'_, DesignApp>, name: &str) {
        if let Some(dir) = std::env::var_os("PAGENOR_QUEUED_VISUALS") {
            let path = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&path).unwrap();
            h.render().unwrap().save(path.join(format!("{name}.png"))).unwrap();
        }
    }
    #[test]
    fn keep_previous_local_and_style_controls_roundtrip_and_are_undoable() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), Default::default());
        app.run("file.new", json!({})).unwrap();
        let r = app.run("frame.create", json!({"rect":[72,72,300,300],"content":"text","text":"Heading\nBody"})).unwrap();
        let sid = pagenor_doc::StoryId(r["story"].as_u64().unwrap());
        app.run("text.select", json!({"story":sid.0,"anchor":0,"focus":0})).unwrap();
        app.run("app.keepOptionsDialog", json!({})).unwrap();
        let mut h = fixture(app);
        h.get_by_label("Keep with Previous").click();
        h.run_steps(3);
        capture(&mut h, "keep-options");
        confirm(h.state_mut()).unwrap();
        assert_eq!(h.state().session.doc().unwrap().doc.story(sid).unwrap().paras[0].para.keep_with_previous, Some(true));
        let before = h.state().session.doc().unwrap().doc.clone();
        let back = pagenor_format::load(&pagenor_format::save(&before).unwrap()).unwrap();
        assert_eq!(back.story(sid).unwrap().paras[0].para.keep_with_previous, Some(true));
        h.state_mut().run("edit.undo", json!({})).unwrap();
        assert_ne!(h.state().session.doc().unwrap().doc.story(sid).unwrap().paras[0].para.keep_with_previous, Some(true));
        open_style_options(h.state_mut(), true, pagenor_doc::BASIC_PARAGRAPH);
        h.state_mut().ui.dialog.as_mut().unwrap().fields.insert("section".into(), json!("keep"));
        h.run_steps(3);
        let _ = h.get_by_label("Keep with Previous");
        capture(&mut h, "paragraph-style-keep");
    }
    #[test]
    fn empty_fitting_dialog_roundtrips_and_refuses_a_changed_target() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), Default::default());
        app.run("file.new", json!({})).unwrap();
        let r = app.run("frame.create", json!({"rect":[100,100,300,300]})).unwrap();
        let id = pagenor_doc::ItemId(r["id"].as_u64().unwrap());
        app.run("object.fittingOptions", json!({"fitting":"fitProportionally","autoFit":true,"align":0,"crop":[1,2,3,4]})).unwrap();
        app.run("app.fittingOptions", json!({})).unwrap();
        let mut h = fixture(app);
        let _ = h.get_by_label("Auto-Fit");
        capture(&mut h, "empty-frame-fitting");
        confirm(h.state_mut()).unwrap();
        let f = h.state().session.doc().unwrap().doc.item(id).unwrap().empty_fitting.unwrap();
        assert_eq!(f.crop, [1.0, 2.0, 3.0, 4.0]);
        assert!(f.auto_fit);
        h.state_mut().run("app.fittingOptions", json!({})).unwrap();
        h.state_mut().run("selection.set", json!({"ids":[]})).unwrap();
        let before = h.state().session.doc().unwrap().doc.clone();
        assert!(confirm(h.state_mut()).is_err());
        assert!(std::sync::Arc::ptr_eq(&before, &h.state().session.doc().unwrap().doc));
    }
    #[test]
    fn upstream_fitting_uses_ruler_units_for_bare_crop_values() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), Default::default());
        app.run("file.new", json!({})).unwrap();
        app.run("document.preferences", json!({"horizontalUnits":"millimeters"})).unwrap();
        let frame = app.run("frame.create", json!({"rect":[100,100,300,300]})).unwrap();
        let id = pagenor_doc::ItemId(frame["id"].as_u64().unwrap());
        app.run("object.fittingOptions", json!({"crop":[1,2,3,4]})).unwrap();
        app.run("app.fittingOptions", json!({})).unwrap();
        assert_eq!(app.ui.dialog.as_ref().unwrap().unit, pagenor_geom::Unit::Millimeters);
        let mut h = fixture(app);
        h.state_mut().ui.dialog.as_mut().unwrap().fields.insert("cropTop".into(), json!("2"));
        h.run_steps(3);
        capture(&mut h, "fitting-ruler-units");
        confirm(h.state_mut()).unwrap();
        let crop = h.state().session.doc().unwrap().doc.item(id).unwrap().empty_fitting.unwrap().crop;
        assert!((crop[0] - 2.0 * pagenor_geom::units::PT_PER_MM).abs() < 1e-6);
    }
    #[test]
    fn upstream_justification_controls_remain_visible_in_compact_dialog() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), Default::default());
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect":[36,36,300,300],"content":"text","text":"Alignment controls"})).unwrap();
        app.run("app.justificationDialog", json!({})).unwrap();
        let mut h = fixture(app);
        let _ = h.get_by_label("World-Ready Paragraph Composer");
        capture(&mut h, "justification-compact");
    }
}

#[cfg(test)]
#[path = "dialogs/style_fields_tests.rs"]
mod style_fields_tests;

#[cfg(test)]
mod special_picker_regressions {
    use super::*;
    #[test]
    fn picker_tokens_escape_dangling_prefixes_at_unicode_carets() {
        for (seed, code, grep, want) in
            [("తెలుగు ^", "^p", false, "తెలుగు ^^^p"), ("x\\", r"\t", true, r"x\\\t"), ("x~", "~N", true, r"x\~~N"), ("x^^", "^t", false, "x^^^t")]
        {
            let mut text = seed.to_owned();
            let at = text.len();
            let next = insert_special_token(&mut text, at, code, grep);
            assert_eq!(text, want);
            assert_eq!(next, text.len());
        }
        let mut text = "తెలుగు".to_owned();
        let next = insert_special_token(&mut text, 2, "^t", false);
        assert_eq!(next, 2);
        assert!(text.starts_with("^tతెలుగు"));
    }
}

#[cfg(test)]
mod footnote_dialog_size_tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};
    #[test]
    fn footnote_options_tabs_keep_footer_fixed_in_small_and_large_windows() {
        for size in [egui::vec2(1100.0, 900.0), egui::vec2(700.0, 600.0)] {
            let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
            app.run("file.new", json!({})).unwrap();
            app.ui.dialog = Some(Dialog::new("footnoteOptions", json!({})));
            let before = app.session.doc().unwrap().doc.clone();
            let mut h = Harness::builder().with_size(size).build_ui_state(
                |ui, app: &mut DesignApp| {
                    let ready = egui::Id::new("p11_80_fixture_fonts");
                    if !ui.ctx().data(|d| d.get_temp::<bool>(ready)).unwrap_or(false) {
                        crate::theme::install_fonts(ui.ctx(), "");
                        ui.ctx().data_mut(|d| d.insert_temp(ready, true));
                        return;
                    }
                    show(app, ui.ctx());
                },
                app,
            );
            h.run_steps(6);
            let footer = |h: &Harness<'_, DesignApp>| {
                (
                    h.get_by_role_and_label(egui::accesskit::Role::Button, "  OK  ").rect(),
                    h.get_by_role_and_label(egui::accesskit::Role::Button, "Cancel").rect(),
                )
            };
            let initial = footer(&h);
            for label in ["Layout", "Numbering and Formatting", "Layout", "Numbering and Formatting"] {
                h.get_by_label(label).click();
                h.run_steps(5);
                let current = footer(&h);
                assert_eq!(current, initial, "{label} at {size:?}");
                assert!(current.1.bottom() <= size.y && current.1.right() <= size.x);
            }
            cancel(h.state_mut());
            assert_eq!(h.state().session.doc().unwrap().doc, before);
        }
    }
}

#[cfg(test)]
mod find_mode_default_tests {
    use super::*;
    use egui_kittest::{
        Harness,
        kittest::{NodeT, Queryable},
    };
    #[test]
    fn find_case_box_tracks_mode_until_user_overrides_it() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect":[36,36,400,300],"content":"text","text":"und Haus"})).unwrap();
        app.ui.dialog = Some(Dialog::new("findChange", json!({"find":"haus"})));
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 900.0)).build_ui_state(
            |ui, app: &mut DesignApp| {
                let ready = egui::Id::new("p11_80_fixture_fonts");
                if !ui.ctx().data(|d| d.get_temp::<bool>(ready)).unwrap_or(false) {
                    crate::theme::install_fonts(ui.ctx(), "");
                    ui.ctx().data_mut(|d| d.insert_temp(ready, true));
                    return;
                }
                show(app, ui.ctx());
            },
            app,
        );
        h.run_steps(6);
        h.get_by_label("Count").click();
        h.run_steps(3);
        assert_eq!(h.state().ui.dialog.as_ref().unwrap().s("status"), "1 match(es)");
        h.state_mut().ui.dialog.as_mut().unwrap().fields.insert("grep".into(), json!(true));
        h.run_steps(4);
        let toggled = h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Case sensitive").accesskit_node().toggled();
        assert_eq!(toggled, Some(egui::accesskit::Toggled::True));
        h.get_by_label("Count").click();
        h.run_steps(3);
        assert_eq!(h.state().ui.dialog.as_ref().unwrap().s("status"), "0 match(es)");
        h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Case sensitive").click();
        h.run_steps(3);
        h.get_by_label("Count").click();
        h.run_steps(3);
        assert_eq!(h.state().ui.dialog.as_ref().unwrap().s("status"), "1 match(es)");
        assert_eq!(find_change_params(h.state().ui.dialog.as_ref().unwrap())["caseSensitive"], false);
    }
}

#[cfg(test)]
mod drop_cap_draft81_tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};
    fn harness(mut app: DesignApp) -> Harness<'static, DesignApp> {
        open_style_options(&mut app, true, "Cap draft");
        app.ui.dialog.as_mut().unwrap().fields.insert("section".into(), json!("nested"));
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 900.0)).build_ui_state(
            |ui, app: &mut DesignApp| {
                let key = egui::Id::new("drop81_fonts");
                if !ui.ctx().data(|d| d.get_temp::<bool>(key)).unwrap_or(false) {
                    crate::theme::install_fonts(ui.ctx(), "");
                    ui.ctx().data_mut(|d| d.insert_temp(key, true));
                    return;
                }
                show(app, ui.ctx());
            },
            app,
        );
        h.run_steps(5);
        h
    }
    fn edit(h: &mut Harness<'_, DesignApp>, label: &str, value: &str) {
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, label).focus();
        h.run_steps(1);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.event(egui::Event::Text(value.into()));
        h.run_steps(1);
        h.get_by_label("Drop Caps and Nested Styles").click();
        h.run_steps(3);
    }
    #[test]
    fn generated_drop_cap_character_draft_restores_and_manual_edits_win() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("style.paragraph.create", json!({"name":"Cap draft","para":{"dropCapLines":0,"dropCapChars":0}})).unwrap();
        let before = app.session.doc().unwrap().doc.clone();
        let mut h = harness(app);
        edit(&mut h, "Lines:", "3");
        assert_eq!(h.state().ui.dialog.as_ref().unwrap().fields["p.dropCapChars"], 1);
        edit(&mut h, "Lines:", "0");
        assert!(!h.state().ui.dialog.as_ref().unwrap().fields.contains_key("p.dropCapChars"));
        edit(&mut h, "Lines:", "3");
        edit(&mut h, "Characters:", "2");
        edit(&mut h, "Lines:", "0");
        assert_eq!(h.state().ui.dialog.as_ref().unwrap().fields["p.dropCapChars"], 2);
        assert_eq!(h.state().session.doc().unwrap().doc, before, "draft edits do not change the document");
        confirm(h.state_mut()).unwrap();
        let style = h.state().session.doc().unwrap().doc.styles.para("Cap draft").unwrap();
        assert_eq!(style.para.drop_cap_lines, Some(0));
        assert_eq!(style.para.drop_cap_chars, Some(2));
        h.state_mut().run("edit.undo", json!({})).unwrap();
        assert_eq!(h.state().session.doc().unwrap().doc, before);
        open_style_options(h.state_mut(), true, "Cap draft");
        h.state_mut().ui.dialog.as_mut().unwrap().fields.insert("section".into(), json!("nested"));
        h.run_steps(3);
        edit(&mut h, "Lines:", "3");
        cancel(h.state_mut());
        assert_eq!(h.state().session.doc().unwrap().doc, before, "cancel keeps the original style");
    }
}
