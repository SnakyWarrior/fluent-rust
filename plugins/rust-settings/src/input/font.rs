//! The choice of the interface font.

use super::*;

/// Updates cached fonts and the `UI font…` row label without rebuilding all pages.
pub(crate) unsafe fn sync_ui_font_row(hwnd: HWND) {
    refresh_fonts();
    let face = winrust_common::style::ui_face().to_string();
    APP.with_borrow_mut(|a| {
        for p in &mut a.pages {
            for r in &mut p.rows {
                if let Row::Item(_, val, Cmd::UiFont) = r {
                    *val = face.clone();
                }
            }
        }
    });
    unsafe { InvalidateRect(hwnd, null(), 0) };
}

