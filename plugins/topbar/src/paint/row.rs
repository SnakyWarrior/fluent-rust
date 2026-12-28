//! The row of the bar: Start, the pinned apps and the open windows.

use super::*;

/// Draws the row on a bar `h` high; `dragging` is the button that follows the pointer and where it is.
pub(super) unsafe fn paint_row(dc: HDC, l: &Layout, h: i32, hot: i32, fg: HWND, dragging: Option<(DragButton, i32)>, f_txt: HFONT) {
    SelectObject(dc, f_txt);
    let (inset, now) = (bar_btn_inset(), now_ms());
    let (top, bot) = (inset, h - inset);
    let mid = (top + bot) / 2;
    let active_bg = super::fluent::focused_bg();
    let rad = bar_btn_rad();
    let win98 = style() == i18n::style::Style::Win98;
    let mark_gap = bar_mark_gap();
    BTNS.with_borrow(|btns| {
        let n = btns.len().min(PRIMARY_N.get());
        // Hover and clock repaints normally find every app already at its target.
        let settled = dragging.is_none() && SLIDE.with_borrow(|slides| PINS.with_borrow(|pins| {
            row_settled(&btns[..n], pins, slides, |i| l.btn_pos(i))
        }));
        let keys: Vec<Option<DragButton>> = if settled { Vec::new() } else {
            (0..n).map(|i| if i == 0 { None } else { key_for_button(&btns[i]) }).collect()
        };
        let looks = PINS.with_borrow(|pins| motion::looks(&btns[..n], pins, fg, now));
        if looks.is_some() { motion::leaving(dc, now); }
        let last = dragging.as_ref().and_then(|(d, _)| keys.iter().position(|k| k.as_ref() == Some(d)));
        for i in (0..n).filter(|&i| Some(i) != last).chain(last) {
            let b = &btns[i];
            let lifted = dragging.as_ref().is_some_and(|(d, _)| keys[i].as_ref() == Some(d));
            if lifted { winrust_common::dwrite::flush_text_frame(); }
            let x = if lifted {
                let x = dragging.as_ref().map_or(0, |d| d.1).clamp(l.x0, (l.apps.0 - l.bw).max(l.x0));
                SLIDE.with_borrow_mut(|v| if let Some(e) = v.iter_mut().find(|(k, _)| Some(k) == keys[i].as_ref()) { e.1 = x as f32 }); // dropping glides from here
                x
            } else if settled || i == 0 { l.btn_pos(i as i32) } else { slide_x(&keys[i], l.btn_pos(i as i32)) };
            let bw = l.btn_width(i as i32);
            let r = RECT { left: x, top, right: x + bw, bottom: bot };
            let look = looks.as_ref().map(|v| v[i]);
            let labeled = show_labels() && i > 0 && !b.wins.is_empty() && bw > l.bw + sc(16);
            let act = b.wins.contains(&fg);
            let att = !act && flash_phase() && flashing_in(&b.wins); // flashing: blinks until it is activated (#129)
            let (th, ta, tp) = (if lifted { 1.0 } else { hv(i as i32, hot == i as i32) }, hv(2000 + i as i32, act), press_t(i as i32));
            // Windows 11 squeezes the icon by a fifth and does not lift it under the pointer
            let (small, up) = match look { Some(k) => ((1.0 - 0.2 * tp) * k.size, (k.lift * sc(4) as f32 / 4.0).round() as i32), None if fluent() => (1.0, 0), None => (1.0 - 0.10 * tp, (sc(1) as f32 * th) as i32) };
            let (mark, wide) = look.map_or((1.0, ta), |k| (k.mark, k.wide));
            if th > 0.01 || ta > 0.01 || tp > 0.0 {
                let base = if labeled { mix(pal().bg, pal().text, 0.05) } else { pal().bg };
                let over = if fluent() && !style().light() { mix(base, pal().text, 0.045) } else { pal().hover };
                let plate = pressed(mix(mix(base, over, th), active_bg, ta), base, tp);
                // an app's button has a hairline round it in Windows 11, Start's has none
                if fluent() && i > 0 { crate::material::plate(dc, r, plate, rad) } else { fill(dc, r, plate, rad) }
            } else if labeled || win98 || (win7_aero() && !b.wins.is_empty()) {
                // 98 buttons are always raised; 7 puts a glass tile under every running app
                let base = if win98 { pal().bg } else { mix(pal().bg, pal().text, 0.05) };
                fill(dc, r, base, rad);
            }
            if att {
                fill(dc, r, mix(pal().bg, pal().accent, 0.4), rad);
            }
            if i == 0 {
                // Windows logo in four tiles, lit from the top left; grows a little on hover, squeezes on click
                start_logo(dc, r, if fluent() { 0.0 } else { th }, tp);
                continue;
            }
            let ic = match b.pin {
                Some(p) => PINS.with_borrow(|pins| pins.get(p).map_or(null_mut(), |p| p.icon)),
                None => b.icon,
            };
            let ic = if ic.is_null() { b.wins.first().map_or(ic, |&w| icon_of(w)) } else { ic }; // a pin whose icon failed to load (#91)
            if labeled {
                let isz = (icon_px().min(labeled_icon_cap()).min((bot - top - sc(8)).max(sc(12))) as f32 * small) as i32;
                let (pl, gl) = bar_label_pad();
                let ix = x + pl;
                task_icon(dc, ic, ix, mid - isz / 2 - if fluent() { 0 } else { sc(1) } - up, isz, att, &b.wins);
                motion::drew(i, ic, (ix + isz / 2, mid, isz));
                let min = b.wins.iter().all(|&w| IsIconic(w) != 0);
                let tc = if act || att { pal().text } else if min { mix(pal().dim, pal().text, 0.3) } else { mix(pal().text, pal().dim, 0.15) };
                text(dc, &b.title, RECT { left: ix + isz + gl, top, right: x + bw - pl, bottom: bot - sc(2) }, tc, DT_LEFT);
                let pw = ((sc(8) as f32 + sc(16) as f32 * wide) * mark) as i32;
                let py = bot - mark_gap;
                let col = if act || att { pal().accent } else if min { mix(pal().dim, pal().bg, 0.45) } else { pal().dim };
                app_mark(dc, RECT { left: x + (bw - pw) / 2, top: py, right: x + (bw + pw) / 2, bottom: py + sc(3) }, bw, &b.wins, col, act || att, false);
            } else {
                // squeezes a little on click, lifts a pixel on hover; the size itself never changes
                let want = bar_compact_icon();
                let isz = (want.min(bw - sc(6)).min(bot - top - sc(4)) as f32 * small) as i32;
                task_icon(dc, ic, x + (bw - isz) / 2, mid - isz / 2 - if fluent() { 0 } else { sc(2) } - up, isz, att, &b.wins);
                motion::drew(i, ic, (x + bw / 2, mid - if fluent() { 0 } else { sc(2) }, isz));
                if !b.wins.is_empty() {
                    let min = b.wins.iter().all(|&w| IsIconic(w) != 0);
                    let pw = ((sc(6) as f32 + sc(if fluent() { 10 } else { 12 }) as f32 * wide) * mark) as i32; // the running-app pill stretches when its window is active
                    let py = bot - mark_gap;
                    let col = if act || att { pal().accent } else if fluent() { mix(pal().bg, pal().text, 0.49) } else if min { mix(pal().dim, pal().bg, 0.45) } else { pal().dim };
                    app_pill(dc, RECT { left: x + (bw - pw) / 2, top: py, right: x + (bw + pw) / 2, bottom: py + sc(3) }, bw, &b.wins, col, act || att);
                }
            }
        }
        if !settled {
            SLIDE.with_borrow_mut(|v| {
                v.retain(|(k, _)| keys.iter().any(|x| x.as_ref() == Some(k)));
                // Restore slot order after a drag so the next settled frame can zip the rows.
                if dragging.is_none() { v.sort_unstable_by(|a, b| a.1.total_cmp(&b.1)); }
            });
        }
    });
}

/// Compare borrowed identities in slot order, skipping Start. Even a fractional offset
/// needs slide_x to finish the glide before we can skip updating the slide list.
pub(super) fn row_settled(btns: &[Btn], pins: &[Pin], slides: &[(DragButton, f32)], target: impl Fn(i32) -> i32) -> bool {
    slides.len() == btns.len().saturating_sub(1) && btns.iter().skip(1).zip(slides).enumerate().all(|(i, (b, (key, x)))| {
        *x == target(i as i32 + 1) as f32 && match (b.pin, key) {
            (Some(p), DragButton::Pin(path)) => pins.get(p).is_some_and(|pin| pin.lnk == *path),
            (None, DragButton::Window(w)) => b.wins.first().is_some_and(|&hwnd| hwnd as isize == *w),
            _ => false,
        }
    })
}
