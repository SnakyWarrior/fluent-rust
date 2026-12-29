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

pub(crate) const COUNT: usize = 64;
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
    m(PRIVACY_PAGE, &["findmydevice"], "\u{E707}", || t!("Поиск устройства", "Find my device", tw: "尋找我的裝置"), || t!("Найти устройство, если оно потерялось", "Track your device if you think you've lost it", tw: "在您認為遺失裝置時追蹤"), privacy::find),
    m(PRIVACY_PAGE, &["privacy-general", "advertising"], "\u{E72E}", || t!("Общие", "General", tw: "一般"), || t!("Рекламный идентификатор, местное содержимое", "Advertising ID, local content, app launches, settings suggestions", tw: "廣告識別碼、當地內容、應用程式啟動、設定建議"), privacy::general),
    m(PRIVACY_PAGE, &["privacy-speech"], "\u{E720}", || t!("Речь", "Speech", tw: "語音"), || t!("Распознавание речи через интернет", "Online speech recognition", tw: "線上語音辨識"), privacy::speech),
    m(PRIVACY_PAGE, &["privacy-speechtyping", "inking"], "\u{E929}", || t!("Рукописный ввод и набор", "Inking & typing personalization", tw: "筆跡與輸入個人化"), || t!("Личный словарь", "Personal dictionary, word list", tw: "個人字典、單字清單"), privacy::inking),
    m(PRIVACY_PAGE, &["privacy-feedback", "diagnostics"], "\u{E9D9}", || t!("Диагностика и отзывы", "Diagnostics & feedback", tw: "診斷與意見反應"), || t!("Диагностические данные, частота отзывов", "Diagnostic data, inking and typing data, tailored experiences", tw: "診斷資料、筆跡與輸入資料、量身打造的體驗"), privacy::diagnostics),
    m(PRIVACY_PAGE, &["search-permissions", "searching"], "\u{E721}", || t!("Поиск", "Search", tw: "搜尋"), || t!("Безопасный поиск, поиск в облаке, журнал", "SafeSearch, cloud content search, search history", tw: "安全搜尋、雲端內容搜尋、搜尋歷程記錄"), privacy::searching),
    m(SYSTEM_PAGE, &["troubleshoot"], "\u{E90F}", || t!("Устранение неполадок", "Troubleshoot", tw: "疑難排解"), || t!("Сеть, звук, печать, обновления", "Network, sound, printing, updates", tw: "網路、音效、列印、更新"), repair::rows),
    m(SYSTEM_PAGE, &["project"], "\u{EBC6}", || t!("Проецирование на этот компьютер", "Projecting to this PC", tw: "投影到此電腦"), || t!("Разрешения, код сопряжения", "Permissions, pairing PIN, discoverability", tw: "權限、配對 PIN、可探索性"), reach::project),
    m(SYSTEM_PAGE, &["remotedesktop"], "\u{E8AF}", || t!("Удалённый рабочий стол", "Remote Desktop", tw: "遠端桌面"), || t!("Пользователи и разрешения", "Remote Desktop users, connection permissions", tw: "遠端桌面使用者、連線權限"), reach::remote),
    m(SYSTEM_PAGE, &["parts"], "\u{E74C}", || t!("Части самой Windows", "Windows' own parts", tw: "Windows 內建部分"), || t!("Что из оболочки Windows заменяет Fluent", "Which of Windows' own shell Fluent stands in for", tw: "Fluent 取代哪些 Windows 介面"), parts::rows),
    m(0, &["graphics", "display-advancedgraphics"], "\u{E950}", || t!("Графика", "Graphics", tw: "圖形"), || t!("Видеокарта для каждого приложения", "The graphics card for each app", tw: "各應用程式使用的顯示卡"), programs::graphics),
    m(STORAGE_PAGE, &["savelocations"], "\u{E8B7}", || t!("Место сохранения нового содержимого", "Where new content is saved", tw: "新內容的儲存位置"), || t!("Папки для новых файлов", "The folders of new files", tw: "新檔案的資料夾"), programs::places),
    m(DEVICES_PAGE, &["camera"], "\u{E722}", || t!("Камеры", "Cameras", tw: "相機"), || t!("Подключённые камеры", "Connected cameras", tw: "已連線的相機"), devices::camera_rows),
    m(DEVICES_PAGE, &["touchpad", "devices-touchpad"], "\u{EFA5}", || t!("Сенсорная панель", "Touchpad", tw: "觸控板"), || t!("Касания, жесты, прокрутка", "Taps, gestures, scrolling, zooming", tw: "點選、手勢、捲動、縮放"), devices::touchpad_rows),
    m(DEVICES_PAGE, &["pen"], "\u{EDC6}", || t!("Перо и Windows Ink", "Pen & Windows Ink", tw: "手寫筆與 Windows Ink"), || t!("Рука, эффекты пера", "The hand you write with, effects", tw: "慣用手、效果"), devices::pen_rows),
    m(PROGRAMS_PAGE, &["optionalfeatures"], "\u{E710}", || t!("Дополнительные компоненты", "Optional features", tw: "選用功能"), || t!("Компоненты Windows", "Extra functionality for your device", tw: "裝置的額外功能"), programs::features),
    m(PROGRAMS_PAGE, &["appsforwebsites"], "\u{E71B}", || t!("Приложения для веб-сайтов", "Apps for websites", tw: "網站應用程式"), || t!("Сайты, которые открываются в приложении", "Websites that can open in an app instead of a browser", tw: "可在應用程式而非瀏覽器中開啟的網站"), programs::websites),
    m(ACCOUNTS_PAGE, &["signinoptions"], "\u{E192}", || t!("Варианты входа", "Sign-in options", tw: "登入選項"), || t!("Windows Hello, пароль, динамическая блокировка", "Windows Hello, security key, password, dynamic lock", tw: "Windows Hello、安全性金鑰、密碼、動態鎖定"), signin::options),
    m(ACCOUNTS_PAGE, &["emailandaccounts"], "\u{E715}", || t!("Электронная почта и учётные записи", "Email & accounts", tw: "電子郵件與帳戶"), || t!("Учётные записи приложений", "Accounts used by email, calendar, and contacts", tw: "電子郵件、行事曆和連絡人使用的帳戶"), signin::mail),
    m(ACCOUNTS_PAGE, &["family", "family-group"], "\u{E716}", || t!("Семья", "Family", tw: "家庭"), || t!("Управление семейной группой", "Manage your family group", tw: "管理您的家庭群組"), signin::family),
    m(ACCOUNTS_PAGE, &["backup"], "\u{E898}", || t!("Архивация", "Windows backup", tw: "Windows 備份"), || t!("Копия файлов, точка восстановления", "A copy of your files, restore points", tw: "檔案副本、還原點"), signin::backup),
    m(ACCOUNTS_PAGE, &["workplace"], "\u{E821}", || t!("Доступ к учётной записи места работы или учёбы", "Access work or school", tw: "存取公司或學校資源"), || t!("Почта, приложения и сеть организации", "Organization resources like email, apps, and network", tw: "電子郵件、應用程式和網路等組織資源"), signin::work),
    m(TIME_PAGE, &["speech"], "\u{E720}", || t!("Голосовые функции", "Speech", tw: "語音"), || t!("Голоса, скорость, микрофон", "Voices, their speed, microphone", tw: "語音、速度、麥克風"), tongues::speech),
    m(TYPING_PAGE, &["keyboardadvanced", "keyboard-advanced"], "\u{E765}", || t!("Дополнительные параметры клавиатуры", "Advanced keyboard settings", tw: "進階鍵盤設定"), || t!("Метод ввода по умолчанию, смена языка", "Default input method, switching languages", tw: "預設輸入法、切換語言"), tongues::keyboard),
    m(SYSTEM_PAGE, &["tools", "administrativetools"], "\u{EC7A}", || t!("Инструменты Windows", "Windows Tools", tw: "Windows 工具"), || t!("Устройства, диски, службы, брандмауэр, сертификаты", "Devices, disks, services, firewall rules, certificates", tw: "裝置、磁碟、服務、防火牆規則、憑證"), consoles::rows),
    m(WU_PAGE, &["updatehistory", "windowsupdate-history"], "\u{E81C}", || t!("Журнал обновлений", "Update history", tw: "更新記錄"), || t!("Установленные обновления, удаление", "Updates that were installed, uninstall updates", tw: "已安裝的更新、解除安裝更新"), updates::history),
    m(WU_PAGE, &["updateoptions", "windowsupdate-options", "windowsupdate-activehours", "windowsupdate-restartoptions"], "\u{E9E9}", || t!("Дополнительные параметры", "Advanced options", tw: "進階選項"), || t!("Оптимизация доставки, необязательные обновления, период активности", "Delivery optimization, optional updates, active hours, other update settings", tw: "傳遞最佳化、選用更新、使用時間、其他更新設定"), update_options::rows),
    m(WU_PAGE, &["windowsinsider"], "\u{EBE8}", || t!("Программа предварительной оценки Windows", "Windows Insider Program", tw: "Windows 測試人員計畫"), || t!("Предварительные сборки Windows", "Get preview builds of Windows to share feedback on new features and updates", tw: "取得 Windows 預覽組建"), update_options::insider),
    m(FIRST_MORE + 50, &["uninstallupdates"], "\u{E74D}", || t!("Удаление обновлений", "Uninstall updates", tw: "解除安裝更新"), || t!("Убрать обновление, после которого возникла проблема", "Take off an update that causes a problem", tw: "移除造成問題的更新"), updates::uninstall),
    m(FIRST_MORE + 51, &["optionalupdates", "windowsupdate-optionalupdates"], "\u{E896}", || t!("Необязательные обновления", "Optional updates", tw: "選用更新"), || t!("Компоненты, исправления и драйверы", "Feature, quality, and driver updates", tw: "功能、品質和驅動程式更新"), updates::optional),
    m(FIRST_MORE + 51, &["deliveryoptimization", "delivery-optimization"], "\u{E774}", || t!("Оптимизация доставки", "Delivery Optimization", tw: "傳遞最佳化"), || t!("Загрузка с других ПК, активность", "Downloads from other PCs, activity monitor", tw: "從其他電腦下載、活動監視器"), update_options::sharing),
    m(SYSTEM_PAGE, &["screenshots"], "\u{E722}", || t!("Снимки экрана", "Screenshots", tw: "螢幕擷取畫面"), || t!("Клавиша Print Screen, папка, формат, запись экрана", "The Print Screen key, folder, format, screen recording", tw: "Print Screen 鍵、資料夾、格式、螢幕錄製"), topbar_opts::shots::rows),
    m(SYSTEM_PAGE, &["fileexplorer"], "\u{EC50}", || t!("Проводник", "File Explorer", tw: "檔案總管"), || t!("Размеры и даты папок, вставка файлов, переименование", "Sizes and dates of folders, pasting files, renaming", tw: "資料夾大小與日期、貼上檔案、重新命名"), topbar_opts::enhancements::rows),
    m(MOUSE_PAGE, &["pointers", "mousepointers", "cursors"], "\u{E8B0}", || t!("Указатели мыши", "Mouse pointers", tw: "滑鼠指標"), || t!("Схема, картинка каждого указателя, тень", "The scheme, the picture of each pointer, shadow", tw: "配置、每個指標的圖片、陰影"), pointers::rows),
    m(1, &["sounds", "soundscheme"], "\u{E767}", || t!("Звуки Windows", "Windows sounds", tw: "Windows 音效"), || t!("Звуковая схема, звуки событий", "Sound scheme, the sound of each event", tw: "音效配置、各事件的音效"), sounds::rows),
    m(SYSTEM_PAGE, &["nearbysharing", "crossdevice"], "\u{E72D}", || t!("Обмен с устройствами поблизости", "Nearby sharing", tw: "附近分享"), || t!("Кто может отправлять, папка полученных файлов", "Discoverability, received files location", tw: "可搜尋性、接收檔案的位置"), nearby::rows),
    m(NET_PAGE, &["knownnetworks", "network-wifisettings"], "\u{E701}", || t!("Известные сети Wi-Fi", "Manage known networks", tw: "管理已知網路"), || t!("Сети, которые помнит компьютер", "The Wi-Fi networks this PC remembers", tw: "此電腦記住的 Wi-Fi 網路"), known::rows),
    m(ACCESS_PAGE, &["voiceaccess", "easeofaccess-speechrecognition"], "\u{E720}", || t!("Голос", "Voice", tw: "語音"), || t!("Голосовой доступ, голосовой ввод", "Voice access, voice typing", tw: "語音存取、語音輸入"), hear::by_voice),
    m(PRIVACY_PAGE, &["privacy-voiceactivation"], "\u{E720}", || t!("Активация голосом", "Voice activation", tw: "語音啟用"), || t!("Приложения, которые ждут своего слова", "Apps that wait for a spoken word", tw: "等待語音字詞的應用程式"), privacy::voice),
];

/// The number of the page `key` names.
pub(crate) fn id(key: &str) -> usize { FIRST_MORE + MORE.iter().position(|m| m.keys[0] == key).unwrap_or(0) }

pub(crate) fn get(page: usize) -> Option<&'static More> { MORE.get(page.checked_sub(FIRST_MORE)?) }

/// The rows that lead to the pages under `up`.
pub(super) fn of(up: usize) -> Vec<Row> { MORE.iter().enumerate().filter(|(_, m)| m.up == up).map(|(i, m)| page(FIRST_MORE + i, (m.about)())).collect() }

/// One of them, by its name.
pub(super) fn row(key: &str) -> Row { link(id(key)) }
pub(super) fn link(i: usize) -> Row { page(i, get(i).map_or("", |m| (m.about)())) }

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
