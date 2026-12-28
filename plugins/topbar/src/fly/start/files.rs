//! The files and folders of Search: from rust-search when it is installed, else from the index Windows keeps itself. One
//! worker thread asks; between searches it holds nothing.

use super::*;
use std::time::Duration;
use windows::Win32::System::{
    Com::{CLSCTX_INPROC_SERVER, CLSIDFromProgID, CoCreateInstance, CoFreeUnusedLibraries, DISPATCH_FLAGS, DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPPARAMS, IDispatch},
    Variant::VARIANT,
};
use windows::core::{BSTR, GUID, HSTRING, PCWSTR, Result, w};

const MOST: usize = 40;

/// What an entry of `APPS` that a search brought is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::fly) enum Found { No, File, Folder, Setting, Photo }

struct Ask { q: String, hw: isize }

static WANT: (Mutex<Option<Ask>>, Condvar) = (Mutex::new(None), Condvar::new());
static FOR: Mutex<String> = Mutex::new(String::new()); // the text the files in APPS were found for

pub(in crate::fly) fn files_are_for(q: &str) -> bool { *FOR.lock().unwrap() == q }

/// Looks for what is typed; the panel `hw` is told when `APPS` has it.
pub(in crate::fly) fn find_files(hw: HWND) {
    static STARTED: AtomicBool = AtomicBool::new(false);
    let q = QUERY.with_borrow(|q| q.trim().to_lowercase());
    *WANT.0.lock().unwrap() = Some(Ask { q, hw: hw as isize });
    if !STARTED.swap(true, Relaxed) && !crate::shared::spawn(worker) { STARTED.store(false, Relaxed); }
    WANT.1.notify_one();
}

fn worker() {
    let _com = super::loader::Apartment::new();
    let rs = PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or_default()).join(r"rs-search\rs.exe").is_file();
    let mut index: Option<Index> = None;
    loop {
        let mut want = WANT.0.lock().unwrap();
        while want.is_none() {
            let (g, idle) = WANT.1.wait_timeout(want, Duration::from_secs(if index.is_some() { 20 } else { 3600 })).unwrap();
            want = g;
            if idle.timed_out() && index.take().is_some() { unsafe { CoFreeUnusedLibraries() }; }
        }
        // typing goes on: only the last text is looked for
        let (mut want, _) = WANT.1.wait_timeout(want, Duration::from_millis(90)).unwrap();
        let Some(ask) = want.take() else { continue };
        drop(want);
        let found = if ask.q.chars().count() < 2 { Vec::new() } else if rs { winrust_common::search::ask_all(&ask.q) } else {
            if index.is_none() { index = Index::open().ok(); }
            let found = index.as_ref().map(|i| i.find(&ask.q));
            match found { Some(Ok(v)) => v, Some(Err(_)) => { index = None; Vec::new() } None => Vec::new() }
        };
        if WANT.0.lock().unwrap().is_some() { continue; } // something else is typed already
        let entries: Vec<AppEntry> = super::pages::found(&ask.q).into_iter().chain(ranked(found, &ask.q).into_iter().filter_map(entry).take(2 * MOST)).collect();
        {
            let mut apps = APPS.lock().unwrap();
            apps.retain(|a| a.found == Found::No);
            apps.extend(entries);
            *FOR.lock().unwrap() = ask.q;
        }
        APPS_GEN.fetch_add(1, Release);
        if START_HW.load(Relaxed) == ask.hw { unsafe { PostMessageW(ask.hw as HWND, WM_APP_APPS, 0, 0) }; }
    }
}

fn entry(path: String) -> Option<AppEntry> {
    let p = std::path::Path::new(&path);
    let folder = p.is_dir();
    let name = p.file_name()?.to_string_lossy().into_owned();
    Some(AppEntry { found: if folder { Found::Folder } else if photo(p) { Found::Photo } else { Found::File }, ..AppEntry::new(name, wide(&path), true) })
}

fn photo(p: &std::path::Path) -> bool {
    p.extension().is_some_and(|x| ["jpg", "jpeg", "png", "gif", "bmp", "webp", "heic", "tif", "tiff", "svg"].iter().any(|k| x.eq_ignore_ascii_case(k)))
}

/// The ones worth a row, names that begin with the text first, else in the order they came. Start has the shortcuts.
fn ranked(mut found: Vec<String>, q: &str) -> Vec<String> {
    found.retain(|p| {
        let p = p.to_lowercase();
        !p.ends_with(".lnk") && !p.contains(r"\appdata\") && !p.contains(r"\$recycle.bin\") && !p.contains(r"\node_modules\")
    });
    found.sort_by_key(|p| !p.rsplit('\\').next().unwrap_or(p).to_lowercase().starts_with(q));
    found
}

/// The condition that finds names with every word of `q`: words that begin so (`inside` false, quick), or that have it anywhere.
fn condition(q: &str, inside: bool) -> Option<String> {
    let words: Vec<String> = q.split_whitespace().filter_map(|w| {
        let w: String = w.chars().filter(|c| !matches!(c, '"' | '*' | '?') && !c.is_control()).collect();
        if !w.chars().any(char::is_alphanumeric) { return None; }
        let w = w.replace('\'', "''");
        Some(if inside {
            let w: String = w.chars().flat_map(|c| if matches!(c, '%' | '_' | '[') { vec!['[', c, ']'] } else { vec![c] }).collect();
            format!("System.FileName LIKE '%{w}%'")
        } else { format!("CONTAINS(System.FileName, '\"{w}*\"')") })
    }).collect();
    (!words.is_empty()).then(|| words.join(" AND "))
}

/// A connection to Windows' index, through the automation objects every Windows has.
struct Index(IDispatch);

impl Index {
    fn open() -> Result<Self> {
        unsafe {
            let conn: IDispatch = CoCreateInstance(&CLSIDFromProgID(w!("ADODB.Connection"))?, None, CLSCTX_INPROC_SERVER)?;
            call(&conn, "Open", DISPATCH_METHOD, &mut [BSTR::from("Provider=Search.CollatorDSO;Extended Properties='Application=Windows';").into()])?;
            Ok(Self(conn))
        }
    }

    fn find(&self, q: &str) -> Result<Vec<String>> {
        let mut v = match condition(q, false) { Some(c) => self.ask(&c)?, None => return Ok(Vec::new()) };
        if v.len() < 8 && WANT.0.lock().unwrap().is_none() && let Some(c) = condition(q, true) {
            for p in self.ask(&c)? { if !v.contains(&p) { v.push(p); } }
        }
        Ok(v)
    }

    fn ask(&self, condition: &str) -> Result<Vec<String>> {
        let sql = format!("SELECT TOP {} System.ItemPathDisplay FROM SystemIndex WHERE SCOPE='file:' AND {condition} ORDER BY System.DateModified DESC", 3 * MOST);
        unsafe {
            let rows = IDispatch::try_from(&call(&self.0, "Execute", DISPATCH_METHOD, &mut [BSTR::from(sql).into()])?)?;
            if bool::try_from(&call(&rows, "EOF", DISPATCH_PROPERTYGET, &mut [])?)? { return Ok(Vec::new()); }
            // the arguments go in from the last to the first: text of all the rows, one a line
            let text = call(&rows, "GetString", DISPATCH_METHOD, &mut [BSTR::new().into(), BSTR::from("\n").into(), BSTR::from("|").into(), VARIANT::from(3 * MOST as i32), VARIANT::from(2)])?;
            Ok(BSTR::try_from(&text)?.to_string().lines().filter(|l| !l.is_empty()).map(str::to_string).collect())
        }
    }
}

unsafe fn call(on: &IDispatch, name: &str, how: DISPATCH_FLAGS, args: &mut [VARIANT]) -> Result<VARIANT> {
    let (name, mut id, mut out) = (HSTRING::from(name), 0, VARIANT::default());
    on.GetIDsOfNames(&GUID::zeroed(), &PCWSTR(name.as_ptr()), 1, 0, &mut id)?;
    let params = DISPPARAMS { rgvarg: args.as_mut_ptr(), cArgs: args.len() as u32, ..Default::default() };
    on.Invoke(id, &GUID::zeroed(), 0, how, &params, Some(&mut out), None, None)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_typed_cannot_leave_its_quotes() {
        assert_eq!(condition("my file", false).unwrap(), "CONTAINS(System.FileName, '\"my*\"') AND CONTAINS(System.FileName, '\"file*\"')");
        assert_eq!(condition("a'b\"c*", false).unwrap(), "CONTAINS(System.FileName, '\"a''bc*\"')");
        assert_eq!(condition("50%_[x", true).unwrap(), "System.FileName LIKE '%50[%][_][[]x%'");
        assert_eq!(condition(" ' -- ", false), None);
    }

    #[test]
    fn names_that_begin_with_the_text_lead_and_noise_stays_out() {
        let v = ranked([r"C:\a\my report.txt", r"C:\a\Report.docx", r"C:\u\AppData\report.log", r"C:\s\Report.lnk"].map(String::from).to_vec(), "report");
        assert_eq!(v, [r"C:\a\Report.docx", r"C:\a\my report.txt"]);
    }
}
