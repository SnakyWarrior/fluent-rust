//! Pictures on Mica: `show_on_mica` clears what has the colour of the window's ground, which would make the dark parts of a
//! picture see-through. A window names its pictures here while it paints, and they stay whole.
use std::{cell::RefCell, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::{GetClipBox, HDC}};

const FRESH: Duration = Duration::from_secs(1);

thread_local! {
    /// Icons drawn into a surface: where, how large, how solid each of their pixels is, and when. A surface that is not shown this way
    /// leaves its own behind, and another gets its number: they count for `FRESH`.
    static ICONS: RefCell<Vec<(usize, [i32; 4], Vec<u8>, Instant)>> = const { RefCell::new(Vec::new()) };
}
thread_local! { static KEPT: RefCell<Vec<(RECT, i32)>> = const { RefCell::new(Vec::new()) }; }

/// Forgets the pictures of the frame before.
pub fn keep_none() { KEPT.with_borrow_mut(Vec::clear) }

/// A picture at `r` of the window with corners of diameter `d`.
pub fn keep_opaque(r: RECT, d: i32) {
    KEPT.with_borrow_mut(|k| if !k.iter().any(|(o, e)| (o.left, o.top, o.right, o.bottom, *e) == (r.left, r.top, r.right, r.bottom, d)) { k.push((r, d)) });
}

/// An icon `s` px wide drawn at (x, y) of the surface `dc`: every pixel of it stays as solid as it is when that surface goes on screen.
/// `alpha`: how solid it is at (u, v), both 0..1.
pub fn keep_icon(dc: HDC, [x, y, s]: [i32; 3], alpha: impl Fn(f32, f32) -> u8) {
    if !(1..=256).contains(&s) { return; }
    let at = |i: i32| (i as f32 + 0.5) / s as f32;
    keep(dc, [x, y, s, s], |i, j| alpha(at(i), at(j)));
}

/// A shape filled with the accent at `r` of the surface `dc`, corners of diameter `d`: what is written on it stays solid too, also
/// where its ink is the colour of the window's ground.
pub fn keep_solid(dc: HDC, r: RECT, d: i32) {
    let at = [r.left, r.top, r.right - r.left, r.bottom - r.top];
    if at[2] < 1 || at[3] < 1 || at[2] * at[3] > 1 << 20 { return; }
    keep(dc, at, |i, j| if inside(r, d, r.left + i, r.top + j) { 255 } else { 0 });
}

/// A part of the surface `dc` that is darker than the ground, by `a` of 255: a ground that is black already cannot show it.
pub fn keep_shade(dc: HDC, r: RECT, d: i32, a: u8) {
    let at = [r.left, r.top, r.right - r.left, r.bottom - r.top];
    if at[2] < 1 || at[3] < 1 || at[2] * at[3] > 1 << 20 { return; }
    keep(dc, at, |i, j| if inside(r, d, r.left + i, r.top + j) { a } else { 0 });
}

/// The same for a part of any shape: `alpha` tells how solid pixel (x, y) of it is.
pub fn keep_mask(dc: HDC, at: [i32; 4], alpha: impl Fn(i32, i32) -> u8) {
    if at[2] > 0 && at[3] > 0 && at[2] * at[3] <= 1 << 20 { keep(dc, at, alpha); }
}

fn keep(dc: HDC, [x, y, w, h]: [i32; 4], alpha: impl Fn(i32, i32) -> u8) {
    // where the painter cuts the icon off lies something else
    let mut cut = RECT::default();
    let cut = (unsafe { GetClipBox(dc, &mut cut) } != 0).then_some(cut); // 0: not told
    let shown = |i: i32| cut.is_none_or(|c| (c.left..c.right).contains(&(x + i % w)) && (c.top..c.bottom).contains(&(y + i / w)));
    let solid = (0..w * h).map(|i| if shown(i) { alpha(i % w, i / w) } else { 0 }).collect();
    ICONS.with_borrow_mut(|k| {
        k.retain(|i| i.3.elapsed() < FRESH && (i.0 != dc as usize || i.1 != [x, y, w, h]));
        k.push((dc as usize, [x, y, w, h], solid, Instant::now()));
    });
}

/// The icons of `dc`, which is on screen now; `f` gets their pixels and how solid each is.
pub(super) fn icons(dc: HDC, px: &mut [u32], r: RECT, f: impl Fn(u32, u8) -> u32) {
    let w = r.right - r.left;
    ICONS.with_borrow_mut(|k| k.retain(|(of, [x, y, wide, _], solid, at)| {
        if at.elapsed() >= FRESH { return false; }
        if *of != dc as usize { return true; }
        for (i, a) in solid.iter().enumerate().filter(|(_, a)| **a > 0) {
            let (px_x, px_y) = (x + i as i32 % wide, y + i as i32 / wide);
            if px_x >= r.left && px_x < r.right && px_y >= r.top && px_y < r.bottom {
                let c = &mut px[((px_y - r.top) * w + px_x - r.left) as usize];
                *c = f(*c, *a);
            }
        }
        false
    }));
}

/// Calls `f` with every pixel of `r` (row by row in `px`) that lies in a kept picture.
pub(super) fn each(px: &mut [u32], r: RECT, f: impl Fn(u32) -> u32) {
    let w = (r.right - r.left).max(0) as usize;
    KEPT.with_borrow(|k| for (p, d) in k {
        for y in p.top.max(r.top)..p.bottom.min(r.bottom) {
            for x in p.left.max(r.left)..p.right.min(r.right) {
                if inside(*p, *d, x, y) {
                    let c = &mut px[(y - r.top) as usize * w + (x - r.left) as usize];
                    *c = f(*c);
                }
            }
        }
    });
}

/// Paints a shape filled with `c` at `r`, corners of diameter `d`, solid on a surface that goes on glass as it is (a list of Windows'):
/// there black ink would only be the glass. `paint` draws into a surface of its own, on `c`.
///
/// # Safety
/// `dc` is a valid DC.
pub unsafe fn paint_solid(dc: HDC, r: RECT, c: u32, d: i32, paint: impl FnOnce(HDC, RECT)) {
    use windows_sys::Win32::Graphics::Gdi::*;
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 { return; }
    let at = RECT { left: 0, top: 0, right: w, bottom: h };
    unsafe {
        let mem = CreateCompatibleDC(dc);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if !mem.is_null() && !bmp.is_null() && !bits.is_null() {
            let old = SelectObject(mem, bmp);
            super::winui::round(mem, at, c, 0);
            paint(mem, at);
            GdiFlush();
            let px = std::slice::from_raw_parts_mut(bits.cast::<u32>(), (w * h) as usize);
            for (i, p) in px.iter_mut().enumerate() {
                let a = cover(at, d, i as i32 % w, i as i32 / w);
                let part = |s: u32| (((*p >> s & 255) as f32 * a) as u32) << s;
                *p = ((255.0 * a) as u32) << 24 | part(16) | part(8) | part(0);
            }
            GdiAlphaBlend(dc, r.left, r.top, w, h, mem, 0, 0, w, h, BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 });
            SelectObject(mem, old);
        }
        if !bmp.is_null() { DeleteObject(bmp); }
        if !mem.is_null() { DeleteDC(mem); }
    }
}

/// How much of the pixel (x, y) the rounded rectangle covers.
pub fn cover(r: RECT, d: i32, x: i32, y: i32) -> f32 {
    let q = d as f32 / 2.0;
    let off = |v: i32, from: i32, to: i32| { let v = v as f32 + 0.5; (from as f32 + q - v).max(v - (to as f32 - q)).max(0.0) };
    let (a, b) = (off(x, r.left, r.right), off(y, r.top, r.bottom));
    if a == 0.0 || b == 0.0 { 1.0 } else { (q + 0.5 - a.hypot(b)).clamp(0.0, 1.0) }
}

/// Whether the middle of the pixel (x, y) lies in the rounded rectangle.
fn inside(r: RECT, d: i32, x: i32, y: i32) -> bool {
    let q = d as f32 / 2.0;
    let off = |v: i32, from: i32, to: i32| { let v = v as f32 + 0.5; (from as f32 + q - v).max(v - (to as f32 - q)).max(0.0) };
    off(x, r.left, r.right).hypot(off(y, r.top, r.bottom)) <= q.max(0.01)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icon_is_kept_as_solid_as_it_is_and_only_once() {
        let (dc, other) = (1usize as HDC, 2usize as HDC);
        keep_icon(dc, [1, 1, 2], |u, _| if u < 0.5 { 255 } else { 90 });
        let r = RECT { left: 0, top: 0, right: 4, bottom: 4 };
        let mut px = [0u32; 16];
        icons(other, &mut px, r, |_, a| a as u32);
        assert_eq!(px, [0; 16]);
        icons(dc, &mut px, r, |_, a| a as u32);
        assert_eq!((px[5], px[6], px[9], px[10], px.iter().sum::<u32>()), (255, 90, 255, 90, 690));
        px = [0; 16];
        icons(dc, &mut px, r, |_, a| a as u32);
        assert_eq!(px, [0; 16]);
    }

    #[test]
    fn an_icon_is_not_kept_past_the_edge_that_cuts_it() {
        use windows_sys::Win32::Graphics::Gdi::*;
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            let bmp = CreateBitmap(4, 4, 1, 32, std::ptr::null());
            let old = SelectObject(dc, bmp);
            IntersectClipRect(dc, 0, 0, 4, 2);
            keep_icon(dc, [0, 0, 4], |_, _| 255);
            let mut px = [0u32; 16];
            icons(dc, &mut px, RECT { left: 0, top: 0, right: 4, bottom: 4 }, |_, _| 1);
            assert_eq!((px[..8].iter().sum::<u32>(), px[8..].iter().sum::<u32>()), (8, 0));
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
        }
    }

    #[test]
    fn only_the_picture_is_kept_and_its_corners_are_not() {
        keep_none();
        keep_opaque(RECT { left: 12, top: 11, right: 20, bottom: 19 }, 8);
        let mut px = [0u32; 100];
        each(&mut px, RECT { left: 10, top: 10, right: 20, bottom: 20 }, |_| 1);
        let at = |x: usize, y: usize| px[(y - 10) * 10 + x - 10];
        assert_eq!((at(12, 11), at(15, 11), at(12, 15), at(19, 18), at(16, 16), at(11, 15), at(15, 19)), (0, 1, 1, 0, 1, 0, 0));
        keep_none();
        each(&mut px, RECT { left: 10, top: 10, right: 20, bottom: 20 }, |_| 7);
        assert!(!px.contains(&7));
    }

    #[test]
    fn a_solid_shape_keeps_its_black_ink_on_glass() {
        use windows_sys::Win32::Graphics::Gdi::*;
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: 12, biHeight: -12, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            let old = SelectObject(dc, bmp);
            paint_solid(dc, RECT { left: 1, top: 1, right: 11, bottom: 11 }, 0xC378B5, 4, |mem, _| super::super::winui::round(mem, RECT { left: 4, top: 4, right: 6, bottom: 6 }, 0, 0));
            GdiFlush();
            let at = |x: usize, y: usize| *bits.cast::<u32>().add(y * 12 + x);
            assert_eq!((at(5, 5), at(8, 8), at(0, 0)), (0xFF00_0000, 0xFFB5_78C3, 0));
            assert!(at(1, 1) >> 24 < 255);
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
        }
    }
}
