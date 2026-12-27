use super::{MENU, fill, label, strip, tab_cross, ui_font};
use crate::{draw, gui::*};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::Shell::DefSubclassProc,
};
use winrust_common::style::{self, pal, winui};

/// Whether an item with this data is a title in the window's menu bar, not a row of a popup.
fn in_bar(h: HWND, data: usize) -> bool {
    let bar = unsafe { GetMenu(h) };
    !bar.is_null() && (0..unsafe { GetMenuItemCount(bar) }).any(|i| {
        let mut it = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_DATA, ..Default::default() };
        unsafe { GetMenuItemInfoW(bar, i as u32, 1, &mut it) != 0 && it.dwItemData == data }
    })
}

pub(super) fn draw_menu(h: HWND, d: &DRAWITEMSTRUCT) {
    let p = pal();
    let (text, gutter) = MENU.with_borrow(|m| m.get(d.itemData).cloned()).unwrap_or_default();
    if style::style().is_win11() && !in_bar(h, d.itemData) { return unsafe { style::menu_row(d, &text, gutter) }; }
    let hot = d.itemState & (ODS_SELECTED | ODS_HOTLIGHT) != 0;
    let checked = d.itemState & ODS_CHECKED != 0;
    let fluent = style::style().is_win11();
    fill(d.hDC, &d.rcItem, if hot && !fluent { p.hover } else { p.bg });
    if hot && fluent && !text.is_empty() {
        let face = RECT { left: d.rcItem.left + px(3), right: d.rcItem.right - px(3), top: d.rcItem.top + px(2), bottom: d.rcItem.bottom - px(2) };
        unsafe { winui::round(d.hDC, face, crate::anim::mix(p.bg, p.text, 0.08), px(8)) };
    }
    if text.is_empty() {
        let mid = (d.rcItem.top + d.rcItem.bottom) / 2;
        return fill(d.hDC, &RECT { top: mid, bottom: mid + 1, ..d.rcItem }, p.line);
    }
    let (name, key) = text.split_once('\t').unwrap_or((&text, ""));
    let pad = if gutter { px(22) } else { px(8) };
    let r = RECT { left: d.rcItem.left + pad, right: d.rcItem.right - px(8), ..d.rcItem };
    unsafe { SelectObject(d.hDC, ui_font()) };
    if checked {
        label(d.hDC, "✓", RECT { left: d.rcItem.left + px(6), right: d.rcItem.left + px(20), ..d.rcItem }, p.text, DT_CENTER);
    }
    label(d.hDC, name, r, p.text, DT_LEFT);
    label(d.hDC, key, r, p.dim, DT_RIGHT);
}

pub(super) fn measure_menu(h: HWND, m: &mut MEASUREITEMSTRUCT) {
    let (text, gutter) = MENU.with_borrow(|v| v.get(m.itemData).cloned()).unwrap_or_default();
    if style::style().is_win11() && !in_bar(h, m.itemData) {
        (m.itemWidth, m.itemHeight) = style::menu_row_size(h, &text, gutter);
        return;
    }
    let expanded = text.replace('\t', "    ");
    let (cx, cy) = unsafe {
        let dc = GetDC(h);
        let old = SelectObject(dc, ui_font());
        let sz = winrust_common::dwrite::measure_text(dc, &expanded, 0, DT_SINGLELINE | DT_NOPREFIX);
        SelectObject(dc, old);
        ReleaseDC(h, dc);
        sz
    };
    m.itemWidth = (cx + if gutter { px(30) } else { px(16) }) as u32;
    m.itemHeight = if text.is_empty() { px(9) } else { cy + px(if style::style().is_win11() { 14 } else { 8 }) } as u32;
}

/// Push buttons are drawn whole; other custom-draw notifications are left to the control.
pub(super) fn draw_button(c: &NMCUSTOMDRAW) -> Option<LRESULT> {
    let mut name = [0u16; 16];
    unsafe { GetClassNameW(c.hdr.hwndFrom, name.as_mut_ptr(), 16) };
    if !from_w(&name).eq_ignore_ascii_case("button") || c.dwDrawStage != CDDS_PREPAINT {
        return None;
    }
    let p = pal();
    let h = c.hdr.hwndFrom;
    let kind = unsafe { GetPropW(h, w("wr-kind").as_ptr()) } as usize;
    let pressed = c.uItemState & CDIS_SELECTED != 0;
    let level = crate::anim::hover(h, c.uItemState & CDIS_HOT != 0);
    let active = !unsafe { GetPropW(h, w("wr-active").as_ptr()) }.is_null();
    let radius = if style::style().square() { 0 } else { px(12) };
    let mix = crate::anim::mix;
    let caption = text(h);
    unsafe { SelectObject(c.hdc, send(h, WM_GETFONT, 0, 0) as HFONT) };
    if style::style().is_win11() {
        let state = winui::Button { accent: kind == KIND_ACCENT, over: level, held: pressed, off: c.uItemState & CDIS_DISABLED != 0 };
        fluent_button(c, kind, &caption, active, state);
        return Some(CDRF_SKIPDEFAULT as LRESULT);
    }
    match kind {
        KIND_TAB => {
            let s = strip();
            fill(c.hdc, &c.rc, s);
            // the active tab runs on into the window below it
            if active {
                draw::round(c.hdc, &RECT { bottom: c.rc.bottom + radius, ..c.rc }, radius, p.bg, None);
            } else if level > 0.0 {
                draw::round(c.hdc, &RECT { bottom: c.rc.bottom - px(4), ..c.rc }, radius, mix(s, p.bg, level * 0.8), None);
            }
            let ink = if active { p.text } else { mix(p.dim, p.text, level) };
            let cross = tab_cross(c.rc.right - c.rc.left, active);
            label(c.hdc, &caption, RECT { left: c.rc.left + px(12), right: c.rc.right - px(if cross { 30 } else { 4 }), ..c.rc }, ink, DT_LEFT | DT_NOPREFIX | DT_END_ELLIPSIS);
            if cross && (active || level > 0.0) {
                draw::glyph(c.hdc, "\u{E8BB}", RECT { left: c.rc.right - px(30), right: c.rc.right - px(8), ..c.rc }, p.dim, 7);
            }
        }
        KIND_FLAT | KIND_FLAT_STRIP => {
            let base = if kind == KIND_FLAT_STRIP { strip() } else { p.bg };
            fill(c.hdc, &c.rc, base);
            let t = if pressed { 1.0 } else { level };
            if t > 0.0 {
                draw::round(c.hdc, &c.rc, radius, mix(base, p.hover, t), None);
            }
            let ink = if c.uItemState & CDIS_DISABLED != 0 { mix(p.bg, p.text, 0.35) } else { p.text };
            label(c.hdc, &caption, c.rc, ink, DT_CENTER | DT_NOPREFIX);
        }
        KIND_ACCENT => {
            fill(c.hdc, &c.rc, p.bg);
            let ink = draw::on(p.accent);
            draw::round(c.hdc, &c.rc, radius, mix(p.accent, ink, if pressed { 0.25 } else { level * 0.14 }), None);
            label(c.hdc, &caption, c.rc, ink, DT_CENTER | DT_NOPREFIX);
        }
        _ => {
            let border = if c.uItemState & CDIS_FOCUS != 0 { p.accent } else { p.line };
            let back = if pressed { p.active } else { mix(p.bg, p.active, level) };
            let border = if level > 0.0 { mix(border, p.accent, level * 0.6) } else { border };
            fill(c.hdc, &c.rc, p.bg);
            draw::round(c.hdc, &c.rc, radius, back, Some(border));
            label(c.hdc, &caption, c.rc, p.text, DT_CENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
            if active {
                fill(c.hdc, &RECT { left: c.rc.left + px(8), right: c.rc.right - px(8), top: c.rc.bottom - px(3), bottom: c.rc.bottom - px(1) }, p.accent);
            }
        }
    }
    Some(CDRF_SKIPDEFAULT as LRESULT)
}

/// The rows of a tree as Windows 11 lights them, with the accent mark on the chosen one. The rest is the control's own.
pub(super) fn draw_tree(d: *mut NMTVCUSTOMDRAW) -> Option<LRESULT> {
    let c = unsafe { &mut *d };
    let h = c.nmcd.hdr.hwndFrom;
    let mut name = [0u16; 16];
    unsafe { GetClassNameW(h, name.as_mut_ptr(), 16) };
    if !style::style().is_win11() || !from_w(&name).eq_ignore_ascii_case("SysTreeView32") { return None; }
    match c.nmcd.dwDrawStage {
        CDDS_PREPAINT => return Some(CDRF_NOTIFYITEMDRAW as LRESULT),
        // the control has filled the row by now
        CDDS_ITEMPOSTPAINT if send(h, TVM_GETNEXTITEM, TVGN_CARET as usize, 0) as usize == c.nmcd.dwItemSpec => {
            let (r, mid) = (c.nmcd.rc, (c.nmcd.rc.top + c.nmcd.rc.bottom) / 2);
            unsafe { winui::round(c.nmcd.hdc, RECT { left: r.left, right: r.left + px(3), top: mid - px(8), bottom: mid + px(8) }, pal().accent, px(3)) };
            return Some(CDRF_DODEFAULT as LRESULT);
        }
        CDDS_ITEMPREPAINT => {}
        _ => return Some(CDRF_DODEFAULT as LRESULT),
    }
    let (p, state) = (pal(), c.nmcd.uItemState);
    let (chosen, hot) = (state & CDIS_SELECTED != 0, state & CDIS_HOT != 0);
    let ground = if chosen || hot { crate::anim::mix(p.bg, p.text, if chosen && !hot { 0.09 } else { 0.06 }) } else { p.bg };
    c.nmcd.uItemState &= !(CDIS_SELECTED | CDIS_HOT | CDIS_FOCUS);
    (c.clrText, c.clrTextBk) = (p.text, ground);
    Some(CDRF_NOTIFYPOSTPAINT as LRESULT)
}

/// The push buttons as WinUI draws them; those of the tab strip lie on Mica.
fn fluent_button(c: &NMCUSTOMDRAW, kind: usize, caption: &str, active: bool, state: winui::Button) {
    let (p, h) = (pal(), c.hdr.hwndFrom);
    let tabs = matches!(kind, KIND_TAB | KIND_FLAT_STRIP);
    // Notepad's menus stand under its tabs, on the same Mica
    let on_strip = tabs || (kind == KIND_FLAT && unsafe { !GetPropW(GetParent(h), w("wr-strip").as_ptr()).is_null() });
    let base = if tabs { strip() } else { p.bg };
    let mix = crate::anim::mix;
    let (r, d, one) = (c.rc, px(8), DT_NOPREFIX | DT_END_ELLIPSIS);
    let face = send(h, WM_GETFONT, 0, 0) as HFONT;
    draw::buffered_to(c.hdc, r, |dc, _| {
        unsafe { SelectObject(dc, face) };
        fill(dc, &r, base);
        match kind {
            KIND_TAB => {
                let lit = if state.held { 0.45 } else { state.over * 0.7 };
                if active || lit > 0.0 {
                    let foot = if active { px(8) } else { -px(4) }; // the current tab runs on into the page below it
                    unsafe { winui::round(dc, RECT { bottom: r.bottom + foot, ..r }, if active { p.bg } else { mix(base, p.bg, lit) }, px(16).min(d * 2)) };
                }
                let cross = tab_cross(r.right - r.left, active);
                let ink = if active { p.text } else { mix(p.dim, p.text, state.over) };
                label(dc, caption, RECT { left: r.left + px(12), right: r.right - px(if cross { 30 } else { 4 }), ..r }, ink, DT_LEFT | one);
                if cross && (active || state.over > 0.0) {
                    draw::glyph(dc, "\u{E8BB}", RECT { left: r.right - px(30), right: r.right - px(8), ..r }, p.dim, 7);
                }
            }
            KIND_FLAT | KIND_FLAT_STRIP => {
                let lit = if state.held { 0.04 } else { 0.06 * state.over };
                if lit > 0.0 { unsafe { winui::round(dc, r, mix(base, p.text, lit), d) }; }
                let ink = if state.off { mix(base, p.text, 0.36) } else if state.held { mix(base, p.text, 0.78) } else { p.text };
                label(dc, caption, r, ink, DT_CENTER | one);
            }
            _ => {
                let ground = if kind == KIND_DIGIT { mix(p.bg, p.text, 0.05) } else { p.bg };
                let ink = unsafe { winui::button(dc, r, d, (ground, p.text, p.accent), state) };
                label(dc, caption, r, ink, DT_CENTER | one);
                if active || (c.uItemState & CDIS_FOCUS != 0 && c.uItemState & 0x200 != 0) { // CDIS_SHOWKEYBOARDCUES
                    let foot = RECT { left: r.left + px(8), right: r.right - px(8), top: r.bottom - px(3), bottom: r.bottom - px(1) };
                    fill(dc, &foot, p.accent);
                }
            }
        }
    }, |mem| {
        if on_strip && super::show_strip(h, c.hdc, mem, r) { return; }
        unsafe { BitBlt(c.hdc, r.left, r.top, r.right - r.left, r.bottom - r.top, mem, r.left, r.top, SRCCOPY) };
    });
}

/// Windows draws a light line under a menu bar whatever its colours are: this covers it.
pub(super) fn menu_line(h: HWND) {
    unsafe {
        if GetMenu(h).is_null() || IsIconic(h) != 0 { return; }
        let (mut win, mut top) = (RECT::default(), POINT::default());
        GetWindowRect(h, &mut win);
        ClientToScreen(h, &mut top);
        let (x, y) = (top.x - win.left, top.y - win.top);
        let dc = GetWindowDC(h);
        fill(dc, &RECT { left: x, top: y - 1, right: x + client(h).0, bottom: y }, pal().bg);
        ReleaseDC(h, dc);
    }
}

/// DarkMode_Explorer has no edge for an edit box or a list box and Windows draws a thick white one: this puts the grey line of the other boxes there.
pub(super) unsafe extern "system" fn edge_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    let done = unsafe { DefSubclassProc(h, msg, wp, lp) };
    let fluent = style::style().is_win11();
    if msg == WM_NCPAINT && (fluent || !style::style().light()) && unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32 & WS_EX_CLIENTEDGE != 0 {
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(h, &mut r);
            OffsetRect(&mut r, -r.left, -r.top);
            let dc = GetWindowDC(h);
            for colour in [if fluent { crate::anim::mix(pal().bg, pal().text, 0.14) } else { 0x9B9B9B }, pal().bg] {
                let b = CreateSolidBrush(colour);
                FrameRect(dc, &r, b);
                DeleteObject(b);
                InflateRect(&mut r, -1, -1);
            }
            ReleaseDC(h, dc);
        }
    }
    done
}

/// On the list view: its header reports custom draw to the list, not to the main window.
pub(super) unsafe extern "system" fn header_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    if msg == WM_NOTIFY && unsafe { (*(lp as *const NMHDR)).code } == NM_CUSTOMDRAW {
        let c = unsafe { &*(lp as *const NMCUSTOMDRAW) };
        match c.dwDrawStage {
            CDDS_PREPAINT => {
                return (CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as LRESULT;
            }
            // the header paints its own background right of the last column: cover it afterwards
            CDDS_POSTPAINT => {
                let mut r = c.rc;
                unsafe { GetClientRect(c.hdr.hwndFrom, &mut r) };
                for i in 0..send(c.hdr.hwndFrom, HDM_GETITEMCOUNT, 0, 0) {
                    let mut item: RECT = unsafe { std::mem::zeroed() };
                    send(c.hdr.hwndFrom, HDM_GETITEMRECT, i as usize, &mut item as *mut _ as isize);
                    r.left = r.left.max(item.right);
                }
                if r.left < r.right {
                    fill(c.hdc, &r, pal().bg);
                }
            }
            CDDS_ITEMPREPAINT => {
                let p = pal();
                let mut b = [0u16; 128];
                let mut it: HDITEMW = unsafe { std::mem::zeroed() };
                it.mask = HDI_TEXT | HDI_FORMAT;
                it.pszText = b.as_mut_ptr();
                it.cchTextMax = 128;
                send(c.hdr.hwndFrom, HDM_GETITEMW, c.dwItemSpec, &mut it as *mut _ as isize);
                fill(c.hdc, &c.rc, p.bg);
                if !style::style().is_win11() { fill(c.hdc, &RECT { left: c.rc.right - 1, ..c.rc }, p.line); }
                fill(c.hdc, &RECT { top: c.rc.bottom - 1, ..c.rc }, p.line);
                let arrow = if it.fmt & HDF_SORTUP != 0 { "  ↑" } else if it.fmt & HDF_SORTDOWN != 0 { "  ↓" } else { "" };
                label(c.hdc, &(from_w(&b) + arrow), RECT { left: c.rc.left + px(if c.dwItemSpec == 0 && style::style().is_win11() { 14 } else { 6 }), ..c.rc }, p.dim, DT_LEFT | DT_END_ELLIPSIS);
                return CDRF_SKIPDEFAULT as LRESULT;
            }
            _ => {}
        }
    }
    unsafe { DefSubclassProc(h, msg, wp, lp) }
}

