//! topbar flyouts: how Search of the Windows 11 styles looks: its head, the rows of what was found and the card of the
//! chosen one, with the measures of Rusty Windows (MIT).
#![allow(unsafe_op_in_unsafe_fn)]

use super::*;
use super::fluent::control;
use super::start_tiles::subtle_hover;
use crate::fly::seek;

/// A shade of text over the panel's ground.
fn shade(t: f32) -> u32 { mix(pal().bg, pal().text, t) }

/// Draws with a font only used here; `paint` writes with it at once.
unsafe fn in_font(dc: HDC, face: &str, px: i32, weight: i32, paint: impl FnOnce()) {
    let font = CreateFontW(-sc(px), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, wide(face).as_ptr());
    let was = SelectObject(dc, font);
    paint();
    winrust_common::dwrite::flush_text_frame();
    SelectObject(dc, was);
    DeleteObject(font);
}

/// The head: the filters while something is typed, else what the list is; at its right the user and the gear.
pub(super) unsafe fn head(dc: HDC, w: i32, [f_txt, f_small, f_glyph]: [HFONT; 3]) {
    let y = seek::head();
    if !seek::typed() {
        in_font(dc, "Segoe UI Variable Display", 20, 600, || {
        text(dc, t!("Недавние поиски", "Recent searches", ar: "عمليات البحث الأخيرة", ja: "最近の検索", pt: "Pesquisas recentes", zh: "最近搜索", es: "Búsquedas recientes", de: "Letzte Suchvorgänge", fr: "Recherches récentes", tr: "Son aramalar", tw: "最近搜尋"), r(33, y + 20, w - 160, y + 54), pal().text, DT_LEFT);
        });
    }
    for (rc, act) in seek::tab_rects() {
        let lit = OVER.get() == Some(act);
        let key = rc.top * 4096 + rc.left + 1_000_000;
        match act {
            Act::SeekTab(i) => {
                let (own, d) = (seek::TABS[i] == seek::tab(), rc.bottom - rc.top);
                fill(dc, rc, if own { pal().accent } else { shade(0.07) }, d);
                if !own { glow(dc, key, lit, rc, shade(0.07), shade(0.146), d); }
                SelectObject(dc, f_txt);
                text(dc, seek::tab_name(seek::TABS[i]), rc, if own { on_accent() } else { pal().text }, DT_CENTER);
            }
            Act::Settings("ms-settings:yourinfo") => {
                let d = rc.right - rc.left;
                if crate::mac::draw_avatar(dc, rc.left as f32, rc.top as f32, d as f32) { continue; }
                fill(dc, rc, shade(0.07), d);
                SelectObject(dc, f_small);
                let first: String = crate::mac::user_name().chars().take(1).flat_map(char::to_uppercase).collect();
                text(dc, &first, rc, pal().text, DT_CENTER);
            }
            _ => {
                glow(dc, key, lit, rc, pal().bg, subtle_hover(), sc(8));
                SelectObject(dc, f_glyph);
                text(dc, if act == Act::SeekBack { "\u{E72B}" } else { "\u{E713}" }, rc, pal().text, DT_CENTER);
            }
        }
    }
    SelectObject(dc, f_txt);
}

/// The words over a group; `more`: it can be pressed to see all of it, and whether the pointer is on it.
pub(super) unsafe fn group(dc: HDC, rc: RECT, words: &str, more: Option<bool>, [f_txt, f_semi, f_gs]: [HFONT; 3]) {
    SelectObject(dc, f_semi);
    text(dc, words, rc, pal().text, DT_LEFT);
    if let Some(lit) = more {
        SelectObject(dc, f_gs);
        text(dc, "\u{E76C}", RECT { left: rc.right - sc(28), right: rc.right - sc(8), ..rc }, if lit { pal().text } else { pal().dim }, DT_CENTER);
    }
    SelectObject(dc, f_txt);
}

/// What a result is.
fn kind(app: &AppEntry) -> &'static str {
    match app.found {
        Found::No if app.path_str.contains("Microsoft.Windows.") || app.path_str.to_ascii_lowercase().contains(r"\system32\") => t!("Система", "System", tw: "系統"),
        Found::No => t!("Приложение", "App", ar: "تطبيق", ja: "アプリ", pt: "App", zh: "应用", es: "Aplicación", fr: "Application", tr: "Uygulama", tw: "應用程式", uk: "Програма", de: "App", pl: "Aplikacja"),
        Found::Setting => t!("Параметры системы", "System settings", tw: "系統設定"),
        Found::Folder => t!("Папка", "Folder", tw: "資料夾"),
        Found::Photo => t!("Фотография", "Photo", tw: "相片"),
        Found::File => t!("Документ", "Document", tw: "文件"),
    }
}

/// The picture of a result, `px` wide.
unsafe fn picture(dc: HDC, app: &AppEntry, x: i32, y: i32, px: i32, f_glyph: HFONT) {
    if app.found == Found::Setting {
        let show = || text(dc, page_glyph(&app.path_str), RECT { left: x, top: y, right: x + px, bottom: y + px }, pal().text, DT_CENTER);
        if px > sc(48) { return in_font(dc, winrust_common::style::icon_face(), 24, 400, show); }
        SelectObject(dc, f_glyph);
        return show();
    }
    let mut key = app.path.clone();
    if px > sc(48) { key.push(0); } // the large one is kept beside the small one
    let icon = cached_icon(&key, px);
    if !icon.is_null() { crate::mac::draw_icon(dc, icon, x as f32, y as f32, px as f32, 0.0); }
}

/// One result in `rc`: its picture on a tile and its name; the best match also says what it is, and one opened lately when.
pub(super) unsafe fn row(dc: HDC, rc: RECT, app: &AppEntry, idx: usize, [f_txt, f_small, f_glyph]: [HFONT; 3]) {
    let typed = seek::typed();
    let sel = typed && idx == SEL.get() || !typed && CHOSEN.get() && idx == SEL.get();
    if sel { fill(dc, rc, shade(0.075), sc(8)); }
    glow(dc, 3_000_000 + idx as i32, OVER.get() == Some(Act::App(idx)), rc, if sel { shade(0.075) } else { pal().bg }, if sel { shade(0.075) } else { subtle_hover() }, sc(8));
    let mid = (rc.top + rc.bottom) / 2;
    if sel { fill(dc, RECT { left: rc.left, top: mid - sc(8), right: rc.left + sc(3), bottom: mid + sc(8) }, pal().accent, sc(3)); }
    let left = rc.left + sc(if typed { 10 } else { 9 });
    fill(dc, RECT { left, top: mid - sc(20), right: left + sc(40), bottom: mid + sc(20) }, shade(if sel { 0.12 } else { 0.066 }), sc(8));
    picture(dc, app, left + sc(8), mid - sc(12), sc(24), f_glyph);
    let at = RECT { left: left + sc(52), right: rc.right - if typed { sc(8) } else { sc(208) }, ..rc };
    SelectObject(dc, f_txt);
    if typed && idx > 0 { return text(dc, &app.name, at, pal().text, DT_LEFT | DT_END_ELLIPSIS); }
    text(dc, &app.name, RECT { top: mid - sc(20), bottom: mid, ..at }, pal().text, DT_LEFT | DT_END_ELLIPSIS);
    SelectObject(dc, f_small);
    text(dc, kind(app), RECT { top: mid, bottom: mid + sc(18), ..at }, pal().dim, DT_LEFT | DT_END_ELLIPSIS);
    if !typed { text(dc, &ago(seek::opened(app)), RECT { left: rc.right - sc(208), right: rc.right - sc(8), ..rc }, pal().dim, DT_RIGHT); }
    SelectObject(dc, f_txt);
}

/// "19 hours ago", out of unix seconds.
fn ago(at: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    match now.saturating_sub(at) / 60 {
        0 | 1 => t!("1 мин назад", "1 minute ago", tw: "1 分鐘前").to_string(),
        m if m < 60 => tf!("{} мин назад", "{} minutes ago", tw: "{} 分鐘前", m),
        m if m < 120 => t!("1 ч назад", "1 hour ago", tw: "1 小時前").to_string(),
        m if m < 1440 => tf!("{} ч назад", "{} hours ago", tw: "{} 小時前", m / 60),
        m if m < 2880 => t!("1 дн. назад", "1 day ago", tw: "1 天前").to_string(),
        m => tf!("{} дн. назад", "{} days ago", tw: "{} 天前", m / 1440),
    }
}

/// The card of the chosen result: what it is, its picture, and the buttons that open it or its menu.
pub(super) unsafe fn pane(dc: HDC, w: i32, h: i32, app: Option<&AppEntry>, [f_txt, f_small, f_semi, f_glyph, f_gs]: [HFONT; 5]) {
    let (card, y) = seek::pane(h);
    let ground = shade(0.05);
    fill(dc, card, ground, sc(16));
    let Some(app) = app else { return };
    SelectObject(dc, f_semi);
    text(dc, &app.name, r(399, y, 775, y + 22), pal().text, DT_LEFT | DT_END_ELLIPSIS);
    SelectObject(dc, f_small);
    let under = if matches!(app.found, Found::No | Found::Setting) { kind(app) } else { app.path_str.rsplit_once('\\').map_or("", |p| p.0) };
    text(dc, under, r(399, y + 22, 775, y + 42), pal().dim, DT_LEFT | DT_PATH_ELLIPSIS);
    let shown = r(399, y + 53, 775, y + 162);
    fill(dc, shown, shade(0.125), sc(8));
    fill(dc, inset(shown, 1), shade(0.075), sc(8) - 2);
    let px = sc(64);
    picture(dc, app, (shown.left + shown.right - px) / 2, (shown.top + shown.bottom - px) / 2, px, f_glyph);
    for (rc, act) in seek::pane_rects(w, h) {
        let lit = OVER.get() == Some(act);
        control(dc, rc, shade(0.1), sc(8));
        glow(dc, rc.top * 4096 + rc.left + 1_000_000, lit, inset(rc, 1), shade(0.1), shade(if crate::material::held(lit) { 0.07 } else { 0.14 }), sc(6));
        SelectObject(dc, f_txt);
        if act == Act::SeekOpen {
            text(dc, t!("Открыть", "Open", ar: "فتح", ja: "開く", pt: "Abrir", zh: "打开", es: "Abrir", de: "Öffnen", fr: "Ouvrir", tr: "Aç", tw: "開啟"), rc, pal().text, DT_CENTER);
        } else {
            text(dc, t!("Параметры", "Options", tw: "選項"), RECT { left: rc.left + sc(24), right: rc.right - sc(30), ..rc }, pal().text, DT_LEFT | DT_END_ELLIPSIS);
            SelectObject(dc, f_gs);
            text(dc, "\u{E70D}", RECT { left: rc.right - sc(34), right: rc.right - sc(16), ..rc }, pal().text, DT_CENTER);
        }
    }
    SelectObject(dc, f_txt);
}
