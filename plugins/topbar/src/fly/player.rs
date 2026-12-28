//! What plays now, over quick settings: a card of its own as in Windows 11, with the app, the track, its cover and the three
//! buttons. Measures are Rusty Windows' (MIT, docs/licenses/rusty-windows.txt).
use super::*;
use crate::quick::{MEDIA, Media};
use crate::surface::Surface;

mod cover;

const FRAME: usize = 1;
const LOOK: usize = 2;
const HIGH: i32 = 176;
/// From the panel under it.
const GAP: i32 = 14;
const OUT_MS: f32 = 150.0;

#[derive(Clone, Copy, PartialEq)]
enum Hit { App, Key(u8) }

thread_local! {
    static WND: Cell<HWND> = const { Cell::new(null_mut()) };
    static CANVAS: RefCell<Surface> = RefCell::default();
    static SHOWN: RefCell<Option<Media>> = const { RefCell::new(None) };
    static HOVER: Cell<Option<Hit>> = const { Cell::new(None) };
    static HELD: Cell<Option<Hit>> = const { Cell::new(None) };
    static AT: Cell<(i32, i32, i32)> = const { Cell::new((0, 0, 0)) };
    static LEFT: Cell<u64> = const { Cell::new(0) };
}

pub(super) fn window() -> HWND { if LEFT.get() == 0 { WND.get() } else { null_mut() } }

/// Shows it with the quick settings that opened, or takes it away; does nothing while neither changed.
pub(super) unsafe fn follow() {
    let playing = MEDIA.lock().unwrap().clone().filter(|m| !m.title.is_empty() || !m.artist.is_empty());
    let panel = FH.get();
    if FLY.get() != Some(Kind::Quick) || !crate::fluent() || panel.is_null() || playing.is_none() { return gone(); }
    let first = WND.get().is_null() || LEFT.get() != 0;
    if first && !make() { return; }
    let h = WND.get();
    if SHOWN.with_borrow(|s| !same(s.as_ref(), playing.as_ref())) {
        cover::load(h, playing.as_ref(), sc(58), sc(16));
        SHOWN.set(playing);
        InvalidateRect(h, null(), 0);
    }
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    let mut c: RECT = zeroed();
    GetClientRect(panel, &mut c);
    GetMonitorInfoW(MonitorFromWindow(panel, MONITOR_DEFAULTTONEAREST), &mut mi);
    let ((x, y), high) = (FIN.get(), sc(HIGH));
    let top = if FIN_TOP.get() { y + c.bottom + sc(GAP) } else { y - sc(GAP) - high };
    if top < mi.rcMonitor.top || top + high > mi.rcMonitor.bottom { return gone(); }
    if AT.replace((x, top, c.right)) != (x, top, c.right) || first {
        SetWindowPos(h, null_mut(), x, top, c.right, high, SWP_NOZORDER | SWP_NOACTIVATE);
        crate::material::round(h, c.right, high, sc(16));
        InvalidateRect(h, null(), 0);
    }
    if first {
        step(h);
        ShowWindow(h, SW_SHOWNOACTIVATE);
        winrust_common::frames::next(h, FRAME);
    }
}

/// The same track in the same state: where in it the player is does not show.
fn same(a: Option<&Media>, b: Option<&Media>) -> bool {
    fn seen(m: &Media) -> (&str, &str, &str, bool, (bool, bool)) { (&m.title, &m.artist, &m.app_id, m.playing, m.can) }
    a.map(seen) == b.map(seen)
}

unsafe fn make() -> bool {
    gone();
    let class = wide("topbar_player");
    let hi = GetModuleHandleW(null());
    let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: class.as_ptr(), ..zeroed() };
    RegisterClassW(&wc); // fails harmlessly the second time
    let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_LAYERED, class.as_ptr(), null(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), hi, null());
    WND.set(h);
    if !h.is_null() { SetTimer(h, LOOK, 1500, None); }
    !h.is_null()
}

pub(super) unsafe fn leave(fade: bool) {
    let h = window();
    if h.is_null() { return; }
    if !fade { return gone(); }
    LEFT.set(now_ms());
    KillTimer(h, LOOK);
    winrust_common::frames::next(h, FRAME);
}

unsafe fn gone() {
    let h = WND.replace(null_mut());
    LEFT.set(0);
    HOVER.set(None);
    HELD.set(None);
    SHOWN.set(None);
    cover::forget();
    if !h.is_null() { DestroyWindow(h); }
}

/// One frame of its way in, with the panel, or out.
unsafe fn step(h: HWND) {
    let now = now_ms();
    let shown = match LEFT.get() {
        0 => opening_opacity(now),
        since => {
            let t = now.saturating_sub(since) as f32 / OUT_MS;
            if t >= 1.0 { return gone(); }
            1.0 - t * t
        }
    };
    let (x, y, _) = AT.get();
    SetLayeredWindowAttributes(h, 0, crate::paint::atmosphere::fade(shown), LWA_ALPHA);
    SetWindowPos(h, null_mut(), x, y + ((1.0 - shown) * sc(if LEFT.get() == 0 { 14 } else { 10 }) as f32) as i32, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    if shown < 1.0 { winrust_common::frames::next(h, FRAME); }
}

/// What can be pressed on a card `w` logical px wide.
fn spots(w: i32) -> [(RECT, Hit); 4] {
    let key = |i: i32| { let mid = w / 2 + 66 * (i - 1); (r(mid - 20, 120, mid + 20, 152), Hit::Key(i as u8)) };
    [(r(16, 10, 200, 42), Hit::App), key(0), key(1), key(2)]
}

unsafe fn paint(c: &mut Surface, cr: RECT, m: &Media) {
    let (body, semi, sign) = (c.font(ui_face(), sc(14), 400), c.font(ui_face(), sc(14), 600), c.font(i18n::style::icon_face(), sc(16), 400));
    let (dc, w) = (c.dc, (cr.right as f32 / SCALE.get()).round() as i32);
    i18n::style::keep_none();
    SetBkMode(dc, TRANSPARENT as i32);
    crate::material::ground(dc, cr, pal().line, sc(16));
    let old = SelectObject(dc, body);
    for (rc, hit) in spots(w) {
        let over = HOVER.get() == Some(hit);
        if over && able(m, hit) { fill(dc, rc, mix(pal().bg, pal().text, if HELD.get() == Some(hit) { 0.04 } else { 0.08 }), sc(8)); }
        let Hit::Key(i) = hit else { continue };
        SelectObject(dc, sign);
        let glyph = match i { 0 => "\u{F8AC}", 2 => "\u{F8AD}", _ if m.playing => "\u{F8AE}", _ => "\u{F5B0}" };
        text(dc, glyph, rc, if able(m, hit) { pal().text } else { mix(pal().bg, pal().text, 0.36) }, DT_CENTER);
    }
    let right = w - if cover::draw(dc, sc(w - 22), sc(74)) { 98 } else { 24 };
    SelectObject(dc, body);
    cover::app(|icon, name| {
        if !icon.is_null() { crate::mac::draw_icon(dc, icon, sc(24) as f32, sc(18) as f32, sc(16) as f32, 0.0); }
        text(dc, name, r(if icon.is_null() { 24 } else { 56 }, 14, w - 60, 38), pal().text, DT_LEFT | DT_END_ELLIPSIS);
    });
    text(dc, &m.artist, r(24, 77, right, 97), pal().text, DT_LEFT | DT_END_ELLIPSIS);
    SelectObject(dc, semi);
    text(dc, if m.title.is_empty() { t!("Без названия", "Untitled", tw: "未命名") } else { &m.title }, r(24, 56, right, 78), pal().text, DT_LEFT | DT_END_ELLIPSIS);
    SelectObject(dc, old);
}

fn able(m: &Media, hit: Hit) -> bool { match hit { Hit::Key(0) => m.can.0, Hit::Key(2) => m.can.1, _ => true } }

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let dpi = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(h);
    let scale = SCALE.replace(if dpi == 0 { SCALE.get() } else { dpi as f32 / 96.0 });
    let out = message(h, m, wp, lp);
    SCALE.set(scale);
    out
}

unsafe fn message(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
    let hit = || {
        let pt = POINT { x: (lp & 0xFFFF) as i16 as i32, y: (lp >> 16 & 0xFFFF) as i16 as i32 };
        spots((AT.get().2 as f32 / SCALE.get()).round() as i32).into_iter().find(|(rc, _)| PtInRect(rc, pt) != 0).map(|s| s.1)
    };
    let over = |to: Option<Hit>| if HOVER.replace(to) != to { InvalidateRect(h, null(), 0); };
    match m {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let wdc = BeginPaint(h, &mut ps);
            let mut cr: RECT = zeroed();
            GetClientRect(h, &mut cr);
            CANVAS.with_borrow_mut(|c| if c.resize(wdc, cr.right, cr.bottom, false) {
                SHOWN.with_borrow(|s| if let Some(m) = s { paint(c, cr, m) });
                crate::material::show(h, wdc, c.dc, cr);
            });
            EndPaint(h, &ps);
        }
        WM_ERASEBKGND => return 1,
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT, // the panel keeps the keyboard, and with it stays open
        WM_TIMER if wp == FRAME => { KillTimer(h, FRAME); step(h); }
        cover::READY if LEFT.get() == 0 => { cover::take(); InvalidateRect(h, null(), 0); }
        WM_TIMER if wp == LOOK => {
            _ = crate::shared::spawn(crate::quick::read_media); // seen at the next look
            follow();
        }
        _ if LEFT.get() != 0 => return DefWindowProcW(h, m, wp, lp),
        WM_MOUSEMOVE => {
            over(hit());
            TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
        }
        WM_MOUSELEAVE => over(None),
        WM_LBUTTONDOWN => {
            HELD.set(hit());
            SetCapture(h);
            InvalidateRect(h, null(), 0);
        }
        WM_LBUTTONUP => {
            let held = HELD.take();
            ReleaseCapture();
            InvalidateRect(h, null(), 0);
            match held.filter(|_| hit() == held) {
                Some(Hit::Key(i)) => { crate::quick::media(i); follow(); }
                Some(Hit::App) => {
                    let id = SHOWN.with_borrow(|s| s.as_ref().map(|m| m.app_id.clone())).unwrap_or_default();
                    if !id.is_empty() { close(); open(&wide(&cover::item(&id))); }
                }
                None => {}
            }
        }
        WM_CAPTURECHANGED => if HELD.take().is_some() { InvalidateRect(h, null(), 0); },
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}

#[cfg(test)]
#[test]
fn the_card_is_drawn_again_only_for_what_shows() {
    let with = |f: fn(&mut Media)| { let mut m = Media::default(); m.title = "One".into(); m.playing = true; f(&mut m); m };
    let a = with(|_| {});
    assert!(same(Some(&a), Some(&with(|m| (m.pos, m.at) = (900, 5)))));
    assert!(!same(Some(&a), Some(&with(|m| m.playing = false))));
    assert!(!same(Some(&a), None));
    // the buttons stand apart and under the words
    let s = spots(360);
    assert!(s[1..].windows(2).all(|p| p[0].0.right < p[1].0.left) && s[0].0.bottom < s[1].0.top);
}
