//! The volume sign of the Windows 11 styles, taken apart: the speaker and its waves are the outlines of the icon font's own signs, so each
//! wave can move. The waves above the level stay in sight, dim; one that joins is pushed out of the speaker and grows, and the cross
//! grows where the waves shrink away. A change of the level alone gives the lit waves a push too.

use super::*;
use windows_sys::Win32::Graphics::GdiPlus::*;

const EM: f32 = 1000.0;
const JOIN_MS: f32 = 200.0;
const PUSH_MS: f32 = 220.0;

/// Where the sign is: each place moves on its own.
#[derive(Clone, Copy)]
pub(crate) enum Place { Bar, Quick, Osd }

struct Part { points: Vec<PointF>, kinds: Vec<u8>, left: f32, right: f32 }
/// The speaker, its three waves from the inner one, the cross.
struct Shapes { face: &'static str, body: Vec<Part>, waves: Vec<Part>, cross: Vec<Part> }

thread_local! {
    static SHAPES: RefCell<Option<Shapes>> = const { RefCell::new(None) };
    static LAST: Cell<[(i32, f32, u64); 3]> = const { Cell::new([(-1, 0.0, 0); 3]) }; // per place: level, way of the push, its start
}

/// The closed outlines of `glyph`, in an em of 1000.
unsafe fn outlines(face: &str, glyph: u16) -> Vec<Part> {
    let (mut family, mut path, mut format, mut n) = (null_mut(), null_mut(), null_mut(), 0);
    let mut parts = Vec::new();
    if GdipCreateFontFamilyFromName(wide(face).as_ptr(), null_mut(), &mut family) != 0 { return parts; }
    if GdipCreatePath(FillModeWinding, &mut path) == 0 && GdipStringFormatGetGenericTypographic(&mut format) == 0 {
        let at = RectF { X: 0.0, Y: 0.0, Width: 0.0, Height: 0.0 };
        GdipAddPathString(path, [glyph, 0].as_ptr(), 1, family, 0, EM, &at, format);
        GdipGetPointCount(path, &mut n);
        let (mut points, mut kinds) = (vec![PointF { X: 0.0, Y: 0.0 }; n.max(0) as usize], vec![0u8; n.max(0) as usize]);
        if n > 0 && GdipGetPathPoints(path, points.as_mut_ptr(), n) == 0 && GdipGetPathTypes(path, kinds.as_mut_ptr(), n) == 0 {
            let starts: Vec<usize> = (0..kinds.len()).filter(|&i| kinds[i] & 7 == 0).chain([kinds.len()]).collect();
            for s in starts.windows(2) {
                let points = points[s[0]..s[1]].to_vec();
                let (left, right) = points.iter().fold((f32::MAX, f32::MIN), |(l, r), p| (l.min(p.X), r.max(p.X)));
                parts.push(Part { points, kinds: kinds[s[0]..s[1]].to_vec(), left, right });
            }
        }
    }
    GdipDeletePath(path);
    GdipDeleteFontFamily(family);
    parts
}

/// None: the font draws its speaker in another way, and the plain sign is used.
unsafe fn shapes(face: &'static str) -> Option<Shapes> {
    // what does not reach past the speaker of the sign without waves belongs to the speaker
    let body = outlines(face, 0xE992);
    let edge = body.iter().map(|p| p.right).fold(f32::MIN, f32::max);
    let beyond = |glyph| -> Vec<Part> { outlines(face, glyph).into_iter().filter(|p| p.right > edge + 1.0).collect() };
    let (mut waves, cross) = (beyond(0xE995), beyond(0xE74F));
    waves.sort_by(|a, b| a.right.total_cmp(&b.right));
    (!body.is_empty() && waves.len() == 3 && !cross.is_empty()).then_some(Shapes { face, body, waves, cross })
}

/// How many waves are lit.
fn lit(vol: i32) -> usize { match vol { ..=0 => 0, 1..34 => 1, 34..67 => 2, _ => 3 } }

/// Grows past its size and settles.
fn spring(t: f32) -> f32 { let u = t - 1.0; 1.0 + 2.2 * u * u * u + 1.2 * u * u }

/// Draws the sign in the middle of `rc`, `px` high; false when the style or the font has its own.
pub(crate) unsafe fn draw(dc: HDC, rc: RECT, px: i32, place: Place, (vol, muted): (i32, bool), ink: u32) -> bool {
    if !fluent() { return false; }
    let face = winrust_common::style::icon_face();
    SHAPES.with_borrow_mut(|kept| {
        if kept.as_ref().is_none_or(|s| s.face != face) { *kept = Some(shapes(face).unwrap_or(Shapes { face, body: Vec::new(), waves: Vec::new(), cross: Vec::new() })); }
        let Some(s) = kept.as_ref().filter(|s| !s.body.is_empty()) else { return false };
        let mut g: *mut GpGraphics = null_mut();
        if GdipCreateFromHDC(dc, &mut g) != 0 { return false; }
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
        let to = px as f32 / EM;
        let (ox, oy) = (((rc.left + rc.right - px) / 2) as f32, ((rc.top + rc.bottom - px) / 2) as f32);
        // `by` = the part's size, from the point (`x`, middle) it grows out of
        let put = |parts: &[Part], x: f32, by: f32, colour: u32| {
            if by < 0.02 { return; }
            let (mut points, mut kinds) = (Vec::new(), Vec::new());
            for p in parts {
                points.extend(p.points.iter().map(|p| PointF { X: ox + (x + (p.X - x) * by) * to, Y: oy + (EM / 2.0 + (p.Y - EM / 2.0) * by) * to }));
                kinds.extend_from_slice(&p.kinds);
            }
            let (mut path, mut brush) = (null_mut(), null_mut());
            GdipCreatePath2(points.as_ptr(), kinds.as_ptr(), points.len() as i32, FillModeAlternate, &mut path);
            GdipCreateSolidFill(0xFF00_0000 | (colour & 0xFF) << 16 | colour & 0xFF00 | colour >> 16 & 0xFF, &mut brush);
            GdipFillPath(g, brush as *mut GpBrush, path);
            GdipDeleteBrush(brush as *mut GpBrush);
            GdipDeletePath(path);
        };
        let key = -9_000_000 - 10 * place as i32;
        let mute = slew(key, muted, JOIN_MS, JOIN_MS);
        let push = push(place, vol);
        let mouth = s.body.iter().map(|p| p.right).fold(0.0, f32::max) - 90.0;
        put(&s.body, 0.0, 1.0, ink);
        for (i, wave) in s.waves.iter().enumerate() {
            let on = slew(key - 1 - i as i32, !muted && i < lit(vol), JOIN_MS, JOIN_MS * 0.7);
            let wave = std::slice::from_ref(wave);
            let away = 1.0 - ease(mute);
            put(wave, mouth, away, mix(pal().bg, ink, 0.36));
            if on > 0.0 { put(wave, mouth, away * (0.55 + 0.45 * spring(on)) * (1.0 + push * (0.05 + 0.03 * i as f32)), mix(mix(pal().bg, ink, 0.36), ink, (on * 1.6).min(1.0))); }
        }
        if mute > 0.0 {
            let (l, r) = s.cross.iter().fold((f32::MAX, f32::MIN), |(l, r), p| (l.min(p.left), r.max(p.right)));
            put(&s.cross, (l + r) / 2.0, spring(mute).max(0.0), ink);
        }
        GdipDeleteGraphics(g);
        true
    })
}

/// -1..1: the lit waves are pushed out by a louder level and drawn in by a lower one.
unsafe fn push(place: Place, vol: i32) -> f32 {
    let mut all = LAST.get();
    let at = &mut all[place as usize];
    let now = now_ms();
    if at.0 != vol {
        *at = (vol, if at.0 < 0 { 0.0 } else { (vol - at.0).signum() as f32 }, now);
        LAST.set(all);
        if winrust_common::motion::enabled() && all[place as usize].1 != 0.0 { BUSY.set(true); }
        return 0.0;
    }
    let t = now.saturating_sub(at.2) as f32 / PUSH_MS;
    if at.1 == 0.0 || t >= 1.0 || !winrust_common::motion::enabled() { return 0.0; }
    BUSY.set(true);
    at.1 * (t * std::f32::consts::PI).sin()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_waves_follow_the_level_and_settle() {
        assert_eq!([0, 1, 33, 34, 66, 67, 100].map(lit), [0, 1, 1, 2, 2, 3, 3]);
        assert!(spring(0.0).abs() < 0.01 && (spring(1.0) - 1.0).abs() < 0.001 && (0..100).any(|i| spring(i as f32 / 100.0) > 1.02));
    }
}
