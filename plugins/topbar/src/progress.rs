//! An app's progress on its button (#2671): ITaskbarList3::SetProgressValue and SetProgressState arrive on our task band
//! (tray/proc.rs), as the overlay icons do. A line over the icon's lower edge shows it: green, yellow while paused, red
//! after an error, and a short piece going from left to right while the app cannot say how far it is. In the Windows 11
//! styles it takes the place of the running mark under the icon, with the colours and the motion of WinUI's ProgressBar.

use super::*;

pub(crate) const SET_VALUE: u32 = WM_USER + 64; // how far it is, out of FULL
pub(crate) const SET_STATE: u32 = WM_USER + 65; // a TBPF_ flag
const FULL: u32 = 65_534; // what 100 % is sent as (seen on Windows 11 26H2)
const TIMER: usize = 61; // on the bar, with a procedure of its own
const STEP_MS: u32 = 150;
const STEPS: u64 = 8; // of the piece from left to right

/// In the order of importance: of several windows behind one button the last kind here is shown.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Kind {
    Busy, // no idea how far
    Running,
    Paused,
    Failed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Progress {
    kind: Kind,
    value: u32,
}

thread_local! {
    /// How far each window's line is drawn (0..1), on its way to its value, and when that was.
    static DRAWN: RefCell<Vec<(HWND, f32, u64)>> = const { RefCell::new(Vec::new()) };
    static ALL: RefCell<Vec<(HWND, Progress)>> = const { RefCell::new(Vec::new()) };
}

/// A value alone starts the progress and ends "no idea how far"; paused and failed stay until the app says otherwise.
fn with_value(old: Option<Progress>, value: usize) -> Option<Progress> {
    let kind = old.map_or(Kind::Running, |p| p.kind.max(Kind::Running));
    Some(Progress { kind, value: value.min(FULL as usize) as u32 })
}

fn with_state(old: Option<Progress>, flags: isize) -> Option<Progress> {
    let kind = match flags as i32 {
        f if f & TBPF_ERROR != 0 => Kind::Failed,
        f if f & TBPF_PAUSED != 0 => Kind::Paused,
        f if f & TBPF_NORMAL != 0 => Kind::Running,
        f if f & TBPF_INDETERMINATE != 0 => Kind::Busy,
        _ => return None, // TBPF_NOPROGRESS
    };
    Some(Progress { kind, value: old.map_or(0, |p| p.value) })
}

/// What a button shows for its windows: the most important kind, and of equals the one that is furthest behind.
fn pick(all: &[(HWND, Progress)], wins: &[HWND]) -> Option<Progress> {
    all.iter().filter(|(w, _)| wins.contains(w)).map(|&(_, p)| p).max_by_key(|p| (p.kind, std::cmp::Reverse(p.value)))
}

/// Where the coloured part of a line of `size` starts and how long it is; None: nothing to show (yet).
fn piece(p: Progress, size: i32, step: u64) -> Option<(i32, i32)> {
    match (p.kind, p.value) {
        (Kind::Busy, _) => {
            let len = (size / 3).max(1);
            Some(((size - len) * (step % STEPS) as i32 / (STEPS as i32 - 1), len))
        }
        (Kind::Running, 0) => None,
        (_, 0) => Some((0, size)), // stopped before it knew how far it was: the colour is what counts
        (_, v) => Some((0, ((size as i64 * v as i64 / FULL as i64) as i32).max(1))),
    }
}

unsafe fn repaint() {
    let bar = BAR.load(Relaxed) as HWND;
    if !bar.is_null() { InvalidateRect(bar, null(), 0); }
    second::invalidate();
}

/// SET_VALUE or SET_STATE for the window `w`. Apps send hundreds of values: only a new per cent draws the bar again.
pub(crate) unsafe fn receive(msg: u32, w: HWND, lp: LPARAM) {
    if IsWindow(w) == 0 { return; }
    let look = |p: Option<Progress>| p.map(|p| (p.kind, p.value * 100 / FULL, p.value == 0));
    let (old, new) = ALL.with_borrow_mut(|all| {
        let at = all.iter().position(|&(x, _)| x == w);
        let old = at.map(|i| all[i].1);
        let new = if msg == SET_VALUE { with_value(old, lp as usize) } else { with_state(old, lp) };
        match (at, new) {
            (Some(i), Some(p)) => all[i].1 = p,
            (Some(i), None) => _ = all.swap_remove(i),
            (None, Some(p)) => all.push((w, p)),
            (None, None) => {}
        }
        (old, new)
    });
    if look(old) == look(new) { return; }
    repaint();
    let bar = BAR.load(Relaxed) as HWND;
    if !bar.is_null() && new.is_some_and(|p| p.kind == Kind::Busy) && winrust_common::motion::enabled() {
        SetTimer(bar, TIMER, if fluent() { 15 } else { STEP_MS }, Some(tick));
    }
}

/// Moves the piece of the busy ones, for as long as there is one.
unsafe extern "system" fn tick(bar: HWND, _msg: u32, id: usize, _time: u32) {
    if ALL.with_borrow(|all| all.iter().any(|(_, p)| p.kind == Kind::Busy)) { repaint(); } else { KillTimer(bar, id); }
}

/// Closed windows take their progress along.
pub(crate) fn forget_closed() {
    DRAWN.with_borrow_mut(|v| v.retain(|e| unsafe { IsWindow(e.0) } != 0));
    ALL.with_borrow_mut(|all| all.retain(|&(w, _)| unsafe { IsWindow(w) } != 0));
}

/// The two pieces of WinUI's busy ProgressBar `ms` after its start, from and to in parts of the line. A round takes two seconds.
fn busy(ms: u64) -> [(f32, f32); 2] {
    let t = (ms % 2000) as f32 / 1000.0;
    let go = |t: f32| { // its spline 0.4,0 0.6,1
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        let at = |s: f32, a: f32, b: f32| 3.0 * (1.0 - s) * (1.0 - s) * s * a + 3.0 * (1.0 - s) * s * s * b + s * s * s;
        for _ in 0..12 { let m = (lo + hi) / 2.0; if at(m, 0.4, 0.6) < t { lo = m } else { hi = m } }
        at(lo, 0.0, 1.0)
    };
    let piece = |wide: f32, from: f32, to: f32, t: f32| { let x = from + (to - from) * go(t.clamp(0.0, 1.0)); (x.clamp(0.0, 1.0), (x + wide).clamp(0.0, 1.0)) };
    [piece(0.4, -0.4, 1.2, t / 1.5), piece(0.6, -0.9, 1.0, (t - 0.75) / 1.25)]
}

/// The line under an icon in the Windows 11 styles, `mid` its middle; false: nothing goes on, the running mark stays.
pub(crate) unsafe fn line(dc: HDC, mid: i32, top: i32, wins: &[HWND]) -> bool {
    let Some(p) = ALL.with_borrow(|all| pick(all, wins)).filter(|_| fluent()) else { return false };
    let (wide, high, light) = (sc(24), sc(3), style().light());
    let left = mid - wide / 2;
    let whole = RECT { left, top, right: left + wide, bottom: top + high };
    let part = |(a, b): (f32, f32), col: u32| {
        let r = RECT { left: left + (wide as f32 * a).round() as i32, right: left + (wide as f32 * b).round() as i32, ..whole };
        if r.right > r.left { fill(dc, RECT { right: r.right.max(r.left + high).min(whole.right), left: r.left.min(whole.right - high), ..r }, col, high); }
    };
    let (now, moves) = (now_ms(), winrust_common::motion::enabled());
    part((0.0, 1.0), mix(pal().bg, pal().text, 0.28));
    if p.kind == Kind::Busy {
        for piece in busy(if moves { now } else { 1000 }) { part(piece, pal().accent); }
        return true;
    }
    let goal = if p.value == 0 && p.kind != Kind::Running { 1.0 } else { p.value as f32 / FULL as f32 };
    let at = DRAWN.with_borrow_mut(|v| {
        let Some(e) = wins.first().and_then(|&w| { if !v.iter().any(|e| e.0 == w) { v.push((w, 0.0, now)); } v.iter_mut().find(|e| e.0 == w) }) else { return goal };
        let gone = now.saturating_sub(e.2).clamp(8, 50) as f32;
        e.1 = if !moves || (goal - e.1).abs() < 0.01 { goal } else { goal + (e.1 - goal) * (-gone / 90.0).exp() };
        e.2 = now;
        if e.1 != goal { BUSY.set(true); }
        e.1
    });
    let col = match (p.kind, light) { // WinUI's caution and critical
        (Kind::Paused, true) => rgb(0x9D, 0x5D, 0x00),
        (Kind::Paused, _) => rgb(0xFC, 0xE1, 0x00),
        (Kind::Failed, true) => rgb(0xC4, 0x2B, 0x1C),
        (Kind::Failed, _) => rgb(0xFF, 0x99, 0xA4),
        _ => pal().accent,
    };
    part((0.0, at), col);
    true
}

/// The line over the lower edge of an icon at `x`, `y`; `glass`: on the Oxid dock, whose shapes let the glass through.
pub(crate) unsafe fn paint(dc: HDC, x: i32, y: i32, size: i32, wins: &[HWND], glass: bool) {
    if fluent() && !vert() && !glass { return; } // `line` has it
    let Some(p) = ALL.with_borrow(|all| pick(all, wins)) else { return };
    let step = if winrust_common::motion::enabled() { GetTickCount64() / STEP_MS as u64 } else { STEPS / 2 };
    let Some((at, len)) = piece(p, size, step) else { return };
    let col = match p.kind { Kind::Busy | Kind::Running => GOOD, Kind::Paused => WARN, Kind::Failed => BAD };
    let h = (size / 6).max(sc(3));
    let (top, len) = (y + size - h, len.max(h.min(size)));
    let left = x + at.min(size - len);
    if glass {
        let r = h as f32 / 2.0;
        mac::fill_round(dc, x as f32, top as f32, size as f32, h as f32, r, 0, 0.5);
        mac::fill_round(dc, left as f32, top as f32, len as f32, h as f32, r, col, 1.0);
        return;
    }
    let part = |l: i32, len: i32, rim: i32| RECT { left: l - rim, top: top - rim, right: l + len + rim, bottom: top + h + rim };
    let rim = sc(1);
    fill(dc, part(x, size, rim), pal().bg, h + 2 * rim);
    fill(dc, part(x, size, 0), mix(pal().bg, pal().text, 0.3), h);
    fill(dc, part(left, len, 0), col, h);
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEW: Option<Progress> = None;

    #[test]
    fn values_and_states_as_the_taskbar_takes_them() {
        let half = with_value(NEW, 32_767);
        assert_eq!(half, Some(Progress { kind: Kind::Running, value: 32_767 }));
        assert_eq!(with_value(NEW, usize::MAX).unwrap().value, FULL);
        let (failed, paused) = (with_state(half, TBPF_ERROR as isize), with_state(half, TBPF_PAUSED as isize));
        assert_eq!((failed.unwrap().kind, paused.unwrap().kind, failed.unwrap().value), (Kind::Failed, Kind::Paused, 32_767));
        assert_eq!(with_value(failed, 40_000).unwrap().kind, Kind::Failed); // a value alone does not make it run again
        assert_eq!(with_state(failed, TBPF_NORMAL as isize), half);
        assert_eq!(with_value(with_state(NEW, TBPF_INDETERMINATE as isize), 10), Some(Progress { kind: Kind::Running, value: 10 }));
        assert_eq!((with_state(half, 0), with_state(NEW, 0)), (None, None));
    }

    #[test]
    fn a_button_shows_the_window_that_matters_most() {
        let w = |n: usize| n as HWND;
        let p = |kind, value| Progress { kind, value };
        let all = [(w(1), p(Kind::Running, 60_000)), (w(2), p(Kind::Running, 9)), (w(3), p(Kind::Paused, 500)), (w(4), p(Kind::Busy, 0))];
        assert_eq!(pick(&all, &[w(1), w(2), w(4)]), Some(p(Kind::Running, 9)));
        assert_eq!(pick(&all, &[w(1), w(2), w(3)]).unwrap().kind, Kind::Paused);
        assert_eq!(pick(&all, &[w(4)]).unwrap().kind, Kind::Busy);
        assert_eq!(pick(&all, &[w(9)]), None);
    }

    #[test]
    fn the_line_stays_inside_the_icon() {
        let p = |kind, value| Progress { kind, value };
        assert_eq!(piece(p(Kind::Running, 0), 24, 0), None);
        assert_eq!(piece(p(Kind::Running, 1), 24, 0), Some((0, 1)));
        assert_eq!(piece(p(Kind::Running, FULL / 2), 24, 0), Some((0, 12)));
        assert_eq!(piece(p(Kind::Running, FULL), 24, 0), Some((0, 24)));
        assert_eq!(piece(p(Kind::Failed, 0), 24, 0), Some((0, 24)));
        let steps: Vec<_> = (0..STEPS).map(|s| piece(p(Kind::Busy, 0), 24, s).unwrap()).collect();
        assert_eq!((steps[0], steps[7]), ((0, 8), (16, 8)));
        assert!(steps.windows(2).all(|s| s[0].0 < s[1].0));
    }

    #[test]
    fn in_windows_11_the_line_takes_the_place_of_the_mark() {
        if !fluent() { return; } // run with WINRUST_STYLE=win11-dark
        unsafe {
            let screen = GetDC(null_mut());
            let (dc, bmp) = (CreateCompatibleDC(screen), CreateCompatibleBitmap(screen, 240, 20));
            ReleaseDC(null_mut(), screen);
            let old = SelectObject(dc, bmp);
            fill(dc, RECT { left: 0, top: 0, right: 240, bottom: 20 }, pal().bg, 0);
            let w = |n: usize| n as HWND;
            ALL.with_borrow_mut(|v| *v = vec![(w(1), Progress { kind: Kind::Running, value: FULL / 2 }), (w(2), Progress { kind: Kind::Failed, value: 0 }), (w(3), Progress { kind: Kind::Busy, value: 0 })]);
            DRAWN.with_borrow_mut(|v| *v = vec![(w(1), 0.5, 0), (w(2), 1.0, 0)]);
            assert!((1..4).all(|n| line(dc, 60 * n as i32, 8, &[w(n)])) && !line(dc, 20, 8, &[w(9)]));
            assert_eq!(GetPixel(dc, 60 - sc(6), 9), pal().accent);
            assert_ne!(GetPixel(dc, 60 + sc(6), 9), pal().accent);
            assert_eq!(GetPixel(dc, 120, 9), rgb(0xFF, 0x99, 0xA4));
            ALL.with_borrow_mut(Vec::clear);
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
        }
    }

    #[test]
    fn the_busy_line_is_winuis() {
        assert_eq!(busy(0), [(0.0, 0.0); 2]);
        let [a, b] = busy(750);
        assert!((a.0 - 0.4).abs() < 0.02 && (a.1 - 0.8).abs() < 0.02 && b == (0.0, 0.0), "{a:?} {b:?}");
        assert!(busy(1500)[0].0 >= 1.0 && busy(1500)[1].1 > 0.4);
        assert!(busy(1999)[1].0 > 0.99);
    }

    /// Through the task band's own window procedure, up to the colours on the icon.
    #[test]
    fn a_message_ends_up_on_the_icon() {
        unsafe {
            let (w, size) = (GetDesktopWindow(), 48);
            let dc = CreateCompatibleDC(null_mut());
            let screen = GetDC(null_mut());
            let bmp = CreateCompatibleBitmap(screen, 64, 64);
            ReleaseDC(null_mut(), screen);
            let old = SelectObject(dc, bmp);
            let at = |x: i32| { // the line's colour at `x` of the icon, or the background
                FillRect(dc, &RECT { left: 0, top: 0, right: 64, bottom: 64 }, GetStockObject(BLACK_BRUSH));
                paint(dc, 8, 8, size, &[w], false);
                GetPixel(dc, 8 + x, 8 + size - (size / 6).max(sc(3)) / 2)
            };
            let send = |m: u32, v: isize| tray::tray_proc(null_mut(), m, w as usize, v);
            assert_eq!(at(10), 0);
            send(SET_VALUE, FULL as isize / 2);
            assert_eq!(at(10), GOOD);
            assert_ne!(at(40), GOOD);
            send(SET_STATE, TBPF_ERROR as isize);
            assert_eq!(at(10), BAD);
            send(SET_STATE, 0);
            assert_eq!(at(10), 0);
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
        }
    }
}
