//! Windows Update: Advanced options, Delivery Optimization and the Insider Program.

use super::{updates::{flip, set}, *};
use folds::plain;
use knobs::{Choice, hint, switch};
use wu::{agent, past, when};

pub(super) static PRODUCTS: slow::Slow<Option<bool>> = slow::Slow::new(agent::products);

/// A time of the day as the user's region writes it.
pub(super) fn clock(hour: u32, minute: u32) -> String {
    let t = windows_sys::Win32::Foundation::SYSTEMTIME { wYear: 2026, wMonth: 1, wDay: 1, wHour: hour as u16, wMinute: minute as u16, ..unsafe { std::mem::zeroed() } };
    let mut b = [0u16; 64];
    let n = unsafe { windows_sys::Win32::Globalization::GetTimeFormatEx(null(), 2, &t, null(), b.as_mut_ptr(), 64) }; // TIME_NOSECONDS
    String::from_utf16_lossy(&b[..(n - 1).max(0) as usize])
}

fn every_hour() -> Vec<String> { (0..24).map(|h| clock(h, 0)).collect() }
fn hours(a: u32, b: u32) { set(null_mut(), &format!("hours={a}-{b}")); }

static ACTIVE: Choice = Choice {
    glyph: "\u{E823}",
    items: || vec![t!("Автоматически", "Automatically", tw: "自動").into(), t!("Вручную", "Manually", tw: "手動").into()],
    cur: || Some(usize::from(when::hours().is_some())),
    set: |i| if i == 0 { _ = set(null_mut(), "hours=smart") } else { let (a, b) = when::hours_now(); hours(a, when::nearest_end(a, b)) },
};
static FROM: Choice = Choice { glyph: "\u{E823}", items: every_hour, cur: || Some(when::hours_now().0 as usize), set: |i| hours(i as u32, when::nearest_end(i as u32, when::hours_now().1)) };
/// An end too far from the start moves the start.
static TO: Choice = Choice {
    glyph: "\u{E823}", items: every_hour, cur: || Some(when::hours_now().1 as usize),
    set: |i| { let (a, b) = (when::hours_now().0, i as u32); hours(if when::nearest_end(a, b) == b { a } else if a == b { (b + 23) % 24 } else { (b + 24 - when::LONGEST) % 24 }, b) },
};

pub(super) fn rows() -> Vec<Row> {
    let on = |name: &str, about: &str, get: fn() -> Option<bool>, flip: fn(), glyph| hint(switch(name, get, flip, glyph), about);
    let mut rows = vec![
        on(t!("Получать обновления для других продуктов Майкрософт", "Receive updates for other Microsoft products", tw: "接收其他 Microsoft 產品的更新"), t!("Office и другие продукты вместе с обновлениями Windows", "Get Microsoft Office and other updates together with Windows updates", tw: "將 Microsoft Office 與其他更新連同 Windows 更新一起取得"),
            || PRODUCTS.get().flatten(), || if let Some(Some(on)) = PRODUCTS.get() { set(null_mut(), &format!("products={}", u8::from(!on))); }, "\u{E81C}"),
        on(t!("Обновить как можно быстрее", "Get me up to date", tw: "讓我保持最新狀態"), t!("Перезагрузка как можно скорее, даже в период активности; за 15 минут придёт уведомление", "Restart as soon as possible, even during active hours, with a notice 15 minutes before", tw: "盡快重新啟動以完成更新（即使在使用時間內），並在 15 分鐘前通知您"),
            || when::on("expedited"), || flip("expedited"), "\u{EB9D}"),
        on(t!("Скачивать обновления через лимитные подключения", "Download updates over metered connections", tw: "透過計量付費連線下載更新"), t!("Может взиматься плата за трафик", "Data charges may apply", tw: "可能需支付數據費用"), || when::on("metered"), || flip("metered"), "\u{EC05}"),
        on(t!("Уведомлять, когда нужна перезагрузка", "Notify me when a restart is required to finish updating", tw: "需要重新啟動以完成更新時通知我"), t!("Показывать уведомление о перезагрузке", "Show a notification when your device needs a restart to finish updating", tw: "當裝置需要重新啟動以完成更新時顯示通知"),
            || when::on("notify"), || flip("notify"), "\u{EA8F}"),
    ];
    let (a, b) = when::hours_now();
    let span = tf!("Сейчас с {} до {}; в это время ПК не перезагрузится", "Currently {} to {}; your PC won't restart during these hours", tw: "目前為 {} 至 {}；在此期間電腦不會重新啟動", clock(a, 0), clock(b, 0));
    let mut inside = vec![ACTIVE.row(t!("Настраивать период активности", "Adjust active hours", tw: "調整使用時間"))];
    if when::hours().is_some() { inside.extend([FROM.row(t!("Начало", "Start time", tw: "開始時間")), hint(TO.row(t!("Конец", "End time", tw: "結束時間")), t!("Не больше 18 часов", "Up to 18 hours", tw: "最多 18 小時"))]); }
    rows.extend(plain("wu-hours", false, t!("Период активности", "Active hours", tw: "使用時間"), &span, "\u{E823}", inside));
    rows.push(head(t!("Дополнительные параметры", "Additional options", tw: "其他選項")));
    for key in ["optionalupdates", "deliveryoptimization", "recovery"] { rows.push(more::row(key)); }
    rows.push(on(t!("Автоматические обновления", "Automatic updates", tw: "自動更新"), t!("Windows сама ищет и устанавливает обновления", "Windows looks for updates and installs them by itself", tw: "Windows 會自行尋找並安裝更新"),
        when::automatic, || if let Some(on) = when::automatic() { set(null_mut(), &format!("automatic={}", u8::from(!on))); }, "\u{E895}"));
    rows.push(repair::update());
    let set_here = when::policies();
    let about = if set_here.is_empty() { t!("Политик обновления нет", "No update policies are set", tw: "未設定任何更新原則").into() } else { tf!("Настроено политик: {}", "Policies set on this PC: {}", tw: "此電腦上設定的原則：{}", set_here.len()) };
    rows.extend(plain("wu-policies", false, t!("Настроенные политики обновления", "Configured update policies", tw: "已設定的更新原則"), &about, "\u{E8D7}", set_here.into_iter().map(|(n, v)| Row::Info(n, v)).collect()));
    rows
}

// ---- Delivery Optimization ----

fn from_others() -> Option<bool> { past::SHARING.get().map(|s| matches!(s.mode.as_str(), "Lan" | "Group" | "Internet")) }

static WHERE: Choice = Choice {
    glyph: "\u{E839}",
    items: || vec![t!("Устройства в моей сети", "Devices on my local network", tw: "我區域網路上的裝置").into(), t!("Устройства в Интернете и в моей сети", "Devices on the internet and my local network", tw: "網際網路和我區域網路上的裝置").into()],
    cur: || past::SHARING.get().map(|s| usize::from(s.mode == "Internet")),
    set: |i| _ = set(null_mut(), if i == 1 { "share=internet" } else { "share=local" }),
};

pub(super) fn sharing() -> Vec<Row> {
    let share = hint(switch(t!("Разрешить загрузки с других устройств", "Allow downloads from other devices", tw: "允許從其他裝置下載"), from_others, || if let Some(on) = from_others() { set(null_mut(), if on { "share=off" } else { "share=local" }); }, "\u{E896}"),
        if when::sharing_locked() { t!("Сейчас выключено политикой; включение снимет её", "A policy turns this off now; turning it on takes the policy away", tw: "目前由原則關閉；開啟後會移除該原則") } else { t!("Ваш ПК может и отдавать части обновлений таким устройствам", "Your PC may also send parts of updates to these devices", tw: "您的電腦也可能將部分更新傳送給這些裝置") });
    let mut rows = vec![share];
    if from_others() == Some(true) { rows.push(WHERE.row(t!("Откуда разрешено", "Allow downloads from", tw: "允許下載來源"))); }
    rows.push(head(t!("Монитор активности: этот месяц", "Activity monitor: this month", tw: "活動監視器：本月")));
    match past::SHARING.get() {
        None => rows.push(Row::Info(t!("Загрузка…", "Loading…", tw: "載入中…").into(), String::new())),
        Some(s) => rows.extend([
            t!("От Майкрософт", "From Microsoft", tw: "來自 Microsoft"), t!("С ПК в моей сети", "From PCs on your local network", tw: "來自區域網路上的電腦"), t!("С ПК в Интернете", "From PCs on the internet", tw: "來自網際網路上的電腦"), t!("Отдано другим", "Uploaded to others", tw: "已上傳給其他裝置"),
        ].iter().zip(s.month).map(|(n, v)| Row::Info(n.to_string(), power::size(v)))),
    }
    rows
}

// ---- Insider ----

pub(super) fn insider() -> Vec<Row> {
    let read = |key: &str, name: &str| winrust_common::reg::get_text(&format!(r"HKLM\SOFTWARE\Microsoft\WindowsSelfHost\{key}"), name).filter(|s| !s.is_empty());
    let channel = read(r"UI\Selection", "UIBranch").or_else(|| read("Applicability", "BranchName"));
    vec![
        Row::Info(t!("Канал предварительной оценки", "Insider channel", tw: "測試人員通道").into(), channel.unwrap_or_else(|| t!("Этот ПК не участвует", "This PC has not joined", tw: "此電腦尚未加入").into())),
        hint(Row::Item(t!("Присоединиться или сменить канал", "Join or change the channel", tw: "加入或變更通道").into(), String::new(), Cmd::Windows("ms-settings:windowsinsider")), t!("Нужна учётная запись Майкрософт, поэтому откроется страница самой Windows", "This needs a Microsoft account, so Windows' own page opens", tw: "需要 Microsoft 帳戶，因此會開啟 Windows 自己的頁面")),
    ]
}
