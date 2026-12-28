//! Which top-level windows belong in the shell's window lists (topbar buttons, Alt+Tab, Win+D), as a pure rule.
//! The enumeration callbacks in `desktop.rs` and in topbar read the Win32 values and ask here.

/// `WS_EX_TOOLWINDOW`: floating tool window, omitted from shell lists unless it asks for a button.
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;

/// `WS_EX_APPWINDOW`: the window asks for a taskbar button even when it has an owner.
pub const WS_EX_APPWINDOW: u32 = 0x0004_0000;

/// `WS_EX_NOACTIVATE`: paired with `WS_EX_TOOLWINDOW`, marks a non-activatable overlay even with `WS_EX_APPWINDOW`.
const WS_EX_NOACTIVATE: u32 = 0x0800_0000;

/// `WS_SYSMENU | WS_MINIMIZEBOX`: a frame the user can minimize, i.e. an app's main window.
const APP_FRAME: u32 = 0x0008_0000 | 0x0002_0000;

/// A window is listed when it has a title, and also when it has none but asks for a taskbar button or has an app's
/// frame (a system menu and a minimize box), as Windows' own taskbar lists it.
///
/// `title` is `GetWindowTextLengthW(h) > 0`, `style` is `GWL_STYLE`. GPUI and other apps that draw their own titlebar
/// leave `lpWindowName` empty while creating a normal `WS_EX_APPWINDOW` window; requiring a title there dropped a
/// running app from the taskbar, from Alt+Tab and from Win+D, so it looked as if it had crashed (#564). wxWidgets apps
/// (Anycubic Slicer Next) do the same without `WS_EX_APPWINDOW`: minimized, they had no button to come back from.
pub fn listed(title: bool, ex: u32, style: u32) -> bool {
    title || ex & WS_EX_APPWINDOW != 0 || style & APP_FRAME == APP_FRAME
}

/// An owned window gets no button unless it asks for one, as on Windows' taskbar. VB6 and Delphi programs own their main
/// window by a hidden one (XYplorer, #996).
pub fn owner_allows(owned: bool, ex: u32) -> bool {
    !owned || ex & WS_EX_APPWINDOW != 0
}

/// VCL's application window (Delphi, C++Builder, Inno Setup): on screen but without a size. It owns the program's windows, so
/// those stand for the program; Windows gives the button to this one instead, with nothing to show in its preview.
fn vcl_proxy(class: &str, ex: u32, visible: bool) -> bool {
    class == "TApplication" && (visible || ex & WS_EX_APPWINDOW != 0)
}

/// Whether `h` belongs to another window as a dialog does. A program's own window behind VCL's proxy does not, also when a
/// hidden main form stands between them (the wizard of an Inno Setup).
pub fn owned(h: windows_sys::Win32::Foundation::HWND) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        let mut owner = GetWindow(h, GW_OWNER);
        if owner.is_null() { return false; }
        for _ in 0..8 {
            let next = GetWindow(owner, GW_OWNER);
            let visible = IsWindowVisible(owner) != 0;
            if next.is_null() {
                let mut b = [0u16; 32];
                let n = GetClassNameW(owner, b.as_mut_ptr(), 32).max(0) as usize;
                return !vcl_proxy(&String::from_utf16_lossy(&b[..n]), GetWindowLongW(owner, GWL_EXSTYLE) as u32, visible);
            }
            if visible { return true; }
            owner = next;
        }
        true
    }
}

/// Extended styles of a window that belongs in shell lists (taskbar, Alt+Tab, Win+D): not a tool window unless it asks
/// for a button (`WS_EX_APPWINDOW`), and never a tool window that cannot be activated (a full-screen overlay of a tray app).
pub fn app_style(ex: u32) -> bool {
    let overlay = ex & WS_EX_TOOLWINDOW != 0 && ex & WS_EX_NOACTIVATE != 0;
    (ex & WS_EX_TOOLWINDOW == 0 || ex & WS_EX_APPWINDOW != 0) && !overlay
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_owned_window_needs_to_ask_for_a_button() {
        assert!(owner_allows(false, 0));
        assert!(owner_allows(true, WS_EX_APPWINDOW));
        assert!(!owner_allows(true, 0)); // dialogs
    }

    #[test]
    fn a_window_behind_the_vcl_proxy_stands_for_its_program() {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        assert!(vcl_proxy("TApplication", WS_EX_APPWINDOW, false) && vcl_proxy("TApplication", 0, true));
        assert!(!vcl_proxy("TApplication", 0, false) && !vcl_proxy("TFormMain", WS_EX_APPWINDOW, true));
        // as Inno Setup has them: the wizard, a main form that stays hidden, the application window
        let make = |class: &str, style, owner| unsafe {
            CreateWindowExW(WS_EX_NOACTIVATE, crate::kit::wide(class).as_ptr(), std::ptr::null(), WS_POPUP | style, -32000, -32000, 0, 0, owner, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null())
        };
        unsafe extern "system" fn proc(h: windows_sys::Win32::Foundation::HWND, m: u32, w: usize, l: isize) -> isize { unsafe { DefWindowProcW(h, m, w, l) } }
        let name = crate::kit::wide("TApplication");
        unsafe { RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: name.as_ptr(), ..std::mem::zeroed() }) };
        let app = make("TApplication", WS_VISIBLE, std::ptr::null_mut());
        let hidden = make("Static", 0, app);
        let wizard = make("Static", WS_VISIBLE, hidden);
        let dialog = make("Static", WS_VISIBLE, wizard);
        assert_eq!([app, wizard, dialog].map(owned), [false, false, true]);
        unsafe { DestroyWindow(app) };
    }

    #[test]
    fn app_style_honors_appwindow_and_excludes_tool_overlays() {
        assert!(app_style(0));
        assert!(app_style(WS_EX_APPWINDOW));
        assert!(app_style(WS_EX_TOOLWINDOW | WS_EX_APPWINDOW));
        assert!(!app_style(WS_EX_TOOLWINDOW));
        assert!(!app_style(WS_EX_TOOLWINDOW | WS_EX_APPWINDOW | WS_EX_NOACTIVATE));
        assert!(app_style(WS_EX_NOACTIVATE));
    }

    #[test]
    fn titled_window_is_listed() {
        assert!(listed(true, 0, 0));
        assert!(listed(true, WS_EX_APPWINDOW, 0));
    }

    #[test]
    fn untitled_appwindow_is_listed() {
        // prime-agent-app: visible, unowned, WS_EX_APPWINDOW, lpWindowName = ""
        assert!(listed(false, WS_EX_APPWINDOW, 0));
    }

    #[test]
    fn untitled_app_frame_is_listed() {
        // Anycubic Slicer Next (wxWidgets): WS_POPUP | WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX, no title
        assert!(listed(false, 0x0000_0100, 0x860f_0000));
    }

    #[test]
    fn untitled_plain_window_is_not_listed() {
        // hidden helpers and splash windows have no title and no taskbar button
        assert!(!listed(false, 0, 0));
        assert!(!listed(false, 0x0000_0080, 0)); // WS_EX_TOOLWINDOW
        assert!(!listed(false, 0, 0x8000_0000)); // a WS_POPUP splash
        assert!(!listed(false, 0, 0x0008_0000)); // a system menu alone: a dialog-like helper, not an app frame
    }
}
