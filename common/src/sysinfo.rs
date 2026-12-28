//! What this computer and its Windows are made of. Reads only; System Information and Settings' About both show it.
use crate::{reg, startup, t};
use windows_sys::Win32::{Globalization::GetUserDefaultLocaleName, Storage::FileSystem::*, System::SystemInformation::*, UI::Shell::StrFormatByteSizeW};

const BIOS: &str = r"HKLM\HARDWARE\DESCRIPTION\System\BIOS";
const NT: &str = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion";
const CLASS: &str = r"HKLM\SYSTEM\CurrentControlSet\Control\Class";
const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";

fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

fn from_w(b: &[u16]) -> String { String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]) }

fn text_at(path: &str, name: &str) -> String { reg::get_text(path, name).unwrap_or_default().trim().to_string() }

fn yes(on: bool) -> String { if on { t!("Вкл.", "On") } else { t!("Выкл.", "Off") }.into() }

/// "1.5 GB" as Windows writes it; nothing for nothing.
pub fn size(bytes: u64) -> String {
    let mut b = [0u16; 32];
    if bytes == 0 || unsafe { StrFormatByteSizeW(bytes as i64, b.as_mut_ptr(), 32) }.is_null() { String::new() } else { from_w(&b) }
}

/// Windows 11 still calls itself 10 in the registry.
fn product(name: &str, build: u32) -> String { if build >= 22000 { name.replacen("Windows 10", "Windows 11", 1) } else { name.into() } }

/// The system in short: a name and what is said of it.
pub fn summary() -> Vec<(&'static str, String)> {
    let mut out = vec![];
    let build = text_at(NT, "CurrentBuild");
    let mut mem: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    mem.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    let (mut kb, mut firmware, mut locale) = (0, 0, [0u16; 85]);
    unsafe {
        GlobalMemoryStatusEx(&mut mem);
        GetPhysicallyInstalledSystemMemory(&mut kb);
        GetFirmwareType(&mut firmware);
        GetUserDefaultLocaleName(locale.as_mut_ptr(), 85);
    }
    let mut say = |name: &'static str, said: String| if !said.is_empty() { out.push((name, said)) };
    say(t!("Операционная система", "OS name"), product(&text_at(NT, "ProductName"), build.parse().unwrap_or(0)));
    say(t!("Версия", "Version"), format!("{} ({}.{})", text_at(NT, "DisplayVersion"), build, reg::get_dword(NT, "UBR").unwrap_or(0)));
    say(t!("Имя компьютера", "System name"), text_at(r"HKLM\SYSTEM\CurrentControlSet\Control\ComputerName\ActiveComputerName", "ComputerName"));
    say(t!("Изготовитель", "System manufacturer"), text_at(BIOS, "SystemManufacturer"));
    say(t!("Модель", "System model"), text_at(BIOS, "SystemProductName"));
    say(t!("SKU системы", "System SKU"), text_at(BIOS, "SystemSKU"));
    say(t!("Процессор", "Processor"), text_at(r"HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString"));
    say(t!("Логических процессоров", "Logical processors"), std::thread::available_parallelism().map_or(String::new(), |n| n.to_string()));
    say(t!("Версия BIOS", "BIOS version/date"), [text_at(BIOS, "BIOSVendor"), text_at(BIOS, "BIOSVersion"), text_at(BIOS, "BIOSReleaseDate")].join(" ").trim().into());
    say(t!("Режим BIOS", "BIOS mode"), match firmware { f if f == FirmwareTypeUefi => "UEFI", f if f == FirmwareTypeBios => "Legacy", _ => "" }.into());
    say(t!("Безопасная загрузка", "Secure Boot state"), reg::get_dword(r"HKLM\SYSTEM\CurrentControlSet\Control\SecureBoot\State", "UEFISecureBootEnabled").map_or(String::new(), |v| yes(v != 0)));
    say(t!("Системная плата", "Baseboard"), [text_at(BIOS, "BaseBoardManufacturer"), text_at(BIOS, "BaseBoardProduct"), text_at(BIOS, "BaseBoardVersion")].join(" ").trim().into());
    say(t!("Папка Windows", "Windows directory"), crate::launch::windows_dir());
    say(t!("Устройство загрузки", "Boot device"), text_at(r"HKLM\SYSTEM\Setup", "SystemPartition"));
    say(t!("Язык и регион", "Locale"), from_w(&locale));
    say(t!("Часовой пояс", "Time zone"), text_at(r"HKLM\SYSTEM\CurrentControlSet\Control\TimeZoneInformation", "TimeZoneKeyName"));
    say(t!("Установленная память", "Installed physical memory (RAM)"), size(kb * 1024));
    say(t!("Всего физической памяти", "Total physical memory"), size(mem.ullTotalPhys));
    say(t!("Доступно физической памяти", "Available physical memory"), size(mem.ullAvailPhys));
    say(t!("Всего виртуальной памяти", "Total virtual memory"), size(mem.ullTotalPageFile));
    say(t!("Доступно виртуальной памяти", "Available virtual memory"), size(mem.ullAvailPageFile));
    say(t!("Целостность памяти", "Memory integrity"), yes(reg::get_dword(r"HKLM\SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity", "Enabled").unwrap_or(0) != 0));
    out
}

#[derive(Clone, Copy)]
pub enum Kind { Display, Sound, Network }

/// The devices of a kind: name, maker of the driver, its version and date, and its memory or addresses.
pub fn devices(kind: Kind) -> Vec<[String; 4]> {
    let mut out = vec![];
    let class = match kind {
        Kind::Display => "{4d36e968-e325-11ce-bfc1-08002be10318}",
        Kind::Sound => "{4d36e96c-e325-11ce-bfc1-08002be10318}",
        Kind::Network => "{4d36e972-e325-11ce-bfc1-08002be10318}",
    };
    let root = format!(r"{CLASS}\{class}");
    for key in reg::subkeys(&root) {
        let at = format!(r"{root}\{key}");
        let name = text_at(&at, "DriverDesc");
        if !key.starts_with(|c: char| c.is_ascii_digit()) || name.is_empty() { continue; }
        let mut more = vec![];
        let video = reg::values(&at).into_iter().find(|v| v.0 == "HardwareInformation.qwMemorySize").and_then(|v| Some(u64::from_le_bytes(v.2.get(..8)?.try_into().ok()?)));
        if let Some(n) = video { more.push(size(n)); }
        let id = text_at(&at, "NetCfgInstanceId");
        if !id.is_empty() {
            let ip = format!(r"HKLM\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\{id}");
            more.extend([text_at(&ip, "DhcpIPAddress")].into_iter().chain(reg::get_multi(&ip, "IPAddress")).filter(|a| !a.is_empty() && a != "0.0.0.0"));
        }
        out.push([name, text_at(&at, "ProviderName"), format!("{}  {}", text_at(&at, "DriverVersion"), text_at(&at, "DriverDate")).trim().into(), more.join(", ")]);
    }
    out
}

/// The drives of this PC: name, file system, size and what is free.
pub fn volumes() -> Vec<[String; 4]> {
    let mut out = vec![];
    let have = unsafe { GetLogicalDrives() };
    for root in (0..26u8).filter(|i| have >> i & 1 != 0).map(|i| format!("{}:\\", (b'A' + i) as char)) {
        let (r, mut label, mut system) = (w(&root), [0u16; 261], [0u16; 64]);
        let (mut free, mut all) = (0u64, 0u64);
        // an empty card reader or a drive of the network that sleeps is not waited for
        if !matches!(unsafe { GetDriveTypeW(r.as_ptr()) }, 2 | 3) { continue; }
        unsafe {
            GetVolumeInformationW(r.as_ptr(), label.as_mut_ptr(), 261, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), system.as_mut_ptr(), 64);
            if GetDiskFreeSpaceExW(r.as_ptr(), std::ptr::null_mut(), &mut all, &mut free) == 0 { continue; }
        }
        out.push([format!("{} {root}", from_w(&label)).trim().into(), from_w(&system), size(all), size(free)]);
    }
    out
}

/// The programs the registry starts at sign-in: name and command.
pub fn at_sign_in() -> Vec<(String, String)> {
    ["HKCU", "HKLM"].into_iter().flat_map(|root| startup::parse_run_values(&reg::values(&format!(r"{root}\{RUN}")))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_11_is_told_by_its_build() {
        assert_eq!((product("Windows 10 Pro", 26100).as_str(), product("Windows 10 Pro", 19045).as_str()), ("Windows 11 Pro", "Windows 10 Pro"));
    }

    #[test]
    fn this_pc_has_a_summary_and_a_drive() {
        assert!(summary().len() > 8 && !volumes().is_empty());
    }
}
