//! What Home shows: the PC's name and model, its connection and the day of the last update check.

use super::*;
use std::sync::{
    Arc, Mutex, OnceLock,
    atomic::{AtomicBool, Ordering::Relaxed},
};

#[derive(Default, Clone, PartialEq)]
pub(super) struct Net {
    pub(super) wifi: bool,
    pub(super) name: String,
    pub(super) good: bool,
}

#[derive(Default, Clone, PartialEq)]
pub(super) struct Snap {
    pub(super) net: Option<Net>, // the connection in use
    pub(super) days: Option<i64>, // since Windows last looked for updates
}

thread_local! { pub(super) static SNAP: RefCell<Arc<Snap>> = RefCell::new(Arc::default()) }
static NEW: Mutex<Option<Snap>> = Mutex::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);

impl Snap {
    fn read() -> Snap {
        let up = net::adapters().into_iter().filter(|a| a.up).min_by_key(|a| a.internet != Some(true)); // the one that is online, not a virtual one
        let net = up.map(|a| Net {
            wifi: a.wifi,
            name: if a.wifi { wifi::list().into_iter().find(|n| n.connected).map(|n| n.ssid) } else { None }.unwrap_or(if a.network.is_empty() { a.name } else { a.network }),
            good: a.internet != Some(false),
        });
        let mut now: SYSTEMTIME = unsafe { std::mem::zeroed() };
        unsafe { GetLocalTime(&mut now) };
        let today = day_number(now.wYear as i64, now.wMonth as i64, now.wDay as i64);
        Snap { net, days: wu::last_check().and_then(|d| days_since(&d, today)) }
    }
}

/// The number of a day, counted from 1970.
fn day_number(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + (153 * ((m + 9) % 12) + 2) / 5 + d - 1 - 719_468
}

/// The days from "2026-12-22" to the day `today`.
fn days_since(day: &str, today: i64) -> Option<i64> {
    let mut n = day.split('-').map(|s| s.parse::<i64>().ok());
    let then = day_number(n.next()??, n.next()??, n.next()??);
    (then <= today).then_some(today - then)
}

/// The PC's name, and what the maker calls it.
pub(super) fn pc() -> &'static (String, String) {
    static PC: OnceLock<(String, String)> = OnceLock::new();
    PC.get_or_init(|| {
        let model = sys::string(HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\BIOS", "SystemProductName").unwrap_or_default();
        (host().unwrap_or_else(|| std::env::var("COMPUTERNAME").unwrap_or_default()), if named(&model) { model.trim().into() } else { String::new() })
    })
}

/// The PC's name as its owner wrote it (%COMPUTERNAME% is all capitals).
fn host() -> Option<String> {
    use windows_sys::Win32::System::SystemInformation::{ComputerNamePhysicalDnsHostname, GetComputerNameExW};
    let (mut b, mut n) = ([0u16; 256], 256u32);
    (unsafe { GetComputerNameExW(ComputerNamePhysicalDnsHostname, b.as_mut_ptr(), &mut n) } != 0).then(|| String::from_utf16_lossy(&b[..n as usize])).filter(|s| !s.is_empty())
}

/// A maker's name for the PC, not the text of an empty field.
fn named(model: &str) -> bool {
    let m = model.trim().to_ascii_lowercase();
    !m.is_empty() && !["to be filled", "system product name", "default string", "o.e.m", "not applicable"].iter().any(|s| m.contains(s))
}

/// Reads Home's state again in a thread; `WM_SNAP` brings it to the window when something changed.
pub(crate) fn refresh() {
    if BUSY.swap(true, Relaxed) {
        return;
    }
    let old = SNAP.with_borrow(Arc::clone);
    std::thread::spawn(move || {
        unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED).ok().ok() };
        let s = Snap::read();
        BUSY.store(false, Relaxed);
        if s != *old {
            if let Ok(mut n) = NEW.lock() {
                *n = Some(s);
            }
            unsafe { PostMessageW(MAIN.load(Relaxed) as HWND, WM_SNAP, 0, 0) };
        }
    });
}

/// WM_SNAP: what the thread read becomes what is shown.
pub(crate) fn take() {
    if let Some(s) = NEW.lock().ok().and_then(|mut n| n.take()) { SNAP.set(Arc::new(s)); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_counted_over_months_and_leap_years() {
        let today = day_number(2026, 12, 27);
        assert_eq!(day_number(1970, 1, 1), 0);
        assert_eq!(["2026-12-27", "2026-11-26", "2025-12-27", "2024-02-29"].map(|d| days_since(d, today)), [Some(0), Some(31), Some(365), Some(1032)]);
        assert_eq!((days_since("2027-01-01", today), days_since("soon", today)), (None, None));
    }

    #[test]
    fn a_makers_empty_field_is_no_model() {
        assert!(named("B550M-HDV") && !named("To Be Filled By O.E.M.") && !named(" ") && !named("System Product Name"));
    }
}
