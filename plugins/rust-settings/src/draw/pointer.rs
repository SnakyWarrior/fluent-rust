//! The picture of a mouse pointer at the left of its row; an animated one shows its first frame.

use super::*;
use std::collections::HashMap;

thread_local! { static SEEN: RefCell<HashMap<(String, i32), HICON>> = RefCell::new(HashMap::new()); }

/// Windows' own pointer of a part that has no file.
fn own(part: &str) -> *const u16 {
    match part {
        "IBeam" => IDC_IBEAM, "Crosshair" => IDC_CROSS, "Wait" => IDC_WAIT, "AppStarting" => IDC_APPSTARTING, "Help" => IDC_HELP, "No" => IDC_NO, "Hand" => IDC_HAND, "UpArrow" => IDC_UPARROW, "SizeAll" => IDC_SIZEALL,
        "SizeNS" => IDC_SIZENS, "SizeWE" => IDC_SIZEWE, "SizeNWSE" => IDC_SIZENWSE, "SizeNESW" => IDC_SIZENESW, _ => IDC_ARROW,
    }
}

pub(super) unsafe fn draw(mem: HDC, part: &str, r: RECT, dpi: i32) {
    let p = |v: i32| v * dpi / 96;
    let (px, file) = (p(32), groups::pointers::file(part));
    let icon = SEEN.with_borrow_mut(|s| *s.entry((if file.is_empty() { part.into() } else { file.clone() }, px)).or_insert_with(|| unsafe {
        let own_file = if file.is_empty() { null_mut() } else { LoadImageW(null_mut(), sys::wide(&file).as_ptr(), IMAGE_CURSOR, px, px, LR_LOADFROMFILE) };
        if own_file.is_null() { LoadCursorW(null_mut(), own(part)) as HICON } else { own_file as HICON }
    }));
    unsafe { DrawIconEx(mem, r.left + p(14), (r.top + r.bottom - px) / 2, icon, px, px, 0, null_mut(), DI_NORMAL) };
}
