use super::w;
use windows_sys::Win32::{
    Foundation::*,
    System::{DataExchange::*, Memory::*},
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

pub fn open_file(owner: HWND, filter: &str) -> Option<std::path::PathBuf> {
    winrust_picker::file(owner, filter)
}

pub fn save_file(owner: HWND, initial: &str, filter: &str) -> Option<std::path::PathBuf> {
    winrust_picker::save(owner, filter, initial)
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
