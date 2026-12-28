//! Desktop background right-click menu.
use crate::*;
use super::{icons_hidden, set_desktop_label_size, set_desktop_scale, set_icons_hidden, toggle_bin_hidden, desktop_menu_theme, DESKTOP_SIZES, LABEL_SIZES};

/// "Show the full Windows menu on right-click" replaces WinRust's background menu with Windows'
/// on the desktop (#2584) and on right-clicked real folders (#2882); the 3-lines toolbar button
/// (`!from_right_click`) always opens WinRust's own folder settings menu.
fn use_shell_bg(desktop: bool, full_menu: bool, from_right_click: bool, real_dir: bool) -> bool {
    if desktop { full_menu } else { full_menu && from_right_click && real_dir }
}

/// True when `dir` is a real filesystem directory (not This PC, search results, Recycle Bin, ZIP archive, or MTP device).
fn is_real_folder_bg(dir: &Path, searching: bool) -> bool {
    !searching && !no_folder(dir) && !is_bin(dir) && zipx::split_zip(dir).is_none()
        && !sh::is_portable(&dir.to_path_buf()) && dir.is_absolute() && dir.is_dir()
}

/// Opens Windows' native background Shell context menu (desktop or real directory) and handles WinRust actions.
/// Returns `true` if the Shell menu ran, or `false` if busy/refused so the caller falls back to WinRust's menu.
#[allow(unsafe_op_in_unsafe_fn)]
unsafe fn try_shell_bg(h: HWND, dir: &Path, desktop: bool, at: Option<POINT>) -> bool {
    if sh::is_busy() { return false; }
    let extra = [(MENU_BG_FULL, full_menu_label())];
    let picked = if desktop { sh::show(h, &[], &extra, at, false) } else { sh::show_folder_bg(h, dir, &extra, at) };
    match picked {
        Ok(sh::MenuChoice::Custom(id)) if id == MENU_BG_FULL => flip_marker(&full_menu_marker()),
        Ok(sh::MenuChoice::Custom(id)) if id == MENU_PROPERTIES => properties(&dir.to_path_buf()),
        Ok(sh::MenuChoice::Paste) => { paste(h, &dir.to_path_buf()); reload(h); }
        Ok(sh::MenuChoice::Shell { mutates }) if !desktop => {
            if mutates { record_unsupported(); }
            reload(h);
        }
        Ok(_) => {}
        Err(_) => return false,
    }
    true
}

/// Right click on empty space: the folder's own menu.
#[allow(unsafe_op_in_unsafe_fn)]
pub(crate) unsafe fn bg_menu(h: HWND, at: Option<POINT>) {
    let dir = cur_dir();
    let short = at.is_none() && !desk() && ui::win11::enabled(); // the command bar's "…"
    if this_pc(&dir) {
        if short { return pc_more_menu(h, &dir); }
        let menu = CreatePopupMenu();
        menu::item(menu, 1, "\u{E72C}", t!("Обновить", "Refresh", ar: "التحديث", ja: "最新の情報に更新", pt: "Atualizar", zh: "刷新", es: "Actualizar", de: "Aktualisieren", fr: "Actualiser", tr: "Yenile", tw: "重新整理", uk: "Оновити", pl: "Odśwież"), false);
        let views = CreatePopupMenu();
        viewmode::append(views);
        menu::submenu(menu, "\u{E890}", viewmode::title(), views);
        start_dir::append(menu, &dir);
        match menu::track(h, menu) as usize {
            0 => {}
            1 => { ui::nav_refresh(); reload_kept(h); }
            id if id >= ownstyle::FIRST => ownstyle::pick(h, id),
            id if (start_dir::FIRST..=start_dir::LAST).contains(&id) => start_dir::pick(h, id, &dir),
            id => viewmode::pick(h, id),
        }
        return;
    }
    let real_dir = is_real_folder_bg(&dir, ui::searching());
    let from_right_click = at.is_some();
    if use_shell_bg(desk(), full_menu_marker().exists(), from_right_click, real_dir) && try_shell_bg(h, &dir, desk(), at) {
        return;
    }
    let menu_at = at.or_else(|| { let mut pt = POINT::default(); GetCursorPos(&mut pt); Some(pt) });
    let mut m = CreatePopupMenu();
    let mut layouts_menu = layouts::Menu::default();
    let mut apps = super::app_menu::Menu::default();
    // One row per family: two kinds of "new", five ways to open a terminal here, six switches of how the desktop looks.
    // A column of nineteen equal rows is read from the top every time; each family is a submenu now.
    let disk = env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join(r"winrust-disk\wiztree.exe")).filter(|p| p.is_file());
    let paste_lbl = t!("Вставить", "Paste", ar: "لصق", ja: "貼り付け", pt: "Colar", zh: "粘贴", es: "Pegar", de: "Einfügen", fr: "Coller", tr: "Yapıştır", tw: "貼上", uk: "Вставити", pl: "Wklej");
    let new = CreatePopupMenu();
    let choices = newfile::populate(new);
    menu::submenu(m, "\u{E710}", new_label(), new);
    // Nothing usable on the clipboard: omit the paste rows instead of leaving dead grey entries at the top.
    if sh::can_paste() { menu::item(m, 3, "\u{E77F}", paste_lbl, false); }
    // Explorer's "Paste shortcut": a .lnk to each copied file or folder, right under Paste
    if sh::can_paste_link() && !in_zip() { menu::item(m, 48, "\u{E71B}", paste_shortcut_label(), false); }
    super::undo::menu::append(m);
    let lead = GetMenuItemCount(m);
    if !desk() {
        super::rows::terminal(m);
        menu::sep(m);
    }
    if !desk() {
        // Windows 11's own order: how the folder looks comes first, and what only WinRust has is in a submenu of its own
        let modern = ui::win11::enabled();
        let lead = GetMenuItemCount(m);
        let (opts, groups) = if modern { (CreatePopupMenu(), CreatePopupMenu()) } else { (m, m) };
        let sort = ui::build_sort_menu();
        menu::sep(sort);
        menu::item(sort, 14, "\u{E8B7}", t!("Папки сверху", "Folders first", ar: "المجلدات أولًا", ja: "フォルダーを先頭に表示", pt: "Pastas primeiro", zh: "文件夹优先", es: "Carpetas primero", de: "Ordner zuerst", fr: "Dossiers en premier", tr: "Önce klasörler", tw: "資料夾優先", uk: "Теки зверху", pl: "Najpierw foldery"), !mixed_marker().exists());
        if !ui::searching() && !this_pc(&cur_dir()) {
            menu::item(sort, 65, "\u{E8B3}", t!("Так во всех папках", "Use this order in all folders", ar: "استخدام هذا الترتيب في كل المجلدات", ja: "すべてのフォルダーに適用", pt: "Usar esta ordem em todas as pastas", zh: "应用到所有文件夹", cs: "Použít ve všech složkách", es: "Usar este orden en todas las carpetas", de: "Diese Sortierung für alle Ordner", fr: "Utiliser ce tri dans tous les dossiers", tr: "Tüm klasörlerde bu sıralamayı kullan", tw: "套用到所有資料夾", ko: "모든 폴더에 적용", uk: "Так в усіх теках", pl: "Użyj tej kolejności we wszystkich folderach"), false);
        }
        let views = CreatePopupMenu();
        viewmode::append(views);
        menu::submenu(m, "\u{E890}", viewmode::title(), views);
        menu::submenu(m, "\u{E8CB}", t!("Сортировка", "Sort by", ar: "فرز حسب", ja: "並べ替え", pt: "Classificar por", zh: "排序方式", es: "Ordenar por", de: "Sortieren nach", fr: "Trier par", tr: "Sırala", tw: "排序方式", uk: "Сортування", pl: "Sortuj według"), sort);
        selmenu::append(opts);
        menu::item(opts, 15, "\u{E91B}", t!("Предпросмотр при наведении", "Preview on hover", ar: "معاينة عند التمرير", ja: "ポイントしてプレビュー", pt: "Pré-visualizar ao passar o mouse", zh: "悬停预览", es: "Vista previa al pasar el ratón", de: "Vorschau beim Zeigen", fr: "Aperçu au survol", tr: "Üzerine gelince önizle", tw: "滑鼠游標停留時預覽", uk: "Попередній перегляд при наведенні", pl: "Podgląd po najechaniu"), !preview::is_off());
        // the same switch as Ctrl+H, here because nobody finds the shortcut (#264)
        menu::item(opts, 16, "\u{E7B3}", t!("Скрытые элементы", "Hidden items", ar: "العناصر المخفية", ja: "隠しファイル", pt: "Itens ocultos", zh: "隐藏的项目", es: "Elementos ocultos", de: "Ausgeblendete Elemente", fr: "Éléments masqués", tr: "Gizli öğeler", tw: "隱藏的項目", uk: "Приховані елементи", pl: "Ukryte elementy"), SHOW_HIDDEN.load(Relaxed));
        if SHOW_HIDDEN.load(Relaxed) {
            menu::item(opts, 66, "\u{E72E}", t!("Защищённые системные файлы", "Protected operating system files", ar: "ملفات نظام التشغيل المحمية", ja: "保護されたオペレーティング システム ファイル", pt: "Arquivos protegidos do sistema operacional", zh: "受保护的操作系统文件", cs: "Chráněné soubory operačního systému", es: "Archivos protegidos del sistema operativo", de: "Geschützte Systemdateien", fr: "Fichiers protégés du système d’exploitation", tr: "Korunan işletim sistemi dosyaları", tw: "受保護的作業系統檔案", ko: "보호된 운영 체제 파일", uk: "Захищені системні файли", pl: "Chronione pliki systemu operacyjnego"), SHOW_SYSTEM.load(Relaxed));
        }
        group_rows(groups);
        menu::item(opts, 32, "\u{E737}", t!("Все папки в одном окне", "All folders in one window", ar: "كل المجلدات في نافذة واحدة", ja: "すべてのフォルダーを 1 つのウィンドウで", pt: "Todas as pastas em uma janela", zh: "所有文件夹使用同一窗口", es: "Todas las carpetas en una ventana", de: "Alle Ordner in einem Fenster", fr: "Tous les dossiers dans une seule fenêtre", tr: "Tüm klasörler tek pencerede", tw: "所有資料夾使用同一視窗", uk: "Усі теки в одному вікні", pl: "Wszystkie foldery w jednym oknie"), single_marker().exists());
        start_dir::append(opts, &cur_dir());
        smart::add_menu(opts);
        if !smart::enabled() {
            menu::item(opts, 47, "\u{E9D9}", t!("Автовычисление размеров папок", "Auto-calculate folder sizes", ar: "حساب أحجام المجلدات تلقائيًا", ja: "フォルダーサイズを自動計算", pt: "Calcular tamanho das pastas automaticamente", zh: "自动计算文件夹大小", es: "Calcular tamaño de carpetas automáticamente", de: "Ordnergrößen automatisch berechnen", fr: "Calculer automatiquement la taille des dossiers", tr: "Klasör boyutlarını otomatik hesapla", tw: "自動計算資料夾大小", ko: "폴더 크기 자동 계산", cs: "Automaticky počítat velikost složek", uk: "Автоматично обчислювати розміри тек"), auto_sizes_marker().exists());
        }
        menu::item(opts, 49, "\u{E8B7}", t!("Открывать .zip файлы приложением по умолчанию", "Open .zip files with the default app", ar: "فتح ملفات .zip بالتطبيق الافتراضي", ja: ".zip ファイルを既定のアプリで開く", pt: "Abrir arquivos .zip com o aplicativo padrão", zh: "使用默认应用打开 .zip 文件", cs: "Otevírat soubory .zip ve výchozí aplikaci", es: "Abrir archivos .zip con la aplicación predeterminada", de: ".zip-Dateien mit der Standard-App öffnen", fr: "Ouvrir les fichiers .zip avec l’application par défaut", tr: ".zip dosyalarını varsayılan uygulamayla aç", tw: "使用預設應用程式開啟 .zip 檔案", ko: "기본 앱으로 .zip 파일 열기", uk: "Відкривати .zip файли програмою за замовчуванням", pl: "Otwieraj pliki .zip w domyślnej aplikacji"), zip_default_app());
        menu::item(opts, 63, "\u{E74D}", ask_delete::label(), ask_delete::on());
        menu::item(opts, 57, "\u{E712}", full_menu_label(), full_menu_marker().exists());
        if modern {
            group_menu(m, groups);
            menu::sep(m);
            menu::to_end(m, lead);
        } else {
            menu::sep(m);
        }
        if can_calc_folder_sizes(&cur_dir()) && ST.with_borrow(|st| st.rows.iter().chain(st.hidden.iter().flatten()).any(|r| r.dir && !r.hdr)) {
            menu::item(m, 46, "\u{E9D9}", calc_all_sizes_label(), false);
        }
        menu::item(m, 4, "\u{E72C}", t!("Обновить", "Refresh", ar: "التحديث", ja: "最新の情報に更新", pt: "Atualizar", zh: "刷新", es: "Actualizar", de: "Aktualisieren", fr: "Actualiser", tr: "Yenile", tw: "重新整理", uk: "Оновити", pl: "Odśwież"), false);
        if disk.is_some() { menu::item(m, 6, "\u{EDA2}", t!("Занятое место (Fluent Disk)", "Disk usage (Fluent Disk)", ar: "استخدام القرص (Fluent Disk)", ja: "ディスク使用量 (Fluent Disk)", pt: "Uso do disco (Fluent Disk)", zh: "磁盘占用（Fluent Disk）", es: "Uso del disco (Fluent Disk)", de: "Speicherbelegung (Fluent Disk)", fr: "Utilisation du disque (Fluent Disk)", tr: "Disk kullanımı (Fluent Disk)", tw: "磁碟使用量（Fluent Disk）", uk: "Зайняте місце (Fluent Disk)", pl: "Użycie dysku (Fluent Disk)"), false); }
        menu::item(m, 5, "\u{E946}", t!("Свойства", "Properties", ar: "خصائص", ja: "プロパティ", pt: "Propriedades", zh: "属性", es: "Propiedades", de: "Eigenschaften", fr: "Propriétés", tr: "Özellikler", tw: "內容", uk: "Властивості", pl: "Właściwości"), false);
        if modern {
            if short { DestroyMenu(m); m = more_menu(opts, Some(&dir)); } else { menu::submenu(m, "\u{E713}", options_label(), opts); menu::sep(m); }
        }
        if real_dir && !short { menu::item(m, MENU_MORE as usize, "\u{E712}", more_label(), false); }
    } else {
        super::rows::append(m, lead, &mut layouts_menu, &mut apps, disk.is_some());
    }
    let id = menu::track_at(h, m, at);
    if apps.run(h, id) || choices.run_at(h, id, at) { return; }
    if network_run(h, id as usize) { return; }
    let dir = cur_dir();
    match id {
        90 | 91 | 1000.. if desk() => return layouts_menu.run(h, id),
        69 if desk() => {
            if desk::autosort::enabled() { desk::autosort::disable(); return; }
            let list = ST.with_borrow(|st| st.list);
            let before = desk::snapshot(list).0;
            if !layouts::before_arrange(h) { return; }
            let rule = desk::autosort::enable();
            SORT_COL.store(rule.col, Relaxed);
            SORT_ASC.store(rule.asc, Relaxed);
            reload(h);
            let after = desk::snapshot(list).0;
            super::undo::record_layout(before, after);
            return;
        }
        7 => return set_icons_hidden(!icons_hidden()), // the list is still filled: no reload (#267)
        601..=607 if !desk() => return smart::command(h, id as usize),
        46 => { calc_dir_folder_sizes(h, false, None); return; }
        47 => {
            flip_marker(&auto_sizes_marker());
            if auto_sizes_marker().exists() {
                maybe_auto_calc_folder_sizes(h, &dir);
            } else {
                cancel_dir_sizes();
            }
            return;
        }
        45 => toggle_bin_hidden(), // the reload below adds or removes the Recycle Bin row (#1073)
        68 => toggle_sysicons(), // the reload below adds or removes the system rows
56 => { fences::create(h, Some(at)); return; } // a new fence next to the pointer
        _ if (viewmode::FIRST..=viewmode::CHECKS).contains(&(id as usize)) => return viewmode::pick(h, id as usize),
        _ if (selmenu::ALL..=selmenu::INVERT).contains(&(id as usize)) => return selmenu::pick(id as usize),
        _ if (ownstyle::FIRST..=ownstyle::LAST).contains(&(id as usize)) => return ownstyle::pick(h, id as usize),
        _ if (start_dir::FIRST..=start_dir::LAST).contains(&(id as usize)) => return start_dir::pick(h, id as usize, &dir),
        44 => return flip_marker(&desktop_menu_theme()),
        49 => return flip_marker(&zip_default_marker()),
        63 => return ask_delete::flip(),
        57 => return flip_marker(&full_menu_marker()),
        64 => return switch_folder_program(h),
        16 => toggle_show_hidden(), // the reload below lists them
        66 => toggle_show_system(),
        17 => open_cmd(&dir),
        33 | 34 => return open_admin(h, &dir, id == 34),
        35 => return winrust_common::settings::open("ms-settings:display"),
        36 => return winrust_common::settings::open("ms-settings:personalization"),
        20..=23 | 30 | 31 if !desk() && ui::searching() => { // the hits in place: a reload would close the search
            let (col, asc) = if id < 30 { (id as usize - 20, SORT_ASC.load(Relaxed)) } else { (SORT_COL.load(Relaxed), id == 30) };
            return sort_column(h, ST.with_borrow(|st| st.list), col, asc);
        }
        20..=23 => { SORT_COL.store(id as usize - 20, Relaxed); folders::remember_sort(h, &dir); } // the reload below sorts again
        30 | 31 => { SORT_ASC.store(id == 30, Relaxed); folders::remember_sort(h, &dir); }
        65 => folders::sort_everywhere(h),
        13 => flip_group(&dir, Group::Date),
        58 => flip_group(&dir, Group::Type),
        14 => flip_marker(&mixed_marker()),
        15 => { flip_marker(&preview::off_marker()); preview::reset_off_cache(); }
        18 => open_term(h, &dir),
        19 => open_code(h, std::slice::from_ref(&dir)),
        32 => flip_marker(&single_marker()),
        40..=43 => set_desktop_scale(DESKTOP_SIZES[id as usize - 40]), // keep saved icon positions, mapped to the new grid
        60..=62 if desk() => set_desktop_label_size(LABEL_SIZES[id as usize - 60]),
        67 if desk() => return super::shadow::toggle(h, ST.with_borrow(|st| st.list)),
        8..=12 => { // the saved cells are dropped: reload lays every icon out again, down the columns in sort order
            let list = ST.with_borrow(|st| st.list);
            let before = desk::snapshot(list).0;
            if !layouts::before_arrange(h) { return; }
            if let Some(col) = listing::desk_sort_col(id) { SORT_COL.store(col, Relaxed); SORT_ASC.store(true, Relaxed); }
            desk::autosort::note_sort(listing::desk_sort_col(id), true);
            reload(h);
            let after = desk::snapshot(list).0;
            super::undo::record_layout(before, after);
            return;
        }
        6 => { // wiztree takes the drive letter and asks for admin rights itself
            let drive: String = dir.to_string_lossy().chars().take(2).collect();
            if let Some(exe) = disk { let _ = std::process::Command::new(exe).arg(drive).spawn(); }
        }
        3 => return paste_here(h, &dir),
        48 => {
            let made = paste_shortcuts(h, &dir);
            reload(h);
            if !desk() && !made.is_empty() { select_paths(&made); }
            return;
        }
        28 => return undo_last(h),
        29 => return redo_last(h),
        5 => properties(&dir),
        id if id == MENU_MORE as i32 && (desk() || real_dir) => {
            try_shell_bg(h, &dir, desk(), menu_at);
            return;
        }
        _ => {}
    }
    if id != 0 { reload_kept(h); }
    if id == 23 && !desk() { calc_dir_folder_sizes(h, true, None); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_windows_menu_applies_to_desktop_and_right_clicked_real_folders() {
        // Desktop background (#2584): follows full_menu regardless of click source or real_dir.
        assert!(use_shell_bg(true, true, true, true));
        assert!(use_shell_bg(true, true, false, false));
        assert!(!use_shell_bg(true, false, true, true));
        assert!(!use_shell_bg(true, false, false, false));
        // Folder background (#2882): requires full_menu, right-click (not 3-lines toolbar button), and a real directory.
        assert!(use_shell_bg(false, true, true, true));
        assert!(!use_shell_bg(false, false, true, true));
        assert!(!use_shell_bg(false, true, false, true)); // 3-lines button keeps WinRust's own folder settings menu
        assert!(!use_shell_bg(false, true, true, false)); // virtual / zip / This PC / search view stays on WinRust's menu
        assert!(!use_shell_bg(false, false, false, false));
    }

    #[test]
    fn real_folder_bg_excludes_virtual_zip_and_search_views() {
        let dir = std::env::temp_dir().join(format!("rx-real-folder-bg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let zip_inner = dir.join("archive.zip").join("sub");
        fs::write(dir.join("archive.zip"), b"PK").unwrap();

        assert!(is_real_folder_bg(&dir, false));
        assert!(!is_real_folder_bg(&dir, true)); // search results view
        assert!(!is_real_folder_bg(Path::new(THIS_PC), false));
        assert!(!is_real_folder_bg(Path::new(BIN), false));
        assert!(!is_real_folder_bg(&zip_inner, false));
        assert!(!is_real_folder_bg(&PathBuf::from(sh::PORTABLE).join("Phone"), false));
        assert!(!is_real_folder_bg(&dir.join("missing"), false));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bg_menu_ids_are_disjoint_from_viewmode_and_ownstyle() {
        let bg_ids: &[usize] = &[
            1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19,
            20, 21, 22, 23, 30, 31, 32, 33, 34, 35, 36, 40, 41, 42, 43, 44,
            45, 46, 47, 48, 49, 57, 58, 60, 61, 62, 63, 64, 65, 66, 90, 91,
        ];
        for &id in bg_ids {
            assert!(!(viewmode::FIRST..=viewmode::CHECKS).contains(&id), "bg_menu id {id} collides with viewmode");
            assert!(!(ownstyle::FIRST..=ownstyle::LAST).contains(&id), "bg_menu id {id} collides with ownstyle");
        }
        assert!((viewmode::FIRST..=viewmode::CHECKS).contains(&viewmode::ICONS_ONLY));
        assert!(!(ownstyle::FIRST..=ownstyle::LAST).contains(&viewmode::ICONS_ONLY));
    }
}
