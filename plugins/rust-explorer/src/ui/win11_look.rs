//! The Windows 11 layout's shared details, measured on the real File Explorer: its accent, two-colour command icons,
//! dates in the user's own format and the status line with the two view buttons.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use winrust_common::reg;
use windows_sys::Win32::Globalization::{DATE_SHORTDATE, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS};

/// Options that are off in the classic layout and that Explorer always has. Tests keep the classic defaults: the options are
/// process-wide, the layout is not.
pub(crate) fn by_default() -> bool { win11::enabled() && !cfg!(test) }

/// Whether the option kept in marker `file` is on: its marker says the opposite of the layout's default.
pub(crate) fn option_in(dir: &Path, file: &str) -> bool {
    let on = by_default();
    dir.join(if on { format!("no-{file}") } else { file.into() }).exists() != on
}

pub(crate) fn set_option_in(dir: &Path, file: &str, on: bool) {
    let default = by_default();
    let p = dir.join(if default { format!("no-{file}") } else { file.into() });
    if on != default {
        let _ = fs::create_dir_all(dir);
        let _ = fs::write(p, "1");
    } else {
        let _ = fs::remove_file(p);
    }
}

/// The width of the left pane in Windows' own Explorer, until it is dragged here.
pub(super) fn explorer_pane_w() -> Option<i32> {
    if !by_default() { return None; }
    let v = reg::values(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Modules\GlobalSettings\Sizer").into_iter().find(|v| v.0 == "PageSpaceControlSizer")?.2;
    Some(i32::from_le_bytes(v.get(..4)?.try_into().ok()?))
}

/// An accent outline round the row the keyboard is on, once a key was used in the window.
pub(super) unsafe fn key_frame(dc: HDC, list: HWND, i: usize, card: RECT, bg: u32) {
    let hides = SendMessageW(list, WM_QUERYUISTATE, 0, 0) as u32 & UISF_HIDEFOCUS != 0;
    if hides || GetFocus() != list || SendMessageW(list, LVM_GETITEMSTATE, i, LVIS_FOCUSED as isize) == 0 { return; }
    fill(dc, card, accent(), card_round());
    fill(dc, rc(card.left + sc(2), card.top + sc(2), card.right - sc(2), card.bottom - sc(2)), bg, card_round() - sc(2));
}

/// The accent Explorer paints with: the second lighter shade of the Windows accent on dark, the first darker one on light.
pub(crate) fn accent() -> u32 {
    let style = winrust_common::style::style();
    if style.is_win11() { pal().accent } else { winrust_common::style::windows_accent(style.light()).unwrap_or(pal().accent) }
}

/// Where a 16 px command glyph is painted in the accent: boxes `[left, top, right, bottom]` in its own 16 x 16 square.
pub(crate) type Tint = &'static [[i32; 4]];
pub(super) const TINT_NEW: Tint = &[[4, 4, 12, 12]];
pub(super) const TINT_SORT: Tint = &[[8, 0, 17, 16]];
pub(super) const TINT_SIDE: Tint = &[[10, 0, 16, 16]];
pub(super) const TINT_SHARE: Tint = &[[4, 0, 17, 11]];
/// Cut, copy, paste, rename, delete, PowerShell, PowerShell as administrator.
pub(super) const TINT_CMDS: [Tint; 7] = [&[[0, 9, 16, 17]], &[[5, 0, 16, 12]], &[[6, 5, 16, 17]], &[[3, 4, 8, 12], [8, 0, 13, 17]], &[], &[[2, 5, 8, 12]], &[[8, 7, 17, 17]]];

/// The same glyphs in a menu.
pub(crate) fn tint_of(glyph: &str) -> Tint {
    match glyph {
        "\u{E8CB}" => TINT_SORT,
        "\u{E72D}" => TINT_SHARE,
        _ => CMD_GLYPHS.iter().position(|&g| g == glyph).map_or_else(|| win11_tints::of(glyph), |i| TINT_CMDS[i]),
    }
}

/// A command glyph in the middle of `r` (its font is selected): `ink`, and the accent inside `tint`.
pub(crate) unsafe fn two_tone(dc: HDC, glyph: &str, r: RECT, tint: Tint, enabled: bool) {
    let ink = if enabled { pal().text } else { off() };
    if tint.is_empty() { return text(dc, glyph, r, ink, DT_CENTER); }
    let (x, y) = ((r.left + r.right - sc(16)) / 2, (r.top + r.bottom - sc(16)) / 2);
    let (lit, rest) = (CreateRectRgn(0, 0, 0, 0), CreateRectRgn(r.left, r.top, r.right, r.bottom));
    for t in tint {
        let part = CreateRectRgn(x + sc(t[0]), y + sc(t[1]), x + sc(t[2]), y + sc(t[3]));
        CombineRgn(lit, lit, part, RGN_OR);
        DeleteObject(part);
    }
    CombineRgn(rest, rest, lit, RGN_DIFF);
    for (clip, c) in [(lit, if enabled { accent() } else { mix(accent(), pal().bg, 0.6) }), (rest, ink)] {
        SelectClipRgn(dc, clip);
        text(dc, glyph.trim_end_matches('\u{200B}'), r, c, DT_CENTER);
    }
    SelectClipRgn(dc, ptr::null_mut());
    for q in win11_tints::filled(glyph) { fill(dc, rc(x + sc(q[0]), y + sc(q[1]), x + sc(q[2]), y + sc(q[3])), if enabled { accent() } else { mix(accent(), pal().bg, 0.6) }, sc(3)); }
    DeleteObject(lit);
    DeleteObject(rest);
}

/// GDI+ marks what it fills as opaque and GDI does not. On a window that a tool makes translucent the two would differ:
/// a light card would come out darker than the glass round it.
pub(super) unsafe fn clear_alpha(dc: HDC, r: RECT) {
    const PATTERN_AND: u32 = 0x00A0_00C9;
    let prev = SetDCBrushColor(dc, 0x00FF_FFFF);
    let old = SelectObject(dc, GetStockObject(DC_BRUSH));
    PatBlt(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, PATTERN_AND);
    SelectObject(dc, old);
    SetDCBrushColor(dc, prev);
}

/// The style is Windows 11 light or dark: buttons light up, dim while held and act when let go, as WinUI's do.
pub(crate) fn fluent() -> bool { winrust_common::style::style().is_win11() }

/// Puts the finished chrome on screen, the tab strip on Mica.
pub(super) unsafe fn show_chrome(bar: HWND, wdc: HDC, dc: HDC, cr: RECT) {
    let strip = if win11::enabled() { sc(40) } else { 0 };
    let tint = if strip > 0 { winrust_common::style::mica(GetParent(bar), strip, Some(pal().bg)) } else { None };
    let clear = tint.is_some_and(|t| winrust_common::style::blit_clear(wdc, dc, RECT { bottom: strip, ..cr }, pal().bg, t));
    let top = if clear { strip } else { 0 };
    BitBlt(wdc, 0, top, cr.right, cr.bottom - top, dc, 0, top, SRCCOPY);
}

/// The tab shown: round at the top, and its foot curves outwards into the row below.
pub(super) unsafe fn tab_shape(dc: HDC, t: RECT, c: u32) {
    use windows_sys::Win32::Graphics::GdiPlus::*;
    let (mut g, mut path, mut br) = (ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
    if winrust_common::style::style().square() || GdipCreateFromHDC(dc, &mut g) != 0 { return fill(dc, t, c, 0); }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
    let (l, top, r, b, head, foot) = (t.left as f32, t.top as f32, t.right as f32, t.bottom as f32, sc(16) as f32, sc(8) as f32);
    GdipCreatePath(FillModeAlternate, &mut path);
    GdipAddPathArc(path, l - foot, b - foot, foot, foot, 90.0, -90.0);
    GdipAddPathArc(path, l, top, head, head, 180.0, 90.0);
    GdipAddPathArc(path, r - head, top, head, head, 270.0, 90.0);
    GdipAddPathArc(path, r, b - foot, foot, foot, 180.0, -90.0);
    GdipClosePathFigure(path);
    GdipCreateSolidFill(0xFF00_0000 | (c & 255) << 16 | (c & 0xFF00) | (c >> 16 & 255), &mut br);
    GdipFillPath(g, br as *mut GpBrush, path);
    GdipDeleteBrush(br as *mut GpBrush);
    GdipDeletePath(path);
    GdipDeleteGraphics(g);
    clear_alpha(dc, rc(t.left - sc(4), t.top, t.right + sc(4), t.bottom));
}

/// The icon, the label's colour and the name on a tab; a narrow tab keeps what fits.
pub(super) unsafe fn tab_face(dc: HDC, t: RECT, closes: bool, (name, icon): &(String, i32), color: Option<u32>) {
    let wide = t.right - t.left > sc(70);
    if !wide && (closes || t.right - t.left < sc(32)) { return; }
    folder_icon(dc, t.left + sc(16), (t.top + t.bottom) / 2, *icon);
    if let Some(c) = color { spot(dc, t.left + sc(26), t.bottom - sc(10), c); }
    SelectObject(dc, kept_font(12, 400, ui_face()) as HFONT);
    if wide { text(dc, name, rc(t.left + sc(34), t.top, t.right - sc(32), t.bottom), pal().text, DT_LEFT); }
}

/// The sign of the details view, `n` lines in the middle of `r`.
pub(super) unsafe fn lines(dc: HDC, r: RECT, w: i32, n: i32, c: u32) {
    let (x, y) = ((r.left + r.right - sc(w)) / 2, (r.top + r.bottom - sc(3 * n - 2)) / 2);
    for i in 0..n { fill(dc, rc(x, y + sc(3 * i), x + sc(w), y + sc(3 * i) + sc(1).max(1)), c, 0); }
}

/// Width of `s` in the interface font, `px` high.
pub(super) fn text_w(s: &str, px: i32) -> i32 {
    unsafe {
        let dc = GetDC(ptr::null_mut());
        let old = SelectObject(dc, kept_font(px, 400, ui_face()) as HFONT);
        let width = label_width(dc, s);
        SelectObject(dc, old);
        ReleaseDC(ptr::null_mut(), dc);
        width
    }
}

/// Date and time as Explorer shows them: the short formats of the user's region.
pub(crate) fn date(ft: u64) -> String {
    use windows_sys::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime}};
    if ft == 0 { return String::new(); }
    let f = FILETIME { dwLowDateTime: ft as u32, dwHighDateTime: (ft >> 32) as u32 };
    let (mut utc, mut local, mut day, mut time) = (SYSTEMTIME::default(), SYSTEMTIME::default(), [0u16; 80], [0u16; 80]);
    unsafe {
        if FileTimeToSystemTime(&f, &mut utc) == 0 || SystemTimeToTzSpecificLocalTime(ptr::null(), &utc, &mut local) == 0 { return String::new(); }
        // the last unit of each buffer is never written: both texts end
        GetDateFormatEx(ptr::null(), DATE_SHORTDATE, &local, ptr::null(), day.as_mut_ptr(), 79, ptr::null());
        GetTimeFormatEx(ptr::null(), TIME_NOSECONDS, &local, ptr::null(), time.as_mut_ptr(), 79);
        format!("{} {}", wstr(day.as_ptr()), wstr(time.as_ptr()))
    }
}

/// The space between a details row's icon and its name.
pub(crate) fn name_gap() -> i32 { sc(if win11::enabled() { 5 } else { 12 }) }
/// Corner size of a details row's card.
pub(crate) fn card_round() -> i32 { sc(if win11::enabled() { 8 } else { 10 }) }

/// The view buttons at the right end of the status line `strip`: details, large icons.
fn view_buttons(strip: RECT) -> [RECT; 2] {
    let mid = (strip.top + strip.bottom) / 2;
    [39, 16].map(|x| rc(strip.right - sc(x + 11), mid - sc(12), strip.right - sc(x - 11), mid + sc(12)))
}

pub(super) unsafe fn paint_view_buttons(dc: HDC, strip: RECT) {
    let thumbs = ST.with(|s| s.try_borrow().is_ok_and(|s| s.thumbs));
    let [details, icons] = view_buttons(strip);
    for (i, r) in [details, icons].into_iter().enumerate() {
        let hot = hv(5900 + i as i32, VIEW_HOT.get() == i as i32);
        let tone = if (i == 1) == thumbs { 0.14 + 0.05 * hot } else { 0.09 * hot };
        if tone > 0.001 { fill(dc, r, mix(pal().bg, pal().text, tone), sc(8)); }
        view_sign(dc, r, i == 1, mix(pal().bg, pal().text, tone));
    }
}

/// The sign of a view button in the middle of `r`, with round corners and round line ends as Windows' own: four lines, or a picture in its frame.
unsafe fn view_sign(dc: HDC, r: RECT, picture: bool, under: u32) {
    use windows_sys::Win32::Graphics::GdiPlus::*;
    let (mut g, mut pen): (*mut GpGraphics, *mut GpPen) = (ptr::null_mut(), ptr::null_mut());
    if GdipCreateFromHDC(dc, &mut g) != 0 { return; }
    let c = pal().text;
    let argb = 0xFF00_0000 | (c & 0xFF) << 16 | c & 0xFF00 | c >> 16 & 0xFF;
    let s = SCALE.get();
    let (x, y) = ((r.left + r.right) as f32 / 2.0, (r.top + r.bottom) as f32 / 2.0);
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
    GdipCreatePen1(argb, 1.2 * s, UnitPixel, &mut pen);
    GdipSetPenLineCap197819(pen, LineCapRound, LineCapRound, DashCapRound);
    if !picture { for i in 0..4 { let at = y + (i as f32 * 3.0 - 4.5) * s; GdipDrawLine(g, pen, x - 6.0 * s, at, x + 6.0 * s, at); } }
    GdipDeletePen(pen);
    GdipDeleteGraphics(g);
    if !picture { return; }
    let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    fill(dc, rc(x - sc(7), y - sc(6), x + sc(7), y + sc(6)), c, sc(6));
    fill(dc, rc(x - sc(6), y - sc(5), x + sc(6), y + sc(5)), under, sc(4));
    fill(dc, rc(x - sc(4), y - sc(3), x + sc(4), y + sc(1)), c, sc(2));
}

thread_local! { static VIEW_HOT: std::cell::Cell<i32> = const { std::cell::Cell::new(-1) }; } // the view button under the pointer, -1: none

/// The pointer moved over the window (`m` = WM_MOUSEMOVE) or left it: the view button under it is lit.
pub(crate) unsafe fn status_hover(h: HWND, m: u32, lp: LPARAM) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
    if !win11::enabled() { return; }
    let mut cr = RECT::default();
    GetClientRect(h, &mut cr);
    let strip = rc(0, cr.bottom - sc(STATUS_H), cr.right, cr.bottom);
    let at = if m == WM_MOUSEMOVE { view_buttons(strip).iter().position(|r| inside(r, lp as i16 as i32, (lp >> 16) as i16 as i32)) } else { None };
    if VIEW_HOT.replace(at.map_or(-1, |i| i as i32)) == at.map_or(-1, |i| i as i32) { return; }
    if at.is_some() { TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); }
    status_dirty(h);
}

/// A press on the window at `lp`: true if it was on a view button, which then switched the view.
pub(crate) unsafe fn status_press(h: HWND, lp: LPARAM) -> bool {
    if !win11::enabled() { return false; }
    let mut cr = RECT::default();
    GetClientRect(h, &mut cr);
    let strip = rc(0, cr.bottom - sc(STATUS_H), cr.right, cr.bottom);
    let Some(i) = view_buttons(strip).iter().position(|r| inside(r, lp as i16 as i32, (lp >> 16) as i16 as i32)) else { return false };
    crate::set_thumbs(h, i == 1);
    status_dirty(h);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_has_a_day_and_a_time() {
        assert_eq!(date(0), "");
        assert!(date(132_000_000_000_000_000).split_whitespace().count() >= 2);
    }

    #[test]
    fn the_view_buttons_do_not_touch() {
        set_dpi(96);
        let [a, b] = view_buttons(rc(0, 100, 800, 126));
        assert!(a.right <= b.left && b.right <= 800 && a.top >= 100 && b.bottom <= 126);
    }

    #[test]
    fn the_powershell_buttons_never_reach_details() {
        win11::set_test_layout(true);
        for cw in (300..2400).step_by(20) {
            let l = layout(cw, 1);
            assert!(matches!(l.cmds.len(), 0 | 5 | 7), "cw={cw}");
            if let [.., a, b] = l.cmds[..] && l.cmds.len() == 7 {
                assert!(l.view.right <= a.left && a.right <= b.left && b.right <= l.more.left && l.more.right <= l.side.left, "cw={cw}");
            }
        }
        assert_eq!(layout(1200, 1).cmds.len(), 7);
        win11::set_test_layout(false);
    }
}
