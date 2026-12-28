//! The first page of the taskbar's settings, in the order of Windows' own: items, system tray icons, other tray icons,
//! behaviors, then what only ours has on pages of their own.

use super::{cards::TopbarView as V, read_opt, sections::{ch, sw, sw_h}, tray_apps};
use crate::*;
use folds::plain;
use winrust_common::style as st;

fn head(s: &str) -> Row { Row::Header(s.into()) }

/// Whether the bar follows Windows 11's own look.
pub(super) fn fluent() -> bool { st::bar_style().is_win11() }

fn items() -> Vec<Row> {
    let mut v = vec![if fluent() { ch::<32>(t!("Поиск", "Search", ar: "البحث", ja: "検索", pt: "Pesquisa", zh: "搜索", es: "Buscar", tw: "搜尋", uk: "Пошук", fr: "Rechercher", de: "Suchen", tr: "Ara", pl: "Szukaj")) } else { sw::<14>(t!("Поиск", "Search", ar: "البحث", ja: "検索", pt: "Pesquisa", zh: "搜索", es: "Buscar", tw: "搜尋", uk: "Пошук", fr: "Rechercher", de: "Suchen", tr: "Ara", pl: "Szukaj")) }];
    if !fluent() && read_opt("topbar-no-search.txt") == 0 { v.push(sw::<15>(t!("Широкое поле поиска", "Wide search field", ar: "حقل بحث واسع", ja: "幅の広い検索ボックス", pt: "Campo de pesquisa largo", zh: "宽搜索框", es: "Campo de búsqueda ancho", tw: "寬搜尋方塊", uk: "Широке поле пошуку", fr: "Champ de recherche large", de: "Breites Suchfeld", tr: "Geniş arama alanı", pl: "Szerokie pole wyszukiwania"))); }
    v.extend([
        sw::<16>(t!("Представление задач", "Task View", ar: "عرض المهام", ja: "タスク ビュー", pt: "Visão de Tarefas", zh: "任务视图", es: "Vista de tareas", tw: "工作檢視", uk: "Подання завдань", fr: "Affichage des tâches", de: "Aufgabenansicht", tr: "Görev Görünümü", pl: "Widok zadań")),
        sw::<25>(t!("Корзина", "Recycle Bin", tw: "資源回收筒")),
        sw::<24>(t!("Параметры", "Settings", tw: "設定")),
        sw::<67>(t!("Кнопки питания", "Power buttons", tw: "電源按鈕")),
    ]);
    if super::flag_state(67) == Some(true) { v.extend([Row::PowerOrder, sw::<98>(t!("Гибернация среди кнопок питания", "Hibernate among the power buttons", tw: "在電源按鈕中顯示休眠"))]); }
    v
}

fn system() -> Vec<Row> {
    let quick = if read_opt("topbar-no-network.txt") != 0 && read_opt("topbar-no-sound.txt") != 0 {
        t!("Быстрые настройки остаются по Win + A", "Quick settings stay on Win + A", tw: "快速設定仍可用 Win + A 開啟")
    } else { "" };
    let row = |r: Row| match r { Row::Hint(inner, h) if h.is_empty() => *inner, r => r };
    let mut v = vec![
        sw::<21>(t!("Сенсорная клавиатура", "Touch keyboard", ar: "لوحة مفاتيح اللمس", ja: "タッチ キーボード", pt: "Teclado virtual", zh: "触摸键盘", es: "Teclado táctil", tw: "觸控式鍵盤", uk: "Сенсорна клавіатура", fr: "Clavier tactile", de: "Touchtastatur", tr: "Dokunmatik klavye", pl: "Klawiatura dotykowa")),
        sw::<22>(t!("Язык ввода", "Input language", tw: "輸入語言")),
        row(sw_h::<23>(t!("Сеть", "Network", tw: "網路"), quick)),
        row(sw_h::<58>(t!("Звук", "Volume", tw: "音量"), quick)),
        sw_h::<79>(t!("Заряд подключённых устройств", "Connected device batteries", ar: "بطارية الأجهزة المتصلة", ja: "接続デバイスのバッテリー", pt: "Bateria de dispositivos conectados", zh: "已连接设备电量", es: "Batería de dispositivos conectados", de: "Akku verbundener Geräte", fr: "Batterie des appareils connectés", tr: "Bağlı cihaz pilleri", tw: "已連線裝置電量", ko: "연결된 장치 배터리", uk: "Заряд підключених пристроїв", pl: "Baterie podłączonych urządzeń"), t!("Мыши, наушники, клавиатуры, геймпады Bluetooth", "Bluetooth mice, headphones, keyboards, controllers", ar: "فأرات وسماعات ولوحات مفاتيح ووحدات تحكم Bluetooth", ja: "Bluetooth マウス、ヘッドホン、キーボード、コントローラー", pt: "Mouses, fones, teclados e controles Bluetooth", zh: "蓝牙鼠标、耳机、键盘、手柄等", es: "Ratones, auriculares, teclados y mandos Bluetooth", de: "Bluetooth-Mäuse, Kopfhörer, Tastaturen, Controller", fr: "Souris, casques, claviers et manettes Bluetooth", tr: "Bluetooth fare, kulaklık, klavye ve kumandalar", tw: "藍牙滑鼠、耳機、鍵盤、手把等", ko: "Bluetooth 마우스, 헤드폰, 키보드, 컨트롤러", uk: "Миші, навушники, клавіатури, геймпади Bluetooth", pl: "Myszy, słuchawki, klawiatury i kontrolery Bluetooth")),
        sw::<20>(t!("Число непрочитанных у Discord", "Discord's unread count", ar: "عدد غير المقروء في Discord", ja: "Discord の未読数", pt: "Contagem de não lidas do Discord", zh: "Discord 未读数", es: "Contador de no leídos de Discord", tw: "Discord 未讀數", uk: "Кількість непрочитаних у Discord", fr: "Messages non lus de Discord", de: "Ungelesene Discord-Nachrichten", tr: "Discord'un okunmamış sayısı", pl: "Liczba nieprzeczytanych na Discordzie")),
    ];
    if !fluent() { v.push(sw_h::<88>(t!("Отдельные всплывающие панели звука и сети (Windows 10)", "Separate volume & network flyouts (Windows 10)", ja: "音量とネットワークのフライアウトを分離 (Windows 10)", pt: "Painéis separados de volume e rede (Windows 10)", zh: "分离音量和网络弹出面板（Windows 10 风格）", cs: "Oddělené panely hlasitosti a sítě (Windows 10)", es: "Paneles separados de volumen y red (Windows 10)", de: "Getrennte Lautstärke- und Netzwerk-Flyouts (Windows 10)", fr: "Panneaux séparés pour le volume et le réseau (Windows 10)", tr: "Ayrı ses ve ağ açılır panelleri (Windows 10)", tw: "分離音量與網路快顯面板（Windows 10 風格）", ko: "볼륨 및 네트워크 플라이아웃 분리 (Windows 10)", uk: "Окремі спливні панелі звуку та мережі (Windows 10)", pl: "Osobne panele głośności i sieci (Windows 10)"), t!("Звук открывает компактный ползунок, сеть — Wi-Fi, батарея и Win+A — Быстрые параметры", "Volume opens a compact slider, network opens Wi-Fi, battery & Win+A open Quick settings", ja: "音量はコンパクトなスライダー、ネットワークは Wi-Fi、バッテリーと Win+A はクイック設定を開きます", pt: "Volume abre controle compacto, rede abre Wi-Fi, bateria e Win+A abrem Configurações rápidas", zh: "音量打开精简滑块，网络打开 Wi-Fi，电池与 Win+A 打开快速设置", cs: "Hlasitost otevře kompaktní posuvník, síť Wi-Fi, baterie a Win+A Rychlé nastavení", es: "Volumen abre un control compacto, red abre Wi-Fi, batería y Win+A abren Configuración rápida", de: "Ton öffnet kompakten Regler, Netzwerk öffnet WLAN, Akku & Win+A öffnen Schnelleinstellungen", fr: "Le son ouvre un curseur compact, le réseau ouvre le Wi-Fi, la batterie et Win+A ouvrent les Paramètres rapides", tr: "Ses kompakt kaydırıcıyı, ağ Wi-Fi'yi, pil ve Win+A Hızlı ayarları açar", tw: "音量開啟精簡滑桿，網路開啟 Wi-Fi，電池與 Win+A 開啟快速設定", ko: "볼륨은 간단한 슬라이더, 네트워크는 Wi-Fi, 배터리와 Win+A는 빠른 설정을 엽니다", uk: "Звук відкриває компактний повзунок, мережа — Wi-Fi, батарея та Win+A — Швидкі параметри", pl: "Głośność otwiera mały suwak, sieć otwiera Wi-Fi, a bateria i Win+A – Szybkie ustawienia"))); }
    v
}

fn corner() -> Row {
    knobs::toggle(t!("Свернуть все окна щелчком по дальнему углу панели", "Select the far corner of the taskbar to show the desktop", tw: "選取工作列的遠端角落以顯示桌面"), "", r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "TaskbarSd", 1, 1)
}

fn behaviors() -> Vec<Row> {
    let mut v = vec![
        look::bar_row(t!("Выравнивание панели задач", "Taskbar alignment", tw: "工作列對齊"), 5),
        look::bar_row(t!("Расположение на экране", "Taskbar position on the screen", tw: "工作列在螢幕上的位置"), 0),
        look::bar_row(t!("Автоматически скрывать панель задач", "Automatically hide the taskbar", tw: "自動隱藏工作列"), 1),
    ];
    if st::autohide() { v.extend([ch::<5>(t!("Скрывать через", "Hide after", tw: "隱藏前等待")), ch::<29>(t!("Анимация выдвижения", "Slide animation", ja: "スライドアニメーション", pt: "Animação de deslize", zh: "滑动动画", cs: "Animace vysunutí", es: "Animación de deslizamiento", de: "Gleit-Animation", fr: "Animation de glissement", tr: "Kayma animasyonu", tw: "滑動動畫", ko: "슬라이드 애니메이션", uk: "Анімація висунення", pl: "Animacja wysuwania"))]); }
    v.extend([
        ch::<10>(t!("Мигание приложений, требующих внимания", "Show flashing on taskbar apps", tw: "在工作列應用程式上顯示閃爍")),
        sw::<68>(t!("Показывать панель задач на всех дисплеях", "Show my taskbar on all displays", tw: "在所有顯示器上顯示我的工作列")),
    ]);
    if super::flag_state(68) == Some(true) { v.push(ch::<34>(t!("На нескольких дисплеях показывать приложения на", "When using multiple displays, show my taskbar apps on", tw: "使用多部顯示器時，在下列位置顯示我的工作列應用程式"))); }
    v.extend([
        ch::<33>(t!("Объединять кнопки панели задач и скрывать метки", "Combine taskbar buttons and hide labels", tw: "合併工作列按鈕並隱藏標籤")),
        look::bar_row(t!("Размер панели задач", "Taskbar size", tw: "工作列大小"), 2),
        corner(),
    ]);
    if !fluent() { v.push(sw::<39>(t!("«Завершить процесс» в меню значка", "End process in the app menu", ja: "アプリのメニューに「プロセスを終了」", pt: "Finalizar processo no menu do app", zh: "应用菜单中显示“结束进程”", es: "Finalizar proceso en el menú de la app", tw: "應用程式功能表顯示「結束處理程序」", uk: "«Завершити процес» у меню значка", ar: "إنهاء العملية في قائمة التطبيق", fr: "Terminer le processus dans le menu de l’application", de: "Prozess beenden im App-Menü", tr: "Uygulama menüsünde işlemi sonlandır", pl: "Zakończ proces w menu aplikacji"))); }
    v
}

pub(super) fn rows() -> Vec<Row> {
    let mut v = plain("bar-items", true, t!("Элементы панели задач", "Taskbar items", tw: "工作列項目"), t!("Показ и скрытие кнопок на панели задач", "Show or hide buttons that appear on the taskbar", tw: "顯示或隱藏工作列上的按鈕"), "\u{E8A9}", items());
    v.extend(plain("bar-system", false, t!("Значки области уведомлений", "System tray icons", tw: "系統匣圖示"), t!("Выбор значков в области уведомлений", "Choose which icons may appear in the system tray", tw: "選擇可在系統匣中顯示的圖示"), "\u{E767}", system()));
    v.extend(plain("bar-other", false, t!("Другие значки области уведомлений", "Other system tray icons", tw: "其他系統匣圖示"), t!("Показ и скрытие значков программ", "Show or hide additional system tray icons", tw: "顯示或隱藏其他系統匣圖示"), "\u{E70E}", tray_apps::rows(sw_h::<62>(t!("Показывать все значки", "Show every icon", tw: "顯示所有圖示"), t!("Ни один не прячется под стрелкой", "None hides behind the arrow", tw: "不會有圖示隱藏在箭頭後方")))));
    v.extend(plain("bar-behave", false, t!("Поведение панели задач", "Taskbar behaviors", tw: "工作列行為"), t!("Выравнивание, скрытие, мигание и несколько дисплеев", "Taskbar alignment, automatically hide, flashing, and multiple displays", tw: "工作列對齊、自動隱藏、閃爍與多部顯示器"), "\u{E90E}", behaviors()));
    v.push(head(t!("Больше возможностей", "More options", tw: "更多選項")));
    v.extend([V::Position, V::Clock, V::Monitors, V::Mouse, V::Widgets, V::Island, V::Look].map(super::cards::link));
    v.push(head(t!("Связанные параметры", "Related settings", tw: "相關設定")));
    v.extend([
        groups::link(START_PAGE),
        groups::link(NOTIFY_PAGE),
        groups::link(MULTITASK_PAGE),
        groups::link(groups::more::id("screenshots")),
        groups::link(SHORTCUTS_PAGE),
    ]);
    v.extend(folds::help("help-taskbar", t!("панели задач", "the taskbar", tw: "工作列"), &[(t!("Настройка панели задач", "Customizing the taskbar", tw: "自訂工作列"), "https://support.microsoft.com/windows/customize-the-taskbar-in-windows-0657a50f-0cc7-dbfd-ae6b-05020b195b07")]));
    v
}
