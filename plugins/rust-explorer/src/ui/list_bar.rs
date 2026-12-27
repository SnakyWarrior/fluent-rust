//! The file list's scrollbar in the Windows 11 layout: a window of our own right over the native one, whose column stays black on glass.
//! The list keeps its own bar and its numbers; this one shows them, thin, and wider under the pointer, and scrolls the list.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{*, WM_MOUSELEAVE};
use winrust_common::scrollbar::{Bar, Press};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};

thread_local! {
    static HELD: Cell<Option<i32>> = const { Cell::new(None) }; // the thumb is dragged, held this far below its top
    static OVER: Cell<bool> = const { Cell::new(false) };
}

const LIST: windows_sys::core::PCWSTR = windows_sys::w!("wr-list");
const BAR: windows_sys::core::PCWSTR = windows_sys::w!("wr-bar");
const SHOWN: windows_sys::core::PCWSTR = windows_sys::w!("wr-shown");

/// Follows the list after any message that can move, resize or scroll it.
pub(super) unsafe fn follow(list: HWND, msg: u32) {
    if !matches!(msg, WM_PAINT | WM_NCPAINT | WM_WINDOWPOSCHANGED | WM_STYLECHANGED | WM_VSCROLL | WM_NCDESTROY) { return; }
    let mut bar = GetPropW(list, BAR) as HWND;
    if msg == WM_NCDESTROY {
        if !bar.is_null() { RemovePropW(list, BAR); DestroyWindow(bar); }
        return;
    }
    let style = GetWindowLongW(list, GWL_STYLE) as u32;
    let on = win11::enabled() && !desk() && style & WS_VSCROLL != 0 && style & WS_VISIBLE != 0;
    if !on {
        if !bar.is_null() { ShowWindow(bar, SW_HIDE); }
        return;
    }
    let parent = GetParent(list);
    if bar.is_null() {
        let inst = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(ptr::null());
        let class = w("RxListBar");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: class.as_ptr(), hCursor: LoadCursorW(0 as _, IDC_ARROW), ..std::mem::zeroed() });
        bar = CreateWindowExW(0, class.as_ptr(), ptr::null(), WS_CHILD | WS_CLIPSIBLINGS, 0, 0, 0, 0, parent, 0 as _, inst, ptr::null());
        if bar.is_null() { return; }
        SetPropW(bar, LIST, list as _);
        SetPropW(list, BAR, bar as _);
        SetWindowLongW(list, GWL_STYLE, (GetWindowLongW(list, GWL_STYLE) as u32 | WS_CLIPSIBLINGS) as i32);
    }
    let (mut o, mut c, mut at) = (RECT::default(), RECT::default(), POINT::default());
    GetWindowRect(list, &mut o);
    GetClientRect(list, &mut c);
    ClientToScreen(list, &mut at);
    let mut place = RECT { left: at.x + c.right, ..o };
    MapWindowPoints(ptr::null_mut(), parent, (&raw mut place).cast(), 2);
    let mut now = RECT::default();
    GetWindowRect(bar, &mut now);
    MapWindowPoints(ptr::null_mut(), parent, (&raw mut now).cast(), 2);
    let same = (now.left, now.top, now.right, now.bottom) == (place.left, place.top, place.right, place.bottom);
    if !same || IsWindowVisible(bar) == 0 || GetWindow(list, GW_HWNDPREV).is_null() {
        SetWindowPos(bar, HWND_TOP, place.left, place.top, place.right - place.left, place.bottom - place.top, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
    // painted again only when the thumb has moved
    let i = numbers(list);
    let sign = (i.nPos as isize) << 32 ^ (i.nMax as isize) << 8 ^ i.nPage as isize | 1;
    if GetPropW(bar, SHOWN) as isize != sign {
        SetPropW(bar, SHOWN, sign as _);
        InvalidateRect(bar, ptr::null(), 0);
    }
}

unsafe fn numbers(list: HWND) -> SCROLLINFO {
    let mut i = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_RANGE | SIF_PAGE | SIF_POS, ..Default::default() };
    GetScrollInfo(list, SB_VERT, &mut i);
    i
}

fn geometry(i: &SCROLLINFO, high: i32) -> Bar {
    let page = i.nPage.max(1) as i32;
    Bar { top: sc(6), len: high - sc(12), page, max: (i.nMax - i.nMin + 1 - page).max(0), min_thumb: sc(32) }
}

/// Scrolls to a position in the native bar's unit: rows in the details view, pixels in the others and in groups.
unsafe fn go(list: HWND, now: i32, to: i32) {
    let rows = SendMessageW(list, LVM_GETVIEW, 0, 0) == LV_VIEW_DETAILS as isize && SendMessageW(list, LVM_ISGROUPVIEWENABLED, 0, 0) == 0;
    let unit = if rows {
        let mut r = RECT { left: LVIR_BOUNDS as i32, ..Default::default() };
        SendMessageW(list, LVM_GETITEMRECT, SendMessageW(list, LVM_GETTOPINDEX, 0, 0) as usize, &mut r as *mut _ as isize);
        (r.bottom - r.top).max(1)
    } else { 1 };
    if to != now { SendMessageW(list, LVM_SCROLL, 0, ((to - now) * unit) as isize); }
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let list = GetPropW(h, LIST) as HWND;
    let y = (lp >> 16) as i16 as i32;
    let mut c = RECT::default();
    GetClientRect(h, &mut c);
    match m {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let wdc = BeginPaint(h, &mut ps);
            let dc = CreateCompatibleDC(wdc);
            let bmp = CreateCompatibleBitmap(wdc, c.right.max(1), c.bottom.max(1));
            let old = SelectObject(dc, bmp);
            let bg = pal().bg;
            fill_rect_solid(dc, &c, bg);
            let i = numbers(list);
            if let Some((top, bottom)) = geometry(&i, c.bottom).thumb(i.nPos - i.nMin) {
                let wide = if OVER.get() || HELD.get().is_some() { sc(6) } else { sc(2).max(2) };
                let right = c.right - sc(4);
                let ink = winrust_common::style::mix(bg, pal().text, if HELD.get().is_some() { 0.45 } else { 0.54 });
                fill(dc, rc(right - wide, top, right, bottom), ink, wide);
            }
            BitBlt(wdc, 0, 0, c.right, c.bottom, dc, 0, 0, SRCCOPY);
            win11_look::clear_alpha(wdc, c);
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
            EndPaint(h, &ps);
            return 0;
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let i = numbers(list);
            let now = i.nPos - i.nMin;
            smooth_scroll::cancel(list);
            match geometry(&i, c.bottom).press(now, y) {
                Some(Press::Grab(at)) => { HELD.set(Some(at)); SetCapture(h); }
                Some(Press::Page(to)) => go(list, now, to),
                None => {}
            }
            InvalidateRect(h, ptr::null(), 0);
            return 0;
        }
        WM_MOUSEMOVE => {
            if let Some(at) = HELD.get() {
                let i = numbers(list);
                go(list, i.nPos - i.nMin, geometry(&i, c.bottom).drag(at, y));
            }
            if !OVER.replace(true) {
                TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
                InvalidateRect(h, ptr::null(), 0);
            }
            return 0;
        }
        WM_LBUTTONUP => { ReleaseCapture(); return 0; }
        WM_CAPTURECHANGED => { HELD.set(None); InvalidateRect(h, ptr::null(), 0); }
        WM_MOUSELEAVE => { OVER.set(false); InvalidateRect(h, ptr::null(), 0); }
        WM_MOUSEWHEEL => return SendMessageW(list, m, wp, lp),
        _ => {}
    }
    DefWindowProcW(h, m, wp, lp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thumb_reaches_the_last_row() {
        crate::ui::set_dpi(96);
        let i = SCROLLINFO { nMin: 0, nMax: 118, nPage: 20, ..Default::default() };
        let b = geometry(&i, 600);
        assert_eq!((b.max, b.top, b.len), (99, 6, 588), "119 rows, 20 in view");
        assert_eq!(b.thumb(99).map(|t| t.1), Some(594));
        assert_eq!(b.drag(0, 10_000), 99);
        assert!(geometry(&SCROLLINFO { nMax: 9, nPage: 20, ..Default::default() }, 600).thumb(0).is_none());
    }
}
