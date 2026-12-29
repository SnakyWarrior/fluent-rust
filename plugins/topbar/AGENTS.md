# topbar

The taskbar replacement. `main.rs` declares modules, Win+X tables, and `main`, while `bar_state.rs`, `layout_state.rs`, `bar_proc.rs`, `bar_timer.rs`, `bar_input.rs`, `bar_click.rs`, and `startup.rs` hold the bar's core state, dispatch, and startup loop; `fly/mod.rs` is the flyouts (Start, Wi-Fi, volume, calendar). Do not start the bar to try a change unless asked: it hides the Windows taskbar. Test with `scripts\check.ps1 -p topbar`.

| File under `src/` | What |
|---|---|
| `agent/` | Claude Code in the island: `topbar --hook` (the client, run by Claude Code with the user's rights) talks to the elevated bar over a named pipe (`pipe.rs`), `event.rs` (pure), `hooks.rs` (settings.json; written only by `topbar --claude-hooks on/off`, never elevated). The card is `island/card.rs`. No answer always means "ask in the terminal". |
| `activate/` | bringing a window to the front, opening and closing apps. |
| `alt_order.rs` | Alt+Tab order for the switcher |
| `anim.rs` | easing, hover and press animation, the bar sliding in and out. |
| `edge.rs` | the pointer at the screen's edge: when the hidden dock comes back or leaves. |
| `app_icon.rs` | The app-icon size rule, kept free of Windows calls so it can be tested on any host. |
| `appmenu/` | the right click menu of a button and moving the bar between monitors. |
| `apps/` | programs, shortcuts, package ids and their icons. |
| `bar_click.rs` | primary bar click dispatch. |
| `bar_input.rs` | mouse, wheel, button drag, and capture handlers for the main bar window. |
| `bar_proc.rs` | main bar window procedure (`wndproc`). |
| `bar_state.rs` | core bar constants, option table, and shared thread-local/atomic state. |
| `bar_timer.rs` | `WM_TIMER` dispatch for the main bar window. |
| `buttons/eject.rs` | "Safely remove hardware": the devices that can go, as a menu. |
| `buttons/` | the window list, the buttons, their order, layout and hit testing. |
| `clip.rs` + `clip/` | Win+Shift+S: interactive snip overlay (`actions.rs`, `capture.rs`, `draw.rs`, `input.rs`, `paint_view.rs`, `text_tool.rs`, `wnd.rs`), Region/Window/Full, inline annotations (Pen/Box/Ellipse/Arrow/Text/Blur/Redact), Pin, Edit, Save, OCR, Copy. Win+Shift+R opens it on Video: the selection is recorded by `rec.rs`. `topbar --clip [video]` opens it without a bar. |
| `clip/ui.rs` | Pure layout, hit-testing, and geometry for the snip overlay (host-tested). |
| `clock.rs` | clock texts, their settings, and the Discord badge. |
| `days.rs` | Days off, moved working days and day names of the calendar flyout, from the user's `%APPDATA%\topbar-days.txt` (format: `docs/calendar-days.md`) |
| `dim/` | optional idle taskbar dimming (`mod.rs`, `state.rs`): smoothstep fade after mouse leaves, reveal on hover/keys/flyouts/menus, paused under fullscreen |
| `discord.rs` | Discord's unread count, read from its window title ("(3) Discord \| Friends"). Under Explorer the app's own ove |
| `emoji.rs` | Win+. / Win+; without Explorer (#581): borderless Windows 11 Fluent emoji & symbol picker. Captures the foregr |
| `emoji/solid.rs` | draws the emoji in colour and keeps their black parts solid on the glass. |
| `emoji/recent.rs` | the emoji used last, saved for the next start of the bar. |
| `emoji/tab.rs`, `emoji/kaomoji.rs` | the three pages (emoji, symbols, kaomoji) and the faces of the third. |
| `emoji/font.rs` | leaves out the emoji that the font of this Windows does not have. |
| `emoji_data.rs` | Generated from Unicode emoji-test.txt (fully-qualified, base emojis). |
| `events.rs` | window events and the keyboard hook helpers. |
| `file_manager.rs` | The old File Explorer shortcut and the default Rust shortcut are aliases only while Rust Explorer handles fold |
| `fit.rs` | how long the bar must be to fit its buttons (pure, tested) |
| `fly/mod.rs` | Own flyouts instead of the stock Windows ones: Start, Wi-Fi, volume, battery, calendar (`state.rs`, `sync.rs`, `layout.rs`, `pos.rs`, `panel.rs`, `open.rs`, `actions.rs`, `actions_panel.rs`, `wheel.rs`, `wnd.rs`, `wnd_mouse.rs`, `wnd_key.rs`). |
| `fly/appicons.rs` | loading icons of the Start list in the background. |
| `fly/cal_keys.rs` | the arrows, PageUp, PageDown and Home in the calendar. |
| `fly/cal_wheel.rs` | the wheel over the month: the month before or after. |
| `fly/calendar.rs` | the month grid and reminders. |
| `fly/cal11.rs` | the calendar of the Windows 11 styles: its measures, folding it to the date alone, and the row with the focus session (`focus.rs` keeps the session and its quiet). |
| `fly/pager.rs` | the pages of the quick settings: two rows of tiles each, their dots and arrows. |
| `fly/rem_rows.rs` | which reminders of the picked day are in view, and the wheel over them. |
| `fly/notes.rs` | the notification rows of the calendar panel in the other styles. |
| `fly/centre.rs` + `fly/centre/` | the notification centre of the Windows 11 styles, a window of its own over the calendar, as wide as a pop-up (`TOAST_WIDTH`); while it shows (`SHOWS`) new notifications slide into it (`look`) and nothing pops up: `list.rs` = rows by app (notes of one title share a card that opens), scroll and the dragged card, `mouse.rs`, `paint.rs`. Look at it with `topbar --preview notes` (made-up ones). |
| `fly/draw.rs` | drawing the flyouts. |
| `fly/hover.rs` | which rows of Start a moving pointer repaints. |
| `fly/menus.rs` | context menus and the output device list. `menus/bar.rs` = the right-click menu of the bar itself, `menus/more.rs` = a row whose choices unfold under it (`MItem::more`, `MItem::part`), in place of a second menu at the side. |
| `fly/menu_keys.rs` | the arrows, Home, End and Enter in a menu. |
| `fly/panel_keys.rs` | the keyboard in the quick settings, Wi-Fi and Bluetooth panels. |
| `fly/project.rs` | Win+P: how the displays work together. |
| `fly/phone.rs` + `fly/phone/` | the phone beside Start in the Windows 11 styles, a window of its own: `card.rs` = what Phone Link writes for Windows' Start (`StartMenuCompanion.json`), `place.rs` = where its parts stand, `paint.rs`. Clicks go to Phone Link; the switch in Settings is Windows' own. |
| `fly/player.rs` + `fly/player/` | what plays now, over quick settings in the Windows 11 styles, a window of its own: the app, the track and three buttons; `cover.rs` = the cover, the app's name and icon, read off the thread. With nothing playing `topbar --preview quick` shows a made-up track. |
| `fly/seek.rs` | the centred Search panel of the Windows 11 styles: Start's window in another mode, with tabs, the best match, groups and a pane for the chosen result; typing in Start gives the same. Drawn by `fly/draw/pages/seek.rs`; the Settings pages it finds are in `fly/start/pages.rs`. |
| `fly/radio/` | Wi-Fi networks, the radio and brightness. |
| `fly/start/` | Start: the app list, groups, search scoring and pins (`mod.rs`, `catalog.rs`, `favorites.rs`, `filter.rs`, `layout.rs`, `loader.rs`, `pins_io.rs`, `start_tests.rs`). `files.rs` = files and folders for the Search panel, asked on a worker: Rust Search when installed, else the Windows index. |
| `fly/start_bar.rs` | the scrollbar of Start's list, in all its layouts. |
| `fly/start_pins_ui/` | Start pinned-page layout, drag-and-drop, open group overlay, inline group rename, and All-apps letter-jump grid (`mod.rs`, `drag.rs`, `drag_drop.rs`, `group.rs`, `layout.rs`, `letters.rs`, `nav.rs`, `rename.rs`). |
| `fly/tiles.rs` | the quick settings tiles, sliders and the media card. |
| `fly/uninstall.rs` | "Uninstall" of Store apps in the right click menu of Start: which packages may go, the question, the removal. |
| `fly/quick_edit.rs` | quick settings being edited: add, remove and move buttons |
| `fullscreen/` | getting out of the way of full screen windows. |
| `gesture.rs` | three-finger touchpad swipes: which gesture a stream of contacts (in mm) is, per direction the bar takes (pure, tested). |
| `geometry.rs` | where the bar and its parts go: sides, floating mode, DPI scaling and widths. |
| `grouping.rs` | Which taskbar buttons windows share. One button per app, but a generic host process (Store apps in Application |
| `hist/` | Win+V without Explorer (#171): the bar listens to the clipboard and keeps the last texts and images copied (`mod.rs`, `clipboard.rs`, `draw.rs`, `layout.rs`, `pack.rs` (images packed without loss, their previews), `panel.rs`, `store.rs`, `wnd.rs`, `hist_tests.rs`). |
| `icon_contrast.rs` | readable variants of tray (badge-aware) and app icons |
| `island/` | the Dynamic Island (`mod.rs`, `draw.rs`, `feed.rs`, `gfx.rs`, `layout.rs`, `tick.rs`, `wnd.rs`): a pill (or a notch hanging from the top edge) in the middle of the top of the primary screen |
| `lang.rs` | the keyboard layout button |
| `launch.rs` | starting our other programs and media keys. `launch/winx.rs` = Win+X in the Windows 11 styles (`topbar --preview winx`). |
| `layout_state.rs` | layout structs, drag/slide state, shell hook helpers, and attention blink state. |
| `link.rs` | Which network icon the bar shows: the connection in use, not just any adapter that happens to be connected. Pu |
| `lowbat.rs` | The low battery notice while Explorer (which shows Windows' own) is not there: once at 15 % and once at 10 % in a discharge |
| `mac/anim.rs` | macOS dock periodic tick and bounce animations. |
| `mac/corner.rs` | macOS dock hot-corner window and window overlap helpers. |
| `mac/draw.rs` | macOS dock paint pass. |
| `mac/icons.rs` | macOS dock GDI+ icon bitmap cache and drawing. |
| `mac/labels.rs` | macOS dock app names, hover labels, and clock text. |
| `mac/mod.rs` | macOS dock sizing, status layout, bell, width animation, and submodule re-exports. |
| `mac/shapes.rs` | macOS dock rounded primitives and vector glyphs. |
| `mac/system.rs` | macOS dock welcome page, user avatar, DIB helper, and update-aware power actions. |
| `notif.rs` | The notifications under the calendar (#126): Windows keeps them, UserNotificationListener reads and dismisses `notif/when.rs` = the age shown on a card, `notif/stamp.rs` = what tells a new list from the old one, `notif/theirs.rs` = Windows' own pop-ups beside Explorer: hidden for ours, those with buttons lifted off the bar. |
| `options.rs` | the settings files and use counters. |
| `paint/` | drawing the bar (`mod.rs`, `bar.rs`, `row.rs` = Start and the app buttons, `motion.rs` = how they grow, hop, shrink and glide in the Windows 11 styles (look at it with `topbar --preview bar`, the highlights with `bar-hover`), `icons.rs`, `logo.rs`, `side_clock.rs`, `speaker.rs` = the volume sign whose waves move, `surface.rs`, `vertical.rs`, `paint_tests.rs`). |
| `pinmatch.rs` | Which pin a window belongs to: the rule that puts a window on a pinned button, kept apart from the Win32 code |
| `pins.rs` | pinned apps: load, pin, unpin, drop a file on the bar. |
| `placement/` | the work area and how windows fit around the bar. |
| `popups.rs` + `popups/` | the small flyout popup and the hover tooltips (`bright_osd.rs`, `desk_osd.rs`, `fly_wnd.rs`, `notice.rs`, `notice_draw.rs`, `overflow.rs`, `tip_wnd.rs`, `vol_osd.rs`, `osd_move.rs` = how the volume pill rises and sinks; look at it with `topbar --preview osd`). `toast.rs`, `toast/drag.rs` and `toast_draw.rs` = a new notification, as Windows 11 slides it in; it can be dragged away. |
| `power.rs` | the power button, its menus and the keys in front of the pins. |
| `preview_material.rs` | Per-pixel background for the two window preview popups. A normal DWM window, rather than a layered window, kee |
| `progress.rs` | an app's progress on its button (ITaskbarList3), drawn over the icon's lower edge; in the Windows 11 styles under the icon, in place of the running mark (`line`, called by `paint::app_mark`). |
| `ptp.rs` | a precision touchpad's HID reports put together into frames of contacts in mm (pure, tested). |
| `quick/` | the quick settings states and switches; `source.rs`: the window of the player whose track the island shows |
| `quiet.rs` | "Do not disturb": the switch `common::quiet` (Windows' own) as the bar sees it, read again every second. Ask `quiet::on()` before showing anything the user did not ask for. |
| `rec.rs` | screen recording: the session, its frame and the small window with the time, Pause and Stop. Recording tests need an unlocked desktop: `cargo test -p topbar --bin topbar recording_ -- --ignored --test-threads 1` |
| `rec/gpu.rs` | the pictures through Desktop Duplication, all on the graphics card (a 4K screen is too slow through GDI, the fallback in `rec.rs`) |
| `rec/mp4.rs` | the MP4 file through Media Foundation (its DLLs are loaded by hand: "N" editions have none) |
| `rec/plan.rs` | sizes, bit rate, clock, filling silence, mixing the two sounds, where the small window goes (pure, tested) |
| `rec/sound.rs` | what the computer plays (WASAPI loopback) and, when it is switched on, the default microphone |
| `rem.rs` | Reminders of the calendar flyout: added for a day with "HH:MM text", kept in `%APPDATA%\topbar-reminders.txt`; `rem/text.rs`: a reminder as a line of the file; `rem/time.rs`: the time it starts with; `rem/repeat.rs`: the days a repeating one falls on and its next time |
| `run/` | the keyboard hook and the Win-key shortcuts (`mod.rs`, `desktops.rs`, `hook.rs`, `hook_match.rs`, `hook_shortcuts.rs`, `synth.rs`, `run_tests.rs`) |
| `second/` | a bar on every other monitor (#124), like Windows 11's (`mod.rs`, `dock.rs`, `dock_anim.rs`, `dock_mouse.rs`, and `notch.rs`: the Oxid dock there, `draw.rs`, `layout.rs`, `monitors.rs`, `wnd.rs`, `second_tests.rs`). |
| `run/` | the keyboard hook and the Win-key shortcuts (`mod.rs`, `desktops.rs`, `hook.rs`, `hook_match.rs`, `hook_shortcuts.rs`, `synth.rs`, `run_tests.rs`) |
| `second/` | a bar on every other monitor (#124), like Windows 11's (`mod.rs`, `dock.rs`, `dock_anim.rs`, `dock_mouse.rs`, and `notch.rs`: the Oxid dock there, `own.rs`: the settings one has of its own, `draw.rs`, `layout.rs`, `monitors.rs`, `search.rs`, `wnd.rs`, `second_tests.rs`). |
| `settings/` | the bar's settings window (the gear, "Bar settings" in the bar's right-click menu): sections on the left, the |
| `shared.rs` | shared helpers. Start threads with its `spawn` / `spawn_one`: `std::thread::spawn` ends the bar when Windows is out of memory. |
| `shot/` | PrtSc screenshots without Explorer |
| `slider.rs` | The quick-panel sliders' arithmetic, on its own so the rules can be tested without Windows. / The brightness a |
| `snap/` | snapping, sticking and tiling windows. `picker.rs` = the snap layouts (Win+Z; also under a maximize button, beside Explorer only while its own are off), `assist.rs` = the choice of the next window after a snap, `zones.rs` = their places (from Rusty Windows, see `docs/licenses`); look at them with `topbar --preview snap\|assist`. |
| `tiler/` | automatic tiling while switched on (Win+Alt+Y): `layout.rs` (geometry) and `store.rs` (the saved file) are pure, `places.rs` which window goes where, `windows.rs` is the Win32 side, `actions.rs` the keys and drags, `anim.rs` its own thread that glides windows (Hyprland's curve; off with Windows' animation effects), `ring.rs` the gradient ring around the tile in front, `mod.rs` the state and layout. Synced from `refresh_buttons`; puts every window back when switched off or the bar closes. `%APPDATA%\topbar-tiler.txt` keeps the switch, layout and places from before tiling. |
| `snip.rs` | which capture hotkey the bar takes for itself |
| `start_pins/` | Start menu Pinned Start Apps and Pinned Groups: pure data model, persistence, and drop-zone math (tested on the host). |
| `startup.rs` | process startup, CLI modes (`--restore`, `--shot`, `--clip`, `--preview`), and main message loop. |
| `start_program.rs` | the program that Start and the Win key open instead of our Start (a setting). |
| `status/` | volume, battery, network and other status readings |
| `swipes.rs` | Windows' own three-finger swipe setting and the directions the bar takes over from Explorer; the backup file and how a run that was killed is recovered (pure, tested). |
| `switcher.rs` | the Alt+Tab grid. `switcher/tasks.rs` = Task View (Win+Tab): the same grid over the whole work area, with the virtual desktops along its foot. The Windows 11 styles have the cards of `thumbs/deck.rs`. Look at them with `topbar --preview alttab` and `tasks`. |
| `keyboard.rs` | the keyboard on the screen; it never takes the focus. |
| `magnify.rs` | the magnifier: Win+Plus, Win+Minus, Win+Esc and its small window. |
| `system_theme.rs` | syncs Windows `SystemUsesLightTheme` with the bar theme and restores it on exit. |
| `taskbar.rs` | hiding the stock Windows taskbar and bringing it back. |
| `thumbs/` | window cards with live DWM previews for Alt+Tab and app-button hover (#92) (`mod.rs`, `cards.rs`, `deck.rs` = the cards of Alt+Tab and Task View in the Windows 11 styles, each with the shape of its window, `icons.rs`, `preview_click.rs`, `preview_draw.rs`, `preview_move.rs` = how the previews come, glide to the next app and go (`topbar --preview previews`), `preview_state.rs`, `preview_wnd.rs`, `thumbs_tests.rs`). |
| `touchpad/` | the swipes taken over from Explorer (`mod.rs`, `setting.rs`, `input.rs`): while the bar runs it sets those directions to "Nothing" in Windows' setting and tells Explorer (its settings cache, as Settings does), the user's values come back on exit / `--restore`; Raw Input, frames, acting on a swipe. `live_swipe_setting` (ignored; two tests, one with a hidden window in the bar's place) tests the close, kill and restore paths against the real registry and Explorer. |
| `tray/appbar.rs` | third-party AppBar registry, `APPBARDATAV2` wire handling, and work-area stacking when Explorer is absent (#2706). |
| `tray/hover.rs` | tray icon hover tooltip state and delayed refresh. |
| `tray/mod.rs` | the tray host window lifecycle and Explorer watcher (`msg`, `proc`, `order`, `hover` submodules). |
| `tray/msg.rs` | `Shell_NotifyIcon` tray icon message parsing and updates. |
| `tray/order.rs` | tray icon clicks, bar vs overflow ordering, and persisted overflow order. |
| `tray/proc.rs` | tray host window procedure, appbar queries, and icon bounds. |
| `tray_icon.rs` | The rule for a tray icon update (NIF_ICON), kept free of Windows types so it can be tested on any host. |
| `week.rs` | the week number of a date by the region's rule (pure, tested) |
| `widgets/net.rs` | the network speed: adapter counters read on a worker. |
| `widgets.rs` | widgets: the built-in processor and memory ones (#205) and the mods'. The `widget` blocks of the mods run in r |
| `wmi.rs` | WMI over COM: what used to be a PowerShell `Get-CimInstance` (~0.5 s and a new process per call). / Connects t |
| `workarea.rs` | The strip the bar reserves on a monitor: pure geometry, kept apart from the Win32 code so it also compiles and |
