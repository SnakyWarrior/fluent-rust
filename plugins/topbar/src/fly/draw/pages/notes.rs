//! topbar flyouts: a card of the notification list in the Windows 11 styles.
#![allow(unsafe_op_in_unsafe_fn)]

use super::*;
use super::start_tiles::subtle_hover;

/// One notification in `rc`, `x` its closing button: whose it is and when it came, its title, and the first line of the rest.
pub(super) unsafe fn card(dc: HDC, n: &crate::notif::Note, rc: RECT, x: RECT, [f_txt, f_small, f_semi, f_gs]: [HFONT; 4]) {
    let (over, id) = (OVER.get(), n.id as i32 & 0xFF_FFFF);
    let inside = over == Some(Act::NoteOpen(n.id)) || over == Some(Act::Note(n.id));
    let rest = mix(pal().bg, pal().text, if style().light() { 0.02 } else { 0.05 });
    fill(dc, rc, mix(pal().bg, pal().text, 0.1), sc(8));
    fill(dc, inset(rc, 1), rest, sc(8));
    glow(dc, 7_000_000 + id, over == Some(Act::NoteOpen(n.id)), inset(rc, 1), rest, subtle_hover(), sc(8));
    let (left, right) = (rc.left + sc(12), rc.right - sc(12));
    let head = RECT { left, top: rc.top + sc(6), right, bottom: rc.top + sc(26) };
    let mut name = head;
    if !n.aumid.is_empty() {
        let ic = cached_icon(&wide(&format!("shell:AppsFolder\\{}", n.aumid)), sc(16));
        if !ic.is_null() {
            crate::mac::draw_icon(dc, ic, left as f32, (rc.top + sc(8)) as f32, sc(16) as f32, 0.0);
            name.left += sc(24);
        }
    }
    SelectObject(dc, f_small);
    text(dc, &n.app, RECT { right: right - sc(84), ..name }, pal().dim, DT_LEFT);
    if inside {
        glow(dc, 8_000_000 + id, over == Some(Act::Note(n.id)), x, rest, mix(rest, pal().text, 0.1), sc(8));
        SelectObject(dc, f_gs);
        text(dc, "\u{E711}", x, pal().text, DT_CENTER);
    } else {
        text(dc, &n.time, head, pal().dim, DT_RIGHT);
    }
    let line = |top: i32| RECT { left, top: rc.top + sc(top), right, bottom: rc.top + sc(top + 22) };
    SelectObject(dc, f_semi);
    text(dc, if n.title.is_empty() { &n.text } else { &n.title }, line(28), pal().text, DT_LEFT);
    if !n.title.is_empty() {
        SelectObject(dc, f_txt);
        text(dc, &n.text.replace('\n', " "), line(50), pal().dim, DT_LEFT);
    }
}
