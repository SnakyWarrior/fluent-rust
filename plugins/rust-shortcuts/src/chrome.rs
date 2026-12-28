//! The frame of the shortcuts window in the Windows 11 look: icon, name and caption buttons over the page, and a thin scroll
//! bar that widens under the pointer. Other styles keep Windows' own; the page below is the same.
use crate::{APP, state::*};
use std::cell::{Cell, RefCell};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::{Input::KeyboardAndMouse::{ReleaseCapture, SetCapture}, WindowsAndMessaging::*}};
use winrust_common::{kit::{self, frame, strip}, scrollbar::{Bar, Press}, style::{self, mix, pal, winui}};

const TITLE: i32 = 48;

/// Where the pointer is on the scroll bar's strip.
#[derive(Clone, Copy, PartialEq, Default)]
struct Thumb { near: bool, held: Option<i32> }

thread_local! {
    static THUMB: Cell<Thumb> = const { Cell::new(Thumb { near: false, held: None }) };
    static TYPE: RefCell<Option<strip::Type>> = const { RefCell::new(None) };
}

pub(crate) fn on() -> bool { style::style().is_win11() }

/// How high the title over the page is, logical px.
pub(crate) fn top() -> i32 { if on() { TITLE } else { 0 } }

/// The size of the page under the title, logical px.
pub(crate) fn page(hwnd: HWND, dpi: i32) -> (i32, i32) {
    let mut rc = RECT::default();
    unsafe { GetClientRect(hwnd, &mut rc) };
    let l = |v: i32| (v as f64 * 96.0 / dpi as f64).round() as i32;
    (l(rc.right), l(rc.bottom) - top())
}

/// What lies under the point of a mouse message.
pub(crate) fn under(hwnd: HWND, a: &App, lp: LPARAM) -> Option<Hit> {
    let l = |v: i16| (v as f64 * 96.0 / a.dpi as f64).round() as i32;
    let (w, h) = page(hwnd, a.dpi);
    hit_test(a, w, h, l(lp as i16), l((lp >> 16) as i16) - top())
}

/// The scroll bar of a page `high` logical px high: device px along, logical px of the list.
fn bar(a: &App, high: i32) -> Bar {
    let s = a.dpi as f32 / 96.0;
    let (page, max) = scroll_bounds(&visible_items(a), high);
    Bar { top: kit::dip(s, TITLE + HEAD_H), len: kit::dip(s, high - HEAD_H - FOOT_H), page, max, min_thumb: kit::dip(s, 30) }
}

fn set(hwnd: HWND, t: Thumb) { if THUMB.replace(t) != t { unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) }; } }

/// Sees every message before the page does; Some = it was for the frame.
pub(crate) fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    const WM_MOUSELEAVE: u32 = 0x02A3;
    if !on() { return None; }
    let dpi = APP.with(|a| a.try_borrow().map_or(96, |a| a.dpi));
    let s = dpi as f32 / 96.0;
    if let Some(r) = unsafe { frame::message(hwnd, msg, wp, lp, |p, across, zoomed| frame::hit(p, across, s, TITLE, zoomed, p[1] < kit::dip(s, TITLE))) } { return Some(r); }
    if !matches!(msg, WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_CAPTURECHANGED) { return None; }
    let (t, (x, y)) = (THUMB.get(), (lp as i16 as i32, (lp >> 16) as i16 as i32));
    let (wide, high) = page(hwnd, dpi);
    let bar = APP.with_borrow(|a| bar(a, high));
    let near = msg != WM_MOUSELEAVE && x >= kit::dip(s, wide - 16) && y >= bar.top && y < bar.top + bar.len && bar.max > 0;
    let go = |to: i32| {
        APP.with_borrow_mut(|a| a.scroll = to);
        unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
    };
    match msg {
        WM_MOUSEMOVE if t.held.is_some() => {
            go(bar.drag(t.held.unwrap_or(0), y));
            Some(0)
        }
        WM_LBUTTONDOWN if near => {
            match bar.press(APP.with_borrow(|a| a.scroll), y) {
                Some(Press::Grab(by)) => {
                    unsafe { SetCapture(hwnd) };
                    set(hwnd, Thumb { near, held: Some(by) });
                }
                Some(Press::Page(to)) => go(to),
                None => {}
            }
            Some(0)
        }
        WM_LBUTTONUP if t.held.is_some() => {
            set(hwnd, Thumb { near, held: None });
            unsafe { ReleaseCapture() };
            Some(0)
        }
        WM_LBUTTONUP if near => Some(0),
        WM_CAPTURECHANGED => {
            set(hwnd, Thumb { held: None, ..t });
            None
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP => None,
        _ => {
            set(hwnd, Thumb { near, ..t });
            None
        }
    }
}

/// Draws the title and the scroll bar over the page; `high`: the page's height, logical px.
pub(crate) fn draw(hwnd: HWND, dc: HDC, a: &App, across: i32, high: i32) {
    let s = a.dpi as f32 / 96.0;
    TYPE.with_borrow_mut(|f| {
        if f.as_ref().is_none_or(|f| f.s != s) { *f = Some(strip::Type::new(s)); }
        let Some(ty) = f else { return };
        frame::paint(dc, across, TITLE, unsafe { IsZoomed(hwnd) } != 0, ty);
        strip::title(hwnd, dc, ty, TITLE, frame::room(across, s), "Fluent Shortcuts");
    });
    let Some((top, bottom)) = bar(a, high).thumb(a.scroll) else { return };
    let (t, p) = (THUMB.get(), pal());
    // WinUI: a line of 2 px, 6 px under the pointer
    let w = kit::dip(s, if t.near || t.held.is_some() { 6 } else { 2 });
    let right = across - kit::dip(s, 4);
    unsafe { winui::round(dc, RECT { left: right - w, top, right, bottom }, mix(p.bg, p.text, if t.held.is_some() { 0.6 } else { 0.45 }), w) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use winrust_common::shortcuts::TOOLS;

    #[test]
    fn the_thumb_reaches_both_ends_of_the_list() {
        for dpi in [96, 144, 192] {
            let a = App { installed: [true; TOOLS.len()], dpi, ..App::default() };
            let b = bar(&a, 600);
            let limit = scroll_bounds(&visible_items(&a), 600).1;
            assert!(limit > 0);
            assert_eq!((b.thumb(0).map(|t| t.0), b.thumb(limit).map(|t| t.1)), (Some(b.top), Some(b.top + b.len)));
            assert_eq!((b.drag(0, b.top), b.drag(0, 100_000)), (0, limit));
        }
    }
}
