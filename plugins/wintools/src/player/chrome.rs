//! The Player in the Windows 11 look, laid out as Windows' Media Player: its own title, what plays in the middle, and at the foot the
//! line of the track, its name, the round play button between shuffle and repeat, the volume and the rest behind "See more".
use super::{art, menus::command, paint, playlist::{Repeat, clock}, state::*};
use crate::{draw::Font, gui::*};
use std::cell::RefCell;
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::{kit::{self, frame, line, strip}, style::{self, faces, faces::Touch, keep_none, keep_opaque, keep_solid, mix, pal, winui}, t};

const TITLE: i32 = 48;
const FOOT: i32 = 116;
const LIST: i32 = 320;

thread_local!(static TYPE: RefCell<Option<strip::Type>> = const { RefCell::new(None) });

pub(super) fn look() -> bool { style::style().is_win11() }

fn scale() -> f32 { px(960) as f32 / 960.0 }

/// Where everything is in a window of `cx` x `cy`. `open`: nothing is loaded, so a button to open a file stands in the middle.
pub(super) fn place(g: &mut Geom, cx: i32, cy: i32, has_subs: bool, open: bool) {
    let (pad, foot, mid) = (px(12), cy - px(FOOT), cy - px(46));
    let right = if g.list_shown { cx - px(LIST) - 2 * pad } else { cx - pad };
    let subs = if has_subs { px(56) } else { 0 };
    g.bar = r(0, 0, cx, px(TITLE));
    g.screen = r(pad, px(TITLE), right.max(pad + px(80)), (foot - subs).max(px(TITLE + 60)));
    g.subs = r(pad, g.screen.bottom, g.screen.right, g.screen.bottom + subs);
    g.playlist = r(cx - px(LIST) - pad, px(TITLE), cx - pad, foot);
    g.seek = r(px(76), foot + px(4), cx - px(76), foot + px(32));
    g.clock = r(px(12), g.seek.top, px(62), g.seek.bottom);
    g.time = r(cx - px(62), g.seek.top, cx - px(12), g.seek.bottom);
    let c = cx / 2;
    let at = |x: i32| r(x, mid - px(20), x + px(40), mid + px(20));
    g.play_btn = r(c - px(24), mid - px(24), c + px(24), mid + px(24));
    g.prev_btn = at(g.play_btn.left - px(48));
    g.next_btn = at(g.play_btn.right + px(8));
    let mut x = cx - pad;
    let mut from_right = |part| { x -= px(40); let b = (part, at(x)); x -= px(4); b };
    g.tools = [(Part::Shuffle, at(g.prev_btn.left - px(44))), (Part::Repeat, at(g.next_btn.right + px(4))), from_right(Part::More), from_right(Part::Full), from_right(Part::List)];
    // a narrow window keeps the speaker and leaves its slider out
    if cx >= px(860) { g.vol = r(x - px(112), mid - px(14), x - px(12), mid + px(14)); x = g.vol.left - px(4); }
    g.vol_icon = at(x - px(40));
    g.name = r(px(16), mid - px(24), g.tools[0].1.left - px(12), mid + px(24));
    if open {
        let (cx, cy) = middle(g);
        g.open_btn = r(cx - px(70), cy + px(56), cx + px(70), cy + px(88));
    }
}

fn middle(g: &Geom) -> (i32, i32) { ((g.screen.left + g.screen.right) / 2, (g.screen.top + g.screen.bottom) / 2) }

/// Sees every message before the player does; Some = it was for the frame.
pub(super) fn message(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if !look() || FULL.get().is_some() { return None; }
    if msg == WM_GETMINMAXINFO {
        unsafe { (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: px(640), y: px(460) } };
        return Some(0);
    }
    unsafe { frame::message(h, msg, wp, lp, |p, across, zoomed| frame::hit(p, across, scale(), TITLE, zoomed, p[1] < px(TITLE))) }
}

/// The next kind of repeat: off, the list, this file.
pub(super) fn next_repeat(now: Repeat) -> Repeat {
    match now { Repeat::Off => Repeat::List, Repeat::List => Repeat::File, Repeat::File => Repeat::Off }
}

fn says(part: Part) -> String {
    match part {
        Part::Play => if PLAYING.get() { t!("Пауза\tПробел", "Pause\tSpace") } else { t!("Воспроизвести\tПробел", "Play\tSpace") }.into(),
        Part::Prev => t!("Предыдущий\tPage Up", "Previous\tPage Up").into(),
        Part::Next => t!("Следующий\tPage Down", "Next\tPage Down").into(),
        Part::Shuffle => if SHUFFLE.get() { t!("Перемешивание: вкл.", "Shuffle: On") } else { t!("Перемешивание: выкл.", "Shuffle: Off") }.into(),
        Part::Repeat => match REPEAT.get() {
            Repeat::Off => t!("Повтор: выкл.", "Repeat: Off"),
            Repeat::List => t!("Повтор: весь список", "Repeat: All"),
            Repeat::File => t!("Повтор: этот файл", "Repeat: One"),
        }.into(),
        Part::Speaker => if volume() > 0.0 { t!("Выключить звук\tM", "Mute\tM") } else { t!("Включить звук\tM", "Unmute\tM") }.into(),
        Part::Full => command(21),
        Part::List => command(22),
        Part::More => t!("Ещё", "See more").into(),
        _ => String::new(),
    }
}

fn slider(dc: HDC, s: f32, rc: RECT, at: f32, on: Touch) {
    let p = pal();
    let x = rc.left + ((rc.right - rc.left) as f32 * at.clamp(0.0, 1.0)).round() as i32;
    for (r, c) in faces::slider((rc.left, rc.right), (rc.top + rc.bottom) / 2, x, s, (p.bg, p.text, p.accent), on) {
        unsafe { winui::round(dc, r, c, r.bottom - r.top) };
    }
}

/// What the middle shows without a film: the picture of the album or a note, the name, which of how many; or how to begin.
fn stage(dc: HDC, g: &Geom, t: &strip::Type) {
    let (p, (cx, cy), rc) = (pal(), middle(g), g.screen);
    let faint = mix(p.bg, p.text, 0.6);
    let row = |y: i32, high: i32| r(rc.left + px(16), y, rc.right - px(16), y + high);
    let sign = |s: &str, r: RECT, pt: i32, c: u32| line(dc, Font::new(style::icon_face(), pt, 400).0, s, r, c, DT_CENTER);
    match SCREEN.with_borrow(Clone::clone) {
        ScreenKind::Video => {}
        ScreenKind::Empty => {
            sign("\u{E8D6}", row(cy - px(84), px(56)), 36, p.accent);
            line(dc, t.text.title, t!("Откройте медиафайл", "Open a media file"), row(cy - px(16), px(30)), p.text, DT_CENTER);
            line(dc, t.text.body, t!("…или перетащите его сюда", "or drop it here"), row(cy + px(16), px(24)), faint, DT_CENTER);
            let (hot, held) = UI.with_borrow(|u| (u.hot == Part::Open, u.pressed == Some(Part::Open)));
            let ink = unsafe { winui::button(dc, g.open_btn, px(8), (p.bg, p.text, p.accent), winui::Button { accent: true, over: hot as u8 as f32, held, off: false }) };
            line(dc, t.text.body, t!("Открыть файл", "Open file"), g.open_btn, ink, DT_CENTER);
        }
        ScreenKind::Audio(name, of) => {
            let side = (rc.bottom - rc.top - px(120)).min(rc.right - rc.left - px(64)).clamp(px(48), px(360));
            let top = cy - (side + px(72)) / 2;
            let tile = r(cx - side / 2, top, cx - side / 2 + side, top + side);
            if !art::draw(dc, tile, px(16)) {
                unsafe { winui::framed(dc, tile, mix(p.bg, p.accent, 0.22), mix(p.bg, p.accent, 0.4), px(16)) };
                sign("\u{E8D6}", tile, (side / px(1).max(1) / 4).max(16), p.accent);
            }
            let name = playing().map_or(name, |p| p.0); // without its ending
            line(dc, t.text.title, &name, row(tile.bottom + px(14), px(30)), p.text, DT_CENTER | DT_NOPREFIX);
            line(dc, t.text.body, &of, row(tile.bottom + px(46), px(24)), faint, DT_CENTER);
        }
    }
}

pub(super) fn draw(h: HWND, dc: HDC, rc: RECT) {
    let (p, g, s) = (pal(), geom(), scale());
    keep_none();
    kit::fill(dc, rc, p.bg);
    TYPE.with_borrow_mut(|f| {
        if f.as_ref().is_none_or(|f| f.s != s) { *f = Some(strip::Type::new(s)); }
        if let Some(t) = f { draw_all(h, dc, rc, &g, t); }
    });
}

fn draw_all(h: HWND, dc: HDC, rc: RECT, g: &Geom, t: &strip::Type) {
    let p = pal();
    stage(dc, g, t);
    let caption = SUB_LINE.with_borrow(Clone::clone);
    if g.full && g.subs.bottom > g.subs.top {
        kit::fill(dc, g.subs, 0);
        keep_opaque(g.subs, 0);
    }
    if !caption.is_empty() { paint::paint_caption(dc, g.subs, &caption, g.full, if g.full { 0xFF_FFFF } else { p.text }); }
    if g.full { return; }
    frame::paint(dc, rc.right, TITLE, unsafe { IsZoomed(h) } != 0, t);
    strip::title(h, dc, t, TITLE, frame::room(rc.right, t.s), t!("Медиаплеер", "Media Player"));
    if g.list_shown { paint::paint_playlist(dc, g); }
    let (hot, held, drag) = UI.with_borrow(|u| (u.hot, u.pressed, u.drag));
    let on = |part: Part| (hot == part, hot == part && held == Some(part));
    let grip = |part: Part| Touch { near: (hot == part || drag == Some(part)) as u8 as f32, down: (drag == Some(part)) as u8 as f32 };

    slider(dc, t.s, g.seek, PROG.get(), grip(Part::Seek));
    line(dc, t.text.small, &clock(POS.get()), g.clock, p.text, DT_CENTER);
    line(dc, t.text.small, &clock(DUR.get()), g.time, p.text, DT_CENTER);

    // what plays: its picture and name
    if let Some((name, of)) = playing() {
        let tile = r(g.name.left, g.name.top, g.name.left + px(48), g.name.bottom);
        if !art::draw(dc, tile, px(8)) {
            unsafe { winui::round(dc, tile, mix(p.bg, p.accent, 0.22), px(8)) };
            line(dc, t.sign, if SCREEN.with_borrow(|s| *s == ScreenKind::Video) { "\u{E8B2}" } else { "\u{E8D6}" }, tile, p.accent, DT_CENTER);
        }
        let row = |y: i32, high: i32| r(tile.right + px(12), tile.top + y, g.name.right, tile.top + y + high);
        line(dc, t.text.strong, &name, row(px(3), px(22)), p.text, DT_LEFT | DT_NOPREFIX);
        line(dc, t.text.small, &of, row(px(25), px(18)), mix(p.bg, p.text, 0.6), DT_LEFT);
    }

    strip::tool(dc, t, g.prev_btn, "\u{E892}", true, on(Part::Prev));
    strip::tool(dc, t, g.next_btn, "\u{E893}", true, on(Part::Next));
    let (over, down) = on(Part::Play);
    let (fill, ink) = winui::button_colors(p.bg, p.text, p.accent, winui::Button { accent: true, over: over as u8 as f32, held: down, off: false });
    let d = g.play_btn.right - g.play_btn.left;
    unsafe { winui::round(dc, g.play_btn, fill, d) };
    line(dc, t.text.icon, if PLAYING.get() { "\u{F8AE}" } else { "\u{F5B0}" }, g.play_btn, ink, DT_CENTER);
    keep_solid(dc, g.play_btn, d);

    for (part, r) in g.tools {
        let (sign, chosen) = match part {
            Part::Shuffle => ("\u{E8B1}", SHUFFLE.get()),
            Part::Repeat => (if REPEAT.get() == Repeat::File { "\u{E8ED}" } else { "\u{E8EE}" }, REPEAT.get() != Repeat::Off),
            Part::List => ("\u{E8FD}", g.list_shown),
            Part::Full => ("\u{E740}", false),
            _ => ("\u{E712}", false),
        };
        strip::tool(dc, t, r, if chosen { "" } else { sign }, true, on(part));
        if chosen {
            line(dc, t.sign, sign, r, p.accent, DT_CENTER);
            unsafe { winui::round(dc, RECT { left: r.left + px(16), right: r.right - px(16), top: r.bottom - px(5), bottom: r.bottom - px(2) }, p.accent, px(3)) };
        }
    }
    let vol = volume();
    strip::tool(dc, t, g.vol_icon, if vol <= 0.0 { "\u{E74F}" } else { ["\u{E993}", "\u{E994}", "\u{E995}"][(vol * 2.99) as usize % 3] }, true, on(Part::Speaker));
    if g.vol.right > g.vol.left { slider(dc, t.s, g.vol, vol, grip(Part::Volume)); }
    if held.is_none() && drag.is_none() {
        let at = match hot { Part::Play => Some(g.play_btn), Part::Prev => Some(g.prev_btn), Part::Next => Some(g.next_btn), Part::Speaker => Some(g.vol_icon), _ => g.tools.iter().find(|b| b.0 == hot && hot != Part::None).map(|b| b.1) };
        if let Some(at) = at { strip::tip(dc, t, at, (rc.right, rc.bottom), &says(hot)); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_lies_on_anything_else() {
        for (cx, cy, list) in [(640, 460, false), (640, 460, true), (900, 580, true), (1920, 1040, false)] {
            let mut g = Geom { list_shown: list, ..EMPTY_GEOM };
            let (cx, cy) = (px(cx), px(cy));
            place(&mut g, cx, cy, true, false);
            let mut v = vec![g.screen, g.subs, g.seek, g.clock, g.time, g.name, g.play_btn, g.prev_btn, g.next_btn, g.vol_icon, g.vol];
            v.extend(g.tools.map(|t| t.1));
            if list { v.push(g.playlist); }
            v.retain(|r| r.right != r.left && r.bottom != r.top);
            for (n, a) in v.iter().enumerate() {
                assert!(a.left >= 0 && a.right <= cx && a.top >= 0 && a.bottom <= cy && a.right > a.left, "{n} at {cx}");
                assert!(v[n + 1..].iter().all(|b| a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top), "{n} at {cx}");
            }
        }
    }

    #[test]
    fn repeat_goes_round() {
        assert_eq!([Repeat::Off, Repeat::List, Repeat::File].map(next_repeat), [Repeat::List, Repeat::File, Repeat::Off]);
    }
}
