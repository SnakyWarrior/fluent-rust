//! Painting Home.

use super::*;
use std::sync::Arc;

pub(crate) fn connected_text() -> &'static str {
    t!("Подключено", "Connected", ar: "متصل", ja: "接続済み", pt: "Conectado", zh: "已连接", cs: "Připojeno", es: "Conectado", de: "Verbunden", fr: "Connecté", tr: "Bağlı", tw: "已連線", ko: "연결됨", uk: "Підключено", pl: "Połączono")
}

fn checked_text(days: Option<i64>) -> String {
    match days {
        None => t!("Проверить обновления", "Check for updates", tw: "檢查更新").into(),
        Some(0) => t!("Последняя проверка: сегодня", "Last checked: today", tw: "上次檢查：今天").into(),
        Some(1) => t!("Последняя проверка: вчера", "Last checked: yesterday", tw: "上次檢查：昨天").into(),
        Some(n) => tf!("Последняя проверка: {} дн. назад", "Last checked: {} days ago", tw: "上次檢查：{} 天前", n),
    }
}

pub(crate) unsafe fn paint(mem: HDC, a: &App, t: &Theme, cw: i32, ch: i32, scroll: i32, ink: &mut Ink) {
    let p = |v: i32| v * a.dpi / 96;
    let rd = |v: i32| if t.square { 0 } else { p(v) };
    let lay = geometry(cw, a.dpi);
    let snap = SNAP.with_borrow(Arc::clone);
    let lit_k = fx::FX.with_borrow_mut(|f| f.row_hover(a.hover));
    let on = |r: &RECT| place(r, cw, a.dpi, scroll);
    let visible = |r: &RECT| r.bottom > p(HEAD) && r.top < ch;
    let link = if t.light || t.themed { t.accent } else { mix(t.accent, rgb(255, 255, 255), 0.4) };
    let line = |r: RECT, top: i32, h: i32| RECT { top: r.top + p(top), bottom: r.top + p(top + h), ..r };
    unsafe {
        // the PC
        let screen = on(&RECT { left: 0, top: 0, right: 120, bottom: 68 });
        let (name, model) = state::pc();
        if visible(&screen) {
            let (path, stamp) = backdrop::still();
            shape(mem, screen, rgb(0, 0, 0), rd(10));
            winrust_common::style::keep_opaque(screen, rd(10));
            draw::picture_soon(mem, inset(screen, p(4)), rd(6), true, t.card, (path.as_deref(), stamp));
            let to = RECT { left: screen.right + p(16), right: on(&lay.parts[1].1).left - p(12), ..screen };
            let to = if to.right < to.left + p(80) { RECT { right: col(cw, a.dpi).1, ..to } } else { to };
            ink.bold(18.0, name, line(to, 4, 24), t.fg, DT_LEFT);
            ink.body(13.0, model, line(to, 29, 18), t.fg, DT_LEFT);
        }
        glass::with_canvas(mem, |g| {
            for c in lay.cards.iter().map(on).filter(visible) {
                glass::card(g, c, t, rd(28));
            }
        });
        let title = |ink: &mut Ink, c: &RECT, s: &str| {
            let c = on(c);
            ink.bold(20.0, s, RECT { left: c.left + p(22), right: c.right - p(16), ..line(c, 24, 30) }, t.fg, DT_LEFT);
        };
        title(ink, &lay.cards[0], t!("Рекомендуемые параметры", "Recommended settings", tw: "建議的設定"));
        let c = on(&lay.cards[0]);
        ink.body(14.0, t!("Часто используемые параметры", "Commonly used settings", tw: "常用的設定"), RECT { left: c.left + p(22), right: c.right - p(16), ..line(c, 62, 22) }, t.dim, DT_LEFT);
        title(ink, &lay.cards[1], t!("Персонализация устройства", "Personalize your device", tw: "個人化您的裝置"));
        let shown = backdrop::still().0;
        for (i, (part, r)) in lay.parts.iter().enumerate() {
            let r = on(r);
            if !visible(&r) {
                continue;
            }
            let lit = if a.hover == Some(i) { lit_k } else { 0.0 };
            // a line of a card: its separator and its light
            let row = |edge: bool| glass::with_canvas(mem, |g| {
                if edge { glass::winui::line(g, r, t); }
                glass::fill_rounded_on(g, RECT { top: r.top + 1, ..r }, t.fg, 0.03 * lit, rd(8));
            });
            let chevron = |ink: &mut Ink| ink.icon(13.0, "\u{E76C}", RECT { right: r.right - p(24), ..r }, t.fg, DT_RIGHT);
            match *part {
                Part::Rename => ink.body(14.0, t!("Переименовать", "Rename", tw: "重新命名"), r, mix(link, t.fg, 0.35 * lit), DT_LEFT),
                Part::Net | Part::Update => {
                    glass::with_canvas(mem, |g| glass::fill_rounded_on(g, r, t.fg, 0.05 * lit, rd(8)));
                    let side = RECT { left: r.left + p(8), right: r.left + p(32), ..r };
                    let (name, sub) = if *part == Part::Update {
                        glass::with_canvas(mem, |g| sidebar::group_icon(g, groups::of(WU_PAGE), RECT { left: side.left + p(2), top: (r.top + r.bottom) / 2 - p(10), right: side.left + p(22), bottom: (r.top + r.bottom) / 2 + p(10) }));
                        (a.pages[WU_PAGE].title.clone(), checked_text(snap.days))
                    } else {
                        let glyph = match &snap.net { Some(n) if n.wifi => "\u{E701}", Some(_) => "\u{E839}", None => "\u{EB55}" };
                        ink.icon(20.0, glyph, side, if snap.net.is_some() { t.accent } else { t.dim }, DT_CENTER);
                        match &snap.net {
                            Some(n) => (n.name.clone(), if n.good { connected_text() } else { t!("Без доступа к Интернету", "No internet", tw: "沒有網際網路") }.into()),
                            None => (a.pages[NET_PAGE].title.clone(), t!("Не подключено", "Not connected", tw: "未連線").into()),
                        }
                    };
                    let to = RECT { left: r.left + p(44), right: r.right - p(2), ..r };
                    ink.bold(14.0, &name, line(to, 7, 20), t.fg, DT_LEFT);
                    ink.body(12.0, &sub, line(to, 28, 18), t.dim, DT_LEFT);
                }
                Part::Often(k) => {
                    row(true);
                    let page = OFTEN[k];
                    ink.icon(20.0, glyphs::page(page), RECT { left: r.left + p(24), right: r.left + p(48), ..r }, t.fg, DT_CENTER);
                    ink.body(14.0, &a.pages[page].title, RECT { left: r.left + p(66), right: r.right - p(44), ..r }, t.fg, DT_LEFT);
                    chevron(ink);
                }
                Part::Theme(k) => {
                    let Some(x) = themes::list().get(k) else { continue };
                    draw::picture_soon(mem, r, rd(8), false, t.card, (Some(&x.picture), None));
                    glass::with_canvas(mem, |g| {
                        let c = RECT { left: r.right - p(46), top: r.bottom - p(46), right: r.right - p(4), bottom: r.bottom - p(4) };
                        glass::fill_rounded_on(g, c, themes::card(x), 1.0, rd(8));
                        glass::fill_rounded_on(g, RECT { left: c.left + p(10), top: c.bottom - p(16), right: c.right - p(10), bottom: c.bottom - p(8) }, x.accent, 1.0, rd(4));
                        if themes::current(x, shown.as_deref()) { glass::outline(g, r, t.accent, 1.0, p(2).max(2) as f32, rd(8)); }
                        glass::outline(g, r, t.fg, 0.75 * lit, 1.0, rd(8));
                    });
                }
                Part::Mode => {
                    row(true);
                    let f = mode_field(r, a.dpi);
                    glass::with_canvas(mem, |g| glass::field(g, f, t, rd(8), lit));
                    ink.icon(20.0, knobs::MODE.glyph, RECT { left: r.left + p(24), right: r.left + p(48), ..r }, t.fg, DT_CENTER);
                    ink.body(14.0, t!("Цветовой режим", "Color mode", tw: "色彩模式"), RECT { left: r.left + p(66), right: f.left - p(8), ..r }, t.fg, DT_LEFT);
                    ink.body(14.0, &knobs::MODE.text(), RECT { left: f.left + p(12), right: f.right - p(28), ..f }, t.fg, DT_LEFT);
                    ink.icon(12.0, "\u{E70D}", RECT { right: f.right - p(11), ..f }, t.dim, DT_RIGHT);
                }
                Part::More => {
                    row(true);
                    ink.body(14.0, t!("Другие фоны, цвета и темы", "Browse more backgrounds, colors, and themes", tw: "瀏覽更多背景、色彩和佈景主題"), RECT { left: r.left + p(24), right: r.right - p(44), ..r }, t.fg, DT_LEFT);
                    chevron(ink);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_check_is_told_in_days() {
        assert_eq!(checked_text(Some(31)), "Последняя проверка: 31 дн. назад");
        assert_ne!(checked_text(Some(0)), checked_text(Some(1)));
    }
}
