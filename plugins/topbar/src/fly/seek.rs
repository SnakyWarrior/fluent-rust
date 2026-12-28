//! topbar flyouts: Search of the Windows 11 styles, with the layout and measures of Rusty Windows (MIT, shawshanker18 and
//! contributors): what was opened last while nothing is typed; else filters, the results at the left and the chosen one at
//! the right. It is Start's window with other content, and Start shows the same results when something is typed in it.
//! Nothing typed is sent anywhere.

use super::*;
use winrust_common::apps::{Query, rank_level, score_query};

pub(super) const W: i32 = 832;
pub(super) const H: i32 = 864;
/// The darker band at Start's top, and Search's own head.
pub(super) const BAND: i32 = 64;
/// The column of the results.
pub(super) const LEFT: (i32, i32) = (25, 354);
const PANE: (i32, i32) = (375, 799);
const FIELD: i32 = 47; // Search has a field of its own where the bar has none

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Tab { #[default] All, Apps, Files, Settings, Folders, Photos }
pub(super) const TABS: [Tab; 6] = [Tab::All, Tab::Apps, Tab::Files, Tab::Settings, Tab::Folders, Tab::Photos];
/// The groups under the best match, in order.
const GROUPS: [Tab; 5] = [Tab::Apps, Tab::Settings, Tab::Files, Tab::Folders, Tab::Photos];

/// What is shown for one state of the search: the state, then the places in `APPS`, the best match before its groups, and how
/// many each group has.
type Cached = ((u64, u64, u64, Tab), Vec<usize>, [usize; 5]);

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static NEXT: Cell<bool> = const { Cell::new(false) }; // the panel being opened is Search
    static WAS: Cell<bool> = const { Cell::new(false) }; // the panel closed last was
    static TAB: Cell<Tab> = const { Cell::new(Tab::All) };
    static CACHE: RefCell<Option<Cached>> = const { RefCell::new(None) };
    static WIDTHS: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) }; // of the filters' names, logical px
}

/// The open Start panel is Search.
pub(super) fn on() -> bool { ON.get() }
pub(super) fn was() -> bool { WAS.get() }
pub(super) fn tab() -> Tab { TAB.get() }
/// Something is typed in Search or in Windows 11's Start: the results and the chosen one are shown.
pub(super) fn typed() -> bool { (on() || crate::start_fluent()) && QUERY.with_borrow(|q| !q.trim().is_empty()) }
/// The panel shows Search's content.
pub(super) fn shows() -> bool { on() || typed() }
/// Whether the panel has the field: what is typed in Search stands in the bar's own box when it has one.
pub(super) fn field() -> bool { !on() || crate::search_slots() < 2 }
/// Where Search's head begins, under the field.
pub(super) fn head() -> i32 { if on() && field() { FIELD } else { 0 } }
/// Where the list begins.
pub(super) fn top() -> i32 { head() + if typed() { 77 } else { BAND } }

/// A panel opens: whether it is Search was said before.
pub(super) fn begin() {
    ON.set(NEXT.take());
    TAB.set(Tab::All);
}

pub(super) fn end() {
    WAS.set(ON.replace(false));
    CACHE.take();
    WIDTHS.take();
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

/// The arrow back to what was opened last, the filters, the user and the gear.
pub(super) fn tab_rects() -> Vec<(RECT, Act)> {
    let y = head();
    let mut v = vec![(r(690, y + 27, 714, y + 51), Act::Settings("ms-settings:yourinfo")), (r(774, y + 23, 806, y + 55), Act::Settings("ms-settings:search-permissions"))];
    if !typed() { return v; }
    v.push((r(21, y + 23, 53, y + 55), Act::SeekBack));
    let mut x = 63;
    for (i, w) in widths().into_iter().enumerate() {
        v.push((r(x, y + 24, x + w + 24, y + 54), Act::SeekTab(i)));
        x += w + 28;
    }
    v
}

/// How wide the names of the filters are; more than fit before the user are drawn together.
fn widths() -> Vec<i32> {
    WIDTHS.with_borrow_mut(|known| {
        if known.is_empty() {
            let face: Vec<u16> = ui_face().encode_utf16().chain([0]).collect();
            let font = unsafe { CreateFontW(-140, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr()) };
            *known = TABS.iter().map(|t| (winrust_common::kit::measure(font, tab_name(*t), 20_000).0 + 9) / 10).collect();
            unsafe { DeleteObject(font) };
            let (all, room) = (known.iter().sum::<i32>() + 28 * TABS.len() as i32, 690 - 63);
            if all > room { let less = (all - room) / TABS.len() as i32 + 1; known.iter_mut().for_each(|w| *w = (*w - less).max(8)); }
        }
        known.clone()
    })
}

/// The card of the chosen result: `y` is where its first line stands.
pub(super) fn pane(h: i32) -> (RECT, i32) {
    let y = head();
    (r(PANE.0, y + 77, PANE.1, if on() { h - 24 } else { h - foot() - 16 }), y + 100)
}

/// Its two buttons.
pub(super) fn pane_rects(_w: i32, h: i32) -> Vec<(RECT, Act)> {
    if !typed() || filtered().is_empty() { return Vec::new(); }
    let y = pane(h).1 + 177;
    vec![(r(399, y, 519, y + 34), Act::SeekOpen), (r(524, y, 645, y + 34), Act::SeekOptions)]
}

/// The pointer is over `act` now: a result under it is the one shown at the right.
pub(super) fn pointed(act: Option<Act>) {
    if let Some(Act::App(i)) = act && typed() { SEL.set(i); CHOSEN.set(true); }
}

pub(super) fn tab_name(t: Tab) -> &'static str {
    match t {
        Tab::All => t!("Все", "All", ar: "الكل", ja: "すべて", pt: "Todos", zh: "全部", cs: "Vše", es: "Todo", de: "Alle", fr: "Tout", tr: "Tümü", tw: "全部", ko: "모두", uk: "Усі", pl: "Wszystkie"),
        Tab::Apps => t!("Приложения", "Apps", ar: "التطبيقات", ja: "アプリ", pt: "Apps", zh: "应用", cs: "Aplikace", es: "Aplicaciones", de: "Apps", fr: "Applications", tr: "Uygulamalar", tw: "應用程式", ko: "앱", uk: "Програми", pl: "Aplikacje"),
        Tab::Files => t!("Документы", "Documents", ar: "المستندات", ja: "ドキュメント", pt: "Documentos", zh: "文档", cs: "Dokumenty", es: "Documentos", de: "Dokumente", fr: "Documents", tr: "Belgeler", tw: "文件", ko: "문서", uk: "Документи", pl: "Dokumenty"),
        Tab::Settings => t!("Параметры", "Settings", tw: "設定"),
        Tab::Photos => t!("Фотографии", "Photos", tw: "相片"),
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

/// How many of each group's `have` a filter lists: a few of each in All.
fn shares(tab: Tab, have: [usize; 5]) -> [usize; 5] {
    std::array::from_fn(|i| if tab == Tab::All { have[i].min(4) } else if tab == GROUPS[i] { have[i] } else { 0 })
}

/// The places in `APPS` of what is listed, in order; `apps`: the apps that match what is typed, best first.
pub(super) fn results(apps: impl FnOnce() -> Vec<usize>) -> Vec<usize> {
    let key = (QUERY_GEN.get(), APPS_GEN.load(Acquire), crate::RECENT_GEN.load(Relaxed), TAB.get());
    if let Some(v) = CACHE.with_borrow(|c| c.as_ref().filter(|c| c.0 == key).map(|c| c.1.clone())) { return v; }
    let q = QUERY.with_borrow(|q| q.trim().to_lowercase());
    let (mut v, counts) = if q.is_empty() { (last_opened(), [0; 5]) } else {
        let mut lists: [Vec<usize>; 5] = [apps(), Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        let all = lock_apps();
        for (i, a) in all.iter().enumerate().filter(|(_, a)| a.found != Found::No && still_fits(&a.lower, &q)) {
            lists[match a.found { Found::No => 0, Found::Setting => 1, Found::File => 2, Found::Folder => 3, Found::Photo => 4 }].push(i);
        }
        let own = TAB.get();
        if own != Tab::All { for (list, _) in lists.iter_mut().zip(GROUPS).filter(|(_, g)| *g != own) { list.clear(); } }
        let q = Query::new(&q);
        let near = |i: usize| all.get(i).and_then(|a| score_query(&a.lower, &a.initials, &q)).map_or(u8::MAX, rank_level);
        // the nearest name of all the groups leads; of equal ones an app
        let best = (0..5).filter(|&g| !lists[g].is_empty()).min_by_key(|&g| near(lists[g][0])).map(|g| lists[g].remove(0));
        let take = shares(own, lists.each_ref().map(Vec::len));
        for (list, n) in lists.iter_mut().zip(take) { list.truncate(n); }
        (best.into_iter().chain(lists.concat()).collect(), take)
    };
    v.shrink_to_fit();
    CACHE.set(Some((key, v.clone(), counts)));
    v
}

/// The files on show were found for an earlier text: those without the new one go at once, the search brings the rest.
fn still_fits(name: &str, q: &str) -> bool { files_are_for(q) || q.split_whitespace().all(|w| name.contains(w)) }

/// When an app was opened last, by the name its launches are counted under; 0: not known.
pub(super) fn opened(a: &AppEntry) -> u64 { crate::last_used(&a.lower) }

/// With nothing typed: the apps opened last, the newest first.
fn last_opened() -> Vec<usize> {
    let apps = lock_apps();
    let mut v: Vec<(u64, usize)> = apps.iter().enumerate().filter(|(_, a)| !a.is_group && !a.loose).map(|(i, a)| (opened(a), i)).filter(|x| x.0 > 0).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut names: Vec<&str> = Vec::new();
    v.into_iter().map(|x| x.1).filter(|&i| { let n = apps[i].lower.as_str(); !names.contains(&n) && { names.push(n); true } }).take(10).collect()
}

/// Start's layout with Search's content.
pub(super) fn layout(w: i32) -> StartLayout {
    let f = filtered();
    let mut nodes = Vec::with_capacity(f.len() + 6);
    let mut y = 0;
    if !typed() {
        nodes.extend((0..f.len()).map(|idx| StartNode::AppRow { idx, left: 24, top: 60 * idx as i32, right: w - 24, bottom: 60 * (idx as i32 + 1), tile: false }));
        y = 60 * f.len() as i32;
    } else if !f.is_empty() {
        nodes.push(StartNode::SeekHeader { text: t!("Лучшее соответствие", "Best match", ar: "أفضل تطابق", ja: "最も一致する検索結果", pt: "Melhor correspondência", zh: "最佳匹配", cs: "Nejlepší shoda", es: "Mejor coincidencia", de: "Höchste Übereinstimmung", fr: "Meilleur résultat", tr: "En iyi eşleşme", tw: "最佳比對", ko: "가장 정확", uk: "Найкращий збіг", pl: "Najlepsze dopasowanie"), left: 30, top: 0, bottom: 40, more: None });
        nodes.push(StartNode::AppRow { idx: 0, left: LEFT.0, top: 42, right: LEFT.1, bottom: 98, tile: false });
        y = 98;
        let counts = CACHE.with_borrow(|c| c.as_ref().map_or([0; 5], |c| c.2));
        let mut idx = 1;
        for (group, n) in GROUPS.into_iter().zip(counts).filter(|g| g.1 > 0) {
            nodes.push(StartNode::SeekHeader { text: tab_name(group), left: 33, top: y, bottom: y + 44, more: (TAB.get() == Tab::All).then(|| TABS.iter().position(|t| *t == group).unwrap_or(0)) });
            y += 44;
            for _ in 0..n {
                nodes.push(StartNode::AppRow { idx, left: LEFT.0, top: y, right: LEFT.1, bottom: y + 60, tile: false });
                (idx, y) = (idx + 1, y + 62);
            }
        }
    }
    StartLayout { nodes, app_count: f.len(), filtered: f, content_h: y + 12, pin_count: 0, recent_count: 0, horizontal_recent: false, all_grid: false, grouped_grid: false, rail: Vec::new(), all_cols: 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_filter_lists_its_own_and_all_a_few_of_each() {
        assert_eq!(shares(Tab::All, [20, 3, 30, 5, 0]), [4, 3, 4, 4, 0]);
        assert_eq!(shares(Tab::Files, [20, 3, 30, 5, 0]), [0, 0, 30, 0, 0]);
        assert_eq!(shares(Tab::Photos, [20, 3, 30, 5, 9]), [0, 0, 0, 0, 9]);
        assert!(GROUPS.iter().all(|g| TABS.contains(g)));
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
