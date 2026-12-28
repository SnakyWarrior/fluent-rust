//! "Format" for a drive, in place of Windows' old window: the file system, a quick or a full format, a last warning, and then
//! Windows' own Format-Volume with administrator rights. The drive with Windows is refused.
use crate::{ask::{Ask, HWND0, Icon, Page, Tick, button_text, show}, kit::wide, t, tf};
use std::sync::{Arc, Mutex};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, HWND},
    Storage::FileSystem::{GetDiskFreeSpaceExW, GetVolumeInformationW, GetVolumeNameForVolumeMountPointW},
    System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
    UI::{Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW}, WindowsAndMessaging::{IDCANCEL, IDOK, SW_HIDE}},
};

const SYSTEMS: [&str; 3] = ["NTFS", "exFAT", "FAT32"];
const FIRST: i32 = 101;
/// Windows makes no FAT32 larger than this.
const FAT32_MOST: u64 = 32 << 30;
/// The exit code for "another disk is there now".
const CHANGED: u32 = 3;

struct Drive { letter: char, volume: String, label: String, system: String, bytes: u64 }

fn text(b: &[u16]) -> String { String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]) }

fn size(bytes: u64) -> String {
    let mut b = [0u16; 32];
    unsafe { windows_sys::Win32::UI::Shell::StrFormatByteSizeW(bytes as i64, b.as_mut_ptr(), 32) };
    text(&b)
}

fn look(letter: char) -> Option<Drive> {
    let root = wide(&format!("{letter}:\\"));
    let (mut volume, mut label, mut system, mut bytes) = ([0u16; 64], [0u16; 64], [0u16; 32], 0u64);
    unsafe {
        if GetVolumeNameForVolumeMountPointW(root.as_ptr(), volume.as_mut_ptr(), 64) == 0 { return None; }
        // a drive that is not formatted yet has neither
        GetVolumeInformationW(root.as_ptr(), label.as_mut_ptr(), 64, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), system.as_mut_ptr(), 32);
        GetDiskFreeSpaceExW(root.as_ptr(), std::ptr::null_mut(), &mut bytes, std::ptr::null_mut());
    }
    Some(Drive { letter, volume: text(&volume), label: text(&label), system: text(&system), bytes })
}

/// What PowerShell runs: the drive is looked at once more, so a stick changed meanwhile is not touched.
fn script(d: &Drive, system: &str, quick: bool) -> String {
    let (c, full) = (d.letter, if quick { "" } else { " -Full" });
    format!("$ErrorActionPreference='Stop'; try {{ $v=Get-Volume -DriveLetter {c}; if ($v.UniqueId -ne '{}') {{ exit {CHANGED} }}; Format-Volume -DriveLetter {c} -FileSystem {system} -NewFileSystemLabel $v.FileSystemLabel{full} -Force -Confirm:$false | Out-Null }} catch {{ exit 1 }}", d.volume)
}

/// Runs the script as administrator and waits; Windows asks for the rights. Err(None): the user said no.
fn run(command: &str) -> Result<(), Option<String>> {
    let program = wide(&crate::launch::system_program(r"WindowsPowerShell\v1.0\powershell.exe"));
    let (verb, args) = (wide("runas"), wide(&format!("-NoProfile -NonInteractive -WindowStyle Hidden -Command \"{command}\"")));
    unsafe {
        let mut i: SHELLEXECUTEINFOW = std::mem::zeroed();
        (i.cbSize, i.fMask, i.nShow) = (size_of::<SHELLEXECUTEINFOW>() as u32, SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC, SW_HIDE);
        (i.lpVerb, i.lpFile, i.lpParameters) = (verb.as_ptr(), program.as_ptr(), args.as_ptr());
        if ShellExecuteExW(&mut i) == 0 {
            let e = GetLastError();
            return Err((e != windows_sys::Win32::Foundation::ERROR_CANCELLED).then(|| std::io::Error::from_raw_os_error(e as i32).to_string()));
        }
        WaitForSingleObject(i.hProcess, INFINITE);
        let mut code = 1;
        GetExitCodeProcess(i.hProcess, &mut code);
        CloseHandle(i.hProcess);
        match code {
            0 => Ok(()),
            CHANGED => Err(Some(t!("Диск сменился. Ничего не изменено.", "The disk has changed. Nothing was done.").into())),
            _ => Err(Some(t!("Windows не удалось завершить форматирование.", "Windows was unable to complete the format.").into())),
        }
    }
}

fn is_system(letter: char) -> bool { std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).starts_with(letter) }

fn say(h: HWND, icon: Icon, heading: &str, text: &str) {
    let page = Page { icon, heading: heading.into(), text: text.into(), buttons: vec![(IDOK, button_text(IDOK))], default: IDOK, cancel: Some(IDOK), ..Page::default() };
    _ = show(Ask { owner: HWND0(h), title: heading.into(), page, ..Ask::default() });
}

fn choices(d: &Drive) -> Page {
    let name = if d.label.is_empty() { format!("{}:", d.letter) } else { format!("{} ({}:)", d.label, d.letter) };
    let offered = SYSTEMS.iter().zip(FIRST..).filter(|(s, _)| **s != "FAT32" || d.bytes <= FAT32_MOST);
    let mut about = tf!("Ёмкость: {}", "Capacity: {}", size(d.bytes));
    if !d.system.is_empty() { about += &format!("\n{}", tf!("Файловая система сейчас: {}", "File system now: {}", d.system)); }
    Page {
        heading: tf!("Форматировать {}", "Format {}", name), text: about + "\n\n" + t!("Выберите новую файловую систему.", "Choose the new file system."),
        links: offered.map(|(s, id)| (id, s.to_string())).collect(), buttons: vec![(IDCANCEL, button_text(IDCANCEL))],
        default: IDCANCEL, cancel: Some(IDCANCEL), check: Some(t!("Быстрое форматирование", "Quick format").into()), ticked: true, ..Page::default()
    }
}

/// Asks how, warns and formats. True when the drive was formatted.
pub fn ask(h: HWND, letter: char) -> bool {
    let letter = letter.to_ascii_uppercase();
    let title = tf!("Форматировать {}", "Format {}", format!("{letter}:"));
    let Some(d) = look(letter).filter(|_| letter.is_ascii_uppercase() && !is_system(letter)) else {
        say(h, Icon::Error, &title, t!("Этот диск нельзя отформатировать.", "This drive cannot be formatted."));
        return false;
    };
    let Some((id, quick)) = show(Ask { owner: HWND0(h), title: title.clone(), page: choices(&d), ..Ask::default() }) else { return false };
    let Some(system) = usize::try_from(id - FIRST).ok().and_then(|i| SYSTEMS.get(i)) else { return false };
    let warning = Page {
        icon: Icon::Warning, heading: title.clone(),
        text: t!("Форматирование удалит ВСЕ данные на этом диске. Это нельзя отменить.", "Formatting will erase ALL data on this disk. This cannot be undone.").into(),
        buttons: vec![(IDOK, t!("Форматировать", "Format").into()), (IDCANCEL, button_text(IDCANCEL))], default: IDCANCEL, cancel: Some(IDCANCEL), ..Page::default()
    };
    if show(Ask { owner: HWND0(h), title: title.clone(), page: warning, ..Ask::default() }).is_none_or(|a| a.0 != IDOK) { return false; }
    let result = Arc::new(Mutex::new(None));
    let (to, command) = (result.clone(), script(&d, system, quick));
    std::thread::spawn(move || {
        let r = run(&command);
        *to.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
    });
    // it cannot be stopped half way: no button until it is over
    let wait = Page { heading: title.clone(), text: t!("Форматирование…", "Formatting…").into(), progress: Some(0), ..Page::default() };
    let (mut at, mut told, done) = (0, false, result.clone());
    let tick = Box::new(move || {
        let r = done.lock().unwrap_or_else(|e| e.into_inner()).clone();
        at = (at + 5) % 105;
        let Some(r) = r else { return Tick::Progress(at) };
        let (icon, text) = match r {
            Ok(()) => (Icon::Info, t!("Форматирование завершено.", "Format complete.").to_string()),
            Err(why) => (Icon::Error, why.unwrap_or_else(|| t!("Ничего не изменено.", "Nothing was done.").into())),
        };
        if std::mem::replace(&mut told, true) { return Tick::Same; }
        Tick::Page(Page { icon, heading: title.clone(), text, buttons: vec![(IDOK, button_text(IDOK))], default: IDOK, cancel: Some(IDOK), ..Page::default() })
    });
    _ = show(Ask { owner: HWND0(h), title: tf!("Форматировать {}", "Format {}", format!("{letter}:")), page: wait, tick: Some(tick), ..Ask::default() });
    let done = result.lock().unwrap_or_else(|e| e.into_inner());
    matches!(*done, Some(Ok(())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stick(bytes: u64) -> Drive { Drive { letter: 'E', volume: r"\\?\Volume{1}\".into(), label: "it's mine".into(), system: "FAT32".into(), bytes } }

    #[test]
    fn the_command_names_the_very_disk_and_nothing_the_disk_says() {
        let s = script(&stick(1), "exFAT", true);
        assert!(s.contains(r"$v.UniqueId -ne '\\?\Volume{1}\'") && s.contains("-DriveLetter E -FileSystem exFAT"));
        assert!(!s.contains("mine") && !s.contains('"') && !s.contains("-Full"), "a label could end the command: {s}");
        assert!(script(&stick(1), "NTFS", false).contains("-Full"));
    }

    #[test]
    fn fat32_is_offered_only_for_what_windows_can_make() {
        let names = |bytes| choices(&stick(bytes)).links.into_iter().map(|l| l.1).collect::<Vec<_>>();
        assert_eq!(names(16 << 30), ["NTFS", "exFAT", "FAT32"]);
        assert_eq!(names(64 << 30), ["NTFS", "exFAT"]);
        let p = choices(&stick(1));
        assert_eq!((p.default, p.cancel, p.ticked), (IDCANCEL, Some(IDCANCEL), true));
        assert!(is_system(std::env::var("SystemDrive").unwrap().chars().next().unwrap()));
    }
}
