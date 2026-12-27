//! The Windows 11 styles: the bar and its panels in Windows 11's own shape, set up the way Windows' taskbar is until the
//! user chooses otherwise here.

use super::*;
use winrust_common::bar_defaults;

/// The style is Windows 11 light or dark.
pub(crate) fn fluent() -> bool {
    style().is_win11()
}

/// The panels of keys (volume, Win+V, emoji, quick settings) and the screen capture are left to Explorer: it is there, and the
/// style is not Windows 11's, whose panels are all ours. Set by the bar, read by the keyboard hook.
pub(crate) static THEIR_PANELS: AtomicBool = AtomicBool::new(true);

/// Start in Windows 11's own layout: pins eight across, Recent, the list, a strip with the user, folders and power.
pub(crate) fn start_fluent() -> bool {
    fluent() && !start_win7()
}

/// Air between the bar and a panel over it, logical px.
pub(crate) fn fly_gap() -> i32 {
    if fluent() { 12 } else { 8 }
}

/// Width of the cell of a tray icon or of the arrow of the hidden ones, in pixels: Windows 11's is wider than it looks.
pub(crate) fn tray_w() -> i32 { sc(if fluent() { 32 } else { 24 }) }

/// The settings that follow Windows' taskbar while they have no file of their own (`bar_defaults::FILES`); Off is a choice
/// there and is written.
const FOLLOW: [Opt; 7] = [Opt::NoSearch, Opt::SearchPill, Opt::NoTaskView, Opt::NoStore, Opt::StartFirst, Opt::NoGear, Opt::PowerOrder];

pub(crate) fn follows_windows(o: Opt) -> bool {
    FOLLOW.iter().any(|&f| f as usize == o as usize)
}

/// "End task" in an app's menu: Windows' own switch in its styles.
pub(crate) fn kill_shown() -> bool {
    if fluent() { winrust_common::shell_opts::end_task() } else { opt(Opt::NoKill) == 0 }
}

pub(crate) fn flip_kill() {
    if fluent() { winrust_common::shell_opts::set_end_task(!kill_shown()); } else { set_opt(Opt::NoKill, u32::from(kill_shown())); }
}

/// How the bar shows Search, in Windows' numbers.
pub(crate) fn search_mode() -> u32 {
    bar_defaults::mode_of(opt(Opt::NoSearch), opt(Opt::SearchPill))
}

pub(crate) fn set_search_mode(mode: u32) {
    set_opt(Opt::NoSearch, u32::from(mode == 0));
    if mode != 0 { set_opt(Opt::SearchPill, bar_defaults::pill_of(mode)); }
}

/// Fills what has no file of its own with what Windows' taskbar shows.
pub(crate) fn windows_defaults(raw: &[Option<u32>; OPTS.len()], vals: &mut [u32; OPTS.len()]) {
    if !fluent() {
        return;
    }
    for (o, v) in FOLLOW.into_iter().zip(bar_defaults::windows()).filter(|(o, _)| raw[*o as usize].is_none()) {
        vals[o as usize] = v;
    }
}

/// The style changed: what the user has not chosen goes with the new one.
pub(crate) fn restyle_defaults() {
    let raw = OPTS.map(|(o, f)| if follows_windows(o) { read_opt_file(f) } else { None });
    let mut vals = raw.map(|v| v.unwrap_or(0));
    windows_defaults(&raw, &mut vals);
    for o in FOLLOW {
        opt_vals()[o as usize].store(vals[o as usize], Relaxed);
    }
}

/// The settings of `FOLLOW` go with Windows again.
pub(crate) fn follow_windows_again() {
    for o in FOLLOW {
        let _ = std::fs::remove_file(appdata_file(OPTS[o as usize].1));
    }
    crate::power_as_style();
    restyle_defaults();
}

#[cfg(test)]
#[test]
fn the_settings_that_follow_windows_are_the_shared_ones() {
    assert_eq!(FOLLOW.map(|o| OPTS[o as usize].1), bar_defaults::FILES);
}
