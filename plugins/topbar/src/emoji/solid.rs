//! topbar: the emoji stay as solid as they are on the glass, their black parts too.

use super::*;

type Draws = Vec<(String, [i32; 4], i32)>;
// how solid each pixel of the panel is, for the glyphs that were drawn last; a hover changes none of them
thread_local! { static MASK: RefCell<(Draws, Vec<u8>)> = const { RefCell::new((Vec::new(), Vec::new())) }; }

pub(super) fn forget() { MASK.take(); }

/// The panel's emoji in colour, those of the grid larger than those of the tabs.
pub(super) unsafe fn draw_color_emojis(mem: HDC, rc: &RECT, draws: &[(&str, RECT, bool, u32)]) -> bool {
    let px_grid = sc(20);
    let px_tab = sc(14);
    let batch: Vec<(&str, RECT, i32, u32)> = draws
        .iter()
        .map(|&(ch, r, is_tab, col)| (ch, r, if is_tab { px_tab } else { px_grid }, col))
        .collect();
    let draw = |dc: HDC| winrust_common::dwrite::draw_text_batch(
        dc,
        *rc,
        "Segoe UI Emoji",
        400,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        &batch,
    );
    let drawn = draw(mem);
    if drawn { keep(mem, rc, &batch, draw); }
    drawn
}

/// Tells the glass how solid the glyphs just drawn on `dc` are: what black and white behind them leave of themselves.
unsafe fn keep(dc: HDC, rc: &RECT, batch: &[(&str, RECT, i32, u32)], draw: impl Fn(HDC) -> bool) {
    if !crate::material::on() { return; }
    let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
    let now: Draws = batch.iter().map(|&(ch, r, px, _)| (ch.to_owned(), [r.left, r.top, r.right, r.bottom], px)).collect();
    MASK.with_borrow_mut(|(of, mask)| {
        if *of != now {
            let mut on = crate::surface::Surface::default();
            if !on.resize(dc, w, h, true) { return; }
            let px = std::slice::from_raw_parts_mut(on.bits, (w * h) as usize);
            px.fill(0);
            if !draw(on.dc) { return; }
            GdiFlush();
            let black = px.to_vec();
            px.fill(0xFF_FFFF);
            draw(on.dc);
            GdiFlush();
            *mask = px.iter().zip(&black).map(|(&on_white, &on_black)| solid(on_white, on_black)).collect();
            *of = now;
        }
        winrust_common::style::keep_mask(dc, [rc.left, rc.top, w, h], |x, y| mask[(y * w + x) as usize]);
    });
}

fn solid(on_white: u32, on_black: u32) -> u8 {
    let part = |s: u32| ((on_white >> s) & 255).saturating_sub((on_black >> s) & 255);
    255 - part(0).max(part(8)).max(part(16)) as u8
}

#[test]
fn what_white_and_black_agree_on_is_solid() {
    assert_eq!([solid(0xFF_FFFF, 0), solid(0, 0), solid(0x12_3456, 0x12_3456)], [0, 255, 255]);
    assert_eq!(solid(0x80_8080, 0), 127, "half of a black dot");
}
