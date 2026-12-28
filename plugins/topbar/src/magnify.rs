//! topbar: the magnifier (Win+Plus, Win+Minus, Win+Esc), in place of Windows' own. The whole screen grows round the pointer,
//! so the pointer always stands on what it clicks; a small window has the zoom, minus, plus and close.
//! It goes by the choices of Settings › Accessibility › Magnifier: zoom increment, inverted colours, the text cursor.

use super::*;
use crate::surface::Surface;
use windows_sys::Win32::UI::Magnification::*;

const TICK: usize = 1;
const KEYS: &str = r"HKCU\Software\Microsoft\ScreenMagnifier";
const MOST: f32 = 16.0;

/// It is on (the keyboard hook asks: Win+Minus and Win+Esc are its own only then).
pub(crate) static ON: AtomicBool = AtomicBool::new(false);

thread_local! {
    static WND: Cell<HWND> = const { Cell::new(null_mut()) };
    static WANT: Cell<f32> = const { Cell::new(1.0) };
    static SHOWN: Cell<f32> = const { Cell::new(1.0) }; // on its way to WANT
    static LAST: Cell<(f32, i32, i32)> = const { Cell::new((0.0, 0, 0)) };
    static AT: Cell<((i32, i32), bool)> = const { Cell::new(((0, 0), false)) }; // the pointer as last seen, and whether the text cursor leads
    static CARET: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
    static OVER: Cell<Option<usize>> = const { Cell::new(None) };
    static CANVAS: RefCell<Surface> = RefCell::default();
}

fn setting(name: &str, default: u32) -> u32 { winrust_common::reg::get_dword(KEYS, name).unwrap_or(default) }

/// One press of plus or minus.
fn step(level: f32, by: u32, more: bool) -> f32 {
    let by = by.clamp(5, 400) as f32 / 100.0;
    (if more { level + by } else { level - by }).clamp(1.0, MOST)
}

/// The left or top end of what is shown: the point `p` keeps its place on the screen while all round it grows.
fn offset(p: i32, level: f32) -> i32 { (p as f32 * (1.0 - 1.0 / level)).round() as i32 }

/// The same with `p` in the middle of the screen `from`..`to`, which nothing outside of comes into.
fn centred(p: i32, from: i32, to: i32, level: f32) -> i32 {
    let half = ((to - from) as f32 / level / 2.0) as i32;
    // the screen's own left end is magnified from the main one's corner, as `offset` has it
    p.clamp(from + half, to - half) - ((from + to) as f32 / 2.0 / level) as i32
}

unsafe fn colours(inverted: bool) {
    let mut t = [0f32; 25];
    for i in 0..5 { t[i * 6] = if inverted && i < 3 { -1.0 } else { 1.0 }; }
    if inverted { t[20..23].fill(1.0); }
    MagSetFullscreenColorEffect(&MAGCOLOREFFECT { transform: t });
}

/// 1 in, 2 out, 0 off. The first press turns it on at 200 %, as Windows' does.
pub(crate) unsafe fn go(what: usize) {
    let on = ON.load(Relaxed);
    match what {
        1 | 2 if on => WANT.set(step(WANT.get(), setting("ZoomIncrement", 100), what == 1)),
        1 if MagInitialize() != 0 => {
            WANT.set(2.0);
            SHOWN.set(1.0);
            LAST.set((0.0, 0, 0));
            ON.store(true, Relaxed);
            if setting("Invert", 0) == 1 { colours(true); }
            panel();
        }
        0 if on => {
            ON.store(false, Relaxed);
            colours(false);
            MagSetFullscreenTransform(1.0, 0, 0);
            MagUninitialize();
            KillTimer(WND.get(), TICK);
            ShowWindow(WND.get(), SW_HIDE);
        }
        _ => {}
    }
    InvalidateRect(WND.get(), null(), 0);
}

unsafe fn caret() -> Option<(i32, i32)> {
    let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..zeroed() };
    if GetGUIThreadInfo(0, &mut g) == 0 || g.hwndCaret.is_null() { return None; }
    let mut p = POINT { x: g.rcCaret.left, y: g.rcCaret.top };
    (ClientToScreen(g.hwndCaret, &mut p) != 0).then_some((p.x, p.y))
}

/// Every few milliseconds: the zoom goes on its way, and the picture after the pointer or the text cursor, whichever moved last.
unsafe fn tick() {
    let (want, now) = (WANT.get(), SHOWN.get());
    let level = if (want - now).abs() < 0.01 || !winrust_common::motion::enabled() { want } else { now + (want - now) * 0.18 };
    SHOWN.set(level);
    let mut p: POINT = zeroed();
    if GetCursorPos(&mut p) == 0 { return; }
    let (was, mut text) = AT.get();
    if (p.x, p.y) != was { text = false; }
    if setting("FollowCaret", 0) == 1 && let Some(c) = caret() && CARET.replace(c) != c { text = true; }
    AT.set(((p.x, p.y), text));
    let (x, y) = if text {
        let (c, mut mi) = (CARET.get(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..zeroed() });
        GetMonitorInfoW(MonitorFromPoint(POINT { x: c.0, y: c.1 }, MONITOR_DEFAULTTONEAREST), &mut mi);
        let m = mi.rcMonitor;
        (centred(c.0, m.left, m.right, level), centred(c.1, m.top, m.bottom, level))
    } else { (offset(p.x, level), offset(p.y, level)) };
    if LAST.replace((level, x, y)) != (level, x, y) { MagSetFullscreenTransform(level, x, y); }
}

const PARTS: [i32; 4] = [40, 72, 40, 40]; // minus, the zoom, plus, close

fn part(i: usize, h: i32) -> RECT {
    let left = sc(4) + PARTS[..i].iter().map(|&w| sc(w)).sum::<i32>();
    RECT { left, top: sc(4), right: left + sc(PARTS[i]), bottom: h - sc(4) }
}

unsafe fn panel() {
    let mut h = WND.get();
    if h.is_null() || IsWindow(h) == 0 {
        h = crate::snap::popup("topbar_magnify", proc, WS_EX_NOACTIVATE);
        if h.is_null() { return; }
        WND.set(h);
        SetWindowTextW(h, wide(t!("Экранная лупа", "Magnifier", ar: "المكبّر", ja: "拡大鏡", pt: "Lupa", zh: "放大镜", es: "Lupa", de: "Bildschirmlupe", fr: "Loupe", tr: "Büyüteç", tw: "放大鏡", uk: "Екранна лупа", pl: "Lupa")).as_ptr());
    }
    let (w, high) = (sc(8 + PARTS.iter().sum::<i32>()), sc(48));
    crate::material::round(h, w, high, sc(16));
    SetWindowPos(h, HWND_TOPMOST, barmon::left() + (barmon::width() - w) / 2, barmon::top() + sc(24), w, high, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    if ON.load(Relaxed) { SetTimer(h, TICK, 10, None); }
    InvalidateRect(h, null(), 0);
}

/// Only its window, for a picture of it: the screen stays as it is.
pub(crate) unsafe fn preview() { WANT.set(2.0); panel(); }

unsafe fn paint(c: &mut Surface, r: RECT) {
    let dc = c.dc;
    crate::material::ground(dc, r, pal().line, sc(16));
    SetBkMode(dc, TRANSPARENT as i32);
    let (small, glyph) = (c.font(ui_face(), sc(14), 400), c.font(winrust_common::style::icon_face(), sc(16), 400));
    let old = SelectObject(dc, small);
    for (i, sign) in ["\u{E738}", "", "\u{E710}", "\u{E8BB}"].into_iter().enumerate() {
        let at = part(i, r.bottom);
        if i == 1 {
            SelectObject(dc, small);
            text(dc, &format!("{} %", (WANT.get() * 100.0).round()), at, pal().text, DT_CENTER);
            continue;
        }
        if OVER.get() == Some(i) { fill(dc, at, mix(pal().bg, pal().text, 0.1), sc(8)); }
        let dead = i == 0 && WANT.get() <= 1.0 || i == 2 && WANT.get() >= MOST;
        SelectObject(dc, glyph);
        text(dc, sign, at, mix(pal().bg, pal().text, if dead { 0.36 } else { 1.0 }), DT_CENTER);
    }
    SelectObject(dc, old);
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let size = || { let mut r: RECT = zeroed(); GetClientRect(h, &mut r); r };
    let at = || {
        let (p, r) = (POINT { x: (lp & 0xFFFF) as i16 as i32, y: (lp >> 16) as i16 as i32 }, size());
        [0, 2, 3].into_iter().find(|&i| PtInRect(&part(i, r.bottom), p) != 0)
    };
    match m {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let (wdc, r) = (BeginPaint(h, &mut ps), size());
            CANVAS.with_borrow_mut(|c| if c.resize(wdc, r.right, r.bottom, false) {
                paint(c, r);
                crate::material::show(h, wdc, c.dc, r);
            });
            EndPaint(h, &ps);
        }
        WM_ERASEBKGND => return 1,
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_TIMER if wp == TICK => tick(),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => match at() {
            Some(i) => go([2, 0, 1, 0][i]),
            None => { ReleaseCapture(); SendMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0); } // beside them: the window goes with the pointer
        },
        WM_MOUSEMOVE => {
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
            let new = at();
            if OVER.replace(new) != new { InvalidateRect(h, null(), 0); }
        }
        WM_MOUSELEAVE => { OVER.set(None); InvalidateRect(h, null(), 0); }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zoom_goes_by_the_chosen_step_between_its_ends() {
        assert_eq!([step(2.0, 100, true), step(2.0, 50, false), step(1.0, 100, false), step(16.0, 100, true)], [3.0, 1.5, 1.0, 16.0]);
    }

    #[test]
    fn the_pointer_stays_on_what_it_points_at_and_the_picture_on_the_screen() {
        for (p, level) in [(0, 2.0), (700, 2.0), (2559, 3.0), (-1200, 4.0)] {
            assert!((((p - offset(p, level)) as f32 * level) - p as f32).abs() <= level, "{p} {level}");
        }
        // both ends of a screen, the main one and one to its right: nothing beside it comes into the picture
        for (from, to) in [(0, 1920), (1920, 3840)] {
            for (p, end) in [(from, from), (to, to)] { assert!(((end - centred(p, from, to, 2.0)) as f32 * 2.0 - end as f32).abs() <= 2.0); }
        }
    }
}
