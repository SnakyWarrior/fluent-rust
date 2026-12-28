//! Row heights and where a row sits: every setting is a card of its own; the lines of a list, the parts of a picture and
//! the details of a row share one.

use crate::*;

/// The height (logical px) of a row without the gap under it.
pub(crate) fn row_height(row: &Row) -> i32 {
    match row {
        Row::Group(r, ..) => row_height(r),
        Row::Sub(r) => folds::sub_height(r),
        Row::Detail(_) => DETAIL_H,
        Row::Hero(_) => 108,
        Row::Caption(_) => 38,
        Row::Link(..) => 40,
        Row::Shots => 132,
        Row::Accents(_) => 45,
        Row::Header(_) => HEAD_H,
        Row::Info(..) | Row::State(..) => INFO_H,
        Row::Progress(..) | Row::Wifi(..) | Row::BarMenuItem(..) => SLOT_H,
        r if slot(r).is_some() => SLOT_H,
        _ => ROW_H,
    }
}

/// Which part of a picture drawn over several rows this one shows.
fn slot(row: &Row) -> Option<u8> {
    match row {
        Row::Sub(r) => slot(r),
        Row::Arrange(k) | Row::Styles(k) | Row::Walls(_, k) | Row::Swatches(k) | Row::Preview(k) | Row::BarPreview(_, k) | Row::BarPosition(k) => Some(*k),
        _ => None,
    }
}

/// Whether `next` continues the card of `row`.
pub(crate) fn joined(row: &Row, next: &Row) -> bool {
    match (row, next) {
        (Row::Header(_), _) | (_, Row::Header(_)) => false,
        (_, Row::Sub(_)) => true,
        (Row::Sub(_), _) | (Row::Link(..), _) | (_, Row::Link(..)) => false,
        (_, Row::Detail(_)) | (Row::Walls(..), Row::Walls(..)) => true,
        (Row::Cycle(..) | Row::Styles(_), Row::Styles(_)) => true,
        (Row::Wifi(..), Row::Wifi(..)) | (Row::BarMenuItem(..), Row::BarMenuItem(..)) | (Row::Adapter(..), Row::Info(..)) => true,
        (Row::Update(_), Row::Update(_)) => true,
        (Row::Info(..) | Row::State(..) | Row::Progress(..), Row::Info(..) | Row::State(..) | Row::Progress(..)) => true,
        (_, n) => slot(n).is_some_and(|k| k > 0),
    }
}

/// The space under row `i`: a title stands right on its cards.
fn gap(rows: &[Row], i: usize) -> i32 {
    match (&rows[i], rows.get(i + 1)) {
        (Row::Header(_), _) | (_, Some(Row::Header(_))) => 0,
        (r, Some(n)) if joined(r, n) => 0,
        _ => GAP,
    }
}

/// The top (logical px, from the top of the rows) of each row; the last value is the total height.
pub(crate) fn row_tops(rows: &[Row]) -> Vec<i32> {
    let mut tops = Vec::with_capacity(rows.len() + 1);
    let mut y = 0;
    tops.push(0);
    for (i, r) in rows.iter().enumerate() {
        y += row_height(r) + gap(rows, i);
        tops.push(y);
    }
    tops
}

/// The top (logical px) of row `i`; the total height when `i` is past the last row.
pub(crate) fn row_top(rows: &[Row], i: usize) -> i32 {
    (0..rows.len().min(i)).map(|k| row_height(&rows[k]) + gap(rows, k)).sum()
}

/// The row under `y` (device px), scrolled by `scroll` (device px), when the rows start at `top` (device px).
pub(crate) fn row_at(rows: &[Row], y: i32, top: i32, scroll: i32, p: &dyn Fn(i32) -> i32) -> Option<usize> {
    if y < top {
        return None;
    }
    let y = y + scroll - top;
    let i = row_tops(rows).partition_point(|&t| p(t) <= y).checked_sub(1)?;
    (i < rows.len()).then_some(i)
}

/// The most the rows of a page can be scrolled (logical px) in a client area `ch` px high (logical px).
pub(crate) fn max_scroll(rows: &[Row], ch: i32) -> i32 {
    (ROWS_TOP + row_top(rows, rows.len()) + 24 - ch).max(0)
}

/// The scroll (logical px) that shows the expanded right-click menu entry and its detail lines in a page `ch` high.
pub(crate) fn reveal_open_menu(rows: &[Row], scroll: i32, ch: i32) -> i32 {
    let Some(start) = rows.iter().position(|r| matches!(r, Row::Menu(e) if menu::is_open(&e.clsid))) else { return scroll };
    let mut end = start + 1;
    while matches!(rows.get(end), Some(Row::Detail(_))) {
        end += 1;
    }
    let (top, bottom) = (row_top(rows, start), row_top(rows, end));
    let view = (ch - ROWS_TOP).max(0);
    let mut s = scroll;
    if bottom + 12 > s + view {
        s = bottom + 12 - view; // bring the bottom of the details into view when they run past it
    }
    if top < s {
        s = top; // longer than the view: show the entry from its top
    }
    s.clamp(0, max_scroll(rows, ch))
}

/// Desktop pixels <-> device pixels of the arrangement picture.
pub(crate) struct Map {
    pub(crate) s: f32,
    pub(crate) cx: f32,
    pub(crate) cy: f32,
    pub(crate) ox: f32,
    pub(crate) oy: f32,
}

impl Map {
    pub(crate) fn dev(&self, x: i32, y: i32) -> (i32, i32) {
        ((self.ox + (x as f32 - self.cx) * self.s) as i32, (self.oy + (y as f32 - self.cy) * self.s) as i32)
    }
    pub(crate) fn desk(&self, x: i32, y: i32) -> (i32, i32) {
        (((x as f32 - self.ox) / self.s + self.cx) as i32, ((y as f32 - self.oy) / self.s + self.cy) as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(i: usize) -> Row {
        Row::Menu(menu::Entry { name: format!("m{i}"), subtitle: String::new(), clsid: format!("{{{i:08X}-0000-0000-0000-000000000000}}"), on: true, details: vec![] })
    }

    #[test]
    fn details_share_the_card_of_their_row_and_are_hit_by_their_own_height() {
        let d = |s: &str| Row::Detail(menu::Detail::Info(s.into(), String::new()));
        let rows = vec![Row::Header("H".into()), entry(0), d("a"), d("b"), entry(1)];
        let ends = [0, HEAD_H, HEAD_H + ROW_H, HEAD_H + ROW_H + DETAIL_H, HEAD_H + ROW_H + 2 * DETAIL_H + GAP, HEAD_H + 2 * ROW_H + 2 * DETAIL_H + 2 * GAP];
        assert_eq!(row_tops(&rows), ends);
        for i in 0..=rows.len() {
            assert_eq!(row_top(&rows, i), ends[i]);
        }
        let p = |v: i32| v;
        assert_eq!(row_at(&rows, HEAD_H - 1, 0, 0, &p), Some(0));
        assert_eq!(row_at(&rows, HEAD_H + ROW_H, 0, 0, &p), Some(2));
        assert_eq!(row_at(&rows, ends[4], 0, 0, &p), Some(4));
        assert_eq!(row_at(&rows, ends[5], 0, 0, &p), None);
        assert_eq!(row_at(&rows, 0, ROW_H, 0, &p), None);
        assert_eq!(max_scroll(&rows, 2000), 0);
        assert_eq!(max_scroll(&rows, 100), ROWS_TOP + ends[5] + 24 - 100);
    }

    #[test]
    fn the_parts_of_a_picture_lie_without_a_gap() {
        let rows: Vec<Row> = (0..4).map(Row::Arrange).chain([Row::BarPosition(0), Row::BarPosition(1)]).collect();
        assert_eq!(row_tops(&rows), [0, SLOT_H, 2 * SLOT_H, 3 * SLOT_H, 4 * SLOT_H + GAP, 5 * SLOT_H + GAP, 6 * SLOT_H + 2 * GAP]);
    }

    #[test]
    fn opening_an_entry_scrolls_its_details_into_view() {
        let mut rows: Vec<Row> = (0..30).map(entry).collect();
        let clsid = match &rows[20] { Row::Menu(e) => e.clsid.clone(), _ => unreachable!() };
        rows.insert(21, Row::Detail(menu::Detail::Info("x".into(), String::new())));
        rows.insert(22, Row::Detail(menu::Detail::Info("y".into(), String::new())));
        menu::toggle_open(&clsid);
        let (top, bottom, view) = (row_top(&rows, 20), row_top(&rows, 23), 620 - ROWS_TOP);
        assert_eq!(reveal_open_menu(&rows, 0, 620), bottom + 12 - view);
        assert_eq!(reveal_open_menu(&rows, top - 100, 620), top - 100, "already fully in view");
        assert_eq!(reveal_open_menu(&rows, top + 100, 620), top, "the entry itself came closer, its top comes back");
        menu::toggle_open(&clsid);
    }
}
