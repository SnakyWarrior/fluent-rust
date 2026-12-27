//! The slideshow of the desktop, through the shell's own object for it.

use super::*;
use windows::{
    Win32::{
        System::Com::{CLSCTX_ALL, CoCreateInstance},
        UI::Shell::{BHID_EnumItems, DSO_SHUFFLEIMAGES, DesktopWallpaper, IDesktopWallpaper, IEnumShellItems, IShellItem, IShellItemArray, SHCreateItemFromParsingName, SHCreateShellItemArrayFromShellItem, SIGDN_FILESYSPATH},
    },
    core::HSTRING,
};

fn desk() -> Option<IDesktopWallpaper> { unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).ok() } }

/// (in any order, milliseconds between two pictures)
pub(crate) fn options() -> Option<(bool, u32)> {
    let (mut how, mut ms) = (Default::default(), 0);
    unsafe { desk()?.GetSlideshowOptions(&mut how, &mut ms).ok()? };
    Some((how == DSO_SHUFFLEIMAGES, ms))
}

pub(crate) fn set_options(any: bool, ms: u32) {
    if let Some(d) = desk() { _ = unsafe { d.SetSlideshowOptions(if any { DSO_SHUFFLEIMAGES } else { Default::default() }, ms) }; }
}

/// The folder shown now.
pub(crate) fn folder() -> Option<String> {
    if !wallpaper::slideshow() { return None; }
    unsafe {
        let all: IEnumShellItems = desk()?.GetSlideshow().ok()?.BindToHandler(None, &BHID_EnumItems).ok()?;
        let mut one: [Option<IShellItem>; 1] = [None];
        all.Next(&mut one, None).ok()?;
        let name = one[0].take()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let text = name.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(name.0 as _));
        text
    }
}

/// Asks for a folder and shows its pictures one after another.
pub(crate) fn choose(owner: HWND) -> Option<String> {
    let path = sys::pick_folder(owner)?;
    let start = || -> windows::core::Result<()> {
        unsafe {
            let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(&path), None)?;
            let list: IShellItemArray = SHCreateShellItemArrayFromShellItem(&item)?;
            let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
            d.SetSlideshow(&list)
        }
    };
    match start() {
        Ok(()) => { live_wallpaper::off(); None }
        Err(e) => Some(e.message()),
    }
}
