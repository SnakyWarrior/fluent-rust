//! What lies on the frame of a main window (`frame`) in every program of ours: its icon and name, buttons that are only a sign,
//! the small text that tells what one does. Plain GDI on the window's own ground.
use super::{Fonts, dip, line, measure, wide};
use crate::style::{self, keep_opaque, mix, pal, winui};
use std::ptr::null_mut;
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::{Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent}, WindowsAndMessaging::*}};

/// The type ramp, and the signs of a button (16 px) and of the caption buttons (10 px), for one scale.
pub struct Type { pub s: f32, pub text: Fonts, pub sign: HFONT, pub caption: HFONT }

impl Type {
    pub fn new(s: f32) -> Self {
        let sign = |px: i32| unsafe { CreateFontW(-dip(s, px), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, wide(style::icon_face()).as_ptr()) };
        Self { s, text: Fonts::new(s), sign: sign(16), caption: sign(10) }
    }
}

impl Drop for Type {
    fn drop(&mut self) { for f in [self.sign, self.caption] { unsafe { DeleteObject(f) }; } }
}

/// The parts of a window the pointer is on and holds down.
#[derive(Clone, Copy, PartialEq)]
pub struct Pointer<P> { pub inside: bool, pub hot: Option<P>, pub held: Option<P> }

impl<P: PartialEq + Copy> Pointer<P> {
    pub const NONE: Self = Self { inside: false, hot: None, held: None };
    /// Whether `part` is lit, and whether it is held down under the pointer.
    pub fn on(&self, part: P) -> (bool, bool) { (self.hot == Some(part), self.hot == Some(part) && self.held == Some(part)) }
}

/// Asks for WM_MOUSELEAVE once the pointer is gone.
pub fn follow(h: HWND) {
    unsafe { TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }) };
}

/// The window's icon and `name` in the middle of the title, `high` logical px high, up to `end`.
pub fn title(h: HWND, dc: HDC, t: &Type, high: i32, end: i32, name: &str) {
    let d = |v: i32| dip(t.s, v);
    let mut icon = unsafe { SendMessageW(h, WM_GETICON, ICON_SMALL as usize, 0) } as HICON;
    if icon.is_null() { icon = unsafe { GetClassLongPtrW(h, GCLP_HICON) } as HICON; }
    if !icon.is_null() { unsafe { DrawIconEx(dc, d(16), d(high) / 2 - d(8), icon, d(16), d(16), 0, null_mut(), DI_NORMAL) }; }
    line(dc, t.text.small, name, RECT { left: d(42), top: 0, right: end - d(12), bottom: d(high) }, pal().text, DT_LEFT | DT_NOPREFIX);
}

/// WinUI's subtle button at `r`: nothing round `sign`, a little under the pointer, less while held. A sign of plain letters is text.
pub fn tool(dc: HDC, t: &Type, r: RECT, sign: &str, usable: bool, (hot, held): (bool, bool)) {
    let p = pal();
    if hot && usable { unsafe { winui::round(dc, r, mix(p.bg, p.text, if held { 0.04 } else { 0.07 }), dip(t.s, 8)) }; }
    line(dc, if sign.is_ascii() { t.text.small } else { t.sign }, sign, r, if usable { p.text } else { mix(p.bg, p.text, 0.36) }, DT_CENTER | DT_NOPREFIX);
}

/// WinUI's tooltip for the part at `of` of a window of `wide` x `high`: below it, in the lower half above it. "text\tkey" is a text with its key.
pub fn tip(dc: HDC, t: &Type, of: RECT, (wide, high): (i32, i32), text: &str) {
    if text.is_empty() { return; }
    let text = match text.split_once('\t') { Some((does, key)) => format!("{does} ({key})"), None => text.to_string() };
    let d = |v: i32| dip(t.s, v);
    let (w, h) = (measure(t.text.small, &text, d(600)).0 + d(18), d(30));
    let left = ((of.left + of.right - w) / 2).min(wide - w - d(4)).max(d(4));
    let top = if of.top > high / 2 { of.top - h - d(6) } else { of.bottom + d(6) };
    let r = RECT { left, top, right: left + w, bottom: top + h };
    let p = pal();
    let ground = mix(p.bg, 0xFF_FFFF, if style::style().light() { 0.7 } else { 0.05 });
    unsafe { winui::framed(dc, r, ground, mix(ground, p.text, 0.12), d(8)) };
    keep_opaque(r, d(8));
    line(dc, t.text.small, &text, r, p.text, DT_CENTER | DT_NOPREFIX);
}
