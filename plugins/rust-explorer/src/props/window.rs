//! The window itself: its messages, and writing what was changed.
use super::{apply::apply, facts::{self, What}, pages::*, size, texts, *};
use winrust_common::{ask::{self, Ask, HWND0, Page as AskPage}, kit::{self, Fonts}, style::{self, mix, pal}};
use windows_sys::Win32::{Graphics::Gdi::*, UI::Input::KeyboardAndMouse::SetFocus};

const TIMER: usize = 1;

/// Asks whether the marks of a folder go for all in it: Some(deep), None: cancelled.
fn ask_deep(h: HWND, name: &str) -> Option<bool> {
    let page = AskPage {
        heading: texts::title(name), text: texts::deep_question().into(), links: vec![(101, texts::only_this().into()), (102, texts::all_below().into())],
        buttons: vec![(IDCANCEL, ask::button_text(IDCANCEL))], default: 101, cancel: Some(IDCANCEL), ..AskPage::default()
    };
    match ask::show(Ask { owner: HWND0(h), title: name.into(), page, ..Ask::default() })?.0 { 101 => Some(false), 102 => Some(true), _ => None }
}

/// Writes what was changed; false: the window stays.
unsafe fn commit(h: HWND, v: *mut Win) -> bool {
    unsafe {
        let win = &*v;
        let mut c = win.changes(h);
        if c.none() { return true; }
        if c.flags != [None; 2] && win.paths.iter().any(|p| p.is_dir()) {
            let Some(deep) = ask_deep(h, &window_name(&win.paths)) else { return false };
            c.deep = deep;
        }
        let old = SetCursor(LoadCursorW(ptr::null_mut(), IDC_WAIT));
        let done = apply(h, &win.paths, &win.facts, &c);
        SetCursor(old);
        match done {
            Ok(paths) => {
                (*v).paths = paths;
                true
            }
            Err(e) => {
                warn(h, &e);
                false
            }
        }
    }
}

fn window_name(paths: &[PathBuf]) -> String {
    let one = &paths[0];
    let name = one.file_name().map_or_else(|| one.display().to_string(), |n| n.to_string_lossy().into_owned());
    if one.parent().is_none() {
        let letter = one.display().to_string();
        return facts::shown_name(one).unwrap_or(letter);
    }
    if paths.len() > 1 { format!("{name}, …") } else { name }
}

/// Reads the items again and makes the controls anew.
unsafe fn renew(h: HWND, v: *mut Win, read: bool) {
    unsafe {
        loop {
            let c = GetWindow(h, GW_CHILD);
            if c.is_null() { break; }
            DestroyWindow(c);
        }
        let v = &mut *v;
        if read {
            v.facts = facts::read(&v.paths);
            SetWindowTextW(h, w(&texts::title(&window_name(&v.paths))).as_ptr());
        }
        (v.pages, v.tabs, v.versions) = (vec![], vec![], vec![]);
        v.build(h);
        InvalidateRect(h, ptr::null(), 0);
    }
}

unsafe fn command(h: HWND, v: *mut Win, id: i32, code: u32) {
    unsafe {
        let win = &*v;
        match id {
            IDOK => if commit(h, v) { (*v).closed = true; },
            IDCANCEL => (*v).closed = true,
            ID_APPLY => if commit(h, v) {
                renew(h, v, true);
                SetFocus(GetDlgItem(h, IDOK));
            },
            ID_MORE => properties_of_windows(&(*v).paths),
            ID_CHANGE => {
                openwith::pick_default(h, &win.paths[0]);
                let app = facts::opens_with(&win.paths[0]).unwrap_or_default();
                if let Some(&(_, c)) = win.pages[0].1.values.iter().find(|x| x.0 == texts::opens_with_label()) { SetWindowTextW(c, w(&app).as_ptr()); }
            }
            ID_CHECK => disk::check(h, &win.paths[0]),
            ID_OPTIMIZE => disk::optimize(h, &win.paths[0]),
            ID_CLEAN => winrust_common::settings::open("ms-settings:storagesense"),
            ID_SHARE => { share::start(h, &win.paths[0]); renew(h, v, false); }
            ID_UNSHARE => { share::stop(h, &win.paths[0]); renew(h, v, false); }
            ID_VERSION => win.open_version(),
            _ if (ID_TABS..ID_TABS + (*v).tabs.len() as i32).contains(&id) => {
                (*v).show((id - ID_TABS) as usize);
                InvalidateRect(h, ptr::null(), 0);
            }
            _ if code == EN_CHANGE || matches!(id, ID_READ | ID_HIDE | ID_FREE | ID_COMPRESS | ID_INDEX) => (*v).touched(h),
            _ => {}
        }
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let v = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Win;
        if v.is_null() { return DefWindowProcW(h, msg, wp, lp); }
        match msg {
            WM_ERASEBKGND => return 1,
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(h, &mut ps);
                let mut r = RECT::default();
                GetClientRect(h, &mut r);
                kit::buffered(dc, r, |dc| (*v).paint(h, dc, r));
                EndPaint(h, &ps);
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT => {
                let c = lp as HWND;
                let mut at = POINT::default();
                let mut r = RECT::default();
                GetWindowRect(c, &mut r);
                (at.x, at.y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
                ScreenToClient(h, &mut at);
                let (bg, card) = kit::grounds();
                let under = if (&(*v).pages)[(*v).page].1.cards.iter().any(|r| PtInRect(r, at) != 0) { card } else { bg };
                let caption = msg == WM_CTLCOLORSTATIC && !(*v).pages.iter().any(|p| p.1.values.iter().any(|x| x.1 == c));
                return kit::ctl_color(wp as HDC, if caption { mix(under, pal().text, 0.78) } else { pal().text }, if msg == WM_CTLCOLOREDIT { kit::field_fill(under) } else { under });
            }
            WM_COMMAND => command(h, v, (wp & 0xFFFF) as i32, (wp >> 16) as u32),
            WM_TIMER if wp == TIMER => {
                let now = (*v).count.as_ref().map(|c| *c.now.lock().unwrap());
                if let Some(now) = now {
                    if now != (*v).shown {
                        (*v).shown = now;
                        (*v).tell();
                    }
                    if now.done { KillTimer(h, TIMER); }
                }
            }
            WM_CLOSE => (*v).closed = true,
            WM_DPICHANGED => {
                (*v).s = (wp & 0xFFFF) as f32 / 96.0;
                (*v).fonts = Fonts::new((*v).s);
                let r = &*(lp as *const RECT);
                SetWindowPos(h, ptr::null_mut(), r.left, r.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                renew(h, v, false);
            }
            _ => return DefWindowProcW(h, msg, wp, lp),
        }
        0
    }
}

pub(super) fn run(paths: Vec<PathBuf>) {
    let class = w("RxProperties");
    let facts = facts::read(&paths);
    let icon = facts::icon(&paths[0]);
    unsafe {
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: GetModuleHandleW(ptr::null()), lpszClassName: class.as_ptr(), hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW), ..std::mem::zeroed() };
        RegisterClassW(&wc);
        let at = winrust_common::place::centered(W, 560);
        let h = CreateWindowExW(WS_EX_CONTROLPARENT, class.as_ptr(), w(&texts::title(&window_name(&paths))).as_ptr(), WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN, at.x, at.y, 10, 10, ptr::null_mut(), ptr::null_mut(), wc.hInstance, ptr::null());
        if h.is_null() { return; }
        kit::caption::join(h);
        let s = kit::scale(h);
        let count = (facts.what != What::Drive).then(|| size::count(&paths));
        if let Some(c) = &count {
            // one file is counted at once: its size is there from the start
            for _ in 0..10 { if c.now.lock().unwrap().done { break; } std::thread::sleep(std::time::Duration::from_millis(5)); }
        }
        let shown = count.as_ref().map(|c| *c.now.lock().unwrap()).unwrap_or_default();
        let v: *mut Win = Box::into_raw(Box::new(Win { paths, facts, fonts: Fonts::new(s), s, page: 0, pages: vec![], tabs: vec![], versions: vec![], icon, count, shown, strip: 0, closed: false }));
        (*v).build(h);
        SetWindowLongPtrW(h, GWLP_USERDATA, v as isize);
        for size in [0, 1] { SendMessageW(h, WM_SETICON, size, icon as isize); }
        kit::frame(h);
        style::mica(h, 0, Some(pal().bg));
        let mut r = RECT::default();
        GetWindowRect(h, &mut r);
        let at = winrust_common::place::centered(r.right - r.left, r.bottom - r.top);
        SetWindowPos(h, ptr::null_mut(), at.x, at.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER);
        SendMessageW(h, WM_CHANGEUISTATE, UIS_INITIALIZE as usize, 0);
        SetFocus(GetDlgItem(h, IDOK));
        ShowWindow(h, SW_SHOW);
        SetForegroundWindow(h);
        if !shown.done { SetTimer(h, TIMER, 200, None); }
        let mut m: MSG = std::mem::zeroed();
        while !(*v).closed && winrust_common::msg::next(&mut m) {
            if IsDialogMessageW(h, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        SetWindowLongPtrW(h, GWLP_USERDATA, 0);
        DestroyWindow(h);
        DestroyIcon(icon);
        drop(Box::from_raw(v));
    }
}
