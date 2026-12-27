//! System: notifications, multitasking, clipboard, for developers.

use super::*;
use knobs::{hint, switch, toggle};

const ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const NOTES: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
const PUSH: &str = r"Software\Microsoft\Windows\CurrentVersion\PushNotifications";
const DELIVERY: &str = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
const CLIP: &str = r"Software\Microsoft\Clipboard";

fn quiet() -> Option<bool> { Some(winrust_common::quiet::on()) }
fn flip_quiet() { winrust_common::quiet::set(!winrust_common::quiet::on()) }

pub(super) fn notifications() -> Vec<Row> {
    vec![
        toggle(t!("Уведомления", "Notifications", tw: "通知"), t!("Уведомления от приложений и других отправителей", "Get notifications from apps and other senders", tw: "從應用程式與其他傳送者取得通知"), PUSH, "ToastEnabled", 1, 1),
        hint(switch(t!("Не беспокоить", "Do not disturb", tw: "請勿打擾"), quiet, flip_quiet, "\u{E708}"),
            t!("Уведомления идут сразу в центр уведомлений", "Notifications go straight to the notification center", tw: "通知會直接傳送到通知中心")),
        toggle(t!("Звуки уведомлений", "Allow notifications to play sounds", tw: "允許通知播放音效"), "", NOTES, "NOC_GLOBAL_SETTING_ALLOW_NOTIFICATION_SOUND", 1, 1),
        toggle(t!("Уведомления на экране блокировки", "Show notifications on the lock screen", tw: "在鎖定畫面上顯示通知"), "", NOTES, "NOC_GLOBAL_SETTING_ALLOW_TOASTS_ABOVE_LOCK", 1, 1),
        windows(t!("Приложения и другие отправители", "Notifications from apps and other senders", tw: "來自應用程式與其他傳送者的通知"), t!("Для каждого приложения отдельно, в Параметрах Windows", "For each app, in Windows' own Settings", tw: "在 Windows 設定中逐一設定應用程式"), "ms-settings:notifications"),
        head(t!("Дополнительные параметры", "Additional settings", tw: "其他設定")),
        toggle(t!("Экран приветствия после обновлений", "Show the Windows welcome experience after updates", tw: "更新後顯示 Windows 歡迎體驗"), "", DELIVERY, "SubscribedContent-310093Enabled", 1, 1),
        toggle(t!("Предложения по настройке устройства", "Suggest ways to get the most out of Windows", tw: "建議充分利用 Windows 的方式"), "", r"Software\Microsoft\Windows\CurrentVersion\UserProfileEngagement", "ScoobeSystemSettingEnabled", 1, 1),
        toggle(t!("Советы и рекомендации Windows", "Get tips and suggestions when using Windows", tw: "使用 Windows 時取得秘訣和建議"), "", DELIVERY, "SubscribedContent-338389Enabled", 1, 1),
    ]
}

pub(super) fn multitasking() -> Vec<Row> {
    vec![
        hint(switch(t!("Прикрепление окон", "Snap windows", tw: "貼齊視窗"), knobs::snap, knobs::flip_snap, "\u{E7C4}"), t!("Окна меняют размер и место у краёв экрана", "Snap windows to automatically resize and arrange them", tw: "貼齊視窗以自動調整大小與排列")),
        toggle(t!("Предлагать, что прикрепить рядом", "When I snap a window, suggest what I can snap next to it", tw: "貼齊視窗時，建議旁邊可貼齊的項目"), "", ADVANCED, "SnapAssist", 1, 1),
        toggle(t!("Макеты при наведении на кнопку «Развернуть»", "Show snap layouts when I hover over a window's maximize button", tw: "將滑鼠停留在最大化按鈕上時顯示貼齊版面配置"), "", ADVANCED, "EnableSnapAssistFlyout", 1, 1),
        toggle(t!("Макеты при перетаскивании окна к верху экрана", "Show snap layouts when I drag a window to the top of my screen", tw: "將視窗拖曳到畫面頂端時顯示貼齊版面配置"), "", ADVANCED, "EnableSnapBar", 1, 1),
        toggle(t!("Группы прикреплённых окон в Alt+Tab и на панели задач", "Show my snapped windows as a group in Alt+Tab and on the taskbar", tw: "在 Alt+Tab 和工作列上將貼齊的視窗顯示為群組"), "", ADVANCED, "EnableTaskGroups", 1, 1),
        head("Alt+Tab"),
        knobs::ALT_TAB.row(t!("Вкладки приложений при прикреплении и в Alt+Tab", "Show tabs from apps when snapping or pressing Alt+Tab", tw: "貼齊或按 Alt+Tab 時顯示應用程式的索引標籤")),
        head(t!("Окна", "Windows", tw: "視窗")),
        toggle(t!("Встряхивание заголовка окна", "Title bar window shake", tw: "標題列視窗晃動"), t!("Встряхните окно за заголовок, чтобы свернуть остальные", "Grab a window's title bar and shake it to minimize all other windows", tw: "抓住視窗標題列並晃動，將其他視窗全部最小化"), ADVANCED, "DisallowShaking", 0, 1),
        topbar_opts::tiler::row(),
    ]
}

pub(super) fn clipboard() -> Vec<Row> {
    vec![
        toggle(t!("Журнал буфера обмена", "Clipboard history", tw: "剪貼簿歷程記錄"), t!("Несколько записей; Win+V показывает их", "Save multiple items; press Win+V to see and paste them", tw: "儲存多個項目；按 Win+V 檢視並貼上"), CLIP, "EnableClipboardHistory", 1, 0),
        toggle(t!("Между устройствами", "Clipboard history across your devices", tw: "跨裝置同步剪貼簿"), t!("Текст отправляется в учётную запись Microsoft", "Sends the text you copy to your Microsoft account", tw: "會將複製的文字傳送到您的 Microsoft 帳戶"), CLIP, "CloudClipboardAutomaticUpload", 1, 0),
        hint(Row::Item(t!("Очистить буфер обмена", "Clear clipboard data", tw: "清除剪貼簿資料").into(), t!("Очистить", "Clear", tw: "清除").into(), Cmd::ClearClipboard), t!("Всё, кроме закреплённого", "Everything except pinned items", tw: "釘選項目除外的所有內容")),
    ]
}

pub(super) fn developers() -> Vec<Row> {
    vec![
        windows(t!("Режим разработчика", "Developer Mode", tw: "開發人員模式"), t!("Установка приложений из любого источника", "Install apps from any source, including loose files", tw: "從任何來源安裝應用程式，包括鬆散檔案"), "ms-settings:developers"),
        toggle(t!("«Снять задачу» в меню панели задач", "End task", tw: "結束工作"), t!("В меню правой кнопки у значка на панели задач", "Enable end task in taskbar by right click", tw: "在工作列以滑鼠右鍵啟用結束工作"), r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarDeveloperSettings", "TaskbarEndTask", 1, 0),
        head(t!("Проводник", "File Explorer", tw: "檔案總管")),
        toggle(t!("Расширения имён файлов", "Show file extensions", tw: "顯示副檔名"), "", ADVANCED, "HideFileExt", 0, 1),
        toggle(t!("Скрытые файлы", "Show hidden files", tw: "顯示隱藏的檔案"), "", ADVANCED, "Hidden", 1, 2),
        toggle(t!("Защищённые системные файлы", "Show protected system files", tw: "顯示受保護的系統檔案"), "", ADVANCED, "ShowSuperHidden", 1, 0),
        toggle(t!("Полный путь в заголовке", "Show full path in title bar", tw: "在標題列中顯示完整路徑"), "", r"Software\Microsoft\Windows\CurrentVersion\Explorer\CabinetState", "FullPath", 1, 0),
    ]
}
