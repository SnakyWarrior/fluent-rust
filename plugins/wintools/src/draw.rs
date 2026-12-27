//! Hand-painted surfaces (the notification card and centre, notepad's tab strip and status bar): GDI through a back buffer.
use crate::gui::*;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW};
use winrust_common::style::pal;

/// On Windows 10 and 11; Segoe Fluent Icons has the same code points.
pub const ICONS: &str = "Segoe MDL2 Assets";

pub struct Font(pub HFONT);

impl Font {
    pub fn new(face: &str, pt: i32, weight: i32) -> Self {
        let height = -px(pt) * 4 / 3;
        Font(unsafe { CreateFontW(height, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, w(face).as_ptr()) })
    }
}

impl Drop for Font {
    fn drop(&mut self) {
        unsafe { DeleteObject(self.0) };
    }
}

pub fn fill(dc: HDC, r: &RECT, colour: u32) {
    unsafe {
        let b = CreateSolidBrush(colour);
        FillRect(dc, r, b);
        DeleteObject(b);
    }
}

/// A rounded rectangle; `radius` is the corner's diameter, as RoundRect takes it.
pub fn round(dc: HDC, r: &RECT, radius: i32, back: u32, border: Option<u32>) {
    use winrust_common::style::{style, winui};
    if style().is_win11() {
        // WinUI's corners are 4 px; what is round all over stays so
        let d = if radius + 1 >= (r.right - r.left).min(r.bottom - r.top) { radius } else { radius.min(px(8)) };
        return unsafe { if let Some(edge) = border { winui::framed(dc, *r, back, edge, d) } else { winui::round(dc, *r, back, d) } };
    }
    unsafe {
        let (pen, brush) = (CreatePen(PS_SOLID, 1, border.unwrap_or(back)), CreateSolidBrush(back));
        let (op, ob) = (SelectObject(dc, pen), SelectObject(dc, brush));
        RoundRect(dc, r.left, r.top, r.right, r.bottom, radius, radius);
        SelectObject(dc, op);
        SelectObject(dc, ob);
        DeleteObject(pen);
        DeleteObject(brush);
    }
}

pub fn text(dc: HDC, s: &str, r: RECT, colour: u32, f: &Font, format: u32) {
    unsafe {
        let old = SelectObject(dc, f.0);
        SetBkMode(dc, TRANSPARENT as i32);
        winrust_common::dwrite::draw_text(dc, s, r, colour, format | DT_NOPREFIX);
        SelectObject(dc, old);
    }
}

/// The height `s` takes when wrapped to `width`.
pub fn height(dc: HDC, s: &str, width: i32, f: &Font, format: u32) -> i32 {
    unsafe {
        let old = SelectObject(dc, f.0);
        let (_, h) = winrust_common::dwrite::measure_text(dc, s, width, format | DT_NOPREFIX);
        SelectObject(dc, old);
        h
    }
}

pub fn width(dc: HDC, s: &str, f: &Font) -> i32 {
    unsafe {
        let old = SelectObject(dc, f.0);
        let (w, _) = winrust_common::dwrite::measure_text(dc, s, 0, DT_SINGLELINE | DT_NOPREFIX);
        SelectObject(dc, old);
        w
    }
}

/// One icon-font glyph centred in `r`.
pub fn glyph(dc: HDC, g: &str, r: RECT, colour: u32, pt: i32) {
    text(dc, g, r, colour, &Font::new(ICONS, pt, 400), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
}

/// This tool's icon at `size` pixels.
pub fn icon(dc: HDC, x: i32, y: i32, size: i32) {
    let id = ICON.load(std::sync::atomic::Ordering::Relaxed);
    unsafe {
        let i = LoadImageW(GetModuleHandleW(null()), id as *const u16, IMAGE_ICON, size, size, 0);
        if !i.is_null() {
            DrawIconEx(dc, x, y, i as HICON, size, size, 0, null_mut(), DI_NORMAL);
            DestroyIcon(i as HICON);
        }
    }
}

/// Black or white, whichever reads on `c`.
pub fn on(c: u32) -> u32 {
    let (r, g, b) = (c & 255, (c >> 8) & 255, (c >> 16) & 255);
    if r * 299 + g * 587 + b * 114 > 150_000 { 0 } else { 0xFF_FFFF }
}

/// A raised surface: a card on the window background.
pub fn card() -> u32 {
    let p = pal();
    crate::anim::mix(p.bg, p.text, 0.06)
}

/// WM_PAINT of a whole window through a back buffer; `f` draws in client coordinates.
pub fn paint(h: HWND, f: impl FnOnce(HDC, RECT)) {
    paint_strip(h, 0, f);
}

/// `paint` for a window whose top `strip` px are Notepad's tab strip.
pub fn paint_strip(h: HWND, strip: i32, f: impl FnOnce(HDC, RECT)) {
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(h, &mut ps);
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(h, &mut r);
        buffered_to(dc, r, f, |mem| {
            let top = if strip > 0 && crate::theme::show_strip(h, dc, mem, RECT { bottom: strip, ..r }) { strip } else { 0 };
            BitBlt(dc, 0, top, r.right, r.bottom - top, mem, 0, top, SRCCOPY);
        });
        EndPaint(h, &ps);
    }
}

/// `paint` for a window without a title that lies on the panels' glass; its bare parts have the colour of the style's ground.
pub fn paint_glass(h: HWND, f: impl FnOnce(HDC, RECT)) {
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(h, &mut ps);
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(h, &mut r);
        buffered_to(dc, r, f, |mem| _ = winrust_common::style::show_on_mica(h, dc, mem, r, pal().bg, None));
        EndPaint(h, &ps);
    }
}

/// Draws `r` of `dc` off screen first, so nothing flickers.
pub fn buffered(dc: HDC, r: RECT, f: impl FnOnce(HDC, RECT)) {
    buffered_to(dc, r, f, |mem| unsafe { _ = BitBlt(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, mem, r.left, r.top, SRCCOPY) });
}

/// `buffered`, where `show` puts the finished picture on screen.
pub fn buffered_to(dc: HDC, r: RECT, f: impl FnOnce(HDC, RECT), show: impl FnOnce(HDC)) {
    let (cx, cy) = (r.right - r.left, r.bottom - r.top);
    if cx <= 0 || cy <= 0 {
        return;
    }
    unsafe {
        let mem = CreateCompatibleDC(dc);
        let bmp = CreateCompatibleBitmap(dc, cx, cy);
        let old = SelectObject(mem, bmp);
        SetViewportOrgEx(mem, -r.left, -r.top, null_mut());
        f(mem, r);
        show(mem);
        SelectObject(mem, old);
        DeleteObject(bmp);
        DeleteDC(mem);
    }
}

pub fn point(lp: LPARAM) -> (i32, i32) {
    ((lp & 0xffff) as i16 as i32, ((lp >> 16) & 0xffff) as i16 as i32)
}

pub fn inside(r: &RECT, (x, y): (i32, i32)) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

/// Asks for WM_MOUSELEAVE once the pointer leaves `h`.
pub fn track_leave(h: HWND) {
    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
    unsafe { TrackMouseEvent(&mut t) };
}

pub fn hand() {
    unsafe { SetCursor(LoadCursorW(null_mut(), IDC_HAND)) };
}
