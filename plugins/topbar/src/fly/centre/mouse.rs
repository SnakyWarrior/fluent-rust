//! The pointer in the notification centre.
use super::*;
use super::list::Slide;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};

#[derive(Clone, PartialEq, Debug)]
pub(super) enum Hit { Quiet, Rules, Clear, Thumb, Card(Key), Away(Key), More(Key), Options }

#[derive(Clone, Copy, PartialEq)]
enum Way { Click, Aside, Scroll, Thumb }

pub(super) struct Press { hit: Hit, from: (i32, i32), scroll: f32, way: Way, last: (i32, u64), speed: f32 }

fn inside(r: &RECT, (x, y): (i32, i32)) -> bool { x >= r.left && x < r.right && y >= r.top && y < r.bottom }

/// The two buttons of the title's row: "Do not disturb" and "Clear all".
/// With nothing to clear only the first is there, at the edge.
pub(super) fn buttons(wide: i32, any: bool) -> (RECT, RECT) {
    let edge = wide - sc(17) - if any { sc(62 + 8) } else { 0 };
    (RECT { left: edge - sc(24), top: sc(13), right: edge, bottom: sc(37) }, RECT { left: wide - sc(17 + 62), top: sc(13), right: wide - sc(17), bottom: sc(37) })
}

/// The link under the words about "Do not disturb".
pub(super) fn rules(wide: i32) -> RECT { RECT { left: sc(17), top: sc(131), right: wide - sc(17), bottom: sc(151) } }

/// The small buttons at the right end of a row, the outer one first.
pub(super) fn button(card: RECT, i: i32) -> RECT {
    let right = card.right - sc(4) - i * sc(32);
    let top = card.top + sc(if card.bottom - card.top > sc(super::list::APP) { 3 } else { 8 }); // an app's row has only one line
    RECT { left: right - sc(32), top, right, bottom: top + sc(24) }
}

fn hit(l: &List, wide: i32, at: (i32, i32)) -> Option<Hit> {
    let (quiet, clear) = buttons(wide, !l.rows.is_empty());
    if inside(&quiet, at) { return Some(Hit::Quiet); }
    if crate::quiet::on() && inside(&rules(wide), at) { return Some(Hit::Rules); }
    if l.rows.is_empty() || at.1 < sc(head()) { return (!l.rows.is_empty() && inside(&clear, at)).then_some(Hit::Clear); }
    if l.thumb().is_some_and(|t| at.0 >= t.left - sc(3) && at.1 < sc(head()) + l.high) { return Some(Hit::Thumb); }
    let r = l.rows.iter().find(|r| inside(&l.card(r), at))?;
    let c = l.card(r);
    if inside(&button(c, 0), at) { return Some(Hit::Away(r.key.clone())); }
    if inside(&button(c, 1), at) {
        match r.key { Key::Note(_) | Key::Pile(..) if r.more || r.many > 0 => return Some(Hit::More(r.key.clone())), Key::App(_) => return Some(Hit::Options), _ => {} }
    }
    Some(Hit::Card(r.key.clone()))
}

unsafe fn hover(h: HWND, at: (i32, i32)) {
    let mut cr: RECT = zeroed();
    GetClientRect(h, &mut cr);
    let now = LIST.with_borrow(|l| hit(l, cr.right, at));
    if OVER.replace(now.clone()) != now { InvalidateRect(h, null(), 0); }
}

/// To the app that said it, as Windows does: its window, else the app itself. false: neither can be found.
unsafe fn go(id: u32) -> bool {
    notif::mark_seen(id);
    if notif::activate(id) { return true; }
    let aumid = LIST.with_borrow(|l| l.notes.iter().flatten().find(|n| n.id == id).map(|n| n.aumid.clone())).unwrap_or_default();
    !aumid.is_empty() && windows_sys::Win32::UI::Shell::ShellExecuteW(null_mut(), null(), wide(&format!("shell:AppsFolder\\{aumid}")).as_ptr(), null(), null(), SW_SHOWNORMAL) as usize > 32
}

unsafe fn click(h: HWND, on: Hit) {
    match on {
        Hit::Quiet => { crate::quiet::toggle(); follow(); }
        Hit::Clear => { notif::clear(); follow(); }
        Hit::Away(key) => { LIST.with_borrow_mut(|l| l.slide = Some(Slide { key, x: 0.0, held: false, goes: true })); wake(h); }
        Hit::Card(Key::Note(id)) if go(id) => { notif::dismiss(id); close(); return; }
        Hit::More(key) | Hit::Card(key @ (Key::Note(_) | Key::Pile(..))) => {
            LIST.with_borrow_mut(|l| if !l.open.remove(&key) { l.open.insert(key); });
            follow();
            wake(h);
        }
        Hit::Options | Hit::Rules => { open(&wide("ms-settings:notifications")); close(); return; }
        Hit::Card(Key::App(_)) | Hit::Thumb => {}
    }
    InvalidateRect(h, null(), 0);
}

unsafe fn drag(h: HWND, p: &mut Press, at: (i32, i32)) {
    let (dx, dy) = (at.0 - p.from.0, at.1 - p.from.1);
    if p.way == Way::Click && dx.abs().max(dy.abs()) > sc(6) {
        p.way = match (&p.hit, dx.abs() > dy.abs()) {
            (Hit::Card(key), true) => { let key = key.clone(); LIST.with_borrow_mut(|l| l.slide = Some(Slide { key, x: 0.0, held: true, goes: false })); Way::Aside }
            (Hit::Card(_), false) => Way::Scroll,
            _ => return,
        };
    }
    let now = now_ms();
    if now > p.last.1 {
        p.speed = 0.5 * p.speed + 0.5 * (at.0 - p.last.0) as f32 / (now - p.last.1) as f32;
        p.last = (at.0, now);
    }
    LIST.with_borrow_mut(|l| match p.way {
        // to the left it only gives a little
        Way::Aside => if let Some(s) = &mut l.slide { s.x = if dx > 0 { dx as f32 } else { dx as f32 / 8.0 } },
        Way::Scroll => { l.scroll_to(p.scroll - dy as f32); l.scroll = l.goal; }
        Way::Thumb => if let Some(t) = l.thumb() {
            l.scroll_to(p.scroll + dy as f32 * l.furthest() / (l.high - (t.bottom - t.top)).max(1) as f32);
            l.scroll = l.goal;
        },
        Way::Click => {}
    });
    InvalidateRect(h, null(), 0);
}

pub(super) unsafe fn message(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = ((lp & 0xFFFF) as i16 as i32, (lp >> 16 & 0xFFFF) as i16 as i32);
    match m {
        WM_MOUSEMOVE => {
            if let Some(mut p) = PRESS.take() {
                drag(h, &mut p, at);
                PRESS.set(Some(p));
                return 0;
            }
            hover(h, at);
            TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
        }
        WM_MOUSELEAVE => if OVER.take().is_some() { InvalidateRect(h, null(), 0); },
        WM_LBUTTONDOWN => {
            hover(h, at);
            let Some(hit) = OVER.with_borrow(Clone::clone) else { return 0 };
            let way = if hit == Hit::Thumb { Way::Thumb } else { Way::Click };
            if way == Way::Thumb { LIST.with_borrow_mut(|l| page_to(l, at.1)); }
            PRESS.set(Some(Press { hit, from: at, scroll: LIST.with_borrow(|l| l.scroll), way, last: (at.0, now_ms()), speed: 0.0 }));
            SetCapture(h);
            InvalidateRect(h, null(), 0);
        }
        WM_LBUTTONUP => {
            let Some(p) = PRESS.take() else { return 0 };
            ReleaseCapture();
            hover(h, at);
            match p.way {
                Way::Click => if OVER.with_borrow(|o| o.as_ref() == Some(&p.hit)) { click(h, p.hit); },
                Way::Aside => {
                    LIST.with_borrow_mut(|l| if let Some(s) = &mut l.slide { (s.held, s.goes) = (false, thrown(s.x, p.speed)); });
                    wake(h);
                }
                _ => {}
            }
        }
        WM_CAPTURECHANGED => if PRESS.take().is_some() {
            LIST.with_borrow_mut(|l| if let Some(s) = &mut l.slide { (s.held, s.goes) = (false, false); });
            wake(h);
        },
        WM_MOUSEWHEEL => {
            LIST.with_borrow_mut(|l| l.scroll_to(l.goal - (wp >> 16) as i16 as f32 / 120.0 * sc(80) as f32));
            wake(h);
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}

/// Whether a card let go `x` from its place, moving `speed` pixels a millisecond, goes away.
pub(crate) fn thrown(x: f32, speed: f32) -> bool { x > sc(72) as f32 || x > sc(12) as f32 && speed > 0.5 * SCALE.get() }

/// A press beside the thumb brings its middle there.
fn page_to(l: &mut List, y: i32) {
    let Some(t) = l.thumb().filter(|t| y < t.top || y >= t.bottom) else { return };
    let long = t.bottom - t.top;
    l.scroll_to((y - sc(head()) - long / 2) as f32 * l.furthest() / (l.high - long).max(1) as f32);
    l.scroll = l.goal;
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_card_goes_when_it_is_far_or_fast() {
        crate::SCALE.set(1.0);
        assert!(super::thrown(120.0, 0.0) && super::thrown(30.0, 0.9));
        assert!(!super::thrown(40.0, 0.1) && !super::thrown(-50.0, 2.0) && !super::thrown(5.0, 2.0));
    }
}
