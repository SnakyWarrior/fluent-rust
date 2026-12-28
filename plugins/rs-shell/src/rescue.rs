//! Ctrl + Alt + Shift + E: Windows' own shell comes back when ours is broken, now and at the next sign-ins.
//! A fixed key, held by the watchdog alone: it has to work without the bar, the desktop and the shortcuts file.
use crate::overlay_boot::desktop_window;
use crate::shell::{find_exe, log};
use crate::{NO_WINDOW, quiet};
use std::{
    os::windows::process::CommandExt,
    sync::{OnceLock, atomic::{AtomicBool, Ordering::Relaxed}},
    thread::{self, Thread},
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::{Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_SHIFT}, WindowsAndMessaging::GetWindowThreadProcessId};
use winrust_common::{proc, reg, settings};

pub(crate) const MODS: u32 = MOD_CONTROL | MOD_ALT | MOD_SHIFT;
pub(crate) const KEY: u32 = b'E' as u32;

static ASKED: AtomicBool = AtomicBool::new(false);
static WATCH: OnceLock<Thread> = OnceLock::new();

/// The key was pressed: the watch loop does the work, so it cannot start our desktop again or end the new Explorer meanwhile.
pub(crate) fn ask() {
    ASKED.store(true, Relaxed);
    if let Some(t) = WATCH.get() { t.unpark(); }
}

/// The pause of the watch loops; does not come back once the key was pressed.
pub(crate) fn rest(d: Duration) {
    WATCH.get_or_init(thread::current);
    if !ASKED.load(Relaxed) { thread::park_timeout(d); }
    if ASKED.load(Relaxed) { give_back() }
}

fn give_back() -> ! {
    log("rescue key: Windows' Explorer takes the session back");
    // wins over ReplaceExplorer and leaves it as it is; the switch in Settings > Windows parts takes it away again
    reg::set_dword(r"HKCU\Software\rs-shell", "NativeDesktop", 1);
    // the bar runs elevated: only its task can end it. If that is refused it stays, over Windows' Explorer
    let ended = quiet("schtasks.exe").args(["/End", "/TN", "topbar"]).creation_flags(NO_WINDOW).status().is_ok_and(|s| s.success());
    log(&format!("topbar task ended -> {ended}"));
    let desktop = desktop_window();
    if !desktop.is_null() {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(desktop, &mut pid) };
        if pid != 0 { proc::kill(pid); }
        // an Explorer that still finds a Progman never becomes the shell
        let t = Instant::now();
        while !desktop_window().is_null() && t.elapsed() < Duration::from_secs(3) { thread::sleep(Duration::from_millis(50)); }
    }
    settings::mark_autostart_done(); // or every program of the sign-in starts a second time
    crate::overlay::start_shell_explorer();
    if !settings::wait_for_explorer(Duration::from_secs(20)) { settings::ensure_explorer_shell(); }
    let _ = quiet(find_exe("topbar.exe")).arg("--restore").creation_flags(NO_WINDOW).status();
    std::process::exit(0)
}
