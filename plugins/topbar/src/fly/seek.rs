//! topbar flyouts: Search of the Windows 11 styles, a panel of its own in the middle of the screen. It is Start's window
//! with other content: the same field and keys, tabs under it, and below them the apps, files and folders found. Nothing
//! typed is sent anywhere.

use super::*;

pub(super) const W: i32 = 780;
pub(super) const H: i32 = 720;
pub(super) const TOP: i32 = 112; // the field and the tabs
const BEST_H: i32 = 64;
const FILE_H: i32 = 52;
const TILE_COLS: usize = 6;
const NAME_W: i32 = 104;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Tab { #[default] All, Apps, Files, Folders }
pub(super) const TABS: [Tab; 4] = [Tab::All, Tab::Apps, Tab::Files, Tab::Folders];

/// What of a list is shown for one state of the search: the state, then the places in `APPS` and how many are apps, files.
type Cached = ((u64, u64, Tab), Vec<usize>, [usize; 2]);

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static NEXT: Cell<bool> = const { Cell::new(false) }; // the panel being opened is Search
    static WAS: Cell<bool> = const { Cell::new(false) }; // the panel closed last was
    static TAB: Cell<Tab> = const { Cell::new(Tab::All) };
    static CACHE: RefCell<Option<Cached>> = const { RefCell::new(None) };
}

/// The open Start panel is Search.
pub(super) fn on() -> bool { ON.get() }
pub(super) fn was() -> bool { WAS.get() }
pub(super) fn tab() -> Tab { TAB.get() }

/// A panel opens: whether it is Search was said before.
pub(super) fn begin() {
    ON.set(NEXT.take());
    TAB.set(Tab::All);
}

pub(super) fn end() {
    WAS.set(ON.replace(false));
    CACHE.take();
}

/// Opens Search, in place of Start if that is open.
pub(crate) fn open_search() {
    if is_open(Kind::Start) { close_now(); }
    NEXT.set(true);
    open_panel(Kind::Start, None);
    NEXT.set(false);
}

pub(crate) fn toggle_search() {
    if is_open(Kind::Start) && on() { close() } else { open_search() }
}

/// The bar's Search button: the click may have closed the panel already by taking the focus (`toggle_click`).
pub(crate) fn click_search() {
    let (k, at) = DEACT.replace((None, 0));
    if !is_open(Kind::Start) && k == Some(Kind::Start) && was() && unsafe { now_ms() }.saturating_sub(at) < 400 { return; }
    toggle_search();
}

pub(super) fn tab_rects() -> Vec<(RECT, Act)> {
    TABS.iter().enumerate().map(|(i, _)| { let x = 32 + NAME_W * i as i32; (r(x, 64, x + NAME_W - 4, 98), Act::SeekTab(i)) }).collect()
}

pub(super) fn tab_name(t: Tab) -> &'static str {
    match t {
        Tab::All => t!("Все", "All", ar: "الكل", ja: "すべて", pt: "Todos", zh: "全部", cs: "Vše", es: "Todo", de: "Alle", fr: "Tout", tr: "Tümü", tw: "全部", ko: "모두", uk: "Усі", pl: "Wszystkie"),
        Tab::Apps => t!("Приложения", "Apps", ar: "التطبيقات", ja: "アプリ", pt: "Apps", zh: "应用", cs: "Aplikace", es: "Aplicaciones", de: "Apps", fr: "Applications", tr: "Uygulamalar", tw: "應用程式", ko: "앱", uk: "Програми", pl: "Aplikacje"),
        Tab::Files => t!("Файлы", "Files", ar: "الملفات", ja: "ファイル", pt: "Arquivos", zh: "文件", cs: "Soubory", es: "Archivos", de: "Dateien", fr: "Fichiers", tr: "Dosyalar", tw: "檔案", ko: "파일", uk: "Файли", pl: "Pliki"),
        Tab::Folders => t!("Папки", "Folders", ar: "المجلدات", ja: "フォルダー", pt: "Pastas", zh: "文件夹", cs: "Složky", es: "Carpetas", de: "Ordner", fr: "Dossiers", tr: "Klasörler", tw: "資料夾", ko: "폴더", uk: "Папки", pl: "Foldery"),
    }
}

pub(super) unsafe fn pick_tab(i: usize) {
    TAB.set(TABS[i.min(TABS.len() - 1)]);
    SCROLL_Y.set(0);
    SEL.set(0);
    CHOSEN.set(false);
    invalidate();
}

/// How many apps, files and folders of `have` a tab lists. All gives each a share, more when the others have less.
fn shares(tab: Tab, have: [usize; 3]) -> [usize; 3] {
    match tab {
        Tab::All if have[1] + have[2] == 0 => [have[0].min(12), 0, 0],
        Tab::All => [have[0].min(5), have[1].min(8), have[2].min(4)],
        Tab::Apps => [have[0], 0, 0],
        Tab::Files => [0, have[1], 0],
        Tab::Folders => [0, 0, have[2]],
    }
}

/// The places in `APPS` of what is listed, in order; `apps`: the apps that match what is typed, best first.
pub(super) fn results(apps: impl FnOnce() -> Vec<usize>) -> Vec<usize> {
    let key = (QUERY_GEN.get(), APPS_GEN.load(Acquire), TAB.get());
    if let Some(v) = CACHE.with_borrow(|c| c.as_ref().filter(|c| c.0 == key).map(|c| c.1.clone())) { return v; }
    let q = QUERY.with_borrow(|q| q.trim().to_lowercase());
    let (mut v, counts) = if q.is_empty() { (most_used(), [0, 0]) } else {
        let mut lists = [apps(), Vec::new(), Vec::new()];
        let all = lock_apps();
        for (i, a) in all.iter().enumerate().filter(|(_, a)| a.found != Found::No && still_fits(&a.lower, &q)) {
            lists[if a.found == Found::Folder { 2 } else { 1 }].push(i);
        }
        let take = shares(TAB.get(), lists.each_ref().map(Vec::len));
        for (list, n) in lists.iter_mut().zip(take) { list.truncate(n); }
        (lists.concat(), [take[0], take[1]])
    };
    v.shrink_to_fit();
    CACHE.set(Some((key, v.clone(), counts)));
    v
}

/// The files on show were found for an earlier text: those without the new one go at once, the search brings the rest.
fn still_fits(name: &str, q: &str) -> bool { files_are_for(q) || q.split_whitespace().all(|w| name.contains(w)) }

/// With nothing typed: the apps opened most.
fn most_used() -> Vec<usize> {
    let apps = lock_apps();
    let mut v: Vec<(u32, usize)> = apps.iter().enumerate().filter(|(_, a)| !a.is_group && !a.loose)
        .map(|(i, a)| (crate::uses(&a.lower), i)).filter(|x| x.0 > 0).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    v.truncate(TILE_COLS);
    v.into_iter().map(|x| x.1).collect()
}

/// Start's layout with Search's content.
pub(super) fn layout(w: i32) -> StartLayout {
    let f = filtered();
    let empty = QUERY.with_borrow(|q| q.trim().is_empty());
    let mut nodes = Vec::with_capacity(f.len() + 6);
    let mut y = 0;
    let header = |nodes: &mut Vec<StartNode>, text: &'static str, y: &mut i32| {
        nodes.push(StartNode::SectionHeader { text, top: *y, bottom: *y + START_HEADER_H });
        *y += START_HEADER_H;
    };
    if empty {
        if !f.is_empty() {
            header(&mut nodes, t!("Популярные приложения", "Top apps", ar: "أهم التطبيقات", ja: "よく使うアプリ", pt: "Principais apps", zh: "热门应用", cs: "Nejpoužívanější aplikace", es: "Aplicaciones principales", de: "Top-Apps", fr: "Applications principales", tr: "En çok kullanılan uygulamalar", tw: "熱門應用程式", ko: "자주 사용하는 앱", uk: "Найуживаніші програми", pl: "Najczęściej używane"), &mut y);
            let cw = (w - 2 * pad()) / TILE_COLS as i32;
            nodes.extend((0..f.len()).map(|idx| StartNode::AppRow { idx, left: pad() + cw * idx as i32, top: y, right: pad() + cw * (idx as i32 + 1), bottom: y + GRID_H, tile: true }));
            y += GRID_H + SECTION_GAP;
        }
        y = recent_nodes(w, y, recent_files().len(), &mut nodes);
    } else {
        let [apps, files] = CACHE.with_borrow(|c| c.as_ref().map_or([f.len(), 0], |c| c.2));
        for idx in 0..f.len() {
            let row = match idx {
                0 if tab() == Tab::All => {
                    header(&mut nodes, t!("Лучшее соответствие", "Best match", ar: "أفضل تطابق", ja: "最も一致する検索結果", pt: "Melhor correspondência", zh: "最佳匹配", cs: "Nejlepší shoda", es: "Mejor coincidencia", de: "Höchste Übereinstimmung", fr: "Meilleur résultat", tr: "En iyi eşleşme", tw: "最佳比對", ko: "가장 정확", uk: "Найкращий збіг", pl: "Najlepsze dopasowanie"), &mut y);
                    BEST_H
                }
                i => {
                    let first = usize::from(tab() == Tab::All); // the best match has left its own group
                    let start = |at: usize| i == at.max(first);
                    if i < apps {
                        if start(0) { header(&mut nodes, tab_name(Tab::Apps), &mut y); }
                        LIST_H
                    } else {
                        if i < apps + files {
                            if start(apps) { header(&mut nodes, tab_name(Tab::Files), &mut y); }
                        } else if start(apps + files) {
                            header(&mut nodes, tab_name(Tab::Folders), &mut y);
                        }
                        FILE_H
                    }
                }
            };
            nodes.push(StartNode::AppRow { idx, left: pad(), top: y, right: w - pad(), bottom: y + row, tile: false });
            y += row;
            if idx == 0 && tab() == Tab::All { y += 8; }
        }
    }
    StartLayout { nodes, app_count: f.len(), filtered: f, content_h: y + 12, pin_count: 0, recent_count: 0, horizontal_recent: false, all_grid: empty, grouped_grid: false, rail: Vec::new(), all_cols: if empty { TILE_COLS } else { 1 } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tab_lists_its_own_and_all_shares_the_room() {
        assert_eq!(shares(Tab::All, [20, 30, 30]), [5, 8, 4]);
        assert_eq!(shares(Tab::All, [20, 0, 0]), [12, 0, 0]);
        assert_eq!(shares(Tab::Files, [20, 30, 7]), [0, 30, 0]);
        assert_eq!(shares(Tab::Folders, [20, 30, 7]), [0, 0, 7]);
        assert_eq!(shares(Tab::Apps, [20, 30, 7]), [20, 0, 0]);
    }

    #[test]
    fn a_panel_is_search_only_when_it_was_opened_as_search() {
        NEXT.set(true);
        begin();
        assert!(on());
        end();
        assert!(!on() && was());
        begin();
        assert!(!on(), "the next Start is Start");
        end();
        assert!(!was());
    }
}
