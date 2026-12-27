//! Time & language: the clock, the time zone, the country and how dates are written.

use super::*;
use folds::{plain, push_with};
use knobs::{Choice, hint, switch, toggle};
use std::sync::OnceLock;
use windows_sys::Win32::{Globalization::*, Security::{AdjustTokenPrivileges, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, SE_TIME_ZONE_NAME, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY}, System::{Threading::{GetCurrentProcess, OpenProcessToken}, Time::*}};

fn text(b: &[u16]) -> String { String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]) }

// ---- the time zone ----

/// Every zone Windows knows with the name it shows, west to east. Read once.
fn zones() -> &'static [(String, DYNAMIC_TIME_ZONE_INFORMATION)] {
    static ALL: OnceLock<Vec<(String, DYNAMIC_TIME_ZONE_INFORMATION)>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: Vec<_> = (0..).map_while(|i| unsafe {
            let mut z: DYNAMIC_TIME_ZONE_INFORMATION = std::mem::zeroed();
            (EnumDynamicTimeZoneInformation(i, &mut z) == 0).then_some(z)
        }).map(|z| {
            let key = text(&z.TimeZoneKeyName);
            let shown = sys::string(HKEY_LOCAL_MACHINE, &format!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Time Zones\{key}"), "Display").filter(|s| !s.is_empty());
            (shown.unwrap_or(key), z)
        }).collect();
        all.sort_by(|a, b| b.1.Bias.cmp(&a.1.Bias).then_with(|| a.0.cmp(&b.0)));
        all
    })
}

/// A user may change the zone, but has to say so first.
fn allowed() -> bool {
    unsafe {
        let mut tok = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut tok) == 0 { return false; }
        let mut p: TOKEN_PRIVILEGES = std::mem::zeroed();
        p.PrivilegeCount = 1;
        p.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
        let ok = LookupPrivilegeValueW(null(), SE_TIME_ZONE_NAME, &mut p.Privileges[0].Luid) != 0 && AdjustTokenPrivileges(tok, 0, &p, 0, null_mut(), null_mut()) != 0;
        CloseHandle(tok);
        ok
    }
}

static ZONE: Choice = Choice {
    glyph: "\u{E774}",
    items: || zones().iter().map(|z| z.0.clone()).collect(),
    cur: || unsafe {
        let mut now: DYNAMIC_TIME_ZONE_INFORMATION = std::mem::zeroed();
        GetDynamicTimeZoneInformation(&mut now);
        { let key = text(&now.TimeZoneKeyName); zones().iter().position(|z| text(&z.1.TimeZoneKeyName) == key) }
    },
    set: |i| if let Some((_, z)) = zones().get(i) {
        if allowed() && unsafe { SetDynamicTimeZoneInformation(z) } != 0 {
            unsafe { SendNotifyMessageW(HWND_BROADCAST, WM_TIMECHANGE, 0, 0) };
        } else {
            note(t!("Windows не разрешила сменить часовой пояс", "Windows did not allow changing the time zone", tw: "Windows 不允許變更時區").into());
        }
    },
};

fn now(kind: u32) -> String {
    let mut b = [0u16; 128];
    unsafe {
        if kind == LOCALE_SSHORTTIME { GetTimeFormatEx(null(), TIME_NOSECONDS, null(), null(), b.as_mut_ptr(), 128) } else { GetDateFormatEx(null(), DATE_LONGDATE, null(), null(), b.as_mut_ptr(), 128, null()) };
    }
    text(&b)
}

pub(super) fn date() -> Vec<Row> {
    let mut rows = vec![
        Row::Title(now(LOCALE_SSHORTTIME), now(LOCALE_SLONGDATE), "\u{E823}"),
        hint(switch(t!("Устанавливать время автоматически", "Set time automatically", tw: "自動設定時間"), admin::auto_time, admin::flip_time, "\u{E823}"), t!("Нужны права администратора", "Needs administrator rights", tw: "需要系統管理員權限")),
        ZONE.row(t!("Часовой пояс", "Time zone", tw: "時區")),
        hint(switch(t!("Устанавливать часовой пояс автоматически", "Set time zone automatically", tw: "自動設定時區"), admin::auto_zone, admin::flip_zone, "\u{E81D}"), t!("По местоположению; нужны права администратора", "By your location; needs administrator rights", tw: "依您的位置；需要系統管理員權限")),
        head(t!("Дополнительные параметры", "Additional settings", tw: "其他設定")),
        hint(push_with("\u{E895}", t!("Синхронизировать сейчас", "Sync now", tw: "立即同步"), t!("Синхронизировать", "Sync now", tw: "立即同步"), Cmd::Run(admin::sync)), t!("Сверить часы с сервером времени", "Set the clock by the time server", tw: "依時間伺服器校正時鐘")),
        toggle(t!("Показывать секунды в часах на панели задач", "Show seconds in the taskbar's clock", tw: "在工作列時鐘中顯示秒數"), "", r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowSecondsInSystemClock", 1, 0),
        related(),
        page(more::id("regionlanguage"), t!("Страна, формат даты и времени", "Country, date and time formats", tw: "國家/地區、日期和時間格式")),
    ];
    rows.extend(folds::help("help-time", t!("Дата и время", "Date & time", tw: "日期和時間"), &[]));
    rows
}

// ---- how dates and times are written ----

fn info(kind: u32) -> String {
    let mut b = [0u16; 128];
    unsafe { GetLocaleInfoEx(null(), kind, b.as_mut_ptr(), 128) };
    text(&b)
}
fn set_info(kind: u32, v: &str) {
    if unsafe { SetLocaleInfoW(LOCALE_USER_DEFAULT, kind, wide(v).as_ptr()) } != 0 {
        std::thread::spawn(|| unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, wide("intl").as_ptr() as isize, SMTO_ABORTIFHUNG, 2000, null_mut()) });
    }
}

/// The pattern in use, then the common ones.
fn patterns(kind: u32) -> Vec<String> {
    let common: &[&str] = match kind {
        LOCALE_SSHORTDATE => &["d/M/yyyy", "dd/MM/yyyy", "M/d/yyyy", "dd.MM.yyyy", "dd-MM-yyyy", "yyyy-MM-dd", "yyyy/MM/dd"],
        LOCALE_SLONGDATE => &["dddd, d MMMM yyyy", "d MMMM yyyy", "dddd, MMMM d, yyyy", "MMMM d, yyyy"],
        LOCALE_SSHORTTIME => &["H:mm", "HH:mm", "h:mm tt", "hh:mm tt"],
        _ => &["H:mm:ss", "HH:mm:ss", "h:mm:ss tt", "hh:mm:ss tt"],
    };
    let now = info(kind);
    std::iter::once(now.clone()).chain(common.iter().map(|s| s.to_string()).filter(|s| *s != now)).filter(|s| !s.is_empty()).collect()
}
/// Today, or this moment, written by each pattern.
fn shown(kind: u32) -> Vec<String> {
    patterns(kind).iter().map(|p| {
        let (mut b, p) = ([0u16; 128], wide(p));
        unsafe {
            if matches!(kind, LOCALE_SSHORTTIME | LOCALE_STIMEFORMAT) { GetTimeFormatEx(null(), 0, null(), p.as_ptr(), b.as_mut_ptr(), 128) } else { GetDateFormatEx(null(), 0, null(), p.as_ptr(), b.as_mut_ptr(), 128, null()) };
        }
        text(&b)
    }).collect()
}
macro_rules! written { ($id:ident, $kind:ident, $glyph:literal) => {
    static $id: Choice = Choice { glyph: $glyph, items: || shown($kind), cur: || Some(0), set: |i| if let Some(p) = patterns($kind).get(i) { set_info($kind, p) } };
} }
written!(SHORT_DATE, LOCALE_SSHORTDATE, "\u{E787}");
written!(LONG_DATE, LOCALE_SLONGDATE, "\u{E787}");
written!(SHORT_TIME, LOCALE_SSHORTTIME, "\u{E823}");
written!(LONG_TIME, LOCALE_STIMEFORMAT, "\u{E823}");

static FIRST_DAY: Choice = Choice {
    glyph: "\u{E787}",
    items: || (0..7).map(|d| info(LOCALE_SDAYNAME1 + d)).collect(),
    cur: || info(LOCALE_IFIRSTDAYOFWEEK).parse().ok(),
    set: |i| set_info(LOCALE_IFIRSTDAYOFWEEK, &i.to_string()),
};

/// Every country by the name Windows gives it, with its two letters. Read once.
fn countries() -> &'static [(String, String)] {
    unsafe extern "system" fn one(name: *const u16, all: LPARAM) -> i32 {
        unsafe {
            let mut b = [0u16; 128];
            GetGeoInfoEx(name, GEO_FRIENDLYNAME, b.as_mut_ptr(), 128);
            let code = windows::core::PCWSTR(name).to_string().unwrap_or_default();
            if code.len() == 2 && b[0] != 0 { (*(all as *mut Vec<(String, String)>)).push((text(&b), code)); }
        }
        1
    }
    static ALL: OnceLock<Vec<(String, String)>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: Vec<(String, String)> = vec![];
        unsafe { EnumSystemGeoNames(GEOCLASS_NATION as u32, Some(one), &mut all as *mut _ as isize) };
        all.sort();
        all
    })
}
static COUNTRY: Choice = Choice {
    glyph: "\u{E774}",
    items: || countries().iter().map(|c| c.0.clone()).collect(),
    cur: || {
        let mut b = [0u16; 16];
        unsafe { GetUserDefaultGeoName(b.as_mut_ptr(), 16) };
        let now = text(&b);
        countries().iter().position(|c| c.1 == now)
    },
    set: |i| if let Some(c) = countries().get(i) { unsafe { SetUserGeoName(wide(&c.1).as_ptr()) }; },
};

fn language(tag: &str) -> String {
    let mut b = [0u16; 128];
    unsafe { GetLocaleInfoEx(wide(tag).as_ptr(), LOCALE_SLOCALIZEDDISPLAYNAME, b.as_mut_ptr(), 128) };
    Some(text(&b)).filter(|s| !s.is_empty()).unwrap_or_else(|| tag.into())
}

pub(super) fn region() -> Vec<Row> {
    let mut b = [0u16; 85];
    unsafe { LCIDToLocaleName(GetUserDefaultUILanguage() as u32, b.as_mut_ptr(), 85, 0) };
    let mut rows = vec![
        head(t!("Язык", "Language", tw: "語言")),
        Row::Info(t!("Язык Windows", "Windows display language", tw: "Windows 顯示語言").into(), language(&text(&b))),
    ];
    let list = winrust_common::reg::get_multi(r"HKCU\Control Panel\International\User Profile", "Languages");
    rows.extend(plain("languages", true, t!("Предпочитаемые языки", "Preferred languages", tw: "慣用語言"), t!("Приложения Windows показываются на первом из них, который поддерживают", "Microsoft Store apps will appear in the first supported language in this list", tw: "Microsoft Store 應用程式將以此清單中第一個支援的語言顯示"), "\u{F2B7}",
        list.iter().map(|l| Row::Info(language(l), l.clone())).collect()));
    rows.extend([
        windows(t!("Добавить язык", "Add a language", tw: "新增語言"), t!("Скачивание языка в параметрах Windows", "Downloading one stays with Windows' own Settings", tw: "於 Windows 設定中下載"), "ms-settings:regionlanguage"),
        head(t!("Регион", "Region", tw: "地區")),
        hint(COUNTRY.row(t!("Страна или регион", "Country or region", tw: "國家或地區")), t!("Windows и приложения подбирают по ней местные материалы", "Windows and apps might use it to give you local content", tw: "Windows 和應用程式可能會據此提供當地內容")),
    ]);
    rows.extend(plain("formats", true, t!("Региональный формат", "Regional format", tw: "地區格式"), t!("Так Windows и приложения пишут даты и время", "How Windows and some apps write dates and times", tw: "Windows 和部分應用程式的日期與時間格式"), "\u{E787}", vec![
        FIRST_DAY.row(t!("Первый день недели", "First day of week", tw: "每週的第一天")), SHORT_DATE.row(t!("Краткая дата", "Short date", tw: "簡短日期")), LONG_DATE.row(t!("Полная дата", "Long date", tw: "完整日期")),
        SHORT_TIME.row(t!("Краткое время", "Short time", tw: "簡短時間")), LONG_TIME.row(t!("Полное время", "Long time", tw: "完整時間")),
    ]));
    rows
}

/// Reading changes nothing.
#[cfg(test)]
#[test]
fn the_zone_the_country_and_the_formats_in_use_are_in_their_lists() {
    assert!(zones().len() > 50 && (ZONE.cur)().is_some());
    assert!(countries().len() > 100 && (COUNTRY.cur)().is_some());
    for c in [&SHORT_DATE, &LONG_DATE, &SHORT_TIME, &LONG_TIME, &FIRST_DAY] { assert!(!c.text().is_empty()); }
    assert_eq!((FIRST_DAY.items)().len(), 7);
}
