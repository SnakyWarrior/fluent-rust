//! When and what Windows Update does by itself: the values its own page keeps for the whole PC. They are read here and changed by the
//! elevated copy, one word at a time (`known`).
use super::{UX, agent};
use crate::{groups::orders, sys};
use windows_sys::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    System::{Registry::HKEY_LOCAL_MACHINE, SystemInformation::GetSystemTimeAsFileTime, Time::{FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime}},
};

const POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate";
const AU: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU";
const SHARING: &str = r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization";
const DAY: u64 = 24 * 3600 * 10_000_000;
/// Windows lets nobody pause longer than this.
pub const WEEKS: u32 = 5;
/// The longest active hours can be.
pub const LONGEST: u32 = 18;

/// The switches: the word for the elevated copy, the value, and what it is when nothing is written.
const SWITCHES: [(&str, &str, bool); 4] = [
    ("latest", "IsContinuousInnovationOptedIn", false),
    ("expedited", "IsExpedited", false),
    ("metered", "AllowAutoWindowsUpdateDownloadOverMeteredNetwork", false),
    ("notify", "RestartNotificationsAllowed2", false),
];

fn dword(name: &str) -> Option<u32> { sys::dword(HKEY_LOCAL_MACHINE, UX, name) }

pub fn on(word: &str) -> Option<bool> { SWITCHES.iter().find(|s| s.0 == word).map(|s| dword(s.1).map_or(s.2, |v| v != 0)) }

/// Whether Windows looks for updates and installs them by itself: a policy of this PC can forbid it.
pub fn automatic() -> Option<bool> { Some(sys::dword(HKEY_LOCAL_MACHINE, AU, "NoAutoUpdate") != Some(1)) }

/// Whether a policy keeps downloads from other PCs away, whatever the setting says.
pub fn sharing_locked() -> bool { sys::dword(HKEY_LOCAL_MACHINE, SHARING, "DODownloadMode").is_some() }

/// The policies about updates that are set on this PC, as "name" and "value".
pub fn policies() -> Vec<(String, String)> {
    [POLICY, AU, SHARING].iter().flat_map(|k| winrust_common::reg::values(&format!(r"HKLM\{k}"))).map(|(name, ty, b)| {
        let v = winrust_common::reg::text(ty, &b).unwrap_or_else(|| b.get(..4).map_or(String::new(), |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]).to_string()));
        (name, v)
    }).collect()
}

/// Active hours: None where Windows finds them by itself.
pub fn hours() -> Option<(u32, u32)> { (dword("SmartActiveHoursState") != Some(1)).then(hours_now) }
/// The hours that hold now, whoever chose them.
pub fn hours_now() -> (u32, u32) { (dword("ActiveHoursStart").unwrap_or(8).min(23), dword("ActiveHoursEnd").unwrap_or(17).min(23)) }

fn fits_hours(a: u32, b: u32) -> bool { a < 24 && b < 24 && (1..=LONGEST).contains(&((b + 24 - a) % 24)) }

/// The end nearest to `b` that active hours from `a` may have.
pub fn nearest_end(a: u32, b: u32) -> u32 { if fits_hours(a, b) { b } else if a == b { (a + 1) % 24 } else { (a + LONGEST) % 24 } }

fn now() -> u64 {
    let mut f = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    unsafe { GetSystemTimeAsFileTime(&mut f) };
    u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime)
}

fn ticks(t: &SYSTEMTIME) -> Option<u64> {
    let mut f = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    (unsafe { SystemTimeToFileTime(t, &mut f) } != 0).then_some(u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime))
}

fn time(t: u64) -> SYSTEMTIME {
    let mut s = unsafe { std::mem::zeroed() };
    unsafe { FileTimeToSystemTime(&FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }, &mut s) };
    s
}

fn stamp(t: u64) -> String {
    let t = time(t);
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

fn parse(s: &str) -> Option<u64> {
    let n: Vec<u16> = s.strip_suffix('Z')?.split(['-', 'T', ':']).map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let &[y, mo, d, h, m, sec] = n.as_slice() else { return None };
    ticks(&SYSTEMTIME { wYear: y, wMonth: mo, wDay: d, wHour: h, wMinute: m, wSecond: sec, ..unsafe { std::mem::zeroed() } })
}

/// Until when updates are paused, as ticks; None: they are not.
fn paused_until() -> Option<u64> { sys::string(HKEY_LOCAL_MACHINE, UX, "PauseUpdatesExpiryTime").and_then(|s| parse(&s)).filter(|&t| t > now()) }

/// The day (local time) updates come back.
pub fn paused() -> Option<SYSTEMTIME> {
    let utc = time(paused_until()?);
    let mut local = unsafe { std::mem::zeroed() };
    (unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) } != 0).then_some(local)
}

/// For how many more weeks, a begun one counting whole.
pub fn paused_weeks() -> u32 { paused_until().map_or(0, |t| ((t - now()).div_ceil(7 * DAY) as u32).min(WEEKS)) }

const PAUSED: [(&str, bool); 6] = [
    ("PauseUpdatesStartTime", true), ("PauseUpdatesExpiryTime", false), ("PauseFeatureUpdatesStartTime", true), ("PauseFeatureUpdatesEndTime", false),
    ("PauseQualityUpdatesStartTime", true), ("PauseQualityUpdatesEndTime", false),
];

fn pause(weeks: u32) -> bool {
    let key = format!(r"HKLM\{UX}");
    let (from, to) = (stamp(now()), stamp(now() + u64::from(weeks) * 7 * DAY));
    PAUSED.iter().all(|&(name, start)| if weeks == 0 { winrust_common::reg::delete_existing_value(&key, name).is_ok() } else { sys::set_hklm_string(UX, name, if start { &from } else { &to }) })
}

/// A word the elevated copy takes: "latest=1", "hours=8-17", "pause=2"…
enum Word { Switch(&'static str, bool), Products(bool), Automatic(bool), SmartHours, Hours(u32, u32), Pause(u32), Share(&'static str) }

fn word(text: &str) -> Option<Word> {
    let (name, v) = text.split_once('=')?;
    let bit = match v { "0" => Some(false), "1" => Some(true), _ => None };
    if let Some(s) = SWITCHES.iter().find(|s| s.0 == name) { return bit.map(|on| Word::Switch(s.1, on)); }
    match name {
        "products" => bit.map(Word::Products),
        "automatic" => bit.map(Word::Automatic),
        "hours" if v == "smart" => Some(Word::SmartHours),
        "hours" => { let (a, b) = v.split_once('-')?; let (a, b) = (a.parse().ok()?, b.parse().ok()?); fits_hours(a, b).then_some(Word::Hours(a, b)) }
        "pause" => v.parse().ok().filter(|&w| w <= WEEKS).map(Word::Pause),
        "share" => [("off", "CdnOnly"), ("local", "Lan"), ("internet", "Internet")].iter().find(|s| s.0 == v).map(|s| Word::Share(s.1)),
        _ => None,
    }
}

pub fn known(text: &str) -> bool { word(text).is_some() }

/// In the elevated copy.
pub fn set(text: &str) -> bool {
    let Some(w) = word(text) else { return false };
    let put = |name, v| sys::set_hklm_dword(UX, name, v);
    match w {
        Word::Switch(name, on) => put(name, on as u32),
        Word::Products(on) => agent::set_products(on),
        Word::Automatic(true) => winrust_common::reg::delete_existing_value(&format!(r"HKLM\{AU}"), "NoAutoUpdate").is_ok(),
        Word::Automatic(false) => sys::set_hklm_dword(AU, "NoAutoUpdate", 1),
        Word::SmartHours => put("SmartActiveHoursState", 1),
        Word::Hours(a, b) => put("ActiveHoursStart", a) && put("ActiveHoursEnd", b) && put("SmartActiveHoursState", 0),
        Word::Pause(weeks) => pause(weeks),
        // the policy would win over the setting: whoever chooses here wants what they choose
        Word::Share(mode) => winrust_common::reg::delete_existing_value(&format!(r"HKLM\{SHARING}"), "DODownloadMode").is_ok() && orders::shell("Set-DODownloadMode -downloadMode $env:FLUENT_A -ErrorAction Stop", &[mode]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_written_and_read_as_windows_does() {
        let t = parse("2026-12-30T09:05:00Z").unwrap();
        assert_eq!((stamp(t).as_str(), stamp(t + 7 * DAY).as_str()), ("2026-12-30T09:05:00Z", "2027-01-06T09:05:00Z"));
        assert!(parse("2026-13-30T09:05:00Z").is_none() && parse("tomorrow").is_none() && parse("2026-12-30").is_none());
    }

    #[test]
    fn active_hours_are_one_to_eighteen_hours() {
        assert!(fits_hours(8, 17) && fits_hours(12, 6) && !fits_hours(8, 8) && !fits_hours(8, 3) && !fits_hours(24, 3));
        assert_eq!([nearest_end(8, 17), nearest_end(8, 8), nearest_end(8, 3), nearest_end(23, 23)], [17, 9, 2, 0]);
    }

    #[test]
    fn only_fitting_words_are_taken() {
        for good in ["latest=1", "expedited=0", "products=1", "automatic=1", "hours=smart", "hours=8-17", "pause=0", "pause=5", "share=local"] { assert!(known(good), "{good}"); }
        for bad in ["", "latest", "latest=2", "hours=8-8", "hours=8", "pause=6", "pause=-1", "share=Internet;calc", "NoAutoUpdate=1"] { assert!(!known(bad), "{bad}"); }
    }
}
