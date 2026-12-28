//! The edge of the boxes: lists, trees and texts of several lines.
use super::pal;
use crate::{anim::mix, gui::*};
use windows_sys::Win32::{Graphics::Gdi::*, UI::Shell::DefSubclassProc};
use winrust_common::style::{self, winui};

/// DarkMode_Explorer has no edge for an edit box or a list box and Windows draws a thick white one: this puts the grey line of
/// the other boxes there. A text (`lines`) of the Windows 11 styles is round, and has a scroll bar only while it needs one.
pub(super) unsafe extern "system" fn edge_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, lines: usize) -> LRESULT {
    let done = unsafe { DefSubclassProc(h, msg, wp, lp) };
    let fluent = style::style().is_win11();
    if lines != 0 && fluent && matches!(msg, WM_SETTEXT | WM_SIZE | WM_SETFONT) { unsafe { scrolls(h) }; }
    if msg == WM_NCPAINT && (fluent || !style::style().light()) && unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32 & WS_EX_CLIENTEDGE != 0 {
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(h, &mut r);
            let (left, top) = (r.left, r.top);
            OffsetRect(&mut r, -left, -top);
            let dc = GetWindowDC(h);
            let (bg, line) = (pal().bg, if fluent { mix(pal().bg, pal().text, 0.14) } else { 0x9B9B9B });
            if fluent && lines != 0 {
                let edge = GetSystemMetrics(SM_CXEDGE);
                ExcludeClipRect(dc, edge, edge, r.right - edge, r.bottom - edge);
                let ground = CreateSolidBrush(bg);
                FillRect(dc, &r, ground);
                DeleteObject(ground);
                winui::framed(dc, r, bg, line, px(8));
            } else {
                for colour in [line, bg] {
                    let b = CreateSolidBrush(colour);
                    FrameRect(dc, &r, b);
                    DeleteObject(b);
                    InflateRect(&mut r, -1, -1);
                }
            }
            ReleaseDC(h, dc);
        }
    }
    done
}

/// Shows the scroll bar of a text that is longer than its box and hides that of a shorter one.
unsafe fn scrolls(h: HWND) {
    thread_local! { static BUSY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
    if BUSY.replace(true) { return; } // the bar changes the size, which asks again
    unsafe {
        let dc = GetDC(h);
        let old = SelectObject(dc, send(h, WM_GETFONT, 0, 0) as HGDIOBJ);
        let mut m: TEXTMETRICW = std::mem::zeroed();
        GetTextMetricsW(dc, &mut m);
        SelectObject(dc, old);
        ReleaseDC(h, dc);
        // counted without the bar: with it the lines are shorter, and the answer could go back and forth
        ShowScrollBar(h, SB_VERT, 0);
        if send(h, EM_GETLINECOUNT, 0, 0) as i32 * m.tmHeight > client(h).1 { ShowScrollBar(h, SB_VERT, 1); }
    }
    BUSY.set(false);
}
