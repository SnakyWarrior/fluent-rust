//! The colours the pages let the user choose freely.

use super::*;

/// Windows' accent.
pub(super) fn accent(hwnd: HWND) -> Option<String> {
    let c = sys::pick_color(hwnd, themes::accent().unwrap_or(rgb(0, 0x78, 0xD4)))?;
    (!themes::set_accent(Some(c))).then(|| t!("Не удалось изменить цвет", "Could not change the color", tw: "無法變更色彩").to_string())
}

/// The desktop without a picture.
pub(super) fn desk(hwnd: HWND) -> Option<String> { wall::set_color(sys::pick_color(hwnd, wall::color().unwrap_or(0))?).err() }
