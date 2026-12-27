//! What takes too long to read on the window's thread: read once in a thread of its own, then the page is drawn again.

use super::*;
use std::sync::{Mutex, atomic::{AtomicBool, Ordering::SeqCst}};

pub(crate) struct Slow<T: Send + 'static> { value: Mutex<Option<T>>, asked: AtomicBool, read: fn() -> T }

impl<T: Clone + Send + 'static> Slow<T> {
    pub(crate) const fn new(read: fn() -> T) -> Self { Self { value: Mutex::new(None), asked: AtomicBool::new(false), read } }

    /// What was read; None while it is still being read.
    pub(crate) fn get(&'static self) -> Option<T> {
        let there = self.value.lock().ok()?.clone();
        if there.is_none() && !self.asked.swap(true, SeqCst) { self.again(); }
        there
    }

    /// Reads it again; the old value stays until then.
    pub(crate) fn again(&'static self) {
        self.asked.store(true, SeqCst);
        std::thread::spawn(|| {
            let v = (self.read)();
            if let Ok(mut now) = self.value.lock() { *now = Some(v); }
            ping();
        });
    }
}

/// The apps of this PC: what Windows calls them (an id) and their name.
pub(crate) static APPS: Slow<Vec<(String, String)>> = Slow::new(|| {
    use windows::Win32::{System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree}, UI::Shell::{BHID_EnumItems, IEnumShellItems, IShellItem, SHCreateItemFromParsingName, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING}};
    let text = |i: &IShellItem, how: SIGDN| unsafe {
        let p = i.GetDisplayName(how).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s
    };
    let list = || -> windows::core::Result<Vec<(String, String)>> {
        unsafe {
            _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let folder: IShellItem = SHCreateItemFromParsingName(windows::core::w!("shell:AppsFolder"), None)?;
            let all: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
            let mut out = vec![];
            loop {
                let (mut one, mut got) = ([None; 1], 0);
                if all.Next(&mut one, Some(&mut got)).is_err() || got == 0 { return Ok(out); }
                if let Some(i) = &one[0] && let (Some(id), Some(name)) = (text(i, SIGDN_PARENTRELATIVEPARSING), text(i, SIGDN_NORMALDISPLAY)) { out.push((id, name)); }
            }
        }
    };
    list().unwrap_or_default()
});

/// The name of the app Windows calls `id`: an app's id, a package's name or the path of a program.
pub(crate) fn app_name(apps: &[(String, String)], id: &str) -> Option<String> {
    let own = |k: &str| k.eq_ignore_ascii_case(id) || k.split_once('!').is_some_and(|p| p.0.eq_ignore_ascii_case(id));
    if let Some(a) = apps.iter().find(|a| own(&a.0)) { return Some(a.1.clone()); }
    let given = winrust_common::reg::get_text(&format!(r"HKCU\Software\Classes\AppUserModelId\{id}"), "DisplayName").filter(|s| !s.is_empty() && !s.starts_with('@') && !s.starts_with("ms-resource"));
    given.or_else(|| {
        let file = id.rsplit(['\\', '#']).next()?;
        (file.len() > 4 && file.is_char_boundary(file.len() - 4) && file[file.len() - 4..].eq_ignore_ascii_case(".exe")).then(|| file[..file.len() - 4].to_string())
    })
}

#[cfg(test)]
#[test]
fn an_app_is_found_by_its_id_its_package_or_its_file() {
    let apps = [("Maker.App_1x!Main".to_string(), "The App".to_string())];
    assert_eq!(app_name(&apps, "maker.app_1x!main").as_deref(), Some("The App"));
    assert_eq!(app_name(&apps, "Maker.App_1x").as_deref(), Some("The App"));
    assert_eq!(app_name(&apps, "C:#Tools#Pen.exe").as_deref(), Some("Pen"));
    assert_eq!(app_name(&apps, "Nobody.Knows.This.One"), None);
}
