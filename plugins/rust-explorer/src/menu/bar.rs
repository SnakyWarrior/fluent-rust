//! The row of command buttons on top of an item's menu in the Windows 11 layout: cut, copy, rename, share, delete.
//! To the system it is one menu row. Which of its buttons is meant follows from the pointer, or from the left and right keys.
use super::*;
use crate::ui::{fill, text, two_tone, ui_face};
use windows_sys::Win32::{System::Threading::GetCurrentThreadId, UI::Input::KeyboardAndMouse::{VK_LEFT, VK_RIGHT}};

pub type Button = (u32, &'static str, &'static str); // id, glyph, name

const ROW_ID: usize = 0x7FF0;
const HEIGHT: i32 = 52;

thread_local! {
    static BUTTONS: RefCell<(HMENU, Vec<Button>)> = const { RefCell::new((ptr::null_mut(), Vec::new())) };
    static HOT: Cell<Option<usize>> = const { Cell::new(None) };
}

/// Adds the row; call it before any other row of the menu.
pub unsafe fn bar(m: HMENU, buttons: Vec<Button>) {
    let names = buttons.iter().map(|b| b.2).collect::<Vec<_>>().join(", "); // for a screen reader
    BUTTONS.set((m, buttons));
    HOT.set(None);
    insert(m, ROW_ID, &names, BAR, false, false, ptr::null_mut());
    sep(m);
}

/// The glyph that marks the row's entry.
pub(super) const BAR: &str = "bar";

/// The command picked: a button of the row, or any other row's own id.
pub(super) fn picked(id: i32) -> i32 {
    let (_, buttons) = BUTTONS.take();
    if id as usize != ROW_ID { return id; }
    buttons.get(HOT.take().unwrap_or(0)).map_or(0, |b| b.0 as i32)
}

pub(super) unsafe fn size(dc: HDC) -> (u32, u32) {
    let f = crate::ui::font_px(sc(12), 400, ui_face()) as HFONT;
    let old = SelectObject(dc, f);
    let (n, widest) = BUTTONS.with_borrow(|(_, b)| (b.len() as i32, b.iter().map(|b| draw::label_width(dc, &b.2.encode_utf16().collect::<Vec<_>>())).max().unwrap_or(0)));
    SelectObject(dc, old);
    DeleteObject(f);
    ((n * (widest + sc(16)).max(sc(48)) + sc(8)) as u32, sc(HEIGHT) as u32)
}

pub(super) unsafe fn paint(dc: HDC, r: RECT, selected: bool, bg: u32) {
    let (f_glyph, f_txt) = (crate::ui::font_px(sc(16), 400, winrust_common::style::icon_face()) as HFONT, crate::ui::font_px(sc(12), 400, ui_face()) as HFONT);
    let old = SelectObject(dc, f_glyph);
    BUTTONS.with_borrow(|(_, buttons)| for (i, (_, glyph, name)) in buttons.iter().enumerate() {
        let c = cell(r, i, buttons.len());
        if selected && HOT.get().unwrap_or(0) == i { fill(dc, c, winrust_common::style::mix(bg, pal().text, 0.06), sc(8)); }
        SelectObject(dc, f_glyph);
        two_tone(dc, glyph, RECT { top: c.top + sc(5), bottom: c.top + sc(27), ..c }, draw::tint(glyph), true);
        SelectObject(dc, f_txt);
        text(dc, name, RECT { top: c.top + sc(27), bottom: c.bottom - sc(3), ..c }, pal().text, DT_CENTER);
    });
    SelectObject(dc, old);
    DeleteObject(f_glyph);
    DeleteObject(f_txt);
}

/// Button `i` of `n` in the row's rectangle.
fn cell(r: RECT, i: usize, n: usize) -> RECT {
    let (left, wide) = (r.left + sc(4), r.right - r.left - sc(8));
    let at = |i: usize| left + wide * i as i32 / n.max(1) as i32;
    RECT { left: at(i), top: r.top + sc(2), right: at(i + 1), bottom: r.bottom - sc(2) }
}

/// Follows the pointer and the arrow keys while the menu is open. The system repaints a row only when another one is selected.
pub(super) struct Watch(HHOOK);

impl Watch {
    pub(super) unsafe fn new(m: HMENU) -> Option<Self> {
        if BUTTONS.with_borrow(|b| b.0 != m || b.1.is_empty()) { return None; }
        let hook = SetWindowsHookExW(WH_MSGFILTER, Some(follow), ptr::null_mut(), GetCurrentThreadId());
        (!hook.is_null()).then_some(Self(hook))
    }
}

impl Drop for Watch { fn drop(&mut self) { unsafe { UnhookWindowsHookEx(self.0) }; } }

unsafe extern "system" fn follow(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == MSGF_MENU as i32 {
        let msg = &*(lp as *const MSG);
        let (m, n) = BUTTONS.with_borrow(|b| (b.0, b.1.len()));
        let pos = (0..GetMenuItemCount(m)).find(|&p| GetMenuItemID(m, p) as usize == ROW_ID).unwrap_or(0) as u32;
        let (hot, key) = (HOT.get(), msg.wParam as u16);
        let mut r = RECT::default();
        match msg.message {
            WM_MOUSEMOVE if GetMenuItemRect(ptr::null_mut(), m, pos, &mut r) != 0 =>
                HOT.set((0..n).find(|&i| { let c = cell(r, i, n); (c.left..c.right).contains(&msg.pt.x) && (r.top..r.bottom).contains(&msg.pt.y) })),
            WM_KEYDOWN if (key == VK_LEFT || key == VK_RIGHT) && GetMenuState(m, pos, MF_BYPOSITION) & MF_HILITE != 0 => {
                HOT.set(Some(step(hot.unwrap_or(0), n, key == VK_RIGHT)));
                draw::repaint_popups();
                return 1; // the menu itself does not see the key
            }
            _ => {}
        }
        if HOT.get() != hot { draw::repaint_popups(); }
    }
    CallNextHookEx(ptr::null_mut(), code, wp, lp)
}

fn step(i: usize, n: usize, forward: bool) -> usize { if forward { (i + 1) % n } else { (i + n - 1) % n } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_stands_for_its_command() {
        unsafe {
            let m = CreatePopupMenu();
            bar(m, vec![(7, "", "Cut"), (8, "", "Copy")]);
            item(m, 9, "", "Open", false);
            HOT.set(Some(1));
            assert_eq!(picked(ROW_ID as i32), 8);
            assert_eq!(picked(9), 9);
            assert_eq!(picked(ROW_ID as i32), 0, "the row is gone with its menu");
            DestroyMenu(m);
            ITEMS.with_borrow_mut(Vec::clear);
        }
        assert_eq!([step(0, 5, false), step(4, 5, true), step(1, 5, true)], [4, 0, 2]);
    }

    #[test]
    fn the_buttons_fill_the_row() {
        crate::ui::set_dpi(96);
        let r = RECT { left: 0, top: 0, right: 301, bottom: 52 };
        let cells: Vec<_> = (0..5).map(|i| cell(r, i, 5)).collect();
        assert_eq!((cells[0].left, cells[4].right), (4, 297));
        assert!(cells.windows(2).all(|c| c[0].right == c[1].left));
    }
}
