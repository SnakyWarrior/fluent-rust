//! The shortcuts of our programs, each a row with its keys as they look on the keyboard. A click on a row waits for the new keys and
//! takes them before anything else hears them (Win+… too); the button at its end offers the rest.

use super::*;
use std::cell::Cell;
use winrust_common::shortcuts::{self as sc, Action, MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN, Shortcut, TOOLS, Tool};

/// What a key pressed while a row waits does.
#[derive(PartialEq, Debug)]
enum Step { Wait, Cancel, Needs, Take(Shortcut) }

thread_local! {
    static ASKS: Cell<Option<Action>> = const { Cell::new(None) }; // the row that waits
    static DOWN: RefCell<Vec<u32>> = const { RefCell::new(vec![]) }; // the keys nobody else heard go down: nobody may hear them come up
    static HOOK: Cell<isize> = const { Cell::new(0) };
    static WINDOW: Cell<isize> = const { Cell::new(0) };
    static END: Cell<Option<Step>> = const { Cell::new(None) };
}

fn modifier(vk: u32) -> u32 {
    match vk { 0x10 | 0xA0 | 0xA1 => MOD_SHIFT, 0x11 | 0xA2 | 0xA3 => MOD_CONTROL, 0x12 | 0xA4 | 0xA5 => MOD_ALT, 0x5B | 0x5C => MOD_WIN, _ => 0 }
}
fn mods(down: &[u32]) -> u32 { down.iter().fold(0, |m, &vk| m | modifier(vk)) }

fn step(down: &[u32], vk: u32, global: bool) -> Step {
    let held = mods(down);
    if modifier(vk) != 0 { return Step::Wait; }
    if vk == VK_ESCAPE as u32 && held == 0 { return Step::Cancel; }
    let s = Shortcut::new(held, vk);
    if global && !s.valid_global() { Step::Needs } else { Step::Take(s) }
}

/// The name of a program without its file's.
fn title(tool: Tool) -> &'static str { tool.name().split(" (").next().unwrap_or_default() }
fn action(id: &str) -> Option<Action> { sc::ALL.into_iter().find(|a| a.id() == id) }

pub(crate) fn rows() -> Vec<Row> {
    let changed = |tool: Option<Tool>| sc::ALL.iter().filter(|a| tool.is_none_or(|t| a.tool() == t) && sc::get(**a) != a.default()).count();
    let mut rows = vec![];
    if changed(None) > 0 {
        let about = tf!("Изменено: {}", "Modified: {}", ar: "تاريخ التعديل: {}", ja: "変更: {}", pt: "Alterados: {}", zh: "已修改：{}", es: "Modificados: {}", tw: "已修改：{}", uk: "Змінено: {}", fr: "Modifiés : {}", de: "Geändert: {}", tr: "Değiştirildi: {}", pl: "Zmieniono: {}", changed(None));
        rows.push(knobs::hint(folds::push_with("\u{E7A7}", t!("Все сочетания клавиш", "All shortcuts", tw: "所有快速鍵"), t!("Сбросить", "Reset", tw: "重設"), Cmd::Sure(|_| sc::reset_all().err())), &about));
    }
    let tools: Vec<_> = TOOLS.into_iter().filter(|t| t.is_installed()).collect();
    for (i, tool) in tools.iter().copied().enumerate() {
        let mut inside: Vec<Row> = sc::ALL.into_iter().filter(|a| a.tool() == tool).map(|a| if sc::get(a) == a.default() { Row::Keys(a) } else {
            knobs::hint(Row::Keys(a), &tf!("По умолчанию: {}", "Default: {}", tw: "預設：{}", a.default().display()))
        }).collect();
        let (n, total) = (changed(Some(tool)), inside.len());
        let about = if n == 0 { tf!("Действий: {}", "{} actions", tw: "{} 個動作", total) } else { tf!("Действий: {}, изменено: {}", "{} actions, {} modified", tw: "{} 個動作，已修改 {} 個", total, n) };
        if n > 0 {
            let name = tf!("Сочетания: {}", "Shortcuts of {}", tw: "{} 的快速鍵", title(tool));
            inside.push(folds::push(&name, t!("Сбросить", "Reset", tw: "重設"), Cmd::SureWith(|_, id| Tool::from_id(id).and_then(|t| sc::reset_tool(t).err()), tool.id().into())));
        }
        rows.extend(folds::plain(tool.id(), i == 0, title(tool), &about, tool.glyph(), inside));
    }
    if tools.is_empty() { rows.push(Row::Info(t!("Программы с сочетаниями клавиш не установлены", "No program with shortcuts is installed", tw: "未安裝任何使用快速鍵的程式").into(), String::new())); }
    rows
}

/// What a click on a row does: on the button at its end, or anywhere else.
pub(crate) fn click(act: Action, on_button: bool) -> Cmd { Cmd::With(if on_button { menu } else { ask }, act.id().into()) }

fn ask(hwnd: HWND, id: &str) -> Option<String> {
    let act = action(id)?;
    unsafe {
        if HOOK.get() == 0 { HOOK.set(SetWindowsHookExW(WH_KEYBOARD_LL, Some(heard), GetModuleHandleW(null()), 0) as isize); }
        if HOOK.get() == 0 { return Some(t!("Не удалось прочитать клавиши", "Could not read the keys", tw: "無法讀取按鍵").into()); }
    }
    WINDOW.set(hwnd as isize);
    ASKS.set(Some(act));
    None
}

/// The row stops waiting: something else was clicked, or another window came to the front.
pub(crate) fn leave() {
    ASKS.set(None);
    if DOWN.with_borrow(Vec::is_empty) && HOOK.get() != 0 { unsafe { UnhookWindowsHookEx(HOOK.replace(0) as _) }; }
}

unsafe extern "system" fn heard(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let pass = || CallNextHookEx(null_mut(), code, wp, lp);
        if code < 0 { return pass(); }
        let vk = (*(lp as *const KBDLLHOOKSTRUCT)).vkCode;
        let ours = DOWN.with_borrow(|d| d.contains(&vk));
        if matches!(wp as u32, WM_KEYUP | WM_SYSKEYUP) {
            if !ours { return pass(); }
            DOWN.with_borrow_mut(|d| d.retain(|&k| k != vk));
            if ASKS.get().is_none() { leave(); }
            InvalidateRect(WINDOW.get() as _, null(), 0);
            return 1;
        }
        let Some(act) = ASKS.get() else { return if ours { 1 } else { pass() } };
        if GetForegroundWindow() as isize != WINDOW.get() {
            leave();
            InvalidateRect(WINDOW.get() as _, null(), 0);
            return pass();
        }
        if ours { return 1; } // it repeats
        let does = DOWN.with_borrow(|d| step(d, vk, act.global()));
        DOWN.with_borrow_mut(|d| d.push(vk));
        if does == Step::Wait { InvalidateRect(WINDOW.get() as _, null(), 0); } else {
            END.set(Some(does));
            SetTimer(null_mut(), 0, 1, Some(end)); // a hook may not take long: files are written after it
        }
        1
    }
}

unsafe extern "system" fn end(_: HWND, _: u32, id: usize, _: u32) {
    unsafe {
        KillTimer(null_mut(), id);
        let (Some(does), Some(act)) = (END.take(), ASKS.get()) else { return };
        let hwnd = WINDOW.get() as HWND;
        let said = match does {
            Step::Take(s) => { ASKS.set(None); assign(act, s) }
            Step::Needs => Some(t!("Глобальной клавише нужен модификатор (Win / Ctrl / Alt / Shift)", "A global shortcut needs Win, Ctrl, Alt or Shift", tw: "全域快速鍵需要 Win、Ctrl、Alt 或 Shift").into()),
            _ => { ASKS.set(None); None }
        };
        say(hwnd, said);
        refresh_page(hwnd);
    }
}

fn say(hwnd: HWND, text: Option<String>) {
    APP.with_borrow_mut(|a| a.msg = text);
    unsafe { SetTimer(hwnd, MSG_TIMER, MSG_MS, None) };
}

/// Saves the keys of an action, unless another one has them; what went wrong.
fn assign(act: Action, s: Shortcut) -> Option<String> {
    if let Some(other) = sc::conflict_for(act, s, &sc::snapshot(), true) {
        return Some(tf!("{}: уже занято действием «{}» ({})", "{} is already used by \"{}\" ({})", tw: "{} 已被「{}」({}) 使用", s.display(), other.label(), title(other.tool())));
    }
    sc::set(act, s).err()
}

fn menu(hwnd: HWND, id: &str) -> Option<String> {
    let act = action(id)?;
    leave();
    let now = sc::get(act);
    let picked = unsafe {
        let m = CreatePopupMenu();
        for (id, text, can) in [
            (1, t!("\u{E70F}Изменить клавишу", "\u{E70F}Change shortcut", tw: "\u{E70F}變更快速鍵"), true),
            (2, t!("\u{E8D8}Отключить", "\u{E8D8}Disable", tw: "\u{E8D8}停用"), !now.is_none()),
            (3, t!("\u{E7A7}Сбросить по умолчанию", "\u{E7A7}Reset to default", tw: "\u{E7A7}還原為預設值"), now != act.default()),
        ] { AppendMenuW(m, if can { MF_STRING } else { MF_STRING | MF_GRAYED }, id, sys::wide(text).as_ptr()); }
        let mut at = POINT::default();
        GetCursorPos(&mut at);
        let picked = winrust_common::style::popup(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, hwnd);
        DestroyMenu(m);
        picked
    };
    match picked {
        1 => ask(hwnd, id),
        2 => assign(act, sc::NONE),
        3 => assign(act, act.default()),
        _ => None,
    }
}

/// The menu of the row under a right click; false: no such row there.
pub(crate) fn right_click(hwnd: HWND, x: i32, y: i32) -> bool {
    let mut rc = RECT::default();
    unsafe { GetClientRect(hwnd, &mut rc) };
    let act = APP.with_borrow(|a| if a.home { None } else { row_at_scrolled(a, rc.right, x, y).and_then(|i| match folds::core(a.pages.get(a.page)?.rows.get(i)?) { Row::Keys(act) => Some(*act), _ => None }) });
    let Some(act) = act else { return false };
    say(hwnd, menu(hwnd, act.id()));
    unsafe { refresh_page(hwnd) };
    true
}

/// A row: its name, the keys, and the button with the rest.
pub(crate) unsafe fn paint(mem: HDC, ink: &mut Ink, a: &App, t: &Theme, (r, inner): (RECT, RECT), i: usize, act: Action, hint: Option<&str>) {
    let p = |v: i32| v * a.dpi / 96;
    let mid = (r.top + r.bottom) / 2;
    let d = |v: i32| if t.square { 0 } else { p(v) };
    let more = RECT { left: inner.right - p(32), top: mid - p(16), right: inner.right, bottom: mid + p(16) };
    folds::set_edge(i, more.left);
    ink.icon(16.0, "\u{E712}", more, t.dim, DT_CENTER);
    let (waits, now) = (ASKS.get() == Some(act), sc::get(act));
    let (keys, right) = (if waits { Shortcut::new(DOWN.with_borrow(|d| mods(d)), 0) } else { now }, more.left - p(8));
    let mut left = right;
    unsafe {
        if waits {
            let held = held_names(keys.mods);
            let text = if held.is_empty() { t!("Нажмите новые клавиши, Esc — отмена", "Press the new keys, Esc to cancel", tw: "按下新的按鍵，Esc 取消").into() } else { format!("{} + …", held.join(" + ")) };
            left = right - (text_width(mem, a.fonts[0], &text) + p(24)).max(p(120));
            let b = RECT { left, top: mid - p(16), right, bottom: mid + p(16) };
            glass::with_canvas(mem, |g| { glass::field(g, b, t, d(8), 0.0); glass::outline(g, b, t.accent, 1.0, p(2) as f32, d(8)); });
            ink.body(14.0, &text, b, t.fg, DT_CENTER);
        } else if now.is_none() {
            left = right - text_width(mem, a.fonts[0], &now.display());
            ink.body(14.0, &now.display(), RECT { left: left - p(4), right, ..r }, t.dim, DT_RIGHT);
        } else {
            for key in keys.parts().iter().rev() {
                let b = RECT { left: left - (text_width(mem, a.fonts[0], key) + p(16)).max(p(30)), top: mid - p(15), right: left, bottom: mid + p(15) };
                glass::with_canvas(mem, |g| glass::field(g, b, t, d(8), 0.0));
                ink.body(14.0, key, b, t.fg, DT_CENTER);
                left = b.left - p(4);
            }
        }
    }
    row_label(ink, act.label(), hint, r, RECT { right: left - p(12), ..inner }, t.fg, t.dim, &p);
}

fn held_names(held: u32) -> Vec<&'static str> { [(MOD_WIN, "Win"), (MOD_CONTROL, "Ctrl"), (MOD_ALT, "Alt"), (MOD_SHIFT, "Shift")].into_iter().filter(|m| held & m.0 != 0).map(|m| m.1).collect() }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_held_with_the_last_one_are_the_shortcut() {
        assert_eq!(step(&[], 0x5B, true), Step::Wait);
        assert_eq!(step(&[0x5B, 0xA0], 0x53, true), Step::Take(Shortcut::new(MOD_WIN | MOD_SHIFT, 0x53)));
        assert_eq!(step(&[], 0x41, true), Step::Needs, "a letter alone would be taken from every program");
        assert_eq!(step(&[], 0x41, false), Step::Take(Shortcut::new(0, 0x41)));
        assert_eq!(step(&[], VK_ESCAPE as u32, true), Step::Cancel);
        assert_eq!(step(&[0xA2, 0xA0], VK_ESCAPE as u32, true), Step::Take(Shortcut::new(MOD_CONTROL | MOD_SHIFT, 0x1B)));
        assert_eq!(held_names(MOD_ALT | MOD_WIN), ["Win", "Alt"]);
    }

    #[test]
    fn every_action_is_found_by_its_name_and_no_program_shows_its_file() {
        assert!(sc::ALL.into_iter().all(|a| action(a.id()) == Some(a)));
        assert!(TOOLS.into_iter().all(|t| !title(t).is_empty() && !title(t).contains('(')));
    }
}
