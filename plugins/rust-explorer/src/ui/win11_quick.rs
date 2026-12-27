//! What Explorer's left pane has besides the pins and the drives: the folders used often, and the places that programs add
//! to it (a linked phone, a cloud drive). Both are Windows' own lists, so both panes show the same.
use super::*;
use std::sync::{Mutex, atomic::AtomicBool};
use winrust_common::reg;

pub(super) const PLACE: &str = "\u{E8EA}";
pub(super) const OFTEN: &str = "\u{E838}";
const ONEDRIVE_CLSID: &str = "{018D5C66-4533-4307-9B53-224DE2ED1FE6}"; // has a row of its own

/// Folders of Windows' Quick access as last read, pinned ones included.
static FOUND: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static READING: AtomicBool = AtomicBool::new(false);

/// The rows after the pins: folders used often. Reads the list again on a thread of its own and tells the window when it changed.
pub(super) fn often(pins: &[NavItem]) -> Vec<NavItem> {
    refresh();
    let found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    unpinned(&found, pins)
}

fn unpinned(found: &[PathBuf], pins: &[NavItem]) -> Vec<NavItem> {
    found.iter().filter(|p| !pins.iter().any(|i| pins::same_path(&i.path, p)))
        .map(|p| NavItem { title: crate::label(p), path: p.clone(), glyph: OFTEN, cap: None, sec: None }).collect()
}

fn refresh() {
    let main = unsafe { GetParent(NAVWND.get() as HWND) } as usize; // HWND is not Send
    if main == 0 || READING.swap(true, Relaxed) { return; }
    std::thread::spawn(move || {
        let new = read().unwrap_or_default();
        let changed = { let mut old = FOUND.lock().unwrap_or_else(|e| e.into_inner()); let c = *old != new; *old = new; c };
        READING.store(false, Relaxed);
        if changed { unsafe { PostMessageW(main as HWND, crate::wm::WM_UI, 35, 0) }; }
    });
}

/// The folders Windows lists under Quick access; it leaves out the ones used often when its switch for them is off.
fn read() -> Option<Vec<PathBuf>> {
    use windows::Win32::{System::{Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize, IBindCtx}, SystemServices::{SFGAO_FOLDER, SFGAO_STREAM}},
        UI::Shell::{BHID_EnumItems, IEnumShellItems, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH}};
    let list = || unsafe {
        let name = w("shell:::{679f85cb-0220-4080-b29b-5540cc05aab6}");
        let place: IShellItem = SHCreateItemFromParsingName(windows::core::PCWSTR(name.as_ptr()), None::<&IBindCtx>).ok()?;
        let items: IEnumShellItems = place.BindToHandler(None::<&IBindCtx>, &BHID_EnumItems).ok()?;
        let mut out = vec![];
        loop {
            let (mut next, mut n) = ([None], 0);
            if items.Next(&mut next, Some(&mut n)).is_err() { break; }
            let Some(item) = next[0].take() else { break };
            // a .zip is a folder and a stream
            if item.GetAttributes(SFGAO_FOLDER | SFGAO_STREAM).is_ok_and(|a| a == SFGAO_FOLDER) && let Ok(p) = item.GetDisplayName(SIGDN_FILESYSPATH) {
                out.push(PathBuf::from(crate::wstr(p.0)));
                CoTaskMemFree(Some(p.0 as *const _));
            }
        }
        Some(out)
    };
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let found = list();
    if com { unsafe { CoUninitialize() }; }
    found
}

/// A place a program added to the pane: its name, its folder and its class, whose icon it has.
#[derive(Clone)]
pub(super) struct Place { pub(super) name: String, pub(super) path: PathBuf, pub(super) clsid: String }

static PLACES: Mutex<Vec<Place>> = Mutex::new(Vec::new());

pub(super) fn places() -> Vec<NavItem> {
    let mut v: Vec<(u32, Place)> = reg::subkeys(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Desktop\NameSpace").into_iter()
        .filter(|id| !id.eq_ignore_ascii_case(ONEDRIVE_CLSID)).filter_map(|clsid| {
            let key = format!(r"HKCU\Software\Classes\CLSID\{clsid}");
            if reg::get_dword(&key, "System.IsPinnedToNameSpaceTree") != Some(1) { return None; }
            let path = PathBuf::from(reg::get_text(&format!(r"{key}\Instance\InitPropertyBag"), "TargetFolderPath")?);
            let name = reg::get_text(&key, "").filter(|n| !n.is_empty()).unwrap_or_else(|| crate::label(&path));
            path.is_absolute().then(|| (reg::get_dword(&key, "SortOrderIndex").unwrap_or(u32::MAX), Place { name, path, clsid }))
        }).collect();
    v.sort_by_key(|p| p.0);
    let v: Vec<Place> = v.into_iter().map(|p| p.1).collect();
    let rows = v.iter().map(|p| NavItem { title: p.name.clone(), path: p.path.clone(), glyph: PLACE, cap: None, sec: None }).collect();
    *PLACES.lock().unwrap_or_else(|e| e.into_inner()) = v;
    rows
}

/// The place whose folder is `path`, or that `path` lies in.
pub(super) fn place_of(path: &Path, inside: bool) -> Option<Place> {
    PLACES.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|p| if inside { path.starts_with(&p.path) } else { path == p.path }).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pinned_folder_is_not_listed_twice() {
        let pin = NavItem { title: String::new(), path: r"C:\Users\me\Downloads".into(), glyph: "", cap: None, sec: None };
        let rows = unpinned(&[r"c:\users\me\downloads".into(), r"C:\work\PDF".into()], &[pin]);
        assert_eq!(rows.iter().map(|r| r.title.as_str()).collect::<Vec<_>>(), ["PDF"]);
    }
}
