//! The one window for opening a file, saving one and choosing a folder. An Open window of another program can be given back to it.
#![allow(unsafe_op_in_unsafe_fn)]
mod listing;
mod paint;

use std::{cell::{Cell, RefCell}, path::{Path, PathBuf}, ptr::{null, null_mut}};
use windows_sys::Win32::{
    Foundation::*, Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use winrust_common::{kit::{self, Fonts}, style::{pal, style, icon_face}, t};

pub(crate) const READY: u32 = WM_APP+1;
pub(crate) const ACTION: u32 = WM_APP+2;
pub(crate) const UP: i32 = 1000;
pub(crate) const LOCATION: i32 = 1001;
pub(crate) const QUERY: i32 = 1002;
pub(crate) const LIST: i32 = 1003;
pub(crate) const NAME: i32 = 1004;
pub(crate) const TYPES: i32 = 1005;
pub(crate) const STATUS: i32 = 1006;
pub(crate) const NATIVE: i32 = 1007;
pub(crate) const BACK: i32 = 1008;
pub(crate) const PLACE: i32 = 1010;
pub(crate) const NEW: i32 = 1020;
pub(crate) const CLASS: &str = "WinRust.OpenPicker";

pub(crate) fn w(text: &str) -> Vec<u16> { text.encode_utf16().chain(Some(0)).collect() }

#[derive(Debug, PartialEq)]
pub enum Choice {
    File(PathBuf),
    Cancel,
    Windows,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Mode { Open, Save, Folder }

pub(crate) struct View {
    pub(crate) dpi: i32,
    pub(crate) mode: Mode,
    pub(crate) fonts: Fonts,
    pub(crate) glyphs: HFONT,
    /// Where the card under the list stands.
    pub(crate) card: Cell<RECT>,
    pub(crate) rows: RefCell<Vec<listing::Row>>,
    pub(crate) visible: RefCell<Vec<usize>>,
}

impl View {
    fn px(&self, x: i32) -> i32 { (x*self.dpi+48)/96 }
}

impl Drop for View {
    fn drop(&mut self) { unsafe { DeleteObject(self.glyphs); } }
}

mod naming;
use naming::*;
mod window;
pub use window::named_folder;
use window::*;

unsafe fn run(h: HWND,v: &View,folder: PathBuf, name: &str, filters:&[(&str,&str)], host:HWND) -> Choice {
    let Ok(reader)=listing::Reader::new(h as isize) else { return Choice::Windows };
    let control=|id| GetDlgItem(h,id);
    let set=|id,s:&str| { SetDlgItemTextW(h,id,w(s).as_ptr()); };
    let load=|path:PathBuf,accept:bool| {
        if path.as_os_str().is_empty() { return false; }
        set(STATUS,t!("Загрузка…","Loading…", ar: "جارٍ التحميل…",ja:"読み込み中…",pt:"Carregando…",zh:"加载中…", es: "Cargando…",tw:"載入中…", uk: "Завантаження…", de: "Wird geladen…", pl: "Ładowanie…"));
        EnableWindow(control(LIST),0);
        reader.request(path,accept)
    };
    let mut history=Vec::<PathBuf>::new();
    let mut current=PathBuf::new();
    let mut back=false;
    set(NAME,name);
    if !load(folder,false) { return Choice::Windows; }
    if !host.is_null() {
        // A second native Show can arrive while we are creating the controls.
        if IsWindowVisible(host)!=0 {
            let start=std::time::Instant::now();
            if ShowWindowAsync(host,SW_HIDE)==0 { return Choice::Windows; }
            while IsWindowVisible(host)!=0 {
                if start.elapsed().as_millis()>=100 { return Choice::Windows; }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        }
        if IsWindow(host)==0 || SetTimer(h,1,500,None)==0 { return Choice::Windows; }
    }
    ShowWindow(h,SW_SHOWNORMAL);
    SetForegroundWindow(h);
    SetFocus(control(NAME));
    SendMessageW(control(NAME),EM_SETSEL,0,name.rfind('.').map_or(-1,|i|name[..i].encode_utf16().count() as isize));
    let mut m=MSG::default();
    while IsWindow(h)!=0 {
        let result=GetMessageW(&mut m,null_mut(),0,0);
        if result <= 0 {
            if result==0 { PostQuitMessage(m.wParam as i32); return Choice::Windows; }
            return Choice::Cancel;
        }
        if m.hwnd==h && m.message==READY {
            let Some(answer)=reader.next() else { continue };
            EnableWindow(control(LIST),1);
            match answer {
                listing::Result::File(p)=>return Choice::File(p),
                listing::Result::Folder(p,rows)=>{
                    if back { history.pop(); }
                    else if !current.as_os_str().is_empty() && current!=p { history.push(current); }
                    current=p;
                    set(LOCATION,&if current.as_os_str()==listing::DRIVES { String::new() } else { current.to_string_lossy().into_owned() });
                    if v.mode!=Mode::Save { set(NAME,""); }
                    if GetWindowTextLengthW(control(QUERY))>0 { set(QUERY,""); }
                    *v.rows.borrow_mut()=rows;
                    refresh(h,v,filters);
                    EnableWindow(control(BACK),!history.is_empty() as _);
                }
                listing::Result::Failed=>{
                    if current.as_os_str().is_empty() { return Choice::Windows; }
                    set(LOCATION,&current.to_string_lossy());
                    set(STATUS,t!("Файл или папка недоступны","File or folder unavailable", ar: "الملف أو المجلد غير متوفر",ja:"ファイルまたはフォルダーが利用できません",pt:"Arquivo ou pasta indisponível",zh:"文件或文件夹不可用", es: "Archivo o carpeta no disponible",tw:"檔案或資料夾無法使用", uk: "Файл або тека недоступні", de: "Datei oder Ordner nicht verfügbar", pl: "Plik lub folder niedostępny"));
                }
            }
            // a list or button disabled while it had the focus leaves none behind
            if GetFocus().is_null() && GetForegroundWindow()==h { SetFocus(control(LIST)); }
            back=false;
            continue;
        }
        let key=(m.message==WM_KEYDOWN || m.message==WM_SYSKEYDOWN) && (m.hwnd==h || IsChild(h,m.hwnd)!=0);
        let action=if m.message==ACTION && m.hwnd==h {
            Some(((m.wParam & 0xffff) as i32,(m.wParam>>16) as u32))
        } else if key && m.hwnd != control(TYPES) {
            let vk=m.wParam as u32;
            let mods=winrust_common::shortcuts::current_mods();
            let on_list=m.hwnd==control(LIST);
            match m.wParam as u16 {
                VK_ESCAPE=>Some((IDCANCEL,0)),
                VK_RETURN if m.lParam & (1<<30)!=0=>continue,
                VK_RETURN if m.hwnd==control(LOCATION)=>Some((LOCATION,0)),
                VK_RETURN if on_list=>Some((LIST,LBN_DBLCLK)),
                VK_RETURN if matches!(GetDlgCtrlID(m.hwnd),BACK|UP|NATIVE|NEW|IDCANCEL|1010..=1015)=>Some((GetDlgCtrlID(m.hwnd),0)),
                VK_RETURN=>Some((IDOK,0)),
                _=>match picker_shortcut(&winrust_common::shortcuts::snapshot(), vk, mods, on_list) {
                    Some(PickerKey::Up)=>Some((UP,0)),
                    Some(PickerKey::Refresh)=>Some((LOCATION,0)),
                    k @ Some(PickerKey::Address | PickerKey::Search)=>{
                        let c=control(if k==Some(PickerKey::Address) { LOCATION } else { QUERY });
                        SetFocus(c);SendMessageW(c,EM_SETSEL,0,-1);continue;
                    }
                    None=>None,
                },
            }
        } else { None };
        if let Some((id,event))=action {
            let path=match id {
                IDCANCEL=>return Choice::Cancel,
                NATIVE=>return Choice::Windows,
                QUERY if event==EN_CHANGE => { refresh(h,v,filters);continue; }
                TYPES if event==CBN_SELCHANGE => { refresh(h,v,filters);continue; }
                LIST if event==LBN_SELCHANGE || event==LBN_DBLCLK=>{
                    let idx=SendMessageW(control(LIST),LB_GETCURSEL,0,0) as usize;
                    let Some(&i)=v.visible.borrow().get(idx) else { continue };
                    let (p,dir)=(current.join(&v.rows.borrow()[i].name),v.rows.borrow()[i].dir);
                    if event==LBN_SELCHANGE {
                        if v.mode!=Mode::Save || !dir { set(NAME,&v.rows.borrow()[i].name); }
                        continue;
                    }
                    if v.mode==Mode::Save && !dir { PostMessageW(h,ACTION,IDOK as _,0);continue; } // its name stands in the field since the first click
                    Some((p,true))
                }
                BACK=>history.last().cloned().map(|p|(p,false)),
                UP if current.as_os_str()==listing::DRIVES=>None,
                UP=>Some((current.parent().map_or_else(||PathBuf::from(listing::DRIVES),Path::to_owned),false)),
                NEW=>{
                    match new_folder(&current) {
                        Some(p) if v.mode==Mode::Folder=>Some((p,false)),
                        Some(_)=>Some((current.clone(),false)),
                        None=>{ set(STATUS,t!("Здесь нельзя создать папку","A folder can't be made here", ar: "لا يمكن إنشاء مجلد هنا",ja:"ここにはフォルダーを作成できません",pt:"Não é possível criar uma pasta aqui",zh:"无法在此处创建文件夹", es: "No se puede crear una carpeta aquí",tw:"無法在此建立資料夾", uk: "Тут не можна створити папку", de: "Hier kann kein Ordner erstellt werden", pl: "Nie można tu utworzyć folderu")); None }
                    }
                }
                1010..=1015=>Some((place(id-PLACE),false)),
                LOCATION|IDOK if event==0=>{
                    let value=text(control(if id==IDOK { NAME }else{ LOCATION }));
                    let target=value.trim().trim_matches('"');
                    if id==IDOK && v.mode==Mode::Folder && current.as_os_str()!=listing::DRIVES {
                        // the folder that is open, or the one marked in it
                        let p=if target.is_empty() { current.clone() } else { current.join(target) };
                        if p.is_dir() { return Choice::File(p); }
                    }
                    if target.is_empty() || current.as_os_str().is_empty() { continue; }
                    if id==IDOK && v.mode==Mode::Save && !current.join(target).is_dir() {
                        let index=SendMessageW(control(TYPES),CB_GETCURSEL,0,0) as usize;
                        let p=current.join(with_extension(target,filters.get(index).map_or("",|f|f.1)));
                        let bad=p.file_name().is_none_or(|n|n.to_string_lossy().contains(['<','>',':','"','|','?','*']));
                        if bad || !p.is_absolute() || p.parent().is_none_or(|d|!d.is_dir()) {
                            set(STATUS,t!("Под таким именем сохранить нельзя","It can't be saved under this name", ar: "لا يمكن الحفظ بهذا الاسم",ja:"この名前では保存できません",pt:"Não é possível salvar com esse nome",zh:"无法使用此名称保存", es: "No se puede guardar con ese nombre",tw:"無法以此名稱儲存", uk: "Під таким іменем зберегти не можна", de: "Unter diesem Namen kann nicht gespeichert werden", pl: "Nie można zapisać pod tą nazwą"));
                            continue;
                        }
                        if p.exists() && !replace(h,&p) { continue; }
                        return Choice::File(p);
                    }
                    Some((current.join(target),id==IDOK))
                }
                _=>None,
            };
            if let Some((path,accept))=path {
                back=id==BACK;
                if !load(path,accept) { return Choice::Windows; }
            }
        } else {
            if m.message==WM_TIMER && !host.is_null() && (IsWindow(host)==0 || IsWindowVisible(host)!=0) { return Choice::Windows; }
            if IsDialogMessageW(h,&m)==0 { TranslateMessage(&m);DispatchMessageW(&m); }
        }
    }
    Choice::Windows
}

thread_local! { static LAST: RefCell<Option<PathBuf>> = const { RefCell::new(None) }; } // where the last file of this program was

/// Opens at `folder`, else where the last one was; asks for nothing of Windows. None when cancelled.
fn ask(owner: HWND, folder: Option<&Path>, spec: &str, name: &str, mode: Mode) -> Option<PathBuf> {
    let start=folder.map(Path::to_owned).or_else(||LAST.with_borrow(Clone::clone)).filter(|p|p.is_dir());
    let Choice::File(file)=show(owner,start.as_deref(),spec,name,mode,false) else { return None };
    LAST.set(file.parent().map(Path::to_owned));
    Some(file)
}

/// A file to open; `spec`: "name|*.a;*.b|name|*.c", with '|' or NUL between.
pub fn file(owner: HWND, spec: &str) -> Option<PathBuf> { file_in(owner,None,spec) }
pub fn file_in(owner: HWND, folder: Option<&Path>, spec: &str) -> Option<PathBuf> { ask(owner,folder,spec,"",Mode::Open) }

/// Where to save a file; `name` may have its folder. The user has agreed to write over one that is there.
pub fn save(owner: HWND, spec: &str, name: &str) -> Option<PathBuf> {
    let name=Path::new(name);
    ask(owner,name.parent().filter(|p|!p.as_os_str().is_empty()),spec,&name.file_name().map(|n|n.to_string_lossy().into_owned()).unwrap_or_default(),Mode::Save)
}

/// A folder on disk, starting in `start`.
pub fn folder(owner: HWND, start: Option<&Path>) -> Option<PathBuf> { ask(owner,start,"*|*","",Mode::Folder) }

/// A local dialog disables its owner for the modal loop. For a foreign dialog the
/// host stays enabled but hidden while the companion owns the interaction.
pub fn open(owner: HWND, folder: Option<&Path>, spec: &str, external: bool) -> Choice { show(owner,folder,spec,"",Mode::Open,external) }

fn show(owner: HWND, folder: Option<&Path>, spec: &str, name: &str, mode: Mode, external: bool) -> Choice {
    let filters=listing::filters(spec);
    if filters.is_empty() { return Choice::Windows; }
    unsafe {
        let instance=GetModuleHandleW(null());
        let class=w(CLASS);
        let wc=WNDCLASSW { lpfnWndProc:Some(wnd),hInstance:instance,lpszClassName:class.as_ptr(),
            hCursor:LoadCursorW(null_mut(),IDC_ARROW), ..Default::default() };
        if RegisterClassW(&wc)==0 && GetLastError()!=ERROR_CLASS_ALREADY_EXISTS { return Choice::Windows; }
        let mut area=MONITORINFO { cbSize:size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(MonitorFromWindow(owner,MONITOR_DEFAULTTONEAREST), &mut area)==0 { return Choice::Windows; }
        let r=area.rcWork;
        let dpi=owner_dpi(owner);
        let width=(900*dpi/96).min(r.right-r.left);
        let height=(600*dpi/96).min(r.bottom-r.top);
        let title=match mode {
            Mode::Open=>t!("Открытие","Open", ar: "فتح",ja:"開く",pt:"Abrir",zh:"打开", es: "Abrir",tw:"開啟", uk: "Відкрити", de: "Öffnen", pl: "Otwórz"),
            Mode::Save=>t!("Сохранение","Save as", ar: "حفظ باسم",ja:"名前を付けて保存",pt:"Salvar como",zh:"另存为", es: "Guardar como",tw:"另存新檔", uk: "Зберегти як", de: "Speichern unter", pl: "Zapisz jako"),
            Mode::Folder=>t!("Выбор папки","Select folder", ar: "تحديد مجلد",ja:"フォルダーの選択",pt:"Selecionar pasta",zh:"选择文件夹", es: "Seleccionar carpeta",tw:"選取資料夾", uk: "Вибір папки", de: "Ordner auswählen", pl: "Wybierz folder"),
        };
        // Cross-process ownership attaches the input queues. Keep the host free
        // to process its hide request and its own validation messages.
        let (parent,host)=if external { (null_mut(),owner) } else { (owner,null_mut()) };
        let h=CreateWindowExW(WS_EX_DLGMODALFRAME|WS_EX_CONTROLPARENT,class.as_ptr(),w(title).as_ptr(),
            WS_POPUP|WS_CAPTION|WS_SYSMENU|WS_THICKFRAME|WS_CLIPCHILDREN,(r.left+r.right-width)/2,(r.top+r.bottom-height)/2,width,height,parent,null_mut(),instance,null());
        if h.is_null() { return Choice::Windows; }
        kit::caption::join(h);
        let glyphs=CreateFontW(-16*dpi/96,0,0,0,400,0,0,0,DEFAULT_CHARSET as _,0,0,CLEARTYPE_QUALITY as _,0,w(icon_face()).as_ptr());
        let view=View { dpi,mode,fonts:Fonts::new(dpi as f32/96.0),glyphs,card:Cell::default(),rows:RefCell::default(),visible:RefCell::default() };
        kit::frame(h);
        winrust_common::style::mica(h,0,Some(pal().bg));
        SetWindowLongPtrW(h,GWLP_USERDATA,&view as *const _ as _);
        let disable=!external && !owner.is_null() && IsWindowEnabled(owner)!=0;
        if disable { EnableWindow(owner,0); }
        let result=if controls(h,&view,&filters,external) {
            run(h,&view,folder.map_or_else(home,Path::to_path_buf),name,&filters,host)
        } else { Choice::Windows };
        if disable { EnableWindow(owner,1); }
        SetWindowLongPtrW(h,GWLP_USERDATA,0);
        if IsWindow(h)!=0 { DestroyWindow(h); }
        if !parent.is_null() && IsWindow(parent)!=0 { SetActiveWindow(parent); }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_name_gets_the_extension_of_its_kind() {
        for (name,mask,want) in [("notes","*.txt","notes.txt"),("notes.md","*.txt","notes.md"),("notes","*.*","notes"),("a","*.jpg;*.png","a.jpg"),("a.","*.txt","a.txt")] {
            assert_eq!(with_extension(name,mask),want);
        }
    }

    #[test]
    fn picker_shortcuts_follow_registry_and_protect_text_edits() {
        use winrust_common::shortcuts::{defaults, Action, Shortcut, MOD_CONTROL, MOD_SHIFT};
        let t = defaults();
        assert_eq!(picker_shortcut(&t, 0x08, 0, true), Some(PickerKey::Up));
        assert_eq!(picker_shortcut(&t, 0x08, 0, false), None);
        assert_eq!(picker_shortcut(&t, 0x74, 0, false), Some(PickerKey::Refresh));
        assert_eq!(picker_shortcut(&t, 0x4C, MOD_CONTROL, false), Some(PickerKey::Address));
        assert_eq!(picker_shortcut(&t, 0x46, MOD_CONTROL, false), Some(PickerKey::Search));

        let mut custom = t;
        custom[Action::ExplorerSearch as usize] = Shortcut::new(MOD_CONTROL | MOD_SHIFT, 0x46);
        assert_eq!(picker_shortcut(&custom, 0x46, MOD_CONTROL, false), None);
        assert_eq!(picker_shortcut(&custom, 0x46, MOD_CONTROL | MOD_SHIFT, false), Some(PickerKey::Search));
    }
}
