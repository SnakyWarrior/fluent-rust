//! What a copy or a move will do, settled before it starts: every file whose name is taken is asked about, and what is left out
//! is never given to the shell. The shell has no documented way to leave an item out once it runs; it would replace the file.
use std::{collections::HashSet, fs, io::ErrorKind, path::{Path, PathBuf}};

/// "What of this name?" (source, target): (replace it, the same for all others). None ends everything.
pub(super) type Clash = Box<dyn FnMut(&Path, &Path) -> Result<Option<(bool, bool)>, String>>;

#[derive(Default)]
pub(super) struct Plan {
    /// Source and exact target. A folder is whole unless something in it is left out.
    pub steps: Vec<(PathBuf, PathBuf)>,
    /// The files that may be replaced.
    pub agreed: HashSet<PathBuf>,
}

/// The same file under any spelling (short names, case).
pub(super) fn key(p: &Path) -> PathBuf {
    let full = p.parent().and_then(|d| fs::canonicalize(d).ok()).zip(p.file_name()).map_or_else(|| p.to_owned(), |(d, n)| d.join(n));
    PathBuf::from(full.to_string_lossy().to_lowercase())
}

/// A file stands there, or something we may not look at.
pub(super) fn taken(target: &Path) -> bool {
    match fs::symlink_metadata(target) {
        Ok(m) => !m.is_dir(),
        Err(e) => !matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory),
    }
}

struct Work<'a> { cut: bool, plan: Plan, going: HashSet<PathBuf>, all: Option<bool>, clash: &'a mut Clash }

/// Err(None): the user ended it.
type Step = Result<bool, Option<String>>;

impl Work<'_> {
    /// True when all of `from` goes.
    fn visit(&mut self, from: &Path, target: &Path) -> Step {
        let mut whole = (from.to_owned(), target.to_owned());
        let dir = fs::symlink_metadata(from).is_ok_and(|m| m.is_dir());
        if crate::jobs::is_itself(from, target) {
            // moved to where it is: nothing to do, unless only the case changes; a copy gets a name beside it
            if self.cut && from.file_name() == target.file_name() { return Ok(true); }
            if !self.cut { whole.1 = crate::jobs::free_name(target.parent().unwrap_or(target), &target.file_name().unwrap_or_default().to_string_lossy(), dir); }
        } else {
            if dir && fs::metadata(target).is_ok_and(|m| m.is_dir()) && let Ok(inside) = fs::read_dir(from) {
                let start = self.plan.steps.len();
                let mut all = true;
                for e in inside {
                    let e = e.map_err(|e| Some(format!("{}: {e}", from.display())))?;
                    all &= self.visit(&e.path(), &target.join(e.file_name()))?;
                }
                if !all { return Ok(false); }
                self.plan.steps.truncate(start);
            } else if !dir {
                let id = key(target);
                if (!self.going.insert(id.clone()) || taken(target)) && !self.replace(from, target, id)? { return Ok(false); }
            }
        }
        self.plan.steps.push(whole);
        Ok(true)
    }

    fn replace(&mut self, from: &Path, target: &Path, id: PathBuf) -> Step {
        let replace = match self.all {
            Some(r) => r,
            None => {
                let (replace, all) = (self.clash)(from, target).map_err(Some)?.ok_or(None)?;
                if all { self.all = Some(replace); }
                replace
            }
        };
        if replace { self.plan.agreed.insert(id); }
        Ok(replace)
    }
}

/// Asks about everything first. Ok(None): the user ended it, and nothing has changed.
pub(super) fn settle(cut: bool, items: &[(PathBuf, PathBuf)], clash: &mut Clash) -> Result<Option<Plan>, String> {
    let mut w = Work { cut, plan: Plan::default(), going: HashSet::new(), all: None, clash };
    for (from, target) in items {
        match w.visit(from, target) {
            Ok(_) => {}
            Err(None) => return Ok(None),
            Err(Some(e)) => return Err(e),
        }
    }
    Ok(Some(w.plan))
}
