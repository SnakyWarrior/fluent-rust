//! The open form: its values, what the caller can change in it, and where everything stands.
use super::Event;
use crate::{kit::{Fonts, caption, dip, divider, fill, grounds, place, place_button, sheet::{self, PAD}, value, wide}, style::{mix, pal, winui}};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

/// The open window, for the answers to its events.
pub struct Open { pub window: HWND, pub(super) labels: Vec<HWND>, pub(super) fields: Vec<HWND>, pub(super) browse: Vec<HWND>, pub(super) whats: Vec<bool>, pub(super) high: Vec<i32>, pub(super) shape: Vec<(i32, bool, bool)>, pub(super) list: Option<HWND>, pub(super) tabs: Vec<HWND>, pub(super) wrong: HWND, pub(super) s: f32, pub(super) wide: i32, pub(super) fonts: Fonts, pub(super) spots: std::cell::RefCell<Vec<RECT>>, pub(super) strip: std::cell::Cell<i32>, pub(super) top: i32, pub(super) listed: i32, pub(super) events: std::cell::RefCell<Vec<Event>>, pub(super) closed: std::cell::Cell<bool> }

impl Open {
    pub fn values(&self) -> Vec<String> {
        self.fields.iter().zip(&self.whats).map(|(&f, pick)| if *pick { unsafe { SendMessageW(f, CB_GETCURSEL, 0, 0) }.to_string() } else { value(f) }).collect()
    }

    pub fn set(&self, field: usize, text: &str) { unsafe { SetWindowTextW(self.fields[field], wide(text).as_ptr()) }; }

    pub fn focus(&self, field: usize) { unsafe { SetFocus(self.fields[field]) }; }

    /// What is wrong, over the buttons; empty: nothing.
    pub fn say(&self, text: &str) {
        unsafe {
            SetWindowTextW(self.wrong, wide(text).as_ptr());
            InvalidateRect(self.wrong, null(), 1);
        }
    }

    /// Whether the main button can be pressed.
    pub fn ready(&self, on: bool) { unsafe { EnableWindow(GetDlgItem(self.window, IDOK), on as i32) }; }

    pub fn rows(&self, rows: &[Vec<String>]) {
        let Some(l) = self.list else { return };
        unsafe {
            SendMessageW(l, WM_SETREDRAW, 0, 0);
            sheet::fill_list(l, rows);
            SendMessageW(l, WM_SETREDRAW, 1, 0);
            InvalidateRect(l, null(), 1);
        }
    }

    /// The labels of the fields now; None hides a field. A list takes the room.
    pub fn relabel(&self, labels: &[Option<&str>]) {
        for (i, l) in labels.iter().enumerate() {
            let show = if l.is_some() { SW_SHOWNA } else { SW_HIDE };
            unsafe {
                for h in [self.labels[i], self.fields[i]] { ShowWindow(h, show); }
                if let Some(l) = l { SetWindowTextW(self.labels[i], wide(l).as_ptr()); }
            }
        }
        self.arrange(self.strip.get());
    }

    /// The window as high as the fields shown now need it.
    pub fn fit(&self) {
        let by = -self.strip.get() + self.arrange(0);
        for id in [IDOK, IDCANCEL] {
            unsafe {
                let b = GetDlgItem(self.window, id);
                let mut r = RECT::default();
                if b.is_null() || GetWindowRect(b, &mut r) == 0 { continue; }
                MapWindowPoints(null_mut(), self.window, (&raw mut r).cast(), 2);
                SetWindowPos(b, null_mut(), r.left, r.top + by, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
        unsafe {
            let mut r = RECT::default();
            GetWindowRect(self.window, &mut r);
            // it stays on its screen
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() };
            GetMonitorInfoW(MonitorFromWindow(self.window, MONITOR_DEFAULTTONEAREST), &mut m);
            let (high, screen) = (r.bottom - r.top + by, m.rcWork);
            let top = r.top.min(screen.bottom - high).max(screen.top);
            SetWindowPos(self.window, null_mut(), r.left, top, r.right - r.left, high, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    /// Puts everything in its place; `end`: where the strip is, 0 to find it. Hidden fields take no room.
    pub(super) fn arrange(&self, end: i32) -> i32 {
        let p = |v: i32| dip(self.s, v);
        let (x, across) = (p(PAD), p(self.wide - 2 * PAD));
        let mut y = self.top;
        let mut spots = vec![];
        for (i, &f) in self.fields.iter().enumerate() {
            unsafe {
                if GetWindowLongW(f, GWL_STYLE) as u32 & WS_VISIBLE == 0 { continue; }
                let (short, beside, press) = self.shape[i];
                if short > 0 {
                    let (w, high) = (p(short), p(if self.whats[i] { 32 } else { self.high[i] }));
                    if beside { y -= high + p(14); }
                    let at = if beside || press { x + across - w } else { x };
                    if press { place_button(f, self.s, at, y, w, high) } else { place(f, at, y, w, p(self.high[i])) }
                    if !beside && !press { place(self.labels[i], x + w + p(12), y + p(6), across - w - p(12), p(20)); }
                    y += high + p(14);
                    continue;
                }
                if GetWindowTextLengthW(self.labels[i]) > 0 {
                    place(self.labels[i], x, y, across, p(20));
                    y += p(24);
                }
                let style = GetWindowLongW(f, GWL_STYLE) as u32;
                if !self.whats[i] && style & ES_MULTILINE as u32 != 0 {
                    let high = p(if style & ES_READONLY as u32 != 0 { 440 } else { 200 });
                    place(f, x + p(10), y + p(8), across - p(12), high - p(12));
                    spots.push(RECT { left: x, top: y, right: x + across, bottom: y + high });
                    y += high + p(14);
                    continue;
                }
                let b = self.browse[i];
                let room = if b.is_null() { 0 } else { p(108) };
                place(f, x, y, across - room, p(self.high[i]));
                if !b.is_null() { place_button(b, self.s, x + across - p(100), y, p(100), p(32)); }
                y += p(if self.whats[i] { 46 } else { self.high[i] + 14 }); // a list of choices hangs below its box
            }
        }
        if let Some(l) = self.list {
            let bottom = if end > 0 { end - p(28) } else { y + p(self.listed) };
            spots.push(RECT { left: x, top: y, right: x + across, bottom });
            place(l, x + p(8), y + p(6), across - p(12), bottom - y - p(12));
            y = bottom + p(4);
        }
        *self.spots.borrow_mut() = spots;
        place(self.wrong, x, y - p(2), across, p(20));
        self.strip.set(if end > 0 { end } else { y + p(24) });
        unsafe { InvalidateRect(self.window, null(), 1) };
        self.strip.get()
    }

    pub(super) fn tell(&self, e: Event) {
        self.events.borrow_mut().push(e);
        unsafe { PostMessageW(self.window, WM_NULL, 0, 0) }; // a change made by another program wakes the loop too
    }

    pub(super) fn paint(&self, dc: HDC, r: RECT) {
        let (bg, card) = grounds();
        fill(dc, r, bg);
        for &c in self.spots.borrow().iter() { unsafe { winui::framed(dc, c, card, mix(bg, pal().text, 0.08), dip(self.s, 8)) }; }
        caption::paint(self.window, dc, r.right, null_mut(), &self.fonts);
        let y = self.strip.get();
        fill(dc, RECT { top: y, bottom: y + 1, ..r }, divider());
    }
}
