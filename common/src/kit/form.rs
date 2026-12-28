//! A small modal window with fields, in the one design of our small windows (`sheet`): pages, named fields, a list, what is wrong,
//! and two buttons. The caller gives the content and answers events; nothing about the look is left to it.
mod open;
pub use open::Open;
use super::{Fonts, caption, Kind, button, child, ctl_color, dip, dress_combo, edit, field_fill, frame, label, measure, place_button, scale, set_current, sheet::{self, PAD}, wide};
use crate::{ask::button_text, edits, msg, place::centered, style::{self, mix, pal}};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId}, UI::{Controls::*, Input::KeyboardAndMouse::*, Shell::{DefSubclassProc, SetWindowSubclass}, WindowsAndMessaging::*}};

const FIELD: i32 = 200;
const BROWSE: i32 = 300;
const TAB: i32 = 400;
const EN_CHANGE: usize = 0x300;
const CBN_SELCHANGE: usize = 1;
const EM_SETCUEBANNER: u32 = 0x1501;

#[derive(Default)]
pub enum What {
    #[default]
    Line,
    /// A password: dots in place of its letters.
    Secret,
    /// Several lines; Ctrl+Enter is OK. Lines end with CRLF.
    Lines,
    /// Text to read, with letters of one width.
    Read,
    /// One of these; its value is the index.
    Pick(Vec<String>, usize),
    /// A colour to point at; its value is "#RRGGBB".
    Color,
    /// A flat button with its label on it, at the right end; `Event::Pressed` when it is.
    Press,
}

#[derive(Default)]
pub struct Field { pub label: String, pub text: String, pub hint: String, pub what: What, /** A button at its end. */ pub browse: Option<String>, /** How wide it is, its label after it; 0: all across, under its label. */ pub short: i32, /** At the right end of the row before. */ pub beside: bool }

#[derive(Default)]
pub struct Form {
    pub title: String,
    pub wide: i32,
    pub tabs: Vec<String>,
    pub fields: Vec<Field>,
    /// The widths of a list's columns and its height; the last column takes the rest.
    pub list: Option<(Vec<i32>, i32)>,
    /// The main button; empty: Windows' "OK".
    pub ok: String,
    /// Only a button to close it.
    pub read: bool,
}

pub enum Event { Shown, Changed, Pressed, Tab(usize), Browse(usize), Ok, /** A message from WM_APP on that was sent to the window. */ Posted(u32, WPARAM, LPARAM) }

/// A field of many lines keeps every key: Tab, Esc and Ctrl+Enter go to the window.
unsafe extern "system" fn lines(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    unsafe {
        if msg == WM_CHAR && wp == edits::CTRL_BACKSPACE { edits::delete_word(h); return 0; }
        let code = DefSubclassProc(h, msg, wp, lp);
        if msg != WM_GETDLGCODE || lp == 0 || (*(lp as *const MSG)).message != WM_KEYDOWN || GetWindowLongW(h, GWL_STYLE) as u32 & ES_MULTILINE as u32 == 0 { return code; }
        let ours = match wp as u16 { VK_TAB | VK_ESCAPE => true, VK_RETURN => GetKeyState(VK_CONTROL as i32) < 0, _ => false };
        if ours { code & !((DLGC_WANTALLKEYS | DLGC_WANTTAB) as LRESULT) } else { code }
    }
}

/// The control of a field that takes text of any length. None: it could not hold the text.
fn text_field(parent: HWND, f: &Field, id: i32, fonts: &Fonts, mono: HFONT) -> Option<HWND> {
    let many = match f.what { What::Lines => Some(ES_WANTRETURN), What::Read => Some(ES_READONLY), _ => None };
    let h = match many {
        None => edit(parent, "", if matches!(f.what, What::Secret) { ES_PASSWORD as u32 } else { 0 }, id, fonts.body),
        Some(more) => child(parent, "EDIT", "", WS_TABSTOP | WS_VSCROLL | WS_HSCROLL | (ES_MULTILINE | ES_AUTOVSCROLL | ES_AUTOHSCROLL | more) as u32, id, if matches!(f.what, What::Read) { mono } else { fonts.body }),
    };
    if h.is_null() { return None; }
    unsafe {
        SendMessageW(h, EM_SETLIMITTEXT, 0, 0); // as much as the control can hold
        if many.is_some() {
            SendMessageW(h, EM_SETEXTENDEDSTYLE, ES_EX_CONVERT_EOL_ON_PASTE as usize, ES_EX_CONVERT_EOL_ON_PASTE as isize);
            SetWindowTheme(h, wide(if style::style().light() { "Explorer" } else { "DarkMode_Explorer" }).as_ptr(), null());
        } else if !f.hint.is_empty() { SendMessageW(h, EM_SETCUEBANNER, 1, wide(&f.hint).as_ptr() as isize); }
        SetWindowSubclass(h, Some(lines), 1, 0);
        let long = f.text.split('\0').next().unwrap_or_default().encode_utf16().count();
        if SetWindowTextW(h, wide(&f.text).as_ptr()) == 0 || GetWindowTextLengthW(h) as usize != long {
            DestroyWindow(h);
            return None;
        }
    }
    Some(h)
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let o = GetWindowLongPtrW(h, GWLP_USERDATA) as *const Open;
        if o.is_null() { return DefWindowProcW(h, msg, wp, lp); }
        let o = &*o;
        match msg {
            WM_ERASEBKGND => return 1,
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(h, &mut ps);
                let mut r = RECT::default();
                GetClientRect(h, &mut r);
                super::buffered(dc, r, |dc| o.paint(dc, r));
                EndPaint(h, &ps);
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
                let (c, (bg, card)) = (lp as HWND, super::grounds());
                let many = GetWindowLongW(c, GWL_STYLE) as u32 & ES_MULTILINE as u32 != 0 && o.fields.contains(&c);
                let ink = if c == o.wrong { style::BAD } else if o.labels.contains(&c) { mix(bg, pal().text, 0.78) } else { pal().text };
                return ctl_color(wp as HDC, ink, if many { card } else if msg == WM_CTLCOLOREDIT { field_fill(bg) } else { bg });
            }
            WM_COMMAND => {
                let (id, code) = ((wp & 0xFFFF) as i32, wp >> 16);
                match id {
                    IDOK => if IsWindowEnabled(GetDlgItem(h, IDOK)) != 0 { o.tell(Event::Ok) },
                    IDCANCEL => { o.closed.set(true); PostMessageW(h, WM_NULL, 0, 0); }
                    _ if id >= TAB => o.tell(Event::Tab((id - TAB) as usize)),
                    _ if id >= BROWSE => o.tell(Event::Browse((id - BROWSE) as usize)),
                    _ if id >= FIELD && o.shape[(id - FIELD) as usize].2 => if code == BN_CLICKED as usize { o.tell(Event::Pressed) },
                    _ if id >= FIELD && (code == EN_CHANGE || code == CBN_SELCHANGE && o.whats[(id - FIELD) as usize]) => o.tell(Event::Changed),
                    _ => {}
                }
            }
            WM_CLOSE => { o.closed.set(true); PostMessageW(h, WM_NULL, 0, 0); }
            WM_APP..=0xBFFF => o.tell(Event::Posted(msg, wp, lp)),
            _ => return DefWindowProcW(h, msg, wp, lp),
        }
        0
    }
}

/// Shows the form and waits. `on` gets every event and answers true to close it; the result is whether it did.
/// Without an owner a second one of the same title only brings the first to the front.
pub fn run(owner: HWND, form: Form, on: &mut dyn FnMut(&Open, Event) -> bool) -> bool {
    let (class, title) = (wide("WinRustForm"), wide(&form.title));
    unsafe {
        let first = FindWindowW(class.as_ptr(), title.as_ptr());
        if owner.is_null() && !first.is_null() && GetWindowThreadProcessId(first, null_mut()) == GetCurrentThreadId() { SetForegroundWindow(first); return false; }
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: GetModuleHandleW(null()), lpszClassName: class.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_ARROW), ..std::mem::zeroed() };
        RegisterClassW(&wc);
        let at = start(owner, 100, 100);
        let h = CreateWindowExW(WS_EX_DLGMODALFRAME | WS_EX_CONTROLPARENT, class.as_ptr(), title.as_ptr(), WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN, at.0, at.1, 10, 10, owner, null_mut(), wc.hInstance, null());
        if h.is_null() { return false; }
        caption::join(h);
        let s = scale(h);
        let fonts = Fonts::new(s);
        let mono = CreateFontW(-dip(s, 13), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, wide("Consolas").as_ptr());
        let names: Vec<&str> = form.tabs.iter().map(String::as_str).collect();
        let tabs = sheet::tabs(h, s, fonts.body, &names, TAB);
        let (mut labels, mut fields, mut browse, mut whats, mut high) = (vec![], vec![], vec![], vec![], vec![]);
        for (i, f) in form.fields.iter().enumerate() {
            labels.push(label(h, if matches!(f.what, What::Press) { "" } else { &f.label }, fonts.body));
            let id = FIELD + i as i32;
            if let What::Pick(all, now) = &f.what {
                let c = child(h, "COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, id, fonts.body);
                dress_combo(c, dip(s, 32));
                for a in all { SendMessageW(c, CB_ADDSTRING, 0, wide(a).as_ptr() as isize); }
                SendMessageW(c, CB_SETCURSEL, *now, 0);
                fields.push(c);
            } else if matches!(f.what, What::Color) {
                super::color::register();
                fields.push(child(h, super::color::CLASS, &f.text, WS_TABSTOP, id, fonts.body));
            } else if matches!(f.what, What::Press) {
                fields.push(button(h, Kind::Fold, &f.label, id, fonts.body));
            } else {
                let Some(c) = text_field(h, f, id, &fonts, mono) else { DestroyWindow(h); DeleteObject(mono); return false };
                fields.push(c);
            }
            whats.push(matches!(f.what, What::Pick(..)));
            high.push(match f.what { What::Pick(..) => 300, What::Color => super::color::HIGH, _ => 32 });
            browse.push(f.browse.as_ref().map_or(null_mut(), |t| button(h, Kind::Plain, t, BROWSE + i as i32, fonts.body)));
        }
        let place = sheet::Place { window: h, scale: s, wide: form.wide, fonts: &fonts };
        let list = form.list.as_ref().map(|l| sheet::list(place, RECT::default(), &l.0));
        let wrong = child(h, "STATIC", "", 0x4000 | 0x80, -1, fonts.body); // an ellipsis, `&` as it is
        let top = dip(s, sheet::top(!tabs.is_empty()));
        let o = Box::new(Open { window: h, labels, fields, browse, whats, high, shape: form.fields.iter().map(|f| (f.short, f.beside, matches!(f.what, What::Press))).collect(), list, tabs, wrong, s, wide: form.wide, fonts, spots: Default::default(), strip: 0.into(), top, listed: form.list.map_or(0, |l| l.1), events: Default::default(), closed: false.into() });
        let strip = o.arrange(0);
        if let Some(&t) = o.tabs.first() { set_current(t, true); }
        let ok = if form.ok.is_empty() { button_text(if form.read { IDCLOSE } else { IDOK }) } else { form.ok };
        let across = [&ok, &button_text(IDCANCEL)].iter().map(|t| measure(o.fonts.body, t, 2000).0 + dip(s, 28)).max().unwrap_or(0).max(dip(s, 100));
        let mut x = dip(s, form.wide - PAD) - across;
        if !form.read {
            place_button(button(h, Kind::Plain, &button_text(IDCANCEL), IDCANCEL, o.fonts.body), s, x, strip + dip(s, 16), across, dip(s, 32));
            x -= across + dip(s, 8);
        }
        let main = button(h, Kind::Accent, &ok, IDOK, o.fonts.body);
        place_button(main, s, x, strip + dip(s, 16), across, dip(s, 32));
        // Tab goes from the main button to Cancel, as they stand
        if !form.read { SetWindowPos(GetDlgItem(h, IDCANCEL), main, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
        SetWindowPos(h, null_mut(), 0, 0, 400, 400, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); // large enough to tell its frame
        let edge = caption::around(h);
        let (w, high) = (dip(s, form.wide) + edge.0, strip + dip(s, 64) + edge.1);
        let at = start(owner, w, high);
        SetWindowPos(h, null_mut(), at.0, at.1, w, high, SWP_NOZORDER | SWP_NOACTIVATE);
        SetWindowLongPtrW(h, GWLP_USERDATA, &*o as *const Open as isize);
        frame(h);
        style::mica(h, 0, Some(pal().bg));
        let disabled = !owner.is_null() && EnableWindow(owner, 0) == 0;
        SendMessageW(h, WM_CHANGEUISTATE, UIS_INITIALIZE as usize, 0);
        ShowWindow(h, SW_SHOW);
        SetForegroundWindow(h);
        if let Some(&f) = o.fields.first().filter(|_| !form.read) {
            SetFocus(f);
            // many lines: a stray key must not replace them all
            if matches!(form.fields[0].what, What::Line) { SendMessageW(f, EM_SETSEL, 0, -1); }
        } else { SetFocus(main); }
        let mut done = on(&o, Event::Shown);
        let mut m: MSG = std::mem::zeroed();
        while !done && !o.closed.get() {
            if !msg::next(&mut m) {
                PostQuitMessage(m.wParam as i32); // the program is ending: its own loop has to see it too
                break;
            }
            // Enter still held from the menu that opened the window is no answer
            let held = m.message == WM_KEYDOWN && m.wParam as u16 == VK_RETURN && m.lParam & (1 << 30) != 0;
            let focus = GetFocus();
            if held && GetWindowLongW(focus, GWL_STYLE) as u32 & ES_MULTILINE as u32 == 0 && IsChild(h, m.hwnd) != 0 { continue; }
            if m.message == WM_KEYDOWN && m.wParam as u16 == VK_RETURN && matches!(GetDlgCtrlID(focus), IDCANCEL | BROWSE..) && IsChild(h, focus) != 0 {
                SendMessageW(focus, BM_CLICK, 0, 0);
            } else if IsDialogMessageW(h, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            loop {
                let events = o.events.take();
                if events.is_empty() || done || o.closed.get() { break; }
                for e in events {
                    if let Event::Tab(now) = e { for (i, &t) in o.tabs.iter().enumerate() { set_current(t, i == now); } }
                    done = done || on(&o, e);
                }
            }
        }
        if disabled { EnableWindow(owner, 1); } // before the window goes, or another program's window comes up
        SetWindowLongPtrW(h, GWLP_USERDATA, 0);
        DestroyWindow(h);
        if !owner.is_null() { SetForegroundWindow(owner); }
        DeleteObject(mono);
        done
    }
}

/// The middle of the owner, else of the screen.
unsafe fn start(owner: HWND, w: i32, h: i32) -> (i32, i32) {
    let mut r = RECT::default();
    if !owner.is_null() && unsafe { IsIconic(owner) == 0 && GetWindowRect(owner, &mut r) != 0 } && r.bottom - r.top > 200 {
        return ((r.left + r.right - w) / 2, ((r.top + r.bottom - h) / 2).max(0));
    }
    let p = centered(w, h);
    (p.x, p.y)
}

#[cfg(test)]
mod tests {
    use super::{*, super::value};

    #[test]
    fn a_field_keeps_values_past_65536_characters() {
        let fonts = Fonts::new(1.0);
        for text in ["", "a\nb\rc\r\nd", "before\0after", &"a".repeat(70_000), &"😀".repeat(40_000)] {
            for what in [What::Line, What::Lines] {
                let line = matches!(what, What::Line);
                let e = text_field(HWND_MESSAGE, &Field { text: text.into(), what, ..Field::default() }, 1, &fonts, fonts.body).expect("made");
                assert!(unsafe { SendMessageW(e, EM_GETLIMITTEXT, 0, 0) } as u32 >= 0x7FFF_FFFE);
                let all = text.split('\0').next().unwrap();
                assert_eq!(value(e), all);
                if line && all.len() >= 70_000 {
                    let n = all.encode_utf16().count();
                    unsafe { SendMessageW(e, EM_SETSEL, n, n as isize); SendMessageW(e, EM_REPLACESEL, 0, wide(" ff").as_ptr() as isize); }
                    assert_eq!(value(e), format!("{all} ff"));
                }
                unsafe { DestroyWindow(e) };
            }
        }
        assert!(text_field(null_mut(), &Field::default(), 1, &fonts, fonts.body).is_none());
    }
}
