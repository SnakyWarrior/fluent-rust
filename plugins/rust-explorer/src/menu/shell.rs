//! The Shell's own context menu in our look: its ordinary rows are painted here, their commands and the rows of extensions stay theirs.
use super::*;
use winrust_common::style::expand::{Expand, unfolded};

thread_local! { static SHELL_ROOT: Cell<HMENU> = const { Cell::new(ptr::null_mut()) }; }

/// The HMENU stays alive while the Shell invokes its verb. Keep every item payload and brush alive with it.
pub struct Popup {
    menu: HMENU,
    brush: Option<HBRUSH>,
    frame: Option<winrust_common::style::MenuFrame>,
    inside: Option<Expand>,
}

impl Popup {
    pub fn new(menu: HMENU) -> Self { Self { menu, brush: None, frame: None, inside: None } }

    /// Submenus of a themed menu unfold inside it. Call it right before the menu opens.
    pub unsafe fn unfold(&mut self, owner: HWND) {
        if self.brush.is_some() { self.inside = expand(self.menu, owner); }
    }

    /// The command behind the id the menu returned.
    pub fn picked(&self, id: i32) -> i32 { self.inside.as_ref().map_or(id, |e| e.picked(id)) }

    pub unsafe fn apply_shell_theme(&mut self) {
        // Windows would paint the extension's rows black beside ours: such a menu keeps Windows' own dark look
        if crate::ui::win11::enabled() && has_foreign(self.menu) { return; }
        let bg = CreateSolidBrush(draw::back());
        if bg.is_null() { return; }
        let info = MENUINFO {
            cbSize: size_of::<MENUINFO>() as u32,
            fMask: MIM_BACKGROUND,
            hbrBack: bg,
            ..Default::default()
        };
        if SetMenuInfo(self.menu, &info) != 0 {
            self.brush = Some(bg);
            SHELL_ROOT.set(self.menu);
            self.frame = crate::ui::win11::enabled().then(winrust_common::style::MenuFrame::new);
            chrome::prepare(self.menu);
        } else {
            DeleteObject(bg);
        }
    }
}

pub fn themed_shell_active() -> bool { !SHELL_ROOT.get().is_null() }

impl Drop for Popup {
    fn drop(&mut self) {
        drop(self.inside.take()); // puts the submenus back, to go with their menu
        unsafe {
            DestroyMenu(self.menu);
            if let Some(bg) = self.brush {
                DeleteObject(bg);
                ITEMS.with_borrow_mut(Vec::clear);
            }
        }
        if SHELL_ROOT.get() == self.menu { SHELL_ROOT.set(ptr::null_mut()); }
    }
}

/// A row whose extension may look for its own data in the menu, or paints its sign when asked.
fn foreign(mi: &MENUITEMINFOW) -> bool { mi.dwItemData != 0 || mi.hbmpItem == HBMMENU_CALLBACK }

unsafe fn has_foreign(m: HMENU) -> bool {
    (0..GetMenuItemCount(m).max(0) as u32).any(|pos| {
        let mut mi = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_FTYPE | MIIM_DATA | MIIM_BITMAP, ..Default::default() };
        GetMenuItemInfoW(m, pos, 1, &mut mi) != 0 && (foreign(&mi) || mi.fType & MFT_OWNERDRAW != 0)
    })
}

/// Called after the Shell's WM_INITMENUPOPUP so it can finish the menu before we restyle its ordinary rows.
pub unsafe fn init_shell_popup(m: HMENU) { adopt(m, 0..0); }

/// `copies`: rows of an unfolded submenu. The submenu keeps the ones with the extension's data, so these may have ours.
pub(super) unsafe fn adopt(m: HMENU, copies: std::ops::Range<u32>) {
    if m.is_null() || m != SHELL_ROOT.get() { return; }
    for pos in 0..GetMenuItemCount(m).max(0) as u32 {
        let mut mi = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_FTYPE | MIIM_ID | MIIM_DATA | MIIM_STATE | MIIM_SUBMENU | MIIM_STRING | MIIM_BITMAP | MIIM_CHECKMARKS,
            ..Default::default()
        };
        if GetMenuItemInfoW(m, pos, 1, &mut mi) == 0 { continue; }
        // Only restyle standard rows. Owner-draw, extension data, and callback bitmaps stay with their owner.
        if mi.fType & (MFT_OWNERDRAW | MFT_BITMAP) != 0 || foreign(&mi) && !copies.contains(&pos) { continue; }
        let callback = mi.hbmpItem == HBMMENU_CALLBACK; // a copy: the extension still paints the sign, with its own data
        let bitmaps = [if callback { ptr::null_mut() } else { mi.hbmpItem }, mi.hbmpChecked, mi.hbmpUnchecked];
        if bitmaps.into_iter().any(|b| !b.is_null() && bitmap_info(b).is_none()) { continue; }
        let sep = mi.fType & MFT_SEPARATOR != 0;
        if !sep && mi.cch == 0 { continue; }
        let mut label = vec![0; mi.cch as usize + 1];
        if !sep && GetMenuStringW(m, pos, label.as_mut_ptr(), label.len() as i32, MF_BYPOSITION) == 0 { continue; }
        let e = Box::new(Entry { off: false, marks: Cell::new(false),
            msaa_sig: 0xAA0D_F00D, msaa_len: label.len() as u32 - 1, msaa_text: label.as_ptr(), label,
            glyph: match mi.wID {
                crate::MENU_ZIP => "\u{E8B7}",
                crate::MENU_EXTRACT => "\u{E896}",
                crate::MENU_PIN => "\u{E718}",
                crate::MENU_RENAME => "\u{E8AC}",
                crate::MENU_CMD | crate::MENU_TERM => "\u{E756}",
                crate::MENU_CODE => "\u{E943}",
                crate::MENU_CALC_SIZE => "\u{E9D9}",
                crate::MENU_CHECKSUM => "\u{E928}",
                _ => "",
            },
            checked: false, shell: true, default: mi.fState & MFS_DEFAULT != 0,
            bitmap: bitmaps[0], icon: None, width: None, callback: callback.then_some((mi.wID, mi.dwItemData)),
            checkmarks: [mi.hbmpUnchecked, mi.hbmpChecked],
            sep, sub: !mi.hSubMenu.is_null() || unfolded(mi.wID).is_some(),
        });
        mi.fMask = MIIM_FTYPE | MIIM_DATA | MIIM_BITMAP;
        mi.fType |= MFT_OWNERDRAW;
        mi.dwItemData = &*e as *const Entry as usize;
        mi.hbmpItem = ptr::null_mut(); // our painter draws the original bitmap, not a second system copy
        // known first: an open menu asks for the row's size as soon as it changes
        ITEMS.with_borrow_mut(|v| v.push(e));
        if SetMenuItemInfoW(m, pos, 1, &mi) == 0 { ITEMS.with_borrow_mut(Vec::pop); }
    }
    if chrome::glass(m) { // black is clear there; a stock brush needs no owner
        let info = MENUINFO { cbSize: size_of::<MENUINFO>() as u32, fMask: MIM_BACKGROUND, hbrBack: GetStockObject(BLACK_BRUSH), ..Default::default() };
        SetMenuInfo(m, &info);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_extensions_row_is_ours_only_as_a_copy() {
        unsafe {
            let m = CreatePopupMenu();
            let name = crate::w("Scan");
            AppendMenuW(m, MF_STRING, 1, name.as_ptr());
            assert!(!has_foreign(m));
            for id in [2, 3] {
                AppendMenuW(m, MF_STRING, id, name.as_ptr());
                let mi = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_DATA, dwItemData: 17, ..Default::default() };
                SetMenuItemInfoW(m, id as u32 - 1, 1, &mi);
            }
            assert!(has_foreign(m));
            SHELL_ROOT.set(m);
            adopt(m, 2..3);
            let data = |pos| {
                let mut mi = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_DATA, ..Default::default() };
                GetMenuItemInfoW(m, pos, 1, &mut mi);
                mi.dwItemData
            };
            assert!(ours(ODT_MENU, data(0)).is_some() && ours(ODT_MENU, data(2)).is_some());
            assert_eq!(data(1), 17);
            SHELL_ROOT.set(ptr::null_mut());
            DestroyMenu(m);
            ITEMS.with_borrow_mut(Vec::clear);
        }
    }
}
