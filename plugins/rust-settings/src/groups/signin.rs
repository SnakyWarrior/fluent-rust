//! Accounts: how one signs in, the accounts of apps, the family, copies of one's files, and work or school.

use super::*;
use folds::{plain, push, push_with};
use knobs::{hint, switch, toggle};
use slow::Slow;
use windows_sys::Win32::NetworkManagement::NetManagement::{NetApiBufferFree, NetGetJoinInformation, NetSetupDomainName};
use winrust_common::{account, reg};

const LOGON: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Winlogon";

/// Whether a PIN is set up for this account.
fn has_pin() -> Option<bool> {
    let key = format!(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Authentication\Credential Providers\{{D6886603-9D2F-4EB2-B667-1971041FA96B}}\{}", account::sid()?);
    Some(reg::get_dword(&key, "LogonCredsAvailable") == Some(1))
}

pub(super) fn options() -> Vec<Row> {
    let set_up = t!("Настроить", "Set up", tw: "設定");
    let windows = || Cmd::Windows("ms-settings:signinoptions");
    let mut rows = vec![head(t!("Способы входа", "Ways to sign in", tw: "登入方式"))];
    rows.extend(plain("hello", true, "Windows Hello", t!("PIN-код, лицо, отпечаток, ключ безопасности", "PIN, face, fingerprint, security key", tw: "PIN、臉部、指紋、安全性金鑰"), "\u{E928}", vec![
        Row::Info(t!("PIN-код", "PIN", tw: "PIN").into(), match has_pin() { Some(true) => t!("Настроен", "Set up", tw: "已設定"), Some(false) => t!("Не настроен", "Not set up", tw: "未設定"), None => "" }.into()),
        hint(push(t!("Изменить способы Windows Hello", "Change Windows Hello", tw: "變更 Windows Hello"), set_up, windows()), t!("Их хранит защищённая часть Windows: другим программам она их не отдаёт", "A protected part of Windows keeps these and lets no other program change them", tw: "由 Windows 的受保護部分保管，不允許其他程式變更")),
    ]));
    rows.push(match account::address() {
        Some(_) => hint(push_with("\u{E8D7}", t!("Пароль", "Password", tw: "密碼"), t!("Изменить", "Change", tw: "變更"), Cmd::Web("https://account.live.com/password/change")), t!("Пароль учётной записи Майкрософт меняется в браузере", "The password of a Microsoft account is changed in the browser", tw: "Microsoft 帳戶的密碼需在瀏覽器中變更")),
        None => hint(push_with("\u{E8D7}", t!("Пароль", "Password", tw: "密碼"), t!("Изменить", "Change", tw: "變更"), Cmd::Run(users::password)), t!("Вход с паролем этой учётной записи", "Sign in with your account's password", tw: "使用您帳戶的密碼登入")),
    });
    rows.extend([
        head(t!("Дополнительные параметры", "Additional settings", tw: "其他設定")),
        hint(switch(t!("Требовать вход после сна", "Require sign-in when the PC wakes up", tw: "電腦喚醒時需要登入"), power::asks_on_wake, power::flip_asks_on_wake, "\u{E72E}"), t!("Для текущей схемы питания", "For the power plan in use", tw: "適用於目前的電源計劃")),
        toggle(t!("Динамическая блокировка", "Dynamic lock", tw: "動態鎖定"), t!("Блокирует компьютер, когда подключённый по Bluetooth телефон уходит с вами", "Locks this PC when the phone paired over Bluetooth goes away with you", tw: "當以藍牙配對的手機隨您離開時鎖定此電腦"), LOGON, "EnableGoodbye", 1, 0),
        toggle(t!("Открывать приложения снова после входа", "Automatically save my restartable apps and restart them when I sign back in", tw: "自動儲存可重新啟動的應用程式，並在我重新登入時重新啟動它們"), "", LOGON, "RestartApps", 1, 0),
    ]);
    rows.extend(folds::help("help-signin", t!("Варианты входа", "Sign-in options", tw: "登入選項"), &[]));
    rows
}

pub(super) fn mail() -> Vec<Row> {
    let list = r"HKCU\Software\Microsoft\IdentityCRL\UserExtendedProperties";
    let own = account::address();
    let names: Vec<String> = reg::subkeys(list).into_iter().filter_map(|k| k.rsplit('\\').next().filter(|n| n.contains('@')).map(String::from)).collect();
    let mut rows = vec![head(t!("Учётные записи, которые используют приложения", "Accounts used by other apps", tw: "其他應用程式使用的帳戶"))];
    if names.is_empty() { rows.push(Row::Info(t!("Нет учётных записей", "No accounts", tw: "沒有帳戶").into(), String::new())); }
    for n in names {
        let about = if own.as_ref().is_some_and(|o| o.eq_ignore_ascii_case(&n)) { t!("Вход в Windows", "Signed in to Windows", tw: "已登入 Windows") } else { t!("Учётная запись Майкрософт", "Microsoft account", tw: "Microsoft 帳戶") };
        rows.extend(plain(folds::key(&n), false, &n, about, "\u{E715}", vec![push(t!("Учётная запись в браузере", "The account in your browser", tw: "瀏覽器中的帳戶"), t!("Управление", "Manage", tw: "管理"), Cmd::Web("https://account.microsoft.com/"))]));
    }
    rows.push(Row::Caption(t!("Новую учётную запись добавляют в самом приложении: в почте, календаре, магазине", "A new account is added in the app that uses it: mail, calendar, store", tw: "新帳戶請在使用它的應用程式中新增：郵件、行事曆、市集").into()));
    rows
}

pub(super) fn family() -> Vec<Row> {
    vec![
        hint(push_with("\u{E716}", t!("Семейная группа", "Your family", tw: "您的家庭"), t!("Управление", "Manage online", tw: "線上管理"), Cmd::Web("https://account.microsoft.com/family")), t!("Участники, время за экраном, покупки; хранится у Майкрософт", "Members, screen time, spending; kept by Microsoft", tw: "成員、螢幕使用時間、支出；由 Microsoft 保管")),
        hint(push_with("\u{E8FA}", t!("Учётная запись на этом компьютере", "An account on this PC", tw: "此電腦上的帳戶"), t!("Открыть", "Open", tw: "開啟"), Cmd::OpenPage(more::id("otherusers"))), t!("Без Майкрософт", "Without Microsoft", tw: "不需要 Microsoft")),
    ]
}

// ---- backup ----

/// Copies the four folders with one's own files to a folder the user picks; what is only there stays there.
fn copy_files(owner: HWND) -> Option<String> {
    let (to, home) = (sys::pick_folder(owner)?, std::env::var("USERPROFILE").ok()?);
    if to.to_lowercase().starts_with(&home.to_lowercase()) { return Some(t!("Выберите папку на другом диске", "Choose a folder on another drive", tw: "請選擇其他磁碟機上的資料夾").into()); }
    std::thread::spawn(move || {
        use windows_sys::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Music, FOLDERID_Pictures};
        let folders = [("Desktop", FOLDERID_Desktop), ("Documents", FOLDERID_Documents), ("Pictures", FOLDERID_Pictures), ("Music", FOLDERID_Music)];
        let whole = folders.iter().filter_map(|(name, id)| Some((name, programs::folder(id)?))).fold(true, |ok, (name, from)| copy(&from, &format!(r"{}\Fluent Backup\{name}", to.trim_end_matches('\\'))) && ok);
        if whole { sys::set_hkcu_string(r"Software\WinRust", "LastBackup", &to); }
        note(if whole { t!("Копия готова", "The copy is ready", tw: "備份完成") } else { t!("Скопировано не всё: некоторые файлы заняты или нет места", "Not everything was copied: some files are in use, or there is no room", tw: "未能全部複製：部分檔案使用中或空間不足") }.into());
    });
    Some(t!("Копирование…", "Copying…", tw: "正在複製…").into())
}

/// robocopy: 0 to 7 mean done, 8 and more that something was not copied. /XJ: links are not followed.
fn copy(from: &str, to: &str) -> bool {
    use std::os::windows::process::CommandExt;
    let exe = format!(r"{}\System32\robocopy.exe", winrust_common::launch::windows_dir().trim_end_matches('\\'));
    std::process::Command::new(exe).args([from, to, "/E", "/XJ", "/XO", "/R:1", "/W:1", "/MT:8", "/NFL", "/NDL", "/NJH", "/NJS", "/NP"]).creation_flags(0x0800_0000).status().is_ok_and(|s| s.code().is_some_and(|c| c < 8))
}

pub(super) fn backup() -> Vec<Row> {
    let drive = std::env::var("OneDrive").ok().filter(|p| std::path::Path::new(p).is_dir());
    let last = sys::string_long(HKEY_CURRENT_USER, r"Software\WinRust", "LastBackup");
    let about = last.map_or_else(|| t!("Рабочий стол, Документы, Изображения и Музыка; новые файлы заменяют старые копии, лишнее не удаляется", "Desktop, Documents, Pictures and Music; newer files replace older copies, nothing is deleted", tw: "桌面、文件、圖片和音樂；較新的檔案會取代舊副本，不會刪除任何內容").to_string(), |l| tf!("Последняя копия: {}", "Last copy: {}", tw: "上次備份：{}", l));
    vec![
        head(t!("Ваши файлы", "Your files", tw: "您的檔案")),
        hint(push_with("\u{E8C8}", t!("Скопировать файлы на другой диск", "Copy your files to another drive", tw: "將檔案複製到其他磁碟機"), t!("Выбрать папку", "Choose a folder", tw: "選擇資料夾"), Cmd::Run(copy_files)), &about),
        match drive {
            Some(p) => hint(push_with("\u{E753}", "OneDrive", t!("Открыть", "Open", tw: "開啟"), Cmd::Open(p, String::new())), t!("Папка этого компьютера, которая хранится и в облаке", "The folder of this PC that is kept in the cloud too", tw: "同時保存在雲端的此電腦資料夾")),
            None => Row::Info("OneDrive".into(), t!("Не настроен", "Not set up", tw: "未設定").into()),
        },
        head("Windows"),
        repair::point(),
    ]
}

// ---- work or school ----

/// The domain this PC belongs to.
static DOMAIN: Slow<Option<String>> = Slow::new(|| unsafe {
    let (mut name, mut kind) = (null_mut(), 0);
    if NetGetJoinInformation(null(), &mut name, &mut kind) != 0 { return None; }
    let s = windows::core::PCWSTR(name).to_string().ok();
    NetApiBufferFree(name as _);
    s.filter(|_| kind == NetSetupDomainName)
});

pub(super) fn work() -> Vec<Row> {
    let joined = reg::subkeys(r"HKLM\SYSTEM\CurrentControlSet\Control\CloudDomainJoin\JoinInfo").len() + reg::subkeys(r"HKCU\Software\Microsoft\Windows NT\CurrentVersion\WorkplaceJoin\JoinInfo").len();
    vec![
        Row::Info(t!("Домен", "Domain", tw: "網域").into(), DOMAIN.get().flatten().unwrap_or_else(|| t!("Нет", "None", tw: "無").into())),
        Row::Info(t!("Учётные записи организаций", "Accounts of organizations", tw: "組織帳戶").into(), joined.to_string()),
        hint(push_with("\u{E821}", t!("Добавить рабочую или учебную учётную запись", "Add a work or school account", tw: "新增公司或學校帳戶"), t!("Подключиться", "Connect", tw: "連線"), Cmd::Open("ms-device-enrollment:?mode=mdm".into(), String::new())), t!("Вход происходит в защищённом окне Windows", "You sign in in Windows' protected window", tw: "於 Windows 受保護的視窗中登入")),
        Row::Caption(t!("Организация сможет управлять некоторыми параметрами этого компьютера", "The organization can then manage some settings of this PC", tw: "組織將可管理此電腦的部分設定").into()),
    ]
}

#[cfg(test)]
#[test]
fn a_copy_adds_and_never_deletes() {
    let base = std::env::temp_dir().join(format!("fluent-backup-{}", std::process::id()));
    let (from, to) = (base.join("from"), base.join("to"));
    std::fs::create_dir_all(&from).unwrap();
    std::fs::create_dir_all(&to).unwrap();
    std::fs::write(from.join("new.txt"), "new").unwrap();
    std::fs::write(to.join("kept.txt"), "kept").unwrap();
    assert!(copy(&from.to_string_lossy(), &to.to_string_lossy()));
    assert_eq!(std::fs::read_to_string(to.join("new.txt")).unwrap(), "new");
    assert_eq!(std::fs::read_to_string(to.join("kept.txt")).unwrap(), "kept");
    assert!(!copy(&base.join("missing").to_string_lossy(), &to.to_string_lossy()));
    std::fs::remove_dir_all(&base).unwrap();
}
