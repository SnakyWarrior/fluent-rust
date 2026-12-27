//! Hardware/storage About rows and static page definitions.

use super::*;

/// The processor model from the registry ("" when Windows does not say).
pub(crate) fn cpu_name() -> String {
    sys::string(HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString").map(|s| s.trim().to_string()).unwrap_or_default()
}

/// RelationProcessorCore records among the relationships of a GetLogicalProcessorInformationEx buffer.
pub(crate) fn core_records(rels: &[i32]) -> u32 {
    rels.iter().filter(|&&r| r == RelationProcessorCore).count() as u32
}

/// Physical cores, counted from the RelationProcessorCore records (0 when the call fails).
pub(crate) fn cpu_cores() -> u32 {
    let mut len = 0u32;
    unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, std::ptr::null_mut(), &mut len) };
    if len == 0 {
        return 0;
    }
    let mut buf = vec![0u8; len as usize];
    if unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, buf.as_mut_ptr().cast(), &mut len) } == 0 {
        return 0;
    }
    // records are as long as their Size says, shorter than the struct (a core's is 48 bytes, the struct 80): read only the
    // Relationship and Size at the head of each, or the last core is lost
    let (mut rels, mut off) = (vec![], 0usize);
    let field = |o: usize| u32::from_le_bytes(buf[o..o + 4].try_into().unwrap());
    while off + 8 <= len as usize {
        let size = field(off + 4) as usize;
        if size < 8 || off + size > len as usize {
            break;
        }
        rels.push(field(off) as i32);
        off += size;
    }
    core_records(&rels)
}

/// Logical processors on the machine, across all processor groups (0 when the call fails).
pub(crate) fn logical_processors() -> u32 {
    use windows_sys::Win32::System::Threading::{ALL_PROCESSOR_GROUPS, GetActiveProcessorCount};
    unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) }
}

/// "Intel Core i7 (ядер: 8, логических процессоров: 16)"; a count the system did not give is left out.
pub(crate) fn cpu_text(name: &str, cores: u32, logical: u32) -> String {
    let name = if name.trim().is_empty() { "?" } else { name };
    match (cores, logical) {
        (0, 0) => name.to_string(),
        (c, 0) => tf!("{} (ядер: {})", "{} (cores: {})", ar: "{} (النوى: {})", ja: "{} (コア: {})", pt: "{} (núcleos: {})", zh: "{}（核心：{}）", es: "{} (núcleos: {})", de: "{} (Kerne: {})", fr: "{} (cœurs : {})", tr: "{} (çekirdek: {})", tw: "{}（核心：{}）", uk: "{} (ядер: {})", pl: "{} (rdzenie: {})", name, c),
        (0, l) => tf!("{} (логических процессоров: {})", "{} (logical processors: {})", ar: "{} (المعالجات المنطقية: {})", ja: "{} (論理プロセッサ: {})", pt: "{} (processadores lógicos: {})", zh: "{}（逻辑处理器：{}）", es: "{} (procesadores lógicos: {})", de: "{} (logische Prozessoren: {})", fr: "{} (processeurs logiques : {})", tr: "{} (mantıksal işlemci: {})", tw: "{}（邏輯處理器：{}）", uk: "{} (логічних процесорів: {})", pl: "{} (procesory logiczne: {})", name, l),
        (c, l) => tf!("{} (ядер: {}, логических процессоров: {})", "{} (cores: {}, logical processors: {})", ar: "{} (النوى: {}، المعالجات المنطقية: {})", ja: "{} (コア: {}、論理プロセッサ: {})", pt: "{} (núcleos: {}, processadores lógicos: {})", zh: "{}（核心：{}，逻辑处理器：{}）", es: "{} (núcleos: {}, procesadores lógicos: {})", de: "{} (Kerne: {}, logische Prozessoren: {})", fr: "{} (cœurs : {}, processeurs logiques : {})", tr: "{} (çekirdek: {}, mantıksal işlemci: {})", tw: "{}（核心：{}，邏輯處理器：{}）", uk: "{} (ядер: {}, логічних процесорів: {})", pl: "{} (rdzenie: {}, procesory logiczne: {})", name, c, l),
    }
}

/// "Диск C:", the name of a drive's row (System and About).
pub(super) fn drive_name(l: char) -> String {
    tf!("Диск {}:", "Drive {}:", ar: "محرك الأقراص {}:", ja: "ドライブ {}:", pt: "Unidade {}:", zh: "驱动器 {}:", es: "Unidad {}:", de: "Laufwerk {}:", fr: "Lecteur {}\u{00a0}:", tr: "Sürücü {}:", tw: "磁碟機 {}:", uk: "Диск {}:", pl: "Dysk {}:", l)
}

/// "300.0 GB из 500.0 GB занято" for one fixed drive.
pub(crate) fn drive_used(free: u64, total: u64) -> String {
    drive_used_text(&power::size(total.saturating_sub(free)), &power::size(total))
}

pub(crate) fn drive_used_text(used: &str, total: &str) -> String {
    tf!("{} из {} занято", "{} of {} used", ar: "{} من {} مستخدم", ja: "{1} 中 {0} を使用", pt: "{} de {} usado", zh: "已用 {} / 共 {}", es: "{} de {} en uso", de: "{} von {} belegt", fr: "{} sur {} utilisés", tr: "{} dolu / {} toplam", tw: "已用 {} / 共 {}", uk: "{} із {} зайнято", pl: "zajęte {} z {}", used, total)
}

/// The Storage section of About: one row per fixed drive with how much of it is used.
pub(crate) fn about_storage_rows() -> Vec<Row> {
    let drives = power::drives();
    if drives.is_empty() {
        return vec![];
    }
    let mut rows = vec![Row::Header(t!("Хранилище", "Storage", ar: "التخزين", ja: "ストレージ", pt: "Armazenamento", zh: "存储", es: "Almacenamiento", de: "Speicher", fr: "Stockage", tr: "Depolama", tw: "儲存空間", uk: "Сховище", pl: "Pamięć masowa").into())];
    rows.extend(drives.into_iter().map(|(l, free, total)| Row::Info(drive_name(l), drive_used(free, total))));
    rows
}

pub(crate) fn pages() -> Vec<Page> {
    pages_for(|_| true)
}

/// Every page with its title; the rows only of those `build` asks for: reading all of them was a third of the start.
pub(crate) fn pages_for(build: impl Fn(usize) -> bool) -> Vec<Page> {
    (0..PAGES).map(|i| Page { title: groups::name(i).into(), rows: if build(i) { rows_of(i) } else { vec![] } }).collect()
}

fn rows_of(page: usize) -> Vec<Row> {
    match page {
        0 => display_rows(),
        1 => sound_rows(),
        2 => power_rows(),
        NET_PAGE => network_rows(),
        BT_PAGE => bt_rows(),
        APPS_PAGE => vec![], // read when the page opens
        DEFAULT_APPS_PAGE => default_apps::rows(),
        WU_PAGE => wu_rows(),
        PERSONAL_PAGE => groups::look_rows(),
        WALL_PAGE => wall_rows(),
        TOPBAR_PAGE => topbar_opts::rows(),
        MENU_PAGE => menu_rows(),
        SECURITY_PAGE => security::rows(),
        SHORTCUTS_PAGE => shortcuts_rows(),
        WINRUST_UPDATE_PAGE => winrust_update_rows(),
        ABOUT_PAGE => about_rows(),
        STORAGE_PAGE => storage_rows(),
        i => groups::rows(i).unwrap_or_default(),
    }
}

fn wall_rows() -> Vec<Row> {
    let head = |s: &str| Row::Header(s.into());
    let mut rows = vec![head(t!("Фон рабочего стола", "Desktop background", ar: "خلفية سطح المكتب", ja: "デスクトップの背景", pt: "Plano de fundo", zh: "桌面背景", es: "Fondo de escritorio", de: "Desktophintergrund", fr: "Arrière-plan du bureau", tr: "Masaüstü arka planı", tw: "桌面背景", ko: "바탕 화면 배경", uk: "Тло робочого стола", pl: "Tło pulpitu"))];
rows.extend((0..4).map(Row::Preview));
rows.extend(backdrop::row());
rows.extend([
    Row::Item(t!("Выбрать картинку…", "Choose a picture…", ar: "اختيار صورة…", ja: "画像を選択…", pt: "Escolher imagem…", zh: "选择图片…", es: "Elegir una imagen…", de: "Bild auswählen …", fr: "Choisir une image…", tr: "Bir resim seç…", tw: "選擇圖片…", ko: "사진 선택…", uk: "Вибрати зображення…", pl: "Wybierz obraz…").into(), String::new(), Cmd::Wallpaper),
    backdrop::fit_row(),
    Row::Cycle(t!("Сплошной цвет…", "Solid color…", ar: "لون ثابت…", ja: "単色…", pt: "Cor sólida…", zh: "纯色…", es: "Color sólido…", de: "Volltonfarbe …", fr: "Couleur unie…", tr: "Düz renk…", tw: "純色…", ko: "단색…", uk: "Суцільний колір…", pl: "Jednolity kolor…").into(), wall::color_text, Op::DeskColor),
]);
rows.extend(wall::link::rows());
rows.extend(wall::lock::rows());
    rows.extend(live::rows());
    rows
}

fn about_rows() -> Vec<Row> {
    let head = |s: &str| Row::Header(s.into());
    let reg = |n| sys::string(HKEY_LOCAL_MACHINE, NT, n).unwrap_or_default();
    let build: u32 = reg("CurrentBuild").parse().unwrap_or(0);
    let mut mem: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    mem.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    let ram = if unsafe { GlobalMemoryStatusEx(&mut mem) } != 0 { gb(mem.ullTotalPhys) } else { "?".into() };
    let cpu = cpu_text(&cpu_name(), cpu_cores(), logical_processors());
    let mut rows = vec![
        head(t!("Устройство", "Device", ja: "デバイス", pt: "Dispositivo", zh: "设备", es: "Dispositivo", de: "Gerät", fr: "Appareil", tr: "Aygıt", tw: "裝置", uk: "Пристрій", ar: "الجهاز", pl: "Urządzenie")),
        Row::Info(t!("Имя компьютера", "Computer name", ja: "コンピューター名", pt: "Nome do computador", zh: "计算机名", es: "Nombre del equipo", de: "Computername", fr: "Nom de l’ordinateur", tr: "Bilgisayar adı", tw: "電腦名稱", uk: "Ім'я комп'ютера", ar: "اسم الكمبيوتر", pl: "Nazwa komputera").into(), overview::pc_name()),
        Row::Info(t!("Процессор", "Processor", ja: "プロセッサ", pt: "Processador", zh: "处理器", es: "Procesador", de: "Prozessor", fr: "Processeur", tr: "İşlemci", tw: "處理器", uk: "Процесор", ar: "المعالج", pl: "Procesor").into(), cpu.clone()),
        Row::Info(t!("Оперативная память", "Memory", ja: "メモリ", pt: "Memória", zh: "内存", es: "Memoria", de: "Arbeitsspeicher", fr: "Mémoire", tr: "Bellek", tw: "記憶體", uk: "Оперативна пам'ять", ar: "الذاكرة", pl: "Pamięć").into(), ram.clone()),
    ];
    rows.extend(about_storage_rows());
    rows.extend([
        head("Windows"),
        Row::Info(t!("Выпуск", "Edition", ar: "الطبعة", ja: "エディション", pt: "Edição", zh: "发行版", es: "Edición", fr: "Édition", tr: "Sürüm", tw: "發行版本", uk: "Випуск", de: "Edition", pl: "Wydanie").into(), os_name(&reg("ProductName"), build)),
        Row::Info(t!("Версия", "Version", ar: "الإصدار", ja: "バージョン", pt: "Versão", zh: "版本", es: "Versión", tr: "Versiyon", tw: "版本", uk: "Версія", fr: "Version", de: "Version", tr: "Sürüm", pl: "Wersja").into(), reg("DisplayVersion")),
        Row::Info(t!("Сборка", "Build", ar: "البنية", ja: "ビルド", pt: "Compilação", zh: "内部版本", es: "Compilación", fr: "Numéro de build", tr: "Derleme", tw: "組建", uk: "Збірка", de: "Build", pl: "Kompilacja").into(), reg("CurrentBuild")),
        head("Fluent Rust"),
        Row::Info(t!("Версия", "Version", ar: "الإصدار", ja: "バージョン", pt: "Versão", zh: "版本", es: "Versión", tr: "Versiyon", tw: "版本", uk: "Версія", fr: "Version", de: "Version", tr: "Sürüm", pl: "Wersja").into(), winrust_version()),
        // About keeps installed version visible; update controls live on the WinRust Updates page.
    ]);
    rows
}

/// The topbar is installed: only it reads the list of displays without a taskbar and exposes its page.
pub(crate) fn topbar_installed() -> bool {
    std::path::PathBuf::from(std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into())).join(r"topbar\topbar.exe").is_file()
}

pub(crate) fn page_visible_with(page: usize, has_topbar: bool) -> bool {
    page != TOPBAR_PAGE || has_topbar
}

pub(crate) fn page_visible(page: usize) -> bool {
    page_visible_with(page, topbar_installed())
}
