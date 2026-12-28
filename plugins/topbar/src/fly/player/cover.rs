//! The cover of the track and the name and icon of its app, read off the panel's thread.
use super::*;
use windows::{Win32::UI::Shell::SHCreateMemStream, core::Interface};
use windows_sys::Win32::Graphics::GdiPlus::*;

pub(super) const READY: u32 = WM_APP + 1;

/// The cover at the size it is drawn, its corners taken off.
struct Cover { px: Vec<u32>, w: i32, h: i32 }
struct Found { of: u64, cover: Option<Cover>, app: Option<(isize, String)> }

static CAME: Mutex<Vec<Found>> = Mutex::new(Vec::new());

thread_local! {
    static WANT: Cell<u64> = const { Cell::new(0) };
    static COVER: RefCell<Option<Cover>> = const { RefCell::new(None) };
    static APP: RefCell<(String, isize, String)> = const { RefCell::new((String::new(), 0, String::new())) }; // its id, icon and name
}

/// The shell's name of the app `id`.
pub(super) fn item(id: &str) -> String { format!(r"shell:AppsFolder\{id}") }

/// Reads what belongs to `m`, `wide` px at most; `h` is told when it is there. The last cover stays until then.
pub(super) fn load(h: HWND, m: Option<&Media>, wide: i32, icon: i32) {
    let Some(m) = m.cloned() else { return };
    let of = WANT.get() + 1;
    WANT.set(of);
    let (to, new_app) = (h as isize, APP.with_borrow(|a| a.0 != m.app_id));
    if new_app { drop_app(); APP.with_borrow_mut(|a| a.0 = m.app_id.clone()); }
    crate::shared::spawn(move || unsafe {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
        let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let app = new_app.then(|| (crate::apps::item_icon(&item(&m.app_id), icon) as isize, name(&m.app_id)));
        let cover = m.thumbnail().and_then(|b| fit(&b, wide));
        if com { CoUninitialize(); }
        CAME.lock().unwrap().push(Found { of, cover, app });
        PostMessageW(to as HWND, READY, 0, 0);
    });
}

/// "Spotify"; an app the shell does not know goes by its file's name.
fn name(id: &str) -> String {
    resolve_uwp_pin_name(&item(id)).filter(|n| !n.is_empty() && n != id)
        .unwrap_or_else(|| id.rsplit('\\').next().unwrap_or(id).trim_end_matches(".exe").to_string())
}

pub(super) fn take() {
    for f in std::mem::take(&mut *CAME.lock().unwrap()) {
        if let Some((icon, name)) = f.app {
            let was = APP.with_borrow_mut(|a| { a.2 = name; std::mem::replace(&mut a.1, icon) });
            if was != 0 { unsafe { DestroyIcon(was as HICON) }; }
        }
        if f.of == WANT.get() { COVER.set(f.cover); }
    }
}

fn drop_app() {
    let (_, icon, _) = APP.take();
    if icon != 0 { unsafe { DestroyIcon(icon as HICON) }; }
}

pub(super) fn forget() { COVER.set(None); drop_app(); }

pub(super) fn app(f: impl FnOnce(HICON, &str)) { APP.with_borrow(|a| f(a.1 as HICON, &a.2)) }

/// Draws the cover with its right edge at `right` and its middle at `mid`; false: there is none.
pub(super) unsafe fn draw(dc: HDC, right: i32, mid: i32) -> bool {
    COVER.with_borrow(|c| {
        let Some(c) = c else { return false };
        let (x, y) = (right - c.w, mid - c.h / 2);
        let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: c.w, biHeight: -c.h, biPlanes: 1, biBitCount: 32, ..zeroed() }, ..zeroed() };
        let mut bits = null_mut();
        let (mem, bmp) = (CreateCompatibleDC(dc), CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0));
        if !mem.is_null() && !bmp.is_null() && !bits.is_null() {
            std::ptr::copy_nonoverlapping(c.px.as_ptr(), bits.cast(), c.px.len());
            let old = SelectObject(mem, bmp);
            GdiAlphaBlend(dc, x, y, c.w, c.h, mem, 0, 0, c.w, c.h, BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 });
            SelectObject(mem, old);
            // its dark parts stay on glass
            i18n::style::keep_solid(dc, RECT { left: x, top: y, right: x + c.w, bottom: y + c.h }, sc(8));
        }
        if !bmp.is_null() { DeleteObject(bmp); }
        if !mem.is_null() { DeleteDC(mem); }
        true
    })
}

/// The picture file `bytes` in a square of `most` px, its proportions kept, premultiplied and with round corners.
fn fit(bytes: &[u8], most: i32) -> Option<Cover> {
    unsafe {
        let stream = SHCreateMemStream(Some(bytes))?;
        let mut from: *mut GpBitmap = null_mut();
        if GdipCreateBitmapFromStream(stream.as_raw().cast(), &mut from) != 0 || from.is_null() { return None; }
        let (mut fw, mut fh) = (0, 0);
        GdipGetImageWidth(from.cast(), &mut fw);
        GdipGetImageHeight(from.cast(), &mut fh);
        let (w, h) = sides(fw, fh, most);
        let mut px = vec![0u32; (w * h) as usize];
        let (mut to, mut g): (*mut GpBitmap, *mut GpGraphics) = (null_mut(), null_mut());
        let mut ok = false;
        if fw > 0 && fh > 0 && GdipCreateBitmapFromScan0(w, h, w * 4, 0x000E_200B, px.as_mut_ptr().cast(), &mut to) == 0 && GdipGetImageGraphicsContext(to.cast(), &mut g) == 0 {
            GdipSetInterpolationMode(g, 7);
            GdipSetPixelOffsetMode(g, 2);
            ok = GdipDrawImageRectI(g, from.cast(), 0, 0, w, h) == 0;
        }
        if !g.is_null() { GdipDeleteGraphics(g); }
        if !to.is_null() { GdipDisposeImage(to.cast()); }
        GdipDisposeImage(from.cast());
        if !ok { return None; }
        let d = most * 8 / 58; // 4 px corners at 58 px
        let all = RECT { left: 0, top: 0, right: w, bottom: h };
        for (i, p) in px.iter_mut().enumerate() {
            let a = i18n::style::cover(all, d, i as i32 % w, i as i32 / w);
            if a < 1.0 { *p = [24, 16, 8, 0].iter().fold(0, |v, s| v | (((*p >> s & 255) as f32 * a) as u32) << s); }
        }
        Some(Cover { px, w, h })
    }
}

/// As wide as the square, or as high for a tall picture.
fn sides(w: u32, h: u32, most: i32) -> (i32, i32) {
    let long = w.max(h).max(1) as f32;
    let side = |v: u32| ((v as f32 / long * most as f32).round() as i32).clamp(1, most);
    (side(w), side(h))
}

#[cfg(test)]
#[test]
fn a_cover_keeps_its_proportions() {
    assert_eq!(sides(300, 300, 58), (58, 58));
    assert_eq!(sides(1280, 720, 58), (58, 33));
    assert_eq!(sides(100, 400, 58), (15, 58));
    assert_eq!(sides(0, 0, 58), (1, 1));
}
