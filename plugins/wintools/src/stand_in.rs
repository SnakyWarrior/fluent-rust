//! When one of our tools crashes, the program of Windows it stands in for opens in its place.
use crate::redirect;
use std::{os::windows::process::CommandExt, process::Command};
use winrust_common::{crash, launch};

const ASKED: &str = "--windows";

/// The console of Windows a tool stands in for.
const CONSOLES: [(&str, &str); 7] = [("events", "eventvwr.msc"), ("devices", "devmgmt.msc"), ("disks", "diskmgmt.msc"), ("services", "services.msc"), ("tasks", "taskschd.msc"), ("firewall", "wf.msc"), ("shares", "fsmgmt.msc")];
const PROGRAMS: [(&str, &str); 5] = [("notepad", "notepad.exe"), ("calc", "calc.exe"), ("regedit", "regedit.exe"), ("player", "wmplayer.exe"), ("sysinfo", "msinfo32.exe")];

/// The command line that opens Windows' own program instead of `tool`, which was given `rest`; None: Windows has none to open.
fn windows_line(tool: &str, rest: &str) -> Option<String> {
    let console = |file: &str| format!(r#"mmc.exe "{}\{file}""#, launch::system32_dir().trim_end_matches('\\'));
    if let Some((_, exe)) = PROGRAMS.iter().find(|p| p.0 == tool) { return Some(format!("{exe} {rest}")); }
    if redirect::program(tool).is_some() { return Some(format!(r#""{tool}" {rest}"#)); } // Windows started us in its place: as it was asked for
    if tool == "certificates" { return Some(console(if rest.trim() == "machine" { "certlm.msc" } else { "certmgr.msc" })); }
    CONSOLES.iter().find(|c| c.0 == tool).map(|(_, file)| console(file))
}

/// Watches this run of `tool`. Another copy of us starts Windows' program: it can ask for administrator rights and outlives the crash.
pub fn watch(tool: &str) {
    let line = windows_line(tool, redirect::tail(redirect::tail(&redirect::command_line())));
    crash::stand_in(crash::log_file("wintools"), move || {
        let (Some(line), Ok(me)) = (&line, std::env::current_exe()) else { return };
        _ = Command::new(me).arg(ASKED).raw_arg(line).spawn();
    });
}

/// `wintools --windows <command line>`: Windows' own program, past the redirection to us. False: not asked for.
pub fn asked(first: &str) -> bool {
    if first != ASKED { return false; }
    let all = redirect::command_line();
    let line = redirect::tail(redirect::tail(&all));
    let end = line.len() - redirect::tail(line).len();
    if let Some(program) = redirect::program(line[..end].trim().trim_matches('"')) { redirect::pass_through_cmd(&program, line); }
    true
}

#[cfg(test)]
#[test]
fn every_tool_of_windows_has_its_own_to_fall_back_on() {
    for (tool, exe) in PROGRAMS { assert_eq!(windows_line(tool, "").as_deref(), Some(format!("{exe} ").as_str())); }
    for (tool, file) in CONSOLES { assert!(windows_line(tool, "").unwrap().ends_with(&format!(r#"\{file}""#))); }
    assert!(windows_line("certificates", "machine").unwrap().contains("certlm.msc"));
    assert_eq!(windows_line(r"C:\Windows\regedit.exe", "/m").as_deref(), Some(r#""C:\Windows\regedit.exe" /m"#));
    assert_eq!((windows_line("notify", ""), windows_line("environment", "")), (None, None));
    let line = windows_line("events", "").unwrap();
    let end = line.len() - redirect::tail(&line).len();
    assert_eq!(redirect::program(line[..end].trim()).as_deref(), Some("mmc.exe"));
}
