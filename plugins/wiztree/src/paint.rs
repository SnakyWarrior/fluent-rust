//! Drawing the disk map: its cells, and round them a line of text above and below, or the Windows 11 frame (`chrome`).
use crate::{chrome, layout::{APP, OTHER, color, other, page, rgb, squarify}, ui::footer_text, wide};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::GetClientRect};
use winrust_common::{mft::*, style::{self, keep_none, keep_opaque, mix, winui}, t, tf};

pub(crate) unsafe fn paint(hwnd: HWND) {
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(hwnd, &mut ps);
        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rc);
        let (w, h) = (rc.right, rc.bottom);
        let mem = CreateCompatibleDC(dc);
        let bmp = CreateCompatibleBitmap(dc, w, h);
        let old = SelectObject(mem, bmp);
        APP.with_borrow_mut(|a| {
            let k = a.dpi as f64 / 96.0;
            let ((top, bot), new) = (a.bars(), chrome::on());
            keep_none();
            let fill = |r: &RECT, c: u32| {
                let b = CreateSolidBrush(c);
                FillRect(mem, r, b);
                DeleteObject(b as _);
            };
            let pal = style::pal();
            fill(&rc, pal.bg);
            SelectObject(mem, a.font as _);
            SetBkMode(mem, TRANSPARENT as _);
            let text = |s: &str, mut r: RECT, c: u32, fmt: u32| {
                SetTextColor(mem, c);
                let t = wide(s);
                DrawTextW(mem, t.as_ptr(), -1, &mut r, fmt);
            };
            let one = DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX;
            a.cells.clear();
            let mut bytes = None;
            let mut head = format!("{}:", a.drive);
            let mut foot = a.status.clone();
            if let Some(t) = &a.tree {
                head = path_of(&t.recs, a.cur, a.drive).0;
                let view = a.page.get_or_insert_with(|| page(t, a.cur, a.offset));
                let label = other(view.count);
                let pad = if new { 12.0 } else { 8.0 } * k;
                for (id, r) in squarify(&view.items, (pad, top as f64, w as f64 - 2.0 * pad, (h - top - bot) as f64 - pad)) {
                    a.cells.push((RECT { left: r[0] as i32, top: r[1] as i32, right: r[2] as i32, bottom: r[3] as i32 }, id));
                }
                for (n, (c, id)) in a.cells.iter().enumerate() {
                    if RectVisible(dc, c) == 0 {
                        continue; // outside the update region: a hover repaints two cells, not the whole map
                    }
                    let (name, size, tint) = if *id == OTHER {
                        (&label, view.rest, rgb(86, 99, 121))
                    } else {
                        let rec = &t.recs[id];
                        (&rec.name, t.tot[id], color(&rec.name, rec.dir))
                    };
                    let inner = RECT { left: c.left + 1, top: c.top + 1, right: c.right - 1, bottom: c.bottom - 1 };
                    if new {
                        let d = (8.0 * k) as i32;
                        // WinUI's tile: 4 px round, a thin lighter edge, a white one under the pointer
                        let edge = mix(tint, 0xFF_FFFF, if a.hot == Some(n) { 1.0 } else { 0.12 });
                        winui::framed(mem, inner, if a.hot == Some(n) { mix(tint, 0xFF_FFFF, 0.08) } else { tint }, edge, d);
                        keep_opaque(inner, d);
                    } else {
                        fill(&inner, tint);
                    }
                    if a.hot == Some(n) && !new {
                        let b = CreateSolidBrush(rgb(255, 255, 255));
                        FrameRect(mem, &inner, b);
                        DeleteObject(b as _);
                    }
                    if inner.right - inner.left > (70.0 * k) as i32 && inner.bottom - inner.top > (34.0 * k) as i32 {
                        let r = RECT { left: inner.left + 6, top: inner.top + 4, right: inner.right - 4, bottom: inner.bottom - 2 };
                        text(&format!("{}\n{}", name, human(size)), r, rgb(255, 255, 255), DT_LEFT | DT_TOP | DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX);
                    }
                }
                let size = t.tot.get(&a.cur).copied().unwrap_or(0); // ROOT has its total too: no walk on every repaint
                bytes = Some(if a.offset == 0 { size } else { view.items.iter().map(|i| i.1).sum() });
                if a.offset != 0 {
                    let bytes: u64 = view.items.iter().map(|i| i.1).sum();
                    head = format!("{head}    {}    {}", other(t.kids[&a.cur].len() - a.offset), human(bytes));
                } else {
                    head = format!("{head}    {}", human(size));
                }
                let hover = a.hot.and_then(|n| a.cells.get(n)).map(|(_, id)| {
                    if *id == OTHER { format!("{label}    {}", human(view.rest)) }
                    else { format!("{}    {}", path_of(&t.recs, *id, a.drive).0, human(t.tot[id])) }
                });
                foot = footer_text(&a.status, hover, || {
                    use winrust_common::shortcuts::{get, Action};
                    footer_hint(get(Action::DiskUp), get(Action::DiskNextDrive), get(Action::DiskRefresh))
                });
            }
            if new {
                chrome::draw(hwnd, mem, a, (w, h), bytes);
                if a.tree.is_none() {
                    // nothing to show yet: what is being done, in the middle
                    text(&foot, RECT { left: 0, top, right: w, bottom: h - bot }, pal.text, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
                    foot.clear();
                }
                SelectObject(mem, a.font as _);
            } else {
                text(&head, RECT { left: (12.0 * k) as i32, top: 0, right: w - 12, bottom: top }, pal.accent, one);
            }
            text(&foot, RECT { left: (12.0 * k) as i32, top: h - bot, right: w - 12, bottom: h }, pal.dim, one);
        });
        style::show_on_mica(hwnd, dc, mem, rc, style::pal().bg, None);
        SelectObject(mem, old);
        DeleteObject(bmp as _);
        DeleteDC(mem);
        EndPaint(hwnd, &ps);
    }
}

pub(crate) fn footer_hint(up: winrust_common::shortcuts::Shortcut, drive: winrust_common::shortcuts::Shortcut, refresh: winrust_common::shortcuts::Shortcut) -> String {
    let mut parts = vec![
        t!("Щелчок: открыть папку / показать файл    Ctrl+щелчок: открыть в проводнике", "Click: open folder / show file    Ctrl+click: reveal in Explorer", ar: "النقر: فتح المجلد / عرض الملف    Ctrl+النقر: الإظهار في مستكشف الملفات", ja: "クリック: フォルダーを開く / ファイルを表示    Ctrl+クリック: エクスプローラーで開く", pt: "Clique: abrir pasta / mostrar arquivo    Ctrl+clique: abrir no Explorer", zh: "单击：打开文件夹 / 定位文件    Ctrl+单击：在资源管理器中定位", es: "Clic: abrir carpeta / mostrar archivo    Ctrl+clic: mostrar en el Explorador", fr: "Clic\u{00A0}: ouvrir le dossier / afficher le fichier    Ctrl+clic\u{00A0}: afficher dans l’Explorateur", tw: "按一下：開啟資料夾／顯示檔案    Ctrl+按一下：在檔案總管中顯示", uk: "Клік: відкрити теку / показати файл    Ctrl+клік: показати в Провіднику", de: "Klick: Ordner öffnen / Datei anzeigen    Strg+Klick: im Explorer anzeigen", pl: "Kliknięcie: otwórz folder / pokaż plik    Ctrl+kliknięcie: pokaż w Eksploratorze").to_string(),
        if up.is_none() {
            t!("ПКМ: вверх", "Right click: up", ar: "النقر بزر الماوس الأيمن: إلى الأعلى", ja: "右クリック: 上へ", pt: "Botão direito: subir", zh: "右键：上一层", es: "Clic derecho: subir", fr: "Clic droit\u{00A0}: remonter", tw: "右鍵：上一層", uk: "ПКМ: угору", de: "Rechtsklick: nach oben", pl: "Prawy przycisk: w górę").into()
        } else {
            tf!("ПКМ, {}: вверх", "Right click, {}: up", ar: "النقر بزر الماوس الأيمن، {}: إلى الأعلى", ja: "右クリック、{}: 上へ", pt: "Botão direito, {}: subir", zh: "右键、{}：上一层", es: "Clic derecho, {}: subir", fr: "Clic droit, {}\u{00A0}: remonter", tw: "右鍵、{}：上一層", uk: "ПКМ, {}: угору", de: "Rechtsklick, {}: nach oben", pl: "Prawy przycisk, {}: w górę", up.format())
        },
    ];
    if !drive.is_none() {
        parts.push(tf!("{}: диск", "{}: drive", ar: "{}: محرك أقراص", ja: "{}: ドライブ", pt: "{}: unidade", zh: "{}：磁盘", es: "{}: unidad", fr: "{}\u{00A0}: lecteur", tw: "{}：磁碟機", uk: "{}: диск", de: "Laufwerk {}:", pl: "{}: dysk", drive.format()));
    }
    if !refresh.is_none() {
        parts.push(tf!("{}: обновить", "{}: rescan", ar: "{}: إعادة الفحص", ja: "{}: 再スキャン", pt: "{}: examinar", zh: "{}：重新扫描", es: "{}: volver a analizar", fr: "{}\u{00A0}: réanalyser", tw: "{}：重新掃描", uk: "{}: оновити", de: "{}: neu einlesen", pl: "{}: skanuj ponownie", refresh.format()));
    }
    parts.join("    ")
}
