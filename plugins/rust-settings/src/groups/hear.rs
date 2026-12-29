//! Accessibility › Hearing: mono sound, flashes for sounds, captions.

use super::*;
use folds::{plain, push_with};
use knobs::{Choice, hint, toggle};
use windows_sys::Win32::UI::Accessibility::{SOUNDSENTRYW, SSF_SOUNDSENTRYON, SSWF_DISPLAY, SSWF_NONE, SSWF_TITLE, SSWF_WINDOW};

fn sentry() -> Option<SOUNDSENTRYW> {
    unsafe {
        let mut s: SOUNDSENTRYW = std::mem::zeroed();
        s.cbSize = size_of::<SOUNDSENTRYW>() as u32;
        (SystemParametersInfoW(SPI_GETSOUNDSENTRY, s.cbSize, &mut s as *mut _ as _, 0) != 0).then_some(s)
    }
}
const FLASH: [u32; 4] = [SSWF_NONE, SSWF_TITLE, SSWF_WINDOW, SSWF_DISPLAY];
static FLASHES: Choice = Choice {
    glyph: "\u{E7F8}",
    items: || [t!("Никогда", "Never", tw: "永不"), t!("Мигает заголовок активного окна", "Flash the title bar of the active window", tw: "使用中視窗的標題列閃爍"), t!("Мигает активное окно", "Flash the active window", tw: "使用中視窗閃爍"), t!("Мигает весь экран", "Flash the entire screen", tw: "整個螢幕閃爍")].map(String::from).to_vec(),
    cur: || sentry().map(|s| if s.dwFlags & SSF_SOUNDSENTRYON == 0 { 0 } else { FLASH.iter().position(|&f| f == s.iWindowsEffect).unwrap_or(0) }),
    set: |i| if let (Some(mut s), Some(&f)) = (sentry(), FLASH.get(i)) {
        s.iWindowsEffect = f;
        s.dwFlags = if f == SSWF_NONE { s.dwFlags & !SSF_SOUNDSENTRYON } else { s.dwFlags | SSF_SOUNDSENTRYON };
        unsafe { SystemParametersInfoW(SPI_SETSOUNDSENTRY, s.cbSize, &mut s as *mut _ as _, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) };
    },
};

pub(super) fn mono() -> Row {
    toggle(t!("Монозвук", "Mono audio", tw: "單聲道音訊"), t!("Левый и правый каналы вместе; вступит в силу после следующего входа", "Combine left and right audio channels into one; takes effect after you sign in again", tw: "將左右聲道合併為一；重新登入後生效"), r"Software\Microsoft\Multimedia\Audio", "AccessibilityMonoMixState", 1, 0)
}

pub(super) fn audio() -> Vec<Row> {
    vec![
        mono(),
        FLASHES.row(t!("Мигать экраном при звуковых уведомлениях", "Flash my screen during audio notifications", tw: "音訊通知期間閃爍我的螢幕")),
        related(),
        page(1, t!("Громкость, вывод, ввод", "Volume levels, output, input", tw: "音量、輸出、輸入")),
        page(more::id("closedcaptioning"), t!("Вид субтитров", "How captions look", tw: "輔助字幕的外觀")),
    ]
}

/// Accessibility › Speech: the PC by voice.
pub(super) fn by_voice() -> Vec<Row> {
    vec![
        hint(push_with("\u{E720}", t!("Голосовой доступ", "Voice access", tw: "語音存取"), t!("Включить", "Turn on", tw: "開啟"), Cmd::Run(|h| run_file(h, "VoiceAccess.exe", ""))), t!("Управление компьютером и ввод текста голосом", "Control your PC and write text using only your voice", tw: "只用您的聲音控制電腦並撰寫文字")),
        hint(push_with("\u{E765}", t!("Голосовой ввод", "Voice typing", tw: "語音輸入"), t!("Начать", "Start", tw: "開始"), Cmd::Run(|_| { see::press(&[windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_LWIN, u16::from(b'H')]); None })), t!("Win+H в любом поле для текста", "Windows + H in any text box", tw: "在任何文字方塊中按 Windows + H")),
        related(),
        more::row("privacy-speech"),
        more::row("speech"),
    ]
}

// ---- captions: the values of Windows.Media.ClosedCaptioning, kept by the user's registry ----

const CC: &str = r"Software\Microsoft\Windows\CurrentVersion\ClosedCaptioning";

fn read(name: &str, count: usize) -> Option<usize> { Some(sys::dword(HKEY_CURRENT_USER, CC, name).unwrap_or(0) as usize).filter(|&v| v < count) }
fn write(name: &str, i: usize) { sys::set_hkcu_dword(CC, name, i as u32); }

fn colors() -> Vec<String> {
    [t!("По умолчанию", "Default", tw: "預設"), t!("Белый", "White", tw: "白色"), t!("Чёрный", "Black", tw: "黑色"), t!("Красный", "Red", tw: "紅色"), t!("Зелёный", "Green", tw: "綠色"), t!("Синий", "Blue", tw: "藍色"), t!("Жёлтый", "Yellow", tw: "黃色"), t!("Пурпурный", "Magenta", tw: "洋紅色"), t!("Голубой", "Cyan", tw: "青色")].map(String::from).to_vec()
}
fn opacities() -> Vec<String> { [t!("По умолчанию", "Default", tw: "預設"), "100%", "75%", "25%", "0%"].map(String::from).to_vec() }

macro_rules! kept { ($id:ident, $glyph:literal, $name:literal, $items:expr) => {
    static $id: Choice = Choice { glyph: $glyph, items: $items, cur: || read($name, ($items)().len()), set: |i| write($name, i) };
} }
kept!(COLOR, "\u{E8D3}", "CaptionColor", colors);
kept!(CLEAR, "\u{E8D3}", "CaptionOpacity", opacities);
kept!(BIG, "\u{E8E9}", "CaptionSize", || [t!("По умолчанию", "Default", tw: "預設"), "50%", "100%", "150%", "200%"].map(String::from).to_vec());
kept!(FACE, "\u{E8D2}", "CaptionFontStyle", || [t!("По умолчанию", "Default", tw: "預設"), "Mono serif", "Proportional serif", "Mono sans serif", "Proportional sans serif", "Casual", "Cursive", "Small caps"].map(String::from).to_vec());
kept!(EDGE, "\u{E8D2}", "CaptionEdgeEffect", || [t!("По умолчанию", "Default", tw: "預設"), t!("Нет", "None", tw: "無"), t!("Выпуклый", "Raised", tw: "凸起"), t!("Вдавленный", "Depressed", tw: "凹陷"), t!("Контур", "Uniform", tw: "均勻"), t!("Тень", "Drop shadow", tw: "下拉式陰影")].map(String::from).to_vec());
kept!(BACK, "\u{E771}", "BackgroundColor", colors);
kept!(BACK_CLEAR, "\u{E771}", "BackgroundOpacity", opacities);
kept!(WINDOW, "\u{E7C4}", "RegionColor", colors);
kept!(WINDOW_CLEAR, "\u{E7C4}", "RegionOpacity", opacities);

pub(super) fn captions() -> Vec<Row> {
    let color = t!("Цвет", "Color", tw: "色彩");
    let clear = t!("Непрозрачность", "Opacity", tw: "不透明度");
    let mut rows = vec![hint(push_with("\u{E7F0}", t!("Живые субтитры", "Live captions", tw: "即時輔助字幕"), t!("Включить", "Turn on", tw: "開啟"), Cmd::Run(|h| run_file(h, "LiveCaptions.exe", ""))), t!("Субтитры для любой речи на этом компьютере", "Captions for any speech on this PC", tw: "為此電腦上的任何語音顯示字幕"))];
    rows.push(head(t!("Стиль субтитров", "Caption style", tw: "輔助字幕樣式")));
    rows.extend(plain("cc-text", true, t!("Текст", "Text", tw: "文字"), "", "\u{E8D2}", vec![COLOR.row(color), CLEAR.row(clear), BIG.row(t!("Размер", "Size", tw: "大小")), FACE.row(t!("Стиль шрифта", "Font style", tw: "字型樣式")), EDGE.row(t!("Эффект", "Effect", tw: "效果"))]));
    rows.extend(plain("cc-back", false, t!("Фон субтитров", "Caption background", tw: "輔助字幕背景"), "", "\u{E771}", vec![BACK.row(color), BACK_CLEAR.row(clear)]));
    rows.extend(plain("cc-window", false, t!("Фон окна", "Window background", tw: "視窗背景"), "", "\u{E7C4}", vec![WINDOW.row(color), WINDOW_CLEAR.row(clear)]));
    rows
}
