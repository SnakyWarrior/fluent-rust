#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use std::path::Path;
use windows_sys::Win32::{UI::Input::KeyboardAndMouse::{GetFocus}};

// ---------- layout and hit testing ----------

pub(crate) struct Layout { pub(crate) tabs: Vec<RECT>, pub(crate) close: Vec<RECT>, pub(crate) tabs_prev: RECT, pub(crate) tabs_next: RECT, pub(crate) tab_first: usize, pub(crate) tab_visible: usize, pub(crate) plus: RECT, pub(crate) back: RECT, pub(crate) fwd: RECT, pub(crate) up: RECT, pub(crate) reload: RECT, pub(crate) new: RECT, pub(crate) pill: RECT, pub(crate) search: RECT, pub(crate) view: RECT, pub(crate) side: RECT, pub(crate) sort: RECT, pub(crate) share: RECT, pub(crate) more: RECT, pub(crate) cmds: Vec<RECT> }

impl Layout {
    pub(crate) fn can_prev(&self) -> bool { self.tabs_prev.right > self.tabs_prev.left && self.tab_first > 0 }
    pub(crate) fn can_next(&self) -> bool { self.tabs_next.right > self.tabs_next.left && self.tab_first + self.tab_visible < self.tabs.len() }
}

pub(crate) fn rc(l: i32, t: i32, r: i32, b: i32) -> RECT { RECT { left: l, top: t, right: r, bottom: b } }

/// Width of the New button: glyph, the translated label and the drop-down chevron at the window DPI.
pub(crate) fn new_button_w() -> i32 {
    NEW_W.with(|c| {
        if c.get() > 0 { return c.get(); }
        let text_w = unsafe {
            let dc = GetDC(ptr::null_mut());
            let f = font(if win11::enabled() { 12 } else { 13 }, 400, ui_face()) as HFONT;
            let old = SelectObject(dc, f);
            let label = w(new_label());
            let mut sz: SIZE = std::mem::zeroed();
            GetTextExtentPoint32W(dc, label.as_ptr(), label.len() as i32 - 1, &mut sz);
            SelectObject(dc, old);
            DeleteObject(f);
            ReleaseDC(ptr::null_mut(), dc);
            sz.cx
        };
        let width = if win11::enabled() { text_w + sc(34 + 22) } else { (text_w + sc(54)).max(sc(74)) };
        c.set(width);
        width
    })
}

// Allow room for the full command strip and the breadcrumbs before sharing a row.
// Use only the client width so navigation and search never move the file list vertically.
fn separate_address(cw: i32) -> bool { cw < sc(1100) }

pub(crate) fn chrome_height(cw: i32) -> i32 {
    if win11::enabled() { return sc(win11::HEIGHT); }
    sc(CHROME_H) + if separate_address(cw) { sc(44) } else { 0 }
}

pub(crate) fn layout(cw: i32, n: usize) -> Layout {
    if win11::enabled() { return title_layout(cw, n); }
    let active = ST.with(|s| s.try_borrow().map_or(0, |s| s.active));
    let TabStrip { tabs, close, prev: tabs_prev, next: tabs_next, plus, first: tab_first, visible: tab_visible } = layout_tabs(cw, n, active);
    let (by0, by1, bs) = (sc(44), sc(80), sc(36));
    let gap = sc(4);
    let step = bs + gap;
    let pad = sc(12).min(((cw - bs) / 2).max(0));
    let slots = (cw - 2 * pad + gap) / step;
    let hidden = rc(0, 0, 0, 0);
    let mut left = pad;
    let mut take_left = |priority| {
        if slots < priority { return hidden; }
        let x = left;
        left += step;
        rc(x, by0, x + bs, by1)
    };
    let back = take_left(2);
    let fwd = take_left(5);
    let up = take_left(4);
    let reload = take_left(6);
    let mut right = cw - pad;
    let mut take_right = |priority| {
        if slots < priority { return hidden; }
        let x = right;
        right -= step;
        rc(x - bs, by0, x, by1)
    };
    let more = if slots == 0 { rc(0, by0, cw, by1) } else { take_right(1) };
    let side = take_right(8);
    let view = take_right(7);
    let search = take_right(3);
    let (can_new, drives) = ST.with(|s| s.try_borrow().map_or((false, false), |s| (can_create(&s.dir), this_pc(&s.dir))));
    let new_left = reload.right + sc(6);
    let new = if can_new && slots >= 9 {
        let room = search.left - new_left - sc(8);
        let width = if new_button_w() <= room { new_button_w() } else { bs };
        if width <= room { rc(new_left, by0, new_left + width, by1) } else { hidden }
    } else { hidden };
    // A separate address row frees the whole gap between navigation and Search.
    let start = new.right.max(left - gap) + sc(8);
    let reserve = if separate_address(cw) { 0 } else { sc(120) + sc(8) };
    let limit = search.left - sc(8) - reserve;
    let cmds: Vec<RECT> = if drives || slots < 8 { vec![] } else {
        (0..CMD_GLYPHS.len() as i32).map(|i| {
            let x = start + i * step;
            rc(x, by0, x + bs, by1)
        }).take_while(|r| r.right <= limit).collect()
    };
    let pill = if separate_address(cw) {
        let left = sc(12).min(cw / 2);
        rc(left, sc(CHROME_H), cw - left, chrome_height(cw) - sc(8))
    } else {
        rc(cmds.last().map_or(start, |r| r.right + sc(8)), by0, search.left - sc(8), by1)
    };
    Layout { tabs, close, tabs_prev, tabs_next, tab_first, tab_visible, plus, back, fwd, up, reload, new, pill, search, view, side, more, cmds, sort: RECT::default(), share: RECT::default() }
}

fn title_layout(cw: i32, n: usize) -> Layout {
    let active = ST.with(|s| s.try_borrow().map_or(0, |s| s.active));
    let TabStrip { tabs, close, prev: tabs_prev, next: tabs_next, plus, first: tab_first, visible: tab_visible } = layout_tabs(cw, n, active);
    let btn = |i| rc(sc(9 + i * 48), sc(47), sc(45 + i * 48), sc(79));
    let reload = btn(3);
    let search = rc(cw - sc(11) - (cw * 47 / 200).clamp(sc(100), sc(420)), sc(47), cw - sc(11), sc(79));
    let pill = rc(sc(201), sc(47), search.left - sc(8), sc(79));
    let (can_new, drives) = ST.with(|s| s.try_borrow().map_or((false, false), |s| (can_create(&s.dir), this_pc(&s.dir))));
    let empty = rc(0, 0, 0, 0);
    let command = |x, w| rc(x, sc(95), x + w, sc(127));
    let new = if can_new { command(sc(9), new_button_w()) } else { empty };
    let mut x = if can_new { new.right + sc(16) } else { sc(8) };
    // a menu button: its sign, its name and the arrow
    let named = |s: &str| if cw >= sc(760) { sc(34 + 24) + text_w(s, 12) } else { sc(40) };
    let (sort_w, view_w) = (named(tip_text(win11::SORT)), named(viewmode::title()));
    let side_w = if cw >= sc(900) { sc(34 + 12) + text_w(win11::details_label(), 12) } else { sc(36) };
    let side = command(cw - sc(11) - side_w, side_w);
    let mut cmds = vec![];
    let mut share = empty;
    if !drives && x + sc(6 * 48 + 4 + 10 + 13 + 36) + sort_w + view_w <= side.left {
        for i in 0..5 {
            if i == 4 { share = command(x, sc(36)); x += sc(48); }
            cmds.push(command(x, sc(36)));
            x += sc(48);
        }
        x += sc(4);
    }
    let sort = if drives { empty } else { command(x, sort_w) };
    if !drives { x += sort_w + sc(10); }
    let view = command(x, view_w);
    let mut end = view.right + sc(13);
    // WinRust's own buttons come after Explorer's, so those stay where Explorer has them
    if cmds.len() == 5 && end + sc(2 * 48 + 36 + 8) <= side.left {
        for _ in 0..2 { cmds.push(command(end, sc(36))); end += sc(48); }
        end += sc(4);
    }
    let more = command(end, sc(36));
    Layout { tabs, close, tabs_prev, tabs_next, tab_first, tab_visible, plus, back: btn(0), fwd: btn(1), up: btn(2), reload, new, pill, search, view, side, sort, share, more, cmds }
}

pub(crate) fn inside(r: &RECT, x: i32, y: i32) -> bool { x >= r.left && x < r.right && y >= r.top && y < r.bottom }

/// The tab under (x, y), the chrome's client coordinates: files dragged over the tabs go there.
pub unsafe fn tab_at(chrome: HWND, x: i32, y: i32) -> Option<usize> {
    let mut r: RECT = std::mem::zeroed();
    GetClientRect(chrome, &mut r);
    let n = ST.with(|c| c.try_borrow().map_or(1, |s| s.tabs.len()));
    layout(r.right, n).tabs.iter().position(|t| inside(t, x, y))
}

/// The other explorer window under the screen point `sp` (None: empty desktop, another app, or this same window).
pub(crate) unsafe fn other_explorer_at(sp: POINT, own: HWND) -> HWND {
    let hit = WindowFromPoint(sp);
    if hit.is_null() { return ptr::null_mut(); }
    let root = GetAncestor(hit, GA_ROOT);
    if root.is_null() || root == own { return ptr::null_mut(); }
    let mut cls = [0u16; 32];
    let n = GetClassNameW(root, cls.as_mut_ptr(), cls.len() as i32).max(0) as usize;
    if String::from_utf16_lossy(&cls[..n.min(cls.len())]) == "RustExplorer" { root } else { ptr::null_mut() }
}

/// Tells another explorer window that a dragged tab is over it at screen point `sp`; Some(slot) = it accepted the drop.
pub(crate) unsafe fn send_tab_hover(target: HWND, sp: POINT) -> Option<usize> {
    if target.is_null() { return None; }
    let mut res = 0usize;
    let ok = SendMessageTimeoutW(target, WM_TAB_DRAG, sp.x as isize as usize, sp.y as isize, SMTO_ABORTIFHUNG, 500, &mut res) != 0 && res > 0;
    ok.then(|| res - 1)
}

pub(crate) unsafe fn send_tab_leave(target: HWND) {
    if target.is_null() { return; }
    let mut res = 0usize;
    let _ = SendMessageTimeoutW(target, WM_TAB_DRAG_LEAVE, 0, 0, SMTO_ABORTIFHUNG, 300, &mut res);
}

/// Hands `dir` to the other window `target`, to become its tab at `slot`; true when it took it.
pub(crate) unsafe fn send_tab_move(target: HWND, slot: usize, dir: &Path) -> bool {
    use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
    let text = format!("{slot}\0{}", dir.to_string_lossy());
    let wide: Vec<u16> = text.encode_utf16().collect();
    let c = COPYDATASTRUCT { dwData: TAB_MOVE_MAGIC, cbData: (wide.len() * 2) as u32, lpData: wide.as_ptr() as *mut _ };
    let mut res = 0usize;
    SendMessageTimeoutW(target, WM_COPYDATA, 0, &c as *const _ as isize, SMTO_ABORTIFHUNG, 3000, &mut res) != 0 && res == 1
}

/// Hover of a dragged tab from another explorer window: marks the gap in this window's tab bar (or the end when over the
/// list). Returns the insert slot, or None when the point is outside this window.
pub unsafe fn remote_tab_drag(h: HWND, sx: i32, sy: i32) -> Option<usize> {
    let (chrome, n) = ST.with_borrow(|st| (st.tab, st.tabs.len()));
    if chrome.is_null() { return None; }
    let mut wr: RECT = std::mem::zeroed();
    GetWindowRect(h, &mut wr);
    if sx < wr.left || sx >= wr.right || sy < wr.top || sy >= wr.bottom {
        clear_remote_tab_drag(h);
        return None;
    }
    let mut p = POINT { x: sx, y: sy };
    ScreenToClient(chrome, &mut p);
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(chrome, &mut cr);
    let slot = if p.y >= 0 && p.y < sc(40) { tab_gap(&layout(cr.right, n).tabs, p.x) } else { n };
    if REMOTE_HOVER.replace(Some(slot)) != Some(slot) { InvalidateRect(chrome, ptr::null(), 0); }
    Some(slot)
}

pub unsafe fn clear_remote_tab_drag(_h: HWND) {
    if REMOTE_HOVER.replace(None).is_some() {
        let chrome = ST.with_borrow(|st| st.tab);
        if !chrome.is_null() { InvalidateRect(chrome, ptr::null(), 0); }
    }
}

pub(crate) fn hit(l: &Layout, x: i32, y: i32) -> i32 {
    for (i, c) in l.close.iter().enumerate() { if inside(c, x, y) && (win11::enabled() || l.tabs.len() > 1) { return CLOSE + i as i32; } }
    for (i, t) in l.tabs.iter().enumerate() { if inside(t, x, y) { return TAB + i as i32; } }
    for (k, r) in [(BACK, &l.back), (FWD, &l.fwd), (UP, &l.up), (RELOAD, &l.reload), (NEW, &l.new), (SORT, &l.sort), (SHARE, &l.share), (SEARCH, &l.search), (VIEW, &l.view), (SIDE, &l.side), (MORE, &l.more), (TABS_PREV, &l.tabs_prev), (TABS_NEXT, &l.tabs_next), (PLUS, &l.plus)] {
        if inside(r, x, y) { return k; }
    }
    for (i, r) in l.cmds.iter().enumerate() { if inside(r, x, y) { return CMD + i as i32; } }
    let sr = SCOPE_RECT.get();
    if (asking() || searching()) && sr.right > sr.left && inside(&sr, x, y) { return SCOPE; }
    NONE
}

/// The window with the tabs and the command bar.
pub(crate) fn chrome_window() -> HWND { ST.with(|c| c.try_borrow().map_or(ptr::null_mut(), |s| s.tab)) }

/// The button `key` on the screen, for the menu that hangs from it; None: the bar has no room for it.
pub fn menu_anchor(key: i32) -> Option<crate::menu::Anchor> {
    let (chrome, n) = ST.with_borrow(|st| (st.tab, st.tabs.len()));
    if chrome.is_null() { return None; }
    unsafe {
        let (mut wr, mut cr) = (RECT::default(), RECT::default());
        GetWindowRect(chrome, &mut wr);
        GetClientRect(chrome, &mut cr);
        let r = key_rect(&layout(cr.right, n), key).filter(|r| r.right > r.left)?;
        // the button of the folder menu is the last of its row: what stands at the far right is a switch
        Some(crate::menu::Anchor { button: rc(wr.left + r.left, wr.top + r.top, wr.left + r.right, wr.top + r.bottom), window_left: wr.left + sc(4), side: if key == MORE { crate::menu::Side::End } else { crate::menu::Side::Middle }, up: false, scale: sc(100) as f32 / 100.0 })
    }
}

/// Puts the address box inside the pill.
pub fn place_edit(chrome: HWND) {
    unsafe {
        let Some((edit, dir, n)) = ST.with(|c| c.try_borrow().ok().map(|s| (s.edit, s.dir.clone(), s.tabs.len()))) else { return };
        if edit.is_null() { return; }
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(chrome, &mut r);
        let l = layout(r.right, n.max(1));
        let typing = win11::enabled() && asking();
        let p = if typing { l.search } else { l.pill };
        let eh = sc(20);
        let right_pad = if typing { sc(36) } else if asking() || searching() {
            scope_chip_metrics(chrome, &dir).map_or(sc(16), |(_, w)| w + sc(16))
        } else {
            sc(16)
        };
        let inset = if typing { sc(10) } else { sc(40) };
        MoveWindow(edit, p.left + inset, (p.top + p.bottom - eh) / 2, (p.right - p.left - inset - right_pad).max(0), eh, 1);
        if GetFocus() != edit { ShowWindow(edit, SW_HIDE); } // the path parts are painted instead until the pill is clicked
    }
}
