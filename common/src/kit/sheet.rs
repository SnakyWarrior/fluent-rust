//! The one design of our small windows: tabs, cards of facts, marks, lists and a row of buttons. A window says what is on its pages
//! (`Item`s) and this places it, so all of them look and behave alike and only their content differs.
use super::{Fonts, Kind, button, child, dip, dress_list, grounds, label, measure, place, place_button, set_checked, wide};
use crate::style;
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::HFONT, UI::{Controls::*, WindowsAndMessaging::*}};

/// Where a page begins: under the title, and under the tabs if there are any.
pub fn top(tabs: bool) -> i32 { super::caption::HIGH + if tabs { 52 } else { 8 } }

/// Space around the cards.
pub const PAD: i32 = 16;
const ROW: i32 = 30;
const VALUE: i32 = 156; // where the values start
const SS_CENTERIMAGE: u32 = 0x200;
const SS_ENDELLIPSIS: u32 = 0x4000;

/// One line of a card: a caption, a value that can be copied, and a button at its end.
pub struct Row { pub caption: &'static str, pub value: String, pub action: Option<(i32, &'static str)> }

pub fn row(caption: &'static str, value: impl Into<String>) -> Row { Row { caption, value: value.into(), action: None } }

impl Row {
    pub fn with(self, id: i32, text: &'static str) -> Self { Self { action: Some((id, text)), ..self } }
}

pub enum Item {
    Card(Vec<Row>),
    /// A card with room for a bar under its rows.
    Bar(Vec<Row>),
    /// Marks to set, two on a line: id, text, set (None: differs between the items).
    Marks(Vec<(i32, String, Option<bool>)>),
    /// A list that takes what is left of the page; the widths of its columns, the last one takes the rest.
    List(Vec<i32>),
    /// Text over the whole width, without a card.
    Note(String),
    Buttons(Vec<(i32, &'static str)>),
}

/// What was made for a page.
#[derive(Default)]
pub struct Page { pub controls: Vec<HWND>, pub cards: Vec<RECT>, pub bar: Option<RECT>, pub values: Vec<(&'static str, HWND)>, pub list: Option<HWND>, pub bottom: i32 }

/// Where a page is made: the window, its scale, its width and the fonts.
#[derive(Clone, Copy)]
pub struct Place<'a> { pub window: HWND, pub scale: f32, pub wide: i32, pub fonts: &'a Fonts }

/// Makes the items from `top` on. `bottom`: where the page ends, for a list.
pub fn page(at: Place, top: i32, bottom: i32, items: Vec<Item>) -> Page {
    let (h, body, right) = (at.window, at.fonts.body, dip(at.scale, at.wide - PAD));
    let p = |v: i32| dip(at.scale, v);
    let mut made = Page::default();
    let mut y = top;
    // what stands under a list keeps its place at the end of the page
    let after: i32 = items.iter().rev().take_while(|i| !matches!(i, Item::List(_))).map(|i| if matches!(i, Item::Buttons(_)) { 40 } else { 0 }).sum();
    for item in items {
        let from = y;
        match item {
            Item::Card(rows) => {
                y = lines(at, y + p(5), rows, &mut made) + p(5);
                made.cards.push(RECT { left: p(PAD), top: from, right, bottom: y });
                y += p(8);
            }
            Item::Bar(rows) => {
                y = lines(at, y + p(5), rows, &mut made) + p(25);
                made.cards.push(RECT { left: p(PAD), top: from, right, bottom: y });
                made.bar = Some(RECT { left: p(PAD + 14), top: y - p(18), right: right - p(14), bottom: y - p(12) });
                y += p(8);
            }
            Item::Marks(marks) => {
                y += p(5);
                let half = (at.wide - 2 * PAD - 24) / 2;
                let mut x = 0;
                for (id, text, on) in marks {
                    let long = measure(body, &text, p(2000)).0 + p(34) > p(half);
                    if x == 1 && long { (x, y) = (0, y + p(ROW)); }
                    let c = button(h, Kind::Check, &text, id, body);
                    match on { Some(on) => set_checked(c, on), None => { unsafe { SendMessageW(c, BM_SETCHECK, 2, 0) }; } }
                    place_button(c, at.scale, p(PAD + 14) + x * p(half), y, p(if long { 2 * half } else { half }), p(ROW));
                    made.controls.push(c);
                    if long || x == 1 { (x, y) = (0, y + p(ROW)); } else { x = 1; }
                }
                y += p(x * ROW + 5);
                made.cards.push(RECT { left: p(PAD), top: from, right, bottom: y });
                y += p(8);
            }
            Item::List(columns) => {
                let r = RECT { left: p(PAD), top: y, right, bottom: (bottom - p(8 + after)).max(y + p(80)) };
                let list = list(at, r, &columns);
                made.controls.push(list);
                made.list = Some(list);
                made.cards.push(r);
                y = r.bottom + p(8);
            }
            Item::Note(text) => {
                let wide = right - p(PAD + 4);
                let l = label(h, &text, body);
                let high = measure(body, &text, wide).1;
                place(l, p(PAD + 4), y + p(4), wide, high + p(2));
                made.controls.push(l);
                y += high + p(14);
            }
            Item::Buttons(buttons) => {
                let mut x = p(PAD);
                for (id, text) in buttons {
                    let b = button(h, Kind::Plain, text, id, body);
                    let wide = (measure(body, text, p(400)).0 + p(28)).max(p(100));
                    place_button(b, at.scale, x, y, wide, p(32));
                    made.controls.push(b);
                    x += wide + p(8);
                }
                y += p(40);
            }
        }
    }
    made.bottom = y;
    made
}

fn lines(at: Place, mut y: i32, rows: Vec<Row>, made: &mut Page) -> i32 {
    let p = |v: i32| dip(at.scale, v);
    let (h, body, right) = (at.window, at.fonts.body, p(at.wide - PAD));
    for r in rows {
        let l = super::printed(child(h, "STATIC", r.caption, SS_CENTERIMAGE | SS_ENDELLIPSIS, -1, body));
        place(l, p(PAD + 14), y, p(VALUE - PAD - 18), p(ROW));
        let v = super::printed(child(h, "EDIT", &r.value, (ES_READONLY | ES_AUTOHSCROLL) as u32, -1, body));
        let mut end = right - p(10);
        if let Some((id, text)) = r.action {
            let wide = (measure(body, text, p(400)).0 + p(28)).max(p(98));
            let b = button(h, Kind::Plain, text, id, body);
            place_button(b, at.scale, end - wide, y + p(1), wide, p(28));
            made.controls.push(b);
            end -= wide + p(6);
        }
        place(v, p(VALUE), y + p(5), end - p(VALUE), p(ROW - 6));
        made.values.push((r.caption, v));
        made.controls.extend([l, v]);
        y += p(ROW);
    }
    y
}

pub(super) fn list(at: Place, r: RECT, columns: &[i32]) -> HWND {
    let p = |v: i32| dip(at.scale, v);
    let list = child(at.window, "SysListView32", "", WS_TABSTOP | LVS_REPORT | LVS_NOCOLUMNHEADER | LVS_SINGLESEL | LVS_SHOWSELALWAYS, -1, at.fonts.body);
    place(list, r.left + p(8), r.top + p(6), r.right - r.left - p(12), r.bottom - r.top - p(12));
    unsafe {
        SetWindowTheme(list, wide(if style::style().light() { "Explorer" } else { "DarkMode_Explorer" }).as_ptr(), std::ptr::null());
        SendMessageW(list, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER | LVS_EX_LABELTIP) as isize);
        dress_list(list, grounds().1);
        let rest = at.wide - 2 * PAD - 12 - 22 - columns.iter().sum::<i32>();
        for (i, wide) in columns.iter().copied().chain([rest]).enumerate() {
            let c = LVCOLUMNW { mask: LVCF_WIDTH, cx: p(wide), ..Default::default() };
            SendMessageW(list, LVM_INSERTCOLUMNW, i, &c as *const _ as isize);
        }
    }
    list
}

/// Fills a list made by `page`, a row per entry with a text per column.
pub fn fill_list(list: HWND, rows: &[Vec<String>]) {
    unsafe { SendMessageW(list, LVM_DELETEALLITEMS, 0, 0) };
    for (i, texts) in rows.iter().enumerate() {
        for (col, s) in texts.iter().enumerate() {
            let mut s = wide(s);
            let it = LVITEMW { mask: LVIF_TEXT, iItem: i as i32, iSubItem: col as i32, pszText: s.as_mut_ptr(), ..Default::default() };
            unsafe { SendMessageW(list, if col == 0 { LVM_INSERTITEMW } else { LVM_SETITEMW }, 0, &it as *const _ as isize) };
        }
    }
}

/// The selected row of a list.
pub fn chosen(list: HWND) -> Option<usize> { usize::try_from(unsafe { SendMessageW(list, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize) }).ok() }

/// The tabs under the title; `first` is the id of the first one.
pub fn tabs(h: HWND, s: f32, font: HFONT, names: &[&str], first: i32) -> Vec<HWND> {
    let mut x = dip(s, PAD - 4);
    names.iter().enumerate().map(|(i, name)| {
        let t = button(h, Kind::Tab, name, first + i as i32, font);
        let wide = measure(font, name, dip(s, 400)).0 + dip(s, 24);
        place_button(t, s, x, dip(s, super::caption::HIGH + 4), wide, dip(s, 36));
        x += wide + dip(s, 4);
        t
    }).collect()
}

/// The buttons at the right end of the strip under the pages, the first one in the accent; `y`: the top of the strip.
pub fn strip(at: Place, y: i32, buttons: &[(i32, String)]) {
    let p = |v: i32| dip(at.scale, v);
    for (i, (id, text)) in buttons.iter().enumerate() {
        let b = button(at.window, if i == 0 { Kind::Accent } else { Kind::Plain }, text, *id, at.fonts.body);
        place_button(b, at.scale, p(at.wide - PAD - buttons.len() as i32 * 108 + 8 + i as i32 * 108), y + p(16), p(100), p(32));
    }
}
