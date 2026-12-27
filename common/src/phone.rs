//! Phone Link, Windows' own app for a phone: whether it is there, and opening one of its pages.

/// Phone Link's package.
pub const FAMILY: &str = "Microsoft.YourPhone_8wekyb3d8bbwe";

/// Whether Phone Link is installed for this user.
pub fn installed() -> bool {
    std::env::var_os("LOCALAPPDATA").is_some_and(|d| std::path::Path::new(&d).join("Packages").join(FAMILY).is_dir())
}

/// Opens an `ms-phone:` address; false when it is none or Phone Link is not there.
pub fn open(uri: &str) -> bool {
    if !ours(uri) || !installed() {
        return false;
    }
    crate::launch::shell_execute(uri)
}

const START: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Start";
/// Where Windows keeps its switch for the phone beside Start, under HKCU.
pub const COMPANION: &str = r"Software\Microsoft\Windows\CurrentVersion\Start\Companions\Microsoft.YourPhone_8wekyb3d8bbwe";

/// Whether Windows shows the phone beside Start (its own switch, on until it is switched off).
pub fn beside_start() -> bool { installed() && crate::reg::get_dword(&format!(r"HKCU\{COMPANION}"), "IsEnabled") != Some(0) }

/// Whether the panel beside Start is open or folded away by its button.
pub fn unfolded() -> bool { crate::reg::get_dword(START, "RightCompanionToggledOpen") != Some(0) }
pub fn unfold(open: bool) -> bool { crate::reg::set_dword(START, "RightCompanionToggledOpen", open as u32) }

/// Only Phone Link's own addresses.
pub fn ours(uri: &str) -> bool {
    uri.get(..9).is_some_and(|s| s.eq_ignore_ascii_case("ms-phone:")) && !uri.contains(['"', '\0', '\n', '\r'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_addresses_of_phone_link_are_opened() {
        assert!(ours("ms-phone:") && ours("MS-Phone:remoting?x=1"));
        assert!(!ours("https://example.com") && !ours("ms-phon") && !ours("ms-phone:\"x") && !ours(""));
    }
}
