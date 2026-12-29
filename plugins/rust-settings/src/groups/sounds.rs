//! Sound › Sounds of Windows: the scheme, and the sound of every event, as the old Sound window has them.

use super::*;
use folds::{plain, push};
use knobs::{Choice, hint, switch};
use winrust_common::reg;

const ROOT: &str = r"HKCU\AppEvents\Schemes";
const APPS: &str = r"HKCU\AppEvents\Schemes\Apps";

fn last(key: &str) -> &str { key.rsplit('\\').next().unwrap_or(key) }
/// The keys under one, each whole.
fn under(key: &str) -> Vec<String> { reg::subkeys(key).into_iter().map(|k| format!(r"{key}\{k}")).collect() }

/// A name Windows keeps as "@file.dll,-number", in its own language.
fn said(raw: String) -> String {
    if !raw.starts_with('@') { return raw; }
    let mut b = [0u16; 256];
    if unsafe { windows_sys::Win32::UI::Shell::SHLoadIndirectString(wide(&raw).as_ptr(), b.as_mut_ptr(), 256, null()) } < 0 { return String::new(); }
    String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(0)])
}
fn named(key: &str) -> Option<String> { ["DispFileName", ""].into_iter().filter_map(|v| reg::get_text(key, v)).map(said).find(|s| !s.is_empty()) }

/// Key and name of the schemes.
fn schemes() -> Vec<(String, String)> {
    under(&format!(r"{ROOT}\Names")).into_iter().map(|k| (last(&k).to_string(), named(&k).unwrap_or_else(|| last(&k).into()))).collect()
}

/// Every event of every program: its key.
fn events() -> Vec<String> { under(APPS).iter().flat_map(|app| under(app)).collect() }

static SCHEME: Choice = Choice {
    glyph: "\u{E767}",
    items: || schemes().into_iter().map(|s| s.1).collect(),
    cur: || { let now = reg::get_text(ROOT, "")?; schemes().iter().position(|s| s.0.eq_ignore_ascii_case(&now)) },
    set: |i| if let Some((scheme, _)) = schemes().get(i) {
        for e in events() { _ = reg::set_str_err(&format!(r"{e}\.Current"), "", &reg::get_text(&format!(r"{e}\{scheme}"), "").unwrap_or_default(), true); }
        reg::set_text(ROOT, "", scheme);
    },
};

fn file(event: &str) -> String { reg::get_text(&format!(r"{event}\.Current"), "").unwrap_or_default() }

fn listen(_: HWND, event: &str) -> Option<String> {
    use windows::{Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_NODEFAULT}, core::HSTRING};
    let mut b = [0u16; 512];
    unsafe {
        windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW(wide(&file(event)).as_ptr(), b.as_mut_ptr(), 512);
        let path = String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(0)]);
        // a bare name is one of Windows' own
        let path = if path.contains('\\') { path } else { format!(r"{}\Media\{path}", winrust_common::launch::windows_dir()) };
        (!PlaySoundW(&HSTRING::from(path), None, SND_FILENAME | SND_ASYNC | SND_NODEFAULT).as_bool()).then(|| t!("Этот звук не воспроизводится", "This sound cannot be played", tw: "無法播放此音效").into())
    }
}

fn put(event: &str, path: &str) -> Option<String> {
    reg::set_str_err(&format!(r"{event}\.Current"), "", path, true).is_err().then(|| t!("Не удалось изменить звук", "Could not change the sound", tw: "無法變更音效").into())
}
fn choose(hwnd: HWND, event: &str) -> Option<String> {
    let folder = std::path::Path::new(&winrust_common::launch::windows_dir()).join("Media");
    let picked = winrust_picker::file_in(hwnd, Some(&folder), &format!("{}|*.wav", t!("Звуки", "Sounds", tw: "音效")))?;
    put(event, &picked.to_string_lossy())
}

/// The row of Themes.
pub(super) fn scheme() -> Row { hint(SCHEME.row(t!("Звуки", "Sounds", tw: "音效")), t!("Звуковая схема Windows", "The sound scheme of Windows", tw: "Windows 音效配置")) }

fn startup() -> Option<bool> { admin::start_sound() }

pub(super) fn rows() -> Vec<Row> {
    let mut rows = vec![
        hint(SCHEME.row(t!("Звуковая схема", "Sound scheme", tw: "音效配置")), t!("Звуки Windows и программ", "The sounds of events in Windows and programs", tw: "Windows 與程式事件的音效")),
        hint(switch(t!("Мелодия запуска Windows", "Play Windows Startup sound", tw: "播放 Windows 啟動音效"), startup, admin::flip_start_sound, "\u{E7E8}"), t!("Нужны права администратора", "Needs administrator rights", tw: "需要系統管理員權限")),
    ];
    for app in under(APPS) {
        let title = named(&app).unwrap_or_else(|| last(&app).into());
        let mut mine: Vec<(String, String)> = under(&app).into_iter().filter_map(|e| Some((named(&format!(r"HKCU\AppEvents\EventLabels\{}", last(&e)))?, e))).collect();
        mine.sort_by(|a, b| unsafe { windows_sys::Win32::UI::Shell::StrCmpLogicalW(wide(&a.0).as_ptr(), wide(&b.0).as_ptr()) }.cmp(&0)); // "Alarm 2" before "Alarm 10"
        if mine.is_empty() { continue; }
        rows.push(head(&if last(&app) == ".Default" { "Windows".into() } else { title }));
        for (name, event) in mine {
            let now = file(&event);
            let line = if now.is_empty() { t!("Без звука", "No sound", tw: "無音效").into() } else { last(&now).to_string() };
            let mut inside = vec![];
            if !now.is_empty() { inside.push(push(t!("Прослушать", "Listen to it", tw: "聆聽"), t!("Послушать", "Listen", tw: "聆聽"), Cmd::With(listen, event.clone()))); }
            inside.push(push(t!("Другой звук", "Another sound", tw: "其他音效"), t!("Обзор", "Browse", tw: "瀏覽"), Cmd::With(choose, event.clone())));
            if !now.is_empty() { inside.push(push(t!("Не воспроизводить ничего", "Play nothing", tw: "不播放音效"), t!("Убрать", "Clear", tw: "清除"), Cmd::With(|_, e| put(e, ""), event.clone()))); }
            rows.extend(plain(folds::key(&event), false, &name, &line, if now.is_empty() { "\u{E74F}" } else { "\u{E767}" }, inside));
        }
    }
    rows
}

/// Reading changes nothing.
#[cfg(test)]
#[test]
fn schemes_and_events_have_names() {
    assert!(schemes().iter().any(|s| s.0 == ".Default" && s.1 != ".Default") && events().len() > 20 && schemes().iter().all(|s| !s.1.is_empty()));
    assert_eq!(said("Plain".into()), "Plain");
    assert!((SCHEME.cur)().is_none_or(|i| i < (SCHEME.items)().len()));
}
