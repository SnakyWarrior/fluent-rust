//! The programs that start with Windows, games, the mouse, the keyboard and the phone.

use super::*;
use knobs::{hint, switch, toggle};
use winrust_common::{reg, startup::{self, Scope}};

const GAME_BAR: &str = r"Software\Microsoft\GameBar";
const DVR: &str = r"Software\Microsoft\Windows\CurrentVersion\GameDVR";
const INPUT: &str = r"Software\Microsoft\Input\Settings";

/// The program a command line starts, without its folder and quotes.
fn program(command: &str) -> String {
    let c = command.trim();
    let path = match c.strip_prefix('"') { Some(rest) => rest.split('"').next().unwrap_or(rest), None => c.to_ascii_lowercase().find(".exe").map_or(c, |i| &c[..i + 4]) };
    path.rsplit('\\').next().unwrap_or(path).to_string()
}

/// Everything that starts when the user signs in, by name; the switch is the one of Task Manager.
pub(super) fn startup() -> Vec<Row> {
    let mut list: Vec<(String, String, bool, Cmd)> = vec![];
    for scope in [Scope::HkcuRun, Scope::HklmRun, Scope::HklmRun32] {
        let Some(key) = scope.run_path() else { continue };
        let off = startup::disabled_names(scope);
        for (name, command) in startup::parse_run_values(&reg::values(&key)) {
            let on = !off.iter().any(|n| n.eq_ignore_ascii_case(&name));
            list.push((name.clone(), program(&command), on, Cmd::Startup(scope, name, !on)));
        }
    }
    for scope in [Scope::HkcuStartupFolder, Scope::HklmStartupFolder] {
        let off = startup::disabled_names(scope);
        let files = scope.folder_path().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().into_owned());
        for file in files.filter(|f| !f.eq_ignore_ascii_case("desktop.ini")) {
            let on = !off.iter().any(|n| n.eq_ignore_ascii_case(&file));
            let title = file.rsplit_once('.').map_or(file.as_str(), |f| f.0).to_string();
            list.push((title, t!("Папка автозагрузки", "Startup folder", tw: "啟動資料夾").into(), on, Cmd::Startup(scope, file, !on)));
        }
    }
    list.sort_by_key(|x| x.0.to_lowercase());
    let mut rows = vec![head(t!("Автозагружаемые приложения", "Startup apps", tw: "啟動應用程式"))];
    if list.is_empty() {
        rows.push(Row::Info(t!("Приложений нет", "No startup apps", tw: "沒有啟動應用程式").into(), String::new()));
    }
    rows.extend(list.into_iter().map(|(name, sub, on, cmd)| Row::Check(name, sub, on, cmd)));
    rows.push(windows(t!("Приложения из Microsoft Store", "Apps from the Microsoft Store", tw: "來自 Microsoft Store 的應用程式"), t!("В Параметрах Windows", "In Windows' own Settings", tw: "在 Windows 設定中"), "ms-settings:startupapps"));
    rows
}

/// Turns a startup program on or off; false when Windows wants an administrator for it.
pub(crate) fn set_startup(scope: Scope, name: &str, on: bool) -> bool { startup::set_approved(scope, name, on).is_ok() }

pub(super) fn gaming() -> Vec<Row> {
    vec![
        hint(Row::Toggle { label: t!("Открывать Game Bar кнопкой на геймпаде", "Allow your controller to open Game Bar", tw: "允許控制器開啟 Game Bar").into(), key: GAME_BAR, name: "UseNexusForGameBarEnabled", on_when: 1, default: 1 }, t!("Кнопка Xbox на геймпаде", "The Xbox button of the controller", tw: "控制器上的 Xbox 按鈕")),
        toggle(t!("Игровой режим", "Game Mode", tw: "遊戲模式"), t!("Во время игры фоновые задачи отходят на второй план", "Optimize your PC for play by turning things off in the background", tw: "關閉背景中的項目，將電腦最佳化以供遊玩"), GAME_BAR, "AutoGameModeEnabled", 1, 1),
        head(t!("Записи", "Captures", tw: "擷取")),
        toggle(t!("Запись игр", "Record games", tw: "錄製遊戲"), t!("Win+Alt+R в игре", "Win+Alt+R in a game", tw: "在遊戲中按 Win+Alt+R"), DVR, "AppCaptureEnabled", 1, 1),
        toggle(t!("Записывать то, что произошло", "Record what happened", tw: "錄製發生的內容"), t!("Последние минуты игры, постоянно в фоне", "The last moments of a game, always in the background", tw: "在背景中持續錄製遊戲的最後片段"), DVR, "HistoricalCaptureEnabled", 1, 0),
        windows(t!("Папка и качество записей", "Captures location and quality", tw: "擷取位置和品質"), t!("В Параметрах Windows", "In Windows' own Settings", tw: "在 Windows 設定中"), "ms-settings:gaming-gamedvr"),
    ]
}

pub(super) fn mouse() -> Vec<Row> {
    vec![
        knobs::MOUSE_BUTTON.row(t!("Основная кнопка мыши", "Primary mouse button", tw: "主要滑鼠按鈕")),
        Row::Slider(t!("Скорость указателя", "Mouse pointer speed", tw: "滑鼠指標速度").into(), Dial::Mouse, None),
        hint(switch(t!("Повышенная точность указателя", "Enhance pointer precision", tw: "增強指標的準確性"), knobs::precise, knobs::flip_precise, "\u{E759}"), t!("Чем быстрее движется мышь, тем дальше уходит указатель", "The faster the mouse moves, the further the pointer goes", tw: "滑鼠移動越快，指標移動越遠")),
        head(t!("Прокрутка", "Scrolling", tw: "捲動")),
        knobs::WHEEL.row(t!("Строк за один шаг колеса", "Lines to scroll at a time", tw: "一次捲動的行數")),
        switch(t!("Прокручивать неактивные окна под указателем", "Scroll inactive windows when hovering over them", tw: "將滑鼠停留在非使用中視窗時捲動"), knobs::hover_wheel, knobs::flip_hover_wheel, "\u{E8CB}"),
        head(t!("Связанные параметры", "Related settings", tw: "相關設定")),
        windows(t!("Указатель мыши", "Mouse pointer", tw: "滑鼠指標"), t!("Размер и цвет", "Pointer size and color", tw: "指標大小與色彩"), "ms-settings:easeofaccess-mousepointer"),
    ]
}

pub(super) fn typing() -> Vec<Row> {
    vec![
        toggle(t!("Подсказки при вводе с клавиатуры", "Show text suggestions when typing on the physical keyboard", tw: "在實體鍵盤上輸入時顯示文字建議"), "", INPUT, "EnableHwkbTextPrediction", 1, 0),
        toggle(t!("Подсказки на разных языках", "Multilingual text suggestions", tw: "多語言文字建議"), "", INPUT, "MultilingualEnabled", 1, 0),
        toggle(t!("Исправлять ошибки при вводе", "Autocorrect misspelled words", tw: "自動校正拼字錯誤的單字"), "", INPUT, "EnableHwkbAutocorrection2", 1, 0),
        head(t!("Повтор клавиш", "Key repeat", tw: "按鍵重複")),
        knobs::KEY_DELAY.row(t!("Задержка перед повтором", "Repeat delay", tw: "重複延遲")),
        knobs::KEY_RATE.row(t!("Скорость повтора", "Repeat rate", tw: "重複速度")),
        head(t!("Клавиши", "Keys", tw: "按鍵")),
        toggle(t!("Print Screen открывает снимок экрана", "Use the Print screen key to open screen capture", tw: "使用 Print Screen 鍵開啟螢幕擷取"), "", r"Control Panel\Keyboard", "PrintScreenKeyForSnippingEnabled", 1, 1),
        windows(t!("Дополнительные параметры клавиатуры", "Advanced keyboard settings", tw: "進階鍵盤設定"), t!("Метод ввода по умолчанию, языковая панель", "Default input method, language bar", tw: "預設輸入法、語言列"), "ms-settings:keyboard-advanced"),
    ]
}

pub(super) fn phone() -> Vec<Row> {
    let item = |l: &str, sub: &str, to: &'static str| hint(Row::Item(l.into(), String::new(), Cmd::PhoneLink(to)), sub);
    vec![
        item(t!("Связь с телефоном", "Phone Link", tw: "手機連結"), t!("Приложение Windows для телефона", "Windows' app for your phone", tw: "適用於手機的 Windows 應用程式"), "ms-phone:"),
        page(BT_PAGE, t!("Подключить телефон и передать файлы", "Pair the phone and send files", tw: "配對手機並傳送檔案")),
        windows(t!("Управление устройствами", "Manage devices", tw: "管理裝置"), t!("Телефоны, у которых есть доступ к этому компьютеру", "The phones that may reach this PC", tw: "可存取此電腦的手機"), "ms-settings:mobile-devices"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_startup_command_shows_its_program() {
        assert_eq!(program(r#""C:\Program Files\A b\Tool.exe" --tray"#), "Tool.exe");
        assert_eq!(program(r"C:\Program Files\A b\Tool.EXE /min"), "Tool.EXE");
        assert_eq!((program("%windir%\\system32\\x.exe").as_str(), program("").as_str()), ("x.exe", ""));
    }
}
