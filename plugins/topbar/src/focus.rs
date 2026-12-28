//! A focus session, as in the calendar of Windows 11: "Do not disturb" for so many minutes, then a word that it is over.
//! Its end is in the registry, so a restart of the bar neither ends it nor leaves "Do not disturb" on for good.

use super::*;
use std::sync::OnceLock;
use std::sync::atomic::AtomicU32;
use winrust_common::reg;

const KEY: &str = r"HKCU\Software\WinRust";
const STEPS: [u32; 19] = [5, 10, 15, 20, 25, 30, 45, 60, 75, 90, 105, 120, 135, 150, 165, 180, 195, 210, 240];

/// When it ends, in seconds since 1970; 0: there is none.
fn until() -> &'static AtomicU32 {
    static UNTIL: OnceLock<AtomicU32> = OnceLock::new();
    UNTIL.get_or_init(|| AtomicU32::new(reg::get_dword(KEY, "FocusUntil").unwrap_or(0)))
}

fn now() -> u32 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as u32) }

/// The length chosen for the next one, in minutes.
pub(crate) fn minutes() -> u32 {
    static CHOSEN: OnceLock<u32> = OnceLock::new();
    match LENGTH.load(Relaxed) { 0 => *CHOSEN.get_or_init(|| reg::get_dword(KEY, "FocusMinutes").filter(|m| STEPS.contains(m)).unwrap_or(30)), m => m }
}
static LENGTH: AtomicU32 = AtomicU32::new(0);

fn beside(m: u32, more: bool) -> u32 {
    let next = if more { STEPS.iter().find(|&&s| s > m) } else { STEPS.iter().rev().find(|&&s| s < m) };
    next.copied().unwrap_or(m)
}

pub(crate) fn longer(more: bool) {
    let m = beside(minutes(), more);
    LENGTH.store(m, Relaxed);
    reg::set_dword(KEY, "FocusMinutes", m);
}

/// The minutes left of the one that runs, the begun one counted.
pub(crate) fn left() -> Option<u32> {
    match until().load(Relaxed) { 0 => None, end => Some(end.saturating_sub(now()).div_ceil(60)) }
}

pub(crate) unsafe fn toggle() {
    if left().is_some() { return stop(); }
    let end = now() + 60 * minutes();
    reg::set_dword(KEY, "FocusKeepsQuiet", quiet::on() as u32); // it was on before: it stays on after
    reg::set_dword(KEY, "FocusUntil", end);
    until().store(end, Relaxed);
    if !quiet::on() { quiet::toggle(); }
}

unsafe fn stop() {
    until().store(0, Relaxed);
    reg::set_dword(KEY, "FocusUntil", 0);
    if quiet::on() && reg::get_dword(KEY, "FocusKeepsQuiet") != Some(1) { quiet::toggle(); }
}

/// Once a second: paints another minute, and ends it in time.
pub(crate) unsafe fn tick() {
    static SHOWN: AtomicU32 = AtomicU32::new(0);
    let Some(left) = left() else { return };
    if SHOWN.swap(left, Relaxed) != left { fly::invalidate(); }
    if left > 0 { return; }
    stop();
    let note = notif::Note {
        app: winrust_common::install::NAME.into(),
        title: t!("Сеанс фокусировки завершён", "Focus session complete", tw: "專注時段已完成").into(),
        text: tf!("Вы были сосредоточены {} мин", "You focused for {} minutes", tw: "您專注了 {} 分鐘", minutes()),
        ..Default::default()
    };
    notif::FRESH.lock().unwrap().push(note.into());
    PostMessageW(BAR.load(Relaxed) as HWND, TOAST, 0, 0);
}

#[cfg(test)]
#[test]
fn the_length_goes_by_steps_and_stops_at_the_ends() {
    assert_eq!([beside(30, true), beside(30, false), beside(5, false), beside(240, true)], [45, 25, 5, 240]);
}
