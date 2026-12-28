//! What Windows Update did on this PC, and the updates that can be taken off again.
use super::session;
use crate::groups::{orders, slow::Slow};
use windows::Win32::System::UpdateAgent::*;
use windows::core::Interface;

/// The kinds the history is kept in, in the order Windows shows them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Feature, Quality, Driver, Definition, Other }

#[derive(Clone)]
pub struct Past { pub title: String, pub kind: Kind, pub day: String, pub error: Option<u32>, pub removed: bool, pub about: String }

/// By the category Windows Update files an update under.
fn kind(category: &str) -> Kind {
    match category.to_ascii_lowercase().as_str() {
        "3689bdc8-b205-4af4-8d4a-a63924c5e9d5" => Kind::Feature,
        "ebfc1fc5-71a4-4f7b-9aca-3b9a503104a0" => Kind::Driver,
        "e0789628-ce08-4437-be74-2495b842f43b" => Kind::Definition,
        "0fa1201d-4330-4fa8-8ae9-b877473b6441" | "cd5ffd1e-e932-4e3a-bf74-18bf0b1bbd83" | "e6cf1350-c01b-414d-a61f-263d14d133b4" | "28bc880e-0592-4cbf-8f95-c79b17911d5f" => Kind::Quality,
        _ => Kind::Other,
    }
}

/// Windows often files an entry of the history under its product alone; its name tells the kind then.
fn by_title(title: &str) -> Kind {
    let kb = title.split(|c: char| !c.is_ascii_alphanumeric()).find(|w| is_kb(w));
    match kb {
        Some("KB2267602") => Kind::Definition,
        Some("KB890830" | "KB4052623" | "KB5007651") => Kind::Other, // the removal tool and the parts of Windows Security
        Some(_) => Kind::Quality,
        None if title.starts_with("Windows 1") => Kind::Feature,
        None if title.contains(" - ") => Kind::Driver, // "Realtek - MEDIA - 6.0.9"
        None => Kind::Other,
    }
}

/// The newest first, each update once: it is tried again until it is in.
pub static HISTORY: Slow<Vec<Past>> = Slow::new(|| {
    let read = || -> windows::core::Result<Vec<Past>> {
        unsafe {
            let s = session()?.CreateUpdateSearcher()?;
            let n = s.GetTotalHistoryCount()?.min(300);
            if n == 0 { return Ok(vec![]); }
            let all = s.QueryHistory(0, n)?;
            let mut out: Vec<Past> = Vec::new();
            for e in (0..all.Count()?).filter_map(|i| all.get_Item(i).ok()) {
                let title = e.Title()?.to_string();
                if title.is_empty() || out.iter().any(|p| p.title == title) { continue; }
                let kinds: Vec<Kind> = e.cast::<IUpdateHistoryEntry2>().and_then(|e| e.Categories()).map(|c| {
                    (0..c.Count().unwrap_or(0)).filter_map(|i| Some(kind(&c.get_Item(i).ok()?.CategoryID().ok()?.to_string()))).collect()
                }).unwrap_or_default();
                let done = matches!(e.ResultCode()?, r if r == orcSucceeded || r == orcSucceededWithErrors);
                out.push(Past {
                    kind: kinds.into_iter().find(|k| *k != Kind::Other).unwrap_or_else(|| by_title(&title)),
                    day: super::local(e.Date()?).map(|t| super::day(&t)).unwrap_or_default(),
                    error: (!done).then(|| e.HResult().unwrap_or(0) as u32),
                    removed: e.Operation()? == uoUninstallation,
                    about: e.SupportUrl().map(|u| u.to_string()).unwrap_or_default(),
                    title,
                });
            }
            Ok(out)
        }
    };
    read().unwrap_or_default()
});

/// The updates of Windows itself that are on this PC: "KB5043080" and the day it came.
pub static INSTALLED: Slow<Vec<(String, String)>> = Slow::new(|| {
    let out = orders::said("Get-CimInstance Win32_QuickFixEngineering | Sort-Object InstalledOn -Descending | ForEach-Object { $_.HotFixID + '|' + $(if ($_.InstalledOn) { $_.InstalledOn.ToString('d') }) }");
    out.lines().filter_map(|l| l.trim().split_once('|')).filter(|(kb, _)| is_kb(kb)).map(|(kb, day)| (kb.to_string(), day.to_string())).collect()
});

/// "KB" and digits.
pub fn is_kb(s: &str) -> bool { s.strip_prefix("KB").is_some_and(|n| (6..=8).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit())) }

/// In the elevated copy: finds the package an update came in by its number, and takes it off. A restart finishes it.
pub fn uninstall(kb: &str) -> bool {
    orders::shell("$n = $env:FLUENT_A.Substring(2); $p = Get-WindowsPackage -Online | Where-Object { $_.PackageState -in 'Installed', 'InstallPending' -and $_.ReleaseType -match 'Update|Hotfix|ServicePack' } | Where-Object { $_.PackageName -match \"KB$n\" -or (Get-WindowsPackage -Online -PackageName $_.PackageName).SupportInformation -match \"(^|\\D)$n(\\D|$)\" } | Select-Object -First 1; if (-not $p) { throw 'none' }; Remove-WindowsPackage -Online -PackageName $p.PackageName -NoRestart -ErrorAction Stop | Out-Null", &[kb])
}

/// Where downloads may come from: the mode, whether a policy decides it, and what this month brought in and gave away
/// (from Microsoft, from PCs of the network, from PCs of the internet, given away), in bytes.
#[derive(Clone, Default)]
pub struct Sharing { pub mode: String, pub month: [u64; 4] }

pub static SHARING: Slow<Sharing> = Slow::new(|| {
    let out = orders::said("$c = Get-DOConfig; $m = Get-DeliveryOptimizationPerfSnapThisMonth; [string]$c.DownloadMode; [string]($m.DownloadHttpBytes + $m.DownloadCacheHostBytes); [string]$m.DownloadLanBytes; [string]$m.DownloadInternetBytes; [string]($m.UploadLanBytes + $m.UploadInternetBytes)");
    let mut l = out.lines().map(str::trim);
    let mode = l.next().unwrap_or_default().to_string();
    Sharing { mode, month: std::array::from_fn(|_| l.next().and_then(|n| n.parse().ok()).unwrap_or(0)) }
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_is_named_by_kb_and_digits() {
        assert!(is_kb("KB5043080"));
        for bad in ["", "KB", "5043080", "KB12", "KB50430a0", "KB5043080;x"] { assert!(!is_kb(bad), "{bad}"); }
    }

    #[test]
    fn the_kind_comes_from_the_category() {
        assert_eq!((kind("E0789628-CE08-4437-BE74-2495B842F43B"), kind("0fa1201d-4330-4fa8-8ae9-b877473b6441"), kind("?")), (Kind::Definition, Kind::Quality, Kind::Other));
    }
}
