//! The heads of a table's columns.
use crate::{app::*, data::*, model::*, ui::*};
use super::{agg_text, agg_value};

impl App {
    pub(super) fn draw_header(&self, g: &G, ui: &Ui, d: &Data, lay: &Lay) {
        let (th, page, xs) = (g.th, ui.page, &lay.col_x);
        let (cols, sort) = (columns(page), ui.sort_of(page));
        for (i, &n) in lay.cols.iter().enumerate() {
            let c = &cols[n];
            let cell = R::new(xs[i], lay.header.t, xs[i + 1], lay.header.b);
            if !g.shown(cell) {
                continue;
            }
            let hov = ui.hit == Hit::Header(i);
            if fluent() {
                self.fluent_head(g, d, cell, c, (page, i, hov, (sort.0 == n).then_some(sort.1)));
                continue;
            }
            let fill = c.metric.map(|m| heat(&th, agg_value(d, m), 100.0));
            let back = match fill {
                Some(f) if sort.0 != n => if hov { f.lerp(th.text, 0.06) } else { f },
                _ if hov || sort.0 == n => if th.dark { th.heat1.lerp(th.bg, 0.45).lerp(fill.unwrap_or(th.bg), 0.5) } else { th.hover },
                _ => th.bg,
            };
            g.fill(cell, back);
            let dim = th.dim.readable_on(back, th.text);
            let inner = cell.inset(g.px(8.0));
            if let Some(m) = c.metric {
                let val = agg_text(d, m);
                if page == Page::Processes {
                    let top = R::new(inner.l, cell.t + g.px(8.0), inner.r, cell.t + g.px(32.0));
                    g.text_right(top, &val, Font::Big, th.text);
                    g.text_right(R::new(inner.l, cell.t + g.px(32.0), inner.r, cell.b - g.px(4.0)), c.title, Font::Small, dim);
                } else {
                    g.text_right(inner, c.title, Font::Semibold, th.text);
                }
            } else if c.align == Align::Right {
                g.text_right(R::new(inner.l, cell.t, inner.r, cell.b - if page == Page::Processes { g.px(4.0) } else { 0 }), c.title, if page == Page::Processes { Font::Small } else { Font::Semibold }, if page == Page::Processes { dim } else { th.text });
            } else {
                let lr = R::new(inner.l + if i == 0 { g.px(12.0) } else { 0 }, if page == Page::Processes { cell.b - g.px(28.0) } else { cell.t }, inner.r, cell.b - if page == Page::Processes { g.px(2.0) } else { 0 });
                g.text(lr, c.title, if page == Page::Processes { Font::Small } else { Font::Semibold }, if page == Page::Processes { dim } else { th.text });
            }
            if sort.0 == n {
                let ch = if sort.1 { '\u{E70D}' } else { '\u{E70E}' }; // стрелка вниз/вверх
                let ar = R::new(cell.l + (cell.w() - g.px(16.0)) / 2, cell.t + g.px(0.0), cell.l + (cell.w() + g.px(16.0)) / 2, cell.t + g.px(12.0));
                if c.metric.is_some() {
                    g.glyph(ar, ch, th.text, true);
                } else {
                    g.glyph(R::new(cell.r - g.px(24.0), cell.t, cell.r - g.px(4.0), cell.t + g.px(14.0)), ch, dim, true);
                }
            }
            if i > 0 {
                g.vline(cell.l, lay.header.t, lay.header.b, th.border);
            }
        }
        g.hline(lay.header.l, lay.header.r, lay.header.b - 1, th.border);
    }

    /// Windows 11's: the sum in 16 px over the name in 12 px, on the ground of the page.
    fn fluent_head(&self, g: &G, d: &Data, cell: R, c: &Col, (page, i, hov, sorted): (Page, usize, bool, Option<bool>)) {
        let th = g.th;
        let held = hov && winrust_common::style::winui::held(true);
        g.fill(cell, if held { th.hover.lerp(th.bg, 0.4) } else if hov { th.hover } else { th.bg });
        let tall = page == Page::Processes;
        let (l, r) = (cell.l + g.px(if i == 0 { 16.0 } else { 7.0 }), cell.r - g.px(7.0));
        let name = if tall { R::new(l, cell.t + g.px(31.0), r, cell.t + g.px(49.0)) } else { R::new(l, cell.t, r, cell.b) };
        if let Some(m) = c.metric.filter(|_| tall) {
            g.text_right(R::new(l, cell.t + g.px(6.0), r, cell.t + g.px(30.0)), &agg_text(d, m), Font::Big, th.text);
        }
        let ink = if tall { th.dim } else { th.text };
        if c.align == Align::Right { g.text_right(name, c.title, Font::Small, ink) } else { g.text(name, c.title, Font::Small, ink) }
        if let Some(down) = sorted {
            let x = if c.metric.is_some() && tall { cell.l + g.px(15.0) } else { (cell.l + cell.r) / 2 };
            let y = cell.t + g.px(if tall { 11.0 } else { 6.0 });
            let half = g.px(7.0);
            g.text_center(R::new(x - half, y - half, x + half, y + half), if down { "\u{E70D}" } else { "\u{E70E}" }, Font::Caption, th.text);
        }
        if i > 0 {
            g.vline(cell.l, cell.t, cell.b, th.border);
        }
    }
}
