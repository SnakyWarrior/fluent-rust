//! Pictures of icons as pixels, and an .ico file of them.
use windows_sys::Win32::{Graphics::Gdi::*, UI::WindowsAndMessaging::{CreateIconFromResourceEx, DestroyIcon, GetIconInfo, ICONINFO}};

/// The pictures of an .ico file as `ico` takes them.
pub fn read(file: &[u8]) -> Vec<(i32, Vec<u8>)> {
    let at = |i: usize, n: usize| file.get(i..i + n).map_or(0, |b| b.iter().rev().fold(0usize, |v, &b| v << 8 | b as usize));
    (0..at(4, 2)).filter_map(|k| {
        let e = 6 + 16 * k;
        let size = if at(e, 1) == 0 { 256 } else { at(e, 1) as i32 };
        let data = file.get(at(e + 12, 4)..)?.get(..at(e + 8, 4))?;
        unsafe {
            let icon = CreateIconFromResourceEx(data.as_ptr(), data.len() as u32, 1, 0x0003_0000, size, size, 0);
            let mut info: ICONINFO = std::mem::zeroed();
            let known = !icon.is_null() && GetIconInfo(icon, &mut info) != 0;
            DestroyIcon(icon);
            if !known { return None; }
            let px = pixels(info.hbmColor, size);
            DeleteObject(info.hbmColor);
            DeleteObject(info.hbmMask);
            Some((size, px?))
        }
    }).collect()
}

/// None when the picture has another size: a scaled one is left to whoever shows it.
/// # Safety
/// `bitmap` is a bitmap or null.
pub unsafe fn pixels(bitmap: HBITMAP, size: i32) -> Option<Vec<u8>> {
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

/// The .ico file of `pictures`: (size, straight BGRA rows from the top).
pub fn ico(pictures: &[(i32, Vec<u8>)]) -> Vec<u8> {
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
