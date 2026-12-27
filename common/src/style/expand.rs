//! Submenus that open inside their menu: a click on their row unfolds the choices under it instead of a second menu beside it. Choices with
//! short names stand in one row, each a sign over its name; the others are rows of the same menu. The menu itself stays Windows' own.
use super::{popup::window_of, style};
use std::{cell::RefCell, ptr::{null, null_mut}};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::Threading::GetCurrentThreadId,
    UI::{Input::KeyboardAndMouse::{VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE}, WindowsAndMessaging::*},
};

mod card;
mod flow;
mod line;
mod scroll;
use card::paint_card;
pub use card::{card, mark};
use line::{Line, line};
pub use line::line_message;

/// How a program's own rows look inside such a line, by the data of their menu item.
#[derive(Clone, Copy)]
pub struct Painter {
    /// The row's name and whether it has a sign; None: not a row the program knows.
    pub name: fn(usize) -> Option<(String, bool)>,
    /// Paints the sign in the middle of a rectangle: (dc, place, data, enabled).
    pub sign: unsafe fn(HDC, RECT, usize, bool),
    /// Rows went into the menu at these places, copies of the submenu's; they are measured next.
    pub filled: unsafe fn(HMENU, std::ops::Range<u32>),
    /// Rows were added or taken away in the popup.
    pub changed: unsafe fn(HWND),
    /// How far a row's plate stands from the menu's sides.
    pub inset: i32,
}

const SUB: u32 = 0xEF00;
const LINE: u32 = 0xEF80;
const MN_SELECTITEM: u32 = 0x01E5;
const MOST: usize = 6; // choices in one line

struct Sub { id: u32, data: usize, menu: HMENU, was: u32, parent: Option<u32>, level: i32, rows: Option<Vec<usize>> } // rows: the data of what it put into the menu

struct Now { menu: HMENU, owner: HWND, scale: f32, painter: Painter, subs: Vec<Sub>, lines: Vec<Box<Line>>, hot: Option<(u32, usize)>, wide: i32, home: Option<i32> }

thread_local! { static NOW: RefCell<Option<Now>> = const { RefCell::new(None) }; }

fn with<T>(f: impl FnOnce(&mut Now) -> T) -> Option<T> { NOW.with_borrow_mut(|n| n.as_mut().map(f)) }

/// Whether the submenu with this row id is unfolded; None: no such submenu.
pub fn unfolded(id: u32) -> Option<bool> { with(|n| n.subs.iter().find(|s| s.id == id).map(|s| s.rows.is_some())).flatten() }

/// How deep a row lies: 1 for the choices of an unfolded submenu.
pub fn level(data: usize) -> i32 {
    with(|n| n.subs.iter().find(|s| s.rows.as_ref().is_some_and(|r| r.contains(&data))).map_or(0, |s| s.level + 1)).unwrap_or(0)
}

/// Whether this item is a line of choices, painted here.
pub fn is_line(data: usize) -> bool { with(|n| n.lines.iter().any(|l| &raw const **l as usize == data)).unwrap_or(false) }

/// While it lives, the submenus of a menu unfold inside it. Drop it before the menu is destroyed: that puts the submenus back.
pub struct Expand(HHOOK);

impl Expand {
    /// None: the style keeps Windows' way. A menu without submenus only gets the wheel.
    ///
    /// # Safety
    /// `menu` is about to be shown for `owner` on this thread.
    pub unsafe fn new(menu: HMENU, owner: HWND, scale: f32, painter: Painter) -> Option<Self> {
        if !style().is_win11() || super::high_contrast() || NOW.with_borrow(Option::is_some) { return None; }
        unsafe { Self::take(menu, owner, scale, painter) }
    }

    unsafe fn take(menu: HMENU, owner: HWND, scale: f32, painter: Painter) -> Option<Self> {
        unsafe {
            let subs: Vec<u32> = (0..GetMenuItemCount(menu).max(0) as u32).filter(|&p| !GetSubMenu(menu, p as i32).is_null()).collect();
            NOW.set(Some(Now { menu, owner, scale, painter, subs: Vec::new(), lines: Vec::new(), hot: None, wide: 0, home: None }));
            for pos in subs {
                let Some((mut mi, text)) = read(menu, pos) else { continue };
                adopt(&mut mi, None, 0);
                RemoveMenu(menu, pos, MF_BYPOSITION); // leaves the submenu alone
                put(menu, pos, &mut mi, text);
            }
            Some(Self(SetWindowsHookExW(WH_MSGFILTER, Some(follow), null_mut(), GetCurrentThreadId())))
        }
    }

    /// The command behind the id the menu returned.
    pub fn picked(&self, id: i32) -> i32 {
        let id = id as u32;
        if unfolded(id).is_some() { return 0; }
        with(|n| n.lines.iter().find(|l| l.id == id).map(|l| {
            let at = n.hot.filter(|h| h.0 == id).map_or(0, |h| h.1);
            l.cells.get(at).filter(|c| !c.off).map_or(0, |c| c.id)
        })).flatten().unwrap_or(id) as i32
    }
}

impl Drop for Expand {
    fn drop(&mut self) {
        unsafe {
            UnhookWindowsHookEx(self.0);
            let top: Vec<u32> = with(|n| n.subs.iter().filter(|s| s.parent.is_none()).map(|s| s.id).collect()).unwrap_or_default();
            for &id in &top { fold(id); }
            let Some(now) = NOW.take() else { return };
            scroll::limit(now.menu, 0);
            for s in now.subs.iter().filter(|s| s.parent.is_none()) {
                let Some(pos) = place(now.menu, s.id) else { continue };
                let Some((mut mi, text)) = read(now.menu, pos) else { continue };
                RemoveMenu(now.menu, pos, MF_BYPOSITION);
                (mi.wID, mi.hSubMenu) = (s.was, s.menu);
                put(now.menu, pos, &mut mi, text);
            }
        }
    }
}

unsafe fn read(menu: HMENU, pos: u32) -> Option<(MENUITEMINFOW, Vec<u16>)> {
    let mut mi = MENUITEMINFOW {
        cbSize: size_of::<MENUITEMINFOW>() as u32,
        fMask: MIIM_FTYPE | MIIM_ID | MIIM_DATA | MIIM_STATE | MIIM_SUBMENU | MIIM_STRING | MIIM_BITMAP | MIIM_CHECKMARKS,
        ..Default::default()
    };
    unsafe {
        if GetMenuItemInfoW(menu, pos, 1, &mut mi) == 0 { return None; }
        let mut text = vec![0u16; mi.cch as usize + 1];
        if mi.cch > 0 { GetMenuStringW(menu, pos, text.as_mut_ptr(), text.len() as i32, MF_BYPOSITION); }
        mi.fState &= !MFS_HILITE;
        Some((mi, text))
    }
}

unsafe fn put(menu: HMENU, pos: u32, mi: &mut MENUITEMINFOW, mut text: Vec<u16>) {
    if mi.cch == 0 { mi.fMask &= !MIIM_STRING; }
    if mi.hSubMenu.is_null() { mi.fMask &= !MIIM_SUBMENU; }
    mi.dwTypeData = text.as_mut_ptr();
    unsafe { InsertMenuItemW(menu, pos, 1, mi) };
}

/// Turns an item with a submenu into a plain one that unfolds it.
fn adopt(mi: &mut MENUITEMINFOW, parent: Option<u32>, level: i32) {
    if mi.hSubMenu.is_null() { return; }
    let (menu, was) = (std::mem::replace(&mut mi.hSubMenu, null_mut()), mi.wID);
    with(|n| {
        let known = n.subs.iter().find(|s| s.menu == menu).map(|s| s.id); // unfolded before
        mi.wID = known.unwrap_or(SUB + n.subs.len() as u32);
        if known.is_none() { n.subs.push(Sub { id: mi.wID, data: mi.dwItemData, menu, was, parent, level, rows: None }); }
    });
}

unsafe fn place(menu: HMENU, id: u32) -> Option<u32> {
    (0..unsafe { GetMenuItemCount(menu) }.max(0) as u32).find(|&p| unsafe { GetMenuItemID(menu, p as i32) } == id)
}

/// Folds or unfolds the submenu of row `id`; the ones beside it fold.
unsafe fn toggle(id: u32) {
    let Some((menu, owner, changed)) = with(|n| (n.menu, n.owner, n.painter.changed)) else { return };
    unsafe {
        let hwnd = window_of(menu);
        let mut was = RECT::default();
        GetWindowRect(hwnd, &mut was);
        // the menu goes back up or down to where it was opened as soon as there is room
        with(|n| { n.wide = was.right - was.left; was.top = *n.home.get_or_insert(was.top); });
        let key = with(|n| n.subs.iter().find(|s| s.id == id).map(|s| s.data)).flatten().unwrap_or(0);
        flow::run(hwnd, menu, key, super::popup::on_clear(hwnd), || {
            if unfolded(id) == Some(true) { fold(id); } else {
                let beside: Vec<u32> = with(|n| {
                    let parent = n.subs.iter().find(|s| s.id == id).and_then(|s| s.parent);
                    n.subs.iter().filter(|s| s.parent == parent && s.rows.is_some()).map(|s| s.id).collect()
                }).unwrap_or_default();
                for s in beside { fold(s); }
                unfold(menu, owner, id);
            }
            if !hwnd.is_null() { scroll::grow(hwnd, menu); }
        }, || {
            if hwnd.is_null() { return; }
            scroll::fit(hwnd, menu, was);
            if let Some(pos) = place(menu, id) {
                let rows = with(|n| n.subs.iter().find(|s| s.id == id).and_then(|s| s.rows.as_ref().map(Vec::len))).flatten().unwrap_or(0);
                scroll::reveal(hwnd, menu, pos as i32, pos as i32 + rows as i32);
                SendMessageW(hwnd, MN_SELECTITEM, pos as usize, 0);
            }
            InvalidateRect(hwnd, null(), 0);
        });
        if !hwnd.is_null() { changed(hwnd); }
    }
}

unsafe fn fold(id: u32) {
    let Some(inner) = with(|n| n.subs.iter().filter(|s| s.parent == Some(id) && s.rows.is_some()).map(|s| s.id).collect::<Vec<_>>()) else { return };
    unsafe {
        for s in inner { fold(s); }
        let Some((menu, rows)) = with(|n| (n.menu, n.subs.iter_mut().find(|s| s.id == id).and_then(|s| s.rows.take()))) else { return };
        let (Some(rows), Some(pos)) = (rows, place(menu, id)) else { return };
        for _ in &rows { RemoveMenu(menu, pos + 1, MF_BYPOSITION); }
        with(|n| {
            n.hot = None;
            n.lines.retain(|l| !rows.contains(&(&raw const **l as usize)));
        });
    }
}

unsafe fn unfold(menu: HMENU, owner: HWND, id: u32) {
    let Some(Some((sub, level))) = with(|n| n.subs.iter().find(|s| s.id == id).map(|s| (s.menu, s.level))) else { return };
    unsafe {
        let Some(at) = place(menu, id) else { return };
        SendMessageW(owner, WM_INITMENUPOPUP, sub as usize, at as isize); // some fill their submenu only now
        let items: Vec<_> = (0..GetMenuItemCount(sub).max(0) as u32).filter_map(|p| read(sub, p)).collect();
        let mut rows = Vec::new();
        for group in items.split_inclusive(|(mi, _)| mi.fType & MFT_SEPARATOR != 0) {
            let (choices, end) = match group.split_last() { Some((last, rest)) if last.0.fType & MFT_SEPARATOR != 0 => (rest, Some(last)), _ => (group, None) };
            if let Some(mut line) = line(choices) {
                with(|n| line.id = (LINE..).find(|id| n.lines.iter().all(|l| l.id != *id)).unwrap_or(LINE));
                let mut mi = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_FTYPE | MIIM_ID | MIIM_DATA, fType: MFT_OWNERDRAW, wID: line.id, dwItemData: &raw const *line as usize, ..Default::default() };
                rows.push(mi.dwItemData);
                with(|n| n.lines.push(line));
                put(menu, at + rows.len() as u32, &mut mi, vec![0]);
            } else {
                for (mi, text) in choices {
                    let mut mi = *mi;
                    adopt(&mut mi, Some(id), level + 1);
                    rows.push(mi.dwItemData);
                    put(menu, at + rows.len() as u32, &mut mi, text.clone());
                }
            }
            if let Some((mi, text)) = end {
                let mut mi = *mi;
                rows.push(mi.dwItemData);
                put(menu, at + rows.len() as u32, &mut mi, text.clone());
            }
        }
        if let Some(filled) = with(|n| n.painter.filled) { filled(menu, at + 1..at + 1 + rows.len() as u32); }
        for (i, row) in rows.iter_mut().enumerate() { // the program may have made them its own now
            let mut mi = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_DATA, ..Default::default() };
            if GetMenuItemInfoW(menu, at + 1 + i as u32, 1, &mut mi) != 0 { *row = mi.dwItemData; }
        }
        with(|n| if let Some(s) = n.subs.iter_mut().find(|s| s.id == id) { s.rows = Some(rows); });
    }
}

/// The row under a point of the screen, and which choice of it when it is a line.
unsafe fn under(menu: HMENU, at: POINT) -> Option<(u32, Option<usize>)> {
    unsafe {
        let pos = MenuItemFromPoint(null_mut(), menu, at);
        if pos < 0 { return None; }
        let id = GetMenuItemID(menu, pos);
        let mut r = RECT::default();
        GetMenuItemRect(null_mut(), menu, pos as u32, &mut r);
        // that is where the row would be in a menu not scrolled
        let (h, mut top) = (r.bottom - r.top, at.y);
        while at.y - top < h && MenuItemFromPoint(null_mut(), menu, POINT { x: at.x, y: top - 1 }) == pos { top -= 1; }
        if at.y - top < h && top != r.top && scroll::long(window_of(menu)) { (r.top, r.bottom) = (top, top + h); }
        let cell = with(|n| n.lines.iter().find(|l| l.id == id).and_then(|l| (0..l.cells.len()).find(|&i| PtInRect(&l.cell(r, i, n.scale), at) != 0))).flatten();
        Some((id, cell))
    }
}

unsafe extern "system" fn follow(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if code == MSGF_MENU as i32 && let Some(menu) = with(|n| n.menu) && steer(menu, &*(lp as *const MSG)) { return 1; }
        CallNextHookEx(null_mut(), code, wp, lp)
    }
}

/// True: the menu itself is not to see the message.
unsafe fn steer(menu: HMENU, msg: &MSG) -> bool {
    let line = |id: u32| with(|n| n.lines.iter().find(|l| l.id == id).map(|l| (l.cells.len(), l.columns()))).flatten();
    let set = |hot| with(|n| std::mem::replace(&mut n.hot, hot) != hot).unwrap_or(false).then(|| unsafe { InvalidateRect(window_of(menu), null(), 0) });
    unsafe {
        match msg.message {
            WM_MOUSEMOVE => { set(under(menu, msg.pt).and_then(|(id, cell)| cell.map(|c| (id, c)))); }
            // two quick clicks: Windows takes the second for a choice made and closes the menu; here the button's way up counts
            WM_LBUTTONDBLCLK | WM_RBUTTONDBLCLK => return under(menu, msg.pt).is_some_and(|(id, _)| unfolded(id).is_some() || line(id).is_some()),
            WM_LBUTTONUP | WM_RBUTTONUP => {
                let Some((id, cell)) = under(menu, msg.pt) else { return false };
                if unfolded(id).is_some() { toggle(id); return true; }
                set(cell.map(|c| (id, c)));
                // between the choices, or on one that is off: the menu stays
                return line(id).is_some() && !with(|n| n.lines.iter().any(|l| l.id == id && cell.and_then(|c| l.cells.get(c)).is_some_and(|c| !c.off))).unwrap_or(false);
            }
            WM_MOUSEWHEEL => return scroll::wheel(window_of(menu), menu, (msg.wParam >> 16) as i16 as i32),
            WM_KEYDOWN => {
                let key = msg.wParam as u16;
                let Some(id) = (0..GetMenuItemCount(menu).max(0)).find(|&p| GetMenuState(menu, p as u32, MF_BYPOSITION) & MF_HILITE != 0).map(|p| GetMenuItemID(menu, p)) else { return false };
                match unfolded(id) {
                    Some(open) if matches!(key, VK_RETURN | VK_SPACE) || key == VK_RIGHT && !open || key == VK_LEFT && open => { toggle(id); return true; }
                    _ => {}
                }
                if let Some((n, _)) = line(id) && matches!(key, VK_LEFT | VK_RIGHT) {
                    let at = with(|n| n.hot.filter(|h| h.0 == id).map_or(0, |h| h.1)).unwrap_or(0);
                    set(Some((id, if key == VK_RIGHT { (at + 1) % n } else { (at + n - 1) % n })));
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{card::{Part, part}, *};

    unsafe fn nothing(_: HWND) {}
    unsafe fn none(_: HMENU, _: std::ops::Range<u32>) {}
    unsafe fn no_sign(_: HDC, _: RECT, _: usize, _: bool) {}
    const NAMES: [&str; 5] = ["Large", "Small", "A very long name that fits under no sign at all", "Inner", "x"];
    const PLAIN: Painter = Painter { name: |d| NAMES.get(d).map(|n| (n.to_string(), true)), sign: no_sign, filled: none, changed: nothing, inset: 4 };

    unsafe fn add(m: HMENU, id: usize, data: usize, sub: HMENU) {
        let mut mi = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_FTYPE | MIIM_ID | MIIM_DATA, fType: MFT_OWNERDRAW, wID: id as u32, dwItemData: data, hSubMenu: sub, ..Default::default() };
        if !sub.is_null() { mi.fMask |= MIIM_SUBMENU; }
        unsafe { InsertMenuItemW(m, GetMenuItemCount(m) as u32, 1, &mi) };
    }

    #[test]
    fn a_submenu_unfolds_in_its_menu_and_goes_back_whole() {
        unsafe {
            let (m, size, deep) = (CreatePopupMenu(), CreatePopupMenu(), CreatePopupMenu());
            add(deep, 30, 2, null_mut());
            add(size, 20, 0, null_mut());
            add(size, 21, 1, null_mut());
            AppendMenuW(size, MF_SEPARATOR, 0, null());
            add(size, 0, 3, deep);
            add(m, 1, 4, null_mut());
            add(m, 0, 4, size);
            add(m, 2, 4, null_mut());
            let ids = |m: HMENU| (0..GetMenuItemCount(m)).map(|p| GetMenuItemID(m, p)).collect::<Vec<_>>();
            let e = Expand::take(m, null_mut(), 1.0, PLAIN).unwrap();
            assert_eq!((ids(m), unfolded(SUB)), (vec![1, SUB, 2], Some(false)));
            unfold(m, null_mut(), SUB);
            assert_eq!(ids(m), [1, SUB, LINE, 0, SUB + 1, 2], "a line, the separator, the inner submenu");
            with(|n| n.hot = Some((LINE, 1)));
            assert_eq!((e.picked(LINE as i32), e.picked(2), e.picked(SUB as i32)), (21, 2, 0));
            let at = |id, data| with(|n| part(n, id, data)).flatten();
            assert_eq!((at(SUB, 4), at(2, 4), at(0, 0), at(SUB + 1, 3)), (Some(Part::Head), None, Some(Part::Inner), Some(Part::Last)));
            unfold(m, null_mut(), SUB + 1);
            assert_eq!(ids(m), [1, SUB, LINE, 0, SUB + 1, 30, 2], "a long name is a row");
            assert_eq!((at(SUB + 1, 3), at(30, 2)), (Some(Part::Inner), Some(Part::Last)));
            assert_eq!(level(2), 2);
            fold(SUB);
            assert_eq!(ids(m), [1, SUB, 2]);
            drop(e);
            assert_eq!((GetSubMenu(m, 1), GetMenuItemCount(size), GetSubMenu(size, 3)), (size, 4, deep));
            DestroyMenu(m);
        }
    }
}
