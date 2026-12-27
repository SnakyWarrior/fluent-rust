# Goals

**The goal: every part of Windows 11 that a person sees and clicks, rewritten in Rust with one look: WinUI 3.**
Where Windows itself still shows an old window (Control Panel, Properties, message boxes, the consoles of the
administrator), it gets the design it should have had. Drivers, the kernel and services stay Windows' own.

A line is ticked when it is built, has the Fluent look, and is in the installer or runs inside something that is.
The measure of it: with every window of Windows' own shell gone, nothing a person needs is missing.

*Look* = it works but still has WinRust's older design, so the installer leaves it out. *Part* = some of it is missing;
what, is said beside it.

## The shell

- [x] Taskbar: apps, running marks, badges, progress, the search box or button, sizes and alignment
- [x] Movements of the taskbar: apps arrive, leave, glide, hop and are pressed; every highlight fades
- [x] Window previews that rise, glide from app to app and fade
- [x] Jump lists and right-click menus
- [x] Tray, the hidden icons' panel, clock, bell
- [x] Start: pinned apps, all apps, groups, the phone beside it
- [x] Search: apps, settings, files and folders
- [x] Quick settings: Wi-Fi, Bluetooth, sound, brightness, media, tiles to add, remove and move
- [x] Notifications, the notification centre and the calendar
- [x] The volume pill that the volume keys bring up, with a speaker whose waves come out of it and go back in
- [x] Clipboard history (Win+V), emoji and symbols (Win+.), screen capture (PrtSc, Win+Shift+S)
- [ ] Taskbars on other monitors, or at the left or right edge (*part*: without the new movements of the apps)
- [ ] Alt+Tab (*part*: it works, not yet compared with Windows' side by side)
- [ ] The brightness pill (*part*: ours only when Explorer is not running)
- [x] Pop-up notifications, over the bar; those with buttons of their own stay Windows', lifted off the bar
- [ ] Buttons and pictures inside notifications (*part*: Windows gives other programs only the text)
- [ ] Task View and virtual desktops in our own window
- [x] Snap layouts (Win+Z) and the choice of the second window after a snap
- [ ] Snap layouts under the maximise button (*part*: ours only when Explorer is not running)
- [ ] The whole shell without Explorer (*part*: the installer's *Explorer replacement* does it, desktop included; not yet lived with in the Fluent look)
- [ ] Widgets board
- [ ] Touch keyboard, handwriting, voice typing
- [ ] Lock screen and sign-in screen (Windows lets no other program draw these)

## File Explorer

- [x] Tabs in the title bar, address bar, command bar, menus that open under their buttons
- [x] Windows 11's right-click menu, with submenus that open inside it
- [x] Navigation pane, Home, This PC with drives filled as bars
- [x] Details and preview panes, SVG pictures
- [x] Open with
- [x] Properties of files, folders and drives
- [ ] Editing permissions, and disk quotas (*part*: open Windows' own sheet)
- [ ] The Open and Save windows of other programs

## Settings

- [x] Home, the search, the sidebar, and the groups of Windows' Settings
- [x] Fluent Rust's own options inside the pages where they belong
- [x] The frames of Windows: cards that open, the preview of the screen, related settings and help
- [x] Accessibility, privacy, time and region, printers, AutoPlay, USB, fonts, games, video, activation, recovery
- [ ] Every page to the last level (*part*: sign-in options, adding accounts, family, backup, work or school, Remote Desktop, projecting, optional features, cameras, touchpad and pen open Windows' own Settings)
- [ ] What is left only in Control Panel

## Apps and tools

- [x] Task Manager
- [x] Notepad, Calculator
- [x] Registry Editor, Event Viewer, Device Manager, Disk Management
- [x] Services, Task Scheduler, Environment Variables
- [x] A search of every file on the disk
- [ ] Photos (*look*)
- [ ] Media Player (*part*: comes with the tools, its look is not finished)
- [ ] Disk space map (*look*)
- [ ] Keyboard shortcuts (*look*)
- [ ] Spotify and lyrics beside the taskbar (*look*)
- [ ] Paint, Snipping Tool's editor, Clock, Sound Recorder, Camera, Sticky Notes
- [ ] Terminal, Resource Monitor, Performance Monitor
- [ ] Windows Security (*part*: its state and main switches are in Settings)
- [ ] Magnifier, On-Screen Keyboard, Remote Desktop

## Windows and dialogs

- [x] One shared design for small windows: messages, questions, forms, property sheets
- [x] Our own message boxes, in all our programs
- [ ] Run (*part*: a mode of our file search, not yet the small window of Windows)
- [ ] Copy and move progress (*part*: ours in File Explorer, Windows' own elsewhere)
- [ ] Message boxes of other programs
- [ ] Share, Print, Project and Cast windows
- [ ] The UAC prompt and Ctrl+Alt+Del (protected by Windows: they stay its own)

## Everywhere

- [x] The accent colour, dark and light mode of Windows
- [x] Mica and acrylic, switched by Windows' *Transparency effects*
- [x] WinUI's hover, press and movement times, switched off with Windows' *Animation effects*
- [x] Icons in Fluent style, one set for all programs
- [x] No ads, no telemetry, no account
- [ ] High contrast themes
- [ ] Screen readers read every window (UI Automation)
- [ ] The whole interface in Greek
- [ ] Signed programs and a ready download
