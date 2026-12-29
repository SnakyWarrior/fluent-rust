//! The right-click menu of an empty spot of the bar.
use super::*;

/// What an item of the bar's menu is called (the same words the bar's settings page shows for it).
pub(crate) fn bar_menu_label(i: crate::barmenu::Item, op: u8) -> String {
    winrust_common::barmenu::label(i, op)
}

/// Whether an item of the bar's menu has something to stand for on this bar (the settings' editor asks the
/// same, so its picture and the menu cannot disagree).
pub(crate) fn available(i: crate::barmenu::Item) -> bool {
    use crate::barmenu::Item as B;
    match i {
        // Oxid's own settings (a program next to the bar), an item of the same menu on the macOS style
        B::Oxid => std::env::current_exe().ok().map(|p| p.with_file_name("oxid-settings.exe")).is_some_and(|p| p.exists()) && crate::mac(),
        B::Purge => crate::purge_installed(),
        B::Opacity => !crate::mac(),
        B::QuickSettings => crate::opt(Opt::NoNet) != 0 && crate::opt(Opt::NoSound) != 0,
        _ => true,
    }
}

/// The keyboard hint of an item of the bar's menu, shown at its right end ("" = none).
fn bar_menu_hint(i: crate::barmenu::Item) -> &'static str {
    use crate::barmenu::Item as B;
    match i {
        B::QuickSettings => "Win+A",
        B::WinSettings => "Win+I",
        B::ShowDesktop => "Win+D",
        B::TaskMgr => "Ctrl+Shift+Esc",
        B::Explorer => "Win+E",
        B::Run => "Win+R",
        B::Screenshot => "Win+Shift+S",
        _ => "",
    }
}

/// Right-click menu of an empty spot of the bar: the items the user chose, in the order they chose (barmenu.rs),
/// with the dividers they put between them. Every row the bar had is still in the catalog — what shows, and
/// where, is the user's now, and the Windows 10 arrangements (cascade, stacked, side by side, show the desktop,
/// lock) are new rows of the same menu. The last arrangement offers its undo first, like Windows 10's menu does.
pub fn context_menu(x: i32) {
    use crate::barmenu::Item as B;
    let op = i18n::style::bar_opacity();
    let mut items: Vec<MItem> = Vec::new();
    let mut ids: Vec<Option<B>> = Vec::new();
    if let Some(kind) = crate::arrange::undo_kind() {
        items.push(MItem::new(match kind {
            B::Cascade => tf!("Отменить «Окна каскадом»", "Undo Cascade windows", ar: "التراجع عن ترتيب النوافذ المتتالي", ja: "「重ねて表示」を元に戻す", pt: "Desfazer Janelas em cascata", zh: "撤销层叠窗口", es: "Deshacer Mostrar ventanas en cascada", de: "Fenster überlappen rückgängig machen", fr: "Annuler Fenêtres en cascade", tr: "Pencereleri basamakla geri al", tw: "復原層疊顯示視窗", uk: "Скасувати «Вікна каскадом»", pl: "Cofnij rozmieszczenie kaskadowe"),
            B::Stacked => tf!("Отменить «Окна стопкой»", "Undo Show windows stacked", ar: "التراجع عن إظهار النوافذ مكدّسة", ja: "「上下に並べて表示」を元に戻す", pt: "Desfazer Mostrar janelas empilhadas", zh: "撤销堆叠显示窗口", es: "Deshacer Mostrar ventanas apiladas", de: "Fenster stapeln rückgängig machen", fr: "Annuler Afficher les fenêtres empilées", tr: "Pencereleri yığın yap geri al", tw: "復原堆疊顯示視窗", uk: "Скасувати «Вікна стосом»", pl: "Cofnij ułożenie w stos"),
            _ => tf!("Отменить «Окна рядом»", "Undo Show windows side by side", ar: "التراجع عن إظهار النوافذ جنبًا إلى جنب", ja: "「横に並べて表示」を元に戻す", pt: "Desfazer Mostrar janelas lado a lado", zh: "撤销并排显示窗口", es: "Deshacer Mostrar ventanas en paralelo", de: "Fenster nebeneinander anzeigen rückgängig machen", fr: "Annuler Afficher les fenêtres côte à côte", tr: "Pencereleri yan yana göster geri al", tw: "復原並排顯示視窗", uk: "Скасувати «Вікна поруч»", pl: "Cofnij ułożenie obok siebie"),
        }));
        ids.push(None);
    }
    use winrust_common::barmenu::{arranges, glyph};
    let rows = crate::barmenu::shown(&crate::barmenu::order(), available);
    // the three arrangements stand under one row, when they stand together
    let first = rows.iter().position(|r| arranges(r.0)).filter(|&f| crate::fluent() && rows[f..].iter().take(3).filter(|r| arranges(r.0)).count() == 3);
    for (n, (i, mut sep)) in rows.into_iter().enumerate() {
        let part = first.is_some_and(|f| (f..f + 3).contains(&n));
        if part && first == Some(n) {
            let all = MItem::new(t!("Упорядочить окна", "Arrange windows", tw: "排列視窗")).glyph("\u{ECA5}").more();
            items.push(if std::mem::take(&mut sep) { all.sep() } else { all });
            ids.push(None);
        }
        let mut it = MItem::new(bar_menu_label(i, op));
        it = if part { it.part(glyph(i)) } else { it.glyph(glyph(i)) };
        it = it.on(match i {
            B::Lock => crate::arrange::locked(),
            B::Quiet => crate::quiet::on(),
            B::HideBar => i18n::style::autohide(),
            B::Centred => !i18n::style::align_left(),
            _ => false,
        });
        if sep {
            it = it.sep();
        }
        if crate::opt(Opt::NoMenuHints) == 0 {
            if matches!(i, B::WinSettings) {
                // the shortcut that opens Windows' settings is configurable (Settings > Keyboard shortcuts): show the user's binding,
                // "Win+I" only while it is untouched — the fixed menu on main did the same. Bar menu's own switch
                // (Keyboard shortcuts in the menu) can keep the whole lot off the menu
                let k = i18n::shortcuts::get(i18n::shortcuts::Action::ShellOpenSettings);
                it = if k.is_none() { it.hint(bar_menu_hint(i)) } else { it.hint(k.format()) };
            } else if !bar_menu_hint(i).is_empty() {
                it = it.hint(bar_menu_hint(i));
            }
        }
        if matches!(i, B::CloseBar) {
            it = it.danger();
        }
        items.push(it);
        ids.push(Some(i));
    }
    menu(x, None, items, move |i| unsafe {
        let choice = ids.get(i).copied().flatten();
        // The isolated preview can show the confirmation, but never perform a command.
        if PREVIEW.load(Relaxed) && choice != Some(B::CloseBar) { return; }
        match choice {
            None => crate::arrange::undo(), // the undo row at the top
            Some(B::Cascade) => crate::arrange::arrange(B::Cascade),
            Some(B::Stacked) => crate::arrange::arrange(B::Stacked),
            Some(B::SideBySide) => crate::arrange::arrange(B::SideBySide),
            Some(B::ShowDesktop) => winrust_common::desktop::toggle(),
            // with rtaskmgr-win32 installed this is our task manager; a full path because explorer.exe does not search PATH
            Some(B::TaskMgr) => open(&wide(&format!(r"{}\System32\taskmgr.exe", std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())))),
            Some(B::Explorer) => crate::launch::start_action("shell:MyComputerFolder", false),
            Some(B::Terminal) => crate::launch::start_action("!term", false),
            Some(B::Run) => crate::launch::start_action("!run", false),
            Some(B::Screenshot) => _ = PostMessageW(crate::BAR.load(Relaxed) as HWND, crate::SNIP, 0, 0),
            Some(B::Quiet) => crate::quiet::toggle(),
            Some(B::HideBar) => {
                i18n::style::set_autohide_mode(if i18n::style::autohide() { i18n::style::AutoHide::Off } else { i18n::style::AutoHide::Always });
                crate::settings::relook(false);
            }
            Some(B::Centred) => {
                i18n::style::set_align_left(!i18n::style::align_left());
                crate::settings::relook(false);
            }
            Some(B::Lock) => crate::arrange::set_locked(!crate::arrange::locked()),
            Some(B::BarSettings) => crate::open_bar_settings(),
            Some(B::QuickSettings) => crate::fly::toggle(crate::fly::Kind::Quick),
            Some(B::WinSettings) => open(&wide("ms-settings:")),
            Some(B::Personalization) => open(&wide("ms-settings:personalization")),
            Some(B::DiskCleaner) => open_cleaner(),
            // Explorer's tray icon is gone with its taskbar (#303)
            Some(B::Hardware) => crate::buttons::eject::menu(x),
            Some(B::Opacity) => {
                let steps = i18n::style::OPACITIES;
                let next = steps.iter().position(|&v| v == op).map_or(0, |k| (k + 1) % steps.len());
                i18n::style::set_bar_opacity(steps[next]);
                crate::settings::relook(false);
            }
            Some(B::Oxid) => {
                let glass = std::env::current_exe().ok().map(|p| p.with_file_name("oxid-settings.exe")).filter(|p| p.exists());
                if let Some(exe) = glass.as_ref() {
                    let _ = winrust_common::launch::executable_args(exe, &[]); // as the session user when the bar runs elevated
                }
            }
            Some(B::Purge) => crate::open_purge(),
            Some(B::CloseBar) => crate::close_bar(), // quits the bar, brings the Windows taskbar back
        }
    });
}
