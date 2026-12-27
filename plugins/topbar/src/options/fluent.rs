//! The Windows 11 styles: the bar and its panels in Windows 11's own shape, set up the way Windows' taskbar is until the
//! user chooses otherwise here.

use super::*;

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

/// The settings that follow Windows' taskbar while they have no file of their own; Off is a choice there and is written.
const FOLLOW: [Opt; 6] = [Opt::NoSearch, Opt::SearchPill, Opt::NoTaskView, Opt::NoStore, Opt::StartFirst, Opt::NoGear];

pub(crate) fn follows_windows(o: Opt) -> bool {
    FOLLOW.iter().any(|&f| f as usize == o as usize)
}

/// `Opt::SearchPill` for one of Windows' search modes: 0 a button, 1 the box, 2 the icon and its label.
fn pill_of(mode: u32) -> u32 {
    match mode { 2 => 1, 3 => 2, _ => 0 }
}

/// How the bar shows Search, in Windows' numbers.
pub(crate) fn search_mode() -> u32 {
    if opt(Opt::NoSearch) != 0 { return 0; }
    match opt(Opt::SearchPill) { 0 => 1, 2 => 3, _ => 2 }
}

pub(crate) fn set_search_mode(mode: u32) {
    set_opt(Opt::NoSearch, u32::from(mode == 0));
    if mode != 0 { set_opt(Opt::SearchPill, pill_of(mode)); }
}

/// `FOLLOW`'s values for Windows' own search mode (0 hidden, 1 icon, 2 box, 3 icon and label) and Task View button.
fn as_windows(search: Option<u32>, task_view: Option<u32>) -> [u32; FOLLOW.len()] {
    let search = search.unwrap_or(2);
    [u32::from(search == 0), pill_of(search), u32::from(task_view == Some(0)), 1, 1, 1]
}

/// Fills what has no file of its own with what Windows' taskbar shows.
pub(crate) fn windows_defaults(raw: &[Option<u32>; OPTS.len()], vals: &mut [u32; OPTS.len()]) {
    if !fluent() {
        return;
    }
    let get = |key: &str, name| winrust_common::reg::get_dword(&format!(r"HKCU\Software\Microsoft\Windows\CurrentVersion\{key}"), name);
    let own = as_windows(get("Search", "SearchboxTaskbarMode"), get(r"Explorer\Advanced", "ShowTaskViewButton"));
    for (o, v) in FOLLOW.into_iter().zip(own).filter(|(o, _)| raw[*o as usize].is_none()) {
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
fn the_bar_starts_out_like_windows_taskbar() {
    assert_eq!(as_windows(None, None), [0, 1, 0, 1, 1, 1]); // a new Windows 11: the search box and Task View
    assert_eq!(as_windows(Some(0), Some(0)), [1, 0, 1, 1, 1, 1]);
    assert_eq!(as_windows(Some(1), Some(1)), [0, 0, 0, 1, 1, 1]);
    assert_eq!(as_windows(Some(3), None)[..2], [0, 2]);
}
