//! Non-undoable table-edge selection, using the existing table.select command.
use crate::{Action, Cursor, PointerEvent, ToolContext};
use pagenor_compose as compose;
use pagenor_doc::{ItemId, SpreadRef, StoryId};
use pagenor_geom::{Affine, Point, Rect, Vec2};
use serde_json::json;

/// Reach outside a table's outer edge (in screen pixels) for row, column, and table selection.
const EDGE_OUTER_PX: f64 = 4.0;

/// A table selection edge hit on hover or press, with the frame's canvas → inner-space mapping.
#[derive(Clone, Copy)]
struct EdgeHit {
    frame: ItemId,
    story: StoryId,
    hit: compose::TableEdgeHit,
    inv: Affine,
    cursor: Cursor,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EdgeAxis {
    Column,
    Row,
    Table,
}

/// Active column, row, or table selection started on a table's outer edge.
#[derive(Clone, Copy)]
pub(super) struct EdgeSelect {
    frame: ItemId,
    story: StoryId,
    table: u64,
    axis: EdgeAxis,
    anchor: (usize, usize),
    last: (usize, usize),
    last_frame: ItemId,
    frag_rect: Rect,
    inv: Affine,
    cursor: Cursor,
}

/// Map a canvas-space inward direction vector (`+x` right, `+y` down) to the 8-way selection arrow.
fn select_cursor(d: Vec2) -> Cursor {
    if !(d.x.is_finite() && d.y.is_finite()) || (d.x == 0.0 && d.y == 0.0) {
        return Cursor::TableSelectS;
    }
    let idx = (d.y.atan2(d.x) / std::f64::consts::FRAC_PI_4).round().rem_euclid(8.0) as usize;
    match idx {
        0 => Cursor::TableSelectE,
        1 => Cursor::TableSelectSe,
        2 => Cursor::TableSelectS,
        3 => Cursor::TableSelectSw,
        4 => Cursor::TableSelectW,
        5 => Cursor::TableSelectNw,
        6 => Cursor::TableSelectN,
        _ => Cursor::TableSelectNe,
    }
}

enum FrameEdge {
    Hit(EdgeHit),
    Occluded,
    Miss,
}

fn edge_at_frame(
    cx: &ToolContext,
    _sr: SpreadRef,
    it: &pagenor_doc::Item,
    pos: Point,
    stories: &mut std::collections::HashMap<StoryId, std::sync::Arc<compose::ComposedStory>>,
) -> FrameEdge {
    let Some(sid) = it.text_frame().map(|tf| tf.story) else { return FrameEdge::Miss };
    let Some(story) = cx.doc.story(sid) else { return FrameEdge::Miss };
    if story.tables.is_empty() {
        return FrameEdge::Miss;
    }
    let Some(parent) = cx.item_canvas_xf(it.id) else { return FrameEdge::Miss };
    let xf = parent * cx.doc.text_xf(it);
    let det = xf.determinant().abs();
    if !(det.is_finite() && det > 1e-12) {
        return FrameEdge::Miss;
    }
    let inv = xf.inverse();
    let local = inv * pos;
    let cs = stories.entry(sid).or_insert_with(|| cx.cache.get(cx.doc, sid, None));
    let Some(fi) = cs.frames.iter().position(|f| f.frame == it.id) else {
        return FrameEdge::Miss;
    };
    let k = inv.as_coeffs();
    let reach = cx.tol(EDGE_OUTER_PX);
    let (tx, ty) = (reach * k[0].hypot(k[2]), reach * k[1].hypot(k[3]));
    if let Some(hit) = compose::hit_table_edge_with_tolerances(cs, fi, &story.tables, local, tx, ty) {
        let d_inner = match hit.edge {
            compose::TableEdge::Column(_) => Vec2::new(0.0, 1.0),
            compose::TableEdge::Row(_) => Vec2::new(if hit.rtl { -1.0 } else { 1.0 }, 0.0),
            compose::TableEdge::Table => Vec2::new(if hit.rtl { -1.0 } else { 1.0 }, 1.0),
        };
        let origin = xf * Point::ORIGIN;
        let d = (xf * Point::new(d_inner.x, d_inner.y)) - origin;
        return FrameEdge::Hit(EdgeHit { frame: it.id, story: sid, hit, inv, cursor: select_cursor(d) });
    }
    if cs.frames[fi].tables.iter().any(|t| t.rect.contains(local)) {
        return FrameEdge::Occluded;
    }
    FrameEdge::Miss
}

/// Inspect only the pointer's spread, frontmost first, including nested groups.
fn edge_at(cx: &ToolContext, pos: Point) -> Option<EdgeHit> {
    let (sr, sp) = cx.layout.spread_at(pos)?;
    let spread = cx.doc.spread(sr)?;
    let mut items: Vec<_> = spread.items.iter().collect();
    items.sort_by_key(|it| cx.doc.layer_rank(it.layer));
    let mut stories = std::collections::HashMap::new();
    for it in items.into_iter().rev() {
        match edge_in_item(cx, sr, it, pos, sp, 0, &mut stories) {
            FrameEdge::Hit(hit) => return Some(hit),
            FrameEdge::Occluded => return None,
            FrameEdge::Miss => {}
        }
    }
    None
}
fn edge_in_item(
    cx: &ToolContext,
    sr: SpreadRef,
    it: &pagenor_doc::Item,
    pos: Point,
    parent_pos: Point,
    depth: usize,
    stories: &mut std::collections::HashMap<StoryId, std::sync::Arc<compose::ComposedStory>>,
) -> FrameEdge {
    if depth >= 64 || it.hidden || it.locked || cx.doc.layer(it.layer).is_some_and(|l| !l.visible || l.locked) {
        return FrameEdge::Miss;
    }
    let det = it.xf.determinant().abs();
    if !(det.is_finite() && det > 1e-12) {
        return FrameEdge::Miss;
    }
    let local = it.xf.inverse() * parent_pos;
    let children: Vec<_> = it.shown_children().collect();
    for child in children.into_iter().rev() {
        match edge_in_item(cx, sr, child, pos, local, depth + 1, stories) {
            FrameEdge::Miss => {}
            hit => return hit,
        }
    }
    match edge_at_frame(cx, sr, it, pos, stories) {
        FrameEdge::Miss => {}
        hit => return hit,
    }
    if pagenor_doc::edit_hit(it, parent_pos, cx.tol(4.0)) { FrameEdge::Occluded } else { FrameEdge::Miss }
}

fn edge_anchor(cx: &ToolContext, story: StoryId, table: u64, axis: EdgeAxis, idx: usize, shift: bool) -> (usize, usize) {
    if !shift || axis == EdgeAxis::Table {
        return (idx, idx);
    }
    let Some(t) = cx.doc.story(story).and_then(|s| s.tables.get(&table)) else {
        return (idx, idx);
    };
    let (nr, nc) = (t.nrows(), t.ncols());
    if let Some(ts) = cx.selection.cells.filter(|ts| ts.story == story && ts.table == table) {
        let r = ts.range;
        let full_rows = r.c0 == 0 && r.c1.saturating_add(1) == nc;
        let full_cols = r.r0 == 0 && r.r1.saturating_add(1) == nr;
        return match axis {
            EdgeAxis::Column if !full_rows || full_cols => (r.c0, r.c1),
            EdgeAxis::Row if !full_cols || full_rows => (r.r0, r.r1),
            _ => (idx, idx),
        };
    }
    if let Some(c) = cx.selection.text.filter(|t| t.story == story).and_then(|t| t.cell).filter(|c| c.table == table && c.footnote_id().is_none()) {
        return match axis {
            EdgeAxis::Column => (c.col, c.col),
            EdgeAxis::Row => (c.row, c.row),
            EdgeAxis::Table => (idx, idx),
        };
    }
    (idx, idx)
}

fn edge_select_action(story: StoryId, table: u64, frame: ItemId, axis: EdgeAxis, range: (usize, usize)) -> Action {
    let params = match axis {
        EdgeAxis::Column => json!({"story": story.0, "table": table, "frame": frame.0, "cols": [range.0, range.1], "what": "column"}),
        EdgeAxis::Row => json!({"story": story.0, "table": table, "frame": frame.0, "rows": [range.0, range.1], "what": "row"}),
        EdgeAxis::Table => json!({"story": story.0, "table": table, "frame": frame.0, "what": "table"}),
    };
    Action::Exec("table.select".into(), params)
}

impl EdgeSelect {
    pub(super) fn start(cx: &ToolContext, ev: &PointerEvent) -> Option<(Self, Action)> {
        let e = edge_at(cx, ev.pos)?;
        let (axis, idx) = match e.hit.edge {
            compose::TableEdge::Column(c) => (EdgeAxis::Column, c),
            compose::TableEdge::Row(r) => (EdgeAxis::Row, r),
            compose::TableEdge::Table => (EdgeAxis::Table, 0),
        };
        let anchor = edge_anchor(cx, e.story, e.hit.table, axis, idx, ev.mods.shift);
        let range = (anchor.0.min(idx), anchor.1.max(idx));
        let action = edge_select_action(e.story, e.hit.table, e.frame, axis, range);
        Some((
            Self {
                frame: e.frame,
                story: e.story,
                table: e.hit.table,
                axis,
                anchor,
                last: range,
                last_frame: e.frame,
                frag_rect: e.hit.rect,
                inv: e.inv,
                cursor: e.cursor,
            },
            action,
        ))
    }
    pub(super) fn cursor(&self) -> Cursor {
        self.cursor
    }
    pub(super) fn valid(&self, cx: &ToolContext) -> bool {
        let Some(s) = cx.selection.cells.filter(|s| s.story == self.story && s.table == self.table) else { return false };
        let selected = match self.axis {
            EdgeAxis::Column => (s.range.c0, s.range.c1),
            EdgeAxis::Row => (s.range.r0, s.range.r1),
            EdgeAxis::Table => self.last,
        };
        selected == self.last && cx.doc.item(self.frame).is_some_and(|it| !it.locked) && !cx.doc.ancestor_locked(self.frame)
    }
    pub(super) fn drag(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        let Some(table) = cx.doc.story(self.story).and_then(|s| s.tables.get(&self.table)) else { return vec![] };
        let (frame, next) = match self.axis {
            EdgeAxis::Table => return vec![],
            EdgeAxis::Column => {
                let local = self.inv * ev.pos;
                let Some(c) = compose::table_column_at_x(table, self.frag_rect, local.x, true) else { return vec![] };
                (self.frame, (self.anchor.0.min(c), self.anchor.1.max(c)))
            }
            EdgeAxis::Row => {
                let cs = cx.cache.get(cx.doc, self.story, None);
                let mut best: Option<(f64, ItemId, usize)> = None;
                for ft in &cs.frames {
                    let Some(it) = cx.doc.item(ft.frame) else { continue };
                    if it.hidden || it.locked || cx.doc.ancestor_locked(it.id) || cx.doc.layer(it.layer).is_some_and(|l| !l.visible || l.locked) {
                        continue;
                    }
                    let Some(parent) = cx.item_canvas_xf(it.id) else { continue };
                    let xf = parent * cx.doc.text_xf(it);
                    let det = xf.determinant().abs();
                    if !(det.is_finite() && det > 1e-12) {
                        continue;
                    }
                    let local = xf.inverse() * ev.pos;
                    for frag in ft.tables.iter().filter(|t| t.table == self.table) {
                        let r = frag.rect;
                        if !(r.x0.is_finite() && r.x1.is_finite() && r.y0.is_finite() && r.y1.is_finite() && r.x0 <= r.x1 && r.y0 <= r.y1) {
                            continue;
                        }
                        let p = Point::new(local.x.clamp(r.x0, r.x1), local.y.clamp(r.y0, r.y1));
                        if let Some(row) = compose::table_row_at_y(frag, p.y, true) {
                            let distance = (ev.pos - xf * p).hypot();
                            if distance.is_finite() && best.is_none_or(|(d, ..)| distance < d) {
                                best = Some((distance, it.id, row));
                            }
                        }
                    }
                }
                let Some((_, frame, row)) = best else { return vec![] };
                (frame, (self.anchor.0.min(row), self.anchor.1.max(row)))
            }
        };
        if next == self.last && frame == self.last_frame {
            return vec![];
        }
        self.last = next;
        self.last_frame = frame;
        vec![edge_select_action(self.story, self.table, frame, self.axis, next)]
    }
}
pub(super) fn cursor(cx: &ToolContext, p: Point) -> Option<Cursor> {
    edge_at(cx, p).map(|e| e.cursor)
}
