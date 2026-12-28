//! Windows' own icons on our programs. We ship none of them: the installer reads them from the PC's own files and apps
//! into %ProgramData%\WinRust\icons (`src/install/native_icons.rs`), one `<program>-<id>.ico` for each picture.
use std::path::{Path, PathBuf};

const CHOICE: &str = "native-icons.txt";

/// Where the pictures lie.
pub fn dir() -> Option<PathBuf> { crate::style::data_file("icons") }

/// Whether our programs show Windows' icons: they do in the Windows 11 styles until another set is chosen.
pub fn on() -> bool { wanted(crate::style::style().is_win11(), crate::style::read_file(CHOICE).as_deref()) }

fn wanted(win11: bool, choice: Option<&str>) -> bool { win11 && choice.map(str::trim) != Some("0") }

pub(super) fn choose(on: bool) -> std::io::Result<()> { crate::style::write_file(CHOICE, if on { "1" } else { "0" }) }

/// The name of the picture `id` of the program `exe`.
pub fn name(exe: &Path, id: u16) -> Option<String> { Some(format!("{}-{id}.ico", exe.file_stem()?.to_str()?.to_ascii_lowercase())) }

/// Windows' picture for `exe`, when it is wanted and there.
pub fn file(exe: &Path, id: u16) -> Option<PathBuf> {
    if !on() { return None; }
    dir().map(|d| d.join(name(exe, id).unwrap_or_default())).filter(|f| f.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_icons_are_for_its_styles_until_switched_off() {
        assert!(wanted(true, None) && wanted(true, Some("1")));
        assert!(!wanted(true, Some("0\r\n")) && !wanted(false, None));
        assert_eq!(name(Path::new(r"C:\x\WinTools.exe"), 3).as_deref(), Some("wintools-3.ico"));
    }
}
