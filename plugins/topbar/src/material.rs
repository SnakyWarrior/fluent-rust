//! What the windows of the Windows 11 styles stand on: acrylic, and Mica under the settings window. It goes on and off with
//! Windows' own "Transparency effects". Painters keep drawing on a solid ground; it is taken out on the way to the screen.
use super::*;
use winrust_common::style::{custom_colors, transparency};

/// How much of the ground's colour lies over the blur, of 255.
const TINT: u8 = 0xC4;
const PROP: &str = "winrust_material";

pub(crate) fn on() -> bool { fluent() && transparency() }

/// Mica takes its colour from the wallpaper: a background the user picked needs acrylic, which can be tinted.
pub(crate) fn mica(hwnd: HWND) -> bool {
    hwnd == settings::window() && !custom_colors().is_some_and(|c| c[0] != u32::MAX)
}

/// Puts `hwnd` on its material or takes it off; does nothing while that has not changed.
unsafe fn sync(hwnd: HWND) {
    let mica = mica(hwnd);
    let want = if !on() { 0 } else if mica { 1 } else { pal().bg as usize + 2 };
    let prop = wide(PROP);
    let have = GetPropW(hwnd, prop.as_ptr()) as usize;
    if want == have { return; }
    if want > 1 || have > 1 { i18n::style::set_glass(hwnd, pal().bg, (want > 1).then_some(TINT)); }
    if mica || have == 1 {
        use windows_sys::Win32::{Graphics::Dwm::DwmExtendFrameIntoClientArea, UI::Controls::MARGINS};
        let edge = if want == 1 { -1 } else { 0 };
        DwmExtendFrameIntoClientArea(hwnd, &MARGINS { cxLeftWidth: edge, cxRightWidth: edge, cyTopHeight: edge, cyBottomHeight: edge });
        let kind = if want == 1 { 2i32 } else { 1 }; // DWMSBT_MAINWINDOW, DWMSBT_NONE
        DwmSetWindowAttribute(hwnd, 38, (&raw const kind).cast(), 4); // DWMWA_SYSTEMBACKDROP_TYPE
    }
    if want == 0 { RemovePropW(hwnd, prop.as_ptr()); } else { SetPropW(hwnd, prop.as_ptr(), want as _); }
}

/// Something else took the window's glass away: the next frame sees to it again.
pub(crate) unsafe fn forget(hwnd: HWND) { RemovePropW(hwnd, wide(PROP).as_ptr()); }

/// Puts the part `r` of the frame in `dc` on screen, on the window's material.
pub(crate) unsafe fn show(hwnd: HWND, wdc: HDC, dc: HDC, r: RECT) -> bool {
    sync(hwnd);
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 { return true; }
    let plain = || BitBlt(wdc, r.left, r.top, w, h, dc, r.left, r.top, SRCCOPY) != 0;
    if !on() { return plain(); }
    i18n::style::blit_clear(wdc, dc, r, pal().bg, 0) || plain()
}

/// A popup's rounded corners, `d` their diameter in pixels. In the Windows 11 styles Windows rounds the window itself, with
/// its own edge and shadow; a region has neither.
pub(crate) unsafe fn round(hwnd: HWND, w: i32, h: i32, d: i32) {
    let corner = if !fluent() || i18n::style::style().square() { 1i32 } else if d <= sc(8) { 3 } else { 2 }; // square, small, round
    let by_windows = DwmSetWindowAttribute(hwnd, 33, (&raw const corner).cast(), 4) == 0 && corner != 1;
    SetWindowRgn(hwnd, if by_windows { null_mut() } else { CreateRoundRectRgn(0, 0, w + 1, h + 1, d, d) }, 1);
}

/// The ground of a popup with its edge; Windows draws the edge of those it rounds.
pub(crate) unsafe fn ground(dc: HDC, r: RECT, edge: u32, d: i32) {
    if fluent() { return fill(dc, r, pal().bg, 0); }
    fill(dc, r, edge, d);
    fill(dc, RECT { left: r.left + 1, top: r.top + 1, right: r.right - 1, bottom: r.bottom - 1 }, pal().bg, d);
}

/// Whether what is under the pointer (`over`) is being held down.
pub(crate) fn held(over: bool) -> bool {
    over && fluent() && unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState(1) } < 0
}
