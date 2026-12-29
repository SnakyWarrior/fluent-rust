//! The tools that manage Windows, on the pages where one looks for them: ours when they are installed, else those of Windows.
//! What System Information says is on About itself; only its long lists open in the tool's window.

use super::*;
use folds::{plain, push_with};
use knobs::hint;
use slow::Slow;
use winrust_common::{sysinfo::{self, Kind}, wintools::{WtTool, load_installed}};

/// Starts wintools with `args`, or `else_` while the tools are not installed.
pub(super) fn ours(args: String, else_: Cmd) -> Cmd {
    if !default_apps::installed(r"wintools\wintools.exe") { return else_; }
    Cmd::Open(format!(r"{}\wintools\wintools.exe", winrust_common::launch::program_files_dir()), args)
}

pub(super) fn start(tool: WtTool) -> Cmd {
    let windows = match tool.replaces_hint() {
        Some(file) => Cmd::Open(file.into(), String::new()),
        None => Cmd::Open("rundll32.exe".into(), "sysdm.cpl,EditEnvironmentVariables".into()),
    };
    if load_installed().has(tool) { ours(tool.id().into(), windows) } else { windows }
}

fn tool(tool: WtTool, glyph: &'static str, about: &str) -> Row {
    hint(push_with(glyph, tool.label(), t!("Открыть", "Open", tw: "開啟"), start(tool)), about)
}

pub(super) fn firewall() -> Row { tool(WtTool::Firewall, "\u{E83D}", t!("Правила входящих и исходящих подключений", "Rules for inbound and outbound connections", tw: "輸入與輸出連線的規則")) }

pub(super) fn shares() -> Row { tool(WtTool::Shares, "\u{E8DA}", t!("Общие папки, кто подключён, открытые файлы", "Shared folders, who is connected, open files", tw: "共用資料夾、連線的使用者、開啟的檔案")) }

pub(super) fn certificates() -> Row { tool(WtTool::Certificates, "\u{EB95}", t!("Сертификаты пользователя и компьютера", "Certificates of the user and of the computer", tw: "使用者與電腦的憑證")) }

pub(super) fn devices() -> Row { tool(WtTool::Devices, "\u{E772}", t!("Устройства, драйверы", "Devices and their drivers", tw: "裝置與其驅動程式")) }

/// The page of all of them, the usual ones first.
pub(super) fn rows() -> Vec<Row> {
    vec![
        head(t!("Устройства и диски", "Devices and drives", tw: "裝置與磁碟機")),
        devices(),
        tool(WtTool::Disks, "\u{EDA2}", t!("Разделы, буквы дисков, форматирование", "Partitions, drive letters, formatting", tw: "磁碟分割、磁碟機代號、格式化")),
        tool(WtTool::Sysinfo, "\u{E946}", t!("Оборудование, драйверы, службы, программы", "Hardware, drivers, services, programs", tw: "硬體、驅動程式、服務、程式")),
        head(t!("Работа системы", "How the system runs", tw: "系統運作")),
        tool(WtTool::Services, "\u{E912}", t!("Запуск и остановка служб", "Start and stop services", tw: "啟動與停止服務")),
        tool(WtTool::Tasks, "\u{E823}", t!("Что запускается само", "What runs by itself, and when", tw: "自動執行的項目與時間")),
        tool(WtTool::Events, "\u{E7BA}", t!("Ошибки и сообщения Windows", "Errors and messages of Windows", tw: "Windows 的錯誤與訊息")),
        tool(WtTool::Regedit, "\u{E74C}", t!("Параметры Windows и программ", "The values Windows and programs keep", tw: "Windows 與程式保存的值")),
        tool(WtTool::Environment, "\u{E943}", t!("PATH и другие переменные", "PATH and other variables", tw: "PATH 與其他變數")),
        head(t!("Сеть и безопасность", "Network and security", tw: "網路與安全性")),
        firewall(),
        shares(),
        certificates(),
    ]
}

/// The cards of System Information: title, icon, and what is in each.
type Card = (&'static str, &'static str, &'static str, Vec<(String, String)>);

static FACTS: Slow<Vec<Card>> = Slow::new(|| {
    let device = |kind| sysinfo::devices(kind).into_iter().map(|[name, _, driver, more]| (name, [more, driver].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "))).collect();
    vec![
        ("info-system", t!("Подробно о системе", "System summary", tw: "系統摘要"), "\u{E9D9}", sysinfo::summary().into_iter().map(|(name, said)| (name.to_string(), said)).collect()),
        ("info-display", t!("Дисплей", "Display", tw: "顯示器"), "\u{E7F4}", device(Kind::Display)),
        ("info-sound", t!("Звук", "Sound", tw: "音效"), "\u{E767}", device(Kind::Sound)),
        ("info-network", t!("Сеть", "Network", tw: "網路"), "\u{E774}", device(Kind::Network)),
        ("info-start", t!("Автозагрузка", "Startup programs", tw: "啟動程式"), "\u{E7E8}", sysinfo::at_sign_in()),
    ]
});

/// System Information on About, under the three cards Windows has there.
pub(super) fn about() -> Vec<Row> {
    let mut out = vec![head(WtTool::Sysinfo.label())];
    for (key, name, glyph, facts) in FACTS.get().unwrap_or_default() {
        if !facts.is_empty() { out.extend(plain(key, false, name, "", glyph, facts.into_iter().map(|(name, said)| Row::Info(name, said)).collect())); }
    }
    out.push(tool(WtTool::Sysinfo, "\u{E8FD}", t!("Драйверы, службы, переменные, запущенные программы; сохранить всё в файл", "Drivers, services, variables, running tasks; save it all to a file", tw: "驅動程式、服務、變數、執行中的程式；全部儲存為檔案")));
    out.extend([related(), more::row("tools"), devices(), more::row("remotedesktop"), more::row("activation")]);
    out
}
