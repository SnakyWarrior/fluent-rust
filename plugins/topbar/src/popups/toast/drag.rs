//! A notification dragged off the screen with the pointer.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Press { pub(super) from: i32, pub(super) last: (i32, u64), pub(super) speed: f32, pub(super) drags: bool }

/// How much of it shows `by` pixels from its place.
pub(super) fn dimmed(by: f32) -> f32 { 1.0 - 0.7 * (by / AT.get().2.max(1) as f32).clamp(0.0, 1.0) }

pub(super) unsafe fn aside(hw: HWND, by: f32) {
    let (x, y, _) = AT.get();
    SetWindowPos(hw, null_mut(), x + by as i32, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    SetLayeredWindowAttributes(hw, 0, crate::paint::atmosphere::fade(dimmed(by)), LWA_ALPHA);
}

pub(super) unsafe fn on_screen(hw: HWND, lp: LPARAM) -> POINT {
    let mut at = POINT { x: lp as i16 as i32, y: (lp >> 16) as i16 as i32 };
    ClientToScreen(hw, &mut at);
    at
}

/// The pointer moved with the button down: the card goes with it to the right, to the left it only gives a little.
pub(super) unsafe fn drag(hw: HWND, mut p: Press, lp: LPARAM) {
    let at = on_screen(hw, lp);
    let (dx, now) = (at.x - p.from, now_ms());
    p.drags |= dx.abs() > sc(6);
    if now > p.last.1 {
        p.speed = 0.5 * p.speed + 0.5 * (at.x - p.last.0) as f32 / (now - p.last.1) as f32;
        p.last = (at.x, now);
    }
    PRESS.set(Some(p));
    if !p.drags { return; }
    ASIDE.set(if dx > 0 { dx as f32 } else { dx as f32 / 8.0 });
    aside(hw, ASIDE.get());
}

/// Let go after a drag: far or fast enough it goes, and stays in the list, as in Windows; else it comes back.
pub(super) unsafe fn drop(hw: HWND, p: Press) {
    if fly::thrown(ASIDE.get(), p.speed) { return leave(TIMED_OUT); }
    PHASE.set((Phase::Back, now_ms()));
    step(hw);
}
