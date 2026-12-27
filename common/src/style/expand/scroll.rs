//! The size of a menu whose submenus unfold, and one taller than the screen: the wheel moves its rows, which Windows does only while the pointer rests on an arrow.
use std::{cell::Cell, ptr::{null, null_mut}};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::*,
};

const MN_SIZEWINDOW: u32 = 0x01E2;
const MN_BUTTONDOWN: u32 = 0x01ED;
const MN_BUTTONUP: u32 = 0x01EF;
const UP_ARROW: usize = 0xFFFF_FFFD;
const DOWN_ARROW: usize = 0xFFFF_FFFC;

thread_local! { static TURNED: Cell<i32> = const { Cell::new(0) }; } // what is left of a notch

/// Rows to move for a turn of the wheel, `lines` a notch, and what stays for the next: a fine wheel sends parts of a notch.
fn rows(left: i32, delta: i32, lines: i32) -> (i32, i32) {
    let all = if left.signum() * delta.signum() < 0 { delta } else { left + delta };
    let n = all * lines / 120;
    (n, all - n * 120 / lines)
}

/// The first and last row in view, and whether there are rows the popup has no room for.
unsafe fn view(hwnd: HWND, menu: HMENU) -> (i32, i32, bool) {
    unsafe {
        let (mut c, mut at) = (RECT::default(), POINT::default());
        GetClientRect(hwnd, &mut c);
        ClientToScreen(hwnd, &mut at);
        let hit = |y| MenuItemFromPoint(null_mut(), menu, POINT { x: at.x + c.right / 2, y: at.y + y });
        let (first, last) = (hit(1), hit(c.bottom - 2));
        (first, last, first >= 0 && last >= 0 && (first > 0 || last < GetMenuItemCount(menu) - 1))
    }
}

/// The most a menu's rows may take in height, over that it scrolls; 0: the screen.
pub(super) unsafe fn limit(menu: HMENU, high: i32) {
    let info = MENUINFO { cbSize: size_of::<MENUINFO>() as u32, fMask: MIM_MAXHEIGHT, cyMax: high as u32, ..Default::default() };
    unsafe { SetMenuInfo(menu, &info) };
}

/// The height of a menu that needs `need`, with `room` from its top edge to the end of the screen: it stays where it is and scrolls, unless
/// that would leave it less than `least`.
fn height(need: i32, room: i32, least: i32) -> i32 { need.min(room.max(least)) }

/// Has Windows size the popup by its rows: width, height, and the height of the rows.
unsafe fn size(hwnd: HWND) -> (i32, i32, i32) {
    unsafe {
        let (mut r, mut c) = (RECT::default(), RECT::default());
        SendMessageW(hwnd, MN_SIZEWINDOW, 1, 0);
        GetWindowRect(hwnd, &mut r);
        GetClientRect(hwnd, &mut c);
        (r.right - r.left, r.bottom - r.top, c.bottom)
    }
}

/// Gives the popup all the height its rows now need, wherever the screen ends.
pub(super) unsafe fn grow(hwnd: HWND, menu: HMENU) {
    unsafe {
        limit(menu, 0);
        size(hwnd);
    }
}

/// Puts the grown popup back where its top left corner was (`was`), as high as there is room.
pub(super) unsafe fn fit(hwnd: HWND, menu: HMENU, was: RECT) {
    unsafe {
        let mut mon = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(MonitorFromRect(&was, MONITOR_DEFAULTTONEAREST), &mut mon);
        let work = mon.rcWork;
        let (mut w, mut h, rows) = size(hwnd);
        let most = height(h, work.bottom - was.top, (work.bottom - work.top) / 3);
        if most < h {
            limit(menu, most - if long(hwnd) { 6 } else { h - rows }); // 6: Windows' rim, without the arrows
            (w, h, _) = size(hwnd);
        }
        let x = was.left.min(work.right - w).max(work.left);
        let y = was.top.min(work.bottom - h).max(work.top);
        SetWindowPos(hwnd, null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        RedrawWindow(hwnd, null(), null_mut(), RDW_INVALIDATE | RDW_UPDATENOW | RDW_FRAME);
    }
}

/// Whether the popup scrolls: Windows makes room for its arrows then.
pub(super) unsafe fn long(hwnd: HWND) -> bool { unsafe { crate::style::popup::band(hwnd) > 8 } }

/// Moves by rows, down when positive.
unsafe fn go(hwnd: HWND, n: i32) {
    let arrow = if n > 0 { DOWN_ARROW } else { UP_ARROW };
    unsafe {
        for _ in 0..n.abs() { SendMessageW(hwnd, MN_BUTTONDOWN, arrow, 0); }
        if n != 0 { SendMessageW(hwnd, MN_BUTTONUP, arrow, 0); }
    }
}

/// True: the menu moved its rows by the wheel.
pub(super) unsafe fn wheel(hwnd: HWND, menu: HMENU, delta: i32) -> bool {
    unsafe {
        if hwnd.is_null() || !view(hwnd, menu).2 { return false; }
        let mut lines = 3u32;
        SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, (&raw mut lines).cast(), 0);
        let (n, left) = rows(TURNED.get(), delta, lines.clamp(1, 10) as i32);
        TURNED.set(left);
        go(hwnd, -n);
        true
    }
}

/// Brings the rows a submenu has just unfolded into view, as far as its own row stays there.
pub(super) unsafe fn reveal(hwnd: HWND, menu: HMENU, pos: i32, end: i32) {
    for _ in pos..end {
        let (first, last, long) = unsafe { view(hwnd, menu) };
        if !long || last >= end || first >= pos { return; }
        unsafe { go(hwnd, 1) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_stays_where_it_is_as_long_as_there_is_room() {
        assert_eq!((height(300, 700, 400), height(900, 700, 400), height(900, 200, 400), height(300, 200, 400)), (300, 700, 400, 300));
    }

    #[test]
    fn a_fine_wheel_adds_up_to_whole_rows() {
        assert_eq!(rows(0, -120, 3), (-3, 0));
        assert_eq!(rows(0, 30, 3), (0, 30));
        assert_eq!(rows(30, 30, 3), (1, 20));
        assert_eq!(rows(30, -40, 3), (-1, 0), "turned back: the rest is forgotten");
    }
}
