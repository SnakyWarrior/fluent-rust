//! What the shell asks and tells while it copies, moves and deletes, in our own windows: a file in use, how far it is, what went
//! wrong. Taken names are settled before it starts (copy_plan.rs). It also records what was actually copied, before the next item.
use super::{Outcome, copy_plan::{Clash, Plan, key, settle, taken}, failed, fileop::item, perform, portable::name_of};
use crate::{jobs::Progress, undo::copies::Tracker};
use std::{cell::RefCell, collections::HashSet, ffi::c_void, fs, os::windows::{ffi::OsStrExt, fs::OpenOptionsExt}, path::{Path, PathBuf}, rc::Rc, sync::Arc};
use windows::{core::*, Win32::{Foundation::HWND, UI::Shell::*}};
use winrust_common::tf;

/// One operation of the shell with our windows around it.
pub(super) struct Ours<'a> {
    pub dir: &'a Path,
    pub tracker: Option<&'a Tracker>,
    /// The progress window of a transfer that runs beside the window it belongs to.
    pub job: Option<Arc<Progress>>,
}

#[derive(Default)]
struct Notes {
    /// Files in use the user left out: the shell fails on them, and that is no news.
    left: Vec<PathBuf>,
    errors: Vec<String>,
    stopped: bool,
}

#[implement(IFileOperationProgressSink)]
struct CopySink {
    dir: PathBuf,
    tracker: Option<Tracker>,
    job: Option<Arc<Progress>>,
    agreed: HashSet<PathBuf>,
    notes: Rc<RefCell<Notes>>,
}

fn file_path(it: Ref<IShellItem>) -> Option<PathBuf> { it.ok().ok().and_then(|it| unsafe { name_of(it, SIGDN_FILESYSPATH) }).map(PathBuf::from) }

/// Held by another program: it can be neither read (`gone`: nor taken away).
pub(super) fn held(path: &Path, gone: bool) -> bool {
    let access = 0x8000_0000 | if gone { 0x0001_0000 } else { 0 }; // GENERIC_READ, DELETE
    fs::OpenOptions::new().access_mode(access).share_mode(7).open(path).err().and_then(|e| e.raw_os_error()).is_some_and(crate::in_use::locked)
}

impl CopySink {
    fn stop(&self) -> Result<()> {
        self.notes.borrow_mut().stopped = true;
        Err(COPYENGINE_E_USER_CANCELLED.into())
    }

    /// The last look before an item goes. An error ends the whole operation; there is no other answer.
    fn before(&self, item: Ref<IShellItem>, folder: Ref<IShellItem>, name: &PCWSTR, gone: bool) -> Result<()> {
        if self.job.as_ref().is_some_and(|j| !j.wait()) { return self.stop(); }
        let (Some(from), Some(to)) = (file_path(item), file_path(folder)) else { return Ok(()) };
        if let Some(j) = &self.job { j.set_current(&from); }
        let name = if name.is_null() { None } else { unsafe { name.to_string() }.ok().filter(|n| !n.is_empty()) };
        let Some(target) = name.map(PathBuf::from).or_else(|| from.file_name().map(PathBuf::from)).map(|n| to.join(n)) else { return Ok(()) };
        if fs::symlink_metadata(&from).is_ok_and(|m| m.is_dir()) || crate::jobs::is_itself(&from, &target) { return Ok(()); }
        if taken(&target) && !self.agreed.contains(&key(&target)) {
            // it came after the questions: better to end here than to replace it
            let e = tf!("Операция остановлена: файл «{}» появился там только что.", "Stopped: a file named \"{}\" has just appeared there.", target.file_name().unwrap_or_default().to_string_lossy());
            self.notes.borrow_mut().errors.push(e);
            return self.stop();
        }
        if let Some(j) = &self.job {
            while held(&from, gone) {
                if !j.in_use(&from) {
                    if !j.wait() { return self.stop(); }
                    self.notes.borrow_mut().left.push(from);
                    break;
                }
            }
        }
        Ok(())
    }

    fn after(&self, item: Ref<IShellItem>, hr: HRESULT) {
        if hr.is_ok() || matches!(super::failed(hr.into()), Outcome::Cancelled) { return; }
        let left = item.ok().ok().and_then(|it| unsafe { name_of(it, SIGDN_FILESYSPATH) }).is_some_and(|p| self.notes.borrow().left.contains(&p.into()));
        if left { return; }
        let what = item.ok().ok().and_then(|it| unsafe { name_of(it, SIGDN_NORMALDISPLAY) }).unwrap_or_default();
        self.notes.borrow_mut().errors.push(format!("{what}: {}", hr.message()));
    }
}

impl IFileOperationProgressSink_Impl for CopySink_Impl {
    fn PostCopyItem(&self, _: u32, item: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, hr: HRESULT, new: Ref<IShellItem>) -> Result<()> {
        self.after(item, hr);
        if let Some(tracker) = &self.tracker && hr.is_ok() && hr != COPYENGINE_S_USER_IGNORED && hr != COPYENGINE_S_MERGE && let Some(path) = file_path(new) {
            // by the number of parts: `dir` may be spelled short (8.3) and the new path in full
            let rel: PathBuf = path.components().skip(self.dir.components().count()).collect();
            tracker.copied(&rel, &path);
        }
        Ok(())
    }
    fn StartOperations(&self) -> Result<()> { Ok(()) }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> { Ok(()) }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
    fn PreMoveItem(&self, _: u32, item: Ref<IShellItem>, folder: Ref<IShellItem>, name: &PCWSTR) -> Result<()> { self.before(item, folder, name, true) }
    fn PostMoveItem(&self, _: u32, item: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, hr: HRESULT, _: Ref<IShellItem>) -> Result<()> { self.after(item, hr); Ok(()) }
    fn PreCopyItem(&self, _: u32, item: Ref<IShellItem>, folder: Ref<IShellItem>, name: &PCWSTR) -> Result<()> { self.before(item, folder, name, false) }
    fn PreDeleteItem(&self, _: u32, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
    fn PostDeleteItem(&self, _: u32, item: Ref<IShellItem>, hr: HRESULT, _: Ref<IShellItem>) -> Result<()> { self.after(item, hr); Ok(()) }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
    fn UpdateProgress(&self, total: u32, done: u32) -> Result<()> {
        let Some(j) = &self.job else { return Ok(()) };
        j.set_share(done, total);
        if j.wait() { Ok(()) } else { self.stop() }
    }
    fn ResetTimer(&self) -> Result<()> { Ok(()) }
    fn PauseTimer(&self) -> Result<()> { Ok(()) }
    fn ResumeTimer(&self) -> Result<()> { Ok(()) }
}

/// The clash question of the file manager, over the window `h`.
pub(super) fn ask_over(h: *mut c_void) -> Clash { Box::new(move |from, to| crate::copy_conflicts::ask(h, from, to)) }

/// None of Windows' windows but its question for administrator rights.
pub(super) const QUIET: FILEOPERATION_FLAGS = FILEOPERATION_FLAGS(FOF_ALLOWUNDO.0 | FOF_NOCONFIRMMKDIR.0 | FOF_NOCONFIRMATION.0 | FOF_SILENT.0 | FOF_NOERRORUI.0 | FOFX_SHOWELEVATIONPROMPT.0);

/// Starts an operation whose windows are ours (`ours`), or Windows' for what has no path we could look at, such as a phone.
pub(super) unsafe fn start(h: *mut c_void, ours: bool) -> Result<IFileOperation> {
    unsafe {
        let fo: IFileOperation = windows::Win32::System::Com::CoCreateInstance(&FileOperation, None, windows::Win32::System::Com::CLSCTX_ALL)?;
        fo.SetOwnerWindow(HWND(h))?;
        fo.SetOperationFlags(if ours { QUIET } else { FOF_ALLOWUNDO | FOF_NOCONFIRMMKDIR })?;
        Ok(fo)
    }
}

/// Copies or moves each source to its exact target. Asks about taken names first.
pub(super) fn transfer(h: *mut c_void, cut: bool, items: &[(PathBuf, PathBuf)], ours: Ours, mut clash: Clash) -> Outcome {
    let plan = match settle(cut, items, &mut clash) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::Cancelled,
        Err(e) => return Outcome::Failed(e),
    };
    if plan.steps.is_empty() { return Outcome::Done; }
    let queue = || -> Result<IFileOperation> {
        unsafe {
            let fo = start(h, true)?;
            for (from, target) in &plan.steps {
                let dest = item(&target.parent().ok_or_else(Error::empty)?.to_path_buf())?;
                let name: Vec<u16> = target.file_name().unwrap_or_default().encode_wide().chain([0]).collect();
                let name = PCWSTR(name.as_ptr());
                if cut { fo.MoveItem(&item(from)?, &dest, name, None)? } else { fo.CopyItem(&item(from)?, &dest, name, None)? }
            }
            Ok(fo)
        }
    };
    match queue() {
        Ok(fo) => unsafe { run(fo, ours, plan) },
        Err(e) => failed(e),
    }
}

pub(super) unsafe fn run(fo: IFileOperation, ours: Ours, plan: Plan) -> Outcome {
    let notes = Rc::new(RefCell::new(Notes::default()));
    let sink: IFileOperationProgressSink = CopySink {
        dir: ours.dir.to_owned(), tracker: ours.tracker.cloned(), job: ours.job, agreed: plan.agreed, notes: notes.clone(),
    }.into();
    // A provider without progress events gets no verified entries. Undo leaves them alone.
    let outcome = unsafe {
        let cookie = match fo.Advise(&sink) {
            Ok(c) => c,
            Err(e) => return Outcome::Failed(e.message()), // without it a taken name would be replaced unasked
        };
        let outcome = perform(fo.clone());
        let _ = fo.Unadvise(cookie);
        outcome
    };
    let notes = notes.take();
    if !notes.errors.is_empty() {
        let more = if notes.errors.len() > 5 { "\n\u{2026}" } else { "" };
        return Outcome::Failed(notes.errors[..notes.errors.len().min(5)].join("\n") + more);
    }
    if notes.stopped { Outcome::Cancelled } else { outcome }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};

    fn tree(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rx-ours-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        for p in ["from/f/sub", "to/f/sub"] { fs::create_dir_all(d.join(p)).unwrap(); }
        for p in ["from/f/a.txt", "from/f/b.txt", "from/f/sub/c.txt"] { fs::write(d.join(p), "new").unwrap(); }
        for p in ["to/f/a.txt", "to/f/sub/c.txt"] { fs::write(d.join(p), "old").unwrap(); }
        d
    }

    fn go(d: &Path, cut: bool, clash: Clash) -> Outcome {
        let items = [(d.join("from").join("f"), d.join("to").join("f"))];
        transfer(std::ptr::null_mut(), cut, &items, Ours { dir: &d.join("to"), tracker: None, job: None }, clash)
    }

    #[test]
    fn names_taken_inside_a_merged_folder_are_asked_about_one_by_one() {
        unsafe { OleInitialize(None).unwrap() };
        for cut in [false, true] {
            let d = tree(if cut { "move" } else { "copy" });
            let read = |p: &str| fs::read_to_string(d.join(p)).unwrap_or_default();
            // keeps a.txt, replaces c.txt
            let asked = Rc::new(RefCell::new(vec![]));
            let seen = asked.clone();
            let outcome = go(&d, cut, Box::new(move |_, to| {
                let name = to.file_name().unwrap().to_string_lossy().into_owned();
                seen.borrow_mut().push(name.clone());
                Ok(Some((name == "c.txt", false)))
            }));
            let mut names = asked.take();
            names.sort();
            assert_eq!(names, ["a.txt", "c.txt"], "cut: {cut}");
            assert_eq!([read("to/f/a.txt"), read("to/f/b.txt"), read("to/f/sub/c.txt")], ["old", "new", "new"], "cut: {cut}, {outcome:?}");
            assert_eq!(read("from/f/a.txt"), "new", "what was left out stays where it was");
            assert_eq!(d.join("from/f/b.txt").exists(), !cut);
            assert_eq!(outcome, Outcome::Done);
            let _ = fs::remove_dir_all(&d);
        }
        unsafe { OleUninitialize() };
    }

    #[test]
    fn one_answer_can_stand_for_all_and_cancel_changes_nothing_more() {
        unsafe { OleInitialize(None).unwrap() };
        let d = tree("all");
        let read = |p: &str| fs::read_to_string(d.join(p)).unwrap_or_default();
        let times = Rc::new(std::cell::Cell::new(0));
        let n = times.clone();
        assert_eq!(go(&d, false, Box::new(move |_, _| { n.set(n.get() + 1); Ok(Some((false, true))) })), Outcome::Done);
        assert_eq!((times.get(), read("to/f/a.txt"), read("to/f/sub/c.txt")), (1, "old".into(), "old".into()));
        assert_eq!(go(&d, false, Box::new(|_, _| Ok(None))), Outcome::Cancelled);
        assert_eq!((read("to/f/a.txt"), read("to/f/sub/c.txt")), ("old".into(), "old".into()));
        let _ = fs::remove_dir_all(&d);
        unsafe { OleUninitialize() };
    }
    #[test]
    fn two_files_of_one_name_and_a_copy_beside_itself_lose_nothing() {
        unsafe { OleInitialize(None).unwrap() };
        let d = tree("twice");
        let read = |p: &str| fs::read_to_string(d.join(p)).unwrap_or_default();
        fs::write(d.join("from/a.txt"), "first").unwrap();
        let ours = |dir| Ours { dir, tracker: None, job: None };
        let to = d.join("to");
        let items = [(d.join("from").join("a.txt"), to.join("a.txt")), (d.join("from").join("f").join("a.txt"), to.join("a.txt"))];
        assert_eq!(transfer(std::ptr::null_mut(), false, &items, ours(&to), Box::new(|_, _| Ok(Some((false, false))))), Outcome::Done);
        assert_eq!(read("to/a.txt"), "first", "the second was left out");
        let file = to.join("a.txt");
        let same = [(file.clone(), file)];
        assert_eq!(transfer(std::ptr::null_mut(), false, &same, ours(&to), Box::new(|_, _| panic!("asked"))), Outcome::Done);
        assert_eq!((read("to/a.txt"), read("to/a (2).txt")), ("first".into(), "first".into()), "a new name beside it");
        assert_eq!(transfer(std::ptr::null_mut(), true, &same, ours(&to), Box::new(|_, _| panic!("asked"))), Outcome::Done);
        assert_eq!(fs::read_dir(&to).unwrap().count(), 3, "moved to where it is");
        // a name nobody was asked about, taken while the shell was at it
        let fo = unsafe { start(std::ptr::null_mut(), true).unwrap() };
        unsafe { fo.CopyItem(&item(&d.join("from").join("f").join("a.txt")).unwrap(), &item(&to).unwrap(), PCWSTR::null(), None).unwrap() };
        assert!(matches!(unsafe { run(fo, ours(&to), Plan::default()) }, Outcome::Failed(_)));
        assert_eq!(read("to/a.txt"), "first");
        let _ = fs::remove_dir_all(&d);
        unsafe { OleUninitialize() };
    }
}
