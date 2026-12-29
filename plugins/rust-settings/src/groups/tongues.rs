//! Time & language: the languages of the user, how one types them, and the voices that read aloud.

use super::*;
use folds::{plain, push, push_with};
use knobs::{Choice, hint, switch};
use slow::Slow;
use winrust_common::reg;

const PROFILE: &str = r"HKCU\Control Panel\International\User Profile";

/// The user's languages, the first one first.
pub(super) fn mine() -> Vec<String> { reg::get_multi(PROFILE, "Languages") }

// ---- languages ----

/// Every language Windows knows that has a place too ("el-GR"): tag and name.
pub(super) static KNOWN: Slow<Vec<(String, String)>> = Slow::new(|| unsafe {
    use windows_sys::Win32::Globalization::{EnumSystemLocalesEx, LOCALE_SPECIFICDATA};
    unsafe extern "system" fn one(name: *const u16, _: u32, all: LPARAM) -> windows_sys::core::BOOL {
        unsafe { if let Ok(s) = windows::core::PCWSTR(name).to_string() && s.contains('-') && !s.contains('_') { (*(all as *mut Vec<String>)).push(s); } }
        1
    }
    let mut tags: Vec<String> = vec![];
    EnumSystemLocalesEx(Some(one), LOCALE_SPECIFICDATA, &mut tags as *mut _ as isize, null());
    let mut all: Vec<(String, String)> = tags.into_iter().map(|t| { let n = clock::language(&t); (t, n) }).collect();
    all.sort_by_key(|a| a.1.to_lowercase());
    all
});

/// Changes the list with Windows' own command, which adds the keyboard of a language too.
fn change(line: &'static str, tag: &str, done: &'static str) -> Option<String> {
    let tag = tag.to_string();
    std::thread::spawn(move || {
        let ok = orders::shell(line, &[&tag]);
        note(if ok { done } else { t!("Windows не изменила языки", "Windows did not change the languages", tw: "Windows 未變更語言") }.into());
    });
    None
}

fn add(owner: HWND) -> Option<String> {
    let Some(all) = KNOWN.get() else { return Some(t!("Список читается, попробуйте ещё раз", "The list is being read, try again", tw: "正在讀取清單，請再試一次").into()) };
    let have = mine();
    let all: Vec<_> = all.into_iter().filter(|a| !have.iter().any(|h| h.eq_ignore_ascii_case(&a.0))).collect();
    let i = forms::choose(owner, t!("Добавить язык", "Add a language", tw: "新增語言"), t!("Язык (начните вводить название)", "Language (type its first letters)", tw: "語言（輸入開頭文字）"), t!("Добавить", "Add", tw: "新增"), all.iter().map(|a| a.1.clone()).collect(), 0)?;
    change("$l = Get-WinUserLanguageList; $l.Add($env:FLUENT_A); Set-WinUserLanguageList $l -Force", &all[i].0, t!("Язык добавлен", "The language is added", tw: "已新增語言"))
}

fn first(_: HWND, tag: &str) -> Option<String> {
    change("$l = Get-WinUserLanguageList; $x = $l | Where-Object LanguageTag -eq $env:FLUENT_A; if (!$x) { exit 1 }; [void]$l.Remove($x); $l.Insert(0, $x); Set-WinUserLanguageList $l -Force", tag, t!("Язык стал первым", "The language is the first one now", tw: "此語言已排在第一位"))
}

fn remove(_: HWND, tag: &str) -> Option<String> {
    change("$l = Get-WinUserLanguageList; if ($l.Count -lt 2) { exit 1 }; $x = $l | Where-Object LanguageTag -eq $env:FLUENT_A; if (!$x) { exit 1 }; [void]$l.Remove($x); Set-WinUserLanguageList $l -Force", tag, t!("Язык удалён из списка", "The language left the list", tw: "已從清單移除語言"))
}

/// The languages Windows itself can speak on this PC.
fn packs() -> Vec<String> { reg::subkeys(r"HKLM\SYSTEM\CurrentControlSet\Control\MUI\UILanguages").into_iter().filter_map(|k| k.rsplit('\\').next().map(String::from)).collect() }

/// The cards of the user's languages, and the button for one more.
pub(super) fn languages() -> Vec<Row> {
    let (list, packs) = (mine(), packs());
    let _ = KNOWN.get(); // read ahead: the button needs it at once
    let mut rows = vec![hint(push_with("\u{F2B7}", t!("Предпочитаемые языки", "Preferred languages", tw: "慣用語言"), t!("Добавить язык", "Add a language", tw: "新增語言"), Cmd::Run(add)), t!("Приложения показываются на первом из них, который поддерживают", "Apps appear in the first of these that they support", tw: "應用程式會以清單中第一個支援的語言顯示"))];
    for (i, tag) in list.iter().enumerate() {
        let name = clock::language(tag);
        let whole = packs.iter().any(|p| p.eq_ignore_ascii_case(tag));
        let mut inside = vec![];
        if i > 0 { inside.push(push(t!("Порядок", "Order", tw: "順序"), t!("Сделать первым", "Make it the first", tw: "設為第一個"), Cmd::With(first, tag.clone()))); }
        inside.push(if whole { Row::Info(t!("Язык интерфейса Windows", "Windows display language", tw: "Windows 顯示語言").into(), t!("Установлен", "Installed", tw: "已安裝").into()) } else {
            hint(push(t!("Язык интерфейса Windows", "Windows display language", tw: "Windows 顯示語言"), t!("Скачать", "Download", tw: "下載"), Cmd::With(|_, tag| { orders::ask("language", tag.into(), t!("Язык установлен", "The language is installed", tw: "已安裝語言")); Some(t!("Windows скачивает язык, это займёт несколько минут…", "Windows is downloading the language, a few minutes…", tw: "Windows 正在下載語言，需要幾分鐘…").into()) }, tag.clone())), t!("Меню и окна Windows на этом языке", "Windows' menus and windows in this language", tw: "以此語言顯示 Windows 選單與視窗"))
        });
        if list.len() > 1 { inside.push(push(&tf!("Удалить: {}", "Remove {}", tw: "移除 {}", name), t!("Удалить", "Remove", tw: "移除"), Cmd::SureWith(remove, tag.clone()))); }
        rows.extend(plain(folds::key(tag), false, &name, if whole { t!("Языковой пакет, ввод", "Language pack, typing", tw: "語言套件、輸入") } else { t!("Ввод", "Typing", tw: "輸入") }, "\u{F2B7}", inside));
    }
    rows
}

// ---- the keyboard ----

/// The ways to type, as Windows names them: "0408:00000408" is Greek on the Greek keyboard.
fn ways() -> Vec<String> {
    let mut out = vec![];
    for tag in mine() {
        for (name, _, _) in reg::values(&format!(r"{PROFILE}\{tag}")) { if is_way(&name) && !out.contains(&name) { out.push(name); } }
    }
    out
}
fn is_way(s: &str) -> bool { s.split_once(':').is_some_and(|(l, k)| l.len() == 4 && k.len() >= 8 && l.bytes().all(|b| b.is_ascii_hexdigit())) }

fn way_name(way: &str) -> String {
    let (lang, keys) = way.split_once(':').unwrap_or((way, ""));
    let mut b = [0u16; 85];
    let n = unsafe { windows_sys::Win32::Globalization::LCIDToLocaleName(u32::from_str_radix(lang, 16).unwrap_or(0), b.as_mut_ptr(), 85, 0) };
    let tag = String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]);
    let keys = reg::get_text(&format!(r"HKLM\SYSTEM\CurrentControlSet\Control\Keyboard Layouts\{keys}"), "Layout Text").unwrap_or_default();
    if keys.is_empty() { clock::language(&tag) } else { format!("{} – {keys}", clock::language(&tag)) }
}

static USUAL: Choice = Choice {
    glyph: "\u{E765}",
    items: || std::iter::once(t!("По списку языков (рекомендуется)", "Use language list (recommended)", tw: "使用語言清單（建議）").to_string()).chain(ways().iter().map(|w| way_name(w))).collect(),
    cur: || Some(reg::get_text(PROFILE, "InputMethodOverride").and_then(|now| ways().iter().position(|w| w.eq_ignore_ascii_case(&now))).map_or(0, |i| i + 1)),
    set: |i| match i.checked_sub(1).and_then(|i| ways().into_iter().nth(i)) {
        None => _ = reg::delete_value(PROFILE, "InputMethodOverride"),
        Some(w) => _ = reg::set_text(PROFILE, "InputMethodOverride", &w),
    },
};

const TOGGLE: &str = r"HKCU\Keyboard Layout\Toggle";
/// The keys that change the language; Windows' number of each is its place, from 1.
static SWITCH: Choice = Choice {
    glyph: "\u{E8AB}",
    items: || vec![t!("Alt слева + Shift", "Left Alt + Shift", tw: "左 Alt + Shift").into(), "Ctrl + Shift".into(), t!("Только Win + Пробел", "Only Win + Space", tw: "僅 Win + 空白鍵").into()],
    cur: || Some(reg::get_text(TOGGLE, "Language Hotkey").and_then(|v| v.parse::<usize>().ok()).map_or(0, |v| v.clamp(1, 3) - 1)),
    set: |i| {
        // the two shortcuts, of the language and of the keyboard, may not be the same
        for (name, v) in [("Language Hotkey", i + 1), ("Hotkey", i + 1), ("Layout Hotkey", if i == 0 { 2 } else if i == 1 { 1 } else { 3 })] { reg::set_text(TOGGLE, name, &v.to_string()); }
        unsafe { SystemParametersInfoW(SPI_SETLANGTOGGLE, 0, null_mut(), 0) };
    },
};

fn per_window() -> Option<bool> { let mut v = 0i32; (unsafe { SystemParametersInfoW(SPI_GETTHREADLOCALINPUTSETTINGS, 0, &mut v as *mut i32 as _, 0) } != 0).then_some(v != 0) }
fn flip_per_window() { if let Some(on) = per_window() { unsafe { SystemParametersInfoW(SPI_SETTHREADLOCALINPUTSETTINGS, 0, usize::from(!on) as *mut _, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) }; } }

pub(super) fn keyboard() -> Vec<Row> {
    vec![
        head(t!("Метод ввода по умолчанию", "Override for default input method", tw: "覆寫預設輸入法")),
        hint(USUAL.row(t!("Новые окна начинают с", "New windows start with", tw: "新視窗開始時使用")), t!("Если это не первый язык списка", "When it is not the first language of the list", tw: "若不是清單中的第一個語言")),
        head(t!("Переключение", "Switching input methods", tw: "切換輸入法")),
        hint(switch(t!("Свой метод ввода для каждого окна", "Let me use a different input method for each app window", tw: "讓我為每個應用程式視窗使用不同的輸入法"), per_window, flip_per_window, "\u{E7C4}"), t!("Окно помнит язык, на котором вы в нём писали", "A window remembers the language you typed in it", tw: "視窗會記住您在其中輸入的語言")),
        SWITCH.row(t!("Клавиши смены языка", "Keys that change the language", tw: "切換語言的按鍵")),
    ]
}

// ---- voices ----

const VOICES: &str = r"Software\Microsoft\Speech\Voices";
const ONECORE: &str = r"Software\Microsoft\Speech_OneCore\Voices";

/// Key and name of the voices under `root`.
fn voices(root: &str) -> Vec<(String, String)> {
    sys::subkeys(HKEY_LOCAL_MACHINE, &format!(r"{root}\Tokens")).into_iter().map(|k| {
        let key = format!(r"{root}\Tokens\{k}");
        let name = sys::string_long(HKEY_LOCAL_MACHINE, &key, "").unwrap_or(k);
        (format!(r"HKEY_LOCAL_MACHINE\{key}").replace("Software", "SOFTWARE"), name)
    }).collect()
}
fn voice(root: &str) -> Option<usize> { let now = sys::string_long(HKEY_CURRENT_USER, root, "DefaultTokenId")?; voices(root).iter().position(|v| v.0.eq_ignore_ascii_case(&now)) }
fn set_voice(root: &str, i: usize) { if let Some(v) = voices(root).get(i) { sys::set_hkcu_string(root, "DefaultTokenId", &v.0); } }
static VOICE: Choice = Choice { glyph: "\u{E720}", items: || voices(VOICES).into_iter().map(|v| v.1).collect(), cur: || voice(VOICES), set: |i| set_voice(VOICES, i) };
static APP_VOICE: Choice = Choice { glyph: "\u{E720}", items: || voices(ONECORE).into_iter().map(|v| v.1).collect(), cur: || voice(ONECORE), set: |i| set_voice(ONECORE, i) };

const RATES: [i32; 5] = [-6, -3, 0, 3, 6];
static RATE: Choice = Choice {
    glyph: "\u{EC4A}",
    items: || [t!("Очень медленно", "Very slow", tw: "很慢"), t!("Медленно", "Slow", tw: "慢"), t!("Обычно", "Normal", tw: "正常"), t!("Быстро", "Fast", tw: "快"), t!("Очень быстро", "Very fast", tw: "很快")].map(String::from).to_vec(),
    cur: || { let v = sys::dword(HKEY_CURRENT_USER, VOICES, "DefaultTTSRate").unwrap_or(0) as i32; (0..RATES.len()).min_by_key(|&i| RATES[i].abs_diff(v)) },
    set: |i| if let Some(&r) = RATES.get(i) { sys::set_hkcu_dword(VOICES, "DefaultTTSRate", r as u32); },
};

/// Says a line with the voice and the speed chosen.
fn try_voice(_: HWND) -> Option<String> {
    std::thread::spawn(|| unsafe {
        use windows::{Win32::{Media::Speech::{ISpVoice, SPF_DEFAULT, SpVoice}, System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx}}, core::w};
        _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(v) = CoCreateInstance::<_, ISpVoice>(&SpVoice, None, CLSCTX_ALL) else { return };
        _ = v.Speak(w!("You have selected this voice as the default voice."), SPF_DEFAULT.0 as u32, None);
    });
    None
}

pub(super) fn speech() -> Vec<Row> {
    let mut rows = vec![
        head(t!("Голоса", "Voices", tw: "語音")),
        hint(VOICE.row(t!("Голос", "Voice", tw: "語音")), t!("Программы и экранный диктор", "Desktop programs", tw: "桌面程式")),
        hint(APP_VOICE.row(t!("Голос приложений", "Voice of apps", tw: "應用程式語音")), t!("Приложения из Microsoft Store", "Apps from Microsoft Store", tw: "Microsoft Store 應用程式")),
        RATE.row(t!("Скорость голоса", "Voice speed", tw: "語音速度")),
        push_with("\u{E768}", t!("Проверка голоса", "Preview voice", tw: "預覽語音"), t!("Послушать", "Listen", tw: "聆聽"), Cmd::Run(try_voice)),
        head(t!("Добавить голоса", "Add voices", tw: "新增語音")),
    ];
    for tag in mine().into_iter().filter(|t| t.contains('-')) {
        let name = clock::language(&tag);
        rows.push(push_with("\u{E896}", &name, t!("Скачать голос", "Download its voice", tw: "下載語音"), Cmd::With(|_, tag| { orders::ask("capability", format!("Language.TextToSpeech~~~{tag}~0.0.1.0"), t!("Голос установлен", "The voice is installed", tw: "已安裝語音")); Some(t!("Windows скачивает голос…", "Windows is downloading the voice…", tw: "Windows 正在下載語音…").into()) }, tag)));
    }
    rows.extend([related(), page(1, t!("Выбор и проверка микрофона", "Choose and test the microphone", tw: "選擇並測試麥克風")), more::row("privacy-speech")]);
    rows
}

#[cfg(test)]
#[test]
fn ways_to_type_and_voices_are_read() {
    assert!(is_way("0408:00000408") && !is_way("Languages") && !is_way("x:1"));
    assert!(way_name("0409:00000409").contains(char::is_alphabetic));
    for c in [&USUAL, &SWITCH, &RATE] { assert!((c.cur)().is_some_and(|i| i < (c.items)().len())); }
}
