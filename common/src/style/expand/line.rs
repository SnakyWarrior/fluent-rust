//! A line of choices of an unfolded submenu: signs side by side, each over its name.
use super::{MOST, Now, is_line, with};
use crate::style::{menu_glass, mix, on_glass, pal, popup::font, sans_face, style, windows_accent, winui};
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODS_SELECTED, ODT_MENU}, WindowsAndMessaging::*},
};

pub(super) struct Cell { pub(super) id: u32, data: usize, name: Vec<u16>, on: bool, pub(super) off: bool }

#[repr(C)]
pub(super) struct Line { sig: u32, len: u32, text: *const u16, names: Vec<u16>, pub(super) id: u32, pub(super) cells: Vec<Cell>, signs: bool, two: bool, wide: i32, most: usize } // starts as MSAAMENUINFO

/// The choices as one line, if every name is short enough to stand under a sign.
pub(super) fn line(choices: &[(MENUITEMINFOW, Vec<u16>)]) -> Option<Box<Line>> {
    if !(2..=24).contains(&choices.len()) || choices.iter().any(|c| !c.0.hSubMenu.is_null()) { return None; }
    let (scale, painter, menu) = with(|n| (n.scale, n.painter, n.wide))?;
    let known: Vec<_> = choices.iter().map(|c| (painter.name)(c.0.dwItemData)).collect::<Option<_>>()?;
    let signs = known[0].1;
    if known.iter().any(|k| k.1 != signs) { return None; }
    let cells: Vec<Cell> = choices.iter().zip(&known).map(|((mi, _), (name, _))| Cell {
        id: mi.wID, data: mi.dwItemData, name: name.split('\t').next().unwrap_or(name).encode_utf16().collect(),
        on: mi.fState & MFS_CHECKED != 0, off: mi.fState & MFS_DISABLED != 0,
    }).collect();
    let (mut whole, mut word) = (0, 0);
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let f = font(scale, 12, sans_face());
        let old = SelectObject(dc, f);
        for c in &cells {
            whole = whole.max(wide(dc, &c.name));
            for w in c.name.split(|&u| u == 32) { word = word.max(wide(dc, w)); }
        }
        SelectObject(dc, old);
        DeleteObject(f);
        DeleteDC(dc);
    }
    let room = px(scale, CELL - 8);
    if word > room || whole > room * 7 / 4 { return None; }
    let names: Vec<u16> = known.iter().map(|k| k.0.as_str()).collect::<Vec<_>>().join(", ").encode_utf16().chain([0]).collect();
    let need = if whole > room { word.max(whole * 4 / 7) } else { whole };
    let wide = ((need as f32 / scale).ceil() as i32 + 12).clamp(60, CELL);
    // a menu gets a little wider for them, not half as wide again
    let most = if menu > 0 { ((menu * 5 / 4 / px(scale, wide)) as usize).clamp(3, MOST) } else { MOST };
    Some(Box::new(Line { sig: 0xAA0D_F00D, len: names.len() as u32 - 1, text: names.as_ptr(), names, id: 0, cells, signs, two: whole > room, wide, most }))
}

const CELL: i32 = 84;

fn px(scale: f32, v: i32) -> i32 { (v as f32 * scale).round() as i32 }

unsafe fn wide(dc: HDC, s: &[u16]) -> i32 {
    let mut size = SIZE::default();
    if !s.is_empty() { unsafe { GetTextExtentPoint32W(dc, s.as_ptr(), s.len() as i32, &mut size) }; }
    size.cx
}

impl Line {
    pub(super) fn columns(&self) -> usize { self.cells.len().div_ceil(self.cells.len().div_ceil(self.most)) }
    fn high(&self) -> i32 { 12 + if self.signs { 22 } else { 4 } + if self.two { 32 } else { 16 } }
    fn size(&self, scale: f32) -> (i32, i32) {
        let n = self.columns();
        (px(scale, self.wide * n as i32 + 8), px(scale, self.high() * self.cells.len().div_ceil(n) as i32 + 4))
    }
    /// Choice `i` in the line's rectangle.
    pub(super) fn cell(&self, r: RECT, i: usize, scale: f32) -> RECT {
        let (n, edge) = (self.columns(), px(scale, 4));
        let (col, row) = ((i % n) as i32, (i / n) as i32);
        let across = |c: i32| r.left + edge + (r.right - r.left - 2 * edge) * c / n as i32;
        let top = r.top + px(scale, 2) + px(scale, self.high()) * row;
        RECT { left: across(col), right: across(col + 1), top, bottom: top + px(scale, self.high()) }
    }
}

/// WM_MEASUREITEM and WM_DRAWITEM of a line of choices; false: the item is not one.
///
/// # Safety
/// `lp` is what the message came with.
pub unsafe fn line_message(msg: u32, lp: LPARAM) -> bool {
    unsafe {
        if msg == WM_MEASUREITEM {
            let m = &mut *(lp as *mut MEASUREITEMSTRUCT);
            let size = with(|n| n.lines.iter().find(|l| m.CtlType == ODT_MENU && &raw const ***l as usize == m.itemData).map(|l| l.size(n.scale))).flatten();
            if let Some((w, h)) = size { (m.itemWidth, m.itemHeight) = (w as u32, h as u32); }
            return size.is_some();
        }
        let d = &*(lp as *const DRAWITEMSTRUCT);
        if d.CtlType != ODT_MENU || !is_line(d.itemData) { return false; }
        with(|n| if let Some(l) = n.lines.iter().find(|l| &raw const ***l as usize == d.itemData) {
            let hot = n.hot.filter(|h| h.0 == l.id).map(|h| h.1).or((d.itemState & ODS_SELECTED != 0).then_some(0));
            on_glass(d.hDC, d.rcItem, menu_glass(), |dc, r, ground| paint(dc, r, ground, l, hot, n));
        });
        true
    }
}

unsafe fn paint(dc: HDC, r: RECT, ground: u32, l: &Line, hot: Option<usize>, n: &Now) {
    let (ink, sc) = (pal().text, |v| px(n.scale, v));
    let accent = windows_accent(style().light()).unwrap_or(pal().accent);
    unsafe {
        let b = CreateSolidBrush(ground);
        FillRect(dc, &r, b);
        DeleteObject(b);
        let ground = super::paint_card(n, dc, r, ground, 0, &raw const *l as usize);
        let f = font(n.scale, 12, sans_face());
        SetBkMode(dc, TRANSPARENT as i32);
        for (i, c) in l.cells.iter().enumerate() {
            let at = l.cell(r, i, n.scale);
            let plate = RECT { left: at.left + sc(1), right: at.right - sc(1), top: at.top + sc(1), bottom: at.bottom - sc(1) };
            let lit = if hot == Some(i) && !c.off { 0.06 } else { 0.0 } + if c.on { 0.07 } else { 0.0 };
            if lit > 0.0 { winui::round(dc, plate, mix(ground, ink, lit), sc(8)); }
            if c.on {
                let mid = (at.left + at.right) / 2;
                winui::round(dc, RECT { left: mid - sc(8), right: mid + sc(8), top: plate.bottom - sc(3), bottom: plate.bottom }, accent, sc(3));
            }
            if l.signs { (n.painter.sign)(dc, RECT { top: at.top + sc(6), bottom: at.top + sc(28), ..at }, c.data, !c.off); }
            let old = SelectObject(dc, f);
            SetTextColor(dc, if c.off { mix(ground, ink, 0.36) } else { ink });
            let mut t = RECT { left: at.left + sc(3), right: at.right - sc(3), top: at.top + sc(if l.signs { 28 } else { 8 }), bottom: at.bottom - sc(5) };
            let mut need = t;
            DrawTextW(dc, c.name.as_ptr(), c.name.len() as i32, &mut need, DT_CENTER | DT_WORDBREAK | DT_CALCRECT);
            if !l.signs { t.top += ((t.bottom - t.top) - (need.bottom - need.top)).max(0) / 2; }
            DrawTextW(dc, c.name.as_ptr(), c.name.len() as i32, &mut t, DT_CENTER | DT_WORDBREAK);
            SelectObject(dc, old);
        }
        DeleteObject(f);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::null;

    #[test]
    fn the_choices_share_the_line_and_wrap_after_six() {
        let cell = || Cell { id: 1, data: 0, name: Vec::new(), on: false, off: false };
        let l = |n: usize| Line { sig: 0, len: 0, text: null(), names: Vec::new(), id: 0, cells: (0..n).map(|_| cell()).collect(), signs: true, two: false, wide: CELL, most: MOST };
        assert_eq!([l(2), l(6), l(7), l(12)].map(|l| l.columns()), [2, 6, 4, 6]);
        let (r, l) = (RECT { left: 0, top: 0, right: 320, bottom: 110 }, l(8));
        assert_eq!((l.cell(r, 0, 1.0).left, l.cell(r, 3, 1.0).right, l.cell(r, 4, 1.0).left), (4, 316, 4));
        assert!(l.cell(r, 4, 1.0).top >= l.cell(r, 0, 1.0).bottom && l.cell(r, 0, 1.0).right == l.cell(r, 1, 1.0).left);
    }
}
