//! Personalization › Background and Lock screen, card for card as Windows has them; what only Fluent can do sits in the same cards.

use super::*;
use folds::{card, push};
use knobs::{Choice, hint, switch, toggle};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use winrust_common::reg;

const DESKTOP: &str = r"HKCU\Control Panel\Desktop";
const DELIVERY: &str = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";

/// The kind of background on the page: what the desktop has, until another is picked in the list.
static KIND: AtomicUsize = AtomicUsize::new(usize::MAX);

fn kind() -> usize {
    match KIND.load(Relaxed) {
        usize::MAX if live::playing() => 3,
        usize::MAX if winrust_common::wallpaper::slideshow() => 2,
        usize::MAX => usize::from(wall::color().is_some()),
        k => k,
    }
}

static BACKGROUND: Choice = Choice {
    glyph: "\u{E8B9}",
    items: || [
        t!("Рисунок", "Picture", tw: "圖片"), t!("Сплошной цвет", "Solid color", tw: "純色"), t!("Слайд-шоу", "Slideshow", tw: "投影片放映"), t!("Живые обои", "Live wallpaper", tw: "動態桌布"),
    ].map(String::from).to_vec(),
    cur: || Some(kind()),
    set: |i| KIND.store(i, Relaxed),
};

fn picture() -> Vec<Row> {
    let browse = t!("Обзор", "Browse photos", tw: "瀏覽相片");
    let mut rows = vec![];
    rows.extend(backdrop::row());
    if !folds::recent().is_empty() { rows.push(Row::Shots); }
    rows.extend([push(t!("Выбрать фото", "Choose a photo", tw: "選擇相片"), browse, Cmd::Wallpaper), backdrop::fit_row()]);
    rows.extend(wall::link::rows());
    rows
}

fn solid() -> Vec<Row> {
    let mut rows = vec![Row::Caption(t!("Выберите цвет фона", "Choose your background color", tw: "選擇您的背景色彩").into())];
    rows.extend(themes::grid(themes::DESK));
    rows.push(push(t!("Другие цвета", "Custom colors", tw: "自訂色彩"), t!("Показать цвета", "View colors", tw: "檢視色彩"), Cmd::Ask(Ask::Desk)));
    rows
}

fn shuffled() -> Option<bool> { backdrop::show::options().map(|o| o.0) }
fn flip_shuffled() { if let Some((on, ms)) = backdrop::show::options() { backdrop::show::set_options(!on, ms); } }

const EVERY: [u32; 6] = [60_000, 600_000, 1_800_000, 3_600_000, 21_600_000, 86_400_000];
static CHANGE: Choice = Choice {
    glyph: "\u{E823}",
    items: || [
        t!("1 минута", "1 minute", tw: "1 分鐘"), t!("10 минут", "10 minutes", tw: "10 分鐘"), t!("30 минут", "30 minutes", tw: "30 分鐘"),
        t!("1 час", "1 hour", tw: "1 小時"), t!("6 часов", "6 hours", tw: "6 小時"), t!("1 день", "1 day", tw: "1 天"),
    ].map(String::from).to_vec(),
    cur: || backdrop::show::options().map(|o| (0..EVERY.len()).min_by_key(|&i| EVERY[i].abs_diff(o.1)).unwrap_or(2)),
    set: |i| if let (Some((on, _)), Some(&ms)) = (backdrop::show::options(), EVERY.get(i)) { backdrop::show::set_options(on, ms); },
};

fn slides() -> Vec<Row> {
    vec![
        hint(push(t!("Выберите альбом для слайд-шоу", "Choose a picture album for a slideshow", tw: "選擇投影片放映的相簿"), t!("Обзор", "Browse", tw: "瀏覽"), Cmd::Run(backdrop::show::choose)),
            &backdrop::show::folder().unwrap_or_default()),
        CHANGE.row(t!("Менять фото каждые", "Change picture every", tw: "變更圖片間隔")),
        switch(t!("В случайном порядке", "Shuffle the picture order", tw: "隨機播放圖片順序"), shuffled, flip_shuffled, "\u{E8B1}"),
        backdrop::fit_row(),
    ]
}

pub(super) fn background() -> Vec<Row> {
    let head = hint(BACKGROUND.row(t!("Персонализация фона", "Personalize your background", tw: "個人化您的背景")),
        t!("Рисунок относится к текущему рабочему столу, цвет и слайд-шоу — ко всем", "A picture background applies to your current desktop. Solid color or slideshow backgrounds apply to all your desktops.", tw: "圖片背景會套用到您目前的桌面。純色或投影片放映背景會套用到您的所有桌面。"));
    let mut rows: Vec<Row> = (0..3).map(Row::Preview).collect();
    rows.extend(card("background", true, head, match kind() { 0 => picture(), 1 => solid(), 2 => slides(), _ => live::rows().into_iter().filter(|r| !matches!(r, Row::Header(_))).collect() }));
    rows.extend([related(), page(CONTRAST_PAGE, contrast_about()), page(LOCK_PAGE, t!("Изображения и состояние экрана блокировки", "Lock screen images, apps, animations", tw: "鎖定畫面影像、應用程式、動畫"))]);
    rows.extend(folds::help("help-background", t!("Фон", "Background", tw: "背景"), &[
        (t!("Смена фона рабочего стола", "Changing your desktop background", tw: "變更桌面背景"), "https://support.microsoft.com/windows/change-your-desktop-background-image-175618be-4cf1-c159-2785-ec2238b433a8"),
    ]));
    rows
}

pub(super) fn contrast_about() -> &'static str { t!("Цветовые темы для слабовидящих и чувствительных к свету", "Color themes for low vision, light sensitivity", tw: "適合低視力、光敏感的色彩佈景主題") }

// ---- the lock screen ----

fn saver_on() -> bool { reg::get_text(DESKTOP, "SCRNSAVE.EXE").is_some_and(|s| !s.trim().is_empty()) }

/// The screen savers of this Windows by their file's name.
fn savers() -> Vec<(String, String)> {
    let dir = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("System32");
    let mut all: Vec<(String, String)> = std::fs::read_dir(dir).into_iter().flatten().flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e.eq_ignore_ascii_case("scr")))
        .map(|f| {
            let stem = f.path().file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
            let name = match stem.as_str() {
                "bubbles" => t!("Мыльные пузыри", "Bubbles", tw: "泡泡").to_string(),
                "mystify" => t!("Геометрия", "Mystify", tw: "線條").to_string(),
                "ribbons" => t!("Ленты", "Ribbons", tw: "彩帶").to_string(),
                "photoscreensaver" => t!("Фотографии", "Photos", tw: "相片").to_string(),
                "sstext3d" => t!("Объёмный текст", "3D Text", tw: "立體文字").to_string(),
                "scrnsave" => t!("Пустой экран", "Blank", tw: "空白").to_string(),
                s => s.to_string(),
            };
            (name, f.path().to_string_lossy().into_owned())
        }).collect();
    all.sort();
    all
}

fn tell(on: bool) {
    unsafe { SystemParametersInfoW(SPI_SETSCREENSAVEACTIVE, on as u32, null_mut(), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) };
}

static SAVER: Choice = Choice {
    glyph: "\u{E7F4}",
    items: || std::iter::once(t!("Нет", "None", tw: "無").to_string()).chain(savers().into_iter().map(|s| s.0)).collect(),
    cur: || Some(reg::get_text(DESKTOP, "SCRNSAVE.EXE").and_then(|now| {
        let file = |p: &str| p.rsplit('\\').next().unwrap_or(p).to_lowercase();
        savers().iter().position(|s| file(&s.1) == file(&now))
    }).map_or(0, |i| i + 1)),
    set: |i| {
        match i.checked_sub(1).and_then(|i| savers().into_iter().nth(i)) {
            Some((_, path)) => _ = reg::set_text(DESKTOP, "SCRNSAVE.EXE", &path),
            None => _ = reg::delete_value(DESKTOP, "SCRNSAVE.EXE"),
        }
        tell(i > 0);
    },
};

const WAIT: [u32; 8] = [1, 2, 3, 5, 10, 15, 30, 60];
static SAVER_WAIT: Choice = Choice {
    glyph: "\u{E823}",
    items: || WAIT.iter().map(|m| tf!("{} мин", "{} minutes", tw: "{} 分鐘", m)).collect(),
    cur: || {
        let now: u32 = reg::get_text(DESKTOP, "ScreenSaveTimeOut").and_then(|s| s.trim().parse().ok()).unwrap_or(900) / 60;
        (0..WAIT.len()).min_by_key(|&i| WAIT[i].abs_diff(now))
    },
    set: |i| if let Some(&m) = WAIT.get(i) { unsafe { SystemParametersInfoW(SPI_SETSCREENSAVETIMEOUT, m * 60, null_mut(), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) }; },
};

fn secure() -> Option<bool> { saver_on().then(|| reg::get_text(DESKTOP, "ScreenSaverIsSecure").as_deref() == Some("1")) }
fn flip_secure() { if let Some(on) = secure() { unsafe { SystemParametersInfoW(SPI_SETSCREENSAVESECURE, (!on) as u32, null_mut(), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) }; } }

fn view(hwnd: HWND) -> Option<String> {
    let Some(path) = reg::get_text(DESKTOP, "SCRNSAVE.EXE").filter(|p| !p.is_empty()) else { return Some(t!("Заставка не выбрана", "No screen saver is chosen", tw: "未選擇螢幕保護程式").into()) };
    run_file(hwnd, &path, "/s")
}

pub(super) fn lock() -> Vec<Row> {
    let mut rows = card("lock", true, Row::Title(t!("Персонализация экрана блокировки", "Personalize your lock screen", tw: "個人化您的鎖定畫面").into(), wall::lock::current_text(), "\u{E72E}"), vec![
        push(t!("Выбрать фото", "Choose a photo", tw: "選擇相片"), t!("Обзор", "Browse photos", tw: "瀏覽相片"), Cmd::LockWallpaper),
        push(t!("Фон рабочего стола на экране блокировки", "Use your desktop background", tw: "使用您的桌面背景"), t!("Применить", "Use it", tw: "使用"), Cmd::LockFromDesktop),
        toggle(t!("Интересные факты, советы и подсказки на экране блокировки", "Get fun facts, tips, tricks, and more on your lock screen", tw: "在鎖定畫面上取得趣味知識、提示、技巧等"), "", DELIVERY, "SubscribedContent-338387Enabled", 1, 1),
    ]);
    rows.extend([related(), page(2, t!("Когда гаснет экран и засыпает компьютер", "When the screen turns off and the PC sleeps", tw: "螢幕何時關閉與電腦何時進入睡眠"))]);
    rows.extend(card("saver", false, hint(SAVER.row(t!("Экранная заставка", "Screen saver", tw: "螢幕保護裝置")), t!("Показывается, пока компьютером не пользуются", "Shown while nobody uses the PC", tw: "無人使用電腦時顯示")), vec![
        SAVER_WAIT.row(t!("Интервал", "Wait", tw: "等候")),
        switch(t!("Начинать с экрана входа", "On resume, display logon screen", tw: "繼續執行後，顯示登入畫面"), secure, flip_secure, "\u{E72E}"),
        push(t!("Просмотр", "Preview", tw: "預覽"), t!("Показать", "Show", tw: "顯示"), Cmd::Run(view)),
    ]));
    rows.extend(folds::help("help-lock", t!("Экран блокировки", "Lock screen", tw: "鎖定畫面"), &[
        (t!("Настройка экрана блокировки", "Personalizing your lock screen", tw: "個人化您的鎖定畫面"), "https://support.microsoft.com/windows/personalize-your-lock-screen-81dab9b0-35cf-887c-84a0-6de8ef72bea0"),
    ]));
    rows
}
