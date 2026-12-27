//! WinUI's text box on an EDIT window: a rounded field with a line under it that takes the accent with the focus.
use super::{child, dip, fill, ground, scale};
use crate::style::{mix, pal, winui};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Input::KeyboardAndMouse::GetFocus, Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass}, WindowsAndMessaging::*},
};

const ID: usize = 0x4B18;

/// A field of one line; `more` are extra ES_ styles. Place it 32 high.
pub fn edit(parent: HWND, text: &str, more: u32, id: i32, font: HFONT) -> HWND {
    let h = child(parent, "EDIT", text, WS_TABSTOP | ES_AUTOHSCROLL as u32 | more, id, font);
    dress_edit(h);
    h
}

/// Gives an EDIT made elsewhere the look; without its own scroll bars.
pub fn dress_edit(h: HWND) {
    unsafe {
        SetWindowLongW(h, GWL_EXSTYLE, GetWindowLongW(h, GWL_EXSTYLE) & !(WS_EX_CLIENTEDGE as i32));
        SetWindowSubclass(h, Some(proc), ID, 0);
        SetWindowPos(h, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    }
}

pub fn value(h: HWND) -> String {
    let n = unsafe { GetWindowTextLengthW(h) }.max(0) as usize;
    let mut b = vec![0u16; n + 1];
    let n = unsafe { GetWindowTextW(h, b.as_mut_ptr(), b.len() as i32) }.max(0) as usize;
    String::from_utf16_lossy(&b[..n])
}

/// What the field is filled with; its parent answers WM_CTLCOLOREDIT with the same.
pub fn field_fill(ground: u32) -> u32 {
    let light = winui::on_color(ground) == 0;
    if light { mix(ground, 0xFF_FFFF, 0.7) } else { mix(ground, 0, 0.18) }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    unsafe {
        match msg {
            // the frame: the text stands in the middle of the field's height
            WM_NCCALCSIZE => {
                let r = &mut *(lp as *mut RECT); // the first of NCCALCSIZE_PARAMS is a RECT too
                let k = scale(h);
                let many = GetWindowLongW(h, GWL_STYLE) as u32 & ES_MULTILINE as u32 != 0;
                let font = SendMessageW(h, WM_GETFONT, 0, 0) as HFONT;
                let text = super::measure(font, "Ag", 1000).1;
                let gap = if many { dip(k, 6) } else { ((r.bottom - r.top - text) / 2).max(1) };
                r.left += dip(k, 10);
                r.right -= dip(k, if many { 2 } else { 10 });
                r.top += gap;
                r.bottom -= gap;
                return 0;
            }
            WM_NCPAINT => {
                edge(h);
                return 0;
            }
            WM_SETFOCUS | WM_KILLFOCUS | WM_ENABLE => {
                let r = DefSubclassProc(h, msg, wp, lp);
                edge(h);
                return r;
            }
            WM_SIZE => { RedrawWindow(h, null(), null_mut(), RDW_FRAME | RDW_INVALIDATE); }
            WM_NCHITTEST => return 1, // the frame belongs to the text: HTCLIENT
            WM_NCDESTROY => { RemoveWindowSubclass(h, Some(proc), ID); }
            _ => {}
        }
        DefSubclassProc(h, msg, wp, lp)
    }
}

unsafe fn edge(h: HWND) {
    unsafe {
        let (mut win, mut inner) = (RECT::default(), RECT::default());
        GetWindowRect(h, &mut win);
        GetClientRect(h, &mut inner);
        let mut at = POINT::default();
        ClientToScreen(h, &mut at);
        OffsetRect(&mut inner, at.x - win.left, at.y - win.top);
        OffsetRect(&mut win, -win.left, -win.top);
        let dc = GetWindowDC(h);
        let (p, k, bg) = (pal(), scale(h), ground(h, dc));
        ExcludeClipRect(dc, inner.left, inner.top, inner.right, inner.bottom);
        let (body, d) = (field_fill(bg), dip(k, 8));
        let focus = GetFocus() == h;
        super::buffered(dc, win, |mem| {
            fill(mem, win, bg);
            winui::framed(mem, win, body, mix(bg, p.text, 0.1), d);
            // the line under the text, inside the round corners
            let thick = if focus { dip(k, 2) } else { 1 };
            let foot = RECT { left: win.left + dip(k, 3), right: win.right - dip(k, 3), top: win.bottom - thick, bottom: win.bottom };
            fill(mem, foot, if focus { p.accent } else { mix(bg, p.text, 0.45) });
        });
        ReleaseDC(h, dc);
    }
}
