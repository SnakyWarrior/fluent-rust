//! The pages of the taskbar's settings: the first one, and those it opens.

use super::*;
use std::cell::{Cell, RefCell};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TopbarView {
    Home,
    Position,
    Clock,
    Monitors,
    Mouse,
    Widgets,
    Island,
    Look,
    BarMenu,
}

pub(super) const VIEWS: [TopbarView; 9] = [
    TopbarView::Home,
    TopbarView::Position,
    TopbarView::Clock,
    TopbarView::Monitors,
    TopbarView::Mouse,
    TopbarView::Widgets,
    TopbarView::Island,
    TopbarView::Look,
    TopbarView::BarMenu,
];

/// `Cmd::BarAction` of the first view; the others follow.
const OPENS: u8 = 50;

thread_local! {
    static VIEW: Cell<TopbarView> = const { Cell::new(TopbarView::Home) };
    static INDEX: RefCell<Vec<(String, Vec<Row>)>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn current_view() -> TopbarView { VIEW.get() }
pub(crate) fn is_home() -> bool { VIEW.get() == TopbarView::Home }
pub(crate) fn go_home() { VIEW.set(TopbarView::Home); }
/// One level up: the bar menu's editor is opened from the page of the look.
pub(crate) fn close_view() { VIEW.set(if VIEW.get() == TopbarView::BarMenu { TopbarView::Look } else { TopbarView::Home }); }

fn island_state() -> &'static str {
    if read_opt("topbar-island.txt") != 0 {
        if read_opt("topbar-island-notch.txt") != 0 {
            t!("Вырез", "Notch", ar: "النتوء", zh: "刘海", tw: "瀏海", es: "Muesca", ja: "ノッチ", pt: "Entalhe", uk: "Виріз", fr: "Encoche", de: "Notch", tr: "Çentik", pl: "Wcięcie")
        } else {
            t!("Остров", "Floating", ar: "عائم", zh: "悬浮", tw: "懸浮", es: "Flotante", ja: "フロート", pt: "Flutuante", uk: "Острів", fr: "Flottante", de: "Schwebend", tr: "Yüzen", pl: "Pływający")
        }
    } else {
        t!("Выкл.", "Off", ar: "إيقاف", zh: "已关闭", tw: "已關閉", es: "Desactivada", ja: "オフ", pt: "Desativada", uk: "Вимк.", fr: "Désactivé", de: "Aus", tr: "Kapalı", pl: "Wył.")
    }
}

fn card_meta(v: TopbarView) -> (&'static str, String, &'static str) {
    match v {
        TopbarView::Home => ("\u{E90E}", t!("Панель задач", "Taskbar", tw: "工作列").into(), ""),
        TopbarView::Island => ("\u{EC11}",
            t!("Динамический остров", "Dynamic Island", ar: "Dynamic Island", ja: "ダイナミック アイランド", pt: "Ilha dinâmica", zh: "灵动岛", es: "Isla dinámica", tw: "動態島", uk: "Динамічний острів", fr: "Dynamic Island", de: "Dynamic Island", tr: "Dynamic Island", pl: "Dynamiczna wyspa").into(),
            t!("Часы и события у верхнего края экрана", "Time and events at the top edge of the screen", tw: "螢幕頂端的時間與事件")),
        TopbarView::Position => ("\u{E740}",
            t!("Размер и значки", "Size and icons", tw: "大小與圖示").into(),
            t!("Значки, промежутки, текст и кнопка «Пуск»", "Icons, spacing, text and the Start button", tw: "圖示、間距、文字與開始按鈕")),
        TopbarView::Monitors => ("\u{E7F4}",
            t!("Несколько дисплеев", "Multiple displays", tw: "多部顯示器").into(),
            t!("Что есть на панелях других дисплеев", "What the taskbars of other displays have", tw: "其他顯示器工作列上的內容")),
        TopbarView::Mouse => ("\u{E962}",
            t!("Мышь, эскизы и Alt + Tab", "Mouse, previews and Alt + Tab", tw: "滑鼠、預覽與 Alt + Tab").into(),
            t!("Щелчки, колесо, эскизы окон", "Clicks, the wheel, window previews", tw: "點選、滾輪、視窗預覽")),
        TopbarView::Widgets => ("\u{E9D9}",
            t!("Производительность", "Performance", tw: "效能").into(),
            t!("Процессор, память, видеокарта и сеть на панели", "Processor, memory, graphics and network on the taskbar", tw: "在工作列顯示處理器、記憶體、顯示卡與網路")),
        TopbarView::Clock => ("\u{E823}",
            t!("Часы и календарь", "Clock and calendar", tw: "時鐘與行事曆").into(),
            t!("Формат времени и даты, секунды, неделя", "Time and date format, seconds, week", tw: "時間與日期格式、秒數、週數")),
        TopbarView::Look => ("\u{E771}",
            t!("Вид, меню и сброс", "Look, menu and reset", tw: "外觀、選單與重設").into(),
            t!("Непрозрачность, затемнение, сохранённые виды", "Opacity, dimming, saved looks", tw: "不透明度、調暗、已儲存的外觀")),
        TopbarView::BarMenu => ("\u{E8FD}", t!("Меню панели", "Bar menu", ar: "قائمة الشريط", zh: "任务栏菜单", tw: "工作列選單", es: "Menú de la barra", ja: "バーメニュー", pt: "Menu da barra", uk: "Меню панелі", fr: "Menu de la barre", de: "Leistenmenü", tr: "Çubuk menüsü", pl: "Menu paska").into(), ""),
    }
}

/// The row that opens a view.
pub(super) fn link(v: TopbarView) -> Row {
    let (_, name, about) = card_meta(v);
    let at = VIEWS.iter().position(|x| *x == v).unwrap_or(0) as u8;
    Row::Hint(Box::new(Row::Item(name, if v == TopbarView::Island { island_state() } else { "" }.into(), Cmd::BarAction(OPENS + at))), about.into())
}

/// Opens the view of `Cmd::BarAction(id)`; false: the action is another one.
pub(crate) fn open_action(id: u8) -> bool {
    let v = if id == 1 { Some(TopbarView::BarMenu) } else { id.checked_sub(OPENS).and_then(|i| VIEWS.get(i as usize)).copied() };
    v.is_some_and(|v| { VIEW.set(v); true })
}

pub(crate) fn action_glyph(id: u8) -> Option<&'static str> {
    Some(match id { 1 => "\u{E8FD}", 5 => "\u{E74E}", 10..=25 => "\u{E771}", _ => card_meta(*VIEWS.get(id.checked_sub(OPENS)? as usize)?).0 })
}

pub(crate) fn page_title() -> String { if is_home() { String::new() } else { card_meta(VIEW.get()).1 } }

/// What is under one heading goes into one open card, as Windows has it: the heading is its name, and its rows carry no signs.
pub(super) fn carded(view: TopbarView, rows: Vec<Row>) -> Vec<Row> {
    let mut out = vec![];
    for (i, (name, inside)) in groups::sections(rows).into_iter().enumerate() {
        if name.is_empty() || inside.len() < 2 { out.extend(inside); continue; }
        let sign = inside.iter().find_map(glyphs::glyph).unwrap_or(card_meta(view).0);
        let about = inside.iter().filter_map(find::label).take(3).collect::<Vec<_>>().join(", ");
        out.extend(folds::plain(folds::key(&format!("{view:?}{i}")), true, &name, &about, sign, inside));
    }
    out
}

pub(super) fn rows_of(v: TopbarView) -> Vec<Row> {
    let rows = sections::rows_for(v);
    if matches!(v, TopbarView::Home | TopbarView::Look | TopbarView::BarMenu) { rows } else { carded(v, rows) }
}

/// Every row of a view, also those in closed cards, without the rows that only lead to another page.
pub(crate) fn flat(rows: Vec<Row>) -> Vec<Row> {
    rows.into_iter().flat_map(|r| match r {
        Row::Group(head, _, _, inside) => std::iter::once(*head).chain(inside).collect(),
        Row::Sub(r) => vec![*r],
        r => vec![r],
    }).filter(|r| !matches!(folds::core(r), Row::Item(_, _, Cmd::BarAction(OPENS..) | Cmd::OpenPage(_)) | Row::Link(..))).collect()
}

/// Reads every view for the search. Called once when a search begins, so the keys after that stay fast.
pub(crate) fn refresh_index() {
    INDEX.set(VIEWS.iter().map(|&v| (card_meta(v).1, flat(rows_of(v)))).collect());
}

/// The title and the rows of every view, as the search saw them last.
pub(crate) fn with_index<R>(f: impl FnOnce(&[(String, Vec<Row>)]) -> R) -> R {
    if INDEX.with_borrow(Vec::is_empty) { refresh_index(); }
    INDEX.with_borrow(|v| f(v))
}

pub(crate) fn open_view(title: &str) {
    if let Some(&v) = VIEWS.iter().find(|&&v| card_meta(v).1 == title) {
        VIEW.set(v);
    }
}
