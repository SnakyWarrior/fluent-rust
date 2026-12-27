//! The phone beside Start, as in Windows 11: a card of its own at Start's right with the phone's state, what it can be used for
//! and its latest notifications. All of it is the card Phone Link keeps for Windows' own Start (`card.rs`).
use super::*;
use crate::surface::Surface;
use winrust_common::phone::{self, FAMILY};

mod card;
mod paint;
mod place;
use card::{Item, Kind};

const FRAME: usize = 1;
const LOOK: usize = 2;
/// Its width, and how far it stands from Start.
const WIDE: i32 = 264;
const GAP: i32 = 12;
const FOOT: i32 = 64;
const OUT_MS: f32 = 150.0;

#[derive(Default)]
struct Panel { items: Vec<Item>, at: Vec<RECT>, top: i32, foot: i32, total: i32, scroll: f32, goal: f32, stamp: Option<std::time::SystemTime> }

thread_local! {
    static THERE: Cell<bool> = const { Cell::new(false) };
    static WND: Cell<HWND> = const { Cell::new(null_mut()) };
    static CANVAS: RefCell<Surface> = RefCell::default();
    static PANEL: RefCell<Panel> = RefCell::default();
    static HOVER: Cell<Option<usize>> = const { Cell::new(None) };
    static HELD: Cell<Option<usize>> = const { Cell::new(None) };
    static AT: Cell<(i32, i32, i32)> = const { Cell::new((0, 0, 0)) };
    static LEFT: Cell<u64> = const { Cell::new(0) };
    static LAST: Cell<u64> = const { Cell::new(0) };
}

fn file() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Packages").join(FAMILY).join(r"LocalState\StartMenu\StartMenuCompanion.json")
}

/// Windows' own switch for it (Settings > Personalization > Start), and Phone Link has something to show.
pub(super) fn there() -> bool { THERE.get() && !seek::on() }
/// Asked once for every Start that opens.
pub(super) fn ask() { THERE.set(crate::start_fluent() && phone::beside_start() && file().is_file()); }

pub(super) fn window() -> HWND { if LEFT.get() == 0 { WND.get() } else { null_mut() } }

/// Shows it with the Start whose window is made.
pub(super) unsafe fn show() {
    gone();
    if !there() || !phone::unfolded() || PREVIEW.load(Relaxed) && crate::liquid::PICTURE.get().is_some() { return; }
    let class = wide("topbar_phone");
    let hi = GetModuleHandleW(null());
    let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: class.as_ptr(), ..zeroed() };
    RegisterClassW(&wc); // fails harmlessly the second time
    let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_LAYERED, class.as_ptr(), wide("Phone Link").as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), hi, null());
    if h.is_null() { return; }
    WND.set(h);
    LEFT.set(0);
    LAST.set(now_ms());
    PANEL.with_borrow_mut(|p| *p = Panel::default());
    if !look(h) || !follow() { return gone(); }
    SetTimer(h, LOOK, 1000, None);
    step(h);
    ShowWindow(h, SW_SHOWNOACTIVATE);
    winrust_common::frames::next(h, FRAME);
}

/// The button of Start's search row: folds it away or brings it back, and Start remembers.
pub(super) unsafe fn toggle() {
    phone::unfold(window().is_null());
    if window().is_null() { show(); } else { leave(winrust_common::motion::enabled()); }
}

/// Reads the card again if it was written since; false: there is nothing in it.
unsafe fn look(h: HWND) -> bool {
    let stamp = std::fs::metadata(file()).and_then(|m| m.modified()).ok();
    PANEL.with_borrow_mut(|p| {
        if stamp.is_none() || p.stamp != stamp {
            // it is written while it is read: the last good one stays
            let items = std::fs::read_to_string(file()).map(|t| card::read(&t, &|b| paint::decode(b))).unwrap_or_default();
            if !items.is_empty() { (p.items, p.stamp) = (items, stamp); p.at.clear(); InvalidateRect(h, null(), 0); }
        }
        !p.items.is_empty()
    })
}

/// Stands beside Start; Start makes room if there is none. false: the screen is too narrow for both.
pub(super) unsafe fn follow() -> bool {
    let (h, start) = (window(), FH.get());
    if h.is_null() || start.is_null() { return true; }
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    let mut c: RECT = zeroed();
    let ctx = windows_sys::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(-4isize as _);
    GetClientRect(start, &mut c);
    GetMonitorInfoW(MonitorFromWindow(start, MONITOR_DEFAULTTONEAREST), &mut mi);
    let dpi = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(start);
    let scale = SCALE.replace(if dpi == 0 { SCALE.get() } else { dpi as f32 / 96.0 });
    let ((x, y), w) = (FIN.get(), sc(WIDE));
    let over = (x + c.right + sc(GAP) + w - (mi.rcMonitor.right - sc(8))).max(0);
    let fits = x - over >= mi.rcMonitor.left + sc(8);
    if fits {
        if over > 0 {
            FIN.set((x - over, y));
            let mut now: RECT = zeroed();
            GetWindowRect(start, &mut now);
            SetWindowPos(start, null_mut(), x - over, now.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        let at = (x - over + c.right + sc(GAP), y, c.bottom);
        let moved = AT.replace(at) != at || GetWindowLongPtrW(h, GWLP_USERDATA) != w as isize;
        if moved {
            SetWindowLongPtrW(h, GWLP_USERDATA, w as isize);
            SetWindowPos(h, null_mut(), at.0, at.1, w, at.2, SWP_NOZORDER | SWP_NOACTIVATE);
            crate::material::round(h, w, at.2, sc(16));
            InvalidateRect(h, null(), 0);
        }
        CANVAS.with_borrow_mut(|c| {
            let dc = GetDC(h);
            c.resize(dc, w, at.2, false);
            ReleaseDC(h, dc);
            PANEL.with_borrow_mut(|p| if moved || p.at.len() != p.items.len() { p.place(c, w, at.2) });
        });
    }
    SCALE.set(scale);
    windows_sys::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(ctx);
    fits
}

pub(super) unsafe fn redraw() { if !window().is_null() { InvalidateRect(window(), null(), 0); } }

/// It goes with Start, fading as that does.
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
    if !h.is_null() { DestroyWindow(h); }
}

/// One frame: its way in or out, and the scroll.
unsafe fn step(h: HWND) {
    let now = now_ms();
    let dt = now.saturating_sub(LAST.replace(now)).min(50) as f32;
    let (x, y, _) = AT.get();
    let shown = match LEFT.get() {
        0 => opening_opacity(now),
        since => {
            let t = now.saturating_sub(since) as f32 / OUT_MS;
            if t >= 1.0 { return gone(); }
            1.0 - t * t
        }
    };
    SetLayeredWindowAttributes(h, 0, crate::paint::atmosphere::fade(shown), LWA_ALPHA);
    SetWindowPos(h, null_mut(), x, y + ((1.0 - shown) * sc(if LEFT.get() == 0 { 14 } else { 10 }) as f32) as i32, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    let scrolls = PANEL.with_borrow_mut(|p| {
        let moves = p.scroll != p.goal;
        p.scroll = if winrust_common::motion::enabled() && (p.goal - p.scroll).abs() > 0.5 { p.scroll + (p.goal - p.scroll) * (1.0 - (-dt / 45.0).exp()) } else { p.goal };
        moves
    });
    if scrolls { InvalidateRect(h, null(), 0); }
    if scrolls || shown < 1.0 { winrust_common::frames::next(h, FRAME); }
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let dpi = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(h);
    let scale = SCALE.replace(if dpi == 0 { SCALE.get() } else { dpi as f32 / 96.0 });
    let out = message(h, m, wp, lp);
    SCALE.set(scale);
    out
}

unsafe fn message(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
    let (x, y) = ((lp & 0xFFFF) as i16 as i32, (lp >> 16 & 0xFFFF) as i16 as i32);
    let over = |to: Option<usize>| if HOVER.replace(to) != to { InvalidateRect(h, null(), 0); };
    match m {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let wdc = BeginPaint(h, &mut ps);
            let mut cr: RECT = zeroed();
            GetClientRect(h, &mut cr);
            CANVAS.with_borrow_mut(|c| if c.resize(wdc, cr.right, cr.bottom, false) {
                PANEL.with_borrow_mut(|p| {
                    if p.at.len() != p.items.len() { p.place(c, cr.right, cr.bottom); }
                    paint::all(c, cr, p, HOVER.get(), HELD.get());
                });
                crate::material::show(h, wdc, c.dc, cr);
                i18n::style::keep_none(); // the other panels of this thread have none
            });
            EndPaint(h, &ps);
        }
        WM_ERASEBKGND => return 1,
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT, // Start keeps the keyboard, and with it stays open
        WM_TIMER if wp == FRAME => { KillTimer(h, FRAME); step(h); }
        WM_TIMER if wp == LOOK => { look(h); follow(); }
        _ if LEFT.get() != 0 => return DefWindowProcW(h, m, wp, lp),
        WM_MOUSEMOVE => {
            over(PANEL.with_borrow(|p| p.hit(x, y)));
            TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
        }
        WM_MOUSELEAVE => over(None),
        WM_LBUTTONDOWN => {
            HELD.set(PANEL.with_borrow(|p| p.hit(x, y)));
            SetCapture(h);
            InvalidateRect(h, null(), 0);
        }
        WM_LBUTTONUP => {
            let held = HELD.take();
            ReleaseCapture();
            InvalidateRect(h, null(), 0);
            let url = PANEL.with_borrow(|p| held.filter(|_| p.hit(x, y) == held).map(|i| p.items[i].url.clone()));
            if let Some(url) = url {
                close();
                if !phone::open(&url) { open(&wide("ms-settings:personalization-start")); }
            }
        }
        WM_CAPTURECHANGED => if HELD.take().is_some() { InvalidateRect(h, null(), 0); },
        WM_MOUSEWHEEL => {
            PANEL.with_borrow_mut(|p| p.scroll_to(p.goal - (wp >> 16) as i16 as f32 / 120.0 * sc(80) as f32));
            LAST.set(now_ms());
            winrust_common::frames::next(h, FRAME);
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}
