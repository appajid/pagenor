//! A swatch dragged from the Swatches panel onto an object colours that object, as in InDesign: let go over its edge and
//! the swatch becomes its stroke, anywhere else inside it its fill. One command, so one undo step. A drop over no
//! object, or over a locked one, changes nothing, and the selection stays as it was.

use egui::{Pos2, Rect};
use pagenor_doc::{Content, Item, ItemId};
use pagenor_geom::Point;
use pagenor_tools::CanvasLayout;
use serde_json::json;

use super::Xf;
use crate::DesignApp;
use crate::panels::swatches::SwatchDrag;

/// How far from an object's outline, in screen pixels, a drop still lands on its edge (beside half the stroke's weight).
const EDGE_PX: f64 = 4.0;

/// Where a swatch dropped at a canvas point lands: the object, and whether on its stroke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Landing {
    pub id: ItemId,
    pub stroke: bool,
    /// The object's box on screen, which the drop outlines.
    pub mark: Rect,
}

/// Where a swatch let go at screen point `at` over the canvas lands; `None` over no object or a locked one. `rect` is the
/// view rect the canvas maps through, `area` the part of the screen it shows (larger than `rect` while the view is
/// rotated).
pub(crate) fn landing(app: &DesignApp, rect: Rect, area: Rect, at: Pos2) -> Option<Landing> {
    if !area.contains(at) {
        return None;
    }
    let v = app.view()?;
    let xf = Xf::new(rect, v);
    let st = app.session.active()?;
    let doc = &st.doc;
    let layout = CanvasLayout::new(doc, st.editing_parents);
    let (spread, sp) = layout.spread_at(xf.to_canvas(at))?;
    let tol = EDGE_PX / v.zoom.max(1e-6);
    // The object in front under the pointer, locked or not: a drop on a locked object is refused, never handed to the
    // object behind it.
    let front = front_item(doc, spread, sp, tol)?;
    // A group is coloured through the member under the pointer, as its own fill and stroke never show. A locked group
    // on the way locks what it holds, and a group whose only member there is hidden takes nothing.
    let (mut it, mut parent, mut locked) = (front, pagenor_geom::Affine::IDENTITY, front.locked);
    let mut depth = 0;
    while it.is_group() && !it.has_nested_items() {
        depth += 1;
        if depth > 64 {
            return None;
        }
        let group = parent * it.xf;
        // Only the children the canvas draws: a multi-state object's inactive states take no drop.
        let member = it
            .shown_children()
            .filter(|c| !c.hidden && doc.layer(c.layer).is_none_or(|l| l.visible) && hits(doc, c, group * c.xf, sp, tol, depth))
            .last()?;
        parent = group;
        it = member.as_ref();
        locked |= it.locked || doc.layer(it.layer).is_some_and(|l| l.locked);
    }
    if locked || doc.layer(front.layer).is_some_and(|l| l.locked) {
        return None;
    }
    let to_spread = parent * it.xf;
    let mark = xf.rect((layout.xf(spread) * parent).transform_rect_bbox(it.bounds()));
    Some(Landing { id: it.id, stroke: on_edge(doc, it, to_spread, sp, tol), mark })
}

/// The frontmost shown object on spread `spread` under `p` (spread space), whether or not it or its layer is locked:
/// what a click there would hit, or an object whose visible stroke reaches `p` past that.
fn front_item(doc: &pagenor_doc::Document, spread: pagenor_doc::SpreadRef, p: Point, tol: f64) -> Option<&Item> {
    let mut items: Vec<&std::sync::Arc<Item>> = doc.spread(spread)?.items.iter().collect();
    items.sort_by_key(|it| doc.layer_rank(it.layer));
    items
        .into_iter()
        .rev()
        .find(|it| !it.hidden && doc.layer(it.layer).is_none_or(|l| l.visible) && hits(doc, it, it.xf, p, tol, 0))
        .map(|it| it.as_ref())
}

/// Whether a drop at `p` (spread space) is on `it`, whose own space maps to the spread through `to_spread`: what a
/// click there would hit, or its visible stroke, which reaches further where the stroke lies outside the outline or a
/// miter join rounds a corner.
fn hits(doc: &pagenor_doc::Document, it: &Item, to_spread: pagenor_geom::Affine, p: Point, tol: f64, depth: usize) -> bool {
    if depth > 64 || !to_spread.determinant().is_finite() || to_spread.determinant().abs() < 1e-12 {
        return false;
    }
    use pagenor_geom::hit::distance_to_outline;
    // A group is hit through the members the canvas shows, each by its own painted stroke and at its own scale: a hidden
    // member doesn't block what is behind the group, and a member's outside stroke reaches as far as it does alone.
    if it.is_group() && !it.has_nested_items() {
        return it
            .shown_children()
            .filter(|c| !c.hidden && doc.layer(c.layer).is_none_or(|l| l.visible))
            .any(|c| hits(doc, c, to_spread * c.xf, p, tol, depth + 1));
    }
    // The item's own space, and its parent's: `edit_hit` takes the parent's and applies `it.xf` itself, then measures
    // the tolerance in the item's own space, so it is scaled by everything down to the item, `it.xf` included.
    let q = to_spread.inverse() * p;
    let parent = it.xf * q;
    let scale = to_spread.determinant().abs().sqrt().max(1e-9);
    pagenor_doc::edit_hit(it, parent, tol / scale) || on_stroke(doc, it, q) || distance_to_outline(&(to_spread * it.path.to_bezpath()), p) <= tol
}

/// Whether `q` (the item's own space) is on `it`'s visible stroke: the bands the renderer paints, with the stroke's
/// type, caps, joins, dash pattern, gap colour and alignment, its corners and its arrowheads.
fn on_stroke(doc: &pagenor_doc::Document, it: &Item, q: Point) -> bool {
    use pagenor_geom::hit::fill_contains;
    if doc.resolve_color(&it.stroke.swatch, it.stroke.tint).is_none()
        && pagenor_color::swatch::resolve_gradient(&doc.swatches, &it.stroke.swatch).is_none()
    {
        return false;
    }
    let path = pagenor_render::stroked_path(it);
    pagenor_render::stroke_bands(doc, it).iter().any(|band| {
        fill_contains(&band.region, pagenor_geom::FillRule::NonZero, q)
            && band.side.is_none_or(|inside| inside == fill_contains(&path, pagenor_geom::FillRule::NonZero, q))
    })
}

/// Whether `p` (spread space) is on `it`'s edge: on its visible stroke, or within `tol` of its outline, as the screen
/// shows it. An open path has only its stroke to colour; a group, whose members carry the outlines, takes the
/// swatch as its fill.
fn on_edge(doc: &pagenor_doc::Document, it: &Item, to_spread: pagenor_geom::Affine, p: Point, tol: f64) -> bool {
    if !to_spread.determinant().is_finite() || to_spread.determinant().abs() < 1e-12 {
        return false;
    }
    if matches!(it.content, Content::Group { .. }) && !it.has_nested_items() {
        return false;
    }
    if !it.path.is_closed() {
        return true;
    }
    on_stroke(doc, it, to_spread.inverse() * p) || pagenor_geom::hit::distance_to_outline(&(to_spread * it.path.to_bezpath()), p) <= tol
}

pub(crate) fn take(app: &mut DesignApp, ui: &egui::Ui, rect: Rect, area: Rect) {
    if !ui.is_enabled() || app.ui.dialog.is_some() || !ui.rect_contains_pointer(area) {
        return;
    }
    let Some(payload) = egui::DragAndDrop::payload::<SwatchDrag>(ui.ctx()) else { return };
    if app.session.active().is_none_or(|st| st.uid != payload.document) {
        return;
    }
    let Some(at) = ui.ctx().pointer_latest_pos() else { return };
    let Some(target) = landing(app, rect, area, at) else { return };
    ui.painter_at(area).rect_stroke(target.mark, 0.0, egui::Stroke::new(2.0, crate::theme::Tokens::get(ui.ctx()).accent), egui::StrokeKind::Inside);
    if ui.input(|i| i.pointer.any_released()) {
        egui::DragAndDrop::clear_payload(ui.ctx());
        let _ = app.run(if target.stroke { "object.stroke" } else { "object.fill" }, json!({"ids":[target.id.0],"swatch":payload.name}));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::Services;
    use pagenor_doc::SpreadRef;
    use pagenor_engine::Session;
    fn app() -> (DesignApp, ItemId, ItemId) {
        let mut app = DesignApp::new(Session::new(), Services::default());
        app.run("file.new", json!({"facingPages":false})).unwrap();
        app.run("swatch.create", json!({"name":"Drop Blue","color":"#1e90ff"})).unwrap();
        let a = app.run("frame.create", json!({"rect":[72,72,172,172]})).unwrap()["id"].as_u64().unwrap();
        let b = app.run("frame.create", json!({"rect":[300,72,400,172]})).unwrap()["id"].as_u64().unwrap();
        app.run("selection.set", json!({"ids":[b]})).unwrap();
        // A single-sided spread is centred on its spine; fit it into this synthetic viewport.
        *app.view_mut().unwrap() = crate::View { zoom: 1., origin: Point::new(-1000., -1000.), fitted: true, ..Default::default() };
        (app, ItemId(a), ItemId(b))
    }
    fn at(app: &DesignApp, area: Rect, p: Point) -> Pos2 {
        let st = app.session.doc().unwrap();
        let layout = CanvasLayout::new(&st.doc, st.editing_parents);
        let at = Xf::new(area, app.view().unwrap()).to_screen(layout.xf(SpreadRef::Doc(0)) * p);
        assert!(area.contains(at), "fixture target must be on screen: {at:?}");
        at
    }
    fn release(app: &mut DesignApp, document: u64, point: Point, name: &str) {
        let ctx = egui::Context::default();
        let area = Rect::from_min_size(egui::pos2(0., 0.), egui::vec2(2000., 2000.));
        let pos = at(app, area, point);
        for pressed in [true, false] {
            let raw = egui::RawInput {
                screen_rect: Some(area),
                events: vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() },
                ],
                ..Default::default()
            };
            let mut output = ctx.run_ui(raw, |ui| {
                if pressed {
                    egui::DragAndDrop::set_payload(ui.ctx(), SwatchDrag { document, name: name.to_owned() });
                }
                take(app, ui, area, area);
            });
            output.textures_delta.clear();
        }
    }
    #[test]
    fn swatch_drop_targets_fill_or_edge_without_changing_selection_and_undoes_once() {
        let (mut app, a, b) = app();
        let uid = app.session.doc().unwrap().uid;
        let before = app.session.doc().unwrap().doc.clone();
        release(&mut app, uid, Point::new(122., 122.), "Drop Blue");
        assert_eq!(app.session.doc().unwrap().doc.item(a).unwrap().fill.swatch, "Drop Blue");
        assert_eq!(app.session.doc().unwrap().selection.items, [b]);
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(serde_json::to_value(&*before).unwrap(), serde_json::to_value(&*app.session.doc().unwrap().doc).unwrap());
        release(&mut app, uid, Point::new(72., 122.), "Drop Blue");
        assert_eq!(app.session.doc().unwrap().doc.item(a).unwrap().stroke.swatch, "Drop Blue");
        assert_eq!(app.session.doc().unwrap().selection.items, [b]);
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(serde_json::to_value(&*before).unwrap(), serde_json::to_value(&*app.session.doc().unwrap().doc).unwrap());
    }
    #[test]
    fn locked_front_objects_and_foreign_payloads_refuse_drops() {
        let (mut app, a, _) = app();
        let uid = app.session.doc().unwrap().uid;
        let area = Rect::from_min_size(egui::pos2(0., 0.), egui::vec2(2000., 2000.));
        let pos = at(&app, area, Point::new(122., 122.));
        assert_eq!(landing(&app, area, area, pos).unwrap().id, a);
        release(&mut app, uid + 1, Point::new(122., 122.), "Drop Blue");
        assert_ne!(app.session.doc().unwrap().doc.item(a).unwrap().fill.swatch, "Drop Blue");
        let top = app.run("frame.create", json!({"rect":[72,72,172,172]})).unwrap()["id"].as_u64().unwrap();
        app.run("object.lock", json!({"ids":[top]})).unwrap();
        assert!(landing(&app, area, area, pos).is_none());
        let before = app.session.doc().unwrap().doc.clone();
        release(&mut app, uid, Point::new(122., 122.), "Drop Blue");
        assert_eq!(serde_json::to_value(&*before).unwrap(), serde_json::to_value(&*app.session.doc().unwrap().doc).unwrap());
    }
    #[test]
    fn grouped_members_are_targeted_and_hidden_or_locked_groups_refuse_drops() {
        let (mut app, a, b) = app();
        app.run("object.group", json!({"ids":[a.0,b.0]})).unwrap();
        let group = app.session.doc().unwrap().selection.items[0];
        let area = Rect::from_min_size(egui::pos2(0., 0.), egui::vec2(2000., 2000.));
        let pos = at(&app, area, Point::new(122., 122.));
        assert_eq!(landing(&app, area, area, pos).unwrap().id, a);
        let gap = at(&app, area, Point::new(230., 122.));
        assert!(landing(&app, area, area, gap).is_none(), "the gap between members is not a painted group");
        app.run("object.hide", json!({"ids":[b.0]})).unwrap();
        let hidden = at(&app, area, Point::new(350., 122.));
        assert!(landing(&app, area, area, hidden).is_none());
        app.run("object.lock", json!({"ids":[group.0]})).unwrap();
        assert!(landing(&app, area, area, pos).is_none());
    }

    #[test]
    fn transformed_outside_strokes_hit_the_painted_band_and_singular_transforms_refuse() {
        use pagenor_geom::{Affine, Rect as DRect};
        let (app, _, _) = app();
        let doc = &app.session.doc().unwrap().doc;
        let mut item =
            Item::new(ItemId(91), doc.default_layer(), pagenor_doc::Shape::Rectangle, pagenor_geom::shapes::rectangle(DRect::new(0., 0., 100., 50.)));
        item.stroke.weight = 12.;
        item.stroke.swatch = "Drop Blue".into();
        item.stroke.align = pagenor_doc::StrokeAlign::Outside;
        item.xf = Affine::translate((260., 200.)) * Affine::rotate(0.4) * Affine::scale_non_uniform(2., 0.5);
        let p = item.xf * Point::new(106., 25.);
        assert!(hits(doc, &item, item.xf, p, 0., 0));
        assert!(on_edge(doc, &item, item.xf, p, 0.));
        assert!(!hits(doc, &item, Affine::scale(0.), p, 0., 0));
        assert!(!hits(doc, &item, Affine::scale(f64::NAN), p, 0., 0));
    }
}
