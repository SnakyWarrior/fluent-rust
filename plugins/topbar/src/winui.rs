//! WinUI 3's controls as the panels and the bar settings of the Windows 11 styles draw them.
use super::*;

/// WinUI's ToggleSwitch, 40 x 20 at the right end of `rc`: the knob is 12, 14 under the pointer, 17 wide while held.
pub(crate) unsafe fn switch(dc: HDC, rc: RECT, ground: u32, key: i32, on: bool, over: bool) {
    use winrust_common::style::{FAST, FASTER, fast_out_slow_in};
    let mid = (rc.top + rc.bottom) / 2;
    let track = RECT { left: rc.right - sc(40), top: mid - sc(10), right: rc.right, bottom: mid + sc(10) };
    HV.with_borrow_mut(|m| _ = m.entry(key).or_insert((on as u8 as f32, now_ms()))); // one just come into view does not slide
    let at = fast_out_slow_in(slew(key, on, FAST, FAST));
    let near = fast_out_slow_in(slew(key + 10, over, FASTER, FASTER));
    let down = fast_out_slow_in(slew(key + 20, material::held(over), FASTER, FASTER));
    let rim = mix(mix(ground, pal().text, 0.55), pal().accent, at);
    let rest = mix(ground, pal().text, 0.03 * near);
    let lit = mix(pal().accent, ground, 0.1 * near + 0.1 * down);
    fill(dc, track, rim, sc(20));
    fill(dc, RECT { left: track.left + 1, top: track.top + 1, right: track.right - 1, bottom: track.bottom - 1 }, mix(rest, lit, at), sc(20) - 2);
    let (h, wide) = (scf(12.0 + 2.0 * near), scf(12.0 + 2.0 * near + 3.0 * down));
    // held, the knob stretches towards the middle
    let from = track.left as f32 + scf(10.0) - scf(6.0 + near);
    let to = track.right as f32 - scf(10.0) + scf(6.0 + near) - wide;
    let x = (from + (to - from) * at).round() as i32;
    let (w, h) = (wide.round() as i32, h.round() as i32);
    fill(dc, RECT { left: x, top: mid - h / 2, right: x + w, bottom: mid - h / 2 + h }, mix(mix(ground, pal().text, 0.77), on_accent(), at), h);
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
    let held = material::held(over);
    let c = if on { mix(pal().accent, ground, if held { 0.2 } else if over { 0.1 } else { 0.0 }) } else { i18n::style::control_fill(ground, style().light(), over, held) };
    fill(dc, r, mix(c, if on || !style().light() { 0x00FF_FFFF } else { 0 }, 0.07), sc(8));
    fill(dc, RECT { left: r.left + 1, top: r.top + 1, right: r.right - 1, bottom: r.bottom - 1 }, c, sc(8) - 2);
}
