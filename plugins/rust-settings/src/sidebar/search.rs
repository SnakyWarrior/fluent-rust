//! The words in the search field and where they stand.
use super::*;

pub(super) fn search_placeholder_for(l: winrust_common::Lang) -> &'static str {
    use winrust_common::Lang::*;
    match l {
        Ru => "Поиск настроек", En => "Search settings", Ja => "設定を検索", Pt => "Buscar configurações",
        Zh => "搜索设置", Cs => "Hledat v nastavení", Es => "Buscar ajustes", De => "Einstellungen suchen",
        Fr => "Rechercher", Tr => "Ayarlarda ara", ZhTw => "搜尋設定", Ko => "설정 검색", Uk => "Пошук налаштувань", Ar => "البحث في الإعدادات", Pl => "Szukaj ustawień",
    }
}

pub(super) fn search_placeholder_rect(dpi: i32) -> RECT {
    let (sp, p) = (search_pill(dpi), |v: i32| v * dpi / 96);
    RECT { left: sp.left + p(30), right: sp.right - p(52), ..sp }
}

pub(super) fn search_hint_rect(dpi: i32) -> RECT {
    let (sp, p) = (search_pill(dpi), |v: i32| v * dpi / 96);
    RECT { left: sp.right - p(50), right: sp.right - p(10), ..sp }
}
