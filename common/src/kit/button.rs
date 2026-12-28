//! Buttons, check boxes, switches and command links on BUTTON windows.
use super::{RING, child, dip, fill, ground, line, scale, wide};
use crate::{drip::Drip, frames, motion, style::{self, mix, pal, winui}};
use std::{cell::RefCell, collections::HashMap, time::Instant};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Input::KeyboardAndMouse::*, Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass}, WindowsAndMessaging::*},
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Plain,
    Accent,
    /// Flat until the pointer is over it; its text starts on the left, after an icon when it begins with "<glyph>\t".
    Flat,
    /// Flat, with "<arrow>\t" before its words, which stands after them: it folds something open.
    Fold,
    Check,
    Switch,
    /// A choice on a card, with an arrow.
    Link,
    /// One of a row of pages (WinUI's SelectorBar): the current one has a short accent line under it.
    Tab,
}

struct State { kind: Kind, on: bool, over: bool, level: f32, at: f32, last: Instant }

thread_local! { static MARKS: RefCell<HashMap<isize, (HWND, Drip)>> = RefCell::new(HashMap::new()); } // of each row of tabs, by its window: the current one

const ID: usize = 0x4B17;
const TIMER: usize = 0x4B17;
const SET_KIND: u32 = WM_APP + 0x317; // wParam: the new kind, or MAX for "as it is, no slide"
const WM_MOUSELEAVE: u32 = 0x02A3;
const BM_SETCHECK: u32 = 0xF1;
const BM_GETCHECK: u32 = 0xF0;
const BM_GETSTATE: u32 = 0xF2;
const BM_SETSTATE: u32 = 0xF3;
const BM_SETSTYLE: u32 = 0xF4;
const BST_CHECKED: isize = 1;
const BST_PUSHED: isize = 4;

/// `text` may hold a `&` before its key. Check and Switch turn themselves; the parent gets BN_CLICKED.
pub fn button(parent: HWND, kind: Kind, text: &str, id: i32, font: HFONT) -> HWND {
    let own = match kind {
        Kind::Check | Kind::Switch => BS_AUTOCHECKBOX,
        Kind::Accent => BS_DEFPUSHBUTTON,
        _ => BS_PUSHBUTTON,
    } as u32;
    let h = child(parent, "BUTTON", text, WS_TABSTOP | own, id, font);
    dress_button(h, kind);
    h
}

/// The look of our buttons on one that is there already.
pub fn dress_button(h: HWND, kind: Kind) {
    let state = Box::new(State { kind, on: false, over: false, level: 0.0, at: 0.0, last: Instant::now() });
    unsafe { SetWindowSubclass(h, Some(proc), ID, Box::into_raw(state) as usize) };
}

/// Its own look again; nothing for a window that is not a button of ours.
pub fn undress_button(h: HWND) { unsafe { SendMessageW(h, SET_KIND, 5, 0) }; }

/// Turns a plain button into the accent one and back.
pub fn set_kind(h: HWND, kind: Kind) { unsafe { SendMessageW(h, SET_KIND, kind as usize, 0) }; }

/// Marks a Tab as the current one, or not. The line under it drips over from the one before.
pub fn set_current(h: HWND, on: bool) {
    unsafe {
        if on { MARKS.with_borrow_mut(|m| m.entry(GetParent(h) as isize).or_insert((h, Drip::new())).0 = h); }
        SendMessageW(h, SET_KIND, 2 + on as usize, 0);
    }
}

/// Both ends of the line under a row of tabs, in the coordinates of the tab `h`, and whether it moves.
fn mark(h: HWND, long: i32) -> Option<(f32, f32, bool)> {
    MARKS.with_borrow_mut(|m| unsafe {
        let (tab, drip) = m.get_mut(&(GetParent(h) as isize))?;
        let (mut own, mut cur) = (RECT::default(), RECT::default());
        GetWindowRect(h, &mut own);
        if GetWindowRect(*tab, &mut cur) == 0 { return None; }
        let mut zero = POINT::default();
        ClientToScreen(GetParent(h), &mut zero);
        let (a, b, moves) = drip.at(*tab as isize, ((cur.left + cur.right - long) / 2 - zero.x) as f32, long as f32);
        let by = (zero.x - own.left) as f32;
        Some((a + by, b + by, moves))
    })
}

/// Without a slide: for the state a window opens with.
pub fn set_checked(h: HWND, on: bool) {
    unsafe {
        SendMessageW(h, BM_SETCHECK, on as usize, 0);
        SendMessageW(h, SET_KIND, usize::MAX, 0);
    }
}

pub fn checked(h: HWND) -> bool { unsafe { SendMessageW(h, BM_GETCHECK, 0, 0) == BST_CHECKED } }

/// `v` moved towards `to` in `ms` milliseconds of a full way.
fn toward(v: f32, to: f32, passed: f32, ms: f32) -> f32 {
    if !motion::enabled() { return to; }
    let step = passed / ms;
    if v < to { (v + step).min(to) } else { (v - step).max(to) }
}

unsafe fn redraw(h: HWND, s: &State) {
    unsafe {
        let dc = GetDC(h);
        paint(h, dc, s);
        ReleaseDC(h, dc);
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, data: usize) -> LRESULT {
    let s = data as *mut State;
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(h, &mut ps);
                paint(h, dc, &*s);
                EndPaint(h, &ps);
                return 0;
            }
            WM_PRINTCLIENT => { paint(h, wp as HDC, &*s); return 0; }
            WM_ERASEBKGND => return 1,
            SET_KIND => {
                match wp {
                    0 => (*s).kind = Kind::Plain,
                    1 => (*s).kind = Kind::Accent,
                    2 | 3 => {
                        (*s).on = wp == 3;
                        (*s).last = Instant::now();
                        frames::next(h, TIMER);
                        // the line may pass under any of the others
                        let mut next = if wp == 3 { GetWindow(h, GW_HWNDFIRST) } else { std::ptr::null_mut() };
                        while !next.is_null() {
                            if next != h { SendMessageW(next, SET_KIND, 4, 0); } // GetWindowSubclass is missing from the old comctl32, which some of our programs load
                            next = GetWindow(next, GW_HWNDNEXT);
                        }
                    }
                    4 => frames::next(h, TIMER),
                    5 => {
                        RemoveWindowSubclass(h, Some(proc), ID);
                        drop(Box::from_raw(s));
                        return 0;
                    }
                    _ => (*s).at = checked(h) as u8 as f32,
                }
                InvalidateRect(h, std::ptr::null(), 0);
                return 0;
            }
            WM_MOUSEMOVE if !(*s).over => {
                (*s).over = true;
                (*s).last = Instant::now();
                TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
                frames::next(h, TIMER);
            }
            WM_MOUSELEAVE => {
                (*s).over = false;
                (*s).last = Instant::now();
                frames::next(h, TIMER);
            }
            WM_TIMER if wp == TIMER => {
                let passed = (*s).last.elapsed().as_secs_f32() * 1000.0;
                (*s).last = Instant::now();
                let (over, on) = ((*s).over as u8 as f32, if (*s).kind == Kind::Tab { (*s).on } else { checked(h) } as u8 as f32);
                (*s).level = toward((*s).level, over, passed, style::FASTER);
                (*s).at = toward((*s).at, on, passed, style::FAST);
                redraw(h, &*s);
                let drips = (*s).kind == Kind::Tab && mark(h, dip(scale(h), 16)).is_some_and(|m| m.2);
                if (*s).level != over || (*s).at != on || drips { frames::next(h, TIMER); }
                return 0;
            }
            WM_NCDESTROY => {
                MARKS.with_borrow_mut(|m| m.retain(|_, v| v.0 != h));
                RemoveWindowSubclass(h, Some(proc), ID);
                drop(Box::from_raw(s));
            }
            // Windows paints these at once, past WM_PAINT: with its drawing off the state changes and only ours is seen
            BM_SETSTATE | BM_SETSTYLE | BM_SETCHECK | WM_SETFOCUS | WM_KILLFOCUS | WM_ENABLE | WM_SETTEXT | WM_UPDATEUISTATE | WM_LBUTTONUP | WM_KEYUP => {
                let shown = GetWindowLongW(h, GWL_STYLE) as u32 & WS_VISIBLE != 0;
                // a click may close the window: only the calls that cannot do that go without drawing
                let quiet = shown && !matches!(msg, WM_LBUTTONUP | WM_KEYUP | WM_SETFOCUS | WM_KILLFOCUS);
                if quiet { DefSubclassProc(h, WM_SETREDRAW, 0, 0); }
                let r = DefSubclassProc(h, msg, wp, lp);
                if quiet { DefSubclassProc(h, WM_SETREDRAW, 1, 0); }
                if IsWindow(h) != 0 && shown {
                    if msg == BM_SETCHECK {
                        (*s).last = Instant::now();
                        frames::next(h, TIMER);
                    }
                    redraw(h, &*s);
                    ValidateRect(h, std::ptr::null());
                }
                return r;
            }
            _ => {}
        }
        DefSubclassProc(h, msg, wp, lp)
    }
}

unsafe fn paint(h: HWND, dc: HDC, s: &State) {
    let mut r = RECT::default();
    unsafe { GetClientRect(h, &mut r) };
    let (k, bg) = (scale(h), ground(h, dc));
    super::buffered(dc, r, |dc| unsafe { draw(h, dc, r, k, bg, s) });
}

unsafe fn draw(h: HWND, dc: HDC, r: RECT, k: f32, bg: u32, s: &State) {
    let p = pal();
    let state = unsafe { SendMessageW(h, BM_GETSTATE, 0, 0) };
    let cues = unsafe { SendMessageW(h, WM_QUERYUISTATE, 0, 0) } as u32;
    let focus = unsafe { GetFocus() } == h && cues & UISF_HIDEFOCUS == 0;
    let (held, off) = (state & BST_PUSHED != 0, unsafe { IsWindowEnabled(h) } == 0);
    let font = unsafe { SendMessageW(h, WM_GETFONT, 0, 0) } as HFONT;
    let mut b = [0u16; 1024];
    let n = unsafe { GetWindowTextW(h, b.as_mut_ptr(), 1024) }.max(0) as usize;
    let text = String::from_utf16_lossy(&b[..n]);
    let keys = if cues & UISF_HIDEACCEL != 0 { DT_HIDEPREFIX } else { 0 };
    let (ring, d) = (dip(k, RING), dip(k, 8));
    let inner = RECT { left: r.left + ring, top: r.top + ring, right: r.right - ring, bottom: r.bottom - ring };
    fill(dc, r, bg);
    if focus {
        // WinUI's two rings: the text's colour, then a gap of the ground
        unsafe { winui::framed(dc, r, bg, p.text, d + 2 * ring) };
        unsafe { winui::framed(dc, RECT { left: 1, top: 1, right: r.right - 1, bottom: r.bottom - 1 }, bg, p.text, d + 2 * ring - 2) };
    }
    let ink = if off { mix(bg, p.text, 0.36) } else if held { mix(bg, p.text, 0.78) } else { p.text };
    let look = winui::Button { accent: s.kind == Kind::Accent, over: s.level, held, off };
    match s.kind {
        Kind::Plain | Kind::Accent => {
            let ink = unsafe { winui::button(dc, inner, d, (bg, p.text, p.accent), look) };
            line(dc, font, &text, inset(inner, dip(k, 11)), ink, DT_CENTER | keys);
        }
        Kind::Flat => {
            let lit = if held { 0.04 } else { 0.06 * s.level };
            if lit > 0.0 { unsafe { winui::round(dc, inner, mix(bg, p.text, lit), d) }; }
            let (glyph, words) = text.split_once('\t').unwrap_or(("", &text));
            let mut at = inset(inner, dip(k, 11));
            if !glyph.is_empty() {
                let icon = unsafe { CreateFontW(-dip(k, 16), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, wide(style::icon_face()).as_ptr()) };
                line(dc, icon, glyph, at, if off { ink } else { p.accent }, DT_LEFT | DT_NOPREFIX);
                unsafe { DeleteObject(icon) };
                at.left += dip(k, 26);
            }
            line(dc, font, words, at, ink, DT_LEFT | keys);
        }
        Kind::Fold => {
            let lit = if held { 0.04 } else { 0.06 * s.level };
            if lit > 0.0 { unsafe { winui::round(dc, inner, mix(bg, p.text, lit), d) }; }
            let (arrow, words) = text.split_once('\t').unwrap_or(("", &text));
            let at = inset(inner, dip(k, 11));
            let icon = unsafe { CreateFontW(-dip(k, 12), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, wide(style::icon_face()).as_ptr()) };
            line(dc, icon, arrow, at, ink, DT_RIGHT | DT_NOPREFIX);
            unsafe { DeleteObject(icon) };
            line(dc, font, words, RECT { right: at.right - dip(k, 20), ..at }, ink, DT_RIGHT | keys);
        }
        Kind::Link => {
            let ink = unsafe { winui::button(dc, inner, d, (bg, p.text, p.accent), look) };
            line(dc, font, &text, RECT { right: inner.right - dip(k, 40), ..inset(inner, dip(k, 16)) }, ink, DT_LEFT | keys);
            let icon = unsafe { CreateFontW(-dip(k, 12), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, wide(style::icon_face()).as_ptr()) };
            line(dc, icon, "\u{E76C}", inset(inner, dip(k, 16)), mix(bg, ink, 0.7), DT_RIGHT);
            unsafe { DeleteObject(icon) };
        }
        Kind::Tab => {
            let lit = if held { 0.04 } else { 0.06 * s.level };
            if lit > 0.0 { unsafe { winui::round(dc, inner, mix(bg, p.text, lit), d) }; }
            line(dc, font, &text, inner, if s.on { ink } else { mix(bg, ink, 0.78) }, DT_CENTER | keys);
            if let Some((a, b, _)) = mark(h, dip(k, 16)).filter(|m| m.0 < r.right as f32 && m.1 > r.left as f32) {
                let foot = RECT { left: a.round() as i32, right: b.round() as i32, top: inner.bottom - dip(k, 3), bottom: inner.bottom };
                unsafe { winui::round(dc, foot, p.accent, dip(k, 3)) };
            }
        }
        Kind::Check => {
            let (side, mid) = (dip(k, 20), (inner.top + inner.bottom) / 2);
            let at = RECT { left: inner.left, top: mid - side / 2, right: inner.left + side, bottom: mid - side / 2 + side };
            let on = match state & 3 { 0 => None, 2 => Some(false), _ => Some(true) }; // 2: some of the files
            unsafe { winui::check(dc, at, (bg, p.text, p.accent), on, s.level, held, off) };
            line(dc, font, &text, RECT { left: at.right + dip(k, 8), ..inner }, ink, DT_LEFT | keys);
        }
        Kind::Switch => {
            line(dc, font, &text, RECT { right: inner.right - dip(k, 52), ..inner }, ink, DT_LEFT | keys);
            let accent = if off { mix(bg, p.text, 0.3) } else { p.accent };
            unsafe { winui::switch(dc, inner, k, (bg, p.text, accent), s.at, s.over && !off) };
        }
    }
}

fn inset(r: RECT, by: i32) -> RECT { RECT { left: r.left + by, right: r.right - by, ..r } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_moves_to_its_end_and_stops_there() {
        if !motion::enabled() { return; }
        assert!((toward(0.0, 1.0, 41.5, 83.0) - 0.5).abs() < 1e-4);
        assert_eq!((toward(0.9, 1.0, 500.0, 83.0), toward(0.1, 0.0, 500.0, 83.0)), (1.0, 0.0));
    }

    #[test]
    fn a_check_box_keeps_its_state_and_a_push_button_has_none() {
        let host = child(HWND_MESSAGE, "STATIC", "", 0, 0, std::ptr::null_mut());
        let c = button(host, Kind::Check, "x", 5, std::ptr::null_mut());
        assert!(!checked(c));
        set_checked(c, true);
        assert!(checked(c));
        unsafe { SendMessageW(c, BM_SETCHECK, 0, 0) };
        assert!(!checked(c));
        unsafe { DestroyWindow(host) };
    }
}
