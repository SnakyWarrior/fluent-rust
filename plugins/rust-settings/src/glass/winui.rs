//! The Windows 11 styles: WinUI 3's cards, buttons, switches and sliders in place of the glass.

use super::*;
pub(crate) use winrust_common::style::winui::held;
use winrust_common::style::{control_fill, faces, fast_out_slow_in};

thread_local! { static DPI: std::cell::Cell<i32> = const { std::cell::Cell::new(96) }; }

pub(super) fn set_dpi(dpi: i32) { DPI.set(dpi); }

pub(crate) fn on(t: &Theme) -> bool { !t.themed && !t.glass && winrust_common::style::style().is_win11() }

fn p(v: f32) -> i32 { (v * DPI.get() as f32 / 96.0).round() as i32 }

unsafe fn edged(g: *mut GpGraphics, r: RECT, color: u32, edge: (u32, f32)) {
    unsafe {
        fill_rounded_on(g, r, color, 1.0, p(8.0));
        outline(g, r, edge.0, edge.1, 1.0, p(8.0));
    }
}

/// The line between two rows of one card: Windows' is a little darker than the card, which on glass is where the card is not.
pub(crate) unsafe fn line(g: *mut GpGraphics, r: RECT, t: &Theme) {
    let r = RECT { bottom: r.top + 1, ..r };
    unsafe { if t.light || !on(t) { fill_rounded_on(g, r, t.fg, 0.07, 0) } else { fill_rounded_on(g, r, t.bg, 1.0, 0) } };
}

pub(super) unsafe fn card(g: *mut GpGraphics, r: RECT, t: &Theme) {
    if t.light { // what is a little darker than the card would let the backdrop through
        let mut c = RECT::default();
        let (mut b, clipped) = (windows_sys::Win32::Graphics::GdiPlus::Rect { X: 0, Y: 0, Width: 0, Height: 0 }, r);
        unsafe { GdipGetVisibleClipBoundsI(g, &mut b) };
        unsafe { IntersectRect(&mut c, &clipped, &RECT { left: b.X, top: b.Y, right: b.X + b.Width, bottom: b.Y + b.Height }) };
        winrust_common::style::keep_opaque(c, if c.top == r.top && c.bottom == r.bottom { p(8.0) } else { 0 });
    }
    unsafe { edged(g, r, t.card, (0, if t.light { 0.058 } else { 0.10 })) };
}

pub(super) unsafe fn field(g: *mut GpGraphics, r: RECT, t: &Theme, lit: f32) {
    let fill = if held(lit > 0.5) { control_fill(t.card, t.light, true, true) } else { mix(control_fill(t.card, t.light, false, false), control_fill(t.card, t.light, true, false), lit) };
    unsafe { edged(g, r, fill, (t.fg, 0.07)) };
}

/// The chosen page: lit, with the accent bar at its left that shortens while held.
pub(super) unsafe fn chosen(g: *mut GpGraphics, r: RECT, t: &Theme) {
    let (mid, half) = ((r.top + r.bottom) / 2, p(8.0));
    unsafe {
        lit(g, r, t);
        mark(g, r.left, (mid - half) as f32, (mid + half) as f32, t);
    }
}

/// The chosen page without its bar, for a list whose bar moves.
pub(crate) unsafe fn lit(g: *mut GpGraphics, r: RECT, t: &Theme) { unsafe { fill_rounded_on(g, r, t.fg, 0.06, p(8.0)) }; }

pub(crate) unsafe fn mark(g: *mut GpGraphics, x: i32, top: f32, bottom: f32, t: &Theme) {
    unsafe { fill_rounded_on(g, RECT { left: x, top: top.round() as i32, right: x + p(3.0), bottom: bottom.round() as i32 }, t.accent, 1.0, p(3.0)) };
}

pub(super) unsafe fn slider(g: *mut GpGraphics, (l, r): (i32, i32), cy: i32, v: Option<f32>, t: &Theme, over: bool) {
    let x = l + ((r - l) as f32 * v.unwrap_or(0.0).clamp(0.0, 1.0)) as i32;
    let shapes = faces::slider((l, r), cy, x, p(1000.0) as f32 / 1000.0, (t.card, t.fg, t.accent), faces::Touch::now(over));
    // without a value only its line, faint
    let (shown, a) = if v.is_some() { (&shapes[..], 1.0) } else { (&shapes[..1], 0.4) };
    for &(s, c) in shown { unsafe { fill_rounded_on(g, s, c, a, s.bottom - s.top) }; }
}

/// 40 x 20, ending at `right`; `at` 0 (off) .. 1 (on), None: disabled.
pub(super) unsafe fn switch(g: *mut GpGraphics, right: i32, cy: i32, at: Option<f32>, t: &Theme, over: bool) {
    let (dim, touch) = if at.is_some() { (1.0, faces::Touch::now(over)) } else { (0.4, faces::Touch::default()) };
    let at = fast_out_slow_in(at.unwrap_or(0.0));
    let s = faces::switch(RECT { left: right, top: cy, right, bottom: cy }, p(1000.0) as f32 / 1000.0, (t.card, t.fg, t.accent), at, touch);
    let (knob, ink) = s.knob;
    unsafe {
        fill_rounded_on(g, s.track, s.fill, at.max(touch.near), s.track.bottom - s.track.top);
        outline(g, s.track, s.rim, dim, 1.0, s.track.bottom - s.track.top);
        fill_rounded_on(g, knob, ink, dim, knob.bottom - knob.top);
    }
}

/// The corner of a shape: WinUI's 4 px on everything but discs and pills.
pub(super) fn corner(w: f32, h: f32, d: f32) -> f32 {
    let small = p(8.0) as f32;
    if d + 1.5 < w.min(h) && d > small && winrust_common::style::style().is_win11() && !winrust_common::style::atmos::current().is_some() { small } else { d }
}
