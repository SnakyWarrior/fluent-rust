//! Windows' own switches for its shell that our programs follow too: the bar's bell, "End task", desktops, most used apps,
//! file extensions, the path in the title. Read once and kept; `refresh` reads them again when Windows says they changed.
use crate::reg::{get_dword, set_dword};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

const CURRENT: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion";

/// (key under `CURRENT`, value, what it is when not there, the number that means yes).
const VALUES: [(&str, &str, u32, u32); 15] = [
    (r"Explorer\Advanced", "ShowNotificationIcon", 1, 1),
    (r"Explorer\Advanced\TaskbarDeveloperSettings", "TaskbarEndTask", 0, 1),
    (r"Explorer\Advanced", "VirtualDesktopTaskbarFilter", 1, 0),
    (r"Explorer\Advanced", "VirtualDesktopAltTabFilter", 1, 0),
    ("Start", "ShowFrequentList", 0, 1),
    (r"Explorer\Advanced", "HideFileExt", 1, 1),
    (r"Explorer\CabinetState", "FullPath", 0, 1),
    (r"Themes\Personalize", "ColorPrevalence", 0, 1),
    (r"Notifications\Settings", "NOC_GLOBAL_SETTING_ALLOW_NOTIFICATION_SOUND", 1, 1),
    (r"Explorer\Advanced", "Start_TrackDocs", 1, 1),
    (r"Explorer\Advanced", "SnapAssist", 1, 1),
    (r"Explorer\Advanced", "EnableSnapAssistFlyout", 1, 1),
    (r"Explorer\Advanced", OURS_FLYOUT, 0, 1),
    ("Start", "ShowRecentList", 1, 1),
    (r"Explorer\Advanced", "Start_TrackProgs", 1, 1),
];

/// Ours: Windows does not know this value.
const OURS_FLYOUT: &str = "FluentSnapFlyout";

const UNREAD: u32 = u32::MAX;
static NOW: AtomicU32 = AtomicU32::new(UNREAD);

fn bits(read: impl Fn(&str, &str) -> Option<u32>) -> u32 {
    VALUES.iter().enumerate().map(|(i, &(key, name, unset, yes))| u32::from(read(key, name).unwrap_or(unset) == yes) << i).sum()
}

fn read() -> u32 { bits(|key, name| get_dword(&format!(r"{CURRENT}\{key}"), name)) }

fn on(i: usize) -> bool {
    let mut now = NOW.load(Relaxed);
    if now == UNREAD {
        now = read();
        NOW.store(now, Relaxed);
    }
    now & 1 << i != 0
}

/// Reads them again; whether any changed since they were last asked for.
pub fn refresh() -> bool {
    let now = read();
    let old = NOW.swap(now, Relaxed);
    old != UNREAD && old != now
}

/// The bell at the right end of the bar.
pub fn bell() -> bool { on(0) }
/// "End task" in the menu of an app on the bar.
pub fn end_task() -> bool { on(1) }
pub fn set_end_task(yes: bool) -> bool {
    let (key, name, ..) = VALUES[1];
    let kept = set_dword(&format!(r"{CURRENT}\{key}"), name, u32::from(yes));
    refresh();
    kept
}
/// The bar has the windows of every virtual desktop, not only of the one in use.
pub fn bar_all_desktops() -> bool { on(2) }
/// Alt+Tab has them.
pub fn alt_tab_all_desktops() -> bool { on(3) }
/// Start shows the apps used most; Windows does so only while it may keep count of what is opened.
pub fn most_used() -> bool { on(4) && on(14) }
/// Start shows the apps installed lately.
pub fn recently_added() -> bool { on(13) }
/// The extensions of known file types are left out of names.
pub fn hide_extensions() -> bool { on(5) }
/// A folder's tab has its whole path.
pub fn full_path() -> bool { on(6) }
/// The bar and Start are in the accent colour.
pub fn accent_on_bar() -> bool { on(7) }
/// Notifications make a sound.
pub fn notification_sound() -> bool { on(8) }
/// Files opened lately are shown in Start.
pub fn recent_files() -> bool { on(9) }
/// After a window is snapped, the others are offered for the place beside it.
pub fn snap_assist() -> bool { on(10) }
/// The snap layouts show under a maximize button the pointer rests on.
pub fn snap_flyout() -> bool { on(11) }
/// Windows' own are off and ours show there, also while Explorer runs.
pub fn snap_flyout_ours() -> bool { on(12) && !on(11) }
/// Whose snap layouts show there: Windows', ours, or none.
pub fn set_snap_flyout(windows: bool, ours: bool) {
    for (i, yes) in [(11, windows), (12, ours)] {
        let (key, name, ..) = VALUES[i];
        set_dword(&format!(r"{CURRENT}\{key}"), name, u32::from(yes));
    }
    refresh();
}

/// "Snap windows": windows take a part of the screen when they are dropped on its edge.
pub fn snaps() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETWINARRANGING, SystemParametersInfoW};
    let mut on = 1i32;
    unsafe { SystemParametersInfoW(SPI_GETWINARRANGING, 0, (&raw mut on).cast(), 0) == 0 || on != 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEW: u32 = 1 | 1 << 5 | 1 << 8 | 1 << 9 | 1 << 10 | 1 << 11 | 1 << 13 | 1 << 14; // the bell, hidden extensions, sound, recent files, Snap Assist, snap layouts, new apps, counting launches

    #[test]
    fn a_new_windows_has_the_bell_and_hides_extensions() {
        assert_eq!(bits(|_, _| None), NEW);
    }

    #[test]
    fn desktops_are_shown_together_at_zero() {
        assert_eq!(bits(|_, name| name.starts_with("VirtualDesktop").then_some(0)), NEW | 1 << 2 | 1 << 3);
        assert_eq!(bits(|_, name| (name == "ShowNotificationIcon" || name == "HideFileExt").then_some(0)), NEW & !(1 | 1 << 5));
    }
}
