//! What the windows of the Windows 11 styles stand on: a blur of what is behind, thinly tinted with the ground and Windows'
//! accent. It goes on and off with Windows' own "Transparency effects". Painters keep drawing on a solid ground; it is taken
//! out on the way to the screen.
use super::*;
use winrust_common::{shell_opts, style::{glass_tint, material, high_contrast, transparency, windows_accent}};

const PROP: &str = "winrust_material";

pub(crate) fn on() -> bool { fluent() && (transparency() || accented().is_some()) }

/// "Show accent color on Start and taskbar": Windows' first darker shade of it. Windows has the choice on dark only.
/// An amount of accent chosen for the material goes before it: then the bar and Start are like every other window.
fn accented() -> Option<u32> {
    (material::accent() == material::Accent::Windows && shell_opts::accent_on_bar() && !style().light() && !high_contrast()).then(|| windows_accent(true)).flatten()
}

/// The colour under everything and how much of it covers the blur; all of it without "Transparency effects".
fn ground_tint() -> (u32, u8) {
    let (tint, alpha) = glass_tint();
    match accented() {
        Some(a) => (a, if transparency() { alpha } else { 0xFF }),
        None => (tint, alpha),
    }
}

/// Whether the bar stands on the material: its opacity is then how much the tint covers. At 0 % only its icons and texts are left.
pub(crate) fn bar_on(opacity: u8) -> bool { on() && opacity > 0 }

/// Puts `hwnd` on its material or takes it off; does nothing while that has not changed.
unsafe fn sync(hwnd: HWND, opacity: u8) {
    let (tint, alpha) = ground_tint();
    let alpha = thinned(alpha, opacity);
    let want = if on() { (tint as usize | (alpha as usize) << 24) + 1 } else { 0 };
    let prop = wide(PROP);
    let have = GetPropW(hwnd, prop.as_ptr()) as usize;
    if want == have { return; }
    i18n::style::set_glass(hwnd, tint, on().then_some(alpha));
    if hwnd == settings::window() {
        // the only one with a caption, which stands on the same
        use windows_sys::Win32::{Graphics::Dwm::DwmExtendFrameIntoClientArea, UI::Controls::MARGINS};
        let edge = if on() { -1 } else { 0 };
        DwmExtendFrameIntoClientArea(hwnd, &MARGINS { cxLeftWidth: edge, cxRightWidth: edge, cyTopHeight: edge, cyBottomHeight: edge });
    }
    if want == 0 { RemovePropW(hwnd, prop.as_ptr()); } else { SetPropW(hwnd, prop.as_ptr(), want as _); }
}

fn thinned(alpha: u8, opacity: u8) -> u8 { (alpha as u32 * opacity.min(100) as u32 / 100).max(1) as u8 }

/// Takes the material off a window that shows its own transparency.
pub(crate) unsafe fn off(hwnd: HWND) {
    if RemovePropW(hwnd, wide(PROP).as_ptr()).is_null() { return; }
    i18n::style::set_glass(hwnd, 0, None);
}

/// Something else took the window's glass away: the next frame sees to it again.
pub(crate) unsafe fn forget(hwnd: HWND) { RemovePropW(hwnd, wide(PROP).as_ptr()); }

/// Puts the part `r` of the frame in `dc` on screen, on the window's material.
pub(crate) unsafe fn show(hwnd: HWND, wdc: HDC, dc: HDC, r: RECT) -> bool { show_bar(hwnd, wdc, dc, r, 100) }

/// The same for a bar, whose tint is as strong as the user chose.
pub(crate) unsafe fn show_bar(hwnd: HWND, wdc: HDC, dc: HDC, r: RECT, opacity: u8) -> bool {
    sync(hwnd, opacity);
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
    if by_windows {
        // taking away a region that is not there still shows the window black for a frame
        let mut b: RECT = zeroed();
        if GetWindowRgnBox(hwnd, &mut b) != 0 { SetWindowRgn(hwnd, null_mut(), 1); }
        return;
    }
    SetWindowRgn(hwnd, CreateRoundRectRgn(0, 0, w + 1, h + 1, d, d), 1);
}

/// The ground of a popup with its edge; Windows draws the edge of those it rounds.
pub(crate) unsafe fn ground(dc: HDC, r: RECT, edge: u32, d: i32) {
    if fluent() { return fill(dc, r, pal().bg, 0); }
    fill(dc, r, edge, d);
    fill(dc, RECT { left: r.left + 1, top: r.top + 1, right: r.right - 1, bottom: r.bottom - 1 }, pal().bg, d);
}

/// A highlight of Windows 11's notification area: the plate with a hairline a touch lighter than itself round it.
pub(crate) unsafe fn plate(dc: HDC, r: RECT, c: u32, rad: i32) {
    fill(dc, r, mix(c, pal().text, 0.05), rad);
    fill(dc, RECT { left: r.left + 1, top: r.top + 1, right: r.right - 1, bottom: r.bottom - 1 }, c, rad - 2);
}

/// Whether what is under the pointer (`over`) is being held down.
pub(crate) fn held(over: bool) -> bool {
    over && fluent() && unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState(1) } < 0
}

#[cfg(test)]
#[test]
fn a_lower_opacity_lets_more_through_and_never_loses_the_blur() {
    assert_eq!(thinned(0xAE, 100), 0xAE);
    assert!([85, 70, 55, 40].windows(2).all(|p| thinned(0xAE, p[0]) > thinned(0xAE, p[1])));
    assert_eq!(thinned(0xAE, 0), 1);
}
