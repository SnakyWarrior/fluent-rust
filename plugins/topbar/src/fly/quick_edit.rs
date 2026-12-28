//! Choosing the buttons of the quick settings, as Windows 11 does: the pencil in the foot puts a pin on every button, a click takes the
//! button away, and those that are away wait under "Add". They can be dragged to another place all along. What is away is kept
//! beside the order, as `x5`, which an older version reads past.

use super::*;

const HEAD: i32 = 30;
/// The brightness slider, chosen like a button; its bit is past the tiles'.
const BRIGHTNESS: u8 = 15;
const ROW: i32 = 48;

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static AWAY: Cell<Option<u16>> = const { Cell::new(None) }; // a bit per tile
}

pub(super) fn on() -> bool { ON.get() }
pub(super) fn done() { ON.set(false); }

fn parse(s: &str) -> u16 {
    s.split_whitespace().filter_map(|w| w.strip_prefix('x')?.parse::<u8>().ok()).filter(|&i| i < TILES || i == BRIGHTNESS).fold(0, |m, i| m | 1 << i)
}

fn away() -> u16 {
    if !crate::fluent() { return 0; }
    AWAY.get().unwrap_or_else(|| {
        let m = parse(&std::fs::read_to_string(order_file()).unwrap_or_default());
        AWAY.set(Some(m));
        m
    })
}

pub(super) fn is_away(id: u8) -> bool { away() >> id & 1 == 1 }

/// What the order's file says of the tiles that are away.
pub(super) fn written() -> String { (0..=BRIGHTNESS).filter(|&i| is_away(i)).map(|i| format!(" x{i}")).collect() }

/// The slider under the volume: only for a display that lets its brightness be set.
pub(super) fn bright_shown() -> bool { BRIGHT.get() >= 0 && !is_away(BRIGHTNESS) }

/// The tiles this PC can show that were taken away.
fn spare() -> Vec<u8> { possible_tiles().into_iter().filter(|&i| is_away(i)).collect() }

fn shown_h() -> i32 { let n = visible_tiles().len(); if n == 0 { 0 } else { pager::DY * tile_rows_for(n) } }

/// How much the panel grows for what can be added.
pub(super) fn extra_h() -> i32 {
    if !on() { return 0; }
    spare_h() + if BRIGHT.get() >= 0 { ROW } else { 0 }
}

fn spare_h() -> i32 { let n = spare().len(); if n == 0 { 0 } else { HEAD + pager::DY * tile_rows_for(n) } }

fn spare_slot(p: usize) -> (i32, i32) { let (x, y) = quick_slot(p); (x, y + shown_h() + HEAD) }

/// Everything to click while choosing: the tiles, those to add and "Done".
pub(super) fn rects(w: i32, h: i32) -> Vec<(RECT, Act)> {
    let mut v: Vec<(RECT, Act)> = visible_tiles().into_iter().filter_map(|i| Some((tile_rect(i)?, Act::Tile(i)))).collect();
    v.extend(spare().into_iter().enumerate().map(|(p, i)| { let (x, y) = spare_slot(p); (r(x, y, x + TILE.0, y + TILE_H), Act::QuickAdd(i)) }));
    if BRIGHT.get() >= 0 {
        let y = 24 + shown_h() + spare_h();
        v.push((r(24, y, w - 24, y + 40), Act::QuickAdd(BRIGHTNESS)));
    }
    v.push((r(w - 116, h - 40, w - 20, h - 8), Act::QuickEdit));
    v
}

/// Takes the tile away or brings it back, last of all.
pub(super) fn set(id: u8, gone: bool) {
    if id == BRIGHTNESS {
        AWAY.set(Some(away() ^ 1 << id));
        return set_order(order());
    }
    let mut o = order().to_vec();
    if !gone {
        o.retain(|&i| i != id);
        o.push(id);
    }
    AWAY.set(Some(if gone { away() | 1 << id } else { away() & !(1 << id) }));
    set_order(std::array::from_fn(|i| o[i]));
    if let Some((x, y)) = tile_at(id) {
        let mut at = TILE_POS.get();
        at[id as usize] = (x as f32, y as f32);
        TILE_POS.set(at);
    }
}

pub(super) unsafe fn toggle() { ON.set(!ON.get()); }

/// The mark in a tile's corner: `add` a plus, else a pin being taken out.
pub(super) unsafe fn badge(dc: HDC, (l, t): (i32, i32), add: bool, over: bool, font: HFONT) {
    let rc = r(l + TILE.0 - 15, t - 7, l + TILE.0 + 7, t + 15);
    winrust_common::dwrite::flush_text_frame();
    fill(dc, rc, mix(pal().bg, pal().text, 0.3), rc.right - rc.left);
    fill(dc, draw::inset(rc, 1), if over { pal().accent } else { mix(pal().bg, pal().text, 0.12) }, rc.right - rc.left);
    SelectObject(dc, font);
    text(dc, if add { "\u{E710}" } else { "\u{E77A}" }, rc, if over { on_accent() } else { pal().text }, DT_CENTER);
}

/// The tiles that can be added, under their header, and the button that ends the choosing.
pub(super) unsafe fn paint(dc: HDC, rs: &[(RECT, Act)], faces: &[(&'static str, String, String)], [f_small, f_glyph, f_semi, f_mark]: [HFONT; 4]) {
    let over = OVER.get();
    let look = |a: Act| { let o = over == Some(a); winrust_common::style::control_fill(pal().bg, style().light(), o, crate::material::held(o)) };
    let mut headed = false;
    for &(rc, a) in rs {
        match a {
            Act::QuickAdd(BRIGHTNESS) => {
                let gone = is_away(BRIGHTNESS);
                draw::pages::fluent::control(dc, rc, look(a), sc(8));
                let ink = if gone { pal().dim } else { pal().text };
                SelectObject(dc, f_glyph);
                text(dc, "\u{E706}", RECT { left: rc.left + sc(8), right: rc.left + sc(44), ..rc }, ink, DT_CENTER);
                SelectObject(dc, f_small);
                text(dc, t!("Яркость", "Brightness", tw: "亮度", ja: "明るさ", zh: "亮度", de: "Helligkeit", fr: "Luminosité", es: "Brillo", pt: "Brilho"), RECT { left: rc.left + sc(52), ..rc }, ink, DT_LEFT);
                badge(dc, (240, 24 + shown_h() + spare_h()), gone, over == Some(a), f_mark);
            }
            Act::QuickAdd(i) => {
                if !headed {
                    SelectObject(dc, f_semi);
                    let y = 24 + shown_h();
                    text(dc, t!("Добавить", "Add", tw: "新增", ja: "追加", zh: "添加", de: "Hinzufügen", fr: "Ajouter", es: "Agregar", pt: "Adicionar"), r(24, y - 4, 336, y + HEAD - 10), pal().text, DT_LEFT);
                    headed = true;
                }
                let button = RECT { bottom: rc.top + sc(TILE.1), ..rc };
                let (glyph, name, _) = &faces[i as usize];
                draw::pages::fluent::control(dc, button, look(a), sc(8));
                SelectObject(dc, f_glyph);
                text(dc, glyph, button, pal().text, DT_CENTER);
                SelectObject(dc, f_small);
                text(dc, name, RECT { left: rc.left - sc(5), top: button.bottom + sc(7), right: rc.right + sc(5), bottom: button.bottom + sc(27) }, pal().dim, DT_CENTER | DT_END_ELLIPSIS);
                let p = rs.iter().filter(|x| matches!(x.1, Act::QuickAdd(_))).position(|x| x.1 == a).unwrap_or(0);
                badge(dc, spare_slot(p), true, over == Some(a), f_mark);
            }
            Act::QuickEdit => {
                draw::pages::fluent::control(dc, rc, look(a), sc(8));
                SelectObject(dc, f_small);
                text(dc, t!("Готово", "Done", tw: "完成", ja: "完了", zh: "完成", de: "Fertig", fr: "Terminé", es: "Listo", pt: "Concluído"), rc, pal().text, DT_CENTER);
            }
            _ => {}
        }
    }
}

/// `topbar --preview quick-edit`: the choosing with two tiles away; nothing is written.
pub(crate) fn preview() {
    AWAY.set(Some(1 << 5 | 1 << 8));
    ON.set(true);
}

#[cfg(test)]
#[test]
fn what_is_away_is_read_beside_the_order() {
    assert_eq!(parse("3 1 x5 0 x11 x40 xq 5 x15 x13"), 1 << 5 | 1 << 11 | 1 << BRIGHTNESS);
    assert_eq!(parse_order("3 1 x5 x0")[..3], [3, 1, 0], "the marks are not places");
}
