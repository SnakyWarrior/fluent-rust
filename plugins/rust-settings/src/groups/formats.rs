//! Time & language: how numbers and money are written, the format of a whole region, the language of old programs, the time server.

use super::*;
use clock::{info, set_info};
use folds::{plain, push_with};
use knobs::{Choice, hint};
use windows_sys::Win32::Globalization::*;

/// The sign in use first, then the usual ones.
fn signs(kind: u32, usual: &[&str]) -> Vec<String> {
    let now = info(kind);
    std::iter::once(now.clone()).chain(usual.iter().filter(|s| **s != now).map(|s| s.to_string())).filter(|s| !s.is_empty()).collect()
}
macro_rules! sign { ($id:ident, $kind:ident, $usual:expr) => {
    static $id: Choice = Choice { glyph: "\u{E8EF}", items: || signs($kind, &$usual).into_iter().map(|s| if s.trim().is_empty() { t!("Пробел", "Space", tw: "空格").into() } else { s }).collect(), cur: || Some(0), set: |i| if let Some(s) = signs($kind, &$usual).get(i) { set_info($kind, s) } };
} }
sign!(DECIMAL, LOCALE_SDECIMAL, [".", ","]);
sign!(THOUSAND, LOCALE_STHOUSAND, [".", ",", "\u{A0}", "’"]);
sign!(MONEY, LOCALE_SCURRENCY, ["€", "$", "£", "¥", "₽", "₴", "zł", "Kč", "CHF", "₺", "₹", "₩", "R$"]);
static MEASURE: Choice = Choice {
    glyph: "\u{ED5E}",
    items: || [t!("Метрическая", "Metric", tw: "公制"), t!("Американская", "U.S.", tw: "美制")].map(String::from).to_vec(),
    cur: || info(LOCALE_IMEASURE).parse().ok(),
    set: |i| set_info(LOCALE_IMEASURE, &i.to_string()),
};
/// Windows' numbers of the two sheets.
const SHEETS: [&str; 2] = ["9", "1"];
static SHEET: Choice = Choice {
    glyph: "\u{E7C3}",
    items: || vec!["A4".into(), "Letter".into()],
    cur: || { let now = info(LOCALE_IPAPERSIZE); SHEETS.iter().position(|s| *s == now) },
    set: |i| if let Some(s) = SHEETS.get(i) { set_info(LOCALE_IPAPERSIZE, s) },
};

fn tag(read: unsafe extern "system" fn(*mut u16, i32) -> i32) -> String {
    let mut b = [0u16; 85];
    unsafe { read(b.as_mut_ptr(), 85) };
    String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(0)])
}
fn place(now: String) -> Option<usize> { tongues::KNOWN.get()?.iter().position(|k| k.0.eq_ignore_ascii_case(&now)) }
fn names() -> Vec<String> { tongues::KNOWN.get().unwrap_or_default().into_iter().map(|k| k.1).collect() }

static REGION: Choice = Choice {
    glyph: "\u{E774}",
    items: names,
    cur: || place(tag(GetUserDefaultLocaleName)),
    set: |i| if let Some((tag, _)) = tongues::KNOWN.get().unwrap_or_default().into_iter().nth(i) {
        std::thread::spawn(move || {
            let done = orders::shell("Set-Culture -CultureInfo $env:FLUENT_A", &[&tag]);
            note(if done { t!("Формат изменён; программы увидят его при следующем запуске", "The format is changed; programs see it the next time they start", tw: "已變更格式；程式下次啟動時生效") } else { t!("Windows не изменила формат", "Windows did not change the format", tw: "Windows 未變更格式") }.into());
        });
    },
};
static OLD: Choice = Choice {
    glyph: "\u{E8D2}",
    items: names,
    cur: || place(tag(GetSystemDefaultLocaleName)),
    set: |i| if let Some((tag, _)) = tongues::KNOWN.get().unwrap_or_default().into_iter().nth(i) { orders::ask("old-language", tag, t!("Изменится после перезагрузки", "It changes after a restart", tw: "重新啟動後生效")) },
};

/// Under the country, over the dates: everything at once.
pub(super) fn whole() -> Row { hint(REGION.row(t!("Формат по региону", "Format of a region", tw: "地區格式")), t!("Даты, числа и деньги сразу", "Dates, numbers and money all at once", tw: "一次設定日期、數字與貨幣")) }

pub(super) fn numbers() -> Vec<Row> {
    let mut rows = plain("numbers", false, t!("Числа и деньги", "Numbers & currency", tw: "數字與貨幣"), t!("Разделители, валюта, меры, бумага", "Separators, currency, measurement, paper", tw: "分隔符號、貨幣、度量單位、紙張"), "\u{E8EF}", vec![
        DECIMAL.row(t!("Десятичный разделитель", "Decimal symbol", tw: "小數點符號")), THOUSAND.row(t!("Разделитель тысяч", "Digit grouping symbol", tw: "數字分位符號")), MONEY.row(t!("Знак валюты", "Currency symbol", tw: "貨幣符號")),
        MEASURE.row(t!("Система мер", "Measurement system", tw: "度量系統")), SHEET.row(t!("Размер бумаги", "Paper size", tw: "紙張大小")),
    ]);
    rows.push(hint(OLD.row(t!("Язык программ без Юникода", "Language for non-Unicode programs", tw: "非 Unicode 程式的語言")), t!("Для старых программ; нужны права администратора и перезагрузка", "For old programs; needs administrator rights and a restart", tw: "用於舊程式；需要系統管理員權限並重新啟動")));
    rows
}

// ---- the time server ----

/// The name of a server: letters, digits, '.' and '-'.
pub(super) fn is_server(s: &str) -> bool { (1..=253).contains(&s.len()) && !s.starts_with(['-', '.']) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b)) }

fn server() -> String {
    let raw = sys::string(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Services\W32Time\Parameters", "NtpServer").unwrap_or_default();
    raw.split([',', ' ']).next().unwrap_or_default().into()
}
fn choose(hwnd: HWND) -> Option<String> {
    let field = winrust_common::kit::form::Field { text: server(), ..forms::line(t!("Сервер", "Server", tw: "伺服器"), "time.windows.com") };
    let v = forms::ask(hwnd, t!("Сервер времени", "Time server", tw: "時間伺服器"), t!("Сохранить", "Save", tw: "儲存"), vec![field], |v| if is_server(v[0].trim()) { Ok(()) } else { Err(t!("Неверный адрес сервера", "Not a server address", tw: "伺服器位址無效").into()) })?;
    orders::ask("time-server", v[0].trim().into(), t!("Сервер времени изменён", "The time server is changed", tw: "已變更時間伺服器"));
    None
}
pub(super) fn time_server() -> Row { hint(push_with("\u{E774}", t!("Сервер времени", "Time server", tw: "時間伺服器"), t!("Изменить", "Change", tw: "變更"), Cmd::Run(choose)), &server()) }

/// Reading changes nothing.
#[cfg(test)]
#[test]
fn the_signs_in_use_come_first_and_servers_are_names() {
    for c in [&DECIMAL, &THOUSAND, &MONEY, &MEASURE] { assert!(!c.text().is_empty()); }
    assert!(is_server("time.windows.com") && !is_server("a b") && !is_server("-x") && !is_server("") && !is_server("x,0x9"));
}
