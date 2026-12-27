//! The pages of the window: which controls stand where, and what they say. Real controls all through (`winrust_common::kit`), so Tab,
//! copying a value and screen readers work.
use super::{apply::Changes, facts::{self, Facts, What}, link::Link, size, texts, *};
use winrust_common::{ask, kit::{self, Fonts, Kind, dip}, style::{self, mix, pal, winui}};
use windows_sys::Win32::{Graphics::Gdi::*, UI::Input::KeyboardAndMouse::*};

pub(super) const W: i32 = 500;
const PAD: i32 = 16;
const ROW: i32 = 30;
const VALUE: i32 = 156; // where the values start
const STRIP: i32 = 64;
const SS_CENTERIMAGE: u32 = 0x200;
const SS_ENDELLIPSIS: u32 = 0x4000;
pub(super) const ID_TABS: i32 = 200;
pub(super) const ID_NAME: i32 = 210;
pub(super) const ID_READ: i32 = 211;
pub(super) const ID_HIDE: i32 = 212;
pub(super) const ID_FREE: i32 = 213;
pub(super) const ID_CHANGE: i32 = 214;
pub(super) const ID_MORE: i32 = 215;
pub(super) const ID_APPLY: i32 = 216;
pub(super) const ID_LINK: i32 = 220;

pub(super) struct Win {
    pub(super) paths: Vec<PathBuf>,
    pub(super) facts: Facts,
    pub(super) fonts: Fonts,
    pub(super) s: f32,
    pub(super) page: usize,
    pub(super) pages: Vec<Vec<HWND>>,
    pub(super) tabs: Vec<HWND>,
    pub(super) cards: Vec<Vec<RECT>>, // of each page
    pub(super) values: Vec<(&'static str, HWND)>,
    pub(super) list: HWND,
    pub(super) icon: windows_sys::Win32::UI::WindowsAndMessaging::HICON,
    pub(super) count: Option<size::Count>,
    pub(super) shown: size::Totals,
    pub(super) strip: i32,
    pub(super) closed: bool,
}

fn text_of(h: HWND) -> String { kit::value(h) }

/// A value that can be selected and copied, on one line.
fn value(h: HWND, text: &str, font: HFONT) -> HWND {
    kit::child(h, "EDIT", text, (ES_READONLY | ES_AUTOHSCROLL) as u32, -1, font)
}

impl Win {
    fn p(&self, v: i32) -> i32 { dip(self.s, v) }

    /// The first page: icon and name, the cards, attributes.
    fn general(&mut self, h: HWND, top: i32) -> i32 {
        let (p, body) = (|v: i32| dip(self.s, v), self.fonts.body);
        let (mut made, mut cards, right) = (vec![], vec![], p(W - PAD));
        let mut y = top + p(12);
        if matches!(self.facts.what, What::Many) {
            let l = kit::label(h, &texts::counted(self.paths.iter().filter(|p| !p.is_dir()).count() as u64, self.paths.iter().filter(|p| p.is_dir()).count() as u64), self.fonts.strong);
            kit::place(l, p(PAD + 60), y + p(14), right - p(PAD + 60), p(20));
            made.push(l);
        } else {
            let e = kit::edit(h, &self.facts.name, 0, ID_NAME, body);
            unsafe { SendMessageW(e, EM_SETLIMITTEXT, if self.facts.what == What::Drive { 32 } else { 255 }, 0) };
            kit::place(e, p(PAD + 60), y + p(8), right - p(PAD + 60), p(32));
            made.push(e);
        }
        y += p(60);
        for card in &self.facts.cards {
            let from = y;
            y += p(5);
            for (name, text) in card {
                let l = kit::child(h, "STATIC", name, SS_CENTERIMAGE | SS_ENDELLIPSIS, -1, body);
                kit::place(l, p(PAD + 14), y, p(VALUE - PAD - 18), p(ROW));
                let v = value(h, text, body);
                let changes = *name == texts::opens_with_label();
                kit::place(v, p(VALUE), y + p(5), right - p(VALUE + 10) - if changes { p(104) } else { 0 }, p(ROW - 6));
                if changes {
                    let b = kit::button(h, Kind::Plain, texts::change(), ID_CHANGE, body);
                    kit::place_button(b, self.s, right - p(108), y + p(1), p(98), p(28));
                    made.push(b);
                }
                self.values.push((*name, v));
                made.extend([l, v]);
                y += p(ROW);
            }
            y += p(if self.facts.used.is_some() && cards.len() == 1 { 25 } else { 5 }); // the bar of a drive
            cards.push(RECT { left: p(PAD), top: from, right, bottom: y });
            y += p(8);
        }
        if self.facts.what != What::Drive {
            let from = y;
            y += p(5);
            // the read-only mark of a folder means nothing to Windows but "look for desktop.ini": it is not offered
            let marks = [(self.facts.what != What::Folder).then_some((ID_READ, texts::read_only(), self.facts.flags[0])), Some((ID_HIDE, texts::hidden(), self.facts.flags[1]))];
            for (i, (id, text, on)) in marks.into_iter().flatten().enumerate() {
                let c = kit::button(h, Kind::Check, text, id, body);
                match on { Some(on) => kit::set_checked(c, on), None => { unsafe { SendMessageW(c, BM_SETCHECK, 2, 0) }; } }
                kit::place_button(c, self.s, p(PAD + 14) + i as i32 * p(210), y, p(200), p(ROW));
                made.push(c);
            }
            y += p(ROW);
            if self.facts.blocked {
                let c = kit::button(h, Kind::Check, texts::unblock(), ID_FREE, body);
                kit::place_button(c, self.s, p(PAD + 14), y, right - p(PAD + 24), p(ROW));
                made.push(c);
                y += p(ROW);
            }
            y += p(5);
            cards.push(RECT { left: p(PAD), top: from, right, bottom: y });
            y += p(8);
        }
        self.pages.push(made);
        self.cards.push(cards);
        y
    }

    fn shortcut(&mut self, h: HWND, top: i32) -> i32 {
        let Some(link) = self.facts.link.clone() else { return top };
        let p = |v: i32| dip(self.s, v);
        let (from, mut y, mut made) = (top + p(12), top + p(22), vec![]);
        for (i, (name, text)) in [(texts::target(), link.target), (texts::start_in(), link.dir), (texts::comment(), link.comment)].into_iter().enumerate() {
            let l = kit::label(h, name, self.fonts.body);
            kit::place(l, p(PAD + 14), y, p(W - 2 * PAD - 28), p(20));
            let e = kit::edit(h, &text, 0, ID_LINK + i as i32, self.fonts.body);
            unsafe { SendMessageW(e, EM_SETLIMITTEXT, 32767, 0) };
            kit::place(e, p(PAD + 14), y + p(24), p(W - 2 * PAD - 28), p(32));
            made.extend([l, e]);
            y += p(68);
        }
        self.pages.push(made);
        self.cards.push(vec![RECT { left: p(PAD), top: from, right: p(W - PAD), bottom: y }]);
        y + p(8)
    }

    /// Windows' list of what it knows; read when the page is first shown, a video or a document can take a moment.
    fn details(&mut self, h: HWND, top: i32, bottom: i32) {
        let p = |v: i32| dip(self.s, v);
        let list = kit::child(h, "SysListView32", texts::details(), WS_TABSTOP | LVS_REPORT | LVS_NOCOLUMNHEADER | LVS_SINGLESEL, -1, self.fonts.body);
        let r = RECT { left: p(PAD), top: top + p(12), right: p(W - PAD), bottom: bottom - p(8) };
        kit::place(list, r.left + p(8), r.top + p(6), r.right - r.left - p(12), r.bottom - r.top - p(12));
        let card = kit::grounds().1;
        unsafe {
            SetWindowTheme(list, w(if style::style().light() { "Explorer" } else { "DarkMode_Explorer" }).as_ptr(), ptr::null());
            SendMessageW(list, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER | LVS_EX_LABELTIP) as isize);
            kit::dress_list(list, card);
            for (i, wide) in [170, W - 2 * PAD - 12 - 170 - 22].into_iter().enumerate() {
                let c = LVCOLUMNW { mask: LVCF_WIDTH, cx: p(wide), ..Default::default() };
                SendMessageW(list, LVM_INSERTCOLUMNW, i, &c as *const _ as isize);
            }
        }
        self.list = list;
        self.pages.push(vec![list]);
        self.cards.push(vec![r]);
    }

    fn fill_details(&mut self) {
        if self.list.is_null() || unsafe { SendMessageW(self.list, LVM_GETITEMCOUNT, 0, 0) } > 0 { return; }
        for (i, (name, text)) in facts::details(&self.paths[0]).into_iter().enumerate() {
            for (col, s) in [name, text].into_iter().enumerate() {
                let mut s = w(&s);
                let it = LVITEMW { mask: LVIF_TEXT, iItem: i as i32, iSubItem: col as i32, pszText: s.as_mut_ptr(), ..Default::default() };
                unsafe { SendMessageW(self.list, if col == 0 { LVM_INSERTITEMW } else { LVM_SETITEMW }, 0, &it as *const _ as isize) };
            }
        }
    }

    /// Makes the controls and sizes the window for them.
    pub(super) fn build(&mut self, h: HWND) {
        let s = self.s;
        let p = |v: i32| dip(s, v);
        let body = self.fonts.body;
        let mut names = vec![texts::general()];
        if self.facts.link.is_some() { names.push(texts::shortcut()); }
        if matches!(self.facts.what, What::File) { names.push(texts::details()); }
        let mut x = p(PAD - 4);
        for (i, name) in names.iter().enumerate() {
            let t = kit::button(h, Kind::Tab, name, ID_TABS + i as i32, body);
            let wide = kit::measure(body, name, p(400)).0 + p(24);
            kit::place_button(t, self.s, x, p(6), wide, p(36));
            x += wide + p(4);
            self.tabs.push(t);
        }
        let more = kit::button(h, Kind::Flat, texts::security(), ID_MORE, body);
        let wide = kit::measure(body, texts::security(), p(400)).0 + p(24);
        kit::place_button(more, self.s, p(W - PAD) - wide, p(8), wide, p(32));
        let top = p(44);
        let y = self.general(h, top).max(self.shortcut(h, top));
        if matches!(self.facts.what, What::File) { self.details(h, top, y); }
        self.strip = y + p(4);
        for (i, (id, text)) in [(IDOK, ask::button_text(IDOK)), (IDCANCEL, ask::button_text(IDCANCEL)), (ID_APPLY, texts::apply().into())].into_iter().enumerate() {
            let b = kit::button(h, if id == IDOK { Kind::Accent } else { Kind::Plain }, &text, id, body);
            kit::place_button(b, self.s, p(W - PAD - 3 * 108 + 8 + i as i32 * 108), self.strip + p(16), p(100), p(32));
        }
        self.show(self.page.min(self.pages.len() - 1));
        let high = self.strip + p(STRIP);
        unsafe {
            let mut r = RECT { left: 0, top: 0, right: p(W), bottom: high };
            windows_sys::Win32::UI::HiDpi::AdjustWindowRectExForDpi(&mut r, GetWindowLongW(h, GWL_STYLE) as u32, 0, 0, (self.s * 96.0).round() as u32);
            SetWindowPos(h, ptr::null_mut(), 0, 0, r.right - r.left, r.bottom - r.top, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        self.tell();
        self.touched(h);
    }

    pub(super) fn show(&mut self, page: usize) {
        self.page = page;
        for (i, made) in self.pages.iter().enumerate() {
            for &c in made { unsafe { ShowWindow(c, if i == page { SW_SHOW } else { SW_HIDE }) }; }
        }
        for (i, &t) in self.tabs.iter().enumerate() { kit::set_current(t, i == page); }
        if self.pages[page].first() == Some(&self.list) { self.fill_details(); }
    }

    /// Sizes and counts, as far as they are known.
    pub(super) fn tell(&mut self) {
        let t = self.shown;
        for &(name, c) in &self.values {
            let text = if name == texts::size_label() { facts::size_line(t.bytes) } else if name == texts::on_disk() { facts::size_line(t.on_disk) } else if name == texts::contains() { texts::counted(t.files, t.folders) } else { continue };
            unsafe { SetWindowTextW(c, w(&text).as_ptr()) };
        }
    }

    /// What differs from the facts the window opened with.
    pub(super) fn changes(&self, h: HWND) -> Changes {
        let get = |id| unsafe { GetDlgItem(h, id) };
        let mut c = Changes::default();
        let name = get(ID_NAME);
        if !name.is_null() { c.name = Some(text_of(name)).filter(|n| *n != self.facts.name); }
        for (i, id) in [ID_READ, ID_HIDE].into_iter().enumerate() {
            let b = get(id);
            if b.is_null() { continue; }
            let now = unsafe { SendMessageW(b, BM_GETCHECK, 0, 0) };
            c.flags[i] = (now != 2).then_some(now == 1).filter(|on| Some(*on) != self.facts.flags[i]);
        }
        c.unblock = !get(ID_FREE).is_null() && kit::checked(get(ID_FREE));
        if let Some(old) = &self.facts.link {
            let now = Link { target: text_of(get(ID_LINK)), dir: text_of(get(ID_LINK + 1)), comment: text_of(get(ID_LINK + 2)) };
            c.link = (now != *old).then_some(now);
        }
        c
    }

    pub(super) fn touched(&self, h: HWND) {
        let any = !self.changes(h).none();
        unsafe {
            let b = GetDlgItem(h, ID_APPLY);
            if (IsWindowEnabled(b) != 0) != any { EnableWindow(b, any as i32); }
        }
    }

    pub(super) fn paint(&self, dc: HDC, r: RECT) {
        let (bg, card) = kit::grounds();
        kit::fill(dc, r, bg);
        for &c in &self.cards[self.page] {
            unsafe { winui::framed(dc, c, card, mix(bg, pal().text, 0.08), dip(self.s, 8)) };
        }
        kit::fill(dc, RECT { top: self.strip, bottom: self.strip + 1, ..r }, kit::divider());
        if self.page != 0 { return; }
        let side = self.p(40);
        unsafe { DrawIconEx(dc, self.p(PAD + 6), self.p(44 + 16), self.icon, side, side, 0, ptr::null_mut(), DI_NORMAL) };
        if let (Some((used, all)), Some(c)) = (self.facts.used, self.cards[0].get(1)) {
            // Windows turns the bar of a nearly full drive red
            let color = if used as f64 / all as f64 > 0.9 { style::BAD } else { pal().accent };
            let b = RECT { left: c.left + self.p(14), right: c.right - self.p(14), top: c.bottom - self.p(18), bottom: c.bottom - self.p(12) };
            unsafe {
                winui::round(dc, b, mix(card, pal().text, 0.14), self.p(6));
                let to = b.left + ((b.right - b.left) as f64 * used as f64 / all as f64) as i32;
                winui::round(dc, RECT { right: to.max(b.left + self.p(6)), ..b }, color, self.p(6));
            }
        }
    }
}
