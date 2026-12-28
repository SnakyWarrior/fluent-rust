//! What the Windows 11 styles take from Windows itself: its accent colour, its "Transparency effects" switch, and the
//! arithmetic that lets a picture painted on a solid ground lie on acrylic or Mica. Times and shades are WinUI 3's
//! (microsoft/microsoft-ui-xaml, MIT: controls/dev/CommonStyles).
use super::{high_contrast, mix, rgb};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use windows_sys::Win32::{Foundation::{HWND, RECT}, Graphics::Gdi::*};

/// WinUI's ControlFasterAnimationDuration, ControlFastAnimationDuration and ControlNormalAnimationDuration, ms.
pub const FASTER: f32 = 83.0;
pub const FAST: f32 = 167.0;
pub const NORMAL: f32 = 250.0;

/// WinUI's ControlFastOutSlowInKeySpline (0,0,0,1): a quick start that settles slowly.
pub fn fast_out_slow_in(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    3.0 * t.powf(2.0 / 3.0) - 2.0 * t
}

/// Windows' accent as WinUI paints with it: its second lighter shade on dark, its first darker one on light.
pub fn windows_accent(light: bool) -> Option<u32> {
    let c = seen().0[light as usize];
    (c != u32::MAX).then_some(c)
}

/// Settings > Personalization > Colors > Transparency effects.
pub fn transparency() -> bool { seen().1 && !high_contrast() }

/// Windows said that its colours changed: the next look at them reads them again.
pub fn colors_changed() { AT.store(0, Relaxed); }

static AT: AtomicU64 = AtomicU64::new(0);

/// What the user chose for the material.
pub(super) fn chosen() -> super::material::Chosen { seen().2 }

/// Settings > Personalization > Colors > Show accent color on Start and taskbar.
pub(super) fn on_bar() -> bool { seen().3 }

type Seen = ([u32; 2], bool, super::material::Chosen, bool);

/// (accent on dark and on light, transparency, the material's choices, accent on the bar), read from the registry at most once a second.
fn seen() -> Seen {
    use windows_sys::Win32::System::SystemInformation::GetTickCount64;
    static SEEN: std::sync::Mutex<Seen> = std::sync::Mutex::new(([u32::MAX; 2], true, (None, super::material::Accent::Windows), false));
    let now = unsafe { GetTickCount64() };
    let at = AT.load(Relaxed);
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if at == 0 || now.saturating_sub(at) >= 1000 {
        AT.store(now.max(1), Relaxed);
        let accents = crate::reg::values(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Accent");
        let on = |name| crate::reg::get_dword(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", name);
        *seen = (accents.iter().find(|v| v.0 == "AccentPalette").and_then(|v| shades(&v.2)).unwrap_or([u32::MAX; 2]), on("EnableTransparency") != Some(0), super::material::read(), on("ColorPrevalence") == Some(1));
    }
    *seen
}

/// (on dark, on light) of `AccentPalette`: eight RGBA shades from light to dark.
fn shades(palette: &[u8]) -> Option<[u32; 2]> {
    let at = |i: usize| palette.get(i * 4..i * 4 + 3).map(|c| rgb(c[0], c[1], c[2]));
    Some([at(1)?, at(4)?])
}

/// One of the eight shades of Windows' accent, 0 the lightest and 3 the accent itself.
pub fn accent_shade(i: usize) -> Option<u32> {
    let palette = crate::reg::values(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Accent").into_iter().find(|v| v.0 == "AccentPalette")?.2;
    palette.get(i * 4..i * 4 + 3).map(|c| rgb(c[0], c[1], c[2]))
}

/// The ground of a control over `bg`: WinUI's ControlFillColor at rest, under the pointer and held down.
pub fn control_fill(bg: u32, light: bool, over: bool, held: bool) -> u32 {
    let (at_rest, lit, down) = if light { (0.7, 0.5, 0.3) } else { (0.059, 0.082, 0.031) };
    mix(bg, 0x00FF_FFFF, if over && held { down } else if over { lit } else { at_rest })
}

/// Takes the ground colour out of pixels painted on it: what was the bare ground becomes clear, what was drawn keeps its
/// look over any backdrop that is close to the ground. 0x00RRGGBB in, premultiplied 0xAARRGGBB out.
pub fn clear_ground(px: &mut [u32], ground: u32) {
    let g = [(ground >> 16 & 255) as i32, (ground >> 8 & 255) as i32, (ground & 255) as i32]; // COLORREF: blue on top
    let bare = (g[2] << 16 | g[1] << 8 | g[0]) as u32;
    let (mut last, mut out) = (bare, 0);
    for p in px {
        let c = *p & 0x00FF_FFFF;
        if c != last {
            (last, out) = (c, lift(c, g));
        }
        *p = out;
    }
}

/// Copies the part `r` of a picture painted on a solid `ground` to the same place of the window `wdc`, without the ground but
/// for `tint` of 255 of it. False when Windows has no memory for it: nothing was copied.
///
/// # Safety
/// Both are valid DCs.
pub unsafe fn blit_clear(wdc: HDC, dc: HDC, r: RECT, ground: u32, tint: u8) -> bool {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 { return true; }
    unsafe {
        let mem = CreateCompatibleDC(wdc);
        if mem.is_null() { return false; }
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(wdc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        let mut ok = false;
        if !bmp.is_null() && !bits.is_null() {
            let old = SelectObject(mem, bmp);
            BitBlt(mem, 0, 0, w, h, dc, r.left, r.top, SRCCOPY);
            GdiFlush();
            let px = std::slice::from_raw_parts_mut(bits.cast::<u32>(), w as usize * h as usize);
            clear_ground(px, ground);
            super::keep::each(px, r, |p| over_ground(p, ground, 255));
            super::keep::icons(dc, px, r, |p, a| as_solid(p, ground, a));
            if tint > 0 { px.iter_mut().for_each(|p| *p = over_ground(*p, ground, tint)); }
            ok = BitBlt(wdc, r.left, r.top, w, h, mem, 0, 0, SRCCOPY) != 0;
            SelectObject(mem, old);
        }
        if !bmp.is_null() { DeleteObject(bmp); }
        DeleteDC(mem);
        ok
    }
}

/// A pixel of an icon that is `a` solid: what `clear_ground` took for ground is a dark part of the icon.
fn as_solid(p: u32, ground: u32, a: u8) -> u32 {
    let more = (a as u32).saturating_sub(p >> 24);
    let part = |c: u32, s: u32| ((p >> s & 255) + (c & 255) * more / 255).min((p >> 24) + more) << s;
    ((p >> 24) + more) << 24 | part(ground, 16) | part(ground >> 8, 8) | part(ground >> 16, 0)
}

/// A clear pixel laid over `tint` of 255 of the ground.
fn over_ground(p: u32, ground: u32, tint: u8) -> u32 {
    let through = tint as u32 * (255 - (p >> 24)) / 255;
    let part = |c: u32, s: u32| ((p >> s & 255) + (c & 255) * through / 255).min(255) << s;
    ((p >> 24) + through) << 24 | part(ground, 16) | part(ground >> 8, 8) | part(ground >> 16, 0)
}

/// The colour laid over the blur under a window, and how much of it, of 255: the window's own ground with some of Windows'
/// accent in it, enough that it neither drowns in a dark ground nor pales on a light one, and thin enough to see what is behind.
pub fn glass_tint() -> (u32, u8) { glass_over(super::pal().bg) }

/// The same over a ground of its own.
pub(super) fn glass_over(bg: u32) -> (u32, u8) {
    let light = super::style().light();
    let (see, accent) = chosen();
    let bg = if bg == 0 && accent == super::material::Accent::None { rgb(32, 32, 32) } else { bg }; // Windows' Mica is grey, not black
    let tint = super::material::accented().unwrap_or_else(|| windows_accent(light).map_or(bg, |a| mix(bg, a, super::material::share(accent, light))));
    (tint, super::material::alpha(see, light))
}

/// Puts a window of the Windows 11 styles on glass (`strip` -1: all of it, else the top `strip` px and its caption) or takes it off, as Windows'
/// "Transparency effects" say. The tint to paint with while it is on; `caption` is its caption's colour while it is not.
///
/// # Safety
/// `hwnd` is a window of the calling process.
pub unsafe fn mica(hwnd: HWND, strip: i32, caption: Option<u32>) -> Option<u8> {
    use windows_sys::Win32::{Graphics::Dwm::DwmSetWindowAttribute, UI::WindowsAndMessaging::{GetPropW, RemovePropW, SetPropW}};
    let on = super::style().is_win11() && transparency() && super::atmos::current().is_none();
    let ((tint, alpha), prop) = (glass_tint(), MICA.encode_utf16().chain([0]).collect::<Vec<u16>>());
    let want = if on { (strip as isize + 2) << 32 | tint as isize | (alpha as isize) << 24 } else { 0 };
    unsafe {
        if GetPropW(hwnd, prop.as_ptr()) as isize != want {
            let set = |attr: u32, v: u32| DwmSetWindowAttribute(hwnd, attr, (&raw const v).cast(), 4);
            // controls Windows paints leave their dark text clear: a light window that has some gets Mica, only where it is bare
            let mica = on && strip >= 0 && !bare(hwnd) && super::style().light();
            // a frame over the window would hide the blur there, and with "accent colour on title bars" it takes that colour
            if !bare(hwnd) { extend(hwnd, if mica { strip } else { 0 }); }
            set(38, if mica { 2 } else { 1 }); // DWMWA_SYSTEMBACKDROP_TYPE: DWMSBT_MAINWINDOW, DWMSBT_NONE
            super::set_glass(hwnd, tint, (on && !mica).then_some(alpha));
            if on { set(35, 0xFFFF_FFFE); } else if let Some(c) = caption { set(35, c); } // DWMWA_CAPTION_COLOR: none shows the glass
            if on { SetPropW(hwnd, prop.as_ptr(), want as _); } else { RemovePropW(hwnd, prop.as_ptr()); }
        }
    }
    on.then_some(0) // the tint is in the glass already
}

/// Whether the pixels of a window put on glass by `mica` need their alpha: without it Windows adds the backdrop to their colours.
/// Not so for a light one on Windows' Mica, whose inside stays solid.
///
/// # Safety
/// `hwnd` is a window of the calling process.
pub unsafe fn lies_on_glass(hwnd: HWND) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetPropW;
    let set = unsafe { GetPropW(hwnd, MICA.encode_utf16().chain([0]).collect::<Vec<u16>>().as_ptr()) } as isize;
    set != 0 && !(set >> 32 >= 2 && super::style().light() && unsafe { !bare(hwnd) })
}

/// What a control painted by Windows itself, without alpha, fills with on glass to look like `c` over `ground`.
pub fn glass_fill(c: u32, ground: u32) -> u32 {
    let swap = |c: u32| (c & 255) << 16 | c & 0xFF00 | c >> 16 & 255;
    swap(lift(swap(c), [(ground >> 16 & 255) as i32, (ground >> 8 & 255) as i32, (ground & 255) as i32]) & 0xFF_FFFF)
}

/// The frame was set up anew (a new style): the next `mica` sees to it again.
///
/// # Safety
/// `hwnd` is a window of the calling process.
pub unsafe fn mica_again(hwnd: HWND) {
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::RemovePropW(hwnd, MICA.encode_utf16().chain([0]).collect::<Vec<u16>>().as_ptr()) };
}

/// A child control painted by Windows itself, which leaves its pixels clear, stays solid on a window that lies on Mica.
///
/// # Safety
/// `child` is a child window of the calling process.
pub unsafe fn solid_child(child: HWND) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        SetWindowLongW(child, GWL_EXSTYLE, GetWindowLongW(child, GWL_EXSTYLE) | WS_EX_LAYERED as i32);
        SetLayeredWindowAttributes(child, 0, 255, LWA_ALPHA);
    }
}

/// A window without a caption has no frame to extend.
unsafe fn bare(hwnd: HWND) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GWL_STYLE, GetWindowLongW, WS_CAPTION};
    unsafe { GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_CAPTION != WS_CAPTION }
}

const MICA: &str = "winrust_mica";

unsafe fn extend(hwnd: HWND, top: i32) {
    // MARGINS lives in Win32_UI_Controls, which nothing else here needs
    #[repr(C)]
    struct Margins([i32; 4]);
    #[link(name = "dwmapi")]
    unsafe extern "system" { fn DwmExtendFrameIntoClientArea(hwnd: HWND, m: *const Margins) -> i32; }
    let side = top.min(0); // -1 all round: the whole window
    unsafe { DwmExtendFrameIntoClientArea(hwnd, &Margins([side, side, top, side])) };
}

/// Shows the finished picture `dc` of a window whose bare parts have the colour `ground`, on Mica where that is on.
///
/// # Safety
/// `wdc` is a DC of `hwnd`, `dc` a memory DC at least as large as `r`.
pub unsafe fn show_on_mica(hwnd: HWND, wdc: HDC, dc: HDC, r: RECT, ground: u32, caption: Option<u32>) -> bool {
    unsafe {
        let done = mica(hwnd, -1, caption).is_some_and(|tint| blit_clear(wdc, dc, r, ground, tint));
        done || BitBlt(wdc, r.left, r.top, r.right - r.left, r.bottom - r.top, dc, r.left, r.top, SRCCOPY) != 0
    }
}

/// One pixel of `clear_ground`: the least alpha that still reaches the colour from the ground.
fn lift(c: u32, g: [i32; 3]) -> u32 {
    let ch = [(c & 255) as i32, (c >> 8 & 255) as i32, (c >> 16 & 255) as i32];
    let a = ch.iter().zip(g).map(|(&p, g)| {
        let (d, room) = if p >= g { (p - g, 255 - g) } else { (g - p, g) };
        if d == 0 { 0 } else { (d * 255 + room - 1) / room }
    }).max().unwrap_or(0).min(255);
    let pre = |i: usize| (ch[i] - g[i] * (255 - a) / 255).clamp(0, a) as u32;
    (a as u32) << 24 | pre(2) << 16 | pre(1) << 8 | pre(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icons_pixel_keeps_its_own_alpha() {
        // a dark edge, half solid, over a dark ground: half the backdrop shows, not nearly all of it
        let (ground, icon) = (rgb(32, 32, 32), 20u32);
        let c = icon / 2 + 16;
        let mut px = [c << 16 | c << 8 | c];
        clear_ground(&mut px, ground);
        let p = as_solid(px[0], ground, 128);
        assert_eq!(p >> 24, 128);
        assert!((p & 255).abs_diff(icon / 2) <= 1, "{p:08X}");
        assert_eq!(as_solid(0xFF20_3040, ground, 90), 0xFF20_3040);
    }

    #[test]
    fn a_fill_without_alpha_shows_what_it_adds_to_the_ground() {
        assert_eq!(glass_fill(rgb(32, 32, 32), rgb(32, 32, 32)), 0);
        let c = glass_fill(rgb(43, 50, 60), rgb(32, 32, 32));
        assert!(c & 255 < c >> 8 & 255 && c >> 8 & 255 < c >> 16 && c >> 16 <= 40, "{c:06X}");
    }

    #[test]
    fn a_picture_looks_the_same_over_its_own_ground() {
        for ground in [rgb(32, 32, 32), rgb(0, 0, 0), rgb(243, 243, 243), rgb(20, 60, 90)] {
            let bare = (ground & 255) << 16 | (ground & 0xFF00) | (ground >> 16 & 255);
            for c in [0x00FF_FFFF, 0, 0x0060_CDFF, 0x0045_4545, 0x00FF_0000, bare + 1] {
                let mut px = [bare, c];
                clear_ground(&mut px, ground);
                assert_eq!(px[0], 0, "the bare ground is clear");
                let a = px[1] >> 24;
                for s in [0, 8, 16] {
                    let (p, b) = (px[1] >> s & 255, bare >> s & 255);
                    assert!(p <= a, "premultiplied");
                    let shown = (p + b * (255 - a) / 255) as i32;
                    assert!((shown - (c >> s & 255) as i32).abs() <= 2, "{c:06x} on {bare:06x}: {shown}");
                }
            }
        }
    }

    #[test]
    fn a_tint_lies_under_what_was_drawn() {
        let ground = rgb(20, 60, 90);
        assert_eq!(over_ground(0, ground, 255), 0xFF14_3C5A);
        assert_eq!(over_ground(0, ground, 0), 0);
        assert_eq!(over_ground(0xFFAB_CDEF, ground, 200), 0xFFAB_CDEF, "what covers the ground hides the tint");
    }

    #[test]
    fn the_accent_is_the_shade_winui_uses() {
        let palette: Vec<u8> = (0..32).collect();
        assert_eq!(shades(&palette), Some([rgb(4, 5, 6), rgb(16, 17, 18)]));
        assert_eq!(shades(&palette[..10]), None);
    }

    #[test]
    fn the_curve_starts_fast_and_ends_at_one() {
        assert_eq!((fast_out_slow_in(0.0), fast_out_slow_in(1.0)), (0.0, 1.0));
        assert!((fast_out_slow_in(0.125) - 0.5).abs() < 1e-6 && fast_out_slow_in(2.0) == 1.0);
    }
}
