//! WinUI 3's controls for the tools that draw with plain GDI: smooth rounded shapes, buttons and switches.
use super::{control_fill, fast_out_slow_in, mix, style};
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*, UI::Input::KeyboardAndMouse::{GetKeyState, VK_LBUTTON}};

fn bright(c: u32) -> u32 { (c & 255) * 299 + (c >> 8 & 255) * 587 + (c >> 16 & 255) * 114 }

/// Black or white, whichever reads on `c`.
pub fn on_color(c: u32) -> u32 { if bright(c) > 150_000 { 0 } else { 0xFF_FFFF } }

/// The ink on an accent fill: as Windows has it, white on a light window and black on a dark one, unless the accent is dark.
fn on_accent(accent: u32, ground: u32) -> u32 { if on_color(ground) == 0 || bright(accent) < 90_000 { 0xFF_FFFF } else { 0 } }

/// Whether the control under the pointer is being held down.
pub fn held(over: bool) -> bool { over && unsafe { GetKeyState(VK_LBUTTON as i32) } < 0 }

/// How much of the pixel (`x`, `y`), counted from the corner, a corner of radius `r` covers.
fn cover(x: i32, y: i32, r: f32) -> f32 {
    let (dx, dy) = (r - x as f32 - 0.5, r - y as f32 - 0.5);
    if dx <= 0.0 || dy <= 0.0 { 1.0 } else { (r + 0.5 - dx.hypot(dy)).clamp(0.0, 1.0) }
}

/// A smooth rounded shape, `d` px across its corners. Pixels outside the clip stay as they are.
///
/// # Safety
/// `dc` is a valid memory DC.
pub unsafe fn round(dc: HDC, r: RECT, c: u32, d: i32) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 { return; }
    let rad = d.min(w).min(h).max(0) as f32 / 2.0;
    let n = if style().square() { 0 } else { rad.ceil() as i32 };
    unsafe {
        let brush = CreateSolidBrush(c);
        FillRect(dc, &RECT { left: r.left + n, right: r.right - n, ..r }, brush);
        FillRect(dc, &RECT { right: r.left + n, top: r.top + n, bottom: r.bottom - n, ..r }, brush);
        FillRect(dc, &RECT { left: r.right - n, top: r.top + n, bottom: r.bottom - n, ..r }, brush);
        DeleteObject(brush);
        for (x, y) in (0..n).flat_map(|y| (0..n).map(move |x| (x, y))) {
            let a = cover(x, y, rad);
            if a <= 0.0 { continue; }
            let (far_x, far_y) = (r.right - 1 - x, r.bottom - 1 - y);
            // the middle row or column of an odd shape belongs to both corners
            let mut spots = [(r.left + x, r.top + y), (far_x, r.top + y), (r.left + x, far_y), (far_x, far_y)].to_vec();
            spots.dedup();
            for (px, py) in spots {
                let under = if a >= 1.0 { c } else { GetPixel(dc, px, py) };
                if under != CLR_INVALID { SetPixelV(dc, px, py, mix(under, c, a)); }
            }
        }
    }
}

/// `round` with a border of one pixel.
///
/// # Safety
/// As `round`.
pub unsafe fn framed(dc: HDC, r: RECT, c: u32, edge: u32, d: i32) {
    unsafe {
        round(dc, r, edge, d);
        round(dc, RECT { left: r.left + 1, top: r.top + 1, right: r.right - 1, bottom: r.bottom - 1 }, c, d - 2);
    }
}

/// How a button stands: on the accent or not, how far it is lit under the pointer (0..1), held down, usable.
#[derive(Clone, Copy, Default)]
pub struct Button { pub accent: bool, pub over: f32, pub held: bool, pub off: bool }

/// The fill of a button on `ground` and the colour of its text.
pub fn button_colors(ground: u32, text: u32, accent: u32, b: Button) -> (u32, u32) {
    let light = on_color(ground) == 0;
    if b.off { return (mix(ground, text, 0.04), mix(ground, text, 0.36)); }
    if b.accent {
        let c = mix(accent, ground, if b.held { 0.2 } else { 0.1 * b.over });
        return (c, if b.held { mix(c, on_accent(accent, ground), 0.6) } else { on_accent(accent, ground) });
    }
    let c = if b.held { control_fill(ground, light, true, true) } else { mix(control_fill(ground, light, false, false), control_fill(ground, light, true, false), b.over) };
    (c, if b.held { mix(c, text, 0.78) } else { text })
}

/// A button's shape on `ground`; the colour its text takes. `d` is twice its radius.
///
/// # Safety
/// As `round`.
pub unsafe fn button(dc: HDC, r: RECT, d: i32, (ground, text, accent): (u32, u32, u32), b: Button) -> u32 {
    let (c, ink) = button_colors(ground, text, accent, b);
    unsafe { framed(dc, r, c, mix(c, if b.accent { 0xFF_FFFF } else { text }, 0.08), d) };
    if b.accent && !b.off { super::keep_solid(dc, r, d); }
    ink
}

/// WinUI's CheckBox filling the square `r`: `on` None is empty, Some(false) the dash of "some of them". `over` runs from 0 to 1.
///
/// # Safety
/// As `round`.
pub unsafe fn check(dc: HDC, r: RECT, (ground, text, accent): (u32, u32, u32), on: Option<bool>, over: f32, held: bool, off: bool) {
    let side = r.bottom - r.top;
    let grey = mix(ground, text, 0.16);
    let (body, edge) = match (on.is_some(), off) {
        (true, true) => (grey, grey),
        (true, false) => { let c = mix(accent, ground, if held { 0.2 } else { 0.1 * over }); (c, c) }
        (false, true) => (ground, grey),
        (false, false) => (mix(ground, text, if held { 0.08 } else { 0.05 * over }), mix(ground, text, if held { 0.3 } else { 0.55 })),
    };
    unsafe { framed(dc, r, body, edge, side * 2 / 5) };
    let Some(all) = on else { return };
    super::keep_solid(dc, r, side * 2 / 5);
    unsafe {
        let font = CreateFontW(-(side * 3 / 5).max(10), 0, 0, 0, 700, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, crate::kit::wide(super::icon_face()).as_ptr());
        crate::kit::line(dc, font, if all { "\u{E73E}" } else { "\u{E738}" }, r, if off { mix(body, text, 0.5) } else { on_accent(accent, ground) }, DT_CENTER);
        DeleteObject(font);
    }
}

/// WinUI's ToggleSwitch, 40 x 20 at the right end of `rc`; `at` runs from 0 (off) to 1 (on).
///
/// # Safety
/// As `round`.
pub unsafe fn switch(dc: HDC, rc: RECT, scale: f32, (ground, text, accent): (u32, u32, u32), at: f32, over: bool) {
    let p = |v: f32| (v * scale).round() as i32;
    let (mid, down, at) = ((rc.top + rc.bottom) / 2, held(over), fast_out_slow_in(at));
    let track = RECT { left: rc.right - p(40.0), top: mid - p(10.0), right: rc.right, bottom: mid + p(10.0) };
    let fill = mix(mix(ground, text, if over { 0.05 } else { 0.0 }), mix(accent, ground, if down { 0.2 } else if over { 0.1 } else { 0.0 }), at);
    let (h, wide) = (p(if over { 14.0 } else { 12.0 }), p(if down { 17.0 } else if over { 14.0 } else { 12.0 }));
    let edge = p(if over { 3.0 } else { 4.0 });
    let (from, to) = (track.left + edge, track.right - edge - wide);
    let x = from + ((to - from) as f32 * at).round() as i32;
    unsafe {
        framed(dc, track, fill, mix(mix(ground, text, 0.55), fill, at), p(20.0));
        round(dc, RECT { left: x, top: mid - h / 2, right: x + wide, bottom: mid - h / 2 + h }, mix(mix(ground, text, 0.77), on_accent(accent, ground), at), h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_are_clear_outside_and_full_inside() {
        assert_eq!(cover(0, 0, 8.0), 0.0);
        assert_eq!(cover(7, 7, 8.0), 1.0);
        assert!((0.0..1.0).contains(&cover(2, 2, 8.0)));
        assert_eq!(cover(0, 9, 8.0), 1.0);
    }

    #[test]
    fn a_held_button_is_fainter_than_a_lit_one() {
        let at = |over, held| button_colors(0x202020, 0xFF_FFFF, 0xFFC24C, Button { over, held, ..Button::default() }).0 & 255;
        assert!(at(1.0, true) < at(0.0, false) && at(0.0, false) < at(1.0, false));
    }
}
