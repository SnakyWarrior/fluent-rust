//! Your picture: Windows keeps it in many sizes in a folder all users can read, and their addresses where only an administrator writes.

use super::*;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Graphics::GdiPlus::*;

const SIZES: [i32; 12] = [32, 40, 48, 64, 96, 192, 208, 240, 424, 448, 600, 1080];
const KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\AccountPicture\Users";

/// "user's number|picture": whose picture (the elevated copy may run as someone else), and the file.
pub(super) fn parts(text: &str) -> Option<(&str, &Path)> {
    let (sid, file) = text.split_once('|')?;
    let file = Path::new(file);
    (sid.starts_with("S-1-") && sid.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') && file.is_absolute() && file.is_file()).then_some((sid, file))
}

/// The middle square of the picture, `size` px wide, as a JPEG.
unsafe fn square(from: *mut GpBitmap, size: i32, to: &Path) -> bool {
    unsafe {
        let (mut w, mut h, mut out, mut g) = (0, 0, null_mut(), null_mut());
        GdipGetImageWidth(from as _, &mut w);
        GdipGetImageHeight(from as _, &mut h);
        let side = w.min(h) as i32;
        if side == 0 || GdipCreateBitmapFromScan0(size, size, 0, 0x0002_1808, null(), &mut out) != Ok { return false; } // PixelFormat24bppRGB
        GdipGetImageGraphicsContext(out as _, &mut g);
        GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
        GdipGraphicsClear(g, 0xFFFF_FFFF);
        let drawn = GdipDrawImageRectRectI(g, from as _, 0, 0, size, size, (w as i32 - side) / 2, (h as i32 - side) / 2, side, side, UnitPixel, null(), 0, null_mut()) == Ok;
        GdipDeleteGraphics(g);
        let jpeg = windows_sys::core::GUID::from_u128(0x557cf401_1a04_11d3_9a73_0000f81ef32e);
        let saved = drawn && GdipSaveImageToFile(out as _, wide(&to.to_string_lossy()).as_ptr(), &jpeg, null()) == Ok;
        GdipDisposeImage(out as _);
        saved
    }
}

/// In the elevated copy.
pub(super) fn store(text: &str) -> bool {
    let Some((sid, file)) = parts(text) else { return false };
    let public = std::env::var_os("PUBLIC").map_or_else(|| PathBuf::from(r"C:\Users\Public"), PathBuf::from);
    let folder = public.join("AccountPictures").join(sid);
    if std::fs::create_dir_all(&folder).is_err() { return false; }
    let mark = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    unsafe {
        let (mut token, mut from): (usize, *mut GpBitmap) = (0, null_mut());
        let input = GdiplusStartupInput { GdiplusVersion: 1, ..std::mem::zeroed() };
        GdiplusStartup(&mut token, &input, null_mut());
        if GdipCreateBitmapFromFile(wide(&file.to_string_lossy()).as_ptr(), &mut from) != Ok { return false; }
        let done = SIZES.iter().all(|&n| {
            let to = folder.join(format!("fluent-{mark}-Image{n}.jpg"));
            square(from, n, &to) && sys::set_hklm_string(&format!(r"{KEY}\{sid}"), &format!("Image{n}"), &to.to_string_lossy())
        });
        GdipDisposeImage(from as _);
        done
    }
}

/// Asks for a picture and makes it the one of the account.
pub(super) fn choose(owner: HWND) -> Option<String> {
    let sid = winrust_common::account::sid()?;
    let file = sys::pick_file(owner, &format!("{}\0*.jpg;*.jpeg;*.png;*.bmp;*.gif", t!("Изображения", "Pictures", tw: "圖片")))?;
    orders::ask("photo", format!("{sid}|{file}"), t!("Фото изменено; Windows покажет его везде после входа", "The picture is changed; Windows shows it everywhere after the next sign-in", tw: "相片已變更；Windows 將在下次登入後全面顯示"));
    None
}

#[cfg(test)]
#[test]
fn a_picture_is_cut_to_a_square_and_only_a_file_of_a_user_is_taken() {
    unsafe {
        let mut token = 0;
        GdiplusStartup(&mut token, &GdiplusStartupInput { GdiplusVersion: 1, ..std::mem::zeroed() }, null_mut());
        let (to, mut from) = (std::env::temp_dir().join(format!("fluent-photo-{}.jpg", std::process::id())), null_mut());
        assert_eq!(GdipCreateBitmapFromScan0(60, 30, 0, 0x0002_1808, null(), &mut from), Ok);
        assert!(square(from, 48, &to));
        GdipDisposeImage(from as _);
        let mut back = null_mut();
        assert_eq!(GdipCreateBitmapFromFile(wide(&to.to_string_lossy()).as_ptr(), &mut back), Ok);
        let (mut w, mut h) = (0, 0);
        GdipGetImageWidth(back as _, &mut w);
        GdipGetImageHeight(back as _, &mut h);
        assert_eq!((w, h), (48, 48));
        GdipDisposeImage(back as _);
        let file = to.to_string_lossy();
        assert!(parts(&format!("S-1-5-21-1|{file}")).is_some());
        assert!(parts(&format!(r"S-1\..\x|{file}")).is_none() && parts("S-1-5|C:\\no such file.png").is_none() && parts(&file).is_none());
        std::fs::remove_file(&to).unwrap();
    }
}
