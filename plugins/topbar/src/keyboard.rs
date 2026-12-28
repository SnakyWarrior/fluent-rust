//! topbar: the keyboard on the screen, in place of Windows' two. It never takes the focus: its keys go to the window in front.
//! Shift, Ctrl, Alt and Win stay down until the next key; the letters are those of the language in use.

use super::*;
use crate::surface::Surface;

const REPEAT: usize = 1;
const LETTERS: usize = 2; // looks whether the language or Caps Lock changed
const E0: u16 = 0xE000;
const LANGUAGE: u16 = 0xFFFF; // no key of a keyboard: the next language
/// The keys that wait for another, by their scan codes.
const MODS: [u16; 6] = [0x2A, 0x36, 0x1D, 0x38, E0 | 0x38, E0 | 0x5B];
const ACROSS: i32 = 64; // quarters of a key in a row
const HIGH: i32 = 5; // rows

thread_local! {
    static WND: Cell<HWND> = const { Cell::new(null_mut()) };
    static HELD: Cell<u8> = const { Cell::new(0) }; // which of MODS are down
    static DOWN: Cell<Option<usize>> = const { Cell::new(None) }; // the key under the pressed pointer
    static OVER: Cell<Option<usize>> = const { Cell::new(None) };
    static SEEN: Cell<(isize, bool)> = const { Cell::new((0, false)) };
    static CANVAS: RefCell<Surface> = RefCell::default();
}

/// (scan code, width in quarters of a key), row by row; every row is `ACROSS` wide.
fn rows() -> [Vec<(u16, i32)>; HIGH as usize] {
    let run = |r: std::ops::RangeInclusive<u16>| r.map(|c| (c, 4));
    [
        [(0x01, 4), (0x29, 4)].into_iter().chain(run(0x02..=0x0D)).chain([(0x0E, 8)]).collect(),
        [(0x0F, 6)].into_iter().chain(run(0x10..=0x1B)).chain([(0x2B, 6), (E0 | 0x53, 4)]).collect(),
        [(0x3A, 7)].into_iter().chain(run(0x1E..=0x28)).chain([(0x1C, 13)]).collect(),
        [(0x2A, 5), (0x56, 4)].into_iter().chain(run(0x2C..=0x35)).chain([(0x36, 11), (E0 | 0x48, 4)]).collect(),
        vec![(0x1D, 5), (E0 | 0x5B, 5), (0x38, 5), (0x39, 28), (E0 | 0x38, 5), (LANGUAGE, 4), (E0 | 0x4B, 4), (E0 | 0x50, 4), (E0 | 0x4D, 4)],
    ]
}

fn strip() -> i32 { sc(32) }

/// Every key with its place in a window of `w` x `h`.
fn keys_in(w: i32, h: i32) -> Vec<(u16, RECT)> {
    let (edge, gap) = (sc(8), sc(2));
    let (wide_, high) = (w - 2 * edge, h - strip() - edge);
    rows().iter().enumerate().flat_map(|(row, keys)| {
        let (top, bottom) = (strip() + high * row as i32 / HIGH, strip() + high * (row as i32 + 1) / HIGH);
        let mut at = 0;
        keys.iter().map(|&(code, size)| {
            let r = RECT { left: edge + wide_ * at / ACROSS + gap, top: top + gap, right: edge + wide_ * (at + size) / ACROSS - gap, bottom: bottom - gap };
            at += size;
            (code, r)
        }).collect::<Vec<_>>()
    }).collect()
}

/// What stands on a key that writes nothing: a glyph, or a word.
fn sign(code: u16) -> Option<(&'static str, bool)> {
    Some(match code {
        0x01 => ("Esc", false), 0x0E => ("\u{E750}", true), 0x0F => ("Tab", false), 0x1C => ("\u{E751}", true),
        0x3A => ("Caps", false), 0x2A | 0x36 => ("\u{E752}", true), 0x1D => ("Ctrl", false), 0x38 => ("Alt", false),
        0x39 => ("", false), LANGUAGE => ("\u{E774}", true),
        c if c == E0 | 0x38 => ("Alt Gr", false), c if c == E0 | 0x5B => ("", false), c if c == E0 | 0x53 => ("Del", false),
        c if c == E0 | 0x48 => ("\u{E70E}", true), c if c == E0 | 0x50 => ("\u{E70D}", true), c if c == E0 | 0x4B => ("\u{E76B}", true), c if c == E0 | 0x4D => ("\u{E76C}", true),
        _ => return None,
    })
}

fn held(code: u16) -> bool { MODS.iter().position(|&m| m == code).is_some_and(|i| HELD.get() & 1 << i != 0) }

unsafe fn language() -> HKL { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), null_mut())) }

/// The letter a key writes now, in the language of the window in front.
unsafe fn letter(code: u16, hkl: HKL, caps: bool) -> String {
    let vk = MapVirtualKeyExW(code as u32, 3, hkl);
    let mut state = [0u8; 256];
    if held(0x2A) || held(0x36) { state[VK_SHIFT as usize] = 0x80; }
    if held(E0 | 0x38) { state[VK_CONTROL as usize] = 0x80; state[VK_MENU as usize] = 0x80; }
    if caps { state[VK_CAPITAL as usize] = 1; }
    let mut b = [0u16; 8];
    let n = ToUnicodeEx(vk, code as u32, state.as_ptr(), b.as_mut_ptr(), 8, 4, hkl); // 4: the dead key someone typed is left alone
    let n = n.unsigned_abs() as usize; // negative: a dead key, written as it stands
    String::from_utf16_lossy(&b[..n.min(8)]).chars().filter(|c| !c.is_control()).collect()
}

fn stroke(code: u16, up: bool) -> INPUT {
    let mut i: INPUT = unsafe { zeroed() };
    i.r#type = INPUT_KEYBOARD;
    let extended = if code & E0 == E0 { KEYEVENTF_EXTENDEDKEY } else { 0 };
    i.Anonymous.ki = KEYBDINPUT { wVk: 0, wScan: code & 0xFF, dwFlags: KEYEVENTF_SCANCODE | extended | if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: 0 };
    i
}

/// `code` with the held keys round it, which go up in the opposite order.
fn chord(code: u16, held: u8) -> Vec<(u16, bool)> {
    let mods: Vec<u16> = MODS.iter().enumerate().filter(|(i, _)| held & 1 << i != 0).map(|(_, &m)| m).collect();
    mods.iter().map(|&m| (m, false)).chain([(code, false), (code, true)]).chain(mods.iter().rev().map(|&m| (m, true))).collect()
}

unsafe fn press(code: u16) {
    if code == LANGUAGE { return next_lang(BAR.load(Relaxed) as HWND, false); }
    let send = |v: Vec<(u16, bool)>| { let v: Vec<INPUT> = v.into_iter().map(|(c, up)| stroke(c, up)).collect(); SendInput(v.len() as u32, v.as_ptr(), size_of::<INPUT>() as i32); };
    if let Some(i) = MODS.iter().position(|&m| m == code) {
        let was = HELD.replace(HELD.get() ^ 1 << i);
        // the second press of Win alone is the key itself: Start
        if code == E0 | 0x5B && was == 1 << i { send(chord(code, 0)); }
    } else {
        send(chord(code, HELD.take()));
    }
    InvalidateRect(WND.get(), null(), 0);
}

unsafe fn paint(c: &mut Surface, r: RECT) {
    let dc = c.dc;
    crate::material::ground(dc, r, pal().line, sc(16));
    SetBkMode(dc, TRANSPARENT as i32);
    let (big, small, glyph) = (c.font(ui_face(), sc(17), 400), c.font(ui_face(), sc(13), 400), c.font(winrust_common::style::icon_face(), sc(15), 400));
    let old = SelectObject(dc, glyph);
    text(dc, "\u{E8BB}", close_at(r.right), if OVER.get() == Some(usize::MAX) { pal().text } else { mix(pal().bg, pal().text, 0.7) }, DT_CENTER);
    let grip = (r.right / 2, strip() / 2);
    fill(dc, RECT { left: grip.0 - sc(24), top: grip.1 - sc(2), right: grip.0 + sc(24), bottom: grip.1 + sc(2) }, mix(pal().bg, pal().text, 0.35), sc(4));
    let (hkl, caps) = (language(), GetKeyState(VK_CAPITAL as i32) & 1 != 0);
    for (i, (code, k)) in keys_in(r.right, r.bottom).into_iter().enumerate() {
        let lit = held(code) || code == 0x3A && caps;
        let quiet = sign(code).is_some() && code != 0x39;
        let base = if lit { pal().accent } else { mix(pal().bg, pal().text, if quiet { 0.06 } else { 0.12 }) };
        let face = if DOWN.get() == Some(i) { mix(base, pal().bg, 0.35) } else if OVER.get() == Some(i) { mix(base, pal().text, 0.08) } else { base };
        fill(dc, k, face, sc(8));
        let ink = if lit { on_accent() } else { pal().text };
        if code == E0 | 0x5B { // Windows' sign, which the icon font does not have
            let (x, y, side) = ((k.left + k.right) / 2, (k.top + k.bottom) / 2, sc(7));
            for (l, t) in [(x - side, y - side), (x + 1, y - side), (x - side, y + 1), (x + 1, y + 1)] { fill(dc, RECT { left: l, top: t, right: l + side, bottom: t + side }, ink, 0); }
            continue;
        }
        match sign(code) {
            Some((s, true)) => { SelectObject(dc, glyph); text(dc, s, k, ink, DT_CENTER); }
            Some((s, _)) => { SelectObject(dc, small); text(dc, s, k, ink, DT_CENTER); }
            None => { SelectObject(dc, big); text(dc, &letter(code, hkl, caps), k, ink, DT_CENTER); }
        }
    }
    SelectObject(dc, old);
}

fn close_at(w: i32) -> RECT { RECT { left: w - sc(44), top: 0, right: w, bottom: strip() } }

/// Opens at the foot of the screen, over the bar, or closes.
pub(crate) unsafe fn toggle() {
    let mut h = WND.get();
    if !h.is_null() && IsWindowVisible(h) != 0 { return hide(h); }
    if h.is_null() || IsWindow(h) == 0 {
        h = crate::snap::popup("topbar_keyboard", proc, WS_EX_NOACTIVATE);
        if h.is_null() { return; }
        WND.set(h);
        SetWindowTextW(h, wide(t!("Экранная клавиатура", "On-screen keyboard", ar: "لوحة المفاتيح على الشاشة", ja: "スクリーン キーボード", pt: "Teclado virtual", zh: "屏幕键盘", es: "Teclado en pantalla", de: "Bildschirmtastatur", fr: "Clavier visuel", tr: "Ekran klavyesi", tw: "螢幕小鍵盤", ko: "화상 키보드", uk: "Екранна клавіатура", pl: "Klawiatura ekranowa")).as_ptr());
    }
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..zeroed() };
    if GetMonitorInfoW(MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY), &mut mi) == 0 { return; }
    let a = mi.rcWork;
    let (w, high) = (sc(960).min(a.right - a.left - sc(24)), sc(320).min((a.bottom - a.top) / 2));
    HELD.set(0);
    crate::material::round(h, w, high, sc(16));
    SetWindowPos(h, HWND_TOPMOST, (a.left + a.right - w) / 2, a.bottom - high - sc(12), w, high, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    SetTimer(h, LETTERS, 300, None);
    InvalidateRect(h, null(), 0);
}

unsafe fn hide(h: HWND) {
    KillTimer(h, LETTERS);
    KillTimer(h, REPEAT);
    HELD.set(0);
    DOWN.set(None);
    OVER.set(None);
    ShowWindow(h, SW_HIDE);
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let size = || { let mut r: RECT = zeroed(); GetClientRect(h, &mut r); r };
    let at = || {
        let (x, y, r) = ((lp & 0xFFFF) as i16 as i32, (lp >> 16) as i16 as i32, size());
        let inside = |r: &RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
        if inside(&close_at(r.right)) { return Some(usize::MAX); }
        keys_in(r.right, r.bottom).iter().position(|(_, k)| inside(k))
    };
    let code = |i: usize| { let r = size(); keys_in(r.right, r.bottom).get(i).map(|k| k.0) };
    match m {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let (wdc, r) = (BeginPaint(h, &mut ps), size());
            CANVAS.with_borrow_mut(|c| if c.resize(wdc, r.right, r.bottom, false) {
                paint(c, r);
                crate::material::show(h, wdc, c.dc, r);
            });
            EndPaint(h, &ps);
        }
        WM_ERASEBKGND => return 1,
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        0x02CC => return 1, // WM_TABLET_QUERYSYSTEMGESTURESTATUS: a finger that stays down repeats the key, it is no right click
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => match at() {
            Some(usize::MAX) => {}
            Some(i) => if let Some(c) = code(i) {
                DOWN.set(Some(i));
                SetCapture(h);
                press(c);
                if c != LANGUAGE && c != 0x3A && !MODS.contains(&c) { SetTimer(h, REPEAT, 450, None); }
                InvalidateRect(h, null(), 0);
            },
            // beside the keys: the window goes with the pointer
            None => { ReleaseCapture(); SendMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0); }
        },
        WM_TIMER if wp == REPEAT => if let Some(c) = DOWN.get().and_then(code) { press(c); SetTimer(h, REPEAT, 40, None); } else { KillTimer(h, REPEAT); },
        WM_TIMER if wp == LETTERS => {
            let now = (language() as isize, GetKeyState(VK_CAPITAL as i32) & 1 != 0);
            if SEEN.replace(now) != now { InvalidateRect(h, null(), 0); }
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            if DOWN.get().is_none() && at() == Some(usize::MAX) { hide(h); }
        }
        WM_CAPTURECHANGED => { KillTimer(h, REPEAT); DOWN.set(None); InvalidateRect(h, null(), 0); }
        WM_MOUSEMOVE => {
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
            let new = at();
            if OVER.replace(new) != new { InvalidateRect(h, null(), 0); }
        }
        WM_MOUSELEAVE => { OVER.set(None); InvalidateRect(h, null(), 0); }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_is_as_wide_and_no_key_covers_another() {
        assert!(rows().iter().all(|r| r.iter().map(|k| k.1).sum::<i32>() == ACROSS));
        let k = keys_in(960, 320);
        assert!(k.windows(2).all(|p| p[0].1.right <= p[1].1.left || p[0].1.bottom <= p[1].1.top));
        assert_eq!(k.iter().map(|k| k.0).collect::<std::collections::HashSet<_>>().len(), k.len());
    }

    #[test]
    fn held_keys_go_down_before_and_up_after() {
        assert_eq!(chord(0x2E, 1 | 4), [(0x2A, false), (0x1D, false), (0x2E, false), (0x2E, true), (0x1D, true), (0x2A, true)]);
        assert_eq!(chord(0x1E, 0), [(0x1E, false), (0x1E, true)]);
    }
}
