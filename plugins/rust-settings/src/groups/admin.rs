//! The few settings Windows keeps for the whole PC: this program starts itself once more as an administrator (Windows asks the user)
//! with the name of one of them, and that copy changes it and ends. Nothing else can be asked of it.

use super::*;

const ZONE: &str = r"SYSTEM\CurrentControlSet\Services\tzautoupdate";
const TIME: &str = r"SYSTEM\CurrentControlSet\Services\W32Time\Parameters";
const UNLOCK: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock";
const DATA: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection";

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Wide { Developer, AutoTime, AutoZone, Optional, Sync }

const ALL: [(Wide, &str); 5] = [(Wide::Developer, "developer"), (Wide::AutoTime, "autotime"), (Wide::AutoZone, "autozone"), (Wide::Optional, "optional"), (Wide::Sync, "sync")];

fn dword(key: &str, name: &str) -> Option<u32> { sys::dword(HKEY_LOCAL_MACHINE, key, name) }

pub(crate) fn developer() -> Option<bool> { Some(dword(UNLOCK, "AllowDevelopmentWithoutDevLicense") == Some(1)) }
pub(crate) fn auto_time() -> Option<bool> { sys::string(HKEY_LOCAL_MACHINE, TIME, "Type").map(|t| !t.eq_ignore_ascii_case("NoSync")) }
pub(crate) fn auto_zone() -> Option<bool> { dword(ZONE, "Start").map(|v| v == 3) }
pub(crate) fn optional_data() -> Option<bool> { Some(dword(DATA, "AllowTelemetry").unwrap_or(1) >= 3) }

pub(crate) fn flip_developer() { flip(Wide::Developer, developer()) }
pub(crate) fn flip_time() { flip(Wide::AutoTime, auto_time()) }
pub(crate) fn flip_zone() { flip(Wide::AutoZone, auto_zone()) }
pub(crate) fn flip_optional() { flip(Wide::Optional, optional_data()) }
pub(crate) fn sync(_: HWND) -> Option<String> {
    ask(Wide::Sync, true);
    None
}

fn flip(what: Wide, on: Option<bool>) { if let Some(on) = on { ask(what, !on); } }

fn ask(what: Wide, on: bool) {
    let Some((_, name)) = ALL.iter().find(|a| a.0 == what) else { return };
    std::thread::spawn(move || {
        match security::elevated(&["--admin".into(), name.to_string(), u8::from(on).to_string()]) {
            Some(true) => ping(),
            Some(false) => note(t!("Windows не разрешила это изменить", "Windows did not allow changing this", tw: "Windows 不允許變更此項目").into()),
            None => note(t!("Отменено", "Cancelled", tw: "已取消").into()),
        }
    });
}

/// `rust-settings --admin <name> <0|1>`; the exit code says whether it was done.
pub(crate) fn run(args: &[String]) -> i32 {
    let (Some((what, _)), Some(on)) = (args.first().and_then(|n| ALL.iter().find(|a| a.1 == n)), args.get(1).map(|v| v == "1")) else { return 2 };
    let done = match what {
        Wide::Developer => sys::set_hklm_dword(UNLOCK, "AllowDevelopmentWithoutDevLicense", on as u32),
        Wide::AutoTime => sys::set_hklm_string(TIME, "Type", if on { "NTP" } else { "NoSync" }),
        Wide::AutoZone => sys::set_hklm_dword(ZONE, "Start", if on { 3 } else { 4 }),
        Wide::Optional => sys::set_hklm_dword(DATA, "AllowTelemetry", if on { 3 } else { 1 }),
        Wide::Sync => {
            use std::os::windows::process::CommandExt;
            let system = |exe: &str, args: &[&str]| std::process::Command::new(format!(r"{}\System32\{exe}", std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()))).args(args).creation_flags(0x0800_0000).status().is_ok_and(|s| s.success());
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
