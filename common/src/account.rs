//! The signed-in account as Windows shows it: its name, its picture and its address. Only read, never sent anywhere.
use std::{cell::Cell, ptr::null_mut, sync::OnceLock};
use windows_sys::Win32::{
    Foundation::{CloseHandle, LocalFree},
    Graphics::GdiPlus::*,
    Security::{Authorization::ConvertSidToStringSidW, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser},
    System::Threading::{GetCurrentProcess, OpenProcessToken},
};

/// "Ada Lovelace"; a local account has only its user name, and so has a Microsoft one until `read_name`.
pub fn name() -> String {
    #[link(name = "secur32")]
    unsafe extern "system" {
        fn GetUserNameExW(format: i32, name: *mut u16, len: *mut u32) -> u8;
    }
    if let Some(shown) = SHOWN.get().filter(|s| !s.is_empty()) { return shown.clone(); }
    static NAME: OnceLock<String> = OnceLock::new();
    NAME.get_or_init(|| {
        let mut b = [0u16; 256];
        let mut n = b.len() as u32;
        let full = if unsafe { GetUserNameExW(3 /* NameDisplay */, b.as_mut_ptr(), &mut n) } != 0 { String::from_utf16_lossy(&b[..(n as usize).min(b.len())]).trim().to_string() } else { String::new() };
        if full.is_empty() { std::env::var("USERNAME").unwrap_or_default() } else { full }
    })
    .clone()
}

static SHOWN: OnceLock<String> = OnceLock::new();

/// Asks Windows for the full name of a Microsoft account, which `name` gives from then on. It waits: never on a window's thread.
pub fn read_name() { SHOWN.get_or_init(|| shown().unwrap_or_default()); }

/// The name of a Microsoft account, which `GetUserNameExW` does not know.
#[cfg(feature = "radios")]
fn shown() -> Option<String> {
    use windows::{Foundation::IPropertyValue, System::{KnownUserProperties, User}, core::Interface};
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED).ok().ok() };
    let user = User::FindAllAsync().ok()?.join().ok()?.GetAt(0).ok()?;
    let v = user.GetPropertyAsync(&KnownUserProperties::DisplayName().ok()?).ok()?.join().ok()?;
    let v: IPropertyValue = v.cast().ok()?;
    Some(v.GetString().ok()?.to_string().trim().to_string())
}

#[cfg(not(feature = "radios"))]
fn shown() -> Option<String> { None }

/// The address of the Microsoft account Windows is signed in with; None for a local account. Asked once.
pub fn address() -> Option<String> {
    static ADDRESS: OnceLock<Option<String>> = OnceLock::new();
    ADDRESS.get_or_init(|| {
        const HOME: &str = r"HKCU\Software\Microsoft\IdentityCRL";
        // accounts used only in some app are listed too: Windows' own one is the one its number names
        let own = crate::reg::get_text(&format!(r"{HOME}\TokenBroker\DefaultAccount"), "accountId")?;
        let list = format!(r"{HOME}\UserExtendedProperties");
        crate::reg::subkeys(&list).into_iter().map(|k| k.rsplit('\\').next().unwrap_or_default().to_string())
            .find(|k| k.contains('@') && crate::reg::get_text(&format!(r"{list}\{k}"), "puid").is_some_and(|p| p.eq_ignore_ascii_case(&own)))
    }).clone()
}

pub fn sid() -> Option<String> {
    unsafe {
        let mut tok = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok) == 0 {
            return None;
        }
        let (mut buf, mut need, mut sid) = ([0u64; 64], 0, null_mut());
        let read = GetTokenInformation(tok, TokenUser, buf.as_mut_ptr() as _, size_of_val(&buf) as u32, &mut need) != 0 && ConvertSidToStringSidW((*(buf.as_ptr() as *const TOKEN_USER)).User.Sid, &mut sid) != 0;
        CloseHandle(tok);
        if !read {
            return None;
        }
        let len = (0..).take_while(|&i| *sid.add(i) != 0).count();
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(sid, len));
        LocalFree(sid as _);
        Some(s)
    }
}

/// The picture, or null when the account has none: Windows keeps the sizes it made of it listed under
/// HKLM\...\AccountPicture\Users\<the account's SID>. Loaded once.
unsafe fn picture() -> *mut GpImage {
    thread_local! { static PICTURE: Cell<Option<isize>> = const { Cell::new(None) }; }
    if let Some(p) = PICTURE.get() {
        return p as *mut GpImage;
    }
    let mut img: *mut GpImage = null_mut();
    if let Some(sid) = sid() {
        let key = format!(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\AccountPicture\Users\{sid}");
        // 96 px is enough for the small round picture at any scale; the others in case that one is missing
        for size in ["Image96", "Image192", "Image64", "Image48"] {
            let Some(path) = crate::reg::get_text(&key, size) else { continue };
            let path: Vec<u16> = path.encode_utf16().chain([0]).collect();
            if unsafe { GdipLoadImageFromFile(path.as_ptr(), &mut img) } == 0 && !img.is_null() {
                break;
            }
            img = null_mut();
        }
    }
    PICTURE.set(Some(img as isize));
    img
}

/// The account's picture as a disc `s` px across at (x, y). false: the account has none (nothing is drawn).
///
/// # Safety
/// `g` is a live GDI+ canvas.
pub unsafe fn draw(g: *mut GpGraphics, x: f32, y: f32, s: f32) -> bool {
    unsafe {
        let img = picture();
        if img.is_null() || g.is_null() {
            return false;
        }
        let (mut iw, mut ih) = (0u32, 0u32);
        GdipGetImageWidth(img, &mut iw);
        GdipGetImageHeight(img, &mut ih);
        let mut brush: *mut GpTexture = null_mut();
        let ok = iw > 0 && ih > 0 && GdipCreateTexture(img, WrapModeClamp, &mut brush) == 0 && !brush.is_null();
        if ok {
            // the picture fills the disc: scaled by its shorter side and centred, then moved to where the disc is
            let k = s / iw.min(ih) as f32;
            GdipScaleTextureTransform(brush, k, k, MatrixOrderAppend);
            GdipTranslateTextureTransform(brush, x - (iw as f32 * k - s) / 2.0, y - (ih as f32 * k - s) / 2.0, MatrixOrderAppend);
            GdipFillEllipse(g, brush as *mut GpBrush, x, y, s, s);
            GdipDeleteBrush(brush as *mut GpBrush);
        }
        ok
    }
}
