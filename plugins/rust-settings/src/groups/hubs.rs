//! The pages that are lists of other pages, in Windows' order.

use super::*;

pub(super) fn rows(hub: usize) -> Vec<Row> {
    match hub {
        SYSTEM_PAGE => vec![
            page(0, t!("Мониторы, яркость, ночной свет", "Monitors, brightness, night light, display profile", tw: "監視器、亮度、夜間光線")),
            page(1, t!("Громкость, устройства вывода и ввода", "Volume levels, output, input, sound devices", tw: "音量、輸出、輸入、音效裝置")),
            page(NOTIFY_PAGE, t!("Оповещения приложений и системы", "Alerts from apps and system, do not disturb", tw: "來自應用程式與系統的警示、請勿打擾")),
            page(2, t!("Экран и сон, режим питания, экономия энергии", "Screen and sleep, battery usage, energy saver", tw: "螢幕與睡眠、電池使用量、省電")),
            page(STORAGE_PAGE, t!("Место на дисках, диски, очистка", "Storage space, drives, cleanup", tw: "儲存空間、磁碟機、清理")),
            page(MULTITASK_PAGE, t!("Прикрепление окон, рабочие столы, переключение задач", "Snap windows, desktops, task switching", tw: "貼齊視窗、桌面、工作切換")),
            page(DEVELOPERS_PAGE, t!("Параметры для разработки", "These settings are intended for development use only", tw: "這些設定僅供開發使用")),
            windows(t!("Активация", "Activation", tw: "啟用"), t!("Состояние активации, подписки, ключ продукта", "Activation state, subscriptions, product key", tw: "啟用狀態、訂閱、產品金鑰"), "ms-settings:activation"),
            windows(t!("Устранение неполадок", "Troubleshoot", tw: "疑難排解"), t!("Средства и журнал", "Recommended troubleshooters, preferences, history", tw: "建議的疑難排解員、喜好設定、歷程記錄"), "ms-settings:troubleshoot"),
            windows(t!("Восстановление", "Recovery", tw: "復原"), t!("Сброс, особые варианты загрузки, возврат", "Reset, advanced startup, go back", tw: "重設、進階啟動、返回"), "ms-settings:recovery"),
            windows(t!("Проецирование на этот компьютер", "Projecting to this PC", tw: "投影到此電腦"), t!("Разрешения, код сопряжения", "Permissions, pairing PIN, discoverability", tw: "權限、配對 PIN、可探索性"), "ms-settings:project"),
            windows(t!("Удалённый рабочий стол", "Remote Desktop", tw: "遠端桌面"), t!("Пользователи и разрешения", "Remote Desktop users, connection permissions", tw: "遠端桌面使用者、連線權限"), "ms-settings:remotedesktop"),
            page(CLIPBOARD_PAGE, t!("Журнал, синхронизация, очистка", "Cut and copy history, sync, clear", tw: "剪下和複製歷程記錄、同步、清除")),
            page(WINRUST_UPDATE_PAGE, t!("Версия, проверка и установка", "Version, check and install", tw: "版本、檢查與安裝")),
            page(ABOUT_PAGE, t!("Характеристики устройства, Windows и Fluent", "Device, Windows and Fluent specifications", tw: "裝置、Windows 與 Fluent 規格")),
        ],
        DEVICES_PAGE => vec![
            page(BT_PAGE, t!("Устройства, сопряжение, передача файлов, режим «в самолёте»", "Devices, pairing, file transfer, airplane mode", tw: "裝置、配對、檔案傳輸、飛航模式")),
            windows(t!("Принтеры и сканеры", "Printers & scanners", tw: "印表機與掃描器"), t!("Параметры, устранение неполадок", "Preferences, troubleshoot", tw: "喜好設定、疑難排解"), "ms-settings:printers"),
            page(PHONE_PAGE, t!("Связь с телефоном, сопряжение", "Phone Link, pairing", tw: "手機連結、配對")),
            windows(t!("Камеры", "Cameras", tw: "相機"), t!("Подключённые камеры, изображение по умолчанию", "Connected cameras, default image settings", tw: "已連線的相機、預設影像設定"), "ms-settings:camera"),
            page(MOUSE_PAGE, t!("Кнопки, скорость указателя, прокрутка", "Buttons, mouse pointer speed, scrolling", tw: "按鈕、滑鼠指標速度、捲動")),
            page(SHORTCUTS_PAGE, t!("Клавиши Fluent", "The keys of Fluent", tw: "Fluent 的按鍵")),
            windows(t!("Сенсорная панель", "Touchpad", tw: "觸控板"), t!("Касания, жесты, прокрутка", "Taps, gestures, scrolling, zooming", tw: "點選、手勢、捲動、縮放"), "ms-settings:devices-touchpad"),
            windows(t!("Перо и Windows Ink", "Pen & Windows Ink", tw: "手寫筆與 Windows Ink"), t!("Рукописный ввод, кнопки пера", "Handwriting, pen shortcuts", tw: "手寫、手寫筆快速鍵"), "ms-settings:pen"),
            windows(t!("Автозапуск", "AutoPlay", tw: "自動播放"), t!("Для съёмных дисков и карт памяти", "Defaults for removable drives and memory cards", tw: "卸除式磁碟機和記憶卡的預設值"), "ms-settings:autoplay"),
            windows("USB", t!("Уведомления, экономия заряда", "Notifications, battery saver", tw: "通知、省電"), "ms-settings:usb"),
        ],
        PERSONALIZE_PAGE => {
            let mut rows = vec![
                page(WALL_PAGE, t!("Фон рабочего стола, экран блокировки, живые обои", "Desktop background, lock screen, live wallpapers", tw: "桌面背景、鎖定畫面、動態桌布")),
                page(COLORS_PAGE, t!("Цвет элементов, прозрачность, режим", "Accent color, transparency effects, color theme", tw: "輔色、透明效果、色彩佈景主題")),
                page(THEMES_PAGE, t!("Готовые темы, значки рабочего стола", "Windows' themes, desktop icons", tw: "Windows 佈景主題、桌面圖示")),
                page(START_PAGE, t!("Недавние приложения и файлы, вид списка", "Recent apps and items, layout", tw: "最近的應用程式與項目、版面配置")),
            ];
            if topbar_installed() { rows.push(page(TOPBAR_PAGE, t!("Поведение, значки, часы, поиск", "Taskbar behaviors, icons, clock, search", tw: "工作列行為、圖示、時鐘、搜尋"))); }
            rows.extend([
                page(MENU_PAGE, t!("Что добавляют в него программы", "What programs add to it", tw: "程式新增到其中的項目")),
                page(PERSONAL_PAGE, t!("Стиль, значки, шрифт и язык этих программ", "Style, icons, font and language of these programs", tw: "這些程式的樣式、圖示、字型與語言")),
                windows(t!("Шрифты", "Fonts", tw: "字型"), t!("Установка и управление", "Install, manage", tw: "安裝、管理"), "ms-settings:fonts"),
                windows(t!("Динамическая подсветка", "Dynamic Lighting", tw: "動態光效"), t!("Устройства с подсветкой", "Connected devices, effects, app settings", tw: "已連線的裝置、效果、應用程式設定"), "ms-settings:personalization-lighting"),
            ]);
            rows
        }
        PROGRAMS_PAGE => vec![
            page(APPS_PAGE, t!("Удаление и сведения о приложениях", "Uninstall and manage apps on your PC", tw: "解除安裝並管理電腦上的應用程式")),
            page(DEFAULT_APPS_PAGE, t!("Чем открываются файлы и ссылки", "Defaults for file and link types, other defaults", tw: "檔案和連結類型的預設值、其他預設值")),
            windows(t!("Автономные карты", "Offline maps", tw: "離線地圖"), t!("Загрузка и обновление", "Downloads, updates", tw: "下載、更新"), "ms-settings:maps"),
            windows(t!("Дополнительные компоненты", "Optional features", tw: "選用功能"), t!("Компоненты Windows", "Extra functionality for your device", tw: "裝置的額外功能"), "ms-settings:optionalfeatures"),
            windows(t!("Приложения для веб-сайтов", "Apps for websites", tw: "網站應用程式"), t!("Сайты, которые открываются в приложении", "Websites that can open in an app instead of a browser", tw: "可在應用程式而非瀏覽器中開啟的網站"), "ms-settings:appsforwebsites"),
            windows(t!("Воспроизведение видео", "Video playback", tw: "影片播放"), t!("Обработка видео, HDR", "Video adjustments, HDR streaming", tw: "影片調整、HDR 串流"), "ms-settings:videoplayback"),
            page(STARTUP_PAGE, t!("Приложения, которые запускаются при входе", "Apps that start automatically when you sign in", tw: "登入時自動啟動的應用程式")),
        ],
        _ => vec![
            windows(t!("Дата и время", "Date & time", tw: "日期與時間"), t!("Часовой пояс, автоматическая установка", "Time zones, automatic clock settings, calendar display", tw: "時區、自動時鐘設定、行事曆顯示"), "ms-settings:dateandtime"),
            windows(t!("Язык и регион", "Language & region", tw: "語言與地區"), t!("Языки Windows и форматы", "Windows and some apps format dates and times based on your region", tw: "Windows 與部分應用程式依地區格式化日期和時間"), "ms-settings:regionlanguage"),
            page(TYPING_PAGE, t!("Подсказки, повтор клавиш", "Text suggestions, key repeat, preferences", tw: "文字建議、按鍵重複、喜好設定")),
            windows(t!("Голосовые функции", "Speech", tw: "語音"), t!("Язык речи, микрофон, голоса", "Speech language, speech recognition microphone, voices", tw: "語音語言、語音辨識麥克風、語音"), "ms-settings:speech"),
            knobs::toggle(t!("Секунды в часах панели задач", "Show seconds in the taskbar's clock", tw: "在工作列時鐘中顯示秒數"), "", r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowSecondsInSystemClock", 1, 0),
        ],
    }
}

pub(super) fn accounts() -> Vec<Row> {
    vec![
        windows(t!("Ваши данные", "Your info", tw: "您的資訊"), t!("Фото профиля, учётная запись", "Profile photo, account", tw: "個人檔案相片、帳戶"), "ms-settings:yourinfo"),
        windows(t!("Варианты входа", "Sign-in options", tw: "登入選項"), t!("Windows Hello, ключ безопасности, пароль", "Windows Hello, security key, password, dynamic lock", tw: "Windows Hello、安全性金鑰、密碼、動態鎖定"), "ms-settings:signinoptions"),
        windows(t!("Электронная почта и учётные записи", "Email & accounts", tw: "電子郵件與帳戶"), t!("Учётные записи почты, календаря и контактов", "Accounts used by email, calendar, and contacts", tw: "電子郵件、行事曆和連絡人使用的帳戶"), "ms-settings:emailandaccounts"),
        windows(t!("Семья", "Family", tw: "家庭"), t!("Управление семейной группой", "Manage your family group", tw: "管理您的家庭群組"), "ms-settings:family-group"),
        windows(t!("Другие пользователи", "Other users", tw: "其他使用者"), t!("Доступ к устройству, рабочие и учебные пользователи", "Device access, work or school users, kiosk", tw: "裝置存取、公司或學校使用者"), "ms-settings:otherusers"),
        windows(t!("Программа архивации", "Windows backup", tw: "Windows 備份"), t!("Файлы, приложения и параметры", "Back up your files, apps, preferences to restore them across devices", tw: "備份檔案、應用程式、喜好設定以跨裝置還原"), "ms-settings:backup"),
        windows(t!("Доступ к учётной записи места работы или учёбы", "Access work or school", tw: "存取公司或學校資源"), t!("Почта, приложения и сеть организации", "Organization resources like email, apps, and network", tw: "電子郵件、應用程式和網路等組織資源"), "ms-settings:workplace"),
    ]
}
