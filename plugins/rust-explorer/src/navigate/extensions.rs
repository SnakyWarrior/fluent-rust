//! Windows' "File name extensions": what a row shows of a file's name while it is off.

use super::*;

/// `shown_name` of a file or folder, without the file's extension while Windows hides those of known types.
pub(crate) fn shown_row(name: &str, desktop: bool, dir: bool) -> String {
    let mut shown = shown_name(name, desktop);
    if let Some(ext) = hidden_ext(name, dir).filter(|e| shown.ends_with(*e)) { shown.truncate(shown.len() - ext.len() - 1); }
    shown
}

/// The extension of file `name` that is not shown: Windows' "File name extensions" is off and it knows the type.
pub(crate) fn hidden_ext(name: &str, dir: bool) -> Option<&str> {
    if dir || !ui::by_default() || !winrust_common::shell_opts::hide_extensions() { return None; }
    let p = std::path::Path::new(name);
    p.file_stem().filter(|s| !s.is_empty())?;
    p.extension()?.to_str().filter(|e| known_type(e))
}

/// Windows has the type `ext` in its registry and does not ask for its extension to be shown always.
fn known_type(ext: &str) -> bool {
    use winrust_common::reg;
    thread_local! { static KNOWN: std::cell::RefCell<std::collections::HashMap<String, bool>> = Default::default(); }
    let ext = ext.to_lowercase();
    if let Some(known) = KNOWN.with_borrow(|k| k.get(&ext).copied()) { return known; }
    let known = !ext.is_empty() && !ext.contains(' ') && reg::get_text(&format!(r"HKCR\.{ext}"), "")
        .is_some_and(|class| !class.is_empty() && !reg::exists(&format!(r"HKCR\{class}"), Some("AlwaysShowExt")));
    KNOWN.with_borrow_mut(|k| k.insert(ext, known));
    known
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_extensions_that_windows_knows_can_be_hidden() {
        assert!(super::known_type("TXT")); // part of every Windows
        assert!(!super::known_type("nosuchtype"));
        assert!(!super::known_type("5 final copy")); // "notes 1.5 final copy" has no extension
        assert_eq!(super::hidden_ext("folder.txt", true), None);
    }
}
