//! Snap Assist: after a window went to its place, the next empty place offers the other open windows. One is chosen with
//! the mouse or the keys, and so on until all places are taken; a click beside the cards or Esc leaves the place empty.
use super::*;
use super::zones::{Zone, beside, pixels};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

const LOAD: u32 = WM_APP + 54; // fill the card wp of the offer lp
const WATCH: usize = 1;
const LATER: usize = 2;

#[derive(Default)]
struct Offer {
    zones: Vec<Zone>,    // still empty, the one on offer first
    placed: Vec<HWND>,   // in the order they came
    wins: Vec<HWND>,
    rects: Vec<RECT>,
    cards: Vec<Option<thumbs::Thumbnail>>,
    sel: usize,
    era: isize,
}

thread_local! {
    static WND: Cell<HWND> = const { Cell::new(null_mut()) };
    static OFFER: RefCell<Offer> = RefCell::default();
    static WAITS: Cell<Option<(HWND, [i32; 4])>> = const { Cell::new(None) };
    static OPEN: Cell<bool> = const { Cell::new(false) };
    static HOVER: Cell<(Option<usize>, bool)> = const { Cell::new((None, false)) }; // the card, and whether its close box
}

pub(crate) fn window() -> HWND { WND.get() }

unsafe fn others(placed: &[HWND]) -> Vec<HWND> {
    crate::app_windows(false).into_iter().filter(|w| !placed.contains(w) && super::snappable(*w)).collect()
}

unsafe fn made() -> HWND {
    let mut h = WND.get();
    if h.is_null() || IsWindow(h) == 0 {
        h = super::popup("topbar_assist", proc, 0);
        WND.set(h);
    }
    h
}

/// `w` went to a half or a quarter on its own. The rest is offered once Win is up: until then another arrow may follow.
pub(super) unsafe fn later(w: HWND, taken: [i32; 4]) {
    if EXPLORER_UP.load(Relaxed) { return; } // it offers them itself
    WAITS.set(Some((w, taken)));
    SetTimer(made(), LATER, 60, None);
}

unsafe fn waited(h: HWND) {
    if [VK_LWIN, VK_RWIN].iter().any(|&k| GetAsyncKeyState(k as i32) < 0) { return; }
    KillTimer(h, LATER);
    if let Some((w, taken)) = WAITS.take().filter(|v| GetForegroundWindow() == v.0) { after(w, taken); }
}

unsafe fn after(w: HWND, taken: [i32; 4]) {
    let zones = {
        let _aware = tiler::Aware::new();
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..zeroed() };
        if GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 { return; }
        let four = |r: RECT| [r.left, r.top, r.right, r.bottom];
        let frames: Vec<[i32; 4]> = others(&[w]).into_iter().filter(|&o| IsIconic(o) == 0).map(|o| four(frame(o))).collect();
        beside(four(mi.rcWork), taken, &frames)
    };
    offer(w, zones);
}

/// Offers `zones` one after the other, now that `w` has its place.
pub(super) unsafe fn offer(w: HWND, zones: Vec<Zone>) {
    close(false);
    if !fluent() || !winrust_common::shell_opts::snap_assist() { return; }
    OFFER.with_borrow_mut(|o| *o = Offer { zones, placed: vec![w], era: o.era, ..Default::default() });
    next();
}

unsafe fn next() {
    let (first, zone, wins) = OFFER.with_borrow(|o| (o.placed.first().copied(), o.zones.first().copied(), others(&o.placed)));
    let (Some(first), Some(zone), false) = (first, zone, wins.is_empty()) else { return close(true) };
    let h = made();
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..zeroed() };
    if h.is_null() || GetMonitorInfoW(MonitorFromWindow(first, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 { return close(true); }
    let [l, t, r, b] = pixels([mi.rcWork.left, mi.rcWork.top, mi.rcWork.right, mi.rcWork.bottom], zone);
    let (gap, cx, cy) = (sc(8), r - l - 2 * sc(8), b - t - 2 * sc(8));
    let pad = sc(24);
    let (mut rects, tw, th) = thumbs::grid(wins.len(), cx - 2 * pad, cy - 2 * pad, sc(thumbs::CARD_W * 3 / 2), sc(thumbs::CARD_H * 3 / 2), sc(16));
    let (dx, dy) = ((cx - tw) / 2, (cy - th) / 2);
    for r in &mut rects { *r = RECT { left: r.left + dx, top: r.top + dy, right: r.right + dx, bottom: r.bottom + dy }; }
    let era = OFFER.with_borrow_mut(|o| {
        thumbs::unregister(h, &mut o.cards);
        o.cards = wins.iter().map(|_| None).collect();
        (o.wins, o.rects) = (wins, rects);
        o.sel = 0;
        o.era += 1;
        o.era
    });
    HOVER.set((None, false));
    SetWindowTextW(h, wide(t!("Помощник по прикреплению", "Snap Assist", tw: "貼齊輔助")).as_ptr());
    SetWindowPos(h, HWND_TOPMOST, l + gap, t + gap, cx, cy, SWP_NOACTIVATE);
    crate::material::round(h, cx, cy, sc(16));
    OPEN.set(true);
    ShowWindow(h, SW_SHOWNOACTIVATE);
    InvalidateRect(h, null(), 0);
    force_fg(h);
    SetTimer(h, WATCH, 400, None);
    PostMessageW(h, LOAD, 0, era);
}

/// `back`: the last window that was placed gets the keys.
unsafe fn close(back: bool) {
    if !OPEN.replace(false) { return; }
    let h = WND.get();
    let ours = GetForegroundWindow() == h;
    KillTimer(h, WATCH);
    ShowWindow(h, SW_HIDE);
    let last = OFFER.with_borrow_mut(|o| {
        thumbs::unregister(h, &mut o.cards);
        let last = o.placed.last().copied();
        *o = Offer { era: o.era + 1, ..Default::default() };
        last
    });
    preview_material::release(h);
    if let Some(w) = last.filter(|&w| back && ours && IsWindow(w) != 0) { force_fg(w); }
    snap_group::refresh();
}

unsafe fn load(h: HWND, k: usize, era: isize) {
    let current = || OFFER.with_borrow(|o| o.era == era);
    if !current() { return; }
    let Some((w, r)) = OFFER.with_borrow(|o| Some((*o.wins.get(k)?, *o.rects.get(k)?))) else { return };
    let Some(card) = thumbs::next_card(h, w, &r, current) else { return };
    OFFER.with_borrow_mut(|o| o.cards[k] = card);
    show(&[Some(k)]);
    PostMessageW(h, LOAD, k + 1, era);
}

unsafe fn show(cards: &[Option<usize>]) { OFFER.with_borrow(|o| thumbs::invalidate_cards(WND.get(), &o.rects, cards)) }

unsafe fn pick(k: usize) {
    let Some((w, zone, first)) = OFFER.with_borrow(|o| Some((*o.wins.get(k)?, *o.zones.first()?, *o.placed.first()?))) else { return };
    if IsWindow(w) != 0 {
        arrow::into_zone(w, zone, first);
        SetWindowPos(w, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        OFFER.with_borrow_mut(|o| { o.placed.push(w); o.zones.remove(0); });
    }
    next();
}

unsafe fn key(vk: u16) {
    let (n, old, cols) = OFFER.with_borrow(|o| (o.wins.len(), o.sel, o.rects.iter().take_while(|r| r.top == o.rects[0].top).count()));
    if n == 0 { return; }
    let new = match vk {
        VK_ESCAPE => return close(true),
        VK_RETURN | VK_SPACE => return pick(old),
        VK_TAB if GetKeyState(VK_SHIFT as i32) < 0 => (old + n - 1) % n,
        VK_RIGHT | VK_TAB => (old + 1) % n,
        VK_LEFT => (old + n - 1) % n,
        VK_DOWN => (old + cols).min(n - 1),
        VK_UP => old.saturating_sub(cols),
        _ => return,
    };
    OFFER.with_borrow_mut(|o| o.sel = new);
    show(&[Some(old), Some(new)]);
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = ((lp & 0xFFFF) as i16 as i32, (lp >> 16) as i16 as i32);
    let at = || OFFER.with_borrow(|o| {
        let k = thumbs::card_at(&o.rects, x, y);
        let on_x = k.is_some_and(|k| { let c = thumbs::close_rect(&o.rects[k]); x >= c.left && x < c.right && y >= c.top && y < c.bottom });
        (k, on_x)
    });
    match m {
        WM_PAINT => OFFER.with_borrow(|o| thumbs::paint(h, &o.wins, &o.rects, &o.cards, Some(o.sel), HOVER.get().0)),
        WM_ERASEBKGND => return 1,
        thumbs::CARD_ICON_READY => thumbs::take_exe_icons(),
        LOAD => load(h, wp, lp),
        WM_TIMER if wp == LATER => waited(h),
        // a window that closed meanwhile leaves the offer
        WM_TIMER if wp == WATCH => if OFFER.with_borrow(|o| o.wins.iter().any(|&w| IsWindowVisible(w) == 0)) { next() },
        WM_MOUSEMOVE => {
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
            let new = at();
            let old = HOVER.replace(new);
            if old != new { show(&[old.0, new.0]); }
        }
        WM_MOUSELEAVE => show(&[HOVER.replace((None, false)).0]),
        WM_LBUTTONUP => match at() {
            (Some(k), true) => if let Some(w) = OFFER.with_borrow(|o| o.wins.get(k).copied()) { PostMessageW(w, WM_CLOSE, 0, 0); },
            (Some(k), _) => pick(k),
            _ => close(true),
        },
        WM_KEYDOWN => key(wp as u16),
        WM_ACTIVATE if wp & 0xFFFF == 0 => close(false),
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}
