//! Start's Recent in the Windows 11 styles: the apps installed lately, then the files opened last, from the shortcuts Windows keeps in its Recent folder
//! (it keeps none when the user switched that off in Settings).

use super::*;
use super::layout::BORN;

pub(in crate::fly) const MAX: usize = 6;

#[derive(Clone, PartialEq)]
pub(in crate::fly) struct RecentFile {
    pub(in crate::fly) name: String,
    pub(in crate::fly) path: Vec<u16>,
    opened: u64, // unix seconds; of an app: when it was installed
    app: bool,
}

/// Apps that lead the list, and how long one counts as new.
const MAX_APPS: usize = 2;
const NEW_FOR: u64 = 7 * 24 * 3600;

fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

/// When an app was installed, if that is lately.
fn new_since(app: &AppEntry, now: u64) -> Option<u64> {
    let born = BORN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|b| b.get(&app.path_str)).copied()?;
    (born > 0 && now.saturating_sub(born) < NEW_FOR && !app.is_group && !app.loose).then_some(born)
}
/// Installed lately and not opened yet: the list says so under its name.
pub(in crate::fly) fn app_is_new(app: &AppEntry) -> bool {
    new_since(app, now()).is_some() && { let name = app.usage_name(); crate::uses(&name) == 0 && crate::last_used(&name) == 0 }
}

/// The apps installed last, newest first.
fn added() -> Vec<RecentFile> {
    if !winrust_common::shell_opts::recently_added() { return Vec::new(); }
    let now = now();
    let mut new: Vec<RecentFile> = lock_apps().iter().filter_map(|a| Some(RecentFile { name: a.name.clone(), path: a.path.clone(), opened: new_since(a, now)?, app: true })).collect();
    new.sort_by_key(|a| std::cmp::Reverse(a.opened));
    new.truncate(MAX_APPS);
    new
}

static FILES: Mutex<Vec<RecentFile>> = Mutex::new(Vec::new());

pub(in crate::fly) fn recent_files() -> Vec<RecentFile> {
    if crate::start_fluent() { FILES.lock().unwrap_or_else(|e| e.into_inner()).clone() } else { Vec::new() }
}

/// Reads the folder again, on the caller's thread; whether anything changed.
pub(super) fn load() -> bool {
    let mut found = added();
    if winrust_common::shell_opts::recent_files() { opened(&mut found); } // Windows' "Show recently opened items"
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let changed = *files != found;
    *files = found;
    changed
}

/// Fills the list up with the files opened last.
fn opened(found: &mut Vec<RecentFile>) {
    let Some(dir) = std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Recent")) else { return };
    let mut links: Vec<(u64, PathBuf)> = std::fs::read_dir(dir).into_iter().flatten().flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs(), e.path())))
        .collect();
    links.sort_unstable_by(|a, b| b.cmp(a));
    let _com = super::loader::Apartment::new();
    for (opened, link) in links.into_iter().take(40) {
        let target = unsafe { crate::lnk_path(&wide(&link.to_string_lossy())) };
        // a file on a server that is away would hold the list up
        if target.is_empty() || target.starts_with(r"\\") || !std::path::Path::new(&target).is_file() {
            continue;
        }
        let file = std::path::Path::new(&target);
        let name = if winrust_common::shell_opts::hide_extensions() { file.file_stem() } else { file.file_name() }.unwrap_or_default().to_string_lossy().into_owned();
        let path = wide(&target);
        if !found.iter().any(|f| f.path == path) {
            found.push(RecentFile { name, path, opened, app: false });
        }
        if found.len() == MAX { break; }
    }
}

/// How long ago, or on which day and at what time, a file was opened.
#[derive(Debug, PartialEq)]
enum When { Now, Minutes(u64), Hours(u64), Yesterday, Weekday, Date }

/// `opened` and `now` in seconds, `midnight`: when today began.
fn when(opened: u64, now: u64, midnight: u64) -> When {
    const DAY: u64 = 24 * 3600;
    match now.saturating_sub(opened) {
        0..60 => When::Now,
        s if s < 3600 => When::Minutes(s / 60),
        s if opened >= midnight => When::Hours(s / 3600),
        _ if opened + DAY >= midnight => When::Yesterday,
        _ if opened + 6 * DAY >= midnight => When::Weekday,
        _ => When::Date,
    }
}

impl RecentFile {
    /// The small line under the name: "5m ago", "Tuesday at 3:11 PM".
    pub(in crate::fly) fn opened_text(&self) -> String {
        use windows_sys::Win32::{Foundation::FILETIME, System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime}};
        if self.app { return t!("Недавно добавлено", "Recently added", ar: "أضيف مؤخرًا", ja: "最近追加", pt: "Adicionado recentemente", zh: "最近添加", es: "Agregado recientemente", de: "Zuletzt hinzugefügt", fr: "Récemment ajouté", tr: "Son eklenen", tw: "最近新增", uk: "Нещодавно додано", pl: "Ostatnio dodane").to_string(); }
        let now = now();
        let local = |unix: u64| unsafe {
            let ticks = (unix + 11_644_473_600) * 10_000_000; // since 1601
            let ft = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
            let (mut utc, mut t): (SYSTEMTIME, SYSTEMTIME) = (zeroed(), zeroed());
            FileTimeToSystemTime(&ft, &mut utc);
            SystemTimeToTzSpecificLocalTime(null(), &utc, &mut t);
            t
        };
        let today = local(now);
        let midnight = now - (today.wHour as u64 * 3600 + today.wMinute as u64 * 60 + today.wSecond as u64).min(now);
        let t = local(self.opened);
        let time = || unsafe { crate::clock_texts_for(&t, 0x0400, crate::clock_prefs().1.unwrap_or(false), false).0 };
        let day = |format: &str| unsafe {
            let mut b = [0u16; 80];
            let n = GetDateFormatW(0x0400, 0, &t, wide(format).as_ptr(), b.as_mut_ptr(), b.len() as i32).max(1) as usize - 1;
            String::from_utf16_lossy(&b[..n])
        };
        match when(self.opened, now, midnight) {
            When::Now => t!("Только что", "Just now", tw: "剛剛").to_string(),
            When::Minutes(n) => tf!("{} мин назад", "{}m ago", tw: "{} 分鐘前", n),
            When::Hours(n) => tf!("{} ч назад", "{}h ago", tw: "{} 小時前", n),
            When::Yesterday => tf!("Вчера, {}", "Yesterday at {}", tw: "昨天 {}", time()),
            When::Weekday => tf!("{}, {}", "{} at {}", tw: "{} {}", day("dddd"), time()),
            When::Date => day("d MMM"),
        }
    }
}

/// Opens the `i`th file.
pub(in crate::fly) unsafe fn open_recent_file(i: usize) {
    if let Some(f) = recent_files().get(i) {
        if f.app { launch_from_start(&f.path) } else { open(&f.path) }
    }
}

#[cfg(test)]
#[test]
fn a_file_is_dated_as_in_windows_start() {
    let midnight = 1_000_000;
    let now = midnight + 10 * 3600;
    let at = |opened| when(opened, now, midnight);
    assert_eq!(at(now - 5), When::Now);
    assert_eq!(at(now + 50), When::Now, "a clock set back");
    assert_eq!(at(now - 300), When::Minutes(5));
    assert_eq!(at(midnight), When::Hours(10));
    assert_eq!(at(midnight - 1), When::Yesterday);
    assert_eq!(at(midnight - 2 * 24 * 3600), When::Weekday);
    assert_eq!(at(midnight - 8 * 24 * 3600), When::Date);
}
