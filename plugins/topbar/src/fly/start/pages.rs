//! The pages of Settings as Search finds them, by the names people look for (the list is Rusty Windows', MIT).

use super::*;
use winrust_common::apps::{Query, score_query};

/// Name, address and picture.
type Page = (&'static str, &'static str, &'static str);

fn pages() -> [Page; 36] {
    [
        (t!("Параметры", "Settings", tw: "設定"), "", "\u{E713}"),
        (t!("Параметры дисплея", "Display settings", tw: "顯示設定"), "display", "\u{E7F4}"),
        (t!("Параметры звука", "Sound settings", tw: "音效設定"), "sound", "\u{E767}"),
        (t!("Bluetooth и устройства", "Bluetooth & devices", tw: "藍牙與裝置"), "bluetooth", "\u{E702}"),
        (t!("Параметры Wi-Fi", "Wi-Fi settings", tw: "Wi-Fi 設定"), "network-wifi", "\u{E701}"),
        (t!("Сеть и Интернет", "Network & internet", tw: "網路和網際網路"), "network", "\u{E774}"),
        (t!("Персонализация", "Personalization", tw: "個人化"), "personalization", "\u{E771}"),
        (t!("Фон", "Background", tw: "背景"), "personalization-background", "\u{E91B}"),
        (t!("Цвета", "Colors", tw: "色彩"), "colors", "\u{E790}"),
        (t!("Темы", "Themes", tw: "佈景主題"), "themes", "\u{E771}"),
        (t!("Экран блокировки", "Lock screen", tw: "鎖定畫面"), "lockscreen", "\u{E72E}"),
        (t!("Параметры панели задач", "Taskbar settings", tw: "工作列設定"), "taskbar", "\u{E90E}"),
        (t!("Параметры «Пуска»", "Start settings", tw: "開始設定"), "personalization-start", "\u{E782}"),
        (t!("Установленные приложения", "Installed apps", tw: "已安裝的應用程式"), "appsfeatures", "\u{E71D}"),
        (t!("Приложения по умолчанию", "Default apps", tw: "預設應用程式"), "defaultapps", "\u{E7AC}"),
        (t!("Автозагрузка", "Startup apps", tw: "啟動應用程式"), "startupapps", "\u{E7B5}"),
        (t!("Учётные записи", "Accounts", tw: "帳戶"), "accounts", "\u{E77B}"),
        (t!("Варианты входа", "Sign-in options", tw: "登入選項"), "signinoptions", "\u{E8D7}"),
        (t!("Дата и время", "Date & time", tw: "日期和時間"), "dateandtime", "\u{E787}"),
        (t!("Язык и регион", "Language & region", tw: "語言與地區"), "regionlanguage", "\u{E775}"),
        (t!("Игры", "Gaming", tw: "遊戲"), "gaming", "\u{E7FC}"),
        (t!("Игровой режим", "Game Mode", tw: "遊戲模式"), "gaming-gamemode", "\u{E7FC}"),
        (t!("Конфиденциальность и защита", "Privacy & security", tw: "隱私權與安全性"), "privacy", "\u{EA18}"),
        (t!("Безопасность Windows", "Windows Security", tw: "Windows 安全性"), "windowsdefender", "\u{EA18}"),
        (t!("Центр обновления Windows", "Windows Update", tw: "Windows Update"), "windowsupdate", "\u{E895}"),
        (t!("Память", "Storage", tw: "儲存體"), "storagesense", "\u{EDA2}"),
        (t!("Питание и батарея", "Power & battery", tw: "電源與電池"), "powersleep", "\u{E7E8}"),
        (t!("Экономия заряда", "Battery saver", tw: "省電模式"), "batterysaver", "\u{E863}"),
        (t!("Уведомления", "Notifications", tw: "通知"), "notifications", "\u{EA8F}"),
        (t!("Фокусировка", "Focus", tw: "專注"), "focus", "\u{E823}"),
        (t!("Параметры мыши", "Mouse settings", tw: "滑鼠設定"), "mousetouchpad", "\u{E962}"),
        (t!("Параметры клавиатуры", "Keyboard settings", tw: "鍵盤設定"), "typing", "\u{E765}"),
        (t!("Принтеры и сканеры", "Printers & scanners", tw: "印表機和掃描器"), "printers", "\u{E749}"),
        (t!("О компьютере", "About your PC", tw: "關於您的電腦"), "about", "\u{E946}"),
        (t!("Ночной свет", "Night light", tw: "夜間光線"), "nightlight", "\u{F08C}"),
        (t!("Многозадачность", "Multitasking", tw: "多工"), "multitasking", "\u{E7C4}"),
    ]
}

/// The pages whose names fit what is typed, best first.
pub(super) fn found(q: &str) -> Vec<AppEntry> {
    if q.is_empty() { return Vec::new(); }
    let q = Query::new(q);
    let mut v: Vec<(u8, Page)> = pages().into_iter().filter_map(|p| Some((score_query(&p.0.to_lowercase(), "", &q)?, p))).collect();
    v.sort_by_key(|p| p.0);
    v.into_iter().map(|(_, p)| AppEntry { found: Found::Setting, ..AppEntry::new(p.0.to_string(), wide(&format!("ms-settings:{}", p.1)), true) }).collect()
}

/// The picture of the page at `path`.
pub(in crate::fly) fn page_glyph(path: &str) -> &'static str {
    let at = path.trim_start_matches("ms-settings:");
    pages().iter().find(|p| p.1 == at).map_or("\u{E713}", |p| p.2)
}

#[cfg(test)]
#[test]
fn a_page_is_found_by_any_of_its_words_and_leads_with_the_nearest() {
    let first = |q: &str| found(q).first().map(|a| a.path_str.clone());
    // in whatever language the test runs
    for (name, at, _) in pages().into_iter().filter(|p| ["display", "windowsupdate", "about"].contains(&p.1)) {
        let last = name.split(' ').next_back().unwrap().to_lowercase();
        assert_eq!(first(&name.to_lowercase()), Some(format!("ms-settings:{at}")));
        assert!(found(&last).iter().any(|a| a.path_str == format!("ms-settings:{at}")), "{name}");
    }
    assert_eq!(first("zzz"), None);
    let mut at: Vec<&str> = pages().iter().map(|p| p.1).collect();
    at.sort_unstable(); at.dedup();
    assert_eq!(at.len(), pages().len());
}
