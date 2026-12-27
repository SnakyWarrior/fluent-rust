//! The Windows 11 styles' own parts of the bar: its clock with the bell, and the bar drawn alone to look at a change.

use super::*;

/// The bell's room at the right of the clock, logical px; Windows' notification settings can put the bell away.
pub(crate) fn bell_w() -> i32 { if winrust_common::shell_opts::bell() { 28 } else { 6 } }

/// The focused app's button: a hint of the accent, plain grey in the Windows 11 styles.
pub(super) fn focused_bg() -> u32 {
    if !fluent() { return mix(pal().active, pal().accent, 0.12); }
    if style().light() { mix(pal().bg, rgb(255, 255, 255), 0.7) } else { mix(pal().bg, pal().text, 0.09) }
}

/// The time over the date, both plain and to the right, then the bell; one button, like Windows'.
pub(super) unsafe fn clock(dc: HDC, cell: RECT, mid: i32, (time, date): (&str, &str), f_small: HFONT, f_glyph: HFONT) {
    let at = RECT { right: cell.right - sc(bell_w() + 2), ..cell };
    SelectObject(dc, f_small);
    text(dc, time, RECT { bottom: if date.is_empty() { cell.bottom } else { mid }, ..at }, pal().text, DT_RIGHT);
    text(dc, date, RECT { top: mid, ..at }, pal().text, DT_RIGHT);
    if !winrust_common::shell_opts::bell() { return; }
    SelectObject(dc, symbol_font(status_sc(16), f_glyph));
    let bell = if crate::quiet::on() { "\u{F285}" } else { "\u{EA8F}" }; // the sleeping one under "Do not disturb"
    text(dc, bell, RECT { left: cell.right - sc(bell_w()), ..cell }, pal().text, DT_CENTER);
}

/// The search box, `t` (0..1) of the way from rest to under the pointer and `p` to held down; returns where it is in the bar's cell `rc`.
pub(crate) unsafe fn search_pill(dc: HDC, rc: RECT, t: f32, p: f32) -> RECT {
    let rc = RECT { top: rc.top + sc(4), bottom: rc.bottom - sc(4), ..rc };
    let base = if style().light() { mix(pal().bg, rgb(255, 255, 255), 0.7 + 0.3 * t - 0.4 * p) } else { mix(pal().bg, pal().text, 0.05 + 0.04 * t - 0.055 * p) };
    let d = rc.bottom - rc.top;
    fill(dc, rc, mix(pal().bg, pal().text, 0.12), d);
    fill(dc, RECT { left: rc.left + 1, top: rc.top + 1, right: rc.right - 1, bottom: rc.bottom - 1 }, base, d - 2);
    rc
}

/// `topbar --preview bar`: the bar as a picture over the taskbar. It opens nothing, hides nothing and hooks nothing.
/// `bar-hover`: with the highlight going from button to button by itself.
pub(crate) unsafe fn preview_bar(hover: bool) {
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
    load_pins();
    refresh_buttons();
    quick::refresh();
    let ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED;
    let hwnd = CreateWindowExW(ex, class.as_ptr(), null(), WS_POPUP, barmon::left(), barmon::top() + barmon::height() - 3 * bar_h(), barmon::width(), bar_h(), null_mut(), null_mut(), hi, null());
    if bar_alpha() == 255 { SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA); }
    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    SetTimer(hwnd, 1, 100, None);
    if hover { SetTimer(hwnd, 2, 400, None); }
}
