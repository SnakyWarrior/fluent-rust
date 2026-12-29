//! Personalization: colours, themes, Start, and the look of Fluent Rust itself.

use super::*;
use winrust_common::style::{self as st, material};

const PREVALENCE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

pub(super) fn colors() -> Vec<Row> {
    let mut rows: Vec<Row> = (0..3).map(Row::Preview).collect();
    rows.push(knobs::hint(knobs::MODE.row(t!("Выберите режим", "Choose your mode", tw: "選擇您的模式")), t!("Цвета Windows и приложений", "Change the colors that appear in Windows and your apps", tw: "變更 Windows 與應用程式中顯示的色彩")));
    if (knobs::MODE.cur)() == Some(2) {
        rows.extend([
            knobs::SYSTEM_MODE.row(t!("Режим Windows", "Choose your default Windows mode", tw: "選擇您的預設 Windows 模式")),
            knobs::APPS_MODE.row(t!("Режим приложений", "Choose your default app mode", tw: "選擇您的預設應用程式模式")),
        ]);
    }
    rows.extend([
        toggle_row(t!("Эффекты прозрачности", "Transparency effects", ar: "تأثيرات الشفافية", ja: "透明効果", pt: "Efeitos de transparência", zh: "透明效果", es: "Efectos de transparencia", de: "Transparenzeffekte", fr: "Effets de transparence", tr: "Saydamlık efektleri", tw: "透明效果", ko: "투명 효과", uk: "Ефекти прозорості", pl: "Efekty przezroczystości"), PERSONALIZE, "EnableTransparency", 1, 1),
    ]);
    rows.extend(material_rows());
    let mut inside = vec![Row::Caption(t!("Недавние цвета", "Recent colors", tw: "最近使用的色彩").into()), Row::Accents(0), Row::Caption(t!("Цвета Windows", "Windows colors", tw: "Windows 色彩").into())];
    inside.extend(themes::grid(0));
    inside.extend([
        folds::push(t!("Другие цвета", "Custom colors", tw: "自訂色彩"), t!("Показать цвета", "View colors", tw: "檢視色彩"), Cmd::Run(ask::accent)),
        knobs::toggle(t!("Цвет элементов в «Пуске» и на панели задач", "Show accent color on Start and taskbar", tw: "在開始和工作列上顯示輔色"), "", PREVALENCE, "ColorPrevalence", 1, 0),
        toggle_row(t!("Акцентный цвет на заголовках окон", "Accent color on title bars", ar: "لون التمييز على أشرطة العناوين", ja: "タイトル バーにアクセント カラーを表示", pt: "Cor de destaque nas barras de título", zh: "标题栏上的强调色", es: "Color de énfasis en las barras de título", de: "Akzentfarbe auf Titelleisten", fr: "Couleur d’accentuation des barres de titre", tr: "Başlık çubuklarında vurgu rengi", tw: "標題列上的輔色", uk: "Колір акценту на заголовках вікон", pl: "Kolor akcentu na paskach tytułu"), r"Software\Microsoft\Windows\DWM", "ColorPrevalence", 1, 0),
    ]);
    rows.extend(folds::card("accent", true, ACCENT.row(t!("Цвет элементов", "Accent color", tw: "輔色")), inside));
    rows.extend([related(), page(CONTRAST_PAGE, background::contrast_about())]);
    rows.extend(folds::help("help-colors", t!("Цвета", "Colors", tw: "色彩"), &[
        (t!("Изменение цветов Windows", "Changing colors in Windows", tw: "變更 Windows 中的色彩"), "https://support.microsoft.com/windows/personalize-your-colors-in-windows-3290d30f-d064-5cfe-6470-2fe9c6533e37"),
    ]));
    rows
}

/// Under "Transparency effects", while they are on: how the material of all our windows looks.
pub(super) fn material_rows() -> Vec<Row> {
    if !(st::style().is_win11() && st::transparency()) { return vec![]; }
    vec![
        knobs::hint(SEE_THROUGH.row(t!("Прозрачность Mica", "Mica transparency", tw: "Mica 透明度")), t!("Одинаково для окон, Проводника, «Пуска», панели задач и меню", "The same for windows, File Explorer, Start, the taskbar and menus", tw: "視窗、檔案總管、開始、工作列和功能表皆相同")),
        knobs::hint(TINT.row(t!("Акцентный цвет в Mica", "Accent color in Mica", tw: "Mica 中的輔色")), t!("Сколько акцентного цвета в фоне", "How much of the accent color the background takes", tw: "背景採用多少輔色")),
    ]
}

static SEE_THROUGH: knobs::Choice = knobs::Choice {
    glyph: "\u{EB42}",
    items: || material::SEE.iter().map(|v| format!("{v} %")).collect(),
    cur: || Some(material::see_through()),
    set: material::set_see_through,
};
static TINT: knobs::Choice = knobs::Choice {
    glyph: "\u{E790}",
    items: || [t!("Как в Windows", "As in Windows", tw: "與 Windows 相同"), t!("Нет", "None", tw: "無"), t!("Слабо", "Soft", tw: "柔和"), t!("Средне", "Medium", tw: "中等"), t!("Сильно", "Strong", tw: "強烈")].map(String::from).to_vec(),
    cur: || Some(material::accent() as usize),
    set: |i| if let Some(&a) = material::ACCENTS.get(i) { material::set_accent(a) },
};

static ACCENT: knobs::Choice = knobs::Choice {
    glyph: "\u{E790}",
    items: || vec![t!("Вручную", "Manual", tw: "手動").into(), t!("Автоматически", "Automatic", tw: "自動").into()],
    cur: || themes::automatic().map(usize::from),
    set: |i| if themes::automatic().is_some_and(|on| on != (i == 1)) { themes::flip_automatic() },
};

pub(super) fn themes() -> Vec<Row> {
    let shown = winrust_common::wallpaper::stamp().0;
    let mut rows = vec![head(t!("Выберите тему", "Select a theme", tw: "選取佈景主題"))];
    rows.extend(themes::list().iter().enumerate().map(|(i, x)| {
        let now = if themes::current(x, shown.as_deref()) { t!("Используется", "In use", tw: "使用中") } else { "" };
        Row::Item(x.name.clone(), now.into(), Cmd::Theme(i))
    }));
    rows.push(head(t!("Части темы", "What a theme is made of", tw: "佈景主題的組成")));
    rows.extend([page(WALL_PAGE, t!("Фон рабочего стола", "The picture of the desktop", tw: "桌面背景")), page(COLORS_PAGE, t!("Цвет элементов, режим", "Accent color, color theme", tw: "輔色、色彩佈景主題")), sounds::scheme(), pointers::scheme()]);
    let mut icons = vec![];
    deskicon_rows::append(&mut icons); // desktop icons controlled by Windows' desktop icon settings
    icons.retain(|r| !matches!(r, Row::Header(_)));
    rows.push(related());
    rows.extend(folds::plain("deskicons", false, t!("Параметры значков рабочего стола", "Desktop icon settings", tw: "桌面圖示設定"), t!("Какие значки показывать", "Which icons the desktop shows", tw: "桌面要顯示的圖示"), "\u{E7F4}", icons));
    rows.push(page(CONTRAST_PAGE, background::contrast_about()));
    rows
}

pub(super) fn start() -> Vec<Row> {
    const ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
    let mut rows = startmenu_rows::rows();
    rows.extend(topbar_opts::elsewhere::start());
    rows.extend([
        head(t!("Рекомендуем", "Recommended", tw: "建議")),
        knobs::toggle(t!("Недавно открытые файлы в «Пуске», списках переходов и Проводнике", "Show recently opened items in Start, jump lists and File Explorer", tw: "在開始、捷徑清單和檔案總管中顯示最近開啟的項目"), "", ADVANCED, "Start_TrackDocs", 1, 1),
        knobs::toggle(t!("Телефон рядом с «Пуском»", "Show mobile device in Start", tw: "在開始中顯示行動裝置"), t!("Состояние, быстрые действия и уведомления из «Связи с телефоном»", "Its state, shortcuts and notifications, from Phone Link", tw: "來自手機連結的狀態、捷徑和通知"),
            winrust_common::phone::COMPANION, "IsEnabled", 1, 1),
        knobs::toggle(t!("Часто используемые приложения", "Show most used apps", tw: "顯示最常使用的應用程式"), "", r"Software\Microsoft\Windows\CurrentVersion\Start", "ShowFrequentList", 1, 0),
        knobs::toggle(t!("Рекомендации и советы Windows", "Show recommendations for tips, shortcuts and new apps", tw: "顯示提示、捷徑和新應用程式的建議"),
            t!("Меню «Пуск» Fluent их не показывает", "Fluent's Start never shows them", tw: "Fluent 的開始功能表不會顯示"), ADVANCED, "Start_IrisRecommendations", 1, 1),
    ]);
    rows.extend(folds::plain("startpower", false, t!("Кнопки питания", "Power buttons", tw: "電源按鈕"), t!("Что есть в меню питания «Пуска»", "What Start's power menu has", tw: "開始功能表電源選單的內容"), "\u{E7E8}", topbar_opts::elsewhere::start_power()));
    rows
}

/// What only our own programs have: their style, colours, icons, font and language.
pub(crate) fn look_rows() -> Vec<Row> {
    let mut rows = look::appearance_rows();
    rows.extend(look::colors::rows());
    rows.extend(look::personal_rows());
    if winrust_common::style::style().is_win11() { rows.retain(|r| !matches!(r, Row::Hint(inner, _) if matches!(**inner, Row::Switch(_, _, Op::Aurora)))); }
    rows.extend([
        head(t!("Язык", "Language", ar: "اللغة", ja: "言語", pt: "Idioma", zh: "语言", es: "Idioma", de: "Sprache", fr: "Langue", tr: "Dil", tw: "語言", ko: "언어", uk: "Мова", pl: "Język")),
        Row::Cycle(t!("Язык интерфейса", "Interface language", ar: "لغة الواجهة", ja: "表示言語", pt: "Idioma da interface", zh: "界面语言", es: "Idioma de la interfaz", de: "Sprache der Oberfläche", fr: "Langue de l’interface", tr: "Arayüz dili", tw: "介面語言", ko: "인터페이스 언어", uk: "Мова інтерфейсу", pl: "Język interfejsu").into(), lang_text, Op::UiLang),
        Row::Item(t!("Шрифт интерфейса…", "UI font…", ar: "خط واجهة المستخدم…", ja: "UI フォント…", pt: "Fonte da interface…", zh: "界面字体…", es: "Fuente de la interfaz…", de: "UI-Schriftart …", fr: "Police de l’interface…", tr: "Arayüz yazı tipi…", tw: "介面字型…", ko: "UI 글꼴…", uk: "Шрифт інтерфейсу…", pl: "Czcionka interfejsu…").into(), winrust_common::style::ui_face().to_string(), Cmd::UiFont),
        Row::Item(t!("Сбросить шрифт интерфейса", "Reset UI font", ar: "إعادة تعيين خط واجهة المستخدم", ja: "UI フォントをリセット", pt: "Redefinir fonte da interface", zh: "重置界面字体", es: "Restablecer fuente de la interfaz", de: "UI-Schriftart zurücksetzen", fr: "Réinitialiser la police de l’interface", tr: "Arayüz yazı tipini sıfırla", tw: "重設介面字型", ko: "UI 글꼴 재설정", uk: "Скинути шрифт інтерфейсу", pl: "Przywróć czcionkę interfejsu").into(), t!("По умолчанию", "Default", ar: "افتراضي", zh: "默认", es: "Predeterminado", tw: "預設", uk: "За замовчуванням", fr: "Par défaut", de: "Standard", tr: "Varsayılan", pl: "Domyślne").into(), Cmd::ResetUiFont),
    ]);
    rows
}
