
const NL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.bluelightreduction.bluelightreductionstate\windows.data.bluelightreduction.bluelightreductionstate";

fn nl_read() -> Option<Vec<u8>> {
    use windows_sys::Win32::System::Registry::*;
    let (key, val): (Vec<u16>, Vec<u16>) = (NL_KEY.encode_utf16().chain([0]).collect(), "Data".encode_utf16().chain([0]).collect());
    let mut buf = vec![0u8; 256];
    let mut len = buf.len() as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), val.as_ptr(), RRF_RT_REG_BINARY, std::ptr::null_mut(), buf.as_mut_ptr() as _, &mut len) };
    (r == 0).then(|| {
        buf.truncate(len as usize);
        buf
    })
}

/// The night-light state the blob says (None: no blob or a layout we do not know).
pub(super) fn night_light_of(d: &[u8]) -> Option<bool> {
    let at = inner(d)?;
    Some(d.get(at..at + 2)? == ON)
}

const HEAD: [u8; 4] = [0x43, 0x42, 1, 0]; // "CB", version 1: a record of Windows' settings store starts so
const ON: [u8; 2] = [0x10, 0]; // the record's first field, there only while the light is on
const BY_HAND: [u8; 3] = [0xD0, 0x0A, 2]; // switched by the user, not by the schedule

/// Where the fields of the inner record start: the outer one holds its length in one byte, then the record. What it holds
/// before the time differs from PC to PC, so nothing else is taken for granted.
fn inner(d: &[u8]) -> Option<usize> {
    let at = d.windows(4).skip(4).position(|w| w == HEAD)? + 4;
    let len = *d.get(at - 1)? as usize;
    (d.starts_with(&HEAD) && len < 0x80 && len > 4 && at + len <= d.len()).then_some(at + 4)
}

/// `n` as the store writes numbers: seven bits a byte, the lowest first.
fn varint(mut n: u64) -> Vec<u8> {
    let mut v = vec![];
    while n >= 0x80 { v.push(n as u8 | 0x80); n >>= 7; }
    v.push(n as u8);
    v
}

/// The blob switched to `on` at `now` (seconds since 1970), which tells Windows that it is newer; None when it is already so or
/// unknown.
pub(super) fn night_light_blob(d: &[u8], on: bool, now: u64) -> Option<Vec<u8>> {
    if night_light_of(d)? == on { return None; }
    let at = inner(d)?;
    let end = at - 4 + d[at - 5] as usize;
    let mut fields = d[at..end].to_vec();
    if on { fields.splice(0..0, ON); } else { fields.drain(..2); }
    let after = if on { 2 } else { 0 };
    if fields.get(after..after + 3) != Some(&BY_HAND) { fields.splice(after..after, BY_HAND); }
    // the outer record: head, 0A 02 01 00, 2A 06, the time, 2A 2B 0E, the length
    let time = d.windows(2).position(|w| w == [0x2A, 0x06])? + 2;
    let time_end = time + d[time..].iter().position(|b| b & 0x80 == 0)? + 1;
    if time_end > at - 5 { return None; }
    let stored = d[time..time_end].iter().rev().fold(0u64, |n, b| n << 7 | (b & 0x7F) as u64);
    let mut v = d[..time].to_vec();
    v.extend(varint(now.max(stored + 1)));
    v.extend(&d[time_end..at - 5]);
    v.push(fields.len() as u8 + 4);
    v.extend(HEAD);
    v.extend(fields);
    v.extend(&d[end..]);
    Some(v)
}

/// The blob of a PC where the night light was never touched: off, long ago.
pub(super) fn untouched() -> Vec<u8> {
    let mut v = HEAD.to_vec();
    v.extend([0x0A, 2, 1, 0, 0x2A, 6, 1, 0x2A, 0x2B, 0x0E, 16]);
    v.extend(HEAD);
    v.extend([0xC6, 0x14]);
    v.extend(varint(133_000_000_000_000_000));
    v.push(0);
    v[14] = (v.len() - 15) as u8;
    v.extend([0; 3]);
    v
}

/// Without Explorer Windows' own night light stops working after sleep (#225): then the tile switches WinRust Settings'
/// filter, the same one as on its Display page.
fn own_filter() -> Option<std::path::PathBuf> {
    // looked for once: the tile's arrow asks on every pointer move over the panel
    static EXE: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
    let exe = EXE.get_or_init(crate::winrust_settings);
    exe.clone().filter(|_| !crate::EXPLORER_UP.load(std::sync::atomic::Ordering::Relaxed))
}

const NIGHT_KEY: &str = r"HKCU\Software\WinRust\NightLight";

/// The filter's strengths, light to strong: the same as WinRust Settings' Display page.
pub const NIGHT_STEPS: [u32; 5] = [5500, 4800, 4200, 3600, 2500];

/// Whether the tile can pick a strength: only WinRust Settings' own filter has them, Windows' night light has one.
pub fn night_strengths() -> bool {
    own_filter().is_some()
}

/// The own filter's strength in Kelvin, 0 when it is off.
pub fn night_kelvin() -> u32 {
    winrust_common::reg::get_dword(NIGHT_KEY, "Kelvin").unwrap_or(0)
}

/// Turns the own filter on at `k` Kelvin, or off with 0; WinRust Settings remembers it as the strength to come back to.
pub fn set_night_kelvin(k: u32) -> bool {
    if k == 0 {
        return set_night_light(false);
    }
    let Some(exe) = own_filter() else { return false };
    set_windows_night_light(false); // only one filter at a time
    std::process::Command::new(exe).args(["--nightset", &k.to_string()]).status().is_ok()
}

pub fn night_light() -> Option<bool> {
    let windows = nl_read().as_deref().and_then(night_light_of);
    if own_filter().is_none() {
        return windows;
    }
    let own = night_kelvin() > 0;
    Some(own || windows == Some(true))
}

pub fn set_night_light(on: bool) -> bool {
    let Some(exe) = own_filter() else { return set_windows_night_light(on) };
    if !on {
        set_windows_night_light(false); // whichever of the two was on
        // remember the strength in use (Settings writes it too; this covers a strength set before it did)
        if let Some(k) = winrust_common::reg::get_dword(NIGHT_KEY, "Kelvin").filter(|&k| k > 0) {
            winrust_common::reg::set_dword(NIGHT_KEY, "LastKelvin", k);
        }
    }
    // back on at the strength chosen last, not a fixed light one; 4800 K the first time
    let k = if on { winrust_common::reg::get_dword(NIGHT_KEY, "LastKelvin").filter(|&k| k > 0).unwrap_or(4800) } else { 0 };
    std::process::Command::new(exe).args(["--nightset", &k.to_string()]).status().is_ok()
}

fn set_windows_night_light(on: bool) -> bool {
    use windows_sys::Win32::System::Registry::*;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let blob = nl_read().filter(|d| night_light_of(d).is_some()).unwrap_or_else(untouched);
    if night_light_of(&blob) == Some(on) { return true; }
    let Some(v) = night_light_blob(&blob, on, now) else { return false };
    let (key, val): (Vec<u16>, Vec<u16>) = (NL_KEY.encode_utf16().chain([0]).collect(), "Data".encode_utf16().chain([0]).collect());
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), val.as_ptr(), REG_BINARY, v.as_ptr() as _, v.len() as u32) == 0 }
}

// ---- media (#166): what plays now, through Windows' media sessions (the same source as the volume flyout's player) ----
