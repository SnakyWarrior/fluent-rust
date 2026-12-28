//! topbar flyouts: where things are in the panels of the Windows 11 styles, logical px at 100 % as Windows draws them.

use super::*;

// ---- Start ----
const PINS_SHUT: usize = 16; // two rows until "Show all"
const FOOT: i32 = 64;

/// Pins, tiles and group columns across Start.
pub(super) fn cols() -> usize { if crate::start_fluent() { 8 } else { GRID_COLS } }
/// Air left and right of Start's content.
pub(super) fn pad() -> i32 { if crate::start_fluent() { 33 } else { 12 } }
/// Width of one of `cols` columns; `taken`: what the letter rail keeps.
pub(super) fn col_w(w: i32, taken: i32) -> i32 { (w - 2 * pad() - taken) / cols() as i32 }
/// The same of its lists, where the words over the sections begin, and the air under the pins.
pub(super) fn list_pad() -> i32 { if crate::start_fluent() { 52 } else { pad() } }
pub(super) fn head_x() -> i32 { if crate::start_fluent() { 63 } else { pad() + 12 } }
pub(super) fn pins_gap() -> i32 { if crate::start_fluent() { 33 } else { SECTION_GAP } }
pub(super) fn letter_h() -> i32 { if crate::start_fluent() { 36 } else { LETTER_H } }
/// How many pins Start shows at most.
pub(super) fn pin_cap() -> usize {
    if crate::start_fluent() && opt(Opt::StartPinsAll) == 0 { PINS_SHUT } else { usize::MAX }
}
pub(super) fn start_search_rect(w: i32) -> RECT { r(32, 17, w - if phone::there() { 76 } else { 32 }, 47) }
/// The button that brings the phone beside Start.
pub(super) fn phone_rect(w: i32) -> RECT { r(w - 68, 14, w - 32, 50) }

/// The button at the right end of a section's header.
pub(super) fn header_button(w: i32, y: i32, act: Act) -> StartNode {
    let right = w - list_pad();
    StartNode::HeaderButton { act, left: right - if act == Act::StartView { 108 } else { 88 }, top: y + 3, right, bottom: y + 27 }
}
pub(super) fn header_button_text(act: Act) -> String {
    match act {
        Act::StartView if start_grid_view() => t!("Вид: сетка", "View: Grid", tw: "檢視：格線").to_string(),
        Act::StartView => t!("Вид: список", "View: List", tw: "檢視：清單").to_string(),
        Act::PinsAll if pin_cap() == usize::MAX => t!("Свернуть", "Show less", tw: "顯示較少").to_string(),
        _ => t!("Показать все", "Show all", tw: "顯示全部").to_string(),
    }
}
fn start_grid_view() -> bool { crate::start_prefs::grid() }

/// Recent files, three across, under the header at `y`; returns where the next section starts.
pub(super) fn recent_nodes(w: i32, mut y: i32, n: usize, nodes: &mut Vec<StartNode>) -> i32 {
    const ROW: i32 = 56;
    if n == 0 { return y; }
    nodes.push(StartNode::SectionHeader { text: t!("Недавние", "Recent", ar: "الأخيرة", zh: "最近使用", es: "Recientes", tw: "最近使用", uk: "Нещодавні", fr: "Récentes", de: "Zuletzt verwendet"), top: y, bottom: y + header_h() });
    nodes.push(header_button(w, y, Act::Settings("shell:Recent")));
    y += header_h();
    for idx in 0..n {
        let (c, row) = ((idx % 3) as i32, (idx / 3) as i32);
        nodes.push(StartNode::RecentFile { idx, left: 48 + c * 256, top: y + row * ROW, right: 304 + c * 256, bottom: y + (row + 1) * ROW });
    }
    y + n.div_ceil(3) as i32 * ROW + 27
}

/// The folders beside the power button that Windows' own Start shows, as places in `START_LINKS`, in Windows' order.
/// Windows keeps them as a row of GUIDs, of which the first part is enough here.
fn folders() -> Vec<u8> {
    let own = winrust_common::reg::values(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Start").into_iter()
        .find(|(name, ..)| name.eq_ignore_ascii_case("VisiblePlaces")).map(|v| v.2).unwrap_or_default();
    folders_in(&own)
}
fn folders_in(places: &[u8]) -> Vec<u8> {
    const KNOWN: [(u32, u8); 9] = [
        (0x2d34d5ce, 2), (0xe367b32f, 1), (0xb00b0620, 4), (0x383f07a0, 3), (0x42b3a5c5, 5), // documents, downloads, music, pictures, videos
        (0xfe758144, 13), (0x74bdb04a, 22), (0x148a24bc, 0), (0x52730886, 6), // network, the user's folder, Explorer, Settings
    ];
    let shown: Vec<u32> = places.as_chunks::<16>().0.iter().map(|g| u32::from_le_bytes([g[0], g[1], g[2], g[3]])).collect();
    KNOWN.into_iter().filter(|(id, _)| shown.contains(id)).map(|k| k.1).collect()
}

/// What Start's strip has: the user, the folders and the power button with its menu, or the question it asks.
pub(super) fn foot_rects(w: i32, h: i32) -> Vec<(RECT, Act)> {
    let (top, end) = (h - FOOT + 12, w - pad());
    if asks_power() { return power_rects(w, h); }
    let mut v = vec![(r(pad(), top, pad() + 220, top + 40), Act::Settings("ms-settings:yourinfo"))];
    let power = power_order();
    let mut x = end;
    if !power.is_empty() {
        x -= 40;
        v.push((r(x, top, x + 40, top + 40), Act::PowerMenu));
    }
    for i in folders().into_iter().rev() {
        x -= 40;
        v.push((r(x, top, x + 40, top + 40), Act::Link(i)));
    }
    if POWER_MENU.get() && !power.is_empty() {
        v.push((r(0, 0, w, h), Act::PowerMenuClose));
        let menu = power_menu(w, h, power.len());
        let row = |i: i32| RECT { left: menu.left + sc(4), top: menu.top + sc(4 + 36 * i), right: menu.right - sc(4), bottom: menu.top + sc(40 + 36 * i) };
        v.extend(power.into_iter().enumerate().map(|(i, p)| (row(i as i32), Act::Power(p))));
    }
    v
}
/// The card of the power menu over its button, `n` rows.
pub(super) fn power_menu(w: i32, h: i32, n: usize) -> RECT {
    let bottom = h - FOOT + 6;
    r(w - pad() - 180, bottom - 36 * n as i32 - 8, w - pad(), bottom)
}

// ---- quick settings ----
pub(super) const TILE: (i32, i32) = (96, 48); // the button; its name is under it
const QUICK_M: i32 = 24;
pub(super) const QUICK_FOOT: i32 = 48;
pub(super) fn quick_slot(p: usize) -> (i32, i32) {
    (QUICK_M + (TILE.0 + 12) * (p % 3) as i32, pager::row_top((p / 3) as i32))
}
pub(super) fn quick_sliders() -> i32 {
    QUICK_M + pager::DY * pager::rows() + quick_edit::extra_h()
}
/// The top of a slider's row, of 40 px; the line over the first is 16 px higher.
pub(super) fn quick_row(i: i32) -> i32 { quick_sliders() + 14 + 52 * i }
fn quick_media() -> Option<i32> {
    crate::quick::MEDIA.lock().unwrap().is_some().then(|| quick_row(sliders()) - 4)
}
/// The player's card, only while there is something to play.
pub(super) fn quick_media_card(w: i32) -> Option<RECT> {
    quick_media().map(|t| r(QUICK_M, t, w - QUICK_M, t + MEDIA_H - 8))
}
pub(super) fn quick_size() -> (i32, i32) {
    if quick_edit::on() { return (360, quick_sliders() + QUICK_FOOT); }
    (360, quick_media().map_or(quick_row(sliders()) + 3, |t| t + MEDIA_H) + QUICK_FOOT)
}
pub(super) fn quick_rects(w: i32, h: i32) -> Vec<(RECT, Act)> {
    if quick_edit::on() { return quick_edit::rects(w, h); }
    let mut v = vec![];
    for i in visible_tiles() {
        let Some(rc) = tile_rect(i) else { continue }; // on another page
        v.push((rc, Act::Tile(i)));
        v.extend(more_rect(i));
        v.extend(vpn_quit_rect(i));
    }
    if let Some(mc) = quick_media_card(w) {
        v.extend((0..3u8).map(|j| {
            let x = mc.right - sc(12 + 40 * (3 - j as i32));
            (RECT { left: x, top: mc.top + sc(12), right: x + sc(36), bottom: mc.bottom - sc(12) }, Act::Media(j))
        }));
    }
    v.extend(pager::rects());
    let y = quick_row(0);
    let slider = |y: i32| r(47, y, w - 49, y + 40);
    v.push((r(17, y + 4, 49, y + 36), Act::Mute));
    v.push((slider(y), Act::VolSlide));
    v.push((r(w - 50, y + 4, w - 10, y + 36), Act::Outputs));
    if quick_edit::bright_shown() { v.push((slider(quick_row(1)), Act::BrightSlide)); }
    v.push((r(w - 88, h - 40, w - 56, h - 8), Act::QuickEdit));
    v.push((r(w - 48, h - 40, w - 16, h - 8), Act::Settings("ms-settings:")));
    v
}

#[cfg(test)]
#[test]
fn the_folders_are_the_ones_windows_shows_in_windows_order() {
    let guid = |id: u32| { let mut g = [7u8; 16]; g[..4].copy_from_slice(&id.to_le_bytes()); g };
    let places = [guid(0x52730886), guid(0x1234_5678), guid(0x148a24bc), guid(0x2d34d5ce)].concat();
    assert_eq!(folders_in(&places), [2, 0, 6], "an unknown one is left out");
    assert!(folders_in(&places[..15]).is_empty() && folders_in(&[]).is_empty());
    assert_eq!(i18n::style::START_LINKS[22].6, "shell:UsersFilesFolder");
}

/// What an open switch says of itself.
pub(super) fn on_word() -> &'static str {
    t!("Вкл.", "On", ar: "مفعّل", ja: "オン", pt: "Ligado", zh: "开", es: "Activado", de: "Ein", fr: "Activé", tr: "Açık", tw: "開啟", uk: "Увімк.", pl: "Wł.")
}
