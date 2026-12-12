//! Bounded intersections of a shaped text frame with a glyph-height line band.
use pagenor_geom::{Point, Rect};
#[derive(Clone, Debug)]
pub struct FrameOutline {
    pub(crate) rings: Vec<Vec<Point>>,
}
impl FrameOutline {
    pub(crate) fn intervals(&self, col: Rect, y0: f64, y1: f64) -> Option<Vec<(f64, f64)>> {
        if ![col.x0, col.x1, y0, y1].iter().all(|v| v.is_finite()) || y1 < y0 {
            return None;
        }
        let eps = 1e-7;
        let mut ys = vec![y0 + eps, (y1 - eps).max(y0 + eps)];
        for p in self.rings.iter().flatten().filter(|p| p.y > y0 && p.y < y1) {
            ys.extend([p.y - eps, p.y + eps]);
        }
        let edges: usize = self.rings.iter().map(Vec::len).sum();
        if ys.len().saturating_mul(edges) > 32768 {
            return None;
        }
        let mut kept = vec![(col.x0, col.x1)];
        for y in ys {
            let mut crossings = Vec::new();
            for ring in &self.rings {
                let Some(mut a) = ring.last().copied() else { continue };
                for &b in ring {
                    if (a.y <= y && b.y > y) || (b.y <= y && a.y > y) {
                        let x = a.x + (y - a.y) * (b.x - a.x) / (b.y - a.y);
                        if !x.is_finite() {
                            return None;
                        }
                        crossings.push((x, if b.y > a.y { 1i32 } else { -1 }));
                    }
                    a = b;
                }
            }
            crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut spans = Vec::new();
            let mut winding = 0i32;
            let mut start = 0.0;
            for (x, delta) in crossings {
                let old = winding;
                winding = winding.saturating_add(delta);
                if old == 0 && winding != 0 {
                    start = x;
                } else if old != 0 && winding == 0 && x > start {
                    spans.push((start, x));
                }
            }
            let mut next = Vec::new();
            // Both sets are sorted and disjoint. Intersect in linear time;
            // separate counters must not multiply the work per sampled band.
            let (mut i, mut j) = (0usize, 0usize);
            while let (Some(&(a, b)), Some(&(c, d))) = (kept.get(i), spans.get(j)) {
                let left = a.max(c);
                let right = b.min(d);
                if right > left {
                    next.push((left, right));
                }
                if b <= d {
                    i += 1;
                } else {
                    j += 1;
                }
            }
            kept = next;
            if kept.is_empty() {
                break;
            }
        }
        Some(kept)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_outline_band_keeps_counter_holes_and_nonzero_winding() {
        let ring = |x0, y0, x1, y1| vec![Point::new(x0, y0), Point::new(x1, y0), Point::new(x1, y1), Point::new(x0, y1)];
        let outer = ring(0., 0., 20., 10.);
        let inner = ring(8., 2., 12., 8.);
        let mut hole = inner.clone();
        hole.reverse();
        let outline = FrameOutline { rings: vec![outer.clone(), hole] };
        let col = Rect::new(0., 0., 20., 10.);
        assert_eq!(outline.intervals(col, 3., 7.), Some(vec![(0., 8.), (12., 20.)]));
        assert_eq!(outline.intervals(col, 0.5, 9.5), Some(vec![(0., 8.), (12., 20.)]), "the entire glyph band must avoid the counter");
        let filled = FrameOutline { rings: vec![outer, inner] };
        assert_eq!(filled.intervals(col, 0.5, 9.5), Some(vec![(0., 20.)]), "same-direction rings use nonzero winding");
    }
}
