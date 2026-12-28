use crate::{layout::{APP, App, OTHER, Tree}, paint::paint};
use crate::scan::{ScanReq, ScanResult, post_or_drop};
use crate::wide;
use std::ptr::null;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives},
    UI::{HiDpi::GetDpiForSystem, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use winrust_common::mft::*;
use winrust_common::tf;

const WM_DONE: u32 = WM_APP + 1; // lparam = Box<Result<(Tree, Vec<ScanIssue>), String>>, wparam = the scan it answers
const DRIVE_FIXED: u32 = 3;

pub(crate) fn fixed_drives() -> Vec<char> {
    let mask = unsafe { GetLogicalDrives() };
    ('A'..='Z').filter(|c| mask & (1 << (*c as u8 - b'A')) != 0 && unsafe { GetDriveTypeW(wide(&format!("{c}:\\")).as_ptr()) } == DRIVE_FIXED).collect()
}

pub(crate) fn issue_status(issues: &[ScanIssue]) -> String {
    match issues {
        [] => String::new(),
        [one] => one.message(),
        [first, rest @ ..] => format!("{} (+{})", first.message(), rest.len()),
    }
}

pub(crate) fn footer_text(status: &str, hover: Option<String>, hint: impl FnOnce() -> String) -> String {
    match hover {
        Some(s) => s,
        None if !status.is_empty() => status.to_string(),
        None => hint(),
    }
}

pub(crate) fn is_key_repeat(lp: LPARAM) -> bool {
    (lp & (1 << 30)) != 0
}

fn post_done(req: ScanReq, r: ScanResult) {
    post_or_drop(r, |ptr| unsafe { PostMessageW(req.hwnd as HWND, WM_DONE, req.id, ptr as isize) != 0 });
}

pub(crate) fn rescan(hwnd: HWND, drive: char) {
    let n = APP.with_borrow_mut(|a| {
        a.history.clear();
        a.navigate(ROOT, 0);
        (a.tree, a.drive) = (None, drive);
        a.status = tf!("Чтение диска {drive}: ...", "Reading drive {drive}: ...", ar: "جارٍ قراءة محرك الأقراص {drive}: ...", ja: "ドライブ {drive}: を読み込んでいます...", pt: "Lendo a unidade {drive}: ...", zh: "正在读取 {drive}: 驱动器…", cs: "Čtení disku {drive}: ...", es: "Leyendo la unidad {drive}: ...", de: "Laufwerk {drive}: wird gelesen: ...", fr: "Lecture du lecteur {drive}…", tr: "{drive} sürücüsü okunuyor: ...", tw: "正在讀取磁碟機 {drive}:…", ko: "드라이브 {drive}: 읽는 중...", uk: "Читання диска {drive}: ...", pl: "Odczytywanie dysku {drive}: ...");
        a.scan += 1;
        a.scan
    });
    unsafe { InvalidateRect(hwnd, null(), 0) };
    crate::scan::start(ScanReq { id: n, hwnd: hwnd as isize, drive }, post_done);
}

/// A dark caption on the dark styles (#301).
pub(crate) unsafe fn title_bar(hwnd: HWND) {
    let dark = !winrust_common::style::style().light() as i32;
    unsafe {
        DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, &dark as *const _ as _, 4);
        winrust_common::style::mica_again(hwnd);
        SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED); // our own frame comes and goes with the look
    }
}

pub(crate) fn up(hwnd: HWND) {
    APP.with_borrow_mut(App::back);
    unsafe { InvalidateRect(hwnd, null(), 0) };
}

pub(crate) unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if msg == winrust_common::style::msg() {
            winrust_common::style::reload(); // the style changed in the bar's menu
            title_bar(hwnd);
            winrust_common::icons::apply(hwnd, 1);
            InvalidateRect(hwnd, null(), 0);
            return 0;
        }
        if let Some(r) = crate::chrome::message(hwnd, msg, wp, lp) {
            return r;
        }
        match msg {
            WM_CREATE => {
                let dpi = GetDpiForSystem() as i32;
                let f = CreateFontW(-(15 * dpi / 96), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide(winrust_common::style::sans_face()).as_ptr());
                APP.with_borrow_mut(|a| (a.dpi, a.font) = (dpi, f as isize));
                0
            }
            WM_PAINT => {
                paint(hwnd);
                0
            }
            WM_ERASEBKGND => 1,
            WM_DONE => {
                let r = *Box::from_raw(lp as *mut Result<(Tree, Vec<ScanIssue>), String>);
                if wp != APP.with_borrow(|a| a.scan) {
                    return 0;
                }
                match r {
                    Ok((t, issues)) => APP.with_borrow_mut(|a| {
                        a.status = issue_status(&issues);
                        a.tree = Some(t);
                    }),
                    Err(e) => APP.with_borrow_mut(|a| a.status = e),
                }
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_MOUSEMOVE | 0x02A3 => { // WM_MOUSELEAVE comes with 0, 0: no cell is there
                let mut rc: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut rc);
                for r in APP.with_borrow_mut(|a| a.hover(lp, rc)) {
                    InvalidateRect(hwnd, &r, 0);
                }
                0
            }
            WM_LBUTTONDOWN => {
                let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
                let act = APP.with_borrow_mut(|a| {
                    let id = a.cells[a.hit(lp)?].1;
                    if id == OTHER {
                        a.enter(id);
                        return None;
                    }
                    let t = a.tree.as_ref()?;
                    let path = path_of(&t.recs, id, a.drive).0;
                    if t.recs[&id].dir && !ctrl {
                        // Click: open folder
                        a.enter(id);
                        None
                    } else {
                        // Ctrl+Click: reveal in Explorer
                        Some(path)
                    }
                });
                if let Some(p) = act {
                    winrust_common::reveal(&p);
                }
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_RBUTTONDOWN => {
                up(hwnd);
                0
            }
            m if m == winrust_common::shortcuts::msg() => {
                winrust_common::shortcuts::reload();
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                use winrust_common::shortcuts::{current_mods, get, Action};
                let (vk, mods) = (wp as u32, current_mods());
                let is = |a: Action| get(a).matches(mods, vk);
                if vk == VK_ESCAPE as u32 && mods == 0 {
                    if !is_key_repeat(lp) {
                        DestroyWindow(hwnd);
                    }
                } else if is(Action::DiskUp) {
                    up(hwnd);
                } else if is(Action::DiskRefresh) {
                    if !is_key_repeat(lp) {
                        rescan(hwnd, APP.with_borrow(|a| a.drive));
                    }
                } else if is(Action::DiskNextDrive) {
                    if !is_key_repeat(lp) {
                        let (d, all) = (APP.with_borrow(|a| a.drive), fixed_drives());
                        // a USB disk is not in the list: from there to the first one
                        let n = all.iter().position(|&c| c == d).map_or(0, |n| (n + 1) % all.len());
                        if let Some(&next) = all.get(n) {
                            rescan(hwnd, next);
                        }
                    }
                } else if msg == WM_SYSKEYDOWN {
                    return DefWindowProcW(hwnd, msg, wp, lp); // Alt+F4, Alt+Space
                }
                0
            }
            WM_DESTROY => {
                winrust_common::window_memory::save(hwnd, "wiztree");
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{ScanQueue, ScanReq, post_or_drop, run_loop};
    use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};

    #[test]
    fn key_repeat_detects_previous_key_state_bit() {
        assert!(!is_key_repeat(0));
        assert!(!is_key_repeat(1));
        assert!(!is_key_repeat(0x003F_0001));
        assert!(!is_key_repeat((1 << 29) | 1));
        assert!(is_key_repeat(1 << 30));
        assert!(is_key_repeat((1 << 30) | 0x003F_0001));
        assert!(is_key_repeat((1 << 30) | (1 << 29) | 1));
        assert!(is_key_repeat(-1));
    }

    #[test]
    fn scan_queue_single_flight_coalesces_bursts() {
        let mut q = ScanQueue::new();
        let r1 = ScanReq { id: 1, hwnd: 10, drive: 'C' };
        let r2 = ScanReq { id: 2, hwnd: 10, drive: 'D' };
        let r3 = ScanReq { id: 3, hwnd: 10, drive: 'E' };
        let r4 = ScanReq { id: 4, hwnd: 10, drive: 'C' };

        assert!(!q.is_active());
        assert!(q.enqueue(r1));
        assert!(q.is_active());

        // Rapid burst while r1 is active coalesces to only the newest request.
        assert!(!q.enqueue(r2));
        assert!(!q.enqueue(r3));
        assert!(!q.enqueue(r4));
        assert!(q.is_active());

        // Finishing r1 pops r4 and keeps the worker active.
        assert_eq!(q.finish(), Some(r4));
        assert!(q.is_active());

        // Finishing r4 with no pending work clears active.
        assert_eq!(q.finish(), None);
        assert!(!q.is_active());

        // A new request after idle starts a new worker again.
        let r5 = ScanReq { id: 5, hwnd: 10, drive: 'F' };
        assert!(q.enqueue(r5));
        assert!(q.is_active());
        assert_eq!(q.take_pending(), None);
        assert!(q.is_active());
        assert_eq!(q.finish(), None);
        assert!(!q.is_active());
    }

    #[test]
    fn scan_loop_drops_stale_result_and_runs_only_latest_pending() {
        let queue = Mutex::new(ScanQueue::new());
        let r1 = ScanReq { id: 1, hwnd: 99, drive: 'C' };
        let r2 = ScanReq { id: 2, hwnd: 99, drive: 'D' };
        let r3 = ScanReq { id: 3, hwnd: 99, drive: 'E' };
        assert!(queue.lock().unwrap().enqueue(r1));

        let mut scanned = Vec::new();
        let mut delivered = Vec::new();
        run_loop(
            &queue,
            r1,
            |req| {
                scanned.push((req.id, req.drive));
                if req.id == 1 {
                    assert!(!queue.lock().unwrap().enqueue(r2));
                    assert!(!queue.lock().unwrap().enqueue(r3));
                }
                req.id * 10
            },
            |req, val| delivered.push((req.id, req.drive, val)),
        );

        assert_eq!(scanned, vec![(1, 'C'), (3, 'E')]);
        assert_eq!(delivered, vec![(3, 'E', 30)]);
        assert!(!queue.lock().unwrap().is_active());
    }

    #[test]
    fn post_or_drop_reclaims_box_on_failed_post() {
        struct Flag(Arc<AtomicBool>);
        impl Drop for Flag {
            fn drop(&mut self) {
                self.0.store(true, Ordering::SeqCst);
            }
        }

        let dropped_fail = Arc::new(AtomicBool::new(false));
        assert!(!post_or_drop(Flag(Arc::clone(&dropped_fail)), |_| false));
        assert!(dropped_fail.load(Ordering::SeqCst));

        let dropped_ok = Arc::new(AtomicBool::new(false));
        let mut sent = std::ptr::null_mut();
        assert!(post_or_drop(Flag(Arc::clone(&dropped_ok)), |ptr| {
            sent = ptr;
            true
        }));
        assert!(!dropped_ok.load(Ordering::SeqCst));
        drop(unsafe { Box::from_raw(sent) });
        assert!(dropped_ok.load(Ordering::SeqCst));
    }
}
