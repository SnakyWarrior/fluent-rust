//! The accent mark of a tree's chosen row.
use crate::gui::*;
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::style::{pal, winui};

thread_local! { static MARKS: std::cell::RefCell<std::collections::HashMap<isize, winrust_common::drip::Drip>> = std::cell::RefCell::new(std::collections::HashMap::new()); }
pub(super) const MARK_TIMER: usize = 0x5D1;

/// The accent mark of a tree's chosen row, on its way from the one before.
pub(super) fn tree_mark(h: HWND, dc: HDC) {
    let item = send(h, TVM_GETNEXTITEM, TVGN_CARET as usize, 0);
    // the control reads which item it is from the rectangle it answers in
    let mut r = RECT::default();
    unsafe { (&raw mut r).cast::<isize>().write_unaligned(item) };
    if item == 0 || send(h, TVM_GETITEMRECT, 0, &mut r as *mut _ as isize) == 0 { return; }
    let (a, b, moves) = MARKS.with_borrow_mut(|m| {
        if m.len() > 8 { m.retain(|&w, _| unsafe { IsWindow(w as HWND) } != 0); }
        m.entry(h as isize).or_default().at(item, ((r.top + r.bottom) / 2 - px(8)) as f32, px(16) as f32)
    });
    unsafe { winui::round(dc, RECT { left: 0, right: px(3), top: a.round() as i32, bottom: b.round() as i32 }, pal().accent, px(3)) };
    if moves { unsafe { winrust_common::frames::next(GetParent(h), MARK_TIMER) }; }
}

/// The next frame of the marks that move.
pub(super) fn marks_moved(parent: HWND) {
    MARKS.with_borrow(|m| for &h in m.keys() {
        unsafe { if GetParent(h as HWND) == parent { InvalidateRect(h as HWND, &RECT { left: 0, top: 0, right: px(3), bottom: 0x7FFF }, 0); } }
    });
}
