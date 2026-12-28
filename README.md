<p align="center"><img src="assets/logo.svg" alt="" width="112"></p>

<h1 align="center">Fluent Rust</h1>

<p align="center"><b>The Windows 11 shell, rebuilt in Rust.</b><br>
Taskbar, Start, notifications, quick settings, File Explorer, Settings and Task Manager<br>that look and move like Windows' own. Small native programs: no ads, no telemetry, no web views.</p>

<p align="center">
  <img alt="Windows 11" src="https://img.shields.io/badge/Windows%2011-x64-1A86E0?style=flat-square">
  <img alt="Rust 1.95 or later" src="https://img.shields.io/badge/Rust-1.95%2B-D9531E?style=flat-square">
  <img alt="Licence: MIT or Apache-2.0" src="https://img.shields.io/badge/licence-MIT%20or%20Apache--2.0-555?style=flat-square">
</p>

<p align="center"><img src="docs/pictures/settings.png" alt="The System page of Settings" width="100%"></p>

<table>
<tr>
<td width="50%"><img src="docs/pictures/explorer.png" alt="File Explorer with its tabs in the title bar"></td>
<td width="50%"><img src="docs/pictures/properties.png" alt="The Properties window of a file"></td>
</tr>
<tr>
<td width="50%"><img src="docs/pictures/notifications.png" alt="The notification centre over the calendar"></td>
<td width="50%"><img src="docs/pictures/quick-settings.png" alt="Quick settings"></td>
</tr>
</table>

## What it is

Fluent Rust takes the place of the parts of Windows 11 you look at all day.

| | |
|---|---|
| **Taskbar and Start** | Centred apps, previews, jump lists, tray, Start with pinned apps, search over files, calendar, quick settings |
| **Notifications** | Cards and a notification centre like Windows', grouped by app; drag one aside to dismiss it |
| **File Explorer** | Tabs in the title bar, command bar, Windows 11's right-click menu, details pane, SVG pictures, own Properties window |
| **Settings** | The groups and pages of Windows' Settings, with what Fluent Rust adds put where it belongs |
| **Task Manager and tools** | Task Manager, Notepad, Calculator, Registry Editor, Event Viewer, Device Manager, Disk Management, Services |

**Made to feel right.** Colours, corners and borders follow WinUI 3, and so do the hover, press and hold states and the timing of the animations. The accent colour is the one you chose in Windows. Mica lies under every window and acrylic under the panels, and Windows' own *Transparency effects* switch turns them off and on. Icons are drawn like Windows' own.

**Made to be light.** Each part is a small Win32 program that sleeps until something happens. There is no .NET, no Electron and no browser inside.

## The goal

**Every part of Windows 11 that you see and click, rewritten in Rust with one look: WinUI 3.** Ticked lines are built, look Fluent and can be installed today. The full list, with what is missing from each part, is in [GOALS.md](docs/GOALS.md).

**The shell**
- [x] Taskbar with its previews, jump lists, tray and movements
- [x] Start, Search, Quick settings, calendar
- [x] The notification centre, the volume pill, clipboard history, emoji, screen capture
- [ ] Pop-up notifications beside a running Explorer, and the whole shell without it
- [ ] The new movements on the taskbars of other monitors
- [ ] Task View, snap layouts, widgets, touch keyboard

**File Explorer and Settings**
- [x] File Explorer: tabs, menus, panes, Open with, Properties
- [x] Settings: the groups and pages of Windows' own, with Windows Update, the taskbar's pages and the keyboard shortcuts of all our programs
- [ ] The rarest Settings pages, and what is left in Control Panel
- [ ] Permissions, quotas, and the Open and Save windows of other programs

**Apps and tools**
- [x] Task Manager, Photos, Media Player, Notepad, Calculator, file search, disk space map
- [x] Registry Editor, Event Viewer, Device Manager, Disk Management, Services, Task Scheduler, Environment Variables, Print Queue, System Information, Firewall, Shared Folders, Certificates
- [ ] Paint, Clock, Sound Recorder, Camera, Terminal, Windows Security

**Everywhere**
- [x] Accent colour, dark and light, Mica and acrylic, WinUI's hover, press and movement times
- [x] One set of Fluent icons
- [x] No ads, no telemetry, no account
- [ ] High contrast, screen readers, Greek
- [ ] Signed programs and a ready download

## Install

There is no ready download yet: build it from the source. You need Windows 11 (x64) and stable Rust 1.95 or later with the MSVC tools.

```powershell
git clone https://github.com/SnakyWarrior/fluent-rust
cd fluent-rust
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1
```

Run `target\release\plugin-launcher.exe` as administrator, pick the parts you want and press **Install**. To look first, **Try for 15 minutes without installing** runs the taskbar from a temporary folder and then puts everything back.

**Whole shell** picks everything that stands in for Windows' own shell at once (`plugin-launcher install shell --yes` on the command line). Windows' Explorer still starts the session and is ended a few seconds later, once the Fluent taskbar and desktop are up; its Start menu, search and widgets stay off. The first sign-in of other users and safe mode keep Windows' own shell.

The parts are not code-signed, so SmartScreen or an antivirus may warn about them: they are programs that start at sign-in, listen for the Win key and stand in for Explorer.

## Remove

Open the installer and press **Remove**, or use *Settings > Apps > Installed apps*. Values in Windows are saved before they are changed and are put back.

**Ctrl + Alt + Shift + E** gives you Windows' Explorer back at any time. If the screen is ever left without a taskbar: Ctrl+Alt+Del > Task Manager > Run new task > `explorer.exe`, then run the installer and remove.

## Privacy

There is no telemetry and no account. Two things reach the network without a click on them:

- while the Wi-Fi panel or the network settings are open and Windows reports no internet, `msftconnecttest.com` is asked, as Windows does, whether the network wants a sign-in;
- the installer's window looks on GitHub for a newer release of this project when it opens.

Automatic updates are off until you turn them on. Everything else that uses the network does so when you use it.

## Good to know

- Some rare pages of Windows still open in Windows' own window: the editing of permissions, disk quotas, and a few pages of Settings.
- Message boxes that Windows itself puts up before a program has started cannot be replaced from outside.
- Parts that do not have the Windows 11 look yet are left out of the installer until they do.

## For developers

Everything is one Cargo workspace, except `plugins/rust-search` and `vendor/rust-glass`.

| Folder | What |
|---|---|
| `src/` | the installer: what each part changes in Windows, and how it is undone |
| `common/` | what all programs share: style, Mica, controls, animations, texts, registry |
| `plugins/` | the programs, a crate each |
| `docs/agents/`, `AGENTS.md` | how it fits together, traps, build and test notes |

```powershell
powershell -ExecutionPolicy Bypass -File scripts\check.ps1
```

runs the linter and every test. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Based on WinRust

Fluent Rust stands on [WinRust](https://github.com/HuhDept/WinRust) by Lemxy and [its contributors](CONTRIBUTORS.md), who wrote the shell this grew from. Thank you. Files, scheduled tasks and registry keys keep WinRust's names, so Fluent Rust installs over it and is removed the same way. WinRust's own documents are kept in [`docs/winrust`](docs/winrust/README.md). If you like this project, give theirs a star too.

The look comes from Microsoft's open-source [WinUI](https://github.com/microsoft/microsoft-ui-xaml) (MIT) and from watching the real shell run. No Windows file was taken apart.

The snap layouts, the choice of the second window, Start, Search, the bar and its clock corner, quick settings with the player's card, the notifications, the calendar, the volume pill, Alt+Tab and Task View follow [Rusty Windows](https://github.com/shawshanker18/rusty-windows) by shawshanker18 and its contributors ([MIT](docs/licenses/rusty-windows.txt)).

This project is not made, supported or endorsed by WinRust's authors or by Microsoft. Windows is a trademark of Microsoft.

## Licence

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), as you prefer, like WinRust.
