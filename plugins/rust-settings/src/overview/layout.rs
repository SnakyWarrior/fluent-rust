//! Where the cards of Home and their parts are.

use super::*;

pub(super) struct Layout {
    pub(super) cards: Vec<RECT>,
    pub(super) parts: Vec<(Part, RECT)>,
    pub(super) height: i32,
}

const HEADER: i32 = 106; // of the first card: its title and the line under it
const LINE: i32 = 69;
const GUTTER: i32 = 11;

/// Places everything for a column `w` wide (logical px, from its top left corner): two columns of cards, one when narrow.
pub(super) fn layout(w: i32, tiles: usize) -> Layout {
    let two = w >= 640;
    let half = if two { (w - GUTTER) / 2 } else { w };
    let at = |x: i32, y: i32, w: i32, h: i32| RECT { left: x, top: y, right: x + w, bottom: y + h };
    let mut parts = vec![(Part::Rename, at(136, 46, 90, 20))];
    // the network and Windows Update: beside the PC's name, under it when there is no room
    let (y, top) = if two { (6, 100) } else { (84, 152) };
    let (net, wu) = if two { (at(w - 342, y, 146, 54), at(w - 190, y, 190, 54)) } else { (at(0, y, (w - 8) / 2, 54), at((w + 8) / 2, y, w - (w + 8) / 2, 54)) };
    parts.extend([(Part::Net, net), (Part::Update, wu)]);
    let often = at(0, top, half, HEADER + LINE * OFTEN.len() as i32);
    parts.extend((0..OFTEN.len()).map(|k| (Part::Often(k), at(0, top + HEADER + LINE * k as i32, half, LINE))));
    let (x, y) = if two { (w - half, top) } else { (0, often.bottom + GUTTER) };
    let (gap, tw) = (8, ((half - 48 - 16) / 3).min(112));
    let th = tw * 90 / 112;
    let lines = tiles.div_ceil(3) as i32;
    parts.extend((0..tiles).map(|k| (Part::Theme(k), at(x + 24 + (tw + gap) * (k as i32 % 3), y + 73 + (th + gap) * (k as i32 / 3), tw, th))));
    let y1 = y + 73 + (th + gap) * lines + if lines > 0 { 26 } else { 0 };
    parts.extend([(Part::Mode, at(x, y1, half, LINE + 1)), (Part::More, at(x, y1 + LINE + 1, half, LINE))]);
    let look = at(x, y, half, y1 + 2 * LINE + 1 - y);
    Layout { cards: vec![often, look], parts, height: often.bottom.max(look.bottom) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_never_overlap_and_stay_in_the_column_at_any_width() {
        for w in (330..=1000).step_by(10) {
            for tiles in [0, 2, 6] {
                let l = layout(w, tiles);
                for (i, (pt, r)) in l.parts.iter().enumerate() {
                    assert!(r.right > r.left && r.bottom > r.top && r.left >= 0 && r.right <= w && r.bottom <= l.height, "{pt:?} at {w}");
                    for (other, o) in &l.parts[i + 1..] {
                        assert!(o.left >= r.right || o.right <= r.left || o.top >= r.bottom || o.bottom <= r.top, "{pt:?} over {other:?} at {w}");
                    }
                    let inside = l.cards.iter().filter(|c| r.left >= c.left && r.right <= c.right && r.top >= c.top && r.bottom <= c.bottom).count();
                    assert_eq!(inside, !matches!(pt, Part::Rename | Part::Net | Part::Update) as usize, "{pt:?} at {w}");
                }
            }
        }
    }

    /// Measured on Windows 11's own window, 1200 px wide.
    #[test]
    fn the_cards_are_where_windows_has_them() {
        let l = layout(848, 6);
        assert_eq!((l.cards[0].right, l.cards[0].bottom - l.cards[0].top), (418, 313));
        assert_eq!((l.cards[1].left, l.cards[1].bottom - l.cards[1].top), (430, 434));
    }
}
