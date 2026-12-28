//! System: Troubleshoot. Windows took its own troubleshooters away; these do what they did, one button each.

use super::*;
use folds::push_with;
use knobs::hint;
use orders::system;

pub(super) const KINDS: [&str; 7] = ["net", "sound", "print", "bluetooth", "update", "files", "point"];

/// Stops the services in turn and starts them again from the last.
fn restart(names: &[&str]) -> bool {
    for n in names { system("net.exe", &["stop", n, "/y"]); } // one that is not running is fine too
    names.iter().rev().fold(true, |ok, n| system("net.exe", &["start", n]) && ok)
}

/// Empties a folder of Windows whose content Windows makes again.
fn empty(folder: &str) {
    let folder = format!(r"{}\{folder}", winrust_common::launch::windows_dir().trim_end_matches('\\'));
    for f in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let is_dir = f.file_type().is_ok_and(|t| t.is_dir()); // a link counts as neither: only the link goes
        _ = if is_dir { std::fs::remove_dir_all(f.path()) } else { std::fs::remove_file(f.path()) };
    }
}

/// In the elevated copy.
pub(super) fn run(what: &str) -> bool {
    match what {
        "net" => {
            let cache = system("ipconfig.exe", &["/flushdns"]);
            system("ipconfig.exe", &["/renew"]); // fails for a PC with a fixed address
            cache
        }
        "sound" => restart(&["audiosrv", "AudioEndpointBuilder"]),
        "print" => {
            system("net.exe", &["stop", "spooler", "/y"]);
            empty(r"System32\spool\PRINTERS");
            system("net.exe", &["start", "spooler"])
        }
        "bluetooth" => restart(&["bthserv"]),
        "update" => {
            for s in ["wuauserv", "bits"] { system("net.exe", &["stop", s, "/y"]); }
            empty(r"SoftwareDistribution\Download");
            system("net.exe", &["start", "bits"]) && system("net.exe", &["start", "wuauserv"])
        }
        "files" => system("dism.exe", &["/online", "/cleanup-image", "/restorehealth", "/quiet"]) & system("sfc.exe", &["/scannow"]),
        "point" => orders::shell("Checkpoint-Computer -Description 'Fluent Rust' -RestorePointType MODIFY_SETTINGS -WarningAction Stop", &[]),
        _ => false,
    }
}

pub(super) fn start(_: HWND, what: &str) -> Option<String> {
    let done = if what == "point" { t!("Точка восстановления создана", "The restore point is made", tw: "已建立還原點") } else { t!("Готово", "Done", tw: "完成") };
    orders::ask("repair", what.into(), done);
    Some(if what == "files" { t!("Проверка файлов Windows идёт в фоне, до получаса…", "Checking Windows' files in the background, up to half an hour…", tw: "正在背景檢查 Windows 檔案，最長約半小時…") } else { t!("Исправление…", "Working on it…", tw: "處理中…") }.into())
}

fn fix(what: &'static str, glyph: &'static str, name: &str, about: &str) -> Row {
    let run = t!("Запустить", "Run", tw: "執行");
    hint(push_with(glyph, name, run, if what == "print" { Cmd::SureWith(start, what.into()) } else { Cmd::With(start, what.into()) }), about)
}

pub(super) fn update() -> Row {
    fix("update", "\u{E90F}", t!("Сбросить компоненты обновления", "Reset the update components", tw: "重設更新元件"), t!("Помогает, когда обновление застряло или всё время не ставится", "Helps when an update is stuck or keeps failing", tw: "更新卡住或一直失敗時很有幫助"))
}

pub(super) fn files() -> Row {
    fix("files", "\u{E90F}", t!("Исправить файлы Windows", "Repair Windows' files", tw: "修復 Windows 檔案"), t!("Проверяет системные файлы и заменяет повреждённые; ваши файлы не затрагиваются", "Checks the system files and replaces damaged ones; your files are not touched", tw: "檢查系統檔案並取代損毀的檔案；不會變更您的檔案"))
}

pub(super) fn point() -> Row {
    fix("point", "\u{E81C}", t!("Создать точку восстановления", "Make a restore point", tw: "建立還原點"), t!("Нужна включённая защита системы; не чаще раза в сутки", "Needs System Protection to be on; once a day at most", tw: "需要開啟系統保護；一天最多一次"))
}

pub(super) fn rows() -> Vec<Row> {
    let mut rows = vec![
        head(t!("Чаще всего", "Most frequent", tw: "最常用")),
        fix("net", "\u{E774}", t!("Сеть и Интернет", "Network and Internet", tw: "網路和網際網路"), t!("Забывает старые адреса сайтов и запрашивает адрес сети заново", "Forgets old addresses of sites and asks the network for a new address", tw: "清除舊的網站位址並向網路重新取得位址")),
        fix("sound", "\u{E767}", t!("Звук", "Audio", tw: "音訊"), t!("Перезапускает службу звука", "Starts the sound service again", tw: "重新啟動音效服務")),
        fix("print", "\u{E749}", t!("Принтер", "Printer", tw: "印表機"), t!("Очищает очередь печати и перезапускает её; нажмите дважды", "Empties the print queue and starts it again; press twice", tw: "清空列印佇列並重新啟動；請按兩次")),
        head(t!("Другие", "Other", tw: "其他")),
        fix("bluetooth", "\u{E702}", "Bluetooth", t!("Перезапускает службу Bluetooth", "Starts the Bluetooth service again", tw: "重新啟動藍牙服務")),
        fix("update", "\u{E895}", t!("Центр обновления Windows", "Windows Update", tw: "Windows Update"), t!("Удаляет загруженные обновления, чтобы скачать их заново", "Removes downloaded updates so that they are downloaded again", tw: "移除已下載的更新以便重新下載")),
        files(),
    ];
    rows.extend(folds::help("help-repair", t!("Устранение неполадок", "Troubleshoot", tw: "疑難排解"), &[]));
    rows
}

/// "C:", when it is a drive inside this PC.
pub(super) fn fixed(d: &str) -> bool { matches!(d.as_bytes(), [c @ b'A'..=b'Z', b':'] if power::drives().iter().any(|x| x.0 as u32 == u32::from(*c))) }

/// A button for each drive: trims an SSD, puts the pieces of files together on a hard disk, as Windows decides for it.
pub(super) fn drives() -> Vec<Row> {
    power::drives().iter().map(|x| format!("{}:", x.0)).map(|d| {
        let optimize = |_: HWND, d: &str| { orders::ask("optimize", d.into(), t!("Диск оптимизирован", "The drive is optimized", tw: "磁碟機已最佳化")); Some(t!("Windows оптимизирует диск…", "Windows is optimizing the drive…", tw: "Windows 正在最佳化磁碟機…").into()) };
        folds::push(&tf!("Оптимизация диска {}", "Optimize drive {}", tw: "最佳化磁碟機 {}", d), t!("Оптимизировать", "Optimize", tw: "最佳化"), Cmd::With(optimize, d.clone()))
    }).collect()
}
