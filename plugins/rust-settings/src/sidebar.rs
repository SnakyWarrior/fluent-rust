//! rust-settings: the title bar's back arrow and search, and the sidebar: the signed-in user and the groups of pages with
//! Windows' coloured icons.

use super::*;

mod icons;
mod mark;
mod search;
pub(super) use icons::paint as group_icon;
pub(super) use mark::{MARK_TIMER, keep_moving, moved};
use mark::{MARK, MOVES};
use search::*;
pub(super) use search::{close_search, focus_search, key, open, paint_hits, place_search, wheel};

const NAV_TOP: i32 = 144;
pub(super) const NAV_H: i32 = 40;
const FOOT: i32 = 12;
pub(super) const NAV_SEARCH: i32 = 102;

/// What the pointer is over in the title bar, the sidebar or the search's results.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Nav {
    Back,
    Search,
    User,
    /// A group, by its place in `groups::GROUPS`.
    Item(usize),
    Hit(usize),
    /// The results' list beside its lines: nothing under it answers.
    Hits,
}

fn back_rect(dpi: i32) -> RECT {
    let p = |v: i32| v * dpi / 96;
    RECT { left: p(4), top: p(4), right: p(44), bottom: p(44) }
}

fn user_rect(dpi: i32) -> RECT {
    let p = |v: i32| v * dpi / 96;
    RECT { left: p(12), top: p(52), right: p(SIDE - 8), bottom: p(124) }
}

fn item(i: usize, dpi: i32, scroll: i32) -> RECT {
    let p = |v: i32| v * dpi / 96;
    let top = p(NAV_TOP + NAV_H * i as i32) - scroll;
    RECT { left: p(16), top, right: p(SIDE - 8), bottom: top + p(NAV_H - 4) }
}

/// How far the groups can be scrolled (logical px) in a client area `ch` (logical px) high.
pub(super) fn max_scroll(ch: i32) -> i32 {
    (NAV_TOP + NAV_H * groups::GROUPS.len() as i32 + FOOT - ch).max(0)
}

/// What is under (x, y) (device px).
pub(super) fn at(a: &App, x: i32, y: i32, cw: i32) -> Option<Nav> {
    let p = |v: i32| v * a.dpi / 96;
    let within = |r: RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
    if let Some(hit) = hit_at(a, cw, x, y) {
        return Some(hit.map_or(Nav::Hits, Nav::Hit));
    }
    if within(search_pill(cw, a.dpi)) {
        return Some(Nav::Search);
    }
    if within(back_rect(a.dpi)) {
        return Some(Nav::Back);
    }
    if within(user_rect(a.dpi)) {
        return Some(Nav::User);
    }
    if y < p(NAV_TOP - 4) {
        return None;
    }
    (0..groups::GROUPS.len()).find(|&i| within(item(i, a.dpi, p(a.nav_scroll)))).map(Nav::Item)
}

/// Opens group `i`.
pub(super) unsafe fn go(hwnd: HWND, i: usize) {
    unsafe {
        close_search(hwnd);
        match groups::GROUPS.get(i) {
            Some(Some(page)) => goto(hwnd, *page),
            _ => go_home(hwnd),
        }
    }
}

pub(super) unsafe fn paint(mem: HDC, a: &App, t: &Theme, cw: i32, ch: i32, searching: bool, ink: &mut Ink) {
    let p = |v: i32| v * a.dpi / 96;
    let rd = |v: i32| if t.square { 0 } else { p(v) };
    let scroll = p(a.nav_scroll.clamp(0, max_scroll(ch * 96 / a.dpi.max(1))));
    let hot = |n: Nav| if a.nav_hover == Some(n) { 1.0 } else { 0.0 };
    let (back, pill, user) = (back_rect(a.dpi), search_pill(cw, a.dpi), user_rect(a.dpi));
    let row = |i: usize| item(i, a.dpi, scroll);
    let shown = |r: &RECT| r.bottom > p(NAV_TOP) && r.top < ch;
    let current = if a.home { 0 } else { groups::of(a.page) };
    let who = winrust_common::account::name();
    let face = RECT { left: p(16), top: p(58), right: p(76), bottom: p(118) };
    unsafe {
        let mut pictured = false;
        glass::with_canvas(mem, |g| {
            glass::fill_rounded_on(g, back, t.fg, 0.06 * hot(Nav::Back), rd(8));
            let round = pill.bottom - pill.top;
            if glass::winui::on(t) { glass::fill_rounded_on(g, pill, t.fg, 0.07 + 0.03 * hot(Nav::Search), round) } else { glass::field(g, pill, t, round, hot(Nav::Search)) }
            if searching {
                glass::fill_rounded_on(g, inset(pill, 1), t.card, 1.0, pill.bottom - pill.top - 2); // the solid colour of the edit control in it
                glass::outline(g, pill, t.accent, 1.0, (a.dpi as f32 / 96.0).max(1.0) * 1.5, pill.bottom - pill.top);
            }
            glass::fill_rounded_on(g, user, t.fg, 0.05 * hot(Nav::User), rd(8));
            pictured = winrust_common::account::draw(g, face.left as f32, face.top as f32, (face.right - face.left) as f32);
            if pictured { winrust_common::style::keep_opaque(face, face.right - face.left); }
            if !pictured { glass::fill_rounded_on(g, face, t.fg, 0.12, face.right - face.left); }
        });
        ink.icon(16.0, "\u{E72B}", back, if show_back(a) { t.fg } else { mix(t.bg, t.fg, 0.36) }, DT_CENTER);
        ink.body(12.0, t!("Параметры", "Settings", ar: "الإعدادات", ja: "設定", pt: "Configurações", zh: "设置", es: "Configuración", de: "Einstellungen", fr: "Paramètres", tr: "Ayarlar", tw: "設定", ko: "설정", uk: "Налаштування", pl: "Ustawienia"), RECT { left: p(50), top: 0, right: pill.left - p(8), bottom: p(BAR_H) }, t.fg, DT_LEFT);
        ink.icon(16.0, "\u{E721}", RECT { left: pill.left + p(4), right: pill.left + p(40), ..pill }, t.fg, DT_CENTER);
        if !searching {
            ink.body(14.0, search_placeholder_for(lang!()), field(cw, a.dpi), t.dim, DT_LEFT);
        }
        if !pictured { ink.icon(28.0, "\u{E77B}", face, t.fg, DT_CENTER); }
        let line = RECT { left: p(88), right: user.right - p(8), ..user };
        ink.bold(14.0, &who, RECT { top: p(70), bottom: p(90), ..line }, t.fg, DT_LEFT);
        let kind = winrust_common::account::address().unwrap_or_else(|| groups::local_account().into());
        ink.body(12.0, &kind, RECT { top: p(90), bottom: p(107), ..line }, t.fg, DT_LEFT);

        // the groups, cut under the user
        let whole = std::mem::replace(&mut ink.clip, RECT { left: 0, top: p(NAV_TOP - 4), right: p(SIDE), bottom: ch });
        let saved = SaveDC(mem);
        IntersectClipRect(mem, 0, p(NAV_TOP - 4), p(SIDE), ch);
        glass::with_canvas(mem, |g| {
            for i in (0..groups::GROUPS.len()).filter(|&i| shown(&row(i))) {
                let r = row(i);
                if i == current && glass::winui::on(t) {
                    glass::winui::lit(g, r, t);
                } else if i == current {
                    glass::chosen(g, r, t, rd(16));
                }
                let over = hot(Nav::Item(i));
                glass::fill_rounded_on(g, r, t.fg, if glass::winui::held(over > 0.5) { 0.03 } else { 0.05 } * over, rd(16));
                let (cy, s) = ((r.top + r.bottom) / 2, p(20));
                icons::paint(g, i, RECT { left: r.left + p(10), top: cy - s / 2, right: r.left + p(10) + s, bottom: cy - s / 2 + s });
            }
        });
        for i in (0..groups::GROUPS.len()).filter(|&i| shown(&row(i))) {
            let r = row(i);
            ink.body(14.0, &groups::title(&a.pages, i), RECT { left: r.left + p(44), right: r.right - p(8), ..r }, t.fg, DT_LEFT);
        }
        ink.clip = whole;
        RestoreDC(mem, saved);
        // the bar of the chosen group drips over to the next one
        let r = row(current);
        let moves = glass::winui::on(t) && {
            let long = p(16) as f32;
            let (top, bottom, moves) = MARK.with_borrow_mut(|m| m.at(current as isize, ((r.top + r.bottom) / 2) as f32 - long / 2.0, long));
            if top > p(NAV_TOP - 4) as f32 { glass::with_canvas(mem, |g| glass::winui::mark(g, r.left, top, bottom, t)); }
            moves
        };
        MOVES.set(moves);
    }
}

/// The green of "all is well" as text: darker on a light background.
pub(super) fn good(t: &Theme) -> u32 {
    if t.themed { t.good } else if t.light { rgb(20, 128, 54) } else { mix(winrust_common::style::GOOD, rgb(255, 255, 255), 0.25) }
}

/// The yellow of "look at this", on a light background the amber that shows there.
pub(super) fn warn(t: &Theme) -> u32 {
    if t.light { rgb(176, 104, 0) } else { t.warn }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_hit_where_it_is_drawn_at_every_scale() {
        for dpi in [96, 120, 144, 192] {
            let p = |v: i32| v * dpi / 96;
            let mut a = App { dpi, ..App::default() };
            let cw = p(1200);
            assert_eq!([(24, 24), (600, 24), (40, 80), (600, 80)].map(|(x, y)| at(&a, p(x), p(y), cw)), [Some(Nav::Back), Some(Nav::Search), Some(Nav::User), None]);
            for i in 0..groups::GROUPS.len() as i32 {
                assert_eq!(at(&a, p(SIDE / 2), p(NAV_TOP + NAV_H * i + 18), cw), Some(Nav::Item(i as usize)));
            }
            assert_eq!(at(&a, p(SIDE), p(NAV_TOP + 5), cw), None);
            assert_eq!(max_scroll(720), 0);
            // a short window: the last group comes into view at the end of the scroll
            a.nav_scroll = max_scroll(440);
            assert!(a.nav_scroll > 0);
            assert_eq!(at(&a, p(SIDE / 2), p(440 - FOOT - 20), cw), Some(Nav::Item(groups::GROUPS.len() - 1)));
        }
    }

    #[test]
    fn the_results_cover_what_is_under_them() {
        let mut pages: Vec<Page> = (0..PAGES).map(|i| Page { title: format!("Page {i}"), rows: vec![] }).collect();
        pages[1].rows = (0..20).map(|i| Row::Info(format!("Громкость {i}"), String::new())).collect();
        let mut a = App { dpi: 96, pages, nav_query: "громк".into(), ..App::default() };
        assert_eq!(at(&a, 600, 70, 1200), Some(Nav::Hit(0)));
        assert_eq!(at(&a, 600, 47, 1200), Some(Nav::Hit(0)));
        assert!(wheel(&mut a, 100));
        let last = hits(&a).len() - 8;
        assert!(last >= 12);
        assert_eq!(a.hits_top, last);
        assert_eq!(at(&a, 600, 70, 1200), Some(Nav::Hit(last)));
        a.nav_query = "no such thing".into();
        assert_eq!(at(&a, 600, 70, 1200), Some(Nav::Hits));
        a.nav_query.clear();
        assert_eq!(at(&a, 600, 70, 1200), None);
        assert!(!wheel(&mut a, 1));
    }
}
