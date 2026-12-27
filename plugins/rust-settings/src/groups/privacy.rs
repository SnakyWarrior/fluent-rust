//! Privacy & security, and Accessibility.

use super::*;
use knobs::{hint, switch, toggle};

/// What an app may ask for: Windows' name of it, ours, and an icon.
const ASKED: [(&str, fn() -> &'static str, &str); 10] = [
    ("location", || t!("Расположение", "Location", tw: "位置"), "\u{E81D}"),
    ("webcam", || t!("Камера", "Camera", tw: "相機"), "\u{E722}"),
    ("microphone", || t!("Микрофон", "Microphone", tw: "麥克風"), "\u{E720}"),
    ("userNotificationListener", || t!("Уведомления", "Notifications", tw: "通知"), "\u{EA8F}"),
    ("contacts", || t!("Контакты", "Contacts", tw: "連絡人"), "\u{E77B}"),
    ("appointments", || t!("Календарь", "Calendar", tw: "行事曆"), "\u{E787}"),
    ("phoneCallHistory", || t!("Журнал вызовов", "Call history", tw: "通話記錄"), "\u{E81C}"),
    ("documentsLibrary", || t!("Документы", "Documents", tw: "文件"), "\u{E8A5}"),
    ("picturesLibrary", || t!("Изображения", "Pictures", tw: "圖片"), "\u{E8B9}"),
    ("appDiagnostics", || t!("Диагностика приложений", "App diagnostics", tw: "應用程式診斷"), "\u{E9D9}"),
];
const CONSENT: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";

pub(crate) fn asked_glyph(what: &str) -> Option<&'static str> { ASKED.iter().find(|a| a.0 == what).map(|a| a.2) }

/// Lets apps use `what`, or not.
pub(crate) fn set_consent(what: &str, on: bool) -> bool {
    winrust_common::reg::set_text(&format!(r"{CONSENT}\{what}"), "Value", if on { "Allow" } else { "Deny" })
}

pub(super) fn rows() -> Vec<Row> {
    const DELIVERY: &str = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
    let mut rows = vec![
        head(t!("Безопасность", "Security", tw: "安全性")),
        page(SECURITY_PAGE, t!("Антивирус, браузер, брандмауэр и защита сети", "Antivirus, browser, firewall and network protection for your device", tw: "裝置的防毒、瀏覽器、防火牆和網路保護")),
        windows(t!("Поиск устройства", "Find my device", tw: "尋找我的裝置"), t!("Следить за устройством, если вы его потеряли", "Track your device if you think you've lost it", tw: "遺失裝置時加以追蹤"), "ms-settings:findmydevice"),
        head(t!("Разрешения Windows", "Windows permissions", tw: "Windows 權限")),
        toggle(t!("Идентификатор для рекламы", "Let apps show me personalized ads by using my advertising ID", tw: "讓應用程式使用我的廣告識別碼顯示個人化廣告"), "", r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", 1, 1),
        toggle(t!("Сайты видят список моих языков", "Let websites show me locally relevant content by accessing my language list", tw: "讓網站存取我的語言清單以顯示當地相關內容"), "", r"Control Panel\International\User Profile", "HttpAcceptLanguageOptOut", 0, 0),
        toggle(t!("Учитывать запуски приложений в «Пуске» и поиске", "Let Windows improve Start and search results by tracking app launches", tw: "讓 Windows 追蹤應用程式啟動以改善開始和搜尋結果"), "", r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_TrackProgs", 1, 1),
        toggle(t!("Предложения в Параметрах", "Show me suggested content in the Settings app", tw: "在設定應用程式中顯示建議的內容"), "", DELIVERY, "SubscribedContent-338393Enabled", 1, 1),
        toggle(t!("Персонализация по диагностическим данным", "Tailored experiences with diagnostic data", tw: "使用診斷資料量身打造體驗"), "", r"Software\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", 1, 1),
        windows(t!("Диагностика и отзывы", "Diagnostics & feedback", tw: "診斷與意見反應"), t!("Что Windows отправляет в Microsoft", "What Windows sends to Microsoft", tw: "Windows 傳送給 Microsoft 的內容"), "ms-settings:privacy-feedback"),
        head(t!("Разрешения приложений", "App permissions", tw: "應用程式權限")),
    ];
    rows.extend(ASKED.iter().map(|(what, name, _)| {
        let on = winrust_common::reg::get_text(&format!(r"{CONSENT}\{what}"), "Value").is_none_or(|v| !v.eq_ignore_ascii_case("deny"));
        Row::Check(name().into(), t!("Приложения могут этим пользоваться", "Apps may use it", tw: "應用程式可以使用").into(), on, Cmd::Consent(what, !on))
    }));
    rows
}

pub(super) fn access() -> Vec<Row> {
    let mut rows = vec![
        head(t!("Зрение", "Vision", tw: "視覺")),
        windows(t!("Размер текста", "Text size", tw: "文字大小"), t!("Текст в Windows и приложениях", "Text size that appears throughout Windows and your apps", tw: "在整個 Windows 與應用程式中顯示的文字大小"), "ms-settings:easeofaccess-display"),
        toggle(t!("Всегда показывать полосы прокрутки", "Always show scrollbars", tw: "永遠顯示捲軸"), "", r"Control Panel\Accessibility", "DynamicScrollbars", 0, 1),
        toggle(t!("Эффекты прозрачности", "Transparency effects", tw: "透明效果"), t!("Поверхности окон просвечивают", "Make some window backgrounds see-through", tw: "讓部分視窗背景呈現透明"), PERSONALIZE, "EnableTransparency", 1, 1),
        switch(t!("Эффекты анимации", "Animation effects", tw: "動畫效果"), knobs::animations, knobs::flip_animations, "\u{E768}"),
        knobs::NOTE_TIME.row(t!("Скрывать уведомления через", "Dismiss notifications after this amount of time", tw: "在此時間後關閉通知")),
        windows(t!("Указатель мыши и касание", "Mouse pointer and touch", tw: "滑鼠指標與觸控"), t!("Цвет и размер", "Color, size", tw: "色彩、大小"), "ms-settings:easeofaccess-mousepointer"),
        windows(t!("Лупа", "Magnifier", tw: "放大鏡"), "Win++", "ms-settings:easeofaccess-magnifier"),
        windows(t!("Цветные фильтры", "Color filters", tw: "色彩篩選"), t!("Фильтры для дальтонизма, оттенки серого, инверсия", "Colorblindness filters, grayscale, inverted", tw: "色盲篩選、灰階、反轉"), "ms-settings:easeofaccess-colorfilter"),
        windows(t!("Контрастные темы", "Contrast themes", tw: "對比佈景主題"), t!("Для чувствительных к свету глаз", "Color themes for low vision, light sensitivity", tw: "適合低視能、對光線敏感的色彩佈景主題"), "ms-settings:easeofaccess-highcontrast"),
        windows(t!("Экранный диктор", "Narrator", tw: "朗讀程式"), t!("Читает экран вслух", "Reads what is on the screen", tw: "朗讀畫面上的內容"), "ms-settings:easeofaccess-narrator"),
        head(t!("Слух", "Hearing", tw: "聽覺")),
        windows(t!("Звук", "Audio", tw: "音訊"), t!("Моно, вспышка при уведомлении", "Mono audio, audio notifications", tw: "單聲道音訊、音訊通知"), "ms-settings:easeofaccess-audio"),
        windows(t!("Субтитры", "Captions", tw: "字幕"), t!("Стиль, субтитры в реальном времени", "Styles, live captions", tw: "樣式、即時字幕"), "ms-settings:easeofaccess-closedcaptioning"),
        head(t!("Взаимодействие", "Interaction", tw: "互動")),
    ];
    rows.extend(knobs::key_help_rows());
    rows.push(hint(switch(t!("Подчёркивать клавиши доступа", "Underline access keys", tw: "為便捷鍵加上底線"), knobs::cues, knobs::flip_cues, "\u{E8DC}"), t!("В меню, даже когда Alt не нажата", "In menus, even when Alt is not held", tw: "即使未按住 Alt，也在功能表中顯示")));
    rows
}
