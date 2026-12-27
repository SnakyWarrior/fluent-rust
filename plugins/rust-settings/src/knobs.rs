//! Plain settings of Windows that have no page module of their own: switches and lists kept by SystemParametersInfo or by a value
//! of the user's registry. A row holds only function pointers, so a value is read again whenever its page is painted.

use super::*;
use std::ffi::c_void;

/// What a drop-down of a plain setting offers.
pub(crate) struct Choice {
    pub(crate) glyph: &'static str,
    pub(crate) items: fn() -> Vec<String>,
    pub(crate) cur: fn() -> Option<usize>,
    pub(crate) set: fn(usize),
}

impl Choice {
    pub(crate) fn text(&self) -> String {
        (self.cur)().and_then(|i| (self.items)().into_iter().nth(i)).unwrap_or_default()
    }
    pub(crate) fn row(&'static self, label: &str) -> Row { Row::Cycle(label.into(), String::new, Op::List(self)) }
}

const KEEP: u32 = SPIF_UPDATEINIFILE | SPIF_SENDCHANGE;

fn get(what: u32) -> Option<u32> {
    let mut v = 0u32;
    (unsafe { SystemParametersInfoW(what, 0, &mut v as *mut u32 as *mut c_void, 0) } != 0).then_some(v)
}

/// The setting is the parameter itself.
fn put(what: u32, v: u32) { unsafe { SystemParametersInfoW(what, v, null_mut(), KEEP) }; }

/// The setting goes in the pointer's place.
fn put_ptr(what: u32, v: u32) { unsafe { SystemParametersInfoW(what, 0, v as usize as *mut c_void, KEEP) }; }

fn is<const GET: u32>() -> Option<bool> { get(GET).map(|v| v != 0) }
fn flip<const GET: u32, const SET: u32>() { if let Some(on) = is::<GET>() { put(SET, (!on) as u32) } }
fn flip_ptr<const GET: u32, const SET: u32>() { if let Some(on) = is::<GET>() { put_ptr(SET, (!on) as u32) } }

pub(crate) fn switch(label: &str, on: fn() -> Option<bool>, flip: fn(), glyph: &'static str) -> Row { Row::Switch(label.into(), on, Op::Act(flip, glyph)) }

/// `row` with a line under its label.
pub(crate) fn hint(row: Row, text: &str) -> Row { Row::Hint(Box::new(row), text.into()) }

const ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";

/// Where the shell and our own programs keep what they read again when they are told that it changed.
const HEARD: [&str; 3] = [ADVANCED, r"Software\Microsoft\Windows\CurrentVersion\Explorer\CabinetState", r"Software\Microsoft\Windows\CurrentVersion\Start"];

pub(crate) fn announce(key: &str) {
    if !HEARD.iter().any(|k| key.starts_with(k)) { return; }
    std::thread::spawn(|| {
        let what = wide("TraySettings");
        unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, what.as_ptr() as isize, SMTO_ABORTIFHUNG, 2000, null_mut()) };
    });
}

/// What a switch writes: "off" of Hidden files is 2, not 0.
pub(crate) fn written(name: &str, v: u32) -> u32 { if name == "Hidden" && v == 0 { 2 } else { v } }

// ---- the mouse ----

pub(crate) fn mouse_speed() -> Option<f32> { get(SPI_GETMOUSESPEED).map(|v| (v.clamp(1, 20) - 1) as f32 / 19.0) }
pub(crate) fn set_mouse_speed(v: f32) { put_ptr(SPI_SETMOUSESPEED, 1 + (v.clamp(0.0, 1.0) * 19.0).round() as u32) }

fn mouse_curve() -> Option<[i32; 3]> {
    let mut v = [0i32; 3];
    (unsafe { SystemParametersInfoW(SPI_GETMOUSE, 0, v.as_mut_ptr() as *mut c_void, 0) } != 0).then_some(v)
}
pub(crate) fn precise() -> Option<bool> { mouse_curve().map(|v| v[2] != 0) }
pub(crate) fn flip_precise() {
    let mut v = if precise() == Some(true) { [0, 0, 0] } else { [6, 10, 1] }; // the thresholds Windows writes with it
    unsafe { SystemParametersInfoW(SPI_SETMOUSE, 0, v.as_mut_ptr() as *mut c_void, KEEP) };
}

pub(crate) static MOUSE_BUTTON: Choice = Choice {
    glyph: "\u{E962}",
    items: || vec![t!("Левая", "Left", tw: "左").into(), t!("Правая", "Right", tw: "右").into()],
    cur: || Some((unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0) as usize),
    set: |i| put(SPI_SETMOUSEBUTTONSWAP, i as u32),
};

const WHEEL_PAGESCROLL: u32 = u32::MAX; // winuser.h
const LINES: [u32; 6] = [1, 3, 5, 10, 20, WHEEL_PAGESCROLL];
pub(crate) static WHEEL: Choice = Choice {
    glyph: "\u{EC8F}",
    items: || LINES.iter().map(|&n| if n == WHEEL_PAGESCROLL { t!("Один экран", "One screen at a time", tw: "一次一個畫面").into() } else { tf!("Строк: {}", "Lines: {}", tw: "行數：{}", n) }).collect(),
    cur: || get(SPI_GETWHEELSCROLLLINES).and_then(|v| LINES.iter().position(|&n| n == v)),
    set: |i| if let Some(&n) = LINES.get(i) { put(SPI_SETWHEELSCROLLLINES, n) },
};

pub(crate) fn hover_wheel() -> Option<bool> { get(SPI_GETMOUSEWHEELROUTING).map(|v| v == MOUSEWHEEL_ROUTING_MOUSE_POS) }
pub(crate) fn flip_hover_wheel() { put_ptr(SPI_SETMOUSEWHEELROUTING, if hover_wheel() == Some(true) { 0 } else { MOUSEWHEEL_ROUTING_MOUSE_POS }) }

// ---- the keyboard ----

pub(crate) static KEY_DELAY: Choice = Choice {
    glyph: "\u{E916}",
    items: || [t!("Короткая", "Short", tw: "短"), t!("Средняя", "Medium", tw: "中"), t!("Длинная", "Long", tw: "長"), t!("Очень длинная", "Very long", tw: "很長")].map(String::from).to_vec(),
    cur: || get(SPI_GETKEYBOARDDELAY).map(|v| v as usize),
    set: |i| put(SPI_SETKEYBOARDDELAY, i.min(3) as u32),
};

const RATES: [u32; 4] = [0, 11, 21, 31];
pub(crate) static KEY_RATE: Choice = Choice {
    glyph: "\u{E765}",
    items: || [t!("Медленно", "Slow", tw: "慢"), t!("Средне", "Medium", tw: "中"), t!("Быстро", "Fast", tw: "快"), t!("Очень быстро", "Very fast", tw: "很快")].map(String::from).to_vec(),
    cur: || get(SPI_GETKEYBOARDSPEED).map(|v| nearest(&RATES, v)),
    set: |i| if let Some(&v) = RATES.get(i) { put(SPI_SETKEYBOARDSPEED, v) },
};

/// The entry of `list` closest to `v`.
fn nearest(list: &[u32], v: u32) -> usize { (0..list.len()).min_by_key(|&i| list[i].abs_diff(v)).unwrap_or(0) }

// ---- windows ----

pub(crate) fn snap() -> Option<bool> { is::<SPI_GETWINARRANGING>() }
pub(crate) fn flip_snap() { flip::<SPI_GETWINARRANGING, SPI_SETWINARRANGING>() }

pub(crate) static ALT_TAB: Choice = Choice {
    glyph: "\u{E7C4}",
    items: || [
        t!("Все вкладки Microsoft Edge", "All tabs in Microsoft Edge", tw: "Microsoft Edge 中的所有索引標籤"), t!("5 последних вкладок", "5 most recent tabs", tw: "5 個最近的索引標籤"),
        t!("3 последние вкладки", "3 most recent tabs", tw: "3 個最近的索引標籤"), t!("Не показывать вкладки", "Don't show tabs", tw: "不顯示索引標籤"),
    ].map(String::from).to_vec(),
    cur: || Some(sys::dword(HKEY_CURRENT_USER, ADVANCED, "MultiTaskingAltTabFilter").unwrap_or(3).min(3) as usize),
    set: |i| if sys::set_hkcu_dword(ADVANCED, "MultiTaskingAltTabFilter", i as u32) { announce(ADVANCED) },
};

// ---- how things look ----

pub(crate) static MODE: Choice = Choice {
    glyph: "\u{E790}",
    items: || [t!("Светлый", "Light", tw: "淺色"), t!("Тёмный", "Dark", tw: "深色"), t!("Другой", "Custom", tw: "自訂")].map(String::from).to_vec(),
    cur: || Some(match (light("AppsUseLightTheme"), light("SystemUsesLightTheme")) { (true, true) => 0, (false, false) => 1, _ => 2 }),
    set: |i| set_mode(i == 0 || i == 2, i == 0), // Custom starts as Windows' own: light apps on a dark system
};
pub(crate) static APPS_MODE: Choice = Choice { glyph: "\u{ECAA}", items: tones, cur: || Some(!light("AppsUseLightTheme") as usize), set: |i| set_mode(i == 0, light("SystemUsesLightTheme")) };
pub(crate) static SYSTEM_MODE: Choice = Choice { glyph: "\u{E7F4}", items: tones, cur: || Some(!light("SystemUsesLightTheme") as usize), set: |i| set_mode(light("AppsUseLightTheme"), i == 0) };

fn tones() -> Vec<String> { vec![t!("Светлый", "Light", tw: "淺色").into(), t!("Тёмный", "Dark", tw: "深色").into()] }
fn light(name: &str) -> bool { sys::dword(HKEY_CURRENT_USER, PERSONALIZE, name).unwrap_or(1) != 0 }
pub(crate) fn set_mode(apps: bool, system: bool) {
    sys::set_hkcu_dword(PERSONALIZE, "AppsUseLightTheme", apps as u32);
    sys::set_hkcu_dword(PERSONALIZE, "SystemUsesLightTheme", system as u32);
    // our own windows go with Windows' choice, as long as they wear its look
    let look = if apps { winrust_common::style::Style::Win11Light } else { winrust_common::style::Style::Win11Dark };
    if winrust_common::style::style().is_win11() && winrust_common::style::style() != look { _ = winrust_common::style::try_set_style(look); }
    sys::announce_theme();
}

pub(crate) fn animations() -> Option<bool> { is::<SPI_GETCLIENTAREAANIMATION>() }
pub(crate) fn flip_animations() { flip_ptr::<SPI_GETCLIENTAREAANIMATION, SPI_SETCLIENTAREAANIMATION>() }
pub(crate) fn cues() -> Option<bool> { is::<SPI_GETKEYBOARDCUES>() }
pub(crate) fn flip_cues() { flip_ptr::<SPI_GETKEYBOARDCUES, SPI_SETKEYBOARDCUES>() }

const SECONDS: [u32; 6] = [5, 7, 15, 30, 60, 300];
pub(crate) static NOTE_TIME: Choice = Choice {
    glyph: "\u{E823}",
    items: || SECONDS.iter().map(|&s| if s < 60 { tf!("{} с", "{} seconds", tw: "{} 秒", s) } else { tf!("{} мин", "{} min", tw: "{} 分鐘", s / 60) }).collect(),
    cur: || get(SPI_GETMESSAGEDURATION).map(|v| nearest(&SECONDS, v)),
    set: |i| if let Some(&s) = SECONDS.get(i) { put_ptr(SPI_SETMESSAGEDURATION, s) },
};

/// Sticky keys, filter keys and toggle keys share their layout: a size, then the flags, whose first bit is "on".
fn help_flags<const GET: u32>() -> Option<[u32; 6]> {
    let size = if GET == SPI_GETFILTERKEYS { 24 } else { 8 };
    let mut v = [0u32; 6];
    v[0] = size;
    (unsafe { SystemParametersInfoW(GET, size, v.as_mut_ptr() as *mut c_void, 0) } != 0).then_some(v)
}
fn helps<const GET: u32>() -> Option<bool> { help_flags::<GET>().map(|v| v[1] & 1 != 0) }
fn flip_help<const GET: u32, const SET: u32>() {
    let Some(mut v) = help_flags::<GET>() else { return };
    v[1] ^= 1;
    unsafe { SystemParametersInfoW(SET, v[0], v.as_mut_ptr() as *mut c_void, KEEP) };
}

pub(crate) fn key_help_rows() -> [Row; 3] {
    [
        hint(switch(t!("Залипание клавиш", "Sticky keys", tw: "相黏鍵"), helps::<SPI_GETSTICKYKEYS>, flip_help::<SPI_GETSTICKYKEYS, SPI_SETSTICKYKEYS>, "\u{E765}"),
            t!("Сочетания клавиш нажимаются по одной клавише", "Press one key at a time for keyboard shortcuts", tw: "一次按一個鍵來使用鍵盤快速鍵")),
        hint(switch(t!("Фильтрация клавиш", "Filter keys", tw: "篩選鍵"), helps::<SPI_GETFILTERKEYS>, flip_help::<SPI_GETFILTERKEYS, SPI_SETFILTERKEYS>, "\u{E71C}"),
            t!("Короткие и повторные нажатия не учитываются", "Ignore brief or repeated keystrokes", tw: "忽略短暫或重複的按鍵")),
        hint(switch(t!("Озвучивание переключений", "Toggle keys", tw: "切換鍵"), helps::<SPI_GETTOGGLEKEYS>, flip_help::<SPI_GETTOGGLEKEYS, SPI_SETTOGGLEKEYS>, "\u{E767}"),
            t!("Звук при нажатии Caps Lock, Num Lock и Scroll Lock", "Play a sound when you press Caps Lock, Num Lock or Scroll Lock", tw: "按下 Caps Lock、Num Lock 或 Scroll Lock 時播放音效")),
    ]
}

/// A switch over a DWORD of the user's registry, with a line under its label unless `text` is empty.
pub(crate) fn toggle(label: &str, text: &str, key: &'static str, name: &'static str, on_when: u32, default: u32) -> Row {
    let row = Row::Toggle { label: label.into(), key, name, on_when, default };
    if text.is_empty() { row } else { hint(row, text) }
}

/// Empties the clipboard and the history Windows keeps of it.
pub(crate) fn clear_clipboard() -> bool {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard};
    let emptied = unsafe { OpenClipboard(null_mut()) != 0 && { let ok = EmptyClipboard() != 0; CloseClipboard(); ok } };
    let _ = windows::ApplicationModel::DataTransfer::Clipboard::ClearHistory();
    emptied
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_between_two_choices_shows_the_closer_one() {
        assert_eq!([0, 5, 6, 30, 31].map(|v| nearest(&RATES, v)), [0, 0, 1, 3, 3]);
        assert_eq!(nearest(&SECONDS, 1000), 5);
    }

    #[test]
    fn hidden_files_are_turned_off_with_windows_own_value() {
        assert_eq!((written("Hidden", 0), written("Hidden", 1), written("HideFileExt", 0)), (2, 1, 0));
    }

    /// Reading changes nothing; every list names the value it stands on.
    #[test]
    fn every_list_knows_its_current_value() {
        for c in [&MOUSE_BUTTON, &KEY_DELAY, &KEY_RATE, &ALT_TAB, &MODE, &APPS_MODE, &SYSTEM_MODE, &NOTE_TIME] {
            let (n, cur) = ((c.items)().len(), (c.cur)());
            assert!(cur.is_none_or(|i| i < n) && (cur.is_none() || !c.text().is_empty()));
        }
        assert!(mouse_speed().is_none_or(|v| (0.0..=1.0).contains(&v)));
        assert!([helps::<SPI_GETSTICKYKEYS>(), helps::<SPI_GETFILTERKEYS>(), helps::<SPI_GETTOGGLEKEYS>()].iter().all(Option::is_some));
    }
}
