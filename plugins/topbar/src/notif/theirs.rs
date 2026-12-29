//! Windows' own pop-ups beside Explorer. They stand at the bottom of the screen, over a bar Windows knows nothing of, so in
//! the Windows 11 styles ours come up in their place. Windows shows its window anew for every notification: it is hidden each
//! time, and nothing stays changed. One with buttons of its own (an answer, a call, "snooze") is left to Windows, only lifted
//! off the bar: a listener cannot press them.
use super::*;
use std::{sync::atomic::AtomicBool, time::Duration};
use windows_sys::Win32::{Foundation::{HWND, RECT}, Graphics::Dwm::DwmGetWindowAttribute, UI::WindowsAndMessaging::*};

/// Theirs is on screen.
static UP: AtomicBool = AtomicBool::new(false);
pub fn up() -> bool { UP.load(Relaxed) }

/// When `poll` last found some, and whether Windows is left to show one of them.
pub(super) static POLLED: Mutex<Option<(Instant, bool)>> = Mutex::new(None);

/// When theirs was last let be seen.
static SHOWN: Mutex<Option<Instant>> = Mutex::new(None);
pub(super) fn just() -> bool { SHOWN.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(6)) }

const MARGINED: i32 = 396; // the card of 364 with 16 on each side

unsafe fn cloaked(w: HWND) -> bool {
    let mut c = 0u32;
    unsafe { DwmGetWindowAttribute(w, 14, (&raw mut c).cast(), 4) != 0 || c != 0 }
}

unsafe fn is_theirs(w: HWND) -> bool {
    let mut class = [0u16; 32];
    let n = unsafe { GetClassNameW(w, class.as_mut_ptr(), 32) } as usize;
    if String::from_utf16_lossy(&class[..n]) != "Windows.UI.Core.CoreWindow" { return false; }
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetWindowRect(w, &mut r) };
    ((r.right - r.left) - crate::sc(MARGINED)).abs() <= 3 && unsafe { crate::exe_of(w) }.to_lowercase().ends_with("shellexperiencehost.exe")
}

/// A window was shown (0x8002) or uncloaked (0x8018).
pub unsafe fn event(ev: u32, w: HWND) {
    if !matches!(ev, 0x8002 | 0x8018) || up() || !crate::fluent() || crate::opt(crate::Opt::NoToasts) != 0 { return; }
    if LIST.lock().unwrap().is_none() || unsafe { !is_theirs(w) || cloaked(w) } { return; } // without the list ours would have nothing to show
    unsafe { ShowWindow(w, SW_HIDE) };
    let w = w as isize;
    if !crate::shared::spawn(move || unsafe { instead(w as HWND) }) { unsafe { ShowWindow(w as HWND, SW_SHOWNA) }; }
}

unsafe fn instead(w: HWND) {
    let _busy = BUSY.enter();
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    if crate::fly::NOTES_SHOW.load(Relaxed) { // in the open notification centre, those with buttons too
        refresh_list(true);
        remember_list();
        unsafe { PostMessageW(super::super::BAR.load(Relaxed) as HWND, super::super::TOAST, 0, 0) };
        return;
    }
    let look = || {
        refresh_list(true);
        LIST.lock().unwrap().as_ref().map(|v| fresh(&mut SEEN.lock().unwrap(), v)).unwrap_or_default()
    };
    let mut new = look();
    for _ in 0..18 { // the list may be late by a second and more
        if !new.is_empty() { break; }
        std::thread::sleep(Duration::from_millis(80));
        new = look();
    }
    if new.is_empty() {
        // the bar's own look was first, and ours is up already
        if POLLED.lock().unwrap().is_some_and(|(at, left)| !left && at.elapsed() < Duration::from_secs(6)) { return; }
        unsafe { give_back(w) };
        look(); // what came while theirs was up has been seen
        return;
    }
    let mut files = stamp();
    loop {
        let (theirs, ours) = share(std::mem::take(&mut new));
        if !ours.is_empty() { pop_up(ours); }
        if !theirs.is_empty() {
            unsafe { give_back(w) };
            look();
            return;
        }
        // while theirs is up, though hidden, the next one comes without its window being shown anew
        while unsafe { IsWindow(w) != 0 && !cloaked(w) } && stamp() == files { std::thread::sleep(Duration::from_millis(250)); }
        if unsafe { IsWindow(w) == 0 || cloaked(w) } { return; }
        files = stamp();
        new = look();
    }
}

/// Lets theirs be seen after all, clear of the bar, and keeps it there until it goes.
unsafe fn give_back(w: HWND) {
    UP.store(true, Relaxed);
    *SHOWN.lock().unwrap() = Some(Instant::now());
    let _aware = crate::tiler::Aware::new();
    unsafe {
        lift(w);
        ShowWindow(w, SW_SHOWNA);
        let mut n = 0u32;
        while IsWindow(w) != 0 && !cloaked(w) && n < 20_000 {
            lift(w);
            std::thread::sleep(Duration::from_millis(if n < 60 { 15 } else { 50 }));
            n += 1;
        }
    }
    *SHOWN.lock().unwrap() = Some(Instant::now());
    UP.store(false, Relaxed);
}

/// Those left to Windows, and ours.
pub(super) fn share(new: Vec<Note>) -> (Vec<Note>, Vec<Note>) {
    if !crate::fluent() { return (Vec::new(), new); }
    let payloads = payloads();
    new.into_iter().partition(|n| buttons(&payloads, n))
}

unsafe fn lift(w: HWND) {
    let (mut r, mut b) = (RECT { left: 0, top: 0, right: 0, bottom: 0 }, RECT { left: 0, top: 0, right: 0, bottom: 0 });
    unsafe {
        if GetWindowRect(w, &mut r) == 0 || GetWindowRect(super::super::BAR.load(Relaxed) as HWND, &mut b) == 0 { return; }
        if let Some(y) = lifted([r.left, r.top, r.right, r.bottom], [b.left, b.top, b.right, b.bottom]) {
            SetWindowPos(w, std::ptr::null_mut(), r.left, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

/// The top it gets when the bar runs along under it.
fn lifted(r: [i32; 4], bar: [i32; 4]) -> Option<i32> {
    let across = bar[2] - bar[0] > bar[3] - bar[1] && bar[0] < r[2] && bar[2] > r[0];
    (r[3] > r[1] && across && r[3] > bar[1] && r[1] < bar[3] && r[1] + r[3] < bar[1] + bar[3]).then(|| bar[1] - (r[3] - r[1]))
}

/// The notifications as their programs wrote them, out of what Windows' store wrote last.
fn payloads() -> Vec<String> {
    const MOST: u64 = 16 << 20;
    let Some(root) = std::env::var_os("LOCALAPPDATA") else { return Vec::new() };
    let file = std::path::PathBuf::from(root).join(r"Microsoft\Windows\Notifications\wpndatabase.db-wal");
    if file.metadata().map_or(true, |m| m.len() > MOST) { return Vec::new(); }
    split(&std::fs::read(file).unwrap_or_default())
}

fn split(raw: &[u8]) -> Vec<String> {
    let find = |from: usize, what: &[u8]| raw[from..].windows(what.len()).position(|s| s == what).map(|i| from + i);
    let (mut out, mut at) = (Vec::new(), 0);
    while let Some(i) = find(at, b"<toast") {
        let Some(end) = find(i, b"</toast>") else { break };
        out.push(String::from_utf8_lossy(&raw[i..end]).into_owned());
        at = end;
    }
    out
}

/// Whether `n` came with buttons or a field; what only stands in its menu does not count.
fn buttons(payloads: &[String], n: &Note) -> bool {
    let plain = |s: &str| s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&").split_whitespace().collect::<Vec<_>>().join(" ");
    let last = n.text.lines().next().unwrap_or_default();
    payloads.iter().filter(|p| { let p = plain(p); p.contains(&n.title) && p.contains(last) }).any(|p| {
        p.contains("<input") || p.split("<action").skip(1).any(|a| {
            let tag = a.split('>').next().unwrap_or_default();
            !tag.starts_with('s') && !tag.to_lowercase().contains("contextmenu") // not <actions>
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theirs_stands_on_the_bar() {
        let bar = [0, 1392, 2560, 1440];
        assert_eq!(lifted([2164, 1288, 2560, 1440], bar), Some(1240));
        assert_eq!(lifted([2164, 1240, 2560, 1392], bar), None); // there already
        assert_eq!(lifted([2164, 1440, 2560, 1440], bar), None); // nothing in it yet
        assert_eq!(lifted([2164, 1288, 2560, 1440], [0, 0, 2560, 48]), None); // a bar at the top
        assert_eq!(lifted([2164, 1288, 2560, 1440], [2512, 0, 2560, 1440]), None);
    }

    #[test]
    fn only_buttons_on_the_card_leave_it_to_windows() {
        let raw = b"x<toast><text>A &amp; B</text><text>one</text></toast>..<toast launch='1'><text>Chat</text><text>hi  there</text><actions><action content='Off' placement='contextMenu'/></actions></toast>\0<toast><text>Call</text><actions><action content='Answer'/></actions></toast><toast><text>cut";
        let p = split(raw);
        assert_eq!(p.len(), 3);
        let n = |title: &str, text: &str| Note { title: title.into(), text: text.into(), ..Default::default() };
        assert!(!buttons(&p, &n("A & B", "one")));
        assert!(!buttons(&p, &n("Chat", "hi there")));
        assert!(buttons(&p, &n("Call", "")));
        assert!(!buttons(&p, &n("Gone", "")));
    }
}
