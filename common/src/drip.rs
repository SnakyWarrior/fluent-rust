//! WinUI's mark of the chosen page, which drips from the old one to the new: first its near end runs over to the new page and the mark is
//! stretched between them, then the rest follows and it settles. Times and curves are those of NavigationView
//! (microsoft/microsoft-ui-xaml, MIT: PlayIndicatorAnimations).
use crate::motion;
use std::time::Instant;

const MS: f32 = 600.0;
const TURN: f32 = 0.333; // from here the far end follows

/// A cubic Bézier from (0,0) to (1,1): the height at `x`.
fn curve((x1, y1, x2, y2): (f32, f32, f32, f32), x: f32) -> f32 {
    let at = |a: f32, b: f32, t: f32| 3.0 * a * t * (1.0 - t) * (1.0 - t) + 3.0 * b * t * t * (1.0 - t) + t * t * t;
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..20 {
        let mid = (lo + hi) / 2.0;
        if at(x1, x2, mid) < x { lo = mid } else { hi = mid }
    }
    at(y1, y2, (lo + hi) / 2.0)
}

/// Both ends of a mark `long` that goes from `from` to `to`, at `t` (0..1) of its way.
pub fn ends(t: f32, from: f32, to: f32, long: f32) -> (f32, f32) {
    let ahead = if t < TURN { curve((0.9, 0.1, 1.0, 0.2), t / TURN) } else { 1.0 };
    let behind = if t < TURN { 0.0 } else { curve((0.1, 0.9, 0.2, 1.0), ((t - TURN) / (1.0 - TURN)).min(1.0)) };
    let (a, b) = (from + (to - from) * ahead, from + (to - from) * behind);
    (a.min(b), a.max(b) + long)
}

/// The mark of one list.
#[derive(Default)]
pub struct Drip { seen: Option<(isize, f32)>, by: f32, since: Option<Instant> }

impl Drip {
    pub const fn new() -> Self { Self { seen: None, by: 0.0, since: None } }

    /// Where the mark of the page `key`, which stands at `pos`, is now: its ends, and whether it still moves. A list that only
    /// scrolled takes it along.
    pub fn at(&mut self, key: isize, pos: f32, long: f32) -> (f32, f32, bool) {
        if let Some((old, was)) = self.seen && old != key {
            (self.by, self.since) = (was - pos, motion::enabled().then(Instant::now));
        }
        self.seen = Some((key, pos));
        let t = self.since.map_or(1.0, |s| s.elapsed().as_secs_f32() * 1000.0 / MS);
        if t >= 1.0 {
            self.since = None;
            return (pos, pos + long, false);
        }
        let (a, b) = ends(t, pos + self.by, pos, long);
        (a, b, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stretches_towards_the_next_page_and_then_shrinks_onto_it() {
        let (a, b) = ends(0.0, 0.0, 40.0, 16.0);
        assert!(a == 0.0 && (b - 16.0).abs() < 0.01, "{a} {b}");
        let (a, b) = ends(0.3, 0.0, 40.0, 16.0);
        assert!(a == 0.0 && b > 16.0 && b < 56.0, "{a} {b}");
        let (a, b) = ends(0.34, 0.0, 40.0, 16.0);
        assert!(a < 8.0 && b == 56.0, "{a} {b}");
        let (a, b) = ends(1.0, 0.0, 40.0, 16.0);
        assert!((a - 40.0).abs() < 0.01 && b == 56.0);
        let (a, b) = ends(0.3, 40.0, 0.0, 16.0); // upwards: the upper end goes first
        assert!(a < 40.0 && b == 56.0);
    }

    #[test]
    fn a_first_page_and_a_scrolled_list_do_not_animate() {
        let mut d = Drip::new();
        assert_eq!(d.at(1, 10.0, 16.0), (10.0, 26.0, false));
        assert_eq!(d.at(1, 4.0, 16.0), (4.0, 20.0, false));
    }
}
