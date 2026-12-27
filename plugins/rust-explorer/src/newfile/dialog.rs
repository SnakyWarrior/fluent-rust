//! rust-explorer: "New" > "New file type…", in the shared design of small windows.
use crate::*;
use super::{add_type, normalize_ext};
use winrust_common::kit::form::{self, Event, Field, Form};

/// Asks for an extension and an optional type name, registers it per user.
pub(crate) unsafe fn add_type_dialog(h: HWND) {
    let field = |label: &str, hint: &str| Field { label: label.into(), hint: hint.into(), ..Field::default() };
    let fields = vec![
        field(t!("Расширение (например, .md)", "Extension (for example .md)", ar: "الامتداد (على سبيل المثال .md)", ja: "拡張子 (例: .md)", pt: "Extensão (por exemplo, .md)", zh: "文件扩展名（例如 .md）", es: "Extensión (por ejemplo, .md)", de: "Erweiterung (zum Beispiel .md)", fr: "Extension (par exemple .md)", tr: "Uzantı (örneğin .md)", tw: "副檔名（例如 .md）", uk: "Розширення (наприклад, .md)", pl: "Rozszerzenie (na przykład .md)"), ".md"),
        field(t!("Название типа (необязательно)", "Type name (optional)", ar: "اسم النوع (اختياري)", ja: "種類の名前 (省略可)", pt: "Nome do tipo (opcional)", zh: "类型名称（可选）", es: "Nombre del tipo (opcional)", de: "Typname (optional)", fr: "Nom du type (facultatif)", tr: "Tür adı (isteğe bağlı)", tw: "類型名稱（選填）", uk: "Назва типу (необов'язково)", pl: "Nazwa typu (opcjonalnie)"), t!("Например, Документ Markdown", "For example, Markdown document", ar: "على سبيل المثال، مستند Markdown", ja: "例: Markdown ドキュメント", pt: "Por exemplo, documento Markdown", zh: "例如 Markdown 文档", es: "Por ejemplo, documento Markdown", de: "Zum Beispiel Markdown-Dokument", fr: "Par exemple, document Markdown", tr: "Örneğin Markdown belgesi", tw: "例如 Markdown 文件", uk: "Наприклад, Документ Markdown", pl: "Na przykład dokument Markdown")),
    ];
    let form = Form {
        title: t!("Новый тип файла", "New file type", ar: "نوع ملف جديد", ja: "新しいファイルの種類", pt: "Novo tipo de arquivo", zh: "新建文件类型", es: "Nuevo tipo de archivo", de: "Neuer Dateityp", fr: "Nouveau type de fichier", tr: "Yeni dosya türü", tw: "新增檔案類型", uk: "Новий тип файлу", pl: "Nowy typ pliku").into(),
        wide: 460, fields, ok: t!("Добавить", "Add", ar: "إضافة", ja: "追加", pt: "Adicionar", zh: "添加", es: "Agregar", de: "Hinzufügen", fr: "Ajouter", tr: "Ekle", tw: "新增", uk: "Додати", pl: "Dodaj").into(), ..Form::default()
    };
    form::run(if desk() { ptr::null_mut() } else { GetAncestor(h, GA_ROOT) }, form, &mut |form, event| {
        match event {
            Event::Changed => form.say(""),
            Event::Ok => {
                let v = form.values();
                let Some(ext) = normalize_ext(&v[0]) else {
                    form.say(t!("Введите правильное расширение, например .md", "Enter a valid extension, for example .md", ar: "أدخل امتدادًا صالحًا، على سبيل المثال .md", ja: "有効な拡張子を入力してください (例: .md)", pt: "Digite uma extensão válida, por exemplo .md", zh: "请输入有效的扩展名，例如 .md", es: "Escriba una extensión válida, por ejemplo .md", de: "Geben Sie eine gültige Erweiterung ein, zum Beispiel .md", fr: "Saisissez une extension valide, par exemple .md", tr: "Geçerli bir uzantı girin, örneğin .md", tw: "請輸入有效的副檔名，例如 .md", uk: "Введіть правильне розширення, наприклад .md", pl: "Podaj prawidłowe rozszerzenie, na przykład .md"));
                    return false;
                };
                if add_type(&ext, &v[1]) { return true; }
                form.say(t!("Не удалось записать в реестр", "Could not write to the registry", ar: "تعذرت الكتابة في السجل", ja: "レジストリに書き込めませんでした", pt: "Não foi possível gravar no registro", zh: "无法写入注册表", es: "No se pudo escribir en el registro", de: "Konnte nicht in die Registrierung schreiben", fr: "Impossible d’écrire dans le registre", tr: "Kayıt defterine yazılamadı", tw: "無法寫入登錄檔", uk: "Не вдалося записати в реєстр", pl: "Nie udało się zapisać do rejestru"));
            }
            _ => {}
        }
        false
    });
}
