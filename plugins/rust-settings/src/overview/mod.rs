//! Home, as Windows 11 has it: the PC with its picture and name, the network and Windows Update, a card of settings used often
//! and one with Windows' themes. `layout` places the parts in logical px; painting and clicks both use it. What takes long to
//! read (the network, the last check) is read in a thread into a `Snap`.

use super::*;
mod layout;
mod paint;
mod state;

use layout::{Layout, layout};
pub(super) use paint::paint;
use state::SNAP;
pub(super) use state::{refresh, take};

pub(super) fn pc_name() -> String { state::pc().0.clone() }

pub(super) const WM_SNAP: u32 = 0x8000 + 5; // WM_APP + 5: a new `Snap` is in `NEW`
const TOP: i32 = 123;
/// The pages of the first card.
const OFTEN: [usize; 3] = [1, APPS_PAGE, 0];

/// A clickable thing of Home.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Part {
    Rename,
    Net,
    Update,
    Often(usize),
    Theme(usize),
    Mode,
    More,
}

fn geometry(cw: i32, dpi: i32) -> Layout {
    let (l, r) = col(cw, dpi);
    layout((r - l) * 96 / dpi.max(1), themes::list().len().min(themes::HOME))
}

/// A layout rectangle on screen (device px).
fn place(r: &RECT, cw: i32, dpi: i32, scroll: i32) -> RECT {
    let p = |v: i32| v * dpi / 96;
    let l = col(cw, dpi).0;
    RECT { left: l + p(r.left), top: p(TOP + r.top) - scroll, right: l + p(r.right), bottom: p(TOP + r.bottom) - scroll }
}

/// The most the view can be scrolled (logical px).
pub(super) fn max_scroll(cw: i32, ch: i32, dpi: i32) -> i32 {
    (TOP + geometry(cw, dpi).height + 24 - ch * 96 / dpi.max(1)).max(0)
}

/// Every part and its rectangle in a view scrolled by `scroll` (device px).
pub(super) fn parts(cw: i32, dpi: i32, scroll: i32) -> Vec<(Part, RECT)> {
    geometry(cw, dpi).parts.iter().map(|(pt, r)| (*pt, place(r, cw, dpi, scroll))).collect()
}

/// The part under (x, y) (device px): its index, itself and its rectangle.
pub(super) fn at(a: &App, cw: i32, x: i32, y: i32) -> Option<(usize, Part, RECT)> {
    if y < HEAD * a.dpi / 96 {
        return None;
    }
    parts(cw, a.dpi, a.scroll * a.dpi / 96).into_iter().enumerate().map(|(i, (pt, r))| (i, pt, r)).find(|(_, _, r)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
}

/// The drop-down of the color mode inside its row.
fn mode_field(r: RECT, dpi: i32) -> RECT {
    let (p, mid) = (|v: i32| v * dpi / 96, (r.top + r.bottom) / 2);
    RECT { left: r.right - p(24 + 130), top: mid - p(16), right: r.right - p(24), bottom: mid + p(16) }
}

/// A click on a part.
pub(super) unsafe fn press(hwnd: HWND, i: usize, part: Part, r: RECT) {
    unsafe {
        match part {
            Part::Rename => run_cmd(hwnd, "", Cmd::Rename),
            Part::Net => goto(hwnd, NET_PAGE),
            Part::Update => goto(hwnd, WU_PAGE),
            Part::Often(k) => goto(hwnd, OFTEN[k]),
            Part::Theme(k) => run_cmd(hwnd, "", Cmd::Theme(k)),
            Part::Mode => open_pick(hwnd, Op::List(&knobs::MODE), i, mode_field(r, APP.with_borrow(|a| a.dpi))),
            Part::More => goto(hwnd, PERSONALIZE_PAGE),
        }
    }
}
