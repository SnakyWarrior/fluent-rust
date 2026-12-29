//! System › For developers: what its cards hold besides the switches of the page.

use super::*;
use folds::plain;
use knobs::{Choice, hint, switch, toggle};
use winrust_common::reg;

const STARTUP: &str = r"HKCU\Console\%%Startup";
/// The console and the terminal of each choice, as Windows names them.
const TERMINALS: [(&str, &str); 3] = [
    ("{00000000-0000-0000-0000-000000000000}", "{00000000-0000-0000-0000-000000000000}"),
    ("{B23D10C0-E52E-411E-9D5B-C09FDF709C7D}", "{B23D10C0-E52E-411E-9D5B-C09FDF709C7D}"),
    ("{2EACA947-7F5F-4CFA-BA87-8F7FBEEFBE69}", "{E12CFF52-A866-4C77-9A90-F570A7AA2C6B}"),
];
static TERMINAL: Choice = Choice {
    glyph: "\u{E756}",
    items: || vec![t!("Пусть решает Windows", "Let Windows decide", tw: "讓 Windows 決定").into(), t!("Узел консоли Windows", "Windows Console Host", tw: "Windows 主控台主機").into(), t!("Терминал Windows", "Windows Terminal", tw: "Windows 終端機").into()],
    cur: || { let now = reg::get_text(STARTUP, "DelegationTerminal").unwrap_or_else(|| TERMINALS[0].1.into()); TERMINALS.iter().position(|t| t.1.eq_ignore_ascii_case(&now)) },
    set: |i| if let Some((console, terminal)) = TERMINALS.get(i) { reg::set_text(STARTUP, "DelegationConsole", console); reg::set_text(STARTUP, "DelegationTerminal", terminal); },
};

static SUDO: Choice = Choice {
    glyph: "\u{EA18}",
    items: || [t!("Выключен", "Off", tw: "關閉"), t!("В новом окне", "In a new window", tw: "在新視窗中"), t!("Без ввода", "With input disabled", tw: "停用輸入"), t!("В том же окне", "Inline", tw: "內嵌")].map(String::from).to_vec(),
    cur: admin::sudo,
    set: admin::set_sudo,
};

const SHELL: &str = r"HKCU\Software\Microsoft\PowerShell\1\ShellIds\Microsoft.PowerShell";
/// Scripts written here run; those from the internet only when they are signed.
fn scripts() -> Option<bool> { Some(reg::get_text(SHELL, "ExecutionPolicy").is_some_and(|p| ["remotesigned", "unrestricted", "bypass"].contains(&p.to_lowercase().as_str()))) }
fn flip_scripts() { if scripts() == Some(true) { reg::delete_value(SHELL, "ExecutionPolicy"); } else { reg::set_text(SHELL, "ExecutionPolicy", "RemoteSigned"); } }

pub(super) fn rows() -> Vec<Row> {
    let mut rows = vec![
        hint(TERMINAL.row(t!("Терминал", "Terminal", tw: "終端機")), t!("Где открываются программы командной строки", "The app that hosts command-line programs", tw: "用於裝載命令列程式的應用程式")),
        hint(SUDO.row(t!("Команда sudo", "Enable sudo", tw: "啟用 sudo")), t!("Запуск команд от имени администратора из обычной строки; нужны права администратора", "Run elevated commands from an unelevated console; needs administrator rights", tw: "從一般主控台執行系統管理員命令；需要系統管理員權限")),
        hint(switch(t!("Длинные пути к файлам", "Enable long paths", tw: "啟用長路徑"), admin::long_paths, admin::flip_long_paths, "\u{E8B7}"), t!("Больше 260 знаков, для программ, которые это умеют; нужны права администратора", "Over 260 characters, for programs that can; needs administrator rights", tw: "超過 260 個字元，適用於支援的程式；需要系統管理員權限")),
    ];
    rows.extend(plain("powershell", false, "PowerShell", t!("Выполнение сценариев", "Running scripts", tw: "執行指令碼"), "\u{E756}", vec![
        hint(switch(t!("Разрешить локальные сценарии без подписи", "Allow local PowerShell scripts to run without signing", tw: "允許未簽署的本機 PowerShell 指令碼執行"), scripts, flip_scripts, "\u{E756}"), t!("Для сценариев из интернета подпись нужна", "Scripts from the internet still need a signature", tw: "來自網際網路的指令碼仍需簽署")),
    ]));
    rows
}

pub(super) fn empty_drives() -> Row { toggle(t!("Пустые диски", "Show empty drives", tw: "顯示空的磁碟機"), "", r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "HideDrivesWithNoMedia", 0, 1) }

// ---- Apps › where they may come from ----

static FROM: Choice = Choice {
    glyph: "\u{E719}",
    items: || [t!("Из любого места", "Anywhere", tw: "任何位置"), t!("Из любого, но сообщать о похожих в Microsoft Store", "Anywhere, but let me know if there's a comparable app in the Microsoft Store", tw: "任何位置，但有類似的 Microsoft Store 應用程式時通知我"),
        t!("Из любого, но предупреждать о приложениях не из Microsoft Store", "Anywhere, but warn me before installing an app that's not from the Microsoft Store", tw: "任何位置，但安裝非 Microsoft Store 應用程式前警告我"), t!("Только из Microsoft Store", "The Microsoft Store only", tw: "僅限 Microsoft Store")].map(String::from).to_vec(),
    cur: admin::source,
    set: admin::set_source,
};
pub(super) fn sources() -> Row { hint(FROM.row(t!("Откуда можно получать приложения", "Choose where to get apps", tw: "選擇取得應用程式的位置")), t!("Нужны права администратора", "Needs administrator rights", tw: "需要系統管理員權限")) }

// ---- Display › several of them ----

const DESKTOP: &str = r"Control Panel\Desktop";
pub(super) fn monitors() -> Vec<Row> {
    vec![
        toggle(t!("Запоминать расположение окон по подключённым мониторам", "Remember window locations based on monitor connection", tw: "根據監視器連線記住視窗位置"), "", DESKTOP, "RestorePreviousStateRecalcBehavior", 0, 0),
        toggle(t!("Сворачивать окна при отключении монитора", "Minimize windows when a monitor is disconnected", tw: "監視器中斷連線時將視窗最小化"), "", DESKTOP, "MonitorRemovalRecalcBehavior", 0, 0),
        toggle(t!("Плавный переход указателя между дисплеями", "Ease cursor movement between displays", tw: "讓游標在顯示器之間輕鬆移動"), "", r"Control Panel\Cursors", "CursorDeadzoneJumpingSetting", 1, 1),
    ]
}

// ---- About ----

/// What Windows writes under the memory of the PC.
pub(crate) fn about() -> Vec<Row> {
    use windows_sys::Win32::System::SystemInformation::{GetNativeSystemInfo, PROCESSOR_ARCHITECTURE_ARM64, SYSTEM_INFO};
    let text = |key: &str, name: &str| sys::string(HKEY_LOCAL_MACHINE, key, name).unwrap_or_default();
    let mut s: SYSTEM_INFO = unsafe { std::mem::zeroed() };
    unsafe { GetNativeSystemInfo(&mut s) };
    let arm = unsafe { s.Anonymous.Anonymous.wProcessorArchitecture } == PROCESSOR_ARCHITECTURE_ARM64;
    let touches = unsafe { GetSystemMetrics(SM_MAXIMUMTOUCHES) };
    let mut rows = vec![];
    for (name, value) in [
        (t!("Код устройства", "Device ID", tw: "裝置識別碼"), text(r"SOFTWARE\Microsoft\SQMClient", "MachineId").trim_matches(['{', '}']).to_string()),
        (t!("Код продукта", "Product ID", tw: "產品識別碼"), text(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "ProductId")),
        (t!("Тип системы", "System type", tw: "系統類型"), if arm { t!("64-разрядная система, процессор ARM", "64-bit operating system, ARM-based processor", tw: "64 位元作業系統、ARM 架構處理器") } else { t!("64-разрядная система, процессор x64", "64-bit operating system, x64-based processor", tw: "64 位元作業系統、x64 架構處理器") }.into()),
        (t!("Перо и касание", "Pen and touch", tw: "手寫筆與觸控"), if touches > 0 { tf!("Касаний одновременно: {}", "Touch support with {} touch points", tw: "支援 {} 個觸控點", touches) } else { t!("Для этого дисплея недоступны перо и касание", "No pen or touch input is available for this display", tw: "此顯示器不提供手寫筆或觸控輸入").into() }),
    ] { if !value.is_empty() { rows.push(Row::Info(name.into(), value)); } }
    rows
}

/// Reading changes nothing.
#[cfg(test)]
#[test]
fn every_list_stands_on_one_of_its_values() {
    for c in [&TERMINAL, &SUDO, &FROM] { assert!((c.cur)().is_none_or(|i| i < (c.items)().len())); }
    assert!(about().len() >= 3);
}
