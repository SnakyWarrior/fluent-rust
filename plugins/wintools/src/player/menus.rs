//! The menus of the Player: the texts of its commands, the drop-downs of the painted bar, and "See more" of the Windows 11 look.
use super::state::*;
use crate::{gui::*, theme};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use winrust_common::{style, t};

/// Every command of the menus with its text: File, View, Speed, Repeat, Subtitles.
fn commands() -> Vec<(String, Vec<(usize, String)>)> {
    vec![
        (t!("Файл", "File", tw: "檔案", uk: "Файл", ar: "ملف", es: "Archivo", fr: "Fichier", de: "Datei", tr: "Dosya", pl: "Plik").to_string(), vec![(3, t!("Открыть…\tCtrl+O", "Open…\tCtrl+O", tw: "開啟…\tCtrl+O", uk: "Відкрити…\tCtrl+O", ar: "فتح…\tCtrl+O", es: "Abrir…\tCtrl+O", fr: "Ouvrir…\tCtrl+O", de: "Öffnen…\tStrg+O", tr: "Aç…\tCtrl+O", pl: "Otwórz…\tCtrl+O").to_string()), (20, t!("Сохранить список…", "Save playlist…", tw: "儲存播放清單…", uk: "Зберегти список відтворення…", ar: "حفظ قائمة التشغيل…", es: "Guardar lista de reproducción…", fr: "Enregistrer la liste…", de: "Wiedergabeliste speichern…", tr: "Oynatma listesini kaydet…", pl: "Zapisz playlistę…").to_string())]),
        (t!("Вид", "View", tw: "檢視", uk: "Вигляд", ar: "عرض", es: "Ver", fr: "Affichage", de: "Ansicht", tr: "Görünüm", pl: "Widok").to_string(), vec![(21, t!("Во весь экран\tF11", "Full screen\tF11", tw: "全螢幕\tF11", uk: "На весь екран\tF11", ar: "ملء الشاشة\tF11", es: "Pantalla completa\tF11", fr: "Plein écran\tF11", de: "Vollbild\tF11", tr: "Tam ekran\tF11", pl: "Pełny ekran\tF11").to_string()), (22, t!("Список воспроизведения\tL", "Playlist\tL", tw: "播放清單\tL", uk: "Список відтворення\tL", ar: "قائمة التشغيل\tL", es: "Lista de reproducción\tL", fr: "Liste de lecture\tL", de: "Wiedergabeliste\tL", tr: "Oynatma listesi\tL", pl: "Playlista\tL").to_string())]),
        (t!("Скорость", "Speed", ar: "السرعة", tw: "速度", uk: "Швидкість", es: "Velocidad", fr: "Vitesse", de: "Geschwindigkeit", tr: "Hız", pl: "Szybkość").to_string(), vec![(30, "0.5×".to_string()), (31, "0.75×".to_string()), (32, "1×".to_string()), (33, "1.25×".to_string()), (34, "1.5×".to_string()), (35, "2×".to_string())]),
        (t!("Повтор", "Repeat", ar: "تكرار", ja: "リピート", pt: "Repetir", zh: "重复", es: "Repetir", de: "Wiederholen", fr: "Répéter", tr: "Yinele", tw: "重複播放", uk: "Повтор", pl: "Powtarzanie").to_string(), vec![(50, t!("Выкл.", "Off", ar: "إيقاف", tw: "關閉", uk: "Вимк.", es: "Desactivado", fr: "Désactivé", de: "Aus", tr: "Kapalı", pl: "Wył.").to_string()), (51, t!("Этот файл", "This file", ar: "هذا الملف", ja: "このファイル", pt: "Este arquivo", zh: "此文件", es: "Este archivo", de: "Diese Datei", fr: "Ce fichier", tr: "Bu dosya", tw: "此檔案", uk: "Цей файл", pl: "Ten plik").to_string()), (52, t!("Весь список", "The whole list", ar: "القائمة كلها", ja: "リスト全体", pt: "A lista inteira", zh: "整个列表", es: "Toda la lista", de: "Die ganze Liste", fr: "Toute la liste", tr: "Tüm liste", tw: "整個清單", uk: "Увесь список", pl: "Cała lista").to_string())]),
        (t!("Субтитры", "Subtitles", tw: "字幕", uk: "Субтитри", ar: "الترجمة المرئية", es: "Subtítulos", fr: "Sous-titres", de: "Untertitel", tr: "Altyazılar", pl: "Napisy").to_string(), vec![(23, t!("Загрузить .srt…", "Load .srt…", tw: "載入 .srt…", uk: "Завантажити .srt…", ar: "تحميل .srt…", es: "Cargar .srt…", fr: "Charger un .srt…", de: ".srt laden…", tr: ".srt yükle…", pl: "Wczytaj .srt…").to_string()), (24, t!("Выключить", "Off", tw: "關閉", uk: "Вимкнути", ar: "إيقاف", es: "Desactivado", fr: "Désactivés", de: "Aus", tr: "Kapalı", pl: "Wyłącz").to_string())]),
    ]
}

/// The text of a command, with its key after a tab.
pub(super) fn command(id: usize) -> String {
    commands().into_iter().flat_map(|m| m.1).find(|c| c.0 == id).map(|c| c.1).unwrap_or_default()
}

/// The drop-downs of the top bar; drawn by theme.rs like the old native menu items.
pub(super) fn make_menus() {
    unsafe {
        for (title, sub) in commands() {
            let m = CreatePopupMenu();
            for (id, label) in sub {
                let kind = MF_OWNERDRAW | if id == 0 { MF_SEPARATOR } else { 0 };
                AppendMenuW(m, kind, id, theme::add_menu_label(&label) as *const u16);
            }
            if [30, 50].iter().any(|&id| GetMenuState(m, id, MF_BYCOMMAND) != u32::MAX) {
                theme::mark_checkable_menu(m); // the speeds and Repeat
            }
            MENUS.with_borrow_mut(|v| v.push(m as isize));
            TITLES.with_borrow_mut(|v| v.push(title));
        }
    }
}

pub(super) fn open_menu(h: HWND, i: usize) {
    let g = geom();
    let rc = g.menu[i];
    let mut pt = POINT { x: rc.left, y: rc.bottom + px(2) };
    unsafe { ClientToScreen(h, &mut pt) };
    let m = MENUS.with_borrow(|v| v.get(i).copied().unwrap_or(0)) as HMENU;
    if m.is_null() {
        return;
    }
    UI.with_borrow_mut(|u| u.open = Some(i));
    redraw(h);
    for (i, &rate) in RATES.iter().enumerate() {
        let mark = if rate == RATE.get() { MF_CHECKED } else { MF_UNCHECKED };
        unsafe { CheckMenuItem(m, 30 + i as u32, MF_BYCOMMAND | mark) }; // the other menus have no such command
    }
    for (id, repeat) in REPEATS {
        let mark = if repeat == REPEAT.get() { MF_CHECKED } else { MF_UNCHECKED };
        unsafe { CheckMenuItem(m, id as u32, MF_BYCOMMAND | mark) };
    }
    theme::menu_bg(m);
    let cmd = unsafe { TrackPopupMenu(m, TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD, pt.x, pt.y, 0, h, std::ptr::null()) };
    UI.with_borrow_mut(|u| u.open = None);
    redraw(h);
    if cmd != 0 {
        unsafe { PostMessageW(h, WM_COMMAND, cmd as usize, 0) };
    }
}

/// The sign of a command in "See more"; those of the speeds are their numbers.
fn sign(id: usize) -> &'static str {
    match id {
        3 | 23 => "\u{E8E5}",
        20 => "\u{E74E}",
        24 | 50 => "\u{E711}",
        51 => "\u{E8ED}",
        52 => "\u{E8EE}",
        _ => "",
    }
}

/// What has no button of its own: the file commands, then speed, repeat and subtitles, each opening in place.
pub(super) fn more(h: HWND) {
    let at = geom().tools.iter().find(|b| b.0 == Part::More).map_or(r(0, 0, 0, 0), |b| b.1);
    let mut pt = POINT { x: at.right, y: at.top - px(4) };
    let cmd = unsafe {
        ClientToScreen(h, &mut pt);
        let m = CreatePopupMenu();
        let checked = |id: usize| RATES.get(id.wrapping_sub(30)).is_some_and(|r| *r == RATE.get()) || REPEATS.contains(&(id, REPEAT.get()));
        for (n, (title, rows)) in commands().into_iter().enumerate() {
            let into = match n {
                0 => m,
                1 => { AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null()); continue; } // View: both have a button
                _ => CreatePopupMenu(),
            };
            for (id, label) in rows {
                AppendMenuW(into, MF_STRING | if checked(id) { MF_CHECKED } else { 0 }, id, w(&format!("{}{label}", sign(id))).as_ptr());
            }
            if into != m { AppendMenuW(m, MF_POPUP, into as usize, w(&format!("{}{title}", ["\u{EC4A}", "\u{E8EE}", "\u{E7F0}"][n - 2])).as_ptr()); }
        }
        let cmd = style::popup(m, TPM_RETURNCMD | TPM_RIGHTALIGN | TPM_BOTTOMALIGN, pt.x, pt.y, h);
        DestroyMenu(m);
        cmd
    };
    if cmd != 0 { unsafe { PostMessageW(h, WM_COMMAND, cmd as usize, 0) }; }
}
