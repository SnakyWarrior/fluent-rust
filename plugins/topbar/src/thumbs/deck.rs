//! The cards of Alt+Tab and Task View in the Windows 11 styles: each has the shape of its window, and the rows are centered.
//! Measures are Rusty Windows' (MIT, docs/licenses/rusty-windows.txt).
use super::*;
use super::icons::card_icon;
use windows_sys::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};

/// Alt+Tab: the most room of a window's picture, the row of its name, and the rooms in a card, between cards and round them all.
const PICTURE: (i32, i32) = (338, 190);
const HEAD: i32 = 32;
const IN: i32 = 8;
const LEAST: i32 = 168;
const BETWEEN: i32 = 4;
const ROUND: i32 = 12;
/// Task View: the same on a screen 1920 px wide, without a room in the card, and where the first row begins.
const BIG: (f32, f32) = (778.0, 304.0);
const BIG_HEAD: i32 = 36;
const BIG_BETWEEN: i32 = 20;
const BIG_TOP: i32 = 76;

/// A window's size as it is seen, and where that is in the whole of it; a minimized one has the size it comes back with.
unsafe fn seen(w: HWND) -> ((i32, i32), Option<RECT>) {
    let size = |r: &RECT| ((r.right - r.left).max(1), (r.bottom - r.top).max(1));
    if IsIconic(w) != 0 {
        let mut wp = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..zeroed() };
        GetWindowPlacement(w, &mut wp);
        let mut r = wp.rcNormalPosition;
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..zeroed() };
        if wp.flags & WPF_RESTORETOMAXIMIZED != 0 && GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut mi) != 0 { r = mi.rcWork; }
        return (size(&r), None);
    }
    let (mut all, mut frame): (RECT, RECT) = zeroed();
    GetWindowRect(w, &mut all);
    if DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&raw mut frame).cast(), size_of::<RECT>() as u32) < 0 { frame = all; }
    let within = RECT { left: frame.left - all.left, top: frame.top - all.top, right: frame.right - all.left, bottom: frame.bottom - all.top };
    (size(&frame), Some(within))
}

/// The part of the window a card's picture shows.
pub(super) unsafe fn source(w: HWND) -> Option<RECT> { seen(w).1 }

/// Cards of these sizes in centered rows no wider than `most`, from (0, 0); the width and height of them all.
fn rows(sizes: &[(i32, i32)], most: i32, gap: i32) -> (Vec<RECT>, i32, i32) {
    let mut lines: Vec<(std::ops::Range<usize>, i32, i32)> = vec![];
    for (i, &(w, h)) in sizes.iter().enumerate() {
        match lines.last_mut() {
            Some((r, wide, high)) if *wide + gap + w <= most => { r.end = i + 1; *wide += gap + w; *high = h.max(*high); }
            _ => lines.push((i..i + 1, w, h)),
        }
    }
    let widest = lines.iter().map(|l| l.1).max().unwrap_or(0);
    let (mut out, mut y) = (Vec::with_capacity(sizes.len()), 0);
    for (r, wide, high) in lines {
        let mut x = (widest - wide) / 2;
        for &(w, h) in &sizes[r] {
            out.push(RECT { left: x, top: y, right: x + w, bottom: y + h });
            x += w + gap;
        }
        y += high + gap;
    }
    (out, widest, (y - gap).max(0))
}

/// The biggest of `at(1.0)`, `at(0.94)`, … that is not higher than `room`.
fn fitting(room: i32, at: impl Fn(f32) -> (Vec<RECT>, i32, i32)) -> (Vec<RECT>, i32, i32) {
    let mut k = 1.0;
    loop {
        let out = at(k);
        if out.2 <= room || k < 0.15 { return out; }
        k *= 0.94;
    }
}

fn moved(mut v: Vec<RECT>, dx: i32, dy: i32) -> Vec<RECT> {
    v.iter_mut().for_each(|r| *r = RECT { left: r.left + dx, top: r.top + dy, right: r.right + dx, bottom: r.bottom + dy });
    v
}

/// Alt+Tab's cards on a screen of `w` x `h`, and the size of its panel; `big`: the user wants them bigger.
pub(crate) unsafe fn switcher(wins: &[HWND], w: i32, h: i32, big: bool) -> (Vec<RECT>, i32, i32) {
    let sizes: Vec<_> = wins.iter().map(|&w| seen(w).0).collect();
    let (edge, round) = (sc(48), sc(ROUND));
    let (v, wide, high) = fitting(h - 2 * edge - 2 * round, |k| {
        let k = if big { k * 1.4 } else { k };
        let cards: Vec<_> = sizes.iter().map(|&s| card(s, (sc(PICTURE.0) as f32 * k, sc(PICTURE.1) as f32 * k))).collect();
        rows(&cards, w - 2 * edge - 2 * round, sc(BETWEEN))
    });
    (moved(v, round, round), wide + 2 * round, high + 2 * round)
}

/// The card of a window of size `s` whose picture has the height `most.1`, or less where that is too wide.
fn card(s: (i32, i32), most: (f32, f32)) -> (i32, i32) {
    let shape = (s.0 as f32 / s.1 as f32).clamp(0.25, 4.0);
    (((most.1 * shape).min(most.0).round() as i32 + 2 * sc(IN)).max(sc(LEAST)), sc(HEAD + IN) + most.1.round() as i32)
}

/// Task View's cards in an area of `w` x `h`.
pub(crate) unsafe fn tasks(wins: &[HWND], w: i32, h: i32) -> Vec<RECT> {
    let sizes: Vec<_> = wins.iter().map(|&w| seen(w).0).collect();
    let (v, wide, _) = fitting(h - sc(BIG_TOP + 12), |k| {
        let k = k * w as f32 / 1920.0;
        let cards: Vec<_> = sizes.iter().map(|&(cw, ch)| {
            let z = (BIG.0 * k / cw as f32).min(BIG.1 * k / ch as f32).min(1.0);
            ((cw as f32 * z).round() as i32, sc(BIG_HEAD) + (ch as f32 * z).round() as i32)
        }).collect();
        rows(&cards, w * 6 / 10, sc(BIG_BETWEEN))
    });
    moved(v, (w - wide) / 2, sc(BIG_TOP))
}

fn in_tasks() -> bool { crate::switcher::tasks::OPEN.get() }

/// The room of a window of size `src` in card `c`.
pub(super) fn picture(c: &RECT, src: (i32, i32)) -> RECT {
    if in_tasks() { return RECT { top: c.top + sc(BIG_HEAD), ..*c }; }
    let area = RECT { left: c.left + sc(IN), top: c.top + sc(HEAD), right: c.right - sc(IN), bottom: c.bottom - sc(IN) };
    let (aw, ah) = (area.right - area.left, area.bottom - area.top);
    let k = (aw as f32 / src.0 as f32).min(ah as f32 / src.1 as f32);
    let (w, h) = ((src.0 as f32 * k).round() as i32, (src.1 as f32 * k).round() as i32);
    let (x, y) = (area.left + (aw - w) / 2, area.top + (ah - h) / 2);
    RECT { left: x, top: y, right: x + w, bottom: y + h }
}

pub(crate) fn close(c: &RECT) -> RECT {
    let (right, top) = (c.right - sc(IN), c.top + sc(if in_tasks() { 6 } else { (HEAD - 24) / 2 }));
    RECT { left: right - sc(24), top, right, bottom: top + sc(24) }
}

/// The line of 3 px round the chosen card, its middle `out` px outside the card's edge. It is drawn as a line: what is filled with
/// the accent stays solid, and here the ground shows inside it.
unsafe fn ring(dc: HDC, c: &RECT, out: f32, round: i32) {
    let c4 = pal().accent;
    let argb = 0xFF00_0000 | (c4 & 0xFF) << 16 | c4 & 0xFF00 | c4 >> 16 & 0xFF;
    crate::fly::fill_outline_alpha(dc, inflate_rect(*c, (out * SCALE.get()).round() as i32), 0, argb, 3.0 * SCALE.get(), round);
}

pub(super) unsafe fn paint(host: HWND, wins: &[HWND], rects: &[RECT], ids: &[Option<Thumbnail>], sel: Option<usize>, hover: Option<usize>) {
    let mut ps: PAINTSTRUCT = zeroed();
    let dc = BeginPaint(host, &mut ps);
    let mut r: RECT = zeroed();
    GetClientRect(host, &mut r);
    if let Some(frame) = preview_material::Frame::new(host, dc, r, ps.rcPaint, opt(Opt::PreviewGlass) != 0) {
        cards(&frame, host, r, wins, rects, ids, sel, hover);
        frame.present(dc);
    }
    EndPaint(host, &ps);
}

#[allow(clippy::too_many_arguments)]
unsafe fn cards(frame: &preview_material::Frame, host: HWND, r: RECT, wins: &[HWND], rects: &[RECT], ids: &[Option<Thumbnail>], sel: Option<usize>, hover: Option<usize>) {
    let (mem, paint, big) = (frame.dc(), frame.paint(), in_tasks());
    crate::material::ground(mem, r, pal().line, if big { 0 } else { sc(16) });
    let f = CreateFontW(-sc(if big { 14 } else { 12 }), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide(ui_face()).as_ptr());
    let old = SelectObject(mem, f);
    SetBkMode(mem, TRANSPARENT as i32);
    for (k, (&w, c)) in wins.iter().zip(rects).enumerate() {
        if !rects_intersect(inflate_rect(*c, card_paint_pad()), paint) { continue; }
        let (on, over) = (sel == Some(k), hover == Some(k));
        if big {
            fill(mem, *c, if style().light() { 0x00F3_F3F3 } else { 0x0020_2020 }, sc(16));
            i18n::style::keep_solid(mem, *c, sc(16));
            frame.opaque(*c, sc(16));
        } else if over { fill(mem, *c, mix(pal().bg, pal().text, 0.06), sc(16)); }
        if on { if big { ring(mem, c, 4.0, sc(20)) } else { ring(mem, c, -1.5, sc(14)) } }
        let ic = card_icon(host, k);
        let ic = if ic.is_null() { LoadIconW(null_mut(), IDI_APPLICATION) } else { ic };
        let s = sc(16);
        let (x, y) = if big { (c.left + sc(12), c.top + sc(10)) } else { (c.left + sc(IN), c.top + sc(8)) };
        DrawIconEx(mem, x, y, ic, s, s, 0, null_mut(), DI_NORMAL);
        let shut = close(c);
        let right = if over { shut.left - sc(4) } else { c.right - sc(if big { 10 } else { IN }) };
        text_clipped(mem, &win_title(w), RECT { left: if big { c.left + sc(38) } else { c.left + sc(IN + 24) }, top: c.top, right, bottom: c.top + sc(if big { BIG_HEAD } else { HEAD }) }, paint, pal().text, 0);
        if over {
            let hot = close_hot(host, &shut);
            if hot {
                fill(mem, shut, 0x001C_2BC4, sc(8));
                i18n::style::keep_solid(mem, shut, sc(8));
                frame.opaque(shut, sc(8));
            }
            let glyphs = CreateFontW(-sc(10), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide(winrust_common::style::icon_face()).as_ptr());
            SelectObject(mem, glyphs);
            text_clipped(mem, "\u{E8BB}", shut, paint, if hot { 0x00FF_FFFF } else { pal().text }, DT_CENTER);
            SelectObject(mem, f);
            DeleteObject(glyphs);
        }
        // a window that shows no picture of itself has its icon there; one of glass would let it through
        if ids.get(k).is_some_and(Option::is_none) || IsIconic(w) != 0 {
            let a = ids.get(k).and_then(Option::as_ref).map_or_else(|| picture(c, seen(w).0), |t| t.destination);
            if !big { fill(mem, a, mix(pal().bg, pal().text, 0.05), sc(8)); }
            let s = sc(48).min(a.right - a.left).min(a.bottom - a.top);
            if s > 0 { DrawIconEx(mem, (a.left + a.right - s) / 2, (a.top + a.bottom - s) / 2, ic, s, s, 0, null_mut(), DI_NORMAL); }
        }
    }
    SelectObject(mem, old);
    DeleteObject(f);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_has_the_shape_of_its_window() {
        crate::SCALE.set(1.0);
        assert_eq!(card((1920, 1080), (338.0, 190.0)), (354, 230));
        assert_eq!(card((1000, 1000), (338.0, 190.0)), (206, 230));
        assert_eq!(card((100, 1000), (338.0, 190.0)), (168, 230), "never too narrow for its name");
        let wide = picture(&RECT { left: 0, top: 0, right: 354, bottom: 230 }, (3440, 1080));
        assert_eq!((wide.left, wide.right, wide.bottom - wide.top), (8, 346, 106));
    }

    #[test]
    fn rows_are_centered_and_shrink_until_they_fit() {
        let (v, w, h) = rows(&[(100, 50), (100, 50), (60, 40)], 210, 4);
        assert_eq!((w, h, v[2].left, v[2].top), (204, 94, 72, 54));
        assert!(rows(&[], 210, 4).0.is_empty());
        let at = |k: f32| rows(&vec![((100.0 * k) as i32, (100.0 * k) as i32); 30], 500, 4);
        assert!(at(1.0).2 > 300 && fitting(300, at).2 <= 300);
    }
}
