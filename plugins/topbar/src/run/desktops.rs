//! Virtual desktop switching, Run dialog launch, and lock-key edge detection.

use super::*;

/// The GUIDs of all virtual desktops, and that of the one in use.
fn stored() -> Option<(Vec<u8>, Vec<u8>)> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RegGetValueW};
    let key = wide(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops");
    let get = |name: &str| -> Option<Vec<u8>> {
        let n = wide(name);
        let mut buf = vec![0u8; 1024];
        let mut len = buf.len() as u32;
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), n.as_ptr(), RRF_RT_REG_BINARY, null_mut(), buf.as_mut_ptr().cast(), &mut len) };
        (r == 0).then(|| { buf.truncate(len as usize); buf })
    };
    Some((get("VirtualDesktopIDs")?, get("CurrentVirtualDesktop")?))
}

fn desktops() -> Option<(usize, usize)> { stored().and_then(|(ids, cur)| index_in(&ids, &cur)) }

/// The virtual desktop in use and the names of all; one when Windows tells none.
pub(crate) fn desktops_named() -> (usize, Vec<String>) {
    let (ids, cur) = stored().unwrap_or_default();
    let name = |(i, id): (usize, &[u8; 16])| crate::popups::custom_desktop_name(id).unwrap_or_else(|| default_desktop_name(i));
    let names: Vec<String> = ids.as_chunks::<16>().0.iter().enumerate().map(name).collect();
    if names.is_empty() { return (0, vec![default_desktop_name(0)]); }
    (index_in(&ids, &cur).map_or(0, |(i, _)| i), names)
}

pub(crate) fn index_in(ids: &[u8], cur: &[u8]) -> Option<(usize, usize)> {
    let i = ids.as_chunks::<16>().0.iter().position(|c| c == cur)?;
    Some((i, ids.len() / 16))
}

pub(crate) fn default_desktop_name(index: usize) -> String {
    tf!("Рабочий стол {}", "Desktop {}", ar: "سطح المكتب {}", ja: "デスクトップ {}", pt: "Área de trabalho {}", zh: "桌面 {}", es: "Escritorio {}", de: "Desktop {}", fr: "Bureau {}", tr: "Masaüstü {}", tw: "桌面 {}", ko: "데스크톱 {}", uk: "Робочий стіл {}", pl: "Pulpit {}", index + 1)
}

pub(crate) fn new_desktop_name() -> &'static str { t!("Новый рабочий стол", "New desktop", ar: "سطح مكتب جديد", ja: "新しいデスクトップ", pt: "Nova área de trabalho", zh: "新建桌面", es: "Nuevo escritorio", de: "Neuer Desktop", fr: "Nouveau bureau", tr: "Yeni masaüstü", tw: "新增桌面", ko: "새 데스크톱", uk: "Новий робочий стіл", pl: "Nowy pulpit") }

/// Switches to virtual desktop `target` using Win+Ctrl+Left/Right (if `with_win` is false, Win is already held by the user).
/// shortcut: relies on Windows' own virtual desktop shortcuts being enabled.
pub(super) fn switch_desktop(target: usize, with_win: bool) {
    let Some((cur, count)) = desktops() else { return };
    if target == cur || target >= count { return }
    PREV_DESKTOP.store(cur, Relaxed);
    let key = if target > cur { VK_RIGHT } else { VK_LEFT };
    let tap = |vk: u16, up: bool| key_input(vk, if up { KEYEVENTF_KEYUP } else { 0 }, 0);
    for _ in 0..cur.abs_diff(target) {
        if with_win {
            let seq = [tap(VK_LWIN, false), tap(VK_CONTROL, false), tap(key, false), tap(key, true), tap(VK_CONTROL, true), tap(0xE8, false), tap(0xE8, true), tap(VK_LWIN, true)];
            unsafe { SendInput(seq.len() as u32, seq.as_ptr(), size_of::<INPUT>() as i32) };
        } else {
            let seq = [tap(VK_CONTROL, false), tap(key, false), tap(key, true), tap(VK_CONTROL, true)];
            unsafe { SendInput(seq.len() as u32, seq.as_ptr(), size_of::<INPUT>() as i32) };
        }
    }
}

/// The Task View button's right-click menu while Explorer is the shell (#367, #294): one row per virtual desktop (the
/// current one marked, a click goes there), then a new desktop, closing this one and Task View, through Windows' own
/// shortcuts. Moving a window to another desktop is in Task View itself.
pub(crate) unsafe fn desktops_menu(x: i32) {
    let (cur, count) = desktops().map_or((0, 1), |(c, n)| (c, n.clamp(1, 9)));
    let mut items: Vec<fly::MItem> = (0..count)
        .map(|i| fly::MItem::new(default_desktop_name(i)).on(i == cur))
        .collect();
    items.push(fly::MItem::new(new_desktop_name()).hint("Ctrl+Win+D").sep());
    if count > 1 {
        items.push(fly::MItem::new(t!("Закрыть этот рабочий стол", "Close this desktop", ar: "إغلاق سطح المكتب هذا", ja: "このデスクトップを閉じる", pt: "Fechar esta área de trabalho", zh: "关闭此桌面", es: "Cerrar este escritorio", de: "Diesen Desktop schließen", fr: "Fermer ce bureau", tr: "Bu masaüstünü kapat", tw: "關閉此桌面", ko: "이 데스크톱 닫기", uk: "Закрити цей робочий стіл", pl: "Zamknij ten pulpit")).hint("Ctrl+Win+F4"));
    }
    items.push(fly::MItem::new(t!("Представление задач", "Task View", ar: "عرض المهام", ja: "タスク ビュー", pt: "Visão de Tarefas", zh: "任务视图", es: "Vista de tareas", de: "Aktive Anwendungen", fr: "Affichage des tâches", tr: "Görev Görünümü", tw: "工作檢視", ko: "작업 보기", uk: "Подання завдань", pl: "Widok zadań")).hint("Win+Tab").sep());
    let title = t!("Рабочие столы", "Desktops", ar: "أسطح المكتب", ja: "デスクトップ", pt: "Áreas de trabalho", zh: "桌面", es: "Escritorios", de: "Desktops", fr: "Bureaux", tr: "Masaüstleri", tw: "桌面", ko: "데스크톱", uk: "Робочі столи", pl: "Pulpity");
    let sub = t!("Колесо мыши на кнопке тоже переключает", "The mouse wheel on the button switches too", ar: "عجلة الماوس على الزر تبدّل أيضًا", ja: "ボタン上のホイールでも切り替え", pt: "A roda do mouse no botão também alterna", zh: "在按钮上滚动滚轮也可切换", es: "La rueda del ratón en el botón también cambia", de: "Das Mausrad auf der Schaltfläche wechselt auch", fr: "La molette sur le bouton change aussi de bureau", tr: "Düğme üzerinde fare tekerleği de geçiş yapar", tw: "在按鈕上捲動滾輪也可切換", ko: "버튼 위에서 마우스 휠로도 전환", uk: "Коліщатко миші на кнопці також перемикає", pl: "Kółko myszy na przycisku też przełącza");
    fly::menu(x, Some((null_mut(), "\u{E7C4}", title.to_string(), sub.to_string())), items, move |i| match i {
        i if i < count => step_desktops(i as isize - cur as isize),
        i if i == count => keys(&[VK_CONTROL, VK_LWIN, b'D' as u16]),
        i if i == count + 1 && count > 1 => keys(&[VK_CONTROL, VK_LWIN, VK_F4]),
        _ if fluent() => toggle_task_grid(),
        _ => keys(&[VK_LWIN, VK_TAB]),
    });
}

/// Moves `by` virtual desktops to the right (left when negative) with Ctrl+Win+arrow, which needs Explorer.
pub(crate) unsafe fn step_desktops(by: isize) {
    for _ in 0..by.unsigned_abs() {
        keys(&[VK_CONTROL, VK_LWIN, if by > 0 { VK_RIGHT } else { VK_LEFT }]);
    }
}

/// The small "Run" window: what was typed last stands in it, marked. Its own thread: it stays until closed.
pub(crate) fn run_dialog() {
    use i18n::{kit::form::{self, Event, Field, Form}, launch::typed};
    static OPEN: AtomicBool = AtomicBool::new(false);
    crate::shared::spawn(|| unsafe {
        let title = t!("Выполнить", "Run", ar: "تشغيل", ja: "ファイル名を指定して実行", pt: "Executar", zh: "运行", es: "Ejecutar", de: "Ausführen", fr: "Exécuter", tr: "Çalıştır", tw: "執行", ko: "실행", uk: "Виконати", pl: "Uruchom");
        if OPEN.swap(true, Relaxed) {
            SetForegroundWindow(FindWindowW(wide("WinRustForm").as_ptr(), wide(title).as_ptr()));
            return;
        }
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let form = Form {
            title: title.into(),
            wide: 460,
            fields: vec![Field {
                label: t!("Имя программы, папки, документа или веб-адрес", "The name of a program, folder, document or Internet resource", ar: "اسم برنامج أو مجلد أو مستند أو مورد إنترنت", ja: "プログラム、フォルダー、ドキュメント、インターネット リソース名", pt: "Nome de um programa, pasta, documento ou recurso da Internet", zh: "程序、文件夹、文档或 Internet 资源的名称", es: "Nombre de un programa, carpeta, documento o recurso de Internet", de: "Name eines Programms, Ordners, Dokuments oder einer Internetressource", fr: "Nom d'un programme, dossier, document ou ressource Internet", tr: "Program, klasör, belge veya İnternet kaynağının adı", tw: "程式、資料夾、文件或網際網路資源的名稱", ko: "프로그램, 폴더, 문서 또는 인터넷 리소스 이름", uk: "Ім'я програми, папки, документа або вебадреса", pl: "Nazwa programu, folderu, dokumentu lub zasobu internetowego").into(),
                text: typed::history().into_iter().next().unwrap_or_default(),
                browse: Some(t!("Обзор…", "Browse…", ar: "استعراض…", ja: "参照…", pt: "Procurar…", zh: "浏览…", es: "Examinar…", de: "Durchsuchen…", fr: "Parcourir…", tr: "Gözat…", tw: "瀏覽…", ko: "찾아보기…", uk: "Огляд…", pl: "Przeglądaj…").into()),
                ..Field::default()
            }],
            ..Form::default()
        };
        form::run(null_mut(), form, &mut |f, e| {
            match e {
                Event::Shown => {
                    // over the start of the taskbar, where Windows has it
                    let (mut r, mut mi): (RECT, MONITORINFO) = (zeroed(), zeroed());
                    mi.cbSize = size_of::<MONITORINFO>() as u32;
                    if GetWindowRect(f.window, &mut r) != 0 && GetMonitorInfoW(crate::barmon::hmon(), &mut mi) != 0 {
                        SetWindowPos(f.window, null_mut(), mi.rcWork.left + sc(12), mi.rcWork.bottom - (r.bottom - r.top) - sc(12), 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                    }
                    f.ready(!f.values()[0].trim().is_empty());
                }
                Event::Changed => { f.say(""); f.ready(!f.values()[0].trim().is_empty()); }
                Event::Browse(_) => if let Some(p) = winrust_picker::file(f.window, "*.*|*.*|") { f.set(0, &format!("\"{}\"", p.display())); f.focus(0); },
                Event::Ok => {
                    let line = f.values().remove(0);
                    if typed::run(&line) { typed::remember(&line); return true; }
                    f.say(t!("Windows не может это найти. Проверьте имя", "Windows cannot find it. Check the name", ar: "يتعذر على Windows العثور عليه. تحقق من الاسم", ja: "見つかりません。名前を確認してください", pt: "O Windows não encontrou isso. Verifique o nome", zh: "Windows 找不到它。请检查名称", es: "Windows no lo encuentra. Compruebe el nombre", de: "Windows kann es nicht finden. Überprüfen Sie den Namen", fr: "Windows ne le trouve pas. Vérifiez le nom", tr: "Windows bunu bulamıyor. Adı denetleyin", tw: "Windows 找不到它。請檢查名稱", ko: "찾을 수 없습니다. 이름을 확인하세요", uk: "Windows не може це знайти. Перевірте ім'я", pl: "System Windows nie może tego znaleźć. Sprawdź nazwę"));
                }
                _ => {}
            }
            false
        });
        OPEN.store(false, Relaxed);
        if com { windows::Win32::System::Com::CoUninitialize(); }
    });
}

/// Win+R and the Start menu's "Run": rs-launcher's own Run mode when it runs (history, folder completion, the WinRust
/// look), else the small window.
pub(crate) unsafe fn run_box() {
    let h = launcher_hwnd();
    if h.is_null() {
        return run_dialog();
    }
    show_launcher(h, LAUNCHER_RUN);
}

pub(super) fn lock_pressed(held: &AtomicBool, down: bool) -> bool {
    !held.swap(down, Relaxed) && down
}

