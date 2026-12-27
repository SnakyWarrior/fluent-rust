//! The menu bar of a tool and the menus made of its commands.
use super::*;

pub type Item<'a> = (usize, &'a str); // command id and label; id 0 = separator

pub fn menu(h: HWND, items: &[(&str, &[Item])]) {
    theme::hook(h);
    unsafe {
        let bar = CreateMenu();
        for (title, sub) in items {
            let m = CreatePopupMenu();
            for &(id, label) in *sub {
                let kind = MF_OWNERDRAW | if id == 0 { MF_SEPARATOR } else { 0 };
                AppendMenuW(m, kind, id, theme::add_menu_label(label) as *const u16);
            }
            AppendMenuW(bar, MF_POPUP | MF_OWNERDRAW, m as usize, theme::add_menu_label(title) as *const u16);
        }
        SetMenu(h, bar);
    }
}

/// Takes the menu off the window; its commands and labels stay, for `popup` and menus opened from buttons.
pub fn hide_menu(h: HWND) -> HMENU {
    unsafe {
        let bar = GetMenu(h);
        SetPropW(h, w("wr-menu").as_ptr(), bar as HANDLE);
        SetMenu(h, null_mut());
        bar
    }
}

fn bar_of(h: HWND) -> HMENU {
    let bar = unsafe { GetMenu(h) };
    if bar.is_null() { unsafe { GetPropW(h, w("wr-menu").as_ptr()) as HMENU } } else { bar }
}

/// A right-click menu at `pt` (screen) made of commands of the window's menu bar, with the labels they have there; 0 = separator.
/// Returns the chosen command, or 0.
pub fn popup(h: HWND, ids: &[usize], pt: POINT) -> usize {
    unsafe {
        let m = CreatePopupMenu();
        for &id in ids {
            if id == 0 {
                AppendMenuW(m, MF_OWNERDRAW | MF_SEPARATOR, 0, usize::MAX as *const u16); // no such label: theme draws a line
                continue;
            }
            let mut it: MENUITEMINFOW = std::mem::zeroed();
            it.cbSize = size_of::<MENUITEMINFOW>() as u32;
            it.fMask = MIIM_DATA;
            GetMenuItemInfoW(bar_of(h), id as u32, 0, &mut it);
            AppendMenuW(m, MF_OWNERDRAW, id, it.dwItemData as *const u16);
        }
        theme::menu_bg(m);
        let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, h, null());
        DestroyMenu(m);
        cmd as usize
    }
}
