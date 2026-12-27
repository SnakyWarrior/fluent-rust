#![allow(unsafe_op_in_unsafe_fn)]
//! What only the panels of the Windows 11 styles draw: quick settings, and Start's search, headers, files and strip.

use super::*;

/// The strip at the foot (or the head) of a panel, darker than the panel, with a line at its `edge`.
pub(super) unsafe fn strip(dc: HDC, rc: RECT, edge: i32) {
    fill(dc, rc, mix(pal().bg, 0, if style().light() { 0.04 } else { 0.18 }), 0);
    fill(dc, RECT { top: edge, bottom: edge + 1, ..rc }, mix(pal().bg, pal().line, 0.7), 0);
}

/// A resting button of Windows 11: a shade off the panel with a thin edge.
unsafe fn control(dc: HDC, rc: RECT, base: u32, rad: i32) {
    fill(dc, rc, edge(base), rad);
    fill(dc, inset(rc, 1), base, (rad - 2).max(2));
}

/// The search field under Start's top edge, and what is typed in it.
pub(super) unsafe fn start_search(dc: HDC, w: i32, q: &str, f_txt: HFONT, f_glyph: HFONT) {
    let rc = start_search_rect(w);
    control(dc, rc, if style().light() { rgb(255, 255, 255) } else { mix(pal().bg, 0, 0.12) }, rc.bottom - rc.top);
    SelectObject(dc, f_glyph);
    text(dc, "\u{E721}", RECT { left: rc.left + sc(8), right: rc.left + sc(36), ..rc }, pal().dim, DT_CENTER);
    SelectObject(dc, f_txt);
    let field = RECT { left: rc.left + sc(42), right: rc.right - sc(16), ..rc };
    if !ime::paint(dc, q, field) {
        text(dc, t!("Поиск приложений, параметров и документов", "Search for apps, settings, and documents", ja: "アプリ、設定、ドキュメントの検索", zh: "搜索应用、设置和文档", es: "Buscar aplicaciones, configuración y documentos", de: "Nach Apps, Einstellungen und Dokumenten suchen", fr: "Rechercher des applications, des paramètres et des documents", pt: "Pesquisar aplicativos, configurações e documentos"), field, pal().dim, DT_LEFT);
    }
}

/// "Show all" and the like at the right of a section's header.
pub(super) unsafe fn header_button(dc: HDC, rc: RECT, act: Act, f_small: HFONT, f_gs: HFONT) {
    let lit = OVER.get() == Some(act);
    control(dc, rc, mix(card(), pal().text, if lit { 0.05 } else { 0.0 }), sc(8));
    SelectObject(dc, f_small);
    text(dc, &header_button_text(act), RECT { left: rc.left + sc(8), right: rc.right - sc(20), ..rc }, pal().text, DT_LEFT | DT_END_ELLIPSIS);
    SelectObject(dc, f_gs);
    let glyph = match act { Act::StartView => "\u{E70D}", Act::PinsAll if pin_cap() == usize::MAX => "\u{E70E}", Act::PinsAll => "\u{E70D}", _ => "\u{E76C}" };
    text(dc, glyph, RECT { left: rc.right - sc(22), right: rc.right - sc(4), ..rc }, pal().dim, DT_CENTER);
}

/// A file of Recent: its icon, name and when it was opened.
pub(super) unsafe fn recent_file(dc: HDC, rc: RECT, idx: usize, file: &RecentFile, f_txt: HFONT, f_small: HFONT) {
    let rc = RECT { left: rc.left + sc(4), top: rc.top + sc(2), right: rc.right - sc(4), bottom: rc.bottom - sc(2) };
    glow(dc, 4_000_000 + idx as i32, OVER.get() == Some(Act::RecentFile(idx)), rc, pal().bg, start_tiles::subtle_hover(), sc(8));
    let (px, mid) = (sc(32), (rc.top + rc.bottom) / 2);
    let icon = cached_icon(&file.path, px);
    if !icon.is_null() { crate::mac::draw_icon(dc, icon, (rc.left + sc(8)) as f32, (mid - px / 2) as f32, px as f32, 0.0); }
    let at = RECT { left: rc.left + sc(50), right: rc.right - sc(8), ..rc };
    SelectObject(dc, f_txt);
    text(dc, &file.name, RECT { top: mid - sc(18), bottom: mid, ..at }, pal().text, DT_LEFT | DT_END_ELLIPSIS);
    SelectObject(dc, f_small);
    text(dc, &file.opened_text(), RECT { top: mid, bottom: mid + sc(17), ..at }, pal().dim, DT_LEFT | DT_END_ELLIPSIS);
}

/// The strip at Start's foot: who is signed in, the folders, the power button and its menu.
pub(super) unsafe fn start_foot(dc: HDC, w: i32, h: i32, f_txt: HFONT, f_small: HFONT, f_glyph: HFONT) {
    strip(dc, r(0, h - foot(), w, h), sc(h - foot()));
    let ground = mix(pal().bg, 0, if style().light() { 0.04 } else { 0.18 });
    let lit = |a: Act| OVER.get() == Some(a);
    let hover = mix(ground, pal().text, 0.08);
    let mut menu = false;
    if asks_power() {
        SelectObject(dc, f_txt);
        text(dc, crate::power_question(CONFIRM.get() as u8), r(pad() + 12, h - 52, w - 274, h - 12), pal().text, DT_LEFT | DT_END_ELLIPSIS);
    }
    for (rc, a) in foot_rects(w, h) {
        let key = rc.top * 4096 + rc.left + 1_000_000;
        match a {
            Act::Settings(_) => {
                let d = sc(32);
                let (x, y) = (rc.left + sc(10), (rc.top + rc.bottom - d) / 2);
                let note = NOTE.with_borrow(|n| n.clone());
                let who = if note.is_empty() { crate::mac::user_name() } else { note };
                glow(dc, key, lit(a), rc, ground, hover, sc(8));
                if !crate::mac::draw_avatar(dc, x as f32, y as f32, d as f32) {
                    fill(dc, RECT { left: x, top: y, right: x + d, bottom: y + d }, mix(ground, pal().text, 0.14), d);
                    SelectObject(dc, f_glyph);
                    text(dc, "\u{E77B}", RECT { left: x, top: y, right: x + d, bottom: y + d }, pal().text, DT_CENTER);
                }
                SelectObject(dc, f_small);
                text(dc, &who, RECT { left: x + d + sc(12), right: rc.right - sc(8), ..rc }, pal().text, DT_LEFT | DT_END_ELLIPSIS);
            }
            Act::PowerMenu | Act::Link(_) => {
                glow(dc, key, lit(a) || a == Act::PowerMenu && POWER_MENU.get(), rc, ground, hover, sc(8));
                SelectObject(dc, f_glyph);
                let glyph = if let Act::Link(i) = a { i18n::style::START_LINKS[i as usize].0 } else { "\u{E7E8}" };
                text(dc, glyph, rc, pal().text, DT_CENTER);
            }
            Act::PowerNo | Act::PowerGo(_) => {
                let go = matches!(a, Act::PowerGo(_));
                let rest = if go { pal().accent } else { mix(ground, pal().text, 0.07) };
                control(dc, rc, rest, sc(8));
                glow(dc, key, lit(a), inset(rc, 1), rest, mix(rest, pal().text, 0.1), sc(6));
                SelectObject(dc, f_txt);
                let label = if let Act::PowerGo(p) = a { crate::power_verb(p) } else { crate::power_cancel() };
                text(dc, label, rc, if go { on_accent() } else { pal().text }, DT_CENTER);
            }
            Act::PowerMenuClose => {
                menu = true;
                winrust_common::dwrite::flush_text_frame();
                let card = power_menu(w, h, power_order().len());
                fill(dc, RECT { left: card.left - 1, top: card.top, right: card.right + 1, bottom: card.bottom + sc(3) }, mix(pal().bg, 0, 0.3), sc(16));
                control(dc, card, mix(pal().bg, pal().text, 0.05), sc(16));
            }
            Act::Power(p) if menu => {
                let base = mix(pal().bg, pal().text, 0.05);
                glow(dc, key, lit(a), rc, base, mix(base, pal().text, 0.07), sc(8));
                SelectObject(dc, f_glyph);
                text(dc, power_face(p).0, RECT { left: rc.left + sc(6), right: rc.left + sc(36), ..rc }, pal().text, DT_CENTER);
                SelectObject(dc, f_txt);
                text(dc, power_face(p).1, RECT { left: rc.left + sc(44), right: rc.right - sc(6), ..rc }, pal().text, DT_LEFT | DT_END_ELLIPSIS);
            }
            _ => {}
        }
    }
}

/// Windows 11's slider: a thin line in the accent up to the knob, a disc with an accent dot.
unsafe fn slider(dc: HDC, rc: RECT, frac: f32) {
    let (g, m) = (crate::slider::track_draw(slider_span(Kind::Quick, false, rc), frac), (rc.top + rc.bottom) / 2);
    let line = |left: i32, right: i32, c: u32| fill(dc, RECT { left, top: m - sc(2), right, bottom: m + sc(2) }, c, sc(4));
    line(g.left, g.right, mix(pal().bg, pal().text, 0.55));
    line(g.left, g.thumb_x.max(g.left + sc(4)), pal().accent);
    let disc = |d: i32, c: u32| fill(dc, RECT { left: g.thumb_x - d, top: m - d, right: g.thumb_x + d, bottom: m + d }, c, 2 * d);
    disc(sc(10) + 1, mix(pal().bg, 0, 0.25));
    disc(sc(10), if style().light() { rgb(255, 255, 255) } else { rgb(69, 69, 69) });
    disc(sc(6), pal().accent);
}

pub(in crate::fly::draw) unsafe fn quick(dc: HDC, w: i32, h: i32, fonts: [HFONT; 5]) {
    let [f_small, f_glyph, f_semi, f_gs, f_tiny] = fonts;
    let over = OVER.get();
    let rs = rects(Kind::Quick);
    let find = |act: Act| rs.iter().find(|(_, a)| *a == act).map(|x| x.0);
    let rest = card();
    let lift = |c: u32| mix(c, pal().text, 0.05);
    let (signal, states, tiles) = tile_faces();
    let drawn = tiles_drawn();
    let vis = visible_tiles();
    let lifted = TILE_GRAB.get().filter(|&g| dragging(g) && vis.contains(&g.0)).map(|g| g.0);
    // the dragged tile last, over the others
    for id in vis.iter().copied().filter(|&i| Some(i) != lifted).chain(lifted) {
        let i = id as usize;
        let ((l, t), on) = (drawn[i], states[i]);
        let (glyph, name, sub) = &tiles[i];
        let button = r(l, t, l + TILE.0, t + TILE.1);
        let base = if on { pal().accent } else { rest };
        let ink = if on { on_accent() } else { pal().text };
        if lifted == Some(id) { winrust_common::dwrite::flush_text_frame(); }
        control(dc, button, if over == Some(Act::Tile(id)) { lift(base) } else { base }, sc(8));
        // a list behind it: the right half opens that
        let more = more(id);
        let face = if more.is_some() { RECT { right: (button.left + button.right) / 2, ..button } } else { button };
        if let Some(a) = more {
            let half = RECT { left: face.right, ..button };
            if over == Some(a) { fill(dc, inset(half, 1), lift(base), sc(8)); }
            fill(dc, RECT { left: face.right, top: button.top + 1, right: face.right + 1, bottom: button.bottom - 1 }, mix(base, if on { 0 } else { pal().text }, 0.14), 0);
            SelectObject(dc, f_gs);
            text(dc, "\u{E76C}", half, ink, DT_CENTER);
        }
        if i == 0 {
            wifi_glyph(dc, (face.left + face.right) / 2, (face.top + face.bottom) / 2 - sc(1), sc(16), if signal >= 0 { arcs_lit(signal) } else { 0 }, ink, mix(ink, base, 0.55), if signal < 0 { 1 } else { 0 });
        } else {
            SelectObject(dc, f_glyph);
            text(dc, glyph, face, ink, DT_CENTER);
        }
        if let Some((rc, a)) = vpn_quit_rect(id).filter(|_| lifted != Some(id)) {
            SelectObject(dc, f_gs);
            text(dc, "\u{E711}", rc, if over == Some(a) { pal().text } else { pal().dim }, DT_CENTER);
        }
        // a connected one is called by what it is connected to, as Windows does
        let label = if i <= 1 && on && !sub.is_empty() && (i != 0 || signal >= 0) && sub != t!("Вкл.", "On") { sub } else { name };
        SelectObject(dc, if label.chars().count() > 15 { f_tiny } else { f_small });
        text(dc, label, r(l - 5, t + TILE.1 + 4, l + TILE.0 + 5, t + TILE.1 + 24), pal().text, DT_CENTER | DT_END_ELLIPSIS);
    }
    let hover = |a: Act, rc: RECT| glow(dc, rc.top * 4096 + rc.left + 1_000_000, over == Some(a), rc, pal().bg, pal().hover, sc(8));
    if let Some(rc) = find(Act::BrightSlide) {
        SelectObject(dc, f_glyph);
        text(dc, "\u{E706}", RECT { left: sc(20), right: sc(56), ..rc }, pal().text, DT_CENTER);
        slider(dc, rc, BRIGHT.get() as f32 / 100.0);
    }
    let (vol, muted) = VOL.get();
    let shown = crate::slider::shown_volume((vol, muted));
    if let Some(rc) = find(Act::Mute) {
        hover(Act::Mute, rc);
        SelectObject(dc, f_glyph);
        let glyph = match shown { _ if muted => "\u{E74F}", 0 => "\u{E992}", 1..34 => "\u{E993}", 34..67 => "\u{E994}", _ => "\u{E995}" };
        text(dc, glyph, rc, pal().text, DT_CENTER);
    }
    if let Some(rc) = find(Act::VolSlide) { slider(dc, rc, shown as f32 / 100.0); }
    if let Some(rc) = find(Act::Outputs) {
        hover(Act::Outputs, rc);
        SelectObject(dc, f_glyph);
        text(dc, "\u{F4C3}", rc, pal().text, DT_CENTER);
    }
    let media = crate::quick::MEDIA.lock().unwrap().clone();
    if let (Some(mc), Some(m)) = (quick_media_card(w), media) {
        control(dc, mc, rest, sc(16));
        let at = RECT { left: mc.left + sc(14), top: mc.top + sc(11), right: mc.right - sc(140), bottom: mc.top + sc(30) };
        SelectObject(dc, f_semi);
        text(dc, if m.title.is_empty() { t!("Без названия", "Untitled") } else { &m.title }, at, pal().text, DT_LEFT | DT_END_ELLIPSIS);
        SelectObject(dc, f_small);
        text(dc, &m.artist, RECT { top: at.bottom, bottom: at.bottom + sc(18), ..at }, pal().dim, DT_LEFT | DT_END_ELLIPSIS);
        SelectObject(dc, f_glyph);
        for (rc, a) in rs.iter().copied().filter(|(_, a)| matches!(a, Act::Media(_))) {
            glow(dc, rc.top * 4096 + rc.left + 1_000_000, over == Some(a), rc, rest, lift(rest), sc(8));
            text(dc, match a { Act::Media(0) => "\u{E892}", Act::Media(2) => "\u{E893}", _ if m.playing => "\u{E769}", _ => "\u{E768}" }, rc, pal().text, DT_CENTER);
        }
    }
    strip(dc, r(0, h - QUICK_FOOT, w, h), sc(h - QUICK_FOOT));
    let (pct, ac) = BAT.get();
    if pct >= 0 {
        SelectObject(dc, f_glyph);
        text(dc, if ac { "\u{E83E}" } else { "\u{E83F}" }, r(20, h - 44, 48, h - 4), battery_color(pct, ac, SAVER.load(Relaxed), pal().text), DT_CENTER);
        SelectObject(dc, f_small);
        text(dc, &format!("{pct}%"), r(54, h - 44, 110, h - 4), pal().text, DT_LEFT);
    }
    let gear = Act::Settings("ms-settings:");
    if let Some(rc) = find(gear) {
        if over == Some(gear) { fill(dc, rc, pal().hover, sc(8)); }
        SelectObject(dc, f_glyph);
        text(dc, "\u{E713}", rc, pal().text, DT_CENTER);
    }
}
