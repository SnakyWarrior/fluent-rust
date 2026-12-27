//! How much the chosen folders hold, counted on a thread of its own while the window is open.
use super::*;
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::Relaxed}};
use windows_sys::Win32::{Foundation::GetLastError, Storage::FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT, GetCompressedFileSizeW, GetDiskFreeSpaceW, INVALID_FILE_SIZE}};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(super) struct Totals { pub(super) bytes: u64, pub(super) on_disk: u64, pub(super) files: u64, pub(super) folders: u64, pub(super) done: bool }

/// `bytes` rounded up to whole clusters.
pub(super) fn clusters(bytes: u64, cluster: u64) -> u64 { if cluster == 0 { bytes } else { bytes.div_ceil(cluster) * cluster } }

fn cluster_of(path: &Path) -> u64 {
    let root: PathBuf = path.ancestors().last().unwrap_or(path).into();
    let (mut sectors, mut bytes, mut a, mut b) = (0, 0, 0, 0);
    let ok = unsafe { GetDiskFreeSpaceW(w(&root.to_string_lossy()).as_ptr(), &mut sectors, &mut bytes, &mut a, &mut b) } != 0;
    if ok { sectors as u64 * bytes as u64 } else { 4096 }
}

/// What a file takes on the disk: less than its size when it is compressed, sparse or in the cloud only.
fn on_disk(path: &Path, size: u64, cluster: u64) -> u64 {
    let mut high = 0;
    let low = unsafe { GetCompressedFileSizeW(w(&path.to_string_lossy()).as_ptr(), &mut high) };
    if low == INVALID_FILE_SIZE && unsafe { GetLastError() } != 0 { return clusters(size, cluster); }
    clusters((high as u64) << 32 | low as u64, cluster)
}

pub(super) struct Count { pub(super) now: Arc<Mutex<Totals>>, stop: Arc<AtomicBool> }

impl Drop for Count { fn drop(&mut self) { self.stop.store(true, Relaxed); } }

pub(super) fn count(paths: &[PathBuf]) -> Count {
    let c = Count { now: Arc::default(), stop: Arc::default() };
    let (paths, now, stop) = (paths.to_vec(), c.now.clone(), c.stop.clone());
    std::thread::spawn(move || {
        let t = walk(&paths, &stop, |t| *now.lock().unwrap() = t);
        *now.lock().unwrap() = Totals { done: true, ..t };
    });
    c
}

/// Links to other folders are counted as folders and not entered, as Windows does.
fn walk(paths: &[PathBuf], stop: &AtomicBool, mut tell: impl FnMut(Totals)) -> Totals {
    let (mut t, mut todo, mut told) = (Totals::default(), vec![], std::time::Instant::now());
    let cluster = cluster_of(&paths[0]);
    let add = |t: &mut Totals, path: PathBuf, m: &fs::Metadata, top: bool, todo: &mut Vec<PathBuf>| {
        if m.is_dir() {
            if !top || paths.len() > 1 { t.folders += 1; }
            if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 || top { todo.push(path); }
        } else {
            t.files += 1;
            t.bytes += m.len();
            t.on_disk += on_disk(&path, m.len(), cluster);
        }
    };
    for p in paths {
        if let Ok(m) = fs::metadata(p) { add(&mut t, p.clone(), &m, true, &mut todo); }
    }
    while let Some(dir) = todo.pop() {
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            if stop.load(Relaxed) { return t; }
            if let Ok(m) = e.metadata() { add(&mut t, e.path(), &m, false, &mut todo); }
        }
        if told.elapsed().as_millis() > 150 {
            tell(t);
            told = std::time::Instant::now();
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_round_up_to_clusters() {
        assert_eq!((clusters(0, 4096), clusters(1, 4096), clusters(4096, 4096), clusters(4097, 4096)), (0, 4096, 4096, 8192));
        assert_eq!(clusters(5, 0), 5);
    }

    #[test]
    fn a_folder_is_counted_with_all_below_it_but_not_itself() {
        let base = env::temp_dir().join(format!("winrust-props-{}", std::process::id()));
        fs::create_dir_all(base.join("a/b")).unwrap();
        fs::write(base.join("one"), [1u8; 10]).unwrap();
        fs::write(base.join("a/b/two"), [1u8; 5000]).unwrap();
        let t = walk(std::slice::from_ref(&base), &AtomicBool::new(false), |_| {});
        fs::remove_dir_all(&base).unwrap();
        assert_eq!((t.bytes, t.files, t.folders), (5010, 2, 2));
        assert!(t.on_disk <= 5010u64.next_multiple_of(4096) + 65536);
    }
}
