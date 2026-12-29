//! What this program asks its elevated copy to do with a word given to it (`--order <name> <text>`): the name of the PC, a feature of
//! Windows, a camera, a picture, a language, a repair. The copy checks the word itself and knows nothing but this list.

use super::*;
use std::{os::windows::process::CommandExt, process::Command};

pub(super) struct Order { name: &'static str, fits: fn(&str) -> bool, run: fn(&str) -> bool }

const ALL: [Order; 18] = [
    Order { name: "rename", fits: good_name, run: rename },
    Order { name: "feature-on", fits: word, run: |f| dism(&["/enable-feature", &format!("/featurename:{f}"), "/all"]) },
    Order { name: "feature-off", fits: word, run: |f| dism(&["/disable-feature", &format!("/featurename:{f}")]) },
    Order { name: "capability", fits: |c| word(&c.replace('~', "-")), run: |c| dism(&["/add-capability", &format!("/capabilityname:{c}")]) },
    Order { name: "camera-on", fits: devices::is_camera, run: |id| system("pnputil.exe", &["/enable-device", id]) },
    Order { name: "camera-off", fits: devices::is_camera, run: |id| system("pnputil.exe", &["/disable-device", id]) },
    Order { name: "photo", fits: |t| photo::parts(t).is_some(), run: photo::store },
    Order { name: "language", fits: word, run: |tag| shell("Install-Language -Language $env:FLUENT_A -ErrorAction Stop", &[tag]) },
    Order { name: "repair", fits: |w| repair::KINDS.contains(&w), run: repair::run },
    Order { name: "optimize", fits: |d| repair::fixed(d), run: |d| system("defrag.exe", &[d, "/O"]) },
    Order { name: "user", fits: |w| w == "new", run: |_| users::add() },
    Order { name: "update", fits: |t| wu::agent::ids(t).is_some(), run: wu::agent::run },
    Order { name: "updates", fits: wu::when::known, run: wu::when::set },
    Order { name: "uninstall-update", fits: wu::past::is_kb, run: wu::past::uninstall },
    Order { name: "network", fits: |k| matches!(k, "Public" | "Private"), run: |k| shell("Get-NetConnectionProfile | Set-NetConnectionProfile -NetworkCategory $env:FLUENT_A", &[k]) },
    Order { name: "old-language", fits: word, run: |tag| shell("Set-WinSystemLocale -SystemLocale $env:FLUENT_A", &[tag]) },
    Order { name: "time-server", fits: formats::is_server, run: |s| { system("net.exe", &["start", "w32time"]); system("w32tm.exe", &["/config", &format!("/manualpeerlist:{s},0x9"), "/syncfromflags:manual", "/update"]) } },
    Order { name: "part", fits: |t| parts::known(t).is_some(), run: parts::set },
];

/// Letters, digits, '-', '.' and '_': nothing a program could take for another option.
pub(super) fn word(s: &str) -> bool { (1..=120).contains(&s.len()) && !s.starts_with(['-', '.']) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b)) }

/// A name Windows takes for a PC: up to 15 letters, digits and '-', not only digits.
pub(super) fn good_name(s: &str) -> bool {
    (1..=15).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') && !s.starts_with('-') && !s.ends_with('-') && !s.bytes().all(|b| b.is_ascii_digit())
}

fn rename(name: &str) -> bool { unsafe { SetComputerNameExW(ComputerNamePhysicalDnsHostname, wide(name).as_ptr()) != 0 } }

fn folder() -> String { format!(r"{}\System32", winrust_common::launch::windows_dir().trim_end_matches('\\')) }

/// Runs a program of Windows without a window and waits for it.
pub(super) fn system(exe: &str, args: &[&str]) -> bool {
    Command::new(format!(r"{}\{exe}", folder())).args(args).creation_flags(0x0800_0000).status().is_ok_and(|s| s.success())
}

/// 3010: done, and a restart finishes it.
fn dism(args: &[&str]) -> bool {
    Command::new(format!(r"{}\dism.exe", folder())).args(["/online", "/norestart", "/quiet"]).args(args).creation_flags(0x0800_0000).status().is_ok_and(|s| matches!(s.code(), Some(0 | 3010)))
}

/// One fixed line of PowerShell; what the user gave reaches it only as the variables FLUENT_A, FLUENT_B…, never as part of the line.
pub(crate) fn shell(line: &'static str, given: &[&str]) -> bool {
    let mut c = Command::new(format!(r"{}\WindowsPowerShell\v1.0\powershell.exe", folder()));
    c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &format!("$ErrorActionPreference='Stop'; try {{ {line} }} catch {{ exit 1 }}")]).creation_flags(0x0800_0000);
    for (g, name) in given.iter().zip(["FLUENT_A", "FLUENT_B", "FLUENT_C"]) { c.env(name, g); }
    c.status().is_ok_and(|s| s.success())
}

/// What a fixed line of PowerShell says; empty when it failed.
pub(crate) fn said(line: &'static str) -> String {
    let mut c = Command::new(format!(r"{}\WindowsPowerShell\v1.0\powershell.exe", folder()));
    c.args(["-NoProfile", "-NonInteractive", "-Command", &format!("[Console]::OutputEncoding = [Text.Encoding]::UTF8; {line}")]).creation_flags(0x0800_0000);
    c.output().map(|o| String::from_utf8_lossy(&o.stdout).trim_start_matches('\u{FEFF}').to_string()).unwrap_or_default()
}

/// Asks the elevated copy (Windows asks the user first); `done` is said when it worked.
pub(super) fn ask(name: &'static str, text: String, done: &'static str) {
    std::thread::spawn(move || {
        let share = text.starts_with("share=");
        let said = match security::elevated(&["--order".into(), name.into(), text]) {
            Some(true) => done,
            Some(false) => t!("Windows не смогла это сделать", "Windows could not do it", tw: "Windows 無法完成此動作"),
            None => t!("Отменено", "Cancelled", tw: "已取消"),
        };
        match name {
            "updates" if share => wu::past::SHARING.again(),
            "updates" => update_options::PRODUCTS.again(),
            "uninstall-update" => (wu::past::INSTALLED.again(), wu::RESTART.again()).0,
            "network" => known::KIND.again(),
            _ => again(),
        }
        note(said.into());
    });
}

/// What may have changed is read again.
fn again() {
    programs::FEATURES.again();
    devices::CAMERAS.again();
    people::USERS.again();
}

/// `rust-settings --order <name> <text>`; the exit code says whether it was done.
pub(crate) fn run(args: &[String]) -> i32 {
    let [name, text] = args else { return 2 };
    match ALL.iter().find(|o| o.name == name && (o.fits)(text)) { Some(o) => i32::from(!(o.run)(text)), None => 2 }
}

#[cfg(test)]
#[test]
fn only_known_orders_with_a_fitting_word_are_taken() {
    let order = |a: &str, b: &str| run(&[a.to_string(), b.to_string()]);
    for (a, b) in [("format", "C"), ("rename", "a b"), ("rename", "123"), ("rename", "-x"), ("rename", "a-very-long-computer-name"), ("feature-on", "/x"), ("feature-on", "-x"), ("feature-off", "a b"), ("capability", "a\"b"),
        ("camera-off", "ROOT\\NOT-A-CAMERA"), ("photo", "nothing"), ("language", "el;calc"), ("repair", "disk"), ("optimize", "C:\\x"), ("optimize", "/C"), ("user", "old"), ("update", "all"), ("updates", "pause=9"), ("uninstall-update", "KB1;x"), ("part", "lsass.exe=1"), ("network", "Domain"), ("old-language", "el;x"), ("time-server", "a b")] {
        assert_eq!(order(a, b), 2, "{a} {b}");
    }
    assert!(good_name("My-PC2") && word("Language.TextToSpeech") && !word(""));
    assert_eq!(run(&[]), 2);
}
