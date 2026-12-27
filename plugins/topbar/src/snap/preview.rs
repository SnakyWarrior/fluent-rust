//! `topbar --preview snap|assist`: the picker, or the offer of the second window, on windows made for it.
use super::*;

pub(crate) unsafe fn preview_snap(offer: bool) {
    let class = wide("topbar_snap_try");
    let hi = GetModuleHandleW(null());
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), hInstance: hi, hbrBackground: 6 as _, lpszClassName: class.as_ptr(), ..zeroed() });
    let mut last = null_mut();
    for (i, name) in ["Letter", "Holiday pictures", "Accounts", "Notes"].into_iter().enumerate() {
        let i = i as i32 * sc(60);
        last = CreateWindowExW(WS_EX_APPWINDOW, class.as_ptr(), wide(name).as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE, i, i, sc(900), sc(600), null_mut(), null_mut(), hi, null());
    }
    SetForegroundWindow(last);
    if offer { assist::offer(last, zones::LAYOUTS[3][1..].to_vec()); } else { picker::open(last, (sc(300), sc(200)), true); }
}
