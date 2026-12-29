//! Fluent Explorer's folder with its handle in Windows' accent. It is drawn once for each colour, into
//! %ProgramData%\WinRust\icons, by whichever program asks for it first.
use super::{native, picture};
use crate::style::{accent_shade, mix, style, write_atomic_bytes};
use std::path::PathBuf;

const FOLDER: &[u8] = include_bytes!("../../../assets/icons/explorer/folder.ico");

/// The picture for the accent there is now; None in the other styles, which have a drawing of their own.
pub(super) fn file() -> Option<PathBuf> {
    let accent = accent_shade(3).filter(|_| style().is_win11())?;
    let (dir, name) = (native::dir()?, format!("folder-{accent:06x}.ico"));
    let to = dir.join(&name);
    if to.is_file() { return Some(to); }
    let mut pictures = picture::read(FOLDER);
    if pictures.is_empty() { return None; }
    for (size, px) in &mut pictures { handle(px, *size, accent); }
    std::fs::create_dir_all(&dir).ok()?;
    write_atomic_bytes(&to, &picture::ico(&pictures)).ok()?;
    for old in std::fs::read_dir(&dir).into_iter().flatten().flatten() { // the colours before, and the smaller folder ("explorer-")
        let n = old.file_name().to_string_lossy().into_owned();
        if (n.starts_with("folder-") || n.starts_with("explorer-")) && n.ends_with(".ico") && n != name { let _ = std::fs::remove_file(old.path()); }
    }
    Some(to)
}

/// How far (`x`, `y`) is inside a box with corners of `r` (outside: below 0).
fn inside((x, y): (f32, f32), [left, top, right, bottom]: [f32; 4], r: f32) -> f32 {
    let (dx, dy) = ((x - (left + right) / 2.0).abs() - (right - left) / 2.0 + r, (y - (top + bottom) / 2.0).abs() - (bottom - top) / 2.0 + r);
    r - dx.max(0.0).hypot(dy.max(0.0)) - dx.max(dy).min(0.0)
}

/// Draws the handle over the folder's `px` (BGRA from the top, `size` square); measures of scripts/icons/fluent.js, which
/// enlarges the folder to reach from edge to edge like Windows' own.
fn handle(px: &mut [u8], size: i32, accent: u32) {
    let k = size as f32 / 64.0 * 1.185;
    let (light, dark, slot) = (mix(accent, 0xFF_FFFF, 0.38), mix(accent, 0, 0.18), mix(accent, 0, 0.55));
    for (i, p) in px.chunks_exact_mut(4).enumerate() {
        let at = (((i as i32 % size) as f32 + 0.5) / k + 5.93 / 1.185, ((i as i32 / size) as f32 + 0.5) / k + 8.0 / 1.185);
        let mut lay = |c: u32, a: f32| if a > 0.0 {
            for (b, to) in p.iter_mut().zip([c >> 16, c >> 8, c]) { *b = (*b as f32 + ((to & 255) as f32 - *b as f32) * a).round() as u8; }
        };
        // round above, straight below, where the folder ends
        let cover = (inside(at, [17.0, 47.25, 47.0, 73.0], 5.5) * k + 0.5).min((58.25 - at.1) * k + 0.5).clamp(0.0, 1.0);
        let t = (((at.0 - 17.0) / 30.0 + (at.1 - 47.25) / 11.0) / 2.0).clamp(0.0, 1.0);
        lay(if t < 0.5 { mix(light, accent, t * 2.0) } else { mix(accent, dark, t * 2.0 - 1.0) }, cover);
        lay(slot, (inside(at, [25.0, 51.75, 39.0, 54.35], 1.3) * k + 0.5).clamp(0.0, 1.0) * 0.6);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_handle_takes_the_accent_and_the_folder_stays() {
        let plain = picture::read(FOLDER);
        assert_eq!(plain.iter().map(|p| p.0).collect::<Vec<_>>(), [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]);
        let mut done = plain.clone();
        for (s, px) in &mut done { handle(px, *s, crate::style::rgb(0x88, 0x17, 0x98)); }
        for ((s, a), (_, b)) in plain.iter().zip(&done) {
            let at = |v: &[u8], x: i32, y: i32| { let i = ((y * s / 64 * s + x * s / 64) * 4) as usize; [v[i], v[i + 1], v[i + 2], v[i + 3]] };
            assert_eq!(at(a, 14, 34), at(b, 14, 34), "{s}");
            let ([blue, green, red, _], [yellow, ..]) = (at(b, 43, 57), at(a, 43, 57));
            assert!(blue > yellow && green < red && green < blue, "{s}");
            assert!(a.chunks_exact(4).zip(b.chunks_exact(4)).all(|(a, b)| a[3] == b[3]));
        }
        assert_eq!(picture::read(&picture::ico(&done)), done);
    }
}
