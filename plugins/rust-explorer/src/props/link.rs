//! A shortcut (.lnk): what it starts, where, and its comment.
use super::*;
use windows::{Win32::{System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ, STGM_READWRITE}, UI::Shell::{IShellLinkW, SLGP_RAWPATH, ShellLink}}, core::{HSTRING, Interface}};

#[derive(Clone, PartialEq, Default, Debug)]
pub(super) struct Link { pub(super) target: String, pub(super) dir: String, pub(super) comment: String }

fn load(path: &Path, write: bool) -> windows::core::Result<(IShellLinkW, IPersistFile)> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let file: IPersistFile = link.cast()?;
        file.Load(&HSTRING::from(path.as_os_str()), if write { STGM_READWRITE } else { STGM_READ })?;
        Ok((link, file))
    }
}

fn text(read: impl FnOnce(&mut [u16]) -> windows::core::Result<()>) -> String {
    let mut b = vec![0u16; 32768];
    if read(&mut b).is_err() { return String::new(); }
    String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(0)])
}

/// None for other files and for shortcuts without a path of their own (Store apps, places of the Shell).
pub(super) fn read(path: &Path) -> Option<Link> {
    if !path.extension()?.eq_ignore_ascii_case("lnk") { return None; }
    let (link, _) = load(path, false).ok()?;
    let exe = text(|b| unsafe { link.GetPath(b, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32) });
    if exe.is_empty() { return None; }
    Some(Link { target: join(&exe, &text(|b| unsafe { link.GetArguments(b) })), dir: text(|b| unsafe { link.GetWorkingDirectory(b) }), comment: text(|b| unsafe { link.GetDescription(b) }) })
}

pub(super) fn save(path: &Path, new: &Link) -> Result<(), String> {
    let (exe, args) = split(&new.target, |p| Path::new(p).exists());
    if exe.is_empty() { return Err(std::io::Error::from(std::io::ErrorKind::InvalidInput).to_string()); }
    let write = || unsafe {
        let (link, file) = load(path, true)?;
        link.SetPath(&HSTRING::from(exe))?;
        link.SetArguments(&HSTRING::from(args))?;
        link.SetWorkingDirectory(&HSTRING::from(new.dir.trim()))?;
        link.SetDescription(&HSTRING::from(new.comment.as_str()))?;
        file.Save(&HSTRING::from(path.as_os_str()), true)
    };
    write().map_err(|e: windows::core::Error| e.message())
}

/// The program and its arguments as one line, as Windows shows them.
fn join(exe: &str, args: &str) -> String {
    let exe = if exe.contains(' ') { format!("\"{exe}\"") } else { exe.into() };
    if args.is_empty() { exe } else { format!("{exe} {args}") }
}

/// The program and the arguments of such a line.
pub(super) fn split(line: &str, exists: impl Fn(&str) -> bool) -> (&str, &str) {
    let line = line.trim();
    if let Some(rest) = line.strip_prefix('"') {
        return rest.split_once('"').map_or((rest, ""), |(exe, args)| (exe, args.trim_start()));
    }
    if exists(line) { return (line, ""); } // a path with spaces typed without quotes
    line.split_once(' ').map_or((line, ""), |(exe, args)| (exe, args.trim_start()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_line_comes_apart_as_it_was_put_together() {
        for (exe, args) in [(r"C:\a b\c.exe", "-x \"1 2\""), (r"C:\c.exe", "/k dir"), (r"C:\a b\c.exe", ""), ("%windir%\\x.exe", "")] {
            assert_eq!(split(&join(exe, args), |_| false), (exe, args));
        }
        assert_eq!(split(r"C:\a b\c.exe", |p| p == r"C:\a b\c.exe"), (r"C:\a b\c.exe", ""));
        assert_eq!(split("  ", |_| false), ("", ""));
    }
}
