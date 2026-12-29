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
- [x] Start: pinned apps, all apps, groups, the phone beside it (compared with Windows' own side by side, December 2026)
- [x] Search: apps, settings, files and folders
- [x] Quick settings: Wi-Fi, Bluetooth, sound, brightness, media, tiles to add, remove and move
- [x] Notifications, the notification centre and the calendar
- [x] The volume pill that the volume keys bring up, with a speaker whose waves come out of it and go back in
- [x] Clipboard history (Win+V), emoji and symbols (Win+.), screen capture (PrtSc, Win+Shift+S)
- [ ] Taskbars on other monitors, or at the left or right edge (*part*: without the new movements of the apps)
- [ ] Alt+Tab (*part*: each card has its window's shape, measures from Rusty Windows; not yet compared with Windows' side by side)
- [ ] The brightness pill (*part*: ours only when Explorer is not running)
- [x] Pop-up notifications, over the bar; those with buttons of their own stay Windows', lifted off the bar
- [ ] Buttons and pictures inside notifications (*part*: Windows gives other programs only the text)
- [x] Task View (Win+Tab) with the virtual desktops along its foot
- [x] Snap layouts (Win+Z) and the choice of the second window after a snap
- [x] Snap layouts under the maximise button; beside Explorer once Windows' own are turned off in Settings
- [ ] The whole shell without Explorer (*part*: *Whole shell* in the installer does it, desktop included, and Windows' Explorer, Start, search and widgets stay off; not yet lived with in the Fluent look)
- [ ] Widgets board
- [x] A keyboard on the screen, in the language in use
- [ ] Handwriting, voice typing
- [ ] Emoji panel (*part*: no GIFs)
- [ ] The candidate window of Japanese, Chinese and Korean typing
- [x] The language and keyboard switch beside the clock
- [x] The Win+X menu
- [ ] Snapping a window by dragging it to an edge, and the snap bar at the top (Windows' own does it today)
- [ ] The pill of Caps Lock and Num Lock, and of airplane mode
- [ ] Windows' own gestures: swipes from the screen's edges, three and four fingers
- [ ] The screen that shuts down, the window that asks what to do with open programs
- [ ] Safe mode and the first sign-in of a new user with our shell alone
- [ ] A way back: Explorer returns by itself when our shell fails, and with one key, Ctrl + Alt + Shift + E (*part*: built, not yet tried on a running PC)

## File Explorer

- [x] Tabs in the title bar, address bar, command bar, menus that open under their buttons
- [x] Windows 11's right-click menu, with submenus that open inside it
- [x] Navigation pane, Home, This PC with drives filled as bars
- [x] Details and preview panes, SVG pictures
- [x] Open with
- [x] Properties of files, folders and drives
- [ ] Editing permissions, and disk quotas (*part*: open Windows' own sheet)
- [x] Opening, saving and choosing a folder, colour or font in all our programs; network drives
- [ ] The Open and Save windows of other programs
- [ ] Packed files opened as folders, in every format Windows reads
- [ ] Phones and cameras (MTP), OneDrive and other clouds in the navigation pane
- [ ] Thumbnails and previews without Windows' own handlers

## Settings

- [x] Home, the search, the sidebar, and the groups of Windows' Settings
- [x] Windows Update: check, install, pause, active hours, history, optional updates
- [x] Taskbar in the order of Windows' own page, with a switch for each tray icon
- [x] Fluent Rust's own options inside the pages where they belong
- [x] The frames of Windows: cards that open, the preview of the screen, related settings and help
- [x] Accessibility, privacy, time and region, printers, AutoPlay, USB, fonts, games, video, activation, recovery
- [x] Sign-in options, accounts, family, backup, work or school, Remote Desktop, projecting, optional features, cameras, touchpad, pen, languages, voices, VPN, printers, troubleshooting
- [x] A switch for each part of Windows' shell that ours stands in for: off and back on
- [x] Saved Bluetooth devices (also without an adapter), mouse pointer schemes and pictures, sound schemes, Storage Sense, power buttons, nearby sharing, known networks, number formats, time server, terminal and sudo
- [ ] Every page to the last level (*part*: setting up Windows Hello and joining an organisation stay in Windows' own, which lets no other program do it; still to make: sound format and balance of a device, data usage, Focus, text cursor indicator, a colour of one's own for the pointer)
- [ ] What is left only in Control Panel
- [ ] Every address that opens Settings (`ms-settings:`) comes to ours, by the owner's choice

## Apps and tools

- [x] Task Manager
- [x] Notepad, Calculator
- [x] Registry Editor, Event Viewer, Device Manager, Disk Management
- [x] Services, Task Scheduler, Environment Variables
- [x] A search of every file on the disk
- [x] Photos
- [x] Media Player
- [x] Disk space map
- [x] Keyboard shortcuts (a page of Settings)
- [x] Lyrics of the song beside the taskbar
- [ ] The Spotify widget beside the taskbar (*look*)
- [ ] Calculator: graphs
- [ ] Notepad: spelling
- [ ] Paint
- [x] Snipping Tool's editor and its recording of the screen
- [ ] Clock: alarms, timers, stopwatch, focus
- [ ] Sound Recorder
- [ ] Camera
- [ ] Sticky Notes
- [ ] Terminal, and the window of console programs
- [ ] Resource Monitor
- [ ] Performance Monitor
- [x] System Information
- [ ] System Configuration
- [ ] Disk Cleanup, Optimise Drives
- [ ] Character Map, the font viewer
- [x] Printer queue
- [x] Shared folders, certificates, firewall rules
- [ ] Local users and groups, policies (the rest of the consoles)
- [ ] Quick Assist, Steps Recorder
- [ ] Narrator
- [ ] A shop for programs over winget, in place of the Store's window
- [ ] The game bar
- [ ] Phone Link's own window (*part*: its state is beside Start)
- [ ] Mail, Calendar, Weather, Maps
- [ ] Windows Security (*part*: its state and main switches are in Settings)
- [x] Magnifier (zoom with Win+Plus, Win+Minus, Win+Esc)
- [ ] Remote Desktop

## Windows and dialogs

- [x] One shared design for small windows: messages, questions, forms, property sheets
- [x] Our own message boxes, in all our programs
- [x] Run (Win+R): the small window, or the mode of our file search when that is installed
- [ ] Copy and move progress (*part*: ours in File Explorer, Windows' own elsewhere)
- [ ] Message boxes of other programs
- [ ] The question which program opens an unknown file, wherever it is asked
- [ ] What a device asks when it is plugged in (AutoPlay)
- [ ] Bluetooth pairing, Wi-Fi password, VPN and network sign-in windows
- [ ] The window that asks for a name and password (network folders, remote computers)
- [ ] Installing and removing a program: the old wizards' frame, *Programs and Features*
- [ ] The windows of a program that stopped answering or closed by an error
- [ ] The menus and title bars of old programs that Windows draws itself (*part*: plain menus have our look, by `common/src/style/skin.rs`; title bars and menus with pictures of their own do not)
- [x] Print (Photos, Notepad) and Project (Win+P)
- [ ] Share and Cast windows

## Closed by Windows

Only a program of Microsoft's, or one that replaces parts of the system's security, may draw these. They stay Windows' own.

- The lock screen, the sign-in screen, Ctrl+Alt+Del and the UAC prompt
- Setting up Windows Hello, joining an organisation, choosing the default browser
- Windows' first setup, the screens of an update that restarts, the recovery environment

## Everywhere

- [x] The accent colour, dark and light mode of Windows
- [x] Mica and acrylic, switched by Windows' *Transparency effects*; one choice each for how see-through it is and how much accent it takes
- [x] WinUI's hover, press and movement times, switched off with Windows' *Animation effects*
- [x] Icons in Fluent style, one set for all programs
- [x] Windows' own icons on the programs that take a Windows program's place (read from the PC at install, never shipped)
- [x] The desktop's menus are Explorer's: icons, submenus that open downwards in place, scrolling
- [x] No ads, no telemetry, no account
- [ ] High contrast themes
- [ ] Screen readers read every window (UI Automation)
- [ ] The whole interface in Greek
- [ ] Signed programs and a ready download
