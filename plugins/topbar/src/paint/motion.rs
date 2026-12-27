//! How the app buttons of the Windows 11 styles move, as Windows' taskbar does it: a new button grows into its place and
//! a closed one shrinks away, the icon hops as its window comes up and dips as it is put away, and the mark below grows
//! from nothing. Times and curves are WinUI's; the pure parts take the time as a number.

use super::*;
use i18n::style::{FAST, NORMAL, fast_out_slow_in};
use std::hash::{Hash, Hasher};

const HOP_MS: f32 = 450.0;
const HOP: f32 = 5.0; // logical px at the top

/// How a button is drawn this frame: the icon's size, how far it is lifted (logical px), how much there is of its mark, and
/// how far that has stretched to the length of the window in front.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look { pub(super) size: f32, pub(super) lift: f32, pub(super) mark: f32, pub(super) wide: f32 }

/// A value on its way between 0 and 1. One that turns round half way goes back from where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Turn { on: bool, from: f32, since: u64 }

impl Turn {
    fn at_rest(on: bool) -> Self { Self { on, from: on as u8 as f32, since: 0 } }

    fn at(&self, now: u64) -> f32 { self.from + (self.on as u8 as f32 - self.from) * fast_out_slow_in(part(now, self.since, NORMAL)) }

    fn to(&mut self, on: bool, now: u64) -> bool {
        if on == self.on { return false; }
        *self = Self { on, from: self.at(now), since: now };
        true
    }

    fn moving(&self, now: u64) -> bool { part(now, self.since, NORMAL) < 1.0 }
}

#[derive(Clone)]
struct App {
    id: u64,
    wins: Vec<isize>,
    away: bool,             // every window is minimized
    born: Option<u64>,      // None: it was there from the start
    hop: Option<(u64, f32)>, // since when, up (1) or down (-1)
    mark: Turn,             // whether it runs
    front: Turn,            // whether it has the window in front
    icon: HICON,
    at: (i32, i32, i32),    // the icon's middle and size when last drawn
}

thread_local! {
    static APPS: RefCell<Vec<App>> = const { RefCell::new(Vec::new()) };
    static GONE: RefCell<Vec<(App, u64)>> = const { RefCell::new(Vec::new()) }; // closed buttons that still shrink
    static LEAD: RefCell<Vec<(u8, f32)>> = const { RefCell::new(Vec::new()) };
}

fn part(now: u64, t0: u64, ms: f32) -> f32 { (now.saturating_sub(t0) as f32 / ms).min(1.0) }

/// The hop at `t` of its way: up to 1 in the first sixth, back through its place by a touch, and at rest.
fn hop(t: f32) -> f32 {
    if t >= 1.0 { return 0.0; }
    (std::f32::consts::TAU * t).sin() * (-3.5 * t).exp() / 0.485
}

impl App {
    fn look(&self, now: u64) -> Look {
        Look {
            size: self.born.map_or(1.0, |t| fast_out_slow_in(part(now, t, NORMAL))),
            lift: self.hop.map_or(0.0, |(t, way)| way * HOP * hop(part(now, t, HOP_MS))),
            mark: self.mark.at(now),
            wide: self.front.at(now),
        }
    }

    fn moving(&self, now: u64) -> bool {
        self.born.is_some_and(|t| part(now, t, NORMAL) < 1.0) || self.hop.is_some_and(|(t, _)| part(now, t, HOP_MS) < 1.0) || self.mark.moving(now) || self.front.moving(now)
    }

    /// Takes over what the button is now; a change starts its movement.
    fn see(&mut self, id: u64, wins: &[HWND], away: bool, front: bool, now: u64) {
        let runs = !wins.is_empty();
        if runs && self.mark.on && away != self.away { self.hop = Some((now, if away { -1.0 } else { 1.0 })); }
        if self.mark.to(runs, now) && runs { self.hop = Some((now, 1.0)); }
        self.front.to(front, now);
        (self.id, self.away) = (id, away);
        if self.wins.len() != wins.len() || self.wins.iter().zip(wins).any(|(&a, &b)| a != b as isize) { self.wins = wins.iter().map(|&w| w as isize).collect(); }
    }
}

/// Who the button is: its pin, or its first window.
fn id_of(b: &Btn, pins: &[Pin]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    match b.pin.and_then(|p| pins.get(p)) { Some(p) => p.lnk.hash(&mut h), None => b.wins.first().map(|&w| w as isize).hash(&mut h) }
    h.finish()
}

/// The looks of the row's buttons this frame (Start, the first, stands still), `fg` in front. Asks for more frames while
/// anything moves. None in the other styles and with Windows' animation effects off.
pub(super) unsafe fn looks(btns: &[Btn], pins: &[Pin], fg: HWND, now: u64) -> Option<Vec<Look>> {
    if !fluent() || !winrust_common::motion::enabled() { forget(); return None; }
    let first = APPS.with_borrow(Vec::is_empty);
    let mut old = APPS.take();
    let mut out = Vec::with_capacity(btns.len());
    let mut apps = Vec::with_capacity(btns.len());
    for (i, b) in btns.iter().enumerate() {
        if i == 0 { out.push(Look { size: 1.0, lift: 0.0, mark: 1.0, wide: 0.0 }); continue; }
        let (id, front, runs) = (id_of(b, pins), b.wins.contains(&fg), !b.wins.is_empty());
        let away = runs && b.wins.iter().all(|&w| unsafe { IsIconic(w) } != 0);
        // the same button also after it was pinned or its first window closed
        let known = old.iter().position(|a| a.id == id).or_else(|| old.iter().position(|a| a.wins.iter().any(|w| b.wins.contains(&(*w as HWND)))));
        let app = match known {
            Some(k) => { let mut a = old.swap_remove(k); a.see(id, &b.wins, away, front, now); a }
            None => {
                let turn = |on: bool| if first { Turn::at_rest(on) } else { Turn { on, from: 0.0, since: now } };
                App { id, wins: b.wins.iter().map(|&w| w as isize).collect(), away, born: (!first).then_some(now), hop: None, mark: turn(runs), front: turn(front), icon: null_mut(), at: (0, 0, 0) }
            }
        };
        if app.moving(now) { BUSY.set(true); }
        out.push(app.look(now));
        apps.push(app);
    }
    APPS.set(apps);
    GONE.with_borrow_mut(|g| g.extend(old.into_iter().filter(|a| a.at.2 > 0).map(|a| (a, now))));
    Some(out)
}

/// Notes what button `i` drew, for when it is closed.
pub(super) fn drew(i: usize, icon: HICON, at: (i32, i32, i32)) {
    APPS.with_borrow_mut(|v| if let Some(a) = i.checked_sub(1).and_then(|k| v.get_mut(k)) { (a.icon, a.at) = (icon, at); });
}

/// The buttons that were closed, shrinking where they stood.
pub(super) unsafe fn leaving(dc: HDC, now: u64) {
    GONE.with_borrow_mut(|v| {
        v.retain(|(_, t)| part(now, *t, FAST) < 1.0);
        for (a, t) in v.iter() {
            BUSY.set(true);
            let size = (a.at.2 as f32 * (1.0 - fast_out_slow_in(part(now, *t, FAST)))) as i32;
            if size > 1 && !a.icon.is_null() { unsafe { icon_contrast::draw(dc, a.at.0 - size / 2, a.at.1 - size / 2, a.icon, size); } }
        }
    });
}

fn forget() { APPS.with_borrow_mut(Vec::clear); GONE.with_borrow_mut(Vec::clear); }

/// Where Start (`who` 1) and the buttons beside it (0) are drawn on their way to `to`: the row moves as one.
pub(super) fn lead(who: u8, to: i32) -> i32 {
    LEAD.with_borrow_mut(|v| {
        if !fluent() || !winrust_common::motion::enabled() { v.clear(); return to; }
        let Some(e) = v.iter_mut().find(|e| e.0 == who) else { v.push((who, to as f32)); return to };
        if glide_to(&mut e.1, to) { BUSY.set(true); }
        e.1.round() as i32
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(wins: &[isize]) -> App {
        App { id: 1, wins: wins.to_vec(), away: false, born: None, hop: None, mark: Turn::at_rest(!wins.is_empty()), front: Turn::at_rest(false), icon: null_mut(), at: (0, 0, 0) }
    }

    #[test]
    fn a_hop_starts_and_ends_at_rest_and_swings_back_a_little() {
        assert_eq!((hop(0.0), hop(1.0)), (0.0, 0.0));
        let all: Vec<f32> = (0..=100).map(|i| hop(i as f32 / 100.0)).collect();
        let (top, low) = (all.iter().copied().fold(0.0, f32::max), all.iter().copied().fold(0.0, f32::min));
        assert!((0.97..1.03).contains(&top), "{top}");
        assert!((-0.25..-0.05).contains(&low), "{low}");
    }

    #[test]
    fn a_window_put_away_dips_the_icon_and_one_brought_back_lifts_it() {
        let w = 7 as HWND;
        let mut a = app(&[7]);
        a.see(1, &[w], true, false, 10_000);
        assert!(a.look(10_075).lift < -4.0);
        a.see(1, &[w], true, false, 10_200); // still away: the dip goes on, it does not begin again
        assert_eq!(a.hop, Some((10_000, -1.0)));
        assert!(!a.moving(10_500));
        a.see(1, &[w], false, false, 11_000);
        assert!(a.look(11_075).lift > 4.0);
        assert_eq!(a.look(12_000), Look { size: 1.0, lift: 0.0, mark: 1.0, wide: 0.0 });
    }

    #[test]
    fn the_mark_grows_as_a_pinned_app_starts_and_goes_as_it_ends() {
        let mut a = app(&[]);
        assert_eq!(a.look(9_000).mark, 0.0);
        a.see(1, &[7 as HWND], false, true, 10_000);
        assert_eq!(a.look(10_000).mark, 0.0);
        assert!((0.3..1.0).contains(&a.look(10_060).mark));
        assert_eq!(a.look(10_250).mark, 1.0);
        a.see(1, &[], false, false, 11_000);
        assert_eq!((a.look(11_000).mark, a.look(11_250).mark), (1.0, 0.0));
        assert_eq!((a.look(11_000).wide, a.look(11_250).wide), (1.0, 0.0));
        assert_eq!(a.hop, Some((10_000, 1.0)), "closing it does not make the icon hop");
    }

    #[test]
    fn a_turn_that_changes_its_mind_goes_back_from_where_it_is() {
        let mut t = Turn::at_rest(false);
        assert!(t.to(true, 10_000) && !t.to(true, 10_050));
        let half = t.at(10_050);
        t.to(false, 10_050);
        assert!((t.at(10_050) - half).abs() < 0.001 && t.at(10_300) == 0.0 && !t.moving(10_300));
    }
}
