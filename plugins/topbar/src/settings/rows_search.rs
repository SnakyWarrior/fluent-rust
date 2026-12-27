//! Search among the bar's buttons: Windows 11's own four ways in its styles, a button or a wide field in the others.

use super::*;

pub(super) fn search_rows() -> Vec<Row> {
    if crate::fluent() {
        let ways = [
            (0, t!("Скрыть", "Hide", es: "Ocultar", de: "Ausblenden", fr: "Masquer", pt: "Ocultar", zh: "隐藏", tw: "隱藏", uk: "Сховати").to_string()),
            (1, t!("Только значок", "Search icon only", es: "Solo icono", de: "Nur Symbol", fr: "Icône uniquement", pt: "Somente ícone", zh: "仅图标", tw: "僅圖示", uk: "Лише значок").to_string()),
            (3, t!("Значок и подпись", "Search icon and label", es: "Icono y etiqueta", de: "Symbol und Beschriftung", fr: "Icône et libellé", pt: "Ícone e rótulo", zh: "图标和标签", tw: "圖示與標籤", uk: "Значок і підпис").to_string()),
            (2, t!("Поле поиска", "Search box", es: "Cuadro de búsqueda", de: "Suchfeld", fr: "Zone de recherche", pt: "Caixa de pesquisa", zh: "搜索框", tw: "搜尋方塊", uk: "Поле пошуку").to_string()),
        ];
        return vec![choice(t!("Поиск", "Search", ar: "البحث", ja: "検索", pt: "Pesquisa", zh: "搜索", es: "Buscar", de: "Suche", fr: "Recherche", tr: "Ara", tw: "搜尋", ko: "검색", uk: "Пошук", pl: "Szukaj"), &ways, crate::search_mode(), |mode| {
            crate::set_search_mode(mode);
            unsafe { relook(true) };
        })];
    }
    let mut rows = vec![toggle(t!("Поиск", "Search", ar: "البحث", ja: "検索", pt: "Pesquisa", zh: "搜索", es: "Buscar", de: "Suche", fr: "Recherche", tr: "Ara", tw: "搜尋", ko: "검색", uk: "Пошук", pl: "Szukaj"), crate::opt(Opt::NoSearch) == 0, || { flip(Opt::NoSearch); unsafe { relook(true) } })];
    if crate::opt(Opt::NoSearch) == 0 {
        rows.push(toggle(t!("Широкое поле поиска", "Wide search field", ar: "حقل بحث واسع", ja: "幅の広い検索ボックス", pt: "Campo de pesquisa largo", zh: "宽搜索框", es: "Campo de búsqueda ancho", de: "Breites Suchfeld", fr: "Champ de recherche large", tr: "Geniş arama alanı", tw: "寬搜尋方塊", ko: "넓은 검색창", uk: "Широке поле пошуку", cs: "Široké pole hledání", pl: "Szerokie pole wyszukiwania"), crate::opt(Opt::SearchPill) != 0, || { flip(Opt::SearchPill); unsafe { relook(true) } }));
    }
    rows
}
