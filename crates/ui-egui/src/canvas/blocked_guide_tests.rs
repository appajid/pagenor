use super::*;
use std::sync::Arc;
fn app() -> DesignApp {
    let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"pages":2,"facingPages":false})).unwrap();
    app.run("tool.select", json!({"tool":"selection"})).unwrap();
    app.run("guide.add", json!({"page":0,"orientation":"horizontal","position":180})).unwrap();
    app
}
fn xf() -> Xf {
    Xf { min: Pos2::ZERO, origin: Point::ZERO, zoom: 1.0, rot: 0, pivot: Pos2::ZERO }
}
fn screen(app: &DesignApp, p: Point) -> Pos2 {
    let st = app.session.doc().unwrap();
    let layout = CanvasLayout::new(&st.doc, st.editing_parents);
    let spread = if st.editing_parents { SpreadRef::Parent(0) } else { SpreadRef::Doc(0) };
    xf().to_screen(layout.to_canvas(spread, p))
}
#[test]
fn blocked_guides82_only_explain_visible_protection_in_normal_mode() {
    let mut app = app();
    let xf = xf();
    let point = screen(&app, Point::new(100.0, 180.0));
    assert!(guide_at(&app, &xf, point).is_some());
    assert!(guide_block_message(&app, &xf, point).is_none());
    app.ui.guides_locked = true;
    assert!(guide_block_message(&app, &xf, point).unwrap().contains("View > Lock Guides"));
    app.ui.guides_locked = false;
    app.session
        .edit(|d, _| {
            d.spread_mut(SpreadRef::Doc(0)).unwrap().pages[0].guides[0].locked = true;
            Ok(())
        })
        .unwrap();
    assert!(guide_at(&app, &xf, point).is_none());
    assert_eq!(guide_block_message(&app, &xf, point), Some(GuideBlock::Locked.message()));
    let layer = app.session.doc().unwrap().active_layer;
    app.session
        .edit(|d, _| {
            d.spread_mut(SpreadRef::Doc(0)).unwrap().pages[0].guides[0].locked = false;
            Ok(())
        })
        .unwrap();
    app.run("layer.set", json!({"id":layer.0,"locked":true})).unwrap();
    assert_eq!(guide_block_message(&app, &xf, point), Some(GuideBlock::Layer.message()));
    for mode in [ScreenMode::Preview, ScreenMode::Bleed, ScreenMode::Slug, ScreenMode::Presentation] {
        app.ui.screen_mode = mode;
        assert!(guide_block_message(&app, &xf, point).is_none());
    }
    app.ui.screen_mode = ScreenMode::Normal;
    app.run("layer.set", json!({"id":layer.0,"visible":false})).unwrap();
    assert!(guide_block_message(&app, &xf, point).is_none());
}
#[test]
fn blocked_guides82_hit_matches_drawn_spread_overhang_and_master_scope() {
    let mut app = app();
    app.run("guide.add", json!({"page":0,"orientation":"vertical","position":100,"spreadGuide":true})).unwrap();
    let doc = app.session.doc().unwrap().doc.clone();
    let sp = &doc.spreads[0];
    let pg = &sp.pages[0];
    let end = sp.bounds().y1 + SPREAD_GUIDE_OVERHANG;
    assert!(guide_at(&app, &xf(), screen(&app, Point::new(100.0, end + 2.0))).is_some());
    assert!(guide_at(&app, &xf(), screen(&app, Point::new(100.0, end + 4.0))).is_none(), "do not grab beyond the drawn overhang");
    app.run("guide.add", json!({"spread":{"kind":"parent","index":0},"page":0,"orientation":"horizontal","position":260})).unwrap();
    assert_eq!(guide_block_message(&app, &xf(), screen(&app, Point::new(pg.x + 200.0, 260.0))), Some(GuideBlock::Parent.message()));
    app.run("layout.parents.edit", json!({"on":true})).unwrap();
    assert!(guide_at(&app, &xf(), screen(&app, Point::new(100.0, 260.0))).is_some(), "the same master guide is editable in its master view");
}
#[test]
fn blocked_guides82_canvas_click_reports_lock_without_editing_or_intercepting_objects() {
    let mut app = app();
    let layer = app.session.doc().unwrap().active_layer;
    app.run("layer.set", json!({"id":layer.0,"locked":true})).unwrap();
    let mut h = crate::test_window::open(app, vec2(1440.0, 900.0));
    let point = |app: &DesignApp| {
        let st = app.session.doc().unwrap();
        let layout = CanvasLayout::new(&st.doc, false);
        let xf = Xf::new(app.canvas_rect.unwrap(), app.view().unwrap());
        xf.to_screen(layout.to_canvas(SpreadRef::Doc(0), Point::new(100.0, 180.0)))
    };
    let p = point(&h.state().app);
    let before = h.state().app.session.doc().unwrap().doc.clone();
    crate::test_window::click_at(&mut h, p);
    assert!(h.state().app.ui.status.contains("layer is locked"), "{}", h.state().app.ui.status);
    assert!(Arc::ptr_eq(&h.state().app.session.doc().unwrap().doc, &before));
    h.state_mut().app.run("layer.new", json!({"name":"Objects"})).unwrap();
    h.state_mut().app.run("frame.create", json!({"rect":[80,160,120,200],"content":"text","text":"Object"})).unwrap();
    h.state_mut().app.ui.status.clear();
    h.run_steps(3);
    let p = point(&h.state().app);
    crate::test_window::click_at(&mut h, p);
    assert!(h.state().app.ui.status.is_empty(), "objects have priority over blocked guides");
}
