use super::{from_w, w};
use windows_sys::Win32::{
    Foundation::*,
    System::{DataExchange::*, Memory::*},
    UI::Controls::Dialogs::*,
};
use winrust_common::kit::form::{self, Event, Field, Form, What};

/// Puts `text` on the clipboard.
pub fn copy_text(h: HWND, text: &str) {
    const CF_UNICODETEXT: u32 = 13;
    let text = w(text);
    unsafe {
        if OpenClipboard(h) == 0 {
            return;
        }
        EmptyClipboard();
        let block = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2);
        let to = GlobalLock(block);
        if !to.is_null() {
            std::ptr::copy_nonoverlapping(text.as_ptr(), to.cast(), text.len());
            GlobalUnlock(block);
        }
        // the clipboard owns the block from here on
        if to.is_null() || SetClipboardData(CF_UNICODETEXT, block).is_null() {
            GlobalFree(block);
        }
        CloseClipboard();
    }
}

// ---- dialogs ----
fn file_dialog(owner: HWND, save: bool, initial: &str, filter: &str) -> Option<std::path::PathBuf> {
    let mut buf = vec![0u16; 32768];
    for (d, s) in buf.iter_mut().zip(initial.encode_utf16().take(32000)) {
        *d = s;
    }
    // the first filter's extension, added when the typed name has none (else "notes" saves with no .txt)
    let def_ext = filter.split('|').next().and_then(|p| p.strip_prefix("*.")).filter(|e| !e.is_empty() && *e != "*").map(w);
    let filter = w(&filter.replace('|', "\0"));
    let mut o: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    o.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    o.hwndOwner = owner;
    o.lpstrFilter = filter.as_ptr();
    o.lpstrFile = buf.as_mut_ptr();
    o.nMaxFile = buf.len() as u32;
    o.lpstrDefExt = def_ext.as_ref().map_or(std::ptr::null(), |e| e.as_ptr());
    o.Flags = OFN_NOCHANGEDIR | OFN_HIDEREADONLY | if save { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST };
    let ok = unsafe { if save { GetSaveFileNameW(&mut o) } else { GetOpenFileNameW(&mut o) } } != 0;
    ok.then(|| from_w(&buf).into())
}

pub fn open_file(owner: HWND, filter: &str) -> Option<std::path::PathBuf> {
    winrust_picker::choose(owner, filter, || file_dialog(owner, false, "", filter))
}

pub fn save_file(owner: HWND, initial: &str, filter: &str) -> Option<std::path::PathBuf> {
    file_dialog(owner, true, initial, filter)
}

/// A modal one-line input box. None = cancelled.
pub fn prompt(owner: HWND, title: &str, initial: &str) -> Option<String> {
    ask(owner, title, initial, false)
}

/// The same with a multi-line box for text of any length; lines end with CRLF. Ctrl+Enter is OK.
pub fn prompt_lines(owner: HWND, title: &str, initial: &str) -> Option<String> {
    ask(owner, title, initial, true)
}

fn ask(owner: HWND, title: &str, initial: &str, lines: bool) -> Option<String> {
    let field = Field { text: initial.into(), what: if lines { What::Lines } else { What::Line }, ..Field::default() };
    let form = Form { title: title.into(), wide: if lines { 560 } else { 460 }, fields: vec![field], ..Form::default() };
    let mut typed = None;
    form::run(owner, form, &mut |form, event| {
        if matches!(event, Event::Ok) { typed = form.values().pop(); }
        typed.is_some()
    });
    typed
}
