//! WinUI's ColorPicker: the field of hues and how strong they are with the colour beside it, the slider of brightness under them,
//! and under "More" the colour as #RRGGBB and as red, green and blue or hue, saturation and value.
use super::{dip, form::{self, Event, Field, Form, Open, What}, ground, scale, wide};
use crate::{style::{mix, pal, winui}, t};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

pub(super) const CLASS: &str = "FluentSpectrum";
/// How high the control stands: the field, a gap, the slider.
pub(super) const HIGH: i32 = SIDE + GAP + BAR;
const SIDE: i32 = 256;
const SHOWN: i32 = 44; // the colour as it is, `NEXT` after the field
const NEXT: i32 = 12;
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
    ring(dip(k, 8), winui::on_color(inside));
    ring(dip(k, 6), inside);
}

fn field_width(r: RECT, k: f32) -> i32 { r.right - dip(k, SHOWN + NEXT) }

impl State {
    fn paint(&mut self, dc: HDC, r: RECT, k: f32, bg: u32, focus: bool) {
        super::fill(dc, r, bg);
        let solid = |r, d| crate::style::keep_solid(dc, r, d); // the colours stay what they are, not the ground's own see-through
        let (w, bar) = (field_width(r, k), dip(k, BAR));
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
        solid(RECT { left: 0, top: 0, right: w, bottom: h }, dip(k, 8));
        let full = Hsv { v: 1.0, ..self.now }.color();
        let (tall, top) = (dip(k, 12), h + dip(k, GAP) + dip(k, 4));
        let now = RECT { left: w + dip(k, NEXT), top: 0, right: r.right, bottom: h };
        unsafe { winui::framed(dc, now, self.now.color(), mix(bg, pal().text, 0.1), dip(k, 8)) };
        let long = r.right;
        let track: Vec<u32> = (0..long * tall).map(|i| {
            let (x, y) = (i % long, i / long);
            bgr(cut(mix(0, full, x as f32 / (long - 1) as f32), bg, (x, y), (long, tall), tall as f32 / 2.0))
        }).collect();
        blit(dc, 0, top, (long, tall), &track);
        solid(now, dip(k, 8));
        solid(RECT { left: 0, top, right: long, bottom: top + tall }, tall);
        let at = |v: f32, n: i32| { let r = dip(k, 10); ((v * n as f32) as i32).clamp(r, (n - r).max(r)) };
        thumb(dc, at(self.now.h / 360.0, w), at(1.0 - self.now.s, h), k, full);
        let (x, y, r9) = (at(self.now.v, long), top + tall / 2, dip(k, 9));
        unsafe { winui::framed(dc, RECT { left: x - r9, top: y - r9, right: x + r9, bottom: y + r9 }, pal().text, mix(bg, pal().text, 0.6), 2 * r9) };
        if focus {
            let b = unsafe { CreateSolidBrush(pal().accent) };
            unsafe { FrameRect(dc, &r, b); DeleteObject(b) };
        }
    }

    /// The pointer at (`x`, `y`) of a control `r` large.
    fn point(&mut self, x: i32, y: i32, r: RECT, k: f32) {
        let h = r.bottom - dip(k, BAR) - dip(k, GAP);
        let of = |v: i32, n: i32| (v as f32 / (n - 1).max(1) as f32).clamp(0.0, 1.0);
        if self.bar { self.now.v = of(x, r.right); } else { (self.now.h, self.now.s) = (of(x, field_width(r, k)) * 359.9, 1.0 - of(y, h)); }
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

const HEX: usize = 3;
const PARTS: usize = 4;

/// What the window shows of a colour: each field as it was written last, so that a change tells which one the user made.
struct Shown { now: Hsv, was: Vec<String>, more: bool }

/// The three numbers of a colour, as red, green and blue or as degrees, percent and percent.
fn parts(c: Hsv, hsv: bool) -> [String; 3] {
    let rgb = c.color();
    if hsv { [c.h.min(359.0), c.s * 100.0, c.v * 100.0].map(|v| format!("{v:.0}")) } else { [rgb & 255, rgb >> 8 & 255, rgb >> 16 & 255].map(|v| v.to_string()) }
}

/// The colour three numbers make; None while one of them is none.
fn of_parts(p: &[String], hsv: bool, was: Hsv) -> Option<Hsv> {
    let n = |i: usize, top: u32| p[i].trim().parse::<u32>().ok().filter(|&v| v <= top);
    if hsv { return Some(Hsv { h: n(0, 359)? as f32, s: n(1, 100)? as f32 / 100.0, v: n(2, 100)? as f32 / 100.0 }); }
    Some(Hsv::of(n(0, 255)? | n(1, 255)? << 8 | n(2, 255)? << 16, was))
}

impl Shown {
    /// Something changed: the rest follows it.
    fn follow(&mut self, f: &Open) {
        let v = f.values();
        let Some(i) = (0..v.len()).find(|&i| v[i] != self.was[i]) else { return };
        let hsv = v[2] == "1";
        let new = match i {
            0 | HEX => from_hex(&v[i]).map(|c| Hsv::of(c, self.now)),
            2 => Some(self.now),
            _ => of_parts(&v[PARTS..], hsv, self.now),
        };
        self.was = v;
        f.ready(new.is_some());
        let Some(c) = new else { return };
        self.now = c;
        if i == 2 { self.show(f); }
        let text = hex(c.color());
        for (at, t) in [(0, text.clone()), (HEX, text)].into_iter().chain((PARTS..).zip(parts(c, hsv))) {
            // not the one being typed in, nor its row
            if at == i || i >= PARTS && at >= PARTS || self.was[at] == t { continue; }
            self.was[at] = t;
            f.set(at, &self.was[at]);
        }
    }

    fn show(&self, f: &Open) {
        let names = if self.was[2] == "1" {
            [t!("Оттенок", "Hue", tw: "色調"), t!("Насыщенность", "Saturation", tw: "飽和度"), t!("Яркость", "Value", tw: "亮度")]
        } else { [t!("Красный", "Red", tw: "紅色"), t!("Зелёный", "Green", tw: "綠色"), t!("Синий", "Blue", tw: "藍色")] };
        let on = |t| self.more.then_some(t);
        f.relabel(&[Some(""), Some(""), on(""), on(""), on(names[0]), on(names[1]), on(names[2])]);
        f.set(1, &more(self.more));
        f.fit();
    }
}

fn more(open: bool) -> String { if open { format!("\u{E70E}\t{}", t!("Меньше", "Less", tw: "較少")) } else { format!("\u{E70D}\t{}", t!("Ещё", "More", tw: "更多")) } }

/// Asks for a colour (0x00BBGGRR), starting at `now`. None when cancelled.
pub fn pick(owner: HWND, now: u32) -> Option<u32> {
    let at = Hsv::of(now & 0xFF_FFFF, Hsv::default());
    let text = hex(at.color());
    let field = |text: String, what, short| Field { text, what, short, ..Field::default() };
    let mut fields = vec![
        field(text.clone(), What::Color, 0),
        Field { label: more(false), ..field(String::new(), What::Press, 100) },
        field(String::new(), What::Pick(vec!["RGB".into(), "HSV".into()], 0), 120),
        Field { beside: true, ..field(text.clone(), What::Line, 132) },
    ];
    fields.extend(parts(at, false).map(|t| field(t, What::Line, 120)));
    let form = Form {
        title: t!("Выбор цвета", "Choose a color", ar: "اختيار لون", ja: "色の選択", pt: "Escolher uma cor", zh: "选择颜色", es: "Elegir un color", de: "Farbe auswählen", fr: "Choisir une couleur", tr: "Renk seçin", tw: "選擇色彩", ko: "색 선택", uk: "Вибір кольору", pl: "Wybierz kolor").into(),
        wide: SIDE + NEXT + SHOWN + 2 * super::sheet::PAD,
        ok: t!("Готово", "Done", tw: "完成").into(),
        fields,
        ..Form::default()
    };
    let mut shown = Shown { now: at, was: vec![], more: false };
    form::run(owner, form, &mut |f, e| {
        match e {
            Event::Shown => { f.set(0, &text); shown.was = f.values(); shown.show(f); shown.was[1] = f.values()[1].clone(); }
            Event::Pressed => { shown.more = !shown.more; shown.show(f); shown.was[1] = f.values()[1].clone(); }
            Event::Changed => shown.follow(f),
            Event::Ok => return true,
            _ => {}
        }
        false
    }).then(|| shown.now.color())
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

    #[test]
    fn the_numbers_make_the_colour_they_were_taken_from() {
        let c = Hsv::of(0xD47800, Hsv::default());
        assert_eq!(parts(c, false), ["0", "120", "212"]);
        assert_eq!(of_parts(&parts(c, false), false, c).unwrap().color(), 0xD47800);
        assert_eq!(parts(Hsv { h: 359.8, s: 1.0, v: 0.5 }, true), ["359", "100", "50"]);
        assert_eq!(of_parts(&["120", "100", "100"].map(String::from), true, c).unwrap().color(), 0x00FF00);
        assert!(of_parts(&["256", "0", "0"].map(String::from), false, c).is_none() && of_parts(&["", "0", "0"].map(String::from), true, c).is_none());
    }

    #[test]
    fn nothing_behind_the_window_shows_through_its_colours() {
        let (wide, high) = (312, HIGH);
        let surface = || unsafe {
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: wide, biHeight: -high, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
            let (dc, mut bits) = (CreateCompatibleDC(null_mut()), null_mut());
            let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            (dc, SelectObject(dc, bmp), bits.cast::<u32>())
        };
        for ground in [0, 0x202020, 0xF3F3F3] {
            for now in [0, 0xD47800, ground] {
                let ((from, was, _), (to, had, px)) = (surface(), surface());
                let r = RECT { left: 0, top: 0, right: wide, bottom: high };
                State { now: Hsv::of(now, Hsv::default()), ..State::default() }.paint(from, r, 1.0, ground, false);
                assert!(unsafe { crate::style::blit_clear(to, from, r, ground, 0) });
                unsafe { GdiFlush() };
                let alpha = |x: i32, y: i32| unsafe { *px.add((y * wide + x) as usize) } >> 24;
                let solid = |x: std::ops::Range<i32>, y: std::ops::Range<i32>| y.flat_map(|y| x.clone().map(move |x| (x, y))).all(|(x, y)| alpha(x, y) == 255);
                assert!(solid(4..252, 4..252), "the field");
                assert!(solid(272..308, 4..252), "the colour");
                assert!(solid(12..300, 276..284), "the slider");
                assert_eq!(alpha(262, 100), 0, "the window's ground");
                for (dc, old) in [(from, was), (to, had)] { unsafe { DeleteObject(SelectObject(dc, old)); DeleteDC(dc) }; }
            }
        }
    }
}
