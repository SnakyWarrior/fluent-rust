//! The pages of the quick settings, as Windows 11 has them: two rows of buttons at a time, the dots at the right edge say
//! which, and the wheel or the arrows by the dots turn them. The tiles glide to their new places by themselves (`tiles_drawn`).
use super::*;

const ROWS: i32 = 2;
/// From one row to the next.
pub(super) const DY: i32 = 96;
const TOP: i32 = 24;
const X: i32 = 346; // the dots' middle

thread_local! { static AT: Cell<i32> = const { Cell::new(0) }; }

fn pages() -> i32 { if quick_edit::on() { 1 } else { pages_for(visible_tiles().len()) } }
fn pages_for(tiles: usize) -> i32 { (tile_rows_for(tiles) + ROWS - 1) / ROWS }
fn at() -> i32 { AT.get().clamp(0, pages() - 1) }

pub(super) fn first() { AT.set(0); }

/// The rows that take room in the panel.
pub(super) fn rows() -> i32 {
    match visible_tiles().len() { 0 => 0, n if quick_edit::on() => tile_rows_for(n), n => tile_rows_for(n).min(ROWS) }
}

/// Where the row `row` of all tiles is on the page that shows.
pub(super) fn row_top(row: i32) -> i32 { TOP + DY * (row - at() * ROWS) }

pub(super) fn shows(top: i32) -> bool { !crate::fluent() || quick_edit::on() || (TOP..TOP + DY * ROWS).contains(&top) }

fn middle() -> i32 { TOP + DY * rows() / 2 - 6 }

/// The arrows over and under the dots.
pub(super) fn rects() -> Vec<(RECT, Act)> {
    let (n, half) = (pages(), 8 * pages());
    let arrow = |y: i32, next| (r(X - 10, y - 9, X + 10, y + 9), Act::QuickPage(next));
    let mut v = vec![];
    if at() > 0 { v.push(arrow(middle() - half - 7, false)); }
    if at() + 1 < n { v.push(arrow(middle() + half + 7, true)); }
    v
}

/// True: another page shows.
pub(super) fn turn(next: bool) -> bool {
    let to = (at() + if next { 1 } else { -1 }).clamp(0, pages() - 1);
    AT.replace(to) != to
}

pub(super) unsafe fn paint(dc: HDC, font: HFONT) {
    let n = pages();
    if n < 2 { return; }
    for i in 0..n {
        let (d, y) = (sc(if i == at() { 5 } else { 4 }), sc(middle() - 8 * (n - 1) + 16 * i));
        let left = sc(X) - d / 2;
        fill(dc, RECT { left, top: y - d / 2, right: left + d, bottom: y - d / 2 + d }, mix(pal().bg, pal().text, if i == at() { 0.9 } else { 0.55 }), d);
    }
    SelectObject(dc, font);
    for (rc, a) in rects() {
        let c = mix(pal().bg, pal().text, if OVER.get() == Some(a) { 0.95 } else { 0.6 });
        text(dc, if a == Act::QuickPage(true) { "\u{EDDC}" } else { "\u{EDDB}" }, rc, c, DT_CENTER);
    }
}

#[cfg(test)]
#[test]
fn two_rows_make_a_page() {
    assert_eq!([0, 1, 6, 7, 12, 13].map(pages_for), [1, 1, 1, 2, 2, 3]);
}
