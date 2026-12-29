//! The move between a menu with a submenu folded and the same menu with it unfolded: the choices slide out from under their row and push
//! the rows below down. Two pictures of the menu make the move on a window of its own, so the real menu changes at once and unseen.
use super::super::popup::{band, dress};
use std::{mem::size_of, ptr::{null, null_mut}, time::Instant};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::{DwmFlush, DwmSetWindowAttribute}, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

const TIME: f32 = 0.22;
const END: i32 = 36;

/// The menu as it looks at one moment, premultiplied; `view`: where its rows are; `rows`: the data and the place of each, in view or not.
struct Shot { px: Vec<u32>, at: RECT, view: RECT, rows: Vec<(usize, i32, i32)> }

impl Shot {
    fn size(&self) -> (i32, i32) { (self.at.right - self.at.left, self.at.bottom - self.at.top) }
    fn find(&self, row: usize) -> Option<(i32, i32)> { self.rows.iter().find(|r| r.0 == row).map(|r| (r.1, r.2)) }
    fn shows(&self, row: usize) -> bool { self.find(row).is_some_and(|(y, h)| y >= self.view.top && y + h <= self.view.bottom) }
}

struct Canvas { dc: HDC, bitmap: HBITMAP, bits: *mut u32, w: i32, h: i32 }

impl Canvas {
    unsafe fn new(w: i32, h: i32) -> Option<Self> {
        let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..Default::default()
        }, ..Default::default() };
        unsafe {
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() { return None; }
            let dc = CreateCompatibleDC(null_mut());
            SelectObject(dc, bitmap);
            Some(Self { dc, bitmap, bits: bits.cast(), w, h })
        }
    }
    fn px(&mut self) -> &mut [u32] { unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize) } }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            DeleteDC(self.dc);
            DeleteObject(self.bitmap);
        }
    }
}

unsafe fn take(hwnd: HWND, menu: HMENU, glass: bool) -> Option<Shot> {
    unsafe {
        let (mut at, mut view, mut o) = (RECT::default(), RECT::default(), POINT::default());
        GetWindowRect(hwnd, &mut at);
        GetClientRect(hwnd, &mut view);
        ClientToScreen(hwnd, &mut o);
        OffsetRect(&mut view, o.x - at.left, o.y - at.top);
        let (w, h) = (at.right - at.left, at.bottom - at.top);
        if w <= 0 || h <= 0 { return None; }
        let mut c = Canvas::new(w, h)?;
        SendMessageW(hwnd, WM_PRINT, c.dc as usize, (PRF_CLIENT | PRF_NONCLIENT | PRF_ERASEBKGND) as isize);
        if band(hwnd) > 8 { super::super::popup::print_arrows(c.dc, hwnd); }
        GdiFlush();
        let ground = super::super::menu_ground();
        let rim = if glass { 0 } else { (ground & 255) << 16 | ground & 0xFF00 | ground >> 16 & 255 };
        let long = band(hwnd) > 8;
        let px = c.px().iter().enumerate().map(|(i, &p)| {
            let (x, y) = (i as i32 % w, i as i32 / w);
            let inside = x >= view.left && x < view.right && (long || y >= view.top && y < view.bottom);
            (if inside { p } else { rim }) | if glass { 0 } else { 0xFF00_0000 }
        }).collect();
        // Windows tells where the rows of a menu are that does not scroll; one that does starts with a whole row
        let first = MenuItemFromPoint(null_mut(), menu, POINT { x: o.x + (view.right - view.left) / 2, y: o.y + 1 }).max(0);
        let place = |pos: i32| { let mut r = RECT::default(); GetMenuItemRect(null_mut(), menu, pos as u32, &mut r); r };
        let off = view.top - place(first).top;
        let rows = (0..GetMenuItemCount(menu).max(0)).map(|pos| {
            let mut mi = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_DATA, ..Default::default() };
            GetMenuItemInfoW(menu, pos as u32, 1, &mut mi);
            let r = place(pos);
            (mi.dwItemData, r.top + off, r.bottom - r.top)
        }).collect();
        Some(Shot { px, at, view, rows })
    }
}

/// A part of the moving menu: rows both pictures have, or a run only one of them has, `high` in full and `seen` of it now.
#[derive(Debug, PartialEq)]
struct Part { row: usize, y: i32, high: i32, seen: i32, run: bool }

fn between(a: i32, b: i32, t: f32) -> i32 { a + ((b - a) as f32 * t).round() as i32 }

/// Where everything is at `t`, counted from row `key`, which both have.
fn parts(old: &[(usize, i32, i32)], new: &[(usize, i32, i32)], key: usize, t: f32) -> Vec<Part> {
    let has = |v: &[(usize, i32, i32)], row| v.iter().any(|r| r.0 == row);
    let (mut out, mut i, mut j): (Vec<Part>, _, _) = (Vec::new(), 0, 0);
    let run = |out: &mut Vec<Part>, r: (usize, i32, i32), seen: f32| {
        out.push(Part { row: r.0, y: 0, high: r.2, seen: (r.2 as f32 * seen * 1000.0) as i32, run: true });
    };
    while i < old.len() || j < new.len() {
        if i < old.len() && !has(new, old[i].0) { run(&mut out, old[i], 1.0 - t); i += 1; }
        else if j < new.len() && !has(old, new[j].0) { run(&mut out, new[j], t); j += 1; }
        else if i < old.len() && j < new.len() { out.push(Part { row: new[j].0, y: 0, high: new[j].2, seen: new[j].2, run: false }); i += 1; j += 1; }
        else { break; }
    }
    // a run moves as one piece: its last rows come out first
    let mut a = 0;
    while a < out.len() {
        if !out[a].run { a += 1; continue; }
        let b = (a..out.len()).find(|&k| !out[k].run).unwrap_or(out.len());
        let mut left = (out[a..b].iter().map(|p| p.seen).sum::<i32>() as f32 / 1000.0).round() as i32;
        for p in out[a..b].iter_mut().rev() {
            p.seen = p.high.min(left);
            left -= p.seen;
        }
        a = b;
    }
    let top = |v: &[(usize, i32, i32)]| v.iter().find(|r| r.0 == key).map_or(0, |r| r.1);
    let Some(at) = out.iter().position(|p| p.row == key) else { return out };
    let mut y = between(top(old), top(new), t);
    for p in &mut out[at..] { p.y = y; y += p.seen; }
    let mut y = out[at].y;
    for p in out[..at].iter_mut().rev() { y -= p.seen; p.y = y; }
    out
}

/// Paints the menu at `t` and gives its size. `full`: the menu after, not yet cut to the room there is.
fn compose(c: &mut Canvas, old: &Shot, new: &Shot, full: Option<&Shot>, key: usize, ground: u32, t: f32) -> (i32, i32) {
    let ((w0, h0), (w1, h1)) = (old.size(), new.size());
    let (w, h, wide) = (between(w0, w1, t), between(h0, h1, t), c.w);
    let (top, foot) = (between(old.view.top, new.view.top, t), h - between(h0 - old.view.bottom, h1 - new.view.bottom, t));
    let px = c.px();
    px.fill(ground);
    for p in parts(&old.rows, &new.rows, key, t) {
        let from = if let Some(full) = full.filter(|f| f.shows(p.row)) { full } else if new.shows(p.row) || old.find(p.row).is_none() || !old.shows(p.row) && new.find(p.row).is_some() { new } else { old };
        let Some((src, high)) = from.find(p.row) else { continue };
        let width = from.size().0.min(w);
        let skip = if p.run { high - p.seen } else { 0 }; // it comes out from under the row above: its foot shows first
        for line in 0..p.seen {
            let (y, s) = (p.y + line, src + skip + line);
            if y < top || y >= foot || s < from.view.top || s >= from.view.bottom { continue; }
            let (d, s) = ((y * wide) as usize, (s * from.size().0) as usize);
            px[d..d + width as usize].copy_from_slice(&from.px[s..s + width as usize]);
            // the arrow of a submenu keeps to the edge while the menu gets wider
            let edge = END.min(width) as usize;
            if !p.run && from.size().0 != w {
                let (end, own) = (d + w as usize, s + from.size().0 as usize - edge);
                if from.size().0 < w { px[d + width as usize - edge..end].fill(from.px[own - 1]); }
                px[end - edge..end].copy_from_slice(&from.px[own..own + edge]);
            }
        }
    }
    // the arrows of a menu that scrolls
    if new.view.top > 8 {
        for y in 0..top { // they come in from the edges
            let n = w1.min(w) as usize;
            let (d, s) = ((y * wide) as usize, ((new.view.top - top + y) * w1) as usize);
            px[d..d + n].copy_from_slice(&new.px[s..s + n]);
            let (d, s) = (((h - 1 - y) * wide) as usize, ((h1 - 1 - (new.view.top - top + y)) * w1) as usize);
            px[d..d + n].copy_from_slice(&new.px[s..s + n]);
        }
    }
    (w, h)
}

/// Lets `change` fold or unfold rows of the open popup and `fit` give it its place, and shows the way from the look before to the one
/// after. `key`: the data of the row clicked.
pub(super) unsafe fn run(hwnd: HWND, menu: HMENU, key: usize, glass: bool, change: impl FnOnce(), fit: impl FnOnce()) {
    unsafe {
        let Some(old) = (!hwnd.is_null() && crate::motion::enabled()).then(|| take(hwnd, menu, glass)).flatten() else { change(); return fit(); };
        let (w, h) = old.size();
        let hide = |hwnd: HWND, on: u32| DwmSetWindowAttribute(hwnd, 13, (&raw const on).cast(), 4); // DWMWA_CLOAK
        let class: Vec<u16> = "Static\0".encode_utf16().collect();
        let over = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE, class.as_ptr(), null(), WS_POPUP,
            old.at.left, old.at.top, w, h, null_mut(), null_mut(), GetModuleHandleW(null()), null());
        if over.is_null() { change(); return fit(); }
        dress(over, glass);
        let ground = if glass { 0 } else { 0xFF00_0000 | { let c = super::super::menu_ground(); (c & 255) << 16 | c & 0xFF00 | c >> 16 & 255 } };
        let show = |c: &Canvas, x: i32, y: i32, w: i32, h: i32| {
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(over, null_mut(), &POINT { x, y }, &SIZE { cx: w, cy: h }, c.dc, &POINT::default(), 0, &blend, ULW_ALPHA);
        };
        if let Some(mut c) = Canvas::new(w, h) {
            c.px().copy_from_slice(&old.px);
            // the two change places within one frame: glass over glass would light up
            hide(over, 1);
            show(&c, old.at.left, old.at.top, w, h);
            ShowWindow(over, SW_SHOWNOACTIVATE);
            DwmFlush();
            hide(over, 0);
            hide(hwnd, 1);
            DwmFlush();
            show(&c, old.at.left, old.at.top, w, h); // has Windows blur anew what is behind it now
        }
        change();
        let full = take(hwnd, menu, glass);
        fit();
        if let Some(new) = take(hwnd, menu, glass) && let Some(mut c) = Canvas::new(w.max(new.size().0), h.max(new.size().1)) {
            let start = Instant::now();
            loop {
                let t = (start.elapsed().as_secs_f32() / TIME).min(1.0);
                let ease = 1.0 - (1.0 - t).powi(4); // WinUI's fast-out curve
                let (w, h) = compose(&mut c, &old, &new, full.as_ref(), key, ground, ease);
                show(&c, between(old.at.left, new.at.left, ease), between(old.at.top, new.at.top, ease), w, h);
                if t >= 1.0 || DwmFlush() != 0 { break; }
            }
        }
        RedrawWindow(hwnd, null(), null_mut(), RDW_INVALIDATE | RDW_UPDATENOW | RDW_FRAME);
        DwmFlush();
        hide(hwnd, 0);
        super::super::popup::redress(hwnd, glass); // hidden and shown again, Windows forgets the colour of the glass
        DestroyWindow(over);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choices_slide_out_and_push_the_rows_below() {
        let old = [(1, 0, 30), (2, 30, 30), (3, 60, 30)];
        let new = [(1, 0, 30), (2, 30, 30), (8, 60, 40), (9, 100, 60), (3, 160, 30)];
        let at = |t| parts(&old, &new, 2, t).iter().map(|p| (p.row, p.y, p.seen)).collect::<Vec<_>>();
        assert_eq!(at(0.0), [(1, 0, 30), (2, 30, 30), (8, 60, 0), (9, 60, 0), (3, 60, 30)]);
        assert_eq!(at(0.5), [(1, 0, 30), (2, 30, 30), (8, 60, 0), (9, 60, 50), (3, 110, 30)], "the last choice first");
        assert_eq!(at(1.0).iter().map(|p| p.1).collect::<Vec<_>>(), [0, 30, 60, 100, 160]);
        let back = parts(&new, &old, 2, 1.0);
        assert_eq!((back.len(), back[4].y), (5, 60));
    }

    #[test]
    fn a_menu_that_scrolled_moves_its_own_row_too() {
        let (old, new) = ([(1, 0, 30), (2, 30, 30)], [(1, -30, 30), (2, 0, 30), (3, 30, 40)]);
        let p = parts(&old, &new, 2, 0.5);
        assert_eq!((p[0].y, p[1].y, p[2].y, p[2].seen), (-15, 15, 45, 20));
    }
}
