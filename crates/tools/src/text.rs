//! Type tool (T): click in a frame to place the caret, drag in a frame to select text, drag on
//! empty canvas to draw a new text frame. Keys move the caret / delete; typing goes through
//! `text.insert` (sent by the UI as text input).

mod table_edges;

use pagenor_geom::Point;
use serde_json::json;

use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey, frame::snapped_drag_rect, rect_json, spread_json};

#[derive(Default)]
pub struct TypeTool {
    /// Vertical Type Tool: frames it draws set text vertically.
    pub vertical: bool,
    prev_tool: Option<String>,
    start: Option<Point>,
    selecting: Option<u64>,
    drawing: bool,
    /// A press on a table whose whole rows or columns are selected: (frame, press point in
    /// spread space) — a drag moves them, a click places the caret.
    cell_drag: Option<(u64, Point)>,
    /// Snap guides while drawing a frame.
    guides: Vec<Overlay>,
    /// The press selected a word, line, paragraph or story (several clicks): drags keep it.
    unit_selected: bool,
    edge: Option<table_edges::EdgeSelect>,
}

/// Are whole rows or whole columns of a table selected?
fn whole_rows_or_cols(cx: &ToolContext) -> bool {
    let Some(ts) = cx.selection.cells else { return false };
    let Some(t) = cx.doc.story(ts.story).and_then(|s| s.tables.get(&ts.table)) else { return false };
    let r = ts.range;
    (r.c0 == 0 && r.c1 + 1 == t.ncols()) || (r.r0 == 0 && r.r1 + 1 == t.nrows())
}

impl TypeTool {
    pub fn vertical() -> Self {
        TypeTool { vertical: true, ..Default::default() }
    }
}

impl Tool for TypeTool {
    fn id(&self) -> &'static str {
        if self.vertical { "verticalType" } else { "type" }
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        match ev.kind {
            PointerKind::Down | PointerKind::DoubleClick | PointerKind::TripleClick => {
                self.start = Some(ev.pos);
                self.drawing = false;
                self.selecting = None;
                self.cell_drag = None;
                self.unit_selected = false;
                self.edge = None;
                if let Some((edge, action)) = table_edges::EdgeSelect::start(cx, ev) {
                    self.edge = Some(edge);
                    return vec![action];
                }
                if let Some((_, id)) = cx.hit_leaf(ev.pos).or_else(|| cx.hit(ev.pos))
                    && let Some(it) = cx.doc.item(id)
                    && !matches!(it.content, pagenor_doc::Content::Graphic(_) | pagenor_doc::Content::Group { .. })
                    && (it.is_text_frame() || (!it.locked && cx.doc.layer(it.layer).is_none_or(|l| !l.locked)))
                    && !cx.doc.ancestor_locked(id)
                {
                    let sp = cx.layout.spread_at(ev.pos).map(|(_, p)| p).unwrap_or(ev.pos);
                    let clicks = ev.click_count();
                    // Whole rows/columns selected: wait to see whether this is a drag.
                    if clicks == 1 && !ev.mods.shift && whole_rows_or_cols(cx) {
                        self.cell_drag = Some((id.0, sp));
                        return vec![];
                    }
                    self.selecting = Some(id.0);
                    // Two presses select a word (or a run of spaces), three a line, four a
                    // paragraph, five the story.
                    if clicks >= 2 {
                        self.unit_selected = true;
                        let unit = match clicks {
                            2 => "word",
                            3 => "line",
                            4 => "paragraph",
                            _ => "story",
                        };
                        return vec![Action::Exec("text.selectAt".into(), json!({"frame": id.0, "point": [sp.x, sp.y], "unit": unit}))];
                    }
                    let cmd = if ev.mods.shift { "text.extendTo" } else { "text.placeCaret" };
                    return vec![Action::Exec(cmd.into(), json!({"frame": id.0, "point": [sp.x, sp.y]}))];
                }
                vec![]
            }
            PointerKind::Drag => {
                if self.edge.as_ref().is_some_and(|edge| !edge.valid(cx)) {
                    self.edge = None;
                    self.start = None;
                }
                if let Some(edge) = &mut self.edge {
                    return edge.drag(cx, ev);
                }
                let Some(a) = self.start else { return vec![] };
                if self.cell_drag.is_some() || self.unit_selected {
                    return vec![];
                }
                if let Some(fid) = self.selecting {
                    let sp = cx.layout.spread_at(ev.pos).map(|(_, p)| p).unwrap_or(ev.pos);
                    return vec![Action::Exec("text.extendTo".into(), json!({"frame": fid, "point": [sp.x, sp.y]}))];
                }
                if (ev.pos - a).hypot() < cx.tol(3.0) && !self.drawing {
                    return vec![];
                }
                let Some((sr, sa)) = cx.layout.spread_at(a) else { return vec![] };
                // Drawn like the frame tools: the press point and the moving edges snap.
                let sa = if cx.snap.any() { crate::snap::snap_point(cx, sr, sa).0 } else { sa };
                let (r, guides) = snapped_drag_rect(cx, sr, sa, cx.layout.to_spread(sr, ev.pos), ev.mods);
                self.guides = guides;
                let mut out = vec![];
                if !self.drawing {
                    self.drawing = true;
                    out.push(Action::Begin("Create Text Frame".into()));
                }
                out.push(Action::Preview(
                    "frame.create".into(),
                    json!({"spread": spread_json(sr), "shape": "rectangle", "content": "text", "rect": rect_json(r), "caret": true, "vertical": self.vertical}),
                ));
                out
            }
            PointerKind::Up => {
                if self.edge.take().is_some() {
                    self.start = None;
                    return vec![Action::Handled];
                }
                self.guides.clear();
                let start = self.start.take();
                if let Some((fid, from)) = self.cell_drag.take() {
                    let sp = cx.layout.spread_at(ev.pos).map(|(_, p)| p).unwrap_or(ev.pos);
                    let moved = start.is_some_and(|a| (ev.pos - a).hypot() >= cx.tol(3.0));
                    return if moved {
                        vec![Action::Exec("table.dropCells".into(), json!({"frame": fid, "from": [from.x, from.y], "to": [sp.x, sp.y]}))]
                    } else {
                        vec![Action::Exec("text.placeCaret".into(), json!({"frame": fid, "point": [from.x, from.y]}))]
                    };
                }
                if std::mem::take(&mut self.drawing) {
                    self.selecting = None;
                    return vec![Action::Commit];
                }
                // Ends a press in text: drops dragged text, or is ignored by the engine.
                if let Some(fid) = self.selecting.take() {
                    let sp = cx.layout.spread_at(ev.pos).map(|(_, p)| p).unwrap_or(ev.pos);
                    let moved = start.is_some_and(|a| (ev.pos - a).hypot() >= cx.tol(3.0));
                    return vec![Action::Exec(
                        "text.release".into(),
                        json!({"frame": fid, "point": [sp.x, sp.y], "moved": moved, "copy": ev.mods.alt}),
                    )];
                }
                vec![]
            }
            PointerKind::Move => vec![],
        }
    }

    fn key(&mut self, cx: &ToolContext, key: ToolKey, mods: Mods) -> Vec<Action> {
        if self.edge.take().is_some() {
            self.start = None;
            if key == ToolKey::Escape {
                return vec![Action::Handled];
            }
        }
        if cx.selection.text.is_none() {
            return vec![];
        }
        let mv = |dir: &str| {
            vec![Action::Exec("text.move".into(), json!({"dir": dir, "extend": mods.shift, "word": mods.alt || mods.ctrl, "far": mods.cmd}))]
        };
        let leading = |sign: f64| {
            let step = if mods.cmd || mods.ctrl { 10.0 } else { 2.0 };
            vec![Action::Exec("type.leadingStep".into(), json!({"amount": sign * step}))]
        };
        match key {
            ToolKey::Up if mods.alt && !mods.shift => leading(-1.0),
            ToolKey::Down if mods.alt && !mods.shift => leading(1.0),
            ToolKey::Left => mv("left"),
            ToolKey::Right => mv("right"),
            ToolKey::Up => mv("up"),
            ToolKey::Down => mv("down"),
            ToolKey::Home => mv("lineStart"),
            ToolKey::End => mv("lineEnd"),
            ToolKey::Backspace => vec![Action::Exec("text.delete".into(), json!({"forward": false, "word": mods.alt}))],
            ToolKey::Delete => vec![Action::Exec("text.delete".into(), json!({"forward": true, "word": mods.alt}))],
            ToolKey::Enter => vec![Action::Exec("text.insert".into(), json!({"text": if mods.shift { "\u{2028}" } else { "\n" }}))],
            ToolKey::Tab
                if mods.shift
                    && cx
                        .selection
                        .text
                        .is_some_and(|t| t.cell.is_some_and(|c| cx.doc.story(t.story).is_some_and(|s| s.tables.contains_key(&c.table)))) =>
            {
                vec![Action::Exec("table.prevCell".into(), json!({}))]
            }
            ToolKey::Tab => vec![Action::Exec("text.insert".into(), json!({"text": "\t"}))],
            ToolKey::Escape => {
                let target = self.prev_tool.as_deref().filter(|t| matches!(*t, "selection" | "directSelection")).unwrap_or("selection");
                vec![Action::SwitchTool(target.into()), Action::Exec("text.exitToFrame".into(), json!({}))]
            }
            _ => vec![],
        }
    }

    fn overlays(&self, _cx: &ToolContext) -> Vec<Overlay> {
        if self.drawing { self.guides.clone() } else { vec![] }
    }

    fn cursor(&self, cx: &ToolContext, p: Point, _m: Mods) -> Cursor {
        if let Some(cursor) = self.edge.as_ref().map(|e| e.cursor()).or_else(|| table_edges::cursor(cx, p)) {
            return cursor;
        }
        match cx.hit(p) {
            Some((_, id)) if cx.doc.item(id).is_some_and(|i| i.is_text_frame()) => Cursor::Text,
            _ => Cursor::Text,
        }
    }

    fn busy(&self) -> bool {
        self.drawing || self.edge.is_some()
    }

    fn clear_document_gesture(&mut self) {
        self.edge = None;
        if !self.drawing {
            self.start = None;
            self.selecting = None;
            self.cell_drag = None;
            self.unit_selected = false;
        }
    }

    fn set_option(&mut self, key: &str, value: &serde_json::Value) {
        if matches!(key, "prevTool" | "previousTool") {
            self.prev_tool = value.as_str().map(String::from);
        }
    }
    fn wants_text(&self, cx: &ToolContext) -> bool {
        cx.selection.text.is_some()
    }
}
