//! The rows of the desktop's own menu, in the order Windows 11 has them; what only we have comes after them.
use crate::*;
use super::{desktop_label_size, desktop_menu_theme, desktop_scale, icons_hidden};

/// `lead`: how many rows ("New", "Paste", "Undo") the menu has already. They go behind "Refresh".
#[allow(unsafe_op_in_unsafe_fn)]
pub(super) unsafe fn append(m: HMENU, lead: i32, layouts_menu: &mut layouts::Menu, apps: &mut super::app_menu::Menu, disk: bool) {
    let (view, opts) = (CreatePopupMenu(), CreatePopupMenu());
    // Explorer's three names, plus the step between that only we have
    for (id, size, name) in [(43usize, 125, Some(viewmode::large_label())), (42, 100, Some(viewmode::medium_label())), (41, 85, None), (40, 75, Some(viewmode::small_label()))] {
        menu::item(view, id, "\u{E8A9}", &name.map_or_else(|| format!("{size}%"), str::to_string), desktop_scale() == size);
    }
    menu::sep(view);
    menu::item(view, 69, "\u{E8CB}", t!("Динамическая автосортировка", "Dynamic auto-sort", de: "Dynamische automatische Sortierung", es: "Orden automático dinámico", zh: "动态自动排序", tw: "動態自動排序", pl: "Dynamiczne sortowanie automatyczne"), desk::autosort::enabled());
    menu::item(view, 11, "\u{E80A}", t!("Выровнять значки", "Arrange icons", ar: "ترتيب الرموز", ja: "アイコンの整列", pt: "Alinhar ícones", zh: "排列图标", es: "Organizar íconos", de: "Symbole anordnen", fr: "Organiser les icônes", tr: "Simgeleri düzenle", tw: "排列圖示", uk: "Упорядкувати значки", pl: "Rozmieść ikony"), false);
    menu::sep(view);
    menu::item(view, 7, "\u{E7B3}", t!("Показать значки рабочего стола", "Show desktop icons", ar: "إظهار رموز سطح المكتب", ja: "デスクトップ アイコンを表示", pt: "Mostrar ícones da área de trabalho", zh: "显示桌面图标", es: "Mostrar íconos del escritorio", de: "Desktopsymbole anzeigen", fr: "Afficher les icônes du bureau", tr: "Masaüstü simgelerini göster", tw: "顯示桌面圖示", uk: "Показувати значки робочого стола", pl: "Pokaż ikony pulpitu"), !icons_hidden());
    menu::submenu(m, "\u{E890}", t!("Просмотр", "View", ar: "عرض", ja: "表示", pt: "Exibir", zh: "查看", es: "Ver", de: "Ansicht", fr: "Affichage", tr: "Görünüm", tw: "檢視", uk: "Перегляд", pl: "Widok"), view);
    let sort = CreatePopupMenu();
    menu::item(sort, 8, "\u{E8D2}", t!("Упорядочить значки по имени", "Sort icons by name", ar: "فرز الرموز حسب الاسم", ja: "名前順にアイコンを並べ替え", pt: "Classificar ícones por nome", zh: "按名称排列图标", es: "Ordenar íconos por nombre", de: "Symbole nach Name sortieren", fr: "Trier les icônes par nom", tr: "Simgeleri ada göre sırala", tw: "依名稱排列圖示", uk: "Упорядкувати значки за назвою", pl: "Sortuj ikony według nazwy"), false);
    menu::item(sort, 9, "\u{E787}", t!("Упорядочить значки по дате", "Sort icons by date", ar: "فرز الرموز حسب التاريخ", ja: "日付順にアイコンを並べ替え", pt: "Classificar ícones por data", zh: "按日期排列图标", es: "Ordenar íconos por fecha", de: "Symbole nach Datum sortieren", fr: "Trier les icônes par date", tr: "Simgeleri tarihe göre sırala", tw: "依日期排列圖示", uk: "Упорядкувати значки за датою", pl: "Sortuj ikony według daty"), false);
    menu::item(sort, 12, "\u{E7C3}", t!("Упорядочить значки по типу", "Sort icons by type", ar: "فرز الرموز حسب النوع", ja: "種類順にアイコンを並べ替え", pt: "Classificar ícones por tipo", zh: "按类型排列图标", cs: "Seřadit ikony podle typu", es: "Ordenar íconos por tipo", de: "Symbole nach Typ sortieren", fr: "Trier les icônes par type", tr: "Simgeleri türe göre sırala", tw: "依類型排列圖示", ko: "종류별로 아이콘 정렬", uk: "Упорядкувати значки за типом", pl: "Sortuj ikony według typu"), false);
    menu::item(sort, 10, "\u{E9D9}", t!("Упорядочить значки по размеру", "Sort icons by size", ar: "فرز الرموز حسب الحجم", ja: "サイズ順にアイコンを並べ替え", pt: "Classificar ícones por tamanho", zh: "按大小排列图标", es: "Ordenar íconos por tamaño", de: "Symbole nach Größe sortieren", fr: "Trier les icônes par taille", tr: "Simgeleri boyuta göre sırala", tw: "依大小排列圖示", uk: "Упорядкувати значки за розміром", pl: "Sortuj ikony według rozmiaru"), false);
    menu::submenu(m, "\u{E8CB}", t!("Сортировка", "Sort by", ar: "فرز حسب", ja: "並べ替え", pt: "Classificar por", zh: "排序方式", es: "Ordenar por", de: "Sortieren nach", fr: "Trier par", tr: "Sırala", tw: "排序方式", uk: "Сортування", pl: "Sortuj według"), sort);
    menu::item(m, 4, "\u{E72C}", t!("Обновить", "Refresh", ar: "التحديث", ja: "最新の情報に更新", pt: "Atualizar", zh: "刷新", es: "Actualizar", de: "Aktualisieren", fr: "Actualiser", tr: "Yenile", tw: "重新整理", uk: "Оновити", pl: "Odśwież"), false);
    menu::sep(m);
    menu::to_end(m, lead);
    menu::sep(m);
    menu::item(m, 35, "\u{E7F4}", t!("Параметры экрана", "Display settings", ar: "إعدادات العرض", ja: "ディスプレイ設定", pt: "Configurações de exibição", zh: "显示设置", es: "Configuración de pantalla", de: "Anzeigeeinstellungen", fr: "Paramètres d’affichage", tr: "Ekran ayarları", tw: "顯示設定", uk: "Параметри екрана", pl: "Ustawienia ekranu"), false);
    menu::item(m, 36, "\u{E771}", t!("Персонализация", "Personalize", ar: "إضفاء طابع شخصي", ja: "個人用設定", pt: "Personalizar", zh: "个性化", es: "Personalizar", de: "Anpassen", fr: "Personnaliser", tr: "Kişiselleştir", tw: "個人化", uk: "Персоналізація", pl: "Personalizuj"), false);
    menu::sep(m);
    terminal(m);
    menu::item(m, 56, "\u{E710}", t!("Новый фенс", "New fence", ja: "フェンスを新規作成", pt: "Nova cerca", zh: "新建收纳格", es: "Nueva valla", de: "Neuer Fence", fr: "Nouvelle fence", tr: "Yeni çit", tw: "新建收納格", ko: "새 펜스", uk: "Новий фенс", pl: "Nowa zagroda"), false);
    layouts_menu.append(m, layouts::Store::local());
    apps.append(m);
    if disk { menu::item(m, 6, "\u{EDA2}", t!("Занятое место (Fluent Disk)", "Disk usage (Fluent Disk)", ar: "استخدام القرص (Fluent Disk)", ja: "ディスク使用量 (Fluent Disk)", pt: "Uso do disco (Fluent Disk)", zh: "磁盘占用（Fluent Disk）", es: "Uso del disco (Fluent Disk)", de: "Speicherbelegung (Fluent Disk)", fr: "Utilisation du disque (Fluent Disk)", tr: "Disk kullanımı (Fluent Disk)", tw: "磁碟使用量（Fluent Disk）", uk: "Зайняте місце (Fluent Disk)", pl: "Użycie dysku (Fluent Disk)"), false); }
    // the switches nobody needs every day
    let labels = CreatePopupMenu();
    for (id, size, name) in [
        (62usize, 125, t!("Крупный", "Large", ar: "كبير", ja: "大", pt: "Grande", zh: "大", cs: "Velká", es: "Grande", de: "Groß", fr: "Grande", tr: "Büyük", tw: "大", ko: "크게", uk: "Великий", pl: "Duży")),
        (61, 100, t!("Обычный", "Normal", ar: "عادي", ja: "標準", pt: "Normal", zh: "正常", cs: "Normální", es: "Normal", de: "Normal", fr: "Normale", tr: "Normal", tw: "標準", ko: "보통", uk: "Звичайний", pl: "Normalny")),
        (60, 85, t!("Мелкий", "Small", ar: "صغير", ja: "小", pt: "Pequeno", zh: "小", cs: "Malá", es: "Pequeño", de: "Klein", fr: "Petite", tr: "Küçük", tw: "小", ko: "작게", uk: "Дрібний", pl: "Mały")),
    ] {
        menu::item(labels, id, "\u{E8D2}", name, desktop_label_size() == size);
    }
    menu::submenu(opts, "\u{E8D2}", t!("Размер подписей значков", "Icon label size", ar: "حجم تسمية الرمز", ja: "アイコン名の文字サイズ", pt: "Tamanho do texto dos ícones", zh: "图标文字大小", cs: "Velikost popisků ikon", es: "Tamaño del texto de los iconos", de: "Größe der Symbolbeschriftung", fr: "Taille du texte des icônes", tr: "Simge yazısı boyutu", tw: "圖示文字大小", ko: "아이콘 글자 크기", uk: "Розмір підписів значків", pl: "Rozmiar podpisów ikon"), labels);
    menu::item(opts, 67, "\u{E8D2}", super::shadow::label(), super::shadow::desktop_label_shadows());
    menu::item(opts, 45, "\u{E74D}", t!("Показать корзину", "Show Recycle Bin", ar: "إظهار سلة المحذوفات", ja: "ごみ箱を表示", pt: "Mostrar Lixeira", zh: "显示回收站", es: "Mostrar Papelera de reciclaje", de: "Papierkorb anzeigen", fr: "Afficher la Corbeille", tr: "Geri Dönüşüm Kutusu'nu göster", tw: "顯示資源回收筒", ko: "휴지통 표시", uk: "Показати Кошик", pl: "Pokaż Kosz"), bin_shown());
    menu::item(opts, 68, "\u{E7F4}", t!("Показать системные значки", "Show system icons", ja: "システム アイコンを表示", pt: "Mostrar ícones do sistema", zh: "显示系统图标", es: "Mostrar iconos del sistema", de: "Systemsymbole anzeigen", fr: "Afficher les icônes système", tr: "Sistem simgelerini göster", tw: "顯示系統圖示", ko: "시스템 아이콘 표시", uk: "Показати системні значки", pl: "Pokaż ikony systemowe"), system_icons_shown());
    menu::item(opts, 63, "\u{E74D}", ask_delete::label(), ask_delete::on());
    menu::item(opts, viewmode::ICONS_ONLY, "\u{E8A5}", icons_only::label(), icons_only::on());
    if !ui::win11::enabled() {
        menu::item(opts, 44, "\u{E790}", t!("Стиль Fluent для меню значков", "Use Fluent theme for icon menus", ar: "استخدام سمة Fluent لقوائم الرموز",
            ja: "アイコンのメニューに Fluent テーマを使う", pt: "Usar o tema Fluent nos menus dos ícones",
            zh: "图标右键菜单使用 Fluent 主题", es: "Usar el tema de Fluent para los menús de iconos",
            de: "Fluent-Design für Symbolmenüs verwenden", fr: "Utiliser le thème Fluent pour les menus d’icônes",
            tr: "Simge menüleri için Fluent temasını kullan", tw: "圖示選單使用 Fluent 佈景主題",
            ko: "아이콘 메뉴에 Fluent 테마 사용", uk: "Стиль Fluent для меню значків", pl: "Używaj motywu Fluent w menu ikon"), desktop_menu_theme().exists());
    }
    let program = folder_program();
    menu::item(opts, 64, "\u{E8B7}", &folder_program_label(program.as_deref()), program.is_some());
    menu::item(opts, 57, "\u{E712}", full_menu_label(), full_menu_marker().exists());
    menu::sep(m);
    menu::submenu(m, "\u{E713}", options_label(), opts);
    menu::item(m, 5, "\u{E946}", t!("Свойства", "Properties", ar: "خصائص", ja: "プロパティ", pt: "Propriedades", zh: "属性", es: "Propiedades", de: "Eigenschaften", fr: "Propriétés", tr: "Özellikler", tw: "內容", uk: "Властивості", pl: "Właściwości"), false);
    menu::sep(m);
    menu::item(m, MENU_MORE as usize, "\u{E712}", more_label(), false);
}

/// The ways to open a terminal in the folder shown, behind one row.
#[allow(unsafe_op_in_unsafe_fn)]
pub(super) unsafe fn terminal(m: HMENU) {
    if console_dir(&cur_dir()) {
        let term = CreatePopupMenu();
        menu::item(term, 17, "\u{E756}", t!("Открыть командную строку здесь", "Open cmd here", ar: "فتح cmd هنا", ja: "ここでコマンド プロンプトを開く", pt: "Abrir cmd aqui", zh: "在此处打开命令提示符", es: "Abrir cmd aquí", de: "Eingabeaufforderung hier öffnen", fr: "Ouvrir l’invite de commandes ici", tr: "cmd'yi burada aç", tw: "在此處開啟命令提示字元", uk: "Відкрити командний рядок тут", pl: "Otwórz tutaj cmd"), false);
        menu::item(term, 33, "\u{E7EF}", cmd_admin_label(), false);
        menu::item(term, 34, "\u{E7EF}", ps_admin_label(), false);
        if wt().is_some() { menu::item(term, 18, "\u{E756}", term_label(), false); }
        if code().is_some() { menu::item(term, 19, "\u{E943}", code_label(), false); }
        menu::submenu(m, "\u{E756}", t!("Терминал", "Terminal", ar: "الوحدة الطرفية", ja: "ターミナル", pt: "Terminal", zh: "在终端中打开", es: "Terminal", de: "Terminal", fr: "Terminal", tr: "Terminal", tw: "在終端機中開啟", uk: "Термінал", pl: "Terminal"), term);
    }
}
