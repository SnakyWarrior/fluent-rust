//! The frame of a program's main window whose page reaches the top edge, as in Windows 11's own programs. The caption buttons
//! lie on the page and are answered as Windows' own: snap layouts, the system menu, dragging and double clicks keep working.
use super::{dip, fill, line};
use crate::style::{keep_solid, mix, pal};
use std::{cell::Cell, ptr::null};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::{Input::KeyboardAndMouse::{TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent}, WindowsAndMessaging::*}};

const WIDE: i32 = 46;
const WM_NCMOUSELEAVE: u32 = 0x02A2;

thread_local! {
    /// (the caption button under the pointer, the one held down) as HT* codes, 0: none.
    static STATE: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
}

/// The button under the pointer, and the one held down.
pub fn state() -> (u32, u32) { STATE.get() }

/// The caption buttons from the left, `high` logical px high: hit code and rectangle (device px).
pub fn buttons(across: i32, s: f32, high: i32) -> [(u32, RECT); 3] {
    [(HTMINBUTTON, 3), (HTMAXBUTTON, 2), (HTCLOSE, 1)].map(|(h, k)| (h, RECT { left: across - dip(s, WIDE * k), top: 0, right: across - dip(s, WIDE * (k - 1)), bottom: dip(s, high) }))
}

/// The sign of a caption button.
pub fn sign(button: u32, zoomed: bool) -> &'static str {
    match button {
        HTMINBUTTON => "\u{E921}",
        HTMAXBUTTON if zoomed => "\u{E923}",
        HTMAXBUTTON => "\u{E922}",
        _ => "\u{E8BB}",
    }
}

/// Draws the caption buttons as they stand now.
pub fn paint(dc: HDC, across: i32, high: i32, zoomed: bool, t: &super::strip::Type) {
    let (s, font) = (t.s, t.caption);
    let ((hot, held), p) = (state(), pal());
    for (h, r) in buttons(across, s, high) {
        let red = h == HTCLOSE && hot == h;
        if red {
            fill(dc, r, mix(0x1C_2BC4, p.bg, if held == h { 0.1 } else { 0.0 }));
            keep_solid(dc, r, 0);
        } else if hot == h {
            fill(dc, r, mix(p.bg, p.text, if held == h { 0.04 } else { 0.07 }));
        }
        line(dc, font, sign(h, zoomed), r, if red { 0xFF_FFFF } else { p.text }, DT_CENTER);
    }
}

/// The right end of what may stand beside the caption buttons (device px).
pub fn room(across: i32, s: f32) -> i32 { across - dip(s, WIDE * 3 + 10) }

/// What the point (x, y) of the page is for Windows: a caption button, the top edge that resizes, the caption where it is `free`, or the page.
pub fn hit([x, y]: [i32; 2], across: i32, s: f32, high: i32, zoomed: bool, free: bool) -> u32 {
    let within = |r: &RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
    // the corner is the close button's, however little of it is left
    let button = buttons(across, s, high).into_iter().find(|(h, r)| within(r) && (zoomed || y >= dip(s, 4) || *h == HTCLOSE));
    match button {
        Some((h, _)) => h,
        None if !zoomed && y < dip(s, 6) => HTTOP,
        None if free => HTCAPTION,
        None => HTCLIENT,
    }
}

/// The page keeps Windows' side and bottom borders (they resize) and takes the caption's place.
unsafe fn calc_size(h: HWND, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if wp == 0 { return DefWindowProcW(h, WM_NCCALCSIZE, wp, lp); }
        let r = &mut (*(lp as *mut NCCALCSIZE_PARAMS)).rgrc[0];
        let top = r.top;
        let res = DefWindowProcW(h, WM_NCCALCSIZE, wp, lp);
        // a maximized window hangs over the screen's edges by its border
        r.top = top + if IsZoomed(h) != 0 { GetSystemMetrics(SM_CYSIZEFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER) } else { 0 };
        res
    }
}

/// The messages of the frame; None leaves the message to the window. `at` tells what a point of the page is, mostly by `hit`:
/// the point, how wide the page is, whether the window is maximized.
///
/// # Safety
/// The arguments of a window procedure of the calling thread.
pub unsafe fn message(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, at: impl Fn([i32; 2], i32, bool) -> u32) -> Option<LRESULT> {
    let ours = matches!(wp as u32, HTMINBUTTON | HTMAXBUTTON | HTCLOSE);
    let set = |v: (u32, u32)| if STATE.replace(v) != v { unsafe { InvalidateRect(h, null(), 0) }; };
    unsafe {
        match msg {
            WM_NCCALCSIZE => Some(calc_size(h, wp, lp)),
            WM_NCHITTEST => {
                let def = DefWindowProcW(h, WM_NCHITTEST, wp, lp);
                if def != HTCLIENT as LRESULT { return Some(def); }
                let mut p = POINT { x: lp as i16 as i32, y: (lp >> 16) as i16 as i32 };
                let mut r = RECT::default();
                ScreenToClient(h, &mut p);
                GetClientRect(h, &mut r);
                Some(at([p.x, p.y], r.right, IsZoomed(h) != 0) as LRESULT)
            }
            WM_NCMOUSEMOVE => {
                set((if ours { wp as u32 } else { 0 }, STATE.get().1));
                TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 });
                ours.then_some(0)
            }
            WM_NCMOUSELEAVE => { set((0, 0)); None }
            // Windows' own handling would draw its old buttons over the page
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if ours => { set((wp as u32, wp as u32)); Some(0) }
            WM_NCLBUTTONUP if ours => {
                let held = STATE.get().1;
                set((wp as u32, 0));
                if held == wp as u32 {
                    let cmd = match held {
                        HTMINBUTTON => SC_MINIMIZE,
                        HTMAXBUTTON if IsZoomed(h) != 0 => SC_RESTORE,
                        HTMAXBUTTON => SC_MAXIMIZE,
                        _ => SC_CLOSE,
                    };
                    PostMessageW(h, WM_SYSCOMMAND, cmd as usize, 0);
                }
                Some(0)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_the_edge_and_the_caption_each_get_their_place() {
        for s in [1.0f32, 1.25, 1.5, 2.0] {
            let (w, p) = (dip(s, 1000), |v| dip(s, v));
            let at = |x, y, zoomed, free| hit([p(x), p(y)], w, s, 32, zoomed, free);
            assert_eq!([at(980, 10, false, true), at(930, 10, false, true), at(880, 10, false, true)], [HTCLOSE, HTMAXBUTTON, HTMINBUTTON]);
            assert_eq!([at(400, 2, false, true), at(400, 20, false, true), at(400, 20, false, false)], [HTTOP, HTCAPTION, HTCLIENT]);
            assert_eq!([at(930, 1, false, true), at(930, 1, true, true), at(990, 1, false, true)], [HTTOP, HTMAXBUTTON, HTCLOSE], "maximized, the edge is the button's");
            assert!(room(w, s) < buttons(w, s, 32)[0].1.left);
        }
    }
}
