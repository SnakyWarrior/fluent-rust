//! The places of a snap: Windows 11's layouts, their picture in the picker, and which places are left beside one taken.
//! The layouts, the picker's measures and the idea of offering the places left one after another come from Rusty Windows
//! (https://github.com/shawshanker18/rusty-windows), MIT licence, Copyright (c) 2026 shawshanker18 and the Rusty Windows
//! contributors; its licence is in `docs/licenses/rusty-windows.txt`.

/// Left, top, width, height as parts of the work area.
pub(super) type Zone = (f32, f32, f32, f32);

const T: f32 = 1.0 / 3.0;
const LEFT: Zone = (0.0, 0.0, 0.5, 1.0);
const RIGHT: Zone = (0.5, 0.0, 0.5, 1.0);
const QUARTERS: [Zone; 4] = [(0.0, 0.0, 0.5, 0.5), (0.5, 0.0, 0.5, 0.5), (0.0, 0.5, 0.5, 0.5), (0.5, 0.5, 0.5, 0.5)];
const STACK: [Zone; 2] = [(0.0, 0.0, 1.0, 0.5), (0.0, 0.5, 1.0, 0.5)];

/// Windows 11's six layouts of a wide screen.
pub(super) const LAYOUTS: [&[Zone]; 6] = [
    &[LEFT, RIGHT],
    &[(0.0, 0.0, 2.0 * T, 1.0), (2.0 * T, 0.0, T, 1.0)],
    &[(0.0, 0.0, T, 1.0), (T, 0.0, T, 1.0), (2.0 * T, 0.0, T, 1.0)],
    &[LEFT, QUARTERS[1], QUARTERS[3]],
    &QUARTERS,
    &[(0.0, 0.0, 0.25, 1.0), (0.25, 0.0, 0.5, 1.0), (0.75, 0.0, 0.25, 1.0)],
];

const PAD: f32 = 14.0;
const TILE: (f32, f32) = (98.0, 64.0);
const GAP: f32 = 12.0;
pub(super) const SIZE: (f32, f32) = (PAD * 2.0 + TILE.0 * 3.0 + GAP * 2.0, PAD * 2.0 + TILE.1 * 2.0 + GAP);

/// The place in pixels; neighbours share their edge.
pub(super) fn pixels([l, t, r, b]: [i32; 4], z: Zone) -> [i32; 4] {
    let (w, h) = ((r - l) as f32, (b - t) as f32);
    let at = |from: i32, part: f32, whole: f32| from + (part * whole).round() as i32;
    [at(l, z.0, w), at(t, z.1, h), at(l, z.0 + z.2, w), at(t, z.1 + z.3, h)]
}

/// The layout `i` in the picker at 100 %.
pub(super) fn tile(i: usize) -> [f32; 4] {
    let (x, y) = (PAD + (i % 3) as f32 * (TILE.0 + GAP), PAD + (i / 3) as f32 * (TILE.1 + GAP));
    [x, y, x + TILE.0, y + TILE.1]
}

/// A place of it: 3 px between two, none at the outside.
pub(super) fn part(i: usize, z: Zone) -> [f32; 4] {
    let [x, y, ..] = tile(i);
    let g = |v: f32| if v > 0.01 && v < 0.99 { 1.5 } else { 0.0 };
    let (r, b) = (z.0 + z.2, z.1 + z.3);
    [x + z.0 * TILE.0 + g(z.0), y + z.1 * TILE.1 + g(z.1), x + r * TILE.0 - g(r), y + b * TILE.1 - g(b)]
}

/// The layout and the place under a point of the picker.
pub(super) fn hit(x: f32, y: f32) -> Option<(usize, usize)> {
    LAYOUTS.iter().enumerate().find_map(|(i, zones)| {
        let k = zones.iter().position(|&z| { let r = part(i, z); x >= r[0] && x < r[2] && y >= r[1] && y < r[3] })?;
        Some((i, k))
    })
}

/// The next place for an arrow key, over all layouts in a row: the one whose middle is nearest that way.
pub(super) fn toward(from: (usize, usize), (dx, dy): (f32, f32)) -> (usize, usize) {
    let mid = |(i, k): (usize, usize)| { let r = part(i, LAYOUTS[i][k]); ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0) };
    let (x, y) = mid(from);
    let all = LAYOUTS.iter().enumerate().flat_map(|(i, zones)| (0..zones.len()).map(move |k| (i, k)));
    let far = |to| {
        let (a, b) = mid(to);
        let (along, across) = ((a - x) * dx + (b - y) * dy, (a - x) * dy + (b - y) * dx);
        (along > 1.0).then_some(along + 3.0 * across.abs())
    };
    all.filter_map(|to| far(to).map(|d| (d, to))).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(from, |v| v.1)
}

/// How near two edges are the same edge: apps round their size, the invisible borders differ.
fn same(a: [i32; 4], b: [i32; 4], work: [i32; 4]) -> bool {
    let tol = ((work[2] - work[0]).min(work[3] - work[1]) / 60).max(4);
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= tol)
}

/// Whether one of `frames` stands on the place `z`.
pub(super) fn filled(work: [i32; 4], z: Zone, frames: &[[i32; 4]]) -> bool {
    let r = pixels(work, z);
    frames.iter().any(|&f| same(r, f, work))
}

/// The places beside `taken`, for a window that went to a half or a quarter without a layout. A half that is already there
/// in two quarters is not offered again.
pub(super) fn beside(work: [i32; 4], taken: [i32; 4], frames: &[[i32; 4]]) -> Vec<Zone> {
    let on = |zones: &[Zone]| zones.iter().position(|&z| same(pixels(work, z), taken, work));
    let free = |zones: &[Zone], k: usize| -> Vec<Zone> {
        zones.iter().enumerate().filter(|&(i, &z)| i != k && !filled(work, z, frames)).map(|(_, &z)| z).collect()
    };
    for pair in [&[LEFT, RIGHT], &STACK] {
        if let Some(k) = on(pair) {
            let other = pair[1 - k];
            let inside: Vec<Zone> = QUARTERS.into_iter().filter(|q| q.0 >= other.0 && q.1 >= other.1 && q.0 < other.0 + other.2 && q.1 < other.1 + other.3).collect();
            return if inside.iter().any(|&q| filled(work, q, frames)) { free(&inside, usize::MAX) } else { free(pair, k) };
        }
    }
    let Some(k) = on(&QUARTERS) else { return Vec::new() };
    // a half beside it that one window fills leaves only the quarter over or under it
    let mut left = free(&QUARTERS, k);
    for half in [LEFT, RIGHT, STACK[0], STACK[1]] {
        if filled(work, half, frames) {
            left.retain(|q| !(q.0 >= half.0 && q.1 >= half.1 && q.0 < half.0 + half.2 && q.1 < half.1 + half.3));
        }
    }
    left
}

#[cfg(test)]
mod tests {
    use super::*;
    const WORK: [i32; 4] = [0, 0, 1920, 1032];

    #[test]
    fn every_layout_fills_the_screen() {
        for zones in LAYOUTS {
            let area: i32 = zones.iter().map(|&z| { let r = pixels(WORK, z); (r[2] - r[0]) * (r[3] - r[1]) }).sum();
            assert_eq!(area, 1920 * 1032);
        }
        assert_eq!(pixels([100, 50, 1100, 850], QUARTERS[3]), [600, 450, 1100, 850]);
    }

    #[test]
    fn the_picker_finds_the_place_under_the_pointer() {
        assert_eq!(hit(PAD + 10.0, PAD + 10.0), Some((0, 0)));
        assert_eq!(hit(PAD + TILE.0 - 10.0, PAD + 10.0), Some((0, 1)));
        assert_eq!(hit(PAD + 2.0 * (TILE.0 + GAP) + TILE.0 / 2.0, PAD + TILE.1 + GAP + 10.0), Some((5, 1)));
        assert_eq!(hit(2.0, 2.0), None);
    }

    #[test]
    fn arrows_walk_over_all_layouts() {
        assert_eq!(toward((0, 0), (1.0, 0.0)), (0, 1));
        assert_eq!(toward((0, 1), (1.0, 0.0)), (1, 0));
        assert_eq!(toward((0, 0), (-1.0, 0.0)), (0, 0)); // nothing further
        assert_eq!(toward((0, 0), (0.0, 1.0)).0, 3);
        assert_eq!(toward((4, 2), (0.0, -1.0)), (4, 0));
    }

    #[test]
    fn what_is_left_beside_a_snapped_window() {
        let px = |z| pixels(WORK, z);
        assert_eq!(beside(WORK, px(LEFT), &[]), [RIGHT]);
        assert_eq!(beside(WORK, px(LEFT), &[px(RIGHT)]), []); // the other half has its window
        assert_eq!(beside(WORK, px(LEFT), &[px(QUARTERS[1])]), [QUARTERS[3]]);
        assert_eq!(beside(WORK, px(STACK[1]), &[]), [STACK[0]]);
        assert_eq!(beside(WORK, px(QUARTERS[0]), &[]), QUARTERS[1..]);
        assert_eq!(beside(WORK, px(QUARTERS[1]), &[px(LEFT)]), [QUARTERS[3]]);
        assert_eq!(beside(WORK, [300, 200, 900, 700], &[]), []); // not snapped
        assert_eq!(beside(WORK, [3, 0, 957, 1030], &[]), [RIGHT]); // an app that rounds its size
    }
}
