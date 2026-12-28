//! Settings of the bar's program that Windows has on other pages: Start, multitasking, typing, notifications.

use super::sections::{ch_h, sw, sw_h};
use crate::*;

fn can_hibernate() -> bool {
    static HIB: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HIB.get_or_init(winrust_common::power::can_hibernate)
}

fn has_other_accounts() -> bool {
    static OTHER: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OTHER.get_or_init(|| {
        use winrust_common::reg::{get_dword, subkeys};
        let people = subkeys(r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList")
            .iter()
            .filter(|s| (s.starts_with("S-1-5-21-") || s.starts_with("S-1-12-1-")) && !s.ends_with(".bak"))
            .count();
        people > 1 && get_dword(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System", "HideFastUserSwitching") != Some(1)
    })
}

/// Start's own rows, after the look of its app list.
pub(crate) fn start() -> Vec<Row> {
    vec![
        sw::<13>(t!("Закреплённые приложения в Пуске", "Pinned apps in Start", ar: "التطبيقات المثبّتة في قائمة ابدأ", ja: "スタートのピン留め済みアプリ", pt: "Aplicativos fixados no Iniciar", zh: "开始菜单中的固定应用", es: "Aplicaciones ancladas en Inicio", tw: "開始功能表中的釘選應用程式", uk: "Закріплені програми в меню «Пуск»", fr: "Applications épinglées dans Démarrer", de: "Angeheftete Apps in Start", tr: "Başlat'ta sabitlenen uygulamalar", pl: "Przypięte aplikacje w menu Start")),
        sw_h::<12>(t!("Скрывать пустую строку поиска в Пуске", "Hide empty search box in Start", ar: "إخفاء مربع البحث الفارغ في قائمة ابدأ", ja: "スタートの空の検索欄を隠す", pt: "Ocultar caixa de pesquisa vazia no Iniciar", zh: "隐藏开始菜单空搜索框", es: "Ocultar búsqueda vacía en Inicio", tw: "隱藏開始功能表空白搜尋框", uk: "Приховувати порожній пошук у Пуску", fr: "Masquer la recherche vide dans Démarrer", de: "Leeres Suchfeld im Start ausblenden", tr: "Başlat'taki boş arama kutusunu gizle", pl: "Ukryj puste pole wyszukiwania w menu Start"), t!("Появляется автоматически при вводе", "Appears automatically when you start typing", ar: "يظهر تلقائيًا عند بدء الكتابة", zh: "输入时自动显示", tw: "輸入時自動顯示", es: "Aparece automáticamente al escribir", ja: "入力を始めると自動で表示されます", pt: "Aparece automaticamente ao digitar", uk: "З’являється автоматично під час введення", fr: "Elle apparaît dès que vous tapez", de: "Erscheint automatisch, sobald Sie tippen", tr: "Yazmaya başlayınca kendiliğinden görünür", pl: "Pojawia się automatycznie, gdy zaczniesz pisać")),
        ch_h::<14>(t!("Недавние приложения в Пуске", "Recent apps in Start", ar: "التطبيقات الحديثة في قائمة ابدأ", zh: "开始菜单的最近应用", es: "Aplicaciones recientes en Inicio", tw: "開始功能表的最近應用程式", uk: "Нещодавні програми в Пуску", fr: "Applications récentes dans Démarrer", de: "Zuletzt verwendete Apps im Start", tr: "Başlat'ta son kullanılan uygulamalar", pl: "Ostatnie aplikacje w menu Start"), t!("Только из Пуска Fluent; выключение очищает историю", "Only apps launched from Fluent Start; turning off clears history", ar: "التطبيقات المشغّلة من قائمة ابدأ في Fluent فقط؛ الإيقاف يمسح السجل", zh: "仅记录从此菜单打开的应用；关闭时清空", tw: "僅記錄從此選單開啟的應用；關閉時清除", es: "Solo apps abiertas desde este Inicio; apagar borra el historial", ja: "このスタートから開いたアプリのみ（オフで履歴消去）", pt: "Só apps abertos deste Iniciar; desligar limpa o histórico", uk: "Лише з Пуску Fluent; вимкнення очищує історію", fr: "Seulement celles lancées depuis Démarrer de Fluent ; désactiver efface l’historique", de: "Nur aus dem Fluent-Start geöffnete Apps; Ausschalten löscht den Verlauf", tr: "Yalnızca Fluent Başlat'tan açılanlar; kapatmak geçmişi siler", pl: "Tylko aplikacje uruchomione z menu Start Fluent; wyłączenie czyści historię")),
        sw_h::<19>(t!("Список приложений как в Windows", "App list like Windows' Start", ar: "قائمة تطبيقات مثل قائمة ابدأ في Windows", ja: "Windows と同じアプリ一覧", pt: "Lista de apps como no Windows", zh: "应用列表与 Windows 一致", es: "Lista de apps como en Windows", tw: "與 Windows 一致的應用程式清單", uk: "Список програм як у Windows", fr: "Liste d’applications comme dans Démarrer de Windows", de: "App-Liste wie im Windows-Start", tr: "Windows Başlat'taki gibi uygulama listesi", pl: "Lista aplikacji jak w menu Start systemu Windows"), t!("Скрывает лишние папки, справки и деинсталляторы", "Hides extra Start folders, manuals and uninstallers", ar: "يُخفي مجلدات ابدأ الإضافية والأدلة وبرامج إلغاء التثبيت", zh: "隐藏多余的文件夹、说明文档与卸载项", tw: "隱藏多餘的資料夾、說明與解除安裝項目", es: "Oculta carpetas, manuales y desinstaladores", ja: "余分なフォルダー・説明書・アンインストーラーを隠す", pt: "Oculta pastas extras, manuais e desinstaladores", uk: "Ховає зайві теки, довідки й деінсталятори", fr: "Masque les dossiers en trop, les manuels et les désinstallateurs", de: "Blendet zusätzliche Startordner, Handbücher und Deinstallationsprogramme aus", tr: "Fazla Başlat klasörlerini, kılavuzları ve kaldırıcıları gizler", pl: "Ukrywa dodatkowe foldery, podręczniki i deinstalatory")),
    ]
}

/// The buttons under Start's power sign.
pub(crate) fn start_power() -> Vec<Row> {
    let mut v = vec![sw::<90>(t!("Заблокировать", "Lock", ja: "ロック", pt: "Bloquear", zh: "锁定", cs: "Zamknout", es: "Bloquear", tw: "鎖定", ko: "잠금", uk: "Заблокувати", fr: "Verrouiller", de: "Sperren", tr: "Kilitle", pl: "Zablokuj"))];
    if has_other_accounts() { v.push(sw::<96>(t!("Сменить пользователя", "Switch user", ja: "ユーザーの切り替え", pt: "Trocar usuário", zh: "切换用户", es: "Cambiar de usuario", de: "Benutzer wechseln", fr: "Changer d’utilisateur", tr: "Kullanıcı değiştir", tw: "切換使用者", cs: "Přepnout uživatele", ko: "사용자 전환", uk: "Змінити користувача", pl: "Przełącz użytkownika"))); }
    v.extend([
        sw::<95>(t!("Выход", "Sign out", ja: "サインアウト", pt: "Sair", zh: "注销", cs: "Odhlásit se", es: "Cerrar sesión", tw: "登出", ko: "로그아웃", uk: "Вихід", fr: "Se déconnecter", de: "Abmelden", tr: "Oturumu kapat", pl: "Wyloguj się")),
        sw::<91>(t!("Сон", "Sleep", ja: "スリープ", pt: "Suspender", zh: "睡眠", cs: "Uspat", es: "Suspender", tw: "睡眠", ko: "절전", uk: "Сон", fr: "Mettre en veille", de: "Energie sparen", tr: "Uyku", pl: "Uśpij")),
    ]);
    if can_hibernate() { v.push(sw::<94>(t!("Гибернация", "Hibernate", ja: "休止状態", pt: "Hibernar", zh: "休眠", cs: "Hibernovat", es: "Hibernar", tw: "休眠", ko: "최대 절전 모드", uk: "Гібернація", fr: "Mettre en veille prolongée", de: "Ruhezustand", tr: "Hazırda beklet", pl: "Hibernuj"))); }
    v.extend([
        sw::<92>(t!("Перезагрузка", "Restart", ja: "再起動", pt: "Reiniciar", zh: "重启", cs: "Restartovat", es: "Reiniciar", tw: "重新啟動", ko: "다시 시작", uk: "Перезавантаження", fr: "Redémarrer", de: "Neu starten", tr: "Yeniden başlat", pl: "Uruchom ponownie")),
        sw::<93>(t!("Завершение работы", "Shut down", ja: "シャットダウン", pt: "Desligar", zh: "关机", cs: "Vypnout", es: "Apagar", tw: "關機", ko: "종료", uk: "Завершити роботу", fr: "Arrêter", de: "Herunterfahren", tr: "Kapat", pl: "Zamknij system")),
        sw_h::<87>(t!("Подтверждать действия питания", "Confirm power actions", ja: "電源操作を確認する", pt: "Confirmar ações de energia", zh: "确认电源操作", cs: "Potvrzovat akce napájení", es: "Confirmar acciones de energía", de: "Energieaktionen bestätigen", fr: "Confirmer les actions d’alimentation", tr: "Güç işlemlerini onayla", tw: "確認電源操作", ko: "전원 작업 확인", uk: "Підтверджувати дії живлення", pl: "Potwierdzaj działania zasilania"), t!("Спрашивать перед выключением, перезагрузкой, сном и гибернацией", "Ask before shut down, restart, sleep, and hibernate", ja: "シャットダウン、再起動、スリープ、休止状態の前に確認します", pt: "Perguntar antes de desligar, reiniciar, suspender e hibernar", zh: "在关机、重启、睡眠和休眠前询问", cs: "Ptát se před vypnutím, restartem, uspáním a hibernací", es: "Preguntar antes de apagar, reiniciar, suspender e hibernar", de: "Vor Herunterfahren, Neustart, Energiesparen und Ruhezustand fragen", fr: "Demander avant d’arrêter, redémarrer, mettre en veille ou en veille prolongée", tr: "Kapatma, yeniden başlatma, uyku ve hazırda bekletme öncesinde sor", tw: "在關機、重新啟動、睡眠和休眠前詢問", ko: "종료, 다시 시작, 절전 및 최대 절전 모드 전에 확인", uk: "Запитувати перед вимкненням, перезавантаженням, сном і гібернацією", pl: "Pytaj przed zamknięciem, ponownym uruchomieniem, uśpieniem i hibernacją")),
    ]);
    v
}

/// Snapping with the mouse, on the page of multitasking.
pub(crate) fn snapping() -> Vec<Row> {
    vec![
        sw::<31>(t!("Прилипание к краям экрана", "Drag a window to an edge to snap it", ja: "画面の端へドラッグしてスナップ", pt: "Arrastar à borda para encaixar", zh: "拖到屏幕边缘贴靠窗口", es: "Arrastrar al borde para acoplar", tw: "拖曳至螢幕邊緣貼齊視窗", uk: "Прилипання до країв екрана", ar: "اسحب نافذة إلى حافة لإرسائها", fr: "Faire glisser une fenêtre vers un bord pour l’ancrer", de: "Fenster zum Andocken an einen Rand ziehen", tr: "Yaslamak için pencereyi kenara sürükleyin", pl: "Przeciągnij okno do krawędzi, aby je przyciągnąć")),
        sw::<69>(t!("Прилипают к краям экрана и друг к другу", "Snap to screen edges and to each other", ja: "画面の端や他のウィンドウに吸着", pt: "Grudam nas bordas e umas nas outras", zh: "吸附到屏幕边缘和其他窗口", es: "Ajustar a los bordes y entre sí", tw: "貼齊螢幕邊緣與其他視窗", uk: "Прилипають до країв екрана й одне до одного", ar: "الإرساء إلى حواف الشاشة وإلى بعضها بعضًا", fr: "Ancrer aux bords de l’écran et entre elles", de: "An Bildschirmränder und aneinander andocken", tr: "Ekran kenarlarına ve birbirine yasla", pl: "Przyciągaj do krawędzi ekranu i do siebie nawzajem")),
    ]
}

pub(crate) fn emoji() -> Row { sw_h::<78>(t!("Встроенная панель эмодзи (Win+.)", "Built-in emoji picker (Win+.)", ja: "内蔵絵文字ピッカー (Win+.)", pt: "Seletor de emojis integrado (Win+.)", zh: "内置表情符号面板 (Win+.)", es: "Selector de emojis integrado (Win+.)", de: "Integrierte Emoji-Auswahl (Win+.)", fr: "Sélecteur d’émojis intégré (Win+.)", tr: "Yerleşik emoji seçici (Win+.)", tw: "內建表情符號面板 (Win+.)", ko: "기본 제공 이모지 선택기 (Win+.)", uk: "Вбудована панель емодзі (Win+.)", ar: "منتقي الرموز التعبيرية المدمج (Win+.)", pl: "Wbudowany selektor emoji (Win+.)"), t!("Отключите, чтобы использовать стандартную панель Windows", "Turn off to use Windows' built-in emoji picker", ja: "オフにすると Windows 標準の絵文字ピッカーを使います", pt: "Desative para usar o seletor de emojis do Windows", zh: "关闭后将使用 Windows 自带的表情符号面板", es: "Desactívalo para usar el selector de emojis de Windows", de: "Ausschalten, um die Windows-eigene Emoji-Auswahl zu nutzen", fr: "Désactivez pour utiliser le sélecteur d’émojis de Windows", tr: "Windows'un kendi emoji seçicisini kullanmak için kapatın", tw: "關閉後將使用 Windows 內建的表情符號面板", ko: "끄면 Windows 기본 이모지 선택기를 사용합니다", uk: "Вимкніть, щоб використовувати стандартну панель Windows", ar: "أوقف التشغيل لاستخدام منتقي الرموز التعبيرية المدمج في Windows", pl: "Wyłącz, aby używać selektora emoji systemu Windows")) }

pub(crate) fn low_battery() -> Option<Row> {
    super::preview::has_battery().then(|| sw_h::<43>(t!("Предупреждать о низком заряде батареи", "Warn when the battery is low", ar: "التحذير عند انخفاض البطارية", ja: "バッテリー残量が少ないときに警告", pt: "Avisar quando a bateria estiver fraca", zh: "电池电量不足时提醒", es: "Avisar cuando la batería esté baja", tw: "電池電量不足時提醒", uk: "Попереджати про низький заряд батареї", fr: "Avertir lorsque la batterie est faible", de: "Bei niedrigem Akkustand warnen", tr: "Pil düşükken uyar", pl: "Ostrzegaj o niskim poziomie baterii"), t!("При 15% и 10%, без Проводника", "At 15% and 10%, when Explorer isn't running", ar: "عند 15% و10%، عندما لا يكون Explorer قيد التشغيل", zh: "在 15% 和 10% 时提醒（无资源管理器时）", tw: "於 15% 和 10% 時提醒（無檔案總管時）", es: "Al 15% y 10%, sin el Explorador", ja: "15%と10%で通知（エクスプローラー非実行時）", pt: "Em 15% e 10%, sem o Explorer", uk: "При 15% і 10%, без Провідника", fr: "À 15 % et 10 %, quand l’Explorateur ne tourne pas", de: "Bei 15 % und 10 %, wenn der Explorer nicht läuft", tr: "%15 ve %10'da, Gezgin çalışmıyorken", pl: "Przy 15% i 10%, gdy Eksplorator nie działa")))
}
