//! The mouse wheel as a short glide instead of a jump, for any window: a notch reaches the window's own WM_MOUSEWHEEL
//! code in small parts, the first at once and one for each frame after it. The code has to take parts of a notch,
//! which a touchpad sends anyway; `px` is for one that counts in pixels.
use std::cell::{Cell, RefCell};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::SystemInformation::GetTickCount64,
    UI::{Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass}, WindowsAndMessaging::{WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSEWHEEL, WM_NCDESTROY, WM_TIMER, WM_VSCROLL}},
};

const ID: usize = 0x474C; // of the subclass and of its frames
const TAU: f32 = 45.0; // ms to do two thirds of the way: a notch is over in a sixth of a second
const NOTCH: i32 = 120;

/// What is left of the wheel's turn in one window.
struct Turn { hwnd: HWND, left: f32, at: u64, place: LPARAM }

thread_local! { static TURNS: RefCell<Vec<Turn>> = const { RefCell::new(Vec::new()) }; }

/// The part of `left` for `ms`: whole units, all of it at the end.
fn part(left: f32, ms: f32) -> i32 {
    let by = (left * (1.0 - (-ms / TAU).exp())) as i32;
    if left.abs() < 2.0 { left.round() as i32 } else if by == 0 { left.signum() as i32 } else { by }
}

/// Makes `hwnd` glide. Again for the same window: nothing changes.
pub fn attach(hwnd: HWND) { attach_when(hwnd, always) }

fn always(_: HWND) -> bool { true }

/// `attach` for a window that has pages which take the wheel by whole notches: it glides while `when` says so.
pub fn attach_when(hwnd: HWND, when: fn(HWND) -> bool) {
    unsafe { SetWindowSubclass(hwnd, Some(proc), ID, when as *const () as usize) };
}

unsafe fn frame(h: HWND, ms: Option<f32>) {
    let now = unsafe { GetTickCount64() };
    let Some((by, place, more)) = TURNS.with_borrow_mut(|v| {
        let i = v.iter().position(|t| t.hwnd == h)?;
        let t = &mut v[i];
        let by = part(t.left, ms.unwrap_or(now.saturating_sub(t.at).clamp(4, 50) as f32));
        t.left -= by as f32;
        t.at = now;
        let (place, more) = (t.place, t.left.abs() >= 0.5);
        if !more { v.remove(i); }
        Some((by, place, more))
    }) else { return };
    unsafe {
        DefSubclassProc(h, WM_MOUSEWHEEL, (by as i16 as u16 as usize) << 16, place);
        if more { crate::frames::next(h, ID); }
    }
}

fn stop(h: HWND) { TURNS.with_borrow_mut(|v| v.retain(|t| t.hwnd != h)); }

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, when: usize) -> LRESULT {
    unsafe {
        match msg {
            WM_MOUSEWHEEL => {
                let by = (wp >> 16) as i16 as i32;
                // Shift and Ctrl mean something else, and a touchpad glides by itself
                let glides = wp & 0xC == 0 && by.abs() >= NOTCH && crate::motion::enabled() && std::mem::transmute::<usize, fn(HWND) -> bool>(when)(h);
                if !glides { stop(h); return DefSubclassProc(h, msg, wp, lp); }
                let moving = TURNS.with_borrow_mut(|v| {
                    if let Some(t) = v.iter_mut().find(|t| t.hwnd == h) {
                        t.left = if t.left * (by as f32) < 0.0 { 0.0 } else { t.left } + by as f32;
                        t.place = lp;
                        return true;
                    }
                    v.push(Turn { hwnd: h, left: by as f32, at: GetTickCount64(), place: lp });
                    false
                });
                if !moving { frame(h, Some(16.0)); }
                return 0;
            }
            WM_TIMER if wp == ID => { frame(h, None); return 0; }
            WM_LBUTTONDOWN | WM_KEYDOWN | WM_VSCROLL => stop(h),
            WM_NCDESTROY => { stop(h); RemoveWindowSubclass(h, Some(proc), ID); }
            _ => {}
        }
        DefSubclassProc(h, msg, wp, lp)
    }
}

/// How many pixels down `delta` of the wheel is, at `per` a notch. What is less than one waits for the next.
pub fn px(delta: i32, per: i32) -> i32 {
    thread_local! { static REST: Cell<i32> = const { Cell::new(0) }; }
    let rest = REST.get();
    let sum = if rest * -delta < 0 { 0 } else { rest } - delta * per;
    REST.set(sum % NOTCH);
    sum / NOTCH
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notch_arrives_whole_and_soon() {
        for notch in [120i32, -120, 360] {
            let (mut left, mut sum, mut frames) = (notch as f32, 0, 0);
            while left.abs() >= 0.5 {
                let by = part(left, 16.0);
                assert!(by != 0 && by.signum() == notch.signum());
                left -= by as f32;
                sum += by;
                frames += 1;
            }
            assert_eq!(sum, notch);
            assert!((4..=24).contains(&frames), "{frames}");
        }
        assert!(part(120.0, 16.0) > 30, "the first part is there at once");
    }

    #[test]
    fn parts_of_a_notch_make_the_same_way() {
        assert_eq!((0..120).map(|_| px(-1, 60)).sum::<i32>(), 60);
        assert_eq!([37, 41, 30, 12].map(|d| px(d, 70)).iter().sum::<i32>(), -70);
        px(-1, 60);
        assert_eq!(px(120, 60), -60, "turning back starts anew");
    }
}
