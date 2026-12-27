//! Bluetooth & devices: printers, AutoPlay, USB. Personalization: fonts.

use super::*;
use folds::{plain, push, push_with};
use knobs::{Choice, hint, toggle};
use slow::Slow;
use winrust_common::reg;
use windows_sys::Win32::Graphics::Printing::{EnumPrintersW, GetDefaultPrinterW, PRINTER_ENUM_CONNECTIONS, PRINTER_ENUM_LOCAL, PRINTER_INFO_4W, SetDefaultPrinterW};

// ---- printers ----

/// Their names, and which one is the default.
static PRINTERS: Slow<(Vec<String>, String)> = Slow::new(|| unsafe {
    let (mut need, mut count) = (0, 0);
    let which = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
    EnumPrintersW(which, null(), 4, null_mut(), 0, &mut need, &mut count);
    let mut buf = vec![0u64; (need as usize).div_ceil(8)];
    let done = need > 0 && EnumPrintersW(which, null(), 4, buf.as_mut_ptr() as _, need, &mut need, &mut count) != 0;
    let list = if done { std::slice::from_raw_parts(buf.as_ptr() as *const PRINTER_INFO_4W, count as usize) } else { &[] };
    let mut names: Vec<String> = list.iter().filter_map(|p| windows::core::PCWSTR(p.pPrinterName).to_string().ok()).collect();
    names.sort_by_key(|n| n.to_lowercase());
    let (mut b, mut n) = ([0u16; 260], 260);
    let own = if GetDefaultPrinterW(b.as_mut_ptr(), &mut n) != 0 { String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1)]) } else { String::new() };
    (names, own)
});

pub(crate) fn set_printer(name: &str) -> Option<String> {
    let done = unsafe { SetDefaultPrinterW(wide(name).as_ptr()) } != 0;
    PRINTERS.again();
    (!done).then(|| t!("Не удалось выбрать принтер", "Could not choose the printer", tw: "無法選擇印表機").into())
}

pub(super) fn printers() -> Vec<Row> {
    let mut rows = vec![windows(t!("Добавить принтер или сканер", "Add a printer or scanner", tw: "新增印表機或掃描器"), t!("Поиск устройств в параметрах Windows", "The search for devices stays with Windows' own Settings", tw: "於 Windows 設定中搜尋裝置"), "ms-settings:printers"), head(t!("Принтеры", "Printers", tw: "印表機"))];
    match PRINTERS.get() {
        None => rows.push(Row::Info(t!("Загрузка…", "Loading…", tw: "載入中…").into(), String::new())),
        Some((names, _)) if names.is_empty() => rows.push(Row::Info(t!("Нет принтеров", "No printers", tw: "沒有印表機").into(), String::new())),
        Some((names, own)) => for n in names {
            let ui = |what: &str| Cmd::Open("rundll32.exe".into(), format!("printui.dll,PrintUIEntry /{what} /n \"{n}\""));
            let open = t!("Открыть", "Open", tw: "開啟");
            let mut inside = vec![push(t!("Очередь печати", "Print queue", tw: "列印佇列"), open, ui("o"))];
            if n != own { inside.push(push(t!("Принтер по умолчанию", "Default printer", tw: "預設印表機"), t!("Сделать основным", "Set as default", tw: "設為預設值"), Cmd::Printer(n.clone()))); }
            inside.extend([push(t!("Настройки печати", "Printing preferences", tw: "列印喜好設定"), open, ui("e")), push(t!("Свойства принтера", "Printer properties", tw: "印表機內容"), open, ui("p"))]);
            rows.extend(plain(folds::key(&n), false, &n, if n == own { t!("По умолчанию", "Default", tw: "預設") } else { "" }, "\u{E749}", inside));
        },
    }
    rows.extend([
        head(t!("Параметры принтеров", "Printer preferences", tw: "印表機喜好設定")),
        toggle(t!("Разрешить Windows управлять основным принтером", "Let Windows manage my default printer", tw: "允許 Windows 管理我的預設印表機"), t!("Основным станет тот, которым вы печатали последним", "Windows will set it to the one you used most recently", tw: "Windows 會將其設為您最近使用的印表機"), r"Software\Microsoft\Windows NT\CurrentVersion\Windows", "LegacyDefaultPrinterMode", 0, 0),
    ]);
    rows
}

// ---- AutoPlay ----

const HANDLERS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers";
const WAYS: [&str; 4] = ["", "MSTakeNoAction", "MSOpenFolder", "MSPromptEachTime"];

fn ways() -> Vec<String> {
    [t!("Выберите действие", "Choose a default", tw: "選擇預設值"), t!("Ничего не делать", "Take no action", tw: "不執行任何動作"), t!("Открыть папку для просмотра файлов", "Open folder to view files", tw: "開啟資料夾以檢視檔案"), t!("Каждый раз спрашивать", "Ask me every time", tw: "每次都詢問我")].map(String::from).to_vec()
}
fn way(event: &str) -> Option<usize> {
    let now = reg::get_text(&format!(r"HKCU\{HANDLERS}\UserChosenExecuteHandlers\{event}"), "").unwrap_or_default();
    WAYS.iter().position(|w| w.eq_ignore_ascii_case(&now)) // None: a program of the user's
}
fn set_way(event: &str, i: usize) {
    for part in ["UserChosenExecuteHandlers", "EventHandlersDefaultSelection"] {
        let key = format!(r"HKCU\{HANDLERS}\{part}\{event}");
        if i == 0 { reg::delete_value(&key, ""); } else if let Some(w) = WAYS.get(i) { reg::set_text(&key, "", w); }
    }
}
static DRIVE: Choice = Choice { glyph: "\u{E88E}", items: ways, cur: || way("StorageOnArrival"), set: |i| set_way("StorageOnArrival", i) };
static CARD: Choice = Choice { glyph: "\u{E7F1}", items: ways, cur: || way(r"CameraAlternate\ShowPicturesOnArrival"), set: |i| set_way(r"CameraAlternate\ShowPicturesOnArrival", i) };

pub(super) fn autoplay() -> Vec<Row> {
    vec![
        toggle(t!("Автозапуск для всех носителей и устройств", "Use AutoPlay for all media and devices", tw: "所有媒體和裝置都使用自動播放"), "", HANDLERS, "DisableAutoplay", 0, 0),
        head(t!("Действия по умолчанию", "Choose AutoPlay defaults", tw: "選擇自動播放預設值")),
        DRIVE.row(t!("Съёмный накопитель", "Removable drive", tw: "卸除式磁碟機")),
        CARD.row(t!("Карта памяти", "Memory card", tw: "記憶卡")),
    ]
}

pub(super) fn usb() -> Vec<Row> {
    const USB: &str = r"Software\Microsoft\Shell\USB";
    vec![
        toggle(t!("Уведомления о подключении", "Connection notifications", tw: "連線通知"), t!("Сообщать о проблемах с подключением USB-устройств", "Notify me if there are issues connecting to USB devices", tw: "連線至 USB 裝置發生問題時通知我"), USB, "NotifyOnUsbErrors", 1, 1),
        toggle(t!("Уведомление о медленной зарядке", "Show a notification if this PC is charging slowly over USB", tw: "如果此電腦透過 USB 充電緩慢，則顯示通知"), "", USB, "NotifyOnWeakCharger", 1, 1),
    ]
}

// ---- fonts ----

/// The families of this PC.
static FONTS: Slow<Vec<String>> = Slow::new(|| unsafe {
    unsafe extern "system" fn one(lf: *const LOGFONTW, _: *const TEXTMETRICW, _: u32, all: LPARAM) -> i32 {
        unsafe {
            let face = &(*lf).lfFaceName;
            let name = String::from_utf16_lossy(&face[..face.iter().position(|&c| c == 0).unwrap_or(face.len())]);
            if !name.starts_with('@') { (*(all as *mut std::collections::BTreeSet<String>)).insert(name); }
        }
        1
    }
    let mut all = std::collections::BTreeSet::<String>::new();
    let mut any: LOGFONTW = std::mem::zeroed();
    any.lfCharSet = DEFAULT_CHARSET;
    let dc = GetDC(null_mut());
    EnumFontFamiliesExW(dc, &any, Some(one), &mut all as *mut _ as isize, 0);
    ReleaseDC(null_mut(), dc);
    all.into_iter().collect()
});

/// Installs a font for this user, as Windows does: a copy in the user's own fonts folder, its name in the registry.
fn install(hwnd: HWND) -> Option<String> {
    let file = std::path::PathBuf::from(sys::pick_file(hwnd, &format!("{}\0*.ttf;*.otf;*.ttc", t!("Шрифты", "Fonts", tw: "字型")))?);
    let failed = |e: &dyn std::fmt::Display| Some(tf!("Не удалось установить шрифт: {}", "Could not install the font: {}", tw: "無法安裝字型：{}", e));
    let (Some(name), Some(stem), Some(home)) = (file.file_name(), file.file_stem(), std::env::var_os("LOCALAPPDATA")) else { return failed(&"?") };
    let to = std::path::PathBuf::from(home).join(r"Microsoft\Windows\Fonts").join(name);
    if to.exists() { return Some(t!("Этот шрифт уже установлен", "This font is already installed", tw: "已安裝此字型").into()); }
    if let Err(e) = std::fs::create_dir_all(to.parent()?).and_then(|_| std::fs::copy(&file, &to).map(drop)) { return failed(&e); }
    let path = wide(&to.to_string_lossy());
    if unsafe { AddFontResourceW(path.as_ptr()) } == 0 {
        _ = std::fs::remove_file(&to); // our copy: Windows does not take it for a font
        return failed(&t!("это не шрифт", "it is not a font", tw: "這不是字型"));
    }
    reg::set_text(r"HKCU\Software\Microsoft\Windows NT\CurrentVersion\Fonts", &format!("{} (TrueType)", stem.to_string_lossy()), &to.to_string_lossy());
    unsafe { SendNotifyMessageW(HWND_BROADCAST, WM_FONTCHANGE, 0, 0) };
    FONTS.again();
    Some(tf!("Шрифт установлен: {}", "Font installed: {}", tw: "已安裝字型：{}", stem.to_string_lossy()))
}

pub(super) fn fonts() -> Vec<Row> {
    let mut rows = vec![hint(push_with("\u{E8D2}", t!("Добавить шрифт", "Add fonts", tw: "新增字型"), t!("Обзор и установка", "Browse and install fonts", tw: "瀏覽並安裝字型"), Cmd::Run(install)), t!("Файл .ttf, .otf или .ttc; только для вас", "A .ttf, .otf or .ttc file; for you only", tw: ".ttf、.otf 或 .ttc 檔案；僅限您使用"))];
    match FONTS.get() {
        None => rows.push(head(t!("Загрузка…", "Loading…", tw: "載入中…"))),
        Some(all) => {
            rows.push(head(&tf!("Доступные шрифты: {}", "Available fonts: {}", tw: "可用字型：{}", all.len())));
            rows.extend(all.into_iter().map(|f| Row::Info(f, String::new())));
        }
    }
    rows
}
