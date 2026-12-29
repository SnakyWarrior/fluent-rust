//! Storage Sense: what it cleans and when. The numbers are the names Windows gives these values.

use super::*;
use knobs::{Choice, toggle};

fn read(name: &str) -> u32 { sys::dword(HKEY_CURRENT_USER, STORAGE_SENSE, name).unwrap_or(0) }

const OFTEN: [u32; 4] = [0, 1, 7, 30];
static RUN: Choice = Choice {
    glyph: "\u{E823}",
    items: || [t!("Когда мало места", "During low free disk space (default)", tw: "可用磁碟空間不足時（預設）"), t!("Каждый день", "Every day", tw: "每天"), t!("Каждую неделю", "Every week", tw: "每週"), t!("Каждый месяц", "Every month", tw: "每月")].map(String::from).to_vec(),
    cur: || { let now = read("2048"); OFTEN.iter().position(|&d| d == now) },
    set: |i| if let Some(&d) = OFTEN.get(i) { sys::set_hkcu_dword(STORAGE_SENSE, "2048", d); },
};

const DAYS: [u32; 5] = [0, 1, 14, 30, 60];
fn days() -> Vec<String> { DAYS.iter().map(|&d| if d == 0 { t!("Никогда", "Never", tw: "永不").into() } else { tf!("Дней: {}", "Days: {}", tw: "{} 天", d) }).collect() }
/// One value turns it on, another says after how many days.
fn after(on: &str, days: &str) -> Option<usize> { if read(on) == 0 { return Some(0); } let now = read(days); DAYS.iter().position(|&d| d == now) }
fn set_after(on: &str, days: &str, i: usize) {
    if let Some(&d) = DAYS.get(i) { sys::set_hkcu_dword(STORAGE_SENSE, on, u32::from(d > 0)); sys::set_hkcu_dword(STORAGE_SENSE, days, d); }
}
static BIN: Choice = Choice { glyph: "\u{E74D}", items: days, cur: || after("08", "256"), set: |i| set_after("08", "256", i) };
static LOADS: Choice = Choice { glyph: "\u{E896}", items: days, cur: || after("32", "512"), set: |i| set_after("32", "512", i) };

pub(super) fn rows() -> Vec<Row> {
    vec![
        toggle(t!("Удалять временные файлы системы и приложений", "Keep Windows running smoothly by automatically cleaning up temporary system and app files", tw: "自動清理暫存系統與應用程式檔案，讓 Windows 順暢執行"), "", STORAGE_SENSE, "04", 1, 1),
        RUN.row(t!("Запускать контроль памяти", "Run Storage Sense", tw: "執行儲存空間感知器")),
        BIN.row(t!("Удалять из корзины то, что лежит дольше", "Delete files in my recycle bin if they have been there for over", tw: "刪除資源回收筒中超過此時間的檔案")),
        LOADS.row(t!("Удалять из «Загрузок» то, что не открывали", "Delete files in my Downloads folder if they haven't been opened for more than", tw: "刪除下載資料夾中超過此時間未開啟的檔案")),
    ]
}

/// Reading changes nothing.
#[cfg(test)]
#[test]
fn every_list_stands_on_one_of_its_values() { for c in [&RUN, &BIN, &LOADS] { assert!((c.cur)().is_none_or(|i| i < (c.items)().len())); } }
