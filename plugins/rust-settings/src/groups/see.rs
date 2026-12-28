//! Accessibility › Vision: text size, visual effects, the pointer, the text cursor, the magnifier, color filters, Narrator.

use super::*;
use folds::push_with;
use knobs::{Choice, hint, switch, toggle};
use std::ffi::c_void;
use winrust_common::reg;

const EASE: &str = r"HKCU\Software\Microsoft\Accessibility";
const CURSORS: &str = r"HKCU\Control Panel\Cursors";
const FILTER: &str = r"Software\Microsoft\ColorFiltering";
const MAGNIFIER: &str = r"Software\Microsoft\ScreenMagnifier";
const KEEP: u32 = SPIF_UPDATEINIFILE | SPIF_SENDCHANGE;

fn nearest(list: &[u32], v: u32) -> usize { (0..list.len()).min_by_key(|&i| list[i].abs_diff(v)).unwrap_or(0) }

// ---- text size ----

const SIZES: [u32; 8] = [100, 110, 120, 130, 150, 175, 200, 225];
static TEXT: Choice = Choice {
    glyph: "\u{E8E9}",
    items: || SIZES.iter().map(|s| format!("{s}%")).collect(),
    cur: || Some(nearest(&SIZES, reg::get_dword(EASE, "TextScaleFactor").unwrap_or(100))),
    set: |i| if let Some(&s) = SIZES.get(i) { reg::set_dword(EASE, "TextScaleFactor", s); },
};

pub(super) fn text_size() -> Vec<Row> {
    let mut rows = vec![
        hint(TEXT.row(t!("Размер текста", "Text size", tw: "文字大小")), t!("Текст Windows и приложений; вступит в силу после следующего входа", "Text throughout Windows and your apps; takes effect after you sign in again", tw: "Windows 與應用程式的文字；重新登入後生效")),
        related(),
        page(0, t!("Масштаб всего на экране", "The size of everything on the screen", tw: "螢幕上所有項目的大小")),
        page(CONTRAST_PAGE, background::contrast_about()),
    ];
    rows.extend(folds::help("help-text", t!("Размер текста", "Text size", tw: "文字大小"), &[]));
    rows
}

pub(super) fn effects() -> Vec<Row> {
    let mut rows = vec![
        toggle(t!("Всегда показывать полосы прокрутки", "Always show scrollbars", tw: "一律顯示捲軸"), "", r"Control Panel\Accessibility", "DynamicScrollbars", 0, 1),
        toggle(t!("Эффекты прозрачности", "Transparency effects", tw: "透明效果"), t!("Фон некоторых окон просвечивает", "Make some window backgrounds see-through", tw: "讓部分視窗背景透明"), PERSONALIZE, "EnableTransparency", 1, 1),
    ];
    rows.extend(personal::material_rows());
    rows.extend([
        switch(t!("Эффекты анимации", "Animation effects", tw: "動畫效果"), knobs::animations, knobs::flip_animations, "\u{E768}"),
        knobs::NOTE_TIME.row(t!("Скрывать уведомления через", "Dismiss notifications after this amount of time", tw: "在此時間後關閉通知")),
    ]);
    rows
}

// ---- the pointer ----

/// The files of a pointer scheme go to these values, in this order (winuser's own).
const PARTS: [&str; 17] = ["Arrow", "Help", "AppStarting", "Wait", "Crosshair", "IBeam", "NWPen", "No", "SizeNS", "SizeWE", "SizeNWSE", "SizeNESW", "SizeAll", "UpArrow", "Hand", "Pin", "Person"];
const SCHEMES: [(&str, fn() -> &'static str); 3] = [
    ("Windows Aero", || t!("Белый", "White", tw: "白色")), ("Windows Black", || t!("Чёрный", "Black", tw: "黑色")), ("Windows Inverted", || t!("Инверсия", "Inverted", tw: "反轉")),
];

static STYLE: Choice = Choice {
    glyph: "\u{E8B0}",
    items: || SCHEMES.iter().map(|s| (s.1)().to_string()).collect(),
    cur: || {
        let file = reg::get_text(CURSORS, "Arrow").unwrap_or_default().to_lowercase();
        let name = file.rsplit('\\').next().unwrap_or_default();
        if name.is_empty() || name.starts_with("aero") { Some(0) } else if name.starts_with("arrow_r") { Some(1) } else if name.starts_with("arrow_i") { Some(2) } else { None }
    },
    set: |i| {
        let Some((scheme, _)) = SCHEMES.get(i) else { return };
        let Some(files) = reg::get_text(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Control Panel\Cursors\Schemes", scheme) else { return };
        for (part, file) in PARTS.iter().zip(files.split(',')) { _ = reg::set_str_err(CURSORS, part, file.trim(), true); }
        reg::set_text(CURSORS, "", scheme);
        reg::set_dword(CURSORS, "Scheme Source", 2);
        reg::set_dword(EASE, "CursorType", i as u32);
        unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, null_mut(), KEEP) };
    },
};

/// Windows' 1 to 15: 32 px, and 16 more for each step.
static BIG: Choice = Choice {
    glyph: "\u{E8B0}",
    items: || (1..=15).map(|n: u32| n.to_string()).collect(),
    cur: || Some((reg::get_dword(CURSORS, "CursorBaseSize").unwrap_or(32).clamp(32, 256) as usize - 32) / 16),
    set: |i| {
        const SPI_SETCURSORSIZE: u32 = 0x2029; // what Windows' own slider sends; not in winuser.h
        let px = 32 + 16 * i.min(14) as u32;
        reg::set_dword(CURSORS, "CursorBaseSize", px);
        reg::set_dword(EASE, "CursorSize", i as u32 + 1);
        unsafe { SystemParametersInfoW(SPI_SETCURSORSIZE, 0, px as usize as *mut c_void, KEEP) };
    },
};

fn touch() -> Option<bool> {
    let mut v = 0u32;
    (unsafe { SystemParametersInfoW(SPI_GETCONTACTVISUALIZATION, 0, &mut v as *mut u32 as _, 0) } != 0).then_some(v != 0)
}
fn flip_touch() { if let Some(on) = touch() { unsafe { SystemParametersInfoW(SPI_SETCONTACTVISUALIZATION, 0, usize::from(!on) as *mut c_void, KEEP) }; } }

pub(super) fn pointer() -> Vec<Row> {
    vec![
        head(t!("Указатель мыши", "Mouse pointer", tw: "滑鼠指標")),
        STYLE.row(t!("Стиль указателя", "Mouse pointer style", tw: "滑鼠指標樣式")),
        BIG.row(t!("Размер", "Size", tw: "大小")),
        head(t!("Касание", "Touch", tw: "觸控")),
        hint(switch(t!("Индикатор касания", "Touch indicator", tw: "觸控指示器"), touch, flip_touch, "\u{E815}"), t!("Круг там, где вы коснулись экрана", "A circle where you touch the screen", tw: "在您觸控螢幕的位置顯示圓圈")),
        related(),
        page(MOUSE_PAGE, t!("Кнопки, скорость указателя, прокрутка", "Buttons, mouse pointer speed, scrolling", tw: "按鈕、滑鼠指標速度、捲動")),
    ]
}

// ---- the text cursor ----

const WIDE: [u32; 8] = [1, 2, 3, 4, 5, 8, 12, 20];
static CARET: Choice = Choice {
    glyph: "\u{E8AC}",
    items: || WIDE.iter().map(|w| tf!("{} пикс.", "{} px", tw: "{} 像素", w)).collect(),
    cur: || {
        let mut v = 0u32;
        (unsafe { SystemParametersInfoW(SPI_GETCARETWIDTH, 0, &mut v as *mut u32 as _, 0) } != 0).then(|| nearest(&WIDE, v))
    },
    set: |i| if let Some(&w) = WIDE.get(i) { unsafe { SystemParametersInfoW(SPI_SETCARETWIDTH, 0, w as usize as *mut c_void, KEEP) }; },
};

const BLINK: [u32; 5] = [1200, 800, 530, 300, u32::MAX];
static CARET_BLINK: Choice = Choice {
    glyph: "\u{E916}",
    items: || [t!("Очень медленно", "Very slow", tw: "非常慢"), t!("Медленно", "Slow", tw: "慢"), t!("Обычно", "Normal", tw: "一般"), t!("Быстро", "Fast", tw: "快"), t!("Не мигает", "Does not blink", tw: "不閃爍")].map(String::from).to_vec(),
    cur: || Some(match unsafe { GetCaretBlinkTime() } { u32::MAX | 0 => 4, v => nearest(&BLINK[..4], v) }),
    set: |i| if let Some(&ms) = BLINK.get(i) {
        unsafe { SetCaretBlinkTime(ms) };
        reg::set_text(r"HKCU\Control Panel\Desktop", "CursorBlinkRate", &if ms == u32::MAX { "-1".to_string() } else { ms.to_string() });
    },
};

pub(super) fn caret() -> Vec<Row> {
    vec![
        CARET.row(t!("Толщина текстового курсора", "Text cursor thickness", tw: "文字游標粗細")),
        CARET_BLINK.row(t!("Мигание текстового курсора", "Text cursor blink rate", tw: "文字游標閃爍速率")),
        related(),
        page(more::id("mousepointer"), t!("Цвет, размер", "Color, size", tw: "色彩、大小")),
    ]
}

// ---- the magnifier and Narrator ----

fn runs(exe: &str) -> bool { !winrust_common::proc::pids(exe).is_empty() }

/// Presses keys together, as the user would; Windows closes the magnifier only by them.
fn press(keys: &[u16]) {
    let key = |vk: u16, up: bool| {
        let mut i: INPUT = unsafe { std::mem::zeroed() };
        i.r#type = INPUT_KEYBOARD;
        i.Anonymous.ki = KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: 0 };
        i
    };
    let all: Vec<INPUT> = keys.iter().map(|&k| key(k, false)).chain(keys.iter().rev().map(|&k| key(k, true))).collect();
    unsafe { SendInput(all.len() as u32, all.as_ptr(), size_of::<INPUT>() as i32) };
}

/// Our taskbar's magnifier, while it is on.
fn ours() -> bool { unsafe { IsWindowVisible(FindWindowW(windows_sys::w!("topbar_magnify"), std::ptr::null())) != 0 } }
fn magnified() -> Option<bool> { Some(ours() || runs("Magnify.exe")) }
fn flip_magnifier() {
    if magnified() == Some(true) { press(&[VK_LWIN, VK_ESCAPE]) } else { press(&[VK_LWIN, VK_OEM_PLUS]) } // the taskbar answers it, or Windows without it
    std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_millis(1200)); ping(); });
}

const STEPS: [u32; 7] = [5, 10, 25, 50, 100, 150, 200];
static STEP: Choice = Choice {
    glyph: "\u{E8A3}",
    items: || STEPS.iter().map(|s| format!("{s}%")).collect(),
    cur: || Some(nearest(&STEPS, sys::dword(HKEY_CURRENT_USER, MAGNIFIER, "ZoomIncrement").unwrap_or(100))),
    set: |i| if let Some(&s) = STEPS.get(i) { sys::set_hkcu_dword(MAGNIFIER, "ZoomIncrement", s); },
};
static VIEW: Choice = Choice {
    glyph: "\u{E740}",
    items: || [t!("Закреплено", "Docked", tw: "固定"), t!("Во весь экран", "Full screen", tw: "全螢幕"), t!("Лупа", "Lens", tw: "鏡頭")].map(String::from).to_vec(),
    cur: || Some(sys::dword(HKEY_CURRENT_USER, MAGNIFIER, "MagnificationMode").unwrap_or(2).clamp(1, 3) as usize - 1),
    set: |i| _ = sys::set_hkcu_dword(MAGNIFIER, "MagnificationMode", i as u32 + 1),
};

pub(super) fn magnifier() -> Vec<Row> {
    let mut rows = vec![
        hint(switch(t!("Экранная лупа", "Magnifier", tw: "放大鏡"), magnified, flip_magnifier, "\u{E71E}"), t!("Win и плюс включает, Win и Esc выключает", "Windows and plus turns it on, Windows and Esc turns it off", tw: "Windows 鍵和加號開啟，Windows 鍵和 Esc 關閉")),
        STEP.row(t!("Шаг увеличения", "Zoom increment", tw: "縮放增量")),
        toggle(t!("Инвертировать цвета", "Invert colors", tw: "反轉色彩"), "", MAGNIFIER, "Invert", 1, 0),
        toggle(t!("Следить за текстовым курсором", "Follow my text cursor", tw: "跟隨我的文字游標"), "", MAGNIFIER, "FollowCaret", 1, 0),
    ];
    // what only Windows' own magnifier knows, which opens where our taskbar does not run
    if unsafe { FindWindowW(windows_sys::w!("topbar"), std::ptr::null()) }.is_null() {
        rows.extend([
            VIEW.row(t!("Вид", "View", tw: "檢視")),
            toggle(t!("Сглаживать края изображений и текста", "Smooth edges of images and text", tw: "使影像和文字的邊緣平滑"), "", MAGNIFIER, "UseBitmapSmoothing", 1, 1),
            toggle(t!("Следить за указателем мыши", "Follow my mouse pointer", tw: "跟隨我的滑鼠指標"), "", MAGNIFIER, "FollowMouse", 1, 1),
            toggle(t!("Следить за фокусом клавиатуры", "Follow my keyboard focus", tw: "跟隨我的鍵盤焦點"), "", MAGNIFIER, "FollowFocus", 1, 0),
        ]);
    }
    rows
}

pub(super) fn narrator() -> Vec<Row> {
    let start = |hwnd| run_file(hwnd, "narrator.exe", "");
    vec![
        hint(push_with("\u{ED4D}", t!("Экранный диктор", "Narrator", tw: "朗讀程式"), if runs("Narrator.exe") { t!("Работает", "Running", tw: "執行中") } else { t!("Включить", "Turn on", tw: "開啟") }, Cmd::Run(start)),
            t!("Читает вслух то, что на экране; Caps Lock и Esc выключает", "Reads what is on the screen aloud; Caps Lock and Esc turns it off", tw: "朗讀螢幕上的內容；Caps Lock 和 Esc 關閉")),
        toggle(t!("Сочетание клавиш для диктора", "Keyboard shortcut for Narrator", tw: "朗讀程式的鍵盤快速鍵"), "Win+Ctrl+Enter", r"Software\Microsoft\Narrator\NoRoam", "WinEnterLaunchEnabled", 1, 1),
    ]
}

// ---- color filters ----

fn filtered() -> Option<bool> { Some(sys::dword(HKEY_CURRENT_USER, FILTER, "Active") == Some(1)) }
/// Windows' own helper for the shortcut turns them on and off.
fn flip_filter() {
    sys::set_hkcu_dword(FILTER, "HotkeyEnabled", 1); // without it the helper does nothing
    _ = run_file(null_mut(), "AtBroker.exe", "/colorfiltershortcut /resettransferkeys");
    std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_millis(900)); ping(); });
}
/// In the order of Windows' list, with the number it stores.
const KINDS: [(u32, fn() -> &'static str); 6] = [
    (3, || t!("Красный-зелёный (слабый зелёный, дейтеранопия)", "Red-green (green weak, deuteranopia)", tw: "紅綠色（綠色弱，綠色盲）")),
    (4, || t!("Красный-зелёный (слабый красный, протанопия)", "Red-green (red weak, protanopia)", tw: "紅綠色（紅色弱，紅色盲）")),
    (5, || t!("Синий-жёлтый (тританопия)", "Blue-yellow (tritanopia)", tw: "藍黃色（藍色盲）")),
    (0, || t!("Оттенки серого", "Grayscale", tw: "灰階")),
    (2, || t!("Инверсия оттенков серого", "Grayscale inverted", tw: "反轉灰階")),
    (1, || t!("Инверсия", "Inverted", tw: "反轉")),
];
static KIND: Choice = Choice {
    glyph: "\u{E71C}",
    items: || KINDS.iter().map(|k| (k.1)().to_string()).collect(),
    cur: || { let now = sys::dword(HKEY_CURRENT_USER, FILTER, "FilterType").unwrap_or(0); KINDS.iter().position(|k| k.0 == now) },
    set: |i| if let Some(k) = KINDS.get(i) { sys::set_hkcu_dword(FILTER, "FilterType", k.0); },
};

pub(super) fn filters() -> Vec<Row> {
    vec![
        hint(switch(t!("Цветовые фильтры", "Color filters", tw: "色彩篩選"), filtered, flip_filter, "\u{E790}"), t!("Чтобы лучше различать цвета на экране", "Make the colors on the screen easier to tell apart", tw: "讓螢幕上的色彩更容易辨識")),
        KIND.row(t!("Фильтр", "Filter", tw: "篩選")),
        toggle(t!("Сочетание клавиш для фильтров", "Keyboard shortcut for color filters", tw: "色彩篩選的鍵盤快速鍵"), "Win+Ctrl+C", FILTER, "HotkeyEnabled", 1, 0),
    ]
}

/// Reading changes nothing; every list names the value it stands on.
#[cfg(test)]
#[test]
fn every_list_stands_on_one_of_its_values() {
    for c in [&TEXT, &STYLE, &BIG, &CARET, &CARET_BLINK, &STEP, &VIEW, &KIND] { assert!((c.cur)().is_none_or(|i| i < (c.items)().len())); }
}
