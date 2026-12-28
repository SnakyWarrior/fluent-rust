//! topbar: Win+X in the Windows 11 styles: Windows' own rows in its own order, with no head over them.
//! Shutting down opens in place, its choices under it.

use super::*;

const POWER: &str = "!power";
/// What each row does and its letter. "" = a line before the next one.
const ROWS: [(&str, &str); 25] = [
    ("ms-settings:appsfeatures", "f"), ("mblctr.exe", "b"), ("ms-settings:powersleep", "o"), ("eventvwr.msc", "v"), ("ms-settings:about", "y"),
    ("devmgmt.msc", "m"), ("ms-settings:network", "w"), ("diskmgmt.msc", "k"), ("compmgmt.msc", "g"), ("!term", "i"), ("!term_admin", "a"),
    ("", ""),
    ("taskmgr.exe", "t"), ("ms-settings:", "n"), ("shell:MyComputerFolder", "e"), ("!search", "s"), ("!run", "r"),
    ("", ""),
    (POWER, "u"), ("!signout", "ui"), ("!sleep", "us"), ("!hibernate", "uh"), ("!shutdown", "uu"), ("!restart", "ur"),
    ("!desktop", "d"),
];

fn name(to: &str) -> &'static str {
    match to {
        "ms-settings:appsfeatures" => t!("Установленные приложения", "Installed apps", tw: "已安裝的應用程式"),
        "!search" => t!("Поиск", "Search", tw: "搜尋"),
        POWER => t!("Завершение работы или выход", "Shut down or sign out", tw: "關機或登出"),
        "!signout" => fly::power_face(5).1,
        _ => WINX_TOOLS.iter().chain(WINX_POWER.iter()).find(|t| t.5 == to).map_or("", |&(ru, en, ja, pt, zh, _)| winrust_common::tables::extra(en, t!(ru, en, ja: ja, pt: pt, zh: zh))),
    }
}

/// The icon of a choice under "Shut down or sign out".
fn icon(to: &str) -> Option<&'static str> {
    let p = match to { "!signout" => 5, "!sleep" => 1, "!hibernate" => 4, "!shutdown" => 3, "!restart" => 2, _ => return None };
    Some(fly::power_face(p).0)
}

pub(super) unsafe fn menu(cx: i32) {
    let hibernate = winrust_common::power::can_hibernate();
    let (mut items, mut targets, mut letters, mut line) = (Vec::new(), Vec::new(), Vec::new(), false);
    for (to, key) in ROWS {
        if to.is_empty() { line = true; continue; }
        if to == "!hibernate" && !hibernate { continue; }
        let mut it = fly::MItem::new(name(to));
        if let Some(g) = icon(to) { it = it.part(g); }
        if to == POWER { it = it.more(); }
        if std::mem::take(&mut line) { it = it.sep(); }
        items.push(it);
        targets.push(to);
        letters.push(key);
    }
    // Windows' width; a language with long names keeps ours
    if items.iter().all(|i| i.label.chars().count() < 28) { fly::widen_next_menu(232 - fly::menu_width()); }
    fly::menu(cx, None, items, move |i| if let Some(&to) = targets.get(i) { start_action(to, false) });
    fly::menu_letters(letters);
}

#[test]
fn every_row_has_a_name_and_a_letter_of_its_own() {
    let rows: Vec<_> = ROWS.iter().filter(|r| !r.0.is_empty()).collect();
    for (i, (to, key)) in rows.iter().enumerate() {
        assert!(!name(to).is_empty(), "{to}");
        assert!(!rows[..i].iter().any(|r| r.1 == *key), "{key} twice");
        assert_eq!(icon(to).is_some(), key.len() == 2, "{to}: only what is under Shut down has two letters");
    }
}
