//! Apps: the optional features of Windows, apps for websites. System: the graphics card of each app, where new files go.

use super::*;
use folds::{plain, push, push_with};
use knobs::{Choice, hint, switch};
use slow::Slow;
use winrust_common::reg;
use windows_sys::Win32::UI::Shell::{FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Videos, SHGetKnownFolderPath, SHSetKnownFolderPath};
use windows_sys::core::GUID;

// ---- optional features ----

#[derive(Clone)]
pub(crate) struct Feature { id: String, name: String, on: bool }

/// Windows lists them to every user (`Win32_OptionalFeature`); changing one needs an administrator.
pub(crate) static FEATURES: Slow<Vec<Feature>> = Slow::new(|| {
    let mut all: Vec<Feature> = security::features().into_iter().map(|(id, name, state)| Feature { name: if name.is_empty() { id.clone() } else { name }, id, on: state == 1 }).collect();
    all.sort_by_key(|f| (!f.on, f.name.to_lowercase()));
    all
});

pub(super) fn features() -> Vec<Row> {
    let mut rows = vec![];
    match FEATURES.get() {
        None => rows.push(Row::Info(t!("Загрузка…", "Loading…", tw: "載入中…").into(), String::new())),
        Some(all) => {
            let on = all.iter().position(|f| !f.on).unwrap_or(all.len());
            for (title, part) in [(t!("Включены", "Turned on", tw: "已開啟"), &all[..on]), (t!("Можно добавить", "Can be added", tw: "可以新增"), &all[on..])] {
                rows.push(head(&format!("{title}: {}", part.len())));
                rows.extend(part.iter().map(|f| Row::Check(f.name.clone(), f.id.clone(), f.on, Cmd::With(if f.on { |_, id| turn("feature-off", id) } else { |_, id| turn("feature-on", id) }, f.id.clone()))));
            }
        }
    }
    rows
}

fn turn(how: &'static str, id: &str) -> Option<String> {
    orders::ask(how, id.into(), t!("Готово; некоторым компонентам нужна перезагрузка", "Done; some features need a restart", tw: "完成；部分功能需要重新啟動"));
    Some(t!("Windows меняет свои компоненты…", "Windows is changing its features…", tw: "Windows 正在變更功能…").into())
}

// ---- apps for websites ----

pub(super) fn websites() -> Vec<Row> {
    let mut sites = reg::subkeys(r"HKCU\Software\Microsoft\Windows\Shell\Associations\AppUrlAssociations").into_iter().filter_map(|k| k.rsplit('\\').next().map(String::from)).collect::<Vec<_>>();
    sites.sort();
    let mut rows = vec![head(t!("Сайты, которые открываются в приложении", "Websites that open in an app", tw: "在應用程式中開啟的網站"))];
    if sites.is_empty() { rows.push(Row::Info(t!("Таких сайтов нет: все открываются в браузере", "None: every website opens in the browser", tw: "沒有：所有網站都在瀏覽器中開啟").into(), String::new())); }
    rows.extend(sites.into_iter().map(|s| Row::Info(s, String::new())));
    rows.extend([related(), page(DEFAULT_APPS_PAGE, t!("Чем открываются файлы и ссылки", "Defaults for file and link types, other defaults", tw: "檔案和連結類型的預設值、其他預設值"))]);
    rows
}

// ---- graphics ----

const CARDS: &str = r"HKCU\Software\Microsoft\DirectX\UserGpuPreferences";
const GLOBAL: &str = "DirectXUserGlobalSettings";

/// One word of "A=1;B=0;".
fn part<'a>(text: &'a str, name: &str) -> Option<&'a str> { text.split(';').find_map(|p| p.split_once('=').filter(|x| x.0.trim() == name).map(|x| x.1.trim())) }
/// The same text with that word changed; the others stay.
fn with_part(text: &str, name: &str, v: &str) -> String {
    let mut out: String = text.split(';').filter(|p| !p.trim().is_empty() && p.split_once('=').is_none_or(|x| x.0.trim() != name)).map(|p| format!("{p};")).collect();
    out.push_str(&format!("{name}={v};"));
    out
}
fn global(name: &str) -> bool { reg::get_text(CARDS, GLOBAL).as_deref().and_then(|t| part(t, name)) == Some("1") }
fn flip_global(name: &str) { reg::set_text(CARDS, GLOBAL, &with_part(&reg::get_text(CARDS, GLOBAL).unwrap_or_default(), name, if global(name) { "0" } else { "1" })); }

fn cards() -> Vec<String> { [t!("Решает Windows", "Let Windows decide", tw: "讓 Windows 決定"), t!("Энергосбережение", "Power saving", tw: "省電"), t!("Высокая производительность", "High performance", tw: "高效能")].map(String::from).to_vec() }
fn card_of(app: &str) -> usize { reg::get_text(CARDS, app).as_deref().and_then(|t| part(t, "GpuPreference")).and_then(|v| v.parse().ok()).filter(|&v| v < 3).unwrap_or(0) }

fn choose_card(owner: HWND, app: &str) -> Option<String> {
    let i = forms::choose(owner, t!("Графика", "Graphics preference", tw: "圖形喜好設定"), app.rsplit('\\').next().unwrap_or(app), t!("Сохранить", "Save", tw: "儲存"), cards(), card_of(app))?;
    reg::set_text(CARDS, app, &with_part(&reg::get_text(CARDS, app).unwrap_or_default(), "GpuPreference", &i.to_string()));
    ping();
    Some(t!("Действует со следующего запуска приложения", "Takes hold when the app starts again", tw: "在應用程式下次啟動時生效").into())
}

pub(super) fn graphics() -> Vec<Row> {
    let mut rows = vec![
        head(t!("Параметры по умолчанию", "Default settings", tw: "預設設定")),
        hint(switch(t!("Планирование видеокартой с аппаратным ускорением", "Hardware-accelerated GPU scheduling", tw: "硬體加速 GPU 排程"), admin::gpu, admin::flip_gpu, "\u{E950}"), t!("Меньше задержка; нужна перезагрузка", "Lower latency; needs a restart", tw: "降低延遲；需要重新啟動")),
        hint(switch(t!("Оптимизация игр в окне", "Optimizations for windowed games", tw: "視窗化遊戲最佳化"), || Some(global("SwapEffectUpgradeEnable")), || flip_global("SwapEffectUpgradeEnable"), "\u{E7FC}"), t!("Меньше задержка в играх, которые идут в окне", "Lower latency in games that run in a window", tw: "降低在視窗中執行之遊戲的延遲")),
        hint(switch(t!("Переменная частота обновления", "Variable refresh rate", tw: "可變更新率"), || Some(global("VRROptimizeEnable")), || flip_global("VRROptimizeEnable"), "\u{E916}"), t!("Для полноэкранных игр, которые её не поддерживают сами", "For full-screen games that do not support it themselves", tw: "適用於本身不支援的全螢幕遊戲")),
        head(t!("Параметры приложений", "Custom settings for applications", tw: "應用程式的自訂設定")),
        push_with("\u{E710}", t!("Добавить приложение", "Add an app", tw: "新增應用程式"), t!("Обзор", "Browse", tw: "瀏覽"), Cmd::Run(|h| { let f = sys::pick_file(h, &format!("{}\0*.exe", t!("Программы", "Programs", tw: "程式")))?; choose_card(h, &f) })),
    ];
    let apps = slow::APPS.get().unwrap_or_default();
    for (app, _, _) in reg::values(CARDS).into_iter().filter(|v| v.0.contains(['\\', '!'])) {
        let name = slow::app_name(&apps, &app).unwrap_or_else(|| app.clone());
        rows.extend(plain(folds::key(&app), false, &name, &cards()[card_of(&app)], "\u{ECAA}", vec![
            push(t!("Видеокарта", "Graphics card", tw: "顯示卡"), t!("Изменить", "Change", tw: "變更"), Cmd::With(choose_card, app.clone())),
            push(&tf!("Сбросить: {}", "Reset {}", tw: "重設 {}", name), t!("Сбросить", "Reset", tw: "重設"), Cmd::SureWith(|_, app| { reg::delete_value(CARDS, app); ping(); None }, app)),
        ]));
    }
    rows
}

// ---- where new files go ----

type Place = (fn() -> &'static str, &'static str, GUID, &'static str);
const PLACES: [Place; 5] = [
    (|| t!("Документы", "Documents", tw: "文件"), "Documents", FOLDERID_Documents, "\u{E8A5}"), (|| t!("Музыка", "Music", tw: "音樂"), "Music", FOLDERID_Music, "\u{EC4F}"),
    (|| t!("Изображения", "Pictures", tw: "圖片"), "Pictures", FOLDERID_Pictures, "\u{E8B9}"), (|| t!("Видео", "Videos", tw: "影片"), "Videos", FOLDERID_Videos, "\u{E714}"),
    (|| t!("Загрузки", "Downloads", tw: "下載"), "Downloads", FOLDERID_Downloads, "\u{E896}"),
];

pub(super) fn folder(id: &GUID) -> Option<String> {
    unsafe {
        let mut p = null_mut();
        let got = SHGetKnownFolderPath(id, 0, null_mut(), &mut p) >= 0;
        let s = got.then(|| windows::core::PCWSTR(p).to_string().ok()).flatten();
        windows_sys::Win32::System::Com::CoTaskMemFree(p as _);
        s
    }
}

/// New files go to a folder the user picks; what is in the old one stays there.
fn move_place(owner: HWND, key: &str) -> Option<String> {
    let place = PLACES.iter().find(|p| p.1 == key)?;
    let to = sys::pick_folder(owner)?;
    let done = unsafe { SHSetKnownFolderPath(&place.2, 0, null_mut(), wide(&to).as_ptr()) } >= 0;
    ping();
    Some(if done { t!("Новые файлы будут сохраняться там; старые остались на месте", "New files are saved there; the old ones stayed where they were", tw: "新檔案將儲存於此；舊檔案保留在原處") } else { t!("Windows не приняла эту папку", "Windows did not take this folder", tw: "Windows 不接受此資料夾") }.into())
}

pub(super) fn places() -> Vec<Row> {
    PLACES.iter().map(|p| hint(push_with(p.3, p.0(), t!("Изменить", "Change", tw: "變更"), Cmd::With(move_place, p.1.into())), &folder(&p.2).unwrap_or_default())).collect()
}

// ---- lights ----

const LIGHTS: &str = r"Software\Microsoft\Lighting";
/// Windows' number of an effect beside its name.
const EFFECTS: [(u32, fn() -> &'static str); 6] = [(0, || t!("Сплошной цвет", "Solid color", tw: "純色")), (1, || t!("Дыхание", "Breathing", tw: "呼吸")), (2, || t!("Радуга", "Rainbow", tw: "彩虹")), (4, || t!("Волна", "Wave", tw: "波浪")), (5, || t!("Колесо", "Wheel", tw: "轉輪")), (6, || t!("Градиент", "Gradient", tw: "漸層"))];
pub(super) static EFFECT: Choice = Choice {
    glyph: "\u{E781}",
    items: || EFFECTS.iter().map(|e| (e.1)().to_string()).collect(),
    cur: || { let now = sys::dword(HKEY_CURRENT_USER, LIGHTS, "EffectType").unwrap_or(0); EFFECTS.iter().position(|e| e.0 == now) },
    set: |i| if let Some(e) = EFFECTS.get(i) { sys::set_hkcu_dword(LIGHTS, "EffectType", e.0); },
};
pub(super) static EFFECT_SPEED: Choice = Choice {
    glyph: "\u{EC4A}",
    items: || (1..=10).map(|i| i.to_string()).collect(),
    cur: || Some(sys::dword(HKEY_CURRENT_USER, LIGHTS, "Speed").unwrap_or(5).clamp(1, 10) as usize - 1),
    set: |i| _ = sys::set_hkcu_dword(LIGHTS, "Speed", i.min(9) as u32 + 1),
};

#[cfg(test)]
#[test]
fn a_word_of_the_graphics_settings_changes_alone() {
    assert_eq!(with_part("VRROptimizeEnable=0;SwapEffectUpgradeEnable=1;", "VRROptimizeEnable", "1"), "SwapEffectUpgradeEnable=1;VRROptimizeEnable=1;");
    assert_eq!(with_part("", "GpuPreference", "2"), "GpuPreference=2;");
    assert_eq!((part("GpuPreference=2;", "GpuPreference"), part("X=1", "GpuPreference"), part("", "A")), (Some("2"), None, None));
    assert!(PLACES.iter().all(|p| folder(&p.2).is_some()));
}
