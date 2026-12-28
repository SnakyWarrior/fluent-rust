#![allow(unsafe_op_in_unsafe_fn)]
use super::*;

pub(crate) unsafe fn text(h: HWND) -> String {
    let mut b = vec![0u16; (GetWindowTextLengthW(h)+1).clamp(1,32768) as usize];
    let n = GetWindowTextW(h, b.as_mut_ptr(), b.len() as i32);
    String::from_utf16_lossy(&b[..n as usize])
}

pub(crate) unsafe extern "system" fn wnd(h: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    let state = GetWindowLongPtrW(h, GWLP_USERDATA) as *const View;
    if state.is_null() { return DefWindowProcW(h,msg,wp,lp); }
    let v = &*state;
    match msg {
        WM_NCDESTROY => { SetWindowLongPtrW(h, GWLP_USERDATA, 0); }
        WM_CLOSE => { PostMessageW(h, ACTION, IDCANCEL as _, 0); return 0; }
        WM_COMMAND => { PostMessageW(h, ACTION, wp, 0); return 0; }
        WM_SIZE if wp != SIZE_MINIMIZED as usize => { layout(h, v); return 0; }
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let (mut ps, mut r) = (PAINTSTRUCT::default(), RECT::default());
            let dc = BeginPaint(h, &mut ps);
            GetClientRect(h, &mut r);
            kit::buffered(dc, r, |dc| paint::window(h, v, dc, r));
            EndPaint(h, &ps);
            return 0;
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let (bg, card) = kit::grounds();
            let ink = if GetDlgCtrlID(lp as _) == STATUS { pal().dim } else { pal().text };
            return kit::ctl_color(wp as _, ink, match msg { WM_CTLCOLOREDIT => kit::field_fill(bg), WM_CTLCOLORLISTBOX => card, _ => bg });
        }
        WM_DRAWITEM if lp != 0 && wp == LIST as usize => { paint::draw(v, &*(lp as *const DRAWITEMSTRUCT)); return 1; }
        WM_GETMINMAXINFO if lp != 0 => {
            (* (lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x:v.px(660), y:v.px(440) };
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(h,msg,wp,lp)
}

/// The height of the strip with the buttons.
pub(crate) const STRIP: i32 = 64;

pub(crate) unsafe fn layout(h: HWND,v: &View) {
    let mut r = RECT::default();
    GetClientRect(h,&mut r);
    let (width,height)=(r.right*96/v.dpi,r.bottom*96/v.dpi);
    let place = |id,x,y,w,hgt| {
        let c = GetDlgItem(h,id);
        if !c.is_null() { kit::place(c,v.px(x),v.px(y),v.px(w),v.px(hgt)); }
    };
    let button = |id,x,y,w,hgt| {
        let c = GetDlgItem(h,id);
        if !c.is_null() { kit::place_button(c,v.dpi as f32/96.0,v.px(x),v.px(y),v.px(w),v.px(hgt)); }
    };
    button(BACK,12,40,36,32);
    button(UP,50,40,36,32);
    place(LOCATION,94,40,width-326,32);
    place(QUERY,width-220,40,204,32);
    for i in 0..6 { button(PLACE+i,12,84+i*38,156,34); }
    let fields = height-STRIP-48;
    let list = RECT { left:v.px(180), top:v.px(84), right:v.px(width-16), bottom:v.px(fields-24) };
    v.card.set(list);
    kit::place(GetDlgItem(h,LIST),list.left+v.px(4),list.top+v.px(4),list.right-list.left-v.px(8),list.bottom-list.top-v.px(8));
    place(STATUS,180,fields-20,width-196,18);
    let types = if v.mode==Mode::Folder { 0 } else { 218 };
    place(NAME,16,fields+4,width-32-types,32);
    place(TYPES,width-222,fields+4,206,300);
    let strip = height-STRIP+16;
    button(NATIVE,16,strip,150,32);
    button(NEW,16,strip,150,32);
    button(IDOK,width-264,strip,120,32);
    button(IDCANCEL,width-136,strip,120,32);
    InvalidateRect(h,null(),0);
}

pub(crate) unsafe fn controls(h: HWND,v:&View, filters:&[(&str,&str)], external: bool) -> bool {
    use kit::{Kind, button, child, edit};
    let body = v.fonts.body;
    let mut ok = true;
    let mut made = |c: HWND| { ok &= !c.is_null(); c };
    made(button(h,Kind::Flat,"\u{E72B}\t",BACK,body));
    made(button(h,Kind::Flat,"\u{E74A}\t",UP,body));
    made(edit(h,"",0,LOCATION,body));
    let query = made(edit(h,"",0,QUERY,body));
    let search=t!("Поиск","Search", ar: "البحث",ja:"検索",pt:"Pesquisar",zh:"搜索", es: "Buscar",tw:"搜尋", uk: "Пошук", de: "Suchen", pl: "Szukaj");
    SendMessageW(query,EM_SETCUEBANNER,1,w(search).as_ptr() as _);
    for (i,(glyph,label)) in [
        ("\u{E80F}",t!("Главная","Home", ar: "الرئيسية",ja:"ホーム",pt:"Início",zh:"主页", es: "Inicio",tw:"首頁", uk: "Головна", de: "Start", pl: "Strona główna")),
        ("\u{E7F4}",t!("Рабочий стол","Desktop", ar: "سطح المكتب",ja:"デスクトップ",pt:"Área de trabalho",zh:"桌面", es: "Escritorio",tw:"桌面", uk: "Робочий стіл", de: "Desktop", pl: "Pulpit")),
        ("\u{E896}",t!("Загрузки","Downloads", ar: "التنزيلات",ja:"ダウンロード",pt:"Downloads",zh:"下载", es: "Descargas",tw:"下載", uk: "Завантаження", de: "Downloads", pl: "Pobrane")),
        ("\u{E8A5}",t!("Документы","Documents", ar: "المستندات",ja:"ドキュメント",pt:"Documentos",zh:"文档", es: "Documentos",tw:"文件", uk: "Документи", de: "Dokumente", pl: "Dokumenty")),
        ("\u{EB9F}",t!("Изображения","Pictures", ar: "الصور",ja:"画像",pt:"Imagens",zh:"图片", es: "Imágenes",tw:"圖片", uk: "Зображення", de: "Bilder", pl: "Obrazy")),
        ("\u{E977}",t!("Этот компьютер","This PC", ar: "هذا الكمبيوتر",ja:"PC",pt:"Este Computador",zh:"此电脑", es: "Este equipo",tw:"本機", uk: "Цей ПК", de: "Dieser PC", pl: "Ten komputer")),
    ].into_iter().enumerate() { made(button(h,Kind::Flat,&format!("{glyph}\t{label}"),PLACE+i as i32,body)); }
    let list=made(child(h,"LISTBOX","",WS_TABSTOP|WS_VSCROLL|(LBS_NODATA|LBS_OWNERDRAWFIXED|LBS_NOINTEGRALHEIGHT|LBS_NOTIFY) as u32,LIST,body));
    SendMessageW(list,LB_SETITEMHEIGHT,0,v.px(34) as _);
    made(child(h,"STATIC","",0x80,STATUS,v.fonts.small)); // SS_NOPREFIX
    let filename=if v.mode==Mode::Folder { t!("Папка","Folder", ar: "مجلد",ja:"フォルダー",pt:"Pasta",zh:"文件夹", es: "Carpeta",tw:"資料夾", uk: "Папка", de: "Ordner", pl: "Folder") }
        else { t!("Имя файла","File name", ar: "اسم الملف",ja:"ファイル名",pt:"Nome do arquivo",zh:"文件名", es: "Nombre de archivo",tw:"檔案名稱", uk: "Ім'я файлу", de: "Dateiname", pl: "Nazwa pliku") };
    let name=made(edit(h,"",0,NAME,body));
    SendMessageW(name,EM_SETCUEBANNER,1,w(filename).as_ptr() as _);
    let types=made(child(h,"COMBOBOX","",WS_VSCROLL|WS_TABSTOP|CBS_DROPDOWNLIST as u32,TYPES,body));
    kit::dress_combo(types,v.px(32));
    for &(label,_) in filters { SendMessageW(types,CB_ADDSTRING,0,w(label).as_ptr() as _); }
    SendMessageW(types,CB_SETCURSEL,0,0);
    if v.mode==Mode::Folder { ShowWindow(types,SW_HIDE); }
    let accept=match v.mode {
        Mode::Open=>t!("Открыть","Open", ar: "فتح",ja:"開く",pt:"Abrir",zh:"打开", es: "Abrir",tw:"開啟", uk: "Відкрити", de: "Öffnen", pl: "Otwórz"),
        Mode::Save=>t!("Сохранить","Save", ar: "حفظ",ja:"保存",pt:"Salvar",zh:"保存", es: "Guardar",tw:"儲存", uk: "Зберегти", de: "Speichern", pl: "Zapisz"),
        Mode::Folder=>t!("Выбрать папку","Select folder", ar: "تحديد مجلد",ja:"フォルダーの選択",pt:"Selecionar pasta",zh:"选择文件夹", es: "Seleccionar carpeta",tw:"選取資料夾", uk: "Вибрати папку", de: "Ordner auswählen", pl: "Wybierz folder"),
    };
    made(button(h,Kind::Accent,accept,IDOK,body));
    made(button(h,Kind::Plain,t!("Отмена","Cancel", ar: "إلغاء الأمر",ja:"キャンセル",pt:"Cancelar",zh:"取消", es: "Cancelar",tw:"取消", uk: "Скасувати", de: "Abbrechen", pl: "Anuluj"),IDCANCEL,body));
    // the window of another program can be given back to it; ours has only this one
    if external { made(button(h,Kind::Plain,t!("Диалог Windows","Windows dialog", ar: "مربع حوار Windows",ja:"Windows ダイアログ",pt:"Diálogo do Windows",zh:"Windows 对话框", es: "Diálogo de Windows",tw:"Windows 對話方塊", uk: "Діалог Windows", de: "Windows-Dialog", pl: "Okno systemu Windows"),NATIVE,body)); }
    else if v.mode!=Mode::Open { made(button(h,Kind::Plain,t!("Новая папка","New folder", ar: "مجلد جديد",ja:"新しいフォルダー",pt:"Nova pasta",zh:"新建文件夹", es: "Nueva carpeta",tw:"新增資料夾", uk: "Нова папка", de: "Neuer Ordner", pl: "Nowy folder"),NEW,body)); }
    if !style().light() { SetWindowTheme(list,windows_sys::core::w!("DarkMode_Explorer"),null()); }
    layout(h,v);
    ok
}

pub(crate) fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\"))
}

pub(crate) fn place(index: i32) -> PathBuf {
    use windows_sys::Win32::UI::Shell::*;
    let id = match index { 1=>FOLDERID_Desktop,2=>FOLDERID_Downloads,3=>FOLDERID_Documents,4=>FOLDERID_Pictures,5=>return PathBuf::from(listing::DRIVES),_=>return home() };
    known_folder(&id).unwrap_or_else(home)
}

// The common dialog can display just the profile name or a known folder,
// including when Vivaldi opens its file chooser at the user's home directory.
// Resolve only explicit filesystem locations, never an arbitrary relative path.
pub fn named_folder(label: &str) -> Option<PathBuf> {
    use windows_sys::Win32::UI::Shell::*;
    if label.is_empty() || label.contains(['\\','/',':']) { return None; }
    if let Some(profile)=std::env::var_os("USERPROFILE").map(PathBuf::from)
        && profile.file_name().is_some_and(|name|name.eq_ignore_ascii_case(label)) {
        return Some(profile);
    }
    [("Desktop",FOLDERID_Desktop),("Downloads",FOLDERID_Downloads),("Documents",FOLDERID_Documents),
     ("Pictures",FOLDERID_Pictures),("Music",FOLDERID_Music),("Videos",FOLDERID_Videos)]
        .iter().find(|(name,_)|name.eq_ignore_ascii_case(label)).and_then(|(_,id)|known_folder(id))
}

pub(crate) fn known_folder(id: &windows_sys::core::GUID) -> Option<PathBuf> {
    use windows_sys::Win32::{System::Com::CoTaskMemFree,UI::Shell::*};
    unsafe {
        let mut ptr=null_mut();
        if SHGetKnownFolderPath(id,KF_FLAG_DONT_VERIFY as u32,null_mut(),&mut ptr)<0 || ptr.is_null() { return None; }
        let mut len=0;
        while *ptr.add(len)!=0 { len+=1; }
        let path=PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(ptr,len)));
        CoTaskMemFree(ptr as _);
        Some(path)
    }
}

pub(crate) unsafe fn refresh(h: HWND,v:&View,filters:&[(&str,&str)]) {
    let query=text(GetDlgItem(h,QUERY)).to_lowercase();
    let index=SendDlgItemMessageW(h,TYPES,CB_GETCURSEL,0,0) as usize;
    let mask=filters.get(index).map_or("*.*",|pair|pair.1);
    let mut visible=v.visible.borrow_mut();
    visible.clear();
    for (i,row) in v.rows.borrow().iter().enumerate() {
        if (row.dir || v.mode!=Mode::Folder && listing::matches(&row.name,mask)) && (query.is_empty() || row.name.to_lowercase().contains(&query)) { visible.push(i); }
    }
    let count=visible.len();
    drop(visible);
    let list=GetDlgItem(h,LIST);
    SendMessageW(list,LB_SETCURSEL,usize::MAX,0);
    SendMessageW(list,LB_SETCOUNT,count,0);
    InvalidateRect(list,null(),1);
    SetDlgItemTextW(h,STATUS,w(&format!("{}  ·  {count}",t!("Элементы","Items", ar: "العناصر",ja:"項目",pt:"Itens",zh:"项目", es: "Elementos",tw:"項目", uk: "Елементи", de: "Elemente", pl: "Elementy"))).as_ptr());
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PickerKey { Up, Refresh, Address, Search }

pub(crate) fn picker_shortcut(table: &winrust_common::shortcuts::Table, vk: u32, mods: u32, on_list: bool) -> Option<PickerKey> {
    use winrust_common::shortcuts::{Action, MOD_ALT, MOD_CONTROL, MOD_WIN};
    let allow_in_edit = mods & (MOD_CONTROL | MOD_ALT | MOD_WIN) != 0 || matches!(vk, 0x70..=0x87);
    if on_list && table[Action::ExplorerParent as usize].matches(mods, vk) {
        return Some(PickerKey::Up);
    }
    if (on_list || allow_in_edit) && table[Action::ExplorerRefresh as usize].matches(mods, vk) {
        return Some(PickerKey::Refresh);
    }
    if (on_list || allow_in_edit) && table[Action::ExplorerAddress as usize].matches(mods, vk) {
        return Some(PickerKey::Address);
    }
    if (on_list || allow_in_edit) && table[Action::ExplorerSearch as usize].matches(mods, vk) {
        return Some(PickerKey::Search);
    }
    None
}

