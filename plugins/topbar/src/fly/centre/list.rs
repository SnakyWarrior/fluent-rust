//! What stands in the notification centre and where: the rows, their way to their places, the scroll and the card that is dragged.
use super::*;
use winrust_common::dwrite::measure_text;

const WRAP: u32 = DT_WORDBREAK | DT_NOPREFIX;
/// Measures of Rusty Windows' (MIT, docs/licenses/rusty-windows.txt). Between the rows, beside them, and beside the words in a card.
const AIR: i32 = 7;
const SIDE: i32 = 5;
pub(super) const PAD: i32 = 12;
/// Over the title of a card, where the time and the buttons are, and under its text.
pub(super) const TOP: i32 = 40;
const UNDER: i32 = 16;
/// An app's row.
pub(super) const APP: i32 = 37;
/// Under a closed pile: the button that says how many more there are.
pub(super) const FOOT: i32 = 36;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(super) enum Key { App(String), Pile(String, String), Note(u32) }

impl Key {
    /// Whether the notification goes away with this row.
    pub(super) fn has(&self, n: &Note) -> bool {
        match self {
            Key::App(a) => a == whose(n),
            Key::Pile(a, t) => a == whose(n) && t == n.title.trim(),
            Key::Note(id) => *id == n.id,
        }
    }
}

/// The app a notification came from: what tells it from the others.
pub(super) fn whose(n: &Note) -> &str { if n.aumid.is_empty() { &n.app } else { &n.aumid } }

pub(super) struct Row {
    pub(super) key: Key,
    pub(super) note: usize,
    pub(super) goal: i32,
    pub(super) y: f32,
    pub(super) come: f32, // how far to the right it still is: a new one slides in
    pub(super) h: i32,
    pub(super) title: (String, i32), // its words, and how high they are
    pub(super) text: (String, i32),
    pub(super) more: bool, // there is more to read than shows
    pub(super) open: bool,
    pub(super) many: usize, // the notifications of a pile
}

/// The row on its way to the right or back: how far it is, and whether it goes away.
pub(super) struct Slide { pub(super) key: Key, pub(super) x: f32, pub(super) held: bool, pub(super) goes: bool }

#[derive(Default)]
pub(super) struct List {
    pub(super) notes: Option<Vec<Note>>,
    pub(super) rows: Vec<Row>,
    pub(super) open: std::collections::HashSet<Key>,
    pub(super) slide: Option<Slide>,
    pub(super) scroll: f32,
    pub(super) goal: f32,
    pub(super) high: i32, // of the part that shows
    pub(super) total: i32,
    wide: i32,
}

/// The notifications under their apps, the app with the newest first. Those with the same title are one pile where the newest of
/// them stands; an open pile has them all after it.
fn grouped(notes: &[Note], open: &std::collections::HashSet<Key>) -> Vec<(Key, usize)> {
    let mut apps: Vec<&str> = vec![];
    for n in notes { if !apps.contains(&whose(n)) { apps.push(whose(n)); } }
    apps.into_iter().flat_map(|a| {
        let own: Vec<usize> = (0..notes.len()).filter(|&i| whose(&notes[i]) == a).collect();
        let mut rows = vec![(Key::App(a.into()), own[0])];
        for &i in &own {
            let pile = Key::Pile(a.into(), notes[i].title.trim().into());
            let same: Vec<usize> = own.iter().copied().filter(|&k| pile.has(&notes[k])).collect();
            if same.len() < 2 || notes[i].title.trim().is_empty() {
                rows.push((Key::Note(notes[i].id), i));
            } else if same[0] == i {
                let opened = open.contains(&pile);
                rows.push((pile, i));
                if opened { rows.extend(same.into_iter().map(|k| (Key::Note(notes[k].id), k))); }
            }
        }
        rows
    }).collect()
}

/// `v` on its way to `to`: most of it in the first tenth of a second.
pub(in crate::fly) fn near(v: f32, to: f32, dt: f32) -> f32 {
    let next = if winrust_common::motion::enabled() { v + (to - v) * (1.0 - (-dt / 45.0).exp()) } else { to };
    if (next - to).abs() < 0.5 { to } else { next }
}

impl List {
    /// Takes new notifications; the answer is how high they all are.
    pub(super) unsafe fn set(&mut self, c: &mut Surface, notes: Option<Vec<Note>>, wide: i32) -> i32 {
        let was: std::collections::HashMap<Key, (f32, f32)> = self.rows.drain(..).map(|r| (r.key, (r.y, r.come))).collect();
        let fresh = self.notes.is_none();
        self.wide = wide;
        let mut y = 0;
        let mut pile: Option<(Key, f32)> = None; // the last one, and where it is now
        for (key, note) in grouped(notes.as_deref().unwrap_or_default(), &self.open) {
            let n = &notes.as_ref().unwrap()[note];
            let mut row = Row { note, goal: y, y: 0.0, come: 0.0, h: sc(APP), title: Default::default(), text: Default::default(), more: false, open: self.open.contains(&key), many: 0, key };
            let inner = pile.as_ref().is_some_and(|p| matches!(row.key, Key::Note(_)) && p.0.has(n)); // its title is on the pile
            if !matches!(row.key, Key::App(_)) {
                let open = row.open && matches!(row.key, Key::Note(_));
                let room = wide - 2 * sc(SIDE) - 2 * sc(PAD);
                let mut part = |s: &str, weight: i32, lines: i32, room: i32| {
                    let old = SelectObject(c.dc, c.font(ui_face(), sc(14), weight));
                    let line = measure_text(c.dc, "Ag", 0, 0).1;
                    let shown = if open { s.to_string() } else { crate::popups::cut(s, |s| measure_text(c.dc, s, room, WRAP).1 <= line * lines + 2) };
                    let h = if shown.is_empty() { 0 } else { measure_text(c.dc, &shown, room, WRAP).1 };
                    SelectObject(c.dc, old);
                    (shown, h)
                };
                let (first, rest) = if inner { ("", n.text.as_str()) } else if n.title.is_empty() { (n.text.as_str(), "") } else { (n.title.as_str(), n.text.as_str()) };
                row.title = part(first, 400, 1, room);
                row.text = part(rest, 400, 4, room);
                row.more = open || row.title.0 != first || row.text.0 != rest;
                if matches!(row.key, Key::Pile(..)) {
                    row.many = notes.iter().flatten().filter(|n| row.key.has(n)).count();
                    if row.open { row.text = Default::default(); }
                }
                row.h = sc(TOP + UNDER) + (row.title.1 + row.text.1).max(sc(19));
                if row.many > 0 && !row.open { row.h += sc(FOOT); }
            }
            // a new one slides in from the right, a pile that got one only a little, and the others move over for it
            let new = self.notes.as_ref().is_some_and(|old| !old.iter().any(|o| o.id == n.id)) && winrust_common::motion::enabled();
            row.come = match (&row.key, was.get(&row.key)) {
                (Key::Pile(..), _) if new => sc(48) as f32,
                (_, Some(at)) => at.1,
                _ if new => wide as f32,
                _ => 0.0,
            };
            // those of a pile that opens come from under it
            row.y = was.get(&row.key).map(|at| at.0).unwrap_or(match &pile { Some(p) if inner && !new && was.contains_key(&p.0) => p.1, _ => y as f32 });
            if matches!(row.key, Key::Pile(..)) { pile = Some((row.key.clone(), row.y)); }
            y += row.h + sc(AIR);
            self.rows.push(row);
        }
        self.notes = notes;
        self.total = y;
        if self.slide.as_ref().is_some_and(|s| !self.rows.iter().any(|r| r.key == s.key)) { self.slide = None; }
        if fresh { for r in &mut self.rows { r.y = r.goal as f32; } }
        self.scroll_to(self.goal);
        y
    }

    pub(super) fn furthest(&self) -> f32 { (self.total - self.high).max(0) as f32 }
    pub(super) fn scroll_to(&mut self, y: f32) { self.goal = y.clamp(0.0, self.furthest()); }

    /// How far to the right a row is now: the notifications go with their app.
    pub(super) fn aside(&self, r: &Row) -> f32 {
        let Some(s) = &self.slide else { return r.come };
        // the row of an app goes only by itself, that of a pile with its app too
        let with = !matches!(r.key, Key::App(_)) && (!matches!(s.key, Key::Note(_)) || !matches!(r.key, Key::Pile(..)));
        if s.key == r.key || with && self.notes.as_ref().is_some_and(|n| s.key.has(&n[r.note])) { s.x } else { r.come }
    }

    /// The card of a row in the window, before it is dragged.
    pub(super) fn card(&self, r: &Row) -> RECT {
        let top = sc(head()) + (r.y - self.scroll).round() as i32;
        RECT { left: sc(SIDE), top, right: self.wide - sc(SIDE), bottom: top + r.h }
    }

    /// The thumb at the right edge, if there is more than shows.
    pub(super) fn thumb(&self) -> Option<RECT> {
        if self.furthest() <= 0.0 || self.high <= 0 { return None; } // no room yet: the window is still growing
        let long = (self.high * self.high / self.total).max(sc(24));
        let top = sc(head()) + (self.scroll / self.furthest() * (self.high - long) as f32) as i32;
        Some(RECT { left: self.wide - sc(9), top, right: self.wide - sc(3), bottom: top + long })
    }

    /// One frame of `dt` ms: whether something still moves, and what has gone out of the window.
    pub(super) fn step(&mut self, dt: f32) -> (bool, Option<Key>) {
        let mut moves = self.scroll != self.goal;
        self.scroll = near(self.scroll, self.goal, dt);
        for r in &mut self.rows {
            moves |= r.y != r.goal as f32;
            r.y = near(r.y, r.goal as f32, dt);
            moves |= r.come != 0.0;
            r.come = near(r.come, 0.0, dt * 0.6);
        }
        let mut sent = None;
        if let Some(s) = self.slide.as_mut().filter(|s| !s.held) {
            moves = true;
            let far = self.wide as f32;
            s.x = near(s.x, if s.goes { far } else { 0.0 }, dt);
            if s.goes && s.x >= far * 0.96 { sent = Some(s.key.clone()); s.x = far; s.held = true; } else if !s.goes && s.x == 0.0 { self.slide = None; }
        }
        (moves, sent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(id: u32, app: &str) -> Note { Note { id, app: app.into(), title: "t".into(), ..Default::default() } }

    #[test]
    fn notifications_stand_under_their_app_the_newest_first() {
        let v = [note(9, "Mail"), note(8, "Chat"), note(7, "Mail")];
        let v = v.map(|n| Note { title: n.id.to_string(), ..n });
        let keys: Vec<Key> = grouped(&v, &Default::default()).into_iter().map(|k| k.0).collect();
        assert_eq!(keys, [Key::App("Mail".into()), Key::Note(9), Key::Note(7), Key::App("Chat".into()), Key::Note(8)]);
        assert!(grouped(&[], &Default::default()).is_empty());
    }

    #[test]
    fn one_title_is_one_pile_that_opens() {
        let v = [note(9, "Chrome"), Note { title: "Other".into(), ..note(8, "Chrome") }, note(7, "Chrome"), note(6, "Mail")];
        let pile = Key::Pile("Chrome".into(), "t".into());
        let (app, mail) = (Key::App("Chrome".into()), [Key::App("Mail".into()), Key::Note(6)]);
        let keys = |open: &std::collections::HashSet<Key>| grouped(&v, open).into_iter().map(|k| k.0).collect::<Vec<_>>();
        assert_eq!(keys(&Default::default()), [vec![app.clone(), pile.clone(), Key::Note(8)], mail.to_vec()].concat());
        assert_eq!(keys(&[pile.clone()].into()), [vec![app, pile.clone(), Key::Note(9), Key::Note(7), Key::Note(8)], mail.to_vec()].concat());
        assert!(pile.has(&v[0]) && pile.has(&v[2]) && !pile.has(&v[1]) && !pile.has(&v[3]), "an app's title is its own");
        let untitled = [1, 2].map(|i| Note { title: String::new(), ..note(i, "Mail") });
        assert_eq!(grouped(&untitled, &Default::default()).len(), 3, "without a title they stay apart");
    }

    #[test]
    fn what_comes_while_it_shows_slides_in_and_the_others_move_down() {
        unsafe {
            let mut c = Surface::default();
            let dc = GetDC(null_mut());
            c.resize(dc, 364, 1, false);
            ReleaseDC(null_mut(), dc);
            let titled = |id: u32| Note { title: id.to_string(), ..note(id, "Mail") };
            let mut l = List::default();
            l.set(&mut c, Some(vec![titled(1)]), 364);
            assert!(l.rows.iter().all(|r| r.come == 0.0), "what was there before stands still");
            l.set(&mut c, Some(vec![titled(2), titled(1)]), 364);
            let row = |l: &List, id: u32| l.rows.iter().position(|r| r.key == Key::Note(id)).unwrap();
            let (new, old) = (row(&l, 2), row(&l, 1));
            if winrust_common::motion::enabled() { assert_eq!((l.rows[new].come, l.rows[old].come), (364.0, 0.0)); }
            assert!(l.rows[old].y < l.rows[old].goal as f32);
            for _ in 0..200 { l.step(16.0); }
            assert!(l.rows.iter().all(|r| r.come == 0.0 && r.y == r.goal as f32) && !l.step(16.0).0);
        }
    }

    #[test]
    fn a_long_list_scrolls_and_a_card_let_go_past_the_edge_is_sent_away() {
        unsafe {
            let mut c = Surface::default();
            let dc = GetDC(null_mut());
            c.resize(dc, 330, 1, false);
            ReleaseDC(null_mut(), dc);
            let mut l = List { high: 200, ..Default::default() };
            let total = l.set(&mut c, Some((1..20).map(|i| Note { title: i.to_string(), ..note(i, "Mail") }).collect()), 330);
            assert!(total > 200 && l.thumb().is_some());
            l.scroll_to(1e6);
            assert_eq!(l.goal, (total - 200) as f32);
            l.scroll_to(-5.0);
            assert_eq!(l.goal, 0.0);
            l.slide = Some(Slide { key: Key::Note(3), x: 100.0, held: false, goes: true });
            let sent = (0..200).find_map(|_| l.step(16.0).1);
            assert_eq!(sent, Some(Key::Note(3)));
            l.slide = Some(Slide { key: Key::Note(4), x: 30.0, held: false, goes: false });
            for _ in 0..200 { assert_eq!(l.step(16.0).1, None); }
            assert!(l.slide.is_none(), "it went back to its place");
        }
    }
}
