//! Import-facing optical-size names and installed/application source precedence.
use super::{norm, style_italic, style_weight};

pub(super) fn parse(style: &str) -> Option<(&str, f32)> {
    let rest = style.trim().strip_prefix("Optical Size-")?;
    let (size, base) = rest.split_once(' ').unwrap_or((rest, "Regular"));
    let size = size.parse().ok().filter(|v: &f32| v.is_finite() && *v > 0.0)?;
    let base = if base.trim().is_empty() { "Regular" } else { base.trim() };
    Some((base, size))
}

pub(super) fn qualified(actual: &str, requested: &str) -> bool {
    let (a, r) = (norm(actual), norm(requested));
    if r.is_empty() || style_weight(actual) != style_weight(requested) || style_italic(actual) != style_italic(requested) {
        return false;
    }
    const SIZES: &[&str] = &["text", "display", "caption", "subheading", "subhead", "headline", "deck", "poster", "small", "micro", "title", "body"];
    let Some(mut prefix) = a.strip_suffix(&r).filter(|p| !p.is_empty()) else { return false };
    while !prefix.is_empty() {
        let Some(rest) = SIZES.iter().find_map(|size| prefix.strip_prefix(size)) else { return false };
        prefix = rest;
    }
    true
}

pub(super) fn in_app(path: &std::path::Path) -> bool {
    path.components().any(|c| c.as_os_str().to_str().is_some_and(|s| s.to_ascii_lowercase().ends_with(".app")))
}
