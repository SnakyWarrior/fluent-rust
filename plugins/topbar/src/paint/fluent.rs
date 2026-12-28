//! The Windows 11 styles' own parts of the bar: its clock with the bell, and the bar drawn alone to look at a change.

use super::*;

/// The bell's room at the right of the clock, logical px; Windows' notification settings can put the bell away.
pub(crate) fn bell_w() -> i32 { if winrust_common::shell_opts::bell() { 32 } else { 6 } }

const LINE: i32 = 16; // from the time to the date

/// The focused app's button: a hint of the accent, plain grey in the Windows 11 styles.
pub(super) fn focused_bg() -> u32 {
    if !fluent() { return mix(pal().active, pal().accent, 0.12); }
    if style().light() { mix(pal().bg, rgb(255, 255, 255), 0.7) } else { mix(pal().bg, pal().text, 0.058) }
}

/// The time over the date, both plain and to the right, then the bell; one button, like Windows'.
pub(super) unsafe fn clock(dc: HDC, cell: RECT, mid: i32, (time, date): (&str, &str), f_small: HFONT, f_glyph: HFONT) {
    let at = RECT { right: cell.right - sc(bell_w() + 2), ..cell };
    SelectObject(dc, f_small);
    text(dc, time, if date.is_empty() { at } else { RECT { top: mid - sc(LINE), bottom: mid, ..at } }, pal().text, DT_RIGHT);
    text(dc, date, RECT { top: mid, bottom: mid + sc(LINE), ..at }, pal().text, DT_RIGHT);
    if !winrust_common::shell_opts::bell() { return; }
    SelectObject(dc, symbol_font(status_sc(16), f_glyph));
    let (bell, ink) = bell_sign(crate::quiet::on(), crate::notif::waiting());
    text(dc, bell, RECT { left: cell.right - sc(28), ..cell }, if ink { pal().accent } else { pal().text }, DT_CENTER);
}

/// The bell, and whether it is in the accent: filled and asleep under "Do not disturb" (Rusty Windows' sign), filled while something new waits.
fn bell_sign(quiet: bool, waiting: bool) -> (&'static str, bool) {
    match (quiet, waiting) {
        (true, _) => ("\u{F2A8}", false),
        (_, true) => ("\u{F2A5}", true),
        _ => ("\u{F2A3}", false),
    }
}

/// The PC's battery as Windows 11 has it: a white outline, green inside while it is plugged in, and a thin bolt over it. Place, sizes and
/// the bolt's corners are Rusty Windows' (MIT, docs/licenses/rusty-windows.txt). `ground` is what it stands on.
pub(crate) unsafe fn thin_battery(dc: HDC, cx: i32, mid: i32, k: f32, (pct, ac, col, ground): (i32, bool, u32, u32)) {
    let p = |v: f32| (v * k).round() as i32;
    let (x, y, w, h) = (cx - p(10.0), mid - p(5.5), p(18.0), p(11.0));
    let (ink, one) = (if ac { pal().text } else { col }, p(1.0).max(1));
    let body = RECT { left: x, top: y, right: x + w, bottom: y + h };
    let within = |by: i32| RECT { left: body.left + by, top: body.top + by, right: body.right - by, bottom: body.bottom - by };
    fill(dc, body, ink, p(5.0));
    fill(dc, within(one), ground, p(3.0));
    fill(dc, RECT { left: body.right + one / 2, top: y + p(3.5), right: body.right + p(2.0), bottom: body.bottom - p(3.5) }, ink, one);
    let inside = within(2 * one);
    let full = inside.right - inside.left;
    let green = if style().light() { rgb(0x0F, 0x7B, 0x0F) } else { rgb(0x8B, 0xD4, 0x8A) };
    fill(dc, RECT { right: inside.left + (full * pct.clamp(0, 100) + 50) / 100, ..inside }, if ac { green } else { ink }, p(2.0));
    if ac { thin_bolt(dc, x as f32 + 9.0 * k, y as f32 + 1.5 * k, k, ground); }
}

/// The charging bolt round (`cx`, `cy`), with an edge of the ground's colour.
unsafe fn thin_bolt(dc: HDC, cx: f32, cy: f32, k: f32, ground: u32) {
    use windows_sys::Win32::Graphics::GdiPlus::*;
    let at = [(1.2, -4.8), (-2.4, 0.6), (-0.2, 0.6), (-1.2, 4.8), (2.4, -0.6), (0.2, -0.6)].map(|(x, y): (f32, f32)| PointF { X: cx + x * k, Y: cy + y * k });
    let argb = |c: u32| 0xFF00_0000 | (c & 255) << 16 | (c & 0xFF00) | (c >> 16 & 255);
    let (mut g, mut pen, mut brush): (*mut GpGraphics, *mut GpPen, *mut GpSolidFill) = (null_mut(), null_mut(), null_mut());
    if GdipCreateFromHDC(dc, &mut g) != 0 || g.is_null() { return; }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipCreatePen1(argb(ground), 2.5 * k, UnitPixel, &mut pen);
    GdipCreateSolidFill(argb(pal().text), &mut brush);
    GdipDrawPolygon(g, pen, at.as_ptr(), at.len() as i32);
    GdipFillPolygon(g, brush.cast(), at.as_ptr(), at.len() as i32, FillModeAlternate);
    GdipDeletePen(pen);
    GdipDeleteBrush(brush.cast());
    GdipDeleteGraphics(g);
}

/// The search box, `t` (0..1) of the way from rest to under the pointer and `p` to held down; returns where it is in the bar's cell `rc`.
pub(crate) unsafe fn search_pill(dc: HDC, rc: RECT, t: f32, p: f32) -> RECT {
    let rc = RECT { top: rc.top + sc(4), bottom: rc.bottom - sc(4), ..rc };
    let base = if style().light() { mix(pal().bg, rgb(255, 255, 255), 0.7 + 0.3 * t - 0.4 * p) } else { mix(pal().bg, pal().text, 0.143 + 0.045 * t - 0.055 * p) };
    let d = rc.bottom - rc.top;
    fill(dc, rc, mix(pal().bg, pal().text, if style().light() { 0.12 } else { 0.188 }), d);
    fill(dc, RECT { left: rc.left + 1, top: rc.top + 1, right: rc.right - 1, bottom: rc.bottom - 1 }, base, d - 2);
    rc
}

/// `topbar --preview bar`: the bar as a picture over the taskbar. It opens nothing, hides nothing and hooks nothing.
/// `bar-hover`: with the highlight going from button to button by itself. `bar-full`: with a language and a battery that charges.
pub(crate) unsafe fn preview_bar(hover: bool, full: bool) {
    unsafe extern "system" fn picture(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_PAINT => unsafe { paint(hwnd) },
            WM_TIMER => unsafe {
                if wp == 1 { refresh_buttons(); }
                if wp == 2 {
                    let all = [0, SEARCH, 1, 2, TAPP, WIFI_I, CLOCK, NONE];
                    HOT.set(all[(all.iter().position(|&k| k == HOT.get()).unwrap_or(0) + 1) % all.len()]);
                }
                InvalidateRect(hwnd, null(), 0);
            },
            _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
        }
        0
    }
    let class = wide("topbar_picture");
    let hi = GetModuleHandleW(null());
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(picture), hInstance: hi, lpszClassName: class.as_ptr(), ..zeroed() });
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); // as the bar: without it the pins get the shortcut's arrow
    load_pins();
    refresh_buttons();
    quick::refresh();
    if full { crate::lang::preview_label(); BAT.set((80, true)); }
    let ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED;
    let hwnd = CreateWindowExW(ex, class.as_ptr(), null(), WS_POPUP, barmon::left(), barmon::top() + barmon::height() - 3 * bar_h(), barmon::width(), bar_h(), null_mut(), null_mut(), hi, null());
    if bar_alpha() == 255 { SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA); }
    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    SetTimer(hwnd, 1, 100, None);
    if hover { SetTimer(hwnd, 2, 400, None); }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_bell_sleeps_under_do_not_disturb_and_fills_while_something_waits() {
        assert_eq!(super::bell_sign(false, false), ("\u{F2A3}", false));
        assert_eq!(super::bell_sign(false, true), ("\u{F2A5}", true));
        assert_eq!(super::bell_sign(true, true), super::bell_sign(true, false));
    }
}
