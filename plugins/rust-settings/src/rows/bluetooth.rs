//! Bluetooth & devices › Devices: the radio, the saved devices by kind as Windows lists them, those nearby, and the page's own settings.
//! What is saved is shown without a radio too: it is still there when one is plugged in again.

use super::*;
use crate::bt::{Dev, Kind};
use folds::{plain, push, push_with};
use knobs::{hint, switch};

fn head(s: &str) -> Row { Row::Header(s.into()) }

pub(crate) fn air_row() -> Row { Row::Switch(t!("Режим «в самолёте»", "Airplane mode", ar: "وضع الطائرة", ja: "機内モード", pt: "Modo avião", zh: "飞行模式", es: "Modo avión", de: "Flugmodus", fr: "Mode Avion", tr: "Uçak modu", tw: "飛航模式", uk: "Режим «у літаку»", pl: "Tryb samolotowy").into(), air_on, Op::Air) }

fn state(d: &Dev) -> String {
    let now = if d.connected { t!("Подключено", "Connected", ar: "متصل", ja: "接続済み", pt: "Conectado", zh: "已连接", es: "Conectado", de: "Verbunden", fr: "Connecté", tr: "Bağlı", tw: "已連線", uk: "Підключено", pl: "Połączono") } else { t!("Сопряжено", "Paired", ar: "مقترن", ja: "ペアリング済み", pt: "Pareado", zh: "已配对", es: "Emparejado", de: "Gekoppelt", fr: "Associé", tr: "Eşleştirildi", tw: "已配對", uk: "Сполучено", pl: "Sparowane") };
    match d.battery { Some(b) => format!("{now} · {b}%"), None => now.into() }
}

/// A saved device: its state, and inside what can be done with it.
fn card(d: &Dev, radio: bool) -> Vec<Row> {
    let mut inside = vec![];
    if radio {
        let act = if d.connected { t!("Отключить", "Disconnect", ar: "قطع الاتصال", ja: "切断", pt: "Desconectar", zh: "断开连接", es: "Desconectar", de: "Trennen", fr: "Déconnecter", tr: "Bağlantıyı kes", tw: "中斷連線", uk: "Відключити", pl: "Rozłącz") } else { t!("Подключить", "Connect", ar: "اتصال", ja: "接続", pt: "Conectar", zh: "连接", es: "Conectar", de: "Verbinden", fr: "Connecter", tr: "Bağlan", tw: "連線", uk: "Підключити", pl: "Połącz") };
        inside.push(push(t!("Подключение", "Connection", tw: "連線"), act, Cmd::BtDevice(d.id.clone())));
    }
    if let Some(day) = &d.last { inside.push(Row::Info(t!("Последнее подключение", "Last connected", tw: "上次連線").into(), day.clone())); }
    inside.push(push(&tf!("Удалить: {}", "Remove {}", tw: "移除 {}", d.name), t!("Удалить устройство", "Remove device", ar: "إزالة الجهاز", ja: "デバイスを削除", pt: "Remover dispositivo", zh: "删除设备", es: "Quitar dispositivo", de: "Gerät entfernen", fr: "Supprimer l’appareil", tr: "Cihazı kaldır", tw: "移除裝置", uk: "Видалити пристрій", pl: "Usuń urządzenie"),
        Cmd::SureWith(|_, id| { bt::unpair(id.into(), ping); None }, d.id.clone())));
    plain(folds::key(&d.id), false, &d.name, &state(d), d.glyph, inside)
}

/// Who sees this PC while the radio is on.
fn radio_row(s: &bt::State) -> Row {
    if s.bt.is_none() {
        return hint(push_with("\u{E702}", t!("Адаптер Bluetooth не найден", "No Bluetooth adapter found", tw: "找不到藍牙介面卡"), t!("Диспетчер устройств", "Device Manager", tw: "裝置管理員"), groups::device_manager()),
            t!("Подключите его или включите в BIOS; сохранённые устройства остаются здесь", "Plug one in or turn it on in the BIOS; the saved devices stay here", tw: "請插入介面卡或在 BIOS 中開啟；已儲存的裝置會保留在此"));
    }
    let about = if s.bt == Some(true) { tf!("Компьютер виден как «{}»", "Discoverable as \"{}\"", tw: "可探索的名稱為「{}」", overview::pc_name()) } else { t!("Выключен", "Off", tw: "關閉").into() };
    hint(Row::Switch("Bluetooth".into(), bt_on, Op::Bt), &about)
}

/// Windows writes the same value from its own switch.
const QUICK: &str = r"Software\Microsoft\Windows\CurrentVersion\Bluetooth";

pub(crate) fn bt_rows() -> Vec<Row> { rows(&bt::state()) }

fn rows(s: &bt::State) -> Vec<Row> {
    let on = s.bt == Some(true);
    let mut rows = vec![radio_row(s)];
    if on {
        let find = if s.scanning { t!("поиск…", "searching…", ar: "جارٍ البحث…", ja: "検索中…", pt: "procurando…", zh: "正在搜索…", es: "buscando…", de: "Suche läuft…", fr: "recherche…", tr: "aranıyor…", tw: "正在搜尋…", uk: "пошук…", pl: "wyszukiwanie…") } else { t!("Добавить устройство", "Add device", tw: "新增裝置") };
        rows.push(hint(push_with("\u{E710}", t!("Добавить устройство", "Add device", tw: "新增裝置"), find, Cmd::BtScan), t!("Мышь, клавиатура, наушники и другие; включите на них режим сопряжения", "Mice, keyboards, headphones and more; put them in pairing mode first", tw: "滑鼠、鍵盤、耳機等；請先讓裝置進入配對模式")));
        let near: Vec<&Dev> = s.nearby.iter().filter(|d| !s.paired.iter().any(|p| p.id == d.id)).collect();
        if !near.is_empty() { rows.push(head(t!("Устройства поблизости", "Nearby devices", ar: "الأجهزة القريبة", ja: "近くのデバイス", pt: "Dispositivos próximos", zh: "附近的设备", es: "Dispositivos cercanos", de: "Geräte in der Nähe", fr: "Appareils à proximité", tr: "Yakındaki cihazlar", tw: "附近的裝置", uk: "Пристрої поблизу", pl: "Urządzenia w pobliżu"))); }
        for d in near {
            rows.push(push_with(d.glyph, &d.name, t!("Сопрячь", "Pair", ar: "إقران", ja: "ペアリング", pt: "Parear", zh: "配对", es: "Emparejar", de: "Koppeln", fr: "Associer", tr: "Eşleştir", tw: "配對", uk: "Сполучити", pl: "Sparuj"), Cmd::BtPair(d.id.clone())));
        }
    }
    for (kind, name) in [(Kind::Input, t!("Ввод", "Input", tw: "輸入")), (Kind::Audio, t!("Звук", "Audio", tw: "音訊")), (Kind::Other, t!("Другие устройства", "Other devices", tw: "其他裝置"))] {
        let of: Vec<&Dev> = s.paired.iter().filter(|d| d.kind == kind).collect();
        if !of.is_empty() { rows.push(head(name)); }
        rows.extend(of.into_iter().flat_map(|d| card(d, on)));
    }
    if s.paired.is_empty() {
        rows.push(head(t!("Устройства", "Devices", ar: "الأجهزة", ja: "デバイス", pt: "Dispositivos", zh: "设备", es: "Dispositivos", de: "Geräte", fr: "Appareils", tr: "Cihazlar", tw: "裝置", uk: "Пристрої", pl: "Urządzenia")));
        rows.push(Row::Info(t!("Сохранённых устройств нет", "No saved devices", tw: "沒有已儲存的裝置").into(), String::new()));
    }
    rows.extend(groups::attached());
    rows.push(head(t!("Параметры устройств", "Device settings", tw: "裝置設定")));
    rows.push(hint(Row::Toggle { label: t!("Быстрое сопряжение", "Show notifications to connect using Swift Pair", tw: "顯示使用快速配對連線的通知").into(), key: QUICK, name: "QuickPair", on_when: 1, default: 1 },
        t!("Предлагать новое устройство, когда оно рядом и готово к сопряжению", "Offer a new device when it is close by and in pairing mode", tw: "當新裝置在附近且處於配對模式時提供連線")));
    rows.push(hint(switch(t!("Загружать драйверы через лимитное подключение", "Download drivers and device software over metered connections", tw: "透過計量付費連線下載驅動程式和裝置軟體"), groups::admin::costly, groups::admin::flip_costly, "\u{E896}"), t!("Может привести к расходам; нужны права администратора", "Data charges may apply; needs administrator rights", tw: "可能需支付數據費用；需要系統管理員權限")));
    if on {
        // Explorer's tray icon for this is gone without Explorer (#341)
        rows.push(head(t!("Связанные параметры", "Related settings", tw: "相關設定")));
        rows.extend(plain("btfiles", true, t!("Передача файлов", "File transfer", ar: "نقل الملفات", ja: "ファイル転送", pt: "Transferência de arquivos", zh: "文件传输", es: "Transferencia de archivos", de: "Dateiübertragung", fr: "Transfert de fichiers", tr: "Dosya aktarımı", tw: "檔案傳輸", uk: "Передавання файлів", pl: "Przesyłanie plików"), t!("По Bluetooth", "Via Bluetooth", tw: "透過藍牙"), "\u{E8DE}", vec![
            Row::Item(t!("Отправить файлы", "Send files", ar: "إرسال ملفات", ja: "ファイルを送信", pt: "Enviar arquivos", zh: "发送文件", es: "Enviar archivos", de: "Dateien senden", fr: "Envoyer des fichiers", tr: "Dosya gönder", tw: "傳送檔案", uk: "Надіслати файли", pl: "Wyślij pliki").into(), String::new(), Cmd::BtFiles("-send")),
            Row::Item(t!("Получить файлы", "Receive files", ar: "استلام ملفات", ja: "ファイルを受信", pt: "Receber arquivos", zh: "接收文件", es: "Recibir archivos", de: "Dateien empfangen", fr: "Recevoir des fichiers", tr: "Dosya al", tw: "接收檔案", uk: "Отримати файли", pl: "Odbierz pliki").into(), String::new(), Cmd::BtFiles("-receive")),
        ]));
    }
    rows.extend(folds::help("help-bt", "Bluetooth", &[(t!("Устранение неполадок Bluetooth", "Fixing Bluetooth problems", tw: "修正藍牙問題"), "https://support.microsoft.com/windows/fix-bluetooth-problems-in-windows-723e092f-03fa-858b-5c80-131ec3fba75c")]));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(name: &str, kind: Kind) -> Dev { Dev { id: name.into(), name: name.into(), connected: false, kind, glyph: "\u{E702}", battery: None, last: None } }

    #[test]
    fn saved_devices_are_listed_without_a_radio_and_cannot_be_connected_then() {
        let s = bt::State { paired: vec![dev("Buds", Kind::Audio), dev("Mouse", Kind::Input)], ..Default::default() };
        let names = |rows: &[Row]| rows.iter().filter_map(find::label).map(String::from).collect::<Vec<_>>();
        let off = names(&rows(&s));
        assert!(off.iter().any(|n| n == "Buds") && off.iter().any(|n| n == "Mouse"));
        assert!(!off.iter().any(|n| n == "Добавить устройство"));
        let on = names(&rows(&bt::State { bt: Some(true), ..s.clone() }));
        assert!(on.iter().any(|n| n == "Добавить устройство"));
        let has = |radio| card(&s.paired[0], radio).iter().any(|r| matches!(r, Row::Group(_, _, _, inside) if inside.iter().any(|x| matches!(x, Row::Push(_, _, Cmd::BtDevice(_), _)))));
        assert!(has(true) && !has(false));
    }
}
