//! Real UI editing of sparse styles; no direct draft injection for the actions under test.
use super::*;
use crate::test_window::{self, Window, click_at};
use egui::{accesskit::Role, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use pagenor_doc::{CharacterStyle, Leading};

fn fixture() -> Harness<'static, Window> {
    let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({})).unwrap();
    app.run(
        "style.character.create",
        json!({"name":"Sparse","chars":{
        "fontFamily":pagenor_fonts::DEFAULT_FAMILY,"fontStyle":"Italic","leading":{"kind":"points","value":18},"kerning":{"kind":"metrics"}}}),
    )
    .unwrap();
    app.run("frame.create", json!({"rect":[72,72,400,250],"content":"text","text":"Synthetic style text"})).unwrap();
    let mut h = test_window::open(app, vec2(1440.0, 900.0));
    h.state_mut().app.ui.dialog = Some(Dialog::new("characterStyleOptions", json!({"name":"Sparse","section":"chars","preview":false})));
    h.run_steps(8);
    h
}
fn style(h: &Harness<'static, Window>) -> CharacterStyle {
    h.state().app.session.doc().unwrap().doc.styles.char_style("Sparse").unwrap().clone()
}
fn open_leading(h: &mut Harness<'static, Window>) {
    let at = h.get_by_label("Leading Presets").rect().center();
    click_at(h, at);
    h.run_steps(3);
}
fn pick(h: &mut Harness<'static, Window>, label: &str) {
    let at = h.get_by_label(label).rect().center();
    click_at(h, at);
    h.run_steps(4);
}
fn editor(h: &Harness<'static, Window>, value: &str) -> egui::Rect {
    h.get_by(|n| n.role() == Role::TextInput && n.value().as_deref() == Some(value)).rect()
}
fn replace(h: &mut Harness<'static, Window>, shown: &str, text: &str) {
    click_at(h, editor(h, shown).center());
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    if text.is_empty() {
        h.key_press(egui::Key::Backspace);
    } else {
        h.event(egui::Event::Text(text.into()));
    }
    h.run_steps(1);
}
fn ok(h: &mut Harness<'static, Window>, one_frame: bool) {
    let p = h.get_by(|n| n.role() == Role::Button && n.label().is_some_and(|l| l.trim() == "OK")).rect().center();
    if one_frame {
        h.event(egui::Event::PointerMoved(p));
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        }
        h.step();
    } else {
        click_at(h, p);
    }
    h.run_steps(5);
}

#[test]
fn style_leading_distinguishes_auto_inherit_and_points_and_commits_one_undo_step() {
    let mut h = fixture();
    let before = style(&h);
    let undo = h.state().app.session.doc().unwrap().history.undo.len();
    open_leading(&mut h);
    pick(&mut h, "Auto");
    assert!(editor(&h, "Auto").is_positive());
    assert!(h.state().app.ui.dialog.is_some());
    assert_eq!(style(&h), before);
    replace(&mut h, "Auto", "");
    h.key_press(egui::Key::Tab);
    h.run_steps(3);
    assert!(editor(&h, "—").is_positive());
    assert!(h.state().app.ui.dialog.as_ref().unwrap().fields.get("c.leading").unwrap().is_null());
    open_leading(&mut h);
    pick(&mut h, "24 pt");
    assert!(editor(&h, "24 pt").is_positive());
    ok(&mut h, false);
    assert!(h.state().app.ui.dialog.is_none());
    let after = style(&h);
    assert_eq!(after.chars.leading, Some(Leading::Points(24.0)));
    assert_eq!(after.chars.font_style, before.chars.font_style);
    assert_eq!(h.state().app.session.doc().unwrap().history.undo.len(), undo + 1);
    h.state_mut().app.run("edit.undo", json!({})).unwrap();
    assert_eq!(style(&h), before);
}

#[test]
fn style_leading_menu_owns_enter_escape_and_sparse_clear() {
    let mut h = fixture();
    open_leading(&mut h);
    h.key_press(egui::Key::ArrowUp);
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert!(h.state().app.ui.dialog.is_some());
    assert!(editor(&h, "14 pt").is_positive());
    open_leading(&mut h);
    h.key_press(egui::Key::Escape);
    h.run_steps(4);
    assert!(h.state().app.ui.dialog.is_some());
    assert!(!egui::Popup::is_any_open(&h.ctx));
    open_leading(&mut h);
    pick(&mut h, "— (Clear)");
    ok(&mut h, false);
    assert!(style(&h).chars.leading.is_none());
}

#[test]
fn paragraph_leading_offers_auto_without_an_unset_choice() {
    let mut h = fixture();
    h.state_mut().app.ui.dialog =
        Some(Dialog::new("paragraphStyleOptions", json!({"name":pagenor_doc::BASIC_PARAGRAPH,"section":"chars","preview":false})));
    h.run_steps(6);
    assert!(editor(&h, "Auto").is_positive());
    open_leading(&mut h);
    assert!(h.query_by_label("— (Clear)").is_none());
    pick(&mut h, "18 pt");
    assert!(editor(&h, "18 pt").is_positive());
    open_leading(&mut h);
    pick(&mut h, "Auto");
    assert!(editor(&h, "Auto").is_positive());
}

#[test]
fn style_clear_font_family_retains_an_independently_specified_italic_style() {
    let mut h = fixture();
    let before = style(&h);
    pick(&mut h, "×");
    assert!(editor(&h, "Italic").is_positive());
    ok(&mut h, false);
    let after = style(&h);
    assert!(after.chars.font_family.is_none());
    assert_eq!(after.chars.font_style, before.chars.font_style);
    assert_eq!(after.chars.leading, before.chars.leading);
}

#[test]
fn style_number_partial_expression_never_commits_its_valid_prefix() {
    let mut h = fixture();
    replace(&mut h, "18 pt", "12+");
    h.key_press(egui::Key::Tab);
    h.run_steps(3);
    assert!(editor(&h, "18 pt").is_positive());
    ok(&mut h, false);
    assert_eq!(style(&h).chars.leading, Some(Leading::Points(18.0)));
}

#[test]
fn style_number_is_flushed_before_a_same_frame_ok_click() {
    let mut h = fixture();
    replace(&mut h, "18 pt", "15");
    ok(&mut h, true);
    assert!(h.state().app.ui.dialog.is_none());
    assert_eq!(style(&h).chars.leading, Some(Leading::Points(15.0)));
}
