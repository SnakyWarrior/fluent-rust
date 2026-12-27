//! A menu opened from a command-bar button: centred under the button, it slides out downwards and goes back up when it closes.
//! The last button's menu grows to the left instead. The menu itself stays a native one: a picture of it does the moving, so
//! nothing jumps, and the real menu takes the place of the picture once that has arrived.
use super::*;
use std::sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}};
use std::time::{Duration, Instant};
use windows_sys::Win32::{Graphics::Dwm::DwmFlush, System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId}};

/// The button a menu belongs to, on the screen. `end`: nothing stands right of it, its menu ends where the button does.
#[derive(Clone, Copy)]
pub(crate) struct Anchor { pub(crate) button: RECT, pub(crate) window_left: i32, pub(crate) end: bool }

impl Anchor {
    pub(super) fn point(&self) -> POINT {
        let b = &self.button;
        POINT { x: if self.end { b.right } else { (b.left + b.right) / 2 }, y: b.bottom + sc(2) }
    }
    pub(super) fn flags(&self) -> u32 { TPM_TOPALIGN | TPM_VERTICAL | TPM_NOANIMATION | if self.end { TPM_RIGHTALIGN } else { TPM_CENTERALIGN } }
    /// A menu wider than its button's place in the window starts at the window's edge.
    fn left(&self, x: i32) -> i32 { if self.end { x } else { x.max(self.window_left) } }
}

const MN_GETHMENU: u32 = 0x01E1;

/// The menu as it looks when open, premultiplied BGRA.
struct Shot { px: Vec<u32>, w: i32, h: i32, x: i32, y: i32, down: bool, glass: bool }

#[derive(Default)]
struct Signs { arrived: AtomicBool, leave: AtomicBool }

struct Run { anchor: Anchor, hwnd: HWND, timer: usize, shown: bool, shot: Option<Arc<Shot>>, signs: Arc<Signs> }

thread_local! {
    static NEXT: Cell<Option<Anchor>> = const { Cell::new(None) };
    static RUN: RefCell<Option<Run>> = const { RefCell::new(None) };
    static OVER: Cell<bool> = const { Cell::new(false) }; // the pointer is on the command bar
}

/// The next menu of this thread opens under this button (None: where it is told to).
pub(crate) fn under(anchor: Option<Anchor>) { NEXT.set(anchor); }
pub(super) fn take() -> Option<Anchor> { NEXT.take() }

/// The button whose menu is open.
pub(crate) fn over_button() -> Option<RECT> { RUN.with_borrow(|r| r.as_ref().map(|r| r.anchor.button)) }

/// The command bar's buttons answer to the pointer and say what they do while a menu of theirs is open, as in Explorer.
unsafe extern "system" fn hover(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let msg = &*(lp as *const MSG);
    if code == MSGF_MENU as i32 && msg.message == WM_MOUSEMOVE {
        let bar = crate::ui::chrome_window();
        let mut p = msg.pt;
        if !bar.is_null() && WindowFromPoint(p) == bar {
            ScreenToClient(bar, &mut p);
            SendMessageW(bar, WM_MOUSEMOVE, 0, (p.y as isize) << 16 | (p.x as isize & 0xFFFF));
            OVER.set(true);
        } else if OVER.replace(false) { SendMessageW(bar, WM_MOUSELEAVE, 0, 0); }
    }
    CallNextHookEx(ptr::null_mut(), code, wp, lp)
}

/// Lives as long as the menu is tracked.
pub(super) struct Go(HHOOK);

impl Go {
    pub(super) fn new(anchor: Anchor) -> Self {
        RUN.set(Some(Run { anchor, hwnd: ptr::null_mut(), timer: 0, shown: false, shot: None, signs: Arc::default() }));
        Self(unsafe { SetWindowsHookExW(WH_MSGFILTER, Some(hover), ptr::null_mut(), GetCurrentThreadId()) })
    }
}

impl Drop for Go {
    fn drop(&mut self) {
        let Some(run) = RUN.take() else { return };
        run.signs.leave.store(true, Relaxed);
        unsafe {
            UnhookWindowsHookEx(self.0);
            if OVER.replace(false) { SendMessageW(crate::ui::chrome_window(), WM_MOUSELEAVE, 0, 0); }
            if run.timer != 0 { KillTimer(ptr::null_mut(), run.timer); }
            // the click that closed the menu was on its own button: it must not open it again
            let (mut p, mut msg) = (POINT::default(), MSG::default());
            GetCursorPos(&mut p);
            if PtInRect(&run.anchor.button, p) != 0 { PeekMessageW(&mut msg, ptr::null_mut(), WM_LBUTTONDOWN, WM_LBUTTONDBLCLK, PM_REMOVE); }
        }
        if let Some(shot) = run.shot { std::thread::spawn(move || unsafe { slide(&shot, None) }); }
    }
}

/// The menu changed while open: it goes back up as it looks now.
pub(super) unsafe fn renew(hwnd: HWND) {
    let Some(anchor) = RUN.with_borrow(|r| r.as_ref().filter(|r| r.hwnd == hwnd && r.shot.is_some()).map(|r| r.anchor)) else { return };
    let mut r = RECT::default();
    GetWindowRect(hwnd, &mut r);
    let shot = picture(hwnd, r, r.top >= anchor.button.bottom).map(Arc::new);
    RUN.with_borrow_mut(|r| if let Some(r) = r && shot.is_some() { r.shot = shot; });
}

/// The menu is still hidden behind its picture: glass on it now would show all of it at once.
pub(super) fn waiting() -> bool { RUN.with_borrow(|r| r.as_ref().is_some_and(|r| !r.shown)) }

/// Called for every popup that is about to be painted. True: this one is still on its way, its frame is not to be touched.
pub(super) unsafe fn begin(hwnd: HWND) -> bool {
    let Some((anchor, first, shown)) = RUN.with_borrow_mut(|r| r.as_mut().map(|r| {
        let first = r.hwnd.is_null();
        if first { r.hwnd = hwnd; }
        (r.anchor, first, r.shown || r.hwnd != hwnd)
    })) else { return false };
    if !first { return !shown; }
    let mut r = RECT::default();
    GetWindowRect(hwnd, &mut r);
    let x = anchor.left(r.left);
    if x != r.left { SetWindowPos(hwnd, ptr::null_mut(), x, r.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
    let moves = winrust_common::motion::enabled();
    if moves { SetWindowRgn(hwnd, CreateRectRgn(0, 0, 0, 0), 1); }
    let timer = if moves { SetTimer(ptr::null_mut(), 0, USER_TIMER_MINIMUM, Some(tick)) } else { 0 };
    RUN.with_borrow_mut(|r| if let Some(r) = r { (r.timer, r.shown) = (timer, timer == 0); });
    timer != 0
}

unsafe extern "system" fn tick(_: HWND, _: u32, id: usize, _: u32) {
    let Some((hwnd, anchor, signs, started, glass)) = RUN.with_borrow(|r| r.as_ref().map(|r| (r.hwnd, r.anchor, r.signs.clone(), r.shot.is_some(), r.shot.as_ref().is_some_and(|s| s.glass)))) else { KillTimer(ptr::null_mut(), id); return };
    let mut r = RECT::default();
    GetWindowRect(hwnd, &mut r);
    if !started && let Some(shot) = picture(hwnd, r, r.top >= anchor.button.bottom).map(Arc::new) {
        RUN.with_borrow_mut(|r| if let Some(r) = r { r.shot = Some(shot.clone()); });
        std::thread::spawn(move || slide(&shot, Some(&signs)));
        return;
    }
    if started && !signs.arrived.load(Relaxed) { return; }
    KillTimer(ptr::null_mut(), id);
    RUN.with_borrow_mut(|r| if let Some(r) = r { (r.timer, r.shown) = (0, true); });
    if crate::ui::win11::enabled() { winrust_common::style::dress_popup(hwnd, glass); }
    chrome::trim(hwnd, r.right - r.left, r.bottom - r.top);
    RedrawWindow(hwnd, ptr::null(), ptr::null_mut(), RDW_INVALIDATE | RDW_UPDATENOW);
    signs.leave.store(true, Relaxed);
}

unsafe fn canvas(w: i32, h: i32) -> Option<(HDC, HBITMAP, *mut u32)> {
    let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..Default::default()
    }, ..Default::default() };
    let mut bits = ptr::null_mut();
    let bitmap = CreateDIBSection(ptr::null_mut(), &info, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
    if bitmap.is_null() || bits.is_null() { return None; }
    let dc = CreateCompatibleDC(ptr::null_mut());
    SelectObject(dc, bitmap);
    Some((dc, bitmap, bits.cast()))
}

unsafe fn picture(hwnd: HWND, r: RECT, down: bool) -> Option<Shot> {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 { return None; }
    let (dc, bitmap, bits) = canvas(w, h)?;
    SendMessageW(hwnd, WM_PRINT, dc as usize, (PRF_CLIENT | PRF_NONCLIENT | PRF_ERASEBKGND) as isize);
    GdiFlush();
    let mut px = std::slice::from_raw_parts(bits, (w * h) as usize).to_vec();
    DeleteDC(dc);
    DeleteObject(bitmap);
    let mut client = RECT::default();
    GetClientRect(hwnd, &mut client);
    let mut at = POINT::default();
    ClientToScreen(hwnd, &mut at);
    OffsetRect(&mut client, at.x - r.left, at.y - r.top);
    let glass = chrome::glass(SendMessageW(hwnd, MN_GETHMENU, 0, 0) as HMENU);
    let ground = if glass { 0 } else { let c = draw::back(); (c & 255) << 16 | c & 0xFF00 | c >> 16 & 255 };
    let framed = crate::ui::win11::enabled();
    let round = if winrust_common::style::style().square() { 0.0 } else { sc(8) as f32 };
    for (i, p) in px.iter_mut().enumerate() {
        let (x, y) = (i as i32 % w, i as i32 / w);
        if framed && PtInRect(&client, POINT { x, y }) == 0 { *p = ground; } // Windows' frame, as `menu_rim` covers it
        // on glass the picture is as clear as the menu, and the window it is in has the round corners
        if !glass { *p = shade(*p, cover(x, y, w, h, chrome::frame_inset(), round)); }
    }
    Some(Shot { px, w, h, x: r.left, y: r.top, down, glass })
}

/// How much of pixel (x, y) lies in the rounded menu, 0 to 1.
fn cover(x: i32, y: i32, w: i32, h: i32, inset: i32, round: f32) -> f32 {
    let edge = |v: i32, len: i32| (v - inset).min(len - inset - 1 - v) as f32 + 0.5; // from the pixel's middle to the nearer edge
    let (dx, dy) = (edge(x, w), edge(y, h));
    if dx < 0.0 || dy < 0.0 { return 0.0; }
    if dx >= round || dy >= round { return 1.0; }
    (round - (round - dx).hypot(round - dy) + 0.5).clamp(0.0, 1.0)
}

fn shade(c: u32, a: f32) -> u32 {
    let part = |shift: u32| ((c >> shift & 255) as f32 * a).round() as u32;
    ((a * 255.0).round() as u32) << 24 | part(16) << 16 | part(8) << 8 | part(0)
}

/// The visible height at `t` (0 to 1): WinUI's fast-out curve on the way out, the way back gathers speed.
fn seen(h: i32, t: f32, out: bool) -> i32 {
    let t = t.clamp(0.0, 1.0);
    (h as f32 * if out { 1.0 - (1.0 - t).powi(4) } else { 1.0 - t * t }).round() as i32
}

/// Moves the picture out from under the button (`signs`: the menu takes over at the end) or back (None).
unsafe fn slide(shot: &Shot, signs: Option<&Signs>) {
    let Some((dc, bitmap, bits)) = canvas(shot.w, shot.h) else {
        if let Some(s) = signs { s.arrived.store(true, Relaxed); }
        return;
    };
    ptr::copy_nonoverlapping(shot.px.as_ptr(), bits, shot.px.len());
    let class = crate::w("Static");
    let hw = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE, class.as_ptr(), ptr::null(), WS_POPUP,
        shot.x, shot.y, shot.w, shot.h, ptr::null_mut(), ptr::null_mut(), GetModuleHandleW(ptr::null()), ptr::null());
    if shot.glass && !hw.is_null() { winrust_common::style::dress_popup(hw, true); }
    let (start, len) = (Instant::now(), if signs.is_some() { 250.0 } else { 150.0 });
    let left = || signs.is_some_and(|s| s.leave.load(Relaxed));
    let mut shown = false;
    while !hw.is_null() && !left() {
        let t = start.elapsed().as_secs_f32() * 1000.0 / len;
        let see = seen(shot.h, t, signs.is_some());
        if see > 0 {
            // downwards: the lower part of the picture shows first, its top edge stays at the button
            let (at, from) = if shot.down { (POINT { x: shot.x, y: shot.y }, POINT { x: 0, y: shot.h - see }) } else { (POINT { x: shot.x, y: shot.y + shot.h - see }, POINT::default()) };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(hw, ptr::null_mut(), &at, &SIZE { cx: shot.w, cy: see }, dc, &from, 0, &blend, ULW_ALPHA);
            if !shown { ShowWindow(hw, SW_SHOWNOACTIVATE); shown = true; }
        }
        if t >= 1.0 { break; }
        if DwmFlush() != 0 { std::thread::sleep(Duration::from_millis(8)); }
    }
    if let Some(s) = signs {
        s.arrived.store(true, Relaxed);
        let wait = Instant::now();
        while !left() && wait.elapsed() < Duration::from_millis(300) { std::thread::sleep(Duration::from_millis(4)); }
        DwmFlush(); // the menu is on screen before its picture goes
    }
    if !hw.is_null() { DestroyWindow(hw); }
    DeleteDC(dc);
    DeleteObject(bitmap);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_hangs_centred_under_its_button_and_the_last_one_grows_left() {
        let b = RECT { left: 300, top: 90, right: 380, bottom: 126 };
        let mid = Anchor { button: b, window_left: 100, end: false };
        assert_eq!(mid.point().x, 340);
        assert_eq!((mid.left(250), mid.left(40)), (250, 100), "never left of the window");
        assert_ne!(mid.flags() & TPM_CENTERALIGN, 0);
        let last = Anchor { end: true, ..mid };
        assert_eq!((last.point().x, last.left(40)), (380, 40));
        assert_ne!(last.flags() & TPM_RIGHTALIGN, 0);
        assert!(last.point().y >= b.bottom);
    }

    #[test]
    fn it_comes_out_whole_and_goes_back_whole() {
        assert_eq!((seen(400, 0.0, true), seen(400, 1.0, true), seen(400, 2.0, true)), (0, 400, 400));
        assert_eq!((seen(400, 0.0, false), seen(400, 1.0, false)), (400, 0));
        assert!((1..10).all(|i| seen(400, i as f32 / 10.0, true) > seen(400, (i - 1) as f32 / 10.0, true)));
    }

    #[test]
    fn the_picture_has_the_menu_s_round_corners_and_no_frame() {
        assert_eq!(cover(0, 50, 100, 100, 3, 8.0), 0.0, "the native frame");
        assert_eq!(cover(3, 3, 100, 100, 3, 8.0), 0.0, "the corner");
        assert_eq!((cover(50, 3, 100, 100, 3, 8.0), cover(50, 50, 100, 100, 3, 8.0), cover(96, 50, 100, 100, 3, 8.0)), (1.0, 1.0, 1.0));
        assert_eq!((shade(0x0011_2233, 1.0), shade(0x0011_2233, 0.0)), (0xFF11_2233, 0));
    }
}
