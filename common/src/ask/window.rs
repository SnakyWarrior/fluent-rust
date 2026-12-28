//! The dialog's window: no title bar, the text on a lighter layer, the buttons on the strip under it.
use super::{layout::{Box_, CHECK, look}, Ask, Icon, Tick};
use crate::{kit::{self, Fonts, wide}, msg, place};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{Diagnostics::Debug::MessageBeep, LibraryLoader::GetModuleHandleW},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

const TIMER: usize = 1;
const WM_DPICHANGED: u32 = 0x02E0;

unsafe extern "system" fn proc(h: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let b = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Box_;
        if b.is_null() { return if message == WM_NCCALCSIZE { 0 } else { DefWindowProcW(h, message, wp, lp) }; }
        if let Some(r) = look(&*b, h, message, wp, lp) { return r; }
        match message {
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
        let icon = ask.page.icon;
        let ticks = ask.tick.is_some();
        let mut b = Box::new(Box_ { tick: ask.tick, click: ask.click, ..Box_::over(h, ask.page, vec![]) });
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
