//! Layers panel: expandable layer rows listing the current spread's objects topmost first
//! (`<rectangle>`, `<first words…>` for text frames; groups expand to their members), with eye /
//! lock columns per layer and per object and a selection square in the layer colour. Drag a
//! layer row to reorder layers, an object row to restack it or move it to another layer (group
//! members can also be dragged out to the layer), and a filled selection square onto another layer to move
//! the selection there. A selected row drags the selected objects that share its parent (for a
//! top-level row, those on its layer). Locked and hidden layers take drops only with Cmd/Ctrl
//! held.

use egui::{Color32, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use pagenor_doc::{Content, Document, Item, ItemId, LayerId, SpreadRef};
use serde_json::json;

use crate::theme::Tokens;
use crate::{DesignApp, icons};

const ROW_H: f32 = 24.0;
/// Width of the eye and lock columns.
const COL_W: f32 = 22.0;

/// Display name of an item: its own name, the first words of a text frame's story, or the kind.
pub fn item_label(doc: &Document, it: &Item) -> String {
    if !it.name.is_empty() {
        return it.name.clone();
    }
    if let Content::Text(tf) = &it.content
        && let Some(story) = doc.story(tf.story)
    {
        let words: String =
            story.text.chars().map(|c| if c.is_control() || (c as u32) >= 0xE000 && (c as u32) <= 0xF8FF { ' ' } else { c }).collect();
        let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
        if !words.is_empty() {
            // Whole words up to about 24 characters.
            let mut short = String::new();
            for w in words.split(' ') {
                if !short.is_empty() && short.chars().count() + 1 + w.chars().count() > 24 {
                    break;
                }
                if !short.is_empty() {
                    short.push(' ');
                }
                short.push_str(w);
            }
            let short: String = short.chars().take(24).collect();
            let ell = if short.chars().count() < words.chars().count() { "…" } else { "" };
            return format!("<{short}{ell}>");
        }
    }
    it.default_label().to_string()
}

fn c32(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Eye and lock cells (with column rules). Returns (eye clicked, lock clicked).
fn eye_lock(
    ui: &mut Ui,
    language: &str,
    row: Rect,
    visible: bool,
    locked: bool,
    dim: bool,
    key: impl std::hash::Hash + std::fmt::Debug + Copy,
) -> (bool, bool) {
    let t = Tokens::get(ui.ctx());
    let eye = Rect::from_min_size(row.min, vec2(COL_W, ROW_H));
    let lock = Rect::from_min_size(row.min + vec2(COL_W, 0.0), vec2(COL_W, ROW_H));
    for r in [eye, lock] {
        ui.painter().line_segment([r.right_top(), r.right_bottom()], Stroke::new(1.0, t.border));
    }
    let col = if dim { t.text_disabled } else { t.icon };
    if visible {
        icons::paint(ui.painter(), Rect::from_center_size(eye.center(), vec2(15.0, 15.0)), "eye", col);
    }
    if locked {
        icons::paint(ui.painter(), Rect::from_center_size(lock.center(), vec2(13.0, 13.0)), "lock", col);
    }
    let e = ui.interact(eye, ui.id().with(("eye", key)), Sense::click()).on_hover_ui(|ui| {
        crate::rtl::label(ui, crate::i18n::tr(language, if visible { "Hide" } else { "Show" }));
    });
    let l = ui.interact(lock, ui.id().with(("lock", key)), Sense::click()).on_hover_ui(|ui| {
        crate::rtl::label(ui, crate::i18n::tr(language, if locked { "Unlock" } else { "Lock" }));
    });
    (e.clicked(), l.clicked())
}

/// The selection square at the right of a row: filled = selected; hollow on hover. Click to
/// select; when filled, drag it to another layer.
fn selection_square(
    ui: &mut Ui,
    language: &str,
    row: Rect,
    color: Color32,
    selected: bool,
    small: bool,
    key: impl std::hash::Hash + std::fmt::Debug,
) -> egui::Response {
    let s = if small { 7.0 } else { 8.0 };
    let r = Rect::from_center_size(pos2(row.max.x - 12.0, row.center().y), vec2(s, s));
    let sense = if selected && !small { Sense::click_and_drag() } else { Sense::click() };
    let resp = ui.interact(r.expand(4.0), ui.id().with(("selsq", key)), sense);
    if selected {
        ui.painter().rect_filled(r, 0.0, color);
    } else if resp.hovered() {
        ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0, color), StrokeKind::Inside);
    }
    let tip = if selected && !small { "Select; drag to move the selection to another layer" } else { "Select" };
    resp.on_hover_ui(|ui| {
        crate::rtl::label(ui, crate::i18n::tr(language, tip));
    })
}

/// What a drag in the Layers panel carries.
#[derive(Clone, Debug, PartialEq)]
enum LayersDrag {
    Layer(LayerId),
    /// Objects that share one parent: the spread (`group: None`) or a group.
    Objects {
        ids: Vec<ItemId>,
        group: Option<ItemId>,
    },
    /// The selected objects, from a layer's selection square.
    Selection,
}

/// Where a drag would land.
#[derive(Clone, Copy, Debug, PartialEq)]
enum DropAt {
    /// The layer slot at this index of `doc.layers` (0 = top).
    LayerSlot(usize),
    /// Onto a layer: to the top of its stack.
    OntoLayer(LayerId),
    /// In front of (`above`) or behind an object.
    Object { id: ItemId, above: bool },
}

enum RowKind {
    Layer,
    Object { id: ItemId, group: Option<ItemId> },
}

/// A laid-out row, for drop targeting.
struct Row {
    rect: Rect,
    layer: LayerId,
    /// Index of `layer` in `doc.layers`.
    layer_index: usize,
    /// The layer is locked or hidden.
    closed: bool,
    kind: RowKind,
    /// Bottom of the row's block: the last row of an open layer or group, else the row itself.
    end: f32,
}

enum Indicator {
    Line(f32),
    Box(Rect),
}

/// The drop for `drag` with the pointer at `p`, and how to show it. `None` where it can't land.
/// Objects land on a locked or hidden layer only with `force` (Cmd/Ctrl held).
fn drop_target(drag: &LayersDrag, rows: &[Row], p: egui::Pos2, force: bool) -> Option<(DropAt, Indicator)> {
    let r = rows.iter().find(|r| r.rect.contains(p))?;
    let header = rows.iter().find(|h| h.layer == r.layer && matches!(h.kind, RowKind::Layer))?;
    if r.closed && !force && !matches!(drag, LayersDrag::Layer(_)) {
        return None;
    }
    match drag {
        LayersDrag::Layer(src) => {
            let before = p.y < (header.rect.min.y + header.end) / 2.0;
            let slot = if before { r.layer_index } else { r.layer_index + 1 };
            let from = rows.iter().find(|h| h.layer == *src && matches!(h.kind, RowKind::Layer))?.layer_index;
            if slot == from || slot == from + 1 {
                return None;
            }
            Some((DropAt::LayerSlot(slot), Indicator::Line(if before { header.rect.min.y } else { header.end })))
        }
        LayersDrag::Selection => Some((DropAt::OntoLayer(r.layer), Indicator::Box(header.rect))),
        LayersDrag::Objects { ids, group } => match r.kind {
            RowKind::Layer => Some((DropAt::OntoLayer(r.layer), Indicator::Box(r.rect))),
            RowKind::Object { id, group: g } if (g == *group || (group.is_some() && g.is_none())) && !ids.contains(&id) => {
                let above = p.y < r.rect.center().y;
                Some((DropAt::Object { id, above }, Indicator::Line(if above { r.rect.min.y } else { r.end })))
            }
            _ => None,
        },
    }
}

/// The command a drop runs.
fn drop_command(drag: &LayersDrag, at: DropAt, doc: &Document, selected: &[ItemId]) -> Option<(&'static str, serde_json::Value)> {
    let ids = |ids: &[ItemId]| ids.iter().map(|i| i.0).collect::<Vec<_>>();
    match (drag, at) {
        (LayersDrag::Layer(id), DropAt::LayerSlot(slot)) => {
            let from = doc.layers.iter().position(|l| l.id == *id)?;
            let to = if slot > from { slot - 1 } else { slot };
            Some(("layer.move", json!({"id": id.0, "to": to})))
        }
        (LayersDrag::Selection, DropAt::OntoLayer(l)) => {
            // Group members move with their group.
            let mut tops: Vec<ItemId> = Vec::new();
            for t in selected.iter().filter_map(|i| doc.top_level_of(*i)) {
                if !tops.contains(&t) {
                    tops.push(t);
                }
            }
            let moves = tops.iter().any(|i| doc.item(*i).is_some_and(|it| it.layer != l));
            moves.then(|| ("object.setLayer", json!({"layer": l.0, "ids": ids(&tops)})))
        }
        (LayersDrag::Objects { ids: o, group }, DropAt::OntoLayer(l)) => {
            let mut p = json!({"ids":ids(o),"layer":l.0,"index":0});
            if group.is_some() {
                p["extract"] = true.into();
            }
            Some(("object.reorder", p))
        }
        (LayersDrag::Objects { ids: o, group }, DropAt::Object { id, above }) => {
            let mut p = json!({"ids":ids(o),if above{"above"}else{"below"}:id.0});
            if group.is_some() && doc.find(id).is_some_and(|loc| loc.path.len() == 1) {
                p["extract"] = true.into();
            }
            Some(("object.reorder", p))
        }
        _ => None,
    }
}

/// Nesting limit for listing group members.
const MAX_DEPTH: usize = 32;

/// Per-frame inputs shared by the object rows.
struct Listing<'a> {
    uid: u64,
    doc: &'a Document,
    language: &'a str,
    selected: &'a [ItemId],
    layer: LayerId,
    layer_index: usize,
    layer_color: Color32,
    layer_visible: bool,
    layer_closed: bool,
}

/// Rows for `items` (topmost first) under `group` at `depth`; the commands their clicks run go
/// to `cmds`.
fn object_rows(
    ui: &mut Ui,
    ls: &Listing,
    items: &[std::sync::Arc<Item>],
    group: Option<ItemId>,
    depth: usize,
    rows: &mut Vec<Row>,
    cmds: &mut Vec<(&'static str, serde_json::Value)>,
) {
    let t = Tokens::get(ui.ctx());
    for it in items.iter().rev() {
        let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click_and_drag());
        let is_sel = ls.selected.contains(&it.id);
        if resp.hovered() {
            ui.painter().rect_filled(row, 0.0, t.hover);
        }
        let (eye, lock) = eye_lock(ui, ls.language, row, !it.hidden, it.locked, !ls.layer_visible, ("item", it.id.0));
        let indent = 14.0 * depth as f32;
        let expandable = !it.children().is_empty() && it.states.is_empty() && depth < MAX_DEPTH;
        let open_id = egui::Id::new(("group_open", it.id.0));
        let open = expandable && ui.data(|d| d.get_temp(open_id)).unwrap_or(false);
        let mut tri_clicked = false;
        if expandable {
            let tri = Rect::from_min_size(row.min + vec2(2.0 * COL_W + 14.0 + indent, 0.0), vec2(14.0, ROW_H));
            disclosure(ui, tri, open, t.icon);
            tri_clicked = ui.interact(tri, ui.id().with(("gtri", it.id.0)), Sense::click()).clicked();
        }
        let name = item_label(ls.doc, it);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, is_sel, &name));
        let field = Rect::from_min_max(
            row.min + vec2(2.0 * COL_W + 30.0 + indent, 2.0),
            pos2((row.max.x - 26.0).max(row.min.x + 2.0 * COL_W + 31.0 + indent), row.max.y - 2.0),
        );
        let (renaming, renamed) = rename_field(ui, field, ls.uid, it.id, &it.name);
        if let Some(name) = renamed {
            cmds.push(("object.rename", json!({"id":it.id.0,"name":name})));
        }
        let clip = Rect::from_min_max(row.min, pos2(row.max.x - 26.0, row.max.y));
        if !renaming {
            ui.painter().with_clip_rect(clip).text(
                row.min + vec2(2.0 * COL_W + 30.0 + indent, ROW_H / 2.0),
                egui::Align2::LEFT_CENTER,
                &name,
                egui::FontId::proportional(11.0),
                if it.hidden { t.text_dim } else { t.text },
            );
        }
        let sq = selection_square(ui, ls.language, row, ls.layer_color, is_sel, true, ("item", it.id.0)).clicked();
        // Dragging a selected row drags the selected objects that share its parent (top-level
        // rows: those on this layer).
        let dragged: Vec<ItemId> = if is_sel {
            let siblings: &[std::sync::Arc<Item>] = items;
            siblings.iter().map(|i| i.id).filter(|i| ls.selected.contains(i)).collect()
        } else {
            vec![it.id]
        };
        if !renaming {
            resp.dnd_set_drag_payload(LayersDrag::Objects { ids: dragged, group });
        }
        if resp.dragged() {
            super::pages::drag_ghost(ui, &name, &t);
        }
        if eye {
            cmds.push(("object.setFlags", json!({"ids": [it.id.0], "hidden": !it.hidden})));
        } else if lock {
            cmds.push(("object.setFlags", json!({"ids": [it.id.0], "locked": !it.locked})));
        } else if tri_clicked {
            ui.data_mut(|d| d.insert_temp(open_id, !open));
        } else if !renaming && (sq || resp.clicked()) {
            let (now, add) = ui.input(|i| (i.time, i.modifiers.shift || i.modifiers.command));
            let key = egui::Id::new(("layers_last_click", ls.uid, it.id.0));
            let last: Option<f64> = ui.data(|d| d.get_temp(key));
            ui.data_mut(|d| d.insert_temp(key, now));
            let delay = ui.ctx().options(|o| o.input_options.max_double_click_delay);
            let slow = !sq && !add && !resp.double_clicked() && last.is_some_and(|t| now - t > delay && now - t < 1.5);
            if slow && ls.selected == [it.id] {
                let text = if it.name.is_empty() { name.trim_start_matches('<').trim_end_matches('>').to_string() } else { it.name.clone() };
                ui.data_mut(|d| {
                    d.insert_temp(egui::Id::new(("layers_rename", ls.uid)), RenameEdit { id: it.id, original: it.name.clone(), text, focus: true })
                });
            } else {
                cmds.push(("selection.set", json!({"ids":[it.id.0],"add":add})));
            }
        }
        let at = rows.len();
        rows.push(Row {
            rect: row,
            layer: ls.layer,
            layer_index: ls.layer_index,
            closed: ls.layer_closed,
            kind: RowKind::Object { id: it.id, group },
            end: row.max.y,
        });
        if open {
            object_rows(ui, ls, it.children(), Some(it.id), depth + 1, rows, cmds);
            let end = rows.last().map_or(row.max.y, |r| r.end.max(r.rect.max.y));
            if let Some(r) = rows.get_mut(at) {
                r.end = end;
            }
        }
    }
}

#[derive(Clone)]
struct RenameEdit {
    id: ItemId,
    original: String,
    text: String,
    focus: bool,
}
fn rename_field(ui: &mut Ui, rect: Rect, uid: u64, id: ItemId, current: &str) -> (bool, Option<String>) {
    let key = egui::Id::new(("layers_rename", uid));
    let Some(mut edit) = ui.data(|d| d.get_temp::<RenameEdit>(key)).filter(|e| e.id == id) else { return (false, None) };
    if edit.original != current {
        ui.data_mut(|d| d.remove::<RenameEdit>(key));
        return (false, None);
    }
    let field_id = ui.id().with(("rename", id.0));
    // Escape may clear focus before widgets run. An active rename must cancel rather than
    // treating that focus loss as a commit.
    let cancel = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    let response = ui.put(rect, egui::TextEdit::singleline(&mut edit.text).id(field_id).font(egui::FontId::proportional(11.0)));
    if edit.focus {
        response.request_focus();
        edit.focus = false;
    }
    let commit = (response.has_focus() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))) || response.lost_focus();
    if cancel || commit {
        ui.data_mut(|d| d.remove::<RenameEdit>(key));
        response.surrender_focus();
        return (true, (!cancel && edit.text != current).then_some(edit.text));
    }
    ui.data_mut(|d| d.insert_temp(key, edit));
    (true, None)
}

/// A disclosure triangle in `r`: pointing down when open.
fn disclosure(ui: &Ui, r: Rect, open: bool, color: Color32) {
    let c = r.center();
    let pts = if open {
        vec![c + vec2(-4.0, -2.0), c + vec2(4.0, -2.0), c + vec2(0.0, 3.0)]
    } else {
        vec![c + vec2(-2.0, -4.0), c + vec2(3.0, 0.0), c + vec2(-2.0, 4.0)]
    };
    ui.painter().add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

pub fn show(app: &mut DesignApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let Some(st) = app.session.active() else { return };
    let doc = st.doc.clone();
    let uid = st.uid;
    let active = st.active_layer;
    let selected: Vec<ItemId> = st.selection.items.clone();
    let sel_layers: Vec<_> = selected.iter().filter_map(|i| doc.item(*i).map(|it| it.layer)).collect();
    let language = app.ui.language.clone();
    // Objects on the current spread, back to front.
    let fallback = if st.editing_parents { SpreadRef::Parent(0) } else { SpreadRef::Doc(0) };
    let (spread_ref, page_in_spread) = crate::canvas::current_spread_page(app).unwrap_or((fallback, 0));
    let spread = doc.spread(spread_ref);
    let spread_items: Vec<std::sync::Arc<Item>> = spread.map(|sp| sp.items.clone()).unwrap_or_default();
    let page_caption = match spread_ref {
        SpreadRef::Doc(si) => format!("Page: {}", app.session.page_label(doc.first_page_of_spread(si) + page_in_spread)),
        SpreadRef::Parent(_) => spread.and_then(|sp| sp.parent.as_ref()).map_or_else(|| "Master".into(), |p| p.label()),
    };
    let mut rows: Vec<Row> = Vec::new();
    let mut cmds: Vec<(&'static str, serde_json::Value)> = Vec::new();
    ui.spacing_mut().item_spacing.y = 0.0;
    // `doc.layers` runs top (frontmost) to bottom, as the panel lists them.
    for (li, l) in doc.layers.iter().enumerate() {
        let open_id = egui::Id::new(("layer_open", l.id.0));
        let open: bool = ui.data(|d| d.get_temp(open_id)).unwrap_or(l.id == active);
        let lc = c32(l.color);
        let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &l.name));
        if l.id == active {
            ui.painter().rect_filled(row, 0.0, t.row_selected);
        } else if resp.hovered() {
            ui.painter().rect_filled(row, 0.0, t.hover);
        }
        let (eye, lock) = eye_lock(ui, &language, row, l.visible, l.locked, false, ("layer", l.id.0));
        let tri = Rect::from_min_size(row.min + vec2(2.0 * COL_W + 2.0, 0.0), vec2(14.0, ROW_H));
        disclosure(ui, tri, open, t.icon);
        let tri_r = ui.interact(tri, ui.id().with(("tri", l.id.0)), Sense::click());
        // Layer colour chip and name.
        let chip = Rect::from_min_size(row.min + vec2(2.0 * COL_W + 18.0, 7.0), vec2(4.0, 10.0));
        ui.painter().rect_filled(chip, 0.0, lc);
        ui.painter().text(
            row.min + vec2(2.0 * COL_W + 28.0, ROW_H / 2.0),
            egui::Align2::LEFT_CENTER,
            &l.name,
            egui::FontId::proportional(11.5),
            t.text_strong,
        );
        if l.id == active {
            icons::paint(ui.painter(), Rect::from_center_size(pos2(row.max.x - 32.0, row.center().y), vec2(13.0, 13.0)), "tool-pen", t.icon);
        }
        let sq = selection_square(ui, &language, row, lc, sel_layers.contains(&l.id), false, ("layer", l.id.0));
        sq.dnd_set_drag_payload(LayersDrag::Selection);
        if sq.dragged() {
            super::pages::drag_ghost(ui, crate::i18n::tr(&language, "Move Selection Here"), &t);
        }
        resp.dnd_set_drag_payload(LayersDrag::Layer(l.id));
        if resp.dragged() {
            super::pages::drag_ghost(ui, &l.name, &t);
        }
        if eye {
            cmds.push(("layer.set", json!({"id": l.id.0, "visible": !l.visible})));
        } else if lock {
            cmds.push(("layer.set", json!({"id": l.id.0, "locked": !l.locked})));
        } else if tri_r.clicked() {
            ui.data_mut(|d| d.insert_temp(open_id, !open));
        } else if sq.clicked() {
            let ids: Vec<u64> = spread_items.iter().filter(|i| i.layer == l.id).map(|i| i.id.0).collect();
            cmds.push(("selection.set", json!({"ids": ids})));
        } else if resp.double_clicked() {
            cmds.push(("app.layerOptionsDialog", json!({"id": l.id.0})));
        } else if resp.clicked() {
            cmds.push(("layer.activate", json!({"id": l.id.0})));
        }
        resp.context_menu(|ui| {
            let options = crate::i18n::tr(&language, "Layer Options for \"{name}\"…").replace("{name}", &l.name);
            if ui.button(crate::rtl::widget(ui, options)).clicked() {
                cmds.push(("app.layerOptionsDialog", json!({"id": l.id.0})));
                ui.close();
            }
            if ui.button("Duplicate Layer").clicked() {
                cmds.push(("layer.duplicate", json!({"id":l.id.0})));
                ui.close();
            }
            ui.separator();
            if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&language, "Delete Layer"))).clicked() {
                cmds.push(("layer.delete", json!({"id": l.id.0})));
                ui.close();
            }
            if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&language, "Move Selection Here"))).clicked() {
                cmds.push(("object.setLayer", json!({"layer": l.id.0})));
                ui.close();
            }
            ui.separator();
            if active != l.id && ui.button(crate::rtl::widget(ui, crate::i18n::tr(&language, "Merge into Active Layer"))).clicked() {
                cmds.push(("layer.merge", json!({"ids": [active.0, l.id.0], "into": active.0})));
                ui.close();
            }
            for (label, params) in [
                ("Hide Others", json!({"id": l.id.0, "hide": true})),
                ("Lock Others", json!({"id": l.id.0, "lock": true})),
                ("Show All Layers", json!({"id": l.id.0, "show": true})),
                ("Unlock All Layers", json!({"id": l.id.0, "unlock": true})),
            ] {
                if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&language, label))).clicked() {
                    cmds.push(("layer.others", params));
                    ui.close();
                }
            }
            if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&language, "Delete Unused Layers"))).clicked() {
                cmds.push(("layer.deleteUnused", json!({})));
                ui.close();
            }
        });
        let at = rows.len();
        rows.push(Row { rect: row, layer: l.id, layer_index: li, closed: l.locked || !l.visible, kind: RowKind::Layer, end: row.max.y });
        if !open {
            continue;
        }
        // The layer's objects keep their spread order; the panel lists them topmost first.
        let on_layer: Vec<std::sync::Arc<Item>> = spread_items.iter().filter(|i| i.layer == l.id).cloned().collect();
        let ls = Listing {
            uid,
            doc: &doc,
            language: &language,
            selected: &selected,
            layer: l.id,
            layer_index: li,
            layer_color: lc,
            layer_visible: l.visible,
            layer_closed: l.locked || !l.visible,
        };
        object_rows(ui, &ls, &on_layer, None, 0, &mut rows, &mut cmds);
        let end = rows.last().map_or(row.max.y, |r| r.end.max(r.rect.max.y));
        if let Some(r) = rows.get_mut(at) {
            r.end = end;
        }
    }
    // Drag and drop: an indicator line between rows (a box around a layer row) while dragging;
    // one command on release.
    if let Some(drag) = egui::DragAndDrop::payload::<LayersDrag>(ui.ctx())
        && let Some(p) = ui.ctx().pointer_latest_pos()
        && let Some((at, indicator)) = drop_target(&drag, &rows, p, ui.input(|i| i.modifiers.command))
    {
        let x = ui.max_rect().x_range();
        match indicator {
            Indicator::Line(y) => {
                ui.painter().line_segment([pos2(x.min, y), pos2(x.max, y)], Stroke::new(2.0, t.accent));
            }
            Indicator::Box(r) => {
                ui.painter().rect_stroke(r, 0.0, Stroke::new(2.0, t.accent), StrokeKind::Inside);
            }
        }
        if ui.input(|i| i.pointer.any_released()) {
            egui::DragAndDrop::clear_payload(ui.ctx());
            if let Some(c) = drop_command(&drag, at, &doc, &selected) {
                cmds.push(c);
            }
        }
    }
    for (id, params) in cmds {
        let _ = app.run(id, params);
    }
    ui.add_space(6.0);
    ui.spacing_mut().item_spacing.y = 4.0;
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(format!("{}, {} Layer{}", page_caption, doc.layers.len(), if doc.layers.len() == 1 { "" } else { "s" }))
                .size(11.0)
                .color(t.text_dim),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icons::button(ui, "trash", 20.0, false, crate::i18n::tr(&app.ui.language, "Delete Layer")).clicked() {
                let _ = app.run("layer.delete", json!({"id": active.0}));
            }
            if icons::button(ui, "plus", 20.0, false, crate::i18n::tr(&app.ui.language, "Create New Layer")).clicked() {
                let _ = app.run("layer.new", json!({}));
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_a_group_member_out_preserves_text_geometry_and_undo() {
        let mut app = app();
        let a = app.run("frame.create", json!({"rect":[10,20,200,80],"content":"text","text":"తెలుగు source","caret":false})).unwrap()["id"]
            .as_u64()
            .unwrap();
        let b = app.run("frame.create", json!({"rect":[20,100,100,180]})).unwrap()["id"].as_u64().unwrap();
        let group = app.run("object.group", json!({"ids":[a,b]})).unwrap()["id"].as_u64().unwrap();
        let c = app.run("frame.create", json!({"rect":[220,100,320,180]})).unwrap()["id"].as_u64().unwrap();
        app.run("transform.rotate", json!({"ids":[group],"angle":23})).unwrap();
        app.run("selection.set", json!({"ids":[a]})).unwrap();
        let before = app.session.doc().unwrap().doc.clone();
        let loc = before.find(ItemId(a)).unwrap();
        let world = before.parent_xf(&loc) * before.item(ItemId(a)).unwrap().xf;
        let mut h = panel(app);
        h.ctx.data_mut(|d| d.insert_temp(egui::Id::new(("group_open", group)), true));
        h.run_steps(3);
        // Layer, c, group, b, a. Drag the actual child row above c.
        drag(&mut h, row(4, 0.5, false), row(1, 0.1, false));
        let after = h.state().session.doc().unwrap().doc.clone();
        assert_eq!(after.find(ItemId(a)).unwrap().path.len(), 1);
        assert_eq!(after.item(ItemId(a)).unwrap().xf, world);
        assert_eq!(after.stories, before.stories);
        assert_eq!(after.spreads[0].items.iter().map(|i| i.id.0).collect::<Vec<_>>(), [group, c, a]);
        h.state_mut().run("edit.undo", json!({})).unwrap();
        assert_eq!(*h.state().session.doc().unwrap().doc, *before);
        h.state_mut().run("edit.redo", json!({})).unwrap();
        assert_eq!(*h.state().session.doc().unwrap().doc, *after);
    }

    #[test]
    fn child_row_can_land_on_a_layer_but_not_in_another_group() {
        let mut app = app();
        let a = app.run("frame.create", json!({"rect":[0,0,10,10]})).unwrap()["id"].as_u64().unwrap();
        let b = app.run("frame.create", json!({"rect":[10,10,20,20]})).unwrap()["id"].as_u64().unwrap();
        let group = app.run("object.group", json!({"ids":[a,b]})).unwrap()["id"].as_u64().unwrap();
        app.run("selection.set", json!({"ids":[a]})).unwrap();
        let mut h = panel(app);
        h.ctx.data_mut(|d| d.insert_temp(egui::Id::new(("group_open", group)), true));
        h.run_steps(3);
        drag(&mut h, row(3, 0.5, false), row(0, 0.5, false));
        assert_eq!(h.state().session.doc().unwrap().doc.find(ItemId(a)).unwrap().path.len(), 1);
        let layer = h.state().session.doc().unwrap().active_layer;
        let rows = vec![
            Row { rect: Rect::from_min_size(pos2(0., 0.), vec2(100., 20.)), end: 60., kind: RowKind::Layer, layer, layer_index: 0, closed: false },
            Row {
                rect: Rect::from_min_size(pos2(0., 20.), vec2(100., 20.)),
                end: 40.,
                kind: RowKind::Object { id: ItemId(b), group: Some(ItemId(group + 100)) },
                layer,
                layer_index: 0,
                closed: false,
            },
        ];
        assert!(drop_target(&LayersDrag::Objects { ids: vec![ItemId(a)], group: Some(ItemId(group)) }, &rows, pos2(50., 25.), false).is_none());
    }
    #[test]
    fn text_frames_are_labelled_with_their_first_words() {
        let mut s = pagenor_engine::Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [36, 36, 300, 200], "content": "text"})).unwrap();
        s.execute("text.insert", &json!({"text": "Every page begins as an empty field of possibility"})).unwrap();
        let rect = s.execute("frame.create", &json!({"rect": [36, 236, 300, 400]})).unwrap();
        let doc = &s.doc().unwrap().doc;
        let tf = doc.item(ItemId(r["id"].as_u64().unwrap())).unwrap();
        assert_eq!(item_label(doc, tf), "<Every page begins as an…>");
        let rr = doc.item(ItemId(rect["id"].as_u64().unwrap())).unwrap();
        assert_eq!(item_label(doc, rr), "<rectangle>");
    }

    /// The panel alone, 304 pt wide; rows start at (8, 8).
    fn panel(app: DesignApp) -> egui_kittest::Harness<'static, DesignApp> {
        let mut h = egui_kittest::Harness::builder().with_size(vec2(320.0, 400.0)).build_ui_state(|ui, app: &mut DesignApp| show(app, ui), app);
        h.run_steps(2);
        h
    }

    /// The point `y` of the way down row `i`, in the name column (or at the selection square).
    fn row(i: usize, y: f32, square: bool) -> egui::Pos2 {
        pos2(if square { 300.0 } else { 150.0 }, 8.0 + ROW_H * (i as f32 + y))
    }

    fn drag(h: &mut egui_kittest::Harness<'static, DesignApp>, from: egui::Pos2, to: egui::Pos2) {
        h.hover_at(from);
        h.run_steps(1);
        h.drag_at(from);
        h.run_steps(1);
        for k in 1..=6 {
            h.hover_at(from.lerp(to, k as f32 / 6.0));
            h.run_steps(1);
        }
        h.drop_at(to);
        h.run_steps(3);
    }

    fn app() -> DesignApp {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app
    }

    fn layers(app: &DesignApp) -> Vec<String> {
        app.session.active().unwrap().doc.layers.iter().map(|l| l.name.clone()).collect()
    }

    #[test]
    fn dragging_a_layer_row_below_another_reorders_the_layers() {
        let mut app = app();
        app.run("layer.new", json!({"name": "Art"})).unwrap();
        assert_eq!(layers(&app), ["Art", "Layer 1"]);
        let mut h = panel(app);
        // Art (open, no objects) is row 0, Layer 1 row 1: drop on Layer 1's lower half.
        drag(&mut h, row(0, 0.5, false), row(1, 0.8, false));
        assert_eq!(layers(h.state()), ["Layer 1", "Art"]);
        h.state_mut().run("edit.undo", json!({})).unwrap();
        assert_eq!(layers(h.state()), ["Art", "Layer 1"], "one undo step");
    }

    #[test]
    fn dragging_objects_and_the_selection_square_moves_them_between_layers() {
        let mut app = app();
        let l1 = app.session.active().unwrap().active_layer;
        let a = app.run("frame.create", json!({"rect": [0, 0, 10, 10]})).unwrap()["id"].as_u64().unwrap();
        let art = LayerId(app.run("layer.new", json!({"name": "Art"})).unwrap()["id"].as_u64().unwrap());
        let x = app.run("frame.create", json!({"rect": [0, 0, 10, 10]})).unwrap()["id"].as_u64().unwrap();
        app.run("selection.set", json!({"ids": []})).unwrap();
        let mut h = panel(app);
        let layer_of =
            |h: &egui_kittest::Harness<'static, DesignApp>, id: u64| h.state().session.active().unwrap().doc.item(ItemId(id)).unwrap().layer;
        // Rows: Art, x, Layer 1 (closed). Open Layer 1: Art, x, Layer 1, a.
        click(&mut h, pos2(8.0 + 2.0 * COL_W + 9.0, row(2, 0.5, false).y));
        // x dropped on the lower half of a goes behind it on Layer 1.
        drag(&mut h, row(1, 0.5, false), row(3, 0.8, false));
        assert_eq!(layer_of(&h, x), l1);
        let order: Vec<u64> = h.state().session.active().unwrap().doc.spreads[0].items.iter().map(|i| i.id.0).collect();
        assert_eq!(order, [x, a], "x is behind a");
        // Rows: Art, Layer 1, a, x. Select x and drag Layer 1's selection square onto Art.
        h.state_mut().run("selection.set", json!({"ids": [x]})).unwrap();
        h.run_steps(2);
        drag(&mut h, row(1, 0.5, true), row(0, 0.5, false));
        assert_eq!(layer_of(&h, x), art);
        assert_eq!(layer_of(&h, a), l1);
    }

    #[test]
    fn locked_layers_take_drops_with_cmd_and_group_members_move_with_their_group() {
        let mut app = app();
        let l1 = app.session.active().unwrap().active_layer;
        let a = app.run("frame.create", json!({"rect": [0, 0, 10, 10]})).unwrap()["id"].as_u64().unwrap();
        let b = app.run("frame.create", json!({"rect": [0, 0, 10, 10]})).unwrap()["id"].as_u64().unwrap();
        let g = app.run("object.group", json!({"ids": [a, b]})).unwrap()["id"].as_u64().unwrap();
        let art = LayerId(app.run("layer.new", json!({"name": "Art"})).unwrap()["id"].as_u64().unwrap());
        app.run("layer.set", json!({"id": art.0, "locked": true})).unwrap();
        // Select a group member directly.
        app.run("selection.set", json!({"ids": [a]})).unwrap();
        let mut h = panel(app);
        let layer_of =
            |h: &egui_kittest::Harness<'static, DesignApp>, id: u64| h.state().session.active().unwrap().doc.item(ItemId(id)).unwrap().layer;
        // Rows: Art (open, empty), Layer 1. Without Cmd the locked layer refuses the drop.
        drag(&mut h, row(1, 0.5, true), row(0, 0.5, false));
        assert_eq!(layer_of(&h, g), l1);
        h.event(egui::Event::ModifiersChanged(egui::Modifiers::COMMAND));
        drag(&mut h, row(1, 0.5, true), row(0, 0.5, false));
        h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
        h.run_steps(1);
        assert!([g, a, b].iter().all(|i| layer_of(&h, *i) == art), "the whole group moved");
    }

    fn click(h: &mut egui_kittest::Harness<'static, DesignApp>, p: egui::Pos2) {
        h.hover_at(p);
        h.drag_at(p);
        h.drop_at(p);
        h.run_steps(3);
    }
    #[test]
    fn slow_second_click_renames_unicode_and_escape_cancels() {
        use egui_kittest::kittest::Queryable;
        let mut app = app();
        let id = ItemId(app.run("frame.create", json!({"rect":[0,0,20,20]})).unwrap()["id"].as_u64().unwrap());
        let uid = app.session.doc().unwrap().uid;
        let mut h = egui_kittest::Harness::builder()
            .with_step_dt(0.02)
            .with_size(vec2(320.0, 400.0))
            .build_ui_state(|ui, app: &mut DesignApp| show(app, ui), app);
        h.run_steps(3);
        click(&mut h, row(1, 0.5, false));
        click(&mut h, row(1, 0.5, false));
        assert!(h.ctx.data(|d| d.get_temp::<RenameEdit>(egui::Id::new(("layers_rename", uid)))).is_none(), "quick double click selects");
        h.run_steps(25);
        click(&mut h, row(1, 0.5, false));
        h.run_steps(3);
        assert!(h.ctx.data(|d| d.get_temp::<RenameEdit>(egui::Id::new(("layers_rename", uid)))).is_some());
        h.get_by_role(egui::accesskit::Role::TextInput).click();
        h.run_steps(1);
        h.event(egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
        h.event(egui::Event::Text("తెలుగు శీర్షిక".into()));
        h.event(egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() });
        h.run_steps(3);
        assert_eq!(h.state().session.doc().unwrap().doc.item(id).unwrap().name, "తెలుగు శీర్షిక");
        h.state_mut().run("edit.undo", serde_json::Value::Null).unwrap();
        h.run_steps(3);
        assert_eq!(h.state().session.doc().unwrap().doc.item(id).unwrap().name, "");
        h.run_steps(25);
        click(&mut h, row(1, 0.5, false));
        h.run_steps(25);
        click(&mut h, row(1, 0.5, false));
        h.run_steps(2);
        h.event(egui::Event::Text("discard".into()));
        h.event(egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() });
        h.run_steps(3);
        assert_eq!(h.state().session.doc().unwrap().doc.item(id).unwrap().name, "");
    }
}

#[cfg(test)]
mod upstream_review11_parent_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    #[test]
    fn parent_objects_follow_visible_master() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.canvas_rect = Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 600.0)));
        app.run("layout.parents.new", json!({"prefix":"B"})).unwrap();
        for (spread, name) in [(SpreadRef::Doc(0), "Page object"), (SpreadRef::Parent(0), "A object"), (SpreadRef::Parent(1), "B object")] {
            let id = app.run("frame.create", json!({"spread":spread,"rect":[36,36,100,100]})).unwrap()["id"].clone();
            app.run("object.rename", json!({"id":id,"name":name})).unwrap();
        }
        app.run("selection.set", json!({"ids":[]})).unwrap();
        crate::canvas::go_to_master(&mut app, 0, Some(0)).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(vec2(320.0, 400.0)).build_ui_state(|ui, app: &mut DesignApp| show(app, ui), app);
        h.run_steps(3);
        assert!(h.query_by_label("A object").is_some());
        assert!(h.query_by_label("Page object").is_none());
        crate::canvas::go_to_master(h.state_mut(), 1, Some(0)).unwrap();
        h.run_steps(3);
        assert!(h.query_by_label("B object").is_some());
        assert!(h.query_by_label("A object").is_none());
    }
}
