//! topbar: macOS dock welcome page, user avatar, and update-aware power helpers.

use super::*;

/// The bar's corner radius for a bar `h` px tall (the roundness setting: nearly square .. capsule).
pub(crate) fn radius(h: i32) -> i32 {
    if !crate::mac_dock() {
        return 0;
    }
    let k = i18n::style::glass_cfg().round as f32 / 100.0;
    ((h as f32 / 2.0) * (0.12 + 0.88 * k)) as i32
}

/// A 32-bit top-down DIB section (a glass window's back buffer), and its pixels.
pub(crate) unsafe fn dib(wdc: HDC, w: i32, h: i32) -> (HBITMAP, *mut u32) {
    let mut bi: BITMAPINFO = zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w.max(1), biHeight: -h.max(1), biPlanes: 1, biBitCount: 32, biCompression: 0, ..zeroed() };
    let mut bits = null_mut();
    let bmp = CreateDIBSection(wdc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    (bmp, bits as *mut u32)
}

/// A first install: opens the welcome page of Oxid's settings, once. The mark is written before the page opens, so a
/// bar that starts again in the meantime does not open a second one. The page runs as the user, not as the
/// administrator the bar is: the settings it writes have to stay the user's own files.
pub(crate) unsafe fn welcome() {
    if !crate::mac() || !i18n::style::welcome_due() {
        return;
    }
    let Some(app) = std::env::current_exe().ok().map(|p| p.with_file_name("oxid-settings.exe")).filter(|p| p.exists()) else { return };
    i18n::style::welcome_seen();
    i18n::launch::executable_args(&app, &["--welcome"]);
}

pub(crate) use i18n::account::name as user_name;

/// The account's picture as a disc `s` px across at (x, y). false = the account has none (nothing is drawn).
pub(crate) unsafe fn draw_avatar(dc: HDC, x: f32, y: f32, s: f32) -> bool {
    let g = canvas(dc);
    if g.is_null() {
        return false;
    }
    let ok = i18n::account::draw(g, x, y, s);
    if ok && crate::material::on() {
        // the dark parts of the picture stay when the ground is taken out
        i18n::style::keep_icon(dc, [x.round() as i32, y.round() as i32, s.round() as i32], |u, v| (((0.5 - (u - 0.5).hypot(v - 0.5)) * s + 0.5).clamp(0.0, 1.0) * 255.0) as u8);
    }
    GdipDeleteGraphics(g);
    ok
}

/// Windows has an update waiting for a restart (Settings, Windows Update: "Restart required"): it leaves this key
/// until the restart is done. Asked of the registry every ten seconds at most.
pub(crate) fn update_waits() -> bool {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, RegCloseKey, RegOpenKeyExW};
    thread_local! { static LAST: Cell<(u64, bool)> = const { Cell::new((0, false)) }; }
    let now = unsafe { now_ms() }.max(1);
    let (at, was) = LAST.get();
    if at != 0 && now.saturating_sub(at) < 10_000 {
        return was;
    }
    let mut key = null_mut();
    let waits = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, wide(r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired").as_ptr(), 0, KEY_QUERY_VALUE, &mut key) } == 0;
    if waits {
        unsafe { RegCloseKey(key) };
    }
    LAST.set((now, waits));
    waits
}

/// Restarts (or shuts down) letting Windows finish its update on the way, as its own "Update and restart" and
/// "Update and shut down" do; a plain restart leaves the update waiting. false = Windows refused, nothing happens.
pub(crate) unsafe fn power_with_update(restart: bool) -> bool {
    use windows_sys::Win32::{
        Security::{AdjustTokenPrivileges, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY},
        System::{
            Shutdown::{InitiateShutdownW, SHTDN_REASON_FLAG_PLANNED, SHTDN_REASON_MAJOR_OPERATINGSYSTEM, SHTDN_REASON_MINOR_UPGRADE, SHUTDOWN_HYBRID, SHUTDOWN_INSTALL_UPDATES, SHUTDOWN_POWEROFF, SHUTDOWN_RESTART},
            Threading::{GetCurrentProcess, OpenProcessToken},
        },
    };
    // the right to shut down is in every user's token, switched off until asked for
    let mut tok = null_mut();
    if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut tok) != 0 {
        let mut tp: TOKEN_PRIVILEGES = zeroed();
        tp.PrivilegeCount = 1;
        tp.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
        if LookupPrivilegeValueW(null(), wide("SeShutdownPrivilege").as_ptr(), &mut tp.Privileges[0].Luid) != 0 {
            AdjustTokenPrivileges(tok, 0, &tp, 0, null_mut(), null_mut());
        }
        CloseHandle(tok);
    }
    let how = if restart { SHUTDOWN_RESTART } else { SHUTDOWN_POWEROFF | if winrust_common::power::fast_startup() { SHUTDOWN_HYBRID } else { 0 } };
    // nobody is logged off by force: with someone else signed in Windows refuses, and the plain restart is used
    InitiateShutdownW(null_mut(), null_mut(), 0, how | SHUTDOWN_INSTALL_UPDATES, SHTDN_REASON_MAJOR_OPERATINGSYSTEM | SHTDN_REASON_MINOR_UPGRADE | SHTDN_REASON_FLAG_PLANNED) == 0
}
