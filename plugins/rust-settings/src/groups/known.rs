//! Network: the Wi-Fi networks this PC remembers, near or not, and whether others on the network may see this PC.

use super::*;
use folds::{plain, push};
use knobs::Choice;
use slow::Slow;

pub(super) static SAVED: Slow<Option<Vec<String>>> = Slow::new(wifi::saved_all);

pub(super) fn rows() -> Vec<Row> {
    let said = |s: &str| vec![Row::Info(s.into(), String::new())];
    match SAVED.get() {
        None => said(t!("Загрузка…", "Loading…", tw: "正在載入…")),
        Some(None) => said(t!("На этом компьютере нет адаптера Wi-Fi", "This PC has no Wi-Fi adapter", tw: "此電腦沒有 Wi-Fi 介面卡")),
        Some(Some(all)) if all.is_empty() => said(t!("Сохранённых сетей нет", "No saved networks", tw: "沒有已儲存的網路")),
        Some(Some(all)) => all.into_iter().flat_map(|name| plain(folds::key(&name), false, &name, t!("Сохранена", "Saved", tw: "已儲存"), "\u{E701}", vec![
            push(&tf!("Забыть: {}", "Forget {}", tw: "忘記 {}", name), t!("Забыть", "Forget", tw: "忘記"), Cmd::SureWith(|_, name| {
                let done = wifi::forget(name);
                SAVED.again();
                Some(if done { t!("Сеть забыта", "The network is forgotten", tw: "已忘記網路") } else { t!("Windows не удалила сеть", "Windows did not remove the network", tw: "Windows 未移除該網路") }.into())
            }, name.clone())),
        ])).collect(),
    }
}

/// 0: public, 1: private; None: no network, or one of a company, which decides itself.
pub(super) static KIND: Slow<Option<usize>> = Slow::new(|| unsafe {
    use windows::Win32::{Networking::NetworkListManager::*, System::Com::*};
    _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let nlm: INetworkListManager = CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL).ok()?;
    let mut one = [None];
    nlm.GetNetworks(NLM_ENUM_NETWORK_CONNECTED).ok()?.Next(&mut one, None).ok()?;
    match one[0].take()?.GetCategory().ok()? { NLM_NETWORK_CATEGORY_PUBLIC => Some(0), NLM_NETWORK_CATEGORY_PRIVATE => Some(1), _ => None }
});
static PROFILE: Choice = Choice {
    glyph: "\u{E774}",
    items: || [t!("Общедоступная сеть (рекомендуется)", "Public network (recommended)", tw: "公用網路（建議）"), t!("Частная сеть", "Private network", tw: "私人網路")].map(String::from).to_vec(),
    cur: || KIND.get().flatten(),
    set: |i| orders::ask("network", if i == 1 { "Private" } else { "Public" }.into(), t!("Тип сети изменён", "The network profile is changed", tw: "已變更網路設定檔")),
};

pub(super) fn profile() -> Option<Row> {
    KIND.get().flatten()?;
    Some(knobs::hint(PROFILE.row(t!("Тип сетевого профиля", "Network profile type", tw: "網路設定檔類型")), t!("В общедоступной сети другие устройства не видят этот компьютер; нужны права администратора", "On a public network other devices cannot see this PC; needs administrator rights", tw: "在公用網路上，其他裝置看不到此電腦；需要系統管理員權限")))
}
