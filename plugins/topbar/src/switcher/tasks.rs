//! topbar: Task View. The Alt+Tab grid over the whole work area, and along its foot the virtual desktops: go to one, open
//! another, close one. Windows keeps the desktops, so they are asked for through its own shortcuts, which need Explorer.

use super::*;
use crate::surface::Surface;

const PICTURE: u32 = WM_APP + 60; // the wallpaper is read: wp is the bitmap

thread_local! {
    pub(crate) static OPEN: Cell<bool> = const { Cell::new(false) }; // the grid is Task View, not Alt+Tab
    static STRIP: Cell<HWND> = const { Cell::new(null_mut()) };
    static DESKS: RefCell<(usize, Vec<String>)> = const { RefCell::new((0, Vec::new())) }; // the one in use, all their names
    static OVER: Cell<Option<(usize, bool)>> = const { Cell::new(None) }; // the tile under the pointer, and whether on its ×
    static WALL: Cell<(isize, i32, i32)> = const { Cell::new((0, 0, 0)) }; // the picture and its size
    static CANVAS: RefCell<Surface> = RefCell::default();
}

/// Opened or closed by the bar's button and by Win+Tab.
pub(crate) unsafe fn toggle_task_grid() {
    if IsWindowVisible(SWWND.get()) != 0 {
        SWITCHING.store(false, Relaxed);
        alt_done(true);
    } else {
        SWITCHING.store(true, Relaxed);
        OPEN.set(fluent());
        alt_tab(false);
    }
}

/// Task View or Alt+Tab on its own, for `--preview tasks` and `--preview alttab`.
pub(crate) unsafe fn preview(view: bool) {
    EXPLORER_UP.store(true, Relaxed); // the strip shows too
    SWWND.set(crate::snap::popup("topbar_alttab", sw_proc, 0));
    if view { toggle_task_grid(); } else { alt_tab(false); }
}

/// How high the strip is; nothing without Explorer, which keeps the desktops.
fn high() -> i32 { if EXPLORER_UP.load(Relaxed) { sc(190) } else { 0 } }

/// The work area the view covers, and the part of it for the cards.
pub(super) unsafe fn area(mon: RECT) -> (RECT, i32) {
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..zeroed() };
    let a = if GetMonitorInfoW(MonitorFromRect(&mon, MONITOR_DEFAULTTONEAREST), &mut mi) != 0 { mi.rcWork } else { mon };
    (a, a.bottom - a.top - high())
}

/// The tiles from (0, 0): one for each desktop, the last for a new one. They shrink when there are many.
fn tiles(n: usize, wide: i32, high: i32, one: i32, gap: i32, edge: i32) -> Vec<RECT> {
    let count = n as i32 + 1;
    let w = one.min((wide - gap * (count + 1)) / count).max(1);
    let left = (wide - count * w - (count - 1) * gap) / 2;
    (0..count).map(|i| { let x = left + i * (w + gap); RECT { left: x, top: edge, right: x + w, bottom: high - edge } }).collect()
}

fn here(h: HWND) -> Vec<RECT> {
    let mut r = unsafe { zeroed::<RECT>() };
    unsafe { GetClientRect(h, &mut r) };
    tiles(DESKS.with_borrow(|d| d.1.len()), r.right, r.bottom, sc(244), sc(4), sc(16))
}

/// The strip under the cards, on top of the view.
pub(super) unsafe fn show(a: RECT) {
    if high() == 0 { return; }
    DESKS.set(crate::run::desktops_named());
    let mut h = STRIP.get();
    if h.is_null() || IsWindow(h) == 0 {
        h = crate::snap::popup("topbar_desks", proc, 0);
        STRIP.set(h);
    }
    if h.is_null() { return; }
    OVER.set(None);
    crate::material::round(h, a.right - a.left, high(), 0);
    SetWindowPos(h, HWND_TOPMOST, a.left, a.bottom - high(), a.right - a.left, high(), SWP_NOACTIVATE | SWP_SHOWWINDOW);
    InvalidateRect(h, null(), 0);
    let to = h as usize;
    crate::shared::spawn(move || {
        let b = winrust_common::wallpaper::shown().map_or(0, |p| winrust_common::wallpaper::bitmap(&p));
        if b != 0 && unsafe { PostMessageW(to as HWND, PICTURE, b as usize, 0) } == 0 { unsafe { DeleteObject(b as _) }; }
    });
}

pub(super) unsafe fn hide() {
    OPEN.set(false);
    let h = STRIP.get();
    if h.is_null() { return; }
    ShowWindow(h, SW_HIDE);
    picture(0);
}

/// Keeps the new wallpaper and lets the old one go: a whole screen of pixels is not kept while the view is closed.
unsafe fn picture(b: isize) {
    let mut bm: BITMAP = zeroed();
    if b != 0 { GetObjectW(b as _, size_of::<BITMAP>() as i32, (&raw mut bm).cast()); }
    let old = WALL.replace((b, bm.bmWidth, bm.bmHeight)).0;
    if old != 0 { DeleteObject(old as _); }
}

/// The part of a `w` x `h` picture that fills a box of `bw` x `bh`: x, y, width, height.
fn filling(w: i32, h: i32, bw: i32, bh: i32) -> [i32; 4] {
    let (w64, h64, bw, bh) = (w as i64, h as i64, bw.max(1) as i64, bh.max(1) as i64);
    if w64 * bh > h64 * bw { let cut = (h64 * bw / bh) as i32; [(w - cut) / 2, 0, cut, h] } else { let cut = (w64 * bh / bw) as i32; [0, (h - cut) / 2, w, cut] }
}

fn close_at(t: &RECT) -> RECT { let s = sc(24); RECT { left: t.right - s - sc(4), top: t.top + sc(4), right: t.right - sc(4), bottom: t.top + sc(4) + s } }

unsafe fn paint(c: &mut Surface, r: RECT, all: &[RECT]) {
    let dc = c.dc;
    crate::material::ground(dc, r, pal().bg, 0);
    let base = if style().light() { 0x00EB_EBEB } else { 0x0014_1414 };
    let strip = RECT { left: sc(10), top: sc(8), right: r.right - sc(10), bottom: r.bottom - sc(8) };
    fill(dc, strip, base, sc(16));
    i18n::style::keep_solid(dc, strip, sc(16));
    SetBkMode(dc, TRANSPARENT as i32);
    let (label, glyph) = (c.font(ui_face(), sc(12), 400), c.font(winrust_common::style::icon_face(), sc(16), 400));
    let old = SelectObject(dc, label);
    DESKS.with_borrow(|(cur, names)| for (i, t) in all.iter().enumerate() {
        let (on, over) = (i == *cur, OVER.get().filter(|o| o.0 == i));
        let held = crate::material::held(over.is_some());
        let face = mix(base, pal().text, if held { 0.08 } else if over.is_some() { 0.14 } else { 0.1 });
        if over.is_some() || on { fill(dc, *t, face, sc(12)); }
        let Some(name) = names.get(i) else {
            if over.is_none() { fill(dc, *t, mix(base, pal().text, 0.06), sc(12)); }
            let middle = (t.top + t.bottom) / 2;
            SelectObject(dc, glyph);
            text(dc, "\u{E710}", RECT { top: middle - sc(28), bottom: middle, ..*t }, pal().text, DT_CENTER);
            SelectObject(dc, label);
            text(dc, crate::run::new_desktop_name(), RECT { top: middle, bottom: middle + sc(24), ..*t }, pal().text, DT_CENTER);
            continue;
        };
        text(dc, name, RECT { left: t.left + sc(10), top: t.top + sc(4), right: t.right - sc(32), bottom: t.top + sc(28) }, pal().text, 0);
        let p = RECT { left: t.left + sc(8), top: t.top + sc(32), right: t.right - sc(8), bottom: t.bottom - sc(10) };
        let (b, w, h) = WALL.get();
        if b == 0 { fill(dc, p, mix(pal().bg, pal().text, 0.18), sc(4)); } else {
            let from = CreateCompatibleDC(dc);
            let was = SelectObject(from, b as _);
            let [sx, sy, sw, sh] = filling(w, h, p.right - p.left, p.bottom - p.top);
            SetStretchBltMode(dc, HALFTONE);
            StretchBlt(dc, p.left, p.top, p.right - p.left, p.bottom - p.top, from, sx, sy, sw, sh, SRCCOPY);
            SelectObject(from, was);
            DeleteDC(from);
        }
        if on { fill(dc, { let mid = (t.left + t.right) / 2; RECT { left: mid - sc(16), top: t.bottom - sc(4), right: mid + sc(16), bottom: t.bottom - sc(1) } }, pal().accent, sc(3)); }
        if names.len() > 1 && over.is_some() {
            let (x, hot) = (close_at(t), over.is_some_and(|o| o.1));
            if hot { fill(dc, x, 0x001C_2BC4, sc(4)); }
            SelectObject(dc, glyph);
            text(dc, "\u{E8BB}", x, if hot { 0x00FF_FFFF } else { pal().text }, DT_CENTER);
            SelectObject(dc, label);
        }
    });
    SelectObject(dc, old);
}

/// A tile was pressed: the view closes first, so that the desktop it leads to gets the keys.
unsafe fn press(i: usize, on_x: bool) {
    let (cur, n) = DESKS.with_borrow(|d| (d.0, d.1.len()));
    SWITCHING.store(false, Relaxed);
    alt_done(true);
    if i >= n { return keys(&[VK_CONTROL, VK_LWIN, b'D' as u16]); }
    let by = i as isize - cur as isize;
    crate::run::step_desktops(by);
    if !on_x { return; }
    keys(&[VK_CONTROL, VK_LWIN, VK_F4]);
    // Windows goes to the desktop before the closed one, or to the next when it was the first
    if by != 0 { crate::run::step_desktops(back_after(i, cur)); }
}

/// The steps from where Windows lands after closing desktop `i` back to `cur`, which then has its new place.
fn back_after(i: usize, cur: usize) -> isize {
    let (lands, place) = (i.saturating_sub(1) as isize, if i < cur { cur - 1 } else { cur } as isize);
    place - lands
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = || {
        let (x, y) = ((lp & 0xFFFF) as i16 as i32, (lp >> 16) as i16 as i32);
        let inside = |r: &RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
        let n = DESKS.with_borrow(|d| d.1.len());
        here(h).iter().enumerate().find(|(_, t)| inside(t)).map(|(i, t)| (i, n > 1 && i < n && inside(&close_at(t))))
    };
    match m {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let wdc = BeginPaint(h, &mut ps);
            let mut r: RECT = zeroed();
            GetClientRect(h, &mut r);
            CANVAS.with_borrow_mut(|c| if c.resize(wdc, r.right, r.bottom, false) {
                paint(c, r, &here(h));
                crate::material::show(h, wdc, c.dc, r);
            });
            EndPaint(h, &ps);
        }
        WM_ERASEBKGND => return 1,
        PICTURE => if IsWindowVisible(h) != 0 { picture(wp as isize); InvalidateRect(h, null(), 0); } else { DeleteObject(wp as _); },
        WM_MOUSEMOVE => {
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
            let new = at();
            if OVER.replace(new) != new { InvalidateRect(h, null(), 0); }
        }
        WM_MOUSELEAVE => { OVER.set(None); InvalidateRect(h, null(), 0); }
        WM_LBUTTONDOWN => { InvalidateRect(h, null(), 0); }
        WM_LBUTTONUP => match at() {
            Some((i, on_x)) => press(i, on_x),
            None => { SWITCHING.store(false, Relaxed); alt_done(true); }
        },
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tiles_stand_in_the_middle_and_shrink_to_fit() {
        let t = tiles(2, 1000, 168, 176, 12, 12);
        assert_eq!((t.len(), t[0].right - t[0].left), (3, 176));
        assert_eq!(t[0].left, 1000 - t[2].right);
        let many = tiles(20, 1000, 168, 176, 12, 12);
        assert!(many[0].left >= 0 && many[20].right <= 1000 && many.windows(2).all(|p| p[0].right < p[1].left));
    }

    #[test]
    fn a_picture_fills_its_tile_without_being_squeezed() {
        assert_eq!(filling(200, 100, 50, 50), [50, 0, 100, 100]);
        assert_eq!(filling(100, 200, 50, 50), [0, 50, 100, 100]);
        assert_eq!(filling(160, 90, 16, 9), [0, 0, 160, 90]);
    }

    #[test]
    fn closing_another_desktop_leads_back() {
        assert_eq!(back_after(0, 2), 1); // lands on the old second, now 0; ours is now 1
        assert_eq!(back_after(1, 2), 1); // lands on 0
        assert_eq!(back_after(3, 1), -1); // lands on 2
        assert_eq!(back_after(2, 1), 0);
    }
}
