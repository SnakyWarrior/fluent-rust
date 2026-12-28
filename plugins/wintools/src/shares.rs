//! Shared folders: what this computer lends to the network, who is in and which files they hold open (fsmgmt.msc).
use crate::{board::{self, Board, Command, Fail, Field, Place, Row}, gui::*};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{NetworkManagement::NetManagement::{MAX_PREFERRED_LENGTH, NetApiBufferFree}, Storage::FileSystem::*, UI::Shell::ShellExecuteW};
use winrust_common::{t, tf};

const NEW: usize = 1;
const OPEN: usize = 2;
const STOP: usize = 3;

const OWN: u32 = 1; // Windows' own (C$, IPC$)
const FOLDER: u32 = 2;

fn heads(place: usize) -> Vec<&'static str> {
    match place {
        0 => vec![t!("Имя", "Share name"), t!("Папка", "Folder path"), t!("Подключений", "Client connections"), t!("Описание", "Description")],
        1 => vec![t!("Пользователь", "User"), t!("Компьютер", "Computer"), t!("Открыто файлов", "Open files"), t!("Подключён", "Connected time")],
        _ => vec![t!("Файл", "Open file"), t!("Кем открыт", "Accessed by"), t!("Блокировок", "Locks"), t!("Режим", "Open mode")],
    }
}

/// All that one of the Net…Enum functions tells, one entry after the other.
fn each<T>(ask: impl Fn(*mut *mut u8, *mut u32, *mut u32) -> u32, mut one: impl FnMut(&T)) -> Result<(), Fail> {
    let (mut buf, mut read, mut total) = (null_mut(), 0, 0);
    let code = ask(&mut buf, &mut read, &mut total);
    if !buf.is_null() {
        if code == 0 { unsafe { std::slice::from_raw_parts(buf.cast::<T>(), read as usize) }.iter().for_each(&mut one); }
        unsafe { NetApiBufferFree(buf.cast()) };
    }
    if code == 0 { Ok(()) } else { Err(Fail::os(code)) }
}

fn clock(seconds: u32) -> String { format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60) }

fn load() -> Result<Vec<Row>, Fail> {
    let mut rows = vec![];
    let mut add = |place, key: String, cells: Vec<String>, state| {
        let about = heads(place).iter().zip(&cells).filter(|c| !c.1.is_empty()).map(|(h, c)| format!("{h}: {c}")).collect::<Vec<_>>().join("\n");
        rows.push(Row { key, cells, about, state, place });
    };
    let kind = |t: u32| (if t & STYPE_SPECIAL != 0 { OWN } else { 0 }) | if t & STYPE_MASK == STYPE_DISKTREE { FOLDER } else { 0 };
    unsafe {
        let full = each(|b, n, all| NetShareEnum(null(), 2, b, MAX_PREFERRED_LENGTH, n, all, null_mut()), |s: &SHARE_INFO_2| {
            let name = str_at(s.shi2_netname);
            add(0, name.clone(), vec![name, str_at(s.shi2_path), s.shi2_current_uses.to_string(), str_at(s.shi2_remark)], kind(s.shi2_type));
        });
        // without administrator rights Windows gives the names only
        if full.is_err() {
            each(|b, n, all| NetShareEnum(null(), 1, b, MAX_PREFERRED_LENGTH, n, all, null_mut()), |s: &SHARE_INFO_1| {
                let name = str_at(s.shi1_netname);
                add(0, name.clone(), vec![name, String::new(), String::new(), str_at(s.shi1_remark)], kind(s.shi1_type));
            })?;
        }
        // the other two are for administrators: empty until the window is one
        _ = each(|b, n, all| NetSessionEnum(null(), null(), null(), 2, b, MAX_PREFERRED_LENGTH, n, all, null_mut()), |s: &SESSION_INFO_2| {
            let (who, from) = (str_at(s.sesi2_username), str_at(s.sesi2_cname));
            add(1, format!("{from}\n{who}"), vec![who, from, s.sesi2_num_opens.to_string(), clock(s.sesi2_time)], 0);
        });
        _ = each(|b, n, all| NetFileEnum(null(), null(), null(), 3, b, MAX_PREFERRED_LENGTH, n, all, null_mut()), |f: &FILE_INFO_3| {
            let mode = if f.fi3_permissions & PERM_FILE_WRITE != 0 { t!("Запись", "Write") } else { t!("Чтение", "Read") };
            add(2, f.fi3_id.to_string(), vec![str_at(f.fi3_pathname), str_at(f.fi3_username), f.fi3_num_locks.to_string(), mode.into()], 0);
        });
    }
    Ok(rows)
}

fn on(id: usize, r: &Row) -> bool {
    match id {
        OPEN => r.place == 0 && r.state & FOLDER != 0,
        _ => r.place != 0 || r.state & OWN == 0,
    }
}

/// What is wrong with the answers: folder, name, description.
fn wrong(v: &[String]) -> Result<(), String> {
    if !std::path::Path::new(v[0].trim()).is_dir() { return Err(t!("Такой папки нет.", "There is no such folder.").into()); }
    let name = v[1].trim();
    if name.is_empty() || name.chars().count() > 80 || name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|', '[', ']', '+', ';', ',', '=']) {
        return Err(t!("Такое имя не подходит.", "This name cannot be used.").into());
    }
    Ok(())
}

fn ask(h: HWND, id: usize, row: Option<&Row>) -> Option<String> {
    match id {
        NEW => {
            let fields = [Field::Line(t!("Папка", "Folder path"), String::new()), Field::Line(t!("Имя", "Share name"), String::new()), Field::Line(t!("Описание", "Description"), String::new())];
            board::form(h, t!("Общая папка", "Share a folder"), &fields, wrong).map(|v| v.join("\n"))
        }
        OPEN => {
            let name = w(&format!(r"\\localhost\{}", row?.key));
            unsafe { ShellExecuteW(h, null(), name.as_ptr(), null(), null(), SW_SHOW) };
            None
        }
        _ => {
            let r = row?;
            let what = match r.place {
                0 => tf!("Закрыть общий доступ к «{}»? Сама папка останется.", "Stop sharing {}? The folder itself stays.", r.cells[0]),
                1 => tf!("Отключить пользователя {}? Несохранённое в его файлах пропадёт.", "Disconnect {}? What they have not saved is lost.", r.cells[0]),
                _ => tf!("Закрыть файл {}? Несохранённое в нём пропадёт.", "Close {}? What is not saved in it is lost.", r.cells[0]),
            };
            confirm(h, &what).then(|| r.place.to_string())
        }
    }
}

fn act(id: usize, key: &str, answer: &str) -> Result<(), Fail> {
    let code = unsafe {
        if id == NEW {
            let v: Vec<Vec<u16>> = answer.split('\n').map(|s| w(s.trim())).collect();
            let [path, name, about] = &v[..] else { return Ok(()) };
            // read only for everyone who may sign in here: what Windows gives a new share
            let s = SHARE_INFO_2 {
                shi2_netname: name.as_ptr().cast_mut(), shi2_type: STYPE_DISKTREE, shi2_remark: about.as_ptr().cast_mut(), shi2_permissions: 0,
                shi2_max_uses: u32::MAX, shi2_current_uses: 0, shi2_path: path.as_ptr().cast_mut(), shi2_passwd: null_mut(),
            };
            NetShareAdd(null(), 2, (&raw const s).cast(), null_mut())
        } else {
            match answer {
                "0" => NetShareDel(null(), w(key).as_ptr(), 0),
                "1" => {
                    let (from, who) = key.split_once('\n').unwrap_or((key, ""));
                    NetSessionDel(null(), w(&format!(r"\\{from}")).as_ptr(), w(who).as_ptr())
                }
                _ => NetFileClose(null(), key.parse().unwrap_or(0)),
            }
        }
    };
    if code == 0 { Ok(()) } else { Err(Fail::os(code)) }
}

fn idle() -> String {
    if winrust_common::proc::elevated() { return String::new(); }
    t!("Подключения и открытые файлы видны администратору.", "Sessions and open files are shown to administrators.").into()
}

pub fn run() {
    board::run(Board {
        tool: "shares",
        title: t!("Общие папки", "Shared Folders"),
        cols: heads(0).into_iter().zip([220, 320, 130, 200]).collect(),
        places: [t!("Общие ресурсы", "Shares"), t!("Подключения", "Sessions"), t!("Открытые файлы", "Open files")].into_iter().enumerate().map(|(i, label)| Place { label, heads: heads(i) }).collect(),
        commands: vec![
            Command { id: NEW, glyph: "\u{E710}", label: t!("Создать", "New share"), row: false },
            Command { id: OPEN, glyph: "\u{E838}", label: t!("Открыть", "Open"), row: true },
            Command { id: STOP, glyph: "\u{E711}", label: t!("Закрыть доступ", "Stop"), row: true },
        ],
        open: OPEN, sort: 0, arg: String::new(), idle, watch: None, load, on, ask, act,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_own_shares_are_not_stopped() {
        let r = |place, state| Row { place, state, ..Row::default() };
        assert!(!on(STOP, &r(0, OWN | FOLDER)) && on(STOP, &r(0, FOLDER)) && on(STOP, &r(2, 0)));
        assert!(on(OPEN, &r(0, FOLDER)) && !on(OPEN, &r(0, OWN)) && !on(OPEN, &r(1, 0)));
    }

    #[test]
    fn a_new_share_needs_a_folder_and_a_name() {
        let here = std::env::temp_dir().to_string_lossy().into_owned();
        let v = |folder: &str, name: &str| wrong(&[folder.into(), name.into(), String::new()]).is_ok();
        assert!(v(&here, "Music") && !v(&here, " ") && !v(&here, r"a\b") && !v(r"C:\no such folder here", "a"));
        assert_eq!(clock(3_725), "1:02:05");
    }
}
