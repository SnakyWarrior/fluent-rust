//! Window icons that follow the style and the chosen variant (A, B, C; %ProgramData%\WinRust\icons.txt). Each program
//! carries them as resources `id * 100 + variant * 10 + look`, drawn by scripts/make-icons.mjs (C is the Fluent set); `id` is its plain icon's.
use crate::style::{Style, style};
use std::{path::{Path, PathBuf}, sync::Mutex};
use windows_sys::Win32::{
    Foundation::HWND,
    System::LibraryLoader::GetModuleHandleW,
    UI::Shell::SHDefExtractIconW,
    UI::WindowsAndMessaging::{GetSystemMetrics, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_SHARED, LoadImageW, SM_CXICON, SM_CXSMICON, SendMessageW, WM_GETICON, WM_SETICON},
};

pub mod native;

pub fn file() -> Option<PathBuf> {
    crate::style::data_file("icons.txt")
}

fn parse(s: &str) -> u8 {
    match s.trim() {
        "a" => 0,
        "b" => 1,
        _ => 2,
    }
}

/// 0 = A, 1 = B, 2 = C (the default, as the exe icons are).
pub fn variant() -> u8 {
    parse(&crate::style::read_file("icons.txt").unwrap_or_default())
}

/// The caller announces it with `style::broadcast()`.
pub fn try_set_variant(v: u8) -> std::io::Result<()> {
    crate::style::write_file("icons.txt", ["a", "b", "c"][v.min(2) as usize])
}

pub fn set_variant(v: u8) {
    let _ = try_set_variant(v);
}

/// What Settings offers as "App icons": 0-2 the variants, 3 Windows' own.
pub fn choice() -> u8 { if native::on() { 3 } else { variant() } }

/// The caller announces it with `style::broadcast()`.
pub fn try_set_choice(v: u8) -> std::io::Result<()> {
    native::choose(v == 3)?;
    if v < 3 { try_set_variant(v) } else { Ok(()) }
}

/// The resource of the blue folder in rust-explorer.exe.
pub const BLUE_FOLDER: u16 = 90;

/// Fluent Explorer's picture on its windows, its pin and its Start entry (%ProgramData%\WinRust\explorer-icon.txt):
/// 0 WinRust's folder, 1 the blue folder it had before, 2 Windows' own Explorer. As it comes it goes with the other icons.
pub fn explorer_look() -> u8 {
    crate::style::read_file("explorer-icon.txt").and_then(|s| s.trim().parse().ok()).filter(|&v| v <= 2).unwrap_or(if native::on() { 2 } else { 0 })
}

/// The caller announces it with `style::broadcast()`.
pub fn try_set_explorer_look(v: u8) -> std::io::Result<()> {
    crate::style::write_file("explorer-icon.txt", &v.min(2).to_string())
}

/// The file and icon index of Fluent Explorer's picture (`exe`) when another than WinRust's is chosen; None for WinRust's.
pub fn explorer_source(exe: &str) -> Option<(String, i32)> {
    source_of(explorer_look(), exe)
}

fn source_of(look: u8, exe: &str) -> Option<(String, i32)> {
    match look {
        1 => Some((exe.to_string(), -i32::from(BLUE_FOLDER))),
        2 => Some((format!(r"{}\explorer.exe", std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())), 0)),
        _ => None,
    }
}

/// `apply(hwnd, 1)` for Fluent Explorer's own windows, with the picture `explorer_look` chose.
pub fn apply_explorer(hwnd: HWND) {
    let exe = std::env::current_exe().unwrap_or_default().to_string_lossy().into_owned();
    let Some((file, index)) = explorer_source(&exe) else { return apply_own(hwnd, 1) };
    if !apply_from(hwnd, &file, index) { apply_own(hwnd, 1) }
}

/// The file and icon index `exe` shows when it is one of our programs and another picture than its own is chosen.
pub fn chosen_source(exe: &str) -> Option<(String, i32)> {
    let path = Path::new(exe);
    let name = path.file_name()?.to_str()?.to_ascii_lowercase();
    if matches!(name.as_str(), "rust-explorer.exe" | "rs-files.exe") { return explorer_source(exe); }
    if name == "wintools.exe" { return None; } // many tools: their windows and shortcuts name the right one
    native::file(path, 1).map(|f| (f.display().to_string(), 0))
}

/// Where the picture of the running program's `id` is: Windows' own, or the resource for the style.
pub fn source(id: u16) -> Option<(String, i32)> {
    let exe = std::env::current_exe().ok()?;
    Some(native::file(&exe, id).map_or_else(|| (exe.display().to_string(), -i32::from(resource(id))), |f| (f.display().to_string(), 0)))
}

/// False: there is no such picture.
fn apply_from(hwnd: HWND, file: &str, index: i32) -> bool {
    // (picture, size, icon) of the last two looked up: a window keeps the handles it was given, so they are never destroyed
    static LAST: Mutex<[(String, i32, isize); 2]> = Mutex::new([const { (String::new(), 0, 0) }; 2]);
    let name = format!("{file},{index}");
    for (slot, (which, metric)) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)].into_iter().enumerate() {
        unsafe {
            let size = GetSystemMetrics(metric);
            let Ok(mut last) = LAST.lock() else { return false };
            if last[slot].0 != name || last[slot].1 != size {
                let path: Vec<u16> = file.encode_utf16().chain([0]).collect();
                let mut icon = std::ptr::null_mut();
                if SHDefExtractIconW(path.as_ptr(), index, 0, &mut icon, std::ptr::null_mut(), size as u32 & 0xFFFF) != 0 || icon.is_null() { return false; }
                last[slot] = (name.clone(), size, icon as isize);
            }
            SendMessageW(hwnd, WM_SETICON, which as usize, last[slot].2);
        }
    }
    true
}

// the order of LOOKS in scripts/make-icons.mjs
fn look(s: Style, light: bool) -> u16 {
    match s {
        Style::Normal | Style::Dock | Style::Mac | Style::Win11Light | Style::Win11Dark | Style::Sakura | Style::Lagoon => light as u16,
        Style::Terminal => 2,
        Style::Tiling => 3,
        Style::Road => 4,
        Style::Ruby => 5,
        Style::Win98 => 6,
        Style::Win7 | Style::Win7Dark => 7,
    }
}

/// The icon resource of program `id` for the current style and variant.
pub fn resource(id: u16) -> u16 {
    let s = style();
    id * 100 + variant() as u16 * 10 + look(s, s.light())
}

/// Gives `hwnd` the icon of program `id` for the current style and variant. Call it once the window exists and on
/// every `style::msg()`; a program without these resources keeps the icon it has.
pub fn apply(hwnd: HWND, id: u16) {
    let native = std::env::current_exe().ok().and_then(|exe| native::file(&exe, id));
    if !native.is_some_and(|f| apply_from(hwnd, &f.display().to_string(), 0)) { apply_own(hwnd, id) }
}

fn apply_own(hwnd: HWND, id: u16) {
    let res = resource(id);
    unsafe {
        for (which, metric) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
            let size = GetSystemMetrics(metric);
            let icon = LoadImageW(GetModuleHandleW(std::ptr::null()), res as usize as *const u16, IMAGE_ICON, size, size, LR_SHARED);
            if !icon.is_null() && SendMessageW(hwnd, WM_GETICON, which as usize, 0) != icon as isize {
                SendMessageW(hwnd, WM_SETICON, which as usize, icon as isize);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::ALL;

    #[test]
    fn every_style_has_a_drawn_look() {
        assert_eq!((parse("a\r\n"), parse("b"), parse(""), parse("x")), (0, 1, 2, 2));
        for s in ALL {
            assert!(look(s, false) < 8 && look(s, true) < 8);
        }
    }
}
