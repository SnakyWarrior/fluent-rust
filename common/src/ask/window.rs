//! The dialog's window: no title bar, the text on a lighter layer, the buttons on the strip under it.
use super::{Ask, Icon, OnClick, OnTick, Page, Tick};
use crate::{kit::{self, Fonts, Kind, dip, wide}, msg, place, style::{mix, pal, rgb, winui}};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{Diagnostics::Debug::MessageBeep, LibraryLoader::GetModuleHandleW},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

const PAD: i32 = 24;
const CHECK: i32 = 0x7F01;
const TIMER: usize = 1;
const WM_DPICHANGED: u32 = 0x02E0;

struct Box_<'a> {
    page: Page,
    fonts: Fonts,
    s: f32,
    strip: i32, // where the strip of buttons starts
    icon: RECT,
    bar: RECT,
    ticked: bool,
    answer: Option<i32>,
    tick: Option<OnTick<'a>>,
    click: Option<OnClick<'a>>,
}

/// Glyph and colour of an icon, as in WinUI's InfoBar.
fn glyph(icon: Icon) -> (&'static str, u32) {
    let light = crate::style::style().light();
    match icon {
        Icon::Warning => ("\u{E7BA}", if light { rgb(157, 93, 0) } else { rgb(252, 225, 0) }),
        Icon::Error => ("\u{EA39}", if light { rgb(196, 43, 28) } else { rgb(255, 153, 164) }),
        Icon::Question => ("\u{E9CE}", pal().accent),
        _ => ("\u{E946}", pal().accent),
    }
}

/// The width of the dialog in DIPs, from that of its widest line and of its buttons.
fn width(text: i32, buttons: i32, broad: bool) -> i32 { (text.max(buttons) + 2 * PAD).clamp(320, if broad { 640 } else { 548 }) }

impl Box_<'_> {
    /// Makes the controls for the page and gives the window its size, its middle where it was. False: taller than the screen.
    fn build(&mut self, h: HWND) -> bool {
        unsafe {
            loop {
                let c = GetWindow(h, GW_CHILD);
                if c.is_null() { break; }
                DestroyWindow(c);
            }
        }
        let s = self.s;
        let p = |v: i32| dip(s, v);
        let (f, page) = (&self.fonts, &self.page);
        let lead = if page.icon == Icon::None { 0 } else { 32 };
        let one = |font, t: &str| (kit::measure(font, t, 100_000).0 as f32 / s).ceil() as i32;
        let widest = one(f.body, &page.text).max(one(f.title, &page.heading) + lead).max(page.links.iter().map(|l| one(f.body, &l.1) + 72).max().unwrap_or(0));
        let count = page.buttons.len().max(1) as i32;
        let each = page.buttons.iter().map(|b| one(f.body, &b.1) + 32).max().unwrap_or(0).max(96);
        let w = width(widest, each * count + 8 * (count - 1), page.broad);
        let inner = p(w - 2 * PAD);
        let mut y = p(PAD);
        if !page.heading.is_empty() {
            let (_, high) = kit::measure(f.title, &page.heading, inner - p(lead));
            self.icon = RECT { left: p(PAD), top: y, right: p(PAD + 24), bottom: y + p(28).min(high) };
            kit::place(kit::label(h, &page.heading, f.title), p(PAD + lead), y, inner - p(lead), high);
            y += high + p(12);
        }
        if !page.text.is_empty() {
            let (_, high) = kit::measure(f.body, &page.text, inner);
            kit::place(kit::label(h, &page.text, f.body), p(PAD), y, inner, high);
            y += high + p(12);
        }
        if page.progress.is_some() {
            y += p(4);
            self.bar = RECT { left: p(PAD), top: y, right: p(PAD) + inner, bottom: y + p(3) };
            y += p(15);
        }
        for (id, text) in &page.links {
            kit::place_button(kit::button(h, Kind::Link, text, *id, f.body), s, p(PAD), y, inner, p(44));
            y += p(52);
        }
        if let Some(text) = &page.check {
            let c = kit::button(h, Kind::Check, text, CHECK, f.body);
            kit::set_checked(c, self.ticked);
            kit::place_button(c, s, p(PAD), y, inner, p(32));
            y += p(36);
        }
        y = (y + p(PAD - 12)).max(p(184 - 2 * PAD - 32)); // WinUI: at least 184 high
        self.strip = y;
        // equal buttons across the strip; a single one takes its right half
        let cols = count.max(2);
        let (gap, cell) = (p(8), (inner - p(8) * (cols - 1)) / cols);
        for (i, (id, text)) in page.buttons.iter().enumerate() {
            let kind = if *id == page.default { Kind::Accent } else { Kind::Plain };
            let at = i as i32 + cols - count;
            kit::place_button(kit::button(h, kind, text, *id, f.body), s, p(PAD) + at * (cell + gap), y + p(PAD), cell, p(32));
        }
        let foot = if page.buttons.is_empty() { 0 } else { p(2 * PAD + 32) };
        let (cx, cy) = (p(w), y + foot);
        unsafe {
            let mut r = RECT::default();
            GetWindowRect(h, &mut r);
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi);
            let work = mi.rcWork;
            if cy > work.bottom - work.top { return false; }
            let x = ((r.left + r.right - cx) / 2).clamp(work.left, (work.right - cx).max(work.left));
            let y = ((r.top + r.bottom - cy) / 2).clamp(work.top, work.bottom - cy);
            SetWindowPos(h, null_mut(), x, y, cx, cy, SWP_NOZORDER | SWP_NOACTIVATE);
            InvalidateRect(h, null(), 0);
            let first = GetDlgItem(h, self.page.default);
            SetFocus(if first.is_null() { GetNextDlgTabItem(h, null_mut(), 0) } else { first });
        }
        true
    }

    fn paint(&self, dc: HDC, r: RECT) {
        let (bg, card) = kit::grounds();
        kit::fill(dc, RECT { bottom: self.strip, ..r }, card);
        kit::fill(dc, RECT { top: self.strip, ..r }, bg);
        if self.strip < r.bottom { kit::fill(dc, RECT { top: self.strip, bottom: self.strip + 1, ..r }, kit::divider()); }
        if self.page.icon != Icon::None && !self.page.heading.is_empty() {
            let (g, c) = glyph(self.page.icon);
            kit::line(dc, self.fonts.icon, g, self.icon, c, DT_LEFT);
        }
        if let Some(at) = self.page.progress {
            let b = self.bar;
            kit::fill(dc, RECT { top: b.top + dip(self.s, 1), bottom: b.top + dip(self.s, 1) + 1, ..b }, mix(card, pal().text, 0.45));
            let to = b.left + (b.right - b.left) * at.min(100) as i32 / 100;
            unsafe { winui::round(dc, RECT { right: to, ..b }, pal().accent, b.bottom - b.top) };
        }
    }

    fn pick(&mut self, h: HWND, id: i32) {
        if self.click.as_mut().is_some_and(|c| c(h, id)) { return; }
        self.answer = Some(id);
    }
}

unsafe extern "system" fn proc(h: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let b = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Box_;
        if b.is_null() { return if message == WM_NCCALCSIZE { 0 } else { DefWindowProcW(h, message, wp, lp) }; }
        match message {
            WM_NCCALCSIZE => return 0,
            WM_NCACTIVATE => return DefWindowProcW(h, message, wp, -1), // no title bar to repaint
            WM_NCHITTEST => return HTCAPTION as LRESULT,                // it moves by any bare place
            WM_NCLBUTTONDBLCLK | WM_NCRBUTTONUP | WM_ERASEBKGND => return 1,
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(h, &mut ps);
                let mut r = RECT::default();
                GetClientRect(h, &mut r);
                kit::buffered(dc, r, |dc| (*b).paint(dc, r));
                EndPaint(h, &ps);
                return 0;
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
                let mut r = RECT::default();
                GetWindowRect(lp as HWND, &mut r);
                let mut at = POINT { x: r.left, y: r.bottom };
                ScreenToClient(h, &mut at);
                let (bg, card) = kit::grounds();
                return kit::ctl_color(wp as HDC, pal().text, if at.y > (*b).strip { bg } else { card });
            }
            WM_COMMAND => {
                let id = (wp & 0xFFFF) as i32;
                if id == CHECK {
                    (*b).ticked = kit::checked(lp as HWND);
                } else if lp != 0 && wp >> 16 == BN_CLICKED as usize {
                    (*b).pick(h, id);
                } else if lp == 0 && id == IDCANCEL {
                    if let Some(id) = (*b).page.cancel { (*b).pick(h, id); } // Esc
                }
                return 0;
            }
            WM_CLOSE => {
                if let Some(id) = (*b).page.cancel { (*b).pick(h, id); }
                return 0;
            }
            WM_TIMER if wp == TIMER => {
                match (*b).tick.as_mut().map(|t| t()) {
                    Some(Tick::Progress(at)) => {
                        (*b).page.progress = Some(at);
                        InvalidateRect(h, &(*b).bar, 0);
                    }
                    Some(Tick::Page(page)) => {
                        (*b).page = page;
                        (*b).build(h);
                    }
                    _ => {}
                }
                return 0;
            }
            WM_DPICHANGED => {
                (*b).s = (wp & 0xFFFF) as f32 / 96.0;
                (*b).fonts = Fonts::new((*b).s);
                (*b).build(h);
                return 0;
            }
            _ => {}
        }
        DefWindowProcW(h, message, wp, lp)
    }
}

/// Where the dialog opens: the middle of its owner, or of the screen the user is at.
fn start(owner: HWND) -> POINT {
    let mut r = RECT::default();
    unsafe {
        if !owner.is_null() && IsWindowVisible(owner) != 0 && IsIconic(owner) == 0 && GetWindowRect(owner, &mut r) != 0 && r.bottom - r.top > 200 {
            return POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 };
        }
    }
    let p = place::centered(100, 100);
    POINT { x: p.x + 50, y: p.y + 50 }
}

pub(super) fn run(ask: Ask) -> Option<(i32, bool)> {
    let class = wide("WinRustDialog");
    let owner = ask.owner.0;
    unsafe {
        let wc = WNDCLASSW { style: CS_DROPSHADOW, lpfnWndProc: Some(proc), hInstance: GetModuleHandleW(null()), lpszClassName: class.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_ARROW), ..std::mem::zeroed() };
        RegisterClassW(&wc);
        let at = start(owner);
        let ex = WS_EX_DLGMODALFRAME | WS_EX_CONTROLPARENT | if ask.topmost { WS_EX_TOPMOST } else { 0 };
        let h = CreateWindowExW(ex, class.as_ptr(), wide(&ask.title).as_ptr(), WS_POPUP | WS_CAPTION | WS_SYSMENU, at.x, at.y, 0, 0, owner, null_mut(), wc.hInstance, null());
        if h.is_null() { return None; }
        kit::frame(h);
        crate::style::mica(h, -1, None);
        let s = kit::scale(h);
        let icon = ask.page.icon;
        let ticks = ask.tick.is_some();
        let mut b = Box::new(Box_ { page: ask.page, fonts: Fonts::new(s), s, strip: 0, icon: RECT::default(), bar: RECT::default(), ticked: false, answer: None, tick: ask.tick, click: ask.click });
        let b: *mut Box_ = &mut *b;
        SetWindowLongPtrW(h, GWLP_USERDATA, b as isize);
        SetWindowPos(h, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        if !(*b).build(h) {
            SetWindowLongPtrW(h, GWLP_USERDATA, 0);
            DestroyWindow(h);
            return None;
        }
        if let Some(w) = ask.window { w.store(h as isize, std::sync::atomic::Ordering::SeqCst); }
        // a menu or a drag of the owner may still hold the mouse
        ReleaseCapture();
        let disabled = !owner.is_null() && EnableWindow(owner, 0) == 0;
        // no beep for a plain message: Windows' box is silent then too
        if icon != Icon::None { MessageBeep(match icon { Icon::Error => MB_ICONERROR, Icon::Question => MB_ICONQUESTION, Icon::Warning => MB_ICONWARNING, _ => MB_ICONINFORMATION }); }
        SendMessageW(h, WM_CHANGEUISTATE, UIS_INITIALIZE as usize, 0); // focus rings only after the keyboard was used
        ShowWindow(h, SW_SHOW);
        if ask.foreground || ask.topmost { SetForegroundWindow(h); }
        if ticks { SetTimer(h, TIMER, 200, None); }
        let mut m: MSG = std::mem::zeroed();
        while (*b).answer.is_none() {
            if !msg::next(&mut m) {
                PostQuitMessage(m.wParam as i32); // the program is ending: its own loop has to see it too
                break;
            }
            if m.message == WM_KEYDOWN && (m.hwnd == h || IsChild(h, m.hwnd) != 0) && key(h, &*b, m.wParam as u16) { continue; }
            if IsDialogMessageW(h, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        let answer = ((*b).answer.or((*b).page.cancel).unwrap_or(0), (*b).ticked);
        if let Some(w) = ask.window { w.store(0, std::sync::atomic::Ordering::SeqCst); }
        SetWindowLongPtrW(h, GWLP_USERDATA, 0);
        if disabled { EnableWindow(owner, 1); } // before the dialog goes, or another program's window comes up
        DestroyWindow(h);
        Some(answer)
    }
}

/// Enter presses the button with the focus or else the default one; Ctrl+C copies the text, as in Windows' box.
unsafe fn key(h: HWND, b: &Box_, vk: u16) -> bool {
    unsafe {
        match vk {
            VK_RETURN => {
                let focus = GetFocus();
                let id = if focus.is_null() || focus == h { b.page.default } else { GetDlgCtrlID(focus) };
                let id = if id == CHECK { b.page.default } else { id };
                let target = GetDlgItem(h, id);
                if !target.is_null() { SendMessageW(target, BM_CLICK, 0, 0); }
                true
            }
            0x43 if GetKeyState(VK_CONTROL as i32) < 0 => {
                crate::kit::copy(h, &[b.page.heading.as_str(), &b.page.text].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join("\r\n\r\n"));
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dialog_is_as_wide_as_its_text_within_winuis_limits() {
        assert_eq!(width(50, 100, false), 320);
        assert_eq!(width(400, 100, false), 448);
        assert_eq!((width(9000, 100, false), width(9000, 100, true)), (548, 640));
        assert_eq!(width(10, 420, false), 468, "the buttons need the room");
    }
}
