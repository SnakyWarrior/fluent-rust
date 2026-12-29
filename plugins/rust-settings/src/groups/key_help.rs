//! Accessibility › Keyboard and Mouse: sticky keys, filter keys, toggle keys and mouse keys, each with what Windows offers inside it.

use super::*;
use folds::card;
use knobs::{Choice, hint, switch};
use std::ffi::c_void;

const KEEP: u32 = SPIF_UPDATEINIFILE | SPIF_SENDCHANGE;

/// The four share their layout: a size, then the flags, whose first bit is "on"; filter keys and mouse keys have numbers after them.
fn read<const GET: u32>() -> Option<[u32; 7]> {
    let size = match GET { SPI_GETFILTERKEYS => 24, SPI_GETMOUSEKEYS => 28, _ => 8 };
    let mut v = [0u32; 7];
    v[0] = size;
    (unsafe { SystemParametersInfoW(GET, size, v.as_mut_ptr() as *mut c_void, 0) } != 0).then_some(v)
}
fn write<const SET: u32>(mut v: [u32; 7]) { unsafe { SystemParametersInfoW(SET, v[0], v.as_mut_ptr() as *mut c_void, KEEP) }; }

fn has<const GET: u32, const BIT: u32>() -> Option<bool> { read::<GET>().map(|v| v[1] & BIT != 0) }
fn flip<const GET: u32, const SET: u32, const BIT: u32>() { if let Some(mut v) = read::<GET>() { v[1] ^= BIT; write::<SET>(v); } }

macro_rules! bit { ($label:expr, $get:ident, $set:ident, $bit:literal) => { switch($label, has::<$get, $bit>, flip::<$get, $set, $bit>, "\u{E765}") } }

/// Bits of the flags that mean the same in all four.
fn shortcut() -> &'static str { t!("Включать сочетанием клавиш", "Keyboard shortcut", tw: "鍵盤快速鍵") }
fn tray() -> &'static str { t!("Значок на панели задач", "Show its icon on the taskbar", tw: "在工作列上顯示圖示") }

const WAITS: [u32; 6] = [0, 300, 500, 700, 1000, 2000];
fn waits() -> Vec<String> { WAITS.iter().map(|&ms| if ms == 0 { t!("Выключено", "Off", tw: "關閉").into() } else { tf!("{} с", "{} s", tw: "{} 秒", f64::from(ms) / 1000.0) }).collect() }
fn wait(at: usize) -> Option<usize> { read::<SPI_GETFILTERKEYS>().map(|v| (0..WAITS.len()).min_by_key(|&i| WAITS[i].abs_diff(v[at])).unwrap_or(0)) }
/// Windows takes one of the two at a time: a held key, or the bounce of one.
fn set_wait(at: usize, i: usize) {
    if let (Some(mut v), Some(&ms)) = (read::<SPI_GETFILTERKEYS>(), WAITS.get(i)) {
        if ms > 0 { v[if at == 2 { 5 } else { 2 }] = 0; }
        v[at] = ms;
        write::<SPI_SETFILTERKEYS>(v);
    }
}
static SLOW: Choice = Choice { glyph: "\u{E916}", items: waits, cur: || wait(2), set: |i| set_wait(2, i) };
static BOUNCE: Choice = Choice { glyph: "\u{E916}", items: waits, cur: || wait(5), set: |i| set_wait(5, i) };

/// Pixels a second at full speed.
const SPEEDS: [u32; 5] = [40, 80, 160, 240, 360];
static SPEED: Choice = Choice {
    glyph: "\u{EC4A}",
    items: || [t!("Очень медленно", "Very slow", tw: "非常慢"), t!("Медленно", "Slow", tw: "慢"), t!("Обычно", "Normal", tw: "一般"), t!("Быстро", "Fast", tw: "快"), t!("Очень быстро", "Very fast", tw: "非常快")].map(String::from).to_vec(),
    cur: || read::<SPI_GETMOUSEKEYS>().and_then(|v| (0..SPEEDS.len()).min_by_key(|&i| SPEEDS[i].abs_diff(v[2]))),
    set: |i| if let (Some(mut v), Some(&s)) = (read::<SPI_GETMOUSEKEYS>(), SPEEDS.get(i)) { v[2] = s; write::<SPI_SETMOUSEKEYS>(v); },
};

pub(super) fn rows() -> Vec<Row> {
    let mut rows = card("sticky", false, hint(bit!(t!("Залипание клавиш", "Sticky keys", tw: "相黏鍵"), SPI_GETSTICKYKEYS, SPI_SETSTICKYKEYS, 1), t!("Сочетания клавиш нажимаются по одной клавише", "Press one key at a time for keyboard shortcuts", tw: "一次按一個按鍵即可使用鍵盤快速鍵")), vec![
        hint(bit!(shortcut(), SPI_GETSTICKYKEYS, SPI_SETSTICKYKEYS, 4), t!("Пять раз нажать Shift", "Press Shift five times", tw: "按 Shift 鍵五次")),
        bit!(tray(), SPI_GETSTICKYKEYS, SPI_SETSTICKYKEYS, 0x20),
        bit!(t!("Удерживать клавишу после двойного нажатия", "Lock shortcut keys when pressed twice in a row", tw: "連按兩次時鎖定快速鍵"), SPI_GETSTICKYKEYS, SPI_SETSTICKYKEYS, 0x80),
        bit!(t!("Выключать, если нажаты две клавиши сразу", "Turn off when two keys are pressed at the same time", tw: "同時按下兩個按鍵時關閉"), SPI_GETSTICKYKEYS, SPI_SETSTICKYKEYS, 0x100),
        bit!(t!("Звук при нажатии", "Play a sound when a key is pressed and locked", tw: "按下並鎖定按鍵時播放音效"), SPI_GETSTICKYKEYS, SPI_SETSTICKYKEYS, 0x40),
    ]);
    rows.extend(card("filterkeys", false, hint(bit!(t!("Фильтрация клавиш", "Filter keys", tw: "篩選鍵"), SPI_GETFILTERKEYS, SPI_SETFILTERKEYS, 1), t!("Короткие и повторные нажатия не учитываются", "Ignore brief or repeated keystrokes", tw: "忽略短暫或重複的按鍵")), vec![
        hint(bit!(shortcut(), SPI_GETFILTERKEYS, SPI_SETFILTERKEYS, 4), t!("Держать правый Shift восемь секунд", "Hold the right Shift for eight seconds", tw: "按住右 Shift 鍵八秒")),
        bit!(tray(), SPI_GETFILTERKEYS, SPI_SETFILTERKEYS, 0x20),
        bit!(t!("Звук при нажатии и вводе", "Beep when keys are pressed or accepted", tw: "按下或接受按鍵時發出嗶聲"), SPI_GETFILTERKEYS, SPI_SETFILTERKEYS, 0x40),
        SLOW.row(t!("Клавиша должна быть нажата", "Hold a key for (slow keys)", tw: "按住按鍵的時間（慢速鍵）")),
        BOUNCE.row(t!("Не учитывать повтор той же клавиши", "Ignore the same key again for (bounce keys)", tw: "忽略相同按鍵的時間（彈回鍵）")),
    ]));
    rows.extend(card("togglekeys", false, hint(bit!(t!("Озвучивание переключений", "Toggle keys", tw: "切換鍵"), SPI_GETTOGGLEKEYS, SPI_SETTOGGLEKEYS, 1), t!("Звук при нажатии Caps Lock, Num Lock и Scroll Lock", "Play a sound when you press Caps Lock, Num Lock or Scroll Lock", tw: "按下 Caps Lock、Num Lock 或 Scroll Lock 時播放音效")), vec![
        hint(bit!(shortcut(), SPI_GETTOGGLEKEYS, SPI_SETTOGGLEKEYS, 4), t!("Держать Num Lock пять секунд", "Hold Num Lock for five seconds", tw: "按住 Num Lock 五秒")),
    ]));
    rows
}

pub(super) fn mouse() -> Vec<Row> {
    card("mousekeys", false, hint(switch(t!("Управление указателем с клавиатуры", "Mouse keys", tw: "滑鼠鍵"), has::<SPI_GETMOUSEKEYS, 1>, flip::<SPI_GETMOUSEKEYS, SPI_SETMOUSEKEYS, 1>, "\u{E962}"), t!("Указатель двигают клавиши цифрового блока", "Use the numeric keypad to move the mouse pointer", tw: "使用數字鍵台移動滑鼠指標")), vec![
        hint(bit!(shortcut(), SPI_GETMOUSEKEYS, SPI_SETMOUSEKEYS, 4), t!("Левые Alt и Shift и Num Lock", "Left Alt, left Shift and Num Lock", tw: "左 Alt、左 Shift 與 Num Lock")),
        bit!(tray(), SPI_GETMOUSEKEYS, SPI_SETMOUSEKEYS, 0x20),
        bit!(t!("Только при включённом Num Lock", "Only use mouse keys when Num Lock is on", tw: "只在 Num Lock 開啟時使用滑鼠鍵"), SPI_GETMOUSEKEYS, SPI_SETMOUSEKEYS, 0x80),
        bit!(t!("Ctrl ускоряет, Shift замедляет", "Hold Ctrl to speed up and Shift to slow down", tw: "按住 Ctrl 加速，按住 Shift 減速"), SPI_GETMOUSEKEYS, SPI_SETMOUSEKEYS, 0x40),
        SPEED.row(t!("Скорость указателя", "Mouse pointer speed", tw: "滑鼠指標速度")),
    ])
}

/// Reading changes nothing.
#[cfg(test)]
#[test]
fn each_of_the_four_can_be_read() {
    assert!(has::<SPI_GETSTICKYKEYS, 1>().is_some() && has::<SPI_GETFILTERKEYS, 1>().is_some() && has::<SPI_GETTOGGLEKEYS, 1>().is_some() && has::<SPI_GETMOUSEKEYS, 1>().is_some());
    for c in [&SLOW, &BOUNCE, &SPEED] { assert!((c.cur)().is_some_and(|i| i < (c.items)().len())); }
}
