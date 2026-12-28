//! How see-through the material of the Windows 11 styles is and how much of Windows' accent is in it. Every window, menu,
//! panel and bar takes both from here, so they change together (Settings › Personalization › Colors, under "Transparency effects").
use crate::reg;

const KEY: &str = r"HKCU\Software\WinRust";

/// What is offered for how much shows through, percent. Left alone it is `SEE_THROUGH`.
pub const SEE: [u8; 8] = [10, 20, 30, 40, 50, 60, 70, 80];
const SEE_THROUGH: [u8; 2] = [32, 31]; // on dark, on light

/// How much accent the material has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Accent { Windows, None, Soft, Medium, Strong }
pub const ACCENTS: [Accent; 5] = [Accent::Windows, Accent::None, Accent::Soft, Accent::Medium, Accent::Strong];

/// (how much shows through, the accent) as the user chose them; `None` and `Windows` while they did not.
pub(super) type Chosen = (Option<u8>, Accent);

pub(super) fn read() -> Chosen {
    let n = |name| reg::get_dword(KEY, name);
    (n("MaterialSeeThrough").map(|v| v.min(90) as u8), n("MaterialAccent").and_then(|v| ACCENTS.get(v as usize)).copied().unwrap_or(Accent::Windows))
}

/// The tint's share of 255.
pub(super) fn alpha(see: Option<u8>, light: bool) -> u8 {
    (255 * (100 - see.unwrap_or(SEE_THROUGH[light as usize]).min(90) as u32)).div_ceil(100) as u8
}

/// The accent's share of the tint.
pub(super) fn share(a: Accent, light: bool) -> f32 {
    let [dark, bright] = match a { Accent::None => [0.0, 0.0], Accent::Soft => [0.2, 0.15], Accent::Windows | Accent::Medium => [0.42, 0.30], Accent::Strong => [0.65, 0.5] };
    if light { bright } else { dark }
}

/// "Show accent color on Start and taskbar" with the accent left to Windows: the material is its first darker shade, and not only
/// there but in every window and menu, so that all of them are the same Mica. Windows has the choice on dark only.
pub fn accented() -> Option<u32> {
    (accent() == Accent::Windows && super::fluent::on_bar() && !super::style().light() && !super::high_contrast()).then(|| super::windows_accent(true)).flatten()
}

/// The nearest of `SEE` to what is in use.
pub fn see_through() -> usize {
    let now = super::fluent::chosen().0.unwrap_or(SEE_THROUGH[0]);
    (0..SEE.len()).min_by_key(|&i| SEE[i].abs_diff(now)).unwrap_or(0)
}
pub fn set_see_through(i: usize) { if let Some(&v) = SEE.get(i) { put("MaterialSeeThrough", v as u32); } }

pub fn accent() -> Accent { super::fluent::chosen().1 }
pub fn set_accent(a: Accent) { put("MaterialAccent", a as u32); }

fn put(name: &str, v: u32) {
    reg::set_dword(KEY, name, v);
    super::colors_changed();
    super::broadcast();
}

#[cfg(test)]
#[test]
fn the_defaults_are_the_looks_there_were_and_each_step_shows_more() {
    assert_eq!([alpha(None, false), alpha(None, true)], [0xAE, 0xB0]);
    assert!(SEE.windows(2).all(|p| alpha(Some(p[0]), false) > alpha(Some(p[1]), false)));
    assert!(ACCENTS[1..].windows(2).all(|p| share(p[0], false) < share(p[1], false)));
    assert!(ACCENTS.iter().enumerate().all(|(i, &a)| a as usize == i));
}
