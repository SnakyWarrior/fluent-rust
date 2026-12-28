//! topbar: Win+P. How the displays of this PC work together: the four ways Windows has, the one in use marked.
use super::*;
use windows_sys::Win32::Devices::Display::*;

/// PC screen only, duplicate, extend, second screen only: DISPLAYCONFIG_TOPOLOGY_*, which are the SDC_TOPOLOGY_* flags too.
const WAYS: [i32; 4] = [DISPLAYCONFIG_TOPOLOGY_INTERNAL, DISPLAYCONFIG_TOPOLOGY_CLONE, DISPLAYCONFIG_TOPOLOGY_EXTEND, DISPLAYCONFIG_TOPOLOGY_EXTERNAL];

fn now() -> Option<usize> {
    let (mut paths, mut modes) = (0u32, 0u32);
    unsafe {
        if GetDisplayConfigBufferSizes(QDC_DATABASE_CURRENT, &mut paths, &mut modes) != 0 { return None; }
        let mut p: Vec<DISPLAYCONFIG_PATH_INFO> = vec![zeroed(); paths as usize];
        let mut m: Vec<DISPLAYCONFIG_MODE_INFO> = vec![zeroed(); modes as usize];
        let mut way = 0;
        if QueryDisplayConfig(QDC_DATABASE_CURRENT, &mut paths, p.as_mut_ptr(), &mut modes, m.as_mut_ptr(), &mut way) != 0 { return None; }
        WAYS.iter().position(|&w| w == way)
    }
}

fn name(i: usize) -> &'static str {
    match i {
        0 => t!("Только экран компьютера", "PC screen only", ar: "شاشة الكمبيوتر فقط", ja: "PC 画面のみ", pt: "Somente tela do computador", zh: "仅电脑屏幕", es: "Solo pantalla de PC", de: "Nur PC-Bildschirm", fr: "Écran du PC uniquement", tr: "Yalnızca bilgisayar ekranı", tw: "僅電腦螢幕", ko: "PC 화면만", uk: "Лише екран ПК", pl: "Tylko ekran komputera"),
        1 => t!("Повторяющийся", "Duplicate", ar: "تكرار", ja: "複製", pt: "Duplicar", zh: "复制", es: "Duplicado", de: "Duplizieren", fr: "Dupliquer", tr: "Yinele", tw: "同步顯示", ko: "복제", uk: "Дублювати", pl: "Duplikuj"),
        2 => t!("Расширить", "Extend", ar: "توسيع", ja: "拡張", pt: "Estender", zh: "扩展", es: "Ampliar", de: "Erweitern", fr: "Étendre", tr: "Genişlet", tw: "延伸", ko: "확장", uk: "Розширити", pl: "Rozszerz"),
        _ => t!("Только второй экран", "Second screen only", ar: "الشاشة الثانية فقط", ja: "セカンド スクリーンのみ", pt: "Somente segunda tela", zh: "仅第二屏幕", es: "Solo segunda pantalla", de: "Nur zweiter Bildschirm", fr: "Deuxième écran uniquement", tr: "Yalnızca ikinci ekran", tw: "僅第二個螢幕", ko: "두 번째 화면만", uk: "Лише другий екран", pl: "Tylko drugi ekran"),
    }
}

/// Shared by the projection tile and Win+P: a menu over the tray, or Windows' own panel in the older styles.
pub(crate) unsafe fn project() {
    if !fluent() {
        AllowSetForegroundWindow(u32::MAX);
        close_now();
        let _ = std::process::Command::new(winrust_common::launch::system_program("DisplaySwitch.exe")).spawn();
        return;
    }
    let on = now();
    let items = (0..WAYS.len()).map(|i| MItem::new(name(i)).on(on == Some(i))).collect();
    let title = t!("Проецирование", "Project", ar: "عرض", ja: "表示", pt: "Projetar", zh: "投影", es: "Proyectar", de: "Projizieren", fr: "Projeter", tr: "Yansıt", tw: "投影", ko: "프로젝트", uk: "Проєктування", pl: "Rzutuj");
    menu(crate::barmon::left() + crate::barmon::width() - sc(160), Some((null_mut(), "\u{EBC6}", title.to_string(), String::new())), items, move |i| {
        if on == Some(i) || i >= WAYS.len() { return; }
        // the displays take a second to change: not on the bar's thread
        crate::shared::spawn(move || unsafe { SetDisplayConfig(0, null(), 0, null(), SDC_APPLY | WAYS[i] as u32); });
    });
}
