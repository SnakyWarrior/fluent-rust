//! Names for what is saved and for new folders; the scale of the owner's screen.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;

/// The name to save under, with the extension of the kind chosen when it has none.
pub(crate) fn with_extension(name: &str, mask: &str) -> String {
    let ext = mask.split(';').next().and_then(|m| m.trim().strip_prefix("*.")).filter(|e| !e.is_empty() && !e.contains(['*','?']));
    match ext { Some(e) if Path::new(name).extension().is_none_or(|x| x.is_empty()) => format!("{}.{e}", name.trim_end_matches('.')), _ => name.to_owned() }
}

/// Whether a file that is there may be written over.
pub(crate) unsafe fn replace(h: HWND, file: &Path) -> bool {
    let name=file.file_name().map(|n|n.to_string_lossy().into_owned()).unwrap_or_default();
    let text=winrust_common::tf!("Файл {} уже существует. Заменить его?","{} already exists. Do you want to replace it?", ar: "{} موجود بالفعل. هل تريد استبداله؟",ja:"{} は既に存在します。置き換えますか?",pt:"{} já existe. Deseja substituí-lo?",zh:"{} 已存在。要替换它吗?", es: "{} ya existe. ¿Desea reemplazarlo?",tw:"{} 已存在。要取代嗎?", uk: "{} вже існує. Замінити?", de: "{} ist bereits vorhanden. Möchten Sie sie ersetzen?", pl: "{} już istnieje. Czy chcesz go zastąpić?", name);
    let title=t!("Сохранение","Save as", ar: "حفظ باسم",ja:"名前を付けて保存",pt:"Salvar como",zh:"另存为", es: "Guardar como",tw:"另存新檔", uk: "Зберегти як", de: "Speichern unter", pl: "Zapisz jako");
    winrust_common::ask::MessageBoxW(h,w(&text).as_ptr(),w(title).as_ptr(),MB_YESNO|MB_ICONWARNING|MB_DEFBUTTON2)==IDYES
}

/// Makes a folder with a free name in `at`.
pub(crate) fn new_folder(at: &Path) -> Option<PathBuf> {
    let name=t!("Новая папка","New folder", ar: "مجلد جديد",ja:"新しいフォルダー",pt:"Nova pasta",zh:"新建文件夹", es: "Nueva carpeta",tw:"新增資料夾", uk: "Нова папка", de: "Neuer Ordner", pl: "Nowy folder");
    let path=(1..100).map(|i|at.join(if i==1 { name.to_owned() } else { format!("{name} ({i})") })).find(|p|!p.exists())?;
    std::fs::create_dir(&path).ok()?;
    Some(path)
}

// GetDpiForWindow first shipped in Windows 10 1607. The host tools still
// support earlier Windows 10 builds, so do not add a load-time dependency.
pub(crate) unsafe fn owner_dpi(owner: HWND) -> i32 {
    use windows_sys::{core::{s,w}, Win32::System::LibraryLoader::GetProcAddress};
    if let Some(f) = GetProcAddress(GetModuleHandleW(w!("user32.dll")), s!("GetDpiForWindow")) {
        let dpi = std::mem::transmute::<_, unsafe extern "system" fn(HWND) -> u32>(f)(owner);
        if dpi != 0 { return dpi as i32; }
    }
    let dc = GetDC(null_mut());
    let dpi = GetDeviceCaps(dc, LOGPIXELSX as i32);
    ReleaseDC(null_mut(), dc);
    dpi.max(96)
}
