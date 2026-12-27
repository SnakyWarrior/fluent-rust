//! The window of a batch rename, in the shared design of small windows: two ways to name, a preview, Rename and Cancel.
use super::plan::{Item, Plan, Problem, Rule, name_of, plan, split};
use crate::*;
use std::collections::HashSet;
use winrust_common::kit::form::{self, Event, Field, Form};

const SEEN: usize = 1000; // the lines of the preview: more would make typing slow

fn problem_text(p: &Problem) -> String {
    match p {
        Problem::Bad { old, new } => tf!("«{}» нельзя переименовать в «{}»", "\"{}\" can't be renamed to \"{}\"", ar: "لا يمكن إعادة تسمية \"{}\" إلى \"{}\"", ja: "「{}」を「{}」に変更することはできません", pt: "\"{}\" não pode ser renomeado para \"{}\"", zh: "无法将“{}”重命名为“{}”", es: "No se puede cambiar el nombre de \"{}\" a \"{}\"", de: "\"{}\" kann nicht in \"{}\" umbenannt werden", fr: "Impossible de renommer « {} » en « {} »", tr: "\"{}\" adı \"{}\" olarak değiştirilemez", tw: "無法將「{}」重新命名為「{}」", ko: "\"{}\"의 이름을 \"{}\"(으)로 바꿀 수 없습니다", uk: "«{}» не можна перейменувати на «{}»", pl: "Nie można zmienić nazwy „{}” na „{}”", old, new),
        Problem::Twice(name) => tf!("Одинаковое имя у нескольких объектов: {}", "Several items would get the same name: {}", ar: "ستحصل عدة عناصر على الاسم نفسه: {}", ja: "複数の項目が同じ名前になります: {}", pt: "Vários itens ficariam com o mesmo nome: {}", zh: "多个项目将使用相同的名称：{}", es: "Varios elementos tendrían el mismo nombre: {}", de: "Mehrere Elemente bekämen denselben Namen: {}", fr: "Plusieurs éléments auraient le même nom : {}", tr: "Birden çok öğe aynı adı alırdı: {}", tw: "多個項目會使用相同的名稱：{}", ko: "여러 항목의 이름이 같아집니다: {}", uk: "Кілька елементів матимуть однакове ім'я: {}", pl: "Kilka elementów miałoby tę samą nazwę: {}", name),
        Problem::Taken(name) => already_exists_text(Path::new(name)),
        Problem::Nested(name) => tf!("Папка, в которой лежит этот объект, тоже переименовывается: {}", "The folder of this item is being renamed too: {}", ar: "يُعاد تسمية مجلد هذا العنصر أيضًا: {}", ja: "この項目のフォルダーも名前が変更されます: {}", pt: "A pasta deste item também está sendo renomeada: {}", zh: "此项目所在的文件夹也将被重命名：{}", es: "También se cambia el nombre de la carpeta de este elemento: {}", de: "Der Ordner dieses Elements wird ebenfalls umbenannt: {}", fr: "Le dossier de cet élément est aussi renommé : {}", tr: "Bu öğenin klasörü de yeniden adlandırılıyor: {}", tw: "此項目所在的資料夾也會重新命名：{}", ko: "이 항목이 있는 폴더의 이름도 바뀝니다: {}", uk: "Тека цього елемента теж перейменовується: {}", pl: "Zmieniana jest też nazwa folderu tego elementu: {}", name),
    }
}

/// The preview: old name, arrow, new name; a last line says how many more there are.
fn preview(plan: &Plan) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = plan.pairs.iter().take(SEEN).map(|(from, to)| vec![name_of(from), format!("→  {}", name_of(to))]).collect();
    let below = plan.pairs.len().saturating_sub(SEEN);
    if below > 0 { rows.push(vec![tf!("…и ещё {}", "…and {} more", ar: "…و{} أخرى", ja: "…他 {} 件", pt: "…e mais {}", zh: "…还有 {} 个", es: "…y {} más", de: "…und {} weitere", fr: "…et {} de plus", tr: "…ve {} tane daha", tw: "…還有 {} 個", ko: "…외 {}개", uk: "…і ще {}", pl: "…i jeszcze {}", below)]); }
    rows
}

/// Asks how to name `items`; the renames to do, None when cancelled. Modal: `h` is disabled meanwhile (the desktop is not).
pub(super) unsafe fn ask(h: HWND, items: Vec<Item>, taken: HashSet<String>) -> Option<Vec<(PathBuf, PathBuf)>> {
    let first = items.first()?;
    let stem = split(&name_of(&first.path), first.dir).0.to_string();
    let title = tf!("Переименовать: {}", "Rename {} items", ar: "إعادة تسمية {} من العناصر", ja: "{} 個の項目の名前を変更", pt: "Renomear {} itens", zh: "重命名 {} 个项目", es: "Cambiar el nombre de {} elementos", de: "{} Elemente umbenennen", fr: "Renommer {} éléments", tr: "{} öğeyi yeniden adlandır", tw: "重新命名 {} 個項目", ko: "{}개 항목 이름 바꾸기", uk: "Перейменувати: {}", pl: "Zmień nazwy ({})", items.len());
    let new_name = t!("Новое имя", "New name", ar: "الاسم الجديد", ja: "新しい名前", pt: "Novo nome", zh: "新名称", es: "Nuevo nombre", de: "Neuer Name", fr: "Nouveau nom", tr: "Yeni ad", tw: "新名稱", ko: "새 이름", uk: "Нове ім'я", pl: "Nowa nazwa");
    let (find, with) = (t!("Найти", "Find", ar: "بحث", ja: "検索する文字列", pt: "Localizar", zh: "查找内容", es: "Buscar", de: "Suchen nach", fr: "Rechercher", tr: "Bul", tw: "尋找", ko: "찾을 내용", uk: "Знайти", pl: "Znajdź"), t!("Заменить на", "Replace with", ar: "استبدال بـ", ja: "置換後の文字列", pt: "Substituir por", zh: "替换为", es: "Reemplazar por", de: "Ersetzen durch", fr: "Remplacer par", tr: "Şununla değiştir", tw: "取代為", ko: "바꿀 내용", uk: "Замінити на", pl: "Zamień na"));
    let form = Form {
        title, wide: 560, ok: rename_label().into(), list: Some((vec![240], 190)),
        tabs: vec![t!("Имя и номер", "Name and number", ar: "الاسم والرقم", ja: "名前と番号", pt: "Nome e número", zh: "名称和编号", es: "Nombre y número", de: "Name und Nummer", fr: "Nom et numéro", tr: "Ad ve numara", tw: "名稱和編號", ko: "이름과 번호", uk: "Ім'я та номер", pl: "Nazwa i numer").into(), t!("Найти и заменить", "Find and replace", ar: "بحث واستبدال", ja: "検索と置換", pt: "Localizar e substituir", zh: "查找和替换", es: "Buscar y reemplazar", de: "Suchen und ersetzen", fr: "Rechercher et remplacer", tr: "Bul ve değiştir", tw: "尋找和取代", ko: "찾기 및 바꾸기", uk: "Знайти й замінити", pl: "Znajdź i zamień").into()],
        fields: vec![Field { label: new_name.into(), text: stem, ..Field::default() }, Field { label: with.into(), ..Field::default() }],
        ..Form::default()
    };
    let (mut now, mut replace) = (Plan::default(), false);
    form::run(if desk() { ptr::null_mut() } else { GetAncestor(h, GA_ROOT) }, form, &mut |form, event| {
        match event {
            Event::Ok => return !now.pairs.is_empty() && now.problem.is_none(),
            Event::Shown => form.relabel(&[Some(new_name), None]),
            Event::Tab(i) => {
                replace = i == 1;
                form.relabel(&if replace { [Some(find), Some(with)] } else { [Some(new_name), None] });
                form.focus(0);
            }
            Event::Changed => {}
            _ => return false,
        }
        let v = form.values();
        now = plan(&items, &if replace { Rule::Replace(&v[0], &v[1]) } else { Rule::Number(v[0].trim()) }, &taken);
        form.rows(&preview(&now));
        form.say(&now.problem.as_ref().map(problem_text).unwrap_or_default());
        form.ready(!now.pairs.is_empty() && now.problem.is_none());
        false
    }).then_some(now.pairs)
}
