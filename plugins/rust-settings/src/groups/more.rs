//! The pages that are only settings of Windows: one line each. Their numbers follow those of `state.rs`.

use super::*;

pub(crate) struct More {
    /// Words that open it; the first is its name in `id`.
    pub(crate) keys: &'static [&'static str],
    pub(crate) name: fn() -> &'static str,
    about: fn() -> &'static str,
    pub(crate) glyph: &'static str,
    /// The page that leads to it.
    pub(crate) up: usize,
    pub(crate) rows: fn() -> Vec<Row>,
}

const fn m(up: usize, keys: &'static [&'static str], glyph: &'static str, name: fn() -> &'static str, about: fn() -> &'static str, rows: fn() -> Vec<Row>) -> More { More { keys, name, about, glyph, up, rows } }

pub(crate) const COUNT: usize = 30;
/// In the order of the pages that lead to them.
pub(crate) static MORE: [More; COUNT] = [
    m(SYSTEM_PAGE, &["activation"], "\u{E930}", || t!("Активация", "Activation", tw: "啟用"), || t!("Состояние активации, ключ продукта", "Activation state, subscriptions, product key", tw: "啟用狀態、訂閱、產品金鑰"), people::activation),
    m(SYSTEM_PAGE, &["recovery"], "\u{E777}", || t!("Восстановление", "Recovery", tw: "復原"), || t!("Сброс, особые варианты загрузки", "Reset, advanced startup, go back", tw: "重設、進階啟動、回復"), people::recovery),
    m(DEVICES_PAGE, &["printers"], "\u{E749}", || t!("Принтеры и сканеры", "Printers & scanners", tw: "印表機與掃描器"), || t!("Настройки, очередь печати", "Preferences, print queue", tw: "喜好設定、列印佇列"), machines::printers),
    m(DEVICES_PAGE, &["autoplay"], "\u{EC57}", || t!("Автозапуск", "AutoPlay", tw: "自動播放"), || t!("Действия для съёмных дисков и карт памяти", "Defaults for removable drives and memory cards", tw: "卸除式磁碟機和記憶卡的預設值"), machines::autoplay),
    m(DEVICES_PAGE, &["usb"], "\u{E88E}", || "USB", || t!("Уведомления", "Notifications", tw: "通知"), machines::usb),
    m(PERSONALIZE_PAGE, &["fonts"], "\u{E8D2}", || t!("Шрифты", "Fonts", tw: "字型"), || t!("Установка, список", "Install, manage", tw: "安裝、管理"), machines::fonts),
    m(PERSONALIZE_PAGE, &["lighting", "personalization-lighting"], "\u{E781}", || t!("Динамическое освещение", "Dynamic Lighting", tw: "動態光源"), || t!("Подключённые устройства, эффекты", "Connected devices, effects, app settings", tw: "已連線的裝置、效果、應用程式設定"), people::lighting),
    m(PROGRAMS_PAGE, &["videoplayback"], "\u{E714}", || t!("Воспроизведение видео", "Video playback", tw: "影片播放"), || t!("Улучшение видео, HDR", "Video adjustments, HDR streaming", tw: "影片調整、HDR 串流"), people::video),
    m(ACCOUNTS_PAGE, &["yourinfo"], "\u{E77B}", || t!("Ваши данные", "Your info", tw: "您的資訊"), || t!("Фото профиля, учётная запись", "Profile photo, account", tw: "個人檔案相片、帳戶"), people::info),
    m(ACCOUNTS_PAGE, &["otherusers"], "\u{E8FA}", || t!("Другие пользователи", "Other users", tw: "其他使用者"), || t!("Кто ещё пользуется компьютером", "Who else uses this PC", tw: "還有誰使用此電腦"), people::others),
    m(TIME_PAGE, &["dateandtime"], "\u{EC92}", || t!("Дата и время", "Date & time", tw: "日期和時間"), || t!("Часовые пояса, автоматические часы", "Time zones, automatic clock settings, calendar display", tw: "時區、自動時鐘設定、行事曆顯示"), clock::date),
    m(TIME_PAGE, &["regionlanguage", "region", "language"], "\u{F2B7}", || t!("Язык и регион", "Language & region", tw: "語言與地區"), || t!("По региону Windows пишет даты и время", "Windows and some apps format dates and times based on your region", tw: "Windows 和某些應用程式會依您的地區設定日期和時間格式"), clock::region),
    m(GAMING_PAGE, &["gamebar", "gaming-gamebar"], "\u{EC4A}", || "Game Bar", || t!("Кнопка геймпада", "Controller and keyboard shortcuts", tw: "控制器與鍵盤快速鍵"), people::game_bar),
    m(GAMING_PAGE, &["captures", "gaming-gamedvr"], "\u{E722}", || t!("Клипы", "Captures", tw: "擷取"), || t!("Место хранения, запись игр", "Save location, recording preferences", tw: "儲存位置、錄製喜好設定"), people::captures),
    m(GAMING_PAGE, &["gamemode", "gaming-gamemode"], "\u{E7FC}", || t!("Режим игры", "Game Mode", tw: "遊戲模式"), || t!("Больше ресурсов игре", "Optimize your PC for play", tw: "讓電腦更適合遊玩"), people::game_mode),
    m(ACCESS_PAGE, &["textsize", "easeofaccess-display"], "\u{E8E9}", || t!("Размер текста", "Text size", tw: "文字大小"), || t!("Размер текста в Windows и приложениях", "Text size that appears throughout Windows and your apps", tw: "Windows 和應用程式中顯示的文字大小"), see::text_size),
    m(ACCESS_PAGE, &["visualeffects", "easeofaccess-visualeffects"], "\u{EB3C}", || t!("Визуальные эффекты", "Visual effects", tw: "視覺效果"), || t!("Полосы прокрутки, прозрачность, анимация", "Scroll bars, transparency, animations, notification timeout", tw: "捲軸、透明度、動畫、通知逾時"), see::effects),
    m(ACCESS_PAGE, &["mousepointer", "easeofaccess-mousepointer"], "\u{E8B0}", || t!("Указатель мыши и касание", "Mouse pointer and touch", tw: "滑鼠指標與觸控"), || t!("Цвет, размер указателя", "Mouse pointer color, size", tw: "滑鼠指標色彩、大小"), see::pointer),
    m(ACCESS_PAGE, &["textcursor", "easeofaccess-cursor"], "\u{E8AC}", || t!("Текстовый курсор", "Text cursor", tw: "文字游標"), || t!("Вид и толщина", "Appearance and thickness", tw: "外觀和粗細"), see::caret),
    m(ACCESS_PAGE, &["magnifier", "easeofaccess-magnifier"], "\u{E71E}", || t!("Экранная лупа", "Magnifier", tw: "放大鏡"), || t!("Чтение, шаг увеличения", "Magnifier reading, zoom increment", tw: "放大鏡朗讀、縮放增量"), see::magnifier),
    m(ACCESS_PAGE, &["colorfilter", "easeofaccess-colorfilter"], "\u{E790}", || t!("Цветовые фильтры", "Color filters", tw: "色彩篩選"), || t!("Для дальтонизма, оттенки серого, инверсия", "Colorblindness filters, grayscale, inverted", tw: "色盲篩選、灰階、反轉"), see::filters),
    m(ACCESS_PAGE, &["narrator", "easeofaccess-narrator"], "\u{ED4D}", || t!("Экранный диктор", "Narrator", tw: "朗讀程式"), || t!("Читает то, что на экране", "Reads what is on the screen", tw: "朗讀螢幕上的內容"), see::narrator),
    m(ACCESS_PAGE, &["easeofaccess-audio", "monoaudio"], "\u{E995}", || t!("Звук", "Audio", tw: "音訊"), || t!("Монозвук, звуковые уведомления", "Mono audio, audio notifications", tw: "單聲道音訊、音訊通知"), hear::audio),
    m(ACCESS_PAGE, &["closedcaptioning", "captions", "easeofaccess-closedcaptioning"], "\u{E7F0}", || t!("Субтитры", "Captions", tw: "輔助字幕"), || t!("Стили, живые субтитры", "Styles, live captions", tw: "樣式、即時輔助字幕"), hear::captions),
    m(ACCESS_PAGE, &["easeofaccess-keyboard", "stickykeys"], "\u{E765}", || t!("Клавиатура", "Keyboard", tw: "鍵盤"), || t!("Залипание, фильтрация, озвучивание клавиш", "Sticky keys, filter keys, toggle keys, print screen", tw: "相黏鍵、篩選鍵、切換鍵、Print Screen"), privacy::keys),
    m(PRIVACY_PAGE, &["privacy-general", "advertising"], "\u{E72E}", || t!("Общие", "General", tw: "一般"), || t!("Рекламный идентификатор, местное содержимое", "Advertising ID, local content, app launches, settings suggestions", tw: "廣告識別碼、當地內容、應用程式啟動、設定建議"), privacy::general),
    m(PRIVACY_PAGE, &["privacy-speech"], "\u{E720}", || t!("Речь", "Speech", tw: "語音"), || t!("Распознавание речи через интернет", "Online speech recognition", tw: "線上語音辨識"), privacy::speech),
    m(PRIVACY_PAGE, &["privacy-speechtyping", "inking"], "\u{E929}", || t!("Рукописный ввод и набор", "Inking & typing personalization", tw: "筆跡與輸入個人化"), || t!("Личный словарь", "Personal dictionary, word list", tw: "個人字典、單字清單"), privacy::inking),
    m(PRIVACY_PAGE, &["privacy-feedback", "diagnostics"], "\u{E9D9}", || t!("Диагностика и отзывы", "Diagnostics & feedback", tw: "診斷與意見反應"), || t!("Диагностические данные, частота отзывов", "Diagnostic data, inking and typing data, tailored experiences", tw: "診斷資料、筆跡與輸入資料、量身打造的體驗"), privacy::diagnostics),
    m(PRIVACY_PAGE, &["search-permissions", "searching"], "\u{E721}", || t!("Поиск", "Search", tw: "搜尋"), || t!("Безопасный поиск, поиск в облаке, журнал", "SafeSearch, cloud content search, search history", tw: "安全搜尋、雲端內容搜尋、搜尋歷程記錄"), privacy::searching),
];

/// The number of the page `key` names.
pub(crate) fn id(key: &str) -> usize { FIRST_MORE + MORE.iter().position(|m| m.keys[0] == key).unwrap_or(0) }

pub(crate) fn get(page: usize) -> Option<&'static More> { MORE.get(page.checked_sub(FIRST_MORE)?) }

/// The rows that lead to the pages under `up`.
pub(super) fn of(up: usize) -> Vec<Row> { MORE.iter().enumerate().filter(|(_, m)| m.up == up).map(|(i, m)| page(FIRST_MORE + i, (m.about)())).collect() }

/// One of them, by its name.
pub(super) fn row(key: &str) -> Row { let i = id(key); page(i, get(i).map_or("", |m| (m.about)())) }

#[cfg(test)]
#[test]
fn no_two_pages_answer_to_one_word() {
    let mut all: Vec<&str> = page_keys().flatten().copied().collect();
    let n = all.len();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), n);
    assert!(MORE.iter().all(|m| !(m.name)().is_empty() && !(m.about)().is_empty()));
}
