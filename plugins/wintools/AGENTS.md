# wintools

One exe (`wintools.exe`) that holds Notepad, Calculator, Registry Editor, Event Viewer, Device Manager, Disk Management, Services, Task Scheduler, Environment Variables, the media
player and the notification card; the first argument picks the tool (`wintools <notepad|calc|regedit|events|devices|disks|player|services|tasks|environment|sysinfo|firewall|shares|certificates|queue|notify> [args]`).
The installer also registers it as the stand-in for the Windows programs through IFEO (`redirect.rs`; `mmc.exe` only for
the consoles in `WtTool::from_msc` (common), the rest passes through).
Test with `scripts\check.ps1 -p wintools`.

Disk and registry tools change a real system: `disks/` formats and deletes partitions, `regedit/` and `regperm.rs` write the
registry. Do not run those paths to try a change; test pure logic only. Every registry delete is backed up to a `.reg` first: keep that.

| File under `src/` | What |
|---|---|
| `main.rs` | argument dispatch; tool order = icon resource ids in `app.rc` |
| `gui/` | the Win32 wrappers every tool uses: window, controls (`controls.rs`), dialogs (`dialogs.rs`) |
| `theme/`, `anim.rs`, `draw.rs`, `look_order.rs` | painting in the style from `common::style`, or as Windows' apps when `tools-style.txt` says so (`theme/mod.rs`, `theme/dress.rs`: each control, `theme/boxed.rs`: the edge and scroll bar of a text box, `theme/paint.rs`); motion; hand-painted surfaces; RichEdit look order |
| `notepad/`, `richedit.rs` | tabbed RichEdit editor (`mod.rs`, `actions.rs`, `closed.rs`: reopening closed tabs, `codec.rs`, `conflict.rs`, `context.rs`, `face.rs`, `format.rs`: encoding and line ends, `moves.rs`, `place.rs`, `state.rs`, `tabs.rs`, `wrap.rs`) and the declarations `windows-sys` lacks |
| `calc/` | standard, scientific, programmer, converter (`mod.rs`, `eval.rs`, `history.rs`: the list of results and its menu, `keys.rs`: what the buttons type, `last.rs`: the mode of the last time, `num.rs`: whole numbers kept exact, `ui.rs`, `units.rs`: most of the converter's units) |
| `regedit/`, `regsearch.rs`, `regperm.rs` | registry editor (`mod.rs`, `ops.rs`, `value.rs`, `multi.rs`, `address.rs`: the path field, `context.rs`: the right-click menu, `last.rs`: the key of the last time, `split.rs`: the line between keys and values, `refresh.rs`: F5), search, permissions |
| `events.rs`, `events/copy.rs`, `events/message.rs`, `events/rows.rs`, `events/saved.rs` | event log viewer, an event on the clipboard and the right-click menu, the publisher's text of an event, what a row shows and sorting by a column, saved logs |
| `board/` | the window that Services, Task Scheduler, Environment Variables, System Information, Firewall, Shared Folders and Certificates share: command bar, search, list and text (`mod.rs`), the categories at the left (`places.rs`), the form for a new or changed item (`form.rs`) |
| `services.rs`, `tasks.rs`, `environment.rs`, `sysinfo.rs` (reads only), `firewall.rs`, `shares.rs`, `certificates.rs`, `queue.rs` | what those list and do (`queue <printer>`: the documents that wait, opened from our Settings). They start, stop, change and delete real things: test pure logic only |
| `player/` | audio and video through Media Foundation (MFPlay): `mod.rs`, `chrome.rs` = its Windows 11 look, `art.rs` = the album's cover, `menus.rs`, `gdip.rs`, `icons.rs`, `layout.rs`, `media.rs`, `paint.rs`, `playlist.rs`, `state.rs`, `wndproc.rs` |
| `notify/` | `notify <title> <text> [--open <file or link>]` card and history (`mod.rs`, `centre.rs`, `history.rs`, `toast.rs`, `drag.rs`) |
| `redirect.rs` | standing in for Windows programs (IFEO) |
