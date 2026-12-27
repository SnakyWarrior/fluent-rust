//! The first page of the taskbar's settings: one row for each of its pages, as Windows lists them.

use super::*;
use std::cell::{Cell, RefCell};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TopbarView {
    Home,
    Taskbar,
    Island,
    Position,
    Buttons,
    Windows,
    Shots,
    Clock,
    More,
    Enhancements,
    BarMenu,
}

const VIEWS: [TopbarView; 9] = [
    TopbarView::Taskbar,
    TopbarView::Island,
    TopbarView::Position,
    TopbarView::Buttons,
    TopbarView::Windows,
    TopbarView::Shots,
    TopbarView::Clock,
    TopbarView::More,
    TopbarView::Enhancements,
];

thread_local! {
    static VIEW: Cell<TopbarView> = const { Cell::new(TopbarView::Home) };
    static INDEX: RefCell<Vec<(String, Vec<Row>)>> = const { RefCell::new(Vec::new()) };
}

const PITCH: i32 = ROW_H + 4; // a row and the space under it

pub(crate) fn current_view() -> TopbarView { VIEW.get() }
pub(crate) fn is_home() -> bool { VIEW.get() == TopbarView::Home }
pub(crate) fn open_bar_menu() { VIEW.set(TopbarView::BarMenu); }
pub(crate) fn go_cards() { VIEW.set(TopbarView::Home); }
/// One level up: the bar menu's editor is opened from "Theme & editors".
pub(crate) fn close_view() { VIEW.set(if VIEW.get() == TopbarView::BarMenu { TopbarView::More } else { TopbarView::Home }); }

fn island_state() -> &'static str {
    if read_opt("topbar-island.txt") != 0 {
        if read_opt("topbar-island-notch.txt") != 0 {
            t!("Вырез", "Notch", ar: "النتوء", zh: "刘海", tw: "瀏海", es: "Muesca", ja: "ノッチ", pt: "Entalhe", uk: "Виріз", fr: "Encoche", de: "Notch", tr: "Çentik", pl: "Wcięcie")
        } else {
            t!("Остров", "Floating", ar: "عائم", zh: "悬浮", tw: "懸浮", es: "Flotante", ja: "フロート", pt: "Flutuante", uk: "Острів", fr: "Flottante", de: "Schwebend", tr: "Yüzen", pl: "Pływający")
        }
    } else {
        t!("Выкл.", "Off", ar: "إيقاف", zh: "已关闭", tw: "已關閉", es: "Desactivada", ja: "オフ", pt: "Desativada", uk: "Вимк.", fr: "Désactivé", de: "Aus", tr: "Kapalı", pl: "Wył.")
    }
}

fn card_meta(v: TopbarView) -> (&'static str, String, String) {
    match v {
        TopbarView::Taskbar => ("\u{E90E}",
            t!("Панель задач", "Taskbar", ar: "شريط المهام", ja: "タスクバー", pt: "Barra de tarefas", zh: "任务栏", es: "Barra de tareas", tw: "工作列", uk: "Панель завдань", fr: "Barre des tâches", de: "Taskleiste", tr: "Görev çubuğu", pl: "Pasek zadań").into(),
            t!("Положение, скрытие, размер, прозрачность, макет и Пуск.", "Position, auto-hide, size, opacity, layout and Start button.", ar: "الموضع، والإخفاء التلقائي، والحجم، والعتامة، والتخطيط، وزر ابدأ.", zh: "位置、自动隐藏、大小、不透明度、布局与开始按钮。", tw: "位置、自動隱藏、大小、不透明度、配置與開始按鈕。", es: "Posición, ocultar, tamaño, opacidad, diseño e Inicio.", ja: "位置・自動非表示・サイズ・不透明度・配置・スタート。", pt: "Posição, ocultar, tamanho, opacidade, layout e Iniciar.", uk: "Положення, приховування, розмір, прозорість, макет і Пуск.", fr: "Position, masquage automatique, taille, opacité, disposition et bouton Démarrer.", de: "Position, automatisches Ausblenden, Größe, Deckkraft, Anordnung und Start-Schaltfläche.", tr: "Konum, otomatik gizleme, boyut, opaklık, düzen ve Başlat düğmesi.", pl: "Położenie, autoukrywanie, rozmiar, krycie, układ i przycisk Start.").into()),
        TopbarView::Island => ("\u{EC11}",
            t!("Динамический остров", "Dynamic Island", ar: "Dynamic Island", ja: "ダイナミック アイランド", pt: "Ilha dinâmica", zh: "灵动岛", es: "Isla dinámica", tw: "動態島", uk: "Динамічний острів", fr: "Dynamic Island", de: "Dynamic Island", tr: "Dynamic Island", pl: "Dynamiczna wyspa").into(),
            t!("Форма, вид в покое, уведомления, показатели и анимация.", "Shape, resting look, alerts, stats and animation.", ar: "الشكل، والمظهر عند السكون، والتنبيهات، والإحصاءات، والرسوم المتحركة.", zh: "形状、空闲外观、提醒、状态统计与动画。", tw: "形狀、閒置外觀、提醒、系統狀態與動畫。", es: "Forma, reposo, avisos, estadísticas y animación.", ja: "形状・待機時・通知・統計・アニメーション。", pt: "Forma, repouso, alertas, estatísticas e animação.", uk: "Форма, вигляд у спокої, сповіщення, показники й анімація.", fr: "Forme, aspect au repos, alertes, statistiques et animation.", de: "Form, Ruhezustand, Hinweise, Statistiken und Animation.", tr: "Şekil, boştaki görünüm, uyarılar, istatistikler ve animasyon.", pl: "Kształt, wygląd w spoczynku, alerty, statystyki i animacja.").into()),
        TopbarView::Position => ("\u{E740}",
            t!("Положение и размер", "Position & size", ar: "الموضع والحجم", ja: "位置とサイズ", pt: "Posição e tamanho", zh: "位置与大小", es: "Posición y tamaño", tw: "位置與大小", uk: "Положення та розмір", fr: "Position et taille", de: "Position und Größe", tr: "Konum ve boyut", pl: "Położenie i rozmiar").into(),
            t!("Значки, отступы, индикатор, шрифт и плавающий док.", "Icon sizes, spacing, running mark, text and floating dock.", ar: "أحجام الأيقونات، والتباعد، وعلامة التشغيل، والنص، والإرساء العائم.", zh: "图标大小、间距、运行标记、文字与悬浮停靠栏。", tw: "圖示大小、間距、執行標記、文字與浮動 Dock。", es: "Iconos, espaciado, marca activa, texto y dock flotante.", ja: "アイコン・間隔・実行マーク・文字・フローティングドック。", pt: "Ícones, espaçamento, marca, texto e dock flutuante.", uk: "Значки, відступи, індикатор, шрифт і плавучий док.", fr: "Taille des icônes, espacement, repère des applications ouvertes, texte et dock flottant.", de: "Symbolgrößen, Abstände, Markierung geöffneter Apps, Text und schwebendes Dock.", tr: "Simge boyutları, aralık, açık uygulama işareti, metin ve yüzen dock.", pl: "Rozmiary ikon, odstępy, znacznik działania, tekst i pływający dok.").into()),
        TopbarView::Buttons => ("\u{E8A9}",
            t!("Кнопки и виджеты", "Buttons & widgets", ar: "الأزرار وعناصر واجهة المستخدم", ja: "ボタンとウィジェット", pt: "Botões e widgets", zh: "按钮与小组件", es: "Botones y widgets", tw: "按鈕與小工具", uk: "Кнопки та віджети", fr: "Boutons et widgets", de: "Schaltflächen und Widgets", tr: "Düğmeler ve pencere öğeleri", pl: "Przyciski i widżety").into(),
            t!("Поиск, макет Пуска, питание, трей и CPU/RAM.", "Search, Start layout, power buttons, tray and CPU/RAM.", ar: "البحث، وتخطيط ابدأ، وأزرار الطاقة، وعلبة النظام، وCPU/RAM.", zh: "搜索、开始菜单布局、电源、托盘与 CPU/RAM。", tw: "搜尋、開始功能表配置、電源、系統匣與 CPU/RAM。", es: "Buscar, diseño de Inicio, energía, bandeja y CPU/RAM.", ja: "検索・スタート配置・電源・トレイ・CPU/RAM。", pt: "Busca, layout do Iniciar, energia, bandeja e CPU/RAM.", uk: "Пошук, макет Пуску, живлення, трей і CPU/RAM.", fr: "Recherche, disposition de Démarrer, boutons d’alimentation, zone de notification et CPU/RAM.", de: "Suche, Startlayout, Ein/Aus-Schaltflächen, Infobereich und CPU/RAM.", tr: "Arama, Başlat düzeni, güç düğmeleri, sistem tepsisi ve CPU/RAM.", pl: "Wyszukiwanie, układ Start, przyciski zasilania, zasobnik i CPU/RAM.").into()),
        TopbarView::Windows => ("\u{E7F4}",
            t!("Окна и уведомления", "Windows & alerts", ar: "النوافذ والتنبيهات", ja: "ウィンドウと通知", pt: "Janelas e alertas", zh: "窗口与通知", es: "Ventanas y avisos", tw: "視窗與通知", uk: "Вікна та сповіщення", fr: "Fenêtres et alertes", de: "Fenster und Hinweise", tr: "Pencereler ve uyarılar", pl: "Okna i alerty").into(),
            t!("Мониторы, превью, колесо мыши, Alt+Tab и уведомления.", "Monitors, previews, wheel, Alt+Tab and notifications.", ar: "الشاشات، والمعاينات، والعجلة، وAlt+Tab، والإعلامات.", zh: "多显示器、预览、滚轮、Alt+Tab 与通知。", tw: "多顯示器、預覽、滾輪、Alt+Tab 與通知。", es: "Monitores, vistas previas, rueda, Alt+Tab y avisos.", ja: "モニター・プレビュー・ホイール・Alt+Tab・通知。", pt: "Monitores, prévias, roda, Alt+Tab e notificações.", uk: "Монітори, прев’ю, коліщатко, Alt+Tab і сповіщення.", fr: "Écrans, aperçus, molette, Alt+Tab et notifications.", de: "Monitore, Vorschauen, Mausrad, Alt+Tab und Benachrichtigungen.", tr: "Ekranlar, önizlemeler, tekerlek, Alt+Tab ve bildirimler.", pl: "Monitory, podglądy, kółko, Alt+Tab i powiadomienia.").into()),
        TopbarView::Shots => ("\u{E722}",
            t!("Снимки экрана", "Screenshots", ar: "لقطات الشاشة", ja: "スクリーンショット", pt: "Capturas de tela", zh: "截图与录屏", es: "Capturas", tw: "螢幕擷取", uk: "Знімки екрана", fr: "Captures d’écran", de: "Bildschirmfotos", tr: "Ekran görüntüleri", pl: "Zrzuty ekranu").into(),
            t!("PrtSc, лупа, формат, запись звука и загрузка.", "PrtSc hotkey, magnifier, format, sound recording and upload.", ar: "مفتاح اختصار PrtSc، والمكبّر، والتنسيق، وتسجيل الصوت، والتحميل.", zh: "PrtSc 快捷键、放大镜、格式、录音与上传。", tw: "PrtSc 快速鍵、放大鏡、格式、錄音與上傳。", es: "PrtSc, lupa, formato, grabación de audio y subida.", ja: "PrtSc・拡大鏡・形式・録音・アップロード。", pt: "PrtSc, lupa, formato, gravação de áudio e envio.", uk: "PrtSc, лупа, формат, запис звуку й завантаження.", fr: "Touche Impr. écran, loupe, format, enregistrement du son et envoi.", de: "Druck-Taste, Lupe, Format, Tonaufnahme und Hochladen.", tr: "PrtSc tuşu, büyüteç, biçim, ses kaydı ve karşıya yükleme.", pl: "Klawisz PrtSc, lupa, format, nagrywanie dźwięku i przesyłanie.").into()),
        TopbarView::Clock => ("\u{E823}",
            t!("Часы", "Clock", ar: "الساعة", ja: "時計", pt: "Relógio", zh: "时钟", es: "Reloj", tw: "時鐘", uk: "Годинник", fr: "Horloge", de: "Uhr", tr: "Saat", pl: "Zegar").into(),
            t!("Время 12/24 ч, дата, секунды, день и номер недели.", "12/24 h time, date format, seconds, weekday and week.", ar: "وقت 12/24 ساعة، وتنسيق التاريخ، والثواني، ويوم الأسبوع، والأسبوع.", zh: "12/24 小时制、日期格式、秒数、星期与周数。", tw: "12/24 小時制、日期格式、秒數、星期與週數。", es: "Hora 12/24 h, fecha, segundos, día y semana.", ja: "12/24時間・日付・秒・曜日・週番号。", pt: "Hora 12/24 h, data, segundos, dia e semana.", uk: "Час 12/24 год, дата, секунди, день і номер тижня.", fr: "Heure sur 12 ou 24 h, format de date, secondes, jour et semaine.", de: "12/24-Stunden-Zeit, Datumsformat, Sekunden, Wochentag und Woche.", tr: "12/24 saat, tarih biçimi, saniye, gün ve hafta.", pl: "Czas 12/24 h, format daty, sekundy, dzień i numer tygodnia.").into()),
        TopbarView::Enhancements => ("\u{E9E9}",
            enhancements::title().into(),
            t!("F1, миниатюры, папки, расширения и вставка файлов.", "F1, previews, folders, extensions and pasting files.", es: "F1, vistas previas, carpetas, extensiones y pegado de archivos.", ar: "F1، والمعاينات، والمجلدات، والملحقات، ولصق الملفات.", tw: "F1、縮圖、資料夾、副檔名和貼上檔案。", fr: "F1, aperçus, dossiers, extensions et collage de fichiers.", de: "F1, Vorschauen, Ordner, Erweiterungen und Einfügen von Dateien.", tr: "F1, önizlemeler, klasörler, uzantılar ve dosya yapıştırma.", pl: "F1, podglądy, foldery, rozszerzenia i wklejanie plików.").into()),
        _ => ("\u{E771}",
            t!("Тема и редакторы", "Theme & editors", ar: "السمة والمحررات", ja: "テーマと編集", pt: "Tema e editores", zh: "主题与编辑器", es: "Tema y editores", tw: "佈景主題與編輯器", uk: "Тема й редактори", fr: "Thème et éditeurs", de: "Design und Editoren", tr: "Tema ve düzenleyiciler", pl: "Motyw i edytory").into(),
            t!("Цвета, затемнение, виды, меню, клавиши и сброс.", "Colors, dimming, looks, bar menu, hotkeys and reset.", ar: "الألوان، والتعتيم، والمظاهر، وقائمة الشريط، ومفاتيح الاختصار، وإعادة التعيين.", zh: "颜色、变暗、外观、菜单、快捷键与重置。", tw: "色彩、變暗、外觀、選單、快速鍵與重設。", es: "Colores, atenuación, aspectos, menú, atajos y reinicio.", ja: "色・減光・外観・メニュー・キー・リセット。", pt: "Cores, escurecimento, visuais, menu, atalhos e reset.", uk: "Кольори, затемнення, вигляди, меню, клавіші й скидання.", fr: "Couleurs, assombrissement, apparences, menu de la barre, raccourcis et réinitialisation.", de: "Farben, Abdunkeln, Designs, Leistenmenü, Tastenkürzel und Zurücksetzen.", tr: "Renkler, karartma, görünümler, çubuk menüsü, kısayollar ve sıfırlama.", pl: "Kolory, przyciemnianie, style, menu paska, skróty i resetowanie.").into()),
    }
}

pub(crate) fn page_title() -> String {
    match VIEW.get() {
        TopbarView::Home => String::new(),
        TopbarView::BarMenu => t!("Меню панели", "Bar menu", ar: "قائمة الشريط", zh: "任务栏菜单", tw: "工作列選單", es: "Menú de la barra", ja: "バーメニュー", pt: "Menu da barra", uk: "Меню панелі", fr: "Menu de la barre", de: "Leistenmenü", tr: "Çubuk menüsü", pl: "Menu paska").into(),
        v => card_meta(v).1,
    }
}

/// Reads the rows of every card for the search. Which rows a card has depends on the options, so each new search reads them again.
pub(crate) fn refresh_index() {
    INDEX.set(VIEWS.iter().map(|&v| (card_meta(v).1, sections::rows_for(v))).collect());
}

/// The title and the rows of every card, as the search saw them last.
pub(crate) fn with_index<R>(f: impl FnOnce(&[(String, Vec<Row>)]) -> R) -> R {
    if INDEX.with_borrow(Vec::is_empty) { refresh_index(); }
    INDEX.with_borrow(|v| f(v))
}

pub(crate) fn open_view(title: &str) {
    if let Some(&v) = VIEWS.iter().find(|&&v| card_meta(v).1 == title) {
        VIEW.set(v);
    }
}

pub(crate) fn card_count() -> usize { VIEWS.len() }

pub(crate) fn card_rect(idx: usize, cw: i32, dpi: i32, scroll: i32) -> RECT {
    let p = |v: i32| v * dpi / 96;
    let (left, right) = col(cw, dpi);
    let top = p(ROWS_TOP + idx as i32 * PITCH) - scroll;
    RECT { left, top, right, bottom: top + p(ROW_H) }
}

pub(crate) fn home_max_scroll(_cw: i32, ch: i32, dpi: i32) -> i32 { (ROWS_TOP + VIEWS.len() as i32 * PITCH + 28 - ch * 96 / dpi.max(1)).max(0) }

pub(crate) fn card_at(cw: i32, dpi: i32, scroll: i32, x: i32, y: i32) -> Option<usize> {
    if y < HEAD * dpi / 96 {
        return None;
    }
    (0..VIEWS.len()).find(|&i| {
        let r = card_rect(i, cw, dpi, scroll * dpi / 96);
        x >= r.left && x < r.right && y >= r.top && y < r.bottom
    })
}

pub(crate) fn click_card(idx: usize) -> bool {
    let Some(&v) = VIEWS.get(idx) else { return false };
    VIEW.set(v);
    true
}

pub(crate) unsafe fn paint_home(mem: HDC, a: &App, t: &Theme, cw: i32, ch: i32, scroll: i32, ink: &mut Ink) {
    let p = |v: i32| v * a.dpi / 96;
    for (i, &v) in VIEWS.iter().enumerate() {
        let r = card_rect(i, cw, a.dpi, scroll);
        if r.bottom < p(HEAD) || r.top > ch { continue; }
        let (glyph, title, about) = card_meta(v);
        let d = if t.square { 0 } else { p(28) };
        let state = if v == TopbarView::Island { island_state() } else { "" };
        unsafe {
            glass::with_canvas(mem, |g| {
                glass::card(g, r, t, d);
                if a.hover == Some(i) { glass::chosen(g, r, t, d); }
            });
            ink.icon(20.0, glyph, RECT { left: r.left + p(16), right: r.left + p(40), ..r }, t.fg, DT_CENTER);
            ink.icon(12.0, "\u{E76C}", RECT { left: r.right - p(32), right: r.right - p(12), ..r }, t.dim, DT_CENTER);
            ink.body(14.0, state, RECT { left: r.right - p(200), right: r.right - p(40), ..r }, t.dim, DT_RIGHT);
            row_label(ink, &title, Some(&about), r, RECT { left: r.left + p(56), right: r.right - p(if state.is_empty() { 40 } else { 140 }), ..r }, t.fg, t.dim, &p);
        }
    }
}
