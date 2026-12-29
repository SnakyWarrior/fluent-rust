//! Power: what the power and sleep buttons do, when the PC hibernates, fast startup.

use super::*;
use folds::plain;
use knobs::{Choice, hint, switch};
use windows_sys::core::GUID;

const BUTTONS: GUID = GUID::from_u128(0x4f971e89_eebd_4455_a8de_9e59040e7347);
const POWER: GUID = GUID::from_u128(0x7648efa3_dd9c_4e3e_b566_50f929386280);
const SLEEP: GUID = GUID::from_u128(0x96996bc0_ad50_47ec_923b_6f41874dd9eb);
const IDLE: GUID = GUID::from_u128(0x238c9fa8_0aad_41ed_83f4_97be242c8f20);
const HIBERNATE: GUID = GUID::from_u128(0x9d7815a6_7ee4_497e_8888_515a05f02364);

/// What a button may do, by Windows' number.
fn acts() -> Vec<(u32, &'static str)> {
    let (sleep, hibernate) = power::rests();
    [(0, t!("Ничего не делать", "Do nothing", tw: "不進行任何動作"), true), (1, t!("Сон", "Sleep", tw: "睡眠"), sleep), (2, t!("Гибернация", "Hibernate", tw: "休眠"), hibernate),
        (3, t!("Завершение работы", "Shut down", tw: "關機"), true), (4, t!("Отключить дисплей", "Turn off the display", tw: "關閉顯示器"), true)].into_iter().filter(|a| a.2).map(|a| (a.0, a.1)).collect()
}
fn act(what: &GUID, battery: bool) -> Option<usize> { let now = power::read_value((&BUTTONS, what), battery)?; acts().iter().position(|a| a.0 == now) }
fn set_act(what: &GUID, battery: bool, i: usize) { if let Some(a) = acts().get(i) { power::write_value((&BUTTONS, what), battery, a.0); } }

macro_rules! button { ($id:ident, $what:ident, $battery:literal) => {
    static $id: Choice = Choice { glyph: "\u{E7E8}", items: || acts().into_iter().map(|a| a.1.into()).collect(), cur: || act(&$what, $battery), set: |i| set_act(&$what, $battery, i) };
} }
button!(POWER_AC, POWER, false);
button!(POWER_DC, POWER, true);
button!(SLEEP_AC, SLEEP, false);
button!(SLEEP_DC, SLEEP, true);

/// Minutes; 0: never.
const AFTER: [u32; 8] = [0, 30, 60, 120, 180, 360, 720, 1440];
static LATER: Choice = Choice {
    glyph: "\u{E823}",
    items: || AFTER.iter().map(|&m| power::secs_text(m * 60)).collect(),
    cur: || { let now = power::read_value((&IDLE, &HIBERNATE), power::on_battery())?; AFTER.iter().position(|&m| m * 60 == now) },
    set: |i| if let Some(&m) = AFTER.get(i) { power::write_value((&IDLE, &HIBERNATE), power::on_battery(), m * 60); },
};

/// The row under the two timeouts of the page; None where the PC does not hibernate.
pub(super) fn hibernate() -> Option<Row> { power::rests().1.then(|| LATER.row(t!("Переходить в гибернацию через", "Hibernate after", tw: "休眠時間"))) }

pub(super) fn rows() -> Vec<Row> {
    let mut inside = vec![];
    if power::has_battery() {
        let (on, plugged) = (t!("от батареи", "on battery", tw: "使用電池"), t!("от сети", "plugged in", tw: "已接上電源"));
        let power = t!("Кнопка питания", "Pressing the power button will make my PC", tw: "按下電源按鈕時");
        let sleep = t!("Кнопка сна", "Pressing the sleep button will make my PC", tw: "按下睡眠按鈕時");
        inside.extend([POWER_AC.row(&format!("{power} ({plugged})")), POWER_DC.row(&format!("{power} ({on})")), SLEEP_AC.row(&format!("{sleep} ({plugged})")), SLEEP_DC.row(&format!("{sleep} ({on})"))]);
    } else {
        inside.extend([POWER_AC.row(t!("Кнопка питания", "Pressing the power button will make my PC", tw: "按下電源按鈕時")), SLEEP_AC.row(t!("Кнопка сна", "Pressing the sleep button will make my PC", tw: "按下睡眠按鈕時"))]);
    }
    let mut rows = plain("powerbuttons", false, t!("Кнопки питания и сна", "Power & sleep button controls", tw: "電源與睡眠按鈕控制項"), t!("Что они делают", "What they do", tw: "按鈕的作用"), "\u{E7E8}", inside);
    if admin::fast_start().is_some() {
        rows.push(hint(switch(t!("Быстрый запуск", "Fast startup", tw: "快速啟動"), admin::fast_start, admin::flip_fast_start, "\u{E945}"), t!("После завершения работы компьютер включается быстрее; нужны права администратора", "The PC starts faster after a shutdown; needs administrator rights", tw: "關機後電腦啟動更快；需要系統管理員權限")));
    }
    rows
}

/// Reading changes nothing.
#[cfg(test)]
#[test]
fn a_button_does_one_of_what_this_pc_can() {
    assert!(acts().iter().any(|a| a.0 == 3));
    for c in [&POWER_AC, &POWER_DC, &SLEEP_AC, &SLEEP_DC, &LATER] { assert!((c.cur)().is_none_or(|i| i < (c.items)().len())); }
}
