//! WinUI's scroll bars for Windows' own scrolling controls (list, tree, text): windows of ours that lie over the native
//! ones, thin at rest and wider under the pointer. The control keeps its bars and their numbers; these show them and scroll it.
use super::{buffered, dip, fill, scale, wide};
use crate::{scrollbar::{Bar, Press}, style::{mix, pal, winui}};
use std::{cell::Cell, ptr::{null, null_mut}, time::Instant};
use windows_sys::{core::PCWSTR, w, Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::*, Input::KeyboardAndMouse::*, Shell::{DefSubclassProc, SetWindowSubclass}, WindowsAndMessaging::*},
}};

const ID: usize = 0x4B1A;
const WM_MOUSELEAVE: u32 = 0x02A3;
const EM_SETSCROLLPOS: u32 = WM_USER + 222;
const GROW: usize = 1; // the timer
const GROW_MS: f32 = 120.0;
/// Where the control keeps its two bars.
const PROPS: [PCWSTR; 2] = [w!("wr-bar-across"), w!("wr-bar-down")];

/// In cells: scrolling the control comes back here while a message is still being answered.
struct State {
    of: HWND,
    down: bool,
    held: Cell<Option<i32>>, // the thumb is dragged, held this far from its start
    over: Cell<bool>,
    grown: Cell<f32>, // 0 at rest, 1 under the pointer
    at: Cell<Option<Instant>>,
    shown: Cell<[i32; 3]>,
}

/// Puts the bars over those of `h`; called again it changes nothing.
pub fn dress_bars(h: HWND) {
    unsafe {
        SetWindowLongW(h, GWL_STYLE, GetWindowLongW(h, GWL_STYLE) | WS_CLIPSIBLINGS as i32);
        SetWindowSubclass(h, Some(watch), ID, 0);
        for down in [false, true] { follow(h, down); }
    }
}

/// The same bars gone, for a look that has Windows' own.
pub fn undress_bars(h: HWND) {
    unsafe {
        windows_sys::Win32::UI::Shell::RemoveWindowSubclass(h, Some(watch), ID);
        for p in PROPS { let bar = RemovePropW(h, p); if !bar.is_null() { DestroyWindow(bar as HWND); } }
    }
}

unsafe extern "system" fn watch(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    unsafe {
        if msg == WM_NCDESTROY { undress_bars(h); }
        let done = DefSubclassProc(h, msg, wp, lp);
        if matches!(msg, WM_PAINT | WM_NCPAINT | WM_WINDOWPOSCHANGED | WM_STYLECHANGED | WM_VSCROLL | WM_HSCROLL | WM_MOUSEWHEEL | WM_KEYDOWN) {
            for down in [false, true] { follow(h, down); }
        }
        done
    }
}

unsafe fn numbers(h: HWND, down: bool) -> SCROLLINFO {
    let mut i = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_RANGE | SIF_PAGE | SIF_POS, ..Default::default() };
    unsafe { GetScrollInfo(h, if down { SB_VERT } else { SB_HORZ }, &mut i) };
    i
}

fn geometry(i: &SCROLLINFO, len: i32, s: f32) -> Bar {
    let page = i.nPage.max(1) as i32;
    Bar { top: dip(s, 4), len: len - dip(s, 8), page, max: (i.nMax - i.nMin + 1 - page).max(0), min_thumb: dip(s, 30) }
}

/// The strip of the native bar in screen px: what lies between the inside of the control and its edge.
fn strip(outer: RECT, inner: RECT, down: bool) -> RECT {
    if down { RECT { left: inner.right, bottom: inner.bottom, top: inner.top, right: outer.right } }
    else { RECT { left: inner.left, top: inner.bottom, right: outer.right, bottom: outer.bottom } } // the corner between the two is its own
}

unsafe fn follow(h: HWND, down: bool) {
    unsafe {
        let prop = PROPS[down as usize];
        let mut bar = GetPropW(h, prop) as HWND;
        let style = GetWindowLongW(h, GWL_STYLE) as u32;
        if style & (if down { WS_VSCROLL } else { WS_HSCROLL }) == 0 || style & WS_VISIBLE == 0 {
            if !bar.is_null() { ShowWindow(bar, SW_HIDE); }
            return;
        }
        let parent = GetParent(h);
        if bar.is_null() {
            let (inst, class) = (GetModuleHandleW(null()), wide("wr-scroll-bar"));
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: class.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_ARROW), ..std::mem::zeroed() });
            bar = CreateWindowExW(0, class.as_ptr(), null(), WS_CHILD | WS_CLIPSIBLINGS, 0, 0, 0, 0, parent, null_mut(), inst, null());
            if bar.is_null() { return; }
            let state = State { of: h, down, held: Cell::new(None), over: Cell::new(false), grown: Cell::new(0.0), at: Cell::new(None), shown: Cell::new([-1; 3]) };
            SetWindowLongPtrW(bar, GWLP_USERDATA, Box::into_raw(Box::new(state)) as isize);
            SetPropW(h, prop, bar as _);
        }
        let (mut outer, mut inner, mut at) = (RECT::default(), RECT::default(), POINT::default());
        GetWindowRect(h, &mut outer);
        GetClientRect(h, &mut inner);
        ClientToScreen(h, &mut at);
        OffsetRect(&mut inner, at.x, at.y);
        let edge = if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_CLIENTEDGE != 0 { GetSystemMetrics(SM_CXEDGE) } else { 0 };
        InflateRect(&mut outer, -edge, -edge);
        let mut place = strip(outer, inner, down);
        let mut now = RECT::default();
        GetWindowRect(bar, &mut now);
        if (now.left, now.top, now.right, now.bottom) != (place.left, place.top, place.right, place.bottom) || IsWindowVisible(bar) == 0 {
            MapWindowPoints(null_mut(), parent, (&raw mut place).cast(), 2);
            SetWindowPos(bar, HWND_TOP, place.left, place.top, place.right - place.left, place.bottom - place.top, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        let i = numbers(h, down);
        let Some(s) = state(bar) else { return };
        let shown = [i.nPos, i.nMax, i.nPage as i32];
        if s.shown.replace(shown) != shown { InvalidateRect(bar, null(), 0); }
    }
}

unsafe fn state<'a>(bar: HWND) -> Option<&'a State> { unsafe { (GetWindowLongPtrW(bar, GWLP_USERDATA) as *const State).as_ref() } }

unsafe fn class_of(h: HWND) -> String {
    let mut b = [0u16; 32];
    let n = unsafe { GetClassNameW(h, b.as_mut_ptr(), 32) };
    String::from_utf16_lossy(&b[..n.max(0) as usize]).to_ascii_lowercase()
}

/// Scrolls the control to a position in the unit of its native bar.
unsafe fn go(h: HWND, down: bool, now: i32, to: i32) {
    if to == now { return; }
    unsafe {
        match class_of(h).as_str() {
            // a list asks its native bar where the thumb is held, which nobody holds
            "syslistview32" => {
                let mut r = RECT { left: LVIR_BOUNDS as i32, ..Default::default() };
                SendMessageW(h, LVM_GETITEMRECT, SendMessageW(h, LVM_GETTOPINDEX, 0, 0) as usize, &mut r as *mut _ as isize);
                let (x, y) = if down { (0, (to - now) * (r.bottom - r.top).max(1)) } else { (to - now, 0) };
                SendMessageW(h, LVM_SCROLL, x as usize, y as isize);
            }
            "richedit50w" => {
                let other = numbers(h, !down).nPos;
                let p = if down { POINT { x: other, y: to } } else { POINT { x: to, y: other } };
                SendMessageW(h, EM_SETSCROLLPOS, 0, &p as *const _ as isize);
            }
            _ => {
                let msg = if down { WM_VSCROLL } else { WM_HSCROLL };
                SendMessageW(h, msg, (to as usize & 0xffff) << 16 | SB_THUMBTRACK as usize, 0);
                SendMessageW(h, msg, SB_ENDSCROLL as usize, 0);
            }
        }
        follow(h, down);
    }
}

unsafe extern "system" fn proc(bar: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let Some(s) = state(bar) else { return DefWindowProcW(bar, msg, wp, lp) };
        let (h, down, scale) = (s.of, s.down, scale(bar));
        let mut c = RECT::default();
        GetClientRect(bar, &mut c);
        // the corner of the two bars belongs to the one across, but its thumb stops before it
        let corner = if !down && GetWindowLongW(h, GWL_STYLE) as u32 & WS_VSCROLL != 0 { GetSystemMetrics(SM_CXVSCROLL) } else { 0 };
        let len = if down { c.bottom } else { c.right - corner };
        let along = if down { (lp >> 16) as i16 } else { lp as i16 } as i32;
        let i = numbers(h, down);
        let (now, shape) = (i.nPos - i.nMin, geometry(&i, len, scale));
        match msg {
            WM_ERASEBKGND => return 1,
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(bar, &mut ps);
                let (held, grown) = (s.held.get().is_some(), s.grown.get());
                buffered(dc, c, |dc| {
                    fill(dc, c, pal().bg);
                    let Some((from, to)) = shape.thumb(now) else { return };
                    let thick = dip(scale, 2).max(2) + (dip(scale, 4) as f32 * grown).round() as i32;
                    let far = if down { c.right } else { c.bottom } - dip(scale, 4);
                    let r = if down { RECT { left: far - thick, right: far, top: from, bottom: to } } else { RECT { left: from, right: to, top: far - thick, bottom: far } };
                    winui::round(dc, r, mix(pal().bg, pal().text, if held { 0.45 } else { 0.54 }), thick);
                });
                EndPaint(bar, &ps);
                return 0;
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                match shape.press(now, along) {
                    Some(Press::Grab(at)) => { s.held.set(Some(at)); SetCapture(bar); }
                    Some(Press::Page(to)) => go(h, down, i.nPos, to + i.nMin),
                    None => {}
                }
                InvalidateRect(bar, null(), 0);
                return 0;
            }
            WM_MOUSEMOVE => {
                if let Some(at) = s.held.get() { go(h, down, i.nPos, shape.drag(at, along) + i.nMin); }
                if !s.over.get() {
                    TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: bar, dwHoverTime: 0 });
                    grow(bar, s, true);
                }
                return 0;
            }
            WM_MOUSELEAVE if s.held.get().is_none() => { grow(bar, s, false); return 0; }
            WM_LBUTTONUP if s.held.get().is_some() => { ReleaseCapture(); return 0; }
            WM_CAPTURECHANGED => {
                s.held.set(None);
                let mut p = POINT::default();
                GetCursorPos(&mut p);
                if WindowFromPoint(p) != bar { grow(bar, s, false); }
                InvalidateRect(bar, null(), 0);
                return 0;
            }
            WM_TIMER if wp == GROW => {
                let step = s.at.replace(Some(Instant::now())).map_or(0.0, |t| t.elapsed().as_secs_f32() * 1000.0 / GROW_MS);
                let (now, over) = (s.grown.get(), s.over.get());
                s.grown.set(if over { (now + step).min(1.0) } else { (now - step).max(0.0) });
                if s.grown.get() != over as i32 as f32 { crate::frames::next(bar, GROW); } else { s.at.set(None); }
                InvalidateRect(bar, null(), 0);
                return 0;
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => return SendMessageW(h, msg, wp, lp),
            WM_NCDESTROY => {
                SetWindowLongPtrW(bar, GWLP_USERDATA, 0);
                drop(Box::from_raw((s as *const State).cast_mut()));
            }
            _ => {}
        }
        DefWindowProcW(bar, msg, wp, lp)
    }
}

fn grow(bar: HWND, s: &State, over: bool) {
    s.over.set(over);
    let target = over as i32 as f32;
    if s.grown.get() == target { return; }
    if !crate::motion::enabled() {
        s.grown.set(target);
        unsafe { InvalidateRect(bar, null(), 0) };
        return;
    }
    s.at.set(Some(Instant::now()));
    unsafe { crate::frames::next(bar, GROW) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_corner_goes_to_the_bar_across() {
        let (outer, inner) = (RECT { left: 0, top: 0, right: 100, bottom: 80 }, RECT { left: 0, top: 0, right: 83, bottom: 63 });
        let r = |r: RECT| (r.left, r.top, r.right, r.bottom);
        assert_eq!((r(strip(outer, inner, true)), r(strip(outer, inner, false))), ((83, 0, 100, 63), (0, 63, 100, 80)));
    }

    #[test]
    fn the_thumb_ends_where_the_view_ends() {
        let i = SCROLLINFO { nMin: 0, nMax: 99, nPage: 20, ..Default::default() };
        let b = geometry(&i, 208, 1.0);
        assert_eq!((b.max, b.thumb(0).unwrap().0, b.thumb(80).unwrap().1), (80, 4, 204));
    }
}
