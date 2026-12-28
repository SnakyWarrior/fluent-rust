//! Windows' own icons for our programs, read from this PC's files and apps into %ProgramData%\WinRust\icons
//! (`winrust_common::icons::native`). Nothing of Microsoft's is in our repository or our exe.
#![cfg_attr(test, allow(dead_code))] // tested on its own (Cargo.toml)
use std::{fs, path::{Path, PathBuf}};
use windows::{
    Win32::{
        Foundation::SIZE,
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
        UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY},
    },
    core::HSTRING,
};
use windows_sys::Win32::{Graphics::Gdi::*, UI::{Shell::SHDefExtractIconW, WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO}}};

enum From { App(&'static str), File(&'static str, i32) }
use From::{App, File};

const SIZES: [i32; 9] = [16, 20, 24, 32, 40, 48, 64, 96, 128];

/// (program, id of its picture, where Windows has it, the first that is there). The rest have nothing alike in Windows and keep ours.
const PICTURES: &[(&str, u16, &[From])] = &[
    ("wintools", 1, &[App("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"), File(r"System32\notepad.exe", 0)]),
    ("wintools", 2, &[App("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"), File(r"System32\calc.exe", 0)]),
    ("wintools", 3, &[File("regedit.exe", 0)]),
    ("wintools", 4, &[File(r"System32\miguiresource.dll", 0)]),
    ("wintools", 5, &[File(r"System32\devmgr.dll", 5)]),
    ("wintools", 6, &[File(r"System32\dmdskres.dll", 0)]),
    ("wintools", 7, &[App("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic")]),
    ("wintools", 9, &[File(r"System32\filemgmt.dll", 0)]),
    ("wintools", 10, &[File(r"System32\miguiresource.dll", 1)]),
    ("wintools", 11, &[File(r"System32\sysdm.cpl", 0)]),
    ("wintools", 12, &[File(r"System32\msinfo32.exe", 0)]),
    ("wintools", 13, &[File(r"System32\authfwgp.dll", 0)]),
    ("wintools", 14, &[File(r"System32\filemgmt.dll", 1)]),
    ("wintools", 15, &[File(r"System32\certmgr.dll", 0)]),
    ("wintools", 16, &[File(r"System32\printui.exe", 0)]),
    ("rtaskmgr-win32", 1, &[File(r"System32\Taskmgr.exe", 0)]),
    ("rust-explorer", 1, &[File(r"System32\imageres.dll", -55)]), // the Recycle Bin's window; the folders' go by `explorer_look`
    ("photoview", 1, &[App("Microsoft.Windows.Photos_8wekyb3d8bbwe!App")]),
    ("rust-settings", 1, &[App(SETTINGS)]),
    ("topbar", 1, &[App(SETTINGS)]), // its settings window
];
const SETTINGS: &str = "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";

/// Once for each run of the installer. What Windows has no picture for stays as it is.
pub(crate) fn refresh() -> Result<(), String> {
    static DONE: std::sync::Once = std::sync::Once::new();
    let mut done = Ok(());
    if let Some(dir) = winrust_common::icons::native::dir() { DONE.call_once(|| done = build(&dir).map_err(|e| e.to_string())); }
    done
}

fn build(dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    if let Some(old) = dir.parent() { let _ = fs::remove_file(old.join("icons.txt")); } // the choice of icon sets there was once
    let dir = dir.to_path_buf();
    // the shell's items want an apartment of their own
    std::thread::spawn(move || {
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        let done = PICTURES.iter().try_for_each(|(program, id, places)| {
            let Some(ico) = places.iter().map(pictures).find(|p| !p.is_empty()).map(|p| ico(&p)) else { return Ok(()) };
            let to = dir.join(format!("{program}-{id}.ico"));
            if fs::read(&to).is_ok_and(|old| old == ico) { return Ok(()); }
            winrust_common::style::write_atomic_bytes(&to, &ico)
        });
        if com { unsafe { CoUninitialize() } }
        done
    }).join().unwrap_or_else(|_| Err(std::io::Error::other("icons")))
}

/// Straight BGRA rows from the top, by size.
fn pictures(from: &From) -> Vec<(i32, Vec<u8>)> {
    SIZES.iter().filter_map(|&s| Some((s, match from { App(id) => app(id, s), File(f, i) => file(f, *i, s) }?))).collect()
}

fn app(id: &str, size: i32) -> Option<Vec<u8>> {
    unsafe {
        let item: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(format!(r"shell:AppsFolder\{id}")), None).ok()?;
        let bitmap = item.GetImage(SIZE { cx: size, cy: size }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?.0;
        let px = pixels(bitmap, size);
        DeleteObject(bitmap);
        let mut px = px?;
        for p in px.chunks_exact_mut(4).filter(|p| p[3] != 0 && p[3] != 255) { // the shell gives them premultiplied
            for i in 0..3 { p[i] = (p[i] as u32 * 255 / p[3] as u32).min(255) as u8; }
        }
        Some(px)
    }
}

fn file(name: &str, index: i32, size: i32) -> Option<Vec<u8>> {
    let path = PathBuf::from(std::env::var_os("SystemRoot")?).join(name);
    let path: Vec<u16> = path.to_str()?.encode_utf16().chain([0]).collect();
    unsafe {
        let mut icon = std::ptr::null_mut();
        if SHDefExtractIconW(path.as_ptr(), index, 0, &mut icon, std::ptr::null_mut(), size as u32) != 0 || icon.is_null() { return None; }
        let mut info: ICONINFO = std::mem::zeroed();
        let known = GetIconInfo(icon, &mut info) != 0;
        DestroyIcon(icon);
        if !known { return None; }
        let (color, mask) = (pixels(info.hbmColor, size), pixels(info.hbmMask, size));
        DeleteObject(info.hbmColor);
        DeleteObject(info.hbmMask);
        let mut color = color?;
        if color.chunks_exact(4).all(|p| p[3] == 0) { // an old picture without a soft edge: its mask is black where it shows
            for (p, m) in color.chunks_exact_mut(4).zip(mask?.chunks_exact(4)) { p[3] = if m[0] == 0 { 255 } else { 0 }; }
        }
        Some(color)
    }
}

/// None when the picture has another size: a scaled one is left to whoever shows it.
unsafe fn pixels(bitmap: HBITMAP, size: i32) -> Option<Vec<u8>> {
    unsafe {
        let mut b: BITMAP = std::mem::zeroed();
        if GetObjectW(bitmap, size_of::<BITMAP>() as i32, (&raw mut b).cast()) == 0 || (b.bmWidth, b.bmHeight) != (size, size) { return None; }
        let mut px = vec![0u8; (size * size * 4) as usize];
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: size, biHeight: -size, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let dc = GetDC(std::ptr::null_mut());
        let lines = GetDIBits(dc, bitmap, 0, size as u32, px.as_mut_ptr().cast(), &mut bi, DIB_RGB_COLORS);
        ReleaseDC(std::ptr::null_mut(), dc);
        (lines == size).then_some(px)
    }
}

fn ico(pictures: &[(i32, Vec<u8>)]) -> Vec<u8> {
    let mut out: Vec<u8> = [0u16, 1, pictures.len() as u16].iter().flat_map(|v| v.to_le_bytes()).collect();
    let mask = |s: i32| ((s + 31) / 32 * 4 * s) as usize;
    let mut at = 6 + 16 * pictures.len();
    for (s, px) in pictures {
        let len = 40 + px.len() + mask(*s);
        out.extend([*s as u8, *s as u8, 0, 0, 1, 0, 32, 0]);
        out.extend([len as u32, at as u32].iter().flat_map(|v| v.to_le_bytes()));
        at += len;
    }
    for (s, px) in pictures {
        // BITMAPINFOHEADER: the height counts the mask too
        out.extend([40, *s, s * 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0].iter().flat_map(|v| v.to_le_bytes()));
        for row in px.chunks_exact(*s as usize * 4).rev() { out.extend(row); }
        out.resize(out.len() + mask(*s), 0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_of_windows_becomes_an_icon_file_windows_reads() {
        let dir = std::env::temp_dir().join(format!("wr-native-icons-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let px = pictures(&File("regedit.exe", 0));
        assert!(px.len() >= 5 && px.iter().any(|(s, p)| *s == 32 && p.chunks_exact(4).any(|p| p[3] == 255)));
        let to = dir.join("a.ico");
        fs::write(&to, ico(&px)).unwrap();
        // read back as a file outside Windows' folder: `join` keeps an absolute path
        assert_eq!(file(to.to_str().unwrap(), 0, 32), px.iter().find(|p| p.0 == 32).map(|p| p.1.clone()));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn each_picture_is_named_once() {
        let mut seen = std::collections::HashSet::new();
        assert!(PICTURES.iter().all(|p| seen.insert((p.0, p.1))));
        if let Some(to) = std::env::var_os("WR_ICONS_OUT") { build(Path::new(&to)).unwrap(); } // to look at them
    }
}
