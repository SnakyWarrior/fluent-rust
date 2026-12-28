//! Windows' security warning of a file with the look of our boxes. It stays Windows' window with Windows' buttons: it takes
//! "Run" only from the person's own click there, and that has to stay so. When it does not go after such a click, it gets its
//! own look back, and so do all after it.
use super::{Page, layout::{Box_, look}};
use crate::{kit::{self, wide}, style};
use std::{ptr::null_mut, sync::atomic::{AtomicBool, Ordering::Relaxed}};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::{HFONT, MapWindowPoints},
    UI::{Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass}, WindowsAndMessaging::*},
};

const ENTER: u32 = WM_APP + 0x319;
const ID: usize = 0x4B19;
const TIMER: usize = 0x4B19;
/// The answer of a box that takes a click closes it well before this.
const PATIENCE: u32 = 3000;
static REFUSED: AtomicBool = AtomicBool::new(false);

/// How a control of Windows' was.
struct Was { h: HWND, at: RECT, seen: bool, font: HFONT }

struct Dressed { b: Box_<'static>, was: Vec<Was>, at: RECT, run: i32 }

fn old_proc() -> Vec<u16> { wide("winrust_old_proc") }

/// Dresses `h`, a window of this process on any thread. `ids`: the button to watch and the check box.
pub(super) fn dress(h: HWND, page: Page, ids: [i32; 2]) {
    if REFUSED.load(Relaxed) { return; }
    let page = Box::into_raw(Box::new((page, ids)));
    unsafe {
        // its thread has to do it: a message goes there through a procedure that stays for this one message only
        let old = SetWindowLongPtrW(h, GWLP_WNDPROC, enter as *const () as isize);
        if old == 0 { return drop(Box::from_raw(page)); }
        SetPropW(h, old_proc().as_ptr(), old as HANDLE);
        if SendMessageW(h, ENTER, 0, page as isize) != ENTER as isize { drop(Box::from_raw(page)); }
    }
}

unsafe extern "system" fn enter(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let old = GetPropW(h, old_proc().as_ptr()) as isize;
        if old == 0 { return DefWindowProcW(h, m, wp, lp); }
        if m != ENTER {
            let old: WNDPROC = std::mem::transmute(old);
            return CallWindowProcW(old, h, m, wp, lp);
        }
        SetWindowLongPtrW(h, GWLP_WNDPROC, old);
        RemovePropW(h, old_proc().as_ptr());
        let (page, ids) = *Box::from_raw(lp as *mut (Page, [i32; 2]));
        put_on(h, page, ids);
        ENTER as LRESULT
    }
}

unsafe fn put_on(h: HWND, page: Page, [run, check]: [i32; 2]) {
    unsafe {
        let mut was = vec![];
        let mut c = GetWindow(h, GW_CHILD);
        while !c.is_null() {
            let mut r = RECT::default();
            GetWindowRect(c, &mut r);
            MapWindowPoints(null_mut(), h, (&raw mut r).cast(), 2);
            was.push(Was { h: c, at: r, seen: GetWindowLongPtrW(c, GWL_STYLE) & WS_VISIBLE as isize != 0, font: SendMessageW(c, WM_GETFONT, 0, 0) as HFONT });
            c = GetWindow(c, GW_HWNDNEXT);
        }
        let mut at = RECT::default();
        GetWindowRect(h, &mut at);
        let mut d = Box::new(Dressed { b: Box_::over(h, page, was.iter().map(|w| w.h).collect()), was, at, run });
        d.b.check = check;
        for w in &d.was { ShowWindow(w.h, SW_HIDE); }
        kit::frame(h);
        style::mica(h, -1, None);
        let fits = d.b.build(h);
        let d = Box::into_raw(d);
        SetWindowSubclass(h, Some(proc), ID, d as usize);
        SetWindowPos(h, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        if !fits { take_off(h, d); }
    }
}

/// Everything as Windows made it.
unsafe fn take_off(h: HWND, d: *mut Dressed) {
    unsafe {
        RemoveWindowSubclass(h, Some(proc), ID);
        let d = Box::from_raw(d);
        d.b.clear(h);
        style::set_glass(h, 0, None);
        style::mica_again(h);
        SetWindowPos(h, null_mut(), d.at.left, d.at.top, d.at.right - d.at.left, d.at.bottom - d.at.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        for w in &d.was {
            kit::undress_button(w.h);
            SendMessageW(w.h, WM_SETFONT, w.font as usize, 0);
            kit::place(w.h, w.at.left, w.at.top, w.at.right - w.at.left, w.at.bottom - w.at.top);
            ShowWindow(w.h, if w.seen { SW_SHOWNA } else { SW_HIDE });
        }
        super::theirs::repaint(h);
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, _: usize, data: usize) -> LRESULT {
    let d = data as *mut Dressed;
    unsafe {
        if let Some(r) = look(&(*d).b, h, m, wp, lp) { return r; }
        match m {
            WM_COMMAND if wp == (*d).run as usize => { SetTimer(h, TIMER, PATIENCE, None); }
            WM_TIMER if wp == TIMER => {
                KillTimer(h, TIMER);
                if IsWindowVisible(h) != 0 {
                    REFUSED.store(true, Relaxed);
                    take_off(h, d);
                }
                return 0;
            }
            WM_NCDESTROY => {
                RemoveWindowSubclass(h, Some(proc), ID);
                drop(Box::from_raw(d));
            }
            _ => {}
        }
        DefSubclassProc(h, m, wp, lp)
    }
}
