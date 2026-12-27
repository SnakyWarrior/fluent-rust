//! topbar flyouts: Search of the Windows 11 styles: its tabs and the rows of what was found.
#![allow(unsafe_op_in_unsafe_fn)]

use super::*;
use super::start_tiles::subtle_hover;
use crate::fly::seek;

/// The tabs under the field, WinUI's pivot: the one shown has a line of the accent under its name.
pub(super) unsafe fn tabs(dc: HDC, w: i32, f_txt: HFONT, f_semi: HFONT) {
    for (rc, act) in seek::tab_rects() {
        let Act::SeekTab(i) = act else { continue };
        let own = seek::TABS[i] == seek::tab();
        glow(dc, 6_000_000 + i as i32, OVER.get() == Some(act), rc, pal().bg, subtle_hover(), sc(8));
        SelectObject(dc, if own { f_semi } else { f_txt });
        text(dc, seek::tab_name(seek::TABS[i]), rc, if own { pal().text } else { mix(pal().text, pal().dim, 0.6) }, DT_CENTER);
        if own {
            let mid = (rc.left + rc.right) / 2;
            fill(dc, RECT { left: mid - sc(8), right: mid + sc(8), top: rc.bottom - sc(3), bottom: rc.bottom }, pal().accent, sc(3));
        }
    }
    fill(dc, r(0, seek::TOP - 8, w, seek::TOP - 7), mix(pal().bg, pal().line, 0.7), 0);
    SelectObject(dc, f_txt);
}

/// One result in `rc`: its icon, larger for the best match, its name, and under it what it is or the folder it is in.
pub(super) unsafe fn row(dc: HDC, rc: RECT, app: &AppEntry, best: bool, [f_txt, f_small, f_semi]: [HFONT; 3]) {
    let px = sc(if best { 40 } else { 24 });
    let (left, mid) = (rc.left + sc(12), (rc.top + rc.bottom) / 2);
    let ic = cached_icon(&app.path, px);
    if !ic.is_null() { crate::mac::draw_icon(dc, ic, left as f32, (mid - px / 2) as f32, px as f32, 0.0); }
    let at = RECT { left: left + px + sc(12), right: rc.right - sc(12), ..rc };
    let under = match app.found {
        Found::No if best => t!("Приложение", "App", ar: "تطبيق", ja: "アプリ", pt: "App", zh: "应用", es: "Aplicación", fr: "Application", tr: "Uygulama", tw: "應用程式", uk: "Програма", de: "App", pl: "Aplikacja"),
        Found::No => "",
        _ => app.path_str.rsplit_once('\\').map_or("", |p| p.0),
    };
    SelectObject(dc, if best { f_semi } else { f_txt });
    if under.is_empty() { return text(dc, &app.name, at, pal().text, DT_LEFT | DT_END_ELLIPSIS); }
    text(dc, &app.name, RECT { top: mid - sc(19), bottom: mid, ..at }, pal().text, DT_LEFT | DT_END_ELLIPSIS);
    SelectObject(dc, f_small);
    text(dc, under, RECT { top: mid, bottom: mid + sc(18), ..at }, pal().dim, DT_LEFT | DT_PATH_ELLIPSIS);
    SelectObject(dc, f_txt);
}
