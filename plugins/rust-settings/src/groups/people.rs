//! Accounts: who is signed in, and the other users of this PC. System: activation, recovery, and settings of games and video.

use super::*;
use folds::{card, push_with};
use knobs::{Choice, hint, toggle};
use slow::Slow;
use windows_sys::Win32::NetworkManagement::NetManagement::{FILTER_NORMAL_ACCOUNT, MAX_PREFERRED_LENGTH, NetApiBufferFree, NetUserEnum, UF_ACCOUNTDISABLE, USER_INFO_20};

pub(super) fn info() -> Vec<Row> {
    use winrust_common::account;
    let address = account::address();
    let mut rows = vec![Row::Title(account::name(), address.clone().unwrap_or_else(|| local_account().into()), "\u{E77B}")];
    if address.is_some() {
        rows.extend([
            head(t!("Параметры учётной записи", "Account settings", tw: "帳戶設定")),
            hint(push_with("\u{E77B}", t!("Учётная запись Майкрософт", "Microsoft account", tw: "Microsoft 帳戶"), t!("Управление", "Manage my accounts", tw: "管理我的帳戶"), Cmd::Web("https://account.microsoft.com/")), t!("Открывается в браузере", "Opens in your browser", tw: "在瀏覽器中開啟")),
        ]);
    }
    rows.push(windows(t!("Фото учётной записи", "Adjust your photo", tw: "調整您的相片"), t!("Камера или файл, в параметрах Windows", "With the camera or a file, in Windows' own Settings", tw: "使用相機或檔案，於 Windows 設定中"), "ms-settings:yourinfo"));
    rows
}

/// The accounts of this PC that can sign in: user name, full name.
static USERS: Slow<Vec<(String, String)>> = Slow::new(|| unsafe {
    let (mut buf, mut n, mut all) = (null_mut(), 0, 0);
    if NetUserEnum(null(), 20, FILTER_NORMAL_ACCOUNT, &mut buf, MAX_PREFERRED_LENGTH, &mut n, &mut all, null_mut()) != 0 || buf.is_null() { return vec![]; }
    let text = |p: *mut u16| if p.is_null() { String::new() } else { windows::core::PCWSTR(p).to_string().unwrap_or_default() };
    let list = std::slice::from_raw_parts(buf as *const USER_INFO_20, n as usize).iter().filter(|u| u.usri20_flags & UF_ACCOUNTDISABLE == 0).map(|u| (text(u.usri20_name), text(u.usri20_full_name))).collect();
    NetApiBufferFree(buf as _);
    list
});

pub(super) fn others() -> Vec<Row> {
    let me = std::env::var("USERNAME").unwrap_or_default();
    let mut rows = vec![head(t!("Другие пользователи", "Other users", tw: "其他使用者"))];
    let list: Vec<_> = USERS.get().unwrap_or_default().into_iter().filter(|u| !u.0.eq_ignore_ascii_case(&me)).collect();
    if list.is_empty() { rows.push(Row::Info(t!("Других пользователей нет", "Nobody else uses this PC", tw: "沒有其他人使用此電腦").into(), String::new())); }
    rows.extend(list.into_iter().map(|(name, full)| if full.is_empty() { Row::Title(name, String::new(), "\u{E77B}") } else { Row::Title(full, name, "\u{E77B}") }));
    rows.push(windows(t!("Добавить пользователя", "Add account", tw: "新增帳戶"), t!("Пароли и учётные записи остаются за Windows", "Passwords and accounts stay with Windows' own Settings", tw: "密碼與帳戶由 Windows 設定處理"), "ms-settings:otherusers"));
    rows
}

// ---- activation and recovery ----

/// Whether Windows says it is activated; None: it did not say.
static GENUINE: Slow<Option<bool>> = Slow::new(|| {
    #[link(name = "slwga")]
    unsafe extern "system" { fn SLIsGenuineLocal(app: *const windows_sys::core::GUID, state: *mut i32, ui: *mut std::ffi::c_void) -> i32; }
    let windows = windows_sys::core::GUID::from_u128(0x55c92734_d682_4d71_983e_d6ec3f16059f); // slpublic.h: the application id of Windows
    let mut state = -1;
    (unsafe { SLIsGenuineLocal(&windows, &mut state, null_mut()) } == 0).then_some(state == 0)
});

pub(super) fn activation() -> Vec<Row> {
    let state = match GENUINE.get() {
        None => t!("Проверка…", "Checking…", tw: "正在檢查…"),
        Some(Some(true)) => t!("Активировано", "Active", tw: "已啟用"),
        Some(Some(false)) => t!("Не активировано", "Not active", tw: "未啟用"),
        Some(None) => t!("Windows не сообщила", "Windows did not say", tw: "Windows 未回報"),
    };
    let edition = sys::string(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "EditionID").unwrap_or_default();
    vec![
        Row::Info(t!("Состояние активации", "Activation state", tw: "啟用狀態").into(), state.into()),
        Row::Info(t!("Выпуск", "Edition", tw: "版本").into(), format!("Windows 11 {}", if edition == "Professional" { "Pro" } else if edition == "Core" { "Home" } else { &edition })),
        hint(push_with("\u{E8D7}", t!("Изменить ключ продукта", "Change product key", tw: "變更產品金鑰"), t!("Изменить", "Change", tw: "變更"), Cmd::Run(|h| run_file(h, "slui.exe", "3"))), t!("Ключ вводится в окне Windows", "You type the key in Windows' own window", tw: "在 Windows 視窗中輸入金鑰")),
    ]
}

pub(super) fn recovery() -> Vec<Row> {
    let mut rows = vec![
        head(t!("Параметры восстановления", "Recovery options", tw: "復原選項")),
        windows(t!("Исправить неполадки без сброса", "Fix problems using Windows Update", tw: "使用 Windows Update 修正問題"), t!("Переустановка текущей версии, в параметрах Windows", "Reinstalls your current version, in Windows' own Settings", tw: "於 Windows 設定中重新安裝目前版本"), "ms-settings:recovery"),
        hint(push_with("\u{E777}", t!("Вернуть компьютер в исходное состояние", "Reset this PC", tw: "重設此電腦"), t!("Открыть", "Open", tw: "開啟"), Cmd::Run(|h| run_file(h, "systemreset.exe", "--factoryreset"))), t!("Окно Windows спросит, что сохранить", "Windows' own window asks what to keep", tw: "Windows 視窗會詢問要保留的內容")),
        hint(push_with("\u{E7F4}", t!("Особые варианты загрузки", "Advanced startup", tw: "進階啟動"), t!("Перезагрузить", "Restart now", tw: "立即重新啟動"), Cmd::Sure(|h| run_file(h, "shutdown.exe", "/r /o /t 0"))), t!("Перезагрузка с диска или USB, смена параметров запуска; сохраните работу", "Restart to change startup settings or start from a disc or USB; save your work first", tw: "重新啟動以變更啟動設定或從光碟或 USB 啟動；請先儲存您的工作")),
    ];
    rows.extend(folds::help("help-recovery", t!("Восстановление", "Recovery", tw: "復原"), &[
        (t!("Создание диска восстановления", "Creating a recovery drive", tw: "建立修復磁碟機"), "https://support.microsoft.com/windows/create-a-recovery-drive-abb4691b-5324-6d4a-8766-73fab304c246"),
    ]));
    rows
}

// ---- games ----

const GAME_BAR: &str = r"Software\Microsoft\GameBar";
const DVR: &str = r"Software\Microsoft\Windows\CurrentVersion\GameDVR";

pub(super) fn game_bar() -> Vec<Row> {
    vec![toggle(t!("Кнопка Xbox на геймпаде открывает Game Bar", "Allow your controller to open Game Bar", tw: "允許您的控制器開啟 Game Bar"), t!("Кнопка с логотипом Xbox", "The Xbox button of the controller", tw: "控制器的 Xbox 按鈕"), GAME_BAR, "UseNexusForGameBarEnabled", 1, 1)]
}
pub(super) fn game_mode() -> Vec<Row> {
    let mut rows = vec![toggle(t!("Режим игры", "Game Mode", tw: "遊戲模式"), t!("Больше ресурсов игре, меньше фоновым задачам", "Optimize your PC for play by turning things off in the background", tw: "關閉背景項目，讓電腦更適合遊玩"), GAME_BAR, "AutoGameModeEnabled", 1, 1)];
    rows.extend([related(), page(0, t!("Видеокарта, частота, HDR", "Refresh rate, HDR", tw: "重新整理頻率、HDR"))]);
    rows
}

const LONG: [u32; 5] = [15, 30, 60, 300, 600];
static PAST: Choice = Choice {
    glyph: "\u{E823}",
    items: || LONG.iter().map(|&s| if s < 60 { tf!("{} с", "{} seconds", tw: "{} 秒", s) } else { tf!("{} мин", "{} min", tw: "{} 分鐘", s / 60) }).collect(),
    cur: || { let v = sys::dword(HKEY_CURRENT_USER, DVR, "HistoricalBufferLength").unwrap_or(30); (0..LONG.len()).min_by_key(|&i| LONG[i].abs_diff(v)) },
    set: |i| if let Some(&s) = LONG.get(i) { sys::set_hkcu_dword(DVR, "HistoricalBufferLength", s); },
};

pub(super) fn captures() -> Vec<Row> {
    let to = winrust_common::reg::get_text(&format!(r"HKCU\{DVR}"), "AppCaptureDirectory").or_else(|| Some(format!(r"{}\Videos\Captures", std::env::var("USERPROFILE").ok()?))).unwrap_or_default();
    let mut rows = vec![
        hint(push_with("\u{E8B7}", t!("Папка для записей", "Captures location", tw: "擷取位置"), t!("Открыть папку", "Open folder", tw: "開啟資料夾"), Cmd::Open(to.clone(), String::new())), &to),
        toggle(t!("Запись игр", "Record games", tw: "錄製遊戲"), t!("Win+Alt+R в игре", "Win+Alt+R in a game", tw: "在遊戲中按 Win+Alt+R"), DVR, "AppCaptureEnabled", 1, 1),
    ];
    rows.extend(card("past", false, toggle(t!("Запись того, что произошло", "Record what happened", tw: "錄製發生的事情"), t!("Последние минуты игры, всегда в фоне", "The last moments of a game, always in the background", tw: "遊戲的最後時刻，一律在背景執行"), DVR, "HistoricalCaptureEnabled", 1, 0), vec![PAST.row(t!("Записывать последние", "Record the last", tw: "錄製最後"))]));
    rows.push(toggle(t!("Записывать звук вместе с игрой", "Capture audio when recording a game", tw: "錄製遊戲時擷取音訊"), "", DVR, "AudioCaptureEnabled", 1, 1));
    rows
}

// ---- video and lights ----

pub(super) fn video() -> Vec<Row> {
    const VIDEO: &str = r"Software\Microsoft\Windows\CurrentVersion\VideoSettings";
    vec![
        toggle(t!("Автоматически улучшать видео", "Process video automatically to enhance it", tw: "自動處理影片以增強效果"), t!("Зависит от видеокарты компьютера", "Depends on your device hardware", tw: "取決於您的裝置硬體"), VIDEO, "EnableAutoEnhanceDuringPlayback", 1, 0),
        toggle(t!("Экономить трафик, проигрывая видео с меньшим разрешением", "Save network bandwidth by playing video at a lower resolution", tw: "以較低解析度播放影片以節省網路頻寬"), "", VIDEO, "AllowLowResolution", 1, 0),
        toggle(t!("Потоковое видео HDR", "Stream HDR video", tw: "串流 HDR 影片"), t!("На дисплее с HDR", "On a display that can show it", tw: "在支援的顯示器上"), VIDEO, "EnableHDRForPlayback", 1, 0),
    ]
}

const LIGHTS: &str = r"Software\Microsoft\Lighting";
static GLOW: Choice = Choice {
    glyph: "\u{E706}",
    items: || (0..=4).map(|i| format!("{}%", i * 25)).collect(),
    cur: || Some((sys::dword(HKEY_CURRENT_USER, LIGHTS, "Brightness").unwrap_or(100).min(100) as usize + 12) / 25),
    set: |i| _ = sys::set_hkcu_dword(LIGHTS, "Brightness", (i * 25).min(100) as u32),
};

pub(super) fn lighting() -> Vec<Row> {
    vec![
        toggle(t!("Динамическое освещение на устройствах", "Use Dynamic Lighting on my devices", tw: "在我的裝置上使用動態光源"), t!("Подсветкой совместимых устройств управляет Windows", "Windows controls the lights of compatible devices", tw: "由 Windows 控制相容裝置的光源"), LIGHTS, "AmbientLightingEnabled", 1, 0),
        toggle(t!("Приложение на переднем плане управляет освещением", "Compatible apps in the foreground always control lighting", tw: "前景中的相容應用程式一律控制光源"), "", LIGHTS, "ControlledByForegroundApp", 1, 1),
        GLOW.row(t!("Яркость", "Brightness", tw: "亮度")),
        toggle(t!("Цвет как у акцента Windows", "Match my Windows accent color", tw: "符合我的 Windows 輔色"), "", LIGHTS, "UseSystemAccentColor", 1, 0),
        windows(t!("Эффекты и устройства", "Effects and devices", tw: "效果與裝置"), t!("В параметрах Windows", "In Windows' own Settings", tw: "於 Windows 設定中"), "ms-settings:personalization-lighting"),
    ]
}
