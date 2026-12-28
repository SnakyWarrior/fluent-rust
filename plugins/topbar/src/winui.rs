//! WinUI 3's controls as the panels and the bar settings of the Windows 11 styles draw them.
use super::*;
use crate::snapview::inset;
use winrust_common::style::{FAST, FASTER, NORMAL, faces, fast_out_slow_in, winui};

/// WinUI's ToggleSwitch, 40 x 20 at the right end of `rc`; its states slide.
pub(crate) unsafe fn switch(dc: HDC, rc: RECT, ground: u32, key: i32, on: bool, over: bool) {
    HV.with_borrow_mut(|m| _ = m.entry(key).or_insert((on as u8 as f32, now_ms()))); // one just come into view does not slide
    let at = fast_out_slow_in(slew(key, on, FAST, FAST));
    let near = fast_out_slow_in(slew(key + 10, over, FASTER, FASTER));
    let down = fast_out_slow_in(slew(key + 20, material::held(over), FASTER, FASTER));
    let s = faces::switch(rc, scf(1.0), (ground, pal().text, pal().accent), at, faces::Touch { near, down });
    let (t, (knob, ink)) = (s.track, s.knob);
    fill(dc, t, s.rim, t.bottom - t.top);
    fill(dc, inset(t, 1), s.fill, t.bottom - t.top - 2);
    fill(dc, knob, ink, knob.bottom - knob.top);
}

/// WinUI's RadioButton, 20 px round and centred on (`x`, `y`): on the accent, its dot grows under the pointer and shrinks while held.
pub(crate) unsafe fn radio(dc: HDC, (x, y): (i32, i32), ground: u32, on: bool, over: bool) {
    let disc = |r: i32, c: u32| fill(dc, RECT { left: x - r, top: y - r, right: x + r, bottom: y + r }, c, 2 * r);
    let held = material::held(over);
    if on {
        disc(sc(10), mix(pal().accent, ground, if held { 0.2 } else if over { 0.1 } else { 0.0 }));
        return disc(scf(if held { 5.0 } else if over { 7.0 } else { 6.0 }).round() as i32, on_accent());
    }
    disc(sc(10), mix(ground, pal().text, 0.55));
    disc(sc(10) - 1, i18n::style::control_fill(ground, style().light(), over, held));
}

pub(crate) fn scf(v: f32) -> f32 { sc(1000) as f32 * v / 1000.0 }

/// A button of a choice in the bar settings, on the accent while it is the one chosen.
pub(crate) unsafe fn button(dc: HDC, r: RECT, ground: u32, on: bool, over: bool) {
    let state = winui::Button { accent: on, over: over as u8 as f32, held: material::held(over), off: false };
    let (c, _) = winui::button_colors(ground, pal().text, pal().accent, state);
    fill(dc, r, winui::button_edge(c, pal().text, on), sc(8));
    fill(dc, inset(r, 1), c, sc(8) - 2);
}

/// The accent mark at the left end of the chosen row, shorter while it is held.
pub(crate) unsafe fn mark(dc: HDC, row: RECT, held: bool) {
    let m = faces::mark(row, scf(1.0), held);
    fill(dc, m, pal().accent, m.right - m.left);
}

/// WinUI's Slider along `(l, r)` with its knob at `x`; its dot slides between the states.
pub(crate) unsafe fn slider(dc: HDC, span: (i32, i32), mid: i32, x: i32, key: i32, over: bool) {
    let near = fast_out_slow_in(slew(key, over, FAST, FAST));
    let down = fast_out_slow_in(slew(key + 100_000, material::held(over), NORMAL, FAST));
    for (r, c) in faces::slider(span, mid, x, scf(1.0), (pal().bg, pal().text, pal().accent), faces::Touch { near, down }) { fill(dc, r, c, r.bottom - r.top); }
}
