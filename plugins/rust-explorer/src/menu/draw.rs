//! Owner-draw menu measuring, painting, and native popup window framing.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{bar, chrome, motion, ours, parts, pictures::{asked_icon, bitmap_icon}, sc};
use crate::ui::{accent, fill, pal, text, two_tone, ui_face, win11};
use std::{cell::Cell, ptr};
use winrust_common::style::{expand, style};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::{Controls::*, WindowsAndMessaging::*}};

/// Metrics shared with the taskbar flyout menu (topbar/fly/state.rs MROW, fly/draw/pages/menu.rs).
const MROW: i32 = 38;
const EDGE: i32 = 14;
const ICON_SLOT: i32 = 26;

/// Row height, first column, icon column, highlight inset at the sides and above and below: WinUI's own values for a menu
/// opened with the mouse (MenuFlyout_themeresources.xaml), checked on Explorer's Sort menu.
struct Metrics { row: i32, edge: i32, slot: i32, pad: i32, gap: i32, sep: i32 }
fn metrics() -> Metrics {
    if win11::enabled() { Metrics { row: 32, edge: 15, slot: 28, pad: 4, gap: 2, sep: 5 } } else { Metrics { row: MROW, edge: EDGE, slot: ICON_SLOT, pad: PAD, gap: 0, sep: 9 } }
}

/// The menu's own surface, a step above the window's.
pub(super) fn back() -> u32 {
    if win11::enabled() { winrust_common::style::menu_ground() } else { pal().bg }
}

/// The part of a glyph painted in the accent, as on the command bar.
pub(super) fn tint(glyph: &str) -> crate::ui::Tint { crate::ui::tint_of(glyph) }

pub(super) unsafe fn repaint_popups() {
    let f = popups();
    for h in &f.hwnds[..f.n] { InvalidateRect(*h, ptr::null(), 0); }
}
pub(super) const ICON_PX: i32 = 16;
const GLYPH_PX: i32 = 15; // symbol glyphs follow DPI only, not text scale
const PAD: i32 = 6;
const HOVER_R: i32 = 8;

fn hover_r() -> i32 { if style().square() { 0 } else { sc(HOVER_R) } }
fn font(px: i32, weight: i32, face: &str) -> isize { crate::ui::font_px(sc(px), weight, face) }

/// Windows can leave the shared menu DC in OPAQUE / black-background state during a partial
/// redraw (when a submenu opens). Reset it before every DrawTextW to avoid black boxes.
unsafe fn draw_text(dc: HDC, s: &[u16], r: RECT, c: u32, flags: u32) {
    SetBkMode(dc, TRANSPARENT as i32);
    SetBkColor(dc, pal().bg);
    SetTextColor(dc, c);
    let mut rc = r;
    DrawTextW(dc, s.as_ptr(), s.len() as i32, &mut rc, flags | DT_SINGLELINE | DT_VCENTER);
}

pub(super) unsafe fn label_width(dc: HDC, chars: &[u16]) -> i32 {
    let mut bounds = RECT::default();
    DrawTextW(dc, chars.as_ptr(), chars.len() as i32, &mut bounds, DT_CALCRECT | DT_SINGLELINE);
    bounds.right
}

const MENU_CLASS: [u16; 6] = [0x23, 0x33, 0x32, 0x37, 0x36, 0x38]; // "#32768", the popup menu window class

#[derive(Clone, Copy)]
struct Shaped {
    hwnd: usize,
    w: i32,
    h: i32,
}

thread_local! {
    static SHAPED: Cell<[Shaped; 8]> = const { Cell::new([Shaped { hwnd: 0, w: 0, h: 0 }; 8]) };
}

struct Found {
    hwnds: [HWND; 8],
    n: usize,
}

unsafe extern "system" fn visit(hwnd: HWND, lp: LPARAM) -> i32 {
    let f = &mut *(lp as *mut Found);
    if f.n == f.hwnds.len() { return 1 }
    let mut class = [0u16; 8];
    let len = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
    if len == 6 && class[..6] == MENU_CLASS {
        f.hwnds[f.n] = hwnd;
        f.n += 1;
    }
    1
}

unsafe fn popups() -> Found {
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    let mut f = Found { hwnds: [ptr::null_mut(); 8], n: 0 };
    EnumThreadWindows(GetCurrentThreadId(), Some(visit), &mut f as *mut Found as LPARAM);
    f
}

/// Trims the light native popup frame and rounds the corners through `menu::chrome` (custom dark-menu chrome).
/// `DRAWITEMSTRUCT::hwndItem` holds the menu's `HMENU`, not a window, which is why the popups are looked up by class:
/// every menu, submenus included, is a `#32768` window of this thread.
unsafe fn shape() {
    let f = popups();
    for hwnd in f.hwnds[..f.n].iter().copied() {
        let mut r = RECT::default();
        GetWindowRect(hwnd, &mut r);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w < 8 || h < 8 || motion::begin(hwnd) { continue }
        if SHAPED.with(|c| c.get()).iter().any(|s| s.hwnd == hwnd as usize && s.w == w && s.h == h) { continue }
        chrome::trim(hwnd, w, h); // custom: clip the light theme frame and keep rounded corners
        SHAPED.with(|c| {
            let mut a = c.get();
            a.rotate_left(1);
            a[7] = Shaped { hwnd: hwnd as usize, w, h };
            c.set(a);
        });
    }
}

/// WM_MEASUREITEM / WM_DRAWITEM for our items; false: an extension or the default window proc owns it.
pub unsafe fn message(h: HWND, msg: u32, lp: LPARAM) -> bool {
    let line = win11::enabled() && winrust_common::style::expand::line_message(msg, lp);
    if msg == WM_MEASUREITEM {
        if line { return true; }
        let mi = &mut *(lp as *mut MEASUREITEMSTRUCT);
        let Some(e) = ours(mi.CtlType, mi.itemData) else { return false };
        if chrome::is_pad(e) {
            (mi.itemWidth, mi.itemHeight) = (0, chrome::pad_height());
            return true;
        }
        if e.sep {
            (mi.itemWidth, mi.itemHeight) = (0, sc(metrics().sep) as u32);
            return true;
        }
        if let Some(width) = e.width {
            (mi.itemWidth, mi.itemHeight) = (sc(width) as u32, sc(metrics().row) as u32);
            return true;
        }
        let dc = GetDC(h);
        if e.glyph == bar::BAR {
            (mi.itemWidth, mi.itemHeight) = bar::size(dc);
            ReleaseDC(h, dc);
            return true;
        }
        let f = font(14, if e.default { 600 } else { 400 }, ui_face()) as HFONT;
        let old = SelectObject(dc, f);
        let (label, shortcut) = parts(e);
        let hint = if shortcut.is_empty() { 0 } else { sc(24) + label_width(dc, shortcut) };
        let width = if e.shell {
            label_width(dc, label) + hint
        } else {
            let mut extent = SIZE::default();
            GetTextExtentPoint32W(dc, label.as_ptr(), label.len() as i32, &mut extent);
            extent.cx + hint
        };
        SelectObject(dc, old);
        DeleteObject(f);
        ReleaseDC(h, dc);
        (mi.itemWidth, mi.itemHeight) = ((width + sc(76 + if !win11::enabled() { 0 } else { step(e) + if e.marks.get() { 28 } else { 0 } })) as u32, sc(metrics().row) as u32);
        return true;
    }
    let di = &*(lp as *const DRAWITEMSTRUCT);
    let glass = di.CtlType == ODT_MENU && chrome::glass(di.hwndItem as HMENU);
    shape(); // every popup loses its frame, extension items included
    if win11::enabled() && di.CtlType == ODT_MENU && !motion::waiting() { winrust_common::style::dress_menu(di.hwndItem as HMENU, glass); }
    if line { return true; }
    let Some(e) = ours(di.CtlType, di.itemData) else { return false };
    if !win11::enabled() { row(di.hDC, di.rcItem, back(), 0, e, di.itemState); }
    else { winrust_common::style::on_glass(di.hDC, di.rcItem, glass, |dc, r, ground| row(dc, r, ground, di.itemID, e, di.itemState | if expand::unfolded(di.itemID) == Some(true) { OPEN } else { 0 })); }
    SetBkMode(di.hDC, TRANSPARENT as i32);
    SetBkColor(di.hDC, pal().bg);
    if e.sub {
        ExcludeClipRect(di.hDC, di.rcItem.left, di.rcItem.top, di.rcItem.right, di.rcItem.bottom); // keeps the system from painting its own arrow over ours
    }
    true
}

const OPEN: u32 = 1 << 31; // beside the ODS_ states: the row's submenu is unfolded

/// The sign of a row in the middle of a rectangle.
pub(super) unsafe fn sign(dc: HDC, at: RECT, e: &super::Entry, on: bool) {
    let bitmap = e.icon.as_ref().map_or(e.bitmap, super::assets::Icon::bitmap);
    if !bitmap.is_null() { return bitmap_icon(dc, bitmap, at); }
    if let Some(c) = e.callback { return asked_icon(dc, at, c); }
    let f = font(16, 400, winrust_common::style::icon_face()) as HFONT;
    let old = SelectObject(dc, f);
    two_tone(dc, e.glyph, at, tint(e.glyph), on);
    SelectObject(dc, old);
    DeleteObject(f);
}

/// How far the rows of an unfolded submenu stand in; the mark's column is step enough where there is one.
fn step(e: &super::Entry) -> i32 {
    (expand::level(&raw const *e as usize) * 16 - if e.marks.get() { 16 } else { 0 }).max(0)
}

unsafe fn row(dc: HDC, r: RECT, bg: u32, id: u32, e: &super::Entry, state: u32) {
    let modern = win11::enabled();
    let Metrics { edge, slot, pad, gap, .. } = metrics();
    let saved = SaveDC(dc);
    SetBkMode(dc, TRANSPARENT as i32);
    SetBkColor(dc, pal().bg);
    fill(dc, r, bg, 0);
    if chrome::is_pad(e) { RestoreDC(dc, saved); return; }
    if e.glyph == bar::BAR {
        bar::paint(dc, r, state & ODS_SELECTED != 0, bg);
        RestoreDC(dc, saved);
        return;
    }
    let bg = if modern { expand::card(dc, r, bg, id, &raw const *e as usize) } else { bg };
    if e.sep {
        let (y, pad, c) = if modern { ((r.top + r.bottom) / 2, 0, winrust_common::style::mix(bg, pal().text, 0.082)) } else { ((r.bottom - sc(5)).max(r.top), sc(PAD), pal().line) };
        fill(dc, RECT { left: r.left + pad, top: y, right: r.right - pad, bottom: y + 1 }, c, 0);
        RestoreDC(dc, saved);
        return;
    }
    if state & ODS_SELECTED != 0 && !e.off {
        fill(dc, RECT { left: r.left + sc(pad), top: r.top + sc(gap), right: r.right - sc(pad), bottom: r.bottom - sc(gap) }, if modern { winrust_common::style::mix(bg, pal().text, 0.06) } else { pal().hover }, hover_r());
    }
    if modern { expand::mark(dc, r, id); }
    let disabled = state & (ODS_GRAYED | ODS_DISABLED) != 0;
    let (label, shortcut) = parts(e);
    let (f_txt, f_glyph) = (font(14, if e.default { 600 } else { 400 }, ui_face()) as HFONT, font(if modern { 16 } else { GLYPH_PX }, 400, winrust_common::style::icon_face()) as HFONT);
    let old = SelectObject(dc, f_glyph);
    let quiet = if modern { winrust_common::style::mix(bg, pal().text, 0.77) } else { pal().dim };
    let ink = if e.off { if modern { winrust_common::style::mix(bg, pal().text, 0.36) } else { winrust_common::style::mix(pal().bg, pal().dim, 0.55) } } else { pal().text };
    // checked rows: the mark has a column of its own before the icons, as in Explorer
    let marks = if modern && e.marks.get() { 28 } else { 0 };
    let edge = edge + marks + if modern { step(e) } else { 0 };
    let icon = RECT { left: r.left + sc(edge), right: r.left + sc(edge + if modern { ICON_PX } else { slot }), ..r };
    let bitmap = e.icon.as_ref().map_or(e.bitmap, super::assets::Icon::bitmap);
    if !bitmap.is_null() { bitmap_icon(dc, bitmap, icon); }
    else if let Some(c) = e.callback { asked_icon(dc, icon, c); }
    else if modern { two_tone(dc, e.glyph, icon, tint(e.glyph), !e.off); }
    else { text(dc, e.glyph, icon, if e.off { ink } else { pal().dim }, DT_CENTER); }
    let right = if modern { RECT { left: r.right - sc(15 + 16), right: r.right - sc(11), ..r } } else { RECT { left: r.right - sc(EDGE + ICON_SLOT), right: r.right - sc(EDGE), ..r } };
    let checked = e.checked || state & ODS_CHECKED != 0;
    let checkmark = e.checkmarks[checked as usize];
    if !checkmark.is_null() {
        let r = if !bitmap.is_null() && !e.sub && shortcut.is_empty() { right } else { icon };
        bitmap_icon(dc, checkmark, r);
    } else if checked && marks > 0 {
        text(dc, "\u{E73E}", RECT { left: r.left + sc(edge - marks), right: r.left + sc(edge - marks + ICON_PX), ..r }, accent(), DT_CENTER);
    } else if checked {
        text(dc, "\u{E73E}", if e.sub || !shortcut.is_empty() { icon } else { right }, pal().accent, DT_CENTER);
    }
    let f_small = font(12, 400, if modern { ui_face() } else { winrust_common::style::icon_face() }) as HFONT;
    if e.sub {
        let f_chev = font(12, 400, winrust_common::style::icon_face()) as HFONT;
        if modern { SelectObject(dc, f_chev); }
        text(dc, if modern { if state & OPEN != 0 { "\u{E70E}" } else { "\u{E70D}" } } else { "\u{E76C}" }, right, quiet, DT_CENTER);
        SelectObject(dc, f_glyph);
        DeleteObject(f_chev);
    }

    SelectObject(dc, f_txt);
    let mut bounds = RECT { left: r.left + sc(edge + slot), right: r.right - sc(if !modern { EDGE + ICON_SLOT } else if e.sub { 32 } else { 15 }), ..r };
    if !shortcut.is_empty() {
        let sr = bounds;
        if modern { SelectObject(dc, f_small); }
        draw_text(dc, shortcut, sr, quiet, DT_RIGHT | DT_NOPREFIX);
        bounds.right -= label_width(dc, shortcut) + sc(12);
        SelectObject(dc, f_txt);
    }
    let prefix = if !e.shell { DT_NOPREFIX } else if state & ODS_NOACCEL != 0 { DT_HIDEPREFIX } else { 0 };
    draw_text(dc, label, bounds, if e.off { ink } else if disabled { pal().dim } else { pal().text }, DT_END_ELLIPSIS | prefix);
    SelectObject(dc, old);
    DeleteObject(f_txt);
    DeleteObject(f_glyph);
    DeleteObject(f_small);
    RestoreDC(dc, saved);
}
