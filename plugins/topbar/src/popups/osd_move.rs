//! How the volume and brightness pill comes and goes in the Windows 11 styles: up from the bar, and back down into it. The other
//! styles, and Windows with its animation effects off, place and hide it at once.

use super::*;
use i18n::style::{FAST, NORMAL, fast_out_slow_in};

pub(super) const TIMER: usize = 0x05E;
const RISE: i32 = 24;

#[derive(Clone, Copy)]
struct Way { since: u64, from: f32, to: f32, x: i32, y: i32 }

thread_local! { static WAY: Cell<Option<Way>> = const { Cell::new(None) }; }

impl Way {
    /// How much of the pill is out at `now`, 0 to 1; true when it is there.
    fn at(&self, now: u64) -> (f32, bool) {
        let t = (now.saturating_sub(self.since) as f32 / if self.to > 0.0 { NORMAL } else { FAST }).min(1.0);
        (self.from + (self.to - self.from) * fast_out_slow_in(t), t >= 1.0)
    }
}

unsafe fn put(tw: HWND, w: &Way, out: f32) {
    SetLayeredWindowAttributes(tw, 0, (out * 255.0).round() as u8, LWA_ALPHA);
    SetWindowPos(tw, null_mut(), w.x, w.y + ((1.0 - out) * sc(RISE) as f32).round() as i32, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
}

/// Shows the pill at `to` (x, y, width, height). False: nothing moves here, place it.
pub(super) unsafe fn come(tw: HWND, to: [i32; 4]) -> bool {
    if !fluent() { return false; }
    let ([x, y, w, h], now) = (to, now_ms());
    let seen = IsWindowVisible(tw) != 0;
    let from = match WAY.get() { Some(way) => way.at(now).0, None if seen => 1.0, None => 0.0 };
    let going = WAY.get().is_some_and(|w| w.to > 0.0);
    let way = Way { since: now, from: if winrust_common::motion::enabled() { from } else { 1.0 }, to: 1.0, x, y };
    if !seen { put(tw, &way, way.from); }
    SetWindowPos(tw, HWND_TOPMOST, 0, 0, w, h, SWP_NOMOVE | vol_osd::OSD_SWP_FLAGS);
    if going { return true; }
    put(tw, &way, way.from);
    if way.from >= 1.0 { return true; }
    WAY.set(Some(way));
    winrust_common::frames::next(tw, TIMER);
    true
}

/// Starts the pill's way out. False: hide it now.
pub(super) unsafe fn leave(tw: HWND) -> bool {
    if tw.is_null() || !fluent() || !winrust_common::motion::enabled() || IsWindowVisible(tw) == 0 { return false; }
    let now = now_ms();
    let from = match WAY.get() { Some(w) if w.to == 0.0 => return true, Some(w) => w.at(now).0, None => 1.0 };
    let mut r: RECT = zeroed();
    GetWindowRect(tw, &mut r);
    let (x, y) = WAY.get().map_or((r.left, r.top), |w| (w.x, w.y));
    WAY.set(Some(Way { since: now, from, to: 0.0, x, y }));
    winrust_common::frames::next(tw, TIMER);
    true
}

/// One frame of the way. True when the pill has left and is to be hidden.
pub(super) unsafe fn step(tw: HWND) -> bool {
    KillTimer(tw, TIMER);
    let Some(w) = WAY.get() else { return false };
    let (out, there) = w.at(now_ms());
    if there { WAY.set(None); }
    if there && w.to == 0.0 { return true; }
    put(tw, &w, out);
    if !there { winrust_common::frames::next(tw, TIMER); }
    false
}

/// The level the pill shows while it runs after `level`; `seen`: the pill was there before.
pub(super) unsafe fn glide(level: i32, seen: bool) -> f32 {
    thread_local!(static AT: Cell<(f32, u64)> = const { Cell::new((-1.0, 0)) });
    let ((was, since), now, to) = (AT.get(), now_ms(), level as f32);
    if !seen || !fluent() || !winrust_common::motion::enabled() || was < 0.0 { AT.set((to, now)); return to; }
    let at = to + (was - to) * (-(now.saturating_sub(since).min(50) as f32) / 45.0).exp();
    let at = if (at - to).abs() < 0.2 { to } else { BUSY.set(true); at };
    AT.set((at, now));
    at
}

thread_local! { pub(super) static SEEN: Cell<bool> = const { Cell::new(false) }; } // the pill has been painted since it came

/// Whether the pill is on its way out.
pub(super) fn leaving() -> bool { WAY.get().is_some_and(|w| w.to == 0.0) }

/// Something else takes the window, or it is hidden.
pub(super) fn forget() { WAY.set(None); }

thread_local! { static FAST_TURNS: Cell<bool> = const { Cell::new(false) }; }

/// `topbar --preview osd`: the pill with the volume going up and down and off, over and over; the volume itself is left alone.
pub(crate) unsafe fn preview_osd(fast: bool) {
    unsafe extern "system" fn turn(_: HWND, _: u32, _: usize, _: u32) {
        thread_local!(static AT: Cell<usize> = const { Cell::new(0) });
        const STEPS: [(i32, bool); 9] = [(30, false), (36, false), (62, false), (68, false), (74, false), (66, false), (20, false), (20, true), (20, false)];
        // `osd-fast`: as with the key held, and the pill stays
        let k = AT.replace(AT.get() + 1) % (STEPS.len() + if FAST_TURNS.get() { 0 } else { 4 });
        unsafe { if let Some(&v) = STEPS.get(k) { VOL.set(v); vol_osd::show_osd_pill(TIPWND.get(), vol_osd::OsdKind::Volume); } else if k == STEPS.len() { hide_tip(null_mut()); } }
    }
    let class = wide("topbar_osd_picture");
    let hi = GetModuleHandleW(null());
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(tip_proc), hInstance: hi, lpszClassName: class.as_ptr(), ..zeroed() });
    TIPWND.set(CreateWindowExW(vol_osd::TIP_EX_STYLE, class.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), hi, null()));
    FAST_TURNS.set(fast);
    SetTimer(null_mut(), 0, if fast { 120 } else { 500 }, Some(turn));
}

pub(crate) unsafe fn hide_tip(bar: HWND) {
    KillTimer(bar, 2);
    if shot::notice_on() {
        return; // a screenshot's notice stays its time: the pointer may cross the dock on its way to it
    }
    KillTimer(bar, 6);
    if TIP_OSD.get().is_some() && leave(TIPWND.get()) { return; }
    drop_tip();
}

/// Takes what is on `TIPWND` away at once.
pub(super) unsafe fn drop_tip() {
    TIP_OSD.set(None);
    TIP_BTNS.set(Vec::new());
    thumb_drop();
    let tw = TIPWND.get();
    if !tw.is_null() {
        set_tip_transparent(tw, false);
        if IsWindowVisible(tw) != 0 {
            liquid::forget(tw);
            ShowWindow(tw, SW_HIDE);
        }
    }
}

/// Numeric readout shown in the OSD pill: `"0"` when muted, otherwise `level` clamped to `0..=100`.
pub(super) fn vol_osd_label(level: i32, muted: bool) -> String {
    let shown = if muted { 0 } else { level.clamp(0, 100) };
    shown.to_string()
}

/// What stands where in Windows 11's pill of 192 x 48, `h` px high here. Measures are Rusty Windows'.
pub(super) fn layout(h: i32) -> vol_osd::OsdLayout {
    let at = |l: i32, r: i32| RECT { left: sc(l), top: 0, right: sc(r), bottom: h };
    vol_osd::OsdLayout { icon: at(12, 28), track: RECT { top: sc(22), bottom: sc(26), ..at(41, 152) }, track_h: sc(4), label: at(162, 190) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pill_comes_all_the_way_and_leaves_quicker() {
        let (up, down) = (Way { since: 0, from: 0.0, to: 1.0, x: 0, y: 0 }, Way { since: 0, from: 1.0, to: 0.0, x: 0, y: 0 });
        assert!(up.at(0) == (0.0, false) && up.at(NORMAL as u64 + 1) == (1.0, true));
        assert!(down.at(FAST as u64 + 1) == (0.0, true) && down.at(60).0 > down.at(120).0);
    }
}
