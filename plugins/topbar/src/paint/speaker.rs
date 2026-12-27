//! The volume sign of the Windows 11 styles, taken apart: the speaker and its waves are the outlines of the icon font's own signs, so each
//! wave can move. The waves above the level stay in sight, dim. A louder level sends a new wave out of the speaker while the ones
//! before it grow into the next one's place; a lower one takes them back in. The cross grows where the waves shrink away. A change of
//! the level alone gives the lit waves a push.

use super::*;
use windows_sys::Win32::Graphics::GdiPlus::*;

const EM: f32 = 1000.0;
const JOIN_MS: f32 = 200.0;
const STEP_MS: f32 = 260.0; // a wave's way from one place to the next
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
    static FLOW: Cell<[Flow; 3]> = const { Cell::new([Flow { from: 0.0, to: -1.0, since: 0 }; 3]) };
}

/// The lit waves on their way from one count to another.
#[derive(Clone, Copy)]
struct Flow { from: f32, to: f32, since: u64 }

impl Flow {
    /// How many waves are out at `now`: 1.5 is one half way to the second place and one half out of the speaker. True once it is over.
    fn at(&self, now: u64) -> (f32, bool) {
        let t = now.saturating_sub(self.since) as f32 / (STEP_MS * (1.0 + 0.35 * ((self.to - self.from).abs() - 1.0).max(0.0)));
        if t >= 1.0 { (self.to, true) } else { (self.from + (self.to - self.from) * spring(t), false) }
    }
}

/// A wave as an arc: how far right its middle and its ends are, and how high the ends reach from the middle line.
#[derive(Clone, Copy)]
struct Arc { mid: f32, end: f32, high: f32 }

impl Arc {
    /// The arc the outline `p` is, drawn with a round pen `pen` wide.
    fn of(p: &Part, pen: f32) -> Arc {
        let top = p.points.iter().map(|q| q.Y).fold(f32::MAX, f32::min);
        Arc { mid: p.right - pen / 2.0, end: p.left + pen / 2.0, high: EM / 2.0 - top - pen / 2.0 }
    }

    /// At place `s` of the row of `waves` (0 the inner one); -1 is inside the rim of the speaker.
    fn place(waves: &[Arc], s: f32) -> Arc {
        let mix = |a: Arc, b: Arc, t: f32| Arc { mid: a.mid + (b.mid - a.mid) * t, end: a.end + (b.end - a.end) * t, high: a.high + (b.high - a.high) * t };
        if s < 0.0 {
            let mid = 2.0 * waves[0].mid - waves[1].mid;
            return mix(waves[0], Arc { mid, end: mid - 1.0, high: 12.0 }, (-s).min(1.0));
        }
        let i = (s as usize).min(waves.len() - 2);
        mix(waves[i], waves[i + 1], s - i as f32)
    }

    fn points(&self) -> Vec<PointF> {
        let deep = (self.mid - self.end).max(0.5);
        let r = (deep * deep + self.high * self.high) / (2.0 * deep);
        let turn = (self.high / r).clamp(-1.0, 1.0).asin();
        (-12..=12).map(|k| { let a = turn * k as f32 / 12.0; PointF { X: self.mid - r + r * a.cos(), Y: EM / 2.0 + r * a.sin() } }).collect()
    }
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

const PEN: f32 = 62.5; // the width of the waves of Segoe Fluent Icons

fn argb(c: u32) -> u32 { 0xFF00_0000 | (c & 0xFF) << 16 | c & 0xFF00 | c >> 16 & 0xFF }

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
            GdipCreateSolidFill(argb(colour), &mut brush);
            GdipFillPath(g, brush as *mut GpBrush, path);
            GdipDeleteBrush(brush as *mut GpBrush);
            GdipDeletePath(path);
        };
        let key = -9_000_000 - 10 * place as i32;
        let mute = slew(key, muted, JOIN_MS, JOIN_MS);
        let push = push(place, vol);
        let mouth = s.body.iter().map(|p| p.right).fold(0.0, f32::max) - 90.0;
        put(&s.body, 0.0, 1.0, ink);
        let (out, there, most) = flow(place, if muted { 0 } else { lit(vol) });
        let kick = |i: f32| 1.0 + push * (0.05 + 0.03 * i.max(0.0));
        for (i, wave) in s.waves.iter().enumerate() {
            let wave = std::slice::from_ref(wave);
            // a dim one shows only as far as the lit ones have not come to it
            let free = (i as f32 + 1.0 - out).clamp(0.0, 1.0);
            if free > 0.0 { put(wave, mouth, 1.0 - ease(mute), mix(pal().bg, ink, 0.36 * free * free)); }
            if there && i < most { put(wave, mouth, kick(i as f32), ink); }
        }
        if !there {
            let arcs: Vec<Arc> = s.waves.iter().map(|w| Arc::of(w, PEN)).collect();
            let mut pen = null_mut();
            GdipCreatePen1(argb(ink), PEN * to, UnitPixel, &mut pen);
            GdipSetPenLineCap197819(pen, LineCapRound, LineCapRound, DashCapFlat);
            GdipSetPenLineJoin(pen, LineJoinRound);
            for k in 0..most {
                let at = out - 1.0 - k as f32;
                if at <= -1.0 { continue; }
                let by = kick(at);
                let points: Vec<PointF> = Arc::place(&arcs, at).points().iter().map(|p| PointF { X: ox + (mouth + (p.X - mouth) * by) * to, Y: oy + (EM / 2.0 + (p.Y - EM / 2.0) * by) * to }).collect();
                GdipDrawLines(g, pen, points.as_ptr(), points.len() as i32);
            }
            GdipDeletePen(pen);
        }
        if mute > 0.0 {
            let (l, r) = s.cross.iter().fold((f32::MAX, f32::MIN), |(l, r), p| (l.min(p.left), r.max(p.right)));
            put(&s.cross, (l + r) / 2.0, spring(mute).max(0.0), ink);
        }
        GdipDeleteGraphics(g);
        true
    })
}

/// How many waves are out, whether they are at rest, and the most there are on the way.
unsafe fn flow(place: Place, lit: usize) -> (f32, bool, usize) {
    let mut all = FLOW.get();
    let f = &mut all[place as usize];
    let now = now_ms();
    if f.to != lit as f32 {
        // the first picture stands still
        let from = if f.to < 0.0 || !winrust_common::motion::enabled() { lit as f32 } else { f.at(now).0.clamp(0.0, 3.0) };
        *f = Flow { from, to: lit as f32, since: now };
        FLOW.set(all);
    }
    let f = all[place as usize];
    let (out, over) = f.at(now);
    let there = over || f.from == f.to;
    if !there { BUSY.set(true); }
    (if there { f.to } else { out }, there, if there { lit } else { f.from.ceil().max(f.to) as usize })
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

    /// A strip of pictures of the sign on its way 1 -> 2 -> 3 -> 2 -> off, to look at: `WAVES=<file.ppm> cargo test -p topbar strip -- --ignored`.
    #[test]
    #[ignore]
    fn strip_of_the_waves() {
        let Some(file) = std::env::var_os("WAVES") else { return };
        const PX: i32 = 96;
        let steps = [(20, false), (50, false), (80, false), (50, false), (50, true)];
        unsafe {
            let start = windows_sys::Win32::Graphics::GdiPlus::GdiplusStartupInput { GdiplusVersion: 1, ..zeroed() };
            let mut token = 0;
            GdiplusStartup(&mut token, &start, null_mut());
            let (w, h) = (PX * 12, PX * steps.len() as i32);
            let (bmp, bits) = mac::dib(null_mut(), w, h);
            let dc = CreateCompatibleDC(null_mut());
            SelectObject(dc, bmp);
            fill(dc, RECT { left: 0, top: 0, right: w, bottom: h }, pal().bg, 0);
            for (row, &v) in steps.iter().enumerate() {
                for col in 0..12 {
                    let (x, y) = (col * PX, row as i32 * PX);
                    assert!(draw(dc, RECT { left: x, top: y, right: x + PX, bottom: y + PX }, PX * 3 / 4, Place::Osd, v, pal().text));
                    std::thread::sleep(std::time::Duration::from_millis(26));
                }
            }
            GdiFlush();
            let px = std::slice::from_raw_parts(bits, (w * h) as usize);
            let mut out = format!("P6 {w} {h} 255\n").into_bytes();
            out.extend(px.iter().flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8]));
            std::fs::write(file, out).unwrap();
        }
    }

    #[test]
    fn the_waves_follow_the_level_and_settle() {
        assert_eq!([0, 1, 33, 34, 66, 67, 100].map(lit), [0, 1, 1, 2, 2, 3, 3]);
        let (up, down) = (Flow { from: 1.0, to: 2.0, since: 0 }, Flow { from: 3.0, to: 0.0, since: 0 });
        assert!(up.at(0) == (1.0, false) && up.at(60).0 > 1.2 && up.at(260) == (2.0, true) && down.at(300).0 < 2.0 && down.at(900) == (0.0, true));
        let waves = [(594.0, 537.0, 158.0), (781.0, 658.0, 277.0), (969.0, 781.0, 390.0)].map(|(mid, end, high)| Arc { mid, end, high });
        let (rim, half) = (Arc::place(&waves, -1.0), Arc::place(&waves, 0.5));
        assert!((rim.mid - 407.0).abs() < 1.0 && rim.high < 20.0 && half.mid > 594.0 && half.mid < 781.0 && (Arc::place(&waves, 2.0).high - 390.0).abs() < 0.1);
        let p = half.points();
        assert!((p[12].X - half.mid).abs() < 0.1 && (p[0].X - half.end).abs() < 0.5 && (EM / 2.0 - p[0].Y - half.high).abs() < 0.5);
        assert!(spring(0.0).abs() < 0.01 && (spring(1.0) - 1.0).abs() < 0.001 && (0..100).any(|i| spring(i as f32 / 100.0) > 1.02));
    }
}
