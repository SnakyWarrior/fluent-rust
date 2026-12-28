//! Environment variables of the user and of the system. A list such as PATH is edited one entry per line.
use crate::{board::{self, Board, Command, Fail, Field, Row}, gui::*};
use std::ptr::{null, null_mut};
use windows_sys::Win32::System::Registry::*;
use winrust_common::{t, tf};

const NEW: usize = 1;
const EDIT: usize = 2;
const DELETE: usize = 3;

const PLACES: [(HKEY, &str); 2] = [(HKEY_CURRENT_USER, "Environment"), (HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment")];

struct Key(HKEY);
impl Drop for Key { fn drop(&mut self) { unsafe { RegCloseKey(self.0) }; } }

/// `place`: 0 the user's, 1 the system's.
fn open(place: usize, rights: u32) -> Result<Key, Fail> {
    let (root, path) = PLACES[place];
    let mut k = null_mut();
    match unsafe { RegOpenKeyExW(root, w(path).as_ptr(), 0, rights, &mut k) } { 0 => Ok(Key(k)), e => Err(Fail::os(e)) }
}

fn place_name(place: usize) -> &'static str {
    match place {
        0 => t!("Пользователь", "User", ar: "المستخدم", ja: "ユーザー", pt: "Usuário", zh: "用户", es: "Usuario", de: "Benutzer", fr: "Utilisateur", tr: "Kullanıcı", tw: "使用者", ko: "사용자", uk: "Користувач", pl: "Użytkownik"),
        _ => t!("Система", "System", ar: "النظام", ja: "システム", pt: "Sistema", zh: "系统", es: "Sistema", de: "System", fr: "Système", tr: "Sistem", tw: "系統", ko: "시스템", uk: "Система", pl: "System"),
    }
}

/// Text of a registry value: up to the first 0, Windows does not promise one.
fn text_of(b: &[u16]) -> String { String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]) }

/// The value and its type, None when there is no such variable.
fn read(k: &Key, name: &str) -> Option<(String, u32)> {
    let (name, mut kind, mut n) = (w(name), 0, 0);
    unsafe {
        if RegQueryValueExW(k.0, name.as_ptr(), null(), &mut kind, null_mut(), &mut n) != 0 { return None; }
        let mut b = vec![0u16; n as usize / 2 + 1];
        n = (b.len() * 2) as u32;
        (RegQueryValueExW(k.0, name.as_ptr(), null(), &mut kind, b.as_mut_ptr().cast(), &mut n) == 0).then(|| (text_of(&b[..n as usize / 2]), kind))
    }
}

pub(crate) fn load() -> Result<Vec<Row>, Fail> {
    let mut rows = vec![];
    for place in 0..2 {
        let k = open(place, KEY_READ)?;
        for i in 0.. {
            let mut name = vec![0u16; 16384];
            let mut n = name.len() as u32;
            if unsafe { RegEnumValueW(k.0, i, name.as_mut_ptr(), &mut n, null(), null_mut(), null_mut(), null_mut()) } != 0 { break; }
            let name = text_of(&name[..n as usize]);
            let Some((value, REG_SZ | REG_EXPAND_SZ)) = read(&k, &name) else { continue };
            rows.push(Row { key: format!("{place}{name}"), about: lines(&value), cells: vec![name, value, place_name(place).into()], state: place as u32, ..Row::default() });
        }
    }
    Ok(rows)
}

/// A list of folders as one entry per line; anything else as it is.
fn lines(v: &str) -> String { if v.contains(';') { v.split(';').filter(|s| !s.trim().is_empty()).collect::<Vec<_>>().join("\n") } else { v.into() } }

/// The lines as one value again. A single line keeps its spaces.
fn joined(v: &str) -> String {
    if v.contains('\n') { v.split('\n').map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(";") } else { v.into() }
}

fn wrong(v: &[String]) -> Result<(), String> {
    let name = v[0].trim();
    if !name.is_empty() && !name.contains('=') { return Ok(()); }
    Err(t!("Введите имя без знака =", "Enter a name without =", ar: "أدخل اسمًا من دون =", ja: "= を含まない名前を入力してください", pt: "Digite um nome sem =", zh: "请输入不含 = 的名称", es: "Escriba un nombre sin =", de: "Geben Sie einen Namen ohne = ein", fr: "Entrez un nom sans =", tr: "= içermeyen bir ad girin", tw: "請輸入不含 = 的名稱", ko: "= 없이 이름을 입력하세요", uk: "Введіть ім’я без знака =", pl: "Wpisz nazwę bez znaku =").into())
}

/// The answer for `act`: place, name and value, the value last since it may hold anything.
fn ask(h: HWND, id: usize, row: Option<&Row>) -> Option<String> {
    let place = row.map_or(0, |r| r.state as usize);
    if id == DELETE {
        let r = row?;
        return confirm(h, &tf!("Удалить переменную «{}» ({})?\n\n{}", "Delete the variable {} ({})?\n\n{}", ar: "هل تريد حذف المتغير {} ({})؟\n\n{}", ja: "変数 {} ({}) を削除しますか?\n\n{}", pt: "Excluir a variável {} ({})?\n\n{}", zh: "是否删除变量 {}（{}）？\n\n{}", es: "¿Eliminar la variable {} ({})?\n\n{}", de: "Variable {} ({}) löschen?\n\n{}", fr: "Supprimer la variable {} ({}) ?\n\n{}", tr: "{} ({}) değişkeni silinsin mi?\n\n{}", tw: "要刪除變數 {}（{}）嗎？\n\n{}", ko: "변수 {}({})을(를) 삭제할까요?\n\n{}", uk: "Видалити змінну {} ({})?\n\n{}", pl: "Usunąć zmienną {} ({})?\n\n{}", r.cells[0], r.cells[2], r.about)).then(String::new);
    }
    // asked before the form, or what was typed would be lost with the window
    if place == 1 && !winrust_common::proc::elevated() { return Some("denied".into()); }
    let (name, value) = row.map_or_else(Default::default, |r| (r.cells[0].clone(), lines(&r.cells[1])));
    let label = (name_label(), t!("Значение: каждая папка списка на своей строке", "Value: each folder of a list on a line of its own", ar: "القيمة: كل مجلد من القائمة في سطر", ja: "値: 一覧のフォルダーは 1 行に 1 つ", pt: "Valor: cada pasta da lista em uma linha", zh: "值：列表中的每个文件夹占一行", es: "Valor: cada carpeta de la lista en su propia línea", de: "Wert: jeder Ordner einer Liste in einer eigenen Zeile", fr: "Valeur : chaque dossier d’une liste sur sa ligne", tr: "Değer: listedeki her klasör kendi satırında", tw: "值：清單中的每個資料夾各佔一行", ko: "값: 목록의 폴더마다 한 줄씩", uk: "Значення: кожна папка списку в окремому рядку", pl: "Wartość: każdy folder listy w osobnym wierszu"));
    let mut fields = vec![Field::Line(label.0, name), Field::Lines(label.1, value)];
    let names = [place_name(0), place_name(1)];
    if id == NEW { fields.push(Field::Pick(for_label(), &names, 0)); }
    let v = board::form(h, if id == NEW { new_label() } else { edit_label() }, &fields, wrong)?;
    let place = v.get(2).cloned().unwrap_or_else(|| place.to_string());
    Some(format!("{place}{}\0{}", v[0].trim(), joined(&v[1])))
}

fn write(k: &Key, name: &str, value: &str, kind: u32) -> Result<(), Fail> {
    let b = w(value);
    match unsafe { RegSetValueExW(k.0, w(name).as_ptr(), 0, kind, b.as_ptr().cast(), (b.len() * 2) as u32) } { 0 => Ok(()), e => Err(Fail::os(e)) }
}

fn remove(k: &Key, name: &str) -> Result<(), Fail> {
    match unsafe { RegDeleteValueW(k.0, w(name).as_ptr()) } { 0 => Ok(()), e => Err(Fail::os(e)) }
}

/// Writes `value` as `name` in place of `old`. Another variable of that name is never written over.
fn put(k: &Key, old: Option<&str>, name: &str, value: &str) -> Result<(), Fail> {
    let same = old.is_some_and(|o| o.eq_ignore_ascii_case(name));
    if !same && read(k, name).is_some() { return Err(Fail::os(ERROR_ALREADY_EXISTS)); }
    let was = old.and_then(|o| read(k, o)).map(|v| v.1);
    write(k, name, value, if value.contains('%') || was == Some(REG_EXPAND_SZ) { REG_EXPAND_SZ } else { REG_SZ })?;
    match old { Some(o) if !same => remove(k, o), _ => Ok(()) }
}

fn act(id: usize, key: &str, answer: &str) -> Result<(), Fail> {
    if answer == "denied" { return Err(Fail::os(ERROR_ACCESS_DENIED)); }
    let place = |s: &str| if s.starts_with('1') { 1 } else { 0 };
    if id == DELETE {
        remove(&open(place(key), KEY_READ | KEY_SET_VALUE)?, &key[1..])?;
    } else {
        let Some((name, value)) = answer.split_once('\0') else { return Ok(()) };
        let k = open(place(name), KEY_READ | KEY_SET_VALUE)?;
        put(&k, (id == EDIT).then(|| &key[1..]), &name[1..], value)?;
    }
    // Explorer and the programs it starts from now on read them again
    unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, w("Environment").as_ptr() as isize, SMTO_ABORTIFHUNG, 1000, null_mut()) };
    Ok(())
}

fn name_label() -> &'static str { t!("Имя", "Name", ar: "الاسم", ja: "名前", pt: "Nome", zh: "名称", es: "Nombre", de: "Name", fr: "Nom", tr: "Ad", tw: "名稱", ko: "이름", uk: "Ім’я", pl: "Nazwa") }
fn for_label() -> &'static str { t!("Для кого", "For", ar: "لـ", ja: "対象", pt: "Para", zh: "适用于", es: "Para", de: "Für", fr: "Pour", tr: "Kimin için", tw: "適用於", ko: "대상", uk: "Для кого", pl: "Dla") }
fn new_label() -> &'static str { t!("Создать", "New", ar: "جديد", ja: "新規", pt: "Novo", zh: "新建", es: "Nueva", de: "Neu", fr: "Nouvelle", tr: "Yeni", tw: "新增", ko: "새로 만들기", uk: "Створити", pl: "Nowa") }
fn edit_label() -> &'static str { t!("Изменить", "Edit", ar: "تحرير", ja: "編集", pt: "Editar", zh: "编辑", es: "Editar", de: "Bearbeiten", fr: "Modifier", tr: "Düzenle", tw: "編輯", ko: "편집", uk: "Змінити", pl: "Edytuj") }

pub fn run() {
    board::run(Board {
        tool: "environment",
        title: t!("Переменные среды", "Environment Variables", ar: "متغيرات البيئة", ja: "環境変数", pt: "Variáveis de Ambiente", zh: "环境变量", es: "Variables de entorno", de: "Umgebungsvariablen", fr: "Variables d’environnement", tr: "Ortam Değişkenleri", tw: "環境變數", ko: "환경 변수", uk: "Змінні середовища", pl: "Zmienne środowiskowe"),
        cols: vec![(name_label(), 260), (t!("Значение", "Value", ar: "القيمة", ja: "値", pt: "Valor", zh: "值", es: "Valor", de: "Wert", fr: "Valeur", tr: "Değer", tw: "值", ko: "값", uk: "Значення", pl: "Wartość"), 580), (for_label(), 130)],
        places: vec![],
        commands: vec![
            Command { id: NEW, glyph: "\u{E710}", label: new_label(), row: false },
            Command { id: EDIT, glyph: "\u{E70F}", label: edit_label(), row: true },
            Command { id: DELETE, glyph: "\u{E74D}", label: t!("Удалить", "Delete", ar: "حذف", ja: "削除", pt: "Excluir", zh: "删除", es: "Eliminar", de: "Löschen", fr: "Supprimer", tr: "Sil", tw: "刪除", ko: "삭제", uk: "Видалити", pl: "Usuń"), row: true },
        ],
        open: EDIT, sort: 0, arg: String::new(), idle: String::new, watch: None, load, on: |_, _| true, ask, act,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_goes_to_lines_and_back() {
        assert_eq!(lines(r"C:\a;C:\b c;;"), "C:\\a\nC:\\b c");
        assert_eq!(joined("C:\\a\n\n C:\\b c \n"), r"C:\a;C:\b c");
        assert_eq!(joined(&lines(" x y ")), " x y ", "a single value keeps its spaces");
        assert_eq!(joined(&lines(r"C:\only;")), r"C:\only");
    }

    /// On a key of its own, never on the variables of this PC.
    #[test]
    fn a_variable_is_renamed_but_never_over_another() {
        let path = w(&format!(r"Software\winrust-env-test-{}", std::process::id()));
        let mut k = null_mut();
        assert_eq!(unsafe { RegCreateKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, null(), REG_OPTION_VOLATILE, KEY_ALL_ACCESS, null(), &mut k, null_mut()) }, 0);
        let k = Key(k);
        let ok = |r: Result<(), Fail>| r.is_ok();
        assert!(ok(put(&k, None, "A", "1")) && ok(put(&k, None, "P", r"%A%\bin")));
        assert_eq!((read(&k, "a"), read(&k, "P")), (Some(("1".into(), REG_SZ)), Some((r"%A%\bin".into(), REG_EXPAND_SZ))));
        assert!(!ok(put(&k, None, "a", "2")) && !ok(put(&k, Some("A"), "p", "2")), "taken");
        assert!(ok(put(&k, Some("P"), "Q", "plain")));
        assert_eq!((read(&k, "P"), read(&k, "Q")), (None, Some(("plain".into(), REG_EXPAND_SZ))), "the type stays");
        assert!(ok(put(&k, Some("A"), "A", "")) && read(&k, "A").unwrap().0.is_empty());
        drop(k);
        unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, path.as_ptr()) };
    }
}
