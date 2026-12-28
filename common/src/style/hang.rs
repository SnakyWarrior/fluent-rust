//! A menu opened from a button hangs from it: it slides out from under the button and goes back when it closes, and the click that closes
//! it on that button does not open it again. The menu itself stays a native one: a picture of it does the moving, so nothing jumps, and
//! the real menu takes the place of the picture once that has arrived.
#![allow(unsafe_op_in_unsafe_fn)]
use std::{cell::{Cell, RefCell}, ptr, sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}}, time::{Duration, Instant}};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::DwmFlush, Gdi::*},
    System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
    UI::{Controls::WM_MOUSELEAVE, WindowsAndMessaging::*},
};

mod math;
use math::*;

/// Which edge of the button the menu keeps: the one it starts at, the middle, or the one it ends at (nothing stands right of the button).
#[derive(Clone, Copy, PartialEq)]
pub enum Side { Start, Middle, End }

/// The button a menu belongs to, on the screen. `up`: the menu opens over it, for a button at the bottom of its window.
#[derive(Clone, Copy)]
pub struct Anchor { pub button: RECT, pub window_left: i32, pub side: Side, pub up: bool, pub scale: f32 }

impl Anchor {
    /// The button at `r` in the client area of `owner`.
    pub fn of(owner: HWND, r: RECT, side: Side, up: bool) -> Self {
        let (mut at, mut w) = (POINT { x: r.left, y: r.top }, RECT::default());
        let dpi = unsafe {
            ClientToScreen(owner, &mut at);
            GetWindowRect(owner, &mut w);
            windows_sys::Win32::UI::HiDpi::GetDpiForWindow(owner)
        };
        let button = RECT { left: at.x, top: at.y, right: at.x + r.right - r.left, bottom: at.y + r.bottom - r.top };
        Self { button, window_left: w.left, side, up, scale: dpi.max(48) as f32 / 96.0 }
    }
    pub fn point(&self) -> POINT {
        let (b, gap) = (&self.button, (2.0 * self.scale).round() as i32);
        let x = match self.side { Side::Start => b.left, Side::Middle => (b.left + b.right) / 2, Side::End => b.right };
        POINT { x, y: if self.up { b.top - gap } else { b.bottom + gap } }
    }
    pub fn flags(&self) -> u32 {
        TPM_VERTICAL | TPM_NOANIMATION | if self.up { TPM_BOTTOMALIGN } else { TPM_TOPALIGN }
            | match self.side { Side::Start => TPM_LEFTALIGN, Side::Middle => TPM_CENTERALIGN, Side::End => TPM_RIGHTALIGN }
    }
    /// What the menu may not cover.
    pub fn around(&self) -> TPMPARAMS { TPMPARAMS { cbSize: size_of::<TPMPARAMS>() as u32, rcExclude: self.button } }
    /// A menu wider than its button's place in the window starts at the window's edge.
    fn left(&self, x: i32) -> i32 { if self.side == Side::Middle { x.max(self.window_left) } else { x } }
}

/// How the menus of a program look where its picture must know: those `popup` paints are `LOOK`, Explorer has its own.
#[derive(Clone, Copy)]
pub struct Look {
    /// Whether this menu lies on glass.
    pub glass: unsafe fn(HMENU) -> bool,
    /// The solid ground of a menu.
    pub ground: fn() -> u32,
    /// Windows' frame is painted over (else it is cut off).
    pub framed: fn() -> bool,
    /// Pixels cut off on every side, and the radius of the corners.
    pub shape: fn() -> (i32, f32),
    /// Gives the popup its final outline: (popup, width, height).
    pub trim: unsafe fn(HWND, i32, i32),
    /// The window whose buttons still answer to the pointer while the menu is open, or null.
    pub bar: fn() -> HWND,
}

pub(super) const LOOK: Look = Look {
    glass: |_| super::menu_glass(),
    ground: super::menu_ground,
    framed: || true,
    shape: || (0, 0.0),
    trim: |h, _, _| unsafe {
        SetWindowRgn(h, ptr::null_mut(), 1);
        super::menu_rim(h);
    },
    bar: ptr::null_mut,
};

const MN_GETHMENU: u32 = 0x01E1;

/// The menu as it looks when open, premultiplied BGRA.
struct Shot { px: Vec<u32>, w: i32, h: i32, x: i32, y: i32, down: bool, glass: bool }

#[derive(Default)]
struct Signs { arrived: AtomicBool, leave: AtomicBool }

struct Run { anchor: Anchor, look: Look, hwnd: HWND, timer: usize, shown: bool, shot: Option<Arc<Shot>>, signs: Arc<Signs> }

thread_local! {
    static NEXT: Cell<Option<Anchor>> = const { Cell::new(None) };
    static RUN: RefCell<Option<Run>> = const { RefCell::new(None) };
    static OVER: Cell<bool> = const { Cell::new(false) }; // the pointer is on the command bar
}

/// The next menu of this thread opens under this button (None: where it is told to).
pub fn under(anchor: Option<Anchor>) { NEXT.set(anchor); }
pub fn take() -> Option<Anchor> { NEXT.take() }

/// `TrackPopupMenu` under `button`, or at `at` without one. Rows that are owner-drawn call `dress_menu` as they are painted.
///
/// # Safety
/// `menu` is a menu and `owner` a window of this thread.
pub unsafe fn track(menu: HMENU, flags: u32, button: Option<Anchor>, at: POINT, owner: HWND) -> i32 {
    let Some(b) = button else { return TrackPopupMenu(menu, flags, at.x, at.y, 0, owner, ptr::null()) };
    let moving = (super::style().is_win11() && !super::high_contrast()).then(|| Go::new(b, LOOK));
    let (at, around) = (b.point(), b.around());
    let picked = TrackPopupMenuEx(menu, flags & !(TPM_RIGHTALIGN | TPM_CENTERALIGN | TPM_BOTTOMALIGN | TPM_VCENTERALIGN) | b.flags(), at.x, at.y, owner, &around);
    if moving.is_none() { swallow(&b); }
    picked
}

/// The click that closed the menu was on its own button: it must not open it again.
unsafe fn swallow(anchor: &Anchor) {
    let (mut p, mut msg) = (POINT::default(), MSG::default());
    GetCursorPos(&mut p);
    if PtInRect(&anchor.button, p) != 0 { PeekMessageW(&mut msg, ptr::null_mut(), WM_LBUTTONDOWN, WM_LBUTTONDBLCLK, PM_REMOVE); }
}

/// The button whose menu is open.
pub fn over_button() -> Option<RECT> { RUN.with_borrow(|r| r.as_ref().map(|r| r.anchor.button)) }

fn bar() -> HWND { RUN.with_borrow(|r| r.as_ref().map(|r| r.look.bar)).map_or(ptr::null_mut(), |bar| bar()) }

/// The command bar's buttons answer to the pointer and say what they do while a menu of theirs is open, as in Explorer.
unsafe extern "system" fn hover(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let msg = &*(lp as *const MSG);
    if code == MSGF_MENU as i32 && msg.message == WM_MOUSEMOVE {
        let bar = bar();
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
pub struct Go(HHOOK);

impl Go {
    pub fn new(anchor: Anchor, look: Look) -> Self {
        RUN.set(Some(Run { anchor, look, hwnd: ptr::null_mut(), timer: 0, shown: false, shot: None, signs: Arc::default() }));
        Self(unsafe { SetWindowsHookExW(WH_MSGFILTER, Some(hover), ptr::null_mut(), GetCurrentThreadId()) })
    }
}

impl Drop for Go {
    fn drop(&mut self) {
        let Some(run) = RUN.take() else { return };
        run.signs.leave.store(true, Relaxed);
        unsafe {
            UnhookWindowsHookEx(self.0);
            if OVER.replace(false) { SendMessageW((run.look.bar)(), WM_MOUSELEAVE, 0, 0); }
            if run.timer != 0 { KillTimer(ptr::null_mut(), run.timer); }
            swallow(&run.anchor);
        }
        if let Some(shot) = run.shot { std::thread::spawn(move || unsafe { slide(&shot, None) }); }
    }
}

/// The menu changed while open: it goes back up as it looks now.
///
/// # Safety
/// Call it on the thread the menu is open on.
pub unsafe fn renew(hwnd: HWND) {
    let Some((anchor, look)) = RUN.with_borrow(|r| r.as_ref().filter(|r| r.hwnd == hwnd && r.shot.is_some()).map(|r| (r.anchor, r.look))) else { return };
    let mut r = RECT::default();
    GetWindowRect(hwnd, &mut r);
    let shot = picture(hwnd, r, r.top >= anchor.button.bottom, look).map(Arc::new);
    RUN.with_borrow_mut(|r| if let Some(r) = r && shot.is_some() { r.shot = shot; });
}

/// The menu is still hidden behind its picture: glass on it now would show all of it at once.
pub fn waiting() -> bool { RUN.with_borrow(|r| r.as_ref().is_some_and(|r| !r.shown)) }

/// Called for every popup that is about to be painted. True: this one is still on its way, its frame is not to be touched.
///
/// # Safety
/// Call it on the thread the menu is open on.
pub unsafe fn begin(hwnd: HWND) -> bool {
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
    let moves = crate::motion::enabled();
    if moves { SetWindowRgn(hwnd, CreateRectRgn(0, 0, 0, 0), 1); }
    let timer = if moves { SetTimer(ptr::null_mut(), 0, USER_TIMER_MINIMUM, Some(tick)) } else { 0 };
    RUN.with_borrow_mut(|r| if let Some(r) = r { (r.timer, r.shown) = (timer, timer == 0); });
    timer != 0
}

unsafe extern "system" fn tick(_: HWND, _: u32, id: usize, _: u32) {
    let Some((hwnd, anchor, look, signs, started, glass)) = RUN.with_borrow(|r| r.as_ref().map(|r| (r.hwnd, r.anchor, r.look, r.signs.clone(), r.shot.is_some(), r.shot.as_ref().is_some_and(|s| s.glass)))) else { KillTimer(ptr::null_mut(), id); return };
    let mut r = RECT::default();
    GetWindowRect(hwnd, &mut r);
    if !started && let Some(shot) = picture(hwnd, r, r.top >= anchor.button.bottom, look).map(Arc::new) {
        RUN.with_borrow_mut(|r| if let Some(r) = r { r.shot = Some(shot.clone()); });
        std::thread::spawn(move || slide(&shot, Some(&signs)));
        return;
    }
    if started && !signs.arrived.load(Relaxed) { return; }
    KillTimer(ptr::null_mut(), id);
    RUN.with_borrow_mut(|r| if let Some(r) = r { (r.timer, r.shown) = (0, true); });
    if (look.framed)() { super::dress_popup(hwnd, glass); }
    (look.trim)(hwnd, r.right - r.left, r.bottom - r.top);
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

unsafe fn picture(hwnd: HWND, r: RECT, down: bool, look: Look) -> Option<Shot> {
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
    let glass = (look.glass)(SendMessageW(hwnd, MN_GETHMENU, 0, 0) as HMENU);
    let ground = if glass { 0 } else { let c = (look.ground)(); (c & 255) << 16 | c & 0xFF00 | c >> 16 & 255 };
    let (framed, (inset, round)) = ((look.framed)(), (look.shape)());
    for (i, p) in px.iter_mut().enumerate() {
        let (x, y) = (i as i32 % w, i as i32 / w);
        if framed && PtInRect(&client, POINT { x, y }) == 0 { *p = ground; } // Windows' frame, as `menu_rim` covers it
        // on glass the picture is as clear as the menu, and the window it is in has the round corners
        if !glass { *p = shade(*p, cover(x, y, w, h, inset, round)); }
    }
    Some(Shot { px, w, h, x: r.left, y: r.top, down, glass })
}

/// Moves the picture out from under the button (`signs`: the menu takes over at the end) or back (None).
unsafe fn slide(shot: &Shot, signs: Option<&Signs>) {
    let Some((dc, bitmap, bits)) = canvas(shot.w, shot.h) else {
        if let Some(s) = signs { s.arrived.store(true, Relaxed); }
        return;
    };
    ptr::copy_nonoverlapping(shot.px.as_ptr(), bits, shot.px.len());
    let hw = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE, windows_sys::w!("Static"), ptr::null(), WS_POPUP,
        shot.x, shot.y, shot.w, shot.h, ptr::null_mut(), ptr::null_mut(), GetModuleHandleW(ptr::null()), ptr::null());
    if shot.glass && !hw.is_null() { super::dress_popup(hw, true); }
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
        let mid = Anchor { button: b, window_left: 100, side: Side::Middle, up: false, scale: 1.0 };
        assert_eq!(mid.point().x, 340);
        assert_eq!((mid.left(250), mid.left(40)), (250, 100), "never left of the window");
        assert_ne!(mid.flags() & TPM_CENTERALIGN, 0);
        let last = Anchor { side: Side::End, ..mid };
        assert_eq!((last.point().x, last.left(40)), (380, 40));
        assert_ne!(last.flags() & TPM_RIGHTALIGN, 0);
        assert!(last.point().y >= b.bottom);
        let over = Anchor { up: true, side: Side::Start, ..mid };
        assert!(over.point().y <= b.top && over.flags() & TPM_BOTTOMALIGN != 0 && over.point().x == b.left);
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
