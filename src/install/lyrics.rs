//! The mod file of Rusty lyrics (plugins/rusty-lyrics), which earlier releases put in: taken away with the bar. A test target, `std` only.
use std::{fs, path::Path};

const MOD: &str = "rusty-lyrics.txt";
const SETTINGS: &str = r"settings\rusty-lyrics.ini"; // the program makes it on its first run

/// Takes it away together with the settings: after another install the lyrics are off again.
pub(crate) fn remove(mods: &Path) {
    for f in [MOD, SETTINGS] {
        let _ = fs::remove_file(mods.join(f));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uninstalling_takes_its_two_files_and_nothing_else() {
        let mods = std::env::temp_dir().join(format!("winrust-lyrics-{}", std::process::id()));
        fs::create_dir_all(mods.join("settings")).unwrap();
        for f in [MOD, SETTINGS, "other.txt"] { fs::write(mods.join(f), "x").unwrap(); }
        remove(&mods);
        let left: Vec<bool> = [MOD, SETTINGS, "other.txt"].iter().map(|f| mods.join(f).exists()).collect();
        let _ = fs::remove_dir_all(&mods);
        assert_eq!(left, [false, false, true]);
    }
}
