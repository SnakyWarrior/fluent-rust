//! WinUI's drop-down box on a COMBOBOX window: the closed face is ours, the list that opens stays Windows'.
use super::{buffered, dip, fill, ground, line, scale};
use crate::style::{icon_face, mix, pal, winui};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Input::KeyboardAndMouse::*, Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass}, WindowsAndMessaging::*},
};

const ID: usize = 0x4B1A;
const WM_MOUSELEAVE: u32 = 0x02A3;

/// For a CBS_DROPDOWNLIST box. `high`: its height in px.
pub fn dress_combo(h: HWND, high: i32) {
    unsafe {
        SetWindowSubclass(h, Some(proc), ID, high as usize * 2);
        tall(h, high);
        InvalidateRect(h, std::ptr::null(), 0);
    }
}

/// The frame around the face takes 6.
unsafe fn tall(h: HWND, high: i32) { unsafe { SendMessageW(h, CB_SETITEMHEIGHT, usize::MAX, (high - 6) as isize) }; }

/// `data`: the height times 2, + 1 with the pointer over the box.
unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, data: usize) -> LRESULT {
    let over = data & 1;
    unsafe {
        match msg {
            WM_PAINT => {
                // Windows measures the box anew by its font at more occasions than it tells of
                let high = (data / 2) as i32;
                if SendMessageW(h, CB_GETITEMHEIGHT, usize::MAX, 0) as i32 != high - 6 { tall(h, high); }
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(h, &mut ps);
                paint(h, dc, over != 0);
                EndPaint(h, &ps);
                return 0;
            }
            WM_ERASEBKGND => return 1,
            WM_MOUSEMOVE if over == 0 => {
                SetWindowSubclass(h, Some(proc), ID, data | 1);
                TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
                InvalidateRect(h, std::ptr::null(), 0);
            }
            WM_MOUSELEAVE => {
                SetWindowSubclass(h, Some(proc), ID, data & !1);
                InvalidateRect(h, std::ptr::null(), 0);
            }
            WM_NCDESTROY => { RemoveWindowSubclass(h, Some(proc), ID); }
            // Windows draws these at once, past WM_PAINT
            WM_SETFOCUS | WM_KILLFOCUS | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_CAPTURECHANGED | WM_KEYDOWN | CB_SETCURSEL | WM_ENABLE | WM_COMMAND => {
                let r = DefSubclassProc(h, msg, wp, lp);
                if IsWindow(h) != 0 { InvalidateRect(h, std::ptr::null(), 0); }
                return r;
            }
            _ => {}
        }
        DefSubclassProc(h, msg, wp, lp)
    }
}

unsafe fn paint(h: HWND, dc: HDC, over: bool) {
    unsafe {
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        let (p, k, bg) = (pal(), scale(h), ground(h, dc));
        let held = SendMessageW(h, CB_GETDROPPEDSTATE, 0, 0) != 0;
        let font = SendMessageW(h, WM_GETFONT, 0, 0) as HFONT;
        let at = SendMessageW(h, CB_GETCURSEL, 0, 0);
        let mut text = vec![0u16; if at < 0 { 1 } else { SendMessageW(h, CB_GETLBTEXTLEN, at as usize, 0).max(0) as usize + 1 }];
        if at >= 0 { SendMessageW(h, CB_GETLBTEXT, at as usize, text.as_mut_ptr() as isize); }
        text.pop();
        let cues = SendMessageW(h, WM_QUERYUISTATE, 0, 0) as u32 & UISF_HIDEFOCUS == 0;
        let ring = GetFocus() == h && cues;
        let glyph = CreateFontW(-dip(k, 11), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, super::wide(icon_face()).as_ptr());
        buffered(dc, r, |dc| {
            fill(dc, r, bg);
            let state = winui::Button { accent: false, over: over as u8 as f32, held, off: IsWindowEnabled(h) == 0 };
            let ink = winui::button(dc, r, dip(k, 8), (bg, p.text, p.accent), state);
            line(dc, font, &String::from_utf16_lossy(&text), RECT { left: r.left + dip(k, 11), right: r.right - dip(k, 30), ..r }, ink, DT_LEFT | DT_NOPREFIX);
            line(dc, glyph, "\u{E70D}", RECT { left: r.right - dip(k, 30), right: r.right - dip(k, 6), ..r }, mix(bg, ink, 0.78), DT_CENTER);
            if ring { fill(dc, RECT { left: r.left + dip(k, 4), right: r.right - dip(k, 4), top: r.bottom - dip(k, 2), bottom: r.bottom }, p.accent); }
        });
        DeleteObject(glyph);
    }
}
