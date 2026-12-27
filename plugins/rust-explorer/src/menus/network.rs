//! The network commands of Explorer's "…" menu and of This PC's menu, and that "…" menu itself.
use super::*;

const ADD_PLACE: usize = 0x9060;
const MAP: usize = 0x9061;
const DISCONNECT: usize = 0x9062;

pub(crate) unsafe fn network_rows(m: HMENU) {
    unsafe {
        menu::item(m, ADD_PLACE, "\u{E8F4}", t!("Добавить сетевое размещение", "Add a network location", ar: "إضافة موقع شبكة", ja: "ネットワークの場所を追加する", pt: "Adicionar um local de rede", zh: "添加一个网络位置", es: "Agregar una ubicación de red", de: "Netzwerkadresse hinzufügen", fr: "Ajouter un emplacement réseau", tr: "Ağ konumu ekle", tw: "新增網路位置", ko: "네트워크 위치 추가", uk: "Додати мережеве розташування", pl: "Dodaj lokalizację sieciową"), false);
        menu::item(m, MAP, "\u{E8CE}", t!("Подключить сетевой диск", "Map network drive", ar: "تعيين محرك أقراص الشبكة", ja: "ネットワーク ドライブの割り当て", pt: "Mapear unidade de rede", zh: "映射网络驱动器", es: "Conectar a unidad de red", de: "Netzlaufwerk verbinden", fr: "Connecter un lecteur réseau", tr: "Ağ sürücüsüne bağlan", tw: "連線網路磁碟機", ko: "네트워크 드라이브 연결", uk: "Підключити мережевий диск", pl: "Mapuj dysk sieciowy"), false);
        menu::item(m, DISCONNECT, "\u{E8CD}", t!("Отключить сетевой диск", "Disconnect network drive", ar: "قطع اتصال محرك أقراص الشبكة", ja: "ネットワーク ドライブの切断", pt: "Desconectar unidade de rede", zh: "断开网络驱动器的连接", es: "Desconectar unidad de red", de: "Netzlaufwerk trennen", fr: "Déconnecter un lecteur réseau", tr: "Ağ sürücüsünün bağlantısını kes", tw: "中斷網路磁碟機", ko: "네트워크 드라이브 연결 끊기", uk: "Відключити мережевий диск", pl: "Odłącz dysk sieciowy"), false);
    }
}

/// Runs a network command; false: `id` is none of them. The dialogs are the shell's and stay open as long as the user likes.
pub(crate) fn network_run(h: HWND, id: usize) -> bool {
    match id {
        ADD_PLACE => {
            let Some(sys) = system32() else { return true };
            if let Err(e) = std::process::Command::new(sys.join("rundll32.exe")).arg("shwebsvc.dll,AddNetPlaceRunDll").spawn() { warn(h, &e.to_string()); }
        }
        MAP | DISCONNECT => {
            let hw = h as usize; // HWND is not Send
            std::thread::spawn(move || { net_drive_dialog(hw as HWND, id == MAP); unsafe { PostMessageW(hw as HWND, wm::WM_UI, 7, 0) }; });
        }
        id if id == MENU_PIN as usize => { let dir = cur_dir(); if let Some(pin) = ui::pin_action(&dir) { edit_pin(h, &dir, pin); } }
        _ => return false,
    }
    true
}

/// The command bar's "…" menu, row for row as Explorer's; `opts` holds what else this program can switch.
/// `dir`: the folder shown, which can be pinned; None: This PC, with the network commands there.
pub(crate) unsafe fn more_menu(opts: HMENU, dir: Option<&Path>) -> HMENU {
    unsafe {
        let m = CreatePopupMenu();
        crate::undo::menu::append(m);
        if GetMenuItemCount(m) > 0 { menu::sep(m); }
        match dir {
            None => network_rows(m),
            Some(dir) => if let Some(pin) = ui::pin_action(dir) { menu::item(m, MENU_PIN as usize, if matches!(pin, pins::Action::Pin) { "\u{E718}" } else { "\u{E77A}" }, pin.label(), false); }
        }
        menu::sep(m);
        selmenu::rows(m);
        menu::sep(m);
        menu::item(m, 5, "\u{E90F}", properties_label(), false);
        menu::submenu(m, "\u{E713}", options_label(), opts);
        m
    }
}

pub(crate) fn options_label() -> &'static str { t!("Параметры", "Options", tw: "選項", de: "Optionen", fr: "Options", es: "Opciones", pt: "Opções", uk: "Параметри", pl: "Opcje") }

/// "Group by", in the folder's menu and in the Sort button's.
pub(crate) unsafe fn group_menu(m: HMENU, groups: HMENU) {
    unsafe { menu::submenu(m, "\u{E8FD}", t!("Группировка", "Group by", tw: "分組方式", de: "Gruppieren nach", fr: "Regrouper par", es: "Agrupar por", pt: "Agrupar por", uk: "Групування", pl: "Grupuj według"), groups) }
}

/// Its rows; the caller hands the picked id to `group_pick`.
pub(crate) unsafe fn group_rows(groups: HMENU) {
    unsafe {
        menu::item(groups, 13, "\u{E81C}", t!("Группировать по дате", "Group by date", ar: "تجميع حسب التاريخ", ja: "日付でグループ化", pt: "Agrupar por data", zh: "按日期分组", es: "Agrupar por fecha", de: "Nach Datum gruppieren", fr: "Grouper par date", tr: "Tarihe göre grupla", tw: "依日期分組", uk: "Групувати за датою", pl: "Grupuj według daty"), group_by(&cur_dir()) == Some(Group::Date));
        menu::item(groups, 58, "\u{E7C3}", t!("Группировать по типу", "Group by type", ar: "تجميع حسب النوع", ja: "種類でグループ化", pt: "Agrupar por tipo", zh: "按类型分组", es: "Agrupar por tipo", de: "Nach Typ gruppieren", fr: "Grouper par type", tr: "Türe göre grupla", tw: "依類型分組", ko: "유형별로 그룹화", uk: "Групувати за типом", pl: "Grupuj według typu"), group_by(&cur_dir()) == Some(Group::Type));
    }
}

pub(crate) fn group_pick(id: i32) { flip_group(&cur_dir(), if id == 13 { Group::Date } else { Group::Type }); }

/// This PC's "…" menu: the same rows, Properties is Windows' own page about the computer.
pub(crate) fn pc_more_menu(h: HWND, dir: &Path) {
    let id = unsafe {
        let opts = CreatePopupMenu();
        start_dir::append(opts, dir);
        menu::track(h, more_menu(opts, None)) as usize
    };
    match id {
        0 => {}
        5 => winrust_common::settings::open("ms-settings:about"),
        28 => undo_last(h),
        29 => redo_last(h),
        id if (start_dir::FIRST..=start_dir::LAST).contains(&id) => start_dir::pick(h, id, dir),
        id if (selmenu::ALL..=selmenu::INVERT).contains(&id) => selmenu::pick(id),
        id => { network_run(h, id); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_more_menu_has_explorer_s_rows_in_explorer_s_order() {
        unsafe {
            let ids = |dir| {
                let m = more_menu(CreatePopupMenu(), dir);
                let ids: Vec<_> = (0..GetMenuItemCount(m)).map(|i| GetMenuItemID(m, i) as usize).filter(|&id| id != 0).collect();
                DestroyMenu(m);
                ids
            };
            let rest = [selmenu::ALL, selmenu::NONE, selmenu::INVERT, 5, u32::MAX as usize];
            assert_eq!(ids(None), [&[ADD_PLACE, MAP, DISCONNECT][..], &rest].concat());
            assert_eq!(ids(Some(&std::env::temp_dir())), [&[MENU_PIN as usize][..], &rest].concat());
        }
    }
}
