//! Where the parts of WinUI 3's switch and slider stand and what colour they take, once for every painter: plain GDI
//! (`winui`), the bar's `fill` and the settings' GDI+ canvas only put the shapes down.
use super::{mix, winui::on_accent};
use windows_sys::Win32::Foundation::RECT;

/// The ground a control stands on, its text and the accent.
pub type Colors = (u32, u32, u32);

/// A pill: where, its colour. Its corners are half its height.
pub type Shape = (RECT, u32);

/// How far the pointer is on the control and how far it is held down, both 0..1.
#[derive(Clone, Copy, Default)]
pub struct Touch { pub near: f32, pub down: f32 }

impl Touch {
    /// Without a slide between the states.
    pub fn now(over: bool) -> Self { Self { near: over as u8 as f32, down: super::winui::held(over) as u8 as f32 } }
}

/// A ToggleSwitch: the track with its line of one pixel, then the knob.
pub struct Switch { pub track: RECT, pub rim: u32, pub fill: u32, pub knob: Shape }

/// WinUI's ToggleSwitch, 40 x 20 at the right end of `rc`, `at` 0 (off) .. 1 (on). The knob is 12, 14 under the pointer and
/// 17 wide while held, when it stretches towards the middle.
pub fn switch(rc: RECT, scale: f32, (ground, text, accent): Colors, at: f32, Touch { near, down }: Touch) -> Switch {
    let p = |v: f32| (v * scale).round() as i32;
    let mid = (rc.top + rc.bottom) / 2;
    let track = RECT { left: rc.right - p(40.0), top: mid - p(10.0), right: rc.right, bottom: mid + p(10.0) };
    let (h, wide, edge) = (p(12.0 + 2.0 * near), p(12.0 + 2.0 * near + 3.0 * down), p(4.0 - near));
    let (from, to) = (track.left + edge, track.right - edge - wide);
    let x = from + ((to - from) as f32 * at).round() as i32;
    Switch {
        track,
        rim: mix(mix(ground, text, 0.55), accent, at),
        fill: mix(mix(ground, text, 0.05 * near), mix(accent, ground, 0.1 * near + 0.1 * down), at),
        knob: (RECT { left: x, top: mid - h / 2, right: x + wide, bottom: mid - h / 2 + h }, mix(mix(ground, text, 0.77), on_accent(accent, ground), at)),
    }
}

/// WinUI's Slider from `l` to `r` with its knob at `x`, the shapes from the lowest up: the line, its accent part, then the disc
/// (its edge, its body, its dot). The dot is 0.86 of its size, whole and a sixth more under the pointer, 0.71 while held.
pub fn slider((l, r): (i32, i32), mid: i32, x: i32, scale: f32, (ground, text, accent): Colors, Touch { near, down }: Touch) -> [Shape; 5] {
    let p = |v: f32| (v * scale).round() as i32;
    let line = |right: i32, c: u32| (RECT { left: l, top: mid - p(2.0), right, bottom: mid + p(2.0) }, c);
    let disc = |d: i32, c: u32| (RECT { left: x - d, top: mid - d, right: x + d, bottom: mid + d }, c);
    [
        line(r, mix(ground, text, 0.55)),
        line(x.max(l + p(4.0)), accent),
        disc(p(10.0) + 1, mix(ground, 0, if light(ground) { 0.1 } else { 0.25 })),
        disc(p(10.0), if light(ground) { 0xFF_FFFF } else { 0x45_4545 }),
        disc(p(6.0 * (0.86 + 0.307 * near - 0.457 * down * near)), accent),
    ]
}

/// The accent mark at the left end of a chosen row: 3 x 16 in its middle, 10 high while the row is held.
pub fn mark(row: RECT, scale: f32, held: bool) -> RECT {
    let p = |v: f32| (v * scale).round() as i32;
    let (mid, half) = ((row.top + row.bottom) / 2, p(if held { 5.0 } else { 8.0 }));
    RECT { left: row.left, top: mid - half, right: row.left + p(3.0), bottom: mid + half }
}

fn light(ground: u32) -> bool { super::winui::on_color(ground) == 0 }

#[cfg(test)]
mod tests {
    use super::*;
    const DARK: Colors = (0x2B_2B2B, 0xFF_FFFF, 0xC3_78B5);

    fn wide(r: RECT) -> (i32, i32) { (r.right - r.left, r.bottom - r.top) }

    #[test]
    fn the_knob_grows_under_the_pointer_and_stays_in_the_track() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for at in [0.0, 0.5, 1.0] {
                for touch in [Touch::default(), Touch { near: 1.0, down: 0.0 }, Touch { near: 1.0, down: 1.0 }] {
                    let s = switch(RECT { left: 0, top: 0, right: 200, bottom: 60 }, scale, DARK, at, touch);
                    assert!(s.knob.0.left > s.track.left && s.knob.0.right < s.track.right, "{scale} {at}");
                }
            }
        }
        let knob = |near, down| wide(switch(RECT { left: 0, top: 0, right: 200, bottom: 60 }, 1.0, DARK, 1.0, Touch { near, down }).knob.0);
        assert_eq!([knob(0.0, 0.0), knob(1.0, 0.0), knob(1.0, 1.0)], [(12, 12), (14, 14), (17, 14)]);
    }

    #[test]
    fn the_mark_stands_in_the_middle_of_its_row() {
        let row = RECT { left: 4, top: 10, right: 200, bottom: 50 };
        let m = mark(row, 1.0, false);
        assert_eq!((m.left, m.top, m.right, m.bottom), (4, 22, 7, 38));
        assert!(wide(mark(row, 1.0, true)).1 < wide(m).1);
    }

    #[test]
    fn the_sliders_dot_answers_the_pointer() {
        let dot = |near, down| wide(slider((0, 100), 20, 50, 2.0, DARK, Touch { near, down })[4].0).0;
        assert!(dot(1.0, 0.0) > dot(0.0, 0.0) && dot(1.0, 1.0) < dot(0.0, 0.0));
    }
}
