//! The rows of a program's native popup menus as WinUI's. The menu stays Windows' own, with its keyboard and what screen readers see of it;
//! only the painting is ours. A label may start with the character of a sign (U+E000 to U+F8FF) that is painted before it.
use super::{dress_menu, expand::{self, Expand, Painter}, hang, icon_face, menu_brush, menu_glass, mix, on_glass, pal, popup::{MenuFrame, Proc, fill, font}, sans_face, style, windows_accent};
use std::cell::{Cell, RefCell};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Controls::*, HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI}, WindowsAndMessaging::*},
};

const SIGNS: std::ops::RangeInclusive<u16> = 0xE000..=0xF8FF;

#[repr(C)]
pub(super) struct Row { sig: u32, len: u32, text: *const u16, label: Vec<u16>, sign: u16, pub(super) sep: bool, sub: bool, aside: bool, radio: bool, marks: Cell<bool>, signs: Cell<bool> } // starts as MSAAMENUINFO

impl Row {
    pub(super) fn new(label: Vec<u16>, sep: bool, sub: bool, radio: bool, marks: bool) -> Self {
        let sign = label.first().copied().filter(|c| SIGNS.contains(c)).unwrap_or(0);
        let label = if sign == 0 { label } else { label[1..].to_vec() };
        Self { sig: 0xAA0D_F00D, len: label.len() as u32 - 1, text: label.as_ptr(), label, sign, sep, sub, aside: false, radio, marks: Cell::new(marks), signs: Cell::new(sign != 0) }
    }

    /// A row whose submenu opens beside it.
    pub(super) fn aside(self) -> Self { Self { aside: true, ..self } }
}

/// The size of a row a program paints with `menu_row`; an empty label is a separator.
pub fn menu_row_size(h: HWND, label: &str, marks: bool) -> (u32, u32) {
    SCALE.set(unsafe { GetDpiForWindow(h) }.max(48) as f32 / 96.0);
    unsafe { measure(h, &plain(label, marks)) }
}

/// Paints a row in a popup menu of `d`; `marks`: some row of the menu can be checked.
///
/// # Safety
/// `d` is what WM_DRAWITEM came with.
pub unsafe fn menu_row(d: &DRAWITEMSTRUCT, label: &str, marks: bool) {
    unsafe {
        dress_menu(d.hwndItem as HMENU, menu_glass());
        on_glass(d.hDC, d.rcItem, menu_glass(), |dc, rc, ground| draw(dc, rc, ground, &plain(label, marks), d.itemState, 0));
    }
}

fn plain(label: &str, marks: bool) -> Row { Row::new(label.encode_utf16().chain([0]).collect(), label.is_empty(), false, false, marks) }

thread_local! {
    static ROWS: RefCell<Vec<Box<Row>>> = const { RefCell::new(Vec::new()) };
    static OWNER: Cell<isize> = const { Cell::new(0) };
    pub(super) static SCALE: Cell<f32> = const { Cell::new(1.0) };
}

fn sc(v: i32) -> i32 { (v as f32 * SCALE.get()).round() as i32 }

/// `TrackPopupMenu` for a menu of plain text rows (rows a program paints itself stay its own). Does not destroy the menu.
/// After `hang::under` it hangs from that button instead of standing at (x, y).
///
/// # Safety
/// `menu` is a menu and `owner` a window of this thread.
pub unsafe fn popup(menu: HMENU, flags: u32, x: i32, y: i32, owner: HWND) -> i32 {
    super::menus();
    let button = hang::take();
    let POINT { x, y } = button.map_or(POINT { x, y }, |b| b.point());
    unsafe {
        if !style().is_win11() || super::high_contrast() {
            unsign(menu);
            return hang::track(menu, flags, button, POINT { x, y }, owner);
        }
        let (mut dx, mut dy) = (96, 96);
        GetDpiForMonitor(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST), MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        SCALE.set(dx.max(48) as f32 / 96.0);
        adopt(menu);
        let ground = menu_brush();
        let info = MENUINFO { cbSize: size_of::<MENUINFO>() as u32, fMask: MIM_BACKGROUND | MIM_APPLYTOSUBMENUS, hbrBack: ground, ..Default::default() };
        SetMenuInfo(menu, &info);
        let outer = OWNER.replace(SetWindowLongPtrW(owner, GWLP_WNDPROC, owner_proc as *const () as isize));
        let frame = MenuFrame::new();
        let inside = Expand::new(menu, owner, SCALE.get(), PAINTER);
        let picked = hang::track(menu, flags | TPM_NOANIMATION, button, POINT { x, y }, owner);
        let picked = inside.as_ref().map_or(picked, |e| e.picked(picked));
        drop(inside);
        drop(frame);
        SetWindowLongPtrW(owner, GWLP_WNDPROC, OWNER.replace(outer));
        DeleteObject(ground);
        ROWS.take();
        picked
    }
}

/// Takes the signs off the labels of a menu Windows paints.
unsafe fn unsign(menu: HMENU) {
    unsafe {
        for pos in 0..GetMenuItemCount(menu).max(0) as u32 {
            let sub = GetSubMenu(menu, pos as i32);
            if !sub.is_null() { unsign(sub); }
            let mut text = [0u16; 256];
            if GetMenuStringW(menu, pos, text.as_mut_ptr(), 256, MF_BYPOSITION) == 0 || !SIGNS.contains(&text[0]) { continue; }
            let mi = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_STRING, dwTypeData: text[1..].as_mut_ptr(), ..Default::default() };
            SetMenuItemInfoW(menu, pos, 1, &mi);
        }
    }
}

unsafe fn no_menu(_: HMENU, _: std::ops::Range<u32>) {}
const PAINTER: Painter = Painter {
    name: |data| row(ODT_MENU, data).filter(|r| !r.sep && !r.sub).map(|r| (String::from_utf16_lossy(parts(&r.label).0).replace('&', ""), r.sign != 0)),
    sign: |dc, at, data, on| unsafe {
        let Some(r) = row(ODT_MENU, data) else { return };
        let f = font(SCALE.get(), 16, icon_face());
        let old = SelectObject(dc, f);
        text(dc, &[r.sign], at, if on { pal().text } else { mix(super::menu_ground(), pal().text, 0.36) }, DT_CENTER);
        SelectObject(dc, old);
        DeleteObject(f);
    },
    filled: no_menu,
    changed: hang::renew,
    inset: 2,
};

/// Makes the plain rows of a menu and its submenus ours to paint.
unsafe fn adopt(menu: HMENU) {
    let mut added: Vec<Box<Row>> = Vec::new();
    unsafe {
        for pos in 0..GetMenuItemCount(menu).max(0) as u32 {
            let mut mi = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_FTYPE | MIIM_DATA | MIIM_STATE | MIIM_SUBMENU | MIIM_STRING, ..Default::default() };
            if GetMenuItemInfoW(menu, pos, 1, &mut mi) == 0 { continue; }
            if !mi.hSubMenu.is_null() { adopt(mi.hSubMenu); }
            if mi.fType & (MFT_OWNERDRAW | MFT_BITMAP) != 0 { continue; }
            let mut label = vec![0u16; mi.cch as usize + 1];
            if mi.cch > 0 { GetMenuStringW(menu, pos, label.as_mut_ptr(), label.len() as i32, MF_BYPOSITION); }
            let row = Box::new(Row::new(label, mi.fType & MFT_SEPARATOR != 0, !mi.hSubMenu.is_null(), mi.fType & MFT_RADIOCHECK != 0, mi.fState & MFS_CHECKED != 0));
            mi.fMask = MIIM_FTYPE | MIIM_DATA;
            mi.fType |= MFT_OWNERDRAW;
            mi.dwItemData = &*row as *const Row as usize;
            if SetMenuItemInfoW(menu, pos, 1, &mi) != 0 { added.push(row); }
        }
    }
    let marks = added.iter().any(|r| r.marks.get()); // every row leaves room for the mark of one
    let signs = added.iter().any(|r| r.sign != 0);
    added.iter().for_each(|r| { r.marks.set(marks); r.signs.set(signs); });
    ROWS.with_borrow_mut(|r| r.append(&mut added));
}

fn row(ctl: u32, data: usize) -> Option<&'static Row> {
    let p = (ctl == ODT_MENU).then(|| ROWS.with_borrow(|v| v.iter().map(|r| &raw const **r).find(|&r| r as usize == data)))??;
    Some(unsafe { &*p }) // boxed: it stays where it is until `popup` returns
}

unsafe extern "system" fn owner_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_MEASUREITEM | WM_DRAWITEM if expand::line_message(msg, lp) => return 1,
            WM_MEASUREITEM => {
                let m = &mut *(lp as *mut MEASUREITEMSTRUCT);
                if let Some(r) = row(m.CtlType, m.itemData) {
                    (m.itemWidth, m.itemHeight) = measure(h, r);
                    return 1;
                }
            }
            WM_DRAWITEM => {
                let d = &*(lp as *const DRAWITEMSTRUCT);
                if let Some(r) = row(d.CtlType, d.itemData) {
                    dress_menu(d.hwndItem as HMENU, menu_glass());
                    on_glass(d.hDC, d.rcItem, menu_glass(), |dc, rc, ground| draw(dc, rc, ground, r, d.itemState, d.itemID));
                    // keeps Windows from painting its own arrow over ours
                    if r.sub { ExcludeClipRect(d.hDC, d.rcItem.left, d.rcItem.top, d.rcItem.right, d.rcItem.bottom); }
                    return 1;
                }
            }
            WM_MENUCHAR => if let Some(r) = letter(lp as HMENU, wp as u16) { return r; },
            _ => {}
        }
        CallWindowProcW(Some(std::mem::transmute::<isize, Proc>(OWNER.get())), h, msg, wp, lp)
    }
}

/// Label and shortcut (after a tab).
fn parts(label: &[u16]) -> (&[u16], &[u16]) {
    let label = &label[..label.iter().position(|&c| c == 0).unwrap_or(label.len())];
    label.iter().position(|&c| c == 9).map_or((label, &[]), |i| (&label[..i], &label[i + 1..]))
}

unsafe fn text(dc: HDC, s: &[u16], r: RECT, c: u32, format: u32) -> i32 {
    if s.is_empty() { return 0; } // DrawTextW reads the first letter even of none
    let mut r = r;
    unsafe {
        SetTextColor(dc, c);
        DrawTextW(dc, s.as_ptr(), s.len() as i32, &mut r, format | DT_SINGLELINE | DT_VCENTER);
    }
    r.right - r.left
}

/// WinUI's MenuFlyoutItem as opened with the mouse.
pub(super) unsafe fn measure(h: HWND, r: &Row) -> (u32, u32) {
    if r.sep { return (0, sc(5) as u32); }
    let (label, key) = parts(&r.label);
    unsafe {
        let dc = GetDC(h);
        let f = font(SCALE.get(), 14, sans_face());
        let old = SelectObject(dc, f);
        let wide = |s: &[u16]| text(dc, s, RECT::default(), 0, DT_CALCRECT);
        let w = wide(label) + if key.is_empty() { 0 } else { sc(24) + wide(key) } + sc(30 + inset(r) + if r.sub { 24 } else { 0 });
        SelectObject(dc, old);
        DeleteObject(f);
        ReleaseDC(h, dc);
        (w as u32, sc(32) as u32)
    }
}

/// What stands before a row's label: the step of an unfolded submenu, the column of marks, the column of signs.
fn inset(r: &Row) -> i32 {
    16 * expand::level(&raw const *r as usize) + if r.marks.get() { 28 } else { 0 } + if r.signs.get() { 28 } else { 0 }
}

pub(super) unsafe fn draw(dc: HDC, rc: RECT, ground: u32, r: &Row, state: u32, id: u32) {
    let open = expand::unfolded(id) == Some(true);
    let ink = pal().text;
    unsafe {
        fill(dc, rc, ground);
        if r.sep {
            let y = (rc.top + rc.bottom) / 2;
            let ground = expand::card(dc, rc, ground, 0, &raw const *r as usize);
            return fill(dc, RECT { top: y, bottom: y + 1, ..rc }, mix(ground, ink, 0.082));
        }
        let ground = expand::card(dc, rc, ground, id, &raw const *r as usize);
        let off = state & (ODS_GRAYED | ODS_DISABLED) != 0;
        if state & ODS_SELECTED != 0 && !off {
            super::winui::round(dc, RECT { left: rc.left + sc(2), top: rc.top + sc(2), right: rc.right - sc(2), bottom: rc.bottom - sc(2) }, mix(ground, ink, 0.06), sc(8));
        }
        expand::mark(dc, rc, id);
        SetBkMode(dc, TRANSPARENT as i32);
        let (words, small, signs) = (font(SCALE.get(), 14, sans_face()), font(SCALE.get(), 12, sans_face()), font(SCALE.get(), 12, icon_face()));
        let old = SelectObject(dc, signs);
        let quiet = mix(ground, ink, if off { 0.36 } else { 0.77 });
        let deep = 16 * expand::level(&raw const *r as usize);
        let accent = windows_accent(style().light()).unwrap_or(pal().accent);
        if state & ODS_CHECKED != 0 {
            text(dc, &[if r.radio { 0xE915 } else { 0xE73E }], RECT { left: rc.left + sc(13 + deep), right: rc.left + sc(29 + deep), ..rc }, accent, DT_CENTER);
        }
        if r.sub { text(dc, &[if r.aside { 0xE76C } else if open { 0xE70E } else { 0xE70D }], RECT { left: rc.right - sc(29), right: rc.right - sc(9), ..rc }, quiet, DT_CENTER); }
        let (label, key) = parts(&r.label);
        let inside = RECT { left: rc.left + sc(13 + inset(r)), right: rc.right - sc(13), ..rc };
        if r.sign != 0 {
            let big = font(SCALE.get(), 16, icon_face());
            SelectObject(dc, big);
            text(dc, &[r.sign], RECT { left: inside.left - sc(30), right: inside.left - sc(10), ..rc }, if off { quiet } else { ink }, DT_CENTER);
            SelectObject(dc, small);
            DeleteObject(big);
        }
        SelectObject(dc, small);
        text(dc, key, inside, quiet, DT_RIGHT | DT_NOPREFIX);
        SelectObject(dc, words);
        text(dc, label, inside, if off { quiet } else { ink }, if state & ODS_NOACCEL != 0 { DT_HIDEPREFIX } else { 0 });
        SelectObject(dc, old);
        for f in [words, small, signs] { DeleteObject(f); }
    }
}

/// The key a row answers to: the letter after its `&`, else its first one.
fn key_of(label: &[u16]) -> Option<char> {
    let (mut rest, mut marked) = (label.iter().copied(), None);
    while let Some(c) = rest.next() {
        if c == b'&' as u16 && let Some(next) = rest.next() && next != c { marked = Some(next); break; } // two are a plain &
    }
    char::from_u32(marked.or(label.first().copied())? as u32)?.to_lowercase().next()
}

/// Windows leaves the letters of rows it does not paint to the owner: one row with it is chosen, of several the next is marked.
unsafe fn letter(menu: HMENU, pressed: u16) -> Option<LRESULT> {
    let key = char::from_u32(pressed as u32)?.to_lowercase().next()?;
    let (mut lit, mut hits) = (None, Vec::new());
    for pos in 0..unsafe { GetMenuItemCount(menu) }.max(0) as u32 {
        let mut mi = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_DATA | MIIM_STATE, ..Default::default() };
        if unsafe { GetMenuItemInfoW(menu, pos, 1, &mut mi) } == 0 { continue; }
        if mi.fState & MFS_HILITE != 0 { lit = Some(pos); }
        if mi.fState & MFS_DISABLED == 0 && row(ODT_MENU, mi.dwItemData).is_some_and(|r| !r.sep && key_of(parts(&r.label).0) == Some(key)) { hits.push(pos); }
    }
    let first = *hits.first()?;
    if hits.len() == 1 && expand::unfolded(unsafe { GetMenuItemID(menu, first as i32) }).is_none() { return Some((first | MNC_EXECUTE << 16) as LRESULT); }
    Some((hits.iter().copied().find(|&p| lit.is_none_or(|l| p > l)).unwrap_or(first) | MNC_SELECT << 16) as LRESULT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

    #[test]
    fn a_row_answers_to_its_marked_letter_or_its_first() {
        for (label, key) in [("Save &as", 'a'), ("Open", 'o'), ("R&&D", 'r'), ("Έξοδος", 'έ')] {
            assert_eq!(key_of(parts(&w(label)).0), Some(key), "{label}");
        }
        assert_eq!(key_of(&[]), None);
        assert_eq!(parts(&w("Copy\tCtrl+C")), (&w("Copy")[..4], &w("Ctrl+C")[..6]));
    }

    #[test]
    fn plain_rows_become_ours_and_a_programs_own_rows_stay_its_own() {
        unsafe {
            let (m, sub) = (CreatePopupMenu(), CreatePopupMenu());
            AppendMenuW(sub, MF_STRING, 5, w("Small").as_ptr());
            AppendMenuW(m, MF_STRING, 1, w("Open").as_ptr());
            AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
            AppendMenuW(m, MF_OWNERDRAW, 2, 7 as *const u16);
            AppendMenuW(m, MF_STRING | MF_CHECKED, 3, w("Dark").as_ptr());
            AppendMenuW(m, MF_POPUP, sub as usize, w("Oval").as_ptr());
            adopt(m);
            let at = |m: HMENU, pos: u32| {
                let mut mi = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_DATA | MIIM_ID | MIIM_STATE, ..Default::default() };
                GetMenuItemInfoW(m, pos, 1, &mut mi);
                (mi.wID, mi.fState, row(ODT_MENU, mi.dwItemData))
            };
            assert!(at(m, 0).2.is_some_and(|r| r.marks.get()) && at(m, 1).2.is_some_and(|r| r.sep) && at(m, 2).2.is_none());
            assert_eq!((at(m, 0).0, at(m, 3).0, at(m, 3).1 & MFS_CHECKED), (1, 3, MFS_CHECKED));
            assert!(at(sub, 0).2.is_some_and(|r| !r.marks.get()) && at(m, 4).2.is_some_and(|r| r.sub));
            assert_eq!(letter(m, 'd' as u16), Some((3 | MNC_EXECUTE << 16) as LRESULT));
            assert_eq!(letter(m, 'o' as u16), Some((MNC_SELECT << 16) as LRESULT), "two rows: marked, not run");
            assert_eq!(letter(m, 'z' as u16), None);
            DestroyMenu(m);
            ROWS.take();
        }
    }
}
