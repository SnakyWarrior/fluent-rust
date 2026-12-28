//! System Information: what this computer and its Windows are made of, by category, in place of msinfo32. Reads only.
use crate::{board::{self, Board, Command, Fail, Place, Row}, gui::*};
use winrust_common::{proc, sysinfo as about, t};

const SAVE: usize = 1;
const COPY: usize = 2;

fn line(place: usize, cells: Vec<String>) -> Row {
    let about = cells.iter().filter(|c| !c.is_empty()).cloned().collect::<Vec<_>>().join("\n");
    Row { key: format!("{place}/{}", cells.join("/")), cells, about, place, ..Row::default() }
}

fn load() -> Result<Vec<Row>, Fail> {
    let mut out: Vec<Row> = about::summary().into_iter().map(|(name, said)| line(0, vec![name.into(), said])).collect();
    for (place, kind) in [(1, about::Kind::Display), (2, about::Kind::Sound), (3, about::Kind::Network)] {
        out.extend(about::devices(kind).into_iter().map(|d| line(place, d.into())));
    }
    out.extend(about::volumes().into_iter().map(|d| line(4, d.into())));
    for (place, kind) in [(5, crate::services::DRIVERS), (6, crate::services::PROGRAMS)] {
        let mut all = crate::services::all(kind)?;
        all.sort_by_key(|r| r.cells[0].to_lowercase());
        out.extend(all.into_iter().map(|r| Row { place, key: format!("{place}/{}", r.key), ..r }));
    }
    out.extend(about::at_sign_in().into_iter().map(|(name, cmd)| line(7, vec![name, cmd])));
    out.extend(crate::environment::load()?.into_iter().map(|r| Row { place: 8, ..r }));
    let mut all = proc::list();
    all.sort_by_key(|p| p.1.to_lowercase());
    out.extend(all.into_iter().filter(|p| p.0 != 0).map(|(pid, name)| line(9, vec![name, proc::exe_path(pid).unwrap_or_default(), pid.to_string()])));
    Ok(out)
}

fn places() -> Vec<Place> {
    let (name, state) = (t!("Имя", "Name"), t!("Состояние", "Status"));
    let device = || vec![name, t!("Поставщик", "Provider"), t!("Драйвер", "Driver"), t!("Ещё", "More")];
    let p = |label, heads| Place { label, heads };
    vec![
        p(t!("Сведения о системе", "System summary"), vec![]),
        p(t!("Дисплей", "Display"), device()),
        p(t!("Звук", "Sound"), device()),
        p(t!("Сеть", "Network"), device()),
        p(t!("Диски", "Storage"), vec![name, t!("Файловая система", "File system"), t!("Размер", "Size"), t!("Свободно", "Free")]),
        p(t!("Системные драйверы", "System drivers"), vec![name, state, t!("Тип запуска", "Startup type")]),
        p(t!("Службы", "Services"), vec![name, state, t!("Тип запуска", "Startup type"), t!("Вход от имени", "Log on as")]),
        p(t!("Автозагрузка", "Startup programs"), vec![name, t!("Команда", "Command")]),
        p(t!("Переменные среды", "Environment variables"), vec![name, t!("Значение", "Value"), t!("Для кого", "For")]),
        p(t!("Запущенные программы", "Running tasks"), vec![name, t!("Файл", "File"), "PID"]),
    ]
}

/// All of it as a text, a heading for each category.
fn report(rows: &[Row]) -> String {
    let mut out = String::from("\u{FEFF}");
    for (i, p) in places().iter().enumerate() {
        out += &format!("[{}]\r\n\r\n", p.label);
        for r in rows.iter().filter(|r| r.place == i) { out += &format!("{}\r\n", r.cells.join("\t")); }
        out += "\r\n";
    }
    out
}

fn ask(h: HWND, id: usize, row: Option<&Row>) -> Option<String> {
    if id == COPY {
        copy_text(h, &row?.cells.join("\t"));
        return None;
    }
    save_file(h, "System information.txt", "*.txt|*.txt|").map(|f| f.to_string_lossy().into_owned())
}

fn act(_: usize, _: &str, file: &str) -> Result<(), Fail> {
    std::fs::write(file, report(&load()?)).map_err(|e| Fail { denied: false, text: e.to_string() })
}

pub fn run() {
    board::run(Board {
        tool: "sysinfo",
        title: t!("Сведения о системе", "System Information"),
        cols: vec![(t!("Элемент", "Item"), 290), (t!("Значение", "Value"), 300), ("", 190), ("", 150)],
        places: places(),
        commands: vec![
            Command { id: SAVE, glyph: "\u{E74E}", label: t!("Сохранить", "Save"), row: false },
            Command { id: COPY, glyph: "\u{E8C8}", label: t!("Копировать", "Copy"), row: true },
        ],
        open: 0, sort: usize::MAX, arg: String::new(), idle: String::new, watch: None, load, on: |_, _| true, ask, act,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_pc_says_something_in_every_category_that_all_pcs_have() {
        let rows = load().ok().expect("rows");
        let n = places().len();
        assert!(rows.iter().all(|r| r.place < n && r.cells.len() <= 4));
        for place in [0, 4, 5, 6, 8, 9] { assert!(rows.iter().any(|r| r.place == place), "{place}"); }
        let text = report(&rows);
        assert!(places().iter().all(|p| text.contains(&format!("[{}]", p.label))));
    }
}
