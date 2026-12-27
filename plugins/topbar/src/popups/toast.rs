//! The pop-up of a notification in the Windows 11 styles: a card at the right end of the bar that slides in, waits as long
//! as Windows' own do, and leaves. One at a time, the others wait. What a program says through its tray icon comes here, and
//! while Explorer is away the apps' notifications too (with it, Windows shows those itself).
use super::*;
use super::toast_draw::{Card, Hit};
use std::collections::VecDeque;

mod drag;
use drag::{Press, aside, dimmed, drag, drop, on_screen};

/// An icon of ours.
#[derive(Default)]
pub(crate) struct Icon(pub(crate) isize);
impl Drop for Icon {
    fn drop(&mut self) { if self.0 != 0 { unsafe { DestroyIcon(self.0 as HICON) }; } }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) enum Sign { #[default] None, Info, Warning, Error }

/// A notification to pop up.
#[derive(Default)]
pub(crate) struct Pop {
    pub(crate) note: notif::Note,
    pub(crate) icon: Icon,    // whose it is
    pub(crate) picture: Icon, // what it brought itself
    pub(crate) sign: Sign,
    pub(crate) silent: bool,
    pub(crate) from: Option<(isize, u32, u32, u32)>, // the tray icon that said it: window, id, callback message, version
}

impl From<notif::Note> for Pop {
    fn from(note: notif::Note) -> Self { Pop { note, ..Default::default() } }
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Phase { #[default] Gone, In, Up, Back, Out }

const FRAME: usize = 1;
const LIFE: usize = 2;
const MOST: usize = 20;
const IN_MS: f32 = 300.0;
const OUT_MS: f32 = winrust_common::style::FAST;
const THROWN_MS: f32 = 167.0;
// what a tray icon is told about its notification
const SHOWN: u32 = 0x402;
const TAKEN_BACK: u32 = 0x403;
const TIMED_OUT: u32 = 0x404;
const CLICKED: u32 = 0x405;

thread_local! {
    static WND: Cell<HWND> = const { Cell::new(null_mut()) };
    static WAITING: RefCell<VecDeque<Pop>> = const { RefCell::new(VecDeque::new()) };
    static SHOWS: RefCell<Option<(Pop, Card)>> = const { RefCell::new(None) };
    static PHASE: Cell<(Phase, u64)> = const { Cell::new((Phase::Gone, 0)) };
    static AT: Cell<(i32, i32, i32)> = const { Cell::new((0, 0, 0)) }; // its place, and how far to the right it slides from
    static END: Cell<u64> = const { Cell::new(0) };
    static OVER: Cell<Option<Hit>> = const { Cell::new(None) };
    /// The button is down on it: where on the screen, when and where it last moved, how fast, whether it is dragged.
    static PRESS: Cell<Option<Press>> = const { Cell::new(None) };
    static ASIDE: Cell<f32> = const { Cell::new(0.0) }; // how far to the right it was dragged
    static CANVAS: RefCell<crate::surface::Surface> = RefCell::default();
}

pub(crate) unsafe fn show(mut pops: Vec<Pop>) {
    if fly::NOTES_SHOW.load(Relaxed) {
        fly::look_at_notes();
        pops.retain(|p| p.note.id == 0); // what is not on Windows' list waits
    }
    WAITING.with_borrow_mut(|q| {
        q.extend(pops);
        while q.len() > MOST { q.pop_front(); }
    });
    if PHASE.get().0 == Phase::Gone { next(); }
}

/// The notification centre opens: what is on its list needs no pop-up any more.
pub(crate) unsafe fn into_panel() {
    WAITING.with_borrow_mut(|q| q.retain(|p| p.note.id == 0));
    if SHOWS.with_borrow(|s| s.as_ref().is_some_and(|s| s.0.note.id != 0)) && matches!(PHASE.get().0, Phase::In | Phase::Up) { leave(TIMED_OUT); }
}

/// The tray icon `(window, id)` took back what it said, or is gone.
pub(crate) unsafe fn withdraw(hwnd: isize, uid: u32) {
    let its = |p: &Pop| p.from.is_some_and(|f| (f.0, f.1) == (hwnd, uid));
    WAITING.with_borrow_mut(|q| q.retain(|p| !its(p)));
    if SHOWS.with_borrow(|s| s.as_ref().is_some_and(|s| its(&s.0))) && matches!(PHASE.get().0, Phase::In | Phase::Up) { leave(TAKEN_BACK); }
}

unsafe fn window() -> HWND {
    let h = WND.get();
    if !h.is_null() && IsWindow(h) != 0 { return h; }
    let class = wide("topbar_toast");
    let hi = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(null());
    let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: class.as_ptr(), ..zeroed() };
    RegisterClassW(&wc); // fails harmlessly the second time
    let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_LAYERED, class.as_ptr(), null(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), hi, null());
    WND.set(h);
    h
}

/// Where a card of `w` x `h` stands: at the right end of the monitor `mon`, `gap` from its edges and from the bar.
fn place(mon: [i32; 4], bar: [i32; 4], (w, h): (i32, i32), gap: i32) -> (i32, i32) {
    let [_, _, mut right, mut bottom] = mon;
    if bar[2] - bar[0] >= bar[3] - bar[1] {
        if bar[1] > (mon[1] + mon[3]) / 2 { bottom = bottom.min(bar[1]); }
    } else if bar[0] > (mon[0] + mon[2]) / 2 {
        right = right.min(bar[0]);
    }
    (right - w - gap, bottom - h - gap)
}

/// Shows the next one that waits.
unsafe fn next() {
    let hw = window();
    if hw.is_null() || WAITING.with_borrow(|q| q.is_empty()) { return; }
    if fly::any_open() || notif::theirs::up() {
        SetTimer(hw, LIFE, 500, None); // not over a panel: it waits for that to close
        return;
    }
    let Some(pop) = WAITING.with_borrow_mut(|q| q.pop_front()) else { return };
    fly::at_main_bar(|mon, _| {
        let dc = GetDC(hw);
        let card = CANVAS.with_borrow_mut(|c| Card::of(c, dc, &pop));
        ReleaseDC(hw, dc);
        let mut b: RECT = zeroed();
        GetWindowRect(BAR.load(Relaxed) as HWND, &mut b);
        let (x, y) = place(mon, [b.left, b.top, b.right, b.bottom], (card.w, card.h), sc(16)); // as far as Windows' own
        let beside = MonitorFromPoint(POINT { x: mon[2] + 8, y }, MONITOR_DEFAULTTONULL);
        // not across another monitor
        AT.set((x, y, if beside.is_null() { mon[2] - x } else { sc(40) }));
        SetWindowPos(hw, HWND_TOPMOST, x, y, card.w, card.h, SWP_NOACTIVATE | SWP_NOREDRAW);
        crate::material::round(hw, card.w, card.h, sc(16));
        let n = &pop.note;
        SetWindowTextW(hw, wide(&format!("{}: {} {}", n.app, n.title, n.text)).as_ptr());
        tell(&pop, SHOWN);
        if !pop.silent && winrust_common::shell_opts::notification_sound() { sound(); }
        SHOWS.set(Some((pop, card)));
    });
    OVER.set(None);
    PRESS.set(None);
    ASIDE.set(0.0);
    let mut secs = 5u32;
    SystemParametersInfoW(SPI_GETMESSAGEDURATION, 0, (&raw mut secs).cast(), 0);
    END.set(now_ms() + u64::from(secs.clamp(5, 300)) * 1000);
    PHASE.set((Phase::In, now_ms()));
    step(hw);
    ShowWindow(hw, SW_SHOWNOACTIVATE);
    InvalidateRect(hw, null(), 0);
    UpdateWindow(hw);
    windows_sys::Win32::UI::Accessibility::NotifyWinEvent(EVENT_SYSTEM_ALERT, hw, OBJID_WINDOW, 0); // read aloud
    SetTimer(hw, LIFE, 250, None);
}

pub(crate) fn sound() {
    shared::spawn(|| {
        use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_NODEFAULT, SND_SYSTEM};
        let _ = unsafe { PlaySoundW(windows::core::w!("Notification.Default"), None, SND_ALIAS | SND_NODEFAULT | SND_SYSTEM) };
    });
}

unsafe fn tell(p: &Pop, what: u32) {
    if let Some((hwnd, uid, cb, ver)) = p.from.filter(|f| f.2 != 0) { crate::tray::post_icon(hwnd as HWND, uid, cb, ver, what); }
}

unsafe fn leave(why: u32) {
    SHOWS.with_borrow(|s| if let Some((p, _)) = s { tell(p, why); });
    PHASE.set((Phase::Out, now_ms()));
    step(WND.get());
}

/// One frame of its way in or out.
unsafe fn step(hw: HWND) {
    let (phase, since) = PHASE.get();
    let t = |ms: f32| if winrust_common::motion::enabled() { (now_ms().saturating_sub(since) as f32 / ms).min(1.0) } else { 1.0 };
    let (shown, done) = match phase {
        Phase::In => { let t = t(IN_MS); (winrust_common::style::fast_out_slow_in(t), t >= 1.0) }
        Phase::Out => { let t = t(if ASIDE.get() > 0.0 { THROWN_MS } else { OUT_MS }); (1.0 - t, t >= 1.0) }
        Phase::Back => {
            let t = t(THROWN_MS);
            aside(hw, ASIDE.get() * (1.0 - winrust_common::style::fast_out_slow_in(t)));
            if t < 1.0 { return winrust_common::frames::next(hw, FRAME); }
            ASIDE.set(0.0);
            return PHASE.set((Phase::Up, now_ms()));
        }
        _ => return,
    };
    let (x, y, far) = AT.get();
    // from where it was let go, if it was dragged
    let from = ASIDE.get();
    let off = from + (1.0 - shown) * (far as f32 - from).max(0.0);
    SetWindowPos(hw, null_mut(), x + off as i32, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    SetLayeredWindowAttributes(hw, 0, crate::paint::atmosphere::fade(shown * dimmed(from)), LWA_ALPHA);
    if !done { return winrust_common::frames::next(hw, FRAME); }
    if phase == Phase::In { return PHASE.set((Phase::Up, now_ms())); }
    PHASE.set((Phase::Gone, 0));
    KillTimer(hw, LIFE);
    ShowWindow(hw, SW_HIDE);
    SHOWS.set(None);
    next();
}

/// A click on the card itself: to the program that said it.
unsafe fn open() {
    let (id, pid) = SHOWS.with_borrow(|s| s.as_ref().map_or((0, 0), |(p, _)| (p.note.id, p.from.map_or(0, |f| crate::tray::window_pid(f.0 as HWND)))));
    if pid != 0 { AllowSetForegroundWindow(pid); }
    if id != 0 {
        let app = SHOWS.with_borrow(|s| s.as_ref().map(|s| s.0.note.aumid.clone())).filter(|a| !a.is_empty());
        if !notif::activate(id) && let Some(a) = app { crate::open(&wide(&format!("shell:AppsFolder\\{a}"))); }
        notif::dismiss(id);
    }
    leave(CLICKED);
}

unsafe extern "system" fn proc(hw: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let dpi = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(hw);
    let scale = SCALE.replace(if dpi == 0 { SCALE.get() } else { dpi as f32 / 96.0 });
    let out = message(hw, m, wp, lp);
    SCALE.set(scale);
    out
}

unsafe fn message(hw: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = || SHOWS.with_borrow(|s| s.as_ref().and_then(|(_, c)| c.hit((lp & 0xFFFF) as i16 as i32, (lp >> 16 & 0xFFFF) as i16 as i32)));
    match m {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let wdc = BeginPaint(hw, &mut ps);
            let mut cr: RECT = zeroed();
            GetClientRect(hw, &mut cr);
            CANVAS.with_borrow_mut(|c| SHOWS.with_borrow(|s| if let Some((p, card)) = s && c.resize(wdc, cr.right, cr.bottom, false) {
                card.paint(c, cr, p, OVER.get());
                crate::material::show(hw, wdc, c.dc, cr);
            }));
            EndPaint(hw, &ps);
        }
        WM_ERASEBKGND => return 1,
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_TIMER if wp == FRAME => { KillTimer(hw, FRAME); step(hw) }
        WM_TIMER if wp == LIFE => match PHASE.get().0 {
            Phase::Gone => { KillTimer(hw, LIFE); next() }
            Phase::Up if OVER.get().is_some() || PRESS.get().is_some() => END.set(END.get().max(now_ms() + 2000)), // it stays while it is looked at
            Phase::Up if now_ms() >= END.get() => leave(TIMED_OUT),
            _ => {}
        },
        WM_MOUSEMOVE => {
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
            if let Some(p) = PRESS.get().filter(|_| PHASE.get().0 == Phase::Up) { drag(hw, p, lp); return 0; }
            let over = at().or(Some(Hit::Card));
            if OVER.replace(over) != over { InvalidateRect(hw, null(), 0); }
            TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hw, dwHoverTime: 0 });
        }
        0x02A3 => { OVER.set(None); InvalidateRect(hw, null(), 0); } // WM_MOUSELEAVE
        WM_LBUTTONDOWN => {
            let p = on_screen(hw, lp);
            PRESS.set(Some(Press { from: p.x, last: (p.x, now_ms()), speed: 0.0, drags: false }));
            windows_sys::Win32::UI::Input::KeyboardAndMouse::SetCapture(hw);
            InvalidateRect(hw, null(), 0);
        }
        WM_CAPTURECHANGED => if let Some(p) = PRESS.take().filter(|p| p.drags && PHASE.get().0 == Phase::Up) { drop(hw, Press { speed: 0.0, ..p }) },
        WM_LBUTTONUP if PRESS.get().is_some_and(|p| p.drags) => {
            let p = PRESS.take();
            windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
            if let Some(p) = p { drop(hw, p); }
        }
        WM_LBUTTONUP if PRESS.take().is_none() => {}
        WM_LBUTTONUP if { windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture(); matches!(PHASE.get().0, Phase::In | Phase::Up) } => match at() {
            Some(Hit::Close) => {
                let id = SHOWS.with_borrow(|s| s.as_ref().map_or(0, |s| s.0.note.id));
                if id != 0 { notif::dismiss(id); }
                leave(TIMED_OUT);
            }
            Some(Hit::More) => { crate::shared::spawn(|| { let _ = std::process::Command::new("explorer.exe").arg("ms-settings:notifications").spawn(); }); leave(TIMED_OUT); }
            _ => open(),
        },
        _ => return DefWindowProcW(hw, m, wp, lp),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::place;

    #[test]
    fn the_card_stands_clear_of_the_bar_on_every_side() {
        let mon = [0, 0, 1920, 1080];
        assert_eq!(place(mon, [0, 1032, 1920, 1080], (364, 100), 12), (1544, 920));
        assert_eq!(place(mon, [0, 0, 1920, 48], (364, 100), 12), (1544, 968));
        assert_eq!(place(mon, [1872, 0, 1920, 1080], (364, 100), 12), (1496, 968));
        assert_eq!(place(mon, [0, 1080, 1920, 1128], (364, 100), 12), (1544, 968), "an auto-hidden bar waits below");
    }
}
