//! The look of a notification's card: whose it is and its buttons in the first row, under it the title and the text.
use super::*;
use super::toast::{Pop, Sign};
use crate::surface::Surface;
use winrust_common::dwrite::{draw_text, measure_text};

pub(crate) const WIDTH: i32 = 364; // the notification centre is as wide
const WRAP: u32 = DT_WORDBREAK | DT_NOPREFIX;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Hit { Card, More, Close }

pub(super) struct Card {
    pub(super) w: i32,
    pub(super) h: i32,
    title: (String, RECT),
    text: (String, RECT),
}

fn inside(r: &RECT, x: i32, y: i32) -> bool { x >= r.left && x < r.right && y >= r.top && y < r.bottom }

/// `s` cut after a word so that `fits` says yes, with an ellipsis.
pub(crate) fn cut(s: &str, fits: impl Fn(&str) -> bool) -> String {
    if s.is_empty() || fits(s) { return s.to_string(); }
    let ends: Vec<usize> = s.char_indices().filter(|(_, c)| c.is_whitespace()).map(|c| c.0).collect();
    let n = ends.partition_point(|&e| fits(&format!("{}…", s[..e].trim_end())));
    if n > 0 { return format!("{}…", s[..ends[n - 1]].trim_end()); }
    // one word longer than the room
    let ends: Vec<usize> = s.char_indices().map(|c| c.0).collect();
    let n = ends.partition_point(|&e| fits(&format!("{}…", &s[..e])));
    format!("{}…", &s[..ends[n.max(1) - 1]])
}

impl Card {
    pub(super) unsafe fn of(c: &mut Surface, out: HDC, p: &Pop) -> Card {
        let w = sc(WIDTH);
        c.resize(out, w, 1, false);
        let left = sc(16) + if p.picture.0 != 0 { sc(64) } else if p.sign != Sign::None { sc(48) } else { 0 };
        let room = w - left - sc(16);
        let mut y = sc(44);
        let mut part = |s: &str, weight: i32, lines: i32| {
            let f = c.font(ui_face(), sc(14), weight);
            let old = SelectObject(c.dc, f);
            let line = measure_text(c.dc, "Ag", 0, 0).1;
            let s = cut(s, |s| measure_text(c.dc, s, room, WRAP).1 <= line * lines + 2);
            let h = if s.is_empty() { 0 } else { measure_text(c.dc, &s, room, WRAP).1 };
            SelectObject(c.dc, old);
            let r = RECT { left, top: y, right: left + room, bottom: y + h };
            y += h;
            (s, r)
        };
        let title = part(&p.note.title, 600, 2);
        let text = part(&p.note.text, 400, 4);
        let least = if p.picture.0 != 0 { sc(48 + 44) } else if p.sign != Sign::None { sc(32 + 44) } else { 0 };
        Card { w, h: y.max(least) + sc(16), title, text }
    }

    fn button(&self, i: i32) -> RECT {
        let right = self.w - sc(8) - i * sc(32);
        RECT { left: right - sc(32), top: sc(6), right, bottom: sc(38) }
    }

    pub(super) fn hit(&self, x: i32, y: i32) -> Option<Hit> {
        if inside(&self.button(0), x, y) { return Some(Hit::Close); }
        if inside(&self.button(1), x, y) { return Some(Hit::More); }
        inside(&RECT { left: 0, top: 0, right: self.w, bottom: self.h }, x, y).then_some(Hit::Card)
    }

    pub(super) unsafe fn paint(&self, c: &mut Surface, cr: RECT, p: &Pop, over: Option<Hit>) {
        let (small, glyph, big) = (c.font(ui_face(), sc(12), 400), c.font(i18n::style::icon_face(), sc(10), 400), c.font(i18n::style::icon_face(), sc(32), 400));
        let (body, semi) = (c.font(ui_face(), sc(14), 400), c.font(ui_face(), sc(14), 600));
        let dc = c.dc;
        SetBkMode(dc, TRANSPARENT as i32);
        crate::material::ground(dc, cr, pal().line, sc(16));
        let old = SelectObject(dc, small);
        let mut x = sc(16);
        if p.icon.0 != 0 {
            crate::mac::draw_icon(dc, p.icon.0 as HICON, x as f32, sc(14) as f32, sc(16) as f32, 0.0);
            x += sc(24);
        }
        text(dc, &p.note.app, RECT { left: x, top: sc(6), right: self.button(1).left - sc(8), bottom: sc(38) }, pal().text, DT_LEFT);
        SelectObject(dc, glyph);
        for (i, hit, g) in [(0, Hit::Close, "\u{E711}"), (1, Hit::More, "\u{E712}")] {
            let r = self.button(i);
            let lit = over == Some(hit);
            if lit { fill(dc, r, mix(pal().bg, pal().text, if crate::material::held(true) { 0.05 } else { 0.08 }), sc(8)); }
            text(dc, g, r, if lit { pal().text } else { pal().dim }, DT_CENTER);
        }
        if p.picture.0 != 0 {
            crate::mac::draw_icon(dc, p.picture.0 as HICON, sc(16) as f32, sc(46) as f32, sc(48) as f32, 0.0);
        } else if p.sign != Sign::None {
            let (g, colour) = match p.sign {
                Sign::Error => ("\u{EB90}", if style().light() { rgb(196, 43, 28) } else { rgb(255, 153, 164) }),
                Sign::Warning => ("\u{E7BA}", if style().light() { rgb(157, 93, 0) } else { rgb(252, 225, 0) }),
                _ => ("\u{F167}", pal().accent),
            };
            SelectObject(dc, big);
            text(dc, g, RECT { left: sc(16), top: sc(46), right: sc(48), bottom: sc(78) }, colour, DT_CENTER);
        }
        SelectObject(dc, semi);
        draw_text(dc, &self.title.0, self.title.1, pal().text, WRAP);
        SelectObject(dc, body);
        draw_text(dc, &self.text.0, self.text.1, if self.title.0.is_empty() { pal().text } else { mix(pal().text, pal().dim, 0.7) }, WRAP);
        SelectObject(dc, old);
    }
}

#[cfg(test)]
mod tests {
    use super::cut;

    #[test]
    fn a_long_text_ends_after_a_word() {
        let fits = |s: &str| s.chars().count() <= 12;
        assert_eq!(cut("short", fits), "short");
        assert_eq!(cut("one two three four", fits), "one two…");
        assert_eq!(cut("ααααααααααααααααααα", fits), "ααααααααααα…");
    }
}
