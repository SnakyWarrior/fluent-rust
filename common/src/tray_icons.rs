//! The tray icons Windows 11 remembers (Settings > Personalization > Taskbar > Other system tray icons): the bar starts from
//! its choices, and our Settings has a switch for each of them.

use crate::reg;

const KEY: &str = r"HKCU\Control Panel\NotifyIconSettings";

/// The program of a remembered icon and whether Windows shows it on the taskbar.
pub struct Known { pub path: String, pub promoted: bool }

/// The name the bar knows a program's icon by.
pub fn key(path: &str) -> String { path.rsplit('\\').next().unwrap_or(path).to_lowercase() }

pub fn known() -> Vec<Known> {
    if !crate::win11() { return vec![]; }
    reg::subkeys(KEY).into_iter().filter_map(|id| {
        let k = format!(r"{KEY}\{id}");
        Some(Known { path: reg::get_text(&k, "ExecutablePath")?, promoted: reg::get_dword(&k, "IsPromoted") == Some(1) })
    }).collect()
}

/// The keys of the icons Windows shows; None when it shows none.
pub fn promoted() -> Option<Vec<String>> {
    let shown: Vec<String> = known().iter().filter(|i| i.promoted).map(|i| key(&i.path)).collect();
    (!shown.is_empty()).then_some(shown)
}

/// The folders Windows writes by their number at the start of a path.
pub fn full(path: &str) -> String {
    const FOLDERS: [(&str, &str, &str); 4] = [
        ("{6D809377-6AF0-444B-8957-A3773F02200E}", "ProgramW6432", ""),
        ("{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}", "ProgramFiles(x86)", ""),
        ("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}", "SystemRoot", r"\System32"),
        ("{F38BF404-1D43-42F2-9305-67DE0B28FC23}", "SystemRoot", ""),
    ];
    FOLDERS.iter().find_map(|(id, var, sub)| Some(format!("{}{sub}{}", std::env::var(var).ok()?, path.strip_prefix(id)?))).unwrap_or_else(|| path.into())
}

#[cfg(test)]
#[test]
fn a_program_has_its_key_and_its_whole_path() {
    assert_eq!(key(r"C:\Apps\Steam.EXE"), "steam.exe");
    assert_eq!(full(r"C:\Apps\a.exe"), r"C:\Apps\a.exe");
    let root = std::env::var("SystemRoot").unwrap();
    assert_eq!(full(r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\a.exe"), format!(r"{root}\System32\a.exe"));
}
