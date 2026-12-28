//! The picture Windows keeps of a track (the cover of its album) or a film, asked for on a worker.
use super::state::SCREEN_HWND;
use crate::gui::*;
use std::{cell::Cell, path::Path, sync::atomic::{AtomicU32, Ordering::Relaxed}};
use windows::{Win32::{Foundation::SIZE, System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize}, UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_THUMBNAILONLY}}, core::HSTRING};
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::style::keep_opaque;

/// wparam: which question it answers, lparam: the picture (HBITMAP).
pub(super) const WM_ART: u32 = WM_APP + 7;
static ASKED: AtomicU32 = AtomicU32::new(0);

thread_local!(static ART: Cell<isize> = const { Cell::new(0) });

fn set(bmp: isize) {
    let old = ART.replace(bmp);
    if old != 0 { unsafe { DeleteObject(old as HGDIOBJ) }; }
}

/// Another file is open: its picture comes with `WM_ART`.
pub(super) fn ask(h: HWND, path: &Path) {
    set(0);
    let (n, h, path) = (ASKED.fetch_add(1, Relaxed) + 1, h as isize, HSTRING::from(path));
    std::thread::spawn(move || unsafe {
        let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let made = SHCreateItemFromParsingName::<_, _, IShellItemImageFactory>(&path, None).and_then(|f| f.GetImage(SIZE { cx: 720, cy: 720 }, SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK));
        if let Ok(b) = made {
            if ASKED.load(Relaxed) != n || PostMessageW(h as HWND, WM_ART, n as usize, b.0 as isize) == 0 { DeleteObject(b.0); }
        }
        if com { CoUninitialize(); }
    });
}

pub(super) fn came(h: HWND, n: usize, bmp: isize) {
    if n as u32 != ASKED.load(Relaxed) { unsafe { DeleteObject(bmp as HGDIOBJ) }; return; }
    set(bmp);
    unsafe { InvalidateRect(h, std::ptr::null(), 0) };
}

/// Fills the square `r` with the middle of the picture, its corners of diameter `d`. False: there is none.
pub(super) fn draw(dc: HDC, r: RECT, d: i32) -> bool {
    let bmp = ART.get();
    if bmp == 0 || SCREEN_HWND.get() == 0 { return false; }
    unsafe {
        let mut b: BITMAP = std::mem::zeroed();
        if GetObjectW(bmp as HGDIOBJ, size_of::<BITMAP>() as i32, (&raw mut b).cast()) == 0 { return false; }
        let side = b.bmWidth.min(b.bmHeight.abs());
        let from = CreateCompatibleDC(dc);
        let old = SelectObject(from, bmp as HGDIOBJ);
        SaveDC(dc);
        let round = CreateRoundRectRgn(r.left, r.top, r.right + 1, r.bottom + 1, d, d);
        ExtSelectClipRgn(dc, round, RGN_AND);
        DeleteObject(round);
        SetStretchBltMode(dc, HALFTONE as _);
        SetBrushOrgEx(dc, 0, 0, std::ptr::null_mut());
        StretchBlt(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, from, (b.bmWidth - side) / 2, (b.bmHeight.abs() - side) / 2, side, side, SRCCOPY);
        RestoreDC(dc, -1);
        SelectObject(from, old);
        DeleteDC(from);
    }
    keep_opaque(r, d);
    true
}
