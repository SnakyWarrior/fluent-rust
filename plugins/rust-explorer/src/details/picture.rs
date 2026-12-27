//! The height of the picture in the details pane. The strip between the picture and the name is a grip: dragged down, the name goes
//! lower and the picture grows; a double click gives it its usual height back.
use super::*;
use ui::pal;

const GRIP_KEY: i32 = 7300;
const LOW_DIP: i32 = 72; // the lowest picture
const TEXT_DIP: i32 = 84; // the name and a field stay in sight under the tallest

thread_local! {
    static HEIGHT: Cell<i32> = const { Cell::new(-1) }; // DIP; 0 = the usual height, -1 = not read yet
    static STRIP: Cell<(i32, i32)> = const { Cell::new((0, 0)) }; // top and bottom of the grip as painted; (0, 0): no picture
    static DRAG: Cell<Option<(i32, i32)>> = const { Cell::new(None) }; // pointer and picture height at the press
    static HOT: Cell<bool> = const { Cell::new(false) };
}

fn file() -> PathBuf { place_file().with_file_name("details-pane-h") }

fn chosen() -> i32 {
    if HEIGHT.get() < 0 { HEIGHT.set(fs::read_to_string(file()).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0).clamp(0, 4000)); }
    HEIGHT.get()
}

/// The picture's height in pixels: `want` (0: the usual one), never past what a picture of `dims` fills at `wide`, nor past `room`.
fn fitted(want: i32, usual: i32, low: i32, wide: i32, room: i32, dims: Option<(u32, u32)>) -> i32 {
    if want == 0 { return usual; }
    let full = dims.map_or(i32::MAX, |(w, h)| (i64::from(wide) * i64::from(h) / i64::from(w.max(1))).clamp(1, i64::from(i32::MAX)) as i32);
    want.max(low).min(full.max(low.min(usual))).min(room.max(low))
}

pub(super) fn height(path: &Path, wide: i32, room: i32) -> i32 {
    fitted(sc(chosen()), (wide * 3 / 4).min(sc(PIC_H_DIP)), sc(LOW_DIP), wide, room - sc(TEXT_DIP), preview_dims(path))
}

/// Called by the painting: where the grip is, and its handle while the pointer is on it.
pub(super) unsafe fn paint_grip(dc: HDC, strip: Option<(i32, i32)>, right: i32) {
    STRIP.set(strip.unwrap_or_default());
    let Some((top, bottom)) = strip else { return };
    let lit = ui::hover_amt(GRIP_KEY, HOT.get() || DRAG.get().is_some());
    if lit < 0.02 { return; }
    let (x, y, wide) = (right / 2, (top + bottom) / 2, sc(12) + (sc(8) as f32 * lit) as i32);
    let tone = if DRAG.get().is_some() { pal().accent } else { ui::mix(pal().bg, pal().text, 0.55) };
    ui::fill(dc, RECT { left: x - wide, top: y - sc(2), right: x + wide, bottom: y + sc(2) }, ui::mix(pal().bg, tone, lit), sc(4));
}

pub(super) fn on_grip(y: i32) -> bool { DRAG.get().is_some() || { let (top, bottom) = STRIP.get(); bottom > 0 && (top - sc(6)..bottom).contains(&y) } }

/// The pointer is over the pane at `y`, or left it (None). True: the grip is being dragged.
pub(super) unsafe fn moved(h: HWND, y: Option<i32>) -> bool {
    if let (Some((from, tall)), Some(y)) = (DRAG.get(), y) {
        let want = (((tall + y - from) as f32 / ui::scale().max(0.01)).round() as i32).clamp(LOW_DIP, 4000);
        if HEIGHT.replace(want) != want { InvalidateRect(h, ptr::null(), 0); }
        return true;
    }
    let hot = y.is_some_and(on_grip);
    if HOT.replace(hot) != hot { InvalidateRect(h, ptr::null(), 0); }
    false
}

/// A press at `y`; true if it took the grip.
pub(super) unsafe fn press(h: HWND, y: i32) -> bool {
    if !on_grip(y) { return false; }
    DRAG.set(Some((y, STRIP.get().0 - sc(16))));
    SetCapture(h);
    InvalidateRect(h, ptr::null(), 0);
    true
}

/// The drag ended: the height is remembered.
pub(super) unsafe fn release(h: HWND) {
    if DRAG.take().is_none() { return; }
    ReleaseCapture();
    save(h);
}

pub(super) unsafe fn usual(h: HWND, y: i32) -> bool {
    if !on_grip(y) { return false; }
    DRAG.set(None);
    HEIGHT.set(0);
    save(h);
    true
}

unsafe fn save(h: HWND) {
    let f = file();
    if HEIGHT.get() > 0 {
        if let Some(d) = f.parent() { let _ = fs::create_dir_all(d); }
        let _ = fs::write(f, HEIGHT.get().to_string());
    } else { let _ = fs::remove_file(f); }
    InvalidateRect(h, ptr::null(), 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_grows_to_what_it_can_fill() {
        let tall = Some((100, 300));
        assert_eq!(fitted(0, 168, 72, 256, 600, tall), 168); // untouched: the usual height
        assert_eq!(fitted(400, 168, 72, 256, 600, tall), 400);
        assert_eq!(fitted(900, 168, 72, 256, 600, tall), 600); // the name stays in the pane
        assert_eq!(fitted(400, 168, 72, 256, 600, Some((200, 100))), 128); // a wide one ends with the pane's width
        assert_eq!(fitted(10, 168, 72, 256, 600, tall), 72);
        assert_eq!(fitted(400, 168, 72, 256, 20, tall), 72); // a very low window
    }
}
