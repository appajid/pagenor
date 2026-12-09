use super::*;
use pagenor_doc::{ItemId, StoryId};
use std::sync::Arc;
fn context() -> egui::Context {
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(
        egui::RawInput { focused: true, screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), ..Default::default() },
        |_| {},
    );
    out.textures_delta.clear();
    ctx
}

fn fixture() -> (DesignApp, StoryId, ItemId, usize, Rect) {
    let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"pages":1,"facingPages":false})).unwrap();
    let text = (0..40).map(|i| format!("Line {i:02}")).collect::<Vec<_>>().join("\n");
    let r = app.run("frame.create", json!({"rect":[36,36,550,750],"content":"text","text":text})).unwrap();
    let sid = StoryId(r["story"].as_u64().unwrap());
    let fid = ItemId(r["id"].as_u64().unwrap());
    app.session.set_tool("type");
    select(&mut app, sid, 0);
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(600.0, 300.0));
    let layout = app.session.layout();
    let origin = Point::new(layout.slots[0].bounds.x0 - 20.0, layout.slots[0].bounds.y0 - 20.0);
    *app.view_mut().unwrap() = View { zoom: 1.0, origin, fitted: true, ..Default::default() };
    app.canvas_rect = Some(rect);
    (app, sid, fid, text.len(), rect)
}
fn select(app: &mut DesignApp, sid: StoryId, pos: usize) {
    app.run("text.select", json!({"story":sid.0,"anchor":pos,"focus":pos})).unwrap();
}
fn follow(app: &mut DesignApp, ctx: &egui::Context, rect: Rect) {
    caret_follow::follow(app, ctx, rect, true);
}
fn caret(app: &mut DesignApp, rect: Rect) -> (Pos2, Pos2) {
    let inline = app.inline_composition();
    let st = app.session.active().unwrap();
    let ts = inline.as_ref().map(|p| p.selection).or(st.selection.text).unwrap();
    let d = inline.map_or_else(|| st.doc.clone(), |p| p.doc);
    let layout = CanvasLayout::new(&d, st.editing_parents);
    let (a, b) = caret_follow::caret_line(app, &d, &layout, ts).unwrap();
    let xf = Xf::new(rect, app.view().unwrap());
    (xf.to_screen(a), xf.to_screen(b))
}

#[test]
fn caret_follow_moves_just_enough_and_preserves_manual_scroll_select_all_zoom_and_history() {
    let (mut app, sid, _, len, rect) = fixture();
    let ctx = context();
    let doc = app.session.doc().unwrap().doc.clone();
    let undo = app.session.doc().unwrap().history.undo.len();
    follow(&mut app, &ctx, rect);
    let start = app.view().unwrap().origin;
    select(&mut app, sid, len);
    follow(&mut app, &ctx, rect);
    let view = *app.view().unwrap();
    assert!(view.origin.y > start.y);
    assert_eq!(view.origin.x, start.x);
    assert_eq!(view.zoom, 1.0);
    let (a, b) = caret(&mut app, rect);
    assert!(rect.contains(a) && rect.contains(b));
    assert!(b.y > rect.center().y);
    app.view_mut().unwrap().origin = start;
    follow(&mut app, &ctx, rect);
    assert_eq!(app.view().unwrap().origin, start);
    app.run("edit.selectAll", json!({})).unwrap();
    follow(&mut app, &ctx, rect);
    assert_eq!(app.view().unwrap().origin, start);
    select(&mut app, sid, 0);
    follow(&mut app, &ctx, rect);
    select(&mut app, sid, len);
    follow(&mut app, &ctx, rect);
    select(&mut app, sid, 0);
    follow(&mut app, &ctx, rect);
    let (a, _) = caret(&mut app, rect);
    assert!(rect.contains(a) && a.y < rect.center().y);
    assert!(Arc::ptr_eq(&doc, &app.session.doc().unwrap().doc));
    assert_eq!(app.session.doc().unwrap().history.undo.len(), undo);
}

#[test]
fn caret_follow_keeps_other_panes_and_reactivated_documents_in_place() {
    let (mut app, sid, _, len, rect) = fixture();
    let ctx = context();
    let start = *app.view().unwrap();
    app.switch_pane(1);
    *app.view_mut().unwrap() = View { origin: Point::new(start.origin.x, start.origin.y + 150.0), ..start };
    app.switch_pane(0);
    let frame = |app: &mut DesignApp| {
        for pane in [0, 1] {
            app.switch_pane(pane);
            follow(app, &ctx, rect);
        }
        app.switch_pane(app.focus_pane);
    };
    frame(&mut app);
    select(&mut app, sid, len);
    frame(&mut app);
    assert!(app.view().unwrap().origin.y > start.origin.y);
    app.switch_pane(1);
    let away = app.view().unwrap().origin;
    assert_eq!(away.y, start.origin.y + 150.0);
    app.focus_pane = 1;
    frame(&mut app);
    assert_eq!(app.view().unwrap().origin, away);
    let old = app.session.active_index().unwrap();
    app.run("file.new", json!({"pages":1,"facingPages":false})).unwrap();
    let new_view = View { zoom: 1.0, origin: Point::new(-50.0, 800.0), fitted: true, ..Default::default() };
    *app.view_mut().unwrap() = new_view;
    app.run("frame.create", json!({"rect":[36,36,400,700],"content":"text","text":"New document"})).unwrap();
    follow(&mut app, &ctx, rect);
    assert_eq!(app.view().unwrap().origin, new_view.origin);
    app.session.set_active(old);
    follow(&mut app, &ctx, rect);
    assert_eq!(app.view().unwrap().origin, away);
}

#[test]
fn caret_follow_honors_rotated_views_and_vertical_caret_geometry() {
    for rotation in 0..4 {
        let (mut app, sid, _, len, _) = fixture();
        let ctx = context();
        let screen = Rect::from_min_size(pos2(10.0, 20.0), vec2(600.0, 300.0));
        let rect = view_rect(screen, rotation);
        app.view_mut().unwrap().rotation = rotation;
        follow(&mut app, &ctx, rect);
        select(&mut app, sid, len);
        follow(&mut app, &ctx, rect);
        let (a, b) = caret(&mut app, rect);
        assert!(screen.contains(a) && screen.contains(b), "rotation {rotation}: {a:?}, {b:?}");
        assert_eq!(app.view().unwrap().rotation, rotation);
        assert_eq!(app.view().unwrap().zoom, 1.0);
    }
    let (mut app, sid, fid, _, rect) = fixture();
    app.run("text.select", json!({"story":sid.0,"anchor":0,"focus":app.session.doc().unwrap().doc.story(sid).unwrap().len()})).unwrap();
    app.run("text.insert", json!({"text":"Vertical text"})).unwrap();
    app.run("object.textFrameOptions", json!({"ids":[fid.0],"vertical":true})).unwrap();
    let (a, b) = caret(&mut app, rect);
    assert!((a.y - b.y).abs() < 0.01 && (a.x - b.x).abs() > 1.0, "vertical caret: {a:?} {b:?}");
}

#[test]
fn caret_follow_skips_overset_and_cell_ranges_but_follows_footnotes() {
    let (mut app, sid, fid, len, rect) = fixture();
    let ctx = context();
    follow(&mut app, &ctx, rect);
    let start = app.view().unwrap().origin;
    app.session
        .edit(|d, _| {
            d.item_mut(fid).unwrap().path = pagenor_geom::shapes::rectangle(DRect::new(36.0, 36.0, 550.0, 80.0));
            Ok(())
        })
        .unwrap();
    select(&mut app, sid, len);
    follow(&mut app, &ctx, rect);
    assert_eq!(app.view().unwrap().origin, start);
    let (mut app, _, _, _, rect) = fixture();
    let ctx = context();
    follow(&mut app, &ctx, rect);
    app.run("footnote.insert", json!({})).unwrap();
    follow(&mut app, &ctx, rect);
    let (a, b) = caret(&mut app, rect);
    assert!(rect.contains(a) && rect.contains(b));
    assert!(app.view().unwrap().origin.y > 300.0);
    let (mut app, sid, _, _, rect) = fixture();
    let ctx = context();
    follow(&mut app, &ctx, rect);
    let start = app.view().unwrap().origin;
    app.run("table.insert", json!({"rows":3,"cols":2})).unwrap();
    app.run("table.select", json!({"what":"table"})).unwrap();
    follow(&mut app, &ctx, rect);
    assert_eq!(app.view().unwrap().origin, start);
    assert!(app.session.doc().unwrap().selection.cells.is_some());
    assert_eq!(app.session.doc().unwrap().selection.cells.unwrap().story, sid);
}

#[test]
fn caret_follow_does_not_steal_field_modal_or_inactive_keyboard_focus() {
    for blocked in ["keyboard", "field", "modal", "window"] {
        let (mut app, sid, _, len, rect) = fixture();
        let ctx = context();
        follow(&mut app, &ctx, rect);
        let start = app.view().unwrap().origin;
        select(&mut app, sid, len);
        let field_key = field_focused_id(&ctx);
        match blocked {
            "field" => {
                ctx.data_mut(|d| d.insert_temp(field_key, true));
            }
            "modal" => app.ui.dialog = Some(crate::dialogs::Dialog::new("goToPage", json!({}))),
            "window" => {
                let mut out = ctx.run_ui(egui::RawInput { focused: false, ..Default::default() }, |_| {});
                out.textures_delta.clear();
            }
            _ => {}
        }
        caret_follow::follow(&mut app, &ctx, rect, blocked != "keyboard");
        assert_eq!(app.view().unwrap().origin, start, "{blocked}");
        app.ui.dialog = None;
        ctx.data_mut(|d| d.remove::<bool>(field_key));
        let mut out = ctx.run_ui(egui::RawInput { focused: true, ..Default::default() }, |_| {});
        out.textures_delta.clear();
        follow(&mut app, &ctx, rect);
        assert_eq!(app.view().unwrap().origin, start, "regaining {blocked} focus must not jump");
    }
}

#[test]
fn caret_follow_inline_telugu_composition_preserves_live_text_and_undo() {
    let (mut app, sid, _, len, rect) = fixture();
    let ctx = context();
    select(&mut app, sid, len);
    follow(&mut app, &ctx, rect);
    let before = app.session.doc().unwrap().doc.clone();
    let undo = app.session.doc().unwrap().history.undo.len();
    let text = "\nఉదయం ఫాంట్\u{200c}";
    app.canvas_ime_event(&ctx, &egui::ImeEvent::Preedit { text: text.into(), active_range_chars: Some(0..text.chars().count()) });
    follow(&mut app, &ctx, rect);
    let (a, b) = caret(&mut app, rect);
    assert!(rect.contains(a) && rect.contains(b));
    assert!(Arc::ptr_eq(&before, &app.session.doc().unwrap().doc));
    assert_eq!(app.session.doc().unwrap().history.undo.len(), undo);
    app.canvas_ime_event(&ctx, &egui::ImeEvent::Commit(text.into()));
    follow(&mut app, &ctx, rect);
    assert!(app.session.doc().unwrap().doc.story(sid).unwrap().text.ends_with(text));
    assert_eq!(app.session.doc().unwrap().history.undo.len(), undo + 1);
    app.run("edit.undo", json!({})).unwrap();
    follow(&mut app, &ctx, rect);
    assert!(Arc::ptr_eq(&before, &app.session.doc().unwrap().doc));
}

#[test]
fn caret_follow_runs_after_real_canvas_arrow_input() {
    let (mut app, _, _, _, _) = fixture();
    app.view_mut().unwrap().zoom = 2.0;
    let start = app.view().unwrap().origin;
    let doc = app.session.doc().unwrap().doc.clone();
    let undo = app.session.doc().unwrap().history.undo.len();
    let mut h = egui_kittest::Harness::builder().with_size(vec2(1000.0, 600.0)).with_step_dt(0.01).build_ui_state(
        |ui, app: &mut DesignApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        app,
    );
    h.run_steps(5);
    for _ in 0..35 {
        h.key_press(egui::Key::ArrowDown);
        h.run_steps(2);
    }
    let rect = h.state().canvas_rect.unwrap();
    let (a, b) = caret(h.state_mut(), rect);
    assert!(rect.contains(a) && rect.contains(b), "{a:?} {b:?} in {rect:?}");
    assert!(h.state().view().unwrap().origin.y > start.y);
    assert!(Arc::ptr_eq(&doc, &h.state().session.doc().unwrap().doc));
    assert_eq!(h.state().session.doc().unwrap().history.undo.len(), undo);
}

#[test]
fn caret_follow_repeated_table_header_uses_the_clicked_frame_for_drawing_and_input() {
    use pagenor_doc::RowHeightMode;
    let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"pages":1,"facingPages":false})).unwrap();
    let first = app.run("frame.create", json!({"rect":[36,36,400,116],"content":"text"})).unwrap();
    let sid = StoryId(first["story"].as_u64().unwrap());
    let fid = ItemId(first["id"].as_u64().unwrap());
    let tid = app.run("table.insert", json!({"rows":5,"cols":2,"headerRows":1,"width":300})).unwrap()["table"].as_u64().unwrap();
    app.session
        .edit(|d, _| {
            let table = Arc::make_mut(d.story_mut(sid).unwrap().tables.get_mut(&tid).unwrap());
            for r in &mut table.rows {
                r.height = 24.0;
                r.mode = RowHeightMode::Exactly;
            }
            Ok(())
        })
        .unwrap();
    let second = ItemId(app.run("frame.create", json!({"rect":[36,500,400,740],"content":"text","caret":false})).unwrap()["id"].as_u64().unwrap());
    app.session
        .edit(|d, _| {
            d.thread(fid, second)?;
            Ok(())
        })
        .unwrap();
    app.session.set_tool("type");
    let ctx = context();
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(600.0, 250.0));
    *app.view_mut().unwrap() = View { zoom: 1.0, origin: Point::new(-20.0, -20.0), fitted: true, ..Default::default() };
    follow(&mut app, &ctx, rect);
    let doc = app.session.doc().unwrap().doc.clone();
    let cs = app.session.cache.get(&doc, sid, None);
    let ft = cs.frame(second).unwrap();
    let frag = &ft.tables[0];
    assert!(frag.repeated_rows.iter().any(|r| r.0 == 0));
    let point = doc.text_xf(doc.item(second).unwrap()) * frag.cell(0, 0).unwrap().rect.center();
    app.run("text.placeCaret", json!({"frame":second.0,"point":[point.x,point.y]})).unwrap();
    let ts = app.session.doc().unwrap().selection.text.unwrap();
    assert_eq!(ts.frame, Some(second));
    follow(&mut app, &ctx, rect);
    assert!(app.view().unwrap().origin.y > 250.0);
    let (a, b) = caret(&mut app, rect);
    assert!(rect.contains(a) && rect.contains(b));
    let layout = app.session.layout();
    let xf = Xf::new(rect, app.view().unwrap());
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(rect), time: Some(0.0), ..Default::default() }, |ui| {
        draw_text_selection(&app, &ui.painter_at(rect), &xf, &doc, &layout, ts, None);
    });
    out.textures_delta.clear();
    assert!(out.shapes.iter().any(|s| matches!(&s.shape,egui::Shape::LineSegment{points,stroke} if *points==[a,b] && stroke.color==Color32::BLACK)));
    assert!(Arc::ptr_eq(&doc, &app.session.doc().unwrap().doc));
}

#[test]
fn caret_follow_refuses_invalid_or_overflowing_view_math() {
    for zoom in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::MIN_POSITIVE] {
        let (mut app, sid, _, len, rect) = fixture();
        let ctx = context();
        follow(&mut app, &ctx, rect);
        let origin = app.view().unwrap().origin;
        select(&mut app, sid, len);
        app.view_mut().unwrap().zoom = zoom;
        follow(&mut app, &ctx, rect);
        assert_eq!(app.view().unwrap().origin, origin, "zoom {zoom}");
    }
}
