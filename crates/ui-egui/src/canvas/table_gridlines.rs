//! Non-printing table boundaries. Kept outside the document renderer.
use super::*;
const MAX_TABLE_GRIDLINE_DEPTH: usize = 16;

fn max_pad(a: f64, b: f64) -> f64 {
    if a.is_finite() && b.is_finite() { a.max(b) } else { f64::INFINITY }
}

fn add_pad(a: f64, b: f64) -> f64 {
    if a.is_finite() && b.is_finite() { a + b } else { f64::INFINITY }
}

#[derive(Clone, Copy, Default)]
struct TableHint {
    any: bool,
    max_x: f64,
    max_y: f64,
    anchored_overflow: bool,
}

impl TableHint {
    fn merge(&mut self, other: Self) {
        self.any |= other.any;
        self.max_x = max_pad(self.max_x, other.max_x);
        self.max_y = max_pad(self.max_y, other.max_y);
        self.anchored_overflow |= other.anchored_overflow;
    }
}

fn anchor_pad(pos: &pagenor_doc::AnchorPosition, b: DRect) -> f64 {
    let base = b.width().max(b.height()).max(0.0);
    let extra = match pos {
        pagenor_doc::AnchorPosition::Inline { y_offset } => y_offset.abs(),
        pagenor_doc::AnchorPosition::AboveLine { space_before, space_after, .. } => space_before.abs() + space_after.abs(),
        pagenor_doc::AnchorPosition::Custom { x_offset, y_offset, .. } => x_offset.abs() + y_offset.abs(),
    };
    base + extra
}

fn item_table_hint(doc: &Document, it: &Item, depth: usize, seen_stories: &mut Vec<pagenor_doc::StoryId>) -> TableHint {
    if depth > MAX_TABLE_GRIDLINE_DEPTH || it.hidden || doc.layer(it.layer).is_some_and(|l| !l.visible) {
        return TableHint::default();
    }
    if it.is_group() {
        let mut hint = TableHint::default();
        for c in it.shown_children() {
            hint.merge(item_table_hint(doc, c, depth + 1, seen_stories));
        }
        return hint;
    }
    if it.has_nested_items() {
        let mut hint = TableHint::default();
        for c in it.children() {
            hint.merge(item_table_hint(doc, c, depth + 1, seen_stories));
        }
        return hint;
    }
    let Some(tf) = it.text_frame().filter(|tf| tf.options.path.is_none()) else {
        return TableHint::default();
    };
    if seen_stories.contains(&tf.story) {
        return TableHint::default();
    }
    let Some(story) = doc.story(tf.story) else {
        return TableHint::default();
    };
    if story.tables.is_empty() && story.notes.is_empty() && story.objects.is_empty() {
        return TableHint::default();
    }
    seen_stories.push(tf.story);
    let hint = story_table_hint_inner(doc, story, depth + 1, seen_stories);
    seen_stories.pop();
    hint
}

fn story_table_hint_inner(doc: &Document, story: &pagenor_doc::Story, depth: usize, seen_stories: &mut Vec<pagenor_doc::StoryId>) -> TableHint {
    if depth > MAX_TABLE_GRIDLINE_DEPTH {
        return TableHint::default();
    }
    let mut hint = TableHint::default();
    let mut max_w = 0.0f64;
    let mut total_neg_y = 0.0f64;
    for t in story.tables.values() {
        hint.any = true;
        let w: f64 = t.columns.iter().map(|c| c.width).filter(|w| w.is_finite() && *w > 0.0).sum();
        max_w = max_pad(max_w, w);
        let neg_before = if t.options.space_before.is_finite() { (-t.options.space_before).max(0.0) } else { f64::INFINITY };
        let neg_after = if t.options.space_after.is_finite() { (-t.options.space_after).max(0.0) } else { f64::INFINITY };
        total_neg_y = add_pad(total_neg_y, add_pad(neg_before, neg_after));
        for c in &t.cells {
            hint.merge(story_table_hint_inner(doc, &c.text, depth + 1, seen_stories));
        }
    }
    let mut max_indent = 0.0f64;
    let mut neg_para_after = 0.0f64;
    let mut any_aligned = false;
    if !story.tables.is_empty() {
        for (i, pf) in story.paras.iter().enumerate() {
            if pf.table.is_none() {
                continue;
            }
            let (pp, _) = doc.styles.resolve_para(pf);
            any_aligned |= matches!(
                pp.align,
                pagenor_doc::Align::Center | pagenor_doc::Align::CenterJustified | pagenor_doc::Align::Right | pagenor_doc::Align::RightJustified
            );
            let indent = pp.left_indent.abs().max(pp.right_indent.abs());
            max_indent = max_pad(max_indent, indent);
            if let Some(prev) = i.checked_sub(1).and_then(|pi| story.paras.get(pi)) {
                let (prev_pp, _) = doc.styles.resolve_para(prev);
                let neg = if prev_pp.space_after.is_finite() { (-prev_pp.space_after).max(0.0) } else { f64::INFINITY };
                neg_para_after = max_pad(neg_para_after, neg);
            }
        }
        if any_aligned && story.frames.len() > 1 {
            let max_measure = story
                .frames
                .iter()
                .filter_map(|fid| doc.item(*fid).or_else(|| doc.anchored_item(*fid)))
                .map(|it| {
                    let b = it.inner_bounds();
                    if story.vertical { b.height() } else { b.width() }
                })
                .filter(|m| m.is_finite() && *m > 0.0)
                .fold(0.0f64, f64::max);
            max_w = max_pad(max_w, max_measure);
        }
        hint.max_x = max_pad(hint.max_x, add_pad(max_w, max_indent));
        hint.max_y = max_pad(hint.max_y, add_pad(total_neg_y, neg_para_after));
    }
    for n in &story.notes {
        hint.merge(story_table_hint_inner(doc, &n.text, depth + 1, seen_stories));
    }
    for o in &story.objects {
        let sub = item_table_hint(doc, &o.item, depth + 1, seen_stories);
        if sub.any {
            hint.any = true;
            hint.anchored_overflow = true;
            let apad = anchor_pad(&o.position, o.item.bounds());
            hint.max_x = max_pad(hint.max_x, add_pad(apad, sub.max_x));
            hint.max_y = max_pad(hint.max_y, add_pad(apad, sub.max_y));
        }
    }
    hint
}

fn story_table_hint_cached(
    doc: &Document,
    sid: pagenor_doc::StoryId,
    story: &pagenor_doc::Story,
    hints: &mut std::collections::HashMap<pagenor_doc::StoryId, TableHint>,
) -> TableHint {
    if story.tables.is_empty() && story.notes.is_empty() && story.objects.is_empty() {
        return TableHint::default();
    }
    if let Some(&cached) = hints.get(&sid) {
        return cached;
    }
    let mut seen = vec![sid];
    let hint = story_table_hint_inner(doc, story, 0, &mut seen);
    hints.insert(sid, hint);
    hint
}

fn item_has_tables_cached(doc: &Document, it: &Item, hints: &mut std::collections::HashMap<pagenor_doc::StoryId, TableHint>, depth: usize) -> bool {
    if depth > MAX_TABLE_GRIDLINE_DEPTH || it.hidden || doc.layer(it.layer).is_some_and(|l| !l.visible) {
        return false;
    }
    if it.is_group() {
        return it.shown_children().any(|c| item_has_tables_cached(doc, c, hints, depth + 1));
    }
    if it.has_nested_items() {
        return it.children().iter().any(|c| item_has_tables_cached(doc, c, hints, depth + 1));
    }
    let Some(tf) = it.text_frame().filter(|tf| tf.options.path.is_none()) else {
        return false;
    };
    doc.story(tf.story).is_some_and(|s| story_table_hint_cached(doc, tf.story, s, hints).any)
}

#[derive(Clone)]
struct ClipPoly {
    bbox: DRect,
    edges: Vec<(Point, Point)>,
}

/// Bounded subdivision: a malformed imported clipping path cannot make the editor
/// allocate or iterate an input-sized curve approximation without a limit.
fn flatten_clip_path(path: &pagenor_geom::BezPath, tolerance: f64, mut emit: impl FnMut(pagenor_geom::PathEl)) -> Option<()> {
    use pagenor_geom::PathEl::*;
    let finite = |p: Point| p.x.is_finite() && p.y.is_finite();
    let midpoint = |a: Point, b: Point| Point::new(a.x * 0.5 + b.x * 0.5, a.y * 0.5 + b.y * 0.5);
    let mut current = None;
    let mut remaining = 65536usize;
    for el in path.elements() {
        remaining = remaining.checked_sub(1)?;
        let curve = match *el {
            MoveTo(p) | LineTo(p) => {
                if !finite(p) {
                    return None;
                }
                emit(*el);
                current = Some(p);
                continue;
            }
            ClosePath => {
                emit(*el);
                current = None;
                continue;
            }
            QuadTo(b, c) => {
                let Some(a) = current else { continue };
                (a, a + (b - a) * (2. / 3.), c + (b - c) * (2. / 3.), c)
            }
            CurveTo(b, c, d) => {
                let Some(a) = current else { continue };
                (a, b, c, d)
            }
        };
        if ![curve.0, curve.1, curve.2, curve.3].into_iter().all(finite) {
            return None;
        }
        current = Some(curve.3);
        let mut stack = vec![(curve, 0usize)];
        while let Some(((a, b, c, d), depth)) = stack.pop() {
            remaining = remaining.checked_sub(1)?;
            let delta = d - a;
            let len2 = delta.hypot2();
            let dist = |p: Point| {
                if len2 > 0. && len2.is_finite() {
                    let t = ((p - a).dot(delta) / len2).clamp(0., 1.);
                    p.distance(a + delta * t)
                } else {
                    p.distance(a)
                }
            };
            if dist(b) <= tolerance && dist(c) <= tolerance {
                emit(LineTo(d));
                continue;
            }
            if depth >= 24 {
                return None;
            }
            let ab = midpoint(a, b);
            let bc = midpoint(b, c);
            let cd = midpoint(c, d);
            let abc = midpoint(ab, bc);
            let bcd = midpoint(bc, cd);
            let mid = midpoint(abc, bcd);
            stack.push(((mid, bcd, cd, d), depth + 1));
            stack.push(((a, ab, abc, mid), depth + 1));
        }
    }
    Some(())
}

fn clip_poly(it: &Item, clip_xf: Affine, zoom: f64) -> Option<ClipPoly> {
    let mut bp = if it.corners.is_none() { it.path.to_bezpath() } else { pagenor_geom::corners::apply(&it.path, &it.corners) };
    bp.apply_affine(clip_xf);
    if bp.elements().len() > 65536 {
        return None;
    }
    let mut edges = Vec::new();
    let mut overflow = false;
    let mut start: Option<Point> = None;
    let mut cur: Option<Point> = None;
    let mut bbox: Option<DRect> = None;
    let mut push_edge = |a: Point, b: Point| {
        if edges.len() >= 65536 {
            overflow = true;
            return;
        }
        if a.x.is_finite() && a.y.is_finite() && b.x.is_finite() && b.y.is_finite() && a != b {
            edges.push((a, b));
            let r = DRect::from_points(a, b);
            bbox = Some(bbox.map_or(r, |acc| acc.union(r)));
        }
    };
    flatten_clip_path(&bp, 0.25 / zoom.clamp(0.01, 40.0), |el| {
        use pagenor_geom::PathEl::*;
        match el {
            MoveTo(p) => {
                if let (Some(c), Some(s)) = (cur, start) {
                    push_edge(c, s);
                }
                start = Some(p);
                cur = Some(p);
            }
            LineTo(p) => {
                if let Some(c) = cur {
                    push_edge(c, p);
                }
                cur = Some(p);
            }
            ClosePath => {
                if let (Some(c), Some(s)) = (cur, start) {
                    push_edge(c, s);
                }
                cur = start;
            }
            _ => {}
        }
    })?;
    if let (Some(c), Some(s)) = (cur, start) {
        push_edge(c, s);
    }
    if overflow {
        return None;
    }
    Some(ClipPoly { bbox: bbox?, edges })
}

fn clip_segment_to_poly(poly: &ClipPoly, a: Point, b: Point, out: &mut Vec<(Point, Point)>) {
    if a.x.max(b.x) < poly.bbox.x0 - 1e-6
        || a.x.min(b.x) > poly.bbox.x1 + 1e-6
        || a.y.max(b.y) < poly.bbox.y0 - 1e-6
        || a.y.min(b.y) > poly.bbox.y1 + 1e-6
    {
        return;
    }
    let d = b - a;
    let len2 = d.hypot2();
    let len = len2.sqrt();
    if !len.is_finite() || len <= 0.0 {
        return;
    }
    let tol = 1e-6 * len;
    let mut w = 0i32;
    let mut events: Vec<(f64, i32)> = Vec::new();
    let mut kept: Vec<(f64, f64)> = Vec::new();
    for &(ea, eb) in &poly.edges {
        let s0 = d.x * (ea.y - a.y) - d.y * (ea.x - a.x);
        let s1 = d.x * (eb.y - a.y) - d.y * (eb.x - a.x);
        if s0.abs() <= tol && s1.abs() <= tol {
            let t0 = ((ea - a).dot(d) / len2).clamp(0.0, 1.0);
            let t1 = ((eb - a).dot(d) / len2).clamp(0.0, 1.0);
            if (t1 - t0).abs() > 1e-9 {
                kept.push((t0.min(t1), t0.max(t1)));
            }
        }
        let delta = if s0 <= 0.0 && s1 > 0.0 {
            1
        } else if s0 > 0.0 && s1 <= 0.0 {
            -1
        } else {
            continue;
        };
        let u = s0 / (s0 - s1);
        let p = ea + (eb - ea) * u;
        let t = (p - a).dot(d) / len2;
        if t <= 1e-9 {
            w += delta;
        } else if t < 1.0 - 1e-9 {
            events.push((t, delta));
        }
    }
    events.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut i = 0;
    let mut prev_t = 0.0;
    while i < events.len() {
        let t = events[i].0;
        let mut delta = 0;
        while i < events.len() && events[i].0 - t <= 1e-9 {
            delta += events[i].1;
            i += 1;
        }
        if w != 0 && t - prev_t > 1e-9 {
            kept.push((prev_t, t));
        }
        w += delta;
        prev_t = t;
    }
    if w != 0 && 1.0 - prev_t > 1e-9 {
        kept.push((prev_t, 1.0));
    }
    kept.sort_by(|x, y| x.0.total_cmp(&y.0).then_with(|| x.1.total_cmp(&y.1)));
    let mut run: Option<(f64, f64)> = None;
    for (s, e) in kept {
        match &mut run {
            Some((_, end)) if s <= *end + 1e-7 => *end = end.max(e),
            Some((rs, re)) => {
                out.push((a + d * *rs, a + d * *re));
                run = Some((s, e));
            }
            None => run = Some((s, e)),
        }
    }
    if let Some((rs, re)) = run {
        out.push((a + d * rs, a + d * re));
    }
}

fn clip_segment(clips: &[ClipPoly], a: Point, b: Point, mut emit: impl FnMut(Point, Point)) {
    if clips.is_empty() {
        emit(a, b);
        return;
    }
    let mut cur = vec![(a, b)];
    let mut next = Vec::new();
    for poly in clips {
        next.clear();
        for &(sa, sb) in &cur {
            clip_segment_to_poly(poly, sa, sb, &mut next);
            if next.len() > 65536 {
                return;
            }
        }
        std::mem::swap(&mut cur, &mut next);
        if cur.is_empty() {
            return;
        }
    }
    for (ca, cb) in cur {
        emit(ca, cb);
    }
}

struct GridlineCollector<'a, F> {
    doc: &'a Document,
    cache: &'a compose::Cache,
    hints: &'a mut std::collections::HashMap<pagenor_doc::StoryId, TableHint>,
    clips: Vec<ClipPoly>,
    zoom: f64,
    visiting: Vec<pagenor_doc::ItemId>,
    emit: F,
}

impl<F: FnMut(Color32, Point, Point)> GridlineCollector<'_, F> {
    fn emit_seg(col: Color32, clips: &[ClipPoly], emit: &mut F, a: Point, b: Point) {
        clip_segment(clips, a, b, |ca, cb| emit(col, ca, cb));
    }

    fn collect_frame(&mut self, ft: &compose::FrameText, frame_xf: Affine, col: Color32, depth: usize) {
        if depth > MAX_TABLE_GRIDLINE_DEPTH {
            return;
        }
        for t in &ft.tables {
            let has_fallback_stroke =
                t.strokes.iter().any(|s| !s.stroke.weight.is_finite() || self.doc.resolve_color(&s.stroke.color, s.stroke.tint).is_none());
            if has_fallback_stroke {
                let mut segs = t.gridlines.clone();
                let mut resolved = Vec::new();
                for s in &t.strokes {
                    if !s.stroke.weight.is_finite() || self.doc.resolve_color(&s.stroke.color, s.stroke.tint).is_none() {
                        segs.push((s.a, s.b));
                    } else {
                        resolved.push((s.a, s.b));
                    }
                }
                compose::coalesce_gridlines(&mut segs);
                if !resolved.is_empty() {
                    compose::subtract_gridline_spans(&mut segs, &resolved);
                }
                for (a, b) in segs {
                    Self::emit_seg(col, &self.clips, &mut self.emit, frame_xf * a, frame_xf * b);
                }
            } else {
                for &(a, b) in &t.gridlines {
                    Self::emit_seg(col, &self.clips, &mut self.emit, frame_xf * a, frame_xf * b);
                }
            }
            for c in t.cells.iter().filter(|c| c.graphic.is_none()) {
                if let Some(cft) = c.text.frames.first() {
                    self.collect_frame(cft, frame_xf * Affine::translate(c.origin.to_vec2()), col, depth + 1);
                }
            }
        }
        for n in &ft.notes {
            if let Some(nft) = n.text.frames.first() {
                self.collect_frame(nft, frame_xf * Affine::translate(n.origin.to_vec2()), col, depth + 1);
            }
        }
        for o in &ft.objects {
            self.collect_anchored(&o.object.item, frame_xf * Affine::translate(o.origin.to_vec2()), depth + 1);
        }
    }

    fn collect_anchored(&mut self, it: &Item, parent_xf: Affine, depth: usize) {
        if depth > MAX_TABLE_GRIDLINE_DEPTH || it.hidden || self.doc.layer(it.layer).is_some_and(|l| !l.visible) || self.visiting.contains(&it.id) {
            return;
        }
        self.visiting.push(it.id);
        if it.is_group() {
            let next_xf = parent_xf * it.xf;
            for c in it.shown_children() {
                self.collect_anchored(c, next_xf, depth + 1);
            }
        } else if it.has_nested_items() {
            let next_xf = parent_xf * it.xf;
            if it.children().iter().any(|c| item_has_tables_cached(self.doc, c, self.hints, depth + 1))
                && let Some(poly) = clip_poly(it, next_xf, self.zoom)
            {
                self.clips.push(poly);
                for c in it.children() {
                    self.collect_anchored(c, next_xf, depth + 1);
                }
                self.clips.pop();
            }
        } else if let Some(tf) = it.text_frame().filter(|tf| tf.options.path.is_none())
            && self.doc.story(tf.story).is_some_and(|s| story_table_hint_cached(self.doc, tf.story, s, self.hints).any)
        {
            let cs = self.cache.get(self.doc, tf.story, None);
            if let Some(ft) = cs.frame(it.id) {
                self.collect_frame(ft, parent_xf * self.doc.text_xf(it), layer_color(self.doc, it), depth + 1);
            }
        }
        self.visiting.pop();
    }
}

pub(super) struct GridlineCanvas<'a> {
    painter: &'a egui::Painter,
    xf: &'a Xf,
    doc: &'a Document,
    cache: &'a compose::Cache,
    spread_bounds: DRect,
    hints: &'a mut std::collections::HashMap<pagenor_doc::StoryId, TableHint>,
    clips: Vec<ClipPoly>,
}

pub(super) fn draw_item_table_gridlines(g: &mut GridlineCanvas<'_>, it: &Item, a: Affine, shown_on: Option<usize>, depth: usize) {
    if depth > MAX_TABLE_GRIDLINE_DEPTH || it.hidden || g.doc.layer(it.layer).is_some_and(|l| !l.visible) {
        return;
    }
    if it.is_group() {
        let next_xf = a * it.xf;
        for c in it.shown_children() {
            draw_item_table_gridlines(g, c, next_xf, shown_on, depth + 1);
        }
        return;
    }
    if it.has_nested_items() {
        let next_xf = a * it.xf;
        if !in_view(g.xf, g.painter.clip_rect(), next_xf.transform_rect_bbox(it.inner_bounds()), EDGE_MARGIN)
            || !it.children().iter().any(|c| item_has_tables_cached(g.doc, c, g.hints, depth + 1))
        {
            return;
        }
        let Some(poly) = clip_poly(it, next_xf, g.xf.zoom) else {
            return;
        };
        g.clips.push(poly);
        for c in it.children() {
            draw_item_table_gridlines(g, c, next_xf, shown_on, depth + 1);
        }
        g.clips.pop();
        return;
    }
    let Some(tf) = it.text_frame().filter(|tf| tf.options.path.is_none()) else {
        return;
    };
    let Some(story) = g.doc.story(tf.story) else {
        return;
    };
    let hint = story_table_hint_cached(g.doc, tf.story, story, g.hints);
    if !hint.any {
        return;
    }
    let inner = it.inner_bounds();
    let base = 36.0 + 0.25 * inner.width().max(inner.height()).max(0.0);
    let pad_x = max_pad(hint.max_x, base);
    let pad_y = max_pad(hint.max_y, base);
    let clip = g.painter.clip_rect();
    let frame_in_view = if pad_x.is_finite() && pad_y.is_finite() {
        let expanded = if hint.anchored_overflow {
            let pad = pad_x.max(pad_y);
            inner.inflate(pad, pad)
        } else if g.doc.frame_vertical(it) {
            inner.inflate(pad_y, pad_x)
        } else {
            inner.inflate(pad_x, pad_y)
        };
        in_view(g.xf, clip, (a * it.xf).transform_rect_bbox(expanded), EDGE_MARGIN)
    } else {
        true
    };
    if !frame_in_view && !(hint.anchored_overflow && in_view(g.xf, clip, g.spread_bounds, EDGE_MARGIN)) {
        return;
    }
    let cs = g.cache.get(g.doc, tf.story, shown_on);
    let Some(ft) = cs.frame(it.id) else {
        return;
    };
    let (painter, xf, doc, cache) = (g.painter, g.xf, g.doc, g.cache);
    let clips = g.clips.clone();
    let hair_w = hair(painter);
    let mut collector = GridlineCollector {
        doc,
        cache,
        hints: g.hints,
        clips,
        zoom: xf.zoom,
        visiting: vec![it.id],
        emit: |seg_col: Color32, p0: Point, p1: Point| {
            let q0 = xf.to_screen(p0);
            let q1 = xf.to_screen(p1);
            if q0.x.is_finite() && q0.y.is_finite() && q1.x.is_finite() && q1.y.is_finite() && Rect::from_two_pos(q0, q1).expand(1.0).intersects(clip)
            {
                painter.line_segment([q0, q1], Stroke::new(hair_w, seg_col.gamma_multiply(0.4)));
            }
        },
    };
    collector.collect_frame(ft, a * doc.text_xf(it), layer_color(doc, it), 0);
}

pub(super) fn paint(app: &DesignApp, painter: &egui::Painter, xf: &Xf, doc: &Document, layout: &CanvasLayout) {
    if app.ui.screen_mode != ScreenMode::Normal || !app.ui.frame_edges {
        return;
    }
    let mut hints = std::collections::HashMap::new();
    for slot in &layout.slots {
        let Some(sp) = doc.spread(slot.spread) else { continue };
        let mut grid =
            GridlineCanvas { painter, xf, doc, cache: &app.session.cache, spread_bounds: slot.bounds, hints: &mut hints, clips: Vec::new() };
        for it in &sp.items {
            draw_item_table_gridlines(&mut grid, it, slot.xf, None, 0);
        }
        if let SpreadRef::Doc(si) = slot.spread {
            let first = doc.first_page_of_spread(si);
            for (pi, page) in sp.pages.iter().enumerate() {
                let Some((ppi, ppg)) = doc.parent_page_for(first + pi) else { continue };
                let Some(parent) = doc.parents.get(ppi) else { continue };
                let Some(pp) = parent.pages.get(ppg) else { continue };
                let dx = page.x - pp.x;
                for it in &parent.items {
                    if (parent.pages.len() > 1 && parent.page_at_x(it.bounds().center().x) != Some(ppg)) || page.overridden.contains(&it.id) {
                        continue;
                    }
                    draw_item_table_gridlines(&mut grid, it, slot.xf * Affine::translate((dx, 0.0)), Some(first + pi), 0);
                }
            }
        }
    }
}
fn in_view(xf: &Xf, clip: Rect, r: DRect, margin: f64) -> bool {
    xf.rect(r).expand(margin as f32).intersects(clip)
}
const EDGE_MARGIN: f64 = 2.0;

#[cfg(test)]
mod tests {
    use super::*;
    use pagenor_doc::{CellRange, CellStroke, ItemId, LayerId, Shape, TextDirection};

    fn fixture(rtl: bool, merged: bool) -> (DesignApp, ItemId) {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"facingPages":false})).unwrap();
        let fid = ItemId(app.run("frame.create", json!({"rect":[100,100,420,320],"content":"text"})).unwrap()["id"].as_u64().unwrap());
        let tid = app.run("table.insert", json!({"rows":2,"cols":3})).unwrap()["table"].as_u64().unwrap();
        let st = app.session.active_mut().unwrap();
        let doc = std::sync::Arc::make_mut(&mut st.doc);
        let sid = doc.item(fid).unwrap().text_frame().unwrap().story;
        let story = doc.story_mut(sid).unwrap();
        let table = std::sync::Arc::make_mut(story.tables.get_mut(&tid).unwrap());
        table.options.border = CellStroke::none();
        if rtl {
            table.options.direction = TextDirection::RightToLeft;
        }
        for c in &mut table.cells {
            c.strokes = std::array::from_fn(|_| CellStroke::none());
            c.border_overrides = [true; 4];
            c.stroke_defined = [true; 4];
        }
        if merged {
            table.merge(CellRange::new(0, 0, 0, 1)).unwrap();
        }
        story.rev = story.rev.wrapping_add(1);
        app.session.cache.clear();
        (app, fid)
    }
    fn segments(app: &DesignApp) -> Vec<[Pos2; 2]> {
        let doc = &app.session.active().unwrap().doc;
        let layout = CanvasLayout::new(doc, false);
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(1000., 800.));
        let slot = &layout.slots[0];
        let xf = Xf { min: Pos2::ZERO, origin: Point::new(slot.bounds.x0 - 20., slot.bounds.y0 - 20.), zoom: 1., rot: 0, pivot: rect.center() };
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| {
            super::super::draw_frames(app, &ui.painter_at(rect), &xf, doc, &layout);
        });
        output.textures_delta.clear();
        let col = c32(doc.layers[0].color).gamma_multiply(0.4);
        output
            .shapes
            .into_iter()
            .filter_map(|s| match s.shape {
                egui::Shape::LineSegment { points, stroke } if stroke.color == col => Some(points),
                _ => None,
            })
            .collect()
    }
    #[test]
    fn table_gridlines_are_editor_only_and_follow_visibility() {
        for rtl in [false, true] {
            for merged in [false, true] {
                let (mut app, fid) = fixture(rtl, merged);
                let expected = 7;
                assert_eq!(segments(&app).len(), expected);
                let doc = app.session.active().unwrap().doc.clone();
                let before = serde_json::to_value(&*doc).unwrap();
                app.ui.frame_edges = false;
                assert!(segments(&app).is_empty());
                app.ui.frame_edges = true;
                for mode in [ScreenMode::Preview, ScreenMode::Bleed, ScreenMode::Slug, ScreenMode::Presentation] {
                    app.ui.screen_mode = mode;
                    assert!(segments(&app).is_empty());
                }
                app.ui.screen_mode = ScreenMode::Normal;
                assert_eq!(segments(&app).len(), expected);
                assert_eq!(serde_json::to_value(&*app.session.active().unwrap().doc).unwrap(), before);
                // Export and screen texture rendering never receive editor overlays.
                let placed = [pagenor_render::Placed { spread: SpreadRef::Doc(0), xf: Affine::IDENTITY }];
                for printing_only in [false, true] {
                    let img = pagenor_render::Renderer::new().render(
                        &doc,
                        &app.session.cache,
                        &placed,
                        400,
                        300,
                        Affine::translate((-90., -90.)),
                        &pagenor_render::RenderOptions { printing_only, background: Some([255, 255, 255, 255]), ..Default::default() },
                    );
                    assert!(img.pixels.as_chunks::<4>().0.iter().all(|&px| px == [255, 255, 255, 255]));
                }
                app.run("object.hide", json!({"ids":[fid.0]})).unwrap();
                assert!(segments(&app).is_empty());
                app.run("edit.undo", json!({})).unwrap();
                assert_eq!(segments(&app).len(), expected);
                app.run("layer.set", json!({"id":doc.item(fid).unwrap().layer.0,"visible":false})).unwrap();
                assert!(segments(&app).is_empty());
            }
        }
    }
    #[test]
    fn imported_clip_curves_are_bounded_and_reject_nonfinite_points() {
        let mut huge = pagenor_geom::BezPath::new();
        huge.move_to((0., 0.));
        huge.curve_to((1e300, 1e300), (-1e300, 1e300), (0., 0.));
        let mut count = 0;
        assert!(flatten_clip_path(&huge, 0.1, |_| count += 1).is_none());
        assert!(count <= 65536);
        let mut bad = pagenor_geom::BezPath::new();
        bad.move_to((f64::NAN, 0.));
        assert!(flatten_clip_path(&bad, 0.25, |_| {}).is_none());
        let mut normal = pagenor_geom::BezPath::new();
        normal.move_to((0., 0.));
        normal.curve_to((0., 100.), (100., 100.), (100., 0.));
        let mut lines = Vec::new();
        assert!(flatten_clip_path(&normal, 0.25, |p| lines.push(p)).is_some());
        assert!(lines.len() > 2 && lines.len() < 1000);
    }
    #[test]
    fn concave_clip_keeps_disjoint_spans_and_nested_clips_intersect() {
        let path = pagenor_geom::PathData::from_bezpath(&pagenor_geom::BezPath::from_svg("M0 0H100V100H70V30H30V100H0Z").unwrap());
        let it = Item::new(ItemId(1), LayerId(1), Shape::Polygon, path);
        let poly = clip_poly(&it, Affine::IDENTITY, 1.).unwrap();
        let (a, b) = (Point::new(-10., 50.), Point::new(110., 50.));
        let mut spans = Vec::new();
        clip_segment(std::slice::from_ref(&poly), a, b, |a, b| spans.push((a, b)));
        assert_eq!(spans.len(), 2);
        assert!((spans[0].0.x - 0.).abs() < 1e-6);
        assert!((spans[0].1.x - 30.).abs() < 1e-6);
        assert!((spans[1].0.x - 70.).abs() < 1e-6);
        assert!((spans[1].1.x - 100.).abs() < 1e-6);
        let box_it = Item::new(ItemId(2), LayerId(1), Shape::Rectangle, pagenor_geom::shapes::rectangle(DRect::new(10., 0., 90., 100.)));
        let inner = clip_poly(&box_it, Affine::IDENTITY, 1.).unwrap();
        spans.clear();
        clip_segment(&[poly, inner], a, b, |a, b| spans.push((a, b)));
        assert_eq!(spans.len(), 2);
        assert!((spans[0].0.x - 10.).abs() < 1e-6);
        assert!((spans[1].1.x - 90.).abs() < 1e-6);
    }
}
