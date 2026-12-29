//! What else is plugged into this PC: screens, drives, controllers, printers, by the names Windows gives the whole devices.

use super::*;
use slow::Slow;

#[derive(Clone)]
struct Thing { name: String, glyph: &'static str }

/// The icon of the first category of a device Windows names ("Input.Mouse", "Audio.Headphone"…).
fn glyph(category: &str) -> &'static str {
    const BY: [(&str, &str); 15] = [
        ("Mouse", "\u{E962}"), ("Keyboard", "\u{E765}"), ("Gaming", "\u{E7FC}"), ("Input", "\u{E7FC}"), ("Audio", "\u{E7F6}"), ("Display", "\u{E7F4}"), ("Print", "\u{E749}"), ("Storage", "\u{E88E}"), ("Camera", "\u{E722}"),
        ("Imaging", "\u{E722}"), ("Phone", "\u{E8EA}"), ("Network", "\u{E968}"), ("Multimedia", "\u{E7F3}"), ("Computer", "\u{E7F8}"), ("Communication", "\u{E717}"),
    ];
    BY.iter().find(|b| category.contains(b.0)).map_or("\u{E88E}", |b| b.1)
}

static THINGS: Slow<Vec<Thing>> = Slow::new(|| {
    use windows::{Devices::Enumeration::{DeviceInformation, DeviceInformationKind}, Foundation::IPropertyValue, core::{HSTRING, Interface}};
    let find = || -> windows::core::Result<Vec<Thing>> {
        unsafe { _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        const FACTS: [&str; 4] = ["System.Devices.Connected", "System.Devices.LocalMachine", "System.Devices.CategoryIds", "System.Devices.DiscoveryMethod"];
        let facts: windows_collections::IIterable<HSTRING> = FACTS.map(HSTRING::from).to_vec().into();
        let all = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(&HSTRING::new(), &facts, DeviceInformationKind::DeviceContainer)?.join()?;
        let mut out = vec![];
        for d in all {
            let get = |k: &str| d.Properties().ok()?.Lookup(&HSTRING::from(k)).ok()?.cast::<IPropertyValue>().ok();
            let is = |k: &str| get(k).and_then(|v| v.GetBoolean().ok());
            let words = |k: &str| { let mut a = windows::core::Array::new(); if let Some(v) = get(k) { _ = v.GetStringArray(&mut a); } a.iter().map(|w: &HSTRING| w.to_string()).collect::<Vec<_>>() };
            // the PC itself, and what is saved but not here, stand elsewhere; Bluetooth's own are listed above
            if is(FACTS[0]) != Some(true) || is(FACTS[1]) == Some(true) || words(FACTS[3]).iter().any(|w| w.starts_with("Bluetooth")) { continue; }
            let name = d.Name()?.to_string();
            if name.trim().is_empty() { continue; }
            out.push(Thing { name, glyph: glyph(words(FACTS[2]).first().map_or("", String::as_str)) });
        }
        out.sort_by_key(|t| t.name.to_lowercase());
        Ok(out)
    };
    find().unwrap_or_default()
});

pub(crate) fn rows() -> Vec<Row> {
    let all = THINGS.get().unwrap_or_default();
    if all.is_empty() { return vec![]; }
    let mut rows = vec![head(t!("Подключено к компьютеру", "Connected to this PC", tw: "已連接到此電腦"))];
    rows.extend(all.into_iter().map(|t| Row::Title(t.name, t!("Подключено", "Connected", tw: "已連線").into(), t.glyph)));
    rows
}

#[cfg(test)]
#[test]
fn a_category_has_its_icon() {
    assert_eq!((glyph("Input.Mouse"), glyph("Display.Monitor"), glyph("")), ("\u{E962}", "\u{E7F4}", "\u{E88E}"));
}
