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
            more::row("screenshots"),
            more::row("fileexplorer"),
            page(DEVELOPERS_PAGE, t!("Параметры для разработки", "These settings are intended for development use only", tw: "這些設定僅供開發使用")),
            more::row("activation"),
            more::row("troubleshoot"),
            more::row("recovery"),
            more::row("nearbysharing"),
            more::row("project"),
            more::row("remotedesktop"),
            page(CLIPBOARD_PAGE, t!("Журнал, синхронизация, очистка", "Cut and copy history, sync, clear", tw: "剪下和複製歷程記錄、同步、清除")),
            more::row("tools"),
            more::row("parts"),
            page(WINRUST_UPDATE_PAGE, t!("Версия, проверка и установка", "Version, check and install", tw: "版本、檢查與安裝")),
            page(ABOUT_PAGE, t!("Характеристики устройства, Windows и Fluent", "Device, Windows and Fluent specifications", tw: "裝置、Windows 與 Fluent 規格")),
        ],
        DEVICES_PAGE => {
            let mut rows = vec![
            page(BT_PAGE, t!("Устройства, сопряжение, передача файлов, режим «в самолёте»", "Devices, pairing, file transfer, airplane mode", tw: "裝置、配對、檔案傳輸、飛航模式")),
            more::row("printers"),
            page(PHONE_PAGE, t!("Связь с телефоном, сопряжение", "Phone Link, pairing", tw: "手機連結、配對")),
            more::row("camera"),
            page(MOUSE_PAGE, t!("Кнопки, скорость указателя, прокрутка", "Buttons, mouse pointer speed, scrolling", tw: "按鈕、滑鼠指標速度、捲動")),
            page(SHORTCUTS_PAGE, t!("Клавиши Fluent", "The keys of Fluent", tw: "Fluent 的按鍵")),
            ];
            if devices::touchpad() { rows.push(more::row("touchpad")); }
            if devices::pen() { rows.push(more::row("pen")); }
            rows.extend([more::row("autoplay"), more::row("usb")]);
            rows
        }
        PERSONALIZE_PAGE => {
            let mut rows = vec![
                page(LOCK_PAGE, t!("Изображения и состояние экрана блокировки", "Lock screen images, apps, animations", tw: "鎖定畫面影像、應用程式、動畫")),
                page(WALL_PAGE, t!("Фон рабочего стола, живые обои", "Background image, color, slideshow, live wallpaper", tw: "桌面背景、鎖定畫面、動態桌布")),
                page(COLORS_PAGE, t!("Цвет элементов, прозрачность, режим", "Accent color, transparency effects, color theme", tw: "輔色、透明效果、色彩佈景主題")),
                page(THEMES_PAGE, t!("Готовые темы, значки рабочего стола", "Windows' themes, desktop icons", tw: "Windows 佈景主題、桌面圖示")),
                page(START_PAGE, t!("Недавние приложения и файлы, вид списка", "Recent apps and items, layout", tw: "最近的應用程式與項目、版面配置")),
            ];
            if topbar_installed() { rows.push(page(TOPBAR_PAGE, t!("Поведение, значки, часы, поиск", "Taskbar behaviors, icons, clock, search", tw: "工作列行為、圖示、時鐘、搜尋"))); }
            rows.extend([
                page(MENU_PAGE, t!("Что добавляют в него программы", "What programs add to it", tw: "程式新增到其中的項目")),
                page(PERSONAL_PAGE, t!("Стиль, значки, шрифт и язык этих программ", "Style, icons, font and language of these programs", tw: "這些程式的樣式、圖示、字型與語言")),
                more::row("fonts"),
                more::row("lighting"),
            ]);
            rows
        }
        PROGRAMS_PAGE => vec![
            page(APPS_PAGE, t!("Удаление и сведения о приложениях", "Uninstall and manage apps on your PC", tw: "解除安裝並管理電腦上的應用程式")),
            page(DEFAULT_APPS_PAGE, t!("Чем открываются файлы и ссылки", "Defaults for file and link types, other defaults", tw: "檔案和連結類型的預設值、其他預設值")),
            more::row("optionalfeatures"),
            more::row("appsforwebsites"),
            more::row("videoplayback"),
            page(STARTUP_PAGE, t!("Приложения, которые запускаются при входе", "Apps that start automatically when you sign in", tw: "登入時自動啟動的應用程式")),
            devs::sources(),
        ],
        _ => vec![
            more::row("dateandtime"),
            more::row("regionlanguage"),
            page(TYPING_PAGE, t!("Подсказки, повтор клавиш", "Text suggestions, key repeat, preferences", tw: "文字建議、按鍵重複、喜好設定")),
            more::row("speech"),
        ],
    }
}


pub(super) fn accounts() -> Vec<Row> {
    vec![
        more::row("yourinfo"),
        more::row("signinoptions"),
        more::row("emailandaccounts"),
        more::row("family"),
        more::row("otherusers"),
        more::row("backup"),
        more::row("workplace"),
    ]
}
