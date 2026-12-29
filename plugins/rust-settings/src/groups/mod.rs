//! The pages as Windows 11 groups them: the entries of the sidebar, the page above each page, and the pages made of links or of
//! plain Windows settings. What we have not made opens Windows' own page.

use super::*;

pub(crate) mod admin;
mod apps;
mod ask;
mod attached;
mod background;
mod buttons;
mod clock;
mod consoles;
mod contrast;
mod devices;
pub(crate) mod devs;
mod formats;
pub(crate) mod forms;
mod frames;
mod hear;
mod key_help;
mod known;
mod hubs;
mod links;
mod machines;
pub(crate) mod more;
mod names;
mod nearby;
pub(crate) mod orders;
mod parts;
mod people;
mod personal;
mod photo;
pub(crate) mod pointers;
mod privacy;
mod programs;
mod reach;
mod repair;
mod see;
mod sense;
mod signin;
pub(crate) mod slow;
mod sounds;
mod system;
mod tongues;
mod update_options;
mod updates;
mod users;
pub(crate) use updates::rows as update_rows;
pub(crate) use attached::rows as attached;
pub(crate) use names::name;
pub(crate) use frames::{framed, sections};
pub(crate) use machines::set_printer;
pub(crate) use apps::set_startup;
pub(crate) use personal::look_rows;
pub(crate) use privacy::{asked_glyph, set_consent};

/// The sidebar from the top; None is Home.
pub(crate) const GROUPS: [Option<usize>; 12] = [
    None, Some(SYSTEM_PAGE), Some(DEVICES_PAGE), Some(NET_PAGE), Some(PERSONALIZE_PAGE), Some(PROGRAMS_PAGE), Some(ACCOUNTS_PAGE), Some(TIME_PAGE), Some(GAMING_PAGE),
    Some(ACCESS_PAGE), Some(PRIVACY_PAGE), Some(WU_PAGE),
];

/// The page whose list leads to `page`; None: it stands in the sidebar itself.
pub(crate) fn parent(page: usize) -> Option<usize> {
    Some(match page {
        0 | 1 | 2 | WINRUST_UPDATE_PAGE | ABOUT_PAGE | NOTIFY_PAGE | MULTITASK_PAGE | CLIPBOARD_PAGE | DEVELOPERS_PAGE | STORAGE_PAGE => SYSTEM_PAGE,
        BT_PAGE | SHORTCUTS_PAGE | PHONE_PAGE | MOUSE_PAGE => DEVICES_PAGE,
        PERSONAL_PAGE | WALL_PAGE | TOPBAR_PAGE | MENU_PAGE | COLORS_PAGE | THEMES_PAGE | START_PAGE | LOCK_PAGE => PERSONALIZE_PAGE,
        APPS_PAGE | DEFAULT_APPS_PAGE | STARTUP_PAGE => PROGRAMS_PAGE,
        TYPING_PAGE => TIME_PAGE,
        CONTRAST_PAGE => ACCESS_PAGE,
        SECURITY_PAGE => PRIVACY_PAGE,
        _ => return more::get(page).map(|m| m.up),
    })
}

/// The entry of the sidebar `page` belongs to.
pub(crate) fn of(page: usize) -> usize {
    let up = parent(page).unwrap_or(page);
    let top = parent(up).unwrap_or(up); // Graphics is under Display, which is under System
    GROUPS.iter().position(|&g| g == Some(top)).unwrap_or(0)
}

pub(crate) fn title(pages: &[Page], i: usize) -> String {
    GROUPS[i].and_then(|p| pages.get(p)).map_or_else(|| home().into(), |p| p.title.clone())
}

pub(crate) fn home() -> &'static str {
    t!("Главная", "Home", ar: "الصفحة الرئيسية", ja: "ホーム", pt: "Início", zh: "主页", es: "Inicio", de: "Startseite", fr: "Accueil", tr: "Giriş", tw: "首頁", ko: "홈", uk: "Головна", pl: "Strona główna")
}

pub(crate) fn local_account() -> &'static str {
    t!("Локальная учётная запись", "Local account", ar: "حساب محلي", ja: "ローカル アカウント", pt: "Conta local", zh: "本地帐户", es: "Cuenta local", de: "Lokales Konto", fr: "Compte local", tr: "Yerel hesap", tw: "本機帳戶", ko: "로컬 계정", uk: "Локальний обліковий запис", pl: "Konto lokalne")
}

/// The rows of the pages this module makes; None for the others.
pub(crate) fn rows(page: usize) -> Option<Vec<Row>> {
    Some(match page {
        SYSTEM_PAGE | DEVICES_PAGE | PERSONALIZE_PAGE | PROGRAMS_PAGE | TIME_PAGE => hubs::rows(page),
        ACCOUNTS_PAGE => hubs::accounts(),
        GAMING_PAGE => more::of(GAMING_PAGE),
        ACCESS_PAGE => privacy::access(),
        PRIVACY_PAGE => privacy::rows(),
        NOTIFY_PAGE => system::notifications(),
        MULTITASK_PAGE => system::multitasking(),
        CLIPBOARD_PAGE => system::clipboard(),
        DEVELOPERS_PAGE => system::developers(),
        PHONE_PAGE => apps::phone(),
        MOUSE_PAGE => apps::mouse(),
        TYPING_PAGE => apps::typing(),
        WALL_PAGE => background::background(),
        LOCK_PAGE => background::lock(),
        CONTRAST_PAGE => contrast::rows(),
        COLORS_PAGE => personal::colors(),
        THEMES_PAGE => personal::themes(),
        START_PAGE => personal::start(),
        STARTUP_PAGE => apps::startup(),
        _ => return more::get(page).map(|m| (m.rows)()),
    })
}

/// A row that opens another page, with a line about it.
fn page(i: usize, about: &str) -> Row { knobs::hint(Row::Item(name(i).into(), String::new(), Cmd::OpenPage(i)), about) }

/// A row that opens another page, with the line about it that the page has elsewhere.
pub(crate) fn link(i: usize) -> Row {
    if more::get(i).is_some() { return more::link(i); }
    page(i, match i {
        START_PAGE => t!("Недавние приложения и файлы, вид списка", "Recent apps and items, layout", tw: "最近的應用程式與項目、版面配置"),
        NOTIFY_PAGE => t!("Оповещения приложений и системы, «Не беспокоить»", "Alerts from apps and system, do not disturb", tw: "應用程式與系統的通知、勿打擾"),
        MULTITASK_PAGE => t!("Прикрепление окон, рабочие столы, переключение задач", "Snap windows, desktops, task switching", tw: "貼齊視窗、桌面、工作切換"),
        SHORTCUTS_PAGE => t!("Клавиши панели задач, снимков и окон", "Keys of the taskbar, screenshots and windows", tw: "工作列、螢幕擷取與視窗的按鍵"),
        _ => "",
    })
}

pub(crate) fn device_manager() -> Cmd { consoles::start(winrust_common::wintools::WtTool::Devices) }

/// Asks for a new name of this PC; the elevated copy sets it.
pub(crate) fn rename(hwnd: HWND) -> Option<String> {
    let now = std::env::var("COMPUTERNAME").unwrap_or_default();
    let field = winrust_common::kit::form::Field { text: now, ..forms::line(t!("Имя этого ПК", "Name of this PC", tw: "此電腦的名稱"), "") };
    let v = forms::ask(hwnd, t!("Переименовать этот ПК", "Rename this PC", tw: "重新命名此電腦"), t!("Переименовать", "Rename", tw: "重新命名"), vec![field], |v| {
        if orders::good_name(v[0].trim()) { Ok(()) } else { Err(t!("До 15 латинских букв, цифр и дефисов", "Up to 15 letters A to Z, digits and hyphens", tw: "最多 15 個英文字母、數字與連字號").into()) }
    })?;
    orders::ask("rename", v[0].trim().into(), t!("Новое имя появится после перезагрузки", "The new name appears after a restart", tw: "新名稱會在重新啟動後生效"));
    None
}

fn head(s: &str) -> Row { Row::Header(s.into()) }

fn related() -> Row { head(t!("Связанные параметры", "Related settings", tw: "相關設定")) }

/// Starts a program of Windows, or opens a file; what to say when it could not.
pub(crate) fn run_file(hwnd: HWND, file: &str, args: &str) -> Option<String> {
    let (op, file, args) = (wide("open"), wide(file), wide(args));
    let done = unsafe { windows_sys::Win32::UI::Shell::ShellExecuteW(hwnd, op.as_ptr(), file.as_ptr(), args.as_ptr(), null(), SW_SHOWNORMAL) } as isize > 32;
    (!done).then(|| t!("Не удалось открыть", "Could not open it", tw: "無法開啟").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_belongs_to_a_group_and_its_parent_links_to_it() {
        for i in 0..PAGES {
            assert!(parent(i).is_some() || GROUPS.contains(&Some(i)), "{i} is nowhere");
            assert!(!name(i).is_empty());
            let Some(up) = parent(i) else { continue };
            let top = parent(up).unwrap_or(up);
            assert!(parent(top).is_none() && GROUPS[of(i)] == Some(top));
            let linked = rows(up).unwrap_or_else(|| crate::rows::pages_for(|p| p == up)[up].rows.split_off(0)).iter().any(|r| matches!(folds::core(r), Row::Item(_, _, Cmd::OpenPage(p)) if *p == i));
            assert!(linked || i == TOPBAR_PAGE && !topbar_installed() || i == more::id("touchpad") && !devices::touchpad() || i == more::id("pen") && !devices::pen(), "{i} is not on the page of {up}");
        }
    }

    #[test]
    fn every_page_of_this_module_has_rows_and_every_row_an_icon() {
        let mut plain = vec![];
        for i in (0..PAGES).filter(|&i| i != STARTUP_PAGE) {
            for r in rows(i).unwrap_or_default() {
                let bare = matches!(&r, Row::Header(_) | Row::Caption(_) | Row::Info(..) | Row::Update(_) | Row::Sub(_) | Row::Link(..) | Row::Preview(_) | Row::Accents(_) | Row::Check(..));
                if !(bare || glyphs::glyph(&r).is_some() || matches!(r, Row::Item(_, _, Cmd::Theme(_)))) { plain.push(format!("page {i}: {:?}", find::label(&r))); }
            }
        }
        assert!(plain.is_empty(), "{plain:#?}");
    }
}
