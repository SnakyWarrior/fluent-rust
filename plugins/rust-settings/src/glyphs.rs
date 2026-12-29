//! The icon at the left of a row, as Windows has it: by the page it opens, or by the setting it holds.

use super::*;
use winrust_common::deskicons as icons;

/// None: the row has no icon of its own (its text starts at the card's edge).
pub(crate) fn glyph(row: &Row) -> Option<&'static str> {
    Some(match row {
        Row::Hint(inner, _) | Row::Group(inner, ..) => return glyph(inner),
        Row::Title(_, _, g) => g,
        Row::Push(_, _, _, g) if !g.is_empty() => g,
        Row::Toggle { name, .. } => value(name)?,
        Row::Switch(_, _, op) | Row::Cycle(_, _, op) => setting(op)?,
        Row::Slider(_, dial, None) => match dial { Dial::Bright => "\u{E706}", Dial::Mouse => "\u{E962}", Dial::Sound(audio::Src::Out) => "\u{E767}", Dial::Sound(_) => "\u{E720}" },
        Row::Check(_, _, _, Cmd::With(_, what)) => value(what.split('=').next()?)?,
        Row::Item(_, _, cmd) | Row::Check(_, _, _, cmd) => command(cmd)?,
        _ => return None,
    })
}

pub(crate) fn page(i: usize) -> &'static str {
    if let Some(m) = groups::more::get(i) { return m.glyph; }
    match i {
        0 => "\u{E7F4}", 1 => "\u{E767}", 2 => "\u{E7E8}", NET_PAGE => "\u{E774}", BT_PAGE => "\u{E702}", APPS_PAGE => "\u{E71D}", DEFAULT_APPS_PAGE => "\u{ECAA}", WU_PAGE => "\u{E895}",
        PERSONAL_PAGE => "\u{E771}", WALL_PAGE => "\u{E8B9}", TOPBAR_PAGE => "\u{E90E}", MENU_PAGE => "\u{E8FD}", SECURITY_PAGE => "\u{EA18}", SHORTCUTS_PAGE => "\u{EDA7}",
        WINRUST_UPDATE_PAGE => "\u{E896}", ABOUT_PAGE => "\u{E946}", NOTIFY_PAGE => "\u{EA8F}", MULTITASK_PAGE => "\u{E7C4}", CLIPBOARD_PAGE => "\u{F0E3}", DEVELOPERS_PAGE => "\u{EC7A}",
        PHONE_PAGE => "\u{E8EA}", MOUSE_PAGE => "\u{E962}", TYPING_PAGE => "\u{E765}", COLORS_PAGE => "\u{E790}", THEMES_PAGE => "\u{E7B8}", START_PAGE => "\u{E8FC}", STARTUP_PAGE => "\u{E7B5}",
        STORAGE_PAGE => "\u{EDA2}", LOCK_PAGE => "\u{E72E}", CONTRAST_PAGE => "\u{E7A1}", _ => "\u{E713}",
    }
}

/// Windows' own pages by a word of their address.
fn address(uri: &str) -> &'static str {
    const BY: [(&str, &str); 41] = [
        ("activation", "\u{E930}"), ("troubleshoot", "\u{E90F}"), ("recovery", "\u{E777}"), ("project", "\u{EBC6}"), ("remotedesktop", "\u{E8AF}"), ("printers", "\u{E749}"), ("camera", "\u{E722}"),
        ("touchpad", "\u{EFA5}"), ("pen", "\u{EDC6}"), ("autoplay", "\u{E768}"), ("usb", "\u{E88E}"), ("fonts", "\u{E8D2}"), ("lighting", "\u{E781}"), ("maps", "\u{E826}"), ("optionalfeatures", "\u{E710}"),
        ("appsforwebsites", "\u{E71B}"), ("videoplayback", "\u{E714}"), ("dateandtime", "\u{E823}"), ("regionlanguage", "\u{F2B7}"), ("easeofaccess-audio", "\u{E767}"), ("speech", "\u{E720}"), ("yourinfo", "\u{E77B}"),
        ("signinoptions", "\u{E192}"), ("emailandaccounts", "\u{E715}"), ("family", "\u{E716}"), ("otherusers", "\u{E8FA}"), ("backup", "\u{E898}"), ("workplace", "\u{E821}"), ("findmydevice", "\u{E707}"),
        ("feedback", "\u{E9D9}"), ("notifications", "\u{E71D}"), ("developers", "\u{EC7A}"), ("startupapps", "\u{E719}"), ("gaming", "\u{E722}"), ("mousepointer", "\u{E962}"), ("keyboard", "\u{E765}"),
        ("mobile-devices", "\u{E8EA}"), ("easeofaccess-display", "\u{E8E9}"), ("magnifier", "\u{E71E}"), ("closedcaptioning", "\u{E7F0}"), ("highcontrast", "\u{E7A1}"),
    ];
    BY.iter().find(|(word, _)| uri.contains(word)).map_or(if uri.contains("narrator") { "\u{ED4D}" } else if uri.contains("colorfilter") { "\u{E790}" } else { "\u{E713}" }, |b| b.1)
}

fn command(cmd: &Cmd) -> Option<&'static str> {
    Some(match cmd {
        Cmd::OpenPage(p) => page(*p),
        Cmd::Windows(uri) => address(uri),
        Cmd::PhoneLink(_) => "\u{E8EA}",
        Cmd::ClearClipboard | Cmd::EmptyBin => "\u{E74D}",
        Cmd::CleanTemp => "\u{EA99}",
        Cmd::Consent(what, _) => return groups::asked_glyph(what),
        Cmd::Startup(..) | Cmd::Write(..) => "\u{ECAA}",
        Cmd::BtDevice(_) | Cmd::BtPair(_) => "\u{E702}",
        Cmd::Pointer(_) => "\u{E8B0}",
        Cmd::BtScan => "\u{E721}",
        Cmd::BtFiles("-send") => "\u{E724}",
        Cmd::BtFiles(_) => "\u{E896}",
        Cmd::BarAction(id) => return topbar_opts::action_glyph(*id),
        Cmd::AppsSort => "\u{E8CB}",
        Cmd::Check => "\u{E895}",
        Cmd::Install | Cmd::InstallPicked => "\u{E896}",
        Cmd::Wallpaper | Cmd::LockFromDesktop => "\u{E8B9}",
        Cmd::LockWallpaper => "\u{E72E}",
        Cmd::WallpaperSite(_) => "\u{E774}",
        Cmd::AddVideo => "\u{E710}",
        Cmd::Open(..) => "\u{E8A7}",
        Cmd::UiFont => "\u{E8D2}",
        Cmd::ResetUiFont | Cmd::ResetColors => "\u{E7A7}",
        Cmd::ThemesPage => "\u{E771}",
        Cmd::Vpn(_) => "\u{E705}",
        Cmd::Portal => "\u{E8A7}",
        _ => return None,
    })
}

fn setting(op: &Op) -> Option<&'static str> {
    Some(match op {
        Op::Act(_, g) => g,
        Op::List(c) => c.glyph,
        Op::Res => "\u{E740}", Op::Hz => "\u{E916}", Op::Orient => "\u{E7AD}", Op::Scale => "\u{E8E9}", Op::Hdr => "\u{E793}", Op::Monitor | Op::Primary => "\u{E7F4}", Op::Topology => "\u{EBC6}",
        Op::BarHere => "\u{E90E}", Op::Night | Op::NightSchedule => "\u{E708}", Op::Mute | Op::OutDev => "\u{E767}", Op::MicMute | Op::InDev => "\u{E720}",
        Op::Screen => "\u{E7F4}", Op::Sleep => "\u{E708}", Op::Plan | Op::PowerMode => "\u{E945}", Op::SaverAt => "\u{E863}", Op::Lid { .. } => "\u{E7F8}",
        Op::Radio | Op::Hidden => "\u{E701}", Op::Bt => "\u{E702}", Op::Air => "\u{E709}", Op::Hot | Op::HotName => "\u{E704}", Op::HotPass => "\u{E8D7}",
        Op::Proxy | Op::Pac => "\u{E968}", Op::DnsAdapter | Op::DnsPreset | Op::DnsCustom => "\u{E774}", Op::UiLang => "\u{F2B7}", Op::Terminal => "\u{E756}", Op::Aurora | Op::Appearance(_) | Op::Gallery => "\u{E771}",
        Op::StartList => "\u{E8FD}", Op::StartGroups => "\u{E8D2}", Op::PictureScreen => "\u{E7F4}", Op::PictureFit => "\u{E9A6}", Op::WallpaperLink => "\u{E71B}",
        Op::WinRustAutoUpdate | Op::WinRustNotifyOnly => "\u{E895}", Op::BarFlag(id) => bar_flag(*id)?, Op::BarOpt(id) => bar_opt(*id)?, Op::Look(id) => bar_look(*id)?,
        _ => return None,
    })
}

/// The switches of the taskbar, by what they are about.
fn bar_flag(id: u8) -> Option<&'static str> {
    Some(match id {
        0 | 1 | 3 => "\u{EC11}",
        2 | 27 | 30 => "\u{E9D9}",
        4 | 11 => "\u{E8FD}",
        5 | 8 | 9 | 64 => "\u{E740}",
        6 => "\u{E793}",
        7 | 43 => "\u{E83F}",
        10 | 33 => "\u{E8FC}",
        12 | 14 | 15 | 101 => "\u{E721}",
        13 | 34 | 99 => "\u{E718}",
        16 | 32 | 40 | 41 | 63 => "\u{E7C4}",
        19 => "\u{E71D}",
        20 => "\u{E8BD}",
        21 | 70 | 78 => "\u{E765}",
        22 => "\u{F2B7}",
        23 => "\u{E701}",
        24 | 65 => "\u{E713}",
        25 => "\u{E74D}",
        26 => "\u{EDA7}",
        28 => "\u{E950}",
        31 | 69 => "\u{E7C4}",
        35 | 62 => "\u{E70E}",
        36 | 53 | 59 | 80 => "\u{E823}",
        37 | 60 | 71 => "\u{E8A9}",
        38 | 104 => "\u{E962}",
        39 | 87 => "\u{E7BA}",
        44 | 46 | 47 | 48 => "\u{E722}",
        45 => "\u{E71E}",
        49 | 89 => "\u{F0E3}",
        50 => "\u{E74E}",
        51 | 58 | 85 | 86 | 88 => "\u{E767}",
        52 => "\u{E898}",
        54..=57 | 81 | 82 | 102 => "\u{E787}",
        61 => "\u{E708}",
        66 | 68 => "\u{E7F4}",
        67 | 93 => "\u{E7E8}",
        72 | 77 => "\u{E8AC}",
        73 => "\u{E8CB}",
        74 | 76 => "\u{E8A5}",
        75 => "\u{E8B9}",
        79 => "\u{E702}",
        90 => "\u{E72E}",
        91 => "\u{E708}",
        92 => "\u{E777}",
        94 | 98 => "\u{E823}",
        95 => "\u{F3B1}",
        96 => "\u{E748}",
        97 => "\u{E7C4}",
        100 => "\u{E765}",
        _ => return None,
    })
}

fn bar_opt(id: u8) -> Option<&'static str> {
    Some(match id {
        0..=4 | 31 => "\u{EC11}",
        5 | 16 | 27 | 29 => "\u{E916}",
        6 | 8 => "\u{E8A9}",
        7 => "\u{E70E}",
        9 => "\u{E740}",
        10 => "\u{EA8F}",
        11 => "\u{E75B}",
        12 => "\u{E8E9}",
        13 => "\u{E9D9}",
        14 => "\u{E81C}",
        17..=19 => "\u{E962}",
        20 => "\u{EF3C}",
        21 => "\u{E7F4}",
        22 | 23 => "\u{E8B9}",
        24 => "\u{E823}",
        25 => "\u{E787}",
        26 => "\u{E706}",
        28 => "\u{E774}",
        30 => "\u{E8FC}",
        32 => "\u{E721}",
        33 => "\u{E8FD}",
        34 => "\u{E7F4}",
        80 | 82 => "\u{E8B7}",
        81 => "\u{E787}",
        83 => "\u{E8B7}",
        84 => "\u{E916}",
        _ => return None,
    })
}

fn bar_look(id: u8) -> Option<&'static str> {
    Some(match id {
        0 => "\u{E90E}",
        1 => "\u{ED1A}",
        2 => "\u{E740}",
        3 => "\u{E8A9}",
        4 => "\u{EB42}",
        5 => "\u{E8E3}",
        6 => "\u{E8FC}",
        7 => "\u{E8B9}",
        8 => "\u{E739}",
        9 => "\u{E771}",
        10 => "\u{EC50}",
        _ => return None,
    })
}

/// A switch by the name of its value in the registry.
fn value(name: &str) -> Option<&'static str> {
    Some(match name {
        "ToastEnabled" => "\u{EA8F}", "NOC_GLOBAL_SETTING_ALLOW_NOTIFICATION_SOUND" => "\u{E767}", "NOC_GLOBAL_SETTING_ALLOW_TOASTS_ABOVE_LOCK" => "\u{E72E}",
        "SnapAssist" | "EnableSnapAssistFlyout" | "EnableSnapBar" | "EnableTaskGroups" => "\u{E7C4}", "DisallowShaking" => "\u{E737}",
        "EnableClipboardHistory" => "\u{F0E3}", "CloudClipboardAutomaticUpload" => "\u{E753}", "TaskbarEndTask" => "\u{E90E}", "TaskbarSd" => "\u{E7F4}",
        "HideDrivesWithNoMedia" => "\u{EDA2}", "RestorePreviousStateRecalcBehavior" | "MonitorRemovalRecalcBehavior" => "\u{E7C4}", "CursorDeadzoneJumpingSetting" => "\u{E962}",
        "HideFileExt" => "\u{E8A5}", "Hidden" | "ShowSuperHidden" => "\u{E7B3}", "FullPath" => "\u{E8B7}",
        "EnableTransparency" => "\u{E81E}", "ColorPrevalence" => "\u{E90E}", "DynamicScrollbars" => "\u{E8CB}",
        "Start_TrackDocs" => "\u{E8A5}", "IsEnabled" => "\u{E8EA}", "Start_TrackProgs" | "ShowFrequentList" => "\u{E71D}", "ShowSecondsInSystemClock" => "\u{E823}",
        "UseNexusForGameBarEnabled" | "AutoGameModeEnabled" => "\u{E7FC}", "AppCaptureEnabled" | "HistoricalCaptureEnabled" => "\u{E714}",
        "EnableHwkbTextPrediction" | "MultilingualEnabled" | "EnableHwkbAutocorrection2" => "\u{E8D2}", "CrossDeviceEnabled" => "\u{E8EA}", "PrintScreenKeyForSnippingEnabled" => "\u{E722}",
        "HttpAcceptLanguageOptOut" => "\u{F2B7}", "Enabled" => "\u{E789}", "TailoredExperiencesWithDiagnosticDataEnabled" => "\u{E9D9}",
        n if n.starts_with("SubscribedContent") || n == "ScoobeSystemSettingEnabled" || n == "Start_IrisRecommendations" => "\u{E82F}",
        "AccessibilityMonoMixState" => "\u{E7F6}", "LegacyDefaultPrinterMode" => "\u{E749}", "DisableAutoplay" => "\u{EC57}", "NotifyOnUsbErrors" => "\u{E88E}", "NotifyOnWeakCharger" => "\u{E83E}",
        "AmbientLightingEnabled" | "UseSystemAccentColor" => "\u{E781}", "ControlledByForegroundApp" => "\u{ECAA}", "AudioCaptureEnabled" => "\u{E720}", "ShowNotificationIcon" => "\u{EA8F}",
        "EnableAutoEnhanceDuringPlayback" | "AllowLowResolution" => "\u{E714}", "EnableHDRForPlayback" => "\u{E7F4}", "HasAccepted" => "\u{E720}", "UseBitmapSmoothing" => "\u{E8B9}", "HotkeyEnabled" => "\u{E765}",
        "IsMSACloudSearchEnabled" => "\u{E77B}", "IsAADCloudSearchEnabled" => "\u{E821}", "IsDeviceSearchHistoryEnabled" => "\u{E81C}", "IsDynamicSearchBoxEnabled" => "\u{E82F}", "Invert" => "\u{E7A1}",
        "QuickPair" => "\u{E702}", "04" => "\u{EA99}", "AgentActivationEnabled" => "\u{E720}", "AgentActivationOnLockScreenEnabled" => "\u{E72E}",
        "WinEnterLaunchEnabled" => "\u{E765}", "FollowMouse" => "\u{E962}", "FollowFocus" => "\u{E765}", "FollowCaret" => "\u{E8AC}",
        "StartMenuExperienceHost.exe" => "\u{E8FC}", "Widgets.exe" | "WidgetService.exe" => "\u{ECA5}", "PhoneExperienceHost.exe" => "\u{E8EA}",
        "EnableGoodbye" => "\u{E72E}", "RestartApps" => "\u{E777}", "01" => "\u{EA99}",
        icons::THIS_PC => "\u{E7F4}", icons::RECYCLE_BIN => "\u{E74D}", icons::USERS_FILES => "\u{E77B}", icons::CONTROL_PANEL => "\u{E713}", icons::NETWORK => "\u{E774}",
        _ => return None,
    })
}
