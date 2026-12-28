//! The part of Windows Update that needs an administrator: the elevated copy downloads and installs the updates it is given by id, one
//! after the other and without a window, and writes how far each is where the window can read it.
use super::{Found, describe, session};
use crate::sys;
use windows::{
    Win32::{Foundation::VARIANT_TRUE, System::{Com::{CLSCTX_INPROC_SERVER, CoCreateInstance}, UpdateAgent::*, Variant::VARIANT}},
    core::{BSTR, Interface, Ref, Result, implement},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError},
    System::Threading::{CreateMutexW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE},
};

/// Only an administrator can write here, so what the window reads is what the elevated copy wrote.
const PROGRESS: &str = r"SOFTWARE\WinRust\Updating";
const RUNNING: windows_sys::core::PCWSTR = windows_sys::w!(r"Global\FluentRustUpdating");

/// How far an update is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step { Waiting, Downloading(u8), Installing(u8), Done, Restart, Failed(u32) }

impl Step {
    /// A failure is its error code: those have the top bit, the others never do.
    fn pack(self) -> u32 {
        match self {
            Step::Waiting => 0x100,
            Step::Downloading(p) => 0x200 | u32::from(p),
            Step::Installing(p) => 0x300 | u32::from(p),
            Step::Done => 0x400,
            Step::Restart => 0x500,
            Step::Failed(e) => e | 1 << 31,
        }
    }
    fn unpack(v: u32) -> Option<Self> {
        let p = (v as u8).min(100);
        Some(match v >> 8 { 1 => Step::Waiting, 2 => Step::Downloading(p), 3 => Step::Installing(p), 4 => Step::Done, 5 => Step::Restart, _ if v >> 31 == 1 => Step::Failed(v), _ => return None })
    }
}

/// Whether an elevated copy is at work, also one an earlier window started.
pub fn running() -> bool {
    unsafe {
        let m = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, RUNNING);
        if m.is_null() { return GetLastError() == ERROR_ACCESS_DENIED; } // it is there, but belongs to an administrator
        CloseHandle(m);
        true
    }
}

/// What the elevated copy wrote last, by the id of the update.
pub fn steps() -> Vec<(String, Step)> {
    winrust_common::reg::values(&format!(r"HKLM\{PROGRESS}")).into_iter()
        .filter_map(|(id, _, b)| Some((id, Step::unpack(u32::from_le_bytes(b.get(..4)?.try_into().ok()?))?))).collect()
}

fn write(id: &str, s: Step) { sys::set_hklm_dword(PROGRESS, id, s.pack()); }

/// "id,id,…", each the name Windows Update gives an update.
pub fn ids(text: &str) -> Option<Vec<&str>> {
    let all: Vec<&str> = text.split(',').collect();
    let id = |s: &&str| s.len() == 36 && s.bytes().enumerate().all(|(i, b)| if [8, 13, 18, 23].contains(&i) { b == b'-' } else { b.is_ascii_hexdigit() });
    (all.len() <= 60 && all.iter().all(id)).then_some(all)
}

/// In the elevated copy. True: every one was installed.
pub fn run(text: &str) -> bool {
    let Some(ids) = ids(text) else { return false };
    let one = unsafe { CreateMutexW(std::ptr::null(), 0, RUNNING) };
    if one.is_null() || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS { return false; }
    _ = winrust_common::reg::delete_tree(&format!(r"HKLM\{PROGRESS}"));
    for id in &ids { write(id, Step::Waiting); }
    let mut all = true;
    let mut left: Vec<&str> = ids.clone();
    let mut done = |id: &str, r: Result<Step>| {
        let s = r.unwrap_or_else(|e| Step::Failed(e.code().0 as u32));
        all &= !matches!(s, Step::Failed(_));
        write(id, s);
    };
    match session().and_then(|s| Ok((wanted(&s, &ids)?, s))) {
        Ok((found, s)) => for (f, u) in found {
            left.retain(|id| !id.eq_ignore_ascii_case(&f.id));
            done(&f.id, install(&s, &u, &|step| write(&f.id, step)));
        },
        Err(e) => for id in left.drain(..) { done(id, Err(e.clone())); },
    }
    for id in left { done(id, Err(windows::core::HRESULT(0x8024_000C_u32 as i32).into())); } // WU_E_NOOP: Windows no longer offers it
    unsafe { CloseHandle(one) };
    all
}

/// The updates with these ids; the ones that want the PC for themselves come last. What the window's search left is enough mostly.
fn wanted(s: &IUpdateSession, ids: &[&str]) -> Result<Vec<(Found, IUpdate)>> {
    unsafe {
        let mut out: Vec<(Found, IUpdate)> = Vec::new();
        for online in [false, true] {
            let c = super::search(s, online)?;
            out = (0..c.Count()?).filter_map(|i| { let u = c.get_Item(i).ok()?; Some((describe(&u)?, u)) }).filter(|(f, _)| ids.iter().any(|id| id.eq_ignore_ascii_case(&f.id))).collect();
            if out.len() >= ids.len() { break; }
        }
        out.sort_by_key(|(_, u)| u.InstallationBehavior().and_then(|b| b.Impact()).is_ok_and(|i| i == iiRequiresExclusiveHandling));
        Ok(out)
    }
}

fn install(s: &IUpdateSession, u: &IUpdate, tell: &dyn Fn(Step)) -> Result<Step> {
    unsafe {
        let one: IUpdateCollection = CoCreateInstance(&UpdateCollection, None, CLSCTX_INPROC_SERVER)?;
        one.Add(u)?;
        if !u.EulaAccepted()?.as_bool() { u.AcceptEula()?; } // the user said yes to them in the window
        let nothing = VARIANT::default();
        if !u.IsDownloaded()?.as_bool() {
            tell(Step::Downloading(0));
            let d = s.CreateUpdateDownloader()?;
            d.SetUpdates(&one)?;
            let job = d.BeginDownload(&IDownloadProgressChangedCallback::from(Quiet), &IDownloadCompletedCallback::from(Quiet), &nothing)?;
            follow(|| Ok((job.IsCompleted()?.as_bool(), job.GetProgress()?.PercentComplete()?)), &|p| tell(Step::Downloading(p)))?;
            let r = d.EndDownload(&job)?;
            good(r.ResultCode()?, r.HResult()?)?;
        }
        tell(Step::Installing(0));
        let i = s.CreateUpdateInstaller()?;
        i.SetUpdates(&one)?;
        if let Ok(i) = i.cast::<IUpdateInstaller2>() { _ = i.SetForceQuiet(VARIANT_TRUE); } // no window of an installer's own
        let job = i.BeginInstall(&IInstallationProgressChangedCallback::from(Quiet), &IInstallationCompletedCallback::from(Quiet), &nothing)?;
        follow(|| Ok((job.IsCompleted()?.as_bool(), job.GetProgress()?.PercentComplete()?)), &|p| tell(Step::Installing(p)))?;
        let r = i.EndInstall(&job)?;
        good(r.ResultCode()?, r.HResult()?)?;
        Ok(if r.RebootRequired()?.as_bool() { Step::Restart } else { Step::Done })
    }
}

fn good(code: OperationResultCode, error: i32) -> Result<()> {
    if code == orcSucceeded || code == orcSucceededWithErrors { return Ok(()); }
    Err(windows::core::HRESULT(if error < 0 { error } else { 0x8000_4005_u32 as i32 }).into())
}

/// Says each new percentage until the job is over.
fn follow(now: impl Fn() -> Result<(bool, i32)>, tell: &dyn Fn(u8)) -> Result<()> {
    let mut last = 0;
    loop {
        let (over, p) = now()?;
        let p = p.clamp(0, 100) as u8;
        if p != last { (last, _) = (p, tell(p)); }
        if over { return Ok(()); }
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
}

/// The jobs want someone to tell; `follow` looks for itself.
#[implement(IDownloadProgressChangedCallback, IDownloadCompletedCallback, IInstallationProgressChangedCallback, IInstallationCompletedCallback)]
struct Quiet;
impl IDownloadProgressChangedCallback_Impl for Quiet_Impl { fn Invoke(&self, _: Ref<IDownloadJob>, _: Ref<IDownloadProgressChangedCallbackArgs>) -> Result<()> { Ok(()) } }
impl IDownloadCompletedCallback_Impl for Quiet_Impl { fn Invoke(&self, _: Ref<IDownloadJob>, _: Ref<IDownloadCompletedCallbackArgs>) -> Result<()> { Ok(()) } }
impl IInstallationProgressChangedCallback_Impl for Quiet_Impl { fn Invoke(&self, _: Ref<IInstallationJob>, _: Ref<IInstallationProgressChangedCallbackArgs>) -> Result<()> { Ok(()) } }
impl IInstallationCompletedCallback_Impl for Quiet_Impl { fn Invoke(&self, _: Ref<IInstallationJob>, _: Ref<IInstallationCompletedCallbackArgs>) -> Result<()> { Ok(()) } }

const MICROSOFT_UPDATE: &str = "7971f918-a847-4430-9279-4a52d1efe18d";

fn services() -> Result<IUpdateServiceManager2> {
    session()?; // COM is ready on this thread
    unsafe { CoCreateInstance::<_, IUpdateServiceManager>(&UpdateServiceManager, None, CLSCTX_INPROC_SERVER)?.cast() }
}

/// Whether Windows also gets updates for other Microsoft products.
pub fn products() -> Option<bool> {
    unsafe {
        let all = services().ok()?.Services().ok()?;
        let on = (0..all.Count().ok()?).filter_map(|i| all.get_Item(i).ok()).any(|s| {
            s.ServiceID().is_ok_and(|id| id.to_string().eq_ignore_ascii_case(MICROSOFT_UPDATE)) && s.IsRegisteredWithAU().is_ok_and(|b| b.as_bool())
        });
        Some(on)
    }
}

/// In the elevated copy.
pub fn set_products(on: bool) -> bool {
    unsafe {
        let r = services().and_then(|m| if on { m.AddService2(&BSTR::from(MICROSOFT_UPDATE), 7, &BSTR::new()).map(drop) } else { m.RemoveService(&BSTR::from(MICROSOFT_UPDATE)) });
        r.is_ok() && sys::set_hklm_dword(super::UX, "AllowMUUpdateService", on as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_comes_back_as_it_was_written() {
        for s in [Step::Waiting, Step::Downloading(0), Step::Downloading(40), Step::Installing(100), Step::Done, Step::Restart, Step::Failed(0x8024_0022)] { assert_eq!(Step::unpack(s.pack()), Some(s)); }
        assert_eq!((Step::unpack(0), Step::unpack(0x600)), (None, None));
    }

    #[test]
    fn only_names_of_updates_are_taken() {
        let a = "0fa1201d-4330-4fa8-8ae9-b877473b6441";
        assert_eq!(ids(&format!("{a},{a}")).map(|v| v.len()), Some(2));
        for bad in ["", "x", &format!("{a},"), &format!("{a}' or 1=1"), &a.replace('-', "0")] { assert!(ids(bad).is_none(), "{bad}"); }
        assert!(!run("not an id"));
    }
}
