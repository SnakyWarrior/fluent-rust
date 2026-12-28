//! The edge of a menu's picture and how far it is out.

/// How much of pixel (x, y) lies in the rounded menu, 0 to 1.
pub(super) fn cover(x: i32, y: i32, w: i32, h: i32, inset: i32, round: f32) -> f32 {
    let edge = |v: i32, len: i32| (v - inset).min(len - inset - 1 - v) as f32 + 0.5; // from the pixel's middle to the nearer edge
    let (dx, dy) = (edge(x, w), edge(y, h));
    if dx < 0.0 || dy < 0.0 { return 0.0; }
    if dx >= round || dy >= round { return 1.0; }
    (round - (round - dx).hypot(round - dy) + 0.5).clamp(0.0, 1.0)
}

pub(super) fn shade(c: u32, a: f32) -> u32 {
    let part = |shift: u32| ((c >> shift & 255) as f32 * a).round() as u32;
    ((a * 255.0).round() as u32) << 24 | part(16) << 16 | part(8) << 8 | part(0)
}

/// The visible height at `t` (0 to 1): WinUI's fast-out curve on the way out, the way back gathers speed.
pub(super) fn seen(h: i32, t: f32, out: bool) -> i32 {
    let t = t.clamp(0.0, 1.0);
    (h as f32 * if out { 1.0 - (1.0 - t).powi(4) } else { 1.0 - t * t }).round() as i32
}
