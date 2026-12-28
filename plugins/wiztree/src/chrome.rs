//! The frame of the disk map in the Windows 11 look: icon, name and caption buttons, and under them back, read again, the
//! folders on the way to the one shown (each opens), and the drives. Other styles keep the plain line of text.
use crate::{layout::{APP, App}, ui};
use std::{cell::{Cell, RefCell}, ptr::null};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::{Input::KeyboardAndMouse::{ReleaseCapture, SetCapture}, WindowsAndMessaging::*}};
use winrust_common::{kit::{self, frame, line, strip}, mft::{ROOT, human}, shortcuts::{self, Action}, style::{self, mix, pal, winui}, t, tf};

const TITLE: i32 = 48;
const BAR: i32 = 44;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Part { Back, Again, Crumb(u32), Drive(char) }

thread_local! {
    static MOUSE: Cell<strip::Pointer<Part>> = const { Cell::new(strip::Pointer::NONE) };
    static TYPE: RefCell<Option<strip::Type>> = const { RefCell::new(None) };
}

pub(crate) fn on() -> bool { style::style().is_win11() }

/// How high the frame and the line of text under the map are, logical px.
pub(crate) fn highs() -> (i32, i32) { if on() { (TITLE + BAR, 34) } else { (44, 30) } }

/// The folders from the drive down to `cur`, at most the last ones that matter.
pub(crate) fn way(a: &App) -> Vec<(u32, String)> {
    let mut v = Vec::new();
    let (mut id, mut left) = (a.cur, 64);
    while let Some(r) = a.tree.as_ref().and_then(|t| t.recs.get(&id)).filter(|_| id != ROOT && left > 0) {
        v.push((id, r.name.clone()));
        (id, left) = (r.parent, left - 1);
    }
    v.push((ROOT, tf!("Диск {}:", "Drive {}:", a.drive)));
    v.reverse();
    v
}

struct Item { part: Part, r: RECT, text: String, usable: bool }

/// Everything that answers the pointer in a window `wide` px wide.
fn items(a: &App, wide: i32, s: f32, drives: &[char], width: impl Fn(&str) -> i32) -> Vec<Item> {
    let d = |v: i32| kit::dip(s, v);
    let y = d(TITLE) + d(4);
    let at = |x: i32, w: i32| RECT { left: x, top: y, right: x + w, bottom: y + d(36) };
    let mut v = vec![
        Item { part: Part::Back, r: at(d(8), d(40)), text: "\u{E72B}".into(), usable: !a.history.is_empty() },
        Item { part: Part::Again, r: at(d(52), d(40)), text: "\u{E72C}".into(), usable: true },
    ];
    // the drives from the right; one drive needs no choice
    let mut end = wide - d(8);
    if drives.len() > 1 {
        for &c in drives.iter().rev() {
            end -= d(44);
            if end < d(260) { break; }
            v.push(Item { part: Part::Drive(c), r: at(end, d(40)), text: format!("{c}:"), usable: true });
        }
    }
    let end = end - d(90); // the size of what is shown
    // of a long way the last folders count
    let mut way: Vec<_> = way(a).into_iter().map(|(id, n)| { let w = (width(&n) + d(20)).min(d(240)); (id, n, w) }).collect();
    let gap = d(16);
    while way.len() > 1 && way.iter().map(|c| c.2 + gap).sum::<i32>() > end - d(100) { way.remove(0); }
    let mut x = d(100);
    for (id, name, w) in way {
        let w = w.min(end - x);
        if w < d(24) { break; }
        v.push(Item { part: Part::Crumb(id), r: at(x, w), text: name, usable: true });
        x += w + gap;
    }
    v
}

fn all(a: &App, wide: i32) -> Vec<Item> {
    TYPE.with_borrow_mut(|t| {
        let s = a.dpi as f32 / 96.0;
        if t.as_ref().is_none_or(|t| t.s != s) { *t = Some(strip::Type::new(s)); }
        t.as_ref().map_or(Vec::new(), |t| items(a, wide, s, &ui::fixed_drives(), |n| kit::measure(t.text.body, n, 4000).0))
    })
}

fn at(hwnd: HWND, [x, y]: [i32; 2]) -> Option<(Part, bool)> {
    let mut rc = RECT::default();
    unsafe { GetClientRect(hwnd, &mut rc) };
    APP.with_borrow(|a| all(a, rc.right)).into_iter().find(|i| x >= i.r.left && x < i.r.right && y >= i.r.top && y < i.r.bottom).map(|i| (i.part, i.usable))
}

fn set(hwnd: HWND, m: strip::Pointer<Part>) {
    if MOUSE.replace(m) == m { return; }
    let mut rc = RECT::default();
    unsafe {
        GetClientRect(hwnd, &mut rc);
        // the tooltip reaches a little over the map
        rc.bottom = APP.with_borrow(|a| a.bars().0 + 40 * a.dpi / 96);
        InvalidateRect(hwnd, &rc, 0);
    }
}

fn run(hwnd: HWND, part: Part) {
    match part {
        Part::Back => ui::up(hwnd),
        Part::Again => ui::rescan(hwnd, APP.with_borrow(|a| a.drive)),
        Part::Drive(c) => ui::rescan(hwnd, c),
        Part::Crumb(id) => {
            APP.with_borrow_mut(|a| if a.tree.is_some() && (id != a.cur || a.offset != 0) { a.jump(id); });
            unsafe { InvalidateRect(hwnd, null(), 0) };
        }
    }
}

/// Sees every message before the map does; Some = it was for the frame.
pub(crate) fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    const WM_MOUSELEAVE: u32 = 0x02A3;
    if !on() { return None; }
    let s = APP.with(|a| a.try_borrow().map_or(96, |a| a.dpi)) as f32 / 96.0;
    if let Some(r) = unsafe { frame::message(hwnd, msg, wp, lp, |p, across, zoomed| frame::hit(p, across, s, TITLE, zoomed, p[1] < kit::dip(s, TITLE + BAR) && at(hwnd, p).is_none())) } { return Some(r); }
    let m = MOUSE.get();
    let over = || at(hwnd, [lp as i16 as i32, (lp >> 16) as i16 as i32]).filter(|p| p.1).map(|p| p.0);
    match msg {
        WM_MOUSEMOVE => {
            set(hwnd, strip::Pointer { inside: true, hot: over(), ..m });
            strip::follow(hwnd);
            None
        }
        WM_MOUSELEAVE => {
            set(hwnd, strip::Pointer { inside: false, hot: None, ..m });
            None
        }
        WM_LBUTTONDOWN => {
            let part = over()?;
            unsafe { SetCapture(hwnd) };
            set(hwnd, strip::Pointer { inside: true, hot: Some(part), held: Some(part) });
            Some(0)
        }
        WM_LBUTTONUP => {
            let part = m.held?;
            set(hwnd, strip::Pointer { held: None, ..m });
            unsafe { ReleaseCapture() };
            if over() == Some(part) { run(hwnd, part); }
            Some(0)
        }
        WM_GETMINMAXINFO => {
            unsafe { (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: kit::dip(s, 520), y: kit::dip(s, 360) } };
            Some(0)
        }
        _ => None,
    }
}

fn says(part: Part) -> String {
    let keyed = |text: &str, a: Action| { let k = shortcuts::get(a); if k.is_none() { text.to_string() } else { format!("{text}\t{}", k.format()) } };
    match part {
        Part::Back => keyed(t!("Назад", "Back"), Action::DiskUp),
        Part::Again => keyed(t!("Обновить", "Refresh"), Action::DiskRefresh),
        Part::Drive(_) => keyed(t!("Прочитать этот диск", "Read this drive"), Action::DiskNextDrive),
        Part::Crumb(_) => String::new(),
    }
}

/// Draws the frame. `bytes`: how much lies in what is shown.
pub(crate) fn draw(hwnd: HWND, dc: HDC, a: &App, (wide, high): (i32, i32), bytes: Option<u64>) {
    let (list, m, p) = (all(a, wide), MOUSE.get(), pal());
    TYPE.with_borrow(|t| {
        let Some(t) = t else { return };
        let d = |v: i32| kit::dip(t.s, v);
        frame::paint(dc, wide, TITLE, unsafe { IsZoomed(hwnd) } != 0, t);
        strip::title(hwnd, dc, t, TITLE, frame::room(wide, t.s), "Fluent Disk");
        for i in &list {
            let look = m.on(i.part);
            match i.part {
                Part::Back | Part::Again => strip::tool(dc, t, i.r, &i.text, i.usable, look),
                Part::Drive(c) => {
                    strip::tool(dc, t, i.r, &i.text, true, look);
                    if c == a.drive {
                        // the mark of a chosen tab
                        let mid = (i.r.left + i.r.right) / 2;
                        let mark = RECT { left: mid - d(8), top: i.r.bottom - d(3), right: mid + d(8), bottom: i.r.bottom };
                        unsafe { winui::round(dc, mark, p.accent, d(3)) };
                    }
                }
                Part::Crumb(id) => {
                    let last = id == a.cur;
                    strip::tool(dc, t, i.r, "", true, look);
                    line(dc, if last { t.text.strong } else { t.text.body }, &i.text, RECT { left: i.r.left + d(4), right: i.r.right - d(4), ..i.r }, if last { p.text } else { mix(p.bg, p.text, 0.8) }, DT_CENTER | DT_NOPREFIX);
                    if !last { line(dc, t.caption, "\u{E76C}", RECT { left: i.r.right, right: i.r.right + d(16), ..i.r }, mix(p.bg, p.text, 0.6), DT_CENTER); }
                }
            }
        }
        if let Some(b) = bytes {
            let end = list.iter().filter(|i| matches!(i.part, Part::Drive(_))).map(|i| i.r.left).min().unwrap_or(wide - d(8));
            let y = d(TITLE) + d(4);
            line(dc, t.text.body, &human(b), RECT { left: end - d(96), top: y, right: end - d(10), bottom: y + d(36) }, mix(p.bg, p.text, 0.8), DT_RIGHT);
        }
        if let Some(i) = list.iter().find(|i| m.held.is_none() && m.hot == Some(i.part)) { strip::tip(dc, t, i.r, (wide, high), &says(i.part)); }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::build;
    use winrust_common::mft::Rec;

    fn deep() -> App {
        let recs = (100..108).map(|id| (id, Rec { parent: if id == 100 { ROOT } else { id - 1 }, name: format!("Folder number {id}"), dir: true, alloc: 10, logical: 10 })).collect();
        App { tree: Some(build(recs)), cur: 107, drive: 'C', dpi: 96, ..App::default() }
    }

    #[test]
    fn the_way_leads_from_the_drive_to_the_folder_shown() {
        let way: Vec<u32> = way(&deep()).into_iter().map(|w| w.0).collect();
        assert_eq!((way[0], way.len(), way[8]), (ROOT, 9, 107));
    }

    #[test]
    fn a_long_way_keeps_its_end_and_nothing_overlaps() {
        for s in [1.0f32, 1.5, 2.0] {
            for wide in [520, 900, 1280, 2560] {
                let wide = kit::dip(s, wide);
                let v = items(&deep(), wide, s, &['C', 'D', 'E'], |n| kit::dip(s, n.len() as i32 * 7));
                assert_eq!(v.last().map(|i| i.part), Some(Part::Crumb(107)), "{wide} at {s}");
                for (n, a) in v.iter().enumerate() {
                    assert!(a.r.left >= 0 && a.r.right <= wide);
                    assert!(v[n + 1..].iter().all(|b| a.r.right <= b.r.left || b.r.right <= a.r.left), "{:?}", a.part);
                }
            }
        }
    }
}
