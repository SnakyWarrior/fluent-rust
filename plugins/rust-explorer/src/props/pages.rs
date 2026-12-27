//! The pages of the window: which controls stand where, and what they say. Real controls all through (`winrust_common::kit`), so Sheet,
//! copying a value and screen readers work. The design is that of all our small windows, `winrust_common::kit::sheet`.
use super::{apply::Changes, facts::{self, Facts, What}, link::Link, size, texts, *};
use winrust_common::{ask, kit::{self, Fonts, dip, sheet::{self, Item, PAD, row}}, style::{self, mix, pal, winui}};
use windows_sys::Win32::{Graphics::Gdi::*, UI::Input::KeyboardAndMouse::*};

pub(super) const W: i32 = 540;
const STRIP: i32 = 64;
pub(super) const ID_TABS: i32 = 200;
pub(super) const ID_NAME: i32 = 210;
pub(super) const ID_READ: i32 = 211;
pub(super) const ID_HIDE: i32 = 212;
pub(super) const ID_FREE: i32 = 213;
pub(super) const ID_CHANGE: i32 = 214;
pub(super) const ID_MORE: i32 = 215;
pub(super) const ID_APPLY: i32 = 216;
pub(super) const ID_LINK: i32 = 220;
pub(super) const ID_COMPRESS: i32 = 230;
pub(super) const ID_INDEX: i32 = 231;
pub(super) const ID_CHECK: i32 = 232;
pub(super) const ID_OPTIMIZE: i32 = 233;
pub(super) const ID_CLEAN: i32 = 234;
pub(super) const ID_SHARE: i32 = 235;
pub(super) const ID_UNSHARE: i32 = 236;
pub(super) const ID_VERSION: i32 = 237;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Sheet { General, Shortcut, Details, Tools, Sharing, Security, Versions }

impl Sheet {
    fn name(self) -> &'static str {
        match self { Sheet::General => texts::general(), Sheet::Shortcut => texts::shortcut(), Sheet::Details => texts::details(), Sheet::Tools => texts::tools(), Sheet::Sharing => texts::sharing(), Sheet::Security => texts::security(), Sheet::Versions => texts::versions() }
    }
}

pub(super) struct Win {
    pub(super) paths: Vec<PathBuf>,
    pub(super) facts: Facts,
    pub(super) fonts: Fonts,
    pub(super) s: f32,
    pub(super) page: usize,
    pub(super) pages: Vec<(Sheet, sheet::Page)>,
    pub(super) tabs: Vec<HWND>,
    pub(super) versions: Vec<versions::Version>,
    pub(super) icon: windows_sys::Win32::UI::WindowsAndMessaging::HICON,
    pub(super) count: Option<size::Count>,
    pub(super) shown: size::Totals,
    pub(super) strip: i32,
    pub(super) closed: bool,
}

fn text_of(h: HWND) -> String { kit::value(h) }

impl Win {
    fn p(&self, v: i32) -> i32 { dip(self.s, v) }

    /// The pages these items have.
    fn kinds(&self) -> Vec<Sheet> {
        use {self::Sheet::*, What::{Drive, File, Folder}};
        let what = self.facts.what;
        [(General, true), (Shortcut, self.facts.link.is_some()), (Details, what == File), (Tools, what == Drive), (Sharing, matches!(what, Drive | Folder)), (Security, what != What::Many), (Versions, what != What::Many)]
            .into_iter().filter(|t| t.1).map(|t| t.0).collect()
    }

    /// What is on a page.
    fn items(&self, tab: Sheet) -> Vec<Item> {
        let f = &self.facts;
        match tab {
            Sheet::General => {
                let mut items: Vec<Item> = f.cards.iter().enumerate().map(|(i, card)| {
                    let rows = card.iter().map(|(name, text)| if *name == texts::opens_with_label() { row(name, text.as_str()).with(ID_CHANGE, texts::change()) } else { row(name, text.as_str()) }).collect();
                    if i == 1 && f.used.is_some() { Item::Bar(rows) } else { Item::Card(rows) }
                }).collect();
                if let Some((compressed, searched)) = f.drive_marks {
                    items.push(Item::Marks(compressed.map(|on| (ID_COMPRESS, texts::compress().into(), Some(on))).into_iter().chain([(ID_INDEX, texts::index().into(), Some(searched))]).collect()));
                    return items;
                }
                // the read-only mark of a folder means nothing to Windows but "look for desktop.ini": it is not offered
                let marks = [(f.what != What::Folder).then(|| (ID_READ, texts::read_only().into(), f.flags[0])), Some((ID_HIDE, texts::hidden().into(), f.flags[1])), f.blocked.then(|| (ID_FREE, texts::unblock().into(), Some(false)))];
                items.push(Item::Marks(marks.into_iter().flatten().collect()));
                items
            }
            Sheet::Shortcut => vec![],
            Sheet::Details => vec![Item::List(vec![170])],
            Sheet::Tools => {
                let disk = disk::hardware(&self.paths[0]);
                let tools = Item::Card(vec![row(texts::errors(), texts::errors_text()).with(ID_CHECK, texts::check()), row(texts::speed(), texts::speed_text()).with(ID_OPTIMIZE, texts::optimize()), row(texts::space(), texts::space_text()).with(ID_CLEAN, texts::clean())]);
                if disk.is_empty() { vec![tools] } else { vec![tools, Item::Card(disk.into_iter().map(|(a, b)| row(a, b)).collect())] }
            }
            Sheet::Sharing => {
                let names = share::names(&self.paths[0]);
                if names.is_empty() { return vec![Item::Card(vec![row(texts::network(), texts::not_shared()).with(ID_SHARE, texts::share())]), Item::Note(texts::share_note().into())]; }
                vec![Item::Card(names.iter().enumerate().map(|(i, n)| { let r = row(texts::network(), share::address(n)); if i == 0 { r.with(ID_UNSHARE, texts::stop_sharing()) } else { r } }).collect())]
            }
            Sheet::Security => vec![Item::List(vec![220]), Item::Buttons(vec![(ID_MORE, texts::change_rights())])],
            Sheet::Versions => vec![Item::List(vec![]), Item::Buttons(vec![(ID_VERSION, texts::open())])],
        }
    }

    /// The icon's and the name's line over the first page.
    fn head(&self, h: HWND, top: i32) -> Vec<HWND> {
        let p = |v: i32| dip(self.s, v);
        let (x, wide) = (p(PAD + 60), p(W - 2 * PAD - 60));
        if self.facts.what == What::Many {
            let l = kit::label(h, &texts::counted(self.paths.iter().filter(|p| !p.is_dir()).count() as u64, self.paths.iter().filter(|p| p.is_dir()).count() as u64), self.fonts.strong);
            kit::place(l, x, top + p(14), wide, p(20));
            return vec![l];
        }
        let e = kit::edit(h, &self.facts.name, 0, ID_NAME, self.fonts.body);
        unsafe { SendMessageW(e, EM_SETLIMITTEXT, if self.facts.what == What::Drive { 32 } else { 255 }, 0) };
        // a drive without a name shows what it is called by then
        if self.facts.what == What::Drive { unsafe { SendMessageW(e, EM_SETCUEBANNER, 1, w(&self.facts.cards[0][0].1).as_ptr() as isize) }; }
        kit::place(e, x, top + p(8), wide, p(32));
        vec![e]
    }

    fn shortcut(&self, h: HWND, top: i32) -> sheet::Page {
        let Some(link) = self.facts.link.clone() else { return sheet::Page::default() };
        let p = |v: i32| dip(self.s, v);
        let (from, mut y, mut made) = (top, top + p(10), vec![]);
        for (i, (name, text)) in [(texts::target(), link.target), (texts::start_in(), link.dir), (texts::comment(), link.comment)].into_iter().enumerate() {
            let l = kit::label(h, name, self.fonts.body);
            kit::place(l, p(PAD + 14), y, p(W - 2 * PAD - 28), p(20));
            let e = kit::edit(h, &text, 0, ID_LINK + i as i32, self.fonts.body);
            unsafe { SendMessageW(e, EM_SETLIMITTEXT, 32767, 0) };
            kit::place(e, p(PAD + 14), y + p(24), p(W - 2 * PAD - 28), p(32));
            made.extend([l, e]);
            y += p(68);
        }
        sheet::Page { controls: made, cards: vec![RECT { left: p(PAD), top: from, right: p(W - PAD), bottom: y }], bottom: y + p(8), ..Default::default() }
    }

    /// Fills the list of the page when it is first shown: some of them take a moment to read.
    fn fill(&mut self) {
        let (tab, page) = &self.pages[self.page];
        let Some(list) = page.list.filter(|&l| unsafe { SendMessageW(l, LVM_GETITEMCOUNT, 0, 0) } == 0) else { return };
        let one = &self.paths[0];
        let wait = unsafe { SetCursor(LoadCursorW(ptr::null_mut(), IDC_WAIT)) };
        let rows = match tab {
            Sheet::Details => facts::details(one).into_iter().map(|(a, b)| vec![a, b]).collect(),
            Sheet::Security => access::list(one),
            Sheet::Versions => {
                self.versions = versions::list(one);
                if self.versions.is_empty() { vec![vec![texts::no_versions().into()]] } else { self.versions.iter().map(|v| vec![v.when.clone()]).collect() }
            }
            _ => vec![],
        };
        sheet::fill_list(list, &rows);
        if *tab == Sheet::Versions { unsafe { EnableWindow(GetDlgItem(GetParent(list), ID_VERSION), !self.versions.is_empty() as i32) }; }
        unsafe { SetCursor(wait) };
    }

    /// Opens the chosen version: a folder itself, a file in its folder.
    pub(super) fn open_version(&self) {
        let chosen = self.pages[self.page].1.list.and_then(sheet::chosen).unwrap_or(0);
        let Some(v) = self.versions.get(chosen) else { return };
        let dir = if v.path.is_dir() { Some(v.path.as_path()) } else { v.path.parent() };
        if let (Some(dir), Ok(us)) = (dir, env::current_exe()) { let _ = std::process::Command::new(us).arg(dir).spawn(); }
    }

    /// Makes the controls and sizes the window for them.
    pub(super) fn build(&mut self, h: HWND) {
        let s = self.s;
        let p = |v: i32| dip(s, v);
        let kinds = self.kinds();
        let names: Vec<&str> = kinds.iter().map(|k| k.name()).collect();
        self.tabs = sheet::tabs(h, s, self.fonts.body, &names, ID_TABS);
        let top = p(sheet::top(true));
        let mut end = top + p(260);
        let mut pages = vec![];
        for tab in kinds {
            let at = sheet::Place { window: h, scale: s, wide: W, fonts: &self.fonts };
            let page = match tab {
                Sheet::General => {
                    let head = self.head(h, top);
                    let mut page = sheet::page(at, top + p(60), 0, self.items(tab));
                    page.controls.splice(0..0, head);
                    page
                }
                Sheet::Shortcut => self.shortcut(h, top),
                _ => sheet::page(at, top, end, self.items(tab)),
            };
            end = end.max(page.bottom);
            pages.push((tab, page));
        }
        self.page = self.page.min(pages.len() - 1); // it is painted before `show` runs
        self.pages = pages;
        self.strip = end + p(4);
        sheet::strip(sheet::Place { window: h, scale: s, wide: W, fonts: &self.fonts }, self.strip, &[(IDOK, ask::button_text(IDOK)), (IDCANCEL, ask::button_text(IDCANCEL)), (ID_APPLY, texts::apply().into())]);
        self.show(self.page.min(self.pages.len() - 1));
        let high = self.strip + p(STRIP);
        unsafe {
            SetWindowPos(h, ptr::null_mut(), 0, 0, 400, 400, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW); // large enough to tell its frame
            let edge = kit::caption::around(h);
            SetWindowPos(h, ptr::null_mut(), 0, 0, p(W) + edge.0, high + edge.1, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        self.tell();
        self.touched(h);
    }

    pub(super) fn show(&mut self, page: usize) {
        self.page = page;
        for (i, (_, made)) in self.pages.iter().enumerate() {
            for &c in &made.controls { unsafe { ShowWindow(c, if i == page { SW_SHOW } else { SW_HIDE }) }; }
        }
        for (i, &t) in self.tabs.iter().enumerate() { kit::set_current(t, i == page); }
        self.fill();
    }

    /// Sizes and counts, as far as they are known.
    pub(super) fn tell(&mut self) {
        let t = self.shown;
        for &(name, c) in &self.pages[0].1.values {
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
        if let Some((compressed, searched)) = self.facts.drive_marks {
            for (i, (id, was)) in [(ID_COMPRESS, compressed), (ID_INDEX, Some(searched))].into_iter().enumerate() {
                let b = get(id);
                c.drive[i] = (!b.is_null()).then(|| kit::checked(b)).filter(|on| Some(*on) != was);
            }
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

    pub(super) fn paint(&self, h: HWND, dc: HDC, r: RECT) {
        let (bg, card) = kit::grounds();
        kit::fill(dc, r, bg);
        kit::caption::paint(h, dc, r.right, self.icon, &self.fonts);
        for &c in &self.pages[self.page].1.cards {
            unsafe { winui::framed(dc, c, card, mix(bg, pal().text, 0.08), dip(self.s, 8)) };
        }
        kit::fill(dc, RECT { top: self.strip, bottom: self.strip + 1, ..r }, kit::divider());
        if self.page != 0 { return; }
        let side = self.p(40);
        unsafe { DrawIconEx(dc, self.p(PAD + 6), self.p(sheet::top(true) + 4), self.icon, side, side, 0, ptr::null_mut(), DI_NORMAL) };
        if let (Some((used, all)), Some(b)) = (self.facts.used, self.pages[0].1.bar) {
            // Windows turns the bar of a nearly full drive red
            let color = if used as f64 / all as f64 > 0.9 { style::BAD } else { pal().accent };
            unsafe {
                winui::round(dc, b, mix(card, pal().text, 0.14), self.p(6));
                let to = b.left + ((b.right - b.left) as f64 * used as f64 / all as f64) as i32;
                winui::round(dc, RECT { right: to.max(b.left + self.p(6)), ..b }, color, self.p(6));
            }
        }
    }
}
