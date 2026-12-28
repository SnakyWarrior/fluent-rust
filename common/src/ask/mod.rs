//! Questions and messages as WinUI's ContentDialog, in place of Windows' old message box and task dialog. `MessageBoxW` keeps
//! Windows' own box in the other styles, in high contrast and wherever ours cannot be shown; `show` is always ours.
use crate::{kit::wide, style};
use std::{ptr::null_mut, sync::atomic::AtomicIsize};
use windows_sys::Win32::{Foundation::HWND, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*};

mod dressed;
mod layout;
mod theirs;
mod window;

pub use theirs::{adopt, run};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Icon { #[default] None, Info, Question, Warning, Error }

/// What the dialog shows. The ids are the caller's; IDCANCEL (2) is what Esc and closing answer when `cancel` says so.
#[derive(Clone, Default)]
pub struct Page {
    pub icon: Icon,
    pub heading: String,
    pub text: String,
    /// Choices one under another, above the buttons.
    pub links: Vec<(i32, String)>,
    pub buttons: Vec<(i32, String)>,
    /// The button or link with the focus, in the accent if it is a button.
    pub default: i32,
    /// What Esc answers. None: it has to be a button.
    pub cancel: Option<i32>,
    pub check: Option<String>,
    /// The check box starts with its mark.
    pub ticked: bool,
    /// A bar, in percent.
    pub progress: Option<u32>,
    /// Room for long lines, such as a checksum.
    pub broad: bool,
}

/// What `tick` found, five times a second.
pub enum Tick { Same, Progress(u32), Page(Page) }

pub type OnTick<'a> = Box<dyn FnMut() -> Tick + 'a>;
/// Gets the window and the id; true leaves the dialog open.
pub type OnClick<'a> = Box<dyn FnMut(HWND, i32) -> bool + 'a>;

#[derive(Default)]
pub struct Ask<'a> {
    pub owner: HWND0,
    /// The window's name: seen in Alt+Tab and by screen readers.
    pub title: String,
    pub page: Page,
    pub topmost: bool,
    pub foreground: bool,
    pub tick: Option<OnTick<'a>>,
    pub click: Option<OnClick<'a>>,
    /// Holds the window while it is open.
    pub window: Option<&'a AtomicIsize>,
}

/// An HWND that starts as none.
#[derive(Clone, Copy)]
pub struct HWND0(pub HWND);
impl Default for HWND0 { fn default() -> Self { Self(null_mut()) } }

/// Shows the dialog and waits: (the answer, the check box). None: it could not be shown.
pub fn show(ask: Ask) -> Option<(i32, bool)> { window::run(ask) }

/// Windows' own words for its buttons, in its language, with the key marked by `&`.
pub fn button_text(id: i32) -> String {
    let (at, spare) = match id {
        IDOK => (800, "OK"),
        IDCANCEL => (801, "Cancel"),
        IDABORT => (802, "&Abort"),
        IDRETRY => (803, "&Retry"),
        IDIGNORE => (804, "&Ignore"),
        IDYES => (805, "&Yes"),
        IDNO => (806, "&No"),
        IDCLOSE => (807, "&Close"),
        IDTRYAGAIN => (809, "&Try Again"),
        _ => (810, "&Continue"),
    };
    let mut b = [0u16; 64];
    let n = unsafe { LoadStringW(GetModuleHandleW(wide("user32.dll").as_ptr()), at, b.as_mut_ptr(), 64) };
    if n > 0 { String::from_utf16_lossy(&b[..n as usize]) } else { spare.into() }
}

/// The buttons of a message box, in its order.
fn buttons(flags: MESSAGEBOX_STYLE) -> Option<&'static [i32]> {
    Some(match flags & 0xF {
        MB_OK => &[IDOK],
        MB_OKCANCEL => &[IDOK, IDCANCEL],
        MB_ABORTRETRYIGNORE => &[IDABORT, IDRETRY, IDIGNORE],
        MB_YESNOCANCEL => &[IDYES, IDNO, IDCANCEL],
        MB_YESNO => &[IDYES, IDNO],
        MB_RETRYCANCEL => &[IDRETRY, IDCANCEL],
        MB_CANCELTRYCONTINUE => &[IDCANCEL, IDTRYAGAIN, IDCONTINUE],
        _ => return None,
    })
}

fn page(text: &str, title: &str, flags: MESSAGEBOX_STYLE) -> Option<Page> {
    if flags & (MB_HELP | MB_SERVICE_NOTIFICATION | MB_DEFAULT_DESKTOP_ONLY) != 0 { return None; }
    let ids = buttons(flags)?;
    let icon = match flags & 0xF0 {
        MB_ICONERROR => Icon::Error,
        MB_ICONQUESTION => Icon::Question,
        MB_ICONWARNING => Icon::Warning,
        MB_ICONINFORMATION => Icon::Info,
        _ => Icon::None,
    };
    Some(Page {
        icon, heading: title.into(), text: text.into(),
        buttons: ids.iter().map(|&i| (i, button_text(i))).collect(),
        default: *ids.get((flags >> 8 & 3) as usize).unwrap_or(&ids[0]),
        // as in Windows' box: Esc presses Cancel or a lone OK, and does nothing on a plain yes or no
        cancel: if ids.contains(&IDCANCEL) { Some(IDCANCEL) } else { (ids.len() == 1).then_some(IDOK) },
        ..Page::default()
    })
}

/// `MessageBoxW` with the same arguments and answers.
///
/// # Safety
/// `text` and `title` are null or end with a zero; `owner` is null or a window.
#[allow(non_snake_case)]
pub unsafe fn MessageBoxW(owner: HWND, text: *const u16, title: *const u16, flags: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    let read = |p: *const u16| unsafe {
        if p.is_null() { return String::new(); }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, (0..).take_while(|&i| *p.add(i) != 0).count()))
    };
    let name = read(title);
    let ours = (style::style().is_win11() && !style::high_contrast()).then(|| page(&read(text), &name, flags)).flatten().and_then(|page| show(Ask {
        owner: HWND0(owner), title: name, page, topmost: flags & (MB_TOPMOST | MB_SYSTEMMODAL) != 0, foreground: flags & MB_SETFOREGROUND != 0, ..Ask::default()
    }));
    match ours {
        Some((id, _)) => id,
        None => unsafe { windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(owner, text, title, flags) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_has_the_buttons_and_the_default_windows_gives_it() {
        let p = page("t", "h", MB_YESNOCANCEL | MB_ICONWARNING | MB_DEFBUTTON2).unwrap();
        assert_eq!(p.buttons.iter().map(|b| b.0).collect::<Vec<_>>(), [IDYES, IDNO, IDCANCEL]);
        assert_eq!((p.default, p.cancel, p.icon), (IDNO, Some(IDCANCEL), Icon::Warning));
        assert_eq!(page("t", "h", MB_YESNO).unwrap().cancel, None, "Esc does not answer a plain yes or no");
        assert_eq!(page("t", "h", MB_OK).unwrap().cancel, Some(IDOK));
        assert!(page("t", "h", MB_OK | MB_SERVICE_NOTIFICATION).is_none(), "Windows' own box");
        assert!(p.buttons.iter().all(|b| !b.1.is_empty()));
    }
}
