use super::*;

/// The screen's brightness as the panel's driver gives it, None when there is no such panel (a desktop monitor).
/// Never WMI: the island asks twice a second.
pub(crate) fn brightness_fast() -> Option<i32> {
    winrust_common::brightness::panel().map(i32::from)
}

/// The display the panel is open on.
fn display() -> isize { unsafe { MonitorFromWindow(FH.get(), MONITOR_DEFAULTTOPRIMARY) as isize } }

/// (display, level, when): a monitor on a cable still answers its old level for a moment after a write.
static WRITTEN: std::sync::Mutex<(isize, i32, u64)> = std::sync::Mutex::new((0, -1, 0));

/// Reads the level of the display the panel is on, a laptop's own or a monitor over DDC/CI; to be run in a thread.
pub(in crate::fly) fn brightness_reader() -> impl FnOnce() -> i32 + Send + 'static {
    let m = display();
    move || {
        let (to, level, at) = *WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
        if to == m && unsafe { now_ms() }.saturating_sub(at) < 2000 { return level; }
        crate::bar_wheel::read_monitor_brightness(m).unwrap_or(-1)
    }
}

pub(in crate::fly) fn set_brightness(v: i32) {
    static WANT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
    static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    WANT.store(v.clamp(0, 100), std::sync::atomic::Ordering::SeqCst);
    let m = display();
    crate::shared::spawn(move || {
        let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
        let v = WANT.swap(-1, std::sync::atomic::Ordering::SeqCst);
        if v < 0 { return; } // an earlier writer already took the newest level
        if crate::bar_wheel::write_monitor_brightness(m, v as u8) {
            *WRITTEN.lock().unwrap_or_else(|e| e.into_inner()) = (m, v, unsafe { now_ms() });
        }
        wake_reads(BRIGHTNESS_CHANGED);
    });
}
