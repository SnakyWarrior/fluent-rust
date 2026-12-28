//! The rows of the list, on its card: WinUI's rounded selection, an icon, the name and the size.
use super::*;
use winrust_common::{kit::{fill, line}, style::{card, mix, winui}};

pub(super) unsafe fn draw(v: &View, item: &DRAWITEMSTRUCT) {
    let (dc, r) = (item.hDC, item.rcItem);
    let (p, ground) = (pal(), card());
    fill(dc, r, ground);
    let Some(&i) = v.visible.borrow().get(item.itemID as usize) else { return };
    let rows = v.rows.borrow();
    let row = &rows[i];
    let pill = RECT { left: r.left + v.px(4), right: r.right - v.px(4), top: r.top + v.px(1), bottom: r.bottom - v.px(1) };
    if item.itemState & ODS_SELECTED != 0 {
        winui::round(dc, pill, mix(ground, p.text, 0.08), v.px(8));
        let mid = (r.top + r.bottom) / 2;
        winui::round(dc, RECT { left: pill.left, right: pill.left + v.px(3), top: mid - v.px(8), bottom: mid + v.px(8) }, p.accent, v.px(3));
    }
    if item.itemState & (ODS_FOCUS | ODS_NOFOCUSRECT) == ODS_FOCUS { DrawFocusRect(dc, &pill); }
    let at = |left: i32, right: i32| RECT { left: r.left + v.px(left), right: r.right - v.px(right), ..r };
    line(dc, v.glyphs, if row.dir { "\u{E8B7}" } else { "\u{E8A5}" }, at(16, 0), if row.dir { p.accent } else { p.dim }, DT_LEFT);
    let mut room = 16;
    if !row.dir {
        let size = if row.size >= 1 << 20 { format!("{:.1} MB", row.size as f64 / 1048576.0) } else { format!("{} KB", row.size.div_ceil(1024)) };
        line(dc, v.fonts.body, &size, at(200, 16), p.dim, DT_RIGHT);
        room = 120;
    }
    line(dc, v.fonts.body, &row.name, at(46, room), p.text, DT_LEFT | DT_NOPREFIX);
}

/// The window: Mica, the title, the card under the list, the strip of the buttons.
pub(super) unsafe fn window(h: HWND, v: &View, dc: HDC, r: RECT) {
    let (bg, card) = kit::grounds();
    fill(dc, r, bg);
    kit::caption::paint(h, dc, r.right, null_mut(), &v.fonts);
    winui::framed(dc, v.card.get(), card, mix(bg, pal().text, 0.08), v.px(8));
    let y = r.bottom - v.px(STRIP);
    fill(dc, RECT { top: y, bottom: y + 1, ..r }, kit::divider());
}
