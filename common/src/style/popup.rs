//! The window of a native popup menu as WinUI's: glass where Windows' "Transparency effects" are on, round corners, no light frame.
use super::{fluent::glass_over, mix, pal, style, transparency};
use std::{cell::Cell, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*},
    System::Threading::GetCurrentThreadId,
    UI::WindowsAndMessaging::*,
};

const MN_GETHMENU: u32 = 0x01E1;
const MN_SELECTITEM: u32 = 0x01E5;
const MN_BUTTONDOWN: u32 = 0x01ED;
const MN_BUTTONUP: u32 = 0x01EF;
const DRESSED: windows_sys::core::PCWSTR = windows_sys::w!("winrust_menu");

/// Whether menus lie on glass now.
pub fn menu_glass() -> bool { style().is_win11() && transparency() && super::atmos::current().is_none() }

/// The solid surface of a menu, a step above the window's.
pub fn menu_ground() -> u32 {
    if !style().is_win11() || super::atmos::current().is_some() { pal().bg } else if style().light() { 0x00F9_F9F9 } else { 0x002C_2C2C }
}

/// The colours of what floats over the screen without a glass of its own: the ground of the menus and what stands out from it.
pub fn float_pal() -> super::Pal {
    let p = *pal();
    if !style().is_win11() || super::atmos::current().is_some() { return p; }
    let (tint, alpha) = glass_over(menu_ground());
    let bg = if menu_glass() { mix(menu_ground(), tint, alpha as f32 / 255.0) } else { menu_ground() }; // as the glass looks over nothing
    super::Pal { bg, line: mix(bg, p.text, 0.12), hover: mix(bg, p.text, 0.06), active: mix(bg, p.text, 0.09), dim: mix(bg, p.text, 0.86), ..p }
}

/// The brush for the parts of a menu no row covers: black is clear on glass. The caller deletes it after the menu.
pub fn menu_brush() -> HBRUSH { unsafe { CreateSolidBrush(if menu_glass() { 0 } else { menu_ground() }) } }

/// Paints a row of a menu: `paint` gets a DC, the row's place in it and the ground to paint on. With `glass` the ground is clear afterwards.
///
/// # Safety
/// `dc` is a valid DC.
pub unsafe fn on_glass(dc: HDC, r: RECT, glass: bool, paint: impl FnOnce(HDC, RECT, u32)) {
    let (ground, w, h) = (menu_ground(), r.right - r.left, r.bottom - r.top);
    if !glass || w <= 0 || h <= 0 { return paint(dc, r, ground); }
    unsafe {
        let mem = CreateCompatibleDC(dc);
        let bmp = CreateCompatibleBitmap(dc, w, h);
        let old = SelectObject(mem, bmp);
        let own = RECT { left: 0, top: 0, right: w, bottom: h };
        fill(mem, own, ground);
        paint(mem, own, ground);
        SetViewportOrgEx(mem, -r.left, -r.top, null_mut());
        super::blit_clear(dc, mem, r, ground, 0);
        SelectObject(mem, old);
        DeleteObject(bmp);
        DeleteDC(mem);
    }
}

/// Gives the open popup that shows `menu` WinUI's look: `glass` (see `menu_glass`), round corners and a ground in place of Windows' frame.
///
/// # Safety
/// Call it on the thread the menu is open on.
pub unsafe fn dress_menu(menu: HMENU, glass: bool) {
    unsafe {
        let hwnd = window_of(menu);
        // one that slides out from its button is dressed when it has arrived
        if !hwnd.is_null() && !super::hang::begin(hwnd) && dress(hwnd, glass) { menu_rim(hwnd); }
    }
}

/// The open popup of this thread that shows `menu`, or null.
pub(super) unsafe fn window_of(menu: HMENU) -> HWND {
    unsafe extern "system" fn visit(hwnd: HWND, found: LPARAM) -> i32 {
        unsafe {
            let found = &mut *(found as *mut (HMENU, HWND));
            if is_popup(hwnd) && SendMessageW(hwnd, MN_GETHMENU, 0, 0) == found.0 as isize { found.1 = hwnd; }
            found.1.is_null() as i32
        }
    }
    let mut found: (HMENU, HWND) = (menu, null_mut());
    unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(visit), &raw mut found as LPARAM) };
    found.1
}

/// The same for a window that stands in for a popup. True: it was not so before. A menu lets less through than a panel: its small text
/// lies right over whatever is behind.
///
/// # Safety
/// `hwnd` is a window of this process.
pub unsafe fn dress(hwnd: HWND, glass: bool) -> bool {
    let (tint, alpha) = glass_over(menu_ground());
    let alpha = if super::fluent::chosen().0.is_some() { alpha } else { alpha.max(0xB8) }; // a chosen one is for all alike
    let want = if glass { 1 << 32 | tint as isize | (alpha as isize) << 24 } else { 1 };
    unsafe {
        if GetPropW(hwnd, DRESSED) as isize == want { return false; }
        SetPropW(hwnd, DRESSED, want as _); // first: Windows has the frame painted again before the glass is there
        super::set_glass(hwnd, tint, glass.then_some(alpha));
        let round: u32 = if style().square() { 1 } else { 2 }; // DWMWCP_DONOTROUND, DWMWCP_ROUND
        DwmSetWindowAttribute(hwnd, 33, (&raw const round).cast(), 4); // DWMWA_WINDOW_CORNER_PREFERENCE
    }
    true
}

/// Gives a popup its look anew, though nothing of it changed.
pub(super) unsafe fn redress(hwnd: HWND, glass: bool) {
    unsafe {
        RemovePropW(hwnd, DRESSED);
        dress(hwnd, glass);
        menu_rim(hwnd);
    }
}

/// Whether `dress` put this popup on glass.
pub(super) unsafe fn on_clear(hwnd: HWND) -> bool { unsafe { GetPropW(hwnd, DRESSED) as isize > 1 } }

unsafe fn is_popup(hwnd: HWND) -> bool {
    let mut class = [0u16; 8];
    let n = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), 8) };
    n == 6 && class[..6].iter().zip(b"#32768").all(|(&a, &b)| a == b as u16)
}

pub(super) unsafe fn fill(dc: HDC, r: RECT, c: u32) {
    unsafe {
        let b = CreateSolidBrush(c);
        FillRect(dc, &r, b);
        DeleteObject(b);
    }
}

thread_local! { static POPUP: Cell<isize> = const { Cell::new(0) }; }

/// While it lives, Windows does not paint its frame back over the popups `dress_menu` has seen to on this thread.
pub struct MenuFrame(HHOOK);

impl MenuFrame {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self { Self(unsafe { SetWindowsHookExW(WH_CBT, Some(created), null_mut(), GetCurrentThreadId()) }) }
}

impl Drop for MenuFrame {
    fn drop(&mut self) { unsafe { UnhookWindowsHookEx(self.0) }; }
}

unsafe extern "system" fn created(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if code == HCBT_CREATEWND as i32 && is_popup(wp as HWND) {
            // the compositor's soft shadow is enough: the class has an old hard one beside it
            SetClassLongPtrW(wp as HWND, GCL_STYLE, GetClassLongPtrW(wp as HWND, GCL_STYLE) as isize & !(CS_DROPSHADOW as isize));
            // a program may keep a frame for all its menus while `popup` brings one of its own: the second must not take the first for Windows'
            let ours = popup_proc as *const () as isize;
            if GetWindowLongPtrW(wp as HWND, GWLP_WNDPROC) != ours { POPUP.set(SetWindowLongPtrW(wp as HWND, GWLP_WNDPROC, ours)); }
        }
        CallNextHookEx(null_mut(), code, wp, lp)
    }
}

pub(super) type Proc = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

unsafe extern "system" fn popup_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let dressed = !GetPropW(h, DRESSED).is_null();
        if msg == WM_NCPAINT && dressed {
            menu_rim(h);
            return 0;
        }
        let done = CallWindowProcW(Some(std::mem::transmute::<isize, Proc>(POPUP.get())), h, msg, wp, lp);
        if dressed && matches!(msg, WM_TIMER | MN_SELECTITEM | MN_BUTTONDOWN | MN_BUTTONUP) && band(h) > 8 { menu_rim(h); } // the rows may have moved
        done
    }
}

/// How high the popup's frame is over its rows: more than a rim where it has arrows, because the menu is taller than the screen.
pub(super) unsafe fn band(h: HWND) -> i32 {
    let (mut w, mut at) = (RECT::default(), POINT::default());
    unsafe {
        GetWindowRect(h, &mut w);
        ClientToScreen(h, &mut at);
    }
    at.y - w.top
}

/// The arrows of a menu taller than the screen, in the bands over and under its rows; each fades where nothing more follows.
unsafe fn arrows(dc: HDC, w: RECT, c: RECT, at: POINT, h: HWND) {
    let (rim, top, wide, high) = (at.x - w.left, at.y - w.top, w.right - w.left, w.bottom - w.top);
    unsafe {
        let menu = SendMessageW(h, MN_GETHMENU, 0, 0) as HMENU;
        let hit = |y| MenuItemFromPoint(null_mut(), menu, POINT { x: at.x + c.right / 2, y: at.y + y });
        let more = [hit(1) > 0, hit(c.bottom - 2) < GetMenuItemCount(menu) - 1];
        let f = font((top - rim) as f32 / 16.0, 10, super::icon_face());
        for (i, sign) in [0xE70E_u16, 0xE70D].into_iter().enumerate() {
            let y = if i == 0 { rim } else { top + c.bottom };
            let place = RECT { left: rim, right: wide - rim, top: y, bottom: (y + top - rim).min(high) };
            on_glass(dc, place, GetPropW(h, DRESSED) as isize > 1, |dc, mut r, ground| {
                let old = SelectObject(dc, f);
                SetBkMode(dc, TRANSPARENT as i32);
                fill(dc, r, ground);
                SetTextColor(dc, super::mix(ground, pal().text, if more[i] { 0.77 } else { 0.2 }));
                DrawTextW(dc, &sign, 1, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                SelectObject(dc, old);
            });
        }
        DeleteObject(f);
    }
}

/// The same arrows on a picture of the popup.
pub(super) unsafe fn print_arrows(dc: HDC, h: HWND) {
    unsafe {
        let (mut w, mut c, mut at) = (RECT::default(), RECT::default(), POINT::default());
        GetWindowRect(h, &mut w);
        GetClientRect(h, &mut c);
        ClientToScreen(h, &mut at);
        arrows(dc, w, c, at, h);
    }
}

/// The popup's own frame is a light rim: the menu's ground goes there instead.
///
/// # Safety
/// `h` is a popup of this thread.
pub unsafe fn menu_rim(h: HWND) {
    unsafe {
        let (mut w, mut c, mut at) = (RECT::default(), RECT::default(), POINT::default());
        GetWindowRect(h, &mut w);
        GetClientRect(h, &mut c);
        ClientToScreen(h, &mut at);
        let dc = GetWindowDC(h);
        let (x, y) = (at.x - w.left, at.y - w.top);
        ExcludeClipRect(dc, x, y, x + c.right, y + c.bottom);
        fill(dc, RECT { left: 0, top: 0, right: w.right - w.left, bottom: w.bottom - w.top }, if GetPropW(h, DRESSED) as isize > 1 { 0 } else { menu_ground() });
        if y > 8 { arrows(dc, w, c, at, h); }
        ReleaseDC(h, dc);
    }
}

/// A menu's font, `px` at 100%.
pub(super) fn font(scale: f32, px: i32, face: &str) -> HFONT {
    let name: Vec<u16> = face.encode_utf16().chain([0]).collect();
    unsafe { CreateFontW(-(px as f32 * scale).round() as i32, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, name.as_ptr()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_frames_on_one_thread_do_not_call_each_other_for_ever() {
        let _both = (MenuFrame::new(), MenuFrame::new());
        unsafe {
            let h = CreateWindowExW(0, windows_sys::w!("#32768"), std::ptr::null(), WS_POPUP, 0, 0, 9, 9, null_mut(), null_mut(), null_mut(), std::ptr::null());
            assert!(!h.is_null());
            assert_ne!(POPUP.get(), popup_proc as *const () as isize);
            DestroyWindow(h);
        }
    }
}
