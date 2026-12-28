//! The film strip under the picture: the pictures of the folder as small squares, the one on screen in the middle. They are
//! read one after another in the background, those nearest to the middle first.
use crate::{APP, chrome, decode, render::blit_dib};
use std::{cell::RefCell, collections::HashMap, path::PathBuf, sync::{Mutex, atomic::{AtomicBool, Ordering::Relaxed}}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::HDC, UI::WindowsAndMessaging::*};
use winrust_common::style::{cover, keep_opaque, mix, pal, winui};

const WM_SQUARE: u32 = WM_APP + 4; // lparam = Box<Square>
const KEEP: usize = 400; // 48 px squares: under 4 MB
type Square = (PathBuf, i32, Option<Vec<u8>>);

thread_local! { static SQUARES: RefCell<HashMap<PathBuf, (i32, Option<Vec<u8>>)>> = RefCell::new(HashMap::new()) }
static WANTED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new()); // the nearest last
static BUSY: AtomicBool = AtomicBool::new(false);

/// Where the squares stand in the strip `r`: the number of the picture and its place. The one on screen is in the middle.
pub(crate) fn places(r: RECT, side: i32, gap: i32, idx: usize, count: usize) -> Vec<(usize, RECT)> {
    let (mid, top, step) = ((r.left + r.right) / 2, (r.top + r.bottom - side) / 2, side + gap);
    let each = ((r.right - r.left) / 2 / step.max(1)) as usize;
    (idx.saturating_sub(each)..count.min(idx + each + 1)).map(|i| {
        let left = mid - side / 2 + (i as i32 - idx as i32) * step;
        (i, RECT { left, top, right: left + side, bottom: top + side })
    }).filter(|(_, p)| p.left >= r.left && p.right <= r.right).collect()
}

fn work(hwnd: isize, side: i32) {
    let _com = decode::com_guard();
    loop {
        let next = WANTED.lock().unwrap_or_else(|e| e.into_inner()).pop();
        let Some(path) = next else { break };
        let px = decode::square(&path.to_string_lossy(), side).ok();
        let ptr = Box::into_raw(Box::new((path, side, px)));
        if unsafe { PostMessageW(hwnd as HWND, WM_SQUARE, 0, ptr as isize) } == 0 {
            drop(unsafe { Box::<Square>::from_raw(ptr) });
        }
    }
    BUSY.store(false, Relaxed);
}

pub(crate) fn message(hwnd: HWND, msg: u32, lp: LPARAM) -> Option<LRESULT> {
    if msg != WM_SQUARE { return None; }
    let (path, side, mut px) = *unsafe { Box::from_raw(lp as *mut Square) };
    if let Some(px) = &mut px {
        let bg = crate::ground();
        decode::composite_over(px, bg);
        // corners of 4 px at 48
        let r = RECT { left: 0, top: 0, right: side, bottom: side };
        for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let k = cover(r, side / 6, i as i32 % side, i as i32 / side);
            if k < 1.0 { for c in 0..3 { p[c] = (p[c] as f32 * k + bg[c] as f32 * (1.0 - k)).round() as u8; } }
        }
    }
    SQUARES.with_borrow_mut(|s| {
        if s.len() >= KEEP { s.clear(); }
        s.insert(path, (side, px));
    });
    chrome::again(hwnd);
    Some(0)
}

/// Squares of a look or a size that is gone.
pub(crate) fn forget() { SQUARES.with_borrow_mut(HashMap::clear) }

/// Draws the strip and asks for the squares it has not got yet. `hot`: the picture under the pointer.
pub(crate) fn draw(hwnd: HWND, dc: HDC, places: &[(usize, RECT)], idx: usize, hot: Option<usize>, s: f32) {
    let p = pal();
    let d = |v: f32| (v * s).round() as i32;
    let mut missing = Vec::new();
    APP.with_borrow(|a| SQUARES.with_borrow(|have| for &(i, r) in places {
        let (Some(path), side) = (a.files.get(i), r.right - r.left) else { continue };
        let square = have.get(path).filter(|q| q.0 == side);
        if square.is_none() { missing.push((i.abs_diff(idx), path.clone())); }
        if i == idx || hot == Some(i) {
            // the frame of the chosen one, with a gap to the picture as WinUI's chosen tile has it
            let o = d(3.0);
            let ring = RECT { left: r.left - o, top: r.top - o, right: r.right + o, bottom: r.bottom + o };
            unsafe {
                winui::round(dc, ring, if i == idx { p.accent } else { mix(p.bg, p.text, 0.25) }, d(12.0));
                let w = d(2.0).max(1);
                winui::round(dc, RECT { left: ring.left + w, top: ring.top + w, right: ring.right - w, bottom: ring.bottom - w }, p.bg, d(9.0));
            }
        }
        match square {
            Some((_, Some(px))) => {
                unsafe { blit_dib(dc, side, side, px, r.left, r.top, side, side, 0, 0, side, side) };
                keep_opaque(r, side / 6);
            }
            _ => unsafe { winui::round(dc, r, mix(p.bg, p.text, 0.06), d(8.0)) },
        }
    }));
    let Some(side) = places.first().map(|(_, r)| r.right - r.left).filter(|_| !missing.is_empty()) else { return };
    missing.sort_by_key(|m| std::cmp::Reverse(m.0));
    *WANTED.lock().unwrap_or_else(|e| e.into_inner()) = missing.into_iter().map(|m| m.1).collect();
    if !BUSY.swap(true, Relaxed) {
        let h = hwnd as isize;
        if std::thread::Builder::new().spawn(move || work(h, side)).is_err() { BUSY.store(false, Relaxed); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_on_screen_stands_in_the_middle_and_none_is_cut() {
        let r = RECT { left: 100, top: 0, right: 700, bottom: 64 };
        for (idx, count) in [(0, 1), (0, 50), (25, 50), (49, 50)] {
            let p = places(r, 48, 4, idx, count);
            let me = p.iter().find(|(i, _)| *i == idx).unwrap().1;
            assert_eq!((me.left, me.right, me.top), (376, 424, 8));
            assert!(p.iter().all(|(i, q)| *i < count && q.left >= r.left && q.right <= r.right));
        }
        assert_eq!(places(r, 48, 4, 25, 50).len(), 11);
        assert!(places(r, 48, 4, 0, 0).is_empty());
    }
}
