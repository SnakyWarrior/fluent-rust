//! topbar flyouts: a menu's row that opens in place. The rows it holds unfold under it, with no second menu at the side.

use super::*;

// how far the rows are out (0..1), when that was, and whether they are asked for
thread_local! { static OUT: Cell<(f32, u64, bool)> = const { Cell::new((0.0, 0, false)) }; }

pub(in crate::fly) fn reset() { OUT.take(); }
pub(in crate::fly) fn asked() -> bool { OUT.get().2 }
pub(in crate::fly) fn out() -> f32 { OUT.get().0 }

/// true: row `i` holds others, and shows or folds them.
pub(in crate::fly) fn press(i: usize) -> bool {
    if !MITEMS.with_borrow(|m| m.get(i).is_some_and(|it| it.more)) { return false; }
    let (at, _, open) = OUT.get();
    OUT.set((at, unsafe { now_ms() }, !open));
    unsafe { invalidate() };
    true
}

/// Before a frame: the rows come a little further and the window follows.
pub(in crate::fly) unsafe fn grow(hw: HWND) {
    let (at, then, open) = OUT.get();
    let goal = if open { 1.0 } else { 0.0 };
    if at == goal { return; }
    let now = now_ms();
    let next = if winrust_common::motion::enabled() { step(at, goal, now.saturating_sub(then).clamp(8, 50) as f32) } else { goal };
    OUT.set((next, now, open));
    resize_state_panel(hw, Kind::Menu);
}
pub(in crate::fly) fn growing() -> bool { let (at, _, open) = OUT.get(); at != if open { 1.0 } else { 0.0 } }

/// Fast at first, slow at the end, as WinUI's own.
fn step(at: f32, goal: f32, ms: f32) -> f32 {
    let next = goal + (at - goal) * (-ms / 45.0).exp();
    if (next - goal).abs() < 0.01 { goal } else { next }
}

#[test]
fn rows_unfold_under_the_one_that_holds_them() {
    reset();
    MHEAD.set(None);
    MITEMS.set(vec![MItem::new("Run"), MItem::new("Power").more(), MItem::new("Sleep").part("\u{E708}"), MItem::new("Desktop")]);
    let seen = || rects(Kind::Menu).iter().filter(|(_, a)| matches!(a, Act::Menu(_))).count();
    let shut = menu_rows();
    assert_eq!((seen(), shut.0[2].0), (3, shut.0[2].1), "a folded row takes no room and no click");
    assert!(!press(0) && press(1) && asked());
    let (mut at, mut frames) = (0.0, 0);
    while at < 1.0 { let n = step(at, 1.0, 16.0); assert!(n > at); at = n; frames += 1; }
    assert!((8..30).contains(&frames), "about a quarter of a second: {frames}");
    OUT.set((1.0, 0, true));
    let open = menu_rows();
    assert_eq!((seen(), open.1 - shut.1), (4, open.0[0].1 - open.0[0].0));
    MITEMS.set(Vec::new());
    reset();
}
