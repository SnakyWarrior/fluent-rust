//! Accessibility › Contrast themes: Windows' four, by the parameter of Windows that turns them on.

use super::*;
use knobs::{Choice, hint};
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};

/// Windows' name of a scheme (what it stores) and the name it shows, in the order of its list.
const SCHEMES: [(&str, fn() -> &'static str); 4] = [
    ("High Contrast Black", || t!("Водный", "Aquatic", tw: "水生")),
    ("High Contrast White", || t!("Пустыня", "Desert", tw: "沙漠")),
    ("High Contrast #1", || t!("Сумерки", "Dusk", tw: "黃昏")),
    ("High Contrast #2", || t!("Ночное небо", "Night sky", tw: "夜空")),
];

fn read() -> Option<(HIGHCONTRASTW, String)> {
    unsafe {
        let mut hc: HIGHCONTRASTW = std::mem::zeroed();
        hc.cbSize = size_of::<HIGHCONTRASTW>() as u32;
        if SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.cbSize, &mut hc as *mut _ as _, 0) == 0 { return None; }
        let name = if hc.lpszDefaultScheme.is_null() { String::new() } else { windows::core::PCWSTR(hc.lpszDefaultScheme).to_string().unwrap_or_default() };
        Some((hc, name))
    }
}

/// Turning one on or off repaints every window, and Windows waits for them: not on the window's own thread.
fn set(i: usize) {
    std::thread::spawn(move || {
        let Some((mut hc, _)) = read() else { return };
        let mut scheme = i.checked_sub(1).and_then(|i| SCHEMES.get(i)).map(|s| wide(s.0));
        match &mut scheme {
            Some(s) => (hc.dwFlags, hc.lpszDefaultScheme) = (hc.dwFlags | HCF_HIGHCONTRASTON, s.as_mut_ptr()),
            None => hc.dwFlags &= !HCF_HIGHCONTRASTON,
        }
        unsafe { SystemParametersInfoW(SPI_SETHIGHCONTRAST, hc.cbSize, &mut hc as *mut _ as _, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) };
        ping();
    });
}

static CONTRAST: Choice = Choice {
    glyph: "\u{E7A1}",
    items: || std::iter::once(t!("Нет", "None", tw: "無").to_string()).chain(SCHEMES.iter().map(|s| (s.1)().to_string())).collect(),
    cur: || read().map(|(hc, name)| if hc.dwFlags & HCF_HIGHCONTRASTON == 0 { 0 } else { SCHEMES.iter().position(|s| s.0 == name).map_or(0, |i| i + 1) }),
    set,
};

pub(super) fn rows() -> Vec<Row> {
    let mut rows = vec![
        hint(CONTRAST.row(t!("Контрастные темы", "Contrast themes", tw: "對比佈景主題")), t!("Изменение займёт несколько секунд", "Changing it takes a few seconds", tw: "變更需要幾秒鐘")),
        related(),
        page(COLORS_PAGE, t!("Цвет элементов, прозрачность, режим", "Accent color, transparency effects, color theme", tw: "輔色、透明效果、色彩佈景主題")),
        page(WALL_PAGE, t!("Изображение, цвет, слайд-шоу", "Background image, color, slideshow", tw: "背景影像、色彩、投影片放映")),
    ];
    rows.extend(folds::help("help-contrast", t!("Контрастные темы", "Contrast themes", tw: "對比佈景主題"), &[
        (t!("Настройка контраста цветов", "Changing color contrast in Windows", tw: "變更 Windows 中的色彩對比"), "https://support.microsoft.com/windows/change-color-contrast-in-windows-fedc744c-90ac-69df-aed5-c8a90125e696"),
    ]));
    rows
}
