//! The calendar as Windows 11 has it: the strip with the date and the button that folds the month away, the month's own
//! measures, and the foot with the focus session. The reminders, which Windows does not have, show for a day that is clicked.
use super::*;

pub(super) const FOOT_H: i32 = 51;
const REG: (&str, &str) = (r"HKCU\Software\WinRust", "CalendarFolded");

thread_local! {
    static FOLDED: Cell<Option<bool>> = const { Cell::new(None) };
    static REMINDERS: Cell<bool> = const { Cell::new(false) };
    /// The window's height on the way to the one it should have, and when it last moved.
    static TALL: Cell<(f32, u64)> = const { Cell::new((0.0, 0)) };
}

/// The calendar's width, which the month is laid out in; under the notification centre that of a notification.
pub(super) fn cal_w() -> i32 { if centre::on() { crate::popups::TOAST_WIDTH } else { 330 } }
/// The left and right end of the month's column `col`.
pub(super) fn day_x(col: i32) -> (i32, i32) {
    let wide = if on() { (cal_w() - 2) / 7 } else if centre::on() { 46 } else { 42 };
    ((cal_w() - 7 * wide) / 2 + wide * col, (cal_w() - 7 * wide) / 2 + wide * (col + 1))
}

pub(super) fn on() -> bool { crate::fluent() && !CAL_MINI.get() }

/// The month's height and what stands where in it.
pub(super) struct Month { pub h: i32, pub title: (i32, i32), pub names: (i32, i32), pub top: i32, pub pitch: i32, pub cell: i32 }
pub(super) fn month() -> Month {
    if on() { Month { h: 355, title: (12, 48), names: (69, 89), top: 103, pitch: 42, cell: 40 } } else { Month { h: CAL_H, title: (10, 42), names: (54, 78), top: 84, pitch: 40, cell: 36 } }
}
/// The buttons to the month before and after.
pub(super) fn arrows() -> [RECT; 2] {
    let (w, (t, b)) = (cal_w(), month().title);
    if on() { [rm(w - 85, t, w - 51, b), rm(w - 45, t, w - 11, b)] } else { [rm(w - 84, t, w - 52, b), rm(w - 48, t, w - 16, b)] }
}

/// The weekday of the first column, counted from Monday: Windows' own setting.
pub(super) fn first_day() -> i32 { if crate::fluent() { week_rule().first_day } else { 0 } }

pub(super) fn folded() -> bool {
    on() && FOLDED.get().unwrap_or_else(|| {
        let v = !PREVIEW.load(Relaxed) && winrust_common::reg::get_dword(REG.0, REG.1) == Some(1);
        FOLDED.set(Some(v));
        v
    })
}
pub(super) fn fold() {
    let v = !folded();
    FOLDED.set(Some(v));
    REMINDERS.set(false);
    winrust_common::reg::set_dword(REG.0, REG.1, v as u32);
}

/// The panel opens: the reminders show only if today has some.
pub(super) fn opened() {
    FOLDED.set(None);
    TALL.set((0.0, 0));
    let n = crate::rem::now();
    REMINDERS.set(!crate::rem::on_day((n.0, n.1, n.2)).is_empty());
}
/// A day was clicked: its reminders come, those that show go with a second click.
pub(super) fn clicked(same: bool) { REMINDERS.set(!(same && REMINDERS.get())); }
pub(super) fn show_reminders() { REMINDERS.set(true); }

/// The sections of the panel; `m` is for the other styles, with the user's choices in it.
pub(super) fn metrics(mut m: CalMetrics) -> CalMetrics {
    if !on() { return m; }
    let head = if m.show_clock { m.clock_h } else { DATE_H };
    let shut = folded();
    m.show_rem &= !shut && REMINDERS.get();
    m.show_notifs = false; // Windows has them in a window over the calendar (`centre`)
    m.clock_h = head;
    m.rem_y = head + if shut { 0 } else { month().h };
    m.note_y = m.rem_y + if m.show_rem { REM_H } else { 0 };
    m.total_h = m.note_y + FOOT_H;
    m
}

/// Before a frame: brings the window nearer to its height; the notifications over it move along.
pub(super) unsafe fn grow(hw: HWND) {
    if !on() { return; }
    let (goal, now) = (sc(cal_metrics().total_h), now_ms());
    let (tall, at) = TALL.get();
    let next = if tall == 0.0 { goal as f32 } else { centre::near(tall, goal as f32, now.saturating_sub(at).clamp(8, 50) as f32) };
    TALL.set((next, now));
    if next != tall && tall != 0.0 {
        resize_to(hw, Kind::Cal, next as i32);
        centre::follow();
    }
}
pub(super) fn growing() -> bool { let t = TALL.get().0; on() && t != 0.0 && t != sc(cal_metrics().total_h) as f32 }

fn fold_button() -> RECT { r(cal_w() - 41, 12, cal_w() - 17, 36) }
/// Minus, plus and "Focus" in the foot that begins at `y`, in pixels.
fn foot(y: i32) -> [RECT; 3] {
    let at = |l: i32, r: i32| RECT { left: sc(l), top: y + sc(14), right: sc(r), bottom: y + sc(38) };
    [at(17, 41), at(122, 146), at(cal_w() - 89, cal_w() - 17)]
}

pub(super) fn rects() -> Vec<(RECT, Act)> {
    if !on() { return vec![]; }
    let m = cal_metrics();
    let [less, more, go] = foot(sc(m.note_y));
    let mut v = vec![(go, Act::Focus)];
    if crate::focus::left().is_none() { v.extend([(less, Act::FocusLonger(false)), (more, Act::FocusLonger(true))]); }
    if !m.show_clock { v.push((fold_button(), Act::CalFold)); }
    v
}

/// The strip over the month.
pub(super) unsafe fn paint_date(dc: HDC, w: i32, f_txt: HFONT, f_gs: HFONT) {
    draw::pages::fluent::strip(dc, r(0, 0, w, DATE_H), sc(DATE_H) - 1);
    SelectObject(dc, f_txt);
    text(dc, &date_without_year(&display_now()), r(16, 0, w - 48, DATE_H), pal().text, DT_LEFT);
    push(dc, fold_button(), Act::CalFold);
    SelectObject(dc, f_gs);
    text(dc, if folded() { "\u{E70E}" } else { "\u{E70D}" }, fold_button(), pal().text, DT_CENTER);
}

unsafe fn push(dc: HDC, rc: RECT, a: Act) {
    let lit = if OVER.get() != Some(a) { 0.06 } else if crate::material::held(true) { 0.035 } else { 0.1 };
    draw::pages::fluent::control(dc, rc, mix(pal().bg, pal().text, lit), sc(8));
}

/// The foot at the end of the window, over whatever is still there.
pub(super) unsafe fn paint_foot(dc: HDC, w: i32, bottom: i32, f_txt: HFONT, f_semi: HFONT, f_small: HFONT, f_gs: HFONT) {
    let y = bottom - sc(FOOT_H);
    draw::pages::fluent::strip(dc, RECT { left: 0, top: y, right: sc(w), bottom }, y);
    let ([less, more, go], left, ink) = (foot(y), crate::focus::left(), pal().text);
    let mins = left.unwrap_or(crate::focus::minutes()).to_string();
    SelectObject(dc, f_semi);
    let wide = |s: &str| winrust_common::dwrite::measure_text(dc, s, 0, 0).0;
    let n = wide(&mins);
    SelectObject(dc, f_txt);
    let word = if left.is_some() { t!("мин осталось", "mins left", tw: "分鐘剩餘") } else { t!("мин", "mins", tw: "分鐘") };
    let all = n + sc(4) + wide(word);
    let x = if left.is_some() { less.left } else { (less.right + more.left - all) / 2 };
    let line = RECT { left: x, right: go.left, ..less };
    text(dc, word, RECT { left: x + n + sc(4), ..line }, mix(pal().bg, ink, 0.8), DT_LEFT);
    SelectObject(dc, f_semi);
    text(dc, &mins, line, ink, DT_LEFT);
    SelectObject(dc, f_gs);
    if left.is_none() {
        for (rc, a, sign) in [(less, Act::FocusLonger(false), "\u{E738}"), (more, Act::FocusLonger(true), "\u{E710}")] {
            push(dc, rc, a);
            text(dc, sign, rc, ink, DT_CENTER);
        }
    }
    push(dc, go, Act::Focus);
    let (sign, word) = if left.is_some() { ("\u{EE95}", t!("Стоп", "Stop", tw: "停止")) } else { ("\u{F5B0}", t!("Фокус", "Focus", tw: "專注")) };
    SelectObject(dc, f_small);
    let from = (go.left + go.right - wide(word) - sc(17)) / 2;
    text(dc, word, RECT { left: from + sc(17), ..go }, ink, DT_LEFT);
    SelectObject(dc, f_gs);
    text(dc, sign, RECT { left: from, ..go }, ink, DT_LEFT);
}

/// "Tuesday, November 10": the long date of Windows' settings without the year.
unsafe fn date_without_year(t: &SYSTEMTIME) -> String {
    use windows_sys::Win32::Globalization::{GetDateFormatW, GetLocaleInfoW};
    let mut b = [0u16; 80];
    let n = GetLocaleInfoW(0x0400, 0x20, b.as_mut_ptr(), 80); // LOCALE_SLONGDATE
    let form = no_year(&String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]));
    let n = GetDateFormatW(0x0400, 0, t, wide(&form).as_ptr(), b.as_mut_ptr(), 80);
    if n > 1 && !form.is_empty() { String::from_utf16_lossy(&b[..n as usize - 1]) } else { cal_clock_date(t) }
}

fn no_year(form: &str) -> String {
    let Some(from) = form.find('y') else { return form.into() };
    let (mut before, after) = (&form[..from], form[from..].trim_start_matches('y'));
    let gap = |c: char| c == ' ' || c == ',' || c == '.' || c == '/' || c == '-';
    // the words that go with the year: "de" before it, "г." or "年" after it
    let mut after = after.trim_start_matches(gap);
    if let Some(end) = after.strip_prefix('\'').and_then(|s| s.find('\'')) { after = after[end + 2..].trim_start_matches(gap); }
    if after.is_empty() {
        before = before.trim_end_matches(gap);
        if let Some(s) = before.strip_suffix('\'').and_then(|s| s.rfind('\'')) { before = before[..s].trim_end_matches(gap); }
    }
    format!("{before}{after}")
}

#[cfg(test)]
#[test]
fn a_date_loses_its_year_and_the_words_of_it() {
    for (form, without) in [("dddd, MMMM d, yyyy", "dddd, MMMM d"), ("dddd, d MMMM yyyy", "dddd, d MMMM"), ("d MMMM yyyy 'г.'", "d MMMM"),
        ("dddd, d' de 'MMMM' de 'yyyy", "dddd, d' de 'MMMM"), ("yyyy'年'M'月'd'日'", "M'月'd'日'")] {
        assert_eq!(no_year(form), without);
    }
}
