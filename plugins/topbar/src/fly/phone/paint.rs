//! The look of the phone's panel.
use super::*;
use super::card::Pic;
use windows::{Win32::UI::Shell::SHCreateMemStream, core::Interface};
use windows_sys::Win32::Graphics::GdiPlus::*;
use winrust_common::dwrite::draw_text;

/// The pixels of a picture file, 512 a side at most.
pub(super) fn decode(bytes: &[u8]) -> Option<(Vec<u32>, i32, i32)> {
    unsafe {
        let stream = SHCreateMemStream(Some(bytes))?;
        let mut b: *mut GpBitmap = null_mut();
        if GdipCreateBitmapFromStream(stream.as_raw().cast(), &mut b) != 0 || b.is_null() { return None; }
        let (mut w, mut h) = (0, 0);
        GdipGetImageWidth(b.cast(), &mut w);
        GdipGetImageHeight(b.cast(), &mut h);
        let good = (1..=512).contains(&w) && (1..=512).contains(&h);
        let mut px = vec![0u32; if good { (w * h) as usize } else { 0 }];
        for (i, p) in px.iter_mut().enumerate() { GdipBitmapGetPixel(b, (i as u32 % w) as i32, (i as u32 / w) as i32, p); }
        GdipDisposeImage(b.cast());
        good.then_some((px, w as i32, h as i32))
    }
}

/// Draws a picture into `r`. Phone Link makes its signs for Windows' theme: with ours the other way round their greys turn over.
unsafe fn picture(dc: HDC, p: &Pic, r: RECT) {
    let turn = p.sign.is_some_and(|l| (l > 128) == style().light());
    let mut px: Vec<u32> = p.px.iter().map(|&v| if turn && super::card::grey(v) { v ^ 0x00FF_FFFF } else { v }).collect();
    let s = r.right - r.left;
    if s == r.bottom - r.top { i18n::style::keep_icon(dc, [r.left, r.top, s], |u, v| (p.px[(v * p.h as f32) as usize * p.w as usize + (u * p.w as f32) as usize] >> 24) as u8); }
    let (mut g, mut b): (*mut GpGraphics, *mut GpBitmap) = (null_mut(), null_mut());
    if GdipCreateFromHDC(dc, &mut g) != 0 { return; }
    if GdipCreateBitmapFromScan0(p.w, p.h, p.w * 4, 0x0026_200A, px.as_mut_ptr().cast(), &mut b) == 0 {
        GdipSetInterpolationMode(g, 7);
        GdipSetPixelOffsetMode(g, 2);
        GdipDrawImageRectI(g, b.cast(), r.left, r.top, r.right - r.left, r.bottom - r.top);
        GdipDisposeImage(b.cast());
    }
    GdipDeleteGraphics(g);
}

fn mid(r: RECT, w: i32, h: i32) -> RECT {
    let (x, y) = ((r.left + r.right - w) / 2, (r.top + r.bottom - h) / 2);
    RECT { left: x, top: y, right: x + w, bottom: y + h }
}

pub(super) unsafe fn all(c: &mut Surface, cr: RECT, p: &Panel, hover: Option<usize>, held: Option<usize>) {
    let (body, semi, small) = (c.font(ui_face(), sc(14), 400), c.font(ui_face(), sc(14), 600), c.font(ui_face(), sc(12), 400));
    let sign = c.font(i18n::style::icon_face(), sc(16), 400);
    let (dc, bg) = (c.dc, pal().bg);
    i18n::style::keep_none();
    SetBkMode(dc, TRANSPARENT as i32);
    crate::material::ground(dc, cr, pal().line, sc(16));
    let old = SelectObject(dc, body);
    let foot = mix(bg, 0, if style().light() { 0.04 } else { 0.18 });
    fill(dc, RECT { top: p.foot, ..cr }, foot, 0);
    for (i, item) in p.items.iter().enumerate() {
        let r = p.rect(i);
        let base = if item.kind == Kind::Foot { foot } else { bg };
        let saved = SaveDC(dc);
        if item.scrolls { IntersectClipRect(dc, 0, p.top, cr.right, p.foot); }
        if held == Some(i) || hover == Some(i) && held.is_none() {
            fill(dc, if item.kind == Kind::Phone { RECT { left: r.left - sc(12), top: r.top - sc(6), right: r.right + sc(12), bottom: r.bottom + sc(4) } } else { r }, mix(base, pal().text, if held == Some(i) { 0.05 } else { 0.08 }), sc(8));
        }
        match item.kind {
            Kind::Phone => for pic in &item.pics {
                let at = mid(r, sc(pic.size.0), sc(pic.size.1));
                picture(dc, pic, at);
                i18n::style::keep_opaque(at, sc(8));
            },
            Kind::Title | Kind::Heading => {
                SelectObject(dc, semi);
                draw_text(dc, &item.words[0], RECT { left: r.left + sc(12), right: r.right - sc(12), ..r }, pal().text, DT_WORDBREAK | DT_NOPREFIX | if item.kind == Kind::Title { DT_CENTER } else { DT_LEFT });
            }
            Kind::Sign => for pic in &item.pics { picture(dc, pic, mid(r, sc(pic.size.0), sc(pic.size.1))); },
            Kind::Row => {
                let mut x = r.left + sc(if item.words.len() > 1 { 12 } else { 16 });
                if let Some(pic) = item.pics.first() {
                    let at = RECT { left: x, right: x + sc(pic.size.0), ..r };
                    let at = mid(at, sc(pic.size.0), sc(pic.size.1));
                    picture(dc, pic, at);
                    x = at.right + sc(if item.words.len() > 1 { 12 } else { 16 });
                }
                let line = RECT { left: x, right: r.right - sc(8), ..r };
                let half = (r.top + r.bottom) / 2;
                if let Some(sub) = item.words.get(1) {
                    text(dc, &item.words[0], RECT { top: half - sc(19), bottom: half, ..line }, pal().text, DT_LEFT | DT_END_ELLIPSIS);
                    SelectObject(dc, small);
                    // under the pointer: what the newest one says
                    let sub = if hover == Some(i) && !item.newest.is_empty() { &item.newest } else { sub };
                    text(dc, sub, RECT { top: half, bottom: half + sc(18), ..line }, pal().dim, DT_LEFT | DT_END_ELLIPSIS);
                } else {
                    text(dc, &item.words[0], line, pal().text, DT_LEFT | DT_END_ELLIPSIS);
                }
            }
            Kind::Foot => {
                SelectObject(dc, sign);
                let named = r.right - r.left > sc(60);
                text(dc, &item.words[0], if named { RECT { left: r.left + sc(10), right: r.left + sc(34), ..r } } else { r }, pal().text, DT_CENTER);
                SelectObject(dc, small);
                if named { text(dc, &item.words[1], RECT { left: r.left + sc(38), right: r.right, ..r }, pal().text, DT_LEFT | DT_END_ELLIPSIS); }
            }
        }
        SelectObject(dc, body);
        RestoreDC(dc, saved);
    }
    SelectObject(dc, old);
}
