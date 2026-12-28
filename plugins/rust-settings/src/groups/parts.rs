//! System: the parts of Windows' own interface that ours stand in for, each with a switch that keeps Windows' one from starting.
//! Turning a switch back on gives Windows' part back.

use super::*;
use knobs::{hint, switch};
use winrust_common::{reg, shell_block as block};

const SHELL: &str = r"HKCU\Software\rs-shell";

/// "Widgets.exe=1": a part of Windows from the fixed list, and whether it is to stay off.
pub(super) fn known(text: &str) -> Option<(&'static str, bool)> {
    let (exe, on) = text.split_once('=')?;
    Some((block::SHELL_EXES.into_iter().find(|e| *e == exe)?, match on { "1" => true, "0" => false, _ => return None }))
}

/// In the elevated copy: Windows starts nothing in place of a part that is off. A value of another program is left alone.
pub(super) fn set(text: &str) -> bool {
    let Some((exe, off)) = known(text) else { return false };
    let (key, now) = (block::ifeo_key(exe), block::debugger(exe));
    if now.as_deref().is_some_and(|d| !block::is_noop_debugger(d)) { return false; }
    if !off { return now.is_none() || reg::delete_value(&key, "Debugger"); }
    let done = reg::set_text(&key, "Debugger", &block::noop_debugger());
    if done { block::SHELL_EXES.iter().position(|e| *e == exe).into_iter().for_each(|i| _ = block::kill_matching(1 << i)); }
    done
}

fn runs(exe: &str) -> Option<bool> { Some(!block::debugger(exe).is_some_and(|d| block::is_noop_debugger(&d))) }

fn row(exe: &'static str, name: &str, about: &str) -> Row {
    let on = runs(exe) == Some(true);
    Row::Check(name.into(), about.into(), on, Cmd::With(|_, what| { orders::ask("part", what.into(), t!("Готово", "Done", tw: "完成")); None }, format!("{exe}={}", u8::from(on))))
}

/// Whether Windows' Explorer draws the desktop and stands under everything.
fn explorer() -> Option<bool> {
    let own = std::path::Path::new(&winrust_common::launch::program_files_dir()).join(r"rust-explorer\rs-shell.exe");
    own.is_file().then(|| reg::get_dword(SHELL, "ReplaceExplorer") != Some(1) || reg::get_dword(SHELL, "NativeDesktop") == Some(1))
}
fn flip_explorer() {
    let Some(on) = explorer() else { return };
    reg::set_dword(SHELL, "ReplaceExplorer", on.into());
    if on { reg::delete_value(SHELL, "NativeDesktop"); }
    note(t!("Действует со следующего входа в Windows", "Takes hold at the next sign-in", tw: "下次登入 Windows 時生效").into());
}

/// Whether the taskbar and Win+E open folders in Windows' Explorer, where ours is installed as a file manager only.
fn folders() -> Option<bool> {
    let alone = winrust_common::file_manager()?.file_name()?.eq_ignore_ascii_case("rs-files.exe");
    alone.then(|| winrust_common::replacement_file_manager().is_none())
}
fn flip_folders() { if folders() == Some(true) { reg::delete_value(SHELL, "ReplaceExplorer"); } else { reg::set_dword(SHELL, "ReplaceExplorer", 0); } }

/// The snap layouts under a maximize button, when they show at all.
fn flyout() -> Option<bool> { Some(!winrust_common::shell_opts::snap_flyout_ours()) }
fn flip_flyout() {
    let ours = flyout() == Some(true);
    winrust_common::shell_opts::set_snap_flyout(!ours, ours);
    knobs::announce(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced");
}

/// The banners of new notifications.
fn banners() -> Option<bool> { topbar_installed().then(|| topbar_opts::read_opt("topbar-no-toasts.txt") != 0) }
fn flip_banners() { topbar_opts::write_opt("topbar-no-toasts.txt", u32::from(banners() == Some(false)), 0) }

fn settings() -> Option<bool> { Some(winrust_common::settings::native()) }

pub(super) fn rows() -> Vec<Row> {
    vec![
        Row::Caption(t!("Выключенная часть Windows не запускается: вместо неё работает Fluent. Включите её здесь, чтобы вернуть", "A part of Windows that is off does not start: Fluent does its work. Turn it on here to have it back", tw: "關閉的 Windows 部分不會啟動，由 Fluent 代替。在此開啟即可還原").into()),
        head(t!("Оболочка", "Shell", tw: "介面")),
        hint(switch(t!("Проводник Windows как оболочка", "Windows' Explorer as the shell", tw: "以 Windows 檔案總管作為介面"), explorer, flip_explorer, "\u{E8B7}"), if explorer().is_none() { t!("Нужна замена Проводника из установщика Fluent Rust", "Needs the Explorer replacement of Fluent Rust's installer", tw: "需要 Fluent Rust 安裝程式中的檔案總管取代功能") } else { t!("Панель задач, рабочий стол и окна папок; действует со следующего входа", "Taskbar, desktop and folder windows; takes hold at the next sign-in", tw: "工作列、桌面與資料夾視窗；下次登入時生效") }),
        hint(switch(t!("Папки открывает Проводник Windows", "Folders open in Windows' Explorer", tw: "以 Windows 檔案總管開啟資料夾"), folders, flip_folders, "\u{E8B7}"), t!("Значок Проводника на панели и Win + E", "The Explorer button on the taskbar and Win + E", tw: "工作列上的檔案總管按鈕與 Win + E")),
        row("StartMenuExperienceHost.exe", t!("Меню «Пуск» Windows", "Windows' Start menu", tw: "Windows 開始功能表"), t!("Fluent показывает своё", "Fluent shows its own", tw: "Fluent 會顯示自己的")),
        hint(switch(t!("Макеты Windows под кнопкой «Развернуть»", "Windows' snap layouts under the maximize button", tw: "最大化按鈕下的 Windows 貼齊版面配置"), flyout, flip_flyout, "\u{E7C4}"), t!("Выключено: показываются макеты Fluent; если видны оба, войдите в Windows заново", "Off: Fluent's show there; sign in again if both do", tw: "關閉：顯示 Fluent 的版面配置；若兩者都出現，請重新登入")),
        hint(switch(t!("Всплывающие уведомления Windows", "Windows' notification banners", tw: "Windows 的通知橫幅"), banners, flip_banners, "\u{EA8F}"), t!("Выключено: их показывает Fluent", "Off: Fluent shows its own", tw: "關閉：由 Fluent 顯示")),
        row("Widgets.exe", t!("Мини-приложения", "Widgets", tw: "小工具"), t!("Панель новостей и погоды", "The board with news and weather", tw: "新聞與天氣面板")),
        row("WidgetService.exe", t!("Служба мини-приложений", "Widgets service", tw: "小工具服務"), t!("Работает в фоне для этой панели", "Works in the background for that board", tw: "在背景為該面板運作")),
        head(t!("Приложения", "Apps", tw: "應用程式")),
        hint(switch(t!("Win + I открывает «Параметры» Windows", "Win + I opens Windows' own Settings", tw: "Win + I 開啟 Windows 設定"), settings, || winrust_common::settings::set_native(!winrust_common::settings::native()), "\u{E713}"), t!("Выключено: открываются эти", "Off: these ones open", tw: "關閉：開啟此設定")),
        row("PhoneExperienceHost.exe", t!("Связь с телефоном", "Phone Link", tw: "手機連結"), t!("Нужна для телефона рядом с «Пуском»: выключайте, только если им не пользуетесь", "The phone beside Start needs it: turn it off only if you do not use it", tw: "開始功能表旁的手機需要它：不使用時才關閉")),
    ]
}

#[cfg(test)]
#[test]
fn only_the_listed_parts_can_be_turned_off() {
    assert_eq!(known("Widgets.exe=1"), Some(("Widgets.exe", true)));
    for bad in ["", "Widgets.exe", "Widgets.exe=2", "explorer.exe=1", "lsass.exe=1", r"..\Widgets.exe=1"] { assert!(known(bad).is_none(), "{bad}"); }
}
