//! The pages that read the PC itself, in the frames and the order of Windows' Settings. Their rows come from `rows/`; here what
//! belongs together goes into one card.

use super::*;
use folds::{card, plain, push, push_with};
use knobs::hint;

fn op(row: &Row) -> Option<Op> { match folds::core(row) { Row::Cycle(_, _, op) | Row::Switch(_, _, op) => Some(*op), _ => None } }

/// Takes the rows out of `rows` that do one of these.
fn take(rows: &mut Vec<Row>, wanted: impl Fn(Op) -> bool) -> Vec<Row> { rows.extract_if(.., |r| op(r).is_some_and(&wanted)).collect() }
macro_rules! take { ($rows:expr, $($p:pat_param)|+) => { take(&mut $rows, |o| matches!(o, $($p)|+)) } }

/// The rows under each heading.
fn sections(rows: Vec<Row>) -> Vec<(String, Vec<Row>)> {
    let mut all: Vec<(String, Vec<Row>)> = vec![];
    for r in rows {
        match r {
            Row::Header(name) => all.push((name, vec![])),
            r => { if all.is_empty() { all.push((String::new(), vec![])); } all.last_mut().unwrap().1.push(r); }
        }
    }
    all
}

/// The rows of `page`, grouped.
pub(crate) fn framed(page: usize, rows: Vec<Row>) -> Vec<Row> {
    match page {
        0 => display(rows),
        1 => sound(rows),
        2 => power(rows),
        NET_PAGE => network(rows),
        BT_PAGE => bluetooth(rows),
        STORAGE_PAGE => storage(rows),
        ABOUT_PAGE => about(rows),
        SHORTCUTS_PAGE => tools(rows),
        _ => rows,
    }
}

fn display(mut rows: Vec<Row>) -> Vec<Row> {
    let multi = rows.iter().any(|r| matches!(r, Row::Arrange(_)));
    let mut out: Vec<Row> = vec![];
    if multi { out.extend(rows.extract_if(.., |r| matches!(r, Row::Arrange(_)))); }
    let which = take!(rows, Op::Monitor);
    let mut wide = vec![];
    if multi { out.extend(which) } else { wide.extend(which) }
    out.push(head(t!("Яркость и цвет", "Brightness & color", tw: "亮度與色彩")));
    out.extend(rows.extract_if(.., |r| matches!(r, Row::Slider(..))));
    if let Some(night) = take!(rows, Op::Night).pop() {
        out.extend(card("night", false, hint(night, t!("Более тёплые цвета, чтобы легче заснуть", "Use warmer colors to help block blue light", tw: "使用較暖的色彩以協助阻擋藍光")), take!(rows, Op::NightSchedule)));
    }
    out.extend(take!(rows, Op::Hdr).into_iter().map(|r| hint(r, t!("Более яркие и насыщенные видео, игры и приложения", "More vivid videos, games and apps on a display that can show it", tw: "在支援的顯示器上呈現更鮮豔的影片、遊戲與應用程式"))));
    out.push(head(t!("Масштаб и расположение", "Scale & layout", tw: "縮放與版面配置")));
    out.extend(take!(rows, Op::Scale).into_iter().map(|r| hint(r, t!("Размер текста, приложений и других элементов", "Change the size of text, apps, and other items", tw: "變更文字、應用程式與其他項目的大小"))));
    out.extend(take!(rows, Op::Res).into_iter().map(|r| hint(r, t!("Подберите под подключённый дисплей", "Adjust the resolution to fit your connected display", tw: "調整解析度以符合已連接的顯示器"))));
    out.extend(take!(rows, Op::Orient));
    out.extend(plain("displays", multi, t!("Несколько дисплеев", "Multiple displays", tw: "多部顯示器"), t!("Режим показа изображения", "Choose the presentation mode for your displays", tw: "選擇顯示器的簡報模式"), "\u{E7C4}", take!(rows, Op::Topology | Op::Primary | Op::BarHere)));
    out.push(related());
    wide.extend(take!(rows, Op::Hz));
    out.extend(plain("wide", false, t!("Дополнительные параметры дисплея", "Advanced display", tw: "進階顯示器"), t!("Сведения о дисплее, частота обновления", "Display information, refresh rate", tw: "顯示器資訊、重新整理頻率"), "\u{E7F4}", wide));
    out.push(windows(t!("Графика", "Graphics", tw: "圖形"), t!("Видеокарта для каждого приложения, в параметрах Windows", "The graphics card for each app, in Windows' own Settings", tw: "於 Windows 設定中為各應用程式選擇顯示卡"), "ms-settings:display-advancedgraphics"));
    out.extend(folds::help("help-display", t!("Дисплей", "Display", tw: "顯示器"), &[(t!("Настройка нескольких мониторов", "Setting up multiple monitors", tw: "設定多部監視器"), "https://support.microsoft.com/windows/how-to-use-multiple-monitors-in-windows-329c6962-5a4d-b481-7baa-bec9671f728a")]));
    out
}

fn sound(rows: Vec<Row>) -> Vec<Row> {
    let mut out = vec![];
    for (i, (name, inside)) in sections(rows).into_iter().enumerate() {
        if i < 2 {
            out.push(head(&name));
            out.extend(inside);
            if i == 0 { out.push(hear::mono()); }
        } else {
            out.push(head(t!("Дополнительно", "Advanced", tw: "進階")));
            out.extend(plain("mixer", true, t!("Микшер громкости", "Volume mixer", tw: "音量混音程式"), &name, "\u{E9E9}", inside));
        }
    }
    out.push(push_with("\u{E713}", t!("Другие параметры звука", "More sound settings", tw: "更多音效設定"), t!("Открыть", "Open", tw: "開啟"), Cmd::Open("control.exe".into(), "mmsys.cpl".into())));
    out.extend(folds::help("help-sound", t!("Звук", "Sound", tw: "音效"), &[]));
    out
}

fn power(mut rows: Vec<Row>) -> Vec<Row> {
    let mut out: Vec<Row> = rows.extract_if(.., |r| matches!(r, Row::Header(_))).collect();
    let lid = take!(rows, Op::Lid { .. });
    let saver = take!(rows, Op::SaverAt);
    let sleep = take!(rows, Op::Screen | Op::Sleep);
    out.extend(rows.into_iter().filter(|r| !matches!(r, Row::Cycle(_, text, Op::Nop) if text() == power::battery(0, 128, 0))));
    out.extend(plain("sleep", true, t!("Время отключения экрана и перехода в сон", "Screen, sleep, & hibernate timeouts", tw: "螢幕、睡眠和休眠逾時"), "", "\u{E7E8}", sleep));
    if !saver.is_empty() { out.extend(plain("saver", false, t!("Экономия энергии", "Energy saver", tw: "省電模式"), t!("Меньше расход энергии и фоновая работа", "Reduce energy use and background activity", tw: "減少耗電量與背景活動"), "\u{E863}", saver)); }
    if !lid.is_empty() { out.extend(plain("lid", false, t!("Крышка", "Lid controls", tw: "上蓋控制"), t!("Что происходит, когда крышка закрыта", "What closing the lid does", tw: "闔上上蓋時的動作"), "\u{E7F8}", lid)); }
    out
}

fn storage(rows: Vec<Row>) -> Vec<Row> {
    let mut all = sections(rows).into_iter();
    let mut out = vec![];
    let (name, mut first) = all.next().unwrap_or_default();
    let sense: Vec<Row> = first.extract_if(.., |r| matches!(folds::core(r), Row::Toggle { .. })).collect();
    out.push(head(&name));
    out.extend(first);
    out.push(head(t!("Управление хранилищем", "Storage management", tw: "儲存空間管理")));
    out.extend(sense.into_iter().map(|r| hint(r, t!("Освобождает место, удаляя временные файлы", "Automatically free up space, delete temporary files", tw: "自動釋放空間並刪除暫存檔案"))));
    for (name, inside) in all { out.extend(plain("cleanup", true, &name, t!("Временные файлы и корзина", "Temporary files and the Recycle Bin", tw: "暫存檔案與資源回收筒"), "\u{EA99}", inside)); }
    out.extend(plain("volumes", false, t!("Дополнительные параметры хранилища", "Advanced storage settings", tw: "進階儲存空間設定"), t!("Место новых файлов, диски и тома, оптимизация", "Where new content is saved, disks & volumes, drive optimization", tw: "新內容的儲存位置、磁碟與磁碟區、磁碟機最佳化"), "\u{E713}", vec![
        Row::Item(t!("Место сохранения нового содержимого", "Where new content is saved", tw: "新內容的儲存位置").into(), String::new(), Cmd::Windows("ms-settings:savelocations")),
        Row::Item(t!("Диски и тома", "Disks & volumes", tw: "磁碟與磁碟區").into(), String::new(), Cmd::Windows("ms-settings:disksandvolumes")),
        push(t!("Оптимизация дисков", "Drive optimization", tw: "磁碟機最佳化"), t!("Открыть", "Open", tw: "開啟"), Cmd::Open("dfrgui.exe".into(), String::new())),
    ]));
    out
}

fn about(rows: Vec<Row>) -> Vec<Row> {
    let mut out = vec![];
    for (i, (name, mut inside)) in sections(rows).into_iter().enumerate() {
        let (key, name, glyph) = match i {
            0 => ("about-pc", t!("Характеристики устройства", "Device specifications", tw: "裝置規格"), "\u{E977}"),
            1 if !inside.is_empty() && name != "Windows" => ("about-disks", name.as_str(), "\u{EDA2}"),
            _ if name == "Windows" => ("about-windows", t!("Характеристики Windows", "Windows specifications", tw: "Windows 規格"), "\u{E770}"),
            _ => ("about-fluent", name.as_str(), "\u{E946}"),
        };
        if i == 0 && let Row::Info(_, pc) = inside.remove(0) {
            out.push(push(&pc, t!("Переименовать этот ПК", "Rename this PC", tw: "重新命名此電腦"), Cmd::Rename));
        }
        out.extend(plain(key, true, name, "", glyph, inside));
    }
    out
}

/// The keys of each tool in a card of its own.
fn tools(rows: Vec<Row>) -> Vec<Row> {
    sections(rows).into_iter().enumerate().flat_map(|(i, (name, inside))| if name.is_empty() { inside } else { plain(folds::key(&name), i == 1, &name, "", "\u{E765}", inside) }).collect()
}

fn network(rows: Vec<Row>) -> Vec<Row> {
    let mut out = vec![];
    for (name, mut inside) in sections(rows) {
        let is = |f: fn(Op) -> bool| inside.iter().any(|r| op(r).is_some_and(f));
        if is(|o| matches!(o, Op::Hot)) {
            let first = inside.remove(0);
            out.extend(card("hotspot", false, hint(first, &name), inside));
        } else if is(|o| matches!(o, Op::DnsPreset)) {
            out.extend(plain("dns", false, t!("Назначение DNS-сервера", "DNS server assignment", tw: "DNS 伺服器指派"), t!("Кто переводит адреса сайтов", "Who looks up the addresses of sites", tw: "由誰查詢網站位址"), "\u{E774}", inside));
        } else if is(|o| matches!(o, Op::Proxy)) {
            out.extend(plain("proxy", false, &name, t!("Прокси-сервер для Wi-Fi и Ethernet", "Proxy server for Wi-Fi and Ethernet connections", tw: "Wi-Fi 與乙太網路連線的 Proxy 伺服器"), "\u{E968}", inside));
        } else if name == "VPN" {
            inside.push(Row::Item(t!("Добавить VPN", "Add VPN", tw: "新增 VPN").into(), String::new(), Cmd::Windows("ms-settings:network-vpn")));
            out.extend(plain("vpn", false, &name, t!("Добавление, подключение", "Add, connect, manage", tw: "新增、連線、管理"), "\u{E705}", inside));
        } else {
            if !name.is_empty() { out.push(head(&name)); }
            out.extend(inside);
        }
    }
    // Windows keeps airplane mode here
    out.extend(rows::bt_rows().into_iter().filter(|r| matches!(op(r), Some(Op::Air))).map(|r| hint(r, t!("Отключает всю беспроводную связь", "Stop all wireless communications", tw: "停止所有無線通訊"))));
    out.extend(folds::help("help-net", t!("Сеть", "Network & internet", tw: "網路和網際網路"), &[]));
    out
}

fn bluetooth(mut rows: Vec<Row>) -> Vec<Row> {
    take!(rows, Op::Air);
    let files = rows.iter().rposition(|r| matches!(r, Row::Item(_, _, Cmd::BtFiles(_)))).and_then(|end| rows[..end].iter().rposition(|r| matches!(r, Row::Header(_))));
    if let Some(at) = files {
        let mut inside = rows.split_off(at);
        if let Row::Header(name) = inside.remove(0) {
            rows.push(related());
            rows.extend(plain("btfiles", true, &name, t!("По Bluetooth", "Via Bluetooth", tw: "透過藍牙"), "\u{E8DE}", inside));
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every setting of a page is still on it once it is grouped.
    #[test]
    fn grouping_loses_no_setting() {
        fn count(rows: &[Row]) -> usize {
            rows.iter().map(|r| match r { Row::Group(head, _, _, inside) => count(std::slice::from_ref(head)) + count(inside), r => op(r).is_some_and(|o| !matches!(o, Op::Nop)) as usize + matches!(folds::core(r), Row::Slider(..) | Row::Arrange(_)) as usize }).sum()
        }
        for page in [0, 2, STORAGE_PAGE] {
            let plain = || match page { 0 => rows::display_rows(), 2 => rows::power_rows(), _ => rows::storage_rows() };
            assert_eq!(count(&framed(page, plain())), count(&plain()), "page {page}");
        }
    }

    #[test]
    fn rows_are_split_under_their_headings() {
        let all = sections(vec![head("a"), Row::Info("1".into(), String::new()), head("b"), Row::Info("2".into(), String::new()), Row::Info("3".into(), String::new())]);
        assert_eq!(all.iter().map(|(n, r)| (n.as_str(), r.len())).collect::<Vec<_>>(), [("a", 1), ("b", 2)]);
    }
}
