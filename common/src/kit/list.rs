//! Windows 11's rows for a report list view: a real SysListView32 (keyboard, type-ahead, screen readers), painted by us.
//! Tall rows with a rounded light under the pointer, the accent mark beside the chosen one, no lines between the columns.
use super::{RING, buffered, dip, fill, line, scale};
use crate::style::{mix, pal, winui};
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Controls::*, Input::KeyboardAndMouse::*, Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass}, WindowsAndMessaging::*},
};

const ID: usize = 0x4B19;
const WM_MOUSELEAVE: u32 = 0x02A3;
const ROW: i32 = 32;

/// Gives the list `h` the look, on `ground`; called again it takes the new colours. For a report view without icons or check boxes.
pub fn dress_list(h: HWND, ground: u32) {
    unsafe {
        for (msg, c) in [(LVM_SETBKCOLOR, ground), (LVM_SETTEXTBKCOLOR, ground), (LVM_SETTEXTCOLOR, pal().text)] { SendMessageW(h, msg, 0, c as isize); }
        // a report row is as tall as the small images, there is no other way to say it
        let tall = ImageList_Create(1, dip(scale(h), ROW), ILC_COLOR32, 0, 1);
        let old = SendMessageW(h, LVM_SETIMAGELIST, LVSIL_SMALL as usize, tall) as HIMAGELIST;
        if old != 0 { ImageList_Destroy(old); }
        let edge = GetWindowLongW(h, GWL_EXSTYLE);
        SetWindowLongW(h, GWL_EXSTYLE, edge & !(WS_EX_CLIENTEDGE as i32));
        SetWindowSubclass(h, Some(proc), ID, usize::MAX);
        SetWindowPos(h, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        InvalidateRect(h, std::ptr::null(), 0);
    }
}

/// The row under the pointer is kept as the subclass's data; usize::MAX: none.
unsafe fn hover(h: HWND, was: usize, now: usize) {
    if was == now { return; }
    unsafe {
        SetWindowSubclass(h, Some(proc), ID, now);
        for i in [was, now] {
            if i != usize::MAX { SendMessageW(h, LVM_REDRAWITEMS, i, i as isize); }
        }
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, hot: usize) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(h, &mut ps);
                paint(h, dc, ps.rcPaint, hot);
                EndPaint(h, &ps);
                return 0;
            }
            WM_ERASEBKGND => return 1,
            WM_MOUSEMOVE => {
                let mut at: LVHITTESTINFO = std::mem::zeroed();
                at.pt = POINT { x: lp as i16 as i32, y: (lp >> 16) as i16 as i32 };
                hover(h, hot, SendMessageW(h, LVM_HITTEST, 0, &mut at as *mut _ as isize) as usize);
                TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
            }
            WM_MOUSELEAVE => hover(h, hot, usize::MAX),
            WM_MOUSEWHEEL | WM_VSCROLL | WM_HSCROLL | WM_MOUSEHWHEEL => {
                // the list moves what is painted already, with the light on the wrong row
                hover(h, hot, usize::MAX);
                let r = DefSubclassProc(h, msg, wp, lp);
                InvalidateRect(h, std::ptr::null(), 0);
                return r;
            }
            WM_SETFOCUS | WM_KILLFOCUS | WM_UPDATEUISTATE => {
                let r = DefSubclassProc(h, msg, wp, lp);
                InvalidateRect(h, std::ptr::null(), 0);
                return r;
            }
            WM_NCDESTROY => { RemoveWindowSubclass(h, Some(proc), ID); }
            _ => {}
        }
        DefSubclassProc(h, msg, wp, lp)
    }
}

/// Where column `col` of a row stands; of the first one only the text.
unsafe fn cell(h: HWND, item: i32, col: i32) -> RECT {
    let mut r = RECT { left: if col == 0 { LVIR_LABEL } else { LVIR_BOUNDS } as i32, top: col, right: 0, bottom: 0 };
    unsafe { SendMessageW(h, if col == 0 { LVM_GETITEMRECT } else { LVM_GETSUBITEMRECT }, item as usize, &mut r as *mut _ as isize) };
    r
}

unsafe fn paint(h: HWND, dc: HDC, part: RECT, hot: usize) {
    unsafe {
        let mut all = RECT::default();
        GetClientRect(h, &mut all);
        let head = SendMessageW(h, LVM_GETHEADER, 0, 0) as HWND;
        if !head.is_null() && IsWindowVisible(head) != 0 {
            let mut r = RECT::default();
            GetWindowRect(head, &mut r);
            MapWindowPoints(null_mut(), h, (&raw mut r).cast(), 2);
            ExcludeClipRect(dc, r.left, r.top, r.right, r.bottom);
        }
        let ground = SendMessageW(h, LVM_GETBKCOLOR, 0, 0) as u32;
        let (p, k) = (pal(), scale(h));
        let font = SendMessageW(h, WM_GETFONT, 0, 0) as HFONT;
        let cols = if head.is_null() { 1 } else { SendMessageW(head, HDM_GETITEMCOUNT, 0, 0) as i32 };
        let count = SendMessageW(h, LVM_GETITEMCOUNT, 0, 0) as i32;
        let top = SendMessageW(h, LVM_GETTOPINDEX, 0, 0) as i32;
        let page = SendMessageW(h, LVM_GETCOUNTPERPAGE, 0, 0) as i32;
        let focused = GetFocus() == h;
        let cues = SendMessageW(h, WM_QUERYUISTATE, 0, 0) as u32 & UISF_HIDEFOCUS == 0;
        let mut text = [0u16; 512];
        buffered(dc, all, |dc| {
            fill(dc, all, ground);
            for i in top..count.min(top + page + 2) {
                let mut row = RECT { left: LVIR_BOUNDS as i32, ..RECT::default() };
                SendMessageW(h, LVM_GETITEMRECT, i as usize, &mut row as *mut _ as isize);
                if row.bottom <= part.top || row.top >= part.bottom { continue; }
                let state = SendMessageW(h, LVM_GETITEMSTATE, i as usize, (LVIS_SELECTED | LVIS_FOCUSED) as isize) as u32;
                let (chosen, light) = (state & LVIS_SELECTED != 0, hot == i as usize);
                let edge = dip(k, 4);
                let face = RECT { left: edge, right: all.right - edge, top: row.top + dip(k, 1), bottom: row.bottom - dip(k, 1) };
                let level = match (chosen, light) { (true, true) => 0.06, (true, false) => 0.09, (false, true) => 0.06, _ => 0.0 };
                if level > 0.0 { winui::round(dc, face, mix(ground, p.text, level), dip(k, 8)); }
                if chosen {
                    let (mid, half) = ((face.top + face.bottom) / 2, dip(k, 8));
                    let mark = RECT { left: face.left, right: face.left + dip(k, RING), top: mid - half, bottom: mid + half };
                    winui::round(dc, mark, if focused { p.accent } else { mix(ground, p.text, 0.45) }, dip(k, RING));
                }
                if focused && cues && state & LVIS_FOCUSED != 0 { DrawFocusRect(dc, &face); }
                for col in 0..cols {
                    let r = cell(h, i, col);
                    if r.right <= r.left { continue; }
                    let mut it: LVITEMW = std::mem::zeroed();
                    (it.iSubItem, it.pszText, it.cchTextMax) = (col, text.as_mut_ptr(), text.len() as i32);
                    let n = SendMessageW(h, LVM_GETITEMTEXTW, i as usize, &mut it as *mut _ as isize) as usize;
                    let mut c: LVCOLUMNW = std::mem::zeroed();
                    c.mask = LVCF_FMT;
                    SendMessageW(h, LVM_GETCOLUMNW, col as usize, &mut c as *mut _ as isize);
                    let right = c.fmt & LVCFMT_JUSTIFYMASK == LVCFMT_RIGHT;
                    let left = if col == 0 { row.left + dip(k, 14) } else { r.left + dip(k, 6) };
                    // the first column says what the row is, the others are quieter, as in Settings and Task Manager
                    let ink = if col == 0 || cols == 2 { p.text } else { mix(ground, p.text, 0.78) };
                    line(dc, font, &String::from_utf16_lossy(&text[..n.min(text.len())]), RECT { left, right: r.right - dip(k, 6), ..r }, ink, if right { DT_RIGHT } else { DT_LEFT } | DT_NOPREFIX);
                }
            }
        });
    }
}
