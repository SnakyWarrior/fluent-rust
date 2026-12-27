//! Windows' finer timer, asked for only while the bar slides.
use super::*;

pub(super) unsafe fn set_hi_res_timer(on: bool) {
    thread_local!(static ACTIVE: Cell<bool> = const { Cell::new(false) });
    if ACTIVE.replace(on) == on {
        return;
    }
    type TimePeriod = unsafe extern "system" fn(u32) -> u32;
    static FNS: std::sync::OnceLock<(Option<TimePeriod>, Option<TimePeriod>)> = std::sync::OnceLock::new();
    let (begin, end) = *FNS.get_or_init(|| {
        let dll = LoadLibraryW(wide("winmm.dll").as_ptr());
        if dll.is_null() {
            return (None, None);
        }
        let load = |name: &[u8]| GetProcAddress(dll, name.as_ptr()).map(|f| std::mem::transmute::<_, TimePeriod>(f));
        (load(b"timeBeginPeriod\0"), load(b"timeEndPeriod\0"))
    });
    if let Some(f) = if on { begin } else { end } {
        f(1);
    }
}
