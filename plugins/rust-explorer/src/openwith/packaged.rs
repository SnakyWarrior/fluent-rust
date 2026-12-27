//! Store apps in "Open with": their icons, pictures in the app's package, which Windows names as a resource of it.
use super::*;
use windows_sys::Win32::{
    Graphics::GdiPlus::{GdipCreateBitmapFromFile, GdipCreateBitmapFromScan0, GdipDeleteGraphics, GdipDisposeImage, GdipDrawImageRectI, GdipGetImageGraphicsContext, GdipSetInterpolationMode, GdipSetPixelOffsetMode, GpBitmap, GpGraphics, InterpolationModeHighQualityBicubic, PixelOffsetModeHalf},
    UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSMICON},
};

fn size() -> i32 { unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16) }

/// The picture behind `@{package?ms-resource://…/a.png}`, the one drawn for small icons if the package has it.
pub(super) fn picture(loc: &str) -> Option<String> {
    let file = crate::newfile::resolve_string(loc);
    if !file.to_ascii_lowercase().ends_with(".png") { return None; }
    small(loc, &file, size()).filter(|f| Path::new(f).is_file()).or(Some(file))
}

/// Where the package keeps the `size` one without a plate behind it. Windows may have found the picture in a resource package beside it.
fn small(loc: &str, file: &str, size: i32) -> Option<String> {
    let package = loc.strip_prefix("@{")?.split_once('?')?.0;
    let (root, inside) = file.split_once(r"\WindowsApps\")?;
    let (dir, name) = inside.split_once('\\')?.1.rsplit_once('\\')?;
    let name = name.split_once('.')?.0;
    Some(format!(r"{root}\WindowsApps\{package}\{dir}\{name}.targetsize-{size}_altform-unplated.png"))
}

/// A picture as a bitmap for a menu item; null when it cannot be read. The caller deletes it.
pub(super) unsafe fn bitmap(file: &str) -> HBITMAP {
    let size = size();
    let mut bi: BITMAPINFO = std::mem::zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: size, biHeight: -size, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
    let mut image: *mut GpBitmap = ptr::null_mut();
    if GdipCreateBitmapFromFile(w(file).as_ptr(), &mut image) != 0 || image.is_null() { return ptr::null_mut(); }
    let mut bits = ptr::null_mut();
    let bitmap = CreateDIBSection(ptr::null_mut(), &bi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
    if !bitmap.is_null() && !bits.is_null() {
        let (mut to, mut g): (*mut GpBitmap, *mut GpGraphics) = (ptr::null_mut(), ptr::null_mut());
        if GdipCreateBitmapFromScan0(size, size, size * 4, 0x000E_200B, bits.cast(), &mut to) == 0 { // premultiplied
            if GdipGetImageGraphicsContext(to.cast(), &mut g) == 0 {
                GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
                GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
                GdipDrawImageRectI(g, image.cast(), 0, 0, size, size);
                GdipDeleteGraphics(g);
            }
            GdipDisposeImage(to.cast());
        }
    }
    GdipDisposeImage(image.cast());
    bitmap
}

#[cfg(test)]
#[test]
fn the_small_picture_is_looked_for_in_the_app_s_own_package() {
    let loc = "@{Paint_11_x64__8we?ms-resource://Paint/Files/Assets/PaintAppList.png}";
    let found = r"C:\Program Files\WindowsApps\Paint_11_neutral_split.scale-100_8we\Assets\PaintAppList.scale-100.png";
    assert_eq!(small(loc, found, 16).as_deref(), Some(r"C:\Program Files\WindowsApps\Paint_11_x64__8we\Assets\PaintAppList.targetsize-16_altform-unplated.png"));
    assert_eq!(small(r"C:\a.exe", found, 16), None);
}
