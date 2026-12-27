//! The bar of the chosen page on its way to the next one.
use super::*;

thread_local! {
    pub(super) static MARK: std::cell::RefCell<winrust_common::drip::Drip> = const { std::cell::RefCell::new(winrust_common::drip::Drip::new()) };
    pub(super) static MOVES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
pub(crate) const MARK_TIMER: usize = 9;

/// After a paint: asks for the next frame of the bar while it moves.
pub(crate) unsafe fn keep_moving(hwnd: HWND) { if MOVES.get() { unsafe { winrust_common::frames::next(hwnd, MARK_TIMER) }; } }

pub(crate) unsafe fn moved(hwnd: HWND) {
    let mut r = RECT::default();
    unsafe {
        GetClientRect(hwnd, &mut r);
        draw::invalidate_sidebar(hwnd, r);
    }
}
