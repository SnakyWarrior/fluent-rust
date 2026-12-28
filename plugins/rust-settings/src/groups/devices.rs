//! Bluetooth & devices: cameras, the touchpad, the pen.

use super::*;
use folds::{plain, push};
use knobs::{Choice, hint, toggle};
use slow::Slow;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;

// ---- cameras ----

#[derive(Clone)]
pub(crate) struct Camera { id: String, name: String, on: bool }

/// Both classes a camera can be of: "Camera", and "Image" of older drivers.
const CLASSES: [&str; 2] = ["{ca3e7ab9-b4c3-4ae6-8251-579ef933890f}", "{6bdd1fc6-810f-11d0-bec7-08002be2092f}"];

/// The cameras plugged in, those turned off too.
fn cameras() -> Vec<Camera> {
    let mut out = vec![];
    for class in CLASSES {
        let class = wide(class);
        let what = CM_GETIDLIST_FILTER_CLASS | CM_GETIDLIST_FILTER_PRESENT;
        unsafe {
            let mut n = 0;
            if CM_Get_Device_ID_List_SizeW(&mut n, class.as_ptr(), what) != CR_SUCCESS || n < 2 { continue; }
            let mut buf = vec![0u16; n as usize];
            if CM_Get_Device_ID_ListW(class.as_ptr(), buf.as_mut_ptr(), n, what) != CR_SUCCESS { continue; }
            for id in buf.split(|&c| c == 0).filter(|s| !s.is_empty()) {
                let (id0, mut dev) = (id.iter().copied().chain([0]).collect::<Vec<_>>(), 0);
                if CM_Locate_DevNodeW(&mut dev, id0.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS { continue; }
                let text = |what: u32| {
                    let (mut b, mut size) = ([0u16; 256], 512);
                    (CM_Get_DevNode_Registry_PropertyW(dev, what, null_mut(), b.as_mut_ptr() as _, &mut size, 0) == CR_SUCCESS).then(|| String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(0)])).filter(|s| !s.is_empty())
                };
                let id = String::from_utf16_lossy(id);
                let name = text(CM_DRP_FRIENDLYNAME).or_else(|| text(CM_DRP_DEVICEDESC)).unwrap_or_else(|| id.clone());
                let (mut status, mut problem) = (0, 0);
                CM_Get_DevNode_Status(&mut status, &mut problem, dev, 0);
                out.push(Camera { id, name, on: problem != CM_PROB_DISABLED });
            }
        }
    }
    out
}
pub(crate) static CAMERAS: Slow<Vec<Camera>> = Slow::new(cameras);

/// Whether `id` is a camera of this PC: nothing else can be turned off this way.
pub(super) fn is_camera(id: &str) -> bool { cameras().iter().any(|c| c.id.eq_ignore_ascii_case(id)) }

pub(super) fn camera_rows() -> Vec<Row> {
    let mut rows = vec![head(t!("Подключённые камеры", "Connected cameras", tw: "已連線的相機"))];
    match CAMERAS.get() {
        None => rows.push(Row::Info(t!("Загрузка…", "Loading…", tw: "載入中…").into(), String::new())),
        Some(all) if all.is_empty() => rows.push(Row::Info(t!("Камер нет", "No cameras", tw: "沒有相機").into(), String::new())),
        Some(all) => for c in all {
            let (what, button): (fn(HWND, &str) -> Option<String>, _) = if c.on { (|_, id| { orders::ask("camera-off", id.into(), t!("Камера выключена", "The camera is off", tw: "相機已停用")); None }, t!("Отключить", "Disable", tw: "停用")) }
                else { (|_, id| { orders::ask("camera-on", id.into(), t!("Камера включена", "The camera is on", tw: "相機已啟用")); None }, t!("Включить", "Enable", tw: "啟用")) };
            rows.extend(plain(folds::key(&c.id), true, &c.name, if c.on { t!("Работает", "Ready to use", tw: "可以使用") } else { t!("Отключена", "Turned off", tw: "已停用") }, "\u{E722}", vec![
                push(t!("Камера для всех приложений", "This camera, for every app", tw: "所有應用程式的此相機"), button, Cmd::With(what, c.id)),
                push(t!("Проверить изображение", "Look at its picture", tw: "檢視影像"), t!("Открыть", "Open", tw: "開啟"), Cmd::Open("microsoft.windows.camera:".into(), String::new())),
            ]));
        },
    }
    rows.extend([related(), Row::Link(t!("Каким приложениям можно пользоваться камерой", "Which apps may use the camera", tw: "哪些應用程式可以使用相機").into(), "\u{E72E}", Cmd::OpenPage(PRIVACY_PAGE))]);
    rows
}

// ---- the touchpad ----

/// A switch of the touchpad; Windows writes 1 or all ones for "on".
macro_rules! pad_switch { ($label:expr, $name:literal) => { knobs::switch($label, || Some(pad($name).unwrap_or(1) != 0), || set_pad($name, u32::from(pad($name) == Some(0))), "\u{EFA5}") } }

const PAD: &str = r"Software\Microsoft\Windows\CurrentVersion\PrecisionTouchPad";
fn pad(name: &str) -> Option<u32> { sys::dword(HKEY_CURRENT_USER, PAD, name) }
fn set_pad(name: &str, v: u32) { _ = sys::set_hkcu_dword(PAD, name, v); }

static PAD_SPEED: Choice = Choice {
    glyph: "\u{E962}",
    items: || (1..=10).map(|i| i.to_string()).collect(),
    cur: || Some((pad("CursorSpeed").unwrap_or(10).clamp(2, 20) as usize / 2) - 1),
    set: |i| set_pad("CursorSpeed", (i as u32 + 1) * 2),
};
static PAD_FEEL: Choice = Choice {
    glyph: "\u{EFA5}",
    items: || [t!("Самая высокая", "Most sensitive", tw: "最高敏感度"), t!("Высокая", "High sensitivity", tw: "高敏感度"), t!("Средняя", "Medium sensitivity", tw: "中敏感度"), t!("Низкая", "Low sensitivity", tw: "低敏感度")].map(String::from).to_vec(),
    cur: || Some(pad("AAPThreshold").unwrap_or(2).min(3) as usize),
    set: |i| set_pad("AAPThreshold", i.min(3) as u32),
};
static PAD_WAY: Choice = Choice {
    glyph: "\u{EC8F}",
    items: || vec![t!("Движение вниз прокручивает вверх", "Down motion scrolls up", tw: "向下移動時向上捲動").into(), t!("Движение вниз прокручивает вниз", "Down motion scrolls down", tw: "向下移動時向下捲動").into()],
    cur: || Some((pad("ScrollDirection").unwrap_or(0) != 0) as usize),
    set: |i| set_pad("ScrollDirection", if i == 0 { 0 } else { 1 }),
};
/// What three or four fingers do: nothing, the desktops, the apps, the volume.
fn swipes() -> Vec<String> {
    [t!("Ничего", "Nothing", tw: "無"), t!("Переключение приложений и показ рабочего стола", "Switch apps and show desktop", tw: "切換應用程式並顯示桌面"), t!("Переключение рабочих столов", "Switch desktops and show desktop", tw: "切換桌面並顯示桌面"), t!("Звук и громкость", "Change audio and volume", tw: "變更音訊與音量")].map(String::from).to_vec()
}
/// None: gestures of the user's own.
fn swipe(name: &str, usual: u32) -> Option<usize> { pad(name).or(Some(usual)).filter(|&v| v <= 3).map(|v| v as usize) }
static THREE: Choice = Choice { glyph: "\u{EDA4}", items: swipes, cur: || swipe("ThreeFingerSlideEnabled", 1), set: |i| set_pad("ThreeFingerSlideEnabled", i.min(3) as u32) };
static FOUR: Choice = Choice { glyph: "\u{EDA4}", items: swipes, cur: || swipe("FourFingerSlideEnabled", 2), set: |i| set_pad("FourFingerSlideEnabled", i.min(3) as u32) };

pub(super) fn touchpad() -> bool { sys::dword(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\PrecisionTouchPad\Status", "Enabled").is_some() }
pub(super) fn pen() -> bool { (unsafe { GetSystemMetrics(SM_DIGITIZER) }) as u32 & (NID_INTEGRATED_PEN | NID_EXTERNAL_PEN) != 0 }

pub(super) fn touchpad_rows() -> Vec<Row> {
    if !touchpad() { return vec![Row::Info(t!("Сенсорной панели нет", "This PC has no precision touchpad", tw: "此電腦沒有精確式觸控板").into(), String::new())]; }
    let mut rows = vec![
        toggle(t!("Сенсорная панель", "Touchpad", tw: "觸控板"), "", r"Software\Microsoft\Windows\CurrentVersion\PrecisionTouchPad\Status", "Enabled", 1, 1),
        pad_switch!(t!("Не выключать, когда подключена мышь", "Leave touchpad on when a mouse is connected", tw: "連接滑鼠時保持觸控板開啟"), "LeaveOnWithMouse"),
        PAD_SPEED.row(t!("Скорость указателя", "Cursor speed", tw: "游標速度")),
        head(t!("Жесты и взаимодействие", "Gestures & interaction", tw: "手勢與互動")),
    ];
    rows.extend(plain("pad-taps", true, t!("Касания", "Taps", tw: "點選"), t!("Чувствительность, касания", "Touchpad sensitivity, tapping", tw: "觸控板敏感度、點選"), "\u{EFA5}", vec![
        PAD_FEEL.row(t!("Чувствительность", "Touchpad sensitivity", tw: "觸控板敏感度")),
        pad_switch!(t!("Касание одним пальцем — щелчок", "Tap with a single finger to single-click", tw: "以單指點選來按一下"), "TapsEnabled"),
        pad_switch!(t!("Касание двумя пальцами — правый щелчок", "Tap with two fingers to right-click", tw: "以兩指點選來按右鍵"), "TwoFingerTapEnabled"),
        pad_switch!(t!("Двойное касание и перетаскивание", "Tap twice and drag to multi-select", tw: "點兩下並拖曳以多重選取"), "TapAndDrag"),
        pad_switch!(t!("Правый нижний угол — правый щелчок", "Press the lower right corner to right-click", tw: "按右下角以按右鍵"), "RightClickZoneEnabled"),
    ]));
    rows.extend(plain("pad-scroll", false, t!("Прокрутка и масштаб", "Scroll & zoom", tw: "捲動和縮放"), t!("Жесты, направление", "Gestures, scrolling direction", tw: "手勢、捲動方向"), "\u{E740}", vec![
        pad_switch!(t!("Прокрутка двумя пальцами", "Drag two fingers to scroll", tw: "以兩指拖曳來捲動"), "PanEnabled"),
        PAD_WAY.row(t!("Направление прокрутки", "Scrolling direction", tw: "捲動方向")),
        pad_switch!(t!("Масштаб сведением пальцев", "Pinch to zoom", tw: "捏合以縮放"), "ZoomEnabled"),
    ]));
    rows.extend(plain("pad-three", false, t!("Жесты тремя пальцами", "Three-finger gestures", tw: "三指手勢"), "", "\u{EDA4}", vec![THREE.row(t!("Проведение", "Swipes", tw: "撥動"))]));
    rows.extend(plain("pad-four", false, t!("Жесты четырьмя пальцами", "Four-finger gestures", tw: "四指手勢"), "", "\u{EDA4}", vec![FOUR.row(t!("Проведение", "Swipes", tw: "撥動"))]));
    rows.push(Row::Caption(t!("Некоторые изменения действуют со следующего входа", "Some of these take hold at the next sign-in", tw: "部分變更會在下次登入時生效").into()));
    rows
}

// ---- the pen ----

/// A right-handed person's menus open at the left of the hand.
static HAND: Choice = Choice {
    glyph: "\u{EDC6}",
    items: || vec![t!("Левой рукой", "Left hand", tw: "左手").into(), t!("Правой рукой", "Right hand", tw: "右手").into()],
    cur: || Some((unsafe { GetSystemMetrics(SM_MENUDROPALIGNMENT) } != 0) as usize),
    set: |i| _ = unsafe { SystemParametersInfoW(SPI_SETMENUDROPALIGNMENT, i as u32, null_mut(), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) },
};

fn rings() -> Option<bool> { let mut v = 0u32; (unsafe { SystemParametersInfoW(SPI_GETPENVISUALIZATION, 0, &mut v as *mut u32 as _, 0) } != 0).then_some(v != 0) }
fn flip_rings() { if let Some(on) = rings() { unsafe { SystemParametersInfoW(SPI_SETPENVISUALIZATION, 0, if on { 0 } else { 0x23 } as *mut _, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) }; } } // 0x23: PENVISUALIZATION_ON

pub(super) fn pen_rows() -> Vec<Row> {
    vec![
        hint(HAND.row(t!("Какой рукой вы пишете", "Choose which hand you write with", tw: "選擇您用來書寫的手")), t!("Меню открываются с другой стороны", "Menus open away from it", tw: "選單會在另一側開啟")),
        hint(knobs::switch(t!("Визуальные эффекты пера", "Show visual effects", tw: "顯示視覺效果"), rings, flip_rings, "\u{EDC6}"), t!("Круги там, где перо коснулось экрана", "Rings where the pen touched the screen", tw: "在手寫筆觸碰螢幕處顯示圓環")),
    ]
}

/// Reading changes nothing.
#[cfg(test)]
#[test]
fn only_a_camera_can_be_turned_off_and_every_choice_has_a_place() {
    assert!(!is_camera("") && !is_camera(r"ROOT\BASICDISPLAY\0000"));
    for c in [&PAD_SPEED, &PAD_FEEL, &PAD_WAY, &THREE, &FOUR, &HAND] { assert!((c.cur)().is_none_or(|i| i < (c.items)().len())); }
}
