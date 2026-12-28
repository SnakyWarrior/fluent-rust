//! System > Screenshots: how they are taken, where they go, and the upload, kept in `%APPDATA%\topbar-shot.txt`.

use super::{appdata_dir, editors::with_kv_line, home::fluent, preview, read_opt, sections::{ch, ch_h, sw_h}};
use crate::*;
use groups::forms;

const FILE: &str = "topbar-shot.txt";
const NAME: &str = "Screenshot %Y-%m-%d %H-%M-%S";

fn head(s: &str) -> Row { Row::Header(s.into()) }

/// The file's text; None: it is there, but not in UTF-8, and writing it back would spoil it.
fn text() -> Option<String> {
    match std::fs::read(appdata_dir()?.join(FILE)) { Ok(b) => String::from_utf8(b).ok(), Err(_) => Some(String::new()) }
}

/// The value of `key`; comments do not count.
fn value(text: &str, key: &str) -> String {
    text.lines().filter_map(|l| l.trim().split_once('=')).rfind(|(k, _)| k.trim().eq_ignore_ascii_case(key)).map(|(_, v)| v.trim().into()).unwrap_or_default()
}

/// The `field.x = y` lines as one line of text, "x=y; …", and back.
fn pairs(text: &str, group: &str) -> String {
    text.lines().filter_map(|l| l.trim().strip_prefix(group)?.split_once('=')).map(|(k, v)| format!("{}={}", k.trim(), v.trim())).collect::<Vec<_>>().join("; ")
}
fn with_pairs(text: &str, group: &str, line: &str) -> String {
    let mut out: String = text.lines().filter(|l| !l.trim().starts_with(group)).map(|l| format!("{l}\r\n")).collect();
    for (k, v) in line.split(';').filter_map(|p| p.split_once('=')).filter(|p| !p.0.trim().is_empty()) {
        out += &format!("{group}{} = {}\r\n", k.trim(), v.trim());
    }
    out
}

fn save(text: String) -> Option<String> {
    let done = appdata_dir().is_some_and(|d| std::fs::write(d.join(FILE), text).is_ok());
    super::reload_topbar(0);
    (!done).then(|| t!("Не удалось сохранить", "Could not save it", tw: "無法儲存").into())
}
fn unread() -> Option<String> { Some(t!("Файл topbar-shot.txt не в UTF-8: сохраните его в UTF-8", "The file topbar-shot.txt is not in UTF-8: save it as UTF-8 first", tw: "topbar-shot.txt 檔案不是 UTF-8：請先以 UTF-8 儲存").into()) }

fn folder(hwnd: HWND) -> Option<String> {
    let Some(now) = text() else { return unread() };
    save(with_kv_line(&now, "folder", &sys::pick_folder(hwnd)?))
}

fn name(hwnd: HWND) -> Option<String> {
    let Some(now) = text() else { return unread() };
    let old = Some(value(&now, "name")).filter(|n| !n.is_empty()).unwrap_or_else(|| NAME.into());
    let field = winrust_common::kit::form::Field { text: old, ..forms::line(t!("Имя файла", "File name", tw: "檔案名稱"), NAME) };
    let v = forms::ask(hwnd, t!("Имена снимков", "Names of screenshots", tw: "螢幕擷取畫面的名稱"), t!("Сохранить", "Save", tw: "儲存"), vec![field], |v| {
        if v[0].trim().is_empty() || v[0].contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) { Err(t!("Такое имя файла не подходит", "A file cannot have this name", tw: "無法使用此檔案名稱").into()) } else { Ok(()) }
    })?;
    save(with_kv_line(&now, "name", v[0].trim()))
}

fn upload(hwnd: HWND) -> Option<String> {
    let Some(now) = text() else { return unread() };
    let methods = ["POST", "PUT", "PATCH"];
    let line = |label: &str, hint: &str, text: String| winrust_common::kit::form::Field { text, ..forms::line(label, hint) };
    let v = forms::ask(hwnd, t!("Куда выгружать снимки", "Where screenshots are uploaded", tw: "螢幕擷取畫面的上傳位置"), t!("Сохранить", "Save", tw: "儲存"), vec![
        line(t!("Адрес", "Address", tw: "位址"), "https://", value(&now, "url")),
        forms::pick(t!("Способ", "Method", tw: "方法"), methods.map(String::from).to_vec(), methods.iter().position(|m| m.eq_ignore_ascii_case(&value(&now, "method"))).unwrap_or(0)),
        line(t!("Поле для файла", "Field with the file", tw: "檔案欄位"), "file", value(&now, "file_field")),
        line(t!("Другие поля", "Other fields", tw: "其他欄位"), "name=value; name=value", pairs(&now, "field.")),
        line(t!("Заголовки", "Headers", tw: "標頭"), "name=value; name=value", pairs(&now, "header.")),
        line(t!("Где ссылка в ответе (JSON)", "Where the link is in the answer (JSON)", tw: "回應中連結的位置 (JSON)"), "data.url", value(&now, "link")),
    ], |v| if v[0].trim().is_empty() || v[0].trim().starts_with("https://") || v[0].trim().starts_with("http://") { Ok(()) } else { Err(t!("Адрес начинается с https://", "The address starts with https://", tw: "位址以 https:// 開頭").into()) })?;
    let mut out = with_pairs(&with_pairs(&now, "field.", &v[3]), "header.", &v[4]);
    let method = v[1].parse::<usize>().ok().and_then(|i| methods.get(i)).copied().unwrap_or("POST");
    for (key, new) in [("url", v[0].trim()), ("method", method), ("file_field", v[2].trim()), ("link", v[5].trim())] {
        if new != value(&out, key) && !(key == "method" && new == "POST" && value(&out, key).is_empty()) { out = with_kv_line(&out, key, new); }
    }
    save(out)
}

pub(crate) fn rows() -> Vec<Row> {
    let now = text().unwrap_or_default();
    let or = |key: &str, other: &str| Some(value(&now, key)).filter(|v| !v.is_empty()).unwrap_or_else(|| other.into());
    let change = t!("Изменить", "Change", tw: "變更");
    let mut v = vec![sw_h::<44>(t!("Снимки экрана делает Fluent", "Fluent takes the screenshots", tw: "由 Fluent 擷取螢幕畫面"), t!("Выключено: ножницы Windows", "Off: Windows' Snipping Tool", tw: "關閉：使用 Windows 剪取工具"))];
    if super::flag_state(44) != Some(true) { return v; }
    v.extend([
        sw_h::<47>(t!("PrtSc выбирает область", "PrtSc captures a region", ar: "يلتقط PrtSc منطقة", ja: "PrtSc で範囲を切り取る", pt: "PrtSc captura uma região", zh: "PrtSc 截取所选区域", es: "PrtSc captura una región", tw: "按 PrtSc 擷取選取區域", uk: "PrtSc вибирає область", fr: "Impr. écran capture une zone", de: "Druck-Taste nimmt einen Bereich auf", tr: "PrtSc bir alan yakalar", pl: "PrtSc przechwytuje obszar"), t!("Также действует на кнопку в Динамическом острове", "Also applies to the Dynamic Island button", ar: "ينطبق أيضًا على زر Dynamic Island", zh: "同样适用于灵动岛上的按钮", tw: "同樣適用於動態島按鈕", es: "También aplica al botón de Isla dinámica", ja: "ダイナミックアイランドのボタンにも適用", pt: "Também vale para o botão da Ilha dinâmica", uk: "Також діє на кнопку Динамічного острова", fr: "Vaut aussi pour le bouton de la Dynamic Island", de: "Gilt auch für die Schaltfläche der Dynamic Island", tr: "Dynamic Island düğmesi için de geçerlidir", pl: "Dotyczy też przycisku Dynamicznej wyspy")),
        sw_h::<48>(t!("PrtSc открывает «Ножницы» Windows", "PrtSc opens Windows Snipping Tool", ar: "يفتح PrtSc أداة القص في Windows", ja: "PrtSc で Snipping Tool を開く", pt: "PrtSc abre Ferramenta de Captura", zh: "PrtSc 打开 Windows 截图工具", es: "PrtSc abre Recortes de Windows", tw: "PrtSc 開啟 Windows 剪取工具", uk: "PrtSc відкриває «Ножиці» Windows", fr: "Impr. écran ouvre l’Outil Capture d’écran de Windows", de: "Druck-Taste öffnet das Snipping Tool von Windows", tr: "PrtSc, Windows Ekran Alıntısı Aracı'nı açar", pl: "PrtSc otwiera Narzędzie Wycinanie systemu Windows"), t!("Также действует на кнопку в Динамическом острове", "Also applies to the Dynamic Island button", ar: "ينطبق أيضًا على زر Dynamic Island", zh: "同样适用于灵动岛上的按钮", tw: "同樣適用於動態島按鈕", es: "También aplica al botón de Isla dinámica", ja: "ダイナミックアイランドのボタンにも適用", pt: "Também vale para o botão da Ilha dinâmica", uk: "Також діє на кнопку Динамічного острова", fr: "Vaut aussi pour le bouton de la Dynamic Island", de: "Gilt auch für die Schaltfläche der Dynamic Island", tr: "Dynamic Island düğmesi için de geçerlidir", pl: "Dotyczy też przycisku Dynamicznej wyspy")),
    ]);
    if !fluent() { v.push(sw_h::<46>(t!("PrtSc и при запущенном Проводнике", "PrtSc under Explorer too", ar: "PrtSc مع Explorer أيضًا", ja: "エクスプローラー起動中も PrtSc", pt: "PrtSc também com o Explorer", zh: "资源管理器运行时也接管 PrtSc", es: "PrtSc también con el Explorador activo", tw: "檔案總管執行時也接管 PrtSc", uk: "PrtSc і коли запущено Провідник", fr: "Impr. écran aussi avec l’Explorateur", de: "Druck-Taste auch unter dem Explorer", tr: "PrtSc Gezgin altında da", pl: "PrtSc także przy działającym Eksploratorze"), t!("Перехватывает встроенный Print Screen Windows", "Overrides Windows' built-in Print Screen", ar: "يتجاوز Print Screen المدمج في Windows", zh: "覆盖 Windows 自带的 Print Screen", tw: "覆寫 Windows 內建的 Print Screen", es: "Reemplaza el Print Screen de Windows", ja: "Windows 標準の Print Screen を上書き", pt: "Substitui o Print Screen do Windows", uk: "Перехоплює вбудований Print Screen Windows", fr: "Remplace la touche Impr. écran de Windows", de: "Ersetzt die Druck-Taste von Windows", tr: "Windows'un kendi Print Screen işlevinin yerini alır", pl: "Zastępuje wbudowany Print Screen systemu Windows"))); }
    v.extend([
        head(t!("Выбор области", "Selecting a region", tw: "選取區域")),
        sw_h::<45>(t!("Лупа", "Pixel magnifier", ar: "مكبّر البكسل", ja: "ピクセル拡大鏡", pt: "Lupa de pixels", zh: "像素放大镜", es: "Lupa de píxeles", tw: "像素放大鏡", uk: "Лупа", fr: "Loupe de pixels", de: "Pixellupe", tr: "Piksel büyüteci", pl: "Lupa pikseli"), t!("Увеличение при выборе области снимка", "Zoomed loupe while selecting a region", ar: "عدسة مكبّرة أثناء تحديد منطقة", zh: "选区时显示放大镜", tw: "選取區域時顯示放大鏡", es: "Lupa con zoom al elegir una región", ja: "範囲選択中に拡大表示します", pt: "Lupa com zoom ao selecionar área", uk: "Збільшення під час вибору області", fr: "Une loupe pendant la sélection d’une zone", de: "Lupe beim Auswählen eines Bereichs", tr: "Alan seçerken büyüteç", pl: "Powiększenie podczas zaznaczania obszaru")),
        ch_h::<20>(t!("Цвет по клавише C", "Color copied by C", ar: "اللون المنسوخ بواسطة C", ja: "C でコピーする色", pt: "Cor copiada com C", zh: "按 C 复制色值", es: "Color copiado con C", tw: "按 C 複製色彩", uk: "Колір за C", fr: "Format de couleur copié avec C", de: "Farbformat beim Kopieren mit C", tr: "C ile kopyalanan renk biçimi", pl: "Kolor kopiowany klawiszem C"), t!("Формат при нажатии C внутри экрана выделения", "Format copied when pressing C inside the snip overlay", ar: "التنسيق المنسوخ عند الضغط على C داخل طبقة القص", zh: "在截图选区界面按 C 复制的格式", tw: "在截圖介面按 C 複製的格式", es: "Formato al pulsar C durante el recorte", ja: "切り取り中に C を押したときの形式", pt: "Formato ao pressionar C na captura", uk: "Формат при натисканні C у виділенні", fr: "Format copié en appuyant sur C pendant la capture", de: "Format, das beim Drücken von C während der Aufnahme kopiert wird", tr: "Yakalama ekranında C'ye basınca kopyalanan biçim", pl: "Format kopiowany po naciśnięciu C w nakładce wycinania")),
        head(t!("После снимка", "After a screenshot", tw: "擷取之後")),
        ch::<21>(t!("После снимка", "After taking a screenshot", ar: "بعد التقاط لقطة شاشة", ja: "撮影後の動作", pt: "Após a captura", zh: "截图后提示", es: "Tras la captura", tw: "截圖後提示", uk: "Після знімка", fr: "Après une capture d’écran", de: "Nach einem Bildschirmfoto", tr: "Ekran görüntüsünden sonra", pl: "Po zrobieniu zrzutu ekranu")),
        sw_h::<89>(t!("Автоматически копировать скриншоты", "Automatically copy screenshots", ar: "نسخ لقطات الشاشة تلقائيًا", ja: "スクリーンショットを自動コピー", pt: "Copiar capturas de tela automaticamente", zh: "自动复制截图", cs: "Automaticky kopírovat snímky obrazovky", es: "Copiar capturas de pantalla automáticamente", de: "Screenshots automatisch kopieren", fr: "Copier automatiquement les captures d’écran", tr: "Ekran görüntülerini otomatik kopyala", tw: "自動複製截圖", ko: "스크린샷 자동 복사", uk: "Автоматично копіювати знімки екрана", pl: "Automatycznie kopiuj zrzuty ekranu"), t!("Сразу копировать скриншоты в буфер обмена и показывать уведомление для редактирования.", "Copy screenshots to the clipboard immediately and show a notification to edit them.", ar: "انسخ لقطات الشاشة إلى الحافظة فورًا واعرض إشعارًا لتحريرها.", ja: "スクリーンショットをすぐにクリップボードへコピーし、編集用の通知を表示します。", pt: "Copiar capturas de tela imediatamente para a área de transferência e mostrar uma notificação para editá-las.", zh: "立即将截图复制到剪贴板，并显示用于编辑的通知。", cs: "Ihned zkopírovat snímky do schránky a zobrazit oznámení pro jejich úpravu.", es: "Copia las capturas al portapapeles de inmediato y muestra una notificación para editarlas.", de: "Screenshots sofort in die Zwischenablage kopieren und eine Benachrichtigung zum Bearbeiten anzeigen.", fr: "Copie immédiatement les captures dans le presse-papiers et affiche une notification pour les modifier.", tr: "Ekran görüntülerini hemen panoya kopyala ve düzenlemek için bildirim göster.", tw: "立即將截圖複製到剪貼簿，並顯示用於編輯的通知。", ko: "스크린샷을 즉시 클립보드에 복사하고 편집할 수 있는 알림을 표시합니다.", uk: "Одразу копіювати знімки екрана в буфер обміну та показувати сповіщення для редагування.", pl: "Od razu kopiuj zrzuty ekranu do schowka i pokazuj powiadomienie umożliwiające ich edycję.")),
        sw_h::<49>(t!("В буфер обмена", "To the clipboard", ar: "إلى الحافظة", ja: "クリップボードへ", pt: "Para a área de transferência", zh: "复制到剪贴板", es: "Al portapapeles", tw: "複製到剪貼簿", uk: "До буфера обміну", fr: "Dans le presse-papiers", de: "In die Zwischenablage", tr: "Panoya", pl: "Do schowka"), t!("Хотя бы один вариант сохранения остаётся включённым", "At least one destination stays enabled", ar: "تبقى وجهة واحدة على الأقل مفعّلة", zh: "至少保留一种保存方式", tw: "至少會保留一種儲存方式", es: "Al menos un destino permanece activo", ja: "少なくとも1つはオンになります", pt: "Pelo menos um destino fica ativo", uk: "Принаймні один варіант залишається ввімкненим", fr: "Au moins une destination reste activée", de: "Mindestens ein Ziel bleibt aktiviert", tr: "En az bir hedef etkin kalır", pl: "Co najmniej jedno miejsce docelowe pozostaje włączone")),
        sw_h::<50>(t!("В файл", "To a file", ar: "إلى ملف", ja: "ファイルへ", pt: "Para um arquivo", zh: "保存为文件", es: "A un archivo", tw: "儲存為檔案", uk: "У файл", fr: "Dans un fichier", de: "In eine Datei", tr: "Dosyaya", pl: "Do pliku"), t!("Хотя бы один вариант сохранения остаётся включённым", "At least one destination stays enabled", ar: "تبقى وجهة واحدة على الأقل مفعّلة", zh: "至少保留一种保存方式", tw: "至少會保留一種儲存方式", es: "Al menos un destino permanece activo", ja: "少なくとも1つはオンになります", pt: "Pelo menos um destino fica ativo", uk: "Принаймні один варіант залишається ввімкненим", fr: "Au moins une destination reste activée", de: "Mindestens ein Ziel bleibt aktiviert", tr: "En az bir hedef etkin kalır", pl: "Co najmniej jedno miejsce docelowe pozostaje włączone")),
        ch::<22>(t!("Формат файла", "File format", ar: "تنسيق الملف", ja: "ファイル形式", pt: "Formato do arquivo", zh: "文件格式", es: "Formato de archivo", tw: "檔案格式", uk: "Формат файлу", fr: "Format du fichier", de: "Dateiformat", tr: "Dosya biçimi", pl: "Format pliku")),
    ]);
    if read_opt("topbar-shot-format.txt") == 1 { v.push(ch::<23>(t!("Качество JPG", "JPG quality", ar: "جودة JPG", ja: "JPG の品質", pt: "Qualidade do JPG", zh: "JPG 质量", es: "Calidad JPG", tw: "JPG 品質", uk: "Якість JPG", fr: "Qualité JPG", de: "JPG-Qualität", tr: "JPG kalitesi", pl: "Jakość JPG"))); }
    v.extend([
        knobs::hint(folds::push_with("\u{E8B7}", t!("Папка", "Folder", tw: "資料夾"), change, Cmd::Run(folder)), &or("folder", t!("Изображения › Снимки экрана", "Pictures › Screenshots", tw: "圖片 › 螢幕擷取畫面"))),
        knobs::hint(folds::push_with("\u{E8AC}", t!("Имя файла", "File name", tw: "檔案名稱"), change, Cmd::Run(name)), &or("name", NAME)),
        head(t!("Запись экрана", "Screen recording", tw: "螢幕錄製")),
        sw_h::<51>(t!("Записывать звук компьютера", "Record system sound", ar: "تسجيل صوت النظام", ja: "PC の音声も録音", pt: "Gravar o som do sistema", zh: "录制电脑声音", es: "Grabar sonido del sistema", tw: "錄製電腦聲音", uk: "Записувати звук комп'ютера", fr: "Enregistrer le son du système", de: "Systemton aufnehmen", tr: "Sistem sesini kaydet", pl: "Nagrywaj dźwięk systemu"), t!("Включает системное аудио при записи экрана", "Captures desktop audio during screen recordings", ar: "يلتقط صوت سطح المكتب أثناء تسجيلات الشاشة", zh: "录屏时同时录制系统声音", tw: "錄影時一併錄製系統音訊", es: "Captura audio del equipo al grabar pantalla", ja: "録画中にシステム音声も収録します", pt: "Captura áudio do sistema durante gravações", uk: "Включає системне аудіо під час запису", fr: "Capte le son de l’ordinateur pendant l’enregistrement de l’écran", de: "Nimmt bei Bildschirmaufnahmen den Ton des Computers auf", tr: "Ekran kaydı sırasında bilgisayarın sesini alır", pl: "Przechwytuje dźwięk pulpitu podczas nagrywania ekranu")),
        head(t!("Выгрузка", "Upload", tw: "上傳")),
        sw_h::<52>(t!("Загружать каждый снимок", "Upload every screenshot", ar: "رفع كل لقطة شاشة", ja: "撮影のたびにアップロード", pt: "Enviar cada captura", zh: "每次截图后上传", es: "Subir cada captura", tw: "每次截圖後上傳", uk: "Завантажувати кожен знімок", fr: "Envoyer chaque capture d’écran", de: "Jedes Bildschirmfoto hochladen", tr: "Her ekran görüntüsünü yükle", pl: "Przesyłaj każdy zrzut ekranu"), &preview::upload_hint()),
        knobs::hint(folds::push_with("\u{E898}", t!("Куда", "Where to", tw: "上傳位置"), change, Cmd::Run(upload)), &or("url", t!("Не задано", "Not set", tw: "未設定"))),
        groups::link(SHORTCUTS_PAGE),
    ]);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_keeps_what_the_form_does_not_know() {
        let text = "# url = https://a\r\nurl = https://b/?x=1\r\nbody = json\r\nfield.a = 1\r\nfield.b = 2\r\n";
        assert_eq!((value(text, "url").as_str(), value(text, "name").as_str()), ("https://b/?x=1", ""));
        assert_eq!(pairs(text, "field."), "a=1; b=2");
        assert_eq!(with_pairs(text, "field.", " c = 3 ;; =x"), "# url = https://a\r\nurl = https://b/?x=1\r\nbody = json\r\nfield.c = 3\r\n");
    }
}
