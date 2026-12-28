//! A window with a bar of commands, a search field, a list and the text of the chosen row: Services, Task Scheduler and
//! Environment Variables are each one `Board`. Reading and changing run on a thread of their own, the window never waits.
use crate::{gui::*, theme::ui_font};
use std::cell::{Cell, OnceCell, RefCell};
use winrust_common::{ask, kit::{self, Kind}, t};

mod form;
mod places;
pub use {form::{Field, form}, places::Place};

#[derive(Clone, Default)]
pub struct Row {
    pub key: String, // what `act` is told
    pub cells: Vec<String>,
    pub about: String,
    pub state: u32, // the tool's own
    pub place: usize, // where it belongs, of `Board::places`
}

pub struct Command {
    pub id: usize, // from 1
    pub glyph: &'static str,
    pub label: &'static str,
    pub row: bool, // is about the chosen row
}

/// What went wrong. `denied`: it takes an administrator.
pub struct Fail { pub text: String, pub denied: bool }

impl Fail {
    pub fn os(code: u32) -> Self { Self { text: std::io::Error::from_raw_os_error(code as i32).to_string(), denied: code == ERROR_ACCESS_DENIED } }
    pub fn last() -> Self { Self::os(unsafe { GetLastError() }) }
}

pub struct Board {
    pub tool: &'static str,
    pub title: &'static str,
    pub cols: Vec<(&'static str, i32)>,
    /// What the list can show, at the left; none: all rows are one list.
    pub places: Vec<Place>,
    pub commands: Vec<Command>,
    pub open: usize, // the command of a double click and Enter
    pub sort: usize, // the column it is sorted by at first; usize::MAX: as they come
    /// What the tool was started with, to start it the same way as administrator.
    pub arg: String,
    /// The text under the list while no row is chosen.
    pub idle: fn() -> String,
    /// Waits, on a thread of its own, until something changed from outside; false: it cannot be told any more.
    pub watch: Option<fn() -> bool>,
    pub load: fn() -> Result<Vec<Row>, Fail>,
    pub on: fn(usize, &Row) -> bool,
    /// In the window, before `act`: a question or a form. None: nothing is to be done.
    pub ask: fn(HWND, usize, Option<&Row>) -> Option<String>,
    /// (command, key of the row, the answer of `ask`), away from the window.
    pub act: fn(usize, &str, &str) -> Result<(), Fail>,
}

const LIST: usize = 2;
const ABOUT: usize = 3;
const SEARCH: usize = 5;
const REFRESH: usize = 90;
const FIND: usize = 91;
const COMMAND: usize = 100; // + its id
const WM_ROWS: u32 = WM_APP + 0x51; // lParam: Box<Result<Vec<Row>, Fail>>
const WM_FAILED: u32 = WM_APP + 0x52; // lParam: Box<Fail>
const BAR: i32 = 52;

#[derive(Default)]
struct Data { rows: Vec<Row>, shown: Vec<usize>, sort: (usize, bool) }

thread_local! {
    static BOARD: OnceCell<Board> = const { OnceCell::new() };
    static DATA: RefCell<Data> = RefCell::default();
    static CTL: Cell<[isize; 4]> = const { Cell::new([0; 4]) }; // list, text, search, places
    static BUSY: Cell<bool> = const { Cell::new(false) };
}

fn ctl_h(i: usize) -> HWND { CTL.get()[i] as HWND }

fn board<R>(f: impl FnOnce(&Board) -> R) -> R { BOARD.with(|b| f(b.get().expect("set by run"))) }

/// The rows of `place` that hold `needle`, in the order of column `sort.0`.
fn order(rows: &[Row], place: usize, needle: &str, sort: (usize, bool)) -> Vec<usize> {
    let needle = needle.to_lowercase();
    let mut v: Vec<(String, usize)> = rows.iter().enumerate()
        .filter(|(_, r)| r.place == place && (needle.is_empty() || r.cells.iter().chain([&r.about]).any(|c| c.to_lowercase().contains(&needle))))
        .map(|(i, r)| (r.cells.get(sort.0).map(|c| c.to_lowercase()).unwrap_or_default(), i)).collect();
    v.sort();
    if sort.1 { v.reverse(); }
    v.into_iter().map(|x| x.1).collect()
}

/// Fills the list anew; the chosen row stays chosen.
fn show() {
    let needle = text(ctl_h(2));
    let key = chosen(|r| r.key.clone());
    let (rows, at) = DATA.with_borrow_mut(|d| {
        d.shown = order(&d.rows, places::at(), &needle, d.sort);
        let at = key.and_then(|k| d.shown.iter().position(|&i| d.rows[i].key == k));
        (d.shown.iter().map(|&i| d.rows[i].cells.clone()).collect::<Vec<_>>(), at)
    });
    let list = ctl_h(0);
    send(list, WM_SETREDRAW, 0, 0);
    clear(list);
    for r in &rows { row(list, &r.iter().map(String::as_str).collect::<Vec<_>>()); }
    send(list, WM_SETREDRAW, 1, 0);
    if let Some(i) = at { select(list, i); }
    picked();
}

fn chosen<R>(f: impl FnOnce(&Row) -> R) -> Option<R> {
    let i = selected(ctl_h(0))?;
    DATA.with_borrow(|d| d.shown.get(i).and_then(|&i| d.rows.get(i)).map(f))
}

/// The chosen row changed: its text, and which commands are for it.
fn picked() {
    set_text(ctl_h(1), &chosen(|r| r.about.clone()).unwrap_or_else(board(|b| b.idle)).replace('\n', "\r\n"));
    let h = unsafe { GetParent(ctl_h(0)) };
    for (id, on) in allowed() { unsafe { EnableWindow(GetDlgItem(h, (COMMAND + id) as i32), on as i32) }; }
}

fn allowed() -> Vec<(usize, bool)> {
    let free = !BUSY.get();
    board(|b| b.commands.iter().map(|c| (c.id, free && (!c.row || chosen(|r| (b.on)(c.id, r)).unwrap_or(false)))).collect())
}

/// Does `job` and reads everything again, on a thread.
fn work(h: HWND, job: Option<(usize, String, String)>) {
    if BUSY.replace(true) { return; }
    picked();
    let (load, act, h) = board(|b| (b.load, b.act, h as usize));
    std::thread::spawn(move || {
        let post = |msg, p: isize| unsafe { PostMessageW(h as HWND, msg, 0, p) };
        if let Some((id, key, answer)) = job && let Err(e) = act(id, &key, &answer) { post(WM_FAILED, Box::into_raw(Box::new(e)) as isize); }
        post(WM_ROWS, Box::into_raw(Box::new(load())) as isize);
    });
}

fn failed(h: HWND, e: &Fail) {
    let restart = t!("Для этого нужны права администратора. Перезапустить окно с ними?", "This needs administrator rights. Reopen this window with them?", ar: "يتطلب هذا حقوق المسؤول. هل تريد إعادة فتح النافذة بها؟", ja: "管理者権限が必要です。管理者としてこのウィンドウを開き直しますか?", pt: "Isto exige direitos de administrador. Reabrir esta janela com eles?", zh: "此操作需要管理员权限。是否以管理员身份重新打开此窗口？", es: "Esto requiere derechos de administrador. ¿Volver a abrir la ventana con ellos?", de: "Dafür sind Administratorrechte nötig. Fenster damit neu öffnen?", fr: "Cela demande des droits d’administrateur. Rouvrir cette fenêtre avec ces droits ?", tr: "Bunun için yönetici hakları gerekir. Pencere bu haklarla yeniden açılsın mı?", tw: "此動作需要系統管理員權限。要以系統管理員身分重新開啟此視窗嗎？", ko: "관리자 권한이 필요합니다. 관리자 권한으로 창을 다시 열까요?", uk: "Для цього потрібні права адміністратора. Відкрити вікно з ними?", pl: "To wymaga uprawnień administratora. Otworzyć okno ponownie z nimi?");
    if !e.denied || winrust_common::proc::elevated() { return info(h, &e.text); }
    if msg_box(h, restart, MB_YESNO | MB_ICONINFORMATION) == IDYES { elevate(h, &board(|b| format!("{} {}", b.tool, b.arg))); }
}

fn command(h: HWND, id: usize) {
    if !allowed().contains(&(id, true)) { return; }
    // the question pumps messages: nothing stays borrowed meanwhile
    let (ask, about_row) = board(|b| (b.ask, b.commands.iter().any(|c| c.id == id && c.row)));
    let row = if about_row { chosen(Row::clone) } else { None };
    let Some(answer) = ask(h, id, row.as_ref()) else { return };
    work(h, Some((id, row.map(|r| r.key).unwrap_or_default(), answer)));
}

fn context(h: HWND, lp: LPARAM) {
    let ids: Vec<usize> = allowed().into_iter().filter(|x| x.1).map(|x| COMMAND + x.0).chain([0, REFRESH]).collect();
    let id = popup(h, &ids, menu_point(ctl_h(0), lp));
    if id != 0 { send(h, WM_COMMAND, id, 0); }
}

fn refresh_label() -> &'static str { t!("Обновить", "Refresh", ar: "تحديث", ja: "最新の情報に更新", pt: "Atualizar", zh: "刷新", es: "Actualizar", de: "Aktualisieren", fr: "Actualiser", tr: "Yenile", tw: "重新整理", ko: "새로 고침", uk: "Оновити", pl: "Odśwież") }

fn create(h: HWND) {
    let list = board(|b| list(h, LIST, &b.cols));
    let about = ctl(h, "EDIT", "", WS_VSCROLL | (ES_MULTILINE | ES_READONLY) as u32, WS_EX_CLIENTEDGE, ABOUT);
    let search = ctl(h, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE, SEARCH);
    send(search, EM_SETCUEBANNER, 1, w(t!("Поиск", "Search", ar: "بحث", ja: "検索", pt: "Pesquisar", zh: "搜索", es: "Buscar", de: "Suchen", fr: "Rechercher", tr: "Ara", tw: "搜尋", ko: "검색", uk: "Пошук", pl: "Szukaj")).as_ptr() as isize);
    CTL.set([list as isize, about as isize, search as isize, 0]);
    board(|b| { places::create(h, &b.places); places::turn(&b.places, &b.cols) });
    let sort = board(|b| b.sort);
    DATA.with_borrow_mut(|d| d.sort = (sort, false));
    sort_mark(list, sort, true);
    let mut items: Vec<(usize, &str)> = vec![];
    board(|b| {
        for c in &b.commands {
            kit::button(h, Kind::Flat, &format!("{}\t{}", c.glyph, c.label), (COMMAND + c.id) as i32, ui_font());
            items.push((COMMAND + c.id, c.label));
        }
    });
    kit::button(h, Kind::Flat, &format!("\u{E72C}\t{}", refresh_label()), REFRESH as i32, ui_font());
    items.push((REFRESH, refresh_label()));
    menu(h, &[("", &items)]);
    hide_menu(h); // its labels are for the right-click menu
}

fn arrange(h: HWND) {
    let (cx, cy) = client(h);
    let (gap, bar, low) = (px(8), px(BAR), (cy / 4).max(px(110)));
    let s = kit::scale(h);
    let mut x = gap;
    let mut put = |id: usize, label: &str| {
        let wide = kit::measure(ui_font(), label, px(400)).0 + px(50);
        unsafe { kit::place_button(GetDlgItem(h, id as i32), s, x, (bar - px(32)) / 2, wide, px(32)) };
        x += wide + px(4);
    };
    board(|b| for c in &b.commands { put(COMMAND + c.id, c.label); });
    put(REFRESH, refresh_label());
    let left = (cx - gap - px(280)).max(x + gap);
    place(ctl_h(2), left, (bar - px(32)) / 2, cx - gap - left, px(32));
    let side = if ctl_h(3).is_null() { 0 } else { px(places::WIDE) };
    place(ctl_h(3), gap, bar, side - gap, cy - bar - gap);
    place(ctl_h(0), side, bar, cx - side, cy - bar - low);
    place(ctl_h(1), side + gap, cy - low + gap, cx - side - 2 * gap, low - 2 * gap);
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => create(h),
        WM_SIZE => arrange(h),
        WM_GETMINMAXINFO => unsafe { (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: px(760), y: px(420) } },
        WM_NOTIFY => {
            let (id, code) = notification(lp);
            if places::chosen(id, code, lp) { board(|b| places::turn(&b.places, &b.cols)); }
            if id != LIST { return 0; }
            match code {
                LVN_ITEMCHANGED if unsafe { (*(lp as *const NMLISTVIEW)).uNewState } & LVIS_SELECTED != 0 => picked(),
                LVN_COLUMNCLICK => {
                    let col = unsafe { (*(lp as *const NMLISTVIEW)).iSubItem } as usize;
                    let sort = DATA.with_borrow_mut(|d| {
                        d.sort = (col, d.sort.0 == col && !d.sort.1);
                        d.sort
                    });
                    sort_mark(ctl_h(0), sort.0, !sort.1);
                    show();
                }
                NM_DBLCLK | NM_RETURN => command(h, board(|b| b.open)),
                _ => {}
            }
        }
        WM_CONTEXTMENU if wp as HWND == ctl_h(0) => context(h, lp),
        WM_COMMAND => match (wp & 0xffff, (wp >> 16) as u32) {
            (SEARCH, EN_CHANGE) => show(),
            (FIND, 0) => _ = unsafe { SetFocus(ctl_h(2)) },
            (REFRESH, 0) => work(h, None),
            (id, 0) if id > COMMAND => command(h, id - COMMAND),
            _ => {}
        },
        WM_FAILED => failed(h, &*unsafe { Box::from_raw(lp as *mut Fail) }),
        WM_ROWS => {
            BUSY.set(false);
            match *unsafe { Box::from_raw(lp as *mut Result<Vec<Row>, Fail>) } {
                Ok(rows) => {
                    // the text of the chosen row is looked up by its key, before the old rows go
                    let key = chosen(|r| r.key.clone());
                    DATA.with_borrow_mut(|d| d.rows = rows);
                    show();
                    if let Some(i) = key.and_then(|k| DATA.with_borrow(|d| d.shown.iter().position(|&i| d.rows[i].key == k))) { select(ctl_h(0), i); }
                }
                Err(e) => failed(h, &e),
            }
            if unsafe { IsWindow(h) } != 0 { picked(); }
        }
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

pub fn run(b: Board) {
    let class = format!("wintools-{}", b.tool);
    let (title, watch) = (b.title, b.watch);
    BOARD.with(|c| _ = c.set(b));
    let h = window(&class, title, 1040, 680, proc, MAIN, 0);
    work(h, None);
    if let Some(changed) = watch {
        let h = h as usize;
        std::thread::spawn(move || while changed() && unsafe { PostMessageW(h as HWND, WM_COMMAND, REFRESH, 0) } != 0 {});
    }
    keep_focus(h);
    crate::gui::run(h, &[(false, VK_F5, REFRESH), (true, b'F' as u16, FIND)]);
}

/// A question with one choice per line; the current one is told in `text`. The index of the answer.
pub fn choose(h: HWND, heading: &str, text: &str, choices: &[&str]) -> Option<usize> {
    let page = ask::Page {
        heading: heading.into(), text: text.into(), links: choices.iter().enumerate().map(|(i, c)| (100 + i as i32, c.to_string())).collect(),
        buttons: vec![(IDCANCEL, ask::button_text(IDCANCEL))], default: 100, cancel: Some(IDCANCEL), ..ask::Page::default()
    };
    let (id, _) = ask::show(ask::Ask { owner: ask::HWND0(h), title: board(|b| b.title).into(), page, ..ask::Ask::default() })?;
    (id as usize).checked_sub(100).filter(|&i| i < choices.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_found_by_any_text_and_sorted_by_a_column() {
        let r = |name: &str, state: &str, about: &str| Row { key: name.into(), cells: vec![name.into(), state.into()], about: about.into(), ..Row::default() };
        let rows = [r("beta", "2", "prints"), r("Alpha", "3", ""), r("gamma", "1", "")];
        assert_eq!(order(&rows, 0, "", (0, false)), [1, 0, 2], "the case of letters does not matter");
        assert_eq!(order(&rows, 0, "", (1, false)), [2, 0, 1]);
        assert_eq!(order(&rows, 0, "", (0, true)), [2, 0, 1]);
        assert_eq!(order(&rows, 0, "PRINT", (0, false)), [0]);
        assert_eq!(order(&rows, 0, "", (usize::MAX, false)), [0, 1, 2], "as they came");
        assert!(order(&rows, 1, "", (0, false)).is_empty(), "another place");
    }
}
