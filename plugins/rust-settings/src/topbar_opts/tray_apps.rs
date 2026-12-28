//! "Other system tray icons": a switch for each program that had an icon there. On: beside the clock; off: under the arrow.
//! The bar keeps the shown ones in `%APPDATA%\topbar-tray.txt` and the hidden ones in `topbar-hide-tray-icons.txt`.

use super::{appdata_dir, reload_topbar};
use crate::*;
use winrust_common::tray_icons as tray;

const SHOWN: &str = "topbar-tray.txt";
const HIDDEN: &str = "topbar-hide-tray-icons.txt";

/// The programs still on this PC: the bar's name of the icon and the program's own.
static APPS: groups::slow::Slow<Vec<(String, String)>> = groups::slow::Slow::new(|| {
    let mut all: Vec<(String, String)> = vec![];
    for one in tray::known() {
        let (key, path) = (tray::key(&one.path), tray::full(&one.path));
        if matches!(key.as_str(), "explorer.exe" | "topbar.exe") || all.iter().any(|a| a.0 == key) || !std::path::Path::new(&path).is_file() { continue; }
        let name = menu::detail::program_name(&path).unwrap_or_else(|| key.trim_end_matches(".exe").into());
        all.push((key, name));
    }
    all.sort_by_key(|a| a.1.to_lowercase());
    all
});

fn read(name: &str) -> Option<String> { std::fs::read_to_string(appdata_dir()?.join(name)).ok() }
fn write(name: &str, text: &str) {
    let done = appdata_dir().is_some_and(|d| std::fs::write(d.join(name), text).is_ok());
    if done { reload_topbar(0) } else { note(t!("Не удалось сохранить", "Could not save it", tw: "無法儲存").into()) }
}

fn shown() -> Vec<String> { read(SHOWN).map(|s| s.lines().map(str::to_string).collect()).or_else(tray::promoted).unwrap_or_default() }

fn flip(_: HWND, key: &str) -> Option<String> {
    let mut now = shown();
    match now.iter().position(|k| k == key) { Some(i) => drop(now.remove(i)), None => now.push(key.into()) }
    write(SHOWN, &now.join("\n"));
    None
}

/// The line of `text` that hides `key`; comments do not count.
fn hides(line: &str, key: &str) -> bool { line.split('#').next().unwrap_or("").trim().eq_ignore_ascii_case(key) }

/// `text` with `key` hidden, or without the lines that hid it.
fn hidden_text(text: &str, key: &str, hide: bool) -> String {
    let mut lines: Vec<&str> = text.lines().filter(|l| !hides(l, key)).collect();
    if hide { lines.push(key); }
    lines.iter().map(|l| format!("{l}\r\n")).collect()
}

fn hide(hwnd: HWND) -> Option<String> {
    let (apps, text) = (APPS.get()?, read(HIDDEN).unwrap_or_default());
    let free: Vec<_> = apps.iter().filter(|a| !text.lines().any(|l| hides(l, &a.0))).collect();
    if free.is_empty() { return None; }
    let i = groups::forms::choose(hwnd, t!("Скрыть значок", "Hide an icon", tw: "隱藏圖示"), t!("Программа", "App", tw: "應用程式"), t!("Скрыть", "Hide", tw: "隱藏"), free.iter().map(|a| a.1.clone()).collect(), 0)?;
    write(HIDDEN, &hidden_text(&text, &free[i].0, true));
    None
}

fn unhide(_: HWND, key: &str) -> Option<String> {
    write(HIDDEN, &hidden_text(&read(HIDDEN).unwrap_or_default(), key, false));
    Some(t!("Значок вернётся, когда программа запустится снова", "The icon comes back when its app starts again", tw: "應用程式再次啟動時圖示會重新出現").into())
}

pub(super) fn rows(all: Row) -> Vec<Row> {
    let every = winrust_common::style::tray_all();
    let mut v = vec![all];
    let Some(apps) = APPS.get() else { return v };
    let (now, text) = (shown(), read(HIDDEN).unwrap_or_default());
    let (gone, here): (Vec<_>, Vec<_>) = apps.into_iter().partition(|a| text.lines().any(|l| hides(l, &a.0)));
    if !every {
        v.extend(here.iter().map(|(key, name)| Row::Check(name.clone(), String::new(), now.contains(key), Cmd::With(flip, key.clone()))));
    }
    v.extend(gone.into_iter().map(|(key, name)| knobs::hint(folds::push_with("\u{ED1A}", &name, t!("Показать", "Show", tw: "顯示"), Cmd::With(unhide, key)), t!("Скрыт совсем", "Hidden completely", tw: "完全隱藏"))));
    if !here.is_empty() {
        v.push(knobs::hint(folds::push_with("\u{ED1A}", t!("Скрыть значок совсем", "Hide an icon completely", tw: "完全隱藏圖示"), t!("Выбрать", "Choose", tw: "選擇"), Cmd::Run(hide)), t!("Его не будет и под стрелкой", "Not even behind the arrow", tw: "也不會出現在箭頭後方")));
    }
    v
}

#[cfg(test)]
#[test]
fn hiding_keeps_the_other_lines_and_comments() {
    let text = "# steam.exe\r\nSteam.exe # games\r\nb.exe\r\n";
    assert_eq!(hidden_text(text, "steam.exe", false), "# steam.exe\r\nb.exe\r\n");
    assert_eq!(hidden_text("b.exe", "a.exe", true), "b.exe\r\na.exe\r\n");
    assert_eq!(hidden_text("a.exe\n", "a.exe", true), "a.exe\r\n");
}
