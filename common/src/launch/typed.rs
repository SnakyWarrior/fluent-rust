//! What a person types into Run: which file it means and with which arguments, what was typed before, and starting it.
use super::{executable_cmdline, program};
use crate::reg;
use std::path::{Path, PathBuf};

pub const HISTORY_MAX: usize = 50;

/// Splits a typed line into (file, arguments) the way the Windows Run box does: a quoted first part is the file;
/// an existing path, a URL or a `shell:` / `ms-settings:` address is taken whole (paths may contain spaces);
/// a drive path goes up to the last space before which something exists (`C:\Program Files\x.exe -y`);
/// otherwise the first word is the program and the rest its arguments.
pub fn split_cmd(line: &str, exists: impl Fn(&str) -> bool) -> (String, String) {
    let line = line.trim();
    if let Some(rest) = line.strip_prefix('"') {
        let (file, args) = rest.split_once('"').unwrap_or((rest, ""));
        return (file.to_string(), args.trim().to_string());
    }
    if has_scheme(line) || exists(line) {
        return (line.to_string(), String::new());
    }
    let there = |file: &str| exists(file) || exists(&format!("{file}.exe"));
    let drive = line.as_bytes().get(1) == Some(&b':');
    let path = line.rmatch_indices(' ').map(|(i, _)| line.split_at(i)).find(|(file, _)| drive && there(file));
    let (file, args) = path.or_else(|| line.split_once(' ')).unwrap_or((line, ""));
    (file.trim_end().to_string(), args.trim().to_string())
}

pub fn has_scheme(line: &str) -> bool {
    line.split_once(':').is_some_and(|(s, _)| s.len() > 1 && s.chars().all(|c| c.is_ascii_alphanumeric() || "-+.".contains(c)))
}

/// A bare Control Panel applet ("mmsys.cpl") goes to control.exe, which finds it in System32 and hosts it the way the
/// Windows Run box does; opened directly by name the shell does not find it (#263). Anything else is left alone.
pub fn control_applet(file: String, args: String) -> (String, String) {
    if file.len() > 4 && file.to_ascii_lowercase().ends_with(".cpl") && !file.contains(['\\', '/', ':']) {
        let args = if args.is_empty() { file } else { format!("{file} {args}") };
        return ("control.exe".into(), args);
    }
    (file, args)
}

/// Expands %VARIABLES% (unknown ones stay as typed).
pub fn expand(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(a) = rest.find('%') {
        out.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        match after.find('%') {
            Some(b) if b > 0 && std::env::var(&after[..b]).is_ok() => {
                out.push_str(&std::env::var(&after[..b]).unwrap());
                rest = &after[b + 1..];
            }
            _ => {
                out.push('%');
                rest = after;
            }
        }
    }
    out + rest
}

fn history_file() -> Option<PathBuf> {
    // per user (it is what this person typed), not the shared ProgramData
    std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("WinRust").join("run-history.txt"))
}

pub fn history() -> Vec<String> {
    history_file().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default().lines().filter(|l| !l.trim().is_empty()).map(String::from).collect()
}

/// `line` moved to the top of `list` (no duplicates, any case), at most HISTORY_MAX kept.
pub fn remember_in(list: &mut Vec<String>, line: &str) {
    let line = line.trim();
    list.retain(|l| !l.eq_ignore_ascii_case(line));
    list.insert(0, line.to_string());
    list.truncate(HISTORY_MAX);
}

pub fn remember(line: &str) {
    let mut h = history();
    remember_in(&mut h, line);
    if let Some(f) = history_file() {
        let _ = std::fs::create_dir_all(f.parent().unwrap());
        let _ = std::fs::write(f, h.join("\n"));
    }
}

/// The program a bare name means: one on the PATH, else one that registered itself ("chrome", "winword").
fn find(name: &str) -> Option<String> {
    use windows_sys::Win32::Storage::FileSystem::SearchPathW;
    if name.contains(['\\', '/', ':']) {
        return [name.to_string(), format!("{name}.exe")].into_iter().find(|f| f.to_ascii_lowercase().ends_with(".exe") && Path::new(f).is_file());
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let mut b = [0u16; 1024];
    let n = unsafe { SearchPathW(std::ptr::null(), wide(name).as_ptr(), wide(".exe").as_ptr(), b.len() as u32, b.as_mut_ptr(), std::ptr::null_mut()) } as usize;
    if n > 0 && n < b.len() { return Some(String::from_utf16_lossy(&b[..n])).filter(|f| f.to_ascii_lowercase().ends_with(".exe")); }
    let exe = if name.to_ascii_lowercase().ends_with(".exe") { name.to_string() } else { format!("{name}.exe") };
    ["HKCU", "HKLM"].iter().find_map(|root| reg::get_text(&format!(r"{root}\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{exe}"), "")).map(|p| expand(p.trim_matches('"'))).filter(|p| Path::new(p).is_file())
}

/// Starts what was typed with the rights of the user. False: there is no such thing.
pub fn run(line: &str) -> bool {
    let (file, args) = split_cmd(&expand(line), |p| Path::new(p).exists());
    let (file, args) = control_applet(file, args);
    if file.is_empty() { return false; }
    if let Some(exe) = find(&file) { return executable_cmdline(Path::new(&exe), &args); }
    // a file with a path that is not there would only open a window of Explorer
    if !has_scheme(&file) && file.contains(['\\', '/']) && !Path::new(&file).exists() { return false; }
    args.is_empty() && (has_scheme(&file) || file.contains(['\\', '/', '.'])) && program(&file)
}

#[cfg(test)]
#[test]
fn a_bare_name_finds_its_program_and_nonsense_starts_nothing() {
    assert!(find("cmd").is_some_and(|p| p.to_ascii_lowercase().ends_with(r"\cmd.exe")) && find("notepad.exe").is_some());
    assert!(find("no-such-program-here").is_none());
    for line in ["", "  ", r"Z:\no\such file.txt", "no-such-program-here", "no-such-program-here /x"] { assert!(!run(line), "{line}"); }
}
