//! The time a notification came, as the clock shows it: "15:42", and for another day its date.
use windows_sys::Win32::{Foundation::{FILETIME, SYSTEMTIME}, Globalization::{DATE_SHORTDATE, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS}, System::{SystemInformation::GetLocalTime, Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime}}};

/// `ticks`: 100 ns since 1601, UTC.
pub(super) fn text(ticks: i64) -> String {
    unsafe {
        let (mut utc, mut at, mut now): (SYSTEMTIME, SYSTEMTIME, SYSTEMTIME) = (std::mem::zeroed(), std::mem::zeroed(), std::mem::zeroed());
        let ft = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
        if ticks <= 0 || FileTimeToSystemTime(&ft, &mut utc) == 0 || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut at) == 0 { return String::new(); }
        GetLocalTime(&mut now);
        let mut buf = [0u16; 64];
        let n = if (at.wYear, at.wMonth, at.wDay) == (now.wYear, now.wMonth, now.wDay) {
            GetTimeFormatEx(std::ptr::null(), TIME_NOSECONDS, &at, std::ptr::null(), buf.as_mut_ptr(), 64)
        } else {
            GetDateFormatEx(std::ptr::null(), DATE_SHORTDATE, &at, std::ptr::null(), buf.as_mut_ptr(), 64, std::ptr::null())
        };
        String::from_utf16_lossy(&buf[..(n.max(1) - 1) as usize])
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_broken_time_says_nothing_and_another_day_gives_its_date() {
        assert_eq!(super::text(0), "");
        assert!(super::text(133_000_000_000_000_000).contains("22"), "a day of 2022");
    }
}
