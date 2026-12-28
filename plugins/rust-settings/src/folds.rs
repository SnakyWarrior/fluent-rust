//! The cards of Windows' Settings that open: one frame with an icon, a name and often a drop-down, and under it, once open, the
//! settings that belong together, set in without icons of their own. Which are open lasts as long as the window.

use super::*;
use std::{cell::Cell, collections::HashMap, path::PathBuf, time::Instant};
use winrust_common::style::fast_out_slow_in;

const OPENING: f32 = 0.333;
const CLOSING: f32 = 0.167;

thread_local! {
    static OPEN: RefCell<HashMap<&'static str, bool>> = RefCell::new(HashMap::new());
    static MOVING: Cell<Option<(&'static str, Instant, bool)>> = const { Cell::new(None) };
    /// Where the control of a row on screen begins (device px): left of it a click opens the card.
    static EDGES: RefCell<HashMap<usize, i32>> = RefCell::new(HashMap::new());
}

/// A card that opens, with what is in it; `open`: how the page first shows it.
pub(crate) fn card(key: &'static str, open: bool, head: Row, inside: Vec<Row>) -> Vec<Row> {
    if inside.is_empty() { return vec![head]; }
    let on = OPEN.with_borrow_mut(|o| *o.entry(key).or_insert(open));
    let closing = MOVING.get().is_some_and(|(k, t, opens)| k == key && !opens && t.elapsed().as_secs_f32() < CLOSING);
    if on || closing {
        let mut rows = vec![Row::Group(Box::new(head), key, on, vec![])];
        rows.extend(inside.into_iter().map(|r| Row::Sub(Box::new(r))));
        rows
    } else {
        vec![Row::Group(Box::new(head), key, false, inside)]
    }
}

/// A card that only opens: a name, a line about it, an icon.
pub(crate) fn plain(key: &'static str, open: bool, name: &str, about: &str, glyph: &'static str, inside: Vec<Row>) -> Vec<Row> {
    card(key, open, Row::Title(name.into(), about.into(), glyph), inside)
}

pub(crate) fn flip(key: &'static str) {
    let on = OPEN.with_borrow_mut(|o| { let v = o.entry(key).or_insert(false); *v = !*v; *v });
    if winrust_common::motion::enabled() { MOVING.set(Some((key, Instant::now(), on))); }
    fx::FX.with_borrow_mut(|f| f.reindex());
}

/// Opens the card whose rows include the one a search found.
pub(crate) fn reveal(rows: &[Row], name: &str) -> bool {
    let Some(key) = rows.iter().find_map(|r| match r { Row::Group(_, key, _, inside) if inside.iter().any(|x| find::label(x) == Some(name)) => Some(*key), _ => None }) else { return false };
    OPEN.with_borrow_mut(|o| o.insert(key, true));
    true
}

/// The name of a card made at run time; each is kept once.
pub(crate) fn key(name: &str) -> &'static str {
    thread_local! { static KEYS: RefCell<std::collections::HashSet<&'static str>> = RefCell::default() }
    KEYS.with_borrow_mut(|k| k.get(name).copied().unwrap_or_else(|| { let s: &'static str = Box::leak(name.into()); k.insert(s); s }))
}

/// The row itself, without its place in a card.
pub(crate) fn inner(row: &Row) -> &Row { match row { Row::Group(r, ..) | Row::Sub(r) => r, r => r } }

/// The setting under a card and a line about it.
pub(crate) fn core(row: &Row) -> &Row { match inner(row) { Row::Hint(r, _) => r, r => r } }

/// Rows that stand on the page without a frame.
pub(crate) fn bare(row: &Row) -> bool { matches!(row, Row::Header(_) | Row::Preview(_) | Row::Link(..) | Row::Hero(_)) }

pub(crate) fn sub_height(row: &Row) -> i32 {
    match row {
        Row::Check(_, about, ..) if about.is_empty() => 52,
        Row::Hint(..) | Row::Check(..) => 60,
        Row::Caption(_) => 38,
        Row::Link(..) => 40,
        Row::Accents(k) if k % themes::DESK == 0 || k % themes::DESK == themes::ROWS => 53, // some space under the last of them
        r if row_height(r) == ROW_H => 52,
        r => row_height(r),
    }
}

/// While a card opens or closes: its row, the row after its last one, and how far (logical px) what is under it is still up.
pub(crate) fn slide(rows: &[Row]) -> Option<(usize, usize, i32)> {
    let (key, t, opens) = MOVING.get()?;
    let k = t.elapsed().as_secs_f32() / if opens { OPENING } else { CLOSING };
    if k >= 1.0 {
        MOVING.set(None);
        if !opens { ping(); } // its rows leave the page
        return None;
    }
    let at = rows.iter().position(|r| matches!(r, Row::Group(_, x, ..) if *x == key))?;
    let end = (at + 1..rows.len()).find(|&i| !matches!(rows[i], Row::Sub(_))).unwrap_or(rows.len());
    let tall: i32 = rows[at + 1..end].iter().map(row_height).sum();
    let shown = if opens { fast_out_slow_in(k) } else { 1.0 - fast_out_slow_in(k) };
    fx::FX.with_borrow_mut(|f| f.go_on());
    Some((at, end, (tall as f32 * (1.0 - shown)) as i32))
}

pub(crate) fn set_edge(i: usize, x: i32) { EDGES.with_borrow_mut(|e| e.insert(i, x)); }
pub(crate) fn forget_edges() { EDGES.with_borrow_mut(HashMap::clear); }
/// Whether `x` is on the control at the right of row `i`.
pub(crate) fn on_control(i: usize, x: i32, right: i32) -> bool { x < right && EDGES.with_borrow(|e| e.get(&i).is_some_and(|&l| x >= l)) }

/// The pictures the desktop had last, newest first.
pub(crate) fn recent() -> Vec<PathBuf> {
    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Wallpapers";
    let mut all: Vec<PathBuf> = (0..5).filter_map(|i| winrust_common::reg::get_text(KEY, &format!("BackgroundHistoryPath{i}"))).map(PathBuf::from).filter(|p| p.is_file()).collect();
    all.dedup();
    all
}

pub(crate) fn push(label: &str, button: &str, cmd: Cmd) -> Row { Row::Push(label.into(), button.into(), cmd, "") }
/// The same with an icon at its left.
pub(crate) fn push_with(glyph: &'static str, label: &str, button: &str, cmd: Cmd) -> Row { Row::Push(label.into(), button.into(), cmd, glyph) }

/// The end of every page of Windows' Settings: help about it, and where to get more.
pub(crate) fn help(key: &'static str, about: &str, links: &[(&str, &'static str)]) -> Vec<Row> {
    let mut rows = vec![Row::Header(t!("Связанная поддержка", "Related support", tw: "相關支援").into())];
    if links.is_empty() { rows.clear(); }
    let name = tf!("Справка: {}", "Help with {}", tw: "{} 說明", about);
    if !links.is_empty() { rows.extend(plain(key, false, &name, "", "\u{E774}", links.iter().map(|(l, url)| Row::Link(l.to_string(), "", Cmd::Web(url))).collect())); }
    rows.push(Row::Link(t!("Получить помощь", "Get help", tw: "取得協助").into(), "\u{E9CE}", Cmd::Web("https://support.microsoft.com/windows")));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_shows_what_is_in_it_only_while_open_and_search_opens_it() {
        let make = || card("test-card", false, Row::Info("Head".into(), String::new()), vec![Row::Info("In it".into(), String::new()), Row::Caption("x".into())]);
        assert_eq!(make().len(), 1);
        assert!(!reveal(&make(), "Nothing") && reveal(&make(), "In it"));
        let open = make();
        assert_eq!(open.len(), 3);
        assert!(joined(&open[0], &open[1]) && joined(&open[1], &open[2]) && !joined(&open[2], &Row::Info(String::new(), String::new())));
        assert_eq!(row_height(&open[2]), 38);
        MOVING.set(Some(("test-card", Instant::now(), false)));
        let (at, end, up) = slide(&open).unwrap();
        assert!((at, end) == (0, 3) && (0..=INFO_H + 38).contains(&up));
        MOVING.set(None);
    }
}
