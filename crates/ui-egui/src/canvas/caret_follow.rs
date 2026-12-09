//! Keep a moving text caret in sight without taking ownership of text input.
use super::{Xf, field_owned_keyboard, item_canvas_xf};
use crate::DesignApp;
use egui::{Context, Rect};
use pagenor_compose as compose;
use pagenor_doc::{Document, TextSel};
use pagenor_geom::Point;
use pagenor_tools::CanvasLayout;

/// The same world-space caret for viewport following and native text services.
pub(super) fn caret_line(app: &DesignApp, doc: &Document, layout: &CanvasLayout, ts: TextSel) -> Option<(Point, Point)> {
    let cs = app.session.cache.get(doc, ts.story, None);
    let caret = match ts.cell {
        Some(cell) => {
            let (fi, origin, text) = cell_text(&cs, ts, cell)?;
            let (_, x, bl, asc, desc) = compose::caret(&text, ts.focus).unwrap_or((0, 0.0, 10.0, 9.0, 3.0));
            Some((fi, x + origin.x, bl + origin.y, asc, desc))
        }
        None => compose::caret(&cs, ts.focus),
    };
    let (fi, x, baseline, ascent, descent) = caret?;
    let ft = cs.frames.get(fi)?;
    let ((a, _), it) = (item_canvas_xf(doc, layout, ft.frame)?, doc.item(ft.frame)?);
    let m = a * doc.text_xf(it);
    let line = (m * Point::new(x, baseline - ascent), m * Point::new(x, baseline + descent));
    [line.0.x, line.0.y, line.1.x, line.1.y].iter().all(|n| n.is_finite()).then_some(line)
}

pub(super) fn follow(app: &mut DesignApp, ctx: &Context, rect: Rect, keyboard: bool) {
    // Inline composition is an existing private preview, never a live document edit.
    let inline = app.inline_composition();
    let Some(st) = app.session.active() else { return };
    let caret =
        inline.as_ref().map(|p| p.selection).or(st.selection.text).filter(|_| st.selection.cells.is_none()).map(|t| TextSel { anchor: t.focus, ..t });
    let now = (st.uid, st.editing_parents, caret);
    let key = egui::Id::new(("canvas-caret-seen", app.pane));
    let seen = ctx.data(|d| d.get_temp::<(u64, bool, Option<TextSel>)>(key));
    if seen == Some(now) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(key, now));
    // Record inactive panes too: taking keyboard focus later must not pull their views back.
    if seen.is_none_or(|(uid, parents, _)| (uid, parents) != (now.0, now.1))
        || !keyboard
        || app.pane != app.focus_pane
        || !ctx.input(|i| i.focused)
        || field_owned_keyboard(ctx)
        || app.ui.dialog.is_some()
        || app.ui.palette.is_some()
        || egui::Popup::is_any_open(ctx)
        || app.session.tool_busy()
        || !(rect.is_finite() && rect.is_positive())
    {
        return;
    }
    let Some(ts) = caret else { return };
    let Some(view) = app.view().copied().filter(|v| v.fitted && v.zoom.is_finite() && v.zoom > 0.0) else { return };
    let doc = inline.map_or_else(|| st.doc.clone(), |p| p.doc);
    let layout = CanvasLayout::new(&doc, st.editing_parents);
    let Some((top, bottom)) = caret_line(app, &doc, &layout, ts) else { return };
    let xf = Xf::new(rect, &view);
    let (a, b) = (xf.unrotate(xf.to_screen(top)), xf.unrotate(xf.to_screen(bottom)));
    let margin = 8.0_f32.min(rect.width() * 0.25).min(rect.height() * 0.25);
    let area = rect.shrink(margin);
    let shift = |lo: f32, hi: f32, min: f32, max: f32| {
        if lo < min || hi - lo > max - min {
            lo - min
        } else if hi > max {
            hi - max
        } else {
            0.0
        }
    };
    let dx = shift(a.x.min(b.x), a.x.max(b.x), area.min.x, area.max.x);
    let dy = shift(a.y.min(b.y), a.y.max(b.y), area.min.y, area.max.y);
    if (dx == 0.0 && dy == 0.0) || !dx.is_finite() || !dy.is_finite() {
        return;
    }
    if let Some(v) = app.view_mut() {
        let origin = Point::new(v.origin.x + f64::from(dx) / v.zoom, v.origin.y + f64::from(dy) / v.zoom);
        if origin.x.is_finite() && origin.y.is_finite() {
            v.origin = origin;
            ctx.request_repaint();
        }
    }
}

/// A continued table can repeat a header/footer cell. Prefer the frame the user
/// clicked before falling back to the composer's normal non-repeated occurrence.
pub(super) fn cell_text(
    cs: &compose::ComposedStory,
    ts: TextSel,
    cell: pagenor_doc::CellAddr,
) -> Option<(usize, Point, std::sync::Arc<compose::ComposedStory>)> {
    if let Some(id) = cell.footnote_id() {
        return compose::find_note(cs, id).map(|(fi, n)| (fi, n.origin, n.text.clone()));
    }
    let preferred = ts.frame.and_then(|frame| cs.frames.iter().enumerate().find(|(_, f)| f.frame == frame)).and_then(|(fi, ft)| {
        ft.tables.iter().filter(|t| t.table == cell.table).find_map(|t| t.cell(cell.row, cell.col).map(|c| (fi, c.origin, c.text.clone())))
    });
    preferred.or_else(|| compose::find_cell(cs, cell.table, cell.row, cell.col).map(|(fi, _, c)| (fi, c.origin, c.text.clone())))
}
