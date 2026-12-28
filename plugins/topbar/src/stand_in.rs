//! When the bar crashes: Windows' taskbar comes back at once, then a new bar starts. One that keeps crashing is left out, so
//! the session goes on with Windows' own. With our whole shell (rs-shell) running, its watchdog does this instead.

use super::*;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use winrust_common::reg;

const ASKED: &str = "--after-crash";
const KEY: &str = r"HKCU\Software\WinRust";
const VALUE: &str = "BarCrashes"; // when it crashed lately, in seconds since 1970
const MOST: usize = 3;
const WITHIN: u64 = 600;

/// Watches this run of the bar.
pub(crate) fn watch() {
    winrust_common::crash::stand_in(winrust_common::crash::log_file("topbar"), || {
        if let Ok(me) = std::env::current_exe() { _ = std::process::Command::new(me).arg(ASKED).spawn(); }
    });
}

/// The crashes that still count, this one with them.
fn lately(before: &str, now: u64) -> Vec<u64> {
    before.split(',').filter_map(|t| t.parse().ok()).filter(|t| now.saturating_sub(*t) < WITHIN).chain([now]).collect()
}

/// `topbar --after-crash`, started by the bar that crashed.
pub(crate) fn asked() -> bool {
    if !winrust_common::launch::args().any(|a| a == ASKED) { return false; }
    if !winrust_common::proc::pids("rs-shell.exe").is_empty() { return true; }
    let Ok(me) = std::env::current_exe() else { return true };
    // Windows may hold the crashed bar while it writes its report
    for _ in 0..100 {
        if unsafe { FindWindowW(wide("topbar").as_ptr(), null()) }.is_null() { break; }
        thread::sleep(Duration::from_millis(100));
    }
    _ = std::process::Command::new(&me).arg("--restore").status();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let times = lately(&reg::get_text(KEY, VALUE).unwrap_or_default(), now);
    reg::set_text(KEY, VALUE, &times.iter().map(u64::to_string).collect::<Vec<_>>().join(","));
    if times.len() < MOST { _ = std::process::Command::new(me).spawn(); }
    true
}

#[cfg(test)]
#[test]
fn only_crashes_close_together_leave_the_bar_out() {
    assert_eq!(lately("", 5000), [5000]);
    assert_eq!(lately("1000,4500,x,4900", 5000).len(), MOST);
    assert_eq!(lately("1000,2000,3000", 5000), [5000]);
}
