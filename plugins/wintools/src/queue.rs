//! Print queue: the documents that wait for one printer, paused, restarted and cancelled. `wintools queue <printer>`, the
//! default printer without a name.
use crate::{board::{self, Board, Command, Fail, Row}, gui::*};
use std::{ptr::{null, null_mut}, sync::{Mutex, OnceLock, atomic::{AtomicU32, Ordering::Relaxed}}};
use windows_sys::Win32::{Graphics::Printing::*, System::Threading::{INFINITE, WaitForSingleObject}, UI::Shell::{ShellExecuteW, StrFormatByteSizeW}};
use winrust_common::{t, tf};

const PAUSE: usize = 1;
const RESUME: usize = 2;
const RESTART: usize = 3;
const CANCEL: usize = 4;
const PRINTER: usize = 5;

static NAME: OnceLock<String> = OnceLock::new();
/// How the printer stood when the list was read: its PRINTER_STATUS_ bits, and how many documents wait.
static STATE: AtomicU32 = AtomicU32::new(0);
static WAITING: AtomicU32 = AtomicU32::new(0);

fn name() -> &'static str { NAME.get().map_or("", String::as_str) }

/// A printer, closed at the end.
struct Printer(PRINTER_HANDLE);
impl Drop for Printer { fn drop(&mut self) { unsafe { ClosePrinter(self.0) }; } }

fn open(rights: u32) -> Result<Printer, Fail> {
    let (mut p, how) = (PRINTER_HANDLE { Value: null_mut() }, PRINTER_DEFAULTSW { pDatatype: null_mut(), pDevMode: null_mut(), DesiredAccess: rights });
    if unsafe { OpenPrinterW(w(name()).as_ptr(), &mut p, &how) } == 0 { Err(Fail::last()) } else { Ok(Printer(p)) }
}

unsafe fn str_at(p: *const u16) -> String {
    if p.is_null() { return String::new(); }
    unsafe { String::from_utf16_lossy(std::slice::from_raw_parts(p, (0..).take_while(|&i| *p.add(i) != 0).count())) }
}

/// What a document does, its most telling state first. Empty: it waits its turn.
fn doing(state: u32) -> &'static str {
    let is = |bits: u32| state & bits != 0;
    if is(JOB_STATUS_DELETING) { t!("Удаляется", "Deleting", tw: "正在刪除") }
    else if is(JOB_STATUS_PAPEROUT) { t!("Нет бумаги", "Out of paper", tw: "缺紙") }
    else if is(JOB_STATUS_OFFLINE) { t!("Принтер не в сети", "Printer offline", tw: "印表機離線") }
    else if is(JOB_STATUS_ERROR | JOB_STATUS_BLOCKED_DEVQ) { t!("Ошибка", "Error", tw: "錯誤") }
    else if is(JOB_STATUS_USER_INTERVENTION) { t!("Требуется вмешательство", "Needs attention", tw: "需要處理") }
    else if is(JOB_STATUS_PAUSED) { t!("Приостановлен", "Paused", tw: "已暫停") }
    else if is(JOB_STATUS_PRINTING) { t!("Печатается", "Printing", tw: "正在列印") }
    else if is(JOB_STATUS_SPOOLING) { t!("Постановка в очередь", "Spooling", tw: "正在多工緩衝處理") }
    else if is(JOB_STATUS_PRINTED | JOB_STATUS_COMPLETE) { t!("Напечатан", "Printed", tw: "已列印") }
    else { "" }
}

fn standing(state: u32) -> &'static str {
    let is = |bits: u32| state & bits != 0;
    if is(PRINTER_STATUS_PAUSED) { t!("Печать приостановлена", "Printing is paused", tw: "列印已暫停") }
    else if is(PRINTER_STATUS_OFFLINE | PRINTER_STATUS_NOT_AVAILABLE) { t!("Принтер не в сети", "The printer is offline", tw: "印表機離線") }
    else if is(PRINTER_STATUS_PAPER_JAM) { t!("Замятие бумаги", "Paper jam", tw: "卡紙") }
    else if is(PRINTER_STATUS_PAPER_OUT | PRINTER_STATUS_PAPER_PROBLEM) { t!("Нет бумаги", "The printer is out of paper", tw: "印表機缺紙") }
    else if is(PRINTER_STATUS_DOOR_OPEN) { t!("Открыта крышка", "A door is open", tw: "機門未關") }
    else if is(PRINTER_STATUS_NO_TONER) { t!("Закончился тонер", "Out of toner or ink", tw: "碳粉或墨水已用盡") }
    else if is(PRINTER_STATUS_ERROR | PRINTER_STATUS_USER_INTERVENTION) { t!("Принтер требует внимания", "The printer needs attention", tw: "印表機需要處理") }
    else { t!("Принтер готов", "The printer is ready", tw: "印表機已就緒") }
}

fn idle() -> String {
    let n = WAITING.load(Relaxed);
    let docs = if n == 0 { t!("Нет документов в очереди", "No documents waiting", tw: "沒有等候中的文件").to_string() } else { tf!("Документов в очереди: {}", "Documents waiting: {}", tw: "等候中的文件：{}", n) };
    format!("{}\n{docs}", standing(STATE.load(Relaxed)))
}

/// "2 / 5" while it prints, else how many it has.
fn pages(done: u32, all: u32) -> String {
    match (done, all) { (0, 0) => String::new(), (0, n) | (n, 0) => n.to_string(), (d, n) => format!("{d} / {n}") }
}

fn size(bytes: u32) -> String {
    let mut b = [0u16; 32];
    if bytes == 0 || unsafe { StrFormatByteSizeW(bytes as i64, b.as_mut_ptr(), 32) }.is_null() { String::new() } else { unsafe { str_at(b.as_ptr()) } }
}

/// The printer's own state. One that is set to work offline does not say so in it.
fn state(p: &Printer) -> u32 {
    let mut need = 0;
    unsafe {
        GetPrinterW(p.0, 2, null_mut(), 0, &mut need);
        let mut b = vec![0u64; need as usize / 8 + 1];
        if GetPrinterW(p.0, 2, b.as_mut_ptr().cast(), (b.len() * 8) as u32, &mut need) == 0 { return 0; }
        let i = &*b.as_ptr().cast::<PRINTER_INFO_2W>();
        i.Status | if i.Attributes & PRINTER_ATTRIBUTE_WORK_OFFLINE != 0 { PRINTER_STATUS_OFFLINE } else { 0 }
    }
}

fn load() -> Result<Vec<Row>, Fail> {
    let p = open(PRINTER_ACCESS_USE)?;
    let (mut need, mut n) = (0, 0);
    let mut b: Vec<u64> = vec![0; 1024];
    // documents come between the question how much room they take and the reading
    while unsafe { EnumJobsW(p.0, 0, u32::MAX, 2, b.as_mut_ptr().cast(), (b.len() * 8) as u32, &mut need, &mut n) } == 0 {
        let code = unsafe { GetLastError() };
        if code != ERROR_INSUFFICIENT_BUFFER { return Err(Fail::os(code)); }
        b = vec![0; need as usize / 8 + 512];
    }
    STATE.store(state(&p), Relaxed);
    WAITING.store(n, Relaxed);
    let jobs = unsafe { std::slice::from_raw_parts(b.as_ptr().cast::<JOB_INFO_2W>(), n as usize) };
    Ok(jobs.iter().map(|j| unsafe {
        let s = &j.Submitted;
        let when = crate::events::rows::local_time(&format!("{}-{:02}-{:02}T{:02}:{:02}:{:02}Z", s.wYear, s.wMonth, s.wDay, s.wHour, s.wMinute, s.wSecond));
        let (doc, told) = (str_at(j.pDocument), str_at(j.pStatus));
        let says = if told.is_empty() { doing(j.Status).to_string() } else { told };
        Row { key: j.JobId.to_string(), about: format!("{doc}\n{says}").trim().to_string(), cells: vec![doc, says, str_at(j.pUserName), pages(j.PagesPrinted, j.TotalPages), size(j.Size), when], state: j.Status }
    }).collect())
}

fn on(id: usize, r: &Row) -> bool {
    let (gone, paused) = (r.state & JOB_STATUS_DELETING != 0, r.state & JOB_STATUS_PAUSED != 0);
    !gone && match id { PAUSE => !paused, RESUME => paused, _ => true }
}

/// Windows' windows of the printer's driver: 'e' its preferences, 'p' its properties.
fn driver(h: HWND, which: char) {
    let args = format!("printui.dll,PrintUIEntry /{which} /n \"{}\"", name());
    unsafe { ShellExecuteW(h, null(), w("rundll32.exe").as_ptr(), w(&args).as_ptr(), null(), SW_SHOW) };
}

fn ask(h: HWND, id: usize, row: Option<&Row>) -> Option<String> {
    match id {
        CANCEL => confirm(h, &tf!("Отменить печать документа «{}»?", "Cancel printing {}?", tw: "要取消列印 {} 嗎？", row?.cells[0])).then(String::new),
        PRINTER => {
            let paused = STATE.load(Relaxed) & PRINTER_STATUS_PAUSED != 0;
            let first = if paused { t!("Возобновить печать", "Resume printing", tw: "繼續列印") } else { t!("Приостановить печать", "Pause printing", tw: "暫停列印") };
            let choices = [first, t!("Отменить все документы", "Cancel all documents", tw: "取消所有文件"), t!("Настройки печати", "Printing preferences", tw: "列印喜好設定"), t!("Свойства принтера", "Printer properties", tw: "印表機內容")];
            match board::choose(h, name(), standing(STATE.load(Relaxed)), &choices)? {
                0 => Some(if paused { PRINTER_CONTROL_RESUME } else { PRINTER_CONTROL_PAUSE }.to_string()),
                1 => confirm(h, t!("Отменить печать всех документов?", "Cancel all the documents of this printer?", tw: "要取消此印表機的所有文件嗎？")).then(|| PRINTER_CONTROL_PURGE.to_string()),
                n => {
                    driver(h, if n == 2 { 'e' } else { 'p' });
                    None
                }
            }
        }
        _ => Some(String::new()),
    }
}

fn act(id: usize, key: &str, answer: &str) -> Result<(), Fail> {
    let ok = if id == PRINTER {
        let Ok(what) = answer.parse() else { return Ok(()) };
        let p = open(PRINTER_ACCESS_ADMINISTER)?;
        unsafe { SetPrinterW(p.0, 0, null(), what) }
    } else {
        let Ok(job) = key.parse() else { return Ok(()) };
        let what = match id { PAUSE => JOB_CONTROL_PAUSE, RESUME => JOB_CONTROL_RESUME, RESTART => JOB_CONTROL_RESTART, _ => JOB_CONTROL_DELETE };
        let p = open(PRINTER_ACCESS_USE)?;
        unsafe { SetJobW(p.0, job, 0, null(), what) }
    };
    if ok == 0 { Err(Fail::last()) } else { Ok(()) }
}

/// Until a document comes, goes or changes, or the printer does.
fn changed() -> bool {
    static WATCH: Mutex<Option<(Printer, usize)>> = Mutex::new(None);
    let Ok(mut at) = WATCH.lock() else { return false };
    if at.is_none() {
        let Ok(p) = open(PRINTER_ACCESS_USE) else { return false };
        let h = unsafe { FindFirstPrinterChangeNotification(p.0, PRINTER_CHANGE_JOB | PRINTER_CHANGE_SET_PRINTER, 0, null()) };
        if h == INVALID_HANDLE_VALUE { return false; }
        *at = Some((p, h as usize));
    }
    let Some((_, h)) = &*at else { return false };
    let h = *h as HANDLE;
    // one page after the other changes the document: a breath between two readings
    std::thread::sleep(std::time::Duration::from_millis(300));
    unsafe { WaitForSingleObject(h, INFINITE) == WAIT_OBJECT_0 && FindNextPrinterChangeNotification(h, null_mut(), null(), null_mut()) != 0 }
}

unsafe impl Send for Printer {} // a handle of the spooler, good on any thread

fn usual() -> String {
    let (mut b, mut n) = ([0u16; 512], 512);
    if unsafe { GetDefaultPrinterW(b.as_mut_ptr(), &mut n) } == 0 { String::new() } else { unsafe { str_at(b.as_ptr()) } }
}

pub fn run(args: &[String]) {
    let name = args.first().filter(|a| !a.is_empty()).cloned().unwrap_or_else(usual);
    if name.is_empty() { return info(null_mut(), t!("Нет принтеров", "No printers", tw: "沒有印表機")); }
    let title: &'static str = Box::leak(name.clone().into_boxed_str());
    _ = NAME.set(name);
    board::run(Board {
        tool: "queue", title,
        cols: vec![
            (t!("Документ", "Document", tw: "文件"), 330),
            (t!("Состояние", "Status", tw: "狀態"), 160),
            (t!("Владелец", "Owner", tw: "擁有者"), 130),
            (t!("Страницы", "Pages", tw: "頁數"), 90),
            (t!("Размер", "Size", tw: "大小"), 100),
            (t!("Отправлен", "Submitted", tw: "已送出"), 180),
        ],
        commands: vec![
            Command { id: PAUSE, glyph: "\u{E769}", label: t!("Приостановить", "Pause", tw: "暫停"), row: true },
            Command { id: RESUME, glyph: "\u{E768}", label: t!("Продолжить", "Resume", tw: "繼續"), row: true },
            Command { id: RESTART, glyph: "\u{E777}", label: t!("Перезапустить", "Restart", tw: "重新啟動"), row: true },
            Command { id: CANCEL, glyph: "\u{E711}", label: t!("Отменить", "Cancel", tw: "取消"), row: true },
            Command { id: PRINTER, glyph: "\u{E749}", label: t!("Принтер", "Printer", tw: "印表機"), row: false },
        ],
        open: PRINTER, sort: 5, arg: format!("\"{title}\""), idle, watch: Some(changed), load, on, ask, act,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_a_document_can_do_is_offered() {
        let can = |state| [PAUSE, RESUME, RESTART, CANCEL].map(|c| on(c, &Row { key: String::new(), cells: vec![], about: String::new(), state }));
        assert_eq!(can(JOB_STATUS_PRINTING), [true, false, true, true]);
        assert_eq!(can(JOB_STATUS_PAUSED), [false, true, true, true]);
        assert_eq!(can(JOB_STATUS_DELETING), [false; 4]);
    }

    #[test]
    fn the_telling_state_comes_first_and_pages_are_counted() {
        assert_eq!(doing(JOB_STATUS_PRINTING | JOB_STATUS_PAPEROUT), doing(JOB_STATUS_PAPEROUT));
        assert!(doing(0).is_empty());
        assert_eq!([pages(0, 0), pages(0, 5), pages(2, 5), pages(3, 0)], ["", "5", "2 / 5", "3"]);
    }
}
