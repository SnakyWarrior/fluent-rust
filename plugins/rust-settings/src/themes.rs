//! Windows' own themes, read from its .theme files: a picture, an accent colour, light or dark. Also the accent colour by itself.

use super::*;
use std::{path::PathBuf, sync::OnceLock};

pub(crate) struct Theme {
    pub(crate) name: String,
    pub(crate) picture: PathBuf,
    /// COLORREF
    pub(crate) accent: u32,
    pub(crate) light_apps: bool,
    pub(crate) light_system: bool,
}

/// In the order of Settings' own Home.
const FILES: [&str; 7] = ["dark", "themeB", "themeD", "aero", "spotlight", "themeA", "themeC"];
/// How many of them Home shows.
pub(crate) const HOME: usize = 6;

/// The themes of this Windows; one whose picture is missing is left out. Read once.
pub(crate) fn list() -> &'static [Theme] {
    static LIST: OnceLock<Vec<Theme>> = OnceLock::new();
    LIST.get_or_init(|| {
        let win = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()));
        FILES.iter().filter_map(|f| {
            let text = read(&std::fs::read(win.join(format!(r"Resources\Themes\{f}.theme"))).ok()?);
            let mut t = parse(&text, &win.to_string_lossy())?;
            t.name = label(f).into();
            t.picture.is_file().then_some(t)
        }).collect()
    })
}

fn label(file: &str) -> &'static str {
    match file {
        "dark" => t!("Windows (тёмная)", "Windows (dark)", tw: "Windows (深色)"),
        "aero" => t!("Windows (светлая)", "Windows (light)", tw: "Windows (淺色)"),
        "themeA" => t!("Сияние", "Glow", tw: "光暈"),
        "themeB" => t!("Захваченное движение", "Captured Motion", tw: "捕捉動態"),
        "themeC" => t!("Восход", "Sunrise", tw: "日出"),
        "themeD" => t!("Поток", "Flow", tw: "流動"),
        _ => t!("Windows: интересное", "Windows spotlight", tw: "Windows 焦點"),
    }
}

/// A .theme file is UTF-16 with a mark, or plain bytes.
fn read(b: &[u8]) -> String {
    match b {
        [0xFF, 0xFE, rest @ ..] => String::from_utf16_lossy(&rest.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        _ => String::from_utf8_lossy(b).into_owned(),
    }
}

fn parse(text: &str, windows: &str) -> Option<Theme> {
    let value = |k: &str| text.lines().filter_map(|l| l.split_once('=')).find(|(n, _)| n.trim().eq_ignore_ascii_case(k)).map(|(_, v)| v.trim());
    let picture = value("Wallpaper").filter(|v| !v.is_empty())?;
    let picture = if picture.to_ascii_lowercase().starts_with("%systemroot%") { format!("{windows}{}", &picture[12..]) } else { picture.to_string() };
    let argb = value("ColorizationColor").and_then(|v| u32::from_str_radix(v.get(2..)?, 16).ok()).unwrap_or(0xC400_78D4);
    let light = |k: &str| value(k).is_none_or(|v| !v.eq_ignore_ascii_case("dark"));
    Some(Theme { name: String::new(), picture: picture.into(), accent: rgb((argb >> 16) as u8, (argb >> 8) as u8, argb as u8), light_apps: light("AppMode"), light_system: light("SystemMode") })
}

/// The colour of a window under `t` as its little card shows it, and the accent button on it.
pub(crate) fn card(t: &Theme) -> u32 {
    if t.light_system { rgb(238, 238, 242) } else { draw::mix(rgb(32, 32, 36), t.accent, 0.28) }
}

/// The desktop's picture, the colours and the accent of theme `i`.
pub(crate) fn apply(i: usize) -> bool {
    let Some(t) = list().get(i) else { return false };
    knobs::set_mode(t.light_apps, t.light_system);
    let accent = set_accent(Some(t.accent));
    backdrop::set(&t.picture.to_string_lossy()).is_ok() && accent
}

/// Whether the desktop shows the picture of `t` now.
pub(crate) fn current(t: &Theme, shown: Option<&std::path::Path>) -> bool {
    shown.is_some_and(|p| p.to_string_lossy().eq_ignore_ascii_case(&t.picture.to_string_lossy()))
}

// ---- the accent colour ----

const ACCENT: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";
const DWM: &str = r"HKCU\Software\Microsoft\Windows\DWM";
const DESKTOP: &str = r"HKCU\Control Panel\Desktop";

/// The 48 colours of Windows' own list, column by column as Settings shows them.
pub(crate) const ACCENTS: [u32; 48] = {
    const C: [u32; 48] = [
        0xFFB900, 0xFF8C00, 0xF7630C, 0xCA5010, 0xDA3B01, 0xEF6950, 0xD13438, 0xFF4343, 0xE74856, 0xE81123, 0xEA005E, 0xC30052,
        0xE3008C, 0xBF0077, 0xC239B3, 0x9A0089, 0x0078D4, 0x0063B1, 0x8E8CD8, 0x6B69D6, 0x8764B8, 0x744DA9, 0xB146C2, 0x881798,
        0x0099BC, 0x2D7D9A, 0x00B7C3, 0x038387, 0x00B294, 0x018574, 0x00CC6A, 0x10893E, 0x7A7574, 0x5D5A58, 0x68768A, 0x515C6B,
        0x567C73, 0x486860, 0x498205, 0x107C10, 0x767676, 0x4C4A48, 0x69797E, 0x4A5459, 0x647C64, 0x525E54, 0x847545, 0x7E735F,
    ];
    let (mut out, mut i) = ([0; 48], 0);
    while i < 48 {
        out[i] = (C[i] & 0xFF) << 16 | C[i] & 0xFF00 | C[i] >> 16; // RRGGBB -> COLORREF
        i += 1;
    }
    out
};
/// Colours in one row of the page. `Row::Accents(0)` is the row of the last ones used, 1..=ROWS Windows' own; the same from
/// `DESK` on is for the colour of the desktop.
pub(crate) const COLS: usize = 9;
pub(crate) const ROWS: u8 = ACCENTS.len().div_ceil(COLS) as u8;
pub(crate) const DESK: u8 = 100;

/// The accents used last, newest first, as Windows keeps them.
fn history() -> Vec<u32> {
    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\History\Colors";
    let mut all: Vec<u32> = (0..6).filter_map(|i| winrust_common::reg::get_dword(KEY, &format!("ColorHistory{i}"))).map(|c| c & 0x00FF_FFFF).collect();
    if let Some(now) = accent() && !all.contains(&now) { all.insert(0, now); }
    all.truncate(5);
    all
}

fn line(row: u8) -> Vec<u32> {
    match row % DESK {
        0 => history(),
        n => ACCENTS.iter().skip((n as usize - 1) * COLS).take(COLS).copied().collect(),
    }
}

/// The grid of Windows' colours for the accent or, from `DESK`, for the desktop.
pub(crate) fn grid(from: u8) -> impl Iterator<Item = Row> { (1..=ROWS).map(move |k| Row::Accents(from + k)) }

pub(crate) fn accent() -> Option<u32> { winrust_common::reg::get_dword(DWM, "AccentColor").map(|v| v & 0x00FF_FFFF) }

pub(crate) fn automatic() -> Option<bool> { Some(winrust_common::reg::get_dword(DESKTOP, "AutoColorization") == Some(1)) }
pub(crate) fn flip_automatic() {
    let on = automatic() == Some(true);
    winrust_common::reg::set_dword(DESKTOP, "AutoColorization", !on as u32);
    sys::announce_theme();
}

/// The eight shades Windows keeps of an accent (three lighter, itself, three darker, and its complement) as RGBA bytes.
fn shades(c: u32) -> [u8; 32] {
    let (white, black) = (rgb(255, 255, 255), 0);
    let all = [draw::mix(c, white, 0.60), draw::mix(c, white, 0.42), draw::mix(c, white, 0.21), c, draw::mix(c, black, 0.18), draw::mix(c, black, 0.36), draw::mix(c, black, 0.58), c ^ 0x00FF_FFFF];
    let mut out = [0; 32];
    for (to, c) in out.chunks_exact_mut(4).zip(all) {
        to.copy_from_slice(&[c as u8, (c >> 8) as u8, (c >> 16) as u8, 0xFF]);
    }
    out
}

/// Makes `color` the accent; None hands the choice back to Windows.
pub(crate) fn set_accent(color: Option<u32>) -> bool {
    use winrust_common::reg;
    let auto = reg::set_dword(DESKTOP, "AutoColorization", color.is_none() as u32);
    let done = color.is_none_or(|c| {
        let argb = (c & 0xFF) << 16 | c & 0xFF00 | c >> 16 & 0xFF;
        let start = u32::from_le_bytes(shades(c)[16..20].try_into().unwrap_or_default());
        reg::set_value(ACCENT, "AccentPalette", 3 /* REG_BINARY */, &shades(c)).is_ok()
            && reg::set_dword(ACCENT, "AccentColorMenu", 0xFF00_0000 | c)
            && reg::set_dword(ACCENT, "StartColorMenu", start)
            && reg::set_dword(DWM, "AccentColor", 0xFF00_0000 | c)
            && reg::set_dword(DWM, "ColorizationColor", 0xC400_0000 | argb)
            && reg::set_dword(DWM, "ColorizationAfterglow", 0xC400_0000 | argb)
    });
    sys::announce_theme();
    auto && done
}

/// One row of the colours in `r`: squares, the one in use with a ring and a mark in its corner.
pub(crate) unsafe fn paint_accents(mem: HDC, ink: &mut Ink, r: RECT, dpi: i32, row: u8, t: &draw::Theme) {
    let p = |v: i32| v * dpi / 96;
    let rd = |v: i32| if t.square { 0 } else { p(v) };
    let now = if row >= DESK { wall::color() } else { accent() };
    for (c, color) in line(row).into_iter().enumerate() {
        let b = accent_cell(r, dpi, c);
        let chosen = now == Some(color);
        let mark = RECT { left: b.right - p(18), top: b.top + p(2), right: b.right - p(2), bottom: b.top + p(18) };
        unsafe {
            glass::with_canvas(mem, |g| {
                glass::fill_rounded_on(g, b, color, 1.0, rd(8));
                if chosen {
                    glass::outline(g, b, t.fg, 1.0, 2.0 * dpi as f32 / 96.0, rd(8));
                    glass::fill_rounded_on(g, mark, t.fg, 1.0, rd(6));
                }
            });
        }
        unsafe { draw::keep(mem, b, rd(8)) };
        if chosen { ink.icon(10.0, "\u{E73E}", mark, t.bg, DT_CENTER); }
    }
}

fn accent_cell(r: RECT, dpi: i32, c: usize) -> RECT {
    let p = |v: i32| v * dpi / 96;
    let (s, left) = (p(41), r.left + p(56) + p(45) * c as i32);
    RECT { left, top: r.top + p(2), right: left + s, bottom: r.top + p(2) + s }
}

/// The colour under (x, y) of row `row` in `r`.
pub(crate) fn accent_at(r: RECT, dpi: i32, row: u8, x: i32, y: i32) -> Option<u32> {
    let all = line(row);
    let c = (0..all.len()).find(|&c| { let b = accent_cell(r, dpi, c); x >= b.left && x < b.right && y >= b.top && y < b.bottom })?;
    all.get(c).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_file_gives_its_picture_accent_and_mode() {
        let text = "[Theme]\r\nDisplayName=x\r\n[Control Panel\\Desktop]\r\nWallpaper=%SystemRoot%\\Web\\a.jpg\r\n[VisualStyles]\r\nColorizationColor=0XC4680081\r\nSystemMode=Dark\r\nAppMode=Light\r\n";
        let t = parse(text, r"C:\Windows").unwrap();
        assert_eq!((t.picture.to_string_lossy().as_ref(), t.accent, t.light_apps, t.light_system), (r"C:\Windows\Web\a.jpg", rgb(0x68, 0, 0x81), true, false));
        assert!(parse("[Theme]\r\nWallpaper=\r\n", "").is_none());
        let wide: Vec<u8> = [0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(read(&wide), text);
    }

    #[test]
    fn the_shades_go_from_light_to_dark_with_the_accent_in_the_middle() {
        let s = shades(rgb(0, 120, 212));
        assert_eq!(s[12..16], [0, 120, 212, 255]);
        let sum = |i: usize| s[i * 4..i * 4 + 3].iter().map(|&b| b as u32).sum::<u32>();
        assert!((0..6).all(|i| sum(i) > sum(i + 1)));
    }

    #[test]
    fn every_colour_is_hit_in_its_middle_and_all_are_shown() {
        assert_eq!((1..=ROWS).map(|k| line(k).len()).sum::<usize>(), ACCENTS.len());
        for dpi in [96, 120, 144, 192] {
            let r = RECT { left: 10, top: 100, right: 1010 * dpi / 96, bottom: 100 + 45 * dpi / 96 };
            for (c, color) in line(2).into_iter().enumerate() {
                let b = accent_cell(r, dpi, c);
                assert!(b.right <= r.right && b.top >= r.top && b.bottom <= r.bottom);
                assert_eq!(accent_at(r, dpi, DESK + 2, (b.left + b.right) / 2, (b.top + b.bottom) / 2), Some(color));
            }
        }
        assert_eq!(ACCENTS[16], rgb(0, 120, 212));
    }
}
