use super::*;

#[test]
fn inverse_selection_highlight_scrolls_when_both_ends_are_clipped() {
    let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
    app.run("file.new", serde_json::json!({})).unwrap();
    // Multi-line text with varying line lengths and gaps so every vertical and horizontal slice
    // inside the clipped viewport has distinct pixels.
    let lines = [
        "Alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu",
        "Short",
        "One two three four five six seven eight nine ten eleven twelve thirteen",
        "",
        "Quick brown fox jumps over the lazy dog again and again across the frame",
        "Midline words here",
        "Another wide paragraph line that extends well past both sides of the view",
        "Trailing line",
        "Final wide line reaching past the bottom and right edges of the viewport",
    ];
    let text = lines.join("\n");
    let created = app.run("frame.create", serde_json::json!({"rect": [0, 0, 500, 400], "content": "text", "text": text})).unwrap();
    let story = created["story"].as_u64().unwrap();
    app.run("text.select", serde_json::json!({"story": story, "anchor": 0, "focus": text.len()})).unwrap();
    let st = app.session.active().unwrap();
    let ts = st.selection.text.unwrap();
    let layout = CanvasLayout::new(&st.doc, st.editing_parents);
    let viewport = Rect::from_min_max(pos2(0.0, 0.0), pos2(120.0, 60.0));
    let ctx = egui::Context::default();
    // Warm up the context so the font atlas is already allocated before inspecting deltas.
    let mut warmup = ctx.run_ui(egui::RawInput { screen_rect: Some(viewport), ..Default::default() }, |_| {});
    warmup.textures_delta.clear();

    let render_at = |origin: Point| -> (egui::TextureId, Option<std::sync::Arc<egui::ColorImage>>) {
        let xf = Xf { min: viewport.min, origin, zoom: 1.0, rot: 0, pivot: viewport.center() };
        let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(viewport), ..Default::default() }, |ui| {
            let painter = ui.painter_at(viewport);
            draw_text_selection(&app, &painter, &xf, &st.doc, &layout, ts, None);
        });
        let tex_id = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Mesh(m) => Some(m.texture_id),
                _ => None,
            })
            .expect("inverse highlight mesh");
        let img = output.textures_delta.set.iter().find_map(|(id, deltas)| {
            if *id == tex_id {
                deltas.last().map(|d| match &d.image {
                    egui::ImageData::Color(c) => c.clone(),
                })
            } else {
                None
            }
        });
        output.textures_delta.clear();
        (tex_id, img)
    };

    // Start in the interior of the selection so top, bottom, left and right are all clipped.
    let base = Point::new(80.0, 30.0);
    let (tex0, img0) = render_at(base);
    let img0 = img0.expect("initial inverse highlight texture");
    assert_eq!(img0.size, [120, 60], "clipped selection fills the viewport on all sides");

    // Stationary view reuses the cached texture.
    let (tex_same, img_same) = render_at(base);
    assert_eq!(tex_same, tex0);
    assert!(img_same.is_none(), "unchanged view should hit the inverse highlight cache");

    // Vertical scroll while both selection ends remain off-screen: texture must re-render and shift up.
    let dy = 12usize;
    let (_, img_v) = render_at(Point::new(base.x, base.y + dy as f64));
    let img_v = img_v.expect("vertical scroll must invalidate cached inverse highlight");
    assert_eq!(img_v.size, img0.size);
    assert_ne!(img_v.pixels, img0.pixels, "vertically scrolled highlight must move with the text");
    for y in 0..(img0.size[1] - dy) {
        for x in 0..img0.size[0] {
            assert_eq!(
                img_v.pixels[y * img0.size[0] + x],
                img0.pixels[(y + dy) * img0.size[0] + x],
                "pixel ({x}, {y}) should match pre-scroll pixel ({x}, {})",
                y + dy
            );
        }
    }

    // Horizontal scroll while both selection ends remain off-screen: texture must re-render and shift left.
    let dx = 15usize;
    let (_, img_h) = render_at(Point::new(base.x + dx as f64, base.y + dy as f64));
    let img_h = img_h.expect("horizontal scroll must invalidate cached inverse highlight");
    assert_eq!(img_h.size, img_v.size);
    assert_ne!(img_h.pixels, img_v.pixels, "horizontally scrolled highlight must move with the text");
    // Pagenor preserves a translucent highlight (alpha 160). The CPU rasterizer
    // can round a clipped antialiased edge by one channel level after horizontal
    // translation. A stale cache still fails above: a fresh texture is required.
    let mut max_delta = 0;
    let mut worst = (0, 0);
    for y in 0..img_v.size[1] {
        for x in 0..(img_v.size[0] - dx) {
            let a = img_h.pixels[y * img_v.size[0] + x].to_array();
            let b = img_v.pixels[y * img_v.size[0] + x + dx].to_array();
            let delta = a.into_iter().zip(b).map(|(a, b)| a.abs_diff(b)).max().unwrap_or(0);
            if delta > max_delta {
                max_delta = delta;
                worst = (x, y);
            }
        }
    }
    assert!(max_delta <= 1, "horizontal translation changed coverage by {max_delta} at {worst:?}");
}

fn guide_app() -> (DesignApp, pagenor_doc::ItemId) {
    let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"pages":1,"facingPages":false})).unwrap();
    let id =
        app.run("frame.create", json!({"rect":[100,100,400,300],"content":"text","text":"Synthetic column guides"})).unwrap()["id"].as_u64().unwrap();
    app.run("object.textFrameOptions", json!({"ids":[id],"columns":3,"gutter":12,"inset":[10,14,16,20]})).unwrap();
    app.run("selection.set", json!({"ids":[]})).unwrap();
    (app, pagenor_doc::ItemId(id))
}
fn guide_lines(app: &DesignApp, doc: &Document, layout: &CanvasLayout, xf: Xf) -> Vec<[Pos2; 2]> {
    let ctx = egui::Context::default();
    let window = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 700.0));
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(window), ..Default::default() }, |ui| {
        draw_frames(app, &ui.painter_at(window), &xf, doc, layout);
    });
    out.textures_delta.clear();
    out.shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::LineSegment { points, .. } => Some(*points),
            _ => None,
        })
        .collect()
}
fn guide_xf(layout: &CanvasLayout) -> Xf {
    let top = layout.slots[0].bounds;
    Xf { min: Pos2::ZERO, origin: Point::new(top.x0 - 20.0, top.y0 - 20.0), zoom: 1.0, rot: 0, pivot: pos2(400.0, 350.0) }
}

#[test]
fn text_guides_follow_composed_gutters_and_insets_without_a_selection_or_source_change() {
    let (mut app, id) = guide_app();
    let before = app.session.doc().unwrap().doc.clone();
    let undo = app.session.doc().unwrap().history.undo.len();
    let it = before.item(id).unwrap();
    let guides = text_guides::column_guides(&before, &app.session.cache, it);
    assert_eq!(guides.len(), 8, "two gutter pairs and the inset box");
    for pair in guides[..4].as_chunks::<2>().0 {
        assert!((pair[1].0.x - pair[0].0.x - 12.0).abs() < 1e-6);
    }
    let area = it.inner_bounds();
    let cs = app.session.cache.get(&before, it.text_frame().unwrap().story, None);
    let columns = &cs.frame(id).unwrap().columns;
    let bounds = columns.iter().copied().reduce(|a, b| a.union(b)).unwrap();
    assert!(bounds.x0 >= area.x0 + 14.0 - 1e-6 && bounds.x1 <= area.x1 - 20.0 + 1e-6);
    assert_eq!(guides[4], (Point::new(bounds.x0, bounds.y0), Point::new(bounds.x1, bounds.y0)));
    let layout = CanvasLayout::new(&before, false);
    let xf = guide_xf(&layout);
    assert_eq!(guide_lines(&app, &before, &layout, xf).len(), 8);
    app.ui.frame_edges = false;
    assert!(guide_lines(&app, &before, &layout, xf).is_empty());
    assert!(std::sync::Arc::ptr_eq(&before, &app.session.doc().unwrap().doc));
    assert_eq!(app.session.doc().unwrap().history.undo.len(), undo);
}

#[test]
fn text_guides_skip_plain_and_path_frames_and_sort_rtl_columns() {
    let (mut app, id) = guide_app();
    let sid = app.session.doc().unwrap().doc.item(id).unwrap().text_frame().unwrap().story;
    app.session
        .edit(|d, _| {
            d.story_mut(sid).unwrap().direction = pagenor_doc::TextDirection::RightToLeft;
            Ok(())
        })
        .unwrap();
    let d = &app.session.doc().unwrap().doc;
    let it = d.item(id).unwrap();
    let g = text_guides::column_guides(d, &app.session.cache, it);
    assert_eq!(g.len(), 8);
    assert!(g[0].0.x < g[2].0.x);
    app.run("object.textFrameOptions", json!({"ids":[id.0],"columns":1,"inset":0})).unwrap();
    let d = &app.session.doc().unwrap().doc;
    assert!(text_guides::column_guides(d, &app.session.cache, d.item(id).unwrap()).is_empty());
    app.run("object.textFrameOptions", json!({"ids":[id.0],"columns":2,"inset":12})).unwrap();
    // A path-text frame's geometry is deliberately not a rectangular column guide.
    app.session
        .edit(|d, _| {
            d.item_mut(id).unwrap().text_frame_mut().unwrap().options.path = Some(Default::default());
            Ok(())
        })
        .unwrap();
    let d = &app.session.doc().unwrap().doc;
    assert!(text_guides::column_guides(d, &app.session.cache, d.item(id).unwrap()).is_empty());
}

#[test]
fn text_guides_cull_offscreen_and_hidden_frames_before_composition() {
    let (mut app, id) = guide_app();
    // Clear caches used by normal command validation before measuring guide-only composition.
    app.session.cache = std::sync::Arc::new(compose::Cache::new());
    let doc = app.session.doc().unwrap().doc.clone();
    let story = doc.stories.get(&doc.item(id).unwrap().text_frame().unwrap().story).unwrap();
    let count = std::sync::Arc::strong_count(story);
    let layout = CanvasLayout::new(&doc, false);
    let near = guide_xf(&layout);
    let far = Xf { origin: Point::new(50000.0, 50000.0), ..near };
    assert!(guide_lines(&app, &doc, &layout, far).is_empty());
    assert_eq!(std::sync::Arc::strong_count(story), count, "offscreen guides must not compose");
    assert_eq!(guide_lines(&app, &doc, &layout, near).len(), 8);
    assert!(std::sync::Arc::strong_count(story) > count, "visible guides compose and retain their story inputs");
    app.session
        .edit(|d, _| {
            d.item_mut(id).unwrap().hidden = true;
            Ok(())
        })
        .unwrap();
    let doc = app.session.doc().unwrap().doc.clone();
    assert!(guide_lines(&app, &doc, &layout, near).is_empty());
}

#[test]
fn text_guides_use_full_group_and_vertical_text_transforms() {
    let (mut app, id) = guide_app();
    let other = app.run("frame.create", json!({"rect":[420,100,440,120],"content":"unassigned","caret":false})).unwrap()["id"].clone();
    let group = app.run("object.group", json!({"ids":[id.0,other]})).unwrap()["id"].as_u64().unwrap();
    app.run("object.textFrameOptions", json!({"ids":[id.0],"vertical":true})).unwrap();
    app.session
        .edit(|d, _| {
            d.item_mut(pagenor_doc::ItemId(group)).unwrap().xf = Affine::translate((550.0, 20.0)) * Affine::rotate(0.3);
            Ok(())
        })
        .unwrap();
    let doc = app.session.doc().unwrap().doc.clone();
    let it = doc.item(id).unwrap();
    let layout = CanvasLayout::new(&doc, false);
    let xf = guide_xf(&layout);
    let lines = guide_lines(&app, &doc, &layout, xf);
    let (a, _) = item_canvas_xf(&doc, &layout, id).unwrap();
    let m = a * doc.text_xf(it);
    let guides = text_guides::column_guides(&doc, &app.session.cache, it);
    let expected: Vec<_> = guides.into_iter().map(|(p, q)| [xf.to_screen(m * p), xf.to_screen(m * q)]).collect();
    for line in expected {
        assert!(lines.contains(&line), "transformed guide {line:?} missing from {lines:?}");
    }
}

#[test]
fn text_guides_inherited_master_frames_show_dotted_guides_with_page_offsets() {
    let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
    app.run("file.new", json!({"pages":3,"facingPages":true})).unwrap();
    let (id, sid) = app
        .session
        .edit(|d, _| {
            let layer = d.default_layer();
            let x = d.parents[0].pages[0].x;
            let (id, sid) = d.add_text_frame(
                SpreadRef::Parent(0),
                pagenor_geom::Rect::new(x + 40.0, 80.0, x + 260.0, 280.0),
                layer,
                "Master text",
                Default::default(),
            )?;
            let tf = d.item_mut(id).unwrap().text_frame_mut().unwrap();
            tf.options.columns = 2;
            tf.options.inset = [8.0; 4];
            Ok((id, sid))
        })
        .unwrap();
    let doc = app.session.doc().unwrap().doc.clone();
    let layout = CanvasLayout::new(&doc, false);
    let mut xf = guide_xf(&layout);
    let slot = layout.slot(SpreadRef::Doc(1)).unwrap();
    xf.origin = Point::new(slot.bounds.x0 - 20.0, slot.bounds.y0 - 20.0);
    let ctx = egui::Context::default();
    let window = Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 1000.0));
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(window), ..Default::default() }, |ui| {
        draw_frames(&app, &ui.painter_at(window), &xf, &doc, &layout);
    });
    out.textures_delta.clear();
    let master = doc.item(id).unwrap();
    let g = text_guides::column_guides(&doc, &app.session.cache, master);
    assert_eq!(g.len(), 6);
    assert!(!app.session.cache.get(&doc, sid, None).frames.is_empty());
    let col = layer_color(&doc, master).gamma_multiply(0.3);
    let dots: Vec<_> = out
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::LineSegment { points, stroke } if stroke.color == col => Some(*points),
            _ => None,
        })
        .collect();
    assert!(!dots.is_empty(), "inherited master insets and gutters should use paler dotted guides");
    let page = doc.page(1).unwrap();
    let (pi, pp) = doc.parent_page_for(1).unwrap();
    let dx = page.x - doc.parents[pi].pages[pp].x;
    let m = slot.xf * Affine::translate((dx, 0.0)) * doc.text_xf(master);
    let first = xf.to_screen(m * g[0].0);
    assert!(dots.iter().any(|line| (line[0] - first).length() < 0.01), "guide starts at the inherited page offset");
}
