//! Row builders for apps, Windows Update, context menus, shortcuts, and dynamic page dispatch.

use super::*;

/// The registered size; a program without EstimatedSize gets the size of its install folder once the background
/// measurement has read it (#2080). 0: not known.
fn app_size(a: &ext::App) -> u32 {
    if a.kb != 0 { a.kb } else { ext::app_kb(&a.location).unwrap_or(0) }
}

/// Version, size and install date, whatever of them the program registered (#357).
pub(crate) fn app_info(a: &ext::App) -> String {
    super::app_meta::info_text(&a.version, app_size(a), &a.date)
}

pub(crate) fn filter_apps(a: &mut App, text: &str) {
    a.app_query = text.trim().to_lowercase();
    // A different app can now occupy the same row. Require a fresh confirmation.
    (a.scroll, a.hover, a.armed) = (0, None, None);
}

pub(crate) fn apps_rows(apps: &[ext::App], query: &str, order: AppOrder) -> Vec<Row> {
    let mut list: Vec<_> = apps.iter().filter(|a| query.is_empty() || a.search_name.contains(query)).collect();
    let count = if query.is_empty() { apps.len().to_string() } else { format!("{} / {}", list.len(), apps.len()) };
    let mut rows = vec![Row::Header(tf!("Установленные программы: {}", "Installed programs: {}", ja: "インストール済みのプログラム: {}", pt: "Programas instalados: {}", zh: "已安装程序：{}", es: "Programas instalados: {}", de: "Installierte Programme: {}", fr: "Programmes installés\u{00a0}: {}", tr: "Kurulu programlar: {}", tw: "已安裝程式：{}", uk: "Установлені програми: {}", ar: "البرامج المثبّتة: {}", pl: "Zainstalowane programy: {}", count))];
    let label = match order {
        AppOrder::Date => t!("по дате установки", "install date", ja: "インストール日", pt: "data de instalação", zh: "安装日期", es: "fecha de instalación", de: "nach Installationsdatum", fr: "date d’installation", tr: "kurulum tarihi", tw: "安裝日期", uk: "за датою встановлення", ar: "تاريخ التثبيت", pl: "data instalacji"),
        AppOrder::Size => t!("по размеру", "size", ja: "サイズ", pt: "tamanho", zh: "大小", es: "tamaño", de: "nach Größe", fr: "taille", tr: "boyut", tw: "大小", uk: "за розміром", ar: "الحجم", pl: "rozmiar"),
        AppOrder::Name => t!("по имени", "name", ja: "名前", pt: "nome", zh: "名称", es: "nombre", de: "nach Name", fr: "nom", tr: "ad", tw: "名稱", uk: "за назвою", ar: "الاسم", pl: "nazwa"),
    };
    rows.push(Row::Item(t!("Сортировка", "Sort by", ja: "並べ替え", pt: "Classificar por", zh: "排序方式", es: "Ordenar por", de: "Sortieren nach", fr: "Trier par", tr: "Sırala", tw: "排序方式", uk: "Сортування", ar: "فرز حسب", pl: "Sortuj według").into(), label.into(), Cmd::AppsSort));
    if list.is_empty() && !query.is_empty() {
        rows.push(Row::Info(t!("Ничего не найдено", "No matching apps", ar: "لا توجد تطبيقات مطابقة", ja: "該当するアプリはありません", pt: "Nenhum aplicativo encontrado", zh: "没有匹配的应用", es: "No se encontraron aplicaciones", de: "Keine passenden Apps", fr: "Aucune application trouvée", tr: "Eşleşen uygulama yok", tw: "沒有符合的應用程式", ko: "일치하는 앱 없음", uk: "Нічого не знайдено", pl: "Brak pasujących aplikacji").into(), String::new()));
    }
    match order {
        AppOrder::Name => {} // the list comes sorted by name
        AppOrder::Date => list.sort_by_cached_key(|a| std::cmp::Reverse(super::app_meta::date_text(&a.date))), // newest first, undated last
        AppOrder::Size => list.sort_by_cached_key(|a| std::cmp::Reverse(app_size(a))), // largest first, unknown last
    }
    rows.extend(list.into_iter().map(|a| Row::Item(a.name.clone(), app_info(a), Cmd::Uninstall(a.uninstall.clone(), a.icon.clone()))));
    rows
}

pub(crate) fn menu_rows() -> Vec<Row> {
    let mut rows = vec![
        Row::Header(t!("Пункты программ в меню правой кнопки", "What programs add to the right-click menu", ar: "ما تضيفه البرامج إلى قائمة النقر بزر الماوس الأيمن", ja: "プログラムが右クリック メニューに追加する項目", pt: "O que os programas adicionam ao menu do botão direito", zh: "程序添加到右键菜单的项目", es: "Lo que los programas añaden al menú contextual", de: "Was Programme zum Rechtsklick-Menü hinzufügen", fr: "Quels programmes ajoutent des éléments au menu contextuel", tr: "Programların sağ tık menüsüne ekledikleri", tw: "程式新增至右鍵選單的項目", uk: "Пункти програм у меню правої кнопки", pl: "Co programy dodają do menu prawego przycisku").into()),
        Row::Info(t!("Когда подействует", "Takes effect", ar: "يسري مفعوله", ja: "反映されるタイミング", pt: "Quando vale", zh: "生效时间", es: "Se aplica", de: "Wirksam", fr: "Prise en compte", tr: "Şu zaman uygulanır", tw: "生效時機", uk: "Коли подіє", pl: "Kiedy zadziała").into(), t!("после перезапуска проводника или входа", "after the file manager restarts or you sign in again", ar: "بعد إعادة تشغيل مدير الملفات أو تسجيل الدخول مرة أخرى", ja: "ファイル マネージャーの再起動か再サインイン後", pt: "após reiniciar o gerenciador de arquivos ou entrar de novo", zh: "重启文件管理器或重新登录后", es: "cuando se reinicia el administrador de archivos o vuelves a iniciar sesión", de: "nach einem Neustart des Dateimanagers oder erneuter Anmeldung", fr: "après le redémarrage du gestionnaire de fichiers ou une nouvelle ouverture de session", tr: "dosya yöneticisi yeniden başlayınca veya tekrar oturum açınca", tw: "重新啟動檔案管理器或重新登入後", uk: "після перезапуску Провідника або повторного входу", pl: "po ponownym uruchomieniu menedżera plików lub ponownym zalogowaniu").into()),
    ];
    for e in menu::entries() {
        let open = menu::is_open(&e.clsid);
        let details = e.details.clone();
        rows.push(Row::Menu(e));
        if open {
            rows.extend(details.into_iter().map(Row::Detail));
        }
    }
    rows
}

/// The rows of the pages that change by themselves; the others are built once.
pub(crate) fn dynamic(page: usize, apps: &mut Option<Vec<ext::App>>) -> Option<Vec<Row>> {
    let rows = match page {
        0 => Some(display_rows()),
        1 => Some(sound_rows()),
        2 => Some(power_rows()),
        NET_PAGE => Some(network_rows()),
        BT_PAGE => Some(bt_rows()),
        APPS_PAGE => {
            if let Some(list) = ext::take_programs() { *apps = Some(list); }
            let Some(list) = apps else {
                return Some(vec![Row::Header(t!("Загрузка…", "Loading…", ar: "جارٍ التحميل…", ja: "読み込み中…", pt: "Carregando…", zh: "正在加载…", es: "Cargando…", de: "Wird geladen …", fr: "Chargement…", tr: "Yükleniyor…", tw: "載入中…", ko: "불러오는 중…", uk: "Завантаження…", pl: "Ładowanie…").into())]);
            };
            ext::measure_app_sizes(list, ping);
            let order = APP_ORDER.lock().map_or(AppOrder::Name, |o| *o);
            Some(APP.with_borrow(|a| apps_rows(list, &a.app_query, order)))
        }
        WU_PAGE => Some(groups::update_rows()),
        DEFAULT_APPS_PAGE => Some(default_apps::rows()),
        TOPBAR_PAGE => Some(topbar_opts::rows()),
        MENU_PAGE => Some(menu_rows()),
        SECURITY_PAGE => Some(security::rows()),
        SHORTCUTS_PAGE => Some(hotkeys::rows()),
        WINRUST_UPDATE_PAGE => Some(winrust_update_rows()),
        ABOUT_PAGE => Some(pages::about_rows()),
        STORAGE_PAGE => Some(storage_rows()),
        _ => groups::rows(page),
    };
    rows.map(|r| groups::framed(page, r))
}
