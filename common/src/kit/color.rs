//! WinUI's ColorPicker: the field of hues and how strong they are, the slider of brightness under it, and the colour as #RRGGBB.
use super::{dip, form::{self, Event, Field, Form, What}, ground, scale, wide};
use crate::{style::{mix, pal, winui}, t};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

pub(super) const CLASS: &str = "FluentSpectrum";
/// How high the control stands: the field, a gap, the slider.
pub(super) const HIGH: i32 = 200 + GAP + BAR;
const GAP: i32 = 14;
const BAR: i32 = 20;
const EN_CHANGE: usize = 0x300;

/// Hue 0..360, strength and brightness 0..1.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Hsv { h: f32, s: f32, v: f32 }

impl Hsv {
    /// A grey has no hue and black no strength either: those of `was` stay.
    fn of(c: u32, was: Hsv) -> Self {
        let [r, g, b] = [c, c >> 8, c >> 16].map(|x| (x & 255) as f32 / 255.0);
        let (top, low) = (r.max(g).max(b), r.min(g).min(b));
        let d = top - low;
        let h = if d == 0.0 { was.h } else if top == r { 60.0 * ((g - b) / d).rem_euclid(6.0) } else if top == g { 60.0 * ((b - r) / d + 2.0) } else { 60.0 * ((r - g) / d + 4.0) };
        Self { h, s: if top == 0.0 { was.s } else { d / top }, v: top }
    }

    fn color(self) -> u32 {
        let f = |n: f32| {
            let k = (n + self.h / 60.0).rem_euclid(6.0);
            ((self.v - self.v * self.s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u32
        };
        f(5.0) | f(3.0) << 8 | f(1.0) << 16
    }
}

pub fn hex(c: u32) -> String { format!("#{:02X}{:02X}{:02X}", c & 255, c >> 8 & 255, c >> 16 & 255) }

/// "#RRGGBB", "RRGGBB" or "#RGB".
pub fn from_hex(s: &str) -> Option<u32> {
    let s = s.trim().trim_start_matches('#');
    if !s.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
    let v = u32::from_str_radix(s, 16).ok()?;
    match s.len() {
        6 => Some(v >> 16 | v & 0xFF00 | (v & 255) << 16),
        3 => { let d = |by: u32| (v >> by & 15) * 17; Some(d(8) | d(4) << 8 | d(0) << 16) }
        _ => None,
    }
}

#[derive(Default)]
struct State { now: Hsv, /** The slider is held, not the field. */ bar: bool, field: Vec<u32>, size: (i32, i32) }

/// Smooth corners: `c` where the shape is, `under` outside of it.
fn cut(c: u32, under: u32, (x, y): (i32, i32), (w, h): (i32, i32), r: f32) -> u32 {
    let (dx, dy) = (r - (x.min(w - 1 - x) as f32 + 0.5), r - (y.min(h - 1 - y) as f32 + 0.5));
    if dx <= 0.0 || dy <= 0.0 { c } else { mix(under, c, (r + 0.5 - dx.hypot(dy)).clamp(0.0, 1.0)) }
}
fn bgr(c: u32) -> u32 { (c & 255) << 16 | c & 0xFF00 | c >> 16 & 255 }

fn blit(dc: HDC, x: i32, y: i32, (w, h): (i32, i32), px: &[u32]) {
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        SetDIBitsToDevice(dc, x, y, w as u32, h as u32, 0, 0, 0, h as u32, px.as_ptr().cast(), &info, DIB_RGB_COLORS);
    }
}

fn thumb(dc: HDC, x: i32, y: i32, k: f32, inside: u32) {
    let ring = |r: i32, c: u32| unsafe { winui::round(dc, RECT { left: x - r, top: y - r, right: x + r, bottom: y + r }, c, 2 * r) };
    let edge = winui::on_color(inside);
    ring(dip(k, 9), edge);
    ring(dip(k, 7), edge ^ 0xFF_FFFF);
    ring(dip(k, 6), inside);
}

impl State {
    fn paint(&mut self, dc: HDC, r: RECT, k: f32, bg: u32, focus: bool) {
        super::fill(dc, r, bg);
        let (w, bar) = (r.right, dip(k, BAR));
        let h = r.bottom - bar - dip(k, GAP);
        if w < 2 || h < 2 { return; }
        if self.size != (w, h) {
            self.size = (w, h);
            let round = dip(k, 4) as f32;
            self.field = (0..w * h).map(|i| {
                let (x, y) = (i % w, i / w);
                let c = Hsv { h: 360.0 * x as f32 / w as f32, s: 1.0 - y as f32 / (h - 1) as f32, v: 1.0 }.color();
                bgr(cut(c, bg, (x, y), (w, h), round))
            }).collect();
        }
        blit(dc, 0, 0, (w, h), &self.field);
        let full = Hsv { v: 1.0, ..self.now }.color();
        let (tall, top) = (dip(k, 12), h + dip(k, GAP) + dip(k, 4));
        let track: Vec<u32> = (0..w * tall).map(|i| {
            let (x, y) = (i % w, i / w);
            bgr(cut(mix(0, full, x as f32 / (w - 1) as f32), bg, (x, y), (w, tall), tall as f32 / 2.0))
        }).collect();
        blit(dc, 0, top, (w, tall), &track);
        let at = |v: f32, n: i32| { let r = dip(k, 10); ((v * n as f32) as i32).clamp(r, (n - r).max(r)) };
        thumb(dc, at(self.now.h / 360.0, w), at(1.0 - self.now.s, h), k, full);
        thumb(dc, at(self.now.v, w), top + tall / 2, k, self.now.color());
        if focus {
            let b = unsafe { CreateSolidBrush(pal().accent) };
            unsafe { FrameRect(dc, &r, b); DeleteObject(b) };
        }
    }

    /// The pointer at (`x`, `y`) of a control `r` large.
    fn point(&mut self, x: i32, y: i32, r: RECT, k: f32) {
        let h = r.bottom - dip(k, BAR) - dip(k, GAP);
        let of = |v: i32, n: i32| (v as f32 / (n - 1).max(1) as f32).clamp(0.0, 1.0);
        if self.bar { self.now.v = of(x, r.right); } else { (self.now.h, self.now.s) = (of(x, r.right) * 359.9, 1.0 - of(y, h)); }
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let s = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut State;
        if msg == WM_NCCREATE { SetWindowLongPtrW(h, GWLP_USERDATA, Box::into_raw(Box::<State>::default()) as isize); }
        if s.is_null() { return DefWindowProcW(h, msg, wp, lp); }
        let k = scale(h);
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        // what the user did: the text of the window follows, and the form hears of it
        let moved = |s: *mut State| {
            let text = wide(&hex((*s).now.color()));
            DefWindowProcW(h, WM_SETTEXT, 0, text.as_ptr() as isize);
            InvalidateRect(h, null(), 0);
            SendMessageW(GetParent(h), WM_COMMAND, GetDlgCtrlID(h) as usize | EN_CHANGE << 16, h as isize);
        };
        let (x, y) = ((lp & 0xFFFF) as i16 as i32, (lp >> 16 & 0xFFFF) as i16 as i32);
        match msg {
            WM_NCDESTROY => {
                SetWindowLongPtrW(h, GWLP_USERDATA, 0);
                drop(Box::from_raw(s));
            }
            WM_SETTEXT => {
                if let Some(c) = (lp != 0).then(|| from_hex(&read(lp as *const u16))).flatten() { (*s).now = Hsv::of(c, (*s).now); }
                InvalidateRect(h, null(), 0);
            }
            WM_ERASEBKGND => return 1,
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(h, &mut ps);
                let (bg, focus) = (ground(h, dc), GetFocus() == h && SendMessageW(h, WM_QUERYUISTATE, 0, 0) & UISF_HIDEFOCUS as isize == 0);
                super::buffered(dc, r, |dc| (*s).paint(dc, r, k, bg, focus));
                EndPaint(h, &ps);
                return 0;
            }
            WM_SETFOCUS | WM_KILLFOCUS => { InvalidateRect(h, null(), 0); }
            WM_GETDLGCODE => return DLGC_WANTARROWS as isize,
            WM_LBUTTONDOWN => {
                SetFocus(h);
                SetCapture(h);
                (*s).bar = y >= r.bottom - dip(k, BAR) - dip(k, GAP) / 2;
                (*s).point(x, y, r, k);
                moved(s);
                return 0;
            }
            WM_MOUSEMOVE if GetCapture() == h => {
                (*s).point(x, y, r, k);
                moved(s);
                return 0;
            }
            WM_LBUTTONUP => { ReleaseCapture(); return 0; }
            WM_KEYDOWN => {
                let now = &mut (*s).now;
                match wp as u16 {
                    VK_LEFT => now.h = (now.h - 2.0).max(0.0),
                    VK_RIGHT => now.h = (now.h + 2.0).min(359.9),
                    VK_UP => now.s = (now.s + 0.02).min(1.0),
                    VK_DOWN => now.s = (now.s - 0.02).max(0.0),
                    VK_NEXT => now.v = (now.v - 0.04).max(0.0),
                    VK_PRIOR => now.v = (now.v + 0.04).min(1.0),
                    _ => return DefWindowProcW(h, msg, wp, lp),
                }
                moved(s);
                return 0;
            }
            _ => {}
        }
        DefWindowProcW(h, msg, wp, lp)
    }
}

unsafe fn read(p: *const u16) -> String { unsafe { String::from_utf16_lossy(std::slice::from_raw_parts(p, (0..32).position(|i| *p.add(i) == 0).unwrap_or(32))) } }

pub(super) fn register() {
    let class = wide(CLASS);
    unsafe {
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: GetModuleHandleW(null()), lpszClassName: class.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_CROSS), ..std::mem::zeroed() };
        RegisterClassW(&wc);
    }
}

/// Asks for a colour (0x00BBGGRR), starting at `now`. None when cancelled.
pub fn pick(owner: HWND, now: u32) -> Option<u32> {
    let mut last = hex(now & 0xFF_FFFF);
    let field = |label: &str, what| Field { label: label.into(), text: hex(now & 0xFF_FFFF), what, ..Field::default() };
    let form = Form {
        title: t!("Выбор цвета", "Choose a color", ar: "اختيار لون", ja: "色の選択", pt: "Escolher uma cor", zh: "选择颜色", es: "Elegir un color", de: "Farbe auswählen", fr: "Choisir une couleur", tr: "Renk seçin", tw: "選擇色彩", ko: "색 선택", uk: "Вибір кольору", pl: "Wybierz kolor").into(),
        wide: 400,
        fields: vec![field("", What::Color), field("HEX", What::Line)],
        ..Form::default()
    };
    form::run(owner, form, &mut |f, e| {
        let v = f.values();
        match e {
            Event::Changed if from_hex(&v[0]) != from_hex(&last) => { last = v[0].clone(); f.set(1, &v[0]); f.ready(true); }
            Event::Changed => {
                let c = from_hex(&v[1]);
                f.ready(c.is_some());
                if let Some(c) = c.filter(|&c| Some(c) != from_hex(&last)) { last = hex(c); f.set(0, &last); }
            }
            Event::Ok => return true,
            _ => {}
        }
        false
    }).then(|| from_hex(&last)).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_survive_the_way_there_and_back() {
        for c in [0, 0xFF_FFFF, 0x0000FF, 0x00FF00, 0xFF0000, 0xD47800, 0x123456, 0x808080] {
            assert_eq!(Hsv::of(c, Hsv::default()).color(), c, "{c:06X}");
            assert_eq!(from_hex(&hex(c)), Some(c));
        }
        assert_eq!((from_hex("#F00"), from_hex("0078D4"), from_hex("#12345"), from_hex("+12345")), (Some(0xFF), Some(0xD47800), None, None));
        let red = Hsv { h: 200.0, s: 0.5, v: 0.5 };
        assert_eq!(Hsv::of(0, red), Hsv { v: 0.0, ..red }); // black keeps the hue the user was at
    }
}
