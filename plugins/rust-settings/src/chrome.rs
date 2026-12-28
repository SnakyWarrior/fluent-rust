//! rust-settings: the window's own frame. The page reaches the top edge: the caption buttons are drawn here and answered as
//! Windows' own (snap layouts, the system menu, dragging and double clicks keep working), and the scrollbar is a thin thumb.

use super::*;
use winrust_common::kit::frame;

const BTN_H: i32 = 34;
const MIN: (i32, i32) = (680, 440); // the smallest window, logical px

fn scale(dpi: i32) -> f32 { dpi as f32 / 96.0 }

/// The right end of what may stand beside the caption buttons (device px).
pub(super) fn title_right(cw: i32, dpi: i32) -> i32 { frame::room(cw, scale(dpi)) }

fn within(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

/// The first window is asked for a page (wParam: its number + 1; 0 leaves it where it is).
pub(super) const REOPEN: u32 = 0x8000 + 0x513;

/// Brings the window that is open already to the front, at `page`; a dialog of it comes first.
pub(super) fn reuse(old: HWND, page: Option<usize>) -> bool {
    unsafe {
        if IsIconic(old) != 0 { ShowWindowAsync(old, SW_RESTORE); }
        let popup = GetLastActivePopup(old);
        winrust_common::fg::force(popup);
        if popup == old && windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(old) != 0 {
            PostMessageW(old, REOPEN, page.map_or(0, |p| p + 1), 0);
        }
        true
    }
}

/// What the client point (x, y) is for Windows: a caption button, the top resize edge, the draggable caption or the page.
fn hit_at(a: &App, x: i32, y: i32, cw: i32, zoomed: bool) -> u32 {
    let p = |v: i32| v * a.dpi / 96;
    let busy = sidebar::at(a, x, y, cw).is_some() || x >= p(SIDE) && (draw::crumb_at(x, y) || !a.home && a.page == APPS_PAGE && within(&search_rect(cw, a.dpi).0, x, y));
    let free = !busy && y < p(if x < p(SIDE) { BAR_H } else { HEAD });
    frame::hit([x, y], cw, scale(a.dpi), BTN_H, zoomed, free)
}

/// The messages of the frame; None leaves the message to the window procedure.
pub(super) unsafe fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    unsafe {
        match msg {
            WM_GETMINMAXINFO => {
                let dpi = APP.with(|a| a.try_borrow().map_or(96, |a| a.dpi.max(96)));
                (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: MIN.0 * dpi / 96, y: MIN.1 * dpi / 96 };
                return Some(0);
            }
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if APP.with_borrow_mut(|a| a.pick.take().is_some()) => { InvalidateRect(hwnd, null(), 0); }
            _ => {}
        }
        frame::message(hwnd, msg, wp, lp, |[x, y], cw, zoomed| APP.with_borrow(|a| hit_at(a, x, y, cw, zoomed)))
    }
}

pub(super) unsafe fn paint_buttons(mem: HDC, a: &App, t: &Theme, cw: i32, zoomed: bool, ink: &mut Ink) {
    let (hot, held) = frame::state();
    let red = rgb(196, 43, 28);
    unsafe {
        glass::with_canvas(mem, |g| {
            for (h, r) in frame::buttons(cw, scale(a.dpi), BTN_H) {
                if hot == h {
                    let k = if held == h { 0.6 } else { 1.0 };
                    if h == HTCLOSE { glass::fill_rounded_on(g, r, red, k, 0) } else { glass::fill_rounded_on(g, r, t.fg, 0.12 * k, 0) }
                }
            }
        });
        for (h, r) in frame::buttons(cw, scale(a.dpi), BTN_H) {
            ink.icon(10.0, frame::sign(h, zoomed), r, if hot == h && h == HTCLOSE { rgb(255, 255, 255) } else { t.fg }, DT_CENTER);
        }
    }
}

// ---- the scroll thumb ----

/// The client height in logical px: one step of Page Up / Page Down.
pub(super) fn page_height(ch: i32, dpi: i32) -> i32 {
    (ch * 96 / dpi.max(1) - HEAD).max(1)
}

/// The thumb (device px) for a view scrolled by `scroll` of `max` (logical px); None when everything fits.
fn thumb(scroll: i32, max: i32, cw: i32, ch: i32, dpi: i32) -> Option<RECT> {
    let p = |v: i32| v * dpi / 96;
    let (top, len) = (p(HEAD + 6), ch - p(HEAD + 12));
    if max <= 0 || len <= p(40) {
        return None;
    }
    let page = page_height(ch, dpi);
    let h = ((len as i64 * page as i64 / (page + max) as i64) as i32).max(p(36));
    let y = top + ((len - h) as i64 * scroll.clamp(0, max) as i64 / max as i64) as i32;
    Some(RECT { left: cw - p(9), top: y, right: cw - p(4), bottom: y + h })
}

pub(super) fn thumb_rect(a: &App, cw: i32, ch: i32) -> Option<RECT> {
    thumb(a.scroll, view_max(a, cw, ch), cw, ch, a.dpi)
}

/// Whether (x, y) is on the strip the thumb runs in.
pub(super) fn on_track(a: &App, cw: i32, x: i32, y: i32) -> bool {
    x >= cw - 13 * a.dpi / 96 && y >= HEAD * a.dpi / 96
}

/// A press on the strip: grabs the thumb, or turns a page towards the pointer. False when there is nothing to scroll.
pub(super) fn press_track(a: &mut App, cw: i32, ch: i32, y: i32) -> bool {
    let Some(r) = thumb_rect(a, cw, ch) else { return false };
    if y >= r.top && y < r.bottom {
        a.thumb = Some(y - r.top);
    } else {
        let by = page_height(ch, a.dpi) * if y < r.top { -1 } else { 1 };
        a.scroll = (a.scroll + by).clamp(0, view_max(a, cw, ch));
    }
    true
}

/// The held thumb follows the pointer.
pub(super) fn drag_thumb(a: &mut App, cw: i32, ch: i32, y: i32) {
    let (max, Some(grab)) = (view_max(a, cw, ch), a.thumb) else { return };
    let Some(r) = thumb(0, max, cw, ch, a.dpi) else { return };
    let run = (ch - 12 * a.dpi / 96 - HEAD * a.dpi / 96 - (r.bottom - r.top)).max(1);
    a.scroll = ((y - grab - r.top) as i64 * max as i64 / run as i64).clamp(0, max as i64) as i32;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(rows: usize, dpi: i32) -> App {
        let mut pages: Vec<Page> = (0..PAGES).map(|_| Page { title: String::new(), rows: Vec::new() }).collect();
        pages[0].rows = (0..rows).map(|i| Row::Info(i.to_string(), String::new())).collect();
        App { pages, dpi, ..App::default() }
    }

    #[test]
    fn the_thumb_runs_the_whole_strip_and_a_long_page_is_dragged_to_its_end() {
        for dpi in [96, 120, 144, 192] {
            let (cw, ch) = (1010 * dpi / 96, 720 * dpi / 96);
            assert!(thumb_rect(&app(3, dpi), cw, ch).is_none(), "a page that fits has no thumb");
            for rows in [20, 1500] {
                let mut a = app(rows, dpi);
                let max = view_max(&a, cw, ch);
                let first = thumb_rect(&a, cw, ch).unwrap();
                assert!(first.top >= HEAD * dpi / 96);
                assert!(press_track(&mut a, cw, ch, first.top + 2));
                drag_thumb(&mut a, cw, ch, ch * 2);
                assert_eq!(a.scroll, max);
                assert!(thumb_rect(&a, cw, ch).unwrap().bottom <= ch);
                drag_thumb(&mut a, cw, ch, -50);
                assert_eq!(a.scroll, 0);
            }
        }
    }

    #[test]
    fn a_press_beside_the_thumb_turns_one_page() {
        let mut a = app(100, 96);
        assert!(press_track(&mut a, 1010, 720, 700));
        assert_eq!((a.scroll, a.thumb), (720 - HEAD, None));
        assert!(press_track(&mut a, 1010, 720, HEAD + 7));
        assert_eq!(a.scroll, 0);
    }

    #[test]
    fn the_header_drags_the_window_and_its_controls_do_not() {
        let a = App { home: true, ..app(3, 96) };
        let at = |x, y| hit_at(&a, x, y, 1010, false);
        assert_eq!((at(20, 20), at(80, 20), at(500, 20), at(40, 80)), (HTCLIENT, HTCAPTION, HTCLIENT, HTCLIENT)); // back, beside it, the search, the user
        assert_eq!((at(1000, 10), at(950, 10), at(900, 10)), (HTCLOSE, HTMAXBUTTON, HTMINBUTTON));
        assert_eq!((at(500, 2), at(500, 70), at(500, HEAD + 5)), (HTTOP, HTCAPTION, HTCLIENT));
        assert_eq!(hit_at(&a, 950, 1, 1010, true), HTMAXBUTTON); // maximized: the top edge belongs to the buttons
    }
}
