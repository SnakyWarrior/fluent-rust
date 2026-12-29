//! Privacy & security, and what the pages of Accessibility lead to.

use super::*;
use folds::card;
use knobs::{Choice, hint, switch, toggle};
use winrust_common::reg;

/// What an app may ask for: Windows' name of it, ours, and an icon.
const ASKED: [(&str, fn() -> &'static str, &str); 26] = [
    ("location", || t!("Местоположение", "Location", tw: "位置"), "\u{E81D}"),
    ("webcam", || t!("Камера", "Camera", tw: "相機"), "\u{E722}"),
    ("microphone", || t!("Микрофон", "Microphone", tw: "麥克風"), "\u{E720}"),
    ("userNotificationListener", || t!("Уведомления", "Notifications", tw: "通知"), "\u{EA8F}"),
    ("userAccountInformation", || t!("Сведения об учётной записи", "Account info", tw: "帳戶資訊"), "\u{E779}"),
    ("contacts", || t!("Контакты", "Contacts", tw: "連絡人"), "\u{E77B}"),
    ("appointments", || t!("Календарь", "Calendar", tw: "行事曆"), "\u{E787}"),
    ("phoneCallHistory", || t!("Журнал звонков", "Call history", tw: "通話記錄"), "\u{E81C}"),
    ("email", || t!("Почта", "Email", tw: "電子郵件"), "\u{E715}"),
    ("chat", || t!("Обмен сообщениями", "Messaging", tw: "傳訊"), "\u{E8BD}"),
    ("radios", || t!("Радиомодули", "Radios", tw: "無線電"), "\u{E701}"),
    ("documentsLibrary", || t!("Документы", "Documents", tw: "文件"), "\u{E8A5}"),
    ("picturesLibrary", || t!("Изображения", "Pictures", tw: "圖片"), "\u{E8B9}"),
    ("musicLibrary", || t!("Музыка", "Music library", tw: "音樂媒體櫃"), "\u{EC4F}"),
    ("videosLibrary", || t!("Видео", "Videos", tw: "影片"), "\u{E714}"),
    ("downloadsFolder", || t!("Папка «Загрузки»", "Downloads folder", tw: "下載資料夾"), "\u{E896}"),
    ("broadFileSystemAccess", || t!("Файловая система", "File system", tw: "檔案系統"), "\u{E8B7}"),
    ("phoneCall", || t!("Телефонные звонки", "Phone calls", tw: "通話"), "\u{E717}"),
    ("userDataTasks", || t!("Задачи", "Tasks", tw: "工作"), "\u{E9D5}"),
    ("bluetoothSync", || t!("Другие устройства", "Other devices", tw: "其他裝置"), "\u{E772}"),
    ("graphicsCaptureProgrammatic", || t!("Снимки экрана и приложений", "Screenshots and screen recording", tw: "螢幕擷取畫面與螢幕錄製"), "\u{E722}"),
    ("graphicsCaptureWithoutBorder", || t!("Снимки без рамки", "Screenshot borders", tw: "螢幕擷取畫面框線"), "\u{E7FB}"),
    ("systemAIModels", || t!("Создание текста и изображений", "Text and image generation", tw: "文字與影像產生"), "\u{E8D2}"),
    ("passkeys", || t!("Доступ к ключам доступа", "Passkey access", tw: "通行金鑰存取"), "\u{E8D7}"),
    ("activity", || t!("Движение", "Motion", tw: "動作"), "\u{E805}"),
    ("appDiagnostics", || t!("Диагностика приложений", "App diagnostics", tw: "應用程式診斷"), "\u{E9D9}"),
];
const CONSENT: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";

pub(crate) fn asked_glyph(what: &str) -> Option<&'static str> { ASKED.iter().find(|a| what.ends_with(a.0)).map(|a| a.2) }

/// Lets every app use `what`, or one app when it says `what\app`; or not.
pub(crate) fn set_consent(what: &str, on: bool) -> bool { reg::set_text(&format!(r"{CONSENT}\{what}"), "Value", if on { "Allow" } else { "Deny" }) }

fn allowed(what: &str) -> bool { reg::get_text(&format!(r"{CONSENT}\{what}"), "Value").is_none_or(|v| !v.eq_ignore_ascii_case("deny")) }

/// The apps that asked for `what`, by name.
fn asking(what: &str, apps: &[(String, String)]) -> Vec<Row> {
    let mut all: Vec<(String, String)> = reg::subkeys(&format!(r"{CONSENT}\{what}")).into_iter()
        .map(|k| k.rsplit('\\').next().unwrap_or_default().to_string())
        .filter(|k| k != "NonPackaged")
        .filter_map(|k| Some((slow::app_name(apps, &k)?, k))).collect();
    all.sort_by_key(|a| a.0.to_lowercase());
    all.into_iter().map(|(name, id)| {
        let one = format!(r"{what}\{id}");
        let on = allowed(&one);
        Row::Check(name, String::new(), on, Cmd::Consent(one, !on))
    }).collect()
}

pub(super) fn rows() -> Vec<Row> {
    let mut rows = vec![
        head(t!("Безопасность", "Security", tw: "安全性")),
        page(SECURITY_PAGE, t!("Антивирус, браузер, брандмауэр и защита сети устройства", "Antivirus, browser, firewall and network protection for your device", tw: "裝置的防毒、瀏覽器、防火牆與網路保護")),
        more::row("findmydevice"),
        consoles::firewall(),
        consoles::certificates(),
        head(t!("Разрешения Windows", "Windows permissions", tw: "Windows 權限")),
    ];
    rows.extend(more::of(PRIVACY_PAGE).into_iter().skip(1)); // the first stands under Security
    rows.push(head(t!("Разрешения приложений", "App permissions", tw: "應用程式權限")));
    let apps = slow::APPS.get().unwrap_or_default();
    for (what, name, _) in ASKED {
        let on = allowed(what);
        let mut inside = asking(what, &apps);
        if inside.is_empty() { inside.push(Row::Info(t!("Пока никто не просил", "No app has asked yet", tw: "尚無應用程式要求").into(), String::new())); }
        rows.extend(card(what, false, Row::Check(name().into(), t!("Приложения могут этим пользоваться", "Let apps use it", tw: "允許應用程式使用").into(), on, Cmd::Consent(what.into(), !on)), inside));
    }
    rows
}

pub(super) fn find() -> Vec<Row> {
    vec![
        hint(switch(t!("Поиск устройства", "Find my device", tw: "尋找我的裝置"), admin::find, admin::flip_find, "\u{E707}"), t!("Windows время от времени отправляет Майкрософт местоположение этого компьютера; нужна учётная запись Майкрософт", "Windows sends Microsoft the place of this PC from time to time; needs a Microsoft account", tw: "Windows 會不時將此電腦的位置傳送給 Microsoft；需要 Microsoft 帳戶")),
        folds::push_with("\u{E826}", t!("Найти на карте", "See it on the map", tw: "在地圖上檢視"), t!("Открыть", "Open", tw: "開啟"), Cmd::Web("https://account.microsoft.com/devices")),
    ]
}

const DELIVERY: &str = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";

pub(super) fn general() -> Vec<Row> {
    vec![
        toggle(t!("Рекламный идентификатор для приложений", "Let apps show me personalized ads by using my advertising ID", tw: "允許應用程式使用我的廣告識別碼顯示個人化廣告"), "", r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", 1, 1),
        toggle(t!("Сайты видят список моих языков", "Let websites show me locally relevant content by accessing my language list", tw: "允許網站存取我的語言清單以顯示當地相關內容"), "", r"Control Panel\International\User Profile", "HttpAcceptLanguageOptOut", 0, 0),
        toggle(t!("Windows запоминает запуски приложений для поиска и «Пуска»", "Let Windows improve Start and search results by tracking app launches", tw: "允許 Windows 追蹤應用程式啟動以改善開始與搜尋結果"), "", r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_TrackProgs", 1, 1),
        toggle(t!("Рекомендуемое содержимое в «Параметрах»", "Show me suggested content in the Settings app", tw: "在設定應用程式中顯示建議的內容"), t!("Наши «Параметры» его не показывают", "This Settings app never shows any", tw: "此設定應用程式不會顯示"), DELIVERY, "SubscribedContent-338393Enabled", 1, 1),
    ]
}

pub(super) fn speech() -> Vec<Row> {
    vec![toggle(t!("Распознавание речи через интернет", "Online speech recognition", tw: "線上語音辨識"), t!("Голос отправляется в Майкрософт; без этого остаётся распознавание на компьютере", "Sends your voice to Microsoft; without it, speech is recognized on the PC", tw: "將您的語音傳送給 Microsoft；關閉時僅在電腦上辨識"), r"Software\Microsoft\Speech_OneCore\Settings\OnlineSpeechPrivacy", "HasAccepted", 1, 0)]
}

const INK: &str = r"HKCU\Software\Microsoft\InputPersonalization";
fn learns() -> Option<bool> { Some(reg::get_dword(INK, "RestrictImplicitInkCollection").unwrap_or(1) == 0 && reg::get_dword(INK, "RestrictImplicitTextCollection").unwrap_or(1) == 0) }
/// The four values Windows writes with its one switch.
fn flip_learns() {
    let on = learns() != Some(true);
    for name in ["RestrictImplicitInkCollection", "RestrictImplicitTextCollection"] { reg::set_dword(INK, name, u32::from(!on)); }
    reg::set_dword(&format!(r"{INK}\TrainedDataStore"), "HarvestContacts", on.into());
    reg::set_dword(r"HKCU\Software\Microsoft\Personalization\Settings", "AcceptedPrivacyPolicy", on.into());
}

const WAKE: &str = r"Software\Microsoft\Speech_OneCore\Settings\VoiceActivation\UserPreferenceForAllApps";
/// Apps that answer to a spoken word.
pub(super) fn voice() -> Vec<Row> {
    vec![
        toggle(t!("Приложения могут включаться голосом", "Let apps access voice activation services", tw: "允許應用程式存取語音啟用服務"), t!("Они слушают микрофон, ожидая своего слова", "They listen to the microphone for their word", tw: "它們會透過麥克風聆聽啟用字詞"), WAKE, "AgentActivationEnabled", 1, 1),
        toggle(t!("И на заблокированном экране", "Let apps use voice activation when this device is locked", tw: "裝置鎖定時允許應用程式使用語音啟用"), "", WAKE, "AgentActivationOnLockScreenEnabled", 1, 0),
        related(),
        more::row("privacy-speech"),
    ]
}

pub(super) fn inking() -> Vec<Row> {
    vec![hint(switch(t!("Личный словарь рукописного ввода и набора", "Custom inking and typing dictionary", tw: "自訂筆跡與輸入字典"), learns, flip_learns, "\u{E929}"), t!("Windows запоминает слова, которые вы пишете", "Windows learns the words you write", tw: "Windows 會學習您書寫的字詞"))]
}

const OFTEN: [(u32, u64, fn() -> &'static str); 5] = [
    (u32::MAX, 0, || t!("Автоматически", "Automatically (recommended)", tw: "自動（建議）")), (100, 1, || t!("Всегда", "Always", tw: "一律")),
    (1, 864_000_000_000, || t!("Раз в день", "Once a day", tw: "每天一次")), (1, 6_048_000_000_000, || t!("Раз в неделю", "Once a week", tw: "每週一次")), (0, 0, || t!("Никогда", "Never", tw: "永不")),
];
const FEEDBACK: &str = r"HKCU\Software\Microsoft\Siuf\Rules";
static ASKS: Choice = Choice {
    glyph: "\u{ED15}",
    items: || OFTEN.iter().map(|o| (o.2)().to_string()).collect(),
    cur: || match reg::get_dword(FEEDBACK, "NumberOfSIUFInPeriod") {
        None => Some(0),
        Some(0) => Some(4),
        Some(1) => {
            let span = reg::values(FEEDBACK).into_iter().find(|v| v.0 == "PeriodInNanoSeconds").and_then(|v| v.2.try_into().ok()).map(u64::from_le_bytes);
            Some(if span == Some(OFTEN[2].1) { 2 } else { 3 })
        }
        Some(_) => Some(1),
    },
    set: |i| if let Some(&(n, span, _)) = OFTEN.get(i) {
        if n == u32::MAX { reg::delete_value(FEEDBACK, "NumberOfSIUFInPeriod"); } else { reg::set_dword(FEEDBACK, "NumberOfSIUFInPeriod", n); }
        if span == 0 { reg::delete_value(FEEDBACK, "PeriodInNanoSeconds"); } else { _ = reg::set_value(FEEDBACK, "PeriodInNanoSeconds", 11, &span.to_le_bytes()); } // 11: REG_QWORD
    },
};

pub(super) fn diagnostics() -> Vec<Row> {
    vec![
        hint(switch(t!("Необязательные диагностические данные", "Send optional diagnostic data", tw: "傳送選用診斷資料"), admin::optional_data, admin::flip_optional, "\u{E9D9}"), t!("Сайты, приложения и сбои — в Майкрософт; нужны права администратора", "Websites, apps and errors, to Microsoft; needs administrator rights", tw: "將網站、應用程式與錯誤傳送給 Microsoft；需要系統管理員權限")),
        toggle(t!("Улучшать рукописный ввод и набор текста", "Improve inking and typing", tw: "改善筆跡與輸入"), t!("Отправляет написанное в Майкрософт", "Sends what you write to Microsoft", tw: "將您書寫的內容傳送給 Microsoft"), r"Software\Microsoft\Input\TIPC", "Enabled", 1, 0),
        toggle(t!("Советы и реклама по данным диагностики", "Tailored experiences", tw: "量身打造的體驗"), t!("Советы, реклама и рекомендации по диагностическим данным", "Tips, ads and recommendations made from your diagnostic data", tw: "依診斷資料提供提示、廣告與建議"), r"Software\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", 1, 1),
        ASKS.row(t!("Как часто Windows спрашивает отзыв", "Feedback frequency", tw: "意見反應頻率")),
        hint(folds::push_with("\u{E9D9}", t!("Просмотр и удаление данных", "View and delete diagnostic data", tw: "檢視和刪除診斷資料"), t!("Открыть", "Open", tw: "開啟"), Cmd::Web("https://account.microsoft.com/privacy")), t!("То, что хранит Майкрософт, в браузере", "What Microsoft keeps, in your browser", tw: "Microsoft 保留的資料，於瀏覽器中")),
    ]
}

const SEARCH: &str = r"Software\Microsoft\Windows\CurrentVersion\SearchSettings";
static SAFE: Choice = Choice {
    glyph: "\u{EA18}",
    items: || [t!("Выключен", "Off", tw: "關閉"), t!("Умеренный", "Moderate", tw: "中等"), t!("Строгий", "Strict", tw: "嚴格")].map(String::from).to_vec(),
    cur: || Some(sys::dword(HKEY_CURRENT_USER, SEARCH, "SafeSearchMode").unwrap_or(1).min(2) as usize),
    set: |i| _ = sys::set_hkcu_dword(SEARCH, "SafeSearchMode", i as u32),
};

pub(super) fn searching() -> Vec<Row> {
    vec![
        SAFE.row(t!("Безопасный поиск", "SafeSearch", tw: "安全搜尋")),
        head(t!("Поиск в облаке", "Cloud content search", tw: "雲端內容搜尋")),
        toggle(t!("Учётная запись Майкрософт", "Microsoft account", tw: "Microsoft 帳戶"), t!("Поиск в OneDrive, Outlook и других службах", "Search in OneDrive, Outlook and other services", tw: "搜尋 OneDrive、Outlook 與其他服務"), SEARCH, "IsMSACloudSearchEnabled", 1, 1),
        toggle(t!("Рабочая или учебная учётная запись", "Work or School account", tw: "公司或學校帳戶"), "", SEARCH, "IsAADCloudSearchEnabled", 1, 1),
        head(t!("Журнал", "History", tw: "歷程記錄")),
        toggle(t!("Журнал поиска на этом устройстве", "Search history on this device", tw: "此裝置上的搜尋歷程記錄"), "", SEARCH, "IsDeviceSearchHistoryEnabled", 1, 1),
        head(t!("Дополнительные параметры", "More settings", tw: "其他設定")),
        toggle(t!("Интересное в поиске Windows", "Show search highlights", tw: "顯示搜尋醒目提示"), t!("Поиск Fluent их не показывает", "Fluent's search never shows them", tw: "Fluent 的搜尋不會顯示"), SEARCH, "IsDynamicSearchBoxEnabled", 1, 1),
    ]
}

pub(super) fn access() -> Vec<Row> {
    let mut rows = vec![head(t!("Зрение", "Vision", tw: "視覺"))];
    rows.extend(more::of(ACCESS_PAGE).into_iter().take(7));
    rows.insert(7, page(CONTRAST_PAGE, background::contrast_about()));
    rows.push(head(t!("Слух", "Hearing", tw: "聽力")));
    rows.extend(more::of(ACCESS_PAGE).into_iter().skip(7).take(2));
    rows.push(head(t!("Управление", "Interaction", tw: "互動")));
    rows.extend(more::of(ACCESS_PAGE).into_iter().skip(9));
    rows.push(page(MOUSE_PAGE, t!("Кнопки, скорость указателя, прокрутка", "Buttons, mouse pointer speed, scrolling", tw: "按鈕、滑鼠指標速度、捲動")));
    rows
}

pub(super) fn keys() -> Vec<Row> {
    let mut rows = key_help::rows();
    rows.push(hint(switch(t!("Подчёркивать клавиши доступа", "Underline access keys", tw: "為便捷鍵加上底線"), knobs::cues, knobs::flip_cues, "\u{E8DC}"), t!("В меню, даже когда Alt не нажат", "In menus, even when Alt is not held", tw: "在功能表中，即使未按住 Alt")));
    rows.push(toggle(t!("Print Screen открывает снимок экрана", "Use the Print screen key to open screen capture", tw: "使用 Print Screen 鍵開啟螢幕擷取"), "", r"Control Panel\Keyboard", "PrintScreenKeyForSnippingEnabled", 1, 1));
    rows.push(related());
    rows.push(page(TYPING_PAGE, t!("Подсказки, повтор клавиш", "Text suggestions, key repeat, preferences", tw: "文字建議、按鍵重複、喜好設定")));
    rows
}
