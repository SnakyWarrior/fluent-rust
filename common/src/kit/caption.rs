//! The title of a small window inside the window itself, on the same Mica as the rest: Windows' own strip has a colour of its own.
//! The window stays a captioned one, so it is dragged, snapped to Alt+Tab and closed by Alt+F4 as ever.
use super::{Fonts, dip, line, scale};
use crate::style::{self, mix, pal, rgb};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::{Input::KeyboardAndMouse::{TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent}, Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass}, WindowsAndMessaging::*}};

/// The height of the title.
pub const HIGH: i32 = 32;
const CROSS: i32 = 46;
const ID: usize = 0x4B19;
const WM_NCMOUSELEAVE: u32 = 0x02A2;

const COLD: usize = 0;
const HOT: usize = 1;
const HELD: usize = 2;
const STATE: &[u16] = &[b'k' as u16, b'-' as u16, b'x' as u16, 0];

/// Takes the title into the window. Call it before the window gets its size.
pub fn join(h: HWND) {
    unsafe {
        SetWindowSubclass(h, Some(proc), ID, 0);
        SetWindowPos(h, std::ptr::null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    }
}

/// What the frame adds to the inside of such a window: across, down.
pub fn around(h: HWND) -> (i32, i32) {
    let (mut win, mut inner) = (RECT::default(), RECT::default());
    unsafe {
        GetWindowRect(h, &mut win);
        GetClientRect(h, &mut inner);
    }
    (win.right - win.left - inner.right, win.bottom - win.top - inner.bottom)
}

unsafe fn set(h: HWND, state: usize) {
    unsafe {
        if GetPropW(h, STATE.as_ptr()) as usize == state { return; }
        SetPropW(h, STATE.as_ptr(), state as _);
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        InvalidateRect(h, &RECT { left: r.right - dip(scale(h), CROSS), bottom: dip(scale(h), HIGH), ..r }, 0);
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    unsafe {
        match msg {
            WM_NCCALCSIZE if wp != 0 => {
                let top = (*(lp as *const RECT)).top; // the first of NCCALCSIZE_PARAMS
                let r = DefSubclassProc(h, msg, wp, lp);
                (*(lp as *mut RECT)).top = top;
                return r;
            }
            WM_NCHITTEST => {
                let hit = DefSubclassProc(h, msg, wp, lp);
                if hit != HTCLIENT as LRESULT { return hit; }
                let mut p = POINT { x: lp as i16 as i32, y: (lp >> 16) as i16 as i32 };
                let mut r = RECT::default();
                ScreenToClient(h, &mut p);
                GetClientRect(h, &mut r);
                if p.y >= dip(scale(h), HIGH) { return hit; }
                return if p.x >= r.right - dip(scale(h), CROSS) { HTCLOSE } else { HTCAPTION } as LRESULT;
            }
            WM_NCMOUSEMOVE => {
                let held = GetPropW(h, STATE.as_ptr()) as usize == HELD;
                set(h, if wp != HTCLOSE as usize { COLD } else if held { HELD } else { HOT });
                TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 });
            }
            WM_NCMOUSELEAVE => set(h, COLD),
            // Windows would draw its old button and wait
            WM_NCLBUTTONDOWN if wp == HTCLOSE as usize => { set(h, HELD); return 0; }
            WM_NCLBUTTONUP if wp == HTCLOSE as usize => {
                let held = GetPropW(h, STATE.as_ptr()) as usize == HELD;
                set(h, COLD);
                if held { PostMessageW(h, WM_CLOSE, 0, 0); }
                return 0;
            }
            WM_SETTEXT | WM_ACTIVATE => {
                let r = DefSubclassProc(h, msg, wp, lp);
                InvalidateRect(h, std::ptr::null(), 0);
                return r;
            }
            WM_NCDESTROY => {
                RemovePropW(h, STATE.as_ptr());
                RemoveWindowSubclass(h, Some(proc), ID);
            }
            _ => {}
        }
        DefSubclassProc(h, msg, wp, lp)
    }
}

/// Draws the title over the ground of the window.
pub fn paint(h: HWND, dc: HDC, across: i32, icon: HICON, fonts: &Fonts) {
    let (s, bg) = (scale(h), pal().bg);
    let p = |v: i32| dip(s, v);
    let mut b = [0u16; 512];
    let n = unsafe { GetWindowTextW(h, b.as_mut_ptr(), 512) }.max(0) as usize;
    let front = unsafe { GetForegroundWindow() } == h;
    let ink = if front { pal().text } else { mix(bg, pal().text, 0.6) };
    let mut left = p(16);
    if !icon.is_null() {
        unsafe { DrawIconEx(dc, left, p(8), icon, p(16), p(16), 0, std::ptr::null_mut(), DI_NORMAL) };
        left += p(24);
    }
    line(dc, fonts.small, &String::from_utf16_lossy(&b[..n]), RECT { left, top: 0, right: across - p(CROSS + 8), bottom: p(HIGH) }, ink, DT_LEFT | DT_NOPREFIX);
    let cross = RECT { left: across - p(CROSS), top: 0, right: across, bottom: p(HIGH) };
    let state = unsafe { GetPropW(h, STATE.as_ptr()) } as usize;
    // Windows' red of a close button
    if state != COLD { super::fill(dc, cross, if state == HELD { rgb(200, 64, 49) } else { rgb(196, 43, 28) }); }
    unsafe {
        let font = CreateFontW(-p(10), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, super::wide(style::icon_face()).as_ptr());
        line(dc, font, "\u{E8BB}", cross, if state != COLD { rgb(255, 255, 255) } else { ink }, DT_CENTER);
        DeleteObject(font);
    }
}
