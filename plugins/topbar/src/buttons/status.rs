use super::*;

pub(crate) unsafe fn win_meta(w: HWND) -> (String, HICON) {
    let mut pid = 0u32;
    GetWindowThreadProcessId(w, &mut pid);
    let now = now_ms();
    if let Some(v) = META.with_borrow(|m| m.get(&(w as usize)).filter(|e| e.0 == pid && now.saturating_sub(e.1) < META_TTL).map(|e| (e.2.clone(), e.3))) {
        return v;
    }
    let aumid = match win_aumid(w) {
        id if !id.is_empty() => id,
        id if is_app_frame(&exe_of(w)) => store_frame_aumid(w, "").map_or(id, |s| s.to_lowercase()),
        id => id,
    };
    let v = (aumid.clone(), win_icon(w, &aumid));
    META.with_borrow_mut(|m| {
        if m.len() > 512 {
            m.clear(); // closed windows never leave on their own
            mac::forget_icons();
        }
        m.insert(w as usize, (pid, now, v.0.clone(), v.1));
    });
    v
}

/// A minimized window that Windows left as a caption stub on the desktop (it sits at the bottom left with its restore /
/// maximize / close buttons) goes off screen, as explorer's taskbar would have done. Restoring it is unaffected.
unsafe fn hide_stub(w: HWND) {
    let mut r: RECT = zeroed();
    if IsIconic(w) != 0 && GetWindowRect(w, &mut r) != 0 && r.left > -30000 {
        SetWindowPos(w, null_mut(), -32000, -32000, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
    }
}

/// Whether this status tick should broadcast TaskbarCreated so apps re-register their tray icons. A tray that already
/// has some icons is not complete: at logon the system's own icons arrive at once while the apps started before the bar
/// kept theirs in Explorer's hidden tray, so the ask must not stop at the first icon (#552).
pub(crate) fn announce_due(tick: u32, icons: usize) -> bool {
    matches!(tick, 2 | 6 | 14 | 26 | 42 | 58) || (tick >= 60 && icons == 0 && tick % 60 == 2)
}

pub(crate) fn refresh() {
    refresh_windows();
    refresh_status();
}

/// The buttons: on window events (win_event) and every few seconds as a safety net.
pub(crate) fn refresh_windows() {
    refresh_buttons();
    BTNS.with_borrow(|b| b.iter().flat_map(|b| &b.wins).for_each(|&w| unsafe { hide_stub(w); fit_normal(w); fit_restored(w); mac::fit_app(w) }));
}

/// Whether this 1 s status tick should poll the volume worker (always at startup, every 3 s while visible/active).
pub(crate) fn should_poll_volume(tick: u32, hidden: bool, fly_open: bool, island_alert: bool) -> bool {
    tick == 0 || ((!hidden || fly_open || island_alert) && tick.is_multiple_of(3))
}

/// Whether this 1 s status tick should poll Wi-Fi/network state (always at startup, every 6 s while visible/active).
pub(crate) fn should_poll_wifi(tick: u32, hidden: bool, fly_open: bool) -> bool {
    tick == 0 || ((!hidden || fly_open) && tick.is_multiple_of(6))
}

/// Whether this 1 s status tick should query the power overlay scheme (only on battery-equipped machines, every 5 s).
pub(crate) fn should_poll_power_overlay(tick: u32, has_battery: bool, battery_saver_flag: bool) -> bool {
    has_battery && !battery_saver_flag && tick.is_multiple_of(5)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PowerAction { None, Battery, Resume }

pub(crate) fn power_broadcast_action(wp: WPARAM) -> PowerAction {
    match wp {
        0x000A => PowerAction::Battery, // PBT_APMPOWERSTATUSCHANGE
        0x0007 | 0x0012 => PowerAction::Resume, // PBT_APMRESUMESUSPEND | PBT_APMRESUMEAUTOMATIC
        _ => PowerAction::None,
    }
}

/// Handles `WM_POWERBROADCAST` on the bar window: refreshes battery immediately and re-syncs fullscreen/work-area on resume.
pub(crate) unsafe fn on_power_broadcast(hwnd: HWND, wp: WPARAM) -> bool {
    let act = power_broadcast_action(wp);
    if act == PowerAction::None { return false; }
    refresh_battery(true);
    repaint_if_changed(hwnd, false);
    if matches!(fly::open_kind(), Some(fly::Kind::Quick)) { fly::invalidate(); }
    if act == PowerAction::Resume { reset_drift_gate(); fs_update(hwnd); }
    true
}

/// Reads current battery percentage, AC status, charging flag, and battery saver state from Windows.
pub(crate) unsafe fn refresh_battery(poll_overlay: bool) {
    let mut p: SYSTEM_POWER_STATUS = zeroed();
    let ok = GetSystemPowerStatus(&mut p) != 0 && p.BatteryFlag & 128 == 0 && p.BatteryLifePercent <= 100;
    BAT.set(if ok { (p.BatteryLifePercent as i32, p.ACLineStatus == 1) } else { (-1, false) });
    CHARGING.store(ok && p.BatteryFlag & 8 != 0, Relaxed);
    let os_saver = ok && p.SystemStatusFlag == 1;
    if os_saver {
        SAVER.store(true, Relaxed);
    } else if !ok {
        SAVER.store(false, Relaxed);
    } else if poll_overlay {
        SAVER.store(winrust_common::power_mode::chosen() == Some(winrust_common::power_mode::Mode::Efficiency), Relaxed);
    }
}

/// Everything polled once a second: battery, volume, wifi, explorer, dead tray icons.
pub(crate) fn refresh_status() {
    let n = TICK.get();
    TICK.set(n + 1);
    unsafe { quiet::reload() }; // Windows turns it too, and tells nobody
    unsafe { focus::tick() };
    if !quiet::on() {
        rem::check(); // a reminder that fell due pops up; with "Do not disturb" on it waits
    }
    devbat::start();
    unsafe {
        shelf::update(); // the notch's clock and apps
        second::notches();
        shelf::retop();
        refresh_battery(should_poll_power_overlay(n, true, false));
        let fly_open = fly::any_open();
        if should_poll_volume(n, opt(Opt::NoSound) != 0, fly_open, island::alerting()) {
            poll_volume();
        }
        let up = !find_other("Shell_TrayWnd").is_null();
        // asked again only for a new shell window: it walks the process list
        thread_local!(static SHELL: Cell<usize> = const { Cell::new(usize::MAX) });
        let shell = GetShellWindow() as usize;
        if SHELL.replace(shell) != shell {
            SHELL_EXPLORER.store(winrust_common::settings::explorer_shell(), Relaxed);
        }
        THEIR_PANELS.store(up && !fluent(), Relaxed);
        let was = EXPLORER_UP.swap(up, Relaxed);
        if was != up || n == 1 { rest_on_maximize(); }
        // it can come and go between two of these looks while the bar starts: then `place` still has its answer
        if (was || placement::ASKED_EXPLORER.get()) && !up {
            place(BAR.load(Relaxed) as HWND); // Explorer (started for Settings) is gone and took the reserved strip with it
            // icons that apps put into Explorer's (hidden) tray went with it: ask every app to register again, now with us.
            // The empty-tray check below misses this when some icons already reached the bar.
            announce();
        }
        if n % 4 == 1 {
            let pop = !up && opt(Opt::NoToasts) == 0; // Explorer shows the pop-ups itself when it is there (#223)
            if n == 1 && up && fluent() { notif::poll(false); } // what is there already is no news when Windows' first one comes
            if pop || mac_dock() && i18n::style::glass_cfg().bell {
                notif::poll(pop); // the dock's bell counts the list either way
            }
        }
        lowbat::check(up);
        // Back off during startup, then retry once a minute only if the tray is empty.
        if announce_due(n, TAPPS.with_borrow(|t| t.len())) {
            announce();
        }
        if should_poll_wifi(n, opt(Opt::NoNet) != 0, fly_open) { read_wifi() } else { show_wifi() }
        refresh_discord();
    }
    unsafe {
        // icons of apps that died without NIM_DELETE
        let gone = TAPPS.with_borrow_mut(|t| {
            let n = t.len();
            t.retain(|x| {
                let alive = IsWindow(x.hwnd) != 0;
                if !alive {
                    DestroyIcon(x.icon);
                }
                alive
            });
            t.len() != n
        });
        if gone {
            fly_refresh(); // the open overflow flyout kept drawing the dead icon until the pointer moved over it (#737)
        }
        soda_music::poll(); // place the player before syncing the fallback tray inset
        sync_host(); // kept in front of explorer's Shell_TrayWnd, over the bar
    }
    if n % 15 == 7 {
        prune_eject_icons(); // sweep leftovers from missed NIM_DELETE / pre-startup unplug events
    }
}

/// Whether this tray icon is Windows' Safely Remove Hardware icon: hotplug.dll registers it from a window of class
/// "HotPlugClass", which is the same in every language, unlike its tooltip.
fn is_hotplug_window(hwnd: HWND) -> bool {
    let mut buf = [0u16; 64];
    let n = if hwnd.is_null() { 0 } else { unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) } };
    n > 0 && is_hotplug_class(&String::from_utf16_lossy(&buf[..n as usize]))
}

fn is_hotplug_class(class: &str) -> bool {
    class.eq_ignore_ascii_case("HotPlugClass")
}

/// Removes a leftover Safely Remove Hardware tray icon once no removable device is plugged in any more. Explorer's
/// icon often lives on a long-lived hidden window: IsWindow stays true after unplugging even though Explorer never
/// sent NIM_DELETE, so the icon lingered forever (#usb-eject). Also invoked by the bar's WM_DEVICECHANGE timer.
pub(crate) fn prune_eject_icons() {
    // Avoid walking every PnP device via SetupDiGetClassDevsW when no Safely Remove tray icon is present.
    if !TAPPS.with_borrow(|t| t.iter().any(|x| is_hotplug_window(x.hwnd))) {
        return;
    }
    if super::eject::devices().is_none_or(|d| !d.is_empty()) {
        return;
    }
    unsafe {
        let removed = TAPPS.with_borrow_mut(|t| {
            let n = t.len();
            t.retain(|x| {
                if is_hotplug_window(x.hwnd) {
                    DestroyIcon(x.icon);
                    false
                } else {
                    true
                }
            });
            t.len() != n
        });
        if removed {
            fly_refresh();
            InvalidateRect(BAR.load(Relaxed) as HWND, std::ptr::null(), 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_hotplug_class_is_removed_not_any_tooltip_text() {
        assert!(is_hotplug_class("HotPlugClass"));
        assert!(is_hotplug_class("hotplugclass"));
        assert!(!is_hotplug_class("Safely Remove Hardware and Eject Media"));
        assert!(!is_hotplug_class(""));
        assert!(!is_hotplug_window(std::ptr::null_mut()));
    }

    #[test]
    fn status_polling_gates_respect_hidden_widgets_and_cadence() {
        // Volume: tick 0 seeds state; hidden widgets skip idle polls unless a flyout or island alert is active.
        assert!(should_poll_volume(0, true, false, false));
        assert!(!should_poll_volume(3, true, false, false));
        assert!(should_poll_volume(3, true, true, false));
        assert!(should_poll_volume(3, true, false, true));
        assert!(should_poll_volume(3, false, false, false));
        assert!(!should_poll_volume(1, false, false, false));
        assert!(!should_poll_volume(2, false, false, false));
        assert!(should_poll_volume(6, false, false, false));

        // Wi-Fi: tick 0 seeds state; polls every 6 s when visible or flyout open, skipped when hidden & idle.
        assert!(should_poll_wifi(0, true, false));
        assert!(!should_poll_wifi(6, true, false));
        assert!(should_poll_wifi(6, true, true));
        assert!(should_poll_wifi(6, false, false));
        assert!(!should_poll_wifi(3, false, false));

        // Power overlay: skipped on desktops without a battery or when OS battery saver is already active.
        assert!(!should_poll_power_overlay(0, false, false));
        assert!(!should_poll_power_overlay(5, false, false));
        assert!(!should_poll_power_overlay(0, true, true));
        assert!(!should_poll_power_overlay(5, true, true));
        assert!(should_poll_power_overlay(0, true, false));
        assert!(!should_poll_power_overlay(1, true, false));
        assert!(should_poll_power_overlay(5, true, false));
    }

    #[test]
    fn power_broadcast_refreshes_battery_and_handles_resume() {
        assert_eq!(power_broadcast_action(0x000A), PowerAction::Battery); // PBT_APMPOWERSTATUSCHANGE
        assert_eq!(power_broadcast_action(0x0007), PowerAction::Resume); // PBT_APMRESUMESUSPEND
        assert_eq!(power_broadcast_action(0x0012), PowerAction::Resume); // PBT_APMRESUMEAUTOMATIC
        assert_eq!(power_broadcast_action(0x0004), PowerAction::None); // PBT_APMSUSPEND
        assert_eq!(power_broadcast_action(0x8013), PowerAction::None); // PBT_POWERSETTINGCHANGE
    }
}
