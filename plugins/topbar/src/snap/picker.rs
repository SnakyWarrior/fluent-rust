//! The snap layouts: on Win+Z by the window's top right corner, chosen with the mouse, with the arrows, or with the number
//! of the layout and then the number of the place. Also under a maximize button the pointer rests on.
use super::*;
use super::zones::{LAYOUTS, SIZE, hit, part, tile, toward};
use crate::surface::Surface;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

const FRAME: usize = 1;
const REST: usize = 2;
const REST_MS: u32 = 250;
const RISE_MS: f32 = winrust_common::style::FAST;

#[derive(Clone, Copy, Default)]
struct Pick { target: isize, over: Option<(usize, usize)>, layout: Option<usize>, keyed: bool }

thread_local! {
    static WND: Cell<HWND> = const { Cell::new(null_mut()) };
    static PICK: Cell<Option<Pick>> = const { Cell::new(None) }; // while it is open
    static SINCE: Cell<(u64, i32, i32)> = const { Cell::new((0, 0, 0)) }; // when it opened and where it stands
    static RESTED: Cell<(i32, i32, bool)> = const { Cell::new((0, 0, false)) }; // the pointer's place, asked about already
    static CANVAS: RefCell<Surface> = RefCell::default();
}

unsafe fn window() -> HWND {
    let h = WND.get();
    if !h.is_null() && IsWindow(h) != 0 { return h; }
    let h = super::popup("topbar_snap", proc, WS_EX_LAYERED);
    WND.set(h);
    h
}

fn change(f: impl FnOnce(&mut Pick)) {
    let Some(old) = PICK.get() else { return };
    let mut p = old;
    f(&mut p);
    PICK.set(Some(p));
    if (p.over, p.layout, p.keyed) != (old.over, old.layout, old.keyed) { unsafe { InvalidateRect(WND.get(), null(), 0) }; }
}

/// Win+Z: opens for the window in front, or closes.
pub(crate) unsafe fn toggle() {
    if PICK.get().is_some() { return close(true); }
    let w = GetForegroundWindow();
    let mut r: RECT = zeroed();
    if !super::snappable(w) || GetWindowRect(w, &mut r) == 0 { return; }
    let (wide_, _) = size();
    open(w, (r.right - wide_ - sc(8), r.top + sc(40)), true);
}

fn size() -> (i32, i32) { (sc(SIZE.0 as i32), sc(SIZE.1 as i32)) }

pub(super) unsafe fn open(w: HWND, (x, y): (i32, i32), keyed: bool) {
    let h = window();
    if h.is_null() { return; }
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..zeroed() };
    if GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 { return; }
    let (cx, cy) = size();
    let a = mi.rcWork;
    let x = x.min(a.right - cx - sc(8)).max(a.left + sc(8));
    let y = y.min(a.bottom - cy - sc(8)).max(a.top + sc(8));
    PICK.set(Some(Pick { target: w as isize, keyed, ..Default::default() }));
    SINCE.set((now_ms(), x, y));
    SetWindowTextW(h, wide(t!("Макеты прикрепления", "Snap layouts", tw: "貼齊版面配置")).as_ptr());
    SetWindowPos(h, HWND_TOPMOST, x, y, cx, cy, SWP_NOACTIVATE | SWP_NOREDRAW);
    crate::material::round(h, cx, cy, sc(16));
    step(h);
    ShowWindow(h, SW_SHOWNOACTIVATE);
    InvalidateRect(h, null(), 0);
    if keyed { force_fg(h); } else { SetTimer(h, REST, REST_MS, None); }
}

/// `back`: the window it was for gets the keys again.
unsafe fn close(back: bool) {
    let Some(p) = PICK.take() else { return };
    let h = WND.get();
    let ours = GetForegroundWindow() == h;
    ShowWindow(h, SW_HIDE);
    if back && ours && IsWindow(p.target as HWND) != 0 { force_fg(p.target as HWND); }
    watch();
}

/// One frame of its way in.
unsafe fn step(h: HWND) {
    let (since, x, y) = SINCE.get();
    let t = if winrust_common::motion::enabled() { (now_ms().saturating_sub(since) as f32 / RISE_MS).min(1.0) } else { 1.0 };
    let k = winrust_common::style::fast_out_slow_in(t);
    SetWindowPos(h, null_mut(), x, y - ((1.0 - k) * sc(12) as f32) as i32, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    SetLayeredWindowAttributes(h, 0, crate::paint::atmosphere::fade(k), LWA_ALPHA);
    if t < 1.0 { winrust_common::frames::next(h, FRAME); }
}

unsafe fn choose(layout: usize, k: usize) {
    let Some(p) = PICK.get() else { return };
    let w = p.target as HWND;
    let Some(&zone) = LAYOUTS.get(layout).and_then(|l| l.get(k)) else { return };
    close(true);
    if IsWindow(w) == 0 { return; }
    arrow::into_zone(w, zone, w);
    let rest = LAYOUTS[layout].iter().enumerate().filter(|v| v.0 != k).map(|v| *v.1).collect();
    assist::offer(w, rest);
}

unsafe fn key(vk: u16) {
    let Some(p) = PICK.get() else { return };
    let digit = match vk {
        0x31..=0x39 => Some((vk - 0x31) as usize),
        VK_NUMPAD1..=VK_NUMPAD9 => Some((vk - VK_NUMPAD1) as usize),
        _ => None,
    };
    let go = |d| change(|p| p.over = Some(p.over.map_or((p.layout.unwrap_or(0), 0), |o| toward(o, d))));
    match (vk, digit) {
        (_, Some(n)) => match p.layout {
            None if n < LAYOUTS.len() => change(|p| { p.layout = Some(n); p.over = None; p.keyed = true; }),
            Some(l) => choose(l, n),
            _ => {}
        },
        (VK_ESCAPE | VK_BACK, _) if p.layout.is_some() => change(|p| p.layout = None),
        (VK_ESCAPE, _) => close(true),
        (VK_LEFT, _) => go((-1.0, 0.0)),
        (VK_RIGHT, _) => go((1.0, 0.0)),
        (VK_UP, _) => go((0.0, -1.0)),
        (VK_DOWN, _) => go((0.0, 1.0)),
        (VK_RETURN | VK_SPACE, _) => if let Some((l, k)) = p.over { choose(l, k) },
        _ => {}
    }
}

/// Starts or ends the watch for a pointer resting on a maximize button. While Explorer runs it is ours only when its own is off.
pub(crate) unsafe fn watch() {
    use winrust_common::shell_opts::{snap_flyout, snap_flyout_ours};
    let on = fluent() && if EXPLORER_UP.load(Relaxed) { snap_flyout_ours() } else { snap_flyout() || snap_flyout_ours() };
    let h = window();
    if on { SetTimer(h, REST, REST_MS, None); } else { KillTimer(h, REST); }
}

/// The window whose maximize button is under the pointer.
unsafe fn max_button(p: POINT) -> Option<HWND> {
    let w = GetAncestor(WindowFromPoint(p), GA_ROOT);
    let mut r: RECT = zeroed();
    // only the strip a caption can be in: no other window is asked anything
    if w.is_null() || GetWindowRect(w, &mut r) == 0 || p.y > r.top + sc(56) || p.x < r.right - sc(180) || !super::snappable(w) { return None; }
    let mut at = 0usize;
    let place = (p.x as u16 as u32 | (p.y as u16 as u32) << 16) as i32 as LPARAM;
    (SendMessageTimeoutW(w, WM_NCHITTEST, 0, place, SMTO_ABORTIFHUNG, 50, &mut at) != 0 && at as u32 == HTMAXBUTTON).then_some(w)
}

unsafe fn rested(h: HWND) {
    let (x, y) = cursor();
    if let Some(p) = PICK.get() {
        if p.keyed { return; }
        let mut r: RECT = zeroed();
        GetWindowRect(h, &mut r);
        let near = x >= r.left && x < r.right && y >= r.top - sc(24) && y < r.bottom;
        if !near && max_button(POINT { x, y }) != Some(p.target as HWND) { close(false); }
        return;
    }
    let (ox, oy, asked) = RESTED.get();
    let still = (x, y) == (ox, oy);
    RESTED.set((x, y, still));
    if !still || asked || GetAsyncKeyState(VK_LBUTTON as i32) < 0 { return; }
    if let Some(w) = max_button(POINT { x, y }) { open(w, (x - size().0 / 2, y + sc(20)), false); }
}

unsafe fn paint(dc: HDC, c: &mut Surface, cr: RECT, p: Pick) {
    let px = |r: [f32; 4]| { let v = |f: f32| (f * sc(100) as f32 / 100.0).round() as i32; RECT { left: v(r[0]), top: v(r[1]), right: v(r[2]), bottom: v(r[3]) } };
    let (small, big) = (c.font(ui_face(), sc(12), 600), c.font(ui_face(), sc(14), 600));
    crate::material::ground(dc, cr, pal().line, sc(16));
    SetBkMode(dc, TRANSPARENT as i32);
    let old = SelectObject(dc, small);
    let hold = crate::material::held(p.over.is_some());
    for (i, zones) in LAYOUTS.iter().enumerate() {
        let quiet = p.layout.is_some_and(|l| l != i);
        for (k, &z) in zones.iter().enumerate() {
            let (r, over) = (px(part(i, z)), p.over == Some((i, k)));
            let (face, edge) = match (over, quiet) {
                (true, _) => { let a = if hold { mix(pal().accent, pal().bg, 0.2) } else { pal().accent }; (a, a) }
                (_, true) => (mix(pal().bg, pal().text, 0.05), mix(pal().bg, pal().text, 0.08)),
                _ => (mix(pal().bg, pal().text, 0.14), mix(pal().bg, pal().text, 0.26)),
            };
            fill(dc, r, edge, sc(8));
            fill(dc, RECT { left: r.left + 1, top: r.top + 1, right: r.right - 1, bottom: r.bottom - 1 }, face, sc(8) - 2);
            if p.layout == Some(i) {
                text(dc, &(k + 1).to_string(), r, if over { mix(pal().bg, face, 0.1) } else { pal().text }, DT_CENTER);
            }
        }
        if p.keyed && p.layout.is_none() {
            // the layout's number, on a badge in its middle
            SelectObject(dc, big);
            let t = px(tile(i));
            let (x, y, s) = ((t.left + t.right) / 2, (t.top + t.bottom) / 2, sc(12));
            let b = RECT { left: x - s, top: y - s, right: x + s, bottom: y + s };
            fill(dc, b, pal().bg, sc(8));
            text(dc, &(i + 1).to_string(), b, pal().text, DT_CENTER);
            SelectObject(dc, small);
        }
    }
    SelectObject(dc, old);
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = || { let k = sc(100) as f32 / 100.0; hit((lp & 0xFFFF) as i16 as f32 / k, (lp >> 16 & 0xFFFF) as i16 as f32 / k) };
    match m {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let wdc = BeginPaint(h, &mut ps);
            let mut cr: RECT = zeroed();
            GetClientRect(h, &mut cr);
            CANVAS.with_borrow_mut(|c| if let Some(p) = PICK.get() && c.resize(wdc, cr.right, cr.bottom, false) {
                paint(c.dc, c, cr, p);
                crate::material::show(h, wdc, c.dc, cr);
            });
            EndPaint(h, &ps);
        }
        WM_ERASEBKGND => return 1,
        WM_TIMER if wp == FRAME => { KillTimer(h, FRAME); if PICK.get().is_some() { step(h) } }
        WM_TIMER if wp == REST => rested(h),
        WM_MOUSEMOVE => {
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
            let over = at();
            change(|p| p.over = over);
        }
        WM_MOUSELEAVE => change(|p| p.over = None),
        WM_LBUTTONDOWN => { InvalidateRect(h, null(), 0); }
        WM_LBUTTONUP => if let Some((l, k)) = at() { choose(l, k) } else { InvalidateRect(h, null(), 0); },
        WM_KEYDOWN => key(wp as u16),
        WM_ACTIVATE if wp & 0xFFFF == 0 => close(false),
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}
