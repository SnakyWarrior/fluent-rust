//! topbar: "Safely remove hardware" in the bar's menu, in place of Windows' old dialog: the devices that can go, and one click.

use super::*;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{CM_DRP_DEVICEDESC, CM_DRP_FRIENDLYNAME, CM_Request_Device_EjectW, PNP_VetoTypeUnknown};

/// Present devices Windows shows a Safely Remove Hardware icon for, by hotplug.dll's own rule: removable, not
/// surprise-removal-ok, not a dock device; started unless eject-supported. None when the list cannot be read, so
/// callers leave the icon alone. Each with its name.
pub(super) fn devices() -> Option<Vec<(u32, String)>> {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        CM_DRP_CAPABILITIES, CM_Get_DevNode_Registry_PropertyW, CM_Get_DevNode_Status, DIGCF_ALLCLASSES, DIGCF_PRESENT,
        DN_STARTED, SP_DEVINFO_DATA, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
    };
    unsafe {
        let set = SetupDiGetClassDevsW(std::ptr::null(), std::ptr::null(), std::ptr::null_mut(), DIGCF_ALLCLASSES | DIGCF_PRESENT);
        if set == 0 || set == -1 {
            return None;
        }
        let mut found = Vec::new();
        let mut idx = 0u32;
        loop {
            let mut info: SP_DEVINFO_DATA = std::mem::zeroed();
            info.cbSize = size_of::<SP_DEVINFO_DATA>() as u32;
            if SetupDiEnumDeviceInfo(set, idx, &mut info) == 0 {
                break;
            }
            idx += 1;
            let mut caps = 0u32;
            let mut caps_len = size_of::<u32>() as u32;
            let caps_ok = CM_Get_DevNode_Registry_PropertyW(info.DevInst, CM_DRP_CAPABILITIES, std::ptr::null_mut(), &mut caps as *mut _ as *mut _, &mut caps_len, 0) == 0;
            if !caps_ok {
                continue;
            }
            let (mut status, mut problem): (u32, u32) = (0, 0);
            let started = CM_Get_DevNode_Status(&mut status, &mut problem, info.DevInst, 0) == 0 && status & DN_STARTED != 0;
            if is_hotplug_device(caps, started) {
                found.push((info.DevInst, name(info.DevInst)));
            }
        }
        SetupDiDestroyDeviceInfoList(set);
        Some(found)
    }
}

/// hotplug.dll's rule for a device that belongs under the Safely Remove Hardware icon.
fn is_hotplug_device(capabilities: u32, started: bool) -> bool {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{CM_DEVCAP_DOCKDEVICE, CM_DEVCAP_EJECTSUPPORTED, CM_DEVCAP_REMOVABLE, CM_DEVCAP_SURPRISEREMOVALOK};
    capabilities & CM_DEVCAP_REMOVABLE != 0
        && capabilities & (CM_DEVCAP_DOCKDEVICE | CM_DEVCAP_SURPRISEREMOVALOK) == 0
        && (started || capabilities & CM_DEVCAP_EJECTSUPPORTED != 0)
}

fn name(device: u32) -> String {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::CM_Get_DevNode_Registry_PropertyW;
    [CM_DRP_FRIENDLYNAME, CM_DRP_DEVICEDESC].into_iter().find_map(|what| {
        let mut b = [0u16; 256];
        let mut size = size_of_val(&b) as u32;
        let ok = unsafe { CM_Get_DevNode_Registry_PropertyW(device, what, null_mut(), b.as_mut_ptr().cast(), &mut size, 0) } == 0;
        Some(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())])).filter(|n| ok && !n.is_empty())
    }).unwrap_or_else(|| t!("Устройство", "Device", ar: "جهاز", ja: "デバイス", pt: "Dispositivo", zh: "设备", es: "Dispositivo", de: "Gerät", fr: "Périphérique", tr: "Aygıt", tw: "裝置", ko: "장치", uk: "Пристрій", pl: "Urządzenie").into())
}

/// The devices as a menu at `x`; a click makes that one ready to unplug.
pub(crate) fn menu(x: i32) {
    let all = devices().unwrap_or_default();
    let title = t!("Безопасное извлечение устройства", "Safely remove hardware", ar: "إزالة الأجهزة بأمان", ja: "ハードウェアの安全な取り外し", pt: "Remover hardware com segurança", zh: "安全删除硬件", es: "Quitar hardware de forma segura", de: "Hardware sicher entfernen", fr: "Retirer le périphérique en toute sécurité", tr: "Donanımı güvenle kaldır", tw: "安全地移除硬體", ko: "하드웨어 안전하게 제거", uk: "Безпечне вилучення пристрою", pl: "Bezpieczne usuwanie sprzętu");
    let items = if all.is_empty() {
        vec![fly::MItem::head(t!("Нет устройств для извлечения", "Nothing to remove", ar: "لا يوجد ما يمكن إزالته", ja: "取り外せるデバイスはありません", pt: "Nada para remover", zh: "没有可删除的设备", es: "No hay nada que quitar", de: "Nichts zu entfernen", fr: "Rien à retirer", tr: "Kaldırılacak bir şey yok", tw: "沒有可移除的裝置", ko: "제거할 장치 없음", uk: "Немає пристроїв для вилучення", pl: "Brak sprzętu do usunięcia"))]
    } else {
        all.iter().map(|d| fly::MItem::new(&d.1)).collect()
    };
    fly::menu(x, Some((null_mut(), "\u{E88E}", title.into(), String::new())), items, move |i| {
        let Some((device, name)) = all.into_iter().nth(i) else { return };
        crate::shared::spawn(move || eject(device, &name)); // waits for the disk to be written out
    });
}

/// Tells how it went: the user pulls the plug on this answer, so silence is not one.
fn eject(device: u32, name: &str) {
    let (mut why, mut by) = (PNP_VetoTypeUnknown, [0u16; 260]);
    let done = unsafe { CM_Request_Device_EjectW(device, &mut why, by.as_mut_ptr(), by.len() as u32, 0) } == 0 && why == PNP_VetoTypeUnknown;
    let text = if done {
        t!("Устройство можно извлечь", "It is safe to unplug it now", ar: "يمكن فصله الآن بأمان", ja: "安全に取り外せます", pt: "Já pode ser removido com segurança", zh: "现在可以安全地拔出", es: "Ya se puede desconectar con seguridad", de: "Es kann jetzt sicher entfernt werden", fr: "Vous pouvez le débrancher sans risque", tr: "Artık güvenle çıkarılabilir", tw: "現在可以安全地拔除", ko: "이제 안전하게 제거할 수 있습니다", uk: "Тепер його можна безпечно від'єднати", pl: "Można go teraz bezpiecznie odłączyć")
    } else {
        t!("Устройство ещё используется. Закройте программы и окна, которые с ним работают, и повторите", "It is still in use. Close the programs and windows that use it, then try again", ar: "لا يزال قيد الاستخدام. أغلق البرامج والنوافذ التي تستخدمه ثم أعد المحاولة", ja: "まだ使用中です。使用しているプログラムとウィンドウを閉じてから、もう一度お試しください", pt: "Ainda está em uso. Feche os programas e janelas que o usam e tente novamente", zh: "设备仍在使用。请关闭正在使用它的程序和窗口，然后重试", es: "Todavía está en uso. Cierra los programas y ventanas que lo usan e inténtalo de nuevo", de: "Es wird noch verwendet. Schließen Sie die Programme und Fenster, die es verwenden, und versuchen Sie es erneut", fr: "Il est encore utilisé. Fermez les programmes et fenêtres qui l'utilisent, puis réessayez", tr: "Hâlâ kullanılıyor. Onu kullanan programları ve pencereleri kapatıp yeniden deneyin", tw: "裝置仍在使用中。請關閉使用它的程式和視窗，然後再試一次", ko: "아직 사용 중입니다. 사용하는 프로그램과 창을 닫고 다시 시도하세요", uk: "Пристрій ще використовується. Закрийте програми та вікна, які з ним працюють, і повторіть", pl: "Nadal jest używane. Zamknij programy i okna, które go używają, i spróbuj ponownie")
    };
    unsafe { winrust_common::ask::MessageBoxW(null_mut(), wide(text).as_ptr(), wide(name).as_ptr(), MB_OK | MB_SETFOREGROUND | if done { MB_ICONINFORMATION } else { MB_ICONWARNING }) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotplug_devices_follow_windows_own_rule() {
        const REMOVABLE: u32 = 4;
        const EJECT: u32 = 2;
        const DOCK: u32 = 8;
        const SURPRISE: u32 = 128;
        assert!(is_hotplug_device(REMOVABLE, true), "USB disk: removable and started");
        assert!(is_hotplug_device(REMOVABLE | EJECT, false), "eject-supported counts before it has started");
        assert!(!is_hotplug_device(EJECT, true), "ejectable but not removable");
        assert!(!is_hotplug_device(REMOVABLE | SURPRISE, true), "surprise-removal device such as a USB mouse: no icon");
        assert!(!is_hotplug_device(REMOVABLE | DOCK, true), "dock device");
        assert!(!is_hotplug_device(REMOVABLE, false), "not started and not eject-supported");
    }
}
