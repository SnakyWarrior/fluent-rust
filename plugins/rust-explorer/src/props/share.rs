//! Whether an item is shared on the network, and sharing it: Windows' own `net share`, which asks for an administrator.
use super::*;
use winrust_common::reg;

const SHARES: &str = r"HKLM\SYSTEM\CurrentControlSet\Services\LanmanServer\Shares";

/// The names under which `path` is shared.
pub(super) fn names(path: &Path) -> Vec<String> {
    reg::values(SHARES).into_iter().map(|v| v.0).filter(|n| reg::get_multi(SHARES, n).iter().any(|l| l.strip_prefix("Path=").is_some_and(|p| same(Path::new(p), path)))).collect()
}

fn same(a: &Path, b: &Path) -> bool {
    let plain = |p: &Path| p.to_string_lossy().trim_end_matches('\\').to_lowercase();
    plain(a) == plain(b)
}

pub(super) fn address(name: &str) -> String { format!(r"\\{}\{name}", env::var("COMPUTERNAME").unwrap_or_default()) }

/// An argument in quotes; a backslash before the closing one would take it away.
fn quoted(s: &str) -> String { format!("\"{s}{}\"", if s.ends_with('\\') { "\\" } else { "" }) }

fn new_share(path: &Path, who: &str) -> String {
    let name = path.file_name().map_or_else(|| path.to_string_lossy().trim_end_matches([':', '\\']).to_owned(), |n| n.to_string_lossy().into_owned());
    format!("share {} {}", quoted(&format!("{name}={}", path.display())), quoted(&format!("/GRANT:{who},FULL")))
}

/// Shares `path` with this user alone: nobody else can open it.
pub(super) fn start(h: HWND, path: &Path) {
    let who = format!(r"{}\{}", env::var("USERDOMAIN").unwrap_or_default(), env::var("USERNAME").unwrap_or_default());
    disk::as_admin(h, "net.exe", &new_share(path, &who), true);
}

pub(super) fn stop(h: HWND, path: &Path) {
    for n in names(path) { disk::as_admin(h, "net.exe", &format!("share {} /delete /y", quoted(&n)), true); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_is_named_after_its_folder_and_for_one_user() {
        assert_eq!(new_share(Path::new(r"C:\My files"), r"PC\me"), r#"share "My files=C:\My files" "/GRANT:PC\me,FULL""#);
        assert_eq!(new_share(Path::new(r"D:\"), r"PC\me"), r#"share "D=D:\\" "/GRANT:PC\me,FULL""#);
        assert!(same(Path::new(r"C:\A\"), Path::new(r"c:\a")) && names(Path::new(r"C:\no such thing")).is_empty());
    }
}
