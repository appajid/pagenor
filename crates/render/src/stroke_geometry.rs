//! Shared painted stroke geometry for rendering and canvas hit testing.
use pagenor_geom::BezPath;
use vello_cpu::kurbo;
/// The kurbo geometry of `st`'s stroke: its caps, join and miter limit, and the dash pattern its type gives (round dots
/// for `Dotted`, `length` bounding where a pattern can be expanded).
pub fn stroke_geometry(st: &pagenor_doc::Stroke, kind: &pagenor_doc::StrokeType, length: f64) -> kurbo::Stroke {
    use pagenor_doc::{Cap, Join, StrokeType};
    let stroke = kurbo::Stroke::new(st.weight)
        .with_caps(match st.cap {
            Cap::Butt => kurbo::Cap::Butt,
            Cap::Round => kurbo::Cap::Round,
            Cap::Projecting => kurbo::Cap::Square,
        })
        .with_join(match st.join {
            Join::Miter => kurbo::Join::Miter,
            Join::Round => kurbo::Join::Round,
            Join::Bevel => kurbo::Join::Bevel,
        })
        .with_miter_limit(st.miter_limit);
    match kind {
        StrokeType::Dashed { .. } => match kind.dashes(st.weight).filter(|p| StrokeType::expandable_dashes(p, length)) {
            Some(p) => stroke.with_dashes(0.0, p),
            None => stroke,
        },
        StrokeType::Dotted if StrokeType::expandable_dashes(&[0.0, st.weight * 2.0], length) => super::dotted_stroke(stroke, st.weight),
        _ => stroke,
    }
}

/// Whether the renderer paints a stroke's undashed gap band: a stroke type with a gap whose colour resolves, on a path it
/// does not cut to one side of the outline.
pub fn gap_band_painted(kind: &pagenor_doc::StrokeType, gap: bool, closed: bool, align: pagenor_doc::StrokeAlign) -> bool {
    use pagenor_doc::{StrokeAlign, StrokeType};
    gap && !matches!(kind, StrokeType::Solid) && !matches!(align, StrokeAlign::Inside | StrokeAlign::Outside if closed)
}

/// One region of a stroke's painted band, filled by the nonzero rule, kept to the inside (`Some(true)`) or outside
/// (`Some(false)`) of the path, or everywhere (`None`).
#[derive(Clone, Debug)]
pub struct StrokeBand {
    pub region: BezPath,
    pub side: Option<bool>,
}

/// The path the renderer strokes for `it`: its corner options applied, else the path itself.
pub fn stroked_path(it: &pagenor_doc::Item) -> BezPath {
    if it.corners.is_none() { it.path.to_bezpath() } else { pagenor_geom::corners::apply(&it.path, &it.corners) }
}

/// The regions `it`'s stroke paints: its corners applied, its path shortened under any arrowheads, the heads
/// themselves, and the band its type, gap colour and alignment give. The renderer paints these; a hit test asks for
/// them, so the two cannot drift apart.
pub fn stroke_bands(doc: &pagenor_doc::Document, it: &pagenor_doc::Item) -> Vec<StrokeBand> {
    let st = &it.stroke;
    if st.is_none() || !st.weight.is_finite() || st.weight <= 0.0 {
        return Vec::new();
    }
    let closed = it.path.is_closed();
    let path = stroked_path(it);
    let gap = doc.resolve_color(&st.gap_swatch, st.gap_tint).is_some();
    let kind = doc.stroke_kind(&st.kind);
    // Arrowheads shorten the path under them; the heads are painted after it.
    let (path, heads) = match pagenor_doc::arrow::apply(&path, st, closed) {
        Some((shortened, heads)) => (shortened, heads),
        None => (path, Vec::new()),
    };
    let mut bands = bands_along(st, &kind, &path, closed, gap);
    for head in heads {
        let region = match head.outline {
            Some(width) => {
                kurbo::stroke(head.path.iter(), &kurbo::Stroke::new(width).with_join(kurbo::Join::Miter), &kurbo::StrokeOpts::default(), 0.05)
            }
            None => head.path,
        };
        bands.push(StrokeBand { region, side: None });
    }
    bands
}

/// The regions `st` paints along `bp`, for a stroke's type, gap and alignment alone.
fn bands_along(st: &pagenor_doc::Stroke, kind: &pagenor_doc::StrokeType, bp: &BezPath, closed: bool, gap: bool) -> Vec<StrokeBand> {
    use pagenor_doc::StrokeAlign;
    let stroke = stroke_geometry(st, kind, pagenor_doc::path_length_bound(bp));
    let outline = |stroke: &kurbo::Stroke| kurbo::stroke(bp.iter(), stroke, &kurbo::StrokeOpts::default(), 0.05);
    let mut bands = Vec::new();
    if gap_band_painted(kind, gap, closed, st.align) {
        let undashed = kurbo::Stroke { dash_pattern: Default::default(), start_cap: kurbo::Cap::Butt, end_cap: kurbo::Cap::Butt, ..stroke.clone() };
        bands.push(StrokeBand { region: outline(&undashed), side: None });
    }
    if let Some(region) = kind.outline(bp, st.weight, 0.0) {
        bands.push(StrokeBand { region, side: None });
        return bands;
    }
    let (band, side) = match (st.align, closed) {
        (StrokeAlign::Inside, true) => (kurbo::Stroke { width: st.weight * 2.0, ..stroke }, Some(true)),
        (StrokeAlign::Outside, true) => (kurbo::Stroke { width: st.weight * 2.0, ..stroke }, Some(false)),
        _ => (stroke, None),
    };
    bands.push(StrokeBand { region: outline(&band), side });
    bands
}
