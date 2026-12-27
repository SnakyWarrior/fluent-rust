//! Pictures on Mica: `show_on_mica` clears what has the colour of the window's ground, which would make the dark parts of a
//! picture see-through. A window names its pictures here while it paints, and they stay whole.
use std::cell::RefCell;
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::{GetClipBox, HDC}};

thread_local! {
    /// Icons drawn into a surface: where, how wide, and how solid each of their pixels is.
    static ICONS: RefCell<Vec<(usize, [i32; 3], Vec<u8>)>> = const { RefCell::new(Vec::new()) };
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
    // where the painter cuts the icon off lies something else
    let mut cut = RECT::default();
    let cut = (unsafe { GetClipBox(dc, &mut cut) } != 0).then_some(cut); // 0: not told
    let shown = |i: i32| cut.is_none_or(|c| (c.left..c.right).contains(&(x + i % s)) && (c.top..c.bottom).contains(&(y + i / s)));
    let at = |i: i32| (i as f32 + 0.5) / s as f32;
    let solid = (0..s * s).map(|i| {
        if shown(i) { alpha(at(i % s), at(i / s)) } else { 0 }
    }).collect();
    ICONS.with_borrow_mut(|k| {
        k.retain(|i| i.0 != dc as usize || i.1 != [x, y, s]);
        if k.len() >= 512 { k.clear(); } // a surface that is never shown this way
        k.push((dc as usize, [x, y, s], solid));
    });
}

/// The icons of `dc`, which is on screen now; `f` gets their pixels and how solid each is.
pub(super) fn icons(dc: HDC, px: &mut [u32], r: RECT, f: impl Fn(u32, u8) -> u32) {
    let w = r.right - r.left;
    ICONS.with_borrow_mut(|k| k.retain(|(of, [x, y, s], solid)| {
        if *of != dc as usize { return true; }
        for (i, a) in solid.iter().enumerate().filter(|(_, a)| **a > 0) {
            let (px_x, px_y) = (x + i as i32 % s, y + i as i32 / s);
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
}
