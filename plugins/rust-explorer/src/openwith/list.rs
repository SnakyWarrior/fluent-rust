//! The programs for a file as rows of a menu: a submenu of the short menu that is filled when it opens, or a menu of its own.
use super::*;

const FIRST: u32 = 0x9200; // the programs, in the order of the menu
const OTHER: u32 = 0x92FF; // "Choose another app"

pub(super) struct List { found: Vec<IAssocHandler>, bitmaps: Vec<HBITMAP> }

thread_local! { static OPEN: RefCell<Option<(HMENU, PathBuf, Option<List>)>> = const { RefCell::new(None) }; }

impl List {
    pub(super) unsafe fn fill(m: HMENU, file: &Path) -> Self {
        let (mut found, mut bitmaps) = (vec![], vec![]);
        for (id, (name, icon, handler)) in (FIRST..OTHER).zip(handlers(file)) {
            let bitmap = icon.map_or(ptr::null_mut(), |(f, index)| icon_bitmap(&f, index));
            if bitmap.is_null() { menu::item(m, id as usize, "\u{E7AC}", &name, false); } else { menu::item_icon(m, id as usize, &name, bitmap); bitmaps.push(bitmap); }
            found.push(handler);
        }
        if !found.is_empty() { menu::sep(m); }
        menu::item(m, OTHER as usize, "\u{E712}", t!("Выбрать другое приложение на этом компьютере…", "Choose another app on this PC…", ar: "اختيار تطبيق آخر على هذا الكمبيوتر…", ja: "この PC で別のアプリを選択…", pt: "Escolher outro aplicativo neste PC…", zh: "在这台电脑上选择其他应用…", es: "Elegir otra aplicación en este equipo…", de: "Andere App auf diesem PC auswählen …", fr: "Choisir une autre application sur ce PC…", tr: "Bu bilgisayarda başka bir uygulama seç…", tw: "在此電腦上選擇其他應用程式…", uk: "Обрати іншу програму на цьому комп'ютері…", pl: "Wybierz inną aplikację na tym komputerze…"), false);
        Self { found, bitmaps }
    }

    /// What was picked, after the menu is gone. `windows`: the other programs are first asked of Windows' own picker.
    pub(super) unsafe fn run(self, h: HWND, id: u32, file: &Path, windows: bool) {
        for b in &self.bitmaps { DeleteObject(*b as _); }
        if id == OTHER {
            if !windows || !windows_picker(h, file) { appchooser::choose(h, file); }
        } else if let Some(handler) = id.checked_sub(FIRST).and_then(|i| self.found.get(i as usize))
            && let Err(e) = run_handler(handler, file) { warn(h, &e.message()); }
    }
}

/// Adds "Open with" to the menu. The programs are looked up only when the submenu opens: that takes a moment.
pub(crate) unsafe fn append(m: HMENU, label: &str, file: &Path) {
    let sub = CreatePopupMenu();
    OPEN.set(Some((sub, file.to_path_buf(), None)));
    menu::submenu(m, "\u{E7AC}", label.trim_end_matches(['…', '.']), sub);
}

/// Called for every submenu about to open.
pub(crate) unsafe fn opening(m: HMENU) {
    let Some(file) = OPEN.with_borrow(|o| o.as_ref().filter(|o| o.0 == m && o.2.is_none()).map(|o| o.1.clone())) else { return };
    let list = List::fill(m, &file);
    OPEN.with_borrow_mut(|o| if let Some(o) = o { o.2 = Some(list); });
}

/// After the menu: true when `id` was one of these rows, and then it was run.
pub(crate) unsafe fn picked(h: HWND, id: u32) -> bool {
    if let Some((_, file, Some(list))) = OPEN.take() { list.run(h, id, &file, true); }
    (FIRST..=OTHER).contains(&id)
}
