#![allow(unsafe_op_in_unsafe_fn)]
//! The magnifier of Windows 11's search field: a ring that goes from blue to green, over a faint glass.

use super::*;
use windows_sys::Win32::Graphics::GdiPlus::*;

/// Draws it in the square of 18 px at (`x`, `y`).
pub(super) unsafe fn draw(dc: HDC, x: i32, y: i32) {
    let k = sc(100) as f32 / 100.0;
    let at = |u: f32, v: f32| PointF { X: x as f32 + u * k, Y: y as f32 + v * k };
    let mut g: *mut GpGraphics = null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 { return; }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
    let (mut glass, mut line, mut pen) = (null_mut(), null_mut(), null_mut());
    let (from, to) = (at(2.0, 13.0), at(14.0, 1.0));
    GdipCreateSolidFill(if style().light() { 0x1800_78D4 } else { 0x30FF_FFFF }, &mut glass);
    GdipCreateLineBrush(&from, &to, 0xFF00_78E0, 0xFF54_E68C, WrapModeTileFlipXY, &mut line);
    GdipCreatePen2(line as *mut GpBrush, 2.0 * k, UnitPixel, &mut pen);
    GdipSetPenLineCap197819(pen, LineCapRound, LineCapRound, DashCapFlat);
    let (corner, d) = (at(1.0, 1.0), 12.0 * k);
    GdipFillEllipse(g, glass as *mut GpBrush, corner.X, corner.Y, d, d);
    GdipDrawEllipse(g, pen, corner.X, corner.Y, d, d);
    let (a, b) = (at(11.6, 11.6), at(15.0, 15.0));
    GdipDrawLine(g, pen, a.X, a.Y, b.X, b.Y);
    GdipDeletePen(pen);
    GdipDeleteBrush(line as *mut GpBrush);
    GdipDeleteBrush(glass as *mut GpBrush);
    GdipDeleteGraphics(g);
}
