//! What the cards that open hold: buttons, links, small headings, the recent pictures, and the little screen above a page.

use super::cache::{picture, preview_picture};
use super::*;

/// What is drawn at `r` stays solid over the window's material, as far as it is not cut off.
pub(crate) unsafe fn keep(mem: HDC, r: RECT, d: i32) {
    let (mut cut, mut seen) = (RECT::default(), RECT::default());
    unsafe {
        if GetClipBox(mem, &mut cut) == 0 || IntersectRect(&mut seen, &r, &cut) == 0 { return; }
    }
    winrust_common::style::keep_opaque(seen, if seen.top == r.top && seen.bottom == r.bottom { d } else { 0 });
}

/// The space of the arrow at the right of a card that opens.
pub(crate) const ARROW: i32 = 40;

/// Row::Push: a name and a button.
pub(super) unsafe fn button(mem: HDC, ink: &mut Ink, a: &App, t: &Theme, (r, inner): (RECT, RECT), i: usize, (label, hint, text): (&str, Option<&str>, &str), cmd: &Cmd, hot: bool) {
    let p = |v: i32| v * a.dpi / 96;
    let armed = a.armed.as_ref().is_some_and(|x| *x == cmd.armed_by(label));
    let text = if armed { t!("Нажмите ещё раз", "Click again", tw: "再按一次") } else { text };
    unsafe {
        let w = (text_width(mem, a.fonts[0], text) + p(24)).max(p(64));
        let mid = (r.top + r.bottom) / 2;
        let b = RECT { left: inner.right - w, top: mid - p(16), right: inner.right, bottom: mid + p(16) };
        folds::set_edge(i, b.left);
        row_label(ink, label, hint, r, RECT { right: b.left - p(12), ..inner }, t.fg, t.dim, &p);
        glass::with_canvas(mem, |g| glass::field(g, b, t, if t.square { 0 } else { p(8) }, if hot { 1.0 } else { 0.0 }));
        ink.body(14.0, text, b, if armed { t.bad } else { t.fg }, DT_CENTER);
    }
}

/// Row::Hero: a large sign with a mark of how things stand, two lines, and the accent button.
pub(super) unsafe fn hero(mem: HDC, ink: &mut Ink, a: &App, t: &Theme, r: RECT, i: usize, h: &Hero, hot: bool) {
    let p = |v: i32| v * a.dpi / 96;
    let mid = (r.top + r.bottom) / 2;
    let sign = RECT { left: r.left + p(4), right: r.left + p(68), ..r };
    ink.icon(48.0, h.glyph, sign, if matches!(h.tone, Tone::Off) { t.dim } else { t.accent }, DT_CENTER);
    unsafe {
        if matches!(h.tone, Tone::Good) {
            let b = RECT { left: sign.right - p(24), top: mid + p(6), right: sign.right - p(4), bottom: mid + p(26) };
            glass::with_canvas(mem, |g| glass::fill_rounded_on(g, b, sidebar::good(t), 1.0, if t.square { 0 } else { p(20) }));
            ink.icon(11.0, "\u{E73E}", b, t.on_accent, DT_CENTER);
        }
        let mut end = r.right;
        if let Some((text, _)) = &h.button {
            let text = if a.armed.as_deref() == Some(h.title.as_str()) { t!("Нажмите ещё раз", "Click again", tw: "再按一次") } else { text.as_str() };
            let b = RECT { left: r.right - (text_width(mem, a.fonts[0], text) + p(24)).max(p(120)), top: mid - p(16), right: r.right, bottom: mid + p(16) };
            folds::set_edge(i, b.left);
            glass::with_canvas(mem, |g| glass::fill_rounded_on(g, b, t.accent, if hot { 0.9 } else { 1.0 }, if t.square { 0 } else { p(8) }));
            ink.body(14.0, text, b, t.on_accent, DT_CENTER);
            end = b.left - p(12);
        }
        let left = sign.right + p(16);
        ink.bold(20.0, &h.title, RECT { left, top: mid - p(28), right: end, bottom: mid + p(2) }, t.fg, DT_LEFT);
        ink.body(14.0, &h.line, RECT { left, top: mid + p(2), right: end, bottom: mid + p(26) }, t.dim, DT_LEFT);
    }
}

/// Row::Update: its name, how far it is, and a thin bar at the foot while something moves.
pub(super) unsafe fn update(mem: HDC, ink: &mut Ink, a: &App, t: &Theme, r: RECT, inner: RECT, u: &Update) {
    let p = |v: i32| v * a.dpi / 96;
    let w = unsafe { text_width(mem, a.fonts[0], &u.status) };
    ink.body(14.0, &u.title, RECT { right: inner.right - w - p(24), ..inner }, t.fg, DT_LEFT);
    ink.body(14.0, &u.status, inner, if u.bad { t.bad } else { t.dim }, DT_RIGHT);
    if let Some(pct) = u.pct {
        let bar = RECT { left: inner.left, top: r.bottom - p(9), right: inner.right, bottom: r.bottom - p(6) };
        let d = if t.square { 0 } else { p(3) };
        unsafe {
            glass::with_canvas(mem, |g| {
                glass::fill_rounded_on(g, bar, t.fg, 0.14, d);
                glass::fill_rounded_on(g, RECT { right: bar.left + (bar.right - bar.left) * i32::from(pct.min(100)) / 100, ..bar }, t.accent, 1.0, d);
            });
        }
    }
}

pub(super) fn link(ink: &mut Ink, r: RECT, inner: RECT, (label, glyph): (&str, &str), t: &Theme, hot: bool, p: &dyn Fn(i32) -> i32) {
    let color = if hot { mix(t.accent, t.fg, 0.35) } else { t.accent };
    let left = if glyph.is_empty() { inner.left } else {
        ink.icon(16.0, glyph, RECT { left: r.left + p(2), right: r.left + p(26), ..r }, color, DT_CENTER);
        r.left + p(34)
    };
    ink.body(14.0, label, RECT { left, ..inner }, color, DT_LEFT);
}

/// Row::Title: the head of a card that only opens.
pub(super) fn title(ink: &mut Ink, r: RECT, inner: RECT, label: &str, about: &str, t: &Theme, p: &dyn Fn(i32) -> i32) {
    row_label(ink, label, Some(about).filter(|s| !s.is_empty()), r, inner, t.fg, t.dim, p);
}

const SHOT: i32 = 78;

fn shot(r: RECT, dpi: i32, k: usize) -> RECT {
    let p = |v: i32| v * dpi / 96;
    let (left, top) = (r.left + p(56) + k as i32 * p(SHOT + 6), r.bottom - p(SHOT + 14));
    RECT { left, top, right: left + p(SHOT), bottom: top + p(SHOT) }
}

/// The recent picture under (x, y) of the row `r`.
pub(crate) fn shot_at(r: RECT, dpi: i32, x: i32, y: i32) -> Option<usize> {
    (0..folds::recent().len()).find(|&k| { let b = shot(r, dpi, k); x >= b.left && x < b.right && y >= b.top && y < b.bottom })
}

pub(super) unsafe fn shots(mem: HDC, ink: &mut Ink, r: RECT, t: &Theme, dpi: i32) {
    let p = |v: i32| v * dpi / 96;
    ink.body(14.0, t!("Последние изображения", "Recent images", tw: "最近使用的影像"), RECT { left: r.left + p(56), top: r.top + p(12), right: r.right, bottom: r.top + p(34) }, t.fg, DT_LEFT);
    let now = winrust_common::wallpaper::stamp().0;
    for (k, file) in folds::recent().iter().enumerate() {
        let b = shot(r, dpi, k);
        unsafe {
            picture(mem, b, if t.square { 0 } else { p(8) }, (Some(file), None));
            keep(mem, b, if t.square { 0 } else { p(8) });
            if now.as_deref() == Some(file.as_path()) { glass::with_canvas(mem, |g| glass::outline(g, b, t.fg, 0.9, 2.0, if t.square { 0 } else { p(8) })); }
        }
    }
}

/// The small screen at the top of Background, Colors and Themes: the desktop's picture and a window in today's colours.
pub(super) unsafe fn screen(mem: HDC, a: &App, r: RECT, t: &Theme, source: (Option<&std::path::Path>, Option<std::time::SystemTime>)) {
    let p = |v: i32| v * a.dpi / 96;
    let rd = |v: i32| if t.square { 0 } else { p(v) };
    let h = r.bottom - r.top - p(16);
    unsafe {
        let w = (h * GetSystemMetrics(SM_CXSCREEN) / GetSystemMetrics(SM_CYSCREEN).max(1)).min((r.right - r.left) / 2);
        let frame = RECT { left: r.left, top: r.top, right: r.left + w, bottom: r.top + h };
        let glassy = inset(frame, p(6));
        glass::with_canvas(mem, |g| {
            glass::fill_rounded_on(g, frame, rgb(12, 12, 12), 1.0, rd(20));
            glass::outline(g, frame, t.fg, 0.18, 1.0, rd(20));
        });
        keep(mem, frame, rd(20));
        preview_picture(mem, glassy, rd(10), source);
        let (gw, gh) = (glassy.right - glassy.left, glassy.bottom - glassy.top);
        let win = RECT { left: glassy.left + gw / 10, top: glassy.top + gh / 5, right: glassy.left + gw * 11 / 20, bottom: glassy.top + gh * 17 / 20 };
        let light = sys::dword(HKEY_CURRENT_USER, PERSONALIZE, "AppsUseLightTheme").unwrap_or(1) != 0;
        let (ground, lines) = if light { (rgb(243, 243, 243), 0) } else { (rgb(32, 32, 32), rgb(255, 255, 255)) };
        let x = |f: f32| win.left + ((win.right - win.left) as f32 * f) as i32;
        let y = |f: f32| win.top + ((win.bottom - win.top) as f32 * f) as i32;
        glass::with_canvas(mem, |g| {
            glass::fill_rounded_on(g, win, ground, 1.0, rd(8));
            for (from, to, at, k) in [(0.1, 0.45, 0.16, 0.8), (0.1, 0.85, 0.36, 0.35), (0.1, 0.72, 0.49, 0.35)] {
                glass::fill_rounded_on(g, RECT { left: x(from), top: y(at), right: x(to), bottom: y(at) + p(3) }, lines, k, rd(3));
            }
            glass::fill_rounded_on(g, RECT { left: x(0.52), top: y(0.74), right: x(0.9), bottom: y(0.9) }, t.accent, 1.0, rd(4));
        });
    }
}
