use super::{eval::{categories, clean, convert, calc}, history, keys::press, names::{face, mode_label}, num::{Num, RADIANS, show}};
use crate::gui::*;
use std::cell::{Cell, RefCell};
use winrust_common::t;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Mode {
    Standard,
    Scientific,
    Programmer,
    Converter,
}

pub(super) const BASE: [&str; 24] = ["(", ")", "%", "C", "sqrt", "^", "⌫", "/", "7", "8", "9", "*", "4", "5", "6", "-", "1", "2", "3", "+", "±", "0", ".", "="];
pub(super) const SCI: [&str; 12] = ["sin", "cos", "tan", "asin", "acos", "atan", "ln", "log", "exp", "π", "e", "!"];
pub(super) const PROG: [&str; 12] = ["A", "B", "C ", "D", "E", "F", "and", "or", "xor", "~", "<<", ">>"];
pub(super) const MEMORY: [&str; 4] = ["MC", "MR", "M+", "M−"];
// control ids
pub(super) const FIELD: usize = 1;
pub(super) const HISTORY: usize = 2;
pub(super) const BASES: usize = 3;
pub(super) const CAT: usize = 4;
pub(super) const FROM: usize = 5;
pub(super) const TO: usize = 6;
pub(super) const RESULT: usize = 7;
const MODES: usize = 300; // the button that opens the modes
const TITLE: usize = 301;
const SIDE: i32 = 520; // the history shows in windows at least this wide
pub(super) const KEY0: usize = 100; // BASE, then MEMORY
pub(super) const EXTRA0: usize = 200; // SCI or PROG
pub(super) const ANGLE: usize = 220; // DEG or RAD, under SCI

thread_local! {
    pub(super) static MODE: Cell<Mode> = const { Cell::new(Mode::Standard) };
    pub(super) static STORED: Cell<Num> = Cell::default();
    static RESULT_SHOWN: RefCell<Option<String>> = const { RefCell::new(None) }; // what "=" left in the field, until it changes
    pub(super) static MAIN_H: Cell<isize> = const { Cell::new(0) };
    pub(super) static LINES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) }; // results, as the history list shows them
}

pub(super) fn item(id: usize) -> HWND {
    unsafe { GetDlgItem(MAIN_H.get() as HWND, id as i32) }
}

pub(super) fn put(s: &str) {
    let f = item(FIELD);
    set_text(f, s);
    let n = s.encode_utf16().count();
    send(f, EM_SETSEL, n, n as isize);
}

/// Keeps `v` in the memory; MC and MR are grey while there is nothing in it.
pub(super) fn store(v: Num) {
    STORED.set(v);
    for i in 0..2 {
        unsafe { EnableWindow(item(KEY0 + BASE.len() + i), (v.v != 0.0) as i32) };
    }
}

pub(super) fn equals(h: HWND) {
    let s = closed(text(item(FIELD)));
    if s.is_empty() {
        return;
    }
    match calc(&s) {
        Some(v) => {
            let r = v.show();
            if r != s {
                history::add(&format!("{s} = {r}"), &r);
            }
            put(&r);
            RESULT_SHOWN.set(Some(r));
        }
        None => info(h, t!("Не получается посчитать", "Cannot calculate that", ar: "تعذّر حساب ذلك", ja: "計算できません", pt: "Não é possível calcular isso", zh: "无法计算", cs: "Nelze vypočítat", ko: "계산할 수 없습니다", tw: "無法計算此算式", uk: "Не вдається обчислити", es: "No se puede calcular eso", fr: "Calcul impossible", de: "Das lässt sich nicht berechnen", tr: "Bu hesaplanamıyor", pl: "Nie można tego obliczyć")),
    }
}

/// `s` with the brackets that were left open closed, as the history shows it.
pub(super) fn closed(s: String) -> String {
    let open = s.matches('(').count().saturating_sub(s.matches(')').count());
    s + &")".repeat(open)
}

pub(super) fn show_converted(category: usize, v: Option<Num>, from: usize, to: usize) -> String {
    v.map(|v| convert(category, v.v, from, to)).filter(|r| r.is_finite()).map_or(String::new(), show)
}

pub(super) fn update() {
    let v = calc(&text(item(FIELD)));
    if MODE.get() == Mode::Programmer {
        set_text(item(BASES), &v.map_or(String::new(), Num::bases));
    }
    if MODE.get() == Mode::Converter {
        let sel = |id| send(item(id), CB_GETCURSEL, 0, 0).max(0) as usize;
        set_text(item(RESULT), &show_converted(sel(CAT), v, sel(FROM), sel(TO)));
    }
}

pub(super) fn fill_units() {
    let c = send(item(CAT), CB_GETCURSEL, 0, 0).max(0) as usize;
    for (id, first) in [(FROM, 0), (TO, 1)] {
        send(item(id), CB_RESETCONTENT, 0, 0);
        for (name, _) in categories()[c].1 {
            send(item(id), CB_ADDSTRING, 0, w(name).as_ptr() as isize);
        }
        send(item(id), CB_SETCURSEL, first, 0);
    }
}

pub(super) fn set_mode(h: HWND, mode: Mode) {
    let left = text(item(FIELD));
    if MODE.get() == Mode::Programmer && clean(&left, mode == Mode::Programmer) != left {
        // the other modes have no hex digits: 0xff would turn into 0 at the next key
        put(&calc(&left).map_or(String::new(), Num::show));
    }
    MODE.set(mode);
    set_text(item(TITLE), mode_label(mode).split('\t').next().unwrap_or_default());
    let visible = |id: usize, on: bool| unsafe { ShowWindow(item(id), if on { SW_SHOW } else { SW_HIDE }) };
    let keys = mode != Mode::Converter;
    for i in 0..BASE.len() + MEMORY.len() {
        visible(KEY0 + i, keys);
    }
    let labels: &[&str] = if mode == Mode::Programmer { &PROG } else { &SCI };
    for (i, label) in labels.iter().enumerate() {
        set_text(item(EXTRA0 + i), label.trim());
        visible(EXTRA0 + i, mode == Mode::Scientific || mode == Mode::Programmer);
    }
    visible(ANGLE, mode == Mode::Scientific);
    visible(BASES, mode == Mode::Programmer);
    for id in [CAT, FROM, TO, RESULT] {
        visible(id, !keys);
    }
    let (width, height) = match mode {
        Mode::Standard => (336, 540),
        Mode::Scientific => (760, 540),
        Mode::Programmer => (760, 620),
        Mode::Converter => (440, 330),
    };
    unsafe {
        SetWindowPos(h, std::ptr::null_mut(), 0, 0, px(width), px(height), SWP_NOMOVE | SWP_NOZORDER);
        send(h, WM_SIZE, 0, 0);
        windows_sys::Win32::Graphics::Gdi::InvalidateRect(h, std::ptr::null(), 1);
    }
    update();
}

pub(super) fn layout(h: HWND) {
    let (cx, cy) = client(h);
    let gap = px(4);
    let mode = MODE.get();
    place(item(MODES), gap, gap, px(40), px(36));
    place(item(TITLE), gap + px(50), gap + px(7), cx - px(60), px(26));
    place(item(FIELD), px(8), px(48), cx - px(16), px(56));
    let mut top = px(112);
    if mode == Mode::Converter {
        place(item(CAT), gap, top, cx - 2 * gap, px(200));
        place(item(FROM), gap, top + px(34), cx / 2 - 2 * gap, px(240));
        place(item(TO), cx / 2 + gap, top + px(34), cx / 2 - 2 * gap, px(240));
        place(item(RESULT), gap, top + px(72), cx - 2 * gap, px(52));
        return;
    }
    if mode == Mode::Programmer {
        place(item(BASES), gap, top, cx - 2 * gap, px(76));
        top += px(80);
    }
    let wide = cx >= px(SIDE);
    unsafe { ShowWindow(item(HISTORY), if wide { SW_SHOW } else { SW_HIDE }) };
    let history = if wide { px(190) } else { 0 };
    let columns = if mode == Mode::Standard { 4 } else { 7 };
    let area = cx - history - 2 * gap;
    let (kw, kh) = (area / columns, (cy - top - gap) / 7);
    for i in 0..4 {
        place(item(KEY0 + BASE.len() + i as usize), gap + i * (area / 4), top, area / 4 - gap, kh - gap);
    }
    let left = if columns == 4 { 0 } else { 3 };
    for i in 0..24 {
        place(item(KEY0 + i as usize), gap + (left + i % 4) * kw, top + (i / 4 + 1) * kh, kw - gap, kh - gap);
    }
    for i in 0..12 {
        place(item(EXTRA0 + i as usize), gap + (i % 3) * kw, top + (i / 3 + 1) * kh, kw - gap, kh - gap);
    }
    place(item(ANGLE), gap, top + 5 * kh, 3 * kw - gap, kh - gap);
    place(item(HISTORY), cx - history, top, history - gap, cy - top - gap);
}

pub(super) unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            MAIN_H.set(h as isize);
            let e = ctl(h, "EDIT", "", WS_TABSTOP | (ES_RIGHT | ES_AUTOHSCROLL) as u32, 0, FIELD);
            send(e, WM_SETFONT, font("Segoe UI Semibold", 28) as usize, 1);
            ctl(h, "LISTBOX", "", WS_TABSTOP | WS_VSCROLL | (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32 | WS_HSCROLL, 0, HISTORY);
            set_kind(ctl(h, "BUTTON", "\u{E700}", WS_TABSTOP, 0, MODES), KIND_FLAT);
            send(item(MODES), WM_SETFONT, font(winrust_common::style::icon_face(), 11) as usize, 1);
            send(ctl(h, "STATIC", "", 0, 0, TITLE), WM_SETFONT, font("Segoe UI Semibold", 14) as usize, 1);
            let key_font = font("Segoe UI", 12) as usize;
            let b = ctl(h, "EDIT", "", (ES_MULTILINE | ES_READONLY) as u32, 0, BASES);
            send(b, WM_SETFONT, font("Consolas", 11) as usize, 1);
            for (i, k) in BASE.iter().chain(&MEMORY).enumerate() {
                let b = ctl(h, "BUTTON", face(k), WS_TABSTOP, 0, KEY0 + i);
                if i < BASE.len() { send(b, WM_SETFONT, key_font, 1); }
                set_kind(b, if *k == "=" { KIND_ACCENT } else if i >= BASE.len() { KIND_FLAT } else if k.as_bytes()[0].is_ascii_digit() || matches!(*k, "±" | ".") { KIND_DIGIT } else { 0 });
            }
            store(Num::default());
            for i in 0..12 { ctl(h, "BUTTON", "", WS_TABSTOP, 0, EXTRA0 + i); }
            ctl(h, "BUTTON", "DEG", WS_TABSTOP, 0, ANGLE);
            let cat = ctl(h, "COMBOBOX", "", WS_TABSTOP | CBS_DROPDOWNLIST as u32, 0, CAT);
            for (name, _) in categories() {
                send(cat, CB_ADDSTRING, 0, w(name).as_ptr() as isize);
            }
            send(cat, CB_SETCURSEL, 0, 0);
            for id in [FROM, TO] {
                ctl(h, "COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, 0, id);
            }
            let r = ctl(h, "EDIT", "", (ES_RIGHT | ES_READONLY) as u32, 0, RESULT);
            send(r, WM_SETFONT, font("Segoe UI", 20) as usize, 1);
            fill_units();
            menu(h, &[(t!("Режим", "Mode", ja: "モード", pt: "Modo", zh: "模式", cs: "Režim", ko: "모드", tw: "模式", uk: "Режим", ar: "الوضع", es: "Modo", fr: "Mode", de: "Modus", tr: "Mod", pl: "Tryb"), &[(10, mode_label(Mode::Standard)), (11, mode_label(Mode::Scientific)), (12, mode_label(Mode::Programmer)), (13, mode_label(Mode::Converter))]),
                (t!("Журнал", "History", ja: "履歴", pt: "Histórico", zh: "历史记录", tw: "歷程記錄", ko: "기록", uk: "Журнал", cs: "Historie", es: "Historial", fr: "Historique", de: "Verlauf", tr: "Geçmiş", pl: "Historia"), &[
                    (history::COPY, t!("Копировать результат", "Copy result", ja: "結果をコピー", pt: "Copiar resultado", zh: "复制结果", tw: "複製結果", ko: "결과 복사", uk: "Копіювати результат", cs: "Kopírovat výsledek", es: "Copiar resultado", fr: "Copier le résultat", de: "Ergebnis kopieren", tr: "Sonucu kopyala", pl: "Kopiuj wynik")),
                    (history::CLEAR, t!("Очистить журнал", "Clear history", ja: "履歴を消去", pt: "Limpar histórico", zh: "清除历史记录", tw: "清除歷程記錄", ko: "기록 지우기", uk: "Очистити журнал", cs: "Vymazat historii", es: "Borrar historial", fr: "Effacer l’historique", de: "Verlauf löschen", tr: "Geçmişi temizle", pl: "Wyczyść historię"))])]);
            hide_menu(h); // it opens from the button beside the mode's name
        }
        WM_SIZE => layout(h),
        WM_COMMAND if wp & 0xffff == MODES => {
            let mut r = RECT::default();
            unsafe { GetWindowRect(item(MODES), &mut r) };
            let id = popup(h, &[10, 11, 12, 13, 0, history::CLEAR], POINT { x: r.left, y: r.bottom });
            unsafe { SetFocus(item(FIELD)) };
            if id != 0 { send(h, WM_COMMAND, id, 0); }
        }
        WM_SETFOCUS => unsafe { SetFocus(item(FIELD)); },
        WM_CONTEXTMENU if wp as HWND == item(HISTORY) => history::menu(h, lp),
        WM_COMMAND => {
            let (id, code) = (wp & 0xffff, (wp >> 16) as u32);
            match id {
                FIELD if code == EN_CHANGE => {
                    // typed or pasted letters vanish, the caret stays where it was
                    let s = text(item(FIELD));
                    if let Some(new) = RESULT_SHOWN.take().and_then(|r| super::after_result(&r, &s)) {
                        put(&new);
                        return 0;
                    }
                    let good = clean(&s, MODE.get() == Mode::Programmer);
                    if good != s {
                        let mut end = 0u32;
                        send(item(FIELD), EM_GETSEL, 0, &mut end as *mut u32 as isize);
                        let at = (end as usize).saturating_sub(s.encode_utf16().count().saturating_sub(good.encode_utf16().count()));
                        set_text(item(FIELD), &good);
                        send(item(FIELD), EM_SETSEL, at, at as isize);
                    }
                    update();
                }
                CAT if code == CBN_SELCHANGE => {
                    fill_units();
                    update();
                }
                FROM | TO if code == CBN_SELCHANGE => update(),
                HISTORY if code == LBN_DBLCLK => history::take(),
                8 if unsafe { GetFocus() } == item(HISTORY) => history::take(),
                8 => equals(h),
                9 => put(""),
                10 => set_mode(h, Mode::Standard),
                11 => set_mode(h, Mode::Scientific),
                12 => set_mode(h, Mode::Programmer),
                13 => set_mode(h, Mode::Converter),
                history::COPY => {
                    if let Some(r) = history::chosen() {
                        copy_text(h, &r);
                    }
                }
                history::CLEAR => history::clear(),
                ANGLE if code == BN_CLICKED => {
                    RADIANS.set(!RADIANS.get());
                    set_text(item(ANGLE), if RADIANS.get() { "RAD" } else { "DEG" });
                    unsafe { SetFocus(item(FIELD)) };
                }
                i if i >= KEY0 && code == BN_CLICKED => {
                    let key = if i >= EXTRA0 {
                        if MODE.get() == Mode::Programmer { PROG[i - EXTRA0] } else { SCI[i - EXTRA0] }
                    } else {
                        BASE.iter().chain(&MEMORY).nth(i - KEY0).copied().unwrap_or("")
                    };
                    press(h, key);
                    unsafe { SetFocus(item(FIELD)) };
                }
                _ => {}
            }
        }
        WM_DESTROY => {
            super::last::keep(MODE.get());
            unsafe { PostQuitMessage(0) };
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

