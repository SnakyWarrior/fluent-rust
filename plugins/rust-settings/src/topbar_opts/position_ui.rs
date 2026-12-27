//! Clickable 4-card Taskbar position picker (Bottom, Top, Left, Right).

use crate::*;
use winrust_common::style as st;

fn pos_card_x(i: usize, left: i32, right: i32, dpi: i32) -> (i32, i32) {
    let p = |v: i32| v * dpi / 96;
    let gap = p(14);
    let cw = ((right - left - p(32) - gap * 3) / 4).clamp(p(64), p(132));
    let x = left + p(16) + i as i32 * (cw + gap);
    (x, x + cw)
}

pub(crate) fn pick_position(x: i32, left: i32, right: i32, dpi: i32) {
    if let Some(i) = (0..4).find(|&i| { let (a, b) = pos_card_x(i, left, right, dpi); x >= a && x < b }) {
        look::choose(0, i);
    }
}

pub(crate) unsafe fn paint_position(dc: HDC, ink: &mut Ink, r: RECT, t: &Theme, dpi: i32) {
    let p = |v: i32| v * dpi / 96;
    let rd = |v: i32| if t.square { 0 } else { p(v) };
    let cur = [st::Side::Bottom, st::Side::Top, st::Side::Left, st::Side::Right]
        .iter().position(|&s| s == if st::tiling_top() { st::Side::Top } else { st::side() }).unwrap_or(0);
    let names = [
        t!("Снизу", "Bottom", ar: "الأسفل", ja: "下", pt: "Embaixo", zh: "底部", es: "Abajo", de: "Unten", fr: "Bas", tr: "Alt", tw: "底部", ko: "아래", uk: "Знизу", pl: "Dół"),
        t!("Сверху", "Top", ar: "الأعلى", ja: "上", pt: "Em cima", zh: "顶部", es: "Arriba", de: "Oben", fr: "Haut", tr: "Üst", tw: "頂端", ko: "위", uk: "Зверху", pl: "Góra"),
        t!("Слева", "Left", ar: "اليسار", ja: "左", pt: "Esquerda", zh: "左侧", es: "Izquierda", de: "Links", fr: "Gauche", tr: "Sol", tw: "左側", ko: "왼쪽", uk: "Ліворуч", pl: "Lewo"),
        t!("Справа", "Right", ar: "اليمين", ja: "右", pt: "Direita", zh: "右侧", es: "Derecha", de: "Rechts", fr: "Droite", tr: "Sağ", tw: "右側", ko: "오른쪽", uk: "Праворуч", pl: "Prawo"),
    ];
    let scr_bg = if t.light { mix(t.bg, rgb(255, 255, 255), 0.7) } else { rgb(8, 10, 14) };
    let strip_col = if t.light { mix(t.bg, t.fg, 0.14) } else { rgb(36, 40, 48) };
    let dot_col = if t.light { mix(t.fg, t.card, 0.35) } else { rgb(175, 182, 196) };
    let idle_bd = mix(t.fg, t.card, 0.72);
    for (i, &name) in names.iter().enumerate() {
        let (x0, x1) = pos_card_x(i, r.left, r.right, dpi);
        let mon = RECT { left: x0, top: r.top + p(12), right: x1, bottom: r.top + p(76) };
        let sel = i == cur;
        let b = p(if sel { 2 } else { 1 });
        let inner = RECT { left: mon.left + b, top: mon.top + b, right: mon.right - b, bottom: mon.bottom - b };
        let (bar, horiz) = match i {
            0 => (RECT { top: inner.bottom - p(12), ..inner }, true),
            1 => (RECT { bottom: inner.top + p(12), ..inner }, true),
            2 => (RECT { right: inner.left + p(13), ..inner }, false),
            _ => (RECT { left: inner.right - p(13), ..inner }, false),
        };
        unsafe {
            glass::with_canvas(dc, |g| {
                glass::fill_rounded_on(g, mon, if sel { t.accent } else { idle_bd }, 1.0, rd(14));
                glass::fill_rounded_on(g, inner, scr_bg, 1.0, rd(11));
                glass::fill_rounded_on(g, bar, strip_col, 0.96, rd(6));
                let (d, gap) = (p(4), p(3));
                let span = d * 5 + gap * 4;
                for k in 0..5 {
                    let dot = if horiz {
                        let dx = (bar.left + bar.right - span) / 2 + k * (d + gap);
                        let dy = (bar.top + bar.bottom - d) / 2;
                        RECT { left: dx, top: dy, right: dx + d, bottom: dy + d }
                    } else {
                        let dx = (bar.left + bar.right - d) / 2;
                        let dy = (bar.top + bar.bottom - span) / 2 + k * (d + gap);
                        RECT { left: dx, top: dy, right: dx + d, bottom: dy + d }
                    };
                    glass::fill_rounded_on(g, dot, dot_col, 0.92, rd(d));
                }
            });
            ink.body(12.5, name, RECT { left: x0, top: mon.bottom + p(4), right: x1, bottom: r.bottom - p(4) }, if sel { t.fg } else { t.dim }, DT_CENTER);
        }
    }
}

/// 0 Restart, 1 Hibernate, 2 Shut down, by the number the bar reads (`pill_keys` in topbar's power/actions.rs).
pub(super) const POWER_ORDERS: [[u8; 3]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 1, 0], [2, 0, 1]];

const POWER_FILE: &str = "topbar-power-order.txt";

/// The chosen order, or the style's own while there is none: Windows 11 has Shut down above Restart.
pub(super) fn power_order() -> u32 { super::read_opt(POWER_FILE).min(5) }

pub(super) fn set_power_order(order: u32) { super::write_opt(POWER_FILE, order, 0); }

/// The buttons this PC has, in order: Hibernate only where Windows can do it.
fn shown_power(order: u32, hibernate: bool) -> Vec<u8> {
    POWER_ORDERS[order.min(5) as usize].into_iter().filter(|&id| hibernate || id != 1).collect()
}

fn hibernates() -> bool {
    static CAN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CAN.get_or_init(winrust_common::power::can_hibernate)
}

/// The order after a click on button `slot` of the shown ones: it changes places with the one after it.
pub(super) fn shift_power_order(order_id: u32, slot: usize, hibernate: bool) -> u32 {
    let mut seq = POWER_ORDERS[order_id.min(5) as usize];
    let shown = shown_power(order_id, hibernate);
    let s = slot.min(shown.len() - 1);
    let at = |id: u8| seq.iter().position(|&x| x == id).unwrap_or(0);
    let (a, b) = (at(shown[s]), at(shown[(s + 1) % shown.len()]));
    seq.swap(a, b);
    POWER_ORDERS.iter().position(|o| *o == seq).unwrap_or(0) as u32
}

const PILL_W: i32 = 116;
const PILL_GAP: i32 = 8;

/// Button `at` of `n` (a fraction while it slides), as high as Windows' buttons.
fn power_pill_rect(at: f32, n: usize, inner_right: i32, r: RECT, dpi: i32) -> RECT {
    let p = |v: i32| v * dpi / 96;
    let (n, mid) = (n as i32, (r.top + r.bottom) / 2);
    let left = inner_right - p(PILL_W * n + PILL_GAP * (n - 1)) + (at * p(PILL_W + PILL_GAP) as f32).round() as i32;
    RECT { left, top: mid - p(16), right: left + p(PILL_W), bottom: mid + p(16) }
}

pub(crate) fn click_power_order(x: i32, right: i32, dpi: i32) {
    let p = |v: i32| v * dpi / 96;
    let r = RECT { left: 0, top: 0, right: 0, bottom: p(SLOT_H) };
    let n = shown_power(0, hibernates()).len();
    if let Some(slot) = (0..n).find(|&i| { let pr = power_pill_rect(i as f32, n, right - p(16), r, dpi); x >= pr.left && x < pr.right }) {
        set_power_order(shift_power_order(power_order(), slot, hibernates()));
    }
}

pub(crate) unsafe fn paint_power_order(dc: HDC, ink: &mut Ink, r: RECT, t: &Theme, dpi: i32) {
    let p = |v: i32| v * dpi / 96;
    let rd = |v: i32| if t.square { 0 } else { p(v) };
    let inner = RECT { left: r.left + p(56), right: r.right - p(16), ..r };
    let seq = shown_power(power_order(), hibernates());
    let first_pr = power_pill_rect(0.0, seq.len(), inner.right, r, dpi);
    let lr = RECT { left: inner.left, right: (first_pr.left - p(10)).max(inner.left), ..inner };
    let title = t!("Порядок кнопок питания", "Power button order", tw: "電源按鈕順序", zh: "电源按钮顺序", es: "Orden de los botones de energía", uk: "Порядок кнопок живлення", ar: "ترتيب أزرار الطاقة", fr: "Ordre des boutons d’alimentation", de: "Reihenfolge der Ein/Aus-Schaltflächen", tr: "Güç düğmelerinin sırası", pl: "Kolejność przycisków zasilania");
    let hint = t!("В Пуске и на панели. Нажмите кнопку, чтобы сдвинуть", "In Start and on the bar. Click a button to move it on", tw: "在開始功能表和工作列上。按一下按鈕即可移動");
    let faces = [
        ("\u{E777}", t!("Перезагр.", "Restart", ar: "إعادة التشغيل", zh: "重启", tw: "重新啟動", es: "Reiniciar", ja: "再起動", pt: "Reiniciar", uk: "Перезагр.", fr: "Redémarrer", de: "Neu starten", tr: "Y. başlat", pl: "Uruchom ponownie")),
        ("\u{E823}", t!("Гибернац.", "Hibernate", ar: "الإسبات", zh: "休眠", tw: "休眠", es: "Hibernar", ja: "休止状態", pt: "Hibernar", uk: "Гібернац.", fr: "Hiberner", de: "Ruhezust.", tr: "Beklet", pl: "Hibernuj")),
        ("\u{E7E8}", t!("Выключ.", "Shut down", ar: "إيقاف التشغيل", zh: "关机", tw: "關機", es: "Apagar", ja: "終了", pt: "Desligar", uk: "Вимкнути", fr: "Arrêter", de: "Ausschalten", tr: "Kapat", pl: "Zamknij system")),
    ];
    let pill_bg = if t.light { mix(t.card, t.fg, 0.08) } else { mix(t.card, t.fg, 0.12) };
    let pill_bd = mix(t.fg, t.card, 0.65);
    let mut items: Vec<(u8, bool, RECT)> = seq.iter().map(|&id| {
        let target = seq.iter().position(|&x| x == id).unwrap_or(0) as f32;
        let cur = fx::FX.with_borrow_mut(|f| f.preview(8 + id as usize, target, 18.0));
        (id, (cur - target).abs() > 0.02, power_pill_rect(cur, seq.len(), inner.right, r, dpi))
    }).collect();
    // Draw moving pills last so a sliding pill passes in front cleanly.
    items.sort_by_key(|x| x.1);
    unsafe {
        ink.icon(20.0, "\u{E7E8}", RECT { left: r.left + p(14), right: r.left + p(38), ..r }, t.fg, DT_CENTER);
        draw::row_label(ink, title, Some(hint), r, lr, t.fg, t.dim, &p);
        glass::with_canvas(dc, |g| {
            for &(_, moving, pr) in &items {
                let bd = if moving { mix(pill_bd, t.accent, 0.65) } else { pill_bd };
                glass::fill_rounded_on(g, pr, bd, if moving { 0.85 } else { 0.55 }, rd(8));
                glass::fill_rounded_on(g, RECT { left: pr.left + 1, top: pr.top + 1, right: pr.right - 1, bottom: pr.bottom - 1 }, pill_bg, 0.96, rd(6));
            }
        });
        for (id, _, pr) in items {
            let (glyph, lbl) = faces[id as usize];
            ink.icon(14.0, glyph, RECT { left: pr.left + p(10), right: pr.left + p(28), ..pr }, t.fg, DT_CENTER);
            ink.body(14.0, lbl, RECT { left: pr.left + p(34), right: pr.right - p(6), ..pr }, t.fg, DT_LEFT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_order_pills_cycle_cleanly() {
        let shift_power_order = |order, slot| super::shift_power_order(order, slot, true);
        assert_eq!(shift_power_order(0, 0), 2); // [R,H,S] -> [H,R,S]
        assert_eq!(shift_power_order(0, 1), 1); // [R,H,S] -> [R,S,H]
        assert_eq!(shift_power_order(0, 2), 4); // [R,H,S] -> [S,H,R]
        assert_eq!(shift_power_order(4, 1), 5); // [S,H,R] -> [S,R,H]
    }

    #[test]
    fn without_hibernate_every_click_changes_what_is_seen() {
        for order in 0..6 {
            for slot in 0..2 {
                let (was, now) = (shown_power(order, false), shown_power(super::shift_power_order(order, slot, false), false));
                assert_eq!([now[1], now[0]], [was[0], was[1]]);
            }
        }
    }
}
