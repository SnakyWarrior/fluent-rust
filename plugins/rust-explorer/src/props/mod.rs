//! Properties of files, folders and drives as a Windows 11 window, in place of Windows' old sheet: name, facts, attributes,
//! a shortcut's target and Windows' own list of details. who may use it, sharing, earlier versions, and a drive's tools. Only changing the rights stays with Windows' sheet. Each window has a thread of its own, so the folder window keeps working.
use crate::*;
mod access;
mod apply;
mod disk;
mod facts;
mod link;
mod pages;
mod share;
mod size;
mod texts;
mod versions;
mod window;

/// Whether `path` is an item of a disk that our window can describe.
fn ours(path: &Path) -> bool {
    let s = path.to_string_lossy();
    !s.starts_with("::") && !s.starts_with("shell:") && !is_bin(path) && !sh::is_portable(&path.to_path_buf()) && path.is_absolute() && fs::symlink_metadata(path).is_ok()
}

/// Opens the window; false when these are not items of a disk.
pub(crate) fn open(paths: &[PathBuf]) -> bool {
    if paths.is_empty() || !paths.iter().all(|p| ours(p)) { return false; }
    let paths = paths.to_vec();
    std::thread::spawn(move || {
        sh::init(); // COM for shortcuts, details and the program list
        window::run(paths);
    });
    true
}

/// `rust-explorer --properties <item>...`: the window alone, until it is closed.
pub(crate) fn run_alone(paths: Vec<PathBuf>) {
    if paths.is_empty() || !paths.iter().all(|p| ours(p)) { return; }
    sh::init();
    window::run(paths);
}
