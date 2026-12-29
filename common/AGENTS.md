# common (`winrust-common`)

Code shared by every program and by the installer. Look here before writing a helper: process, registry, service, window, search and
MFT code usually exists. Test with `scripts\check.ps1 -p winrust-common`.

Use it with `#[macro_use] extern crate winrust_common;` at the crate root.

## Texts

- `t!(ru, en, ja: .., pt: .., zh: .., ..)` is a text in the current language; `tf!` is `format!` with the same arms (checked at compile time).
  A language without its arm shows English.
- Languages: en, ru, ja, pt, zh, cs, es, de, fr, tr, zh-TW (`tw:`), ko, uk, ar, pl. The list is `Lang` in `src/i18n.rs` (re-exported from `src/lib.rs`); the choice is in `%ProgramData%\WinRust\lang.txt`.
- `lang!()` and `en!()` return Russian under `cfg!(test)`, so unit tests keep Russian expectations. Use them, not `lang()`, in code that has tests.
- Static tables of texts go through `tables.rs` (keyed by the English text; exempt from ADR-0001 line limits as a lookup data table).

## Modules

| Path under `src/` | What |
|---|---|
| `lib.rs`, `i18n.rs` | crate root, i18n macros, `Lang` / `lang.txt` switching, `utf8_console`, shared small helpers |
| `style/` | UI style (`style.txt`), cache, bar/palette/glass/themes/backdrop/fonts, light or dark popup menus, Windows-looks colours, the 98 / 7 bevels and gloss (`mod.rs`, `storage.rs`, `cache.rs`, `bar.rs`, `palette.rs`, `glass.rs`, `themes.rs`, `backdrop.rs`, `corners.rs`, `fonts.rs`, `skin.rs` = the native menus of other programs in our look: a window of ours over them that no click hits, run by a thread of topbar (`topbar --preview menus`), `menus.rs`, `windows_looks.rs`, `classic.rs`, `popup.rs` = the glass window of popup menus, `menu_rows.rs` = plain menus painted as WinUI's (`popup` instead of `TrackPopupMenu`), `expand.rs` and `expand/` = submenus that unfold inside their menu (`flow.rs` = the way there shown on pictures of the menu before and after, `card.rs` = the row pressed in and its choices on a card), a line of signs, the wheel in a menu taller than the screen). `style()` is what this program shows (`own.rs`: rust-explorer can have its own), `bar_style()` what the bar shows |
| `shortcuts/` | centralized keyboard shortcut registry (`%APPDATA%\WinRust\shortcuts.txt`), `get`/`cached`/`reload`, conflict checks (`mod.rs`, `catalog.rs`, `store.rs`). Guide: `docs/agents/shortcuts.md` |
| `install/`, `store/` | WinRust install/update/stale-copy helpers (`install/{mod,updates,stale}.rs`) and Store package index/install (`store/{mod,index,install}.rs`) |
| `reg.rs`, `startup.rs`, `svc.rs`, `proc.rs` | registry, Run/StartupApproved helpers, services, processes without starting `reg.exe` / `sc.exe` / PowerShell |
| `journal.rs` | format of the installer's change journal (old value first); pure, with tests |
| `mft.rs`, `mft_walk.rs`, `mft_runs.rs` | NTFS MFT reader and data-run decoding, directory-walk fallback for ReFS/other file systems (rust-search, wiztree, rs-du) |
| `search/`, `apps/`, `content/`, `extract.rs` | rust-search pipe client and exclusion/pin rules (`search/{mod,rules}.rs`; `folder.rs` = names inside one folder), Start Menu / AppsFolder catalog (`apps/{mod,shell}.rs`, feature `apps`), search inside files (`content/{mod,stamp,cache}.rs`), text extraction |
| `power_mode.rs` | Windows' power mode (efficiency / balanced / performance), the undocumented overlay calls |
| `btbat.rs` | battery and icon of Bluetooth devices, for the bar and Settings |
| `launch/`, `settings/`, `power.rs`, `desktop.rs`, `fg.rs`, `place.rs`, `window_memory.rs` (a window opens with the size and place it closed with) | shell-less versions of what Explorer normally does (`launch/{mod,paths}.rs`; `launch/typed.rs` = a line typed into Run, `settings/{mod,explorer}.rs`); for elevated programs `launch::trust_env` and `launch::as_user` |
| `startmenu.rs` | per-user Start menu appearance preferences (`%APPDATA%\WinRust\start-menu.txt`, legacy grid migration, reload broadcast) |
| `icons.rs`, `icons/native.rs`, `icons/folder.rs`, `icons/picture.rs` | the programs' window icons by style; Fluent Explorer's folder with its handle in Windows' accent (drawn once for each colour, `chosen_source` names the file); .ico files as pixels and back; Windows' own ones from `%ProgramData%\WinRust\icons`, which the installer fills (`src/install/native_icons.rs`) |
| `tray_icons.rs` | the tray icons Windows remembers and which of them it shows: what the bar starts from and Settings lists |
| `bar_defaults.rs` | the bar's settings while they have no file: what Windows' own taskbar shows (Windows 11 styles) |
| `shell_opts.rs` | Windows' own shell switches that topbar and the file manager follow (bell, End task, desktops, most used apps, extensions) |
| `vdesk.rs` | Windows' virtual desktops: is a window on another one |
| `window_list.rs`, `bar_displays.rs` | which windows and displays the bar and Alt+Tab use (pure rules) |
| `numbers.rs` | commas and percents as typed into the two calculators (wintools, rust-search) |
| `files.rs`, `wallpaper.rs` | file-manager commands subset, age-aware Temp cleaning (`clean_dir`), the desktop wallpaper bitmap |
| `msg.rs` | `msg::next`: GetMessageW for every message loop. Never write `GetMessageW(..) > 0`: a UAC prompt can fail one call and end the program (#1533) |
| `glide.rs` | the mouse wheel as a short glide for any window: `glide::attach(hwnd)` once it exists. Its WM_MOUSEWHEEL code has to take parts of a notch (`glide::px` for pixels) |
| `frames.rs` | `frames::next(h, id)`: one `WM_TIMER` after the next screen frame. Use it for animation instead of a 15 / 16 ms `SetTimer` |
| `scrollbar.rs` | the thumb of a scrollbar a window draws itself: its place, a press on the strip, dragging it (pure, tested) |
| `quiet.rs` | the "Do not disturb" switch: Windows' own, shared by the bar, the notification centre and Settings; a file where Windows has none |
| `crash.rs` | `log_panics(name)`, first in `main`: writes a panic to `%LOCALAPPDATA%\WinRust\<name>-crash.log` |
| `vulkan.rs` | `avoid()`: a Vulkan driver crashed one of our programs before, or is an old Intel one known to crash, so rust-glass draws without Vulkan (#1727); notes a crash in `%LOCALAPPDATA%\WinRust\vulkan-crash.txt` |
| `terminal.rs` | the WinRust look in Windows Terminal (a JSON fragment under %LOCALAPPDATA%, the scheme follows `style::broadcast`) and the logo greeting in cmd (`rust-settings --fetch`, through `Command Processor\AutoRun`) |
| `mods.rs` | `.txt` mods (see `mods/README.md`) |
| `edits.rs` | Ctrl+Backspace for a plain `EDIT` field, which would type a small box instead |
| `brightness.rs` | brightness of the built-in panel |
| `bt.rs` | which audio endpoint belongs to a paired Bluetooth device |
| `hdr.rs` | HDR of one display (`state`, `set`) or of all of them at once (`toggle`) |
| `mem.rs`, `eco.rs`, `calm.rs`, `shell_block.rs`, `audio.rs`, `utf16.rs` | memory lists, efficiency mode (busy programs during a game; minimized programs), shell-process block guard (topbar + rtaskmgr), Core Audio (feature `audio`), UTF-16 rules |
| `style/material.rs` | how see-through the Windows 11 material is and how much accent it has (`HKCU\Software\WinRust`); `glass_tint` hands both to every window, menu, panel and bar |
| `style/keep.rs` | pictures and icons whose dark parts stay solid on Mica: `keep_none`, `keep_opaque`, `keep_icon`, `keep_solid`; `keep_shade` = a part darker than the ground |
| `style/hang.rs` (`math`) | a menu opened from a button hangs from it, slides out and back, and a second click closes it |
| `style/faces.rs` | where the parts of WinUI's switch and slider and the mark of a chosen row stand and their colours, once for GDI (`winui.rs`), the bar and the settings; a painter only puts the shapes down |
| `drip.rs` | the accent mark of a chosen page on its way to the next one: every list with such a mark takes its two ends from here |
| `account.rs` | who is signed in, for the head of Settings: name, address and picture |
| `phone.rs` | Phone Link: whether it is there, its place beside Start and the Windows values that switch it |
| `kit/` | WinUI-like controls on Win32 ones: `button.rs`, `field.rs`, `list.rs`, `combo.rs`, `bars.rs` (our scroll bars over Windows' own); `frame.rs` = the frame of a main window whose page reaches the top edge (caption buttons, what is under the pointer); `strip.rs` = what lies on that frame (icon and name, buttons that are a sign, tooltips); `sheet.rs` = the one design of small windows (tabs, cards, marks, lists, buttons): a new window gives its content as `Item`s; `form.rs` + `form/open.rs` = a modal window with fields in the same design; `caption.rs` = the title inside such a window; `color.rs`, `font.rs`, `print.rs` = choosing a colour, a font or a printer, all forms. An empty text must not reach DrawTextW |
| `recycle.rs`, `disk_format.rs` | the questions before the Recycle Bin takes files and before it is emptied; the Format window of a drive |
| `ask/theirs.rs`, `ask/dressed.rs` | boxes Windows opens in our programs (the security warning of a file, the shell's messages) in our look: `ask::adopt()` once per program. The security warning stays Windows' window with Windows' buttons, since it takes "Run" only from the person's own click |
| `ask/` | the message box and question dialog in WinUI's look (`ask::MessageBoxW`, `ask::show`); use it instead of Windows' `MessageBoxW` |
| `dwrite/` | shared DirectWrite + Direct2D text rendering and measurement onto GDI DCs (`mod.rs`, `engine.rs`, `render.rs`, `glyphs.rs`: which characters a font lacks, feature `dwrite`), with GDI fallback; `draw_runs` for many texts in one pass |

## Rules

- Keep modules free of window and program state: they are used by several exes.
- Logic with no Windows call stays pure and gets a test in the same file.
- A program reads its arguments with `launch::args()`: `std::env::args()` panics on a file name with half a surrogate pair.
- A new public module is added to `src/lib.rs`; a Cargo feature is used only when a dependency is heavy (`audio`, `dwrite`, `apps`, `radios`).
