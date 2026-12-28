//! The controls of a tool in the picked style.
use super::{boxed::edge_proc, paint::header_proc};
use super::*;

pub(super) unsafe extern "system" fn style_child(h: HWND, _: LPARAM) -> i32 {
    let p = pal();
    let mut name = [0u16; 64];
    unsafe { GetClassNameW(h, name.as_mut_ptr(), 64) };
    let class = from_w(&name).to_ascii_lowercase();
    let theme = match (class.as_str(), style::style().light()) {
        ("edit" | "combobox", false) => "DarkMode_CFD",
        (_, false) => "DarkMode_Explorer",
        _ => "Explorer",
    };
    // a box of several lines has a scroll bar, which stays white in DarkMode_CFD
    let many = class == "edit" && unsafe { GetWindowLongW(h, GWL_STYLE) } & ES_MULTILINE != 0;
    let theme = if many && theme == "DarkMode_CFD" { "DarkMode_Explorer" } else { theme };
    unsafe { SetWindowTheme(h, w(theme).as_ptr(), null()) };
    let boxed = matches!(class.as_str(), "edit" | "syslistview32" | "systreeview32") && style::style().is_win11();
    if many || boxed || class == "listbox" {
        unsafe { SetWindowSubclass(h, Some(edge_proc), 3, many as usize) };
    }
    let scrolls = boxed && (many || class != "edit") || matches!(class.as_str(), "listbox" | "richedit50w") && style::style().is_win11();
    if scrolls { winrust_common::kit::bars::dress_bars(h) } else { winrust_common::kit::bars::undress_bars(h) }
    if style::style().is_win11() && fluent(h, &class, many) { return 1; }
    match class.as_str() {
        "richedit50w" => colour(h),
        "syslistview32" => {
            send(h, LVM_SETBKCOLOR, 0, p.bg as isize);
            send(h, LVM_SETTEXTBKCOLOR, 0, p.bg as isize);
            send(h, LVM_SETTEXTCOLOR, 0, p.text as isize);
            unsafe { SetWindowSubclass(h, Some(header_proc), 2, 0) };
        }
        "systreeview32" => {
            send(h, TVM_SETBKCOLOR, 0, p.bg as isize);
            send(h, TVM_SETTEXTCOLOR, 0, p.text as isize);
        }
        _ => {}
    }
    1
}
/// The controls as WinUI draws them (`winrust_common::kit`); false: this one keeps the common way.
fn fluent(h: HWND, class: &str, many: bool) -> bool {
    match class {
        "syslistview32" => {
            winrust_common::kit::dress_list(h, pal().bg);
            unsafe { SetWindowSubclass(h, Some(header_proc), 2, 0) };
        }
        // the calculator's display is no field to fill in
        "edit" if !many && unsafe { GetWindowLongW(h, GWL_STYLE) } & ES_RIGHT == 0 => winrust_common::kit::dress_edit(h),
        "combobox" => winrust_common::kit::dress_combo(h, px(32)),
        "systreeview32" => {
            let old = unsafe { GetWindowLongW(h, GWL_STYLE) };
            unsafe { SetWindowLongW(h, GWL_STYLE, old & !(TVS_HASLINES as i32) | TVS_FULLROWSELECT as i32) };
            send(h, TVM_SETITEMHEIGHT, px(28) as usize, 0);
            return false;
        }
        _ => return false,
    }
    true
}
