//! The notification centre of the Windows 11 styles: a card of its own over the calendar, as in Windows. The notifications stand
//! under the app they came from, those of one title in one card that opens; a drag to the right sends one away, the wheel, the thumb and a drag up or down scroll.
use super::*;
use crate::notif::{self, Note};
use crate::surface::Surface;

mod list;
mod mouse;
mod paint;
pub(super) use list::near;
use list::{Key, List};
pub(crate) use mouse::thrown;
use mouse::{Hit, Press};

const FRAME: usize = 1;
const LOOK: usize = 2;
/// From the calendar and from the top of the screen.
const GAP: i32 = 12;
/// The title's row, and under it the words about "Do not disturb" while that is on.
fn head() -> i32 { if crate::quiet::on() { 48 + QUIET } else { 48 } }
const QUIET: i32 = 116;
const OUT_MS: f32 = 150.0;

thread_local! {
    static WND: Cell<HWND> = const { Cell::new(null_mut()) };
    static CANVAS: RefCell<Surface> = RefCell::default();
    static LIST: RefCell<List> = RefCell::default();
    static OVER: RefCell<Option<Hit>> = const { RefCell::new(None) };
    static PRESS: RefCell<Option<Press>> = const { RefCell::new(None) };
    /// Its place, width and height, and the height it has on the way there (0: none yet); when it began to leave, 0: it does not.
    static AT: Cell<(i32, i32, i32, i32)> = const { Cell::new((0, 0, 0, 0)) };
    static HIGH: Cell<f32> = const { Cell::new(0.0) };
    static LEFT: Cell<u64> = const { Cell::new(0) };
    static LAST: Cell<u64> = const { Cell::new(0) };
}

/// For the thread that sees Windows' own pop-up: while this shows, new notifications come up in it.
pub(crate) static SHOWS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Its window while it shows.
pub(super) fn window() -> HWND { if LEFT.get() == 0 { WND.get() } else { null_mut() } }

pub(super) fn on() -> bool { crate::fluent() && crate::opt(Opt::CalNoNotifs) == 0 && !CAL_MINI.get() }

/// Shows it with the calendar whose window is made.
pub(super) unsafe fn show() {
    if !on() { return; }
    gone();
    let class = wide("topbar_notes");
    let hi = GetModuleHandleW(null());
    let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: class.as_ptr(), ..zeroed() };
    RegisterClassW(&wc); // fails harmlessly the second time
    let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_LAYERED, class.as_ptr(), wide(title()).as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), hi, null());
    if h.is_null() { return; }
    WND.set(h);
    LEFT.set(0);
    HIGH.set(0.0);
    LAST.set(now_ms());
    LIST.with_borrow_mut(|l| *l = List::default());
    if !follow() { return gone(); }
    SHOWS.store(true, Relaxed);
    crate::popups::into_panel();
    SetTimer(h, LOOK, 1000, None);
    step(h);
    ShowWindow(h, SW_SHOWNOACTIVATE);
    winrust_common::frames::next(h, FRAME);
}

/// Reads the list again and stands where the calendar's window is; false: there is no room for it.
pub(super) unsafe fn follow() -> bool {
    let (h, cal) = (window(), FH.get());
    if h.is_null() || cal.is_null() { return true; }
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    let mut c: RECT = zeroed();
    let ctx = windows_sys::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(-4isize as _);
    GetClientRect(cal, &mut c);
    GetMonitorInfoW(MonitorFromWindow(cal, MONITOR_DEFAULTTONEAREST), &mut mi);
    let dpi = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(cal);
    let scale = SCALE.replace(if dpi == 0 { SCALE.get() } else { dpi as f32 / 96.0 });
    let ((x, y), w) = (FIN.get(), c.right);
    let room = if FIN_TOP.get() { mi.rcMonitor.bottom - y - c.bottom } else { y - mi.rcMonitor.top } - 2 * sc(GAP);
    let fits = room >= sc(head() + 72);
    if fits {
        let notes = notif::LIST.lock().unwrap().clone();
        let content = CANVAS.with_borrow_mut(|c| {
            let dc = GetDC(h);
            c.resize(dc, w, 1, false);
            ReleaseDC(h, dc);
            LIST.with_borrow_mut(|l| l.set(c, notes, w))
        });
        let high = (sc(head() + 12) + content.max(sc(96))).min(room);
        AT.set((x, if FIN_TOP.get() { y + c.bottom + sc(GAP) } else { y - sc(GAP) - high }, w, high));
        if HIGH.get() == 0.0 { HIGH.set(high as f32); }
        LIST.with_borrow_mut(|l| l.high = HIGH.get() as i32 - sc(head() + 12));
        wake(h);
        InvalidateRect(h, null(), 0);
    }
    SCALE.set(scale);
    windows_sys::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(ctx);
    fits
}

/// Takes what came since: it slides in, with the sound a pop-up would have.
pub(crate) unsafe fn look() {
    if window().is_null() { return; }
    let new = notif::LIST.lock().unwrap().clone();
    let (changed, came) = LIST.with_borrow(|l| (l.notes != new, l.notes.as_ref().is_some_and(|old| new.iter().flatten().any(|n| !old.iter().any(|o| o.id == n.id)))));
    if !changed { return; }
    follow();
    // the first read after it opened may only have been late
    if came && now_ms().saturating_sub(T0.get()) > 700 && !PREVIEW.load(Relaxed) && winrust_common::shell_opts::notification_sound() && notif::welcome() { crate::popups::toast_sound(); }
}

/// `topbar --preview notes`: one more comes while it shows.
pub(crate) fn preview_arrival() {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(3));
        let note = Note { id: 99, app: "Notepad".into(), title: "README.md".into(), text: "The file was saved".into(), ..Default::default() };
        if let Some(v) = notif::LIST.lock().unwrap().as_mut() { v.insert(0, note); }
    });
}

pub(super) unsafe fn redraw() { if !window().is_null() { InvalidateRect(window(), null(), 0); } }

/// It goes with the calendar, fading as that does.
pub(super) unsafe fn leave(fade: bool) {
    let h = window();
    if h.is_null() { return; }
    if !fade { return gone(); }
    SHOWS.store(false, Relaxed);
    LEFT.set(now_ms());
    KillTimer(h, LOOK);
    winrust_common::frames::next(h, FRAME);
}

unsafe fn gone() {
    SHOWS.store(false, Relaxed);
    let h = WND.replace(null_mut());
    PRESS.set(None);
    OVER.set(None);
    if !h.is_null() { DestroyWindow(h); }
}

/// One frame: its way in or out, and what moves in the list.
unsafe fn step(h: HWND) {
    let now = now_ms();
    let dt = now.saturating_sub(LAST.replace(now)).min(50) as f32;
    let (x, y, w, high) = AT.get();
    let (shown, moves) = match LEFT.get() {
        0 => {
            let p = opening_opacity(now);
            (p, p < 1.0)
        }
        since => {
            let t = now.saturating_sub(since) as f32 / OUT_MS;
            if t >= 1.0 { return gone(); }
            (1.0 - t * t, true)
        }
    };
    let far = if LEFT.get() == 0 { 14 } else { 10 };
    SetLayeredWindowAttributes(h, 0, crate::paint::atmosphere::fade(shown), LWA_ALPHA);
    // it grows from the calendar on, as fast as the cards move over: those that stay do not jump
    let tall = list::near(HIGH.get(), high as f32, dt);
    HIGH.set(tall);
    let now = tall as i32;
    let top = if FIN_TOP.get() { y } else { y + high - now };
    let mut was: RECT = zeroed();
    GetClientRect(h, &mut was);
    let grown = (was.right, was.bottom) != (w, now);
    SetWindowPos(h, null_mut(), x, top + ((1.0 - shown) * sc(far) as f32) as i32, w, now, SWP_NOZORDER | SWP_NOACTIVATE);
    let (list, sent) = LIST.with_borrow_mut(|l| {
        l.high = now - sc(head() + 12);
        l.scroll_to(l.goal);
        l.step(dt)
    });
    if grown { crate::material::round(h, w, now, sc(16)); }
    if list || grown { InvalidateRect(h, null(), 0); }
    if grown { UpdateWindow(h); }
    if let Some(key) = sent { dismiss(&key); }
    if list || moves || now != high { winrust_common::frames::next(h, FRAME); }
}

/// Something in the list was set in motion.
unsafe fn wake(h: HWND) {
    LAST.set(now_ms());
    winrust_common::frames::next(h, FRAME);
}

unsafe fn dismiss(key: &Key) {
    match key {
        Key::Note(id) => notif::dismiss(*id),
        _ => {
            let ids: Vec<u32> = LIST.with_borrow(|l| l.notes.iter().flatten().filter(|n| key.has(n)).map(|n| n.id).collect());
            for id in ids { notif::dismiss(id); }
        }
    }
    follow();
}

fn title() -> &'static str { t!("Уведомления", "Notifications", ar: "الإشعارات", ja: "通知", pt: "Notificações", zh: "通知", es: "Notificaciones", de: "Benachrichtigungen", fr: "Notifications", tr: "Bildirimler", tw: "通知", ko: "알림", uk: "Сповіщення", pl: "Powiadomienia") }

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let dpi = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(h);
    let scale = SCALE.replace(if dpi == 0 { SCALE.get() } else { dpi as f32 / 96.0 });
    let out = message(h, m, wp, lp);
    SCALE.set(scale);
    out
}

unsafe fn message(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let wdc = BeginPaint(h, &mut ps);
            let mut cr: RECT = zeroed();
            GetClientRect(h, &mut cr);
            CANVAS.with_borrow_mut(|c| if c.resize(wdc, cr.right, cr.bottom, false) {
                LIST.with_borrow(|l| OVER.with_borrow(|o| paint::all(c, cr, l, o.as_ref())));
                crate::material::show(h, wdc, c.dc, cr);
            });
            EndPaint(h, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT, // the calendar keeps the keyboard, and with it stays open
        WM_TIMER if wp == FRAME => { KillTimer(h, FRAME); step(h); 0 }
        WM_TIMER if wp == LOOK => {
            look();
            0
        }
        _ if LEFT.get() == 0 => mouse::message(h, m, wp, lp),
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
