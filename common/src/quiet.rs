//! "Do not disturb": one switch for Windows and for everything WinRust shows by itself. Windows' own is asked and turned;
//! where it cannot be (no Explorer), a file that is there while the switch is on stands in for it.
//! The notification centre (wintools), the bar and Settings turn the same one.
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering::Relaxed};
use windows_sys::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, PostMessageW, RegisterWindowMessageW};

fn flag() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"WinRust\notifications.quiet"))
}

/// What this process asked for and Windows has not done yet: 0 off, 1 on, `NONE`.
static WANT: AtomicU8 = AtomicU8::new(NONE);
const NONE: u8 = u8::MAX;

pub fn on() -> bool {
    match WANT.load(Relaxed) {
        NONE => windows::on() == Some(true) || flag().is_some_and(|p| p.exists()),
        want => want != 0,
    }
}

/// Turns it on or off and tells the other programs. `on()` says so at once; Windows takes a moment, in a thread.
pub fn set(on: bool) {
    WANT.store(on as u8, Relaxed);
    std::thread::spawn(move || {
        let done = windows::set(on);
        if let Some(p) = flag() {
            if on && !done {
                let _ = p.parent().map(std::fs::create_dir_all);
                let _ = std::fs::write(p, b"");
            } else {
                let _ = std::fs::remove_file(p);
            }
        }
        let _ = WANT.compare_exchange(on as u8, NONE, Relaxed, Relaxed); // turned again meanwhile: that thread ends it
        unsafe { PostMessageW(HWND_BROADCAST, msg(), 0, 0) };
    });
}

/// Windows' own switch.
mod windows {
    use std::ffi::c_void;
    use windows_sys::{Win32::System::Com::{CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize}, core::GUID};

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQueryWnfStateData(name: *const u64, kind: *const c_void, scope: *const c_void, stamp: *mut u32, data: *mut u32, size: *mut u32) -> i32;
    }

    const STATE: u64 = 0x0D83_063E_A3BF_1C75; // 0 off, 1 only the important ones, 2 only alarms
    const QUIET_HOURS: GUID = GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf);
    const SETTINGS: GUID = GUID::from_u128(0x6bff4732_81ec_4ffb_ae67_b6c1bc29631f);

    #[repr(C)]
    struct Table {
        query: usize,
        add: usize,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        profile: usize,
        set_profile: unsafe extern "system" fn(*mut c_void, *const u16) -> i32,
    }

    /// Whether Windows holds notifications back now: its switch, a focus session or one of its automatic rules. None: it does not say.
    pub(super) fn on() -> Option<bool> {
        let (mut stamp, mut state, mut size) = (0u32, 0u32, 4u32);
        let r = unsafe { NtQueryWnfStateData(&STATE, std::ptr::null(), std::ptr::null(), &mut stamp, &mut state, &mut size) };
        (r == 0 && size == 4).then_some(state != 0)
    }

    /// Turns the switch; whether Windows followed within a second and a half.
    pub(super) fn set(on: bool) -> bool {
        unsafe {
            let com = CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED as u32) >= 0;
            let mut it: *mut c_void = std::ptr::null_mut();
            let mut ok = CoCreateInstance(&QUIET_HOURS, std::ptr::null_mut(), CLSCTX_LOCAL_SERVER, &SETTINGS, &mut it) >= 0 && !it.is_null();
            if ok {
                let name = crate::kit::wide(if on { "Microsoft.QuietHoursProfile.PriorityOnly" } else { "Microsoft.QuietHoursProfile.Unrestricted" });
                let table = &**(it as *const *const Table);
                ok = (table.set_profile)(it, name.as_ptr()) >= 0;
                (table.release)(it);
            }
            if com { CoUninitialize(); }
            ok && (0..30).any(|_| self::on() == Some(on) || { std::thread::sleep(std::time::Duration::from_millis(50)); false })
        }
    }

    #[test]
    fn windows_says_whether_it_is_on() { assert!(on().is_some()); }
}

/// The broadcast message a window gets when the switch was turned: ask `on()` again.
pub fn msg() -> u32 {
    static M: AtomicU32 = AtomicU32::new(0);
    match M.load(Relaxed) {
        0 => {
            let n: Vec<u16> = "WinRustQuietChanged\0".encode_utf16().collect();
            let m = unsafe { RegisterWindowMessageW(n.as_ptr()) };
            M.store(m, Relaxed);
            m
        }
        m => m,
    }
}
