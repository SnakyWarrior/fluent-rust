//! The folders under the drives in the left pane of the Windows 11 layout: an arrow opens a drive or a folder in place.
use super::*;
use super::nav_pins::NAV;
use std::sync::Mutex;

/// The glyph of a row in the tree also says whether an arrow stands before it.
const FOLDER: &str = "\u{E8B7}";
const LEAF: &str = "\u{E8D5}";

/// A folder and whether it has folders of its own.
type Child = (PathBuf, bool);

thread_local! { static OPEN: RefCell<HashMap<PathBuf, Vec<Child>>> = RefCell::new(HashMap::new()); }
/// Read by the workers, not taken by the pane yet.
static FOUND: Mutex<Vec<(PathBuf, Vec<Child>)>> = Mutex::new(Vec::new());

/// The rows of the open folders below `dir`, each right after its parent.
pub(super) fn rows(dir: &Path, out: &mut Vec<NavItem>) {
    OPEN.with_borrow(|open| push(open, dir, out));
}

fn push(open: &HashMap<PathBuf, Vec<Child>>, dir: &Path, out: &mut Vec<NavItem>) {
    for (path, inner) in open.get(dir).into_iter().flatten() {
        let title = path.file_name().map_or_else(|| path.to_string_lossy().trim_matches('\\').to_owned(), |n| n.to_string_lossy().into_owned());
        out.push(NavItem { title, path: path.clone(), glyph: if *inner { FOLDER } else { LEAF }, cap: None, sec: None });
        if *inner { push(open, path, out); }
    }
}

/// How far a row stands in from This PC: a drive one step, a folder on it two.
pub(super) fn depth(it: &NavItem) -> i32 {
    if it.glyph != FOLDER && it.glyph != LEAF { return i32::from(is_drive(it)); }
    let steps = it.path.components().count() as i32;
    // a place of its own stands where This PC does; a computer of the network one step below Network
    if it.path.to_string_lossy().starts_with(r"\\") { 1 } else { steps - win11_quick::place_of(&it.path, true).map_or(1, |p| p.path.components().count() as i32) }
}

fn is_drive(it: &NavItem) -> bool { it.glyph == win11_side::DRIVE_GLYPH }

/// The row's arrow: open or not; None for a row without one. A network drive has none: reading it could wait for the network.
pub(super) fn arrow(it: &NavItem) -> Option<bool> {
    let local = is_drive(it) && DRIVES.with_borrow(|d| d.iter().any(|d| Path::new(&d.root) == it.path && d.icon != SIID_DRIVENET));
    (local || it.glyph == FOLDER || it.glyph == win11_quick::PLACE && it.path.is_absolute() || crate::is_network(&it.path)).then(|| OPEN.with_borrow(|o| o.contains_key(&it.path)))
}

/// A press at `x` on row `i`: true when it was on the arrow, which opens or closes the row.
pub(super) fn press(i: usize, x: i32) -> bool {
    if !win11::enabled() { return false; }
    let Some((path, open)) = NAV.with_borrow(|n| n.get(i).filter(|it| (0..sc(28)).contains(&(x - sc(8) * depth(it)))).and_then(|it| Some((it.path.clone(), arrow(it)?)))) else { return false };
    if open { OPEN.with_borrow_mut(|o| o.remove(&path)); nav_refresh(); } else { read(vec![path]); }
    true
}

/// Reads the open folders again (F5).
pub fn reread() {
    let open: Vec<_> = OPEN.with_borrow(|o| o.keys().cloned().collect());
    if !open.is_empty() { read(open); }
}

fn read(dirs: Vec<PathBuf>) {
    let main = unsafe { GetParent(NAVWND.get() as HWND) } as usize; // HWND is not Send
    std::thread::spawn(move || {
        for dir in dirs {
            let found = folders(&dir);
            FOUND.lock().unwrap_or_else(|e| e.into_inner()).push((dir, found));
        }
        unsafe { PostMessageW(main as HWND, crate::wm::WM_UI, 34, 0) };
    });
}

/// The workers are done: show what they read.
pub fn take() {
    let found = std::mem::take(&mut *FOUND.lock().unwrap_or_else(|e| e.into_inner()));
    OPEN.with_borrow_mut(|o| o.extend(found));
    nav_refresh();
}

fn folders(dir: &Path) -> Vec<Child> {
    if crate::is_network(dir) { return crate::computers().unwrap_or_default().into_iter().map(|c| (c.into(), false)).collect(); }
    let mut v: Vec<_> = subfolders(dir).map(|p| { let inner = subfolders(&p).next().is_some(); (p, inner) }).collect();
    v.sort_by_cached_key(|(p, _)| p.to_string_lossy().to_lowercase());
    v
}

fn subfolders(dir: &Path) -> impl Iterator<Item = PathBuf> {
    use std::os::windows::fs::MetadataExt;
    let (hidden, system) = (crate::SHOW_HIDDEN.load(Relaxed), crate::SHOW_SYSTEM.load(Relaxed));
    fs::read_dir(dir).into_iter().flatten().flatten()
        .filter(move |e| e.metadata().is_ok_and(|m| m.is_dir() && !crate::concealed(m.file_attributes(), hidden, system)))
        .map(|e| e.path())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_open_folder_s_rows_follow_it() {
        let root = env::temp_dir().join(format!("rust-explorer-tree-{}", std::process::id()));
        fs::create_dir_all(root.join(r"b\inner")).unwrap();
        fs::create_dir_all(root.join("A")).unwrap();
        fs::write(root.join("file.txt"), "").unwrap();
        let found = folders(&root);
        assert_eq!(found, [(root.join("A"), false), (root.join("b"), true)]);
        let mut open = HashMap::from([(root.clone(), found), (root.join("b"), folders(&root.join("b")))]);
        let titles = |open: &_| { let mut v = vec![]; push(open, &root, &mut v); v.into_iter().map(|it| it.title).collect::<Vec<_>>() };
        assert_eq!(titles(&open), ["A", "b", "inner"]);
        open.remove(&root.join("b"));
        assert_eq!(titles(&open), ["A", "b"]);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn folders_stand_in_from_their_drive() {
        let row = |path: &str, glyph| NavItem { title: String::new(), path: path.into(), glyph, cap: None, sec: None };
        assert_eq!([row(r"C:\", win11_side::DRIVE_GLYPH), row(r"C:\a", FOLDER), row(r"C:\a\b", LEAF), row(THIS_PC, "\u{E7F4}")].map(|r| depth(&r)), [1, 2, 3, 0]);
    }
}
