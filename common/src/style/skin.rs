//! The native popup menus of other programs in our look. The program's own menu stays open and does all the work, with its mouse,
//! keyboard and what screen readers see of it; over it lies a window of ours that no click can hit and that shows the same rows.
//! Menus a program paints itself, or puts pictures in, are left as they are.
use super::{float_pal, menu_rows::{Row, SCALE, draw, measure}, popup::fill, style};
use std::{cell::{Cell, RefCell}, ptr::{null, null_mut}};
use windows_sys::{core::PCWSTR, w, Win32::{
    Foundation::*,
    Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Accessibility::{HWINEVENTHOOK, SetWinEventHook}, Controls::*, HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetThreadDpiAwarenessContext}, WindowsAndMessaging::*},
}};

const MN_GETHMENU: u32 = 0x01E1;
const CLASS: PCWSTR = w!("wr-menu-skin");
const LOOK_MS: u32 = 15; // how often the rows are looked at while a menu is open
const PAST: i32 = 1; // ours goes this far past the menu on every side: at the same size its light corners shine through the round of ours

#[derive(PartialEq, Clone)]
struct Line { label: Vec<u16>, at: (i32, i32, i32, i32), kind: u32, state: u32, sub: bool }

struct Skin { popup: HWND, menu: HMENU, over: HWND, place: (i32, i32, i32, i32), lines: Vec<Line> }

thread_local! {
    static OPEN: RefCell<Vec<Skin>> = const { RefCell::new(Vec::new()) };
    static TIMER: Cell<usize> = const { Cell::new(0) }; // runs while a menu is covered
}

fn sides(r: &RECT) -> (i32, i32, i32, i32) { (r.left, r.top, r.right, r.bottom) }

/// What a menu shows, the rows' places counted from the popup's corner; None: not a menu we can show.
unsafe fn read(menu: HMENU, popup: HWND) -> Option<Vec<Line>> {
    unsafe {
        let mut w = RECT::default();
        if GetWindowRect(popup, &mut w) == 0 { return None; }
        let count = GetMenuItemCount(menu);
        if !(1..=200).contains(&count) { return None; }
        let mut out = Vec::with_capacity(count as usize);
        for pos in 0..count as u32 {
            let mut mi = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_FTYPE | MIIM_STATE | MIIM_SUBMENU | MIIM_BITMAP, ..Default::default() };
            if GetMenuItemInfoW(menu, pos, 1, &mut mi) == 0 || mi.fType & (MFT_OWNERDRAW | MFT_BITMAP | MFT_MENUBARBREAK | MFT_MENUBREAK) != 0 || !mi.hbmpItem.is_null() { return None; }
            let mut label = [0u16; 512];
            let n = GetMenuStringW(menu, pos, label.as_mut_ptr(), 512, MF_BYPOSITION).max(0) as usize;
            let mut r = RECT::default();
            if GetMenuItemRect(null_mut(), menu, pos, &mut r) == 0 { return None; }
            if r.top < w.top || r.bottom > w.bottom { return None; } // taller than the screen: Windows' arrows are needed
            OffsetRect(&mut r, -w.left, -w.top);
            out.push(Line { label: label[..n].iter().copied().chain([0]).collect(), at: sides(&r), kind: mi.fType, state: mi.fState, sub: !mi.hSubMenu.is_null() });
        }
        Some(out)
    }
}

/// Whether the rows say anything: a menu whose texts are not to be had is not covered with an empty one.
fn speaks(lines: &[Line]) -> bool { lines.iter().any(|l| l.label.len() > 1) && lines.iter().all(|l| l.label.len() > 1 || l.kind & MFT_SEPARATOR != 0) }

/// Our painter's row states for those of a menu.
fn state(l: &Line) -> u32 {
    [(MFS_HILITE, ODS_SELECTED), (MFS_DISABLED, ODS_DISABLED), (MFS_CHECKED, ODS_CHECKED)].into_iter().filter(|s| l.state & s.0 != 0).map(|s| s.1).sum()
}

unsafe fn paint(over: HWND) {
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let wdc = BeginPaint(over, &mut ps);
        let mut c = RECT::default();
        GetClientRect(over, &mut c);
        OPEN.with_borrow(|all| {
            let Some(s) = all.iter().find(|s| s.over == over) else { return };
            crate::kit::buffered(wdc, c, |dc| {
                let ground = float_pal().bg;
                fill(dc, c, ground);
                let marks = s.lines.iter().any(|l| l.state & MFS_CHECKED != 0);
                let rows: Vec<(RECT, Row, u32)> = s.lines.iter().map(|l| {
                    let (left, top, right, bottom) = l.at;
                    let row = Row::new(l.label.clone(), l.kind & MFT_SEPARATOR != 0, l.sub, l.kind & MFT_RADIOCHECK != 0, marks).aside();
                    (RECT { left, top: top + PAST, right, bottom: bottom + PAST }, row, state(l))
                }).collect();
                // the program's menu has its own size: where our letters are too large for it they are drawn as its own are
                let full = GetDpiForWindow(s.popup).max(48) as f32 / 96.0;
                SCALE.set(full);
                let tight = rows.iter().any(|(r, row, _)| { let (w, h) = measure(over, row); !row.sep && (w as i32 > r.right - r.left || h as i32 * 7 / 8 > r.bottom - r.top) });
                let mut cues = 0;
                SystemParametersInfoW(SPI_GETKEYBOARDCUES, 0, (&raw mut cues).cast(), 0);
                let quiet = if cues == 0 { ODS_NOACCEL } else { 0 }; // the letters for the keyboard are underlined for who asked for it
                if tight { SCALE.set(full * 12.0 / 14.0); }
                for (r, row, state) in &rows { draw(dc, RECT { left: 2 + PAST, right: c.right - 2 - PAST, ..*r }, ground, row, state | quiet, 0); }
            });
        });
        EndPaint(over, &ps);
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => { paint(h); 0 }
            WM_ERASEBKGND => 1,
            WM_NCHITTEST => HTTRANSPARENT as LRESULT,
            _ => DefWindowProcW(h, msg, wp, lp),
        }
    }
}

unsafe fn cover(popup: HWND) {
    unsafe {
        if !style().is_win11() || super::high_contrast() || OPEN.with_borrow(|o| o.iter().any(|s| s.popup == popup)) { return; }
        let mut class = [0u16; 8];
        if GetClassNameW(popup, class.as_mut_ptr(), 8) != 6 || String::from_utf16_lossy(&class[..6]) != "#32768" { return; }
        let mut menu = 0usize;
        if SendMessageTimeoutW(popup, MN_GETHMENU, 0, 0, SMTO_ABORTIFHUNG, 200, &mut menu) == 0 || menu == 0 { return; }
        let menu = menu as HMENU;
        let Some(lines) = read(menu, popup).filter(|l| speaks(l)) else { return };
        let mut r = RECT::default();
        GetWindowRect(popup, &mut r);
        let over = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, CLASS, null(), WS_POPUP,
            r.left - PAST, r.top - PAST, r.right - r.left + 2 * PAST, r.bottom - r.top + 2 * PAST, null_mut(), null_mut(), GetModuleHandleW(null()), null());
        if over.is_null() { return; }
        SetLayeredWindowAttributes(over, 0, 255, LWA_ALPHA);
        let round = 2u32; // DWMWCP_ROUND, as Windows' menus are
        DwmSetWindowAttribute(over, 33, (&raw const round).cast(), 4);
        let edge = float_pal().line;
        DwmSetWindowAttribute(over, 34, (&raw const edge).cast(), 4); // DWMWA_BORDER_COLOR
        OPEN.with_borrow_mut(|o| o.push(Skin { popup, menu, over, place: sides(&r), lines }));
        SetWindowPos(over, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        UpdateWindow(over);
        if TIMER.get() == 0 { TIMER.set(SetTimer(null_mut(), 0, LOOK_MS, None)); }
    }
}

unsafe fn uncover(gone: impl Fn(&Skin) -> bool) {
    let old = OPEN.with_borrow_mut(|o| o.extract_if(.., |s| gone(s)).map(|s| s.over).collect::<Vec<_>>());
    for h in old { unsafe { DestroyWindow(h) }; }
}

/// Follows the open menus: the row under the pointer, one that moved or changed, one that closed without a word.
unsafe fn follow() {
    unsafe {
        uncover(|s| IsWindow(s.popup) == 0 || IsWindowVisible(s.popup) == 0);
        let changed = OPEN.with_borrow_mut(|o| {
            let mut out = vec![];
            for s in o.iter_mut() {
                let mut r = RECT::default();
                GetWindowRect(s.popup, &mut r);
                let Some(lines) = read(s.menu, s.popup) else { continue };
                let moved = std::mem::replace(&mut s.place, sides(&r)) != sides(&r);
                if lines != s.lines || moved { s.lines = lines; out.push((s.over, moved.then_some(r))); }
            }
            out
        });
        for (h, to) in changed { // outside the borrow: moving a window may paint it at once
            if let Some(r) = to { SetWindowPos(h, HWND_TOPMOST, r.left - PAST, r.top - PAST, r.right - r.left + 2 * PAST, r.bottom - r.top + 2 * PAST, SWP_NOACTIVATE); }
            InvalidateRect(h, null(), 0);
            UpdateWindow(h);
        }
        if OPEN.with_borrow(Vec::is_empty) { KillTimer(null_mut(), TIMER.take()); }
    }
}

unsafe extern "system" fn heard(_: HWINEVENTHOOK, event: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) {
    unsafe {
        if event == EVENT_SYSTEM_MENUPOPUPEND { uncover(|s| s.popup == h); }
        // the start may come before the popup has its place; the other comes once it is shown
        if event != EVENT_SYSTEM_MENUPOPUPEND && (event != EVENT_OBJECT_SHOW || object == OBJID_WINDOW) && IsWindowVisible(h) != 0 { cover(h); }
    }
}

/// Endless loop for a thread of topbar.
pub fn menus_loop() {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: GetModuleHandleW(null()), lpszClassName: CLASS, ..Default::default() });
        for (a, b) in [(EVENT_SYSTEM_MENUPOPUPSTART, EVENT_SYSTEM_MENUPOPUPEND), (EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW)] {
            SetWinEventHook(a, b, null_mut(), Some(heard), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        }
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            if m.message == WM_TIMER && m.hwnd.is_null() { follow(); }
            DispatchMessageW(&m); // the hooks are called while GetMessageW waits
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, kind: u32, state: u32) -> Line { Line { label: text.encode_utf16().chain([0]).collect(), at: (0, 0, 10, 10), kind, state, sub: false } }

    #[test]
    fn only_a_menu_with_all_its_words_is_covered() {
        assert!(speaks(&[line("Open", 0, 0), line("", MFT_SEPARATOR, 0)]));
        assert!(!speaks(&[line("Open", 0, 0), line("", 0, 0)]) && !speaks(&[line("", MFT_SEPARATOR, 0)]));
    }

    #[test]
    fn the_states_of_a_row_are_carried_over() {
        assert_eq!(state(&line("a", 0, MFS_HILITE | MFS_CHECKED)), ODS_SELECTED | ODS_CHECKED);
        assert_eq!(state(&line("a", 0, MFS_DISABLED)), ODS_DISABLED);
    }
}
