//! The notification card dragged to the right with the pointer.
use super::toast::{CARD, Phase};
use crate::gui::*;
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;

/// The card goes with the pointer to the right; whether it is being dragged.
pub(super) fn drag(h: HWND, x: i32) -> bool {
    let mut p = POINT { x, y: 0 };
    unsafe { ClientToScreen(h, &mut p) };
    let Some((x, y, by)) = CARD.with_borrow_mut(|c| {
        let c = c.as_mut().filter(|c| c.phase == Phase::Shown)?;
        let (from, going) = c.drag?;
        let dx = p.x - from;
        if !going && dx.abs() <= px(6) { return None; }
        (c.drag, c.aside) = (Some((from, true)), if dx > 0 { dx } else { dx / 8 });
        Some((c.x, c.y, c.aside))
    }) else { return false };
    unsafe { SetWindowPos(h, null_mut(), x + by, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    true
}

/// Not far enough: back to its place.
pub(super) fn put_back(h: HWND) {
    let Some((x, y)) = CARD.with_borrow_mut(|c| {
        let c = c.as_mut().filter(|c| c.phase == Phase::Shown && c.aside != 0)?;
        (c.drag, c.aside) = (None, 0);
        Some((c.x, c.y))
    }) else { return };
    unsafe { SetWindowPos(h, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
}
