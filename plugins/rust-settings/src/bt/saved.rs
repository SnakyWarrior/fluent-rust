//! The devices this PC is paired with, or sees nearby: the classic ones and the low-energy ones (most new mice, pens, watches),
//! which Windows lists apart. What it remembers of each (its kind, when it was last connected) is in its registry.

use super::{Dev, Kind};
use windows::{Devices::{Bluetooth::{BluetoothDevice, BluetoothLEDevice}, Enumeration::DeviceInformation}, core::HSTRING};
use windows_sys::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime}};
use winrust_common::{btbat, reg};

const KNOWN: &str = r"HKLM\SYSTEM\CurrentControlSet\Services\BTHPORT\Parameters\Devices";

/// The twelve digits of the device's address at the end of its id: "…-aa:bb:cc:dd:ee:ff".
pub(super) fn address(id: &str) -> String {
    let end = id.rsplit(['-', '_']).next().unwrap_or_default();
    let mac: String = end.chars().filter(|c| *c != ':').collect::<String>().to_lowercase();
    if mac.len() == 12 && mac.bytes().all(|b| b.is_ascii_hexdigit()) { mac } else { String::new() }
}

/// What a low-energy device says it is, by the icon of its kind (Bluetooth's list of appearances).
fn appearance(v: u32) -> Option<&'static str> {
    Some(match (v, v >> 6) {
        (961, _) => "\u{E765}", (962, _) => "\u{E962}", (963 | 964, _) => "\u{E7FC}", (967, _) => "\u{EDC6}",
        (_, 1) => "\u{E8EA}", (_, 2) => "\u{E7F8}", (_, 0x21 | 0x22 | 0x25 | 0x29) => "\u{E7F6}",
        _ => return None,
    })
}

fn kind(glyph: &str) -> Kind {
    match glyph { "\u{E765}" | "\u{E962}" | "\u{E7FC}" | "\u{EDC6}" => Kind::Input, "\u{E7F6}" => Kind::Audio, _ => Kind::Other }
}

/// A FILETIME as a day here; None for one that was never written.
fn day(raw: &[u8]) -> Option<String> {
    let t = u64::from_le_bytes(raw.try_into().ok()?);
    if t == 0 { return None; }
    let (f, mut utc, mut here) = (FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }, SYSTEMTIME::default(), SYSTEMTIME::default());
    (unsafe { FileTimeToSystemTime(&f, &mut utc) != 0 && SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut here) != 0 }).then(|| crate::wu::day(&here))
}

/// Its icon and the day it was last connected.
fn remembered(mac: &str, name: &str) -> (&'static str, Option<String>) {
    let all = if mac.is_empty() { vec![] } else { reg::values(&format!(r"{KNOWN}\{mac}")) };
    let raw = |n: &str| all.iter().find(|v| v.0.eq_ignore_ascii_case(n)).map(|v| v.2.as_slice());
    let number = |n: &str| raw(n).and_then(|b| b.first_chunk()).map_or(0, |b| u32::from_le_bytes(*b));
    let glyph = appearance(number("LEAppearance")).unwrap_or_else(|| btbat::glyph(number("COD"), name));
    (glyph, raw("LastConnected").and_then(day))
}

fn connected(id: &HSTRING, low: bool) -> bool {
    let now = if low { BluetoothLEDevice::FromIdAsync(id).and_then(|a| a.join()).and_then(|b| b.ConnectionStatus()) } else { BluetoothDevice::FromIdAsync(id).and_then(|a| a.join()).and_then(|b| b.ConnectionStatus()) };
    now.is_ok_and(|c| c.0 == 1)
}

fn some(paired: bool, low: bool) -> Vec<Dev> {
    let what = if low { BluetoothLEDevice::GetDeviceSelectorFromPairingState(paired) } else { BluetoothDevice::GetDeviceSelectorFromPairingState(paired) };
    let Ok(all) = what.and_then(|w| DeviceInformation::FindAllAsyncAqsFilter(&w)).and_then(|a| a.join()) else { return vec![] };
    all.into_iter().filter_map(|d| {
        let (id, name) = (d.Id().ok()?, d.Name().ok()?.to_string());
        if name.trim().is_empty() { return None; }
        let (glyph, last) = remembered(&address(&id.to_string()), &name);
        Some(Dev { connected: paired && connected(&id, low), id: id.to_string(), kind: kind(glyph), name, glyph, battery: None, last })
    }).collect()
}

/// The paired ones, or the ones nearby that are not; both kinds are looked for at once, which takes seconds nearby.
pub(super) fn list(paired: bool) -> Vec<Dev> {
    let low = std::thread::spawn(move || some(paired, true));
    let mut out = some(paired, false);
    for d in low.join().unwrap_or_default() {
        match out.iter_mut().find(|o| address(&o.id) == address(&d.id)) { Some(o) => o.connected |= d.connected, None => out.push(d) }
    }
    if out.iter().any(|d| d.connected) {
        let levels = btbat::bluetooth();
        for d in out.iter_mut().filter(|d| d.connected) { d.battery = levels.iter().find(|l| l.name == d.name).map(|l| l.pct); }
    }
    out.sort_by(|a, b| b.connected.cmp(&a.connected).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_is_read_from_both_kinds_of_id() {
        assert_eq!(address("Bluetooth#Bluetooth00:11:22:33:44:55-aa:bb:cc:dd:ee:0F"), "aabbccddee0f");
        assert_eq!(address("BluetoothLE#BluetoothLE00:11:22:33:44:55-01:02:03:04:05:06"), "010203040506");
        assert_eq!(address("something else"), "");
    }

    #[test]
    fn a_device_goes_to_the_list_of_its_kind() {
        assert_eq!([Some(961), Some(962), Some(0x0941), None].map(|v| v.and_then(appearance).map_or(Kind::Other, kind)), [Kind::Input, Kind::Input, Kind::Audio, Kind::Other]);
        assert_eq!(kind(btbat::glyph(0x240404, "x")), Kind::Audio);
        assert_eq!((day(&[0; 8]), day(&[1])), (None, None));
        assert!(day(&133_978_553_272_197_495u64.to_le_bytes()).is_some());
    }

    /// Reading changes nothing. Not a word about what was found: these are the user's devices.
    #[test]
    fn the_saved_ones_are_listed_once_each() {
        let all = list(true);
        for (i, d) in all.iter().enumerate() { assert!(!d.name.is_empty() && all[..i].iter().all(|o| o.id != d.id)); }
    }
}
