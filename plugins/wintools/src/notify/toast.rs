use super::{drag::{drag, put_back}, history::open_target};
use crate::{
    anim,
    draw::{self, Font},
    gui::*,
};
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::time::Instant;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, ReleaseCapture, SetCapture, VK_LBUTTON};
use windows_sys::Win32::Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*};
use winrust_common::{style::pal, t};

pub(super) const WIDTH: i32 = 364;
pub(super) const LIFE_MS: f32 = 5000.0; // Windows' own time, unless another is set in Accessibility
pub(super) const IN_MS: f32 = 300.0;
pub(super) const OUT_MS: f32 = 167.0;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Phase {
    In,
    Shown,
    Out,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Hot {
    None,
    Close,
    Button,
    Card,
}

#[derive(Clone, Copy)]
pub(super) struct Geo {
    pub(super) close: RECT,
    pub(super) title: RECT,
    pub(super) body: RECT,
    pub(super) button: Option<RECT>,
    pub(super) height: i32,
}

pub(super) struct Card {
    pub(super) title: String,
    pub(super) body: String,
    pub(super) open: Option<String>,
    pub(super) geo: Geo,
    pub(super) phase: Phase,
    pub(super) since: Instant,
    pub(super) last: Instant,
    pub(super) shown: f32, // ms on screen without the pointer over it
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) hover: bool,
    pub(super) drag: Option<(i32, bool)>, // the button is down: where on the screen, and whether the card goes with the pointer
    pub(super) aside: i32, // how far to the right it was dragged
    pub(super) hot: Hot,
    pub(super) rounded: bool, // Windows 11 rounds and borders it; elsewhere a border is drawn
}

thread_local!(pub(super) static CARD: RefCell<Option<Card>> = const { RefCell::new(None) });

pub(super) fn fonts() -> (Font, Font, Font) {
    (Font::new("Segoe UI", 10, 600), Font::new("Segoe UI", 10, 400), Font::new("Segoe UI", 9, 400))
}

pub(super) fn geometry(body: &str, button: bool) -> Geo {
    let (cx, pad) = (px(WIDTH), px(16));
    let (tf, bf, _) = fonts();
    let dc = unsafe { GetDC(null_mut()) };
    let th = draw::height(dc, "Ag", cx - 2 * pad, &tf, DT_SINGLELINE);
    let bh = if body.is_empty() { 0 } else { draw::height(dc, body, cx - 2 * pad, &bf, DT_WORDBREAK | DT_EDITCONTROL).min(px(84)) };
    unsafe { ReleaseDC(null_mut(), dc) };
    let close = RECT { left: cx - px(40), top: px(6), right: cx - px(8), bottom: px(38) };
    let title = RECT { left: pad, top: px(44), right: cx - pad, bottom: px(44) + th };
    let body = RECT { left: pad, top: title.bottom, right: cx - pad, bottom: title.bottom + bh };
    let mut bottom = body.bottom + px(16);
    let button = button.then(|| {
        let r = RECT { left: pad, top: bottom, right: cx - pad, bottom: bottom + px(32) };
        bottom = r.bottom + px(16);
        r
    });
    Geo { close, title, body, button, height: bottom }
}

pub(super) fn paint_card(dc: HDC, r: RECT, c: &Card) {
    let p = pal();
    let (tf, bf, sf) = fonts();
    let back = p.bg;
    draw::fill(dc, &r, back);
    if !c.rounded {
        draw::fill(dc, &RECT { right: r.left + 1, ..r }, p.line);
        draw::fill(dc, &RECT { left: r.right - 1, ..r }, p.line);
        draw::fill(dc, &RECT { bottom: r.top + 1, ..r }, p.line);
    }
    draw::icon(dc, px(16), px(14), px(16));
    draw::text(dc, "Fluent Rust", RECT { left: px(40), top: px(6), right: px(300), bottom: px(38) }, p.text, &sf, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    let held = unsafe { GetKeyState(VK_LBUTTON as i32) } < 0;
    if c.hot == Hot::Close {
        draw::round(dc, &c.geo.close, px(8), anim::mix(back, p.text, if held { 0.05 } else { 0.08 }), None);
    }
    draw::glyph(dc, "\u{E711}", c.geo.close, if c.hot == Hot::Close { p.text } else { p.dim }, 8);
    draw::text(dc, &c.title, c.geo.title, p.text, &tf, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    draw::text(dc, &c.body, c.geo.body, anim::mix(p.text, back, 0.25), &bf, DT_LEFT | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS);
    if let Some(b) = c.geo.button {
        let lit = if c.hot != Hot::Button { 0.06 } else if held { 0.035 } else { 0.09 };
        draw::round(dc, &b, px(8), anim::mix(back, p.text, lit), Some(anim::mix(back, p.text, 0.1)));
        draw::text(dc, t!("Открыть", "Open", ar: "فتح", tw: "開啟", uk: "Відкрити", es: "Abrir", fr: "Ouvrir", de: "Öffnen", tr: "Aç", pl: "Otwórz"), b, p.text, &Font::new("Segoe UI", 10, 400), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    }
}

pub(super) fn set_layered(h: HWND, on: bool, alpha: u8) {
    unsafe {
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let ex = if on { ex | WS_EX_LAYERED as isize } else { ex & !(WS_EX_LAYERED as isize) };
        SetWindowLongPtrW(h, GWL_EXSTYLE, ex);
        if on {
            SetLayeredWindowAttributes(h, 0, alpha, LWA_ALPHA);
        }
    }
}

pub(super) fn leave(h: HWND) {
    let started = CARD.with_borrow_mut(|c| match c {
        Some(c) if c.phase != Phase::Out => {
            c.phase = Phase::Out;
            c.since = Instant::now();
            true
        }
        _ => false,
    });
    if started {
        set_layered(h, true, 255);
    }
}

pub(super) fn tick(h: HWND) {
    let Some((phase, since, last, x, y, hover)) = CARD.with_borrow(|c| c.as_ref().map(|c| (c.phase, c.since, c.last, c.x, c.y, c.hover))) else { return };
    let ms = since.elapsed().as_secs_f32() * 1000.0;
    let moving = anim::enabled();
    let place = |dx: f32, alpha: f32| unsafe {
        SetWindowPos(h, null_mut(), x + (dx * px(1) as f32) as i32, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        SetLayeredWindowAttributes(h, 0, (alpha.clamp(0.0, 1.0) * 255.0) as u8, LWA_ALPHA);
    };
    match phase {
        Phase::In => {
            let t = if moving { anim::ease(ms / IN_MS) } else { 1.0 };
            place((1.0 - t) * 56.0, t);
            if t >= 1.0 {
                // plain again, so Windows 11 rounds the corners
                set_layered(h, false, 255);
                CARD.with_borrow_mut(|c| {
                    if let Some(c) = c {
                        (c.phase, c.last) = (Phase::Shown, Instant::now());
                    }
                });
                unsafe { InvalidateRect(h, null(), 0) };
                unsafe { SetTimer(h, 1, 100, None) };
            } else {
                unsafe { winrust_common::frames::next(h, 1) };
            }
        }
        Phase::Shown => {
            let dt = if hover || CARD.with_borrow(|c| c.as_ref().is_some_and(|c| c.drag.is_some())) { 0.0 } else { last.elapsed().as_secs_f32() * 1000.0 };
            let done = CARD.with_borrow_mut(|c| {
                let c = c.as_mut().unwrap();
                (c.shown, c.last) = (c.shown + dt, Instant::now());
                c.shown >= LIFE_MS
            });
            if done {
                leave(h);
            }
        }
        Phase::Out => {
            let t = if moving { (ms / OUT_MS).min(1.0) } else { 1.0 };
            let from = CARD.with_borrow(|c| c.as_ref().map_or(0, |c| c.aside)) as f32 / px(1).max(1) as f32;
            place(from + t * (WIDTH as f32 - from).max(0.0), 1.0 - t);
            if t >= 1.0 {
                unsafe { DestroyWindow(h) };
            } else {
                unsafe { winrust_common::frames::next(h, 1) };
            }
        }
    }
}

pub(super) fn hit(c: &Card, at: (i32, i32)) -> Hot {
    if draw::inside(&c.geo.close, at) {
        Hot::Close
    } else if c.geo.button.is_some_and(|b| draw::inside(&b, at)) {
        Hot::Button
    } else {
        Hot::Card
    }
}

pub(super) unsafe extern "system" fn toast_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => draw::paint_glass(h, |dc, r| CARD.with_borrow(|c| c.as_ref().map(|c| paint_card(dc, r, c))).unwrap_or(())),
        WM_TIMER => tick(h),
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_MOUSEMOVE => {
            let at = draw::point(lp);
            if drag(h, at.0) { return 0; }
            let changed = CARD.with_borrow_mut(|c| {
                let c = c.as_mut()?;
                let hot = hit(c, at);
                let changed = !c.hover || c.hot != hot;
                (c.hover, c.hot) = (true, hot);
                Some((changed, hot))
            });
            if let Some((changed, hot)) = changed {
                if hot != Hot::Card {
                    draw::hand();
                }
                if changed {
                    draw::track_leave(h);
                    unsafe { InvalidateRect(h, null(), 0) };
                }
            }
        }
        WM_MOUSELEAVE => {
            CARD.with_borrow_mut(|c| {
                if let Some(c) = c {
                    (c.hover, c.hot, c.last) = (false, Hot::None, Instant::now());
                }
            });
            unsafe { InvalidateRect(h, null(), 0) };
        }
        WM_LBUTTONDOWN => {
            let mut p = POINT { x: draw::point(lp).0, y: 0 };
            unsafe { ClientToScreen(h, &mut p); SetCapture(h); InvalidateRect(h, null(), 0); }
            CARD.with_borrow_mut(|c| if let Some(c) = c { c.drag = Some((p.x, false)); });
        }
        WM_CAPTURECHANGED => put_back(h),
        WM_LBUTTONUP => {
            let pressed = CARD.with_borrow_mut(|c| c.as_mut().and_then(|c| c.drag.take()));
            unsafe { ReleaseCapture() };
            match pressed {
                None => return 0,
                Some((_, false)) => {}
                Some(_) if CARD.with_borrow(|c| c.as_ref().is_some_and(|c| c.aside > px(72))) => { leave(h); return 0; }
                Some(_) => { put_back(h); return 0; }
            }
            let Some((hot, open)) = CARD.with_borrow(|c| c.as_ref().map(|c| (hit(c, draw::point(lp)), c.open.clone()))) else { return 0 };
            if hot != Hot::Close {
                if let Some(o) = open {
                    open_target(h, &o);
                }
            }
            leave(h);
        }
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

pub(super) fn toast(title: &str, body: &str, open: Option<String>) {
    // stacked above the cards already on screen
    let class = w("wintools-toast");
    let mut highest: Option<i32> = None;
    let mut other = null_mut();
    loop {
        other = unsafe { FindWindowExW(null_mut(), other, class.as_ptr(), null()) };
        if other.is_null() {
            break;
        }
        let mut r: RECT = unsafe { std::mem::zeroed() };
        unsafe { GetWindowRect(other, &mut r) };
        highest = Some(highest.map_or(r.top, |t| t.min(r.top)));
    }
    let geo = geometry(body, open.is_some());
    let h = window("wintools-toast", title, WIDTH, 100, toast_proc, WS_POPUP, WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED);
    let p = pal();
    let rounded = unsafe {
        let (round, border) = (2u32, p.line);
        DwmSetWindowAttribute(h, 34, (&border as *const u32).cast(), 4);
        DwmSetWindowAttribute(h, 33, (&round as *const u32).cast(), 4) == 0
    };
    let mut area: RECT = unsafe { std::mem::zeroed() };
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0) };
    let gap = px(12);
    let x = area.right - gap - px(WIDTH);
    let mut y = highest.unwrap_or(area.bottom) - gap - geo.height;
    if y < area.top { y = area.bottom - gap - geo.height; }
    let now = Instant::now();
    CARD.set(Some(Card { title: title.into(), body: body.into(), open, geo, phase: Phase::In, since: now, last: now, shown: 0.0, x, y, hover: false, drag: None, aside: 0, hot: Hot::None, rounded }));
    unsafe {
        SetLayeredWindowAttributes(h, 0, 0, LWA_ALPHA);
        SetWindowPos(h, HWND_TOPMOST, x + px(56), y, px(WIDTH), geo.height, SWP_NOACTIVATE);
        ShowWindow(h, SW_SHOWNOACTIVATE);
        SetTimer(h, 1, 15, None);
        let mut m: MSG = std::mem::zeroed();
        while winrust_common::msg::next(&mut m) {
            DispatchMessageW(&m);
        }
    }
}
