//! The rows drawn as one picture over several of them: the displays, the styles and colours, the wallpaper's little screen.

use super::*;

/// The displays as they stand, to be dragged.
pub(super) unsafe fn arrange(mem: HDC, ink: &mut Ink, a: &App, t: &Theme, r: RECT, k: &u8) {
    let p = |v: i32| (v as f64 * (a.dpi as f64 / 96.0)) as i32;
    let rd = |v: i32| if t.square { 0 } else { p(v) };
    unsafe {
        // the whole picture is drawn in every slot, clipped to it: scrolling shows the right part of it
        let top = r.top - p(SLOT_H * *k as i32);
        let bx = RECT { left: r.left + p(16), top: top + p(10), right: r.right - p(16), bottom: top + p(SLOT_H * 4) - p(10) };
        let sv = SaveDC(mem);
        IntersectClipRect(mem, r.left, r.top, r.right, r.bottom);
        let whole = ink.clip;
        ink.clip = RECT { left: r.left, top: r.top.max(whole.top), right: r.right, bottom: r.bottom.min(whole.bottom) };
        let map = arr_map(&a.layout, bx);
        let sel = display::selected_index();
        for (j, m) in a.layout.iter().enumerate() {
            let (x, y) = match &a.arr {
                Some(d) if d.idx == j => d.cur,
                _ => (m.x, m.y),
            };
            let (x0, y0) = map.dev(x, y);
            let (x1, y1) = map.dev(x + m.w, y + m.h);
            let mr = RECT { left: x0, top: y0, right: x1, bottom: y1 };
            let dragging = a.arr.as_ref().is_some_and(|d| d.idx == j);
            shape(mem, mr, if j == sel { t.accent } else { t.off }, rd(6));
            shape(mem, inset(mr, p(2)), if j == sel { mix(t.accent, t.bg, if dragging { 0.0 } else { 0.25 }) } else { mix(t.card, t.fg, 0.1) }, rd(5));
            ink.bold(25.0, &(j + 1).to_string(), mr, if j == sel { t.on_accent } else { t.fg }, DT_CENTER);
            if m.primary {
                shape(mem, RECT { left: x0 + (x1 - x0) / 2 - p(14), top: y1 - p(10), right: x0 + (x1 - x0) / 2 + p(14), bottom: y1 - p(6) }, if j == sel { t.on_accent } else { t.dim }, rd(4));
            }
        }
        ink.clip = whole;
        RestoreDC(mem, sv);
    }
}

/// The cards of the styles, or the colour circles.
pub(super) unsafe fn gallery(mem: HDC, ink: &mut Ink, a: &App, t: &Theme, r: RECT, row: &Row, k: &u8) {
    let p = |v: i32| (v as f64 * (a.dpi as f64 / 96.0)) as i32;
    unsafe {
        // drawn whole in each of its two rows, clipped to it
        let top = r.top - p(SLOT_H * (*k % 2) as i32);
        let sv = SaveDC(mem);
        IntersectClipRect(mem, r.left, r.top, r.right, r.bottom);
        let whole = ink.clip;
        ink.clip = RECT { left: r.left, top: r.top.max(whole.top), right: r.right, bottom: r.bottom.min(whole.bottom) };
        if matches!(row, Row::Swatches(_)) {
            look::swatches(mem, ink, RECT { top, ..r }, t, a.dpi);
        } else {
            let w = (r.right - r.left) / look::GALLERY_COLS as i32;
            for c in 0..look::GALLERY_COLS {
                let x = r.left + w * c as i32;
                look::card(mem, ink, RECT { left: x, top, right: x + w, bottom: top + p(SLOT_H * 2) }, *k as usize / 2 * look::GALLERY_COLS + c, t, a.dpi);
            }
        }
        ink.clip = whole;
        RestoreDC(mem, sv);
    }
}
