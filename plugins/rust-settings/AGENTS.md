# rust-settings

Settings app: Win+I and the bar menus open it instead of Windows Settings (so it works without Explorer). Test with
`scripts\check.ps1 -p rust-settings`; look at it with `scripts\shot-window.ps1 rust-settings out.png`.
It changes real system state (display mode, volume, Wi-Fi, services): run it only for a safe look, not to try risky pages.

The window is `main.rs` (module wiring and entry) plus `types.rs`, `state.rs`, `wndproc.rs`, and feature modules that use
documented Win32 or WinRT calls only: no `reg.exe`, no shell, no strings run as commands.

| File or directory under `src/` | What |
|---|---|
| `main.rs`, `types.rs`, `state.rs`, `wndproc.rs`, `events.rs` | entry point and CLI helpers; shared UI/command types; `App` state and constants; main window procedure and its longer arms |
| `rows/` (`mod`, `app_meta`, `devices`, `system`, `pages`, `winrust_updates`, `winrust_apply`) | row builders for every page and WinRust updater status/apply rows |
| `groups/` (`mod`, `names`, `personal`, `system`, `apps`, `privacy`, `hubs`) | the groups of Windows 11's Settings: which page is in which, the pages that only lead on, and the rows of the pages Windows has and WinRust had not |
| `groups/more.rs`, `groups/names.rs` | the pages that are only settings of Windows, one line each: words that open it, name, line, icon, the page above, its rows; the names of the others |
| `groups/frames.rs`, `folds.rs` | which rows of the hardware pages stand together and in what order, as in Windows; the cards that open and close, the related links and help at the end of a page |
| `groups/` (`background`, `contrast`, `ask`, `see`, `hear`, `clock`, `machines`, `people`) | background and lock screen, contrast themes, a color the user picks, vision, hearing, time and region, printers and fonts, accounts, recovery and games |
| `groups/orders.rs`, `groups/forms.rs` | what the elevated copy does with a word given to it (`--order <name> <text>`), a fixed list that checks every word again; the small windows that ask for text or a choice |
| `groups/` (`devices`, `reach`, `repair`, `signin`, `users`, `photo`, `programs`, `tongues`, `links`, `parts`) | cameras, touchpad and pen; Remote Desktop and projecting; troubleshooting and drives; sign-in options, mail, family, backup, work; a new user and passwords; the picture of the account; optional features, apps for websites, graphics, folders of new files; languages, typing and voices; VPN connections and printers; the parts of Windows' shell that can be turned off |
| `groups/` (`pointers`, `sounds`, `key_help`, `buttons`, `sense`, `nearby`, `known`, `formats`, `devs`, `attached`), `draw/pointer.rs` | schemes and pictures of the mouse pointers, the sounds of events, what sticky, filter, toggle and mouse keys have inside, power and sleep buttons, Storage Sense, Nearby sharing, remembered Wi-Fi and the network's kind, numbers and the time server, terminal/sudo/PowerShell and About, devices on a cable; the picture of a pointer on its row |
| `groups/consoles.rs` | the tools that manage Windows (page Windows Tools, and each where one looks for it); what System Information says, on About |
| `groups/admin.rs`, `groups/slow.rs` | the settings of the whole PC, changed by an elevated copy (`--admin <name> <number>`); what is read in a thread, and the names of apps |
| `knobs.rs`, `themes.rs`, `glyphs.rs` | settings that are one Windows parameter (drop-downs, switches); Windows' themes and accent colours; the icon of a row |
| `overview/` (`mod`, `layout`, `state`, `paint`) | Home: the PC, its network and last update check, settings used often, Windows' themes; what is slow to read, its pictures too (`draw::picture_soon`), comes from a thread |
| `sidebar.rs`, `chrome.rs` | the account, the groups and the search in the title bar; the window's own caption buttons and scroll thumb |
| `glass/` (`mod`, `back`), `fx.rs`, `frame.rs` | cards, sliders and switches, the backdrop behind them; animations and their pacing |
| `draw/` (`mod`, `paint`, `ink`, `rows`, `values`, `popups`, `cache`, `video`) | colours (`theme`) and shapes, one frame, its texts, page rows, their cached values, bottom bar and open list, GDI caches |
| `draw/sizing.rs` | while the window is being sized the pictures of the last size are stretched; new ones are made once it stands still |
| `draw/inside.rs`, `draw/pictures.rs` | what only cards have (buttons, links, the last pictures, the little screen); the display arrangement and the style gallery |
| `bright.rs` | brightness of the selected display (its own panel, or DDC/CI for a monitor on a cable) |
| `handlers.rs`, `input/` (`mod`, `nav`, `commands`, `font`) | window-procedure helpers; clicks, navigation, command dispatch, and the choice of the font |
| `labels/` (`mod`, `picker`), `pick_keys.rs`, `prompts.rs`, `fields.rs` | formatted values, `ms-settings:` routing, and dropdown picker; its keys; text prompt and Wi-Fi dialogs; the text fields' key handling |
| `find.rs` | what the sidebar's search finds: rows by the labels the pages have in memory; opens a result's page with the row in view and marked |
| `sys.rs`, `look.rs`, `default_apps.rs` | registry reads/writes; WinRust style/appearance choices; default apps status |
| `wu/` (`agent`, `when`, `past`), `groups/updates.rs`, `groups/update_options.rs` | Windows Update: the agent, active hours and pauses, what was installed; its pages |
| `hotkeys.rs` | the keyboard shortcuts of all our programs (`common/src/shortcuts`) |
| `topbar_opts/` | the taskbar: `home` = the first page in the order of Windows' own, `cards` = the pages behind it and what the search knows of them, `sections`, `sections_more` = their rows, `tray_apps` = the icons of other programs, `shots`, `elsewhere` = what Windows has on other pages (screenshots, Start, snapping, typing) |
| `startmenu_rows.rs` | Start menu switches (list/grid, first-letter grouping) on Personalization |
| `display/` (`mod`, `config`, `refresh`, `arrange`) | resolution, refresh rate (with DisplayConfig VRR reconciliation), orientation, DisplayConfig topology/DPI/HDR, and monitor arrangement |
| `audio.rs` | volume, mute, device lists (uses `winrust-common` feature `audio`) |
| `netdata.rs` | the Network page's data, read in a thread (`WM_NET`) |
| `net/` (`mod`, `dns`, `dns_apply`), `wifi/` (`mod`, `profile`, `remembered`), `hotspot.rs`, `bt/` (`mod`, `device`, `saved`), `rows/bluetooth.rs` | adapters and DNS presets/custom config, WLAN API and XML profiles, mobile hotspot, Bluetooth radios/pairing/audio; the devices Windows remembers, also without an adapter, and the page |
| `power.rs`, `power_mode.rs`, `disk.rs` | battery, power plan, lid/timeout actions; power mode row; drive info and free space |
| `security/` (`mod`, `ops`, `wmi`, `defender`, `status`, `cards`, `icons`, `paint`, `rows`) | Security Center, WMI/Defender CLI, security page cards/painting/rows |
| `wall/` (`mod`, `link`, `address`, `download`, `image`) | a solid color as the wallpaper and keeping a picture as the wallpaper; the rows for wallpaper sites and a copied link; which addresses may be opened; the download (WinINet); whether the picture is complete |
| `backdrop.rs` | the desktop picture, on every display or on one |
| `backdrop/show.rs` | the slideshow of the desktop |
| `live/` (`mod`, `engine`, `grid`, `remove`) | local video wallpapers and Wallpaper Engine Workshop integration (played by `plugins/rs-wallpaper`) |
| `ext/` (`mod`, `proxy_vpn`, `cleanup`, `night`, `apps`, `app_sizes`), `menu.rs` | proxy, VPN, disk cleanup, night light, installed apps and sizes; right-click menu extensions |

A frame draws its shapes first and all its texts in one pass at the end (`Ink`): every Direct2D pass copies the whole window, so
do not call `text()` per row. Values of the rows on screen are cached between frames; `stale()` drops them after every message
that can change something. Painting never waits for the compositor (`frame.rs` paces it). Check that a frame of a new view stays
near 10 ms at 1515 x 1110.

Every page of Windows' Settings that `common::settings::own_page` knows opens here; the rest of the `ms-settings:` addresses open Windows' own, which works only while Explorer is the shell.
