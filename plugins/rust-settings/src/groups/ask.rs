//! The values the plain pages ask for in the bottom bar.

use super::*;

#[derive(Clone, Copy)]
pub(crate) enum Ask { Accent, Desk }

impl Ask {
    pub(crate) fn label(self) -> &'static str { t!("Цвет, например #0078D4", "A color, for example #0078D4", tw: "色彩，例如 #0078D4") }

    /// What is there now, to be changed.
    pub(crate) fn now(self) -> String {
        let c = match self { Ask::Accent => themes::accent(), Ask::Desk => wall::color() };
        c.map_or_else(String::new, |c| format!("#{:02X}{:02X}{:02X}", c & 255, c >> 8 & 255, c >> 16 & 255))
    }

    pub(crate) fn submit(self, text: &str) -> Result<(), String> {
        let c = color(text).ok_or_else(|| t!("Нужны шесть цифр и букв A–F", "Six digits or letters A to F", tw: "需要六個 0–9 或 A–F 字元").to_string())?;
        match self {
            Ask::Accent => themes::set_accent(Some(c)).then_some(()).ok_or_else(|| t!("Не удалось изменить цвет", "Could not change the color", tw: "無法變更色彩").to_string()),
            Ask::Desk => wall::set_color(c),
        }
    }
}

/// "#RRGGBB" as a COLORREF.
fn color(s: &str) -> Option<u32> {
    let s = s.trim().trim_start_matches('#');
    let v = (s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| u32::from_str_radix(s, 16).ok())??;
    Some(rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

#[cfg(test)]
#[test]
fn a_color_is_read_as_people_write_it() {
    assert_eq!((color(" #0078d4 "), color("0078D4")), (Some(rgb(0, 0x78, 0xD4)), Some(rgb(0, 0x78, 0xD4))));
    assert!(["", "#12345", "red", "#12345G", "1234567"].iter().all(|s| color(s).is_none()));
}
