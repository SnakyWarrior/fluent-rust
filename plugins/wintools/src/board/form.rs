//! A small modal window with named fields.
use crate::{gui::*, theme::{self, ui_font}};
use std::cell::Cell;
use std::ptr::null_mut;
use winrust_common::{ask::button_text, kit::{self, Kind}, t};

pub enum Field<'a> {
    Line(&'a str, String),
    /// Several lines; the answer has them apart by '\n'.
    Lines(&'a str, String),
    /// A program or file, with a button to look for it.
    File(&'a str, String),
    /// One of these; the answer is its index.
    Pick(&'a str, &'a [&'a str], usize),
}

thread_local!(static END: Cell<i32> = const { Cell::new(0) }); // IDOK or IDCANCEL once pressed
const FIRST: usize = 200;
const BROWSE: usize = 300;

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match (msg, wp & 0xffff) {
        (WM_COMMAND, id) if id == IDOK as usize || id == IDCANCEL as usize => END.set(id as i32),
        (WM_COMMAND, id) if id >= BROWSE => {
            if let Some(f) = open_file(h, "*.*|*.*|") { set_text(unsafe { GetDlgItem(h, (id - BROWSE + FIRST) as i32) }, &f.to_string_lossy()); }
        }
        (WM_CLOSE, _) => END.set(IDCANCEL),
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

/// Asks for `fields`; `check` says what is wrong with the answers, then the form stays. None: cancelled.
pub fn form(owner: HWND, title: &str, fields: &[Field], check: impl Fn(&[String]) -> Result<(), String>) -> Option<Vec<String>> {
    let h = window("wintools-form", title, 520, 200, proc, WS_POPUP | WS_CAPTION | WS_SYSMENU, WS_EX_DLGMODALFRAME);
    let (pad, wide) = (px(20), client(h).0 - px(40));
    let s = kit::scale(h);
    let mut y = px(16);
    let mut made = vec![];
    for (i, f) in fields.iter().enumerate() {
        let (label, id) = (match f { Field::Line(l, _) | Field::Lines(l, _) | Field::File(l, _) | Field::Pick(l, ..) => *l }, FIRST + i);
        place(ctl(h, "STATIC", label, 0, 0, 0), pad, y, wide, px(18));
        y += px(22);
        let (c, high) = match f {
            Field::Line(_, v) | Field::File(_, v) => (ctl(h, "EDIT", v, WS_TABSTOP | ES_AUTOHSCROLL as u32, 0, id), px(32)),
            Field::Lines(_, v) => (ctl(h, "EDIT", &v.replace('\n', "\r\n"), WS_TABSTOP | WS_VSCROLL | (ES_MULTILINE | ES_AUTOHSCROLL | ES_AUTOVSCROLL | ES_WANTRETURN) as u32, WS_EX_CLIENTEDGE, id), px(220)),
            Field::Pick(_, all, at) => {
                let c = ctl(h, "COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, 0, id);
                for a in *all { send(c, CB_ADDSTRING, 0, w(a).as_ptr() as isize); }
                send(c, CB_SETCURSEL, *at, 0);
                (c, px(32))
            }
        };
        if !matches!(f, Field::Pick(..)) { send(c, EM_SETLIMITTEXT, 0, 0); }
        let browse = if matches!(f, Field::File(..)) { px(108) } else { 0 };
        place(c, pad, y, wide - browse, if matches!(f, Field::Pick(..)) { px(300) } else { high });
        if browse > 0 {
            let b = kit::button(h, Kind::Plain, t!("Обзор…", "Browse…", ar: "استعراض…", ja: "参照…", pt: "Procurar…", zh: "浏览…", es: "Examinar…", de: "Durchsuchen…", fr: "Parcourir…", tr: "Gözat…", tw: "瀏覽…", ko: "찾아보기…", uk: "Огляд…", pl: "Przeglądaj…"), (BROWSE + i) as i32, ui_font());
            kit::place_button(b, s, pad + wide - px(100), y, px(100), px(32));
        }
        made.push(c);
        y += high + px(14);
    }
    for (i, (id, kind)) in [(IDOK, Kind::Accent), (IDCANCEL, Kind::Plain)].into_iter().enumerate() {
        kit::place_button(kit::button(h, kind, &button_text(id), id, ui_font()), s, pad + wide - px(208) + i as i32 * px(108), y + px(4), px(100), px(32));
    }
    theme::attach(h);
    kit::frame(h);
    END.set(0);
    let answers = |i: usize, c: HWND| match &fields[i] {
        Field::Pick(..) => send(c, CB_GETCURSEL, 0, 0).to_string(),
        _ => text(c).replace("\r\n", "\n"),
    };
    unsafe {
        let (mut win, mut own) = (RECT::default(), RECT::default());
        GetWindowRect(h, &mut win);
        GetWindowRect(owner, &mut own);
        let high = win.bottom - win.top - client(h).1 + y + px(52);
        let (x, y) = ((own.left + own.right - win.right + win.left) / 2, (own.top + own.bottom - high) / 2);
        SetWindowPos(h, null_mut(), x, y.max(0), win.right - win.left, high, SWP_NOZORDER);
        EnableWindow(owner, 0);
        crate::anim::open(h);
        ShowWindow(h, SW_SHOW);
        SetFocus(made[0]);
        let mut m: MSG = std::mem::zeroed();
        let done = loop {
            if !winrust_common::msg::next(&mut m) {
                PostQuitMessage(0); // the main window was closed meanwhile: its own loop has to end too
                break None;
            }
            if IsDialogMessageW(h, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            match END.replace(0) {
                0 => {}
                IDOK => {
                    let v: Vec<String> = made.iter().enumerate().map(|(i, &c)| answers(i, c)).collect();
                    match check(&v) {
                        Ok(()) => break Some(v),
                        Err(e) => info(h, &e),
                    }
                }
                _ => break None,
            }
        };
        EnableWindow(owner, 1);
        DestroyWindow(h);
        SetForegroundWindow(owner);
        done
    }
}
