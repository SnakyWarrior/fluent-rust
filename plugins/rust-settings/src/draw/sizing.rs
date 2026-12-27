//! While the window is being sized: pictures are not made for every size on the way, only for the last one.

use super::*;
use std::cell::Cell;

/// It goes off when the size has stood still.
pub(crate) const TIMER: usize = 10;
const REST_MS: u32 = 160;

thread_local! { static NOW: Cell<bool> = const { Cell::new(false) }; }

pub(super) fn now() -> bool { NOW.get() }

/// The messages of a window that is moved or sized: nothing the rows show changes with them.
pub(crate) fn is(msg: u32) -> bool {
    matches!(msg, WM_SIZE | WM_SIZING | WM_MOVE | WM_MOVING | WM_WINDOWPOSCHANGING | WM_WINDOWPOSCHANGED | WM_ENTERSIZEMOVE | WM_EXITSIZEMOVE)
}

pub(crate) unsafe fn message(hwnd: HWND, msg: u32, wp: WPARAM) {
    unsafe {
        match msg {
            WM_SIZE if wp as u32 != SIZE_MINIMIZED => {
                NOW.set(true);
                SetTimer(hwnd, TIMER, REST_MS, None);
            }
            WM_TIMER if wp == TIMER => {
                KillTimer(hwnd, TIMER);
                NOW.set(false);
                InvalidateRect(hwnd, null(), 0);
            }
            _ => {}
        }
    }
}

/// The picture made for another size, until there is one for this.
pub(super) unsafe fn stretch(dc: HDC, r: RECT, d: i32, bmp: HBITMAP) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    unsafe {
        let mut info: BITMAP = std::mem::zeroed();
        GetObjectW(bmp as _, size_of::<BITMAP>() as i32, &mut info as *mut _ as _);
        let (src, mem, to) = (CreateCompatibleDC(dc), CreateCompatibleDC(dc), CreateCompatibleBitmap(dc, w, h));
        let old = (SelectObject(src, bmp as _), SelectObject(mem, to as _));
        let (x, y, cw, ch) = winrust_common::live_wallpaper::fill_crop(info.bmWidth, info.bmHeight, w, h);
        SetStretchBltMode(mem, HALFTONE);
        StretchBlt(mem, 0, 0, w, h, src, x, y, cw, ch, SRCCOPY);
        SelectObject(src, old.0);
        SelectObject(mem, old.1);
        DeleteDC(src);
        DeleteDC(mem);
        paste(dc, r, d, to);
        cache::free_bitmap(to);
    }
}

/// `bmp`, made for `r`, in it with corners of diameter `d`.
pub(super) unsafe fn paste(dc: HDC, r: RECT, d: i32, bmp: HBITMAP) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    unsafe {
        let mut clip = RECT::default();
        GetClipBox(dc, &mut clip); // a picture half under the title stays only as far as it shows
        if clip.top <= r.top && clip.bottom >= r.bottom { winrust_common::style::keep_opaque(r, d) } else { winrust_common::style::keep_opaque(RECT { top: r.top.max(clip.top), bottom: r.bottom.min(clip.bottom), ..r }, 0) }
        if d > 0 && glass::picture_on(dc, r, bmp, d) { return; }
        let mem = CreateCompatibleDC(dc);
        let old = SelectObject(mem, bmp);
        let saved = SaveDC(dc);
        let rgn = CreateRoundRectRgn(r.left, r.top, r.right + 1, r.bottom + 1, d, d);
        ExtSelectClipRgn(dc, rgn, RGN_AND);
        BitBlt(dc, r.left, r.top, w, h, mem, 0, 0, SRCCOPY);
        RestoreDC(dc, saved);
        DeleteObject(rgn as _);
        SelectObject(mem, old);
        DeleteDC(mem);
    }
}
