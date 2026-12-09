//! Selection hit testing in composed table geometry.
use super::*;

/// What a click on a table's outer edge selects, found by [`hit_table_edge`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableEdge {
    /// The table's top edge above logical column `0..ncols`.
    Column(usize),
    /// The table's start edge beside logical row `0..nrows` (left in LTR, right in RTL).
    Row(usize),
    /// The table's top-start corner (top-left in LTR, top-right in RTL): selects the whole table.
    Table,
}

/// A table's selection edge under the pointer, found by [`hit_table_edge`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TableEdgeHit {
    pub table: u64,
    pub edge: TableEdge,
    /// `true` in a right-to-left table (start edge is physical right).
    pub rtl: bool,
    /// Fragment bounds in frame inner space.
    pub rect: Rect,
}

/// Logical column index (`0..ncols`) at frame-inner `x` across a table fragment's `rect`.
/// When `clamp` is true, positions outside `rect` clamp to the first or last logical column.
pub fn table_column_at_x(table: &Table, rect: Rect, x: f64, clamp: bool) -> Option<usize> {
    let nc = table.ncols();
    if nc == 0 || !x.is_finite() || !rect.x0.is_finite() || !rect.x1.is_finite() {
        return None;
    }
    let rtl = table.options.direction == pagenor_doc::TextDirection::RightToLeft;
    let from_start = if rtl { rect.x1 - x } else { x - rect.x0 };
    if !clamp && (from_start < 0.0 || from_start > rect.width()) {
        return None;
    }
    let width: f64 = table.columns.iter().map(|c| c.width).sum();
    if !(rect.width().is_finite() && rect.width() > 0.0 && width.is_finite() && width > 0.0)
        || table.columns.iter().any(|c| !c.width.is_finite() || c.width <= 0.0)
    {
        return None;
    }
    // Composition may shrink a table to the text column; use the displayed widths.
    let at = from_start * (width / rect.width());
    let mut acc = 0.0;
    for (i, col) in table.columns.iter().enumerate() {
        acc += col.width;
        if at < acc {
            return Some(i);
        }
    }
    Some(nc - 1)
}

/// Logical row index (`0..nrows`) at frame-inner `y` within `frag` (including repeated header and
/// footer rows). When `clamp` is true, positions outside `frag.rect` clamp to its top or bottom row.
pub fn table_row_at_y(frag: &TableFrag, y: f64, clamp: bool) -> Option<usize> {
    if !y.is_finite() || !frag.rect.y0.is_finite() || !frag.rect.y1.is_finite() || frag.rect.y0 > frag.rect.y1 {
        return None;
    }
    if !clamp && (y < frag.rect.y0 || y > frag.rect.y1) {
        return None;
    }
    let y = y.clamp(frag.rect.y0, frag.rect.y1);
    let bands = || frag.rows.iter().chain(&frag.repeated_rows);
    if let Some(&(r, _, _)) = bands().find(|&&(_, top, bottom)| y >= top && y < bottom) {
        return Some(r);
    }
    bands().filter(|&&(_, top, bottom)| y >= top && y <= bottom).max_by(|a, b| a.2.total_cmp(&b.2)).map(|&(r, _, _)| r)
}

/// The table selection edge (top edge for a column, start edge for a row, top-start corner for the
/// table) within `tol` of `p` (frame inner space) in frame `fi`, nearest first.
pub fn hit_table_edge(
    cs: &ComposedStory,
    fi: usize,
    tables: &std::collections::BTreeMap<u64, Arc<Table>>,
    p: Point,
    tol: f64,
) -> Option<TableEdgeHit> {
    hit_table_edge_with_tolerances(cs, fi, tables, p, tol, tol)
}

/// Hit test with separate inner-space reaches normal to the two displayed edges.
/// This preserves screen-space tolerance under nonuniform transforms.
pub fn hit_table_edge_with_tolerances(
    cs: &ComposedStory,
    fi: usize,
    tables: &std::collections::BTreeMap<u64, Arc<Table>>,
    p: Point,
    tol_x: f64,
    tol_y: f64,
) -> Option<TableEdgeHit> {
    if !(tol_x.is_finite() && tol_x > 0.0 && tol_y.is_finite() && tol_y > 0.0 && p.x.is_finite() && p.y.is_finite()) {
        return None;
    }
    let ft = cs.frames.get(fi)?;
    let mut best: Option<(f64, TableEdgeHit)> = None;
    let mut offer = |d: f64, hit: TableEdgeHit| {
        if best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, hit));
        }
    };
    for (ti, t) in ft.tables.iter().enumerate() {
        if !t.rect.inflate(tol_x, tol_y).contains(p) || t.rect.width() <= 0.0 || t.rect.height() <= 0.0 {
            continue;
        }
        let in_t = t.rect.contains(p);
        if ft.tables.iter().enumerate().any(|(oi, o)| oi != ti && o.rect.contains(p) && (!in_t || oi > ti)) {
            continue;
        }
        let Some(table) = tables.get(&t.table) else { continue };
        if table.nrows() == 0 || table.ncols() == 0 {
            continue;
        }
        let rtl = table.options.direction == pagenor_doc::TextDirection::RightToLeft;
        let top_row_h = t
            .rows
            .iter()
            .chain(&t.repeated_rows)
            .find(|(_, top, _)| (*top - t.rect.y0).abs() <= 0.01)
            .map(|(_, top, bottom)| bottom - top)
            .unwrap_or_else(|| t.rect.height());
        let start_col_w = table.columns.first().map_or(0.0, |c| c.width);
        let inner_y = (tol_y * 0.75).min((top_row_h * 0.25).max(0.0));
        let inner_x = (tol_x * 0.75).min((start_col_w * 0.25).max(0.0));
        let on_top = p.y >= t.rect.y0 - tol_y && p.y <= t.rect.y0 + inner_y;
        let start_x = if rtl { t.rect.x1 } else { t.rect.x0 };
        let on_start = if rtl { p.x >= start_x - inner_x && p.x <= start_x + tol_x } else { p.x >= start_x - tol_x && p.x <= start_x + inner_x };
        match (on_top, on_start) {
            (true, true) => {
                offer((p.x - start_x).hypot(p.y - t.rect.y0), TableEdgeHit { table: t.table, edge: TableEdge::Table, rtl, rect: t.rect });
            }
            (true, false) => {
                if let Some(col) = table_column_at_x(table, t.rect, p.x, false) {
                    offer((p.y - t.rect.y0).abs(), TableEdgeHit { table: t.table, edge: TableEdge::Column(col), rtl, rect: t.rect });
                }
            }
            (false, true) => {
                if let Some(row) = table_row_at_y(t, p.y, false) {
                    offer((p.x - start_x).abs(), TableEdgeHit { table: t.table, edge: TableEdge::Row(row), rtl, rect: t.rect });
                }
            }
            (false, false) => {}
        }
    }
    best.map(|(_, h)| h)
}
