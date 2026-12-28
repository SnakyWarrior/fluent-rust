//! Choosing a font: the families of this PC, and for text also its style and size.
use super::{form::{self, Event, Field, Form, What}, wide};
use crate::t;
use std::{collections::BTreeSet, ptr::null_mut};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*};

/// The font families of this PC, in order.
pub fn families() -> Vec<String> {
    unsafe extern "system" fn one(lf: *const LOGFONTW, _: *const TEXTMETRICW, _: u32, all: LPARAM) -> i32 {
        unsafe {
            let name = name_of(&*lf);
            if !name.starts_with('@') { (*(all as *mut BTreeSet<String>)).insert(name); }
        }
        1
    }
    let mut all = BTreeSet::<String>::new();
    unsafe {
        let mut any: LOGFONTW = std::mem::zeroed();
        any.lfCharSet = DEFAULT_CHARSET;
        let dc = GetDC(null_mut());
        EnumFontFamiliesExW(dc, &any, Some(one), &raw mut all as isize, 0);
        ReleaseDC(null_mut(), dc);
    }
    all.into_iter().collect()
}

fn name_of(lf: &LOGFONTW) -> String { String::from_utf16_lossy(&lf.lfFaceName[..lf.lfFaceName.iter().position(|&c| c == 0).unwrap_or(32)]) }

fn title() -> String { t!("Шрифт", "Font", ar: "الخط", ja: "フォント", pt: "Fonte", zh: "字体", es: "Fuente", de: "Schriftart", fr: "Police", tr: "Yazı tipi", tw: "字型", ko: "글꼴", uk: "Шрифт", pl: "Czcionka").into() }

fn field(label: String, all: Vec<String>, now: usize) -> Field { Field { label, what: What::Pick(all, now), ..Field::default() } }

fn ask(owner: HWND, fields: Vec<Field>) -> Option<Vec<usize>> {
    let mut got = None;
    form::run(owner, Form { title: title(), wide: 420, fields, ..Form::default() }, &mut |f, e| {
        if matches!(e, Event::Ok) { got = Some(f.values().iter().map(|v| v.parse().unwrap_or(0)).collect()); }
        got.is_some()
    });
    got
}

/// Asks for a family only.
pub fn pick_family(owner: HWND, now: &str) -> Option<String> {
    let mut all = families();
    let i = all.iter().position(|f| f.eq_ignore_ascii_case(now)).unwrap_or(0);
    let got = ask(owner, vec![field(title(), all.clone(), i)])?;
    (got[0] < all.len()).then(|| all.swap_remove(got[0]))
}

const SIZES: [i32; 16] = [8, 9, 10, 11, 12, 14, 16, 18, 20, 22, 24, 26, 28, 36, 48, 72];

/// Asks for the family, style and size of `now`; `dpi` is that of the text it is for.
pub fn pick(owner: HWND, now: &LOGFONTW, dpi: i32) -> Option<LOGFONTW> {
    let all = families();
    let name = name_of(now);
    let points = (now.lfHeight.abs() * 72 + dpi / 2) / dpi.max(1);
    let family = all.iter().position(|f| f.eq_ignore_ascii_case(&name)).unwrap_or(0);
    let styles = [
        t!("Обычный", "Regular", ar: "عادي", ja: "標準", pt: "Normal", zh: "常规", es: "Normal", de: "Standard", fr: "Normal", tr: "Normal", tw: "標準", ko: "보통", uk: "Звичайний", pl: "Normalny"),
        t!("Полужирный", "Bold", ar: "غامق", ja: "太字", pt: "Negrito", zh: "粗体", es: "Negrita", de: "Fett", fr: "Gras", tr: "Kalın", tw: "粗體", ko: "굵게", uk: "Напівжирний", pl: "Pogrubiony"),
        t!("Курсив", "Italic", ar: "مائل", ja: "斜体", pt: "Itálico", zh: "斜体", es: "Cursiva", de: "Kursiv", fr: "Italique", tr: "İtalik", tw: "斜體", ko: "기울임꼴", uk: "Курсив", pl: "Kursywa"),
        t!("Полужирный курсив", "Bold italic", ar: "غامق مائل", ja: "太字 斜体", pt: "Negrito itálico", zh: "粗斜体", es: "Negrita cursiva", de: "Fett kursiv", fr: "Gras italique", tr: "Kalın italik", tw: "粗斜體", ko: "굵은 기울임꼴", uk: "Напівжирний курсив", pl: "Pogrubiona kursywa"),
    ].map(String::from).to_vec();
    let style = usize::from(now.lfWeight >= 600) + 2 * usize::from(now.lfItalic != 0);
    let size = SIZES.iter().position(|&s| s >= points).unwrap_or(SIZES.len() - 1);
    let got = ask(owner, vec![
        field(title(), all.clone(), family),
        field(t!("Начертание", "Style", ar: "النمط", ja: "スタイル", pt: "Estilo", zh: "字形", es: "Estilo", de: "Schriftschnitt", fr: "Style", tr: "Stil", tw: "字型樣式", ko: "스타일", uk: "Накреслення", pl: "Styl").into(), styles, style),
        field(t!("Размер", "Size", ar: "الحجم", ja: "サイズ", pt: "Tamanho", zh: "大小", es: "Tamaño", de: "Größe", fr: "Taille", tr: "Boyut", tw: "大小", ko: "크기", uk: "Розмір", pl: "Rozmiar").into(), SIZES.map(|s| s.to_string()).to_vec(), size),
    ])?;
    let (name, points) = (wide(all.get(got[0])?), SIZES.get(got[2])?);
    let mut lf = LOGFONTW { lfHeight: -(points * dpi + 36) / 72, lfWeight: if got[1] & 1 != 0 { 700 } else { 400 }, lfItalic: (got[1] & 2 != 0) as u8, lfFaceName: [0; 32], lfCharSet: DEFAULT_CHARSET, ..*now };
    for (to, from) in lf.lfFaceName[..31].iter_mut().zip(&name) { *to = *from; }
    Some(lf)
}
