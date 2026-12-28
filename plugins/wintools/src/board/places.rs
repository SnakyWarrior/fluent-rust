//! The places of a board: what the tree of a Windows console holds, listed at the left. The list shows the rows of one.
use super::{CTL, DATA, ctl_h, show};
use crate::gui::*;
use std::cell::Cell;

pub struct Place {
    pub label: &'static str,
    /// The titles of the columns here; empty: those of the board.
    pub heads: Vec<&'static str>,
}

const TREE: usize = 4;
pub const WIDE: i32 = 230;

thread_local!(static AT: Cell<usize> = const { Cell::new(0) });

pub fn at() -> usize { AT.get() }

pub fn create(h: HWND, places: &[Place]) {
    if places.is_empty() { return; }
    let t = ctl(h, "SysTreeView32", "", WS_TABSTOP | TVS_SHOWSELALWAYS | TVS_FULLROWSELECT, 0, TREE);
    CTL.with(|c| { let mut v = c.get(); v[3] = t as isize; c.set(v) });
    for (i, p) in places.iter().enumerate() { node(t, 0, p.label, i as isize, false); }
    let first = tree_next(t, TVGN_ROOT, 0);
    send(t, TVM_SELECTITEM, TVGN_CARET as usize, first);
}

/// Told of every notification; true: another place was chosen.
pub fn chosen(id: usize, code: u32, lp: LPARAM) -> bool {
    if id != TREE || code != TVN_SELCHANGEDW { return false; }
    AT.set(unsafe { (*(lp as *const NMTREEVIEWW)).itemNew.lParam } as usize);
    true
}

/// Shows the place chosen: its titles, its rows, none of them selected.
pub fn turn(places: &[Place], cols: &[(&'static str, i32)]) {
    let list = ctl_h(0);
    if list.is_null() { return; }
    let heads = places.get(at()).map(|p| p.heads.as_slice()).unwrap_or_default();
    for (i, (usual, _)) in cols.iter().enumerate() {
        let mut t = w(if heads.is_empty() { usual } else { heads.get(i).copied().unwrap_or("") });
        let mut c: LVCOLUMNW = unsafe { std::mem::zeroed() };
        (c.mask, c.pszText) = (LVCF_TEXT, t.as_mut_ptr());
        send(list, LVM_SETCOLUMNW, i, &c as *const _ as isize);
    }
    DATA.with_borrow_mut(|d| d.shown.clear()); // the row chosen in the other place is not looked for here
    show();
}
