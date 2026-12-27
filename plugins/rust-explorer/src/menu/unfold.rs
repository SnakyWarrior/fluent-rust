//! Submenus of Explorer's menus open inside the menu (`style::expand`), with the signs of our own rows.
use super::*;
use winrust_common::style::expand::{Expand, Painter};

pub(super) unsafe fn expand(m: HMENU, owner: HWND) -> Option<Expand> {
    if !crate::ui::win11::enabled() { return None; }
    chrome::mark(m);
    Expand::new(m, owner, sc(100) as f32 / 100.0, Painter { name, sign, filled, changed, inset: 4 })
}

fn name(data: usize) -> Option<(String, bool)> {
    let e = ours(ODT_MENU, data).filter(|e| !e.sep && !e.sub && !chrome::is_pad(e))?;
    let label = String::from_utf16_lossy(parts(e).0);
    Some((if e.shell { label.replace('&', "") } else { label }, !e.glyph.is_empty() || !e.bitmap.is_null() || e.icon.is_some() || e.callback.is_some()))
}

unsafe fn sign(dc: HDC, at: RECT, data: usize, on: bool) {
    if let Some(e) = ours(ODT_MENU, data) { draw::sign(dc, at, e, on); }
}

unsafe fn filled(m: HMENU, rows: std::ops::Range<u32>) { shell::adopt(m, rows); }

unsafe fn changed(hwnd: HWND) { motion::renew(hwnd); }
