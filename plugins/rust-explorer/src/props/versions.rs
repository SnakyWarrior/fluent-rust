//! Earlier versions of an item, from the restore points of its drive. Windows shows them on the PC's own network address of the drive.
use super::*;
use windows_sys::Win32::{Foundation::{CloseHandle, FILETIME, INVALID_HANDLE_VALUE, SYSTEMTIME}, Storage::FileSystem::*, System::{IO::DeviceIoControl, Time::SystemTimeToFileTime}};

const FSCTL_SRV_ENUMERATE_SNAPSHOTS: u32 = 0x0014_4064;

pub(super) struct Version { pub(super) when: String, pub(super) path: PathBuf }

/// The time of `@GMT-2026.12.27-10.30.00`.
fn time(mark: &str) -> Option<u64> {
    let n: Vec<u16> = mark.strip_prefix("@GMT-")?.split(['.', '-']).map(|s| s.parse().ok()).collect::<Option<_>>()?;
    let &[year, month, day, hour, minute, second] = &n[..] else { return None };
    let t = SYSTEMTIME { wYear: year, wMonth: month, wDayOfWeek: 0, wDay: day, wHour: hour, wMinute: minute, wSecond: second, wMilliseconds: 0 };
    let mut f = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    (unsafe { SystemTimeToFileTime(&t, &mut f) } != 0).then_some(u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime))
}

/// The marks of the restore points of `drive` (its network address).
fn marks(drive: &str) -> Vec<String> {
    let mut b = vec![0u32; 4096];
    let mut n = 0;
    unsafe {
        let h = CreateFileW(w(drive).as_ptr(), FILE_LIST_DIRECTORY, 7, ptr::null(), OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, ptr::null_mut());
        if h == INVALID_HANDLE_VALUE { return vec![]; }
        let ok = DeviceIoControl(h, FSCTL_SRV_ENUMERATE_SNAPSHOTS, ptr::null(), 0, b.as_mut_ptr().cast(), (b.len() * 4) as u32, &mut n, ptr::null_mut());
        CloseHandle(h);
        if ok == 0 || n <= 12 { return vec![]; }
        // three counts, then the names, each with its end
        let names = std::slice::from_raw_parts(b.as_ptr().add(3).cast::<u16>(), (n as usize - 12) / 2);
        names.split(|&c| c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
    }
}

/// The versions of `path`, the newest first; one that did not change between two restore points is told once.
pub(super) fn list(path: &Path) -> Vec<Version> {
    let s = path.to_string_lossy();
    let Some((letter, rest)) = s.split_once(r":\").filter(|(l, _)| l.len() == 1) else { return vec![] };
    let drive = format!(r"\\localhost\{letter}$\");
    let (mut out, mut last) = (vec![], None);
    let mut marks = marks(&drive);
    marks.sort_by(|a, b| b.cmp(a));
    for mark in marks {
        let at = PathBuf::from(format!(r"{drive}{mark}\{rest}"));
        let (Some(t), Ok(m)) = (time(&mark), fs::metadata(&at)) else { continue };
        let stamp = (m.last_write_time(), m.len());
        if !rest.is_empty() && !m.is_dir() && last.replace(stamp) == Some(stamp) { continue; }
        out.push(Version { when: facts::when(t), path: at });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_is_a_time() {
        assert_eq!(time("@GMT-1601.01.01-00.00.01"), Some(10_000_000));
        assert!(time("@GMT-2026.12.27").is_none() && time("other").is_none());
        assert!(list(Path::new(r"\\server\share\x")).is_empty());
    }
}
