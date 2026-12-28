//! What a program said when it crashed. The releases end on any panic (`panic = "abort"`) and the windows programs have
//! no console, so without this file only an address in the Event Viewer is left.
use std::{io::Write, path::{Path, PathBuf}, sync::{OnceLock, atomic::{AtomicBool, Ordering::SeqCst}, mpsc}, time::Duration};
use windows_sys::Win32::System::Diagnostics::Debug::{EXCEPTION_CONTINUE_SEARCH, EXCEPTION_POINTERS, SetUnhandledExceptionFilter};

const MAX: u64 = 256 * 1024; // past this size the file starts anew

/// Adds the crashes of this program to %LOCALAPPDATA%\WinRust\<name>-crash.log. Call it first in `main`.
pub fn log_panics(name: &'static str) {
    std::panic::set_hook(Box::new(move |info| {
        if let Some(file) = log_file(name) { record(&file, info); }
    }));
}

pub fn log_file(name: &str) -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|base| Path::new(&base).join("WinRust").join(format!("{name}-crash.log")))
}

type Then = Box<dyn Fn() + Send + Sync>;
static THEN: OnceLock<Then> = OnceLock::new();
static GONE: AtomicBool = AtomicBool::new(false);

/// For a program that stands in for one of Windows: `then` runs once when it crashes, by a panic or by a fault in the code of
/// others, and brings Windows' own back. A panic is written to `file` first.
pub fn stand_in(file: Option<PathBuf>, then: impl Fn() + Send + Sync + 'static) {
    if THEN.set(Box::new(then)).is_err() { return; }
    std::panic::set_hook(Box::new(move |info| {
        if let Some(file) = &file { record(file, info); }
        step_down();
    }));
    unsafe { SetUnhandledExceptionFilter(Some(on_fault)) };
}

unsafe extern "system" fn on_fault(_: *const EXCEPTION_POINTERS) -> i32 {
    step_down();
    EXCEPTION_CONTINUE_SEARCH // Windows reports the crash and ends the program as ever
}

/// In a thread of its own, for the crashed one may have no stack left; not waited for long, for it may hold what that thread needs.
pub(crate) fn step_down() {
    let Some(then) = THEN.get() else { return };
    if GONE.swap(true, SeqCst) { return; }
    let (done, wait) = mpsc::channel();
    let ran = std::thread::Builder::new().spawn(move || {
        then();
        _ = done.send(());
    });
    if ran.is_ok() { _ = wait.recv_timeout(Duration::from_secs(5)); }
}

#[cfg(test)]
#[test]
fn what_stands_in_steps_down_once() {
    use std::sync::atomic::AtomicU32;
    static RUNS: AtomicU32 = AtomicU32::new(0);
    let before = std::panic::take_hook();
    stand_in(None, || _ = RUNS.fetch_add(1, SeqCst));
    std::panic::set_hook(before);
    step_down();
    step_down();
    assert_eq!(RUNS.load(SeqCst), 1);
}

/// Adds one crash to `file`: for a hook that does more than write.
pub fn record(file: &Path, what: &dyn std::fmt::Display) {
    if let Some(dir) = file.parent() { let _ = std::fs::create_dir_all(dir); }
    let anew = file.metadata().is_ok_and(|m| m.len() > MAX);
    let Ok(mut f) = std::fs::OpenOptions::new().create(true).write(true).append(!anew).truncate(anew).open(file) else { return };
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // the text first: when memory has run out, the stack may not come
    let _ = writeln!(f, "[{secs}] {} {what}", env!("CARGO_PKG_VERSION"));
    let _ = writeln!(f, "{}", std::backtrace::Backtrace::force_capture());
}

#[cfg(test)]
#[test]
fn crashes_are_added_until_the_file_is_too_big() {
    let file = std::env::temp_dir().join(format!("winrust-crash-{}", std::process::id())).join("x-crash.log");
    record(&file, &"first");
    record(&file, &"second");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("first") && text.contains("second"));
    std::fs::write(&file, vec![b' '; MAX as usize + 1]).unwrap();
    record(&file, &"third");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.starts_with('[') && text.contains("third"));
    std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
}
