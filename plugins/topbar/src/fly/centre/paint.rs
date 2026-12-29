//! The look of the notification centre, after Windows 11's own.
use super::*;
use super::list::{FOOT, PAD, Row, TOP};
use super::mouse::{button, buttons, rules};
use winrust_common::dwrite::draw_text;

const WRAP: u32 = DT_WORDBREAK | DT_NOPREFIX;

/// A small button's ground, lit under the pointer and dimmer while it is held.
unsafe fn plate(dc: HDC, r: RECT, on: bool, base: u32) {
    if on { fill(dc, r, mix(base, pal().text, if crate::material::held(true) { 0.05 } else { 0.08 }), sc(8)); }
}

pub(super) unsafe fn all(c: &mut Surface, cr: RECT, l: &List, over: Option<&Hit>) {
    let (body, semi, small) = (c.font(ui_face(), sc(14), 400), c.font(ui_face(), sc(14), 600), c.font(ui_face(), sc(12), 400));
    let (sign, tiny) = (c.font(i18n::style::icon_face(), sc(16), 400), c.font(i18n::style::icon_face(), sc(12), 400));
    let (dc, bg) = (c.dc, pal().bg);
    SetBkMode(dc, TRANSPARENT as i32);
    crate::material::ground(dc, cr, pal().line, sc(16));
    let old = SelectObject(dc, body);
    // the cards keep to the list: what covered a cut one afterwards would leave its icon black on the glass
    let whole = SaveDC(dc);
    IntersectClipRect(dc, cr.left, sc(head()), cr.right, sc(head()) + l.high);
    for r in l.rows.iter().rev() { // what comes out of a pile is under it
        let mut card = l.card(r);
        if card.bottom <= sc(head()) || card.top >= sc(head()) + l.high { continue; }
        let aside = l.aside(r);
        (card.left, card.right) = (card.left + aside as i32, card.right + aside as i32);
        let gone = (aside / cr.right as f32).clamp(0.0, 1.0); // it fades as it goes
        let Some(n) = l.notes.as_ref().and_then(|v| v.get(r.note)) else { continue };
        row(dc, r, n, card, gone, over, [body, small, tiny]);
    }
    RestoreDC(dc, whole);
    SelectObject(dc, body);
    let (quiet, clear) = buttons(cr.right, !l.rows.is_empty());
    text(dc, title(), RECT { left: sc(17), top: sc(13), right: quiet.left - sc(8), bottom: sc(37) }, pal().text, DT_LEFT);
    let on = crate::quiet::on();
    if on { fill(dc, quiet, pal().accent, sc(8)); } else { plate(dc, quiet, over == Some(&Hit::Quiet), bg); }
    SelectObject(dc, sign);
    text(dc, if on { "\u{F285}" } else { "\u{F2A3}" }, quiet, if on { on_accent() } else { pal().text }, DT_CENTER);
    if on {
        let line = |top: i32| RECT { left: sc(17), top: sc(top), right: cr.right - sc(17), bottom: sc(top + 20) };
        SelectObject(dc, sign);
        text(dc, "\u{F285}", line(59), pal().text, DT_LEFT);
        SelectObject(dc, semi);
        text(dc, t!("Режим «Не беспокоить» включён", "Do not disturb is on", tw: "勿擾模式已開啟"), RECT { left: sc(39), ..line(59) }, pal().text, DT_LEFT);
        SelectObject(dc, body);
        draw_text(dc, t!("Вы увидите баннеры только приоритетных уведомлений и будильников.", "You'll only see banners for priority notifications and alarms.", tw: "您只會看到優先通知和鬧鐘的橫幅。"), RECT { bottom: sc(122), ..line(80) }, mix(pal().text, pal().dim, 0.4), WRAP);
        let (link, at) = (t!("Параметры уведомлений", "Notification settings", tw: "通知設定"), rules(cr.right));
        let ink = if over == Some(&Hit::Rules) { mix(pal().accent, pal().text, 0.3) } else { pal().accent };
        text(dc, link, at, ink, DT_LEFT);
        let wide = winrust_common::dwrite::measure_text(dc, link, 0, 0).0;
        fill(dc, RECT { top: at.bottom - sc(2), right: at.left + wide, bottom: at.bottom - sc(1), ..at }, ink, 0);
    }
    if l.rows.is_empty() {
        SelectObject(dc, body);
        text(dc, empty(l.notes.is_some()), RECT { top: sc(head() + 8), bottom: sc(head() + 40), ..cr }, pal().dim, DT_CENTER);
    } else {
        fill(dc, clear, mix(bg, pal().text, if over != Some(&Hit::Clear) { 0.055 } else if crate::material::held(true) { 0.035 } else { 0.086 }), sc(8));
        SelectObject(dc, small);
        text(dc, t!("Очистить", "Clear all", ar: "مسح الكل", ja: "すべて消去", pt: "Limpar tudo", zh: "全部清除", es: "Borrar todo", de: "Alle löschen", fr: "Tout effacer", tr: "Hepsini temizle", tw: "全部清除", uk: "Очистити", pl: "Wyczyść wszystko"), clear, pal().text, DT_CENTER);
    }
    if let Some(t) = l.thumb().filter(|_| over.is_some()) {
        let wide = if over == Some(&Hit::Thumb) { sc(6) } else { sc(2) };
        fill(dc, RECT { left: t.right - wide, ..t }, mix(bg, pal().text, 0.45), wide);
    }
    SelectObject(dc, old);
}

#[allow(clippy::too_many_arguments)]
unsafe fn row(dc: HDC, r: &Row, n: &Note, card: RECT, gone: f32, over: Option<&Hit>, [body, small, tiny]: [HFONT; 3]) {
    let bg = pal().bg;
    let ink = |c: u32| mix(c, bg, gone);
    let inside = matches!(over, Some(Hit::Card(k) | Hit::Away(k)) if *k == r.key) || matches!(over, Some(Hit::More(k)) if *k == r.key);
    let glyph = |i: i32, g: &str, lit: bool, base: u32| {
        plate(dc, button(card, i), lit, base);
        SelectObject(dc, tiny);
        text(dc, g, button(card, i), ink(pal().text), DT_CENTER);
    };
    let away = over == Some(&Hit::Away(r.key.clone()));
    if let Key::App(app) = &r.key {
        let mut x = card.left + sc(12);
        if !n.aumid.is_empty() {
            let ic = draw::cached_icon(&wide(&format!("shell:AppsFolder\\{}", n.aumid)), sc(16));
            if !ic.is_null() {
                crate::mac::draw_icon(dc, ic, x as f32, (card.top + sc(12)) as f32, sc(16) as f32, 0.0);
                x += sc(23);
            }
        }
        let lit = inside || over == Some(&Hit::Options);
        SelectObject(dc, small);
        text(dc, if n.app.is_empty() { app } else { &n.app }, RECT { left: x, top: card.top + sc(8), right: button(card, 1).left - sc(4), bottom: card.top + sc(31) }, ink(pal().text), DT_LEFT);
        if lit {
            glyph(0, "\u{E711}", away, bg);
            glyph(1, "\u{E712}", over == Some(&Hit::Options), bg);
        }
        return;
    }
    let closed = r.many > 0 && !r.open;
    let light = style().light();
    let rest = mix(bg, if light { 0x00FF_FFFF } else { pal().text }, if light { 0.7 } else { 0.035 });
    let lit = matches!(over, Some(Hit::Card(k)) if *k == r.key);
    let held = crate::material::held(true);
    let face = if !lit { rest } else if held { mix(bg, rest, 0.6) } else { mix(rest, pal().text, if light { 0.035 } else { 0.02 }) };
    if light { fill(dc, card, ink(mix(bg, pal().text, 0.09)), sc(8)); }
    fill(dc, if light { RECT { left: card.left + 1, top: card.top + 1, right: card.right - 1, bottom: card.bottom - 1 } } else { card }, ink(face), sc(8));
    let (left, right) = (card.left + sc(PAD), card.right - sc(PAD));
    SelectObject(dc, small);
    text(dc, &n.time, RECT { left, top: card.top + sc(5), right: button(card, 1).left, bottom: card.top + sc(29) }, ink(pal().text), DT_LEFT);
    let fold = r.more || r.many > 0;
    if inside { glyph(0, "\u{E711}", away, face); }
    if inside && fold || r.many > 0 && r.open {
        glyph(1, if r.open { "\u{E70E}" } else { "\u{E70D}" }, matches!(over, Some(Hit::More(_))) && inside, face);
    }
    let y = card.top + sc(TOP);
    SelectObject(dc, body);
    draw_text(dc, &r.title.0, RECT { left, top: y, right, bottom: y + r.title.1 }, ink(pal().text), WRAP);
    let y = y + r.title.1;
    draw_text(dc, &r.text.0, RECT { left, top: y, right, bottom: y + r.text.1 }, ink(pal().text), WRAP);
    if closed {
        SelectObject(dc, small);
        let more = r.many - 1;
        let words = if more == 1 { t!("Ещё 1 уведомление", "+1 notification", tw: "還有 1 則通知").to_string() } else { tf!("Ещё уведомлений: {}", "+{} notifications", tw: "還有 {} 則通知", more) };
        let wide = (winrust_common::dwrite::measure_text(dc, &words, 0, 0).0 + sc(16)).max(sc(110));
        let foot = RECT { left, top: card.bottom - sc(FOOT), right: (left + wide).min(right), bottom: card.bottom - sc(12) };
        fill(dc, foot, ink(mix(face, pal().text, if !lit { 0.06 } else if held { 0.045 } else { 0.08 })), sc(8));
        text(dc, &words, foot, ink(pal().text), DT_CENTER);
    }
}

/// What an empty list says; `known`: Windows lets us read it.
fn empty(known: bool) -> &'static str {
    if known { t!("Новых уведомлений нет", "No new notifications", ar: "لا توجد إشعارات جديدة", ja: "新しい通知はありません", pt: "Nenhuma notificação nova", zh: "没有新通知", es: "No hay notificaciones nuevas", de: "Keine neuen Benachrichtigungen", fr: "Aucune nouvelle notification", tr: "Yeni bildirim yok", tw: "沒有新通知", uk: "Нових сповіщень немає", pl: "Brak nowych powiadomień") } else { t!("Windows не отдаёт уведомления", "Windows does not share notifications", ar: "لا يشارك Windows الإشعارات", ja: "Windows が通知を共有していません", pt: "O Windows não compartilha as notificações", zh: "Windows 未提供通知", es: "Windows no comparte las notificaciones", de: "Windows gibt keine Benachrichtigungen weiter", fr: "Windows ne partage pas les notifications", tr: "Windows bildirimleri paylaşmıyor", tw: "Windows 未提供通知", uk: "Windows не передає сповіщення", pl: "Windows nie udostępnia powiadomień") }
}
