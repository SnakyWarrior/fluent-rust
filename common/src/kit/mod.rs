//! WinUI 3's look for ordinary child controls: real BUTTON, STATIC and EDIT windows, so the keyboard and screen readers
//! work as with Windows' own, painted by us. For dialogs and small windows (`ask`, Properties); the big programs draw by hand.
use crate::style::{self, mix, pal};
use std::{cell::Cell, ptr::{null, null_mut}};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
};

pub mod bars;
mod button;
pub mod caption;
pub mod color;
mod combo;
mod field;
pub mod font;
pub mod frame;
pub mod print;
mod list;
pub mod form;
pub mod sheet;
pub mod strip;
pub use button::{Kind, button, checked, dress_button, undress_button, set_checked, set_current, set_kind};
pub use combo::dress_combo;
pub use field::{dress_edit, edit, field_fill, value};
pub use list::dress_list;

/// How far a button's window reaches past what is seen of it: WinUI's focus ring lies outside the control.
pub const RING: i32 = 3;

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

/// The window's scale: 1.0 at 96 dpi.
pub fn scale(h: HWND) -> f32 { (unsafe { GetDpiForWindow(h) }).max(96) as f32 / 96.0 }

pub fn dip(s: f32, v: i32) -> i32 { (v as f32 * s).round() as i32 }

/// The ground of a window, and the lighter layer its content lies on (WinUI's LayerFillColor).
pub fn grounds() -> (u32, u32) { (pal().bg, style::card()) }

/// A card of the lighter layer with its thin line, 4 px round.
pub fn card(dc: HDC, r: RECT, s: f32) {
    let (bg, card) = grounds();
    unsafe { style::winui::framed(dc, r, card, mix(bg, pal().text, 0.08), dip(s, 8)) };
}

/// The line between them (DividerStroke).
pub fn divider() -> u32 { let (bg, card) = grounds(); mix(mix(bg, card, 0.5), pal().text, 0.08) }

/// WinUI's type ramp and the icon font, made once per window for its dpi.
pub struct Fonts { pub body: HFONT, pub strong: HFONT, pub small: HFONT, pub title: HFONT, pub icon: HFONT }

impl Fonts {
    pub fn new(s: f32) -> Self {
        let face = style::sans_face();
        let make = |face: &str, size: i32, weight: i32| unsafe {
            CreateFontW(-dip(s, size), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, wide(face).as_ptr())
        };
        let display = if face == "Segoe UI Variable Text" { "Segoe UI Variable Display" } else { face };
        Self { body: make(face, 14, 400), strong: make(face, 14, 600), small: make(face, 12, 400), title: make(display, 20, 600), icon: make(style::icon_face(), 20, 400) }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        for f in [self.body, self.strong, self.small, self.title, self.icon] { unsafe { DeleteObject(f) }; }
    }
}

/// A child control with a font; the caller places it.
pub fn child(parent: HWND, class: &str, text: &str, style: u32, id: i32, font: HFONT) -> HWND {
    unsafe {
        let h = CreateWindowExW(0, wide(class).as_ptr(), wide(text).as_ptr(), WS_CHILD | WS_VISIBLE | style, 0, 0, 0, 0, parent, id as usize as HMENU, GetModuleHandleW(null()), null());
        SendMessageW(h, WM_SETFONT, font as usize, 0);
        h
    }
}

const SS_NOPREFIX: u32 = 0x80;
const SS_EDITCONTROL: u32 = 0x2000; // breaks a long path as DT_EDITCONTROL does
const BREAKS: u32 = DT_WORDBREAK | DT_EDITCONTROL | DT_NOPREFIX | DT_EXPANDTABS;

/// Text that wraps. Its window answers for screen readers.
pub fn label(parent: HWND, text: &str, font: HFONT) -> HWND { printed(child(parent, "STATIC", text, SS_NOPREFIX | SS_EDITCONTROL, -1, font)) }

/// The size of `text` broken into lines of at most `width` px.
pub fn measure(font: HFONT, text: &str, width: i32) -> (i32, i32) {
    let text: Vec<u16> = text.encode_utf16().collect();
    if text.is_empty() { return (0, 0); }
    let mut r = RECT { left: 0, top: 0, right: width, bottom: 0 };
    unsafe {
        let dc = GetDC(null_mut());
        let old = SelectObject(dc, font);
        DrawTextW(dc, text.as_ptr(), text.len() as i32, &mut r, BREAKS | DT_CALCRECT);
        SelectObject(dc, old);
        ReleaseDC(null_mut(), dc);
    }
    (r.right, r.bottom)
}

pub fn place(h: HWND, x: i32, y: i32, w: i32, hi: i32) { unsafe { MoveWindow(h, x, y, w.max(0), hi.max(0), 1) }; }

/// Places a button of ours by what is seen of it.
pub fn place_button(h: HWND, s: f32, x: i32, y: i32, w: i32, hi: i32) {
    let ring = dip(s, RING);
    place(h, x - ring, y - ring, w + 2 * ring, hi + 2 * ring);
}

pub fn fill(dc: HDC, r: RECT, c: u32) {
    unsafe {
        SetDCBrushColor(dc, c);
        FillRect(dc, &r, GetStockObject(DC_BRUSH) as HBRUSH);
    }
}

/// One line of text in the middle of `r`.
pub fn line(dc: HDC, font: HFONT, text: &str, mut r: RECT, c: u32, flags: u32) {
    let text: Vec<u16> = text.encode_utf16().collect();
    if text.is_empty() { return; } // DrawTextW reads what an empty Vec points at
    unsafe {
        let old = SelectObject(dc, font);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, c);
        DrawTextW(dc, text.as_ptr(), text.len() as i32, &mut r, flags | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
        SelectObject(dc, old);
    }
}

/// Draws `r` of a window off screen, then shows it: solid colours stay solid on glass.
pub fn buffered(dc: HDC, r: RECT, draw: impl FnOnce(HDC)) {
    unsafe {
        let mem = CreateCompatibleDC(dc);
        let bmp = CreateCompatibleBitmap(dc, r.right.max(1), r.bottom.max(1));
        if mem.is_null() || bmp.is_null() {
            draw(dc); // out of memory: straight to the window
        } else {
            let old = SelectObject(mem, bmp);
            draw(mem);
            let top = GetAncestor(WindowFromDC(dc), GA_ROOT); // none for a picture of the window
            let clear = !top.is_null() && style::lies_on_glass(top) && style::blit_clear(dc, mem, r, pal().bg, 0);
            if !clear { BitBlt(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, mem, r.left, r.top, SRCCOPY); }
            SelectObject(mem, old);
        }
        DeleteObject(bmp);
        DeleteDC(mem);
    }
}

thread_local! { static ASKING: Cell<bool> = const { Cell::new(false) }; } // the ground is asked for by a control of ours

/// A text painted by Windows, shown through `buffered`: no lighter box round it on glass. `h` itself.
pub(super) fn printed(h: HWND) -> HWND {
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    const ID: usize = 0x4B19;
    unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
        unsafe {
            match msg {
                WM_PAINT if style::lies_on_glass(GetAncestor(h, GA_ROOT)) => {
                    let (mut ps, mut r) = (std::mem::zeroed::<PAINTSTRUCT>(), RECT::default());
                    GetClientRect(h, &mut r);
                    let dc = BeginPaint(h, &mut ps);
                    let bg = ground(h, dc);
                    buffered(dc, r, |mem| {
                        fill(mem, r, bg);
                        DefSubclassProc(h, WM_PRINTCLIENT, mem as usize, (PRF_CLIENT | PRF_ERASEBKGND) as isize);
                    });
                    EndPaint(h, &ps);
                    return 0;
                }
                WM_NCDESTROY => { RemoveWindowSubclass(h, Some(proc), ID); }
                _ => {}
            }
            DefSubclassProc(h, msg, wp, lp)
        }
    }
    unsafe { SetWindowSubclass(h, Some(proc), ID, 0) };
    h
}

/// The answer to WM_CTLCOLOR*: text of `ink` on `ground`.
pub fn ctl_color(dc: HDC, ink: u32, mut ground: u32) -> LRESULT {
    unsafe {
        if !ASKING.get() {
            let top = GetAncestor(WindowFromDC(dc), GA_ROOT);
            if !top.is_null() && style::lies_on_glass(top) { ground = style::glass_fill(ground, pal().bg); }
        }
        SetTextColor(dc, ink);
        SetBkColor(dc, ground);
        SetDCBrushColor(dc, ground);
        GetStockObject(DC_BRUSH) as LRESULT
    }
}

/// The colour a control lies on, as its parent answers it.
fn ground(h: HWND, dc: HDC) -> u32 {
    unsafe {
        ASKING.set(true);
        SendMessageW(GetParent(h), WM_CTLCOLORSTATIC, dc as usize, h as isize);
        ASKING.set(false);
        GetBkColor(dc)
    }
}

/// Dark or light title bar, round corners.
pub fn frame(h: HWND) {
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    let dark = !style::style().light() as u32;
    for (attr, v) in [(20u32, dark), (33, 2)] { unsafe { DwmSetWindowAttribute(h, attr, (&raw const v).cast(), 4) }; }
}

/// Puts `text` on the clipboard.
pub fn copy(h: HWND, text: &str) {
    use windows_sys::Win32::System::{DataExchange::*, Memory::*};
    const CF_UNICODETEXT: u32 = 13;
    let text = wide(text);
    unsafe {
        if OpenClipboard(h) == 0 { return; }
        EmptyClipboard();
        let block = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2);
        let to = if block.is_null() { null_mut() } else { GlobalLock(block) };
        if !to.is_null() {
            std::ptr::copy_nonoverlapping(text.as_ptr(), to.cast(), text.len());
            GlobalUnlock(block);
        }
        // the clipboard owns the block from here on
        if to.is_null() || SetClipboardData(CF_UNICODETEXT, block).is_null() { GlobalFree(block); }
        CloseClipboard();
    }
}
