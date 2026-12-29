//! The few settings Windows keeps for the whole PC: this program starts itself once more as an administrator (Windows asks the user)
//! with the name of one of them, and that copy changes it and ends. Nothing else can be asked of it.

use super::*;
use orders::system;

const ZONE: &str = r"SYSTEM\CurrentControlSet\Services\tzautoupdate";
const TIME: &str = r"SYSTEM\CurrentControlSet\Services\W32Time\Parameters";
const UNLOCK: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock";
const SERVER: &str = r"SYSTEM\CurrentControlSet\Control\Terminal Server";
const RDP: &str = r"SYSTEM\CurrentControlSet\Control\Terminal Server\WinStations\RDP-Tcp";
const CONNECT: &str = r"SOFTWARE\Policies\Microsoft\Windows\Connect";
const FIND: &str = r"SOFTWARE\Microsoft\Settings\FindMyDevice";
const GPU: &str = r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers";
const SETUP: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\DeviceSetup";
const HIBERBOOT: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Power";
const BOOT: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Authentication\LogonUI\BootAnimation";
const FILES: &str = r"SYSTEM\CurrentControlSet\Control\FileSystem";
const SUDO: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Sudo";
const EXPLORER: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer";
/// Where apps may come from, in the order of the list.
const SOURCES: [&str; 4] = ["Anywhere", "Recommendations", "PreferStore", "StoreOnly"];
const DATA: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection";

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Wide { Developer, AutoTime, AutoZone, Optional, Sync, Remote, Nla, Project, Pin, Find, Gpu, Costly, FastStart, StartSound, LongPaths, Sudo, Source }

const ALL: [(Wide, &str); 17] = [(Wide::Costly, "costly"), (Wide::FastStart, "faststart"), (Wide::StartSound, "startsound"), (Wide::LongPaths, "longpaths"), (Wide::Sudo, "sudo"), (Wide::Source, "source"),
    (Wide::Remote, "remote"), (Wide::Nla, "nla"), (Wide::Project, "project"), (Wide::Pin, "pin"), (Wide::Find, "find"), (Wide::Gpu, "gpu"),
    (Wide::Developer, "developer"), (Wide::AutoTime, "autotime"), (Wide::AutoZone, "autozone"), (Wide::Optional, "optional"), (Wide::Sync, "sync")];

fn dword(key: &str, name: &str) -> Option<u32> { sys::dword(HKEY_LOCAL_MACHINE, key, name) }

pub(crate) fn developer() -> Option<bool> { Some(dword(UNLOCK, "AllowDevelopmentWithoutDevLicense") == Some(1)) }
pub(crate) fn auto_time() -> Option<bool> { sys::string(HKEY_LOCAL_MACHINE, TIME, "Type").map(|t| !t.eq_ignore_ascii_case("NoSync")) }
pub(crate) fn auto_zone() -> Option<bool> { dword(ZONE, "Start").map(|v| v == 3) }
pub(crate) fn optional_data() -> Option<bool> { Some(dword(DATA, "AllowTelemetry").unwrap_or(1) >= 3) }

pub(crate) fn remote() -> Option<bool> { dword(SERVER, "fDenyTSConnections").map(|v| v == 0) }
pub(crate) fn nla() -> Option<bool> { dword(RDP, "UserAuthentication").map(|v| v != 0) }
pub(crate) fn project() -> Option<bool> { Some(dword(CONNECT, "AllowProjectionToPC") != Some(0)) }
pub(crate) fn find() -> Option<bool> { Some(dword(FIND, "LocationSyncEnabled") == Some(1)) }
/// 2: the graphics card plans its own work; 1: Windows does.
pub(crate) fn gpu() -> Option<bool> { dword(GPU, "HwSchMode").map(|v| v == 2) }

pub(crate) fn costly() -> Option<bool> { Some(dword(SETUP, "CostedNetworkPolicy") == Some(1)) }
/// None: this PC cannot, for it keeps no hibernation file.
pub(crate) fn fast_start() -> Option<bool> { dword(HIBERBOOT, "HiberbootEnabled").map(|v| v != 0) }
pub(crate) fn start_sound() -> Option<bool> { Some(dword(BOOT, "DisableStartupSound") != Some(1)) }
pub(crate) fn long_paths() -> Option<bool> { Some(dword(FILES, "LongPathsEnabled") == Some(1)) }
/// 0 off, 1 in a new window, 2 without input, 3 in the same window.
pub(crate) fn sudo() -> Option<usize> { Some(dword(SUDO, "Enabled").unwrap_or(0).min(3) as usize) }
pub(crate) fn source() -> Option<usize> { let now = sys::string(HKEY_LOCAL_MACHINE, EXPLORER, "AicEnabled").unwrap_or_else(|| "Anywhere".into()); SOURCES.iter().position(|s| s.eq_ignore_ascii_case(&now)) }

pub(crate) fn flip_costly() { flip(Wide::Costly, costly()) }
pub(crate) fn flip_fast_start() { flip(Wide::FastStart, fast_start()) }
pub(crate) fn flip_start_sound() { flip(Wide::StartSound, start_sound()) }
pub(crate) fn flip_long_paths() { flip(Wide::LongPaths, long_paths()) }
pub(crate) fn set_sudo(i: usize) { ask(Wide::Sudo, i.min(3) as u8) }
pub(crate) fn set_source(i: usize) { ask(Wide::Source, i.min(3) as u8) }
pub(crate) fn flip_remote() { flip(Wide::Remote, remote()) }
pub(crate) fn flip_nla() { flip(Wide::Nla, nla()) }
pub(crate) fn flip_project() { flip(Wide::Project, project()) }
pub(crate) fn flip_find() { flip(Wide::Find, find()) }
pub(crate) fn flip_gpu() { flip(Wide::Gpu, gpu()) }
pub(crate) fn set_pin(i: usize) { ask(Wide::Pin, i.min(2) as u8) }
pub(crate) fn flip_developer() { flip(Wide::Developer, developer()) }
pub(crate) fn flip_time() { flip(Wide::AutoTime, auto_time()) }
pub(crate) fn flip_zone() { flip(Wide::AutoZone, auto_zone()) }
pub(crate) fn flip_optional() { flip(Wide::Optional, optional_data()) }
pub(crate) fn sync(_: HWND) -> Option<String> {
    ask(Wide::Sync, 1);
    None
}

fn flip(what: Wide, on: Option<bool>) { if let Some(on) = on { ask(what, u8::from(!on)); } }

fn ask(what: Wide, to: u8) {
    let Some((_, name)) = ALL.iter().find(|a| a.0 == what) else { return };
    std::thread::spawn(move || {
        match security::elevated(&["--admin".into(), name.to_string(), to.to_string()]) {
            Some(true) => ping(),
            Some(false) => note(t!("Windows не разрешила это изменить", "Windows did not allow changing this", tw: "Windows 不允許變更此項目").into()),
            None => note(t!("Отменено", "Cancelled", tw: "已取消").into()),
        }
    });
}

/// `rust-settings --admin <name> <0..3>`; the exit code says whether it was done.
pub(crate) fn run(args: &[String]) -> i32 {
    let (Some((what, _)), Some(on)) = (args.first().and_then(|n| ALL.iter().find(|a| a.1 == n)), args.get(1).and_then(|v| v.parse::<u32>().ok()).filter(|&v| v < 4)) else { return 2 };
    let (to, on) = (on, on == 1);
    let done = match what {
        Wide::Developer => sys::set_hklm_dword(UNLOCK, "AllowDevelopmentWithoutDevLicense", on as u32),
        Wide::AutoTime => sys::set_hklm_string(TIME, "Type", if on { "NTP" } else { "NoSync" }),
        Wide::AutoZone => sys::set_hklm_dword(ZONE, "Start", if on { 3 } else { 4 }),
        Wide::Optional => sys::set_hklm_dword(DATA, "AllowTelemetry", if on { 3 } else { 1 }),
        // the rules of the firewall go with it, by the number Windows names their group by in every language
        Wide::Remote => sys::set_hklm_dword(SERVER, "fDenyTSConnections", !on as u32) && system("netsh.exe", &["advfirewall", "firewall", "set", "rule", "group=@FirewallAPI.dll,-28752", "new", if on { "enable=yes" } else { "enable=no" }]),
        Wide::Nla => sys::set_hklm_dword(RDP, "UserAuthentication", on as u32),
        Wide::Project => sys::set_hklm_dword(CONNECT, "AllowProjectionToPC", on as u32),
        Wide::Pin => sys::set_hklm_dword(CONNECT, "RequirePinForPairing", to),
        Wide::Find => sys::set_hklm_dword(FIND, "LocationSyncEnabled", on as u32),
        Wide::Gpu => sys::set_hklm_dword(GPU, "HwSchMode", if on { 2 } else { 1 }),
        Wide::Costly => sys::set_hklm_dword(SETUP, "CostedNetworkPolicy", on as u32),
        Wide::FastStart => sys::set_hklm_dword(HIBERBOOT, "HiberbootEnabled", on as u32),
        Wide::StartSound => sys::set_hklm_dword(BOOT, "DisableStartupSound", !on as u32),
        Wide::LongPaths => sys::set_hklm_dword(FILES, "LongPathsEnabled", on as u32),
        Wide::Sudo => sys::set_hklm_dword(SUDO, "Enabled", to),
        Wide::Source => sys::set_hklm_string(EXPLORER, "AicEnabled", SOURCES[to as usize]),
        Wide::Sync => {
            system("net.exe", &["start", "w32time"]); // it is often asleep; "already running" is fine too
            system("w32tm.exe", &["/resync", "/force"])
        }
    };
    i32::from(!done)
}

#[cfg(test)]
#[test]
fn only_known_names_are_taken() {
    for bad in [vec![], vec!["developer".to_string()], vec!["format".into(), "1".into()], vec![r"SOFTWARE\x".into(), "1".into()]] { assert_eq!(run(&bad), 2); }
    assert!(ALL.iter().all(|a| ALL.iter().filter(|b| b.0 == a.0 || b.1 == a.1).count() == 1));
}
