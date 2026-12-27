//! How the previews come and go in the Windows 11 styles: up out of the bar as they appear, along the bar to the next app,
//! and away. The other styles, and Windows with its animation effects off, place and hide them at once.

use super::*;
use i18n::style::{FASTER, NORMAL, fast_out_slow_in};

pub(super) const TIMER: usize = 3;

#[derive(Clone, Copy)]
struct Way { since: u64, from: (i32, i32), to: [i32; 4], alpha: f32, leaving: bool }

thread_local! { static WAY: Cell<Option<Way>> = const { Cell::new(None) }; }

impl Way {
    /// Where it is at `now` and how opaque; true when it is there.
    fn at(&self, now: u64) -> ((i32, i32), f32, bool) {
        let t = (now.saturating_sub(self.since) as f32 / if self.leaving { FASTER } else { NORMAL }).min(1.0);
        if self.leaving { return ((self.to[0], self.to[1]), self.alpha * (1.0 - t), t >= 1.0); }
        let e = fast_out_slow_in(t);
        let mid = |a: i32, b: i32| a + ((b - a) as f32 * e).round() as i32;
        ((mid(self.from.0, self.to[0]), mid(self.from.1, self.to[1])), self.alpha + (1.0 - self.alpha) * e, t >= 1.0)
    }
}

unsafe fn fade(pv: HWND, a: f32) { SetLayeredWindowAttributes(pv, 0, (a * 255.0).round() as u8, LWA_ALPHA); }

/// Shows the previews at `to` (x, y, width, height). `off` says which way the bar lies: they come from there.
pub(super) unsafe fn place(pv: HWND, to: [i32; 4], off: (i32, i32)) {
    let [x, y, w, h] = to;
    let last = WAY.take();
    if !fluent() || !winrust_common::motion::enabled() {
        if GetWindowLongPtrW(pv, GWL_EXSTYLE) & WS_EX_LAYERED as isize != 0 { fade(pv, 1.0); }
        SetWindowPos(pv, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        return;
    }
    if GetWindowLongPtrW(pv, GWL_EXSTYLE) & WS_EX_LAYERED as isize == 0 { SetWindowLongPtrW(pv, GWL_EXSTYLE, GetWindowLongPtrW(pv, GWL_EXSTYLE) | WS_EX_LAYERED as isize); }
    let now = now_ms();
    let (from, alpha) = if IsWindowVisible(pv) != 0 {
        let mut r: RECT = zeroed();
        GetWindowRect(pv, &mut r);
        // from the middle of the last app's, which had another width
        (((r.left + r.right - w) / 2, if last.is_some_and(|l| !l.leaving) { r.top + r.bottom - r.top - h } else { y }), last.map_or(1.0, |l| l.at(now).1))
    } else { ((x + off.0 * sc(14), y + off.1 * sc(14)), 0.0) };
    fade(pv, alpha);
    SetWindowPos(pv, HWND_TOPMOST, from.0, from.1, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    if from == (x, y) && alpha >= 1.0 { return; }
    WAY.set(Some(Way { since: now, from, to, alpha, leaving: false }));
    winrust_common::frames::next(pv, TIMER);
}

/// Starts the previews' way out. False: there is none, hide them now.
pub(super) unsafe fn leave(pv: HWND) -> bool {
    if pv.is_null() || !fluent() || !winrust_common::motion::enabled() || IsWindowVisible(pv) == 0 { WAY.set(None); return false; }
    if WAY.get().is_some_and(|w| w.leaving) { return true; }
    let now = now_ms();
    let mut r: RECT = zeroed();
    GetWindowRect(pv, &mut r);
    let alpha = WAY.get().map_or(1.0, |w| w.at(now).1);
    WAY.set(Some(Way { since: now, from: (r.left, r.top), to: [r.left, r.top, 0, 0], alpha, leaving: true }));
    winrust_common::frames::next(pv, TIMER);
    true
}

/// One frame of the way. True when they have left and are to be hidden.
pub(super) unsafe fn step(pv: HWND) -> bool {
    KillTimer(pv, TIMER);
    let Some(w) = WAY.get() else { return false };
    let ((x, y), alpha, there) = w.at(now_ms());
    if there { WAY.set(None); }
    if there && w.leaving { return true; }
    fade(pv, alpha);
    SetWindowPos(pv, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    if !there { winrust_common::frames::next(pv, TIMER); }
    false
}

/// `topbar --preview previews`: the previews of the first two running apps in turn, then none, over and over, to look at
/// how they move. Nothing else is there.
pub(crate) unsafe fn preview_previews() {
    unsafe extern "system" fn turn(_: HWND, _: u32, _: usize, _: u32) {
        thread_local!(static AT: Cell<usize> = const { Cell::new(0) });
        let k = AT.replace(AT.get() + 1) % 3;
        let on = BTNS.with_borrow(|b| (1..b.len()).filter(|&i| !b[i].wins.is_empty()).nth(k)).filter(|_| k < 2);
        HOT.set(on.map_or(NONE, |i| i as i32));
        if let Some(i) = on { unsafe { show_preview(i as i32, barmon::left() + barmon::width() / 2 + (k as i32) * sc(48)); } }
    }
    let class = wide("topbar_preview_picture");
    let hi = GetModuleHandleW(null());
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(pv_proc), hInstance: hi, lpszClassName: class.as_ptr(), ..zeroed() });
    PVWND.set(CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, class.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), hi, null()));
    load_pins();
    refresh_buttons();
    SetTimer(null_mut(), 0, 1200, Some(turn));
}

#[test]
fn previews_glide_to_their_place_and_fade_where_they_stand() {
    let w = Way { since: 1_000, from: (100, 50), to: [300, 36, 10, 10], alpha: 0.0, leaving: false };
    assert_eq!(w.at(1_000), ((100, 50), 0.0, false));
    assert_eq!(w.at(1_250), ((300, 36), 1.0, true));
    let ((x, _), a, _) = w.at(1_060);
    assert!((200..300).contains(&x) && (0.5..1.0).contains(&a));
    let gone = Way { alpha: 0.5, leaving: true, ..w }.at(1_083);
    assert_eq!(gone, ((300, 36), 0.0, true));
}
