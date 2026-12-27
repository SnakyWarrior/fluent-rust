//! topbar flyouts: where the cards of the notification list stand.

use super::*;

/// Drawing and hit testing share the same rows. Expand into the existing notification area.
pub(super) fn note_cards(list: &[crate::notif::Note], w: i32) -> impl Iterator<Item = (&crate::notif::Note, RECT, RECT)> {
    let note_y = cal_metrics().note_y;
    let reading = READING.get().filter(|id| list.iter().any(|n| n.id == *id));
    list.iter().filter(move |n| reading.is_none_or(|id| id == n.id))
        .take(crate::notif::rows()).enumerate().map(move |(i, n)| {
            if crate::fluent() && reading.is_none() {
                let top = note_y + 40 + 84 * i as i32;
                return (n, r(14, top, w - 14, top + 78), r(w - 46, top + 4, w - 18, top + 28));
            }
            let top = note_y + 40 + 56 * i as i32;
            let bottom = if reading.is_some() { note_y + NOTES_H - 10 } else { top + 50 };
            (n, r(14, top, w - 14, bottom), r(w - 48, top + 8, w - 20, top + 36))
        })
}
