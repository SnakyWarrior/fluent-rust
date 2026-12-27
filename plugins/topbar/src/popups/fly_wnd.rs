//! Tray overflow flyout window procedure.

use super::*;
use super::overflow::*;
use super::vol_osd::hint_font;

/// Whether the tray flyout is open; one that fades away is not.
pub(crate) unsafe fn tray_open() -> bool {
    let w = TRAYFLY.get();
    !w.is_null() && IsWindowVisible(w) != 0 && TF_OUT.get().0 == 0
}

pub(crate) unsafe fn tray_flyout_on_primary() -> bool {
    tray_open() && FLY_OVER.get().0.is_null()
}

pub(crate) unsafe fn tray_flyout_on_bar(bar: HWND) -> bool {
    !bar.is_null() && tray_open() && FLY_OVER.get().0 == bar
}

/// Closes the flyout: it sinks back to the bar and fades, the way it came.
pub(super) unsafe fn hide_tray_flyout(window: HWND) {
    if TF_OUT.get().0 != 0 { return; }
    let prev_bar = FLY_OVER.replace((null_mut(), 0)).0;
    cancel_fly_press(window);
    tray::hover::leave(window);
    FHOT.set(-1);
    TRAY_MENU_OWNER.set(0);
    TRAY_MENU_UNTIL.set(0);
    KillTimer(window, 1);
    if winrust_common::motion::enabled() && GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_LAYERED != 0 {
        TF_OUT.set((now_ms(), tf_progress(0)));
        winrust_common::frames::next(window, 1);
    } else {
        ShowWindow(window, SW_HIDE);
    }
    if prev_bar.is_null() { crate::fullscreen::keep_bar_awake(); } else { crate::second::keep_bar_awake(prev_bar); }
    let bar = BAR.load(Relaxed) as HWND;
    if !bar.is_null() {
        InvalidateRect(bar, null(), 0); // the bar's chevron turns with it
        second::invalidate();
    }
}

unsafe fn is_hidden_explorer_taskbar(w: HWND) -> bool {
    if IsWindowVisible(w) != 0 { return false; }
    let mut cls = [0u16; 32];
    let n = GetClassNameW(w, cls.as_mut_ptr(), cls.len() as i32).max(0) as usize;
    matches!(String::from_utf16_lossy(&cls[..n]).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

pub(crate) unsafe fn tray_foreground_changed(window: HWND, pid: u32) {
    let flyout = TRAYFLY.get();
    if window.is_null() { return; }
    // some apps show their tray menu from a helper process, not the one that owns the icon (#1001)
    let grace = pid != 0 && window != flyout && now_ms() < TRAY_MENU_UNTIL.get();
    if grace {
        TRAY_MENU_UNTIL.set(0);
        TRAY_MENU_OWNER.set(pid);
        return;
    }
    let own_chrome = window == BAR.load(Relaxed) as HWND || second::is_bar(window) || window == HOST.get() || window == TIPWND.get() || window == thumbs::PVWND.get();
    let same_owner = pid != 0 && pid == TRAY_MENU_OWNER.get();
    if fullscreen::should_dismiss_tray_flyout(tray_open(), window == flyout, own_chrome, is_hidden_explorer_taskbar(window), grace, same_owner) {
        hide_tray_flyout(flyout);
    }
}

pub(crate) unsafe extern "system" fn fly_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == winrust_common::fg::WM_FORCE {
        winrust_common::fg::take_foreground(hwnd);
        return 0;
    }
    if matches!(msg, WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE) && IsWindowVisible(hwnd) != 0 {
        fly_refresh();
    }
    if TF_OUT.get().0 != 0 && matches!(msg, WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_KEYDOWN) { return 0; } // it is leaving
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let wdc = BeginPaint(hwnd, &mut ps);
            let mut r: RECT = zeroed();
            GetClientRect(hwnd, &mut r);
            // drawn off screen first: painting every animation frame straight to the window flickered (#199)
            let (dc, bmp) = (CreateCompatibleDC(wdc), CreateCompatibleBitmap(wdc, r.right, r.bottom));
            let screen_bmp = SelectObject(dc, bmp);
            let inner = RECT { left: 1, top: 1, right: r.right - 1, bottom: r.bottom - 1 };
            material::ground(dc, r, pal().line, fly_px(12));
            crate::paint::atmosphere::paper(dc, inner, fly_px(12));
            let over = over_idx();
            let cols = fly_cols(over.len());
            let f = hint_font(fly_px(12));
            let of = SelectObject(dc, f);
            SetBkMode(dc, TRANSPARENT as i32);
            let tip = fly_hint(over.is_empty());
            TAPPS.with_borrow(|t| {
                for (n, &ix) in over.iter().enumerate() {
                    let ti = &t[ix];
                    let (x, y) = (fly_px(8) + (n % cols) as i32 * fly_px(FCELL), fly_px(8) + (n / cols) as i32 * fly_px(FCELL));
                    if FHOT.get() == n as i32 {
                        fill(dc, RECT { left: x, top: y, right: x + fly_px(FCELL), bottom: y + fly_px(FCELL) }, tray::hover::color(), fly_px(6));
                    }
                    if !ti.icon.is_null() {
                        // 16 logical px, the small-icon size apps make theirs for: any other size gets resampled and blurs
                        let r = tray::overflow_icon_bounds(n, cols);
                        let size = r.right - r.left;
                        icon_contrast::draw_tray(dc, r.left, r.top, ti.icon, size);
                        tray_attention(dc, ix, r.left, r.top, size);
                    }
                }
            });
            // the same footer band fly_size measured the hint wrapped into: below the icon grid (plus its pad gap), above the bottom pad (#677)
            let tr = if over.is_empty() {
                RECT { left: fly_px(10), top: fly_px(4), right: r.right - fly_px(10), bottom: r.bottom - fly_px(4) }
            } else {
                RECT { left: fly_px(10), top: fly_px(8) + over.len().div_ceil(cols) as i32 * fly_px(FCELL) + fly_px(8), right: r.right - fly_px(10), bottom: r.bottom - fly_px(4) }
            };
            winrust_common::dwrite::draw_text(dc, tip, tr, pal().dim, DT_LEFT | DT_NOPREFIX | DT_WORDBREAK);
            SelectObject(dc, of);
            DeleteObject(f);
            material::show(hwnd, wdc, dc, r);
            SelectObject(dc, screen_bmp);
            DeleteObject(bmp);
            DeleteDC(dc);
            EndPaint(hwnd, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_MOUSEMOVE => {
            let n = fly_cell_at(lp, over_idx().len());
            let dragging = if let Some(mut press) = FLY_PRESS.get() {
                press.dragged = press.moved(lp);
                FLY_PRESS.set(Some(press));
                true
            } else {
                let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                TrackMouseEvent(&mut tme);
                false
            };
            if FHOT.replace(n) != n {
                tray::hover::leave(hwnd);
                if n >= 0 && !dragging {
                    let icons = over_idx();
                    let cell = tray::overflow_icon_bounds(n as usize, icons.len().min(6));
                    tray::hover::start(hwnd, icons.get(n as usize).copied(), NONE, cell);
                }
                InvalidateRect(hwnd, null(), 0);
            } else if !dragging { tray::hover::moved(hwnd); }
            0
        }
        WM_MOUSELEAVE => {
            tray::hover::leave(hwnd);
            FHOT.set(-1);
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => { cancel_fly_press(hwnd); 0 }
        WM_LBUTTONUP => {
            if let Some(press) = FLY_PRESS.take() { release_fly_press(hwnd, lp, press); }
            0
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            tray::hover::leave(hwnd);
            cancel_fly_press(hwnd);
            let hidden = over_idx();
            let cell = hidden.get(fly_cell_at(lp, hidden.len()) as usize).copied();
            if cell.is_none() && msg == WM_RBUTTONDOWN {
                hide_tray_flyout(hwnd);
                choose_shown();
                return 0;
            }
            if let Some(i) = cell {
                let (owner, cb, ver, key) = TAPPS.with_borrow(|icons| {
                    let t = &icons[i]; ((t.hwnd, t.uid, t.guid), t.cb, t.ver, t.key.clone())
                });
                // middle-click, or Ctrl+left for touchpads without a middle button
                if msg == WM_MBUTTONDOWN || (msg == WM_LBUTTONDOWN && GetAsyncKeyState(VK_CONTROL as i32) < 0) {
                    toggle_shown(&key);
                    fly_refresh();
                } else if msg == WM_LBUTTONDOWN {
                    TRAY_MENU_OWNER.set(0);
                    TRAY_MENU_UNTIL.set(0);
                    SetCapture(hwnd);
                    FLY_PRESS.set(Some(FlyPress { owner, origin: lp, dragged: false }));
                } else {
                    let mut pid = 0;
                    GetWindowThreadProcessId(owner.0, &mut pid);
                    TRAY_MENU_OWNER.set(pid);
                    TRAY_MENU_UNTIL.set(now_ms() + 700);
                    tray_click((owner.0, owner.1, cb, ver), false);
                }
            }
            0
        }
        WM_KEYDOWN if wp == VK_ESCAPE as usize => {
            hide_tray_flyout(hwnd);
            0
        }
        WM_TIMER => {
            let (_, x, y) = TF_ANIM.get();
            let (out, was) = TF_OUT.get();
            let gone = if out == 0 { 0.0 } else { (now_ms().saturating_sub(out) as f32 / winrust_common::style::FAST).min(1.0) };
            let e = if out == 0 { tf_progress(0) } else { was * (1.0 - gone) };
            SetLayeredWindowAttributes(hwnd, 0, crate::paint::atmosphere::fade(e), LWA_ALPHA);
            SetWindowPos(hwnd, null_mut(), x, y + tf_slide(e), 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            if out != 0 {
                if gone < 1.0 { winrust_common::frames::next(hwnd, 1); } else { KillTimer(hwnd, 1); TF_OUT.set((0, 0.0)); ShowWindow(hwnd, SW_HIDE); }
                return 0;
            }
            InvalidateRect(hwnd, null(), 0);
            if e >= 1.0 {
                KillTimer(hwnd, 1);
            } else {
                winrust_common::frames::next(hwnd, 1);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

