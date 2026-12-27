//! The look of an unfolded submenu: its row pressed in, with the accent mark, and the choices on a soft card under it.
use super::*;

/// Where a row lies in the card an unfolded submenu and its row make.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Part { Head, Inner, Last }

pub(super) fn part(n: &Now, id: u32, data: usize) -> Option<Part> {
    let top = n.subs.iter().find(|s| s.parent.is_none() && s.rows.is_some())?; // the others beside it are folded
    if top.id == id { return Some(Part::Head); }
    let mut last = top;
    let mut inside = false;
    for s in n.subs.iter().filter(|s| s.parent.is_none() == (s.id == top.id)) { inside |= s.rows.as_ref().is_some_and(|r| r.contains(&data)); }
    if !inside { return None; }
    // the last row of all: that of the last submenu, if that one is unfolded too
    while let Some(next) = n.subs.iter().find(|s| s.parent == Some(last.id) && s.rows.is_some() && place_in(last, s)) { last = next; }
    Some(if last.rows.as_ref().and_then(|r| r.last()) == Some(&data) { Part::Last } else { Part::Inner })
}

/// Whether the row of `inner` is the last one of `outer`.
fn place_in(outer: &Sub, inner: &Sub) -> bool { outer.rows.as_ref().and_then(|r| r.last()) == Some(&inner.data) }

/// Paints what lies behind a row of an unfolded submenu, the row itself pressed in and the choices on a soft card under it, and gives the
/// ground to paint the row on.
///
/// # Safety
/// `dc` is a valid DC.
pub unsafe fn card(dc: HDC, r: RECT, ground: u32, id: u32, data: usize) -> u32 { with(|n| unsafe { paint_card(n, dc, r, ground, id, data) }).unwrap_or(ground) }

pub(super) unsafe fn paint_card(n: &Now, dc: HDC, r: RECT, ground: u32, id: u32, data: usize) -> u32 {
    let Some(part) = part(n, id, data) else { return ground };
    let (sc, inset) = (|v: i32| (v as f32 * n.scale).round() as i32, n.painter.inset);
    let tone = super::super::mix(ground, super::super::pal().text, if part == Part::Head { 0.08 } else { 0.035 });
    let (gap, round) = (sc(2), sc(8));
    let plate = RECT {
        left: r.left + sc(inset), right: r.right - sc(inset),
        top: if part == Part::Head { r.top + gap } else { r.top - 2 * round },
        bottom: if part == Part::Last { r.bottom - gap } else { r.bottom + 2 * round },
    };
    unsafe {
        let saved = SaveDC(dc);
        IntersectClipRect(dc, r.left, r.top, r.right, r.bottom);
        super::super::winui::round(dc, plate, tone, round);
        RestoreDC(dc, saved);
    }
    tone
}

/// The accent mark on the row of a submenu that is unfolded; over the row's hover plate.
///
/// # Safety
/// `dc` is a valid DC.
pub unsafe fn mark(dc: HDC, r: RECT, id: u32) {
    if unfolded(id) != Some(true) { return; }
    let Some((inset, scale)) = with(|n| (n.painter.inset, n.scale)) else { return };
    let sc = |v: i32| (v as f32 * scale).round() as i32;
    let (left, mid) = (r.left + sc(inset), (r.top + r.bottom) / 2);
    unsafe { super::super::winui::round(dc, RECT { left, right: left + sc(3), top: mid - sc(8), bottom: mid + sc(8) }, super::super::windows_accent(super::super::style().light()).unwrap_or(super::super::pal().accent), sc(3)) };
}
