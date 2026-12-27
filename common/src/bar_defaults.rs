//! What the bar's settings are while they have no file of their own: in the Windows 11 styles Windows' own taskbar decides.
//! Read by topbar, and by rust-settings so that its switches show and keep what the bar really does.

/// The settings that go with Windows until they are chosen; 0 is a choice for them too, so it is written, not removed.
pub const FILES: [&str; 7] = [
    "topbar-no-search.txt", "topbar-search-pill.txt", "topbar-no-taskview.txt", "topbar-no-store.txt",
    "topbar-start-first.txt", "topbar-no-gear.txt", "topbar-power-order.txt",
];

/// `topbar-search-pill.txt` for one of Windows' search modes: 0 a button, 1 the box, 2 the icon and its label.
pub fn pill_of(mode: u32) -> u32 {
    match mode { 2 => 1, 3 => 2, _ => 0 }
}

/// The search mode in Windows' numbers (0 hidden, 1 icon, 2 box, 3 icon and label) for the bar's own two settings.
pub fn mode_of(no_search: u32, pill: u32) -> u32 {
    if no_search != 0 { return 0; }
    match pill { 0 => 1, 2 => 3, _ => 2 }
}

/// The values of `FILES` for Windows' own search mode and Task View button.
pub fn like_windows(search: Option<u32>, task_view: Option<u32>) -> [u32; FILES.len()] {
    let search = search.unwrap_or(2);
    [u32::from(search == 0), pill_of(search), u32::from(task_view == Some(0)), 1, 1, 1, 3]
}

/// The same, for this user's Windows.
pub fn windows() -> [u32; FILES.len()] {
    let get = |key: &str, name| crate::reg::get_dword(&format!(r"HKCU\Software\Microsoft\Windows\CurrentVersion\{key}"), name);
    like_windows(get("Search", "SearchboxTaskbarMode"), get(r"Explorer\Advanced", "ShowTaskViewButton"))
}

/// Whether `file` goes with Windows while it is not there.
pub fn follows(file: &str) -> bool { FILES.contains(&file) }

/// What the setting `file` is without its file.
pub fn unset(file: &str) -> u32 {
    if !crate::style::bar_style().is_win11() { return 0; }
    FILES.iter().position(|f| *f == file).map_or(0, |i| windows()[i])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_starts_out_like_windows_taskbar() {
        assert_eq!(like_windows(None, None), [0, 1, 0, 1, 1, 1, 3]); // a new Windows 11: the search box and Task View
        assert_eq!(like_windows(Some(0), Some(0)), [1, 0, 1, 1, 1, 1, 3]);
        assert_eq!(like_windows(Some(1), Some(1)), [0, 0, 0, 1, 1, 1, 3]);
        assert_eq!(like_windows(Some(3), None)[..2], [0, 2]);
    }

    #[test]
    fn a_search_mode_survives_the_two_settings() {
        for mode in 0..4 { assert_eq!(mode_of(u32::from(mode == 0), pill_of(mode)), mode); }
    }
}
