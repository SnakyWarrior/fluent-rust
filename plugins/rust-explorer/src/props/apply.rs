//! Writes the changes of the window: attributes, the mark of a download, a shortcut, the name of a drive, and last a new name.
use super::{facts::{Facts, What, zone}, link::Link, *};
use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_READONLY, SetFileAttributesW, SetVolumeLabelW};

/// What the user changed; None: left as it was.
#[derive(Default, Clone, PartialEq, Debug)]
pub(super) struct Changes { pub(super) name: Option<String>, pub(super) flags: [Option<bool>; 2], pub(super) unblock: bool, pub(super) link: Option<Link>, pub(super) drive: [Option<bool>; 2], pub(super) deep: bool }

impl Changes {
    pub(super) fn none(&self) -> bool { *self == Self { deep: self.deep, ..Self::default() } }
}

/// `attrs` with read-only and hidden set or cleared where asked. 0 would mean "none given": Windows wants NORMAL then.
fn with_flags(attrs: u32, flags: [Option<bool>; 2]) -> u32 {
    let a = [FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_HIDDEN].into_iter().zip(flags).fold(attrs & !FILE_ATTRIBUTE_NORMAL, |a, (bit, on)| match on {
        Some(true) => a | bit,
        Some(false) => a & !bit,
        None => a,
    });
    if a == 0 { FILE_ATTRIBUTE_NORMAL } else { a }
}

fn set_flags(path: &Path, flags: [Option<bool>; 2], deep: bool) -> std::io::Result<()> {
    let m = fs::symlink_metadata(path)?;
    let (old, new) = (m.file_attributes(), with_flags(m.file_attributes(), flags));
    if old != new && unsafe { SetFileAttributesW(w(&path.to_string_lossy()).as_ptr(), new) } == 0 { return Err(std::io::Error::last_os_error()); }
    if deep && m.is_dir() && !m.is_symlink() {
        for e in fs::read_dir(path)? { set_flags(&e?.path(), flags, true)?; }
    }
    Ok(())
}

/// The paths after the changes, or what went wrong. What was done before a failure stays done.
pub(super) fn apply(h: HWND, paths: &[PathBuf], facts: &Facts, c: &Changes) -> Result<Vec<PathBuf>, String> {
    let failed = |p: &Path, e: std::io::Error| format!("{}\n\n{e}", p.display());
    for p in paths {
        if c.unblock && let Err(e) = fs::remove_file(zone(p)) && e.kind() != std::io::ErrorKind::NotFound { return Err(failed(p, e)); }
        if let Some(l) = &c.link { link::save(p, l)?; }
        if c.flags != [None; 2] { set_flags(p, c.flags, c.deep).map_err(|e| failed(p, e))?; }
    }
    // Windows asks for an administrator; a "no" there leaves the drive as it is, and the window shows that
    for (on, set) in c.drive.into_iter().zip([disk::compress, disk::index]) { if let Some(on) = on && !set(h, &paths[0], on) { return Err(texts::needs_admin().into()); } }
    let Some(name) = &c.name else { return Ok(paths.to_vec()) };
    let one = &paths[0];
    if facts.what == What::Drive {
        if unsafe { SetVolumeLabelW(w(&one.to_string_lossy()).as_ptr(), w(name).as_ptr()) } == 0 { return Err(failed(one, std::io::Error::last_os_error())); }
        return Ok(paths.to_vec());
    }
    let new = exact::rename_in_place(one, name).map_err(|e| failed(one, e))?;
    Ok(vec![one.with_file_name(new)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_flags_that_were_changed_move() {
        assert_eq!(with_flags(0x20, [Some(true), None]), 0x21);
        assert_eq!(with_flags(0x23, [Some(false), None]), 0x22);
        assert_eq!(with_flags(0x02, [None, Some(false)]), 0x80, "nothing left: NORMAL");
        assert_eq!(with_flags(0x80, [None, Some(true)]), 0x02);
    }

    #[test]
    fn a_change_reaches_the_file_and_a_taken_name_is_refused() {
        let dir = env::temp_dir().join(format!("winrust-apply-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a.txt"), dir.join("b.txt"));
        fs::write(&a, "a").unwrap();
        fs::write(&b, "b").unwrap();
        let facts = facts::read(std::slice::from_ref(&a));
        let go = |c: Changes| apply(ptr::null_mut(), std::slice::from_ref(&a), &facts, &c);
        go(Changes { flags: [Some(true), None], ..Changes::default() }).unwrap();
        assert!(fs::metadata(&a).unwrap().permissions().readonly());
        go(Changes { flags: [Some(false), None], ..Changes::default() }).unwrap();
        assert!(go(Changes { name: Some("b.txt".into()), ..Changes::default() }).is_err());
        assert_eq!(fs::read(&b).unwrap(), b"b", "the other file is untouched");
        assert_eq!(go(Changes { name: Some("c.txt".into()), ..Changes::default() }).unwrap(), [dir.join("c.txt")]);
        fs::remove_dir_all(&dir).unwrap();
    }
}
