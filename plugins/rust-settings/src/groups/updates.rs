//! Windows Update: what waits and how far it is, pausing, optional updates, the history, and taking updates off again.
//! `crate::wu` does the work; what needs an administrator goes to the elevated copy (orders.rs).

use super::*;
use folds::{plain, push_with};
use knobs::{Choice, hint, switch};
use wu::{Found, State, agent::Step, past, when};

/// Asks the elevated copy for a change; `when::known` lists the words.
pub(super) fn set(_: HWND, word: &str) -> Option<String> {
    orders::ask("updates", word.into(), t!("Готово", "Done", tw: "完成"));
    None
}

pub(super) fn flip(word: &str) { if let Some(on) = when::on(word) { set(null_mut(), &format!("{word}={}", u8::from(!on))); } }

static PAUSE: Choice = Choice {
    glyph: "\u{E769}",
    items: || std::iter::once(t!("Не приостановлено", "Not paused", tw: "未暫停").to_string()).chain((1..=when::WEEKS).map(|n| if n == 1 { t!("На 1 неделю", "Pause for 1 week", tw: "暫停 1 週").into() } else { tf!("Недель: {}", "Pause for {} weeks", tw: "暫停 {} 週", n) })).collect(),
    cur: || Some(when::paused_weeks() as usize),
    set: |i| _ = set(null_mut(), &format!("pause={i}")),
};

/// "Today, 19:07".
fn checked() -> String {
    let Some(t) = wu::last_time() else { return t!("Обновления ещё не искали", "Not checked yet", tw: "尚未檢查").into() };
    let mut now = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut now) };
    let day = if (now.wYear, now.wMonth, now.wDay) == (t.wYear, t.wMonth, t.wDay) { t!("сегодня", "Today", tw: "今天").into() } else { wu::day(&t) };
    tf!("Последняя проверка: {}, {}", "Last checked: {}, {}", tw: "上次檢查時間：{}，{}", day, super::update_options::clock(t.wHour.into(), t.wMinute.into()))
}

/// The line at the top: how things stand, and the one button that goes on from there.
fn hero(s: &State) -> Row {
    let refresh = "\u{E895}";
    let hero = |tone, glyph, title: &str, line: String, button: Option<(&str, Cmd)>| Row::Hero(Hero { tone, glyph, title: title.into(), line, button: button.map(|(t, c)| (t.into(), c)) });
    if let Some(b) = &s.busy { return hero(Tone::Todo, refresh, b.trim_end_matches('…'), t!("Окно можно закрыть", "You can close this window", tw: "您可以關閉此視窗").into(), None); }
    if wu::RESTART.get() == Some(true) {
        let go = |h: HWND| run_file(h, "shutdown.exe", "/g /t 0");
        return hero(Tone::Todo, "\u{E777}", t!("Требуется перезагрузка", "Restart required", tw: "需要重新啟動"), t!("Перезагрузка завершит установку", "Restarting finishes the installation", tw: "重新啟動以完成安裝").into(), Some((t!("Перезагрузить сейчас", "Restart now", tw: "立即重新啟動"), Cmd::Sure(go))));
    }
    if let Some(t) = when::paused() {
        return hero(Tone::Off, "\u{E769}", t!("Обновления приостановлены", "Updates paused", tw: "已暫停更新"), tf!("Возобновятся {}", "They will resume on {}", tw: "將於 {} 繼續", wu::day(&t)), Some((t!("Возобновить", "Resume updates", tw: "繼續更新"), Cmd::With(set, "pause=0".into()))));
    }
    let waiting = s.found.as_ref().map(|f| f.iter().filter(|f| !f.optional).count());
    match waiting {
        Some(1..) => hero(Tone::Todo, refresh, t!("Доступны обновления", "Updates available", tw: "有可用的更新"), checked(), Some((t!("Скачать и установить все", "Download & install all", tw: "全部下載並安裝"), Cmd::Install))),
        Some(0) => hero(Tone::Good, refresh, t!("У вас последние обновления", "You're up to date", tw: "您目前處於最新狀態"), checked(), Some((t!("Проверить обновления", "Check for updates", tw: "檢查更新"), Cmd::Check))),
        None => hero(Tone::Off, refresh, "Windows Update", checked(), Some((t!("Проверить обновления", "Check for updates", tw: "檢查更新"), Cmd::Check))),
    }
}

fn step(s: &State, id: &str) -> Option<Step> { s.steps.iter().find(|x| x.0.eq_ignore_ascii_case(id)).map(|x| x.1) }

/// An update and how far it is.
fn waiting(s: &State, f: &Found) -> Row {
    let (status, pct, bad) = match step(s, &f.id) {
        None => (String::new(), None, false),
        Some(Step::Waiting) => (t!("В очереди", "Pending", tw: "擱置中").into(), None, false),
        Some(Step::Downloading(p)) => (tf!("Загрузка — {} %", "Downloading - {}%", tw: "正在下載 - {}%", p), Some(p), false),
        Some(Step::Installing(p)) => (tf!("Установка — {} %", "Installing - {}%", tw: "正在安裝 - {}%", p), Some(p), false),
        Some(Step::Done) => (t!("Установлено", "Completed", tw: "已完成").into(), None, false),
        Some(Step::Restart) => (t!("Ждёт перезагрузки", "Pending restart", tw: "等待重新啟動").into(), None, false),
        Some(Step::Failed(e)) => (tf!("Ошибка установки — 0x{:08X}", "Install error - 0x{:08X}", tw: "安裝錯誤 - 0x{:08X}", e), None, true),
    };
    Row::Update(Update { title: f.title.clone(), status, pct, bad })
}

pub(crate) fn rows() -> Vec<Row> {
    wu::first_look(ping);
    let s = wu::state();
    let found = s.found.clone().unwrap_or_default();
    let mut rows = vec![hero(&s)];
    if s.busy.is_none() && !s.note.is_empty() { rows.push(Row::Info(t!("Результат", "Result", tw: "結果").into(), s.note.clone())); }
    rows.extend(found.iter().filter(|f| !f.optional || step(&s, &f.id).is_some()).map(|f| waiting(&s, f)));
    let optional = found.iter().filter(|f| f.optional).count();
    if optional > 0 { rows.push(hint(Row::Item(more_name("optionalupdates").into(), optional.to_string(), Cmd::OpenPage(more::id("optionalupdates"))), t!("Драйверы и другие обновления по выбору", "Drivers and other updates you can choose", tw: "驅動程式與其他可選更新"))); }
    if when::automatic() == Some(false) {
        rows.push(hint(push_with("\u{E7BA}", t!("Автоматические обновления выключены", "Automatic updates are turned off", tw: "自動更新已關閉"), t!("Включить", "Turn on", tw: "開啟"), Cmd::With(set, "automatic=1".into())),
            t!("Политика этого ПК не даёт Windows самой искать обновления", "A policy on this PC keeps Windows from looking for updates by itself", tw: "此電腦上的原則使 Windows 無法自行尋找更新")));
    }
    rows.push(head(t!("Дополнительные параметры", "More options", tw: "其他選項")));
    rows.push(hint(switch(t!("Получать последние обновления, как только они будут доступны", "Get the latest updates as soon as they're available", tw: "在最新更新可用時立即取得"), || when::on("latest"), || flip("latest"), "\u{E789}"),
        t!("Обновления, исправления и улучшения — раньше других", "Be among the first to get the latest non-security updates, fixes, and improvements", tw: "搶先取得最新的非安全性更新、修正與改進")));
    rows.push(hint(PAUSE.row(t!("Приостановить обновления", "Pause updates", tw: "暫停更新")), t!("Не дольше пяти недель", "For five weeks at most", tw: "最多五週")));
    for key in ["updatehistory", "updateoptions", "windowsinsider"] { rows.push(more::row(key)); }
    rows.extend(folds::help("help-update", "Windows Update", &[
        (t!("Обновление Windows", "Update Windows", tw: "更新 Windows"), "https://support.microsoft.com/windows/update-windows-3c5ae7fc-9fb6-9af1-1984-b5e0412c556a"),
        (t!("Последние сведения об обновлениях Windows 11", "Windows 11 release information", tw: "Windows 11 版本資訊"), "https://learn.microsoft.com/windows/release-health/windows11-release-information"),
    ]));
    rows
}

fn more_name(key: &str) -> &'static str { more::get(more::id(key)).map_or("", |m| (m.name)()) }

/// Optional updates: nothing is picked until the user picks it.
pub(super) fn optional() -> Vec<Row> {
    wu::first_look(ping);
    let s = wu::state();
    let found = s.found.clone().unwrap_or_default();
    let mut rows = vec![];
    let group = |driver: bool| found.iter().filter(move |f| f.optional && f.driver == driver);
    for (driver, name) in [(true, t!("Обновления драйверов", "Driver updates", tw: "驅動程式更新")), (false, t!("Другие обновления", "Other updates", tw: "其他更新"))] {
        if group(driver).next().is_none() { continue; }
        rows.push(head(name));
        rows.extend(group(driver).map(|f| match (step(&s, &f.id), &s.busy) { (None, None) | (Some(Step::Failed(_)), None) => Row::Optional(f.id.clone(), f.title.clone(), s.picked.contains(&f.id)), _ => waiting(&s, f) }));
    }
    if rows.is_empty() { rows.push(Row::Info(t!("Необязательных обновлений нет", "No optional updates are available", tw: "沒有可用的選用更新").into(), String::new())); }
    match (&s.busy, s.picked.len()) {
        (Some(b), _) => rows.insert(0, Row::Info(b.clone(), String::new())),
        (_, 0) => {}
        (_, n) => rows.push(push_with("\u{E896}", &tf!("Выбрано: {}", "Selected: {}", tw: "已選取：{}", n), t!("Скачать и установить", "Download & install", tw: "下載並安裝"), Cmd::InstallPicked)),
    }
    if s.busy.is_none() && !s.note.is_empty() { rows.push(Row::Info(t!("Результат", "Result", tw: "結果").into(), s.note.clone())); }
    rows
}

pub(super) fn history() -> Vec<Row> {
    let mut rows = vec![];
    match past::HISTORY.get() {
        None => rows.push(Row::Info(t!("Загрузка…", "Loading…", tw: "載入中…").into(), String::new())),
        Some(all) if all.is_empty() => rows.push(Row::Info(t!("Обновлений ещё не было", "No updates yet", tw: "尚無更新").into(), String::new())),
        Some(all) => for (kind, key, name, glyph) in [
            (past::Kind::Feature, "wu-feature", t!("Обновления компонентов", "Feature Updates", tw: "功能更新"), "\u{E8FC}"), (past::Kind::Quality, "wu-quality", t!("Исправления", "Quality Updates", tw: "品質更新"), "\u{E90F}"),
            (past::Kind::Driver, "wu-driver", t!("Обновления драйверов", "Driver Updates", tw: "驅動程式更新"), "\u{E950}"), (past::Kind::Definition, "wu-definition", t!("Обновления определений", "Definition Updates", tw: "定義更新"), "\u{EA18}"),
            (past::Kind::Other, "wu-other", t!("Другие обновления", "Other Updates", tw: "其他更新"), "\u{E895}"),
        ] {
            let of: Vec<Row> = all.iter().filter(|p| p.kind == kind).map(entry).collect();
            if !of.is_empty() { rows.extend(plain(key, kind == past::Kind::Quality, &format!("{name} ({})", of.len()), "", glyph, of)); }
        },
    }
    rows.push(related());
    rows.push(more::row("uninstallupdates"));
    rows.push(more::row("recovery"));
    rows
}

/// A click opens what Microsoft says about it.
fn entry(p: &past::Past) -> Row {
    let line = match (p.error, p.removed) {
        (Some(e), _) => tf!("Не удалось установить {} — 0x{:08X}", "Failed to install on {} - 0x{:08X}", tw: "{} 安裝失敗 - 0x{:08X}", p.day, e),
        (None, true) => tf!("Удалено {}", "Uninstalled on {}", tw: "已於 {} 解除安裝", p.day),
        (None, false) => tf!("Успешно установлено {}", "Successfully installed on {}", tw: "已於 {} 成功安裝", p.day),
    };
    let about = |h: HWND, url: &str| run_file(h, url, "");
    if p.about.starts_with("https://") || p.about.starts_with("http://") { hint(Row::Item(p.title.clone(), String::new(), Cmd::With(about, p.about.clone())), &line) } else { Row::Update(Update { title: p.title.clone(), status: line, pct: None, bad: p.error.is_some() }) }
}

pub(super) fn uninstall() -> Vec<Row> {
    let mut rows = vec![Row::Caption(t!("Удаляйте обновление, только если после него что-то сломалось", "Only take an update off if something broke after it", tw: "只有在更新造成問題時才解除安裝").into())];
    match past::INSTALLED.get() {
        None => rows.push(Row::Info(t!("Загрузка…", "Loading…", tw: "載入中…").into(), String::new())),
        Some(all) => rows.extend(all.into_iter().map(|(kb, day)| {
            let go = |_: HWND, kb: &str| {
                orders::ask("uninstall-update", kb.into(), t!("Обновление удалено, перезагрузка завершит это", "The update is taken off, a restart finishes it", tw: "已解除安裝更新，重新啟動後完成"));
                Some(t!("Windows удаляет обновление, это займёт несколько минут…", "Windows is taking the update off, this takes some minutes…", tw: "Windows 正在解除安裝更新，需要幾分鐘…").into())
            };
            hint(push_with("\u{E895}", &tf!("Обновление Windows ({})", "Update for Windows ({})", tw: "Windows 更新 ({})", kb), t!("Удалить", "Uninstall", tw: "解除安裝"), Cmd::SureWith(go, kb.clone())), &tf!("Установлено {}", "Installed on {}", tw: "安裝於 {}", day))
        })),
    }
    rows
}
