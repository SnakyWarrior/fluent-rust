//! Boxes Windows itself opens inside our programs. The shell's messages are shown as ours: Windows' box stays where it is, unseen,
//! and gets the answer. "Open File - Security Warning" keeps its window and its buttons and gets our look (dressed.rs). What
//! Windows checks does not change. A box we do not know, or that ours cannot show, is left as it is.
use super::{Ask, HWND0, Icon, Page, show};
use crate::{kit::wide, style};
use std::{ptr::null_mut, sync::Once};
use windows_sys::Win32::{
    Foundation::*,
    System::Threading::GetCurrentProcessId,
    UI::{Accessibility::{HWINEVENTHOOK, SetWinEventHook}, Controls::BST_CHECKED, WindowsAndMessaging::*},
};

/// The ids in Windows' security warning.
const HEADING: i32 = 4417;
const FACTS: [(i32, i32); 4] = [(65535, 4419), (4420, 4421), (4422, 4423), (4424, 4425)];
const RUN: i32 = 4426;
const ALWAYS: i32 = 4428;
const NOTE: i32 = 4431;
/// The text and the picture of a message box.
const TEXT: i32 = 65535;
const PICTURE: i32 = 20;

/// Something in a box: its id, its class, its text and whether it is seen.
#[derive(Debug, Clone)]
struct Part { id: i32, class: String, text: String, seen: bool }

/// Shows Windows' boxes of this process as ours from now on.
pub fn adopt() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        if !style::style().is_win11() || style::high_contrast() { return; }
        _ = std::thread::Builder::new().name("theirs".into()).spawn(|| unsafe {
            if SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, null_mut(), Some(shown), GetCurrentProcessId(), 0, WINEVENT_OUTOFCONTEXT).is_null() { return; }
            let mut m: MSG = std::mem::zeroed();
            while GetMessageW(&mut m, null_mut(), 0, 0) > 0 { DispatchMessageW(&m); }
        });
    });
}

unsafe extern "system" fn shown(_: HWINEVENTHOOK, _: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW || class(h) != "#32770" { return; }
    let (parts, default) = (parts(h), unsafe { SendMessageW(h, DM_GETDEFID, 0, 0) } as i32 & 0xFFFF);
    if let Some(mut page) = warning(&parts, default) {
        page.ticked = unsafe { SendDlgItemMessageW(h, ALWAYS, BM_GETCHECK, 0, 0) } == BST_CHECKED as isize;
        return super::dressed::dress(h, page, [RUN, ALWAYS]);
    }
    let Some(page) = message(&title(h), &parts, default) else { return };
    // a thread for each: one box may lead to the next
    let h = h as isize;
    _ = std::thread::Builder::new().name("theirs-box".into()).spawn(move || answer(h as HWND, page));
}

/// Hides Windows' box, asks with ours and presses the same button there.
fn answer(h: HWND, page: Page) {
    unsafe {
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        SetWindowLongPtrW(h, GWL_EXSTYLE, ex | WS_EX_LAYERED as isize | WS_EX_TRANSPARENT as isize);
        SetLayeredWindowAttributes(h, 0, 0, LWA_ALPHA);
        let spare = page.cancel.unwrap_or(IDCANCEL);
        // its owner waits for it already; ours is over the same window
        match show(Ask { owner: HWND0(GetWindow(h, GW_OWNER)), title: title(h), page, foreground: true, ..Ask::default() }) {
            Some((id, _)) => {
                let id = if id == 0 { spare } else { id };
                PostMessageW(h, WM_COMMAND, id as usize, GetDlgItem(h, id) as isize);
            }
            None => {
                SetWindowLongPtrW(h, GWL_EXSTYLE, ex);
                repaint(h);
                SetForegroundWindow(h);
            }
        }
    }
}

pub(super) fn repaint(h: HWND) {
    use windows_sys::Win32::Graphics::Gdi::{RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE, RedrawWindow};
    unsafe { RedrawWindow(h, std::ptr::null(), null_mut(), RDW_ALLCHILDREN | RDW_ERASE | RDW_FRAME | RDW_INVALIDATE) };
}

/// What a security warning says, as a page of ours.
fn warning(parts: &[Part], default: i32) -> Option<Page> {
    let seen = |id| parts.iter().find(|p| p.id == id && p.seen && !p.text.trim().is_empty());
    let button = |id| seen(id).filter(|p| p.class == "Button").map(|p| (id, p.text.clone()));
    let (heading, run, cancel) = (seen(HEADING)?, button(RUN)?, button(IDCANCEL)?);
    let facts: Vec<String> = FACTS.iter().filter_map(|&(name, value)| Some(format!("{} {}", seen(name)?.text, plain(&seen(value)?.text)))).collect();
    let note = seen(NOTE).map(|p| plain(&p.text)).unwrap_or_default();
    Some(Page {
        icon: Icon::Warning, heading: heading.text.clone(), text: [facts.join("\n"), note].join("\n\n").trim().into(),
        buttons: vec![run, cancel], default: if default == RUN { RUN } else { IDCANCEL }, cancel: Some(IDCANCEL),
        check: button(ALWAYS).map(|b| b.1), broad: true, ..Page::default()
    })
}

/// A plain message box has nothing in it but a picture, a text and its buttons.
fn message(title: &str, parts: &[Part], default: i32) -> Option<Page> {
    let (buttons, rest): (Vec<&Part>, Vec<&Part>) = parts.iter().partition(|p| p.class == "Button");
    let known = rest.iter().all(|p| p.class == "Static" && (p.id == TEXT || p.id == PICTURE || p.id == -1));
    if !known || buttons.is_empty() || buttons.iter().any(|b| !(IDOK..=IDCONTINUE).contains(&b.id) || !b.seen) { return None; }
    let text = rest.iter().find(|p| p.id != PICTURE && !p.text.is_empty())?;
    let ids: Vec<i32> = buttons.iter().map(|b| b.id).collect();
    Some(Page {
        icon: if rest.iter().any(|p| p.id == PICTURE) { Icon::Warning } else { Icon::None },
        heading: title.into(), text: text.text.clone(),
        buttons: buttons.iter().map(|b| (b.id, b.text.clone())).collect(),
        default: if ids.contains(&default) { default } else { ids[0] },
        cancel: if ids.contains(&IDCANCEL) { Some(IDCANCEL) } else { (ids.len() == 1).then_some(ids[0]) },
        ..Page::default()
    })
}

/// The text without what a link in it says.
fn plain(text: &str) -> String {
    let (Some(at), Some(end)) = (text.find("<A"), text.find("</A>")) else { return text.trim().into() };
    let inside = text[at..end].split_once('>').map_or("", |t| t.1);
    // a whole path can be a link; a link after a sentence leads to a help page
    if at == 0 { inside.trim().into() } else { format!("{}{}", &text[..at], &text[end + 4..]).trim().into() }
}

fn class(h: HWND) -> String {
    let mut b = [0u16; 64];
    let n = unsafe { GetClassNameW(h, b.as_mut_ptr(), 64) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

fn title(h: HWND) -> String {
    let mut b = vec![0u16; 2048];
    let mut n = 0usize;
    unsafe { SendMessageTimeoutW(h, WM_GETTEXT, b.len(), b.as_mut_ptr() as isize, SMTO_ABORTIFHUNG, 1000, &mut n) };
    // a SysLink counts the closing zero too
    String::from_utf16_lossy(&b[..n.min(b.len())]).trim_end_matches('\0').into()
}

fn parts(h: HWND) -> Vec<Part> {
    let mut v = vec![];
    unsafe {
        let mut c = GetWindow(h, GW_CHILD);
        while !c.is_null() {
            let seen = GetWindowLongPtrW(c, GWL_STYLE) & WS_VISIBLE as isize != 0;
            // the id is a word there; -1 and 65535 are the same one
            v.push(Part { id: match GetDlgCtrlID(c) { -1 => TEXT, id => id }, class: class(c), text: title(c), seen });
            c = GetWindow(c, GW_HWNDNEXT);
        }
    }
    v
}

/// For programs that show nothing else: opens `path` as the shell does and waits until it has started.
pub fn run(path: &str) -> bool {
    use windows_sys::Win32::{System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx}, UI::Shell::{SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW}};
    adopt();
    let file = wide(path);
    // like Explorer: a script starts in its own folder
    let at = std::path::Path::new(path);
    let dir = at.parent().filter(|d| d.is_absolute() && at.is_file()).map(|d| wide(&d.to_string_lossy()));
    unsafe {
        CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let mut i: SHELLEXECUTEINFOW = std::mem::zeroed();
        (i.cbSize, i.fMask, i.lpFile, i.nShow) = (size_of::<SHELLEXECUTEINFOW>() as u32, SEE_MASK_NOASYNC, file.as_ptr(), SW_SHOWNORMAL);
        i.lpDirectory = dir.as_ref().map_or(std::ptr::null(), |d| d.as_ptr());
        ShellExecuteExW(&mut i) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(id: i32, class: &str, text: &str, seen: bool) -> Part { Part { id, class: class.into(), text: text.into(), seen } }

    #[test]
    fn the_security_warning_keeps_its_words_and_its_buttons() {
        let parts = [
            part(HEADING, "Static", "Are you sure?", true), part(4418, "Static", "", true),
            part(TEXT, "Static", "Name:", true), part(4419, "SysLink", "<A>...\\a.bat</A>", true),
            part(4420, "Static", "Publisher:", false), part(4421, "SysLink", "", false),
            part(4422, "Static", "Type:", true), part(4423, "Static", "Batch File", true),
            part(RUN, "Button", "&Run", true), part(4427, "Button", "&Save", false), part(IDCANCEL, "Button", "Cancel", true),
            part(ALWAYS, "Button", "Al&ways ask", true), part(NOTE, "SysLink", "It can harm. <A>What’s the risk?</A>", true),
        ];
        let p = warning(&parts, IDCANCEL).unwrap();
        assert_eq!(p.text, "Name: ...\\a.bat\nType: Batch File\n\nIt can harm.");
        assert_eq!(p.buttons, [(RUN, "&Run".into()), (IDCANCEL, "Cancel".into())]);
        assert_eq!((p.default, p.cancel, p.check.as_deref()), (IDCANCEL, Some(IDCANCEL), Some("Al&ways ask")));
        assert!(warning(&parts[..9], IDCANCEL).is_none(), "without a Cancel it stays Windows' own");
    }

    #[test]
    fn a_plain_message_is_ours_and_a_dialog_with_more_in_it_is_not() {
        let mut parts = vec![part(PICTURE, "Static", "", true), part(TEXT, "Static", "Cannot find it", true), part(IDOK, "Button", "OK", true)];
        let p = message("Windows", &parts, IDOK).unwrap();
        assert_eq!((p.heading.as_str(), p.text.as_str(), p.default, p.cancel), ("Windows", "Cannot find it", IDOK, Some(IDOK)));
        parts.push(part(1001, "Edit", "", true));
        assert!(message("Save As", &parts, IDOK).is_none());
        assert!(message("x", &[part(TEXT, "Static", "t", true), part(1500, "Button", "Browse", true)], 1500).is_none());
    }
}
