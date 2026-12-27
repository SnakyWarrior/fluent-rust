//! Pictures of .svg and .svgz files, which Windows itself has none for: drawn by `resvg` at the size asked for, so they stay sharp.
#![allow(unsafe_op_in_unsafe_fn)]

use resvg::{tiny_skia::{Color, Pixmap, PixmapPaint, Transform}, usvg::{Options, Tree, fontdb::Database}};
use std::{ffi::c_void, mem::size_of, os::windows::fs::MetadataExt, path::Path, ptr, sync::{Arc, OnceLock}};
use windows_sys::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateDIBSection, DIB_RGB_COLORS};

const LARGEST: u64 = 32 << 20;

pub(crate) fn is(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg") || e.eq_ignore_ascii_case("svgz"))
}

/// The drawing in the file; None also for one that is only in the cloud, as reading it would download it.
fn tree(p: &Path) -> Option<Tree> {
    let m = std::fs::metadata(p).ok()?;
    if m.len() > LARGEST || m.file_attributes() & 0x0044_1000 != 0 { return None; } // OFFLINE, RECALL_ON_OPEN, RECALL_ON_DATA_ACCESS
    parse(&std::fs::read(p).ok()?)
}

fn parse(data: &[u8]) -> Option<Tree> {
    let mut opt = Options::default();
    // a picture named in the file is not opened: a name such as \\server\x would sign in to that server
    opt.image_href_resolver.resolve_string = Box::new(|_, _| None);
    // the fonts of the PC take a moment to list: only for a drawing with text (a packed one may have some)
    if data.starts_with(&[0x1f, 0x8b]) || data.windows(5).any(|w| w == b"<text") || data.windows(6).any(|w| w == b"svg:te") { opt.fontdb = fonts(); }
    Tree::from_data(data, &opt).ok()
}

fn fonts() -> Arc<Database> {
    static FONTS: OnceLock<Arc<Database>> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut all = Database::new();
        all.load_system_fonts();
        Arc::new(all)
    }).clone()
}

/// Width and height the drawing says it has.
pub(crate) fn dims(p: &Path) -> Option<(u32, u32)> { tree(p).map(|t| t.size().to_int_size()).map(|s| (s.width(), s.height())) }

/// The drawing with its longer side `px`, as a bitmap with alpha the caller deletes; `solid`: on a ground of its own, for a window that shows none.
pub(crate) fn bitmap(p: &Path, px: i32, solid: bool) -> Option<*mut c_void> {
    let mut pic = draw(&tree(p)?, u32::try_from(px).ok().filter(|px| (1..=4096).contains(px))?)?;
    let light = winrust_common::style::style().light();
    lay(&mut pic, light);
    if solid { ground(&mut pic, if light { 249 } else { 44 }); }
    unsafe { to_dib(&pic) }
}

fn draw(tree: &Tree, px: u32) -> Option<Pixmap> {
    let (w, h) = (tree.size().width(), tree.size().height());
    let by = px as f32 / w.max(h);
    let side = |s: f32| ((s * by).round() as u32).clamp(1, px);
    let mut pic = Pixmap::new(side(w), side(h))?;
    resvg::render(tree, Transform::from_scale(by, by), &mut pic.as_mut());
    Some(pic)
}

/// A black sign on a dark window, or a white one on a light window, gets a sheet to be seen on.
fn lay(pic: &mut Pixmap, light: bool) {
    let (mut seen, mut lost) = (0usize, 0usize);
    for p in pic.pixels().iter().filter(|p| p.alpha() > 127) {
        let c = p.demultiply();
        let tone = (u32::from(c.red()) * 30 + u32::from(c.green()) * 59 + u32::from(c.blue()) * 11) / 100;
        seen += 1;
        lost += usize::from(if light { tone > 225 } else { tone < 60 });
    }
    // most of it would be lost, and there is room around it that shows the window
    if seen == 0 || lost * 10 < seen * 8 || seen * 10 > pic.pixels().len() * 9 { return; }
    ground(pic, if light { 43 } else { 243 });
}

fn ground(pic: &mut Pixmap, grey: u8) {
    let Some(mut sheet) = Pixmap::new(pic.width(), pic.height()) else { return };
    sheet.fill(Color::from_rgba8(grey, grey, grey, 255));
    sheet.draw_pixmap(0, 0, pic.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    *pic = sheet;
}

unsafe fn to_dib(pic: &Pixmap) -> Option<*mut c_void> {
    let (w, h) = (pic.width() as i32, pic.height() as i32);
    let mut bi: BITMAPINFO = std::mem::zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
    let mut bits = ptr::null_mut();
    let bmp = CreateDIBSection(ptr::null_mut(), &bi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
    if bmp.is_null() || bits.is_null() { return None; }
    let out = std::slice::from_raw_parts_mut(bits as *mut u8, pic.data().len());
    for (to, from) in out.chunks_exact_mut(4).zip(pic.data().chunks_exact(4)) { to.copy_from_slice(&[from[2], from[1], from[0], from[3]]); }
    Some(bmp)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 10"><style>.a{fill:#ff0000}</style><rect class="a" width="10" height="10"/></svg>"##;

    #[test]
    fn a_drawing_fills_the_size_asked_for() {
        let pic = draw(&parse(RED).unwrap(), 200).unwrap();
        assert_eq!((pic.width(), pic.height()), (200, 100));
        let at = |x, y| pic.pixel(x, y).map(|c| (c.red(), c.green(), c.blue(), c.alpha()));
        assert_eq!((at(50, 50), at(150, 50)), (Some((255, 0, 0, 255)), Some((0, 0, 0, 0))));
    }

    #[test]
    fn broken_and_deep_files_have_no_picture() {
        for bad in [&b""[..], b"<svg", b"<svg xmlns='http://www.w3.org/2000/svg' width='0' height='0'/>", b"\x1f\x8b\x08rubbish", b"\x89PNG"] { assert!(parse(bad).is_none()); }
        let deep = format!("<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'>{}{}</svg>", "<g>".repeat(50_000), "</g>".repeat(50_000));
        let _ = parse(deep.as_bytes()); // whatever it says: the program must live on
        let round = b"<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink' width='9' height='9'><g id='a'><use xlink:href='#a'/></g></svg>";
        if let Some(t) = parse(round) { draw(&t, 64); }
    }

    #[test]
    fn text_is_drawn_and_other_files_are_not_opened() {
        let text = br#"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="20"><text y="16" font-size="16">Fluent</text></svg>"#;
        assert!(draw(&parse(text).unwrap(), 80).unwrap().pixels().iter().any(|p| p.alpha() > 0));
        let link = br#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><image href="C:\Windows\Web\Screen\img100.jpg" width="8" height="8"/></svg>"#;
        assert!(draw(&parse(link).unwrap(), 8).unwrap().pixels().iter().all(|p| p.alpha() == 0));
    }

    #[test]
    fn a_sign_that_the_window_would_hide_gets_a_sheet() {
        let sign = |fill: &str| draw(&parse(format!("<svg xmlns='http://www.w3.org/2000/svg' width='10' height='10'><rect x='2' y='2' width='6' height='6' fill='{fill}'/></svg>").as_bytes()).unwrap(), 10).unwrap();
        for (fill, light, sheet) in [("#000", false, true), ("#000", true, false), ("#fff", true, true), ("#fff", false, false), ("#d02020", false, false)] {
            let mut pic = sign(fill);
            lay(&mut pic, light);
            assert_eq!(pic.pixel(0, 0).unwrap().alpha() == 255, sheet, "{fill} light={light}");
        }
    }

    #[test]
    fn names() { assert!(is(Path::new("a.SVG")) && is(Path::new("a.svgz")) && !is(Path::new("svg")) && !is(Path::new("a.png"))); }
}
