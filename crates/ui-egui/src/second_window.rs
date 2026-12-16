//! Place a second window once, using facts supplied by the native host.
use egui::{Pos2, Rect, Vec2, vec2};
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Placement {
    pub size: Vec2,
    pub at: Option<Pos2>,
}
pub(crate) fn place(parent: Option<Rect>, frame: Vec2, bounds: Option<Rect>) -> Placement {
    let wanted = vec2(960.0, 720.0);
    let valid = |r: Rect| [r.min.x, r.min.y, r.max.x, r.max.y].iter().all(|v| v.is_finite()) && r.width() > 0.0 && r.height() > 0.0;
    let Some(bounds) = bounds.filter(|r| valid(*r)) else { return Placement { size: wanted, at: None } };
    // winit provides monitor bounds but no portable work-area API. Reserve room on
    // every edge for desktop chrome instead of guessing monitor origins/taskbar sides.
    let margin = vec2(48.0f32.min(bounds.width() * 0.1), 48.0f32.min(bounds.height() * 0.1));
    let area = bounds.shrink2(margin);
    let frame = if frame.x.is_finite() && frame.y.is_finite() { frame.max(vec2(0.0, 32.0)) } else { vec2(0.0, 32.0) };
    let size = wanted.min((area.size() * 0.9 - frame).max(Vec2::splat(1.0)));
    let outer = size + frame;
    let center = parent.filter(|r| valid(*r)).map_or(area.center(), |p| p.center());
    let at = center - outer * 0.5;
    Placement {
        size,
        at: Some(Pos2::new(
            at.x.clamp(area.min.x, (area.max.x - outer.x).max(area.min.x)),
            at.y.clamp(area.min.y, (area.max.y - outer.y).max(area.min.y)),
        )),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn second_window_fits_small_scaled_and_offset_monitors() {
        for origin in [Pos2::ZERO, Pos2::new(-1536.0, 80.0), Pos2::new(1920.0, -900.0)] {
            for scale in [1.0, 1.5, 2.0] {
                let screen = Rect::from_min_size(origin, vec2(1280.0, 800.0) / scale);
                let frame = vec2(8.0, 32.0);
                let place = place(Some(screen), frame, Some(screen));
                let outer = Rect::from_min_size(place.at.unwrap(), place.size + frame);
                assert!(screen.contains_rect(outer), "{screen:?} {outer:?}");
            }
        }
        assert!(place(None, Vec2::ZERO, None).at.is_none());
        assert!(place(None, Vec2::ZERO, Some(Rect::from_min_max(Pos2::ZERO, Pos2::new(f32::NAN, 800.0)))).at.is_none());
    }
}

/// The host has no portable work-area API. As with secondary windows, conservatively reserve
/// desktop chrome on each edge; this is not an exact taskbar/Dock measurement.
pub(crate) fn opens_maximized(view: &egui::ViewportInfo, content: Vec2) -> Option<bool> {
    let monitor = view.monitor_size.filter(|m| m.is_finite() && m.x > 0.0 && m.y > 0.0)?;
    let size = view.outer_rect.or(view.inner_rect).map_or(content, |r| r.size());
    if !size.is_finite() || size.x <= 0.0 || size.y <= 0.0 {
        return None;
    }
    let reserve = vec2(48.0f32.min(monitor.x * 0.1), 48.0f32.min(monitor.y * 0.1));
    let available = (monitor - 2.0 * reserve).max(Vec2::splat(1.0));
    Some(!view.maximized.unwrap_or(false) && !view.fullscreen.unwrap_or(false) && (size.x > available.x || size.y > available.y))
}

#[cfg(test)]
mod initial_window_fit81_tests {
    use super::*;
    #[test]
    fn initial_window_uses_scaled_monitor_bounds_and_waits_for_valid_geometry() {
        let window = vec2(1440.0, 900.0);
        let shown = |monitor| egui::ViewportInfo {
            monitor_size: Some(monitor),
            outer_rect: Some(Rect::from_min_size(Pos2::new(-1536.0, 80.0), window)),
            ..Default::default()
        };
        let small = shown(vec2(1920.0, 1080.0) / 1.25);
        assert_eq!(opens_maximized(&small, window), Some(true));
        assert_eq!(opens_maximized(&shown(vec2(1920.0, 1200.0)), window), Some(false));
        assert_eq!(opens_maximized(&egui::ViewportInfo { maximized: Some(true), ..small.clone() }, window), Some(false));
        assert_eq!(opens_maximized(&egui::ViewportInfo { fullscreen: Some(true), ..small.clone() }, window), Some(false));
        assert_eq!(opens_maximized(&egui::ViewportInfo::default(), window), None);
        assert_eq!(opens_maximized(&egui::ViewportInfo { monitor_size: Some(vec2(f32::NAN, 900.0)), ..Default::default() }, window), None);
        assert_eq!(opens_maximized(&egui::ViewportInfo { monitor_size: small.monitor_size, ..Default::default() }, window), Some(true));
    }
}
