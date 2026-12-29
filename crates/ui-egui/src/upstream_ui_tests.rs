use super::*;
use crate::test_window;
use egui::vec2;
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
fn fixture() -> Harness<'static, test_window::Window> {
    fixture_at(0.25)
}
fn fixture_at(dt: f32) -> Harness<'static, test_window::Window> {
    let mut app = DesignApp::new(Session::new(), Services::default());
    app.run("file.new", json!({"facingPages":false,"pages":2})).unwrap();
    app.run("window.workspace", json!({"name":"Advanced"})).unwrap();
    let frame = app.run("frame.create", json!({"rect":[72,72,240,300],"content":"text","text":"Canvas text"})).unwrap();
    app.run("tool.select", json!({"tool":"selection"})).unwrap();
    app.run("selection.set", json!({"ids":[frame["id"]]})).unwrap();
    app.run("view.zoom", json!({"zoom":1.0})).unwrap();
    test_window::open_with_step_dt(app, egui::vec2(1440.0, 900.0), dt)
}
fn edit(h: &mut Harness<'static, test_window::Window>, value: &str) {
    let rect = h.get_by_label("Zoom").rect();
    test_window::click_at(h, rect.center());
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(value.into()));
    h.run_steps(3);
}
#[test]
fn upstream_zoom_typing_presets_and_cancel_preserve_canvas() {
    let mut h = fixture();
    let before = h.state().app.session.doc().unwrap().doc.clone();
    edit(&mut h, "137.5%");
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert!((h.state().app.view().unwrap().zoom - 1.375).abs() < 1e-9);
    edit(&mut h, "oops125");
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert!((h.state().app.view().unwrap().zoom - 1.375).abs() < 1e-9, "malformed numbers never change zoom");
    edit(&mut h, "800%");
    h.key_press(egui::Key::Escape);
    h.run_steps(4);
    assert!((h.state().app.view().unwrap().zoom - 1.375).abs() < 1e-9, "Escape cancels the draft");
    h.get_by_label("Zoom presets").click();
    h.run_steps(4);
    h.get_by_label("12.5%").click();
    h.run_steps(4);
    assert!((h.state().app.view().unwrap().zoom - 0.125).abs() < 1e-9);
    assert_eq!(
        serde_json::to_value(&*before).unwrap(),
        serde_json::to_value(&*h.state().app.session.doc().unwrap().doc).unwrap(),
        "zoom never edits content or geometry"
    );
}
#[test]
fn upstream_zoom_drafts_do_not_leak_between_documents_or_panes() {
    let mut h = fixture();
    edit(&mut h, "300%");
    h.state_mut().app.run("file.new", json!({"title":"Other"})).unwrap();
    h.run_steps(4);
    h.state_mut().app.run("view.zoom", json!({"zoom":0.75})).unwrap();
    h.run_steps(4);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert!((h.state().app.view().unwrap().zoom - 0.75).abs() < 1e-9);
    edit(&mut h, "350%");
    h.state_mut().app.run("window.split", json!({"on":true})).unwrap();
    h.state_mut().app.focus_pane = 1;
    h.state_mut().app.switch_pane(1);
    h.run_steps(4);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert_ne!(h.state().app.view().unwrap().zoom, 3.5);
    h.state_mut().app.focus_pane = 0;
    h.state_mut().app.switch_pane(0);
    h.run_steps(4);
    assert!((h.state().app.view().unwrap().zoom - 0.75).abs() < 1e-9);
}
#[test]
fn upstream_zoom_steps_do_not_nudge_selected_items() {
    let mut h = fixture();
    let before = h.state().app.session.doc().unwrap().doc.clone();
    edit(&mut h, "125%");
    h.key_press(egui::Key::ArrowUp);
    h.run_steps(4);
    assert!((h.state().app.view().unwrap().zoom - 1.26).abs() < 1e-9);
    assert_eq!(serde_json::to_value(&*before).unwrap(), serde_json::to_value(&*h.state().app.session.doc().unwrap().doc).unwrap());
}

#[test]
fn upstream_vertical_buttons_apply_once_and_undo_without_geometry_changes() {
    let mut h = fixture();
    let id = *h.state().app.session.doc().unwrap().selection.items.first().unwrap();
    let bounds = h.state().app.session.doc().unwrap().doc.item(id).unwrap().bounds();
    let history = h.state().app.session.doc().unwrap().history.undo.len();
    let button = h.get_by_label("Center text vertically").rect();
    assert!(crate::test_window::panel_rect(&h, "control_bar").contains_rect(button));
    h.get_by_label("Center text vertically").click();
    h.run_steps(4);
    let frame = h.state().app.session.doc().unwrap().doc.item(id).unwrap();
    assert_eq!(frame.text_frame().unwrap().options.vertical_justification, pagenor_doc::VerticalJustification::Center);
    assert_eq!(frame.bounds(), bounds);
    assert_eq!(h.state().app.session.doc().unwrap().history.undo.len(), history + 1);
    h.get_by_label("Center text vertically").click();
    h.run_steps(4);
    assert_eq!(h.state().app.session.doc().unwrap().history.undo.len(), history + 1, "re-click does not add undo");
    h.state_mut().app.run("edit.undo", json!({})).unwrap();
    h.run_steps(4);
    assert_eq!(
        h.state().app.session.doc().unwrap().doc.item(id).unwrap().text_frame().unwrap().options.vertical_justification,
        pagenor_doc::VerticalJustification::Top
    );
}
#[test]
fn upstream_vertical_buttons_are_disabled_for_nontext_and_empty_selection() {
    let mut h = fixture();
    h.state_mut().app.run("edit.deselectAll", json!({})).unwrap();
    h.run_steps(4);
    assert!(h.get_by_label("Center text vertically").accesskit_node().is_disabled());
    h.state_mut().app.run("frame.create", json!({"rect":[320,72,400,150]})).unwrap();
    h.run_steps(4);
    assert!(h.get_by_label("Center text vertically").accesskit_node().is_disabled());
}

#[test]
fn upstream_zoom_bounds_and_nonfinite_drafts_are_safe() {
    let mut h = fixture();
    for (text, expected) in [("99999%", 40.0), ("1%", 0.05), ("125%", 1.25), ("NaN", 1.25), ("inf", 1.25), ("125%%", 1.25), ("", 1.25)] {
        edit(&mut h, text);
        h.key_press(egui::Key::Enter);
        h.run_steps(4);
        assert!((h.state().app.view().unwrap().zoom - expected).abs() < 1e-9, "{text}");
    }
}
#[test]
fn upstream_vertical_mixed_selection_and_locked_frames_keep_undo_safe() {
    let mut h = fixture();
    let first = h.state().app.session.doc().unwrap().selection.items[0];
    let second =
        h.state_mut().app.run("frame.create", json!({"rect":[300,72,450,300],"content":"text","text":"Second"})).unwrap()["id"].as_u64().unwrap();
    h.state_mut().app.run("object.textFrameOptions", json!({"ids":[second],"verticalJustification":"bottom"})).unwrap();
    h.state_mut().app.run("selection.set", json!({"ids":[first.0,second]})).unwrap();
    h.run_steps(4);
    let old = h.state().app.session.doc().unwrap().history.undo.len();
    h.get_by_label("Center text vertically").click();
    h.run_steps(4);
    assert_eq!(h.state().app.session.doc().unwrap().history.undo.len(), old + 1);
    for id in [first, pagenor_doc::ItemId(second)] {
        assert_eq!(
            h.state().app.session.doc().unwrap().doc.item(id).unwrap().text_frame().unwrap().options.vertical_justification,
            pagenor_doc::VerticalJustification::Center
        );
    }
    h.state_mut().app.run("edit.undo", json!({})).unwrap();
    h.run_steps(4);
    assert_eq!(
        h.state().app.session.doc().unwrap().doc.item(first).unwrap().text_frame().unwrap().options.vertical_justification,
        pagenor_doc::VerticalJustification::Top
    );
    assert_eq!(
        h.state().app.session.doc().unwrap().doc.item(pagenor_doc::ItemId(second)).unwrap().text_frame().unwrap().options.vertical_justification,
        pagenor_doc::VerticalJustification::Bottom
    );
    h.state_mut()
        .app
        .session
        .edit(|doc, _| {
            doc.item_mut(first).unwrap().locked = true;
            Ok(json!(null))
        })
        .unwrap();
    h.run_steps(4);
    assert!(h.get_by_label("Center text vertically").accesskit_node().is_disabled());
}

#[test]
fn upstream_zoom_and_alignment_keyboard_actions_do_not_reach_canvas() {
    let mut h = fixture();
    let before = h.state().app.session.doc().unwrap().doc.clone();
    let selected = h.state().app.session.doc().unwrap().selection.items.clone();
    h.get_by_label("Zoom").focus();
    h.run_steps(4);
    h.event(egui::Event::Text("150%".into()));
    h.run_steps(4);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert_eq!(h.get_by_label("Zoom").value().as_deref(), Some("150%"));
    h.get_by_label("Zoom").focus();
    h.run_steps(4);
    h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::ArrowDown);
    h.run_steps(4);
    h.key_press(egui::Key::ArrowDown);
    h.run_steps(4);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert_eq!(h.state().app.session.doc().unwrap().selection.items, selected);
    assert_eq!(
        serde_json::to_value(&*before).unwrap(),
        serde_json::to_value(&*h.state().app.session.doc().unwrap().doc).unwrap(),
        "menu navigation cannot nudge selected frames"
    );
    h.get_by_label("Center text vertically").focus();
    h.run_steps(4);
    h.key_press(egui::Key::Space);
    h.run_steps(4);
    assert_eq!(
        h.state().app.session.doc().unwrap().doc.item(selected[0]).unwrap().text_frame().unwrap().options.vertical_justification,
        pagenor_doc::VerticalJustification::Center
    );
}

fn character_scale_harness() -> Harness<'static, DesignApp> {
    let mut app = DesignApp::new(Session::new(), Services::default());
    app.run("file.new", json!({})).unwrap();
    let f = app.run("frame.create", json!({"rect":[72,72,240,300],"content":"text","text":"Scale Telugu తెలుగు"})).unwrap();
    app.run("selection.set", json!({"ids":[f["id"]]})).unwrap();
    app.run("type.char", json!({"attrs":{"hScale":0.86,"vScale":1.24}})).unwrap();
    let mut h = Harness::builder().with_size(vec2(320.0, 1400.0)).build_ui_state(
        |ui, app: &mut DesignApp| {
            crate::panels::properties::character_panel(app, ui);
        },
        app,
    );
    h.run_steps(4);
    h
}

#[test]
fn character_scale_controls_commit_independently_and_undo() {
    let mut h = character_scale_harness();
    for (label, value, key, expected) in [("Horizontal Scale", "75%", "hScale", 0.75), ("Vertical Scale", "125%", "vScale", 1.25)] {
        let at = h.get_by_role_and_label(egui::accesskit::Role::TextInput, label).rect().center();
        h.hover_at(at);
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.step();
        }
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.event(egui::Event::Text(value.into()));
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        assert_eq!(h.state_mut().run("type.selectionAttrs", json!({})).unwrap()["chars"][key], expected);
    }
    h.state_mut().run("edit.undo", json!({})).unwrap();
    let attrs = h.state_mut().run("type.selectionAttrs", json!({})).unwrap();
    assert_eq!(attrs["chars"]["hScale"], 0.75);
    assert_eq!(attrs["chars"]["vScale"], 1.24);
}

#[test]
fn character_scale_draft_cannot_apply_to_a_different_document() {
    let mut h = character_scale_harness();
    let before = h.state().session.doc().unwrap().doc.clone();
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Horizontal Scale").focus();
    h.step();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("75%".into()));
    h.step();
    h.state_mut().run("file.new", json!({"title":"Other document"})).unwrap();
    h.state_mut().run("frame.create", json!({"rect":[72,72,240,300],"content":"text","text":"Unchanged"})).unwrap();
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state_mut().run("type.selectionAttrs", json!({})).unwrap()["chars"]["hScale"], 1.0);
    assert!(std::sync::Arc::ptr_eq(&before, &h.state().session.documents()[0].doc));
}

#[test]
fn character_scale_editors_fit_narrow_panels_without_horizontal_clipping() {
    let h = character_scale_harness();
    let horizontal = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Horizontal Scale").rect();
    let vertical = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Vertical Scale").rect();
    assert!(vertical.top() > horizontal.bottom(), "scale editors have separate rows");
    for rect in [horizontal, vertical] {
        assert!(rect.left() >= 0. && rect.right() + 20. <= 320., "the value and its preset dropdown remain inside the panel: {rect:?}");
    }
}

#[test]
fn navigation_tool_double_clicks_use_view_commands() {
    for (label, tool, cmd) in [("Zoom Tool (Z)", "zoom", "view.actualSize"), ("Hand Tool (H)", "hand", "view.fitSpread")] {
        let mut h = fixture_at(0.01);
        h.state_mut().app.run("view.zoom", json!({"zoom":0.37})).unwrap();
        h.run_steps(50);
        let at = h.get_by_label(label).rect().center();
        test_window::click_at(&mut h, at);
        assert!((h.state().app.view().unwrap().zoom - 0.37).abs() < 1e-8);
        h.state_mut().app.run(cmd, json!({})).unwrap();
        h.run_steps(4);
        let expected = h.state().app.view().unwrap().zoom;
        h.state_mut().app.run("view.zoom", json!({"zoom":0.37})).unwrap();
        h.run_steps(50);
        for _ in 0..2 {
            test_window::click_at(&mut h, at);
        }
        h.run_steps(3);
        assert_eq!(h.state().app.session.tool_id(), tool);
        assert!((h.state().app.view().unwrap().zoom - expected).abs() < 1e-8);
    }
}

#[test]
fn swatch_rows_drag_before_each_other_through_one_undoable_command() {
    let mut app = DesignApp::new(Session::new(), Services::default());
    app.run("file.new", json!({})).unwrap();
    for name in ["A", "B", "C"] {
        app.run("swatch.create", json!({"name":name,"color":"#108080"})).unwrap();
    }
    let mut h = Harness::builder().with_size(vec2(320., 1000.)).build_ui_state(|ui, app: &mut DesignApp| crate::panels::swatches::show(app, ui), app);
    h.run_steps(3);
    let from = h.get_by_label("C").rect().center();
    let to = h.get_by_label("A").rect().center();
    let before = h.state().session.doc().unwrap().history.undo.len();
    h.hover_at(from);
    h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
    h.step();
    h.hover_at(from + vec2(12., 0.));
    h.step();
    h.hover_at(to);
    h.step();
    h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
    h.step();
    h.run_steps(3);
    let order = |app: &DesignApp| {
        app.session
            .doc()
            .unwrap()
            .doc
            .swatches
            .iter()
            .filter(|w| ["A", "B", "C"].contains(&w.name.as_str()))
            .map(|w| w.name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(order(h.state()), ["C", "A", "B"]);
    assert_eq!(h.state().session.doc().unwrap().history.undo.len(), before + 1);
    h.state_mut().run("edit.undo", json!({})).unwrap();
    assert_eq!(order(h.state()), ["A", "B", "C"]);
}

#[test]
fn parallel_guide_distances_use_axis_units_and_reject_mixed_or_stale_selection() {
    let mut h = fixture();
    let app = &mut h.state_mut().app;
    app.run("edit.deselectAll", json!({})).unwrap();
    app.run("document.preferences", json!({"horizontalUnits":"millimeters","verticalUnits":"inches"})).unwrap();
    for (o, p) in [("vertical", 100.0), ("vertical", 172.0), ("horizontal", 200.0), ("horizontal", 272.0)] {
        app.run("guide.add", json!({"orientation":o,"position":p,"page":0})).unwrap();
    }
    for (a, b, index, unit) in [(0, 1, 2, pagenor_geom::Unit::Millimeters), (2, 3, 3, pagenor_geom::Unit::Inches)] {
        app.run("guide.select", json!({"guides":[{"page":0,"index":a},{"page":0,"index":b}]})).unwrap();
        let d = crate::panels::guide_distance(app).unwrap();
        assert_eq!(d.control_index(), index);
        assert_eq!(d.unit, unit);
        assert_eq!(d.value, 72.0);
    }
    app.run("guide.select", json!({"guides":[{"page":0,"index":0},{"page":0,"index":2}]})).unwrap();
    assert!(crate::panels::guide_distance(app).is_none());
    app.run("guide.delete", json!({"page":0,"index":0})).unwrap();
    assert_eq!(app.session.active().unwrap().selection.guides[0].index, 1);
    app.run("guide.deleteAll", json!({})).unwrap();
    assert!(app.session.active().unwrap().selection.guides.is_empty());
}

#[test]
fn guide_selection_clears_with_objects_text_and_deselect_and_deletes_atomically() {
    let mut h = fixture();
    let app = &mut h.state_mut().app;
    let fid = app.session.active().unwrap().selection.items[0];
    let sid = app.session.active().unwrap().doc.item(fid).unwrap().text_frame().unwrap().story;
    for position in [100, 172, 244] {
        app.run("guide.add", json!({"orientation":"vertical","position":position,"page":0})).unwrap();
    }
    let select = |app: &mut DesignApp| {
        app.run("guide.select", json!({"guides":[{"page":0,"index":0},{"page":0,"index":2}]})).unwrap();
    };
    select(app);
    app.run("selection.set", json!({"ids":[fid.0]})).unwrap();
    assert!(app.session.active().unwrap().selection.guides.is_empty());
    select(app);
    app.run("text.select", json!({"story":sid.0,"anchor":0,"focus":1})).unwrap();
    assert!(app.session.active().unwrap().selection.guides.is_empty());
    select(app);
    app.run("edit.deselectAll", json!({})).unwrap();
    assert!(app.session.active().unwrap().selection.guides.is_empty());
    select(app);
    let before = app.session.active().unwrap().doc.clone();
    let undo = app.session.active().unwrap().history.undo.len();
    app.run("edit.clear", json!({})).unwrap();
    assert_eq!(app.session.active().unwrap().doc.spreads[0].pages[0].guides.len(), 1);
    assert_eq!(app.session.active().unwrap().history.undo.len(), undo + 1);
    app.run("edit.undo", json!({})).unwrap();
    assert_eq!(app.session.active().unwrap().doc, before);
    app.run("layout.createGuides", json!({"rows":2,"removeExisting":true})).unwrap();
    assert!(app.session.active().unwrap().selection.guides.is_empty());
}

#[test]
fn shift_click_guides_shows_the_span_and_blank_canvas_clears_selection() {
    let mut h = fixture();
    for position in [100, 172] {
        h.state_mut().app.run("guide.add", json!({"orientation":"vertical","position":position,"page":0})).unwrap();
    }
    h.state_mut().app.run("edit.deselectAll", json!({})).unwrap();
    h.state_mut().app.run("view.fitSpread", json!({})).unwrap();
    h.run_steps(6);
    let point = |h: &Harness<'static, test_window::Window>, x: f64| {
        let app = &h.state().app;
        let st = app.session.active().unwrap();
        let layout = pagenor_tools::CanvasLayout::new(&st.doc, false);
        let slot = &layout.slots[0];
        let page = &st.doc.spreads[0].pages[0];
        let p = slot.xf * pagenor_geom::Point::new(x, page.bounds().y1 - 80.);
        let xf = crate::canvas::Xf::new(app.canvas_rect.unwrap(), app.view().unwrap());
        let screen = xf.to_screen(p);
        assert!(app.canvas_rect.unwrap().contains(screen));
        screen
    };
    let first = point(&h, 100.) + egui::vec2(1., 0.);
    test_window::click_at(&mut h, first);
    assert_eq!(h.state().app.session.active().unwrap().selection.guides.len(), 1);
    let second = point(&h, 172.);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    h.event(egui::Event::PointerMoved(second));
    h.event(egui::Event::PointerButton { pos: second, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::SHIFT });
    h.run_steps(3);
    h.event(egui::Event::PointerButton { pos: second, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::SHIFT });
    h.run_steps(2);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.run_steps(4);
    assert_eq!(h.state().app.session.active().unwrap().selection.guides.len(), 2);
    assert_eq!(crate::panels::guide_distance(&h.state().app).unwrap().value, 72.);
    assert!(h.query_by_label("Guide distance").is_some());
    for key in [egui::Key::Delete, egui::Key::Backspace] {
        h.key_press(key);
        h.run_steps(4);
        assert!(h.state().app.session.active().unwrap().doc.spreads[0].pages[0].guides.is_empty());
        h.state_mut().app.run("edit.undo", json!({})).unwrap();
        h.run_steps(4);
    }
    let blank_x = h.state().app.session.active().unwrap().doc.spreads[0].pages[0].bounds().x1 - 50.;
    let blank = point(&h, blank_x);
    test_window::click_at(&mut h, blank);
    assert!(h.state().app.session.active().unwrap().selection.guides.is_empty());
    assert!(crate::panels::guide_distance(&h.state().app).is_none());
}

#[test]
fn a_guide_drag_cannot_move_a_different_document_after_activation() {
    let mut h = fixture();
    h.state_mut().app.run("guide.add", json!({"orientation":"vertical","position":100,"page":0})).unwrap();
    h.state_mut().app.run("edit.deselectAll", json!({})).unwrap();
    h.state_mut().app.run("view.fitSpread", json!({})).unwrap();
    h.run_steps(6);
    let app = &h.state().app;
    let st = app.session.active().unwrap();
    let source = st.uid;
    let layout = pagenor_tools::CanvasLayout::new(&st.doc, false);
    let slot = &layout.slots[0];
    let page = &st.doc.spreads[0].pages[0];
    let xf = crate::canvas::Xf::new(app.canvas_rect.unwrap(), app.view().unwrap());
    let start = xf.to_screen(slot.xf * pagenor_geom::Point::new(100., page.bounds().y1 - 80.));
    assert!(app.canvas_rect.unwrap().contains(start));
    h.hover_at(start);
    h.drag_at(start);
    h.run_steps(3);
    assert_eq!(h.state().app.session.active().unwrap().selection.guides.len(), 1);
    h.state_mut().app.run("file.new", json!({"facingPages":false})).unwrap();
    h.state_mut().app.run("guide.add", json!({"orientation":"vertical","position":100,"page":0})).unwrap();
    h.run_steps(6);
    assert_ne!(h.state().app.session.active().unwrap().uid, source);
    h.drop_at(start + egui::vec2(80., 0.));
    h.run_steps(6);
    for st in h.state().app.session.documents() {
        assert_eq!(st.doc.spreads[0].pages[0].guides.len(), 1);
        assert_eq!(st.doc.spreads[0].pages[0].guides[0].position, 100.);
    }
}

#[test]
fn find_change_special_picker_preserves_unicode_carets_and_cancel_does_not_edit() {
    let mut h = fixture();
    let before = h.state().app.session.active().unwrap().doc.clone();
    h.state_mut().app.run("app.findChange", json!({})).unwrap();
    h.run_steps(4);
    let field = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Change to:").rect();
    test_window::click_at(&mut h, field.center());
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("తెలుగు ^".into()));
    h.run_steps(3);
    h.get_by_label("Insert Special Character for Change").click();
    h.run_steps(3);
    h.get_by_label("Paragraph Return").click();
    h.run_steps(4);
    assert_eq!(h.state().app.ui.dialog.as_ref().unwrap().s("change"), "తెలుగు ^^^p");
    assert_eq!(h.state().app.session.active().unwrap().doc, before);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(2);
    h.get_by_label("Insert Special Character for Change").click();
    h.run_steps(3);
    h.get_by_label("Tab").click();
    h.run_steps(4);
    assert_eq!(h.state().app.ui.dialog.as_ref().unwrap().s("change"), "^t", "the picker replaces the selected field text");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.state().app.ui.dialog.is_none());
    assert_eq!(h.state().app.session.active().unwrap().doc, before);
}

#[test]
fn live_preflight_preference_round_trips_and_rejects_invalid_values() {
    assert!(UiState::from_preferences_json(b"{}").unwrap().live_preflight, "existing preferences retain enabled live checking");
    let mut h = fixture();
    h.state_mut().app.run("preflight.live", json!({"on":false})).unwrap();
    h.run_steps(3);
    let serialized = serde_json::to_string(&h.state().app.ui).unwrap();
    let prefs: UiState = serde_json::from_str(&serialized).unwrap();
    assert!(!prefs.live_preflight);
    assert!(h.state_mut().app.run("preflight.live", json!({"on":"no"})).is_err());
    assert!(!h.state().app.ui.live_preflight);
    h.state_mut().app.run("preflight.run", json!({})).unwrap();
}

#[test]
fn rectangle_dialog_never_replaces_invalid_dimensions_with_default_sizes() {
    let mut h = fixture();
    let before = h.state().app.session.doc().unwrap().doc.clone();
    h.state_mut().app.ui.dialog =
        Some(crate::dialogs::Dialog::new("frameSize", json!({"x":36,"y":36,"width":"abc","height":"1 in","shape":"rectangle","content":"graphic"})));
    h.run_steps(4);
    assert!(h.get_by_label("  OK  ").accesskit_node().is_disabled());
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().app.session.doc().unwrap().doc, before);
    assert!(crate::dialogs::confirm(&mut h.state_mut().app).is_err());
    assert!(h.state().app.ui.dialog.is_some());
    h.state_mut().app.ui.dialog.as_mut().unwrap().fields.insert("width".into(), json!("2 in"));
    crate::dialogs::confirm(&mut h.state_mut().app).unwrap();
    assert!(h.state().app.ui.dialog.is_none());
    assert!(
        h.state().app.session.doc().unwrap().doc.all_items().iter().filter_map(|id| h.state().app.session.doc().unwrap().doc.item(*id)).any(|it| (it
            .bounds()
            .width()
            - 144.0)
            .abs()
            < 0.01
            && (it.bounds().height() - 72.0).abs() < 0.01)
    );
}

#[test]
fn second_window_reads_its_monitor_once_per_open() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let mut h = fixture();
    let reads = Arc::new(AtomicUsize::new(0));
    let count = reads.clone();
    h.state_mut().app.services.monitor_bounds = Some(Box::new(move |_| {
        count.fetch_add(1, Ordering::AcqRel);
        Some(egui::Rect::from_min_size(egui::pos2(1920.0, -800.0), egui::vec2(1280.0, 800.0)))
    }));
    h.state_mut().app.run("window.newWindow", json!({"on":true})).unwrap();
    h.run_steps(5);
    assert_eq!(reads.load(Ordering::Acquire), 1);
    let place = h.state().app.second_window_place.unwrap();
    assert!(place.at.unwrap().x >= 1920.0);
    assert!(place.size.x < 1280.0);
    h.run_steps(6);
    assert_eq!(reads.load(Ordering::Acquire), 1);
    assert_eq!(h.state().app.second_window_place, Some(place));
    h.state_mut().app.run("window.newWindow", json!({"on":false})).unwrap();
    h.run_steps(3);
    assert!(h.state().app.second_window_place.is_none());
    h.state_mut().app.run("window.newWindow", json!({"on":true})).unwrap();
    h.run_steps(4);
    assert_eq!(reads.load(Ordering::Acquire), 2);
}

#[cfg(test)]
mod upstream_typography81_tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};
    fn make_app() -> (DesignApp, u64) {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let r = app.run("frame.create", json!({"rect":[36,36,400,600],"content":"text","text":"One\nTwo"})).unwrap();
        let sid = r["story"].as_u64().unwrap();
        app.run("text.select", json!({"story":sid,"anchor":0,"focus":7})).unwrap();
        (app, sid)
    }
    fn draw_panel(ui: &mut egui::Ui, app: &mut DesignApp) {
        let key = egui::Id::new("typography81_fonts");
        if !ui.ctx().data(|d| d.get_temp::<bool>(key)).unwrap_or(false) {
            crate::theme::install_fonts(ui.ctx(), "");
            ui.ctx().data_mut(|d| d.insert_temp(key, true));
            return;
        }
        crate::panels::properties::paragraph_panel(app, ui);
    }
    #[test]
    fn drop_cap_lines_add_one_character_in_one_undo_step_without_overriding_mixed_counts() {
        let (app, sid) = make_app();
        let before = app.session.doc().unwrap().doc.clone();
        let history = app.session.doc().unwrap().history.undo.len();
        let mut h = Harness::builder().with_size(egui::vec2(600.0, 1000.0)).build_ui_state(draw_panel, app);
        h.run_steps(4);
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Drop Lines").focus();
        h.run_steps(1);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.event(egui::Event::Text("3".into()));
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        assert!(h.state().session.selection_paras_all(|p| p.drop_cap_lines == 3 && p.drop_cap_chars == 1));
        assert_eq!(h.state().session.doc().unwrap().history.undo.len(), history + 1);
        h.state_mut().run("edit.undo", json!({})).unwrap();
        assert_eq!(h.state().session.doc().unwrap().doc, before);
        h.state_mut().run("text.select", json!({"story":sid,"anchor":5,"focus":5})).unwrap();
        h.state_mut().run("type.para", json!({"attrs":{"dropCapChars":2}})).unwrap();
        h.state_mut().run("text.select", json!({"story":sid,"anchor":0,"focus":7})).unwrap();
        crate::panels::properties::set_drop_cap(h.state_mut(), "dropCapLines", 4);
        let st = h.state().session.doc().unwrap().doc.story(pagenor_doc::StoryId(sid)).unwrap();
        let styles = &h.state().session.doc().unwrap().doc.styles;
        assert_eq!(styles.resolve_para(&st.paras[0]).0.drop_cap_chars, 0);
        assert_eq!(styles.resolve_para(&st.paras[1]).0.drop_cap_chars, 2);
        assert!(h.state().session.selection_paras_all(|p| p.drop_cap_lines == 4));
    }
    #[test]
    fn alt_arrow_leading_changes_format_without_moving_selection_or_changing_text() {
        let (mut app, sid) = make_app();
        app.select_tool("type");
        app.run("text.select", json!({"story":sid,"anchor":0,"focus":7})).unwrap();
        let mut h = crate::test_window::open(app, egui::vec2(1440.0, 900.0));
        let selection = h.state().app.session.doc().unwrap().selection.clone();
        let before = h.state().app.session.doc().unwrap().doc.clone();
        h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::ArrowDown);
        h.run_steps(4);
        let attrs = h.state_mut().app.run("type.selectionAttrs", json!({})).unwrap();
        assert_eq!(attrs["chars"]["leading"]["kind"], "points");
        assert!((attrs["chars"]["leading"]["value"].as_f64().unwrap() - 16.4).abs() < 1e-9);
        assert_eq!(h.state().app.session.doc().unwrap().selection, selection);
        assert_eq!(h.state().app.session.doc().unwrap().doc.story(pagenor_doc::StoryId(sid)).unwrap().text, "One\nTwo");
        h.state_mut().app.run("edit.undo", json!({})).unwrap();
        assert_eq!(h.state().app.session.doc().unwrap().doc, before);
    }
}
