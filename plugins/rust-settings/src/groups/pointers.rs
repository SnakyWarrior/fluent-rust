//! Mouse › Mouse pointers: the scheme (Windows' own, those a pack installed, those the user saved) and the picture of every pointer;
//! and what the old Mouse window had besides: double click, trails, finding the pointer.

use super::*;
use folds::{plain, push};
use knobs::{Choice, hint, switch};
use std::ffi::c_void;
use winrust_common::reg;

pub(super) const CURSORS: &str = r"HKCU\Control Panel\Cursors";
const SYSTEM: &str = r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Control Panel\Cursors\Schemes";
const OWN: &str = r"HKCU\Control Panel\Cursors\Schemes";
const KEEP: u32 = SPIF_UPDATEINIFILE | SPIF_SENDCHANGE;

/// The files of a scheme go to these values, in this order (winuser's own).
type Part = (&'static str, fn() -> &'static str);
const PARTS: [Part; 17] = [
    ("Arrow", || t!("Основной режим", "Normal select", tw: "一般選取")), ("Help", || t!("Выбор справки", "Help select", tw: "說明選取")), ("AppStarting", || t!("Фоновый режим", "Working in background", tw: "背景執行")),
    ("Wait", || t!("Занят", "Busy", tw: "忙碌")), ("Crosshair", || t!("Графическое выделение", "Precision select", tw: "精確選取")), ("IBeam", || t!("Выделение текста", "Text select", tw: "文字選取")),
    ("NWPen", || t!("Рукописный ввод", "Handwriting", tw: "手寫")), ("No", || t!("Операция невозможна", "Unavailable", tw: "無法使用")), ("SizeNS", || t!("Изменение вертикальных размеров", "Vertical resize", tw: "垂直調整大小")),
    ("SizeWE", || t!("Изменение горизонтальных размеров", "Horizontal resize", tw: "水平調整大小")), ("SizeNWSE", || t!("Изменение размеров по диагонали 1", "Diagonal resize 1", tw: "對角線調整大小 1")),
    ("SizeNESW", || t!("Изменение размеров по диагонали 2", "Diagonal resize 2", tw: "對角線調整大小 2")), ("SizeAll", || t!("Перемещение", "Move", tw: "移動")), ("UpArrow", || t!("Специальное выделение", "Alternate select", tw: "其他選取")),
    ("Hand", || t!("Выбор ссылки", "Link select", tw: "連結選取")), ("Pin", || t!("Выбор места", "Location select", tw: "位置選取")), ("Person", || t!("Выбор человека", "Person select", tw: "人員選取")),
];

/// Name, files, whether Windows brought it (2) or the user (1).
struct Scheme { name: String, files: String, source: u32 }

fn schemes() -> Vec<Scheme> {
    let of = |key: &str, source| {
        let mut all: Vec<Scheme> = reg::values(key).into_iter().filter(|v| !v.0.is_empty()).filter_map(|(name, ty, b)| Some(Scheme { files: reg::text(ty, &b)?, name, source })).collect();
        all.sort_by_key(|s| s.name.to_lowercase());
        all
    };
    let mut all = of(SYSTEM, 2);
    all.extend(of(OWN, 1));
    all
}

/// Puts the files of a scheme in place; a pointer it has none for goes back to Windows' own.
pub(super) fn apply(name: &str, files: &str, source: u32) {
    let mut files = files.split(',').map(str::trim);
    for (part, _) in PARTS { _ = reg::set_str_err(CURSORS, part, files.next().unwrap_or_default(), true); }
    reg::set_text(CURSORS, "", name);
    reg::set_dword(CURSORS, "Scheme Source", source);
    seen();
}

/// One of Windows' own schemes, by its name.
pub(super) fn apply_system(name: &str) -> bool {
    let files = reg::get_text(SYSTEM, name);
    if let Some(f) = &files { apply(name, f, 2); }
    files.is_some()
}

fn seen() { unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, null_mut(), KEEP) }; }

/// The first is what Windows starts with, whatever it is called here.
const FIRST: &str = "Windows Default";
fn current(all: &[Scheme]) -> Option<usize> {
    let now = reg::get_text(CURSORS, "").unwrap_or_default();
    if now.is_empty() || now == FIRST { return Some(0); }
    all.iter().position(|s| s.name.eq_ignore_ascii_case(&now)).map(|i| i + 1)
}
static SCHEME: Choice = Choice {
    glyph: "\u{E8B0}",
    items: || std::iter::once(t!("По умолчанию", "Windows default", tw: "Windows 預設").to_string()).chain(schemes().into_iter().map(|s| s.name)).collect(),
    cur: || current(&schemes()),
    set: |i| match i.checked_sub(1) {
        None => if let Some(files) = reg::get_text(SYSTEM, "Windows Aero") { apply(FIRST, &files, 2) },
        Some(i) => if let Some(s) = schemes().get(i) { apply(&s.name, &s.files, s.source) },
    },
};

/// The file of a pointer now, with its %variables% resolved; empty: Windows' own.
pub(crate) fn file(part: &str) -> String {
    let raw = reg::get_text(CURSORS, part).unwrap_or_default();
    let mut out = [0u16; 512];
    let n = unsafe { windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW(wide(&raw).as_ptr(), out.as_mut_ptr(), 512) } as usize;
    if n == 0 || n > 512 { raw } else { String::from_utf16_lossy(&out[..n - 1]) }
}

/// Asks for another picture of one pointer.
pub(crate) fn choose(hwnd: HWND, part: &'static str) -> Option<String> {
    let now = file(part);
    let folder = std::path::Path::new(&now).parent().filter(|p| p.is_dir()).map(|p| p.to_path_buf()).unwrap_or_else(|| std::path::Path::new(&winrust_common::launch::windows_dir()).join("Cursors"));
    let picked = winrust_picker::file_in(hwnd, Some(&folder), &format!("{}|*.cur;*.ani;*.ico", t!("Указатели", "Pointers", tw: "指標")))?;
    let done = reg::set_str_err(CURSORS, part, &picked.to_string_lossy(), true).is_ok();
    seen();
    (!done).then(|| t!("Не удалось изменить указатель", "Could not change the pointer", tw: "無法變更指標").into())
}

fn save(hwnd: HWND) -> Option<String> {
    let v = forms::ask(hwnd, t!("Сохранить схему", "Save scheme", tw: "儲存配置"), t!("Сохранить", "Save", tw: "儲存"), vec![forms::line(t!("Имя схемы", "Name of the scheme", tw: "配置名稱"), "")], |v| {
        let name = v[0].trim();
        if name.is_empty() || name.chars().count() > 60 || name.contains(['\\', ',']) { return Err(t!("Введите имя без \\ и запятых", "Type a name without \\ or commas", tw: "請輸入不含 \\ 或逗號的名稱").into()); }
        if schemes().iter().any(|s| s.source == 2 && s.name.eq_ignore_ascii_case(name)) { return Err(t!("Так называется схема Windows", "Windows has a scheme of this name", tw: "Windows 已有同名配置").into()); }
        Ok(())
    })?;
    let files = PARTS.map(|p| reg::get_text(CURSORS, p.0).unwrap_or_default()).join(",");
    if reg::set_str_err(OWN, v[0].trim(), &files, true).is_err() { return Some(t!("Не удалось сохранить", "Could not save it", tw: "無法儲存").into()); }
    reg::set_text(CURSORS, "", v[0].trim());
    reg::set_dword(CURSORS, "Scheme Source", 1);
    Some(t!("Схема сохранена", "The scheme is saved", tw: "已儲存配置").into())
}

/// The row of Themes.
pub(super) fn scheme() -> Row { hint(SCHEME.row(t!("Указатель мыши", "Mouse cursor", tw: "滑鼠游標")), t!("Схема указателей", "The scheme of the pointers", tw: "指標配置")) }

pub(super) fn rows() -> Vec<Row> {
    let all = schemes();
    let own = current(&all).and_then(|i| all.get(i.checked_sub(1)?)).filter(|s| s.source == 1).map(|s| s.name.clone());
    let mut scheme = vec![push(t!("Сохранить указатели как схему", "Save these pointers as a scheme", tw: "將這些指標儲存為配置"), t!("Сохранить как…", "Save as…", tw: "另存新檔…"), Cmd::Run(save))];
    if let Some(name) = own { scheme.push(push(&tf!("Удалить: {}", "Remove {}", tw: "移除 {}", name), t!("Удалить", "Remove", tw: "移除"), Cmd::SureWith(|_, name| { reg::delete_value(OWN, name); (SCHEME.set)(0); None }, name.clone()))); }
    let mut rows = folds::card("pointer-scheme", true, hint(SCHEME.row(t!("Схема", "Scheme", tw: "配置")), t!("Как выглядят все указатели", "How all the pointers look", tw: "所有指標的外觀")), scheme);
    rows.extend(plain("pointer-parts", true, t!("Настройка указателей", "Customize", tw: "自訂"), t!("Своя картинка для каждого: файл .cur или .ani", "A picture of your own for each: a .cur or .ani file", tw: "為每個指標選擇圖片：.cur 或 .ani 檔案"), "\u{E70F}",
        PARTS.iter().map(|(part, name)| push(name(), t!("Обзор", "Browse", tw: "瀏覽"), Cmd::Pointer(part))).collect()));
    rows.extend([
        switch(t!("Тень указателя", "Enable pointer shadow", tw: "啟用指標陰影"), knobs::shadow, knobs::flip_shadow, "\u{E81E}"),
        related(),
        page(more::id("mousepointer"), t!("Цвет, размер указателя", "Mouse pointer color, size", tw: "滑鼠指標色彩、大小")),
        page(MOUSE_PAGE, t!("Кнопки, скорость указателя, прокрутка", "Buttons, mouse pointer speed, scrolling", tw: "按鈕、滑鼠指標速度、捲動")),
    ]);
    rows
}

// ---- what the old Mouse window had besides ----

const CLICKS: [u32; 5] = [900, 700, 500, 350, 200];
static CLICK: Choice = Choice {
    glyph: "\u{E962}",
    items: || [t!("Очень медленно", "Very slow", tw: "非常慢"), t!("Медленно", "Slow", tw: "慢"), t!("Обычно", "Normal", tw: "一般"), t!("Быстро", "Fast", tw: "快"), t!("Очень быстро", "Very fast", tw: "非常快")].map(String::from).to_vec(),
    cur: || { let now = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() }; (0..CLICKS.len()).min_by_key(|&i| CLICKS[i].abs_diff(now)) },
    set: |i| if let Some(&ms) = CLICKS.get(i) { unsafe { SystemParametersInfoW(SPI_SETDOUBLECLICKTIME, ms, null_mut(), KEEP) }; },
};

/// 0 and 1: none; else how many pointers follow.
const TRAILS: [u32; 4] = [0, 3, 5, 7];
static TRAIL: Choice = Choice {
    glyph: "\u{E8B0}",
    items: || [t!("Нет", "None", tw: "無"), t!("Короткий", "Short", tw: "短"), t!("Средний", "Medium", tw: "中"), t!("Длинный", "Long", tw: "長")].map(String::from).to_vec(),
    cur: || {
        let mut v = 0u32;
        (unsafe { SystemParametersInfoW(SPI_GETMOUSETRAILS, 0, &mut v as *mut u32 as *mut c_void, 0) } != 0).then(|| if v < 2 { 0 } else { (1..4).min_by_key(|&i| TRAILS[i].abs_diff(v)).unwrap_or(1) })
    },
    set: |i| if let Some(&n) = TRAILS.get(i) { unsafe { SystemParametersInfoW(SPI_SETMOUSETRAILS, n, null_mut(), KEEP) }; },
};

pub(super) fn double_click() -> Row { hint(CLICK.row(t!("Скорость двойного щелчка", "Double-click speed", tw: "按兩下速度")), t!("Сколько времени есть на второй щелчок", "How long you have for the second click", tw: "第二次按下的時間長度")) }

pub(super) fn seeing() -> Vec<Row> {
    plain("pointer-see", true, t!("Видимость указателя", "Pointer visibility", tw: "指標可見性"), t!("След, поиск указателя, скрытие при вводе", "Trails, finding the pointer, hiding it while typing", tw: "軌跡、尋找指標、輸入時隱藏"), "\u{E7B3}", vec![
        TRAIL.row(t!("След указателя", "Pointer trails", tw: "指標軌跡")),
        switch(t!("Показывать указатель при нажатии Ctrl", "Show the pointer when I press Ctrl", tw: "按 Ctrl 鍵時顯示指標位置"), knobs::sonar, knobs::flip_sonar, "\u{E707}"),
        switch(t!("Скрывать указатель при вводе текста", "Hide the pointer while typing", tw: "輸入時隱藏指標"), knobs::vanish, knobs::flip_vanish, "\u{E765}"),
        switch(t!("Ставить указатель на кнопку по умолчанию в окнах", "Move the pointer to the default button in a dialog", tw: "自動將指標移至對話方塊的預設按鈕"), knobs::snap_button, knobs::flip_snap_button, "\u{E8FB}"),
    ])
}

/// Reading changes nothing.
#[cfg(test)]
#[test]
fn windows_own_schemes_are_listed_and_each_names_a_picture_per_part() {
    let all = schemes();
    let aero = all.iter().find(|s| s.name == "Windows Aero").expect("every Windows has it");
    assert!(aero.source == 2 && aero.files.split(',').count() >= 15);
    assert!(current(&all).is_none_or(|i| i <= all.len()));
    for c in [&CLICK, &TRAIL] { assert!((c.cur)().is_none_or(|i| i < (c.items)().len())); }
}
