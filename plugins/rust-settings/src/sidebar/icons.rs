//! The coloured icons of the groups, drawn as vectors on a 20 x 20 grid so that they are sharp at every scale.

use crate::rgb;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::GdiPlus::*;

/// The figures of `d` on the grid: M x y, L x y, C (a Bézier) x1 y1 x2 y2 x y, Z closes; O cx cy r is a disc, R x y w h r a
/// rounded rectangle.
fn parse(d: &str) -> Vec<(char, Vec<f32>)> {
    let mut out: Vec<(char, Vec<f32>)> = vec![];
    for tok in d.split_whitespace() {
        match (tok.parse::<f32>(), tok.chars().next()) {
            (Result::Ok(n), _) => if let Some(last) = out.last_mut() { last.1.push(n) },
            (_, Some(c)) => out.push((c, vec![])),
            _ => {}
        }
    }
    out
}

struct Pen {
    g: *mut GpGraphics,
    x: f32,
    y: f32,
    k: f32,
}

impl Pen {
    unsafe fn path(&self, d: &str) -> *mut GpPath {
        let (x, y, k) = (|v: f32| self.x + v * self.k, |v: f32| self.y + v * self.k, self.k);
        unsafe {
            let mut path = null_mut();
            GdipCreatePath(FillModeAlternate, &mut path);
            let mut at = (0.0, 0.0);
            for (c, n) in parse(d) {
                match (c, &n[..]) {
                    ('M', &[px, py]) => {
                        GdipStartPathFigure(path);
                        at = (px, py);
                    }
                    ('L', &[px, py]) => {
                        GdipAddPathLine(path, x(at.0), y(at.1), x(px), y(py));
                        at = (px, py);
                    }
                    ('C', &[ax, ay, bx, by, px, py]) => {
                        GdipAddPathBezier(path, x(at.0), y(at.1), x(ax), y(ay), x(bx), y(by), x(px), y(py));
                        at = (px, py);
                    }
                    ('Z', _) => _ = GdipClosePathFigure(path),
                    ('O', &[cx, cy, r]) => _ = GdipAddPathEllipse(path, x(cx - r), y(cy - r), 2.0 * r * k, 2.0 * r * k),
                    ('R', &[px, py, w, h, r]) => {
                        let (l, t, w, h, e) = (x(px), y(py), w * k, h * k, 2.0 * r * k);
                        GdipStartPathFigure(path);
                        GdipAddPathArc(path, l, t, e, e, 180.0, 90.0);
                        GdipAddPathArc(path, l + w - e, t, e, e, 270.0, 90.0);
                        GdipAddPathArc(path, l + w - e, t + h - e, e, e, 0.0, 90.0);
                        GdipAddPathArc(path, l, t + h - e, e, e, 90.0, 90.0);
                        GdipClosePathFigure(path);
                    }
                    _ => debug_assert!(false, "{c} {n:?}"),
                }
            }
            path
        }
    }
    /// Fills `d` from `from` at the top left to `to` at the bottom right.
    unsafe fn fill(&self, d: &str, from: u32, to: u32) {
        unsafe {
            let path = self.path(d);
            let mut b = RectF { X: 0.0, Y: 0.0, Width: 0.0, Height: 0.0 };
            GdipGetPathWorldBounds(path, &mut b, null_mut(), null_mut());
            let (a, z) = (PointF { X: b.X - 1.0, Y: b.Y - 1.0 }, PointF { X: b.X + b.Width * 0.6 + 1.0, Y: b.Y + b.Height + 1.0 });
            let mut br = null_mut();
            if GdipCreateLineBrush(&a, &z, super::glass::argb(from, 1.0), super::glass::argb(to, 1.0), WrapModeTileFlipXY, &mut br) == Ok && !br.is_null() {
                GdipFillPath(self.g, br as *mut GpBrush, path);
                GdipDeleteBrush(br as *mut GpBrush);
            }
            GdipDeletePath(path);
        }
    }
    unsafe fn line(&self, d: &str, color: u32, width: f32) {
        unsafe {
            let (path, mut pen) = (self.path(d), null_mut());
            if GdipCreatePen1(super::glass::argb(color, 1.0), width * self.k, UnitPixel, &mut pen) == Ok && !pen.is_null() {
                GdipSetPenLineCap197819(pen, LineCapRound, LineCapRound, DashCapRound);
                GdipSetPenLineJoin(pen, LineJoinRound);
                GdipDrawPath(self.g, pen, path);
                GdipDeletePen(pen);
            }
            GdipDeletePath(path);
        }
    }
}

const WHITE: u32 = rgb(255, 255, 255);

/// The icon of group `i` (the order of `groups::GROUPS`) in the square `r`.
pub(crate) unsafe fn paint(g: *mut GpGraphics, i: usize, r: RECT) {
    let p = Pen { g, x: r.left as f32, y: r.top as f32, k: (r.right - r.left) as f32 / 20.0 };
    unsafe {
        match i {
            0 => {
                p.fill("M 3.6 9 L 10 3.4 L 16.4 9 L 16.4 17 C 16.4 17.7 15.9 18.2 15.2 18.2 L 12.2 18.2 L 12.2 12.6 C 12.2 12 11.8 11.6 11.2 11.6 L 8.8 11.6 C 8.2 11.6 7.8 12 7.8 12.6 L 7.8 18.2 L 4.8 18.2 C 4.1 18.2 3.6 17.7 3.6 17 Z", rgb(236, 236, 236), rgb(168, 168, 172));
                p.fill("M 9.2 1.7 C 9.7 1.3 10.3 1.3 10.8 1.7 L 18.7 8.8 C 19.1 9.2 19.1 9.8 18.8 10.2 C 18.4 10.6 17.8 10.7 17.4 10.3 L 10 3.9 L 2.6 10.3 C 2.2 10.7 1.6 10.6 1.2 10.2 C 0.9 9.8 0.9 9.2 1.3 8.8 Z", rgb(255, 156, 60), rgb(224, 72, 26));
            }
            1 => {
                p.fill("R 1 3 18 14 1.4", rgb(70, 220, 244), rgb(12, 104, 206));
                p.fill("M 1 14 L 19 14 L 19 15.6 C 19 16.4 18.4 17 17.6 17 L 2.4 17 C 1.6 17 1 16.4 1 15.6 Z", rgb(12, 88, 164), rgb(8, 62, 124));
                p.fill("O 8.8 15.5 0.6 O 11.2 15.5 0.6", rgb(180, 226, 255), rgb(180, 226, 255));
            }
            2 => {
                p.fill("R 4.3 1 11.4 18 5.7", rgb(38, 146, 250), rgb(4, 84, 200));
                p.line("M 7.2 7.2 L 12.8 12.8 L 10 15.4 L 10 4.6 L 12.8 7.2 L 7.2 12.8", WHITE, 1.3);
            }
            3 => {
                p.fill("M 0.9 7.6 C 6 2.7 14 2.7 19.1 7.6 L 10 17 Z", rgb(120, 226, 255), rgb(74, 196, 246));
                p.fill("M 3.9 10.7 C 7.4 7.4 12.6 7.4 16.1 10.7 L 10 17 Z", rgb(42, 166, 238), rgb(24, 132, 222));
                p.fill("M 6.9 13.8 C 8.7 12.1 11.3 12.1 13.1 13.8 L 10 17 Z", rgb(10, 92, 190), rgb(8, 70, 152));
            }
            4 => {
                p.fill("M 18.7 1.3 C 19.3 1.9 19.2 2.8 18.7 3.5 L 11.2 13 L 7.2 9.2 L 16.5 1.3 C 17.2 0.8 18.1 0.7 18.7 1.3 Z", rgb(226, 226, 230), rgb(128, 130, 138));
                p.fill("M 6.8 9.8 L 10.6 13.4 C 10.6 16.8 6.4 19.2 1.2 18.5 C 3.2 17.4 3 15.8 3.4 13.6 C 3.7 11.5 4.9 10 6.8 9.8 Z", rgb(255, 184, 64), rgb(226, 88, 24));
            }
            5 => {
                p.fill("R 1.6 3.4 7.4 7.2 1", rgb(162, 166, 174), rgb(112, 116, 126));
                p.fill("R 1.6 11.4 7.4 7.2 1 R 9.8 11.4 7.4 7.2 1", rgb(146, 150, 158), rgb(98, 102, 112));
                p.fill("M 13.3 1.3 C 13.7 0.9 14.3 0.9 14.7 1.3 L 18.9 5.5 C 19.3 5.9 19.3 6.5 18.9 6.9 L 14.7 11.1 C 14.3 11.5 13.7 11.5 13.3 11.1 L 9.1 6.9 C 8.7 6.5 8.7 5.9 9.1 5.5 Z", rgb(96, 206, 255), rgb(8, 112, 214));
            }
            6 => {
                p.fill("O 10 5.4 4.2", rgb(72, 214, 178), rgb(18, 154, 128));
                p.fill("M 3.6 11.2 L 16.4 11.2 C 17.3 11.2 18 11.9 18 12.8 C 18 16.6 14.4 18.8 10 18.8 C 5.6 18.8 2 16.6 2 12.8 C 2 11.9 2.7 11.2 3.6 11.2 Z", rgb(46, 196, 162), rgb(8, 122, 106));
            }
            7 => {
                p.fill("O 11.6 8.4 7.4", rgb(92, 216, 246), rgb(10, 100, 204));
                p.line("M 4.4 6.4 L 18.8 6.4 M 4.4 10.6 L 18.8 10.6 M 11.6 1 C 8 4.4 8 12.4 11.6 15.8 M 11.6 1 C 15.2 4.4 15.2 12.4 11.6 15.8", rgb(210, 240, 255), 0.7);
                p.fill("O 6 13.8 5.2", rgb(250, 250, 250), rgb(196, 200, 206));
                p.line("M 6 10.8 L 6 14 L 8.2 14", rgb(70, 76, 84), 1.1);
            }
            8 => {
                p.fill("R 0.6 4.4 18.8 11.2 5.6", rgb(214, 218, 226), rgb(140, 146, 158));
                p.fill("R 3.6 9.4 4.6 1.3 0.5 R 5.25 7.75 1.3 4.6 0.5", rgb(52, 56, 64), rgb(52, 56, 64));
                p.fill("O 13 11.4 1.2 O 15.4 8.8 1.2", rgb(20, 122, 224), rgb(8, 92, 188));
            }
            9 => {
                p.fill("O 10 3.2 2.3", rgb(76, 182, 252), rgb(20, 122, 224));
                p.fill("M 2.6 6.1 C 3 5.3 3.8 5.1 4.6 5.5 C 8 6.9 12 6.9 15.4 5.5 C 16.2 5.1 17 5.3 17.4 6.1 C 17.7 6.9 17.4 7.7 16.6 8 L 12.9 9.4 L 12.9 12 L 14.9 17.2 C 15.2 18 14.8 18.8 14 19.1 C 13.3 19.3 12.6 19 12.3 18.3 L 10 13.2 L 7.7 18.3 C 7.4 19 6.7 19.3 6 19.1 C 5.2 18.8 4.8 18 5.1 17.2 L 7.1 12 L 7.1 9.4 L 3.4 8 C 2.6 7.7 2.3 6.9 2.6 6.1 Z", rgb(46, 160, 246), rgb(6, 92, 200));
            }
            10 => {
                p.fill("M 10 1.2 C 12.4 3 14.8 3.7 17.6 3.8 L 17.6 9.5 C 17.6 14.1 14.6 17.3 10 18.9 C 5.4 17.3 2.4 14.1 2.4 9.5 L 2.4 3.8 C 5.2 3.7 7.6 3 10 1.2 Z", rgb(222, 224, 228), rgb(150, 154, 162));
                p.fill("M 10 1.2 C 12.4 3 14.8 3.7 17.6 3.8 L 17.6 9.8 L 10 9.8 Z M 10 9.8 L 10 18.9 C 6 17.5 3.2 14.8 2.5 10.9 L 2.4 9.8 Z", rgb(172, 176, 184), rgb(120, 124, 132));
            }
            _ => {
                p.fill("O 10 10 9", rgb(44, 168, 250), rgb(6, 98, 208));
                p.line("M 5.6 8.6 C 6.6 5.4 11.4 4.4 14 7.4 M 14.4 11.4 C 13.4 14.6 8.6 15.6 6 12.6", WHITE, 1.4);
                p.line("M 14.4 4.8 L 14.4 7.8 L 11.4 7.8 M 5.6 15.2 L 5.6 12.2 L 8.6 12.2", WHITE, 1.4);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_figure_is_read_with_its_numbers() {
        assert_eq!(parse("M 1 2 L 3.5 4 Z O 1 1 2"), [('M', vec![1.0, 2.0]), ('L', vec![3.5, 4.0]), ('Z', vec![]), ('O', vec![1.0, 1.0, 2.0])]);
    }

    /// Every icon leaves something in the middle of its square and nothing outside it; a wrong figure trips the assertion.
    #[test]
    fn every_group_has_an_icon_inside_its_square() {
        use windows_sys::Win32::Graphics::GdiPlus::{GdiplusStartup, GdiplusStartupInput};
        unsafe {
            let (mut token, mut input): (usize, GdiplusStartupInput) = (0, std::mem::zeroed());
            input.GdiplusVersion = 1;
            GdiplusStartup(&mut token, &input, null_mut());
            for i in 0..crate::groups::GROUPS.len() {
                let mut px = vec![0u32; 60 * 60];
                let (mut img, mut g) = (null_mut(), null_mut());
                GdipCreateBitmapFromScan0(60, 60, 240, 0x0026_200A /* 32bppARGB */, px.as_mut_ptr() as _, &mut img);
                GdipGetImageGraphicsContext(img as _, &mut g);
                paint(g, i, RECT { left: 10, top: 10, right: 50, bottom: 50 });
                GdipDeleteGraphics(g);
                GdipDisposeImage(img as _);
                let drawn = |x: usize, y: usize| px[y * 60 + x] >> 24 != 0;
                assert!((0..60 * 60).filter(|&k| drawn(k % 60, k / 60)).count() > 300, "icon {i} is empty");
                assert!((0..60 * 60).all(|k| !drawn(k % 60, k / 60) || (9..51).contains(&(k % 60)) && (9..51).contains(&(k / 60))), "icon {i} leaves its square");
            }
        }
    }
}
