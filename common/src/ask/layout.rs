//! What is in a box of ours and where: the text on its layer, the strip of buttons, and how both are painted.
use super::{Icon, OnClick, OnTick, Page};
use crate::{kit::{self, Fonts, Kind, dip}, style::{mix, pal, rgb, winui}};
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

const PAD: i32 = 24;
pub(super) const CHECK: i32 = 0x7F01;

pub(super) struct Box_<'a> {
    pub(super) page: Page,
    pub(super) fonts: Fonts,
    pub(super) s: f32,
    pub(super) strip: i32, // where the strip of buttons starts
    pub(super) icon: RECT,
    pub(super) bar: RECT,
    pub(super) ticked: bool,
    pub(super) answer: Option<i32>,
    pub(super) tick: Option<OnTick<'a>>,
    pub(super) click: Option<OnClick<'a>>,
    /// Controls that were there before: the box lies over a window of Windows' (dressed.rs) and uses its buttons.
    pub(super) given: Vec<HWND>,
    pub(super) check: i32,
}

/// Glyph and colour of an icon, as in WinUI's InfoBar.
fn glyph(icon: Icon) -> (&'static str, u32) {
    let light = crate::style::style().light();
    match icon {
        Icon::Warning => ("\u{E7BA}", if light { rgb(157, 93, 0) } else { rgb(252, 225, 0) }),
        Icon::Error => ("\u{EA39}", if light { rgb(196, 43, 28) } else { rgb(255, 153, 164) }),
        Icon::Question => ("\u{E9CE}", pal().accent),
        _ => ("\u{E946}", pal().accent),
    }
}

/// The width of the dialog in DIPs, from that of its widest line and of its buttons.
fn width(text: i32, buttons: i32, broad: bool) -> i32 { (text.max(buttons) + 2 * PAD).clamp(320, if broad { 640 } else { 548 }) }

impl Box_<'_> {
    pub(super) fn over(h: HWND, page: Page, given: Vec<HWND>) -> Self {
        let s = kit::scale(h);
        Self { ticked: page.ticked, page, fonts: Fonts::new(s), s, strip: 0, icon: RECT::default(), bar: RECT::default(), answer: None, tick: None, click: None, given, check: CHECK }
    }

    /// Takes our controls away.
    pub(super) fn clear(&self, h: HWND) {
        unsafe {
            let mut c = GetWindow(h, GW_CHILD);
            while !c.is_null() {
                let next = GetWindow(c, GW_HWNDNEXT);
                if !self.given.contains(&c) { DestroyWindow(c); }
                c = next;
            }
        }
    }

    fn button(&self, h: HWND, kind: Kind, text: &str, id: i32) -> HWND {
        let Some(&own) = self.given.iter().find(|&&c| unsafe { GetDlgCtrlID(c) } == id) else { return kit::button(h, kind, text, id, self.fonts.body) };
        kit::dress_button(own, kind);
        unsafe {
            SendMessageW(own, WM_SETFONT, self.fonts.body as usize, 0);
            ShowWindow(own, SW_SHOWNA);
        }
        own
    }

    /// Makes the controls for the page and gives the window its size, its middle where it was. False: taller than the screen.
    pub(super) fn build(&mut self, h: HWND) -> bool {
        self.clear(h);
        let s = self.s;
        let p = |v: i32| dip(s, v);
        let (f, page) = (&self.fonts, &self.page);
        let lead = if page.icon == Icon::None { 0 } else { 32 };
        let one = |font, t: &str| (kit::measure(font, t, 100_000).0 as f32 / s).ceil() as i32;
        let widest = one(f.body, &page.text).max(one(f.title, &page.heading) + lead).max(page.links.iter().map(|l| one(f.body, &l.1) + 72).max().unwrap_or(0));
        let count = page.buttons.len().max(1) as i32;
        let each = page.buttons.iter().map(|b| one(f.body, &b.1) + 32).max().unwrap_or(0).max(96);
        let w = width(widest, each * count + 8 * (count - 1), page.broad);
        let inner = p(w - 2 * PAD);
        let mut y = p(PAD);
        if !page.heading.is_empty() {
            let (_, high) = kit::measure(f.title, &page.heading, inner - p(lead));
            self.icon = RECT { left: p(PAD), top: y, right: p(PAD + 24), bottom: y + p(28).min(high) };
            kit::place(kit::label(h, &page.heading, f.title), p(PAD + lead), y, inner - p(lead), high);
            y += high + p(12);
        }
        if !page.text.is_empty() {
            let (_, high) = kit::measure(f.body, &page.text, inner);
            kit::place(kit::label(h, &page.text, f.body), p(PAD), y, inner, high);
            y += high + p(12);
        }
        if page.progress.is_some() {
            y += p(4);
            self.bar = RECT { left: p(PAD), top: y, right: p(PAD) + inner, bottom: y + p(3) };
            y += p(15);
        }
        for (id, text) in &page.links {
            kit::place_button(self.button(h, Kind::Link, text, *id), s, p(PAD), y, inner, p(44));
            y += p(52);
        }
        if let Some(text) = &page.check {
            let c = self.button(h, Kind::Check, text, self.check);
            kit::set_checked(c, self.ticked);
            kit::place_button(c, s, p(PAD), y, inner, p(32));
            y += p(36);
        }
        y = (y + p(PAD - 12)).max(p(184 - 2 * PAD - 32)); // WinUI: at least 184 high
        self.strip = y;
        // equal buttons across the strip; a single one takes its right half
        let cols = count.max(2);
        let (gap, cell) = (p(8), (inner - p(8) * (cols - 1)) / cols);
        for (i, (id, text)) in page.buttons.iter().enumerate() {
            let kind = if *id == page.default { Kind::Accent } else { Kind::Plain };
            let at = i as i32 + cols - count;
            kit::place_button(self.button(h, kind, text, *id), s, p(PAD) + at * (cell + gap), y + p(PAD), cell, p(32));
        }
        let foot = if page.buttons.is_empty() { 0 } else { p(2 * PAD + 32) };
        let (cx, cy) = (p(w), y + foot);
        unsafe {
            let mut r = RECT::default();
            GetWindowRect(h, &mut r);
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi);
            let work = mi.rcWork;
            if cy > work.bottom - work.top { return false; }
            let x = ((r.left + r.right - cx) / 2).clamp(work.left, (work.right - cx).max(work.left));
            let y = ((r.top + r.bottom - cy) / 2).clamp(work.top, work.bottom - cy);
            SetWindowPos(h, null_mut(), x, y, cx, cy, SWP_NOZORDER | SWP_NOACTIVATE);
            InvalidateRect(h, std::ptr::null(), 0);
            let first = GetDlgItem(h, self.page.default);
            SetFocus(if first.is_null() { GetNextDlgTabItem(h, null_mut(), 0) } else { first });
        }
        true
    }

    fn paint(&self, dc: HDC, r: RECT) {
        let (bg, card) = kit::grounds();
        kit::fill(dc, RECT { bottom: self.strip, ..r }, card);
        kit::fill(dc, RECT { top: self.strip, ..r }, bg);
        if self.strip < r.bottom { kit::fill(dc, RECT { top: self.strip, bottom: self.strip + 1, ..r }, kit::divider()); }
        if self.page.icon != Icon::None && !self.page.heading.is_empty() {
            let (g, c) = glyph(self.page.icon);
            kit::line(dc, self.fonts.icon, g, self.icon, c, DT_LEFT);
        }
        if let Some(at) = self.page.progress {
            let b = self.bar;
            kit::fill(dc, RECT { top: b.top + dip(self.s, 1), bottom: b.top + dip(self.s, 1) + 1, ..b }, mix(card, pal().text, 0.45));
            let to = b.left + (b.right - b.left) * at.min(100) as i32 / 100;
            unsafe { winui::round(dc, RECT { right: to, ..b }, pal().accent, b.bottom - b.top) };
        }
    }

    pub(super) fn pick(&mut self, h: HWND, id: i32) {
        if self.click.as_mut().is_some_and(|c| c(h, id)) { return; }
        self.answer = Some(id);
    }
}

/// What makes a window look like a box of ours, whoever made it.
pub(super) unsafe fn look(b: &Box_, h: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    unsafe {
        Some(match message {
            WM_NCCALCSIZE => 0,
            WM_NCACTIVATE => DefWindowProcW(h, message, wp, -1), // no title bar to repaint
            WM_NCHITTEST => HTCAPTION as LRESULT,                // it moves by any bare place
            WM_NCLBUTTONDBLCLK | WM_NCRBUTTONUP | WM_ERASEBKGND => 1,
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(h, &mut ps);
                let mut r = RECT::default();
                GetClientRect(h, &mut r);
                kit::buffered(dc, r, |dc| b.paint(dc, r));
                EndPaint(h, &ps);
                0
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
                let mut r = RECT::default();
                GetWindowRect(lp as HWND, &mut r);
                let mut at = POINT { x: r.left, y: r.bottom };
                ScreenToClient(h, &mut at);
                let (bg, card) = kit::grounds();
                kit::ctl_color(wp as HDC, pal().text, if at.y > b.strip { bg } else { card })
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dialog_is_as_wide_as_its_text_within_winuis_limits() {
        assert_eq!(width(50, 100, false), 320);
        assert_eq!(width(400, 100, false), 448);
        assert_eq!((width(9000, 100, false), width(9000, 100, true)), (548, 640));
        assert_eq!(width(10, 420, false), 468, "the buttons need the room");
    }
}
