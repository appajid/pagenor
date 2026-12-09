//! Composed column and inset guides; these are canvas chrome, never document content.
use super::{Xf, c32, dashed, hair};
use egui::{Color32, Painter, Stroke};
use pagenor_compose as compose;
use pagenor_doc::{Content, Document, Item};
use pagenor_geom::{Affine, Point};

pub(super) fn column_guides(doc: &Document, cache: &compose::Cache, it: &Item) -> Vec<(Point, Point)> {
    let Some(tf) = it.text_frame().filter(|tf| tf.options.path.is_none()) else { return vec![] };
    let inset = it.shape == pagenor_doc::Shape::Rectangle && tf.options.inset.iter().any(|v| v.is_finite() && *v > 0.0);
    if tf.options.columns <= 1 && !inset {
        return vec![];
    }
    let cs = cache.get(doc, tf.story, None);
    let Some(ft) = cs.frame(it.id) else { return vec![] };
    // Right-to-left stories list their columns from the right: go by position.
    let mut cols = ft.columns.clone();
    cols.sort_by(|a, b| a.x0.total_cmp(&b.x0));
    let mut out = Vec::new();
    for pair in cols.windows(2) {
        if let [l, r] = pair {
            out.push((Point::new(l.x1, l.y0), Point::new(l.x1, l.y1)));
            out.push((Point::new(r.x0, r.y0), Point::new(r.x0, r.y1)));
        }
    }
    if inset && let Some(first) = cols.first() {
        let area = cols.iter().fold(*first, |acc, c| acc.union(*c));
        let [p0, p1, p2, p3] = [(area.x0, area.y0), (area.x1, area.y0), (area.x1, area.y1), (area.x0, area.y1)].map(|(x, y)| Point::new(x, y));
        out.extend([(p0, p1), (p1, p2), (p2, p3), (p3, p0)]);
    }
    out
}

/// Avoid composing offscreen frames just to draw their guides.
pub(super) fn paint(cache: &compose::Cache, painter: &Painter, xf: &Xf, doc: &Document, it: &Item, a: Affine, dotted: bool) {
    if it.hidden
        || doc.layer(it.layer).is_some_and(|l| !l.visible)
        || !xf.rect(a.transform_rect_bbox(it.bounds())).expand(1.0).intersects(painter.clip_rect())
    {
        return;
    }
    let guides = column_guides(doc, cache, it);
    if guides.is_empty() {
        return;
    }
    let m = a * doc.text_xf(it);
    let col = doc.layer(it.layer).map(|l| c32(l.color)).unwrap_or(Color32::LIGHT_BLUE);
    let stroke = Stroke::new(hair(painter), col.gamma_multiply(if dotted { 0.3 } else { 0.4 }));
    for (p, q) in guides {
        let (p, q) = (xf.to_screen(m * p), xf.to_screen(m * q));
        if dotted {
            dashed(painter, p, q, stroke, 2.0, 2.0);
        } else {
            painter.line_segment([p, q], stroke);
        }
    }
}
/// Master frames use paler dotted guides on document pages, including nested groups.
pub(super) fn paint_inherited(cache: &compose::Cache, painter: &Painter, xf: &Xf, doc: &Document, it: &Item, a: Affine, depth: usize) {
    if depth >= 64 || it.hidden || doc.layer(it.layer).is_some_and(|l| !l.visible) {
        return;
    }
    if let Content::Group { items } = &it.content {
        for child in items {
            paint_inherited(cache, painter, xf, doc, child, a * it.xf, depth + 1);
        }
    } else {
        paint(cache, painter, xf, doc, it, a, true);
    }
}
