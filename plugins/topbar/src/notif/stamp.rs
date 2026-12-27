//! Whether Windows' notification store changed since the last look.
use std::time::{Duration, Instant, SystemTime};

// GetNotificationsAsync can make WpnUserService rewrite hundreds of MiB even
// when no toast changed. Use timestamps and sizes as hints only, never read the DB.
pub(super) type Stamp = [Option<(SystemTime, u64)>; 2];

pub(super) fn stamp() -> Stamp {
    let Some(root) = std::env::var_os("LOCALAPPDATA") else { return [None; 2] };
    let dir = std::path::PathBuf::from(root).join(r"Microsoft\Windows\Notifications");
    ["wpndatabase.db", "wpndatabase.db-wal"].map(|name| {
        let file = dir.join(name).metadata().ok()?;
        Some((file.modified().ok()?, file.len()))
    })
}

pub(super) struct Snapshot {
    pub(super) files: Stamp,
    pub(super) at: Instant,
    pub(super) delay: Duration,
}

impl Snapshot {
    pub(super) fn due(&self, files: Stamp, age: Duration) -> bool {
        age >= Duration::from_secs(600) || (files != self.files && age >= self.delay)
    }

    pub(super) fn next_delay(last: Option<&Self>, unchanged: bool) -> Duration {
        match last {
            Some(s) if unchanged => (s.delay * 2).min(Duration::from_secs(30)),
            _ => Duration::from_secs(4),
        }
    }
}
