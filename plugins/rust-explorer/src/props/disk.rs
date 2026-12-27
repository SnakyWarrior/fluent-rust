//! The disk behind a drive, and Windows' own tools for it.
use super::*;
use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::WaitForSingleObject};

/// Disk, kind and connection, as far as the disk tells.
pub(super) fn hardware(root: &Path) -> Vec<(&'static str, String)> {
    let mut out = vec![];
    if let Some((model, bus)) = model(root) {
        if !model.is_empty() { out.push((texts::disk(), model)); }
        let bus = match bus { 1 => "SCSI", 3 | 11 => "SATA", 7 => "USB", 8 => "RAID", 12 => "SD", 13 => "MMC", 17 => "NVMe", _ => "" };
        let kind = match jobs::seek_probe(root) { Some(true) => texts::hdd(), Some(false) => "SSD", None => "" };
        let both = [kind, bus].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
        if !both.is_empty() { out.push((texts::disk_kind(), both)); }
    }
    out
}

/// The disk's own name and the number of its bus (STORAGE_BUS_TYPE).
fn model(root: &Path) -> Option<(String, i32)> {
    use windows_sys::Win32::{Foundation::INVALID_HANDLE_VALUE, Storage::FileSystem::{CreateFileW, OPEN_EXISTING}, System::{IO::DeviceIoControl, Ioctl::*}};
    let q = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceProperty, QueryType: PropertyStandardQuery, AdditionalParameters: [0] };
    let mut b = [0u64; 128]; // the description, then its texts
    let mut n = 0;
    unsafe {
        let h = CreateFileW(w(&format!(r"\\.\{}", letter(root))).as_ptr(), 0, 3, ptr::null(), OPEN_EXISTING, 0, ptr::null_mut());
        if h == INVALID_HANDLE_VALUE { return None; }
        let ok = DeviceIoControl(h, IOCTL_STORAGE_QUERY_PROPERTY, &q as *const _ as _, size_of_val(&q) as u32, b.as_mut_ptr().cast(), size_of_val(&b) as u32, &mut n, ptr::null_mut());
        CloseHandle(h);
        if ok == 0 || (n as usize) < size_of::<STORAGE_DEVICE_DESCRIPTOR>() { return None; }
        let d = &*b.as_ptr().cast::<STORAGE_DEVICE_DESCRIPTOR>();
        let bytes = std::slice::from_raw_parts(b.as_ptr().cast::<u8>(), n as usize);
        let name = |at: u32| bytes.get(at as usize..).filter(|_| at > 0).map(|t| String::from_utf8_lossy(t.split(|&c| c == 0).next().unwrap_or_default()).trim().to_owned()).unwrap_or_default();
        Some((format!("{} {}", name(d.VendorIdOffset), name(d.ProductIdOffset)).trim().to_owned(), d.BusType))
    }
}

/// Runs a program of Windows' own folder as administrator; Windows asks the user first. `wait`: until it is done, for some seconds.
pub(super) fn as_admin(h: HWND, program: &str, args: &str, wait: bool) -> bool {
    let program = w(&format!(r"{}\System32\{program}", env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())));
    let (verb, args) = (w("runas"), w(args));
    unsafe {
        let mut run: SHELLEXECUTEINFOW = std::mem::zeroed();
        run.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        run.fMask = SEE_MASK_NOCLOSEPROCESS;
        (run.hwnd, run.lpVerb, run.lpFile, run.lpParameters) = (h, verb.as_ptr(), program.as_ptr(), args.as_ptr());
        run.nShow = if wait { SW_HIDE } else { SW_SHOWNORMAL };
        if ShellExecuteExW(&mut run) == 0 { return false; }
        if !run.hProcess.is_null() {
            if wait { WaitForSingleObject(run.hProcess, 8000); }
            CloseHandle(run.hProcess);
        }
        true
    }
}

fn letter(root: &Path) -> String { root.to_string_lossy().trim_end_matches('\\').to_owned() }

/// A console with Windows' tool in it, which stays until a key is pressed.
fn console(h: HWND, command: &str) { as_admin(h, "cmd.exe", &format!("/d /c {command} & pause"), false); }

/// Looks for errors while the drive stays in use; it repairs nothing that needs the drive alone.
pub(super) fn check(h: HWND, root: &Path) { console(h, &format!("chkdsk {} /scan", letter(root))); }
/// Trims an SSD, defragments a hard disk: what suits the drive.
pub(super) fn optimize(h: HWND, root: &Path) { console(h, &format!("defrag {} /O /U", letter(root))); }

/// New files on the drive are compressed, or no longer.
pub(super) fn compress(h: HWND, root: &Path, on: bool) -> bool { as_admin(h, "compact.exe", &format!("{} {}\\", if on { "/C" } else { "/U" }, letter(root)), true) }
/// The contents of the drive's files may be looked through by the search.
pub(super) fn index(h: HWND, root: &Path, on: bool) -> bool { as_admin(h, "attrib.exe", &format!("{} {}\\", if on { "-I" } else { "+I" }, letter(root)), true) }
