//! What the window tells about the chosen items, read once when it opens.
use super::{link::Link, texts::*, *};
use windows_sys::Win32::{
    Globalization::*,
    Storage::FileSystem::*,
    UI::Shell::{ASSOCF_INIT_IGNOREUNKNOWN, ASSOCF_NONE, ASSOCSTR_FRIENDLYAPPNAME, AssocQueryStringW, SHFILEINFOW, SHGFI_DISPLAYNAME, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_TYPENAME, SHGetFileInfoW, StrFormatByteSizeW},
    UI::WindowsAndMessaging::HICON,
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum What { File, Folder, Drive, Many }

pub(super) struct Facts {
    pub(super) what: What,
    pub(super) name: String,
    /// Cards of (caption, value).
    pub(super) cards: Vec<Vec<(&'static str, String)>>,
    /// Read-only and hidden: None when the items differ.
    pub(super) flags: [Option<bool>; 2],
    pub(super) blocked: bool,
    pub(super) used: Option<(u64, u64)>, // of a drive: used, all
    pub(super) link: Option<Link>,
    /// Of a drive: new files are compressed (None: its file system cannot), their contents are searched.
    pub(super) drive_marks: Option<(Option<bool>, bool)>,
}

fn text(b: &[u16]) -> String { String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]) }

/// "1.23 MB (1,234,567 bytes)", in the user's number format.
pub(super) fn size_line(bytes: u64) -> String {
    let mut b = [0u16; 64];
    unsafe { StrFormatByteSizeW(bytes as i64, b.as_mut_ptr(), 64) };
    let mut sep = [0u16; 8];
    unsafe { GetLocaleInfoEx(ptr::null(), LOCALE_STHOUSAND, sep.as_mut_ptr(), 8) };
    format!("{} ({})", text(&b), bytes_text(&grouped(bytes, &text(&sep))))
}

fn grouped(n: u64, sep: &str) -> String {
    let s = n.to_string();
    s.char_indices().flat_map(|(i, c)| (i > 0 && (s.len() - i).is_multiple_of(3)).then_some(sep).into_iter().flat_map(str::chars).chain([c]).collect::<Vec<_>>()).collect()
}

/// Date and time as Windows' long format writes them.
pub(super) fn when(ft: u64) -> String {
    use windows_sys::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime}};
    if ft == 0 { return String::new(); }
    let f = FILETIME { dwLowDateTime: ft as u32, dwHighDateTime: (ft >> 32) as u32 };
    unsafe {
        let (mut u, mut l): (SYSTEMTIME, SYSTEMTIME) = (std::mem::zeroed(), std::mem::zeroed());
        if FileTimeToSystemTime(&f, &mut u) == 0 || SystemTimeToTzSpecificLocalTime(ptr::null(), &u, &mut l) == 0 { return String::new(); }
        let (mut d, mut t) = ([0u16; 128], [0u16; 64]);
        GetDateFormatEx(ptr::null(), DATE_LONGDATE, &l, ptr::null(), d.as_mut_ptr(), 128, ptr::null());
        GetTimeFormatEx(ptr::null(), 0, &l, ptr::null(), t.as_mut_ptr(), 64);
        format!("{}, {}", text(&d), text(&t))
    }
}

/// Windows' name for the type of a file, and its big icon.
fn shell_info(path: &Path) -> (String, HICON) {
    let mut i: SHFILEINFOW = unsafe { std::mem::zeroed() };
    unsafe { SHGetFileInfoW(w(&path.to_string_lossy()).as_ptr(), 0, &mut i, size_of::<SHFILEINFOW>() as u32, SHGFI_TYPENAME | SHGFI_ICON | SHGFI_LARGEICON) };
    (text(&i.szTypeName), i.hIcon)
}

/// What Windows calls a drive: "Local Disk (C:)".
pub(super) fn shown_name(path: &Path) -> Option<String> {
    let mut i: SHFILEINFOW = unsafe { std::mem::zeroed() };
    unsafe { SHGetFileInfoW(w(&path.to_string_lossy()).as_ptr(), 0, &mut i, size_of::<SHFILEINFOW>() as u32, SHGFI_DISPLAYNAME) };
    Some(text(&i.szDisplayName)).filter(|s| !s.is_empty())
}

/// The item's icon; the caller destroys it.
pub(super) fn icon(path: &Path) -> HICON { shell_info(path).1 }

fn kind(path: &Path) -> String {
    let (kind, icon) = shell_info(path);
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon(icon) };
    let dotted = path.extension().map(|e| format!(" (.{})", e.to_string_lossy())).filter(|_| path.is_file());
    kind + &dotted.unwrap_or_default()
}

/// The program that opens files like `path`.
pub(super) fn opens_with(path: &Path) -> Option<String> {
    let ext = w(&format!(".{}", path.extension()?.to_string_lossy()));
    let (mut b, mut n) = ([0u16; 260], 260);
    let hr = unsafe { AssocQueryStringW(ASSOCF_NONE | ASSOCF_INIT_IGNOREUNKNOWN, ASSOCSTR_FRIENDLYAPPNAME, ext.as_ptr(), ptr::null(), b.as_mut_ptr(), &mut n) };
    (hr >= 0).then(|| text(&b)).filter(|s| !s.is_empty())
}

/// The mark of a file that came from another computer.
pub(super) fn zone(path: &Path) -> PathBuf { PathBuf::from(format!("{}:Zone.Identifier", path.display())) }

/// Whether Windows warns before it opens the file: zone 3 is the internet, 4 a restricted site.
fn is_blocked(path: &Path) -> bool {
    fs::read_to_string(zone(path)).is_ok_and(|t| t.lines().any(|l| matches!(l.trim(), "ZoneId=3" | "ZoneId=4")))
}

/// The value all have, or None.
fn same<T: PartialEq>(mut v: impl Iterator<Item = T>) -> Option<T> {
    let first = v.next()?;
    v.all(|x| x == first).then_some(first)
}

fn volume(root: &Path) -> Facts {
    let r = w(&root.to_string_lossy());
    let (mut name, mut fs_name, mut free, mut all) = ([0u16; 64], [0u16; 64], 0u64, 0u64);
    let mut able = 0;
    let drive = unsafe {
        GetVolumeInformationW(r.as_ptr(), name.as_mut_ptr(), 64, ptr::null_mut(), ptr::null_mut(), &mut able, fs_name.as_mut_ptr(), 64);
        GetDiskFreeSpaceExW(r.as_ptr(), ptr::null_mut(), &mut all, &mut free);
        kind(root)
    };
    let used = all.saturating_sub(free);
    let marks = fs::metadata(root).map_or(0, |m| m.file_attributes());
    let can = able & 0x10 != 0; // FILE_FILE_COMPRESSION
    Facts {
        what: What::Drive, name: text(&name),
        cards: vec![vec![(kind_label(), drive), (file_system(), text(&fs_name))], vec![(used_label(), size_line(used)), (free_label(), size_line(free)), (capacity(), size_line(all))]],
        flags: [None; 2], blocked: false, used: (all > 0).then_some((used, all)), link: None,
        drive_marks: Some((can.then_some(marks & FILE_ATTRIBUTE_COMPRESSED != 0), marks & FILE_ATTRIBUTE_NOT_CONTENT_INDEXED == 0)),
    }
}

pub(super) fn read(paths: &[PathBuf]) -> Facts {
    let one = &paths[0];
    if paths.len() == 1 && one.parent().is_none() { return volume(one); }
    let attrs: Vec<u32> = paths.iter().map(|p| fs::symlink_metadata(p).map_or(0, |m| m.file_attributes())).collect();
    let flag = |bit: u32| same(attrs.iter().map(|a| a & bit != 0));
    let flags = [flag(FILE_ATTRIBUTE_READONLY), flag(FILE_ATTRIBUTE_HIDDEN)];
    let place = one.parent().unwrap_or(one).display().to_string();
    if paths.len() > 1 {
        let types = same(paths.iter().map(|p| kind(p))).unwrap_or_else(|| mixed().into());
        return Facts {
            what: What::Many, name: String::new(), cards: vec![vec![(kind_label(), types), (location(), place), (size_label(), String::new()), (on_disk(), String::new()), (contains(), String::new())]],
            flags, blocked: paths.iter().any(|p| is_blocked(p)), used: None, link: None, drive_marks: None,
        };
    }
    let m = fs::symlink_metadata(one).ok();
    let folder = m.as_ref().is_some_and(|m| m.is_dir());
    let mut first = vec![(kind_label(), kind(one))];
    if !folder && let Some(app) = opens_with(one) { first.push((opens_with_label(), app)); }
    first.extend([(location(), place), (size_label(), String::new()), (on_disk(), String::new())]);
    if folder { first.push((contains(), String::new())); }
    let times = m.map_or([0; 3], |m| [m.creation_time(), m.last_write_time(), m.last_access_time()]);
    let mut dates = vec![(created(), when(times[0]))];
    if !folder { dates.extend([(modified(), when(times[1])), (accessed(), when(times[2]))]); }
    Facts {
        what: if folder { What::Folder } else { What::File }, name: one.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        cards: vec![first, dates], flags, blocked: is_blocked(one), used: None, link: link::read(one), drive_marks: None,
    }
}

/// Windows' own list of what it knows about the file, by the names of the user's language.
pub(super) fn details(path: &Path) -> Vec<(String, String)> {
    use windows::{Win32::UI::Shell::{PropertiesSystem::*, SHCreateItemFromParsingName, IShellItem2}, core::HSTRING};
    let read = || unsafe {
        let item: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)?;
        let list: IPropertyDescriptionList = item.GetPropertyDescriptionList(&windows::Win32::Storage::EnhancedStorage::PKEY_PropList_FullDetails)?;
        let store: IPropertyStore = item.GetPropertyStore(GPS_BESTEFFORT)?;
        let mut out = vec![];
        for i in 0..list.GetCount()? {
            let d: IPropertyDescription = list.GetAt(i)?;
            let mut key = Default::default();
            if d.GetPropertyKey(&mut key).is_err() { continue; }
            let (Ok(v), Ok(name)) = (store.GetValue(&key), d.GetDisplayName()) else { continue };
            let label = crate::openwith::take(name);
            let Ok(shown) = d.FormatForDisplay(&v, PDFF_DEFAULT) else { continue };
            let shown = crate::openwith::take(shown);
            if !shown.trim().is_empty() && !out.iter().any(|(l, _)| *l == label) { out.push((label, shown)); }
        }
        windows::core::Result::Ok(out)
    };
    read().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_are_grouped_by_threes() {
        assert_eq!(["0", "999", "1,000", "1,234,567"].map(String::from), [0, 999, 1000, 1_234_567].map(|n| grouped(n, ",")));
    }

    #[test]
    fn items_that_differ_have_no_common_value() {
        assert_eq!((same([1, 1].into_iter()), same([1, 2].into_iter()), same(std::iter::empty::<i32>())), (Some(1), None, None));
    }

    #[test]
    fn a_file_from_the_internet_is_blocked_until_its_mark_goes() {
        let f = env::temp_dir().join(format!("winrust-zone-{}.txt", std::process::id()));
        fs::write(&f, "x").unwrap();
        assert!(!is_blocked(&f));
        if fs::write(zone(&f), "[ZoneTransfer]\r\nZoneId=3\r\n").is_ok() {
            assert!(is_blocked(&f));
            fs::remove_file(zone(&f)).unwrap();
            assert!(!is_blocked(&f) && f.exists());
        }
        fs::remove_file(&f).unwrap();
    }
}
