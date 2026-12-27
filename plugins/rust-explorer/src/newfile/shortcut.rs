//! rust-explorer: "New" > "Shortcut…" (#1888): asks what the shortcut opens, its arguments and its name.
use crate::*;
use super::registry::expand_env;
use winrust_common::kit::form::{self, Event, Field, Form, Open};

/// What the target field names, and the arguments typed after a quoted path. None: not a full path.
fn parse_target(text: &str) -> Option<(PathBuf, String)> {
    let text = expand_env(text.trim());
    let (path, args) = match text.strip_prefix('"') {
        Some(rest) => rest.split_once('"').unwrap_or((rest, "")),
        None => (text.as_str(), ""),
    };
    let path = PathBuf::from(path.trim());
    path.is_absolute().then(|| (path, args.trim().to_string()))
}

/// The shortcut's name when none was typed: the target's own, a file's without its extension, a drive's letter.
fn default_name(target: &Path, folder: bool) -> String {
    let name = if folder { target.file_name() } else { target.file_stem() };
    name.map_or_else(|| {
        let root = target.to_string_lossy();
        root.trim_end_matches(['\\', '/', ':']).rsplit(['\\', '/']).next().unwrap_or_default().to_string()
    }, |n| n.to_string_lossy().into_owned())
}

/// The typed name without the ".lnk" we add. None: a character no file name can have.
fn clean_name(typed: &str) -> Option<&str> {
    let name = typed.trim();
    let cut = name.len().saturating_sub(4);
    let name = if name.is_char_boundary(cut) && name[cut..].eq_ignore_ascii_case(".lnk") { name[..cut].trim_end() } else { name };
    (!name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])).then_some(name)
}

/// Off the UI thread: the target may be on a slow network.
fn make(target: &Path, args: &str, name: &str, dir: &Path) -> Result<PathBuf, String> {
    let meta = fs::metadata(target).map_err(|e| format!("{}: {e}", target.display()))?;
    let name = if name.is_empty() { default_name(target, meta.is_dir()) } else { name.to_string() };
    sh::write_shortcut(target, args, jobs::free_name(dir, &format!("{name}.lnk"), false))
}

/// "Browse…": a file. The name follows it while it is empty.
unsafe fn browse(form: &Open) {
    let label = t!("Все файлы", "All files", ar: "كل الملفات", ja: "すべてのファイル", pt: "Todos os arquivos", zh: "所有文件", es: "Todos los archivos", de: "Alle Dateien", fr: "Tous les fichiers", tr: "Tüm dosyalar", tw: "所有檔案", ko: "모든 파일", uk: "Усі файли", pl: "Wszystkie pliki");
    let Some(path) = winrust_picker::choose(form.window, &format!("{label}|*.*|"), || openwith::native_file(form.window, label, "*.*", title())) else { return };
    form.set(0, &path.to_string_lossy());
    if form.values()[2].is_empty() { form.set(2, &default_name(&path, false)); }
    form.focus(2);
}

/// Begins to make what was typed. Whether it did: the window hears of the end by WM_LINK_MADE.
fn submit(form: &Open, dir: &Path) -> bool {
    let v = form.values();
    let Some((target, more)) = parse_target(&v[0]) else {
        form.say(t!("Введите полный путь к файлу или папке", "Enter the full path of a file or folder", ar: "أدخل المسار الكامل لملف أو مجلد", ja: "ファイルまたはフォルダーの完全なパスを入力してください", pt: "Insira o caminho completo de um arquivo ou pasta", zh: "请输入文件或文件夹的完整路径", es: "Escribe la ruta completa de un archivo o una carpeta", de: "Geben Sie den vollständigen Pfad einer Datei oder eines Ordners ein", fr: "Entrez le chemin complet d’un fichier ou d’un dossier", tr: "Bir dosyanın veya klasörün tam yolunu girin", tw: "請輸入檔案或資料夾的完整路徑", ko: "파일 또는 폴더의 전체 경로를 입력하세요", uk: "Введіть повний шлях до файлу або папки", pl: "Podaj pełną ścieżkę pliku lub folderu"));
        return false;
    };
    let Some(name) = clean_name(&v[2]).map(str::to_string) else {
        form.say(bad_name_text());
        return false;
    };
    let args = format!("{more} {}", v[1].trim()).trim().to_string();
    let (to, dir) = (form.window as isize, dir.to_path_buf());
    std::thread::spawn(move || {
        sh::init();
        let _ = wm::LINK_MADE.post(to, make(&target, &args, &name, &dir));
    });
    true
}

fn title() -> &'static str { t!("Новый ярлык", "New shortcut", ar: "اختصار جديد", ja: "新しいショートカット", pt: "Novo atalho", zh: "新建快捷方式", es: "Nuevo acceso directo", de: "Neue Verknüpfung", fr: "Nouveau raccourci", tr: "Yeni kısayol", tw: "新增捷徑", ko: "새 바로 가기", uk: "Новий ярлик", pl: "Nowy skrót") }

/// Asks for a new shortcut in `dir` and makes it. Modal: `h` is disabled meanwhile. Returns the file made, None when cancelled.
pub(super) unsafe fn ask(h: HWND, dir: &Path) -> Option<PathBuf> {
    let field = |label: &str, browse: Option<&str>| Field { label: label.into(), browse: browse.map(Into::into), ..Field::default() };
    let fields = vec![
        field(t!("Расположение файла или папки", "Location of the file or folder", ar: "موقع الملف أو المجلد", ja: "ファイルまたはフォルダーの場所", pt: "Local do arquivo ou da pasta", zh: "文件或文件夹的位置", es: "Ubicación del archivo o la carpeta", de: "Speicherort der Datei oder des Ordners", fr: "Emplacement du fichier ou du dossier", tr: "Dosyanın veya klasörün konumu", tw: "檔案或資料夾的位置", ko: "파일 또는 폴더의 위치", uk: "Розташування файлу або папки", pl: "Lokalizacja pliku lub folderu"), Some(t!("Обзор…", "Browse…", ar: "استعراض…", ja: "参照…", pt: "Procurar…", zh: "浏览…", es: "Examinar…", de: "Durchsuchen…", fr: "Parcourir…", tr: "Gözat…", tw: "瀏覽…", ko: "찾아보기…", uk: "Огляд…", pl: "Przeglądaj…"))),
        field(t!("Аргументы (необязательно)", "Arguments (optional)", ar: "الوسائط (اختياري)", ja: "引数 (省略可)", pt: "Argumentos (opcional)", zh: "参数（可选）", es: "Argumentos (opcional)", de: "Argumente (optional)", fr: "Arguments (facultatif)", tr: "Bağımsız değişkenler (isteğe bağlı)", tw: "引數（選填）", ko: "인수(선택 사항)", uk: "Аргументи (необов'язково)", pl: "Argumenty (opcjonalnie)"), None),
        field(t!("Имя ярлыка (необязательно)", "Name of the shortcut (optional)", ar: "اسم الاختصار (اختياري)", ja: "ショートカットの名前 (省略可)", pt: "Nome do atalho (opcional)", zh: "快捷方式名称（可选）", es: "Nombre del acceso directo (opcional)", de: "Name der Verknüpfung (optional)", fr: "Nom du raccourci (facultatif)", tr: "Kısayolun adı (isteğe bağlı)", tw: "捷徑名稱（選填）", ko: "바로 가기 이름(선택 사항)", uk: "Назва ярлика (необов'язково)", pl: "Nazwa skrótu (opcjonalnie)"), None),
    ];
    let form = Form { title: title().into(), wide: 520, fields, ok: t!("Создать", "Create", ar: "إنشاء", ja: "作成", pt: "Criar", zh: "创建", es: "Crear", de: "Erstellen", fr: "Créer", tr: "Oluştur", tw: "建立", ko: "만들기", uk: "Створити", pl: "Utwórz").into(), ..Form::default() };
    let (mut made, mut busy) = (None, false);
    form::run(if desk() { ptr::null_mut() } else { GetAncestor(h, GA_ROOT) }, form, &mut |form, event| {
        match event {
            Event::Changed => form.say(""),
            Event::Browse(_) => browse(form),
            Event::Ok => if !busy { busy = submit(form, dir); form.ready(!busy); },
            Event::Posted(wm::WM_LINK_MADE, wp, _) => match wm::LINK_MADE.take(wp) {
                Ok(lnk) => { made = Some(lnk); return true; }
                Err(e) => { busy = false; form.ready(true); form.say(&e); }
            },
            _ => {}
        }
        false
    });
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_target_is_a_full_path_with_arguments_after_quotes() {
        let of = |s: &str| parse_target(s).map(|(p, a)| (p.to_string_lossy().into_owned(), a));
        let is = |p: &str, a: &str| Some((p.to_string(), a.to_string()));
        assert_eq!(of(r" C:\My Files\a b.txt "), is(r"C:\My Files\a b.txt", ""));
        assert_eq!(of(r#""C:\My Files\tool.exe" -x "one two""#), is(r"C:\My Files\tool.exe", r#"-x "one two""#));
        assert_eq!(of(r#""C:\a.txt"#), is(r"C:\a.txt", ""));
        for bad in ["", "  ", "notepad", r"docs\a.txt", "https://example.com"] { assert_eq!(of(bad), None, "{bad:?}"); }
    }

    #[test]
    fn an_empty_name_is_taken_from_the_target() {
        assert_eq!(default_name(Path::new(r"C:\a\Tool.v2.exe"), false), "Tool.v2");
        assert_eq!(default_name(Path::new(r"C:\a\My.Folder"), true), "My.Folder");
        assert_eq!(default_name(Path::new(r"D:\"), true), "D");
        assert_eq!(default_name(Path::new(r"\\server\share\"), true), "share");
    }

    #[test]
    fn typed_names_lose_the_extension_and_cannot_hold_path_characters() {
        assert_eq!(clean_name(" Notes "), Some("Notes"));
        assert_eq!(clean_name("Notes.LNK"), Some("Notes"));
        assert_eq!(clean_name("日本"), Some("日本"));
        assert_eq!(clean_name(""), Some(""));
        for bad in [r"a\b", "a/b", "a:b", "what?", "<x>"] { assert_eq!(clean_name(bad), None, "{bad:?}"); }
    }

    #[test]
    fn a_shortcut_is_made_beside_one_of_the_same_name() {
        let d = env::temp_dir().join(format!("rx-new-lnk-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let file = d.join("one.txt");
        fs::write(&file, "x").unwrap();
        sh::init();
        assert_eq!(make(&file, "-a", "", &d).unwrap(), d.join("one.lnk"));
        assert_eq!(make(&file, "", "one", &d).unwrap(), d.join("one (2).lnk"));
        assert!(make(&d.join("missing"), "", "", &d).is_err());
        fs::remove_dir_all(&d).unwrap();
    }
}
