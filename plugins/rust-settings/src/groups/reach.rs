//! System: who may show their screen here, and who may use this PC from another one.

use super::*;
use folds::{card, plain, push_with};
use knobs::{Choice, hint, switch};
use slow::Slow;
use windows_sys::Win32::NetworkManagement::NetManagement::{LOCALGROUP_MEMBERS_INFO_1, MAX_PREFERRED_LENGTH, NetApiBufferFree, NetLocalGroupGetMembers};

/// The members of "Remote Desktop Users"; administrators always may.
static ALLOWED: Slow<Vec<String>> = Slow::new(|| unsafe {
    let Some(group) = users::group(users::REMOTE) else { return vec![] };
    let (mut buf, mut n, mut all) = (null_mut(), 0, 0);
    if NetLocalGroupGetMembers(null(), wide(&group).as_ptr(), 1, &mut buf, MAX_PREFERRED_LENGTH, &mut n, &mut all, null_mut()) != 0 || buf.is_null() { return vec![]; }
    let list = std::slice::from_raw_parts(buf as *const LOCALGROUP_MEMBERS_INFO_1, n as usize).iter().filter_map(|m| windows::core::PCWSTR(m.lgrmi1_name).to_string().ok()).collect();
    NetApiBufferFree(buf as _);
    list
});

pub(super) fn remote() -> Vec<Row> {
    let pc = std::env::var("COMPUTERNAME").unwrap_or_default();
    let mut rows = card("remote", true, hint(switch(t!("Удалённый рабочий стол", "Remote Desktop", tw: "遠端桌面"), admin::remote, admin::flip_remote, "\u{E8AF}"), t!("Подключаться к этому компьютеру с другого и управлять им", "Connect to and use this PC from another device using the Remote Desktop app", tw: "使用遠端桌面應用程式從其他裝置連線並使用此電腦")), vec![
        hint(switch(t!("Требовать проверку подлинности на уровне сети", "Require devices to use Network Level Authentication to connect", tw: "要求裝置使用網路層級驗證來連線"), admin::nla, admin::flip_nla, "\u{E72E}"), t!("Пароль проверяется раньше, чем показывается экран (рекомендуется)", "The password is checked before the screen is shown (recommended)", tw: "在顯示畫面之前先檢查密碼（建議）")),
        Row::Info(t!("Имя для подключения", "Name to connect to", tw: "連線名稱").into(), pc),
        Row::Info(t!("Порт", "Remote Desktop port", tw: "遠端桌面連接埠").into(), sys::dword(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Terminal Server\WinStations\RDP-Tcp", "PortNumber").unwrap_or(3389).to_string()),
    ]);
    let mut who: Vec<Row> = ALLOWED.get().unwrap_or_default().into_iter().map(|n| Row::Info(n, String::new())).collect();
    who.push(Row::Info(t!("Администраторы", "Administrators", tw: "系統管理員").into(), t!("всегда", "always", tw: "一律").into()));
    rows.extend(plain("remote-users", false, t!("Пользователи удалённого рабочего стола", "Remote Desktop users", tw: "遠端桌面使用者"), t!("Кто может подключаться", "Select who can remotely access this PC", tw: "選擇誰可以從遠端存取此電腦"), "\u{E716}", who));
    rows.push(hint(push_with("\u{E8AF}", t!("Подключиться к другому компьютеру", "Connect to another PC", tw: "連線到另一台電腦"), t!("Открыть", "Open", tw: "開啟"), Cmd::Open("mstsc.exe".into(), String::new())), t!("Приложение удалённого рабочего стола", "The Remote Desktop app", tw: "遠端桌面應用程式")));
    rows
}

const POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\Connect";
const SCREENS: &str = "App.WirelessDisplay.Connect~~~~0.0.1.0";
const CAPABILITIES: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\CapabilityIndex";

static PIN: Choice = Choice {
    glyph: "\u{E8D7}",
    items: || [t!("Никогда", "Never", tw: "永不"), t!("Только первый раз", "First time only", tw: "僅第一次"), t!("Всегда", "Always", tw: "一律")].map(String::from).to_vec(),
    cur: || Some(sys::dword(HKEY_LOCAL_MACHINE, POLICY, "RequirePinForPairing").unwrap_or(0).min(2) as usize),
    set: admin::set_pin,
};

pub(super) fn project() -> Vec<Row> {
    let there = sys::subkeys(HKEY_LOCAL_MACHINE, CAPABILITIES).iter().any(|k| k.starts_with("App.WirelessDisplay.Connect"));
    let mut rows = vec![];
    if !there {
        rows.push(hint(push_with("\u{EBC6}", t!("Беспроводной дисплей", "Wireless Display", tw: "無線顯示器"), t!("Добавить", "Add", tw: "新增"), Cmd::With(|_, c| { orders::ask("capability", c.into(), t!("Компонент добавлен", "The feature is added", tw: "已新增功能")); Some(t!("Загрузка компонента…", "Downloading the feature…", tw: "正在下載功能…").into()) }, SCREENS.into())), t!("Этот компонент Windows нужен, чтобы показывать здесь другие экраны", "Windows needs this feature before other screens can be shown here", tw: "需要此 Windows 功能才能在此顯示其他螢幕")));
    }
    rows.push(hint(switch(t!("Другие устройства могут показывать здесь свой экран", "Let other devices project to this PC", tw: "允許其他裝置投影到此電腦"), admin::project, admin::flip_project, "\u{EBC6}"), t!("Телефоны и компьютеры с Windows или Android", "Windows PCs and Android phones", tw: "Windows 電腦與 Android 手機")));
    rows.push(PIN.row(t!("Запрашивать код для сопряжения", "Require a PIN for pairing", tw: "配對時需要 PIN")));
    rows.push(related());
    rows.push(push_with("\u{EC15}", t!("Показать этот экран на другом устройстве", "Show this screen on another device", tw: "在其他裝置上顯示此畫面"), t!("Выбрать", "Choose", tw: "選擇"), Cmd::Open("ms-settings-connectabledevices:devicediscovery".into(), String::new())));
    rows
}
