//! What Windows asks before a rename, asked in our own window: another extension, a name that is taken, a file in use.
use super::super::copy_sink::held;
use std::{ffi::c_void, fs, path::Path};
use windows_sys::Win32::UI::WindowsAndMessaging::{IDNO, IDRETRY, IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_RETRYCANCEL, MB_SETFOREGROUND, MB_YESNO, MESSAGEBOX_STYLE};
use winrust_common::{kit::wide, t, tf};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Taken { No, Merge, Other(String) }

/// What stands at the new name, and the name it could have instead.
pub(super) fn taken(from: &Path, new: &str) -> Taken {
    let to = from.with_file_name(new);
    let Ok(there) = fs::symlink_metadata(&to) else { return Taken::No };
    if crate::jobs::is_itself(from, &to) { return Taken::No; }
    let dir = fs::symlink_metadata(from).is_ok_and(|m| m.is_dir());
    if dir && there.is_dir() { return Taken::Merge; }
    let free = crate::jobs::free_name(to.parent().unwrap_or(from), new, dir);
    Taken::Other(free.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
}

/// Whether the file loses the extension that says what opens it.
pub(super) fn loses_extension(from: &Path, new: &str) -> bool {
    let ext = |p: &Path| p.extension().map(|e| e.to_string_lossy().to_lowercase());
    fs::symlink_metadata(from).is_ok_and(|m| m.is_file()) && ext(from).is_some_and(|old| ext(Path::new(new)) != Some(old))
}

fn ask(h: *mut c_void, text: &str, flags: MESSAGEBOX_STYLE) -> i32 {
    let title = t!("Переименование", "Rename");
    unsafe { winrust_common::ask::MessageBoxW(h, wide(text).as_ptr(), wide(title).as_ptr(), flags | MB_ICONWARNING | MB_SETFOREGROUND) }
}

/// The name to give, once everything was asked. None: leave it.
pub(super) fn settle(h: *mut c_void, from: &Path, new: &str, warn_extension: bool) -> Option<String> {
    if warn_extension && loses_extension(from, new)
        && ask(h, t!("После смены расширения файл может перестать открываться. Изменить его?", "If you change a file name extension, the file might become unusable. Are you sure you want to change it?"), MB_YESNO | MB_DEFBUTTON2) != IDYES { return None; }
    let name = match taken(from, new) {
        Taken::No => new.to_string(),
        Taken::Merge => {
            let q = tf!("Папка «{}» уже существует. Объединить папки?", "There is already a folder named \"{}\". Do you want to merge the folders?", new);
            if ask(h, &q, MB_YESNO | MB_DEFBUTTON2) != IDYES { return None; }
            new.to_string()
        }
        Taken::Other(free) => {
            let q = tf!("Имя «{}» уже занято. Назвать «{}»?", "There is already a file with the name \"{}\". Do you want to use the name \"{}\"?", new, free);
            if ask(h, &q, MB_YESNO) == IDNO { return None; }
            free
        }
    };
    let file = fs::symlink_metadata(from).is_ok_and(|m| m.is_file());
    while file && held(from, true) {
        let q = tf!("Файл «{}» открыт в другой программе. Закройте его и повторите попытку.", "\"{}\" is open in another program. Close it and try again.", from.file_name().unwrap_or_default().to_string_lossy());
        if ask(h, &q, MB_RETRYCANCEL) != IDRETRY { return None; }
    }
    Some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_taken_name_gets_a_free_one_and_folders_can_merge() {
        let d = std::env::temp_dir().join(format!("rx-before-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        for p in ["one", "two"] { fs::create_dir_all(d.join(p)).unwrap(); }
        for p in ["a.txt", "b.txt"] { fs::write(d.join(p), p).unwrap(); }
        assert_eq!(taken(&d.join("b.txt"), "a.txt"), Taken::Other("a (2).txt".into()));
        assert_eq!(taken(&d.join("b.txt"), "B.TXT"), Taken::No, "only the case changes");
        assert_eq!(taken(&d.join("b.txt"), "c.txt"), Taken::No);
        assert_eq!(taken(&d.join("one"), "two"), Taken::Merge);
        assert_eq!(taken(&d.join("one"), "a.txt"), Taken::Other("a.txt (2)".into()));
        assert!(loses_extension(&d.join("a.txt"), "a.md") && loses_extension(&d.join("a.txt"), "a"));
        assert!(!loses_extension(&d.join("a.txt"), "z.TXT") && !loses_extension(&d.join("one"), "one.old"));
        let open = fs::File::options().read(true).open(d.join("a.txt")).unwrap();
        assert!(!held(&d.join("a.txt"), false), "others may read it too");
        drop(open);
        let _ = fs::remove_dir_all(&d);
    }
}
