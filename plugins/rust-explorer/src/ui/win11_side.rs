//! The left pane of the Windows 11 layout: Home and Gallery, the pinned folders, This PC with its drives, Network.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use winrust_common::reg;

/// Explorer's own place: no folder, its row opens the pictures.
pub const GALLERY: &str = "::{E88865EA-0E1C-4E20-9AA6-EDCD0212C87C}";
const HOME: &str = "::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}";

pub(super) const DRIVE_GLYPH: &str = "\u{EDA2}";

/// The folder a row opens.
pub fn nav_target(path: PathBuf) -> Option<PathBuf> { if path.as_os_str() == GALLERY { gallery_folder() } else { Some(path) } }

fn gallery_folder() -> Option<PathBuf> {
    KNOWN_FOLDERS.with(|c| c.get_or_init(pins::known_folders).iter().find(|f| f.glyph == "\u{E91B}").map(|f| f.path.clone()))
}

fn item(title: impl Into<String>, path: impl Into<PathBuf>, glyph: &'static str) -> NavItem {
    NavItem { title: title.into(), path: path.into(), glyph, cap: None, sec: None }
}
fn line() -> NavItem { item("", "", "") }

/// The pane's rows, the first pin and the number of pins.
pub(super) fn rows(home_title: &str, home: PathBuf, drives: &[Drive]) -> (Vec<NavItem>, usize, usize) {
    // Home lists the recent files; with Windows' switch for them off it is the user's folder
    let mut v = vec![item(home_title, if recent_allowed() { RECENT.into() } else { home }, "\u{E80F}")];
    if gallery_folder().is_some() {
        v.push(item(t!("Галерея", "Gallery", ar: "المعرض", ja: "ギャラリー", pt: "Galeria", zh: "图库", cs: "Galerie", es: "Galería", de: "Katalog", fr: "Galerie", tr: "Galeri", tw: "圖庫", ko: "갤러리", uk: "Галерея", pl: "Galeria"), GALLERY, "\u{E91B}"));
    }
    if let Some(p) = onedrive_row() { v.push(item("OneDrive", p, ONEDRIVE_GLYPH)); }
    v.push(line());
    let (first, pinned) = (v.len(), pin_rows());
    let count = pinned.len();
    let often = win11_quick::often(&pinned);
    v.extend(pinned);
    v.extend(often);
    v.extend(labels::folders().into_iter().map(|p| item(crate::label(&p), p, FAVORITE_GLYPH)));
    v.push(line());
    v.extend(win11_quick::places().into_iter().flat_map(|p| { let mut rows = vec![p]; let root = rows[0].path.clone(); win11_tree::rows(&root, &mut rows); rows }));
    v.extend(crate::sh::portable_devices().into_iter().map(|d| item(d.clone(), Path::new(crate::sh::PORTABLE).join(d), "\u{E8EA}")));
    let pc = shown(THIS_PC_CLSID);
    if pc { v.push(NavItem { sec: Some(Section::Drives), ..item(pc_label(), THIS_PC, "\u{E7F4}") }); }
    if pc && !section_folded(Section::Drives) { for d in drives { v.push(NavItem { cap: d.cap, ..item(d.title.clone(), &d.root, DRIVE_GLYPH) }); win11_tree::rows(Path::new(&d.root), &mut v); } }
    if shown(NETWORK_CLSID) {
        v.push(item(network_label(), NETWORK, "\u{E968}"));
        win11_tree::rows(Path::new(NETWORK), &mut v);
    }
    v.extend(wsl_distros().into_iter().map(|d| item(d.clone(), format!(r"\\wsl.localhost\{d}\"), "\u{E756}")));
    (v, first, count)
}

pub(crate) const THIS_PC_CLSID: &str = "{20D04FE0-3AEA-1069-A2D8-08002B30309D}";
pub(crate) const NETWORK_CLSID: &str = "{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}";
const PINNED: &str = "System.IsPinnedToNameSpaceTree";

/// Whether This PC or Network has its row: Windows' own switch, which Explorer's pane follows too.
pub(crate) fn shown(clsid: &str) -> bool { reg::get_dword(&format!(r"HKCU\Software\Classes\CLSID\{clsid}"), PINNED) != Some(0) }
pub(crate) fn show(clsid: &str, on: bool) { reg::set_dword(&format!(r"HKCU\Software\Classes\CLSID\{clsid}"), PINNED, on as u32); }

/// A drive's row is its own bar: the whole button is the drive, and its used part is filled with the accent.
unsafe fn usage(dc: HDC, r: RECT, (free, total): (u64, u64), hot: f32) {
    let used = 1.0 - free as f32 / total.max(1) as f32;
    fill(dc, r, mix(pal().bg, pal().text, 0.05 + 0.03 * hot), sc(8));
    let end = r.left + ((r.right - r.left) as f32 * used) as i32;
    if end <= r.left { return; }
    let kept = SaveDC(dc);
    IntersectClipRect(dc, r.left, r.top, end, r.bottom); // the row's round corners, a straight edge where the used part ends
    fill(dc, r, mix(pal().bg, if used > 0.9 { winrust_common::style::BAD } else { accent() }, 0.36 + 0.10 * hot), sc(8));
    RestoreDC(dc, kept);
}

/// Paints row `it` at `y`: `here` = the folder shown is in it, `drop` = a folder dragged over the pane would be pinned.
pub(super) unsafe fn paint(dc: HDC, it: &NavItem, i: usize, y: i32, right: i32, hot: bool, here: bool, drop: bool) {
    let hgt = nav_h(it);
    if it.path.as_os_str().is_empty() {
        return fill(dc, rc(sc(9), y + hgt / 2, right - sc(7), y + hgt / 2 + sc(1).max(1)), if drop { accent() } else { mix(pal().bg, pal().text, 0.2) }, 0);
    }
    let hot = hot || NAVMENU.get() == i as i32;
    let (th, p) = (hv(5000 + i as i32, hot), press_t(5000 + i as i32));
    let held = hot && fluent() && windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState(1) < 0;
    let tone = if held { 0.04 } else if here { 0.055 + 0.03 * th } else { 0.055 * th } + 0.03 * p;
    if let Some(cap) = it.cap { usage(dc, rc(sc(2), y + sc(1), right, y + hgt - sc(1)), cap, th.max(if here { 0.6 } else { 0.0 })); } else if tone > 0.001 { fill(dc, rc(sc(2), y, right, y + hgt), mix(pal().bg, pal().text, tone), sc(8)); }
    if here { fill(dc, rc(sc(2), y + sc(7), sc(5), y + hgt - sc(7)), accent(), sc(3)); }
    let drive = DRIVES.with_borrow(|d| d.iter().find(|d| Path::new(&d.root) == it.path).map(drive_icon));
    let x = sc(8) * win11_tree::depth(it);
    let row = rc(x, y, right, y + hgt);
    if let Some(open) = it.sec.map(|s| !section_folded(s)).or_else(|| win11_tree::arrow(it)) {
        SelectObject(dc, kept_font(10, 400, winrust_common::style::icon_face()) as HFONT);
        text(dc, if open { "\u{E70D}" } else { "\u{E76C}" }, rc(x + sc(8), y, x + sc(26), y + hgt), pal().text, DT_CENTER);
    }
    let icon = drive.unwrap_or_else(|| nav_icons::icon(if i == 0 { Path::new(HOME) } else { &it.path }));
    if icon >= 0 { win11::folder_icon(dc, x + sc(42), y + hgt / 2, icon); } else {
        SelectObject(dc, kept_font(16, 400, winrust_common::style::icon_face()) as HFONT);
        text(dc, it.glyph, rc(x + sc(32), y, x + sc(52), y + hgt), pal().text, DT_CENTER);
    }
    let mut end = row.right - sc(2);
    if is_pin(i) {
        SelectObject(dc, kept_font(12, 400, winrust_common::style::icon_face()) as HFONT);
        for part in ["\u{E841}", "\u{E840}"] { text(dc, part, rc(end - sc(16), y, end, y + hgt), pal().dim, DT_CENTER); } // the head, then the rim with the needle
        end -= sc(18);
    }
    if let Some(c) = labels::color(&it.path) { spot(dc, end - sc(8), y + hgt / 2, c); end -= sc(18); }
    SelectObject(dc, kept_font(12, 400, ui_face()) as HFONT);
    text(dc, &it.title, rc(x + sc(55), y, end, y + hgt), pal().text, DT_LEFT);
}
