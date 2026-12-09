//! Table-edge selection uses displayed geometry and never mutates source content.
use pagenor_doc::{CellRange, ItemId, RowHeightMode, StoryId};
use pagenor_engine::{Session, ViewInfo};
use pagenor_geom::{Affine, Point};
use pagenor_tools::{Cursor, Mods, PointerEvent, PointerKind, ToolKey};
use serde_json::json;
use std::sync::Arc;

fn fixture() -> (Session, ItemId, StoryId, u64) {
    let mut s = Session::new();
    s.execute("file.new", &json!({"pages":1,"facingPages":false})).unwrap();
    let f = s.execute("frame.create", &json!({"rect":[100,100,400,500],"content":"text"})).unwrap();
    let fid = ItemId(f["id"].as_u64().unwrap());
    let sid = StoryId(f["story"].as_u64().unwrap());
    let tid = s.execute("table.insert", &json!({"rows":5,"cols":3,"width":600})).unwrap()["table"].as_u64().unwrap();
    s.edit(|d, _| {
        let t = Arc::make_mut(d.story_mut(sid).unwrap().tables.get_mut(&tid).unwrap());
        for row in &mut t.rows {
            row.height = 24.0;
            row.mode = RowHeightMode::Exactly;
        }
        for (column, width) in t.columns.iter_mut().zip([120.0, 180.0, 300.0]) {
            column.width = width;
        }
        t.cell_mut(2, 1).unwrap().text.insert(0, "ASCII \u{f0ff} తెలుగు");
        Ok(())
    })
    .unwrap();
    s.set_tool("type");
    s.execute("selection.set", &json!({"ids":[]})).unwrap();
    (s, fid, sid, tid)
}
fn xf(s: &Session, fid: ItemId) -> Affine {
    let d = &s.doc().unwrap().doc;
    let loc = d.find(fid).unwrap();
    s.layout().xf(loc.spread) * d.parent_xf(&loc) * d.text_xf(d.item(fid).unwrap())
}
fn fragment(s: &Session, fid: ItemId, sid: StoryId) -> pagenor_compose::TableFrag {
    s.cache.get(&s.doc().unwrap().doc, sid, None).frame(fid).unwrap().tables[0].clone()
}
fn pointer(s: &mut Session, kind: PointerKind, p: Point, mods: Mods) {
    s.pointer(&PointerEvent::new(kind, p.x, p.y).with_mods(mods), ViewInfo::default()).unwrap();
}
fn click(s: &mut Session, p: Point, mods: Mods) {
    pointer(s, PointerKind::Down, p, mods);
    pointer(s, PointerKind::Up, p, mods);
}
fn range(s: &Session) -> CellRange {
    s.doc().unwrap().selection.cells.unwrap().range
}

#[test]
fn table_edges_select_columns_rows_table_drag_and_shift_without_content_or_history_changes() {
    let (mut s, fid, sid, _) = fixture();
    let before = s.doc().unwrap().doc.clone();
    let undo = s.doc().unwrap().history.undo.len();
    let f = fragment(&s, fid, sid);
    let a = xf(&s, fid);
    let top = |k: f64| a * Point::new(f.rect.x0 + f.rect.width() * k, f.rect.y0 - 2.0);
    assert_eq!(s.cursor(top(0.3), Mods::default(), ViewInfo::default()), Cursor::TableSelectS);
    click(&mut s, top(0.3), Mods::default());
    assert_eq!(range(&s), CellRange::new(0, 1, 4, 1));
    pointer(&mut s, PointerKind::Down, top(0.1), Mods::default());
    pointer(&mut s, PointerKind::Drag, top(0.8), Mods::default());
    pointer(&mut s, PointerKind::Up, top(0.8), Mods::default());
    assert_eq!(range(&s), CellRange::new(0, 0, 4, 2));
    let row = |r: usize| a * Point::new(f.rect.x0 - 2.0, (f.rows[r].1 + f.rows[r].2) / 2.0);
    assert_eq!(s.cursor(row(1), Mods::default(), ViewInfo::default()), Cursor::TableSelectE);
    click(&mut s, row(1), Mods::default());
    assert_eq!(range(&s), CellRange::new(1, 0, 1, 2));
    click(&mut s, row(3), Mods { shift: true, ..Mods::default() });
    assert_eq!(range(&s), CellRange::new(1, 0, 3, 2));
    pointer(&mut s, PointerKind::Down, row(0), Mods::default());
    pointer(&mut s, PointerKind::Drag, row(4), Mods::default());
    pointer(&mut s, PointerKind::Up, row(4), Mods::default());
    assert_eq!(range(&s), CellRange::new(0, 0, 4, 2));
    let corner = a * Point::new(f.rect.x0 - 2.0, f.rect.y0 - 2.0);
    assert_eq!(s.cursor(corner, Mods::default(), ViewInfo::default()), Cursor::TableSelectSe);
    click(&mut s, corner, Mods::default());
    assert_eq!(range(&s), CellRange::new(0, 0, 4, 2));
    assert!(Arc::ptr_eq(&before, &s.doc().unwrap().doc));
    assert_eq!(s.doc().unwrap().history.undo.len(), undo);
    assert!(s.doc().unwrap().interaction.is_none());
}

#[test]
fn table_edges_rtl_merged_top_row_uses_logical_columns_and_owner_caret() {
    let (mut s, fid, sid, tid) = fixture();
    s.execute("table.select", &json!({"story":sid.0,"table":tid,"frame":fid.0,"what":"table"})).unwrap();
    s.execute("table.options", &json!({"story":sid.0,"table":tid,"direction":"rightToLeft"})).unwrap();
    s.execute("table.merge", &json!({"story":sid.0,"table":tid,"rows":[0,0],"cols":[0,2]})).unwrap();
    s.execute("selection.set", &json!({"ids":[]})).unwrap();
    let f = fragment(&s, fid, sid);
    let a = xf(&s, fid);
    let p = a * Point::new(f.rect.x1 - f.rect.width() * 0.1, f.rect.y0 - 2.0);
    click(&mut s, p, Mods::default());
    assert_eq!(range(&s), CellRange::new(0, 0, 4, 0));
    let p = a * Point::new(f.rect.x0 + f.rect.width() * 0.2, f.rect.y0 - 2.0);
    click(&mut s, p, Mods::default());
    assert_eq!(range(&s), CellRange::new(0, 2, 4, 2));
    let caret = s.doc().unwrap().selection.text.unwrap().cell.unwrap();
    assert_eq!((caret.row, caret.col), (0, 0));
    let p = a * Point::new(f.rect.x1 + 2.0, (f.rows[2].1 + f.rows[2].2) / 2.0);
    assert_eq!(s.cursor(p, Mods::default(), ViewInfo::default()), Cursor::TableSelectW);
    click(&mut s, p, Mods::default());
    assert_eq!(range(&s), CellRange::new(2, 0, 2, 2));
}

#[test]
fn table_edges_transform_and_front_object_lock_visibility_guards() {
    let (mut s, fid, sid, _) = fixture();
    s.edit(|d, _| {
        let it = d.item_mut(fid).unwrap();
        it.xf = Affine::translate((550.0, 60.0)) * Affine::rotate(std::f64::consts::FRAC_PI_2);
        Ok(())
    })
    .unwrap();
    let f = fragment(&s, fid, sid);
    let a = xf(&s, fid);
    let p = a * Point::new(f.rect.center().x, f.rect.y0 - 2.0);
    assert_eq!(s.cursor(p, Mods::default(), ViewInfo::default()), Cursor::TableSelectW);
    click(&mut s, p, Mods::default());
    assert_eq!(range(&s), CellRange::new(0, 2, 4, 2));
    s.edit(|d, _| {
        d.item_mut(fid).unwrap().locked = true;
        Ok(())
    })
    .unwrap();
    assert_eq!(s.cursor(p, Mods::default(), ViewInfo::default()), Cursor::Text);
    s.edit(|d, _| {
        d.item_mut(fid).unwrap().locked = false;
        Ok(())
    })
    .unwrap();
    // An opaque front object blocks a table edge underneath it.
    let local = s.layout().to_spread(pagenor_doc::SpreadRef::Doc(0), p);
    s.execute("frame.create", &json!({"rect":[local.x-10.0,local.y-10.0,local.x+10.0,local.y+10.0],"content":"unassigned"})).unwrap();
    s.execute("object.fill", &json!({"swatch":"[Black]"})).unwrap();
    assert_eq!(s.cursor(p, Mods::default(), ViewInfo::default()), Cursor::Text);
}

#[test]
fn table_edges_escape_tool_switch_and_document_switch_never_leave_interactions_or_stale_drags() {
    let (mut s, fid, sid, _) = fixture();
    let f = fragment(&s, fid, sid);
    let a = xf(&s, fid);
    let p = a * Point::new(f.rect.x0 + 10.0, f.rect.y0 - 2.0);
    pointer(&mut s, PointerKind::Down, p, Mods::default());
    assert!(s.tool_busy());
    assert!(s.tool_key(ToolKey::Escape, Mods::default(), ViewInfo::default()).unwrap());
    assert!(!s.tool_busy());
    assert_eq!(s.tool_id(), "type");
    assert!(s.doc().unwrap().interaction.is_none());
    pointer(&mut s, PointerKind::Down, p, Mods::default());
    let first = s.doc().unwrap().selection.clone();
    let (other, _, _, _) = fixture();
    // A second document deliberately reuses the same ids.
    s.add_document(pagenor_engine::DocState::new((*other.doc().unwrap().doc).clone(), None));
    s.cursor(p, Mods::default(), ViewInfo::default());
    assert!(!s.tool_busy());
    let selection = s.doc().unwrap().selection.clone();
    pointer(&mut s, PointerKind::Drag, p + pagenor_geom::Vec2::new(100.0, 0.0), Mods::default());
    pointer(&mut s, PointerKind::Up, p, Mods::default());
    assert_eq!(s.doc().unwrap().selection, selection);
    s.set_active(0);
    assert_eq!(s.doc().unwrap().selection, first);
    pointer(&mut s, PointerKind::Down, p, Mods::default());
    s.set_tool("selection");
    assert!(!s.tool_busy());
    assert!(s.doc().unwrap().interaction.is_none());
}

#[test]
fn table_edges_repeated_header_row_selection_and_cross_frame_drag() {
    let (mut s, fid, sid, tid) = fixture();
    s.execute("table.select", &json!({"story":sid.0,"table":tid,"frame":fid.0,"what":"table"})).unwrap();
    s.execute("table.options", &json!({"story":sid.0,"table":tid,"headerRows":1,"footerRows":1})).unwrap();
    s.edit(|d, _| {
        let it = d.item_mut(fid).unwrap();
        it.path = pagenor_geom::shapes::rectangle(pagenor_geom::Rect::new(100.0, 100.0, 400.0, 180.0));
        Ok(())
    })
    .unwrap();
    let second = s.execute("frame.create", &json!({"rect":[100,250,400,400],"content":"text","caret":false})).unwrap();
    let second = ItemId(second["id"].as_u64().unwrap());
    s.edit(|d, _| {
        d.thread(fid, second)?;
        Ok(())
    })
    .unwrap();
    let cs = s.cache.get(&s.doc().unwrap().doc, sid, None);
    assert!(!cs.frames[1].tables.is_empty(), "table must continue");
    let next = cs.frames[1].tables[0].clone();
    assert!(next.repeated_rows.iter().any(|r| r.0 == 0));
    let row = next.repeated_rows.iter().find(|r| r.0 == 0).unwrap();
    let p = xf(&s, second) * Point::new(next.rect.x0 - 2.0, (row.1 + row.2) / 2.0);
    click(&mut s, p, Mods::default());
    assert_eq!(range(&s), CellRange::new(0, 0, 0, 2));
    assert_eq!(s.doc().unwrap().selection.text.unwrap().frame, Some(second));
    let first = &cs.frames[0].tables[0];
    let row = first.rows.iter().find(|r| r.0 == 1).unwrap();
    let start = xf(&s, fid) * Point::new(first.rect.x0 - 2.0, (row.1 + row.2) / 2.0);
    let row = next.rows.iter().find(|r| r.0 == 3).unwrap();
    let end = xf(&s, second) * Point::new(next.rect.x0 - 2.0, (row.1 + row.2) / 2.0);
    pointer(&mut s, PointerKind::Down, start, Mods::default());
    pointer(&mut s, PointerKind::Drag, end, Mods::default());
    pointer(&mut s, PointerKind::Up, end, Mods::default());
    assert_eq!(range(&s), CellRange::new(1, 0, 3, 2));
}

#[test]
fn table_edges_nested_groups_zoom_and_vertical_frame_map_to_displayed_edges() {
    let (mut s, fid, sid, _) = fixture();
    let r = s.execute("frame.create", &json!({"rect":[450,100,470,120],"content":"unassigned","caret":false})).unwrap()["id"].clone();
    let group = s.execute("object.group", &json!({"ids":[fid.0,r]})).unwrap()["id"].as_u64().unwrap();
    s.edit(|d, _| {
        d.item_mut(ItemId(group)).unwrap().xf = Affine::translate((20.0, 20.0)) * Affine::scale(0.75);
        Ok(())
    })
    .unwrap();
    s.set_tool("type");
    let f = fragment(&s, fid, sid);
    let a = xf(&s, fid);
    let p = a * Point::new(f.rect.center().x, f.rect.y0 - 2.0);
    assert_eq!(s.cursor(p, Mods::default(), ViewInfo::at_zoom(2.0)), Cursor::TableSelectS);
    click(&mut s, p, Mods::default());
    assert_eq!(range(&s), CellRange::new(0, 2, 4, 2));
    s.edit(|d, _| {
        d.item_mut(ItemId(group)).unwrap().locked = true;
        Ok(())
    })
    .unwrap();
    assert_eq!(s.cursor(p, Mods::default(), ViewInfo::default()), Cursor::Text);
    // Vertical composition's local quarter-turn is part of the mapping too.
    let (mut s, fid, sid, _) = fixture();
    s.execute("object.textFrameOptions", &json!({"ids":[fid.0],"vertical":true})).unwrap();
    let f = fragment(&s, fid, sid);
    let a = xf(&s, fid);
    let p = a * Point::new(f.rect.center().x, f.rect.y0 - 1.0);
    assert_eq!(s.cursor(p, Mods::default(), ViewInfo::default()), Cursor::TableSelectW);
}

#[test]
fn table_edges_invalid_geometry_and_offscreen_tolerance_return_none_without_panics() {
    let (s, fid, sid, tid) = fixture();
    let d = &s.doc().unwrap().doc;
    let t = &d.story(sid).unwrap().tables[&tid];
    let cs = s.cache.get(d, sid, None);
    let f = fragment(&s, fid, sid);
    for n in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(pagenor_compose::table_column_at_x(t, f.rect, n, true).is_none());
        assert!(pagenor_compose::table_row_at_y(&f, n, true).is_none());
        assert!(pagenor_compose::hit_table_edge(&cs, 0, &d.story(sid).unwrap().tables, Point::new(n, 0.0), 4.0).is_none());
    }
    for tol in [-1.0, 0.0, f64::NAN, f64::INFINITY] {
        assert!(pagenor_compose::hit_table_edge(&cs, 0, &d.story(sid).unwrap().tables, f.rect.origin(), tol).is_none());
    }
    assert!(pagenor_compose::table_column_at_x(t, pagenor_geom::Rect::ZERO, 0.0, true).is_none());
    assert!(pagenor_compose::table_column_at_x(t, f.rect, f.rect.x1 + 5.0, false).is_none());
    assert!(pagenor_compose::table_row_at_y(&f, f.rect.y1 + 5.0, false).is_none());
    assert_eq!(pagenor_compose::table_row_at_y(&f, f.rect.y1 + 5.0, true), Some(4));
}

#[test]
fn table_edges_explicit_frame_requires_visible_table_and_source_edit_remains_undoable() {
    let (mut s, fid, sid, tid) = fixture();
    let other = s.execute("frame.create", &json!({"rect":[450,200,550,300],"content":"text","caret":false})).unwrap()["id"].as_u64().unwrap();
    s.edit(|d, _| {
        d.thread(fid, ItemId(other))?;
        Ok(())
    })
    .unwrap();
    let before = s.doc().unwrap().selection.clone();
    assert!(s.execute("table.select", &json!({"story":sid.0,"table":tid,"frame":other,"what":"table"})).is_err());
    assert_eq!(s.doc().unwrap().selection, before);
    let f = fragment(&s, fid, sid);
    let p = xf(&s, fid) * Point::new(f.rect.x0 - 2.0, f.rect.y0 - 2.0);
    pointer(&mut s, PointerKind::Down, p, Mods::default());
    let doc = s.doc().unwrap().doc.clone();
    let undo = s.doc().unwrap().history.undo.len();
    s.execute("table.setCell", &json!({"story":sid.0,"table":tid,"row":2,"col":1,"text":"Edited Unicode తెలుగు"})).unwrap();
    assert_eq!(s.doc().unwrap().history.undo.len(), undo + 1);
    // Escape during an unfinished selection must never roll back a subsequent edit.
    s.tool_key(ToolKey::Escape, Mods::default(), ViewInfo::default()).unwrap();
    assert_eq!(s.doc().unwrap().doc.story(sid).unwrap().tables[&tid].cell(2, 1).unwrap().text.text, "Edited Unicode తెలుగు");
    s.execute("edit.undo", &json!({})).unwrap();
    assert!(Arc::ptr_eq(&doc, &s.doc().unwrap().doc));
}

#[test]
fn table_edges_keep_four_screen_pixel_reach_under_nonuniform_scale() {
    let (mut s, fid, sid, _) = fixture();
    s.edit(|d, _| {
        d.item_mut(fid).unwrap().xf = Affine::scale_non_uniform(1.4, 0.25);
        Ok(())
    })
    .unwrap();
    let f = fragment(&s, fid, sid);
    let a = xf(&s, fid);
    // Six inner points become only 1.5 screen pixels above this compressed table.
    let p = a * Point::new(f.rect.center().x, f.rect.y0 - 6.0);
    assert_eq!(s.cursor(p, Mods::default(), ViewInfo::default()), Cursor::TableSelectS);
    // Twenty inner points are five screen pixels outside the selection zone.
    let p = a * Point::new(f.rect.center().x, f.rect.y0 - 20.0);
    assert_eq!(s.cursor(p, Mods::default(), ViewInfo::default()), Cursor::Text);
}
