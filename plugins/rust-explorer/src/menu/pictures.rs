//! The pictures of menu rows: a bitmap, or what a Shell extension paints when asked.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{draw::ICON_PX, sc};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::{Controls::*, WindowsAndMessaging::*}};

pub(super) unsafe fn bitmap_info(bitmap: HBITMAP) -> Option<BITMAP> {
    let mut b = BITMAP::default();
    (GetObjectW(bitmap, size_of::<BITMAP>() as i32, (&mut b as *mut BITMAP).cast()) != 0).then_some(b)
}

pub(super) unsafe fn bitmap_icon(dc: HDC, bitmap: HBITMAP, r: RECT) {
    let Some(b) = bitmap_info(bitmap) else { return };
    let src = CreateCompatibleDC(dc);
    let old = SelectObject(src, bitmap);
    let target = sc(ICON_PX);
    let k = (target as f32 / b.bmWidth.max(1) as f32).min(target as f32 / b.bmHeight.max(1) as f32);
    let (w, h) = ((b.bmWidth as f32 * k).round().max(1.0) as i32,
                  (b.bmHeight as f32 * k).round().max(1.0) as i32);
    let (x, y) = ((r.left + r.right - w) / 2, (r.top + r.bottom - h) / 2);
    if b.bmBitsPixel == 32 {
        AlphaBlend(dc, x, y, w, h, src, 0, 0, b.bmWidth, b.bmHeight, BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8,
        });
    } else {
        StretchBlt(dc, x, y, w, h, src, 0, 0, b.bmWidth, b.bmHeight, SRCCOPY);
    }
    SelectObject(src, old);
    DeleteDC(src);
}

/// The sign of a row whose extension paints it: asked as Windows asks for HBMMENU_CALLBACK.
pub(super) unsafe fn asked_icon(dc: HDC, r: RECT, (id, data): (u32, usize)) {
    let mut m = MEASUREITEMSTRUCT { CtlType: ODT_MENU, itemID: id, itemData: data, ..Default::default() };
    if crate::sh::menu_msg(WM_MEASUREITEM, 0, &raw mut m as LPARAM).is_none() { return; }
    let (w, h) = (m.itemWidth as i32, m.itemHeight as i32);
    if !(1..=sc(32)).contains(&w) || !(1..=sc(32)).contains(&h) { return; }
    let (x, y) = ((r.left + r.right - w) / 2, (r.top + r.bottom - h) / 2);
    let saved = SaveDC(dc);
    IntersectClipRect(dc, x, y, x + w, y + h);
    let mut d = DRAWITEMSTRUCT { CtlType: ODT_MENU, itemID: id, itemAction: ODA_DRAWENTIRE, hDC: dc, rcItem: RECT { left: x, top: y, right: x + w, bottom: y + h }, itemData: data, ..Default::default() };
    crate::sh::menu_msg(WM_DRAWITEM, 0, &raw mut d as LPARAM);
    RestoreDC(dc, saved);
}
