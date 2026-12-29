//! System › Nearby sharing: who may send files here, and where they go.

use super::*;
use folds::push_with;
use knobs::{Choice, hint};
use winrust_common::reg;

const CDP: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\CDP";
const PAGE: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\CDP\SettingsPage";
const WHO: &str = "NearShareChannelUserAuthzPolicy";

static SHARE: Choice = Choice {
    glyph: "\u{E72D}",
    items: || [t!("Выкл.", "Off", tw: "關閉"), t!("Только мои устройства", "My devices only", tw: "僅限我的裝置"), t!("Все, кто рядом", "Everyone nearby", tw: "附近的所有人")].map(String::from).to_vec(),
    cur: || Some(reg::get_dword(CDP, WHO).unwrap_or(0).min(2) as usize),
    set: |i| {
        reg::set_dword(CDP, WHO, i as u32);
        if i > 0 { reg::set_dword(PAGE, WHO, i as u32); } // what Windows' own switch goes back to
    },
};

fn folder() -> String {
    reg::get_text(CDP, "NearShareFileSaveLocation").filter(|s| !s.is_empty()).unwrap_or_else(|| format!(r"{}\Downloads", std::env::var("USERPROFILE").unwrap_or_default()))
}
fn choose(hwnd: HWND) -> Option<String> {
    let to = sys::pick_folder(hwnd)?;
    (!reg::set_text(CDP, "NearShareFileSaveLocation", &to)).then(|| t!("Не удалось сохранить", "Could not save it", tw: "無法儲存").into())
}

pub(super) fn rows() -> Vec<Row> {
    let mut rows = vec![
        hint(SHARE.row(t!("Обмен с устройствами поблизости", "Nearby sharing", tw: "附近分享")), t!("Файлы и ссылки по Bluetooth и Wi-Fi", "Files and links, over Bluetooth and Wi-Fi", tw: "透過藍牙和 Wi-Fi 傳送檔案與連結")),
        hint(push_with("\u{E8B7}", t!("Сохранять полученные файлы в", "Save files I receive to", tw: "將我收到的檔案儲存至"), t!("Изменить", "Change", tw: "變更"), Cmd::Run(choose)), &folder()),
    ];
    if bt::state().bt.is_none() { rows.push(Row::Info(t!("Для обмена нужен Bluetooth", "Sharing needs a Bluetooth adapter", tw: "分享需要藍牙介面卡").into(), t!("адаптер не найден", "none found", tw: "找不到").into())); }
    rows.extend([related(), page(BT_PAGE, t!("Устройства, сопряжение, передача файлов", "Devices, pairing, file transfer", tw: "裝置、配對、檔案傳輸"))]);
    rows
}
