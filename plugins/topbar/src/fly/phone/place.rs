//! Where the parts of the phone's panel stand.
use super::*;

impl Panel {
    /// Where everything stands: the phone with its signs above, the lists under them, the buttons at the foot.
    pub(super) unsafe fn place(&mut self, c: &mut Surface, w: i32, h: i32) {
        let (mut y, mut fixed) = (sc(24), None);
        let (left, right) = (sc(12), w - sc(12));
        let mut foot = right;
        let signs = self.items.iter().filter(|i| i.kind == Kind::Sign).count() as i32;
        let mut sign = (w - signs * sc(32) - (signs - 1).max(0) * sc(4)) / 2;
        self.foot = h - if self.items.iter().any(|i| i.kind == Kind::Foot) { sc(FOOT) } else { 0 };
        self.at.clear();
        let first = self.items.iter().position(|i| i.kind == Kind::Foot);
        for (n, i) in self.items.iter().enumerate() {
            if i.scrolls && fixed.is_none() { y += sc(8); fixed = Some(y); }
            let row = |y: i32, high: i32| RECT { left, top: y, right, bottom: y + high };
            let r = match i.kind {
                Kind::Phone => {
                    let (pw, ph) = i.pics.iter().fold((0, 0), |m, p| (m.0.max(sc(p.size.0)), m.1.max(sc(p.size.1))));
                    let r = RECT { left: (w - pw) / 2, top: y, right: (w + pw) / 2, bottom: y + ph };
                    y = r.bottom + sc(8);
                    r
                }
                Kind::Title | Kind::Heading => {
                    let old = SelectObject(c.dc, c.font(ui_face(), sc(14), 600));
                    let high = winrust_common::dwrite::measure_text(c.dc, &i.words[0], right - left - sc(24), DT_WORDBREAK | DT_NOPREFIX).1;
                    SelectObject(c.dc, old);
                    if i.kind == Kind::Heading { y += sc(12); }
                    let r = row(y, high + sc(8));
                    y = r.bottom;
                    r
                }
                Kind::Sign => {
                    let r = RECT { left: sign, top: y, right: sign + sc(32), bottom: y + sc(32) };
                    sign += sc(36);
                    if self.items.get(n + 1).is_none_or(|i| i.kind != Kind::Sign) { y = r.bottom + sc(4); }
                    r
                }
                Kind::Row => {
                    let r = row(y, sc(if i.words.len() > 1 { 52 } else { 36 }));
                    y = r.bottom + sc(4);
                    r
                }
                // the first one with its name at the left, the others as signs at the right
                Kind::Foot if Some(n) == first => {
                    let others = self.items.iter().filter(|i| i.kind == Kind::Foot).count() as i32 - 1;
                    RECT { left, top: self.foot + sc(12), right: right - others * sc(32), bottom: self.foot + sc(52) }
                }
                Kind::Foot => {
                    foot -= sc(32);
                    RECT { left: foot, top: self.foot + sc(16), right: foot + sc(32), bottom: self.foot + sc(48) }
                }
            };
            self.at.push(r);
        }
        self.top = fixed.unwrap_or(y).min(self.foot);
        self.total = if fixed.is_some() { y + sc(8) } else { self.top };
        self.scroll_to(self.goal);
    }

    pub(super) fn furthest(&self) -> f32 { (self.total - self.foot).max(0) as f32 }
    pub(super) fn scroll_to(&mut self, y: f32) { self.goal = y.clamp(0.0, self.furthest()); }

    /// The place of item `i` in the window now.
    pub(super) fn rect(&self, i: usize) -> RECT {
        let (r, up) = (self.at[i], if self.items[i].scrolls { self.scroll.round() as i32 } else { 0 });
        RECT { top: r.top - up, bottom: r.bottom - up, ..r }
    }

    pub(super) fn hit(&self, x: i32, y: i32) -> Option<usize> {
        (0..self.at.len()).find(|&i| {
            let (r, item) = (self.rect(i), &self.items[i]);
            !item.url.is_empty() && x >= r.left && x < r.right && y >= r.top && y < r.bottom && (!item.scrolls || y >= self.top && y < self.foot)
        })
    }
}
