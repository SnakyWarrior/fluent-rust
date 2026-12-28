//! The window round the picture in the Windows 11 look, as in Windows' own Photos: the name and the commands beside the caption
//! buttons, the film strip, and below it what the picture is and how close it is shown. Full screen has none of it (`buttons`).
use crate::{APP, App, area, film, full, go, menu, room, view, wndproc::{KeyAction, run}, zoom_at};
use std::{cell::{Cell, RefCell}, ptr::null};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use winrust_common::{kit::{self, frame, line, strip}, style::{self, faces, faces::Touch, keep_opaque, mix, pal, winui}, t, tf};

const WM_MOUSELEAVE: u32 = 0x02A3;
const TITLE: i32 = 48;
const FOOT: i32 = 48;
const FILM: i32 = 68;
/// The closest the slider goes; the wheel goes on.
const CLOSEST: f64 = 8.0;

/// Something in the frame that answers the pointer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part { Do(KeyAction), Slider, More, Picture(usize) }

struct Item { part: Part, r: RECT, sign: &'static str, usable: bool }

type Mouse = strip::Pointer<Part>;

thread_local! {
    static MOUSE: Cell<Mouse> = const { Cell::new(Mouse::NONE) };
    static TYPE: RefCell<Option<strip::Type>> = const { RefCell::new(None) };
    static SIZE: RefCell<(std::path::PathBuf, u64)> = RefCell::default(); // of the file shown last
}

/// Whether the window has this frame now.
pub(crate) fn on() -> bool { style::style().is_win11() && !full::on() }

fn scale() -> f32 { APP.with_borrow(|a| a.dpi.max(96)) as f32 / 96.0 }

/// How high the film strip is: none for a single picture or in a low window.
fn film_high(a: &App, high: i32, s: f32) -> i32 { if a.files.len() > 1 && high >= kit::dip(s, 420) { kit::dip(s, FILM) } else { 0 } }

/// The picture's part of a window of `wide` x `high`.
pub(crate) fn stage(wide: i32, high: i32) -> RECT {
    if !on() { return RECT { left: 0, top: 0, right: wide, bottom: high }; }
    let s = scale();
    let top = kit::dip(s, TITLE).min(high);
    let below = APP.with_borrow(|a| film_high(a, high, s)) + kit::dip(s, FOOT);
    RECT { left: 0, top, right: wide, bottom: (high - below).max(top) }
}

/// The picture at `x, y, w, h` of its part `on` stays solid on Mica, dark or not.
pub(crate) fn whole([x, y, w, h]: [f64; 4], on: RECT) {
    let at = |v: f64, from: i32, most: i32| (from as f64 + v).round().clamp(from as f64, most as f64) as i32;
    let r = RECT { left: at(x, on.left, on.right), top: at(y, on.top, on.bottom), right: at(x + w, on.left, on.right), bottom: at(y + h, on.top, on.bottom) };
    if r.right > r.left && r.bottom > r.top { keep_opaque(r, 0); }
}

/// How far along the slider a zoom stands, and back: every step to the right is the same number of times closer.
fn along(zoom: f64, least: f64) -> f64 { ((zoom / least).ln() / (CLOSEST / least).ln()).clamp(0.0, 1.0) }
fn zoom_of(along: f64, least: f64) -> f64 { least * (CLOSEST / least).powf(along.clamp(0.0, 1.0)) }

/// The least the slider goes to: the whole picture, or its own size when it is smaller than its part.
fn least(a: &App, (cw, ch): (f64, f64)) -> f64 {
    a.img.as_ref().map_or(1.0, |i| (cw / i.w as f64).min(ch / i.h as f64).min(1.0)).max(0.001)
}

/// Everything that answers the pointer, by the size of the window.
fn items(a: &App, wide: i32, high: i32, s: f32) -> Vec<Item> {
    let d = |v: i32| kit::dip(s, v);
    let picture = a.img.is_some();
    let at = |x: i32, y: i32, w: i32, h: i32| RECT { left: x, top: y, right: x + w, bottom: y + h };
    let mut v = Vec::new();
    if !a.files.is_empty() {
        // the commands in the middle of the title; a narrow window keeps the first ones and "See more"
        let all = [(Part::Do(KeyAction::Rotate(true)), "\u{E7AD}", picture), (Part::Do(KeyAction::Delete), "\u{E74D}", true), (Part::Do(KeyAction::Print), "\u{E749}", picture),
            (Part::Do(KeyAction::Copy), "\u{E8C8}", true), (Part::Do(KeyAction::Slides), "\u{E786}", a.files.len() > 1)];
        let (from, to) = (d(160), frame::room(wide, s));
        let fit = (((to - from) / d(44)) - 1).clamp(0, all.len() as i32) as usize;
        let across = d(44) * (fit as i32 + 1) - d(4);
        let mut x = ((wide - across) / 2).min(to - across).max(from);
        for (part, sign, usable) in all.into_iter().take(fit).chain([(Part::More, "\u{E712}", true)]) {
            v.push(Item { part, r: at(x, d(6), d(40), d(36)), sign, usable });
            x += d(44);
        }
        // the arrows at the picture's sides
        let on = (d(TITLE) + high - d(FOOT) - film_high(a, high, s)) / 2;
        if wide > d(240) && high > d(260) {
            v.push(Item { part: Part::Do(KeyAction::Prev), r: at(d(16), on - d(20), d(40), d(40)), sign: "\u{E76B}", usable: a.idx > 0 });
            v.push(Item { part: Part::Do(KeyAction::Next), r: at(wide - d(56), on - d(20), d(40), d(40)), sign: "\u{E76C}", usable: a.idx + 1 < a.files.len() });
        }
        if film_high(a, high, s) > 0 {
            let strip = RECT { left: d(12), top: high - d(FOOT + FILM), right: wide - d(12), bottom: high - d(FOOT) };
            v.extend(film::places(strip, d(48), d(8), a.idx, a.files.len()).into_iter().map(|(i, r)| Item { part: Part::Picture(i), r, sign: "", usable: true }));
        }
        // the foot, from the right
        let y = high - d(FOOT) + d(6);
        let mut x = wide - d(8);
        let mut put = |part, w: i32, sign, usable| { x -= d(w); v.push(Item { part, r: at(x, y, d(w), d(36)), sign, usable }); x -= d(4); };
        put(Part::Do(KeyAction::FullScreen), 40, "\u{E740}", true);
        put(Part::Do(KeyAction::Zoom(true)), 36, "\u{E8A3}", picture);
        if wide > d(560) { put(Part::Slider, 132, "", picture); }
        put(Part::Do(KeyAction::Zoom(false)), 36, "\u{E71F}", picture);
        put(Part::Do(if a.zoom.is_some() { KeyAction::Fit } else { KeyAction::ActualSize }), 40, if a.zoom.is_some() { "\u{E9A6}" } else { "1:1" }, picture);
    }
    v
}

fn inside(r: &RECT, (x, y): (i32, i32)) -> bool { x >= r.left && x < r.right && y >= r.top && y < r.bottom }

/// What is at a point of the window.
fn at(hwnd: HWND, p: (i32, i32)) -> Option<(Part, RECT, bool)> {
    let mut rc = RECT::default();
    unsafe { GetClientRect(hwnd, &mut rc) };
    let s = scale();
    APP.with_borrow(|a| items(a, rc.right, rc.bottom, s)).into_iter().find(|i| inside(&i.r, p)).map(|i| (i.part, i.r, i.usable))
}

pub(crate) fn again(hwnd: HWND) { unsafe { InvalidateRect(hwnd, null(), 0) }; }

fn set(hwnd: HWND, m: Mouse) { if MOUSE.replace(m) != m { again(hwnd); } }

/// The look of Windows has changed: other colours lie under the pictures, and the frame may have come or gone.
pub(crate) fn restyled(hwnd: HWND) {
    film::forget();
    if APP.with_borrow(|a| a.has_alpha) { crate::load(hwnd); }
    unsafe { SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED) };
}

fn slide(hwnd: HWND, r: RECT, x: i32) {
    let (size, s) = (room(hwnd), scale());
    crate::scaler::cancel_hq(hwnd);
    let (l, wide) = track(r, s);
    APP.with_borrow_mut(|a| {
        let to = zoom_of((x - l) as f64 / wide as f64, least(a, size));
        a.immediate_hq = false;
        zoom_at(a, (size.0 / 2.0, size.1 / 2.0), to, size.0, size.1);
        if to <= least(a, size) { (a.zoom, a.off) = (None, (0.0, 0.0)); }
    });
    again(hwnd);
    crate::title(hwnd);
}

/// Where the slider's knob runs: its left end and how far.
fn track(r: RECT, s: f32) -> (i32, i32) { (r.left + kit::dip(s, 12), (r.right - r.left - kit::dip(s, 24)).max(1)) }

/// Sees every message before the viewer does; Some = it was for the frame.
pub(crate) fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if !on() { return None; }
    let s = scale();
    let busy = |[x, y]: [i32; 2]| at(hwnd, (x, y)).is_some();
    if let Some(r) = unsafe { frame::message(hwnd, msg, wp, lp, |p, across, zoomed| frame::hit(p, across, s, TITLE, zoomed, p[1] < kit::dip(s, TITLE) && !busy(p))) } { return Some(r); }
    let p = (lp as i16 as i32, (lp >> 16) as i16 as i32);
    let m = MOUSE.get();
    match msg {
        WM_GETMINMAXINFO => {
            unsafe { (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: kit::dip(s, 380), y: kit::dip(s, 320) } };
            Some(0)
        }
        WM_MOUSEMOVE => {
            if APP.with_borrow(|a| a.drag.is_some()) { return None; }
            if m.held == Some(Part::Slider) {
                if let Some(r) = slider(hwnd) { slide(hwnd, r, p.0); }
                return Some(0);
            }
            set(hwnd, Mouse { inside: true, hot: at(hwnd, p).filter(|h| h.2).map(|h| h.0), ..m });
            strip::follow(hwnd);
            None
        }
        WM_MOUSELEAVE => { set(hwnd, Mouse { inside: false, hot: None, ..m }); Some(0) }
        // the second of two quick clicks comes as a double click
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let Some((part, r, usable)) = at(hwnd, p) else {
                let on = area(hwnd);
                return (!inside(&on, p)).then_some(0); // beside the picture nothing is dragged
            };
            if usable {
                unsafe { SetCapture(hwnd) };
                set(hwnd, Mouse { inside: true, hot: Some(part), held: Some(part) });
                if part == Part::Slider { slide(hwnd, r, p.0); }
            }
            Some(0)
        }
        WM_LBUTTONUP => {
            let part = m.held?;
            set(hwnd, Mouse { held: None, ..m });
            unsafe { ReleaseCapture() };
            if let Some((_, r, _)) = at(hwnd, p).filter(|h| h.0 == part) {
                match part {
                    Part::Do(act) => run(hwnd, act),
                    Part::Picture(i) => go(hwnd, |_, n| i.min(n.saturating_sub(1))),
                    Part::More => {
                        let mut q = POINT { x: r.left, y: r.bottom + kit::dip(s, 4) };
                        unsafe { ClientToScreen(hwnd, &mut q) };
                        menu::open(hwnd, (q.y as isize) << 16 | (q.x as u16) as isize);
                    }
                    Part::Slider => {}
                }
            }
            Some(0)
        }
        WM_CAPTURECHANGED => { set(hwnd, Mouse { held: None, ..m }); None }
        WM_MOUSEWHEEL => {
            let mut q = POINT { x: p.0, y: p.1 };
            unsafe { ScreenToClient(hwnd, &mut q) };
            let on = area(hwnd);
            if q.y < on.bottom { return None; }
            // over the film strip the wheel turns the film
            let back = (wp >> 16) as i16 > 0;
            go(hwnd, |i, n| if back { i.saturating_sub(1) } else { (i + 1).min(n.saturating_sub(1)) });
            Some(0)
        }
        _ => None,
    }
}

fn slider(hwnd: HWND) -> Option<RECT> {
    let mut rc = RECT::default();
    unsafe { GetClientRect(hwnd, &mut rc) };
    let s = scale();
    APP.with_borrow(|a| items(a, rc.right, rc.bottom, s)).into_iter().find(|i| i.part == Part::Slider).map(|i| i.r)
}

/// What stands at the left of the foot: which picture of how many, its size in pixels and on the disk.
fn facts(a: &App) -> Vec<String> {
    let (Some(path), Some(i)) = (a.files.get(a.idx), &a.img) else { return Vec::new() };
    let bytes = SIZE.with_borrow_mut(|k| {
        if k.0 != *path { *k = (path.clone(), std::fs::metadata(path).map_or(0, |m| m.len())); }
        k.1
    });
    vec![tf!("{} из {}", "{} of {}", a.idx + 1, a.files.len()), format!("{} x {}", i.w, i.h), winrust_common::mft::human(bytes)]
}

/// Draws the frame round the picture that is on `dc` already.
pub(crate) fn draw(hwnd: HWND, dc: HDC, wide_all: i32, high: i32) {
    let (s, m, p) = (scale(), MOUSE.get(), pal());
    let d = |v: i32| kit::dip(s, v);
    let size = room(hwnd);
    let (all, name, facts, idx, zoom, low) = APP.with_borrow(|a| {
        let name = a.files.get(a.idx).and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned());
        (items(a, wide_all, high, s), name, facts(a), a.idx, view(a, size.0, size.1).map(|v| v.0), least(a, size))
    });
    let faint = mix(p.bg, p.text, 0.36);
    TYPE.with_borrow_mut(|f| {
        if f.as_ref().is_none_or(|f| f.s != s) { *f = Some(strip::Type::new(s)); }
        let Some(ty) = f else { return };
        frame::paint(dc, wide_all, TITLE, unsafe { IsZoomed(hwnd) } != 0, ty);
        let end = all.iter().filter(|i| i.r.top < d(TITLE)).map(|i| i.r.left).min().unwrap_or(frame::room(wide_all, s));
        let name = name.unwrap_or_else(|| t!("Фотографии", "Photos").into());
        strip::title(hwnd, dc, ty, TITLE, end, &name);
        // the facts at the left of the foot, as far as there is room
        let end = all.iter().filter(|i| i.r.top > high - d(FOOT)).map(|i| i.r.left).min().unwrap_or(wide_all) - d(60);
        let mut x = d(16);
        for fact in &facts {
            let w = kit::measure(ty.text.small, fact, d(400)).0;
            if x + w > end { break; }
            line(dc, ty.text.small, fact, RECT { left: x, top: high - d(FOOT), right: x + w + d(2), bottom: high }, mix(p.bg, p.text, 0.8), DT_LEFT);
            x += w + d(24);
        }
        if let Some(z) = zoom {
            line(dc, ty.text.small, &format!("{}%", (z * 100.0).round()), RECT { left: end - d(4), top: high - d(FOOT), right: end + d(52), bottom: high }, p.text, DT_RIGHT);
        }
        let mut film_at = Vec::new();
        for i in &all {
            let (hot, held) = m.on(i.part);
            match i.part {
                Part::Picture(n) => film_at.push((n, i.r)),
                Part::Slider => {
                    let (l, w) = track(i.r, s);
                    let x = l + (along(zoom.unwrap_or(low), low) * w as f64).round() as i32;
                    let ink = if i.usable { p.accent } else { faint };
                    for (r, c) in faces::slider((l, l + w), (i.r.top + i.r.bottom) / 2, x, s, (p.bg, p.text, ink), Touch { near: hot as u8 as f32, down: held as u8 as f32 }) {
                        unsafe { winui::round(dc, r, c, r.bottom - r.top) };
                    }
                }
                // the arrows lie on the picture: only while the pointer is in the window
                Part::Do(KeyAction::Prev | KeyAction::Next) => if m.inside && i.usable {
                    crate::buttons::panel(dc, i.r, d(8), |dc| {
                        if hot { unsafe { winui::round(dc, i.r, style::control_fill(p.bg, style::style().light(), !held, held), d(8)) }; }
                        line(dc, ty.sign, i.sign, i.r, p.text, DT_CENTER);
                    });
                    keep_opaque(i.r, d(8));
                },
                _ => strip::tool(dc, ty, i.r, i.sign, i.usable, (hot, held)),
            }
        }
        let over = match m.hot { Some(Part::Picture(n)) => Some(n), _ => None };
        film::draw(hwnd, dc, &film_at, idx, over, s);
        if let Some(i) = all.iter().find(|i| m.held.is_none() && m.hot == Some(i.part)) { strip::tip(dc, ty, i.r, (wide_all, high), &says(i.part)); }
    });
}

/// What a part does and its key, or which picture it is.
fn says(part: Part) -> String {
    match part {
        Part::Do(act) => menu::name(act),
        Part::More => t!("Ещё", "See more").into(),
        Part::Picture(n) => APP.with_borrow(|a| a.files.get(n).and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned())).unwrap_or_default(),
        Part::Slider => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(files: usize) -> App {
        let img = crate::decode::Img { w: 4000, h: 3000, bgra: Vec::new() };
        App { files: (0..files).map(|i| format!("C:\\{i}.jpg").into()).collect(), img: Some(std::sync::Arc::new(img)), dpi: 96, ..App::default() }
    }

    #[test]
    fn nothing_lies_on_anything_else_at_any_size() {
        for s in [1.0f32, 1.25, 1.5, 2.0] {
            for (w, h) in [(380, 320), (600, 500), (1280, 800), (2560, 1400)] {
                let (w, h) = (kit::dip(s, w), kit::dip(s, h));
                let v = items(&app(30), w, h, s);
                for (n, a) in v.iter().enumerate() {
                    assert!(a.r.left >= 0 && a.r.right <= w && a.r.top >= 0 && a.r.bottom <= h, "{:?} leaves {w}x{h}", a.part);
                    for b in &v[n + 1..] {
                        let apart = a.r.right <= b.r.left || b.r.right <= a.r.left || a.r.bottom <= b.r.top || b.r.bottom <= a.r.top;
                        assert!(apart, "{:?} on {:?} in {w}x{h}", a.part, b.part);
                    }
                }
                let title = v.iter().filter(|i| i.r.top < kit::dip(s, TITLE)).map(|i| i.r.right).max().unwrap();
                assert!(title <= frame::room(w, s), "the commands stay beside the caption buttons");
            }
        }
        assert!(items(&App::default(), 1280, 800, 1.0).is_empty(), "an empty window has none");
    }

    #[test]
    fn the_slider_goes_there_and_back() {
        for least in [0.05, 0.4, 1.0] {
            for t in [0.0, 0.3, 0.75, 1.0] {
                assert!((along(zoom_of(t, least), least) - t).abs() < 1e-9);
            }
            assert_eq!((along(32.0, least), along(0.001, least)), (1.0, 0.0));
        }
    }
}
