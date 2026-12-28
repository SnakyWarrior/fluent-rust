//! What to print on: the printers of this PC, the way the paper lies and how many copies.
use super::{form::{self, Event, Field, Form, What}, wide};
use crate::t;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Foundation::*, Graphics::{Gdi::*, Printing::*}, UI::WindowsAndMessaging::*};

/// A printer that is ready; the caller deletes `dc` and prints each copy itself.
pub struct Job {
    pub dc: HDC,
    pub copies: u16,
    /// The printer writes a file of this kind and has to be told where (`DOCINFOW::lpszOutput`), or Windows asks for it.
    pub file: Option<&'static str>,
}

struct Printer { name: String, port: String }

unsafe fn text(p: *const u16) -> String {
    if p.is_null() { return String::new(); }
    unsafe { String::from_utf16_lossy(std::slice::from_raw_parts(p, (0..).take_while(|&i| *p.add(i) != 0).count())) }
}

fn printers() -> Vec<Printer> {
    const WHERE: u32 = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
    let (mut need, mut n) = (0u32, 0u32);
    unsafe {
        EnumPrintersW(WHERE, null(), 5, null_mut(), 0, &mut need, &mut n);
        let mut b = vec![0u64; (need as usize).div_ceil(8)]; // the records hold pointers
        if need == 0 || EnumPrintersW(WHERE, null(), 5, b.as_mut_ptr().cast(), need, &mut need, &mut n) == 0 { return vec![]; }
        std::slice::from_raw_parts(b.as_ptr().cast::<PRINTER_INFO_5W>(), n as usize).iter().map(|p| Printer { name: text(p.pPrinterName), port: text(p.pPortName) }).collect()
    }
}

fn usual() -> String {
    let (mut b, mut n) = ([0u16; 512], 512);
    unsafe { if GetDefaultPrinterW(b.as_mut_ptr(), &mut n) == 0 { String::new() } else { text(b.as_ptr()) } }
}

/// What a printer on this port writes: only one that asks for a file's name.
fn kind(p: &Printer) -> Option<&'static str> {
    p.port.to_ascii_uppercase().starts_with("PORTPROMPT:").then(|| if p.name.to_ascii_lowercase().contains("pdf") { "pdf" } else { "oxps" })
}

/// The printer's own settings, with the paper upright or lying.
unsafe fn ready(name: &str, lying: bool) -> HDC {
    unsafe {
        let (name, mut p): (_, PRINTER_HANDLE) = (wide(name), std::mem::zeroed());
        if OpenPrinterW(name.as_ptr(), &mut p, null()) == 0 { return null_mut(); }
        let size = DocumentPropertiesW(null_mut(), p, name.as_ptr(), null_mut(), null(), 0);
        let mut b = vec![0u64; (size.max(0) as usize).div_ceil(8)];
        let mode = b.as_mut_ptr().cast::<DEVMODEW>();
        let known = size as usize >= size_of::<DEVMODEW>() && DocumentPropertiesW(null_mut(), p, name.as_ptr(), mode, null(), DM_OUT_BUFFER) == IDOK;
        if known {
            (*mode).dmFields |= DM_ORIENTATION;
            (*mode).Anonymous1.Anonymous1.dmOrientation = if lying { DMORIENT_LANDSCAPE } else { DMORIENT_PORTRAIT } as i16;
            DocumentPropertiesW(null_mut(), p, name.as_ptr(), mode, mode, DM_IN_BUFFER | DM_OUT_BUFFER);
        }
        ClosePrinter(p);
        CreateDCW(null(), name.as_ptr(), null(), if known { mode } else { null() })
    }
}

fn copies(typed: &str) -> Option<u16> { typed.trim().parse().ok().filter(|n| (1..=999).contains(n)) }

/// Asks what to print on; `lying`: how the paper is best for what is printed. None when cancelled.
pub fn ask(owner: HWND, lying: bool) -> Option<Job> {
    let title = t!("Печать", "Print", ar: "طباعة", ja: "印刷", pt: "Imprimir", zh: "打印", cs: "Tisk", es: "Imprimir", de: "Drucken", fr: "Imprimer", tr: "Yazdır", tw: "列印", ko: "인쇄", uk: "Друк", pl: "Drukuj");
    let (all, usual) = (printers(), usual());
    if all.is_empty() {
        let none = t!("Принтеров нет. Добавьте принтер в Параметрах", "There are no printers. Add one in Settings", ar: "لا توجد طابعات. أضف طابعة من الإعدادات", ja: "プリンターがありません。設定で追加してください", pt: "Não há impressoras. Adicione uma nas Configurações", zh: "没有打印机。请在设置中添加", cs: "Žádné tiskárny. Přidejte ji v Nastavení", es: "No hay impresoras. Agregue una en Configuración", de: "Keine Drucker vorhanden. Fügen Sie einen in den Einstellungen hinzu", fr: "Aucune imprimante. Ajoutez-en une dans Paramètres", tr: "Yazıcı yok. Ayarlar'dan ekleyin", tw: "沒有印表機。請在設定中新增", ko: "프린터가 없습니다. 설정에서 추가하세요", uk: "Принтерів немає. Додайте принтер у Параметрах", pl: "Brak drukarek. Dodaj drukarkę w Ustawieniach");
        unsafe { crate::ask::MessageBoxW(owner, wide(none).as_ptr(), wide(title).as_ptr(), MB_OK | MB_ICONINFORMATION) };
        return None;
    }
    let upright = t!("Книжная", "Portrait", ar: "عمودي", ja: "縦", pt: "Retrato", zh: "纵向", cs: "Na výšku", es: "Vertical", de: "Hochformat", fr: "Portrait", tr: "Dikey", tw: "直向", ko: "세로", uk: "Книжкова", pl: "Pionowa");
    let side = t!("Альбомная", "Landscape", ar: "أفقي", ja: "横", pt: "Paisagem", zh: "横向", cs: "Na šířku", es: "Horizontal", de: "Querformat", fr: "Paysage", tr: "Yatay", tw: "橫向", ko: "가로", uk: "Альбомна", pl: "Pozioma");
    let now = all.iter().position(|p| p.name == usual).unwrap_or(0);
    let fields = vec![
        Field { label: t!("Принтер", "Printer", ar: "الطابعة", ja: "プリンター", pt: "Impressora", zh: "打印机", cs: "Tiskárna", es: "Impresora", de: "Drucker", fr: "Imprimante", tr: "Yazıcı", tw: "印表機", ko: "프린터", uk: "Принтер", pl: "Drukarka").into(), what: What::Pick(all.iter().map(|p| p.name.clone()).collect(), now), ..Field::default() },
        Field { label: t!("Ориентация", "Orientation", ar: "الاتجاه", ja: "印刷の向き", pt: "Orientação", zh: "方向", cs: "Orientace", es: "Orientación", de: "Ausrichtung", fr: "Orientation", tr: "Yönlendirme", tw: "方向", ko: "방향", uk: "Орієнтація", pl: "Orientacja").into(), what: What::Pick(vec![upright.into(), side.into()], lying.into()), ..Field::default() },
        Field { label: t!("Копии", "Copies", ar: "النسخ", ja: "部数", pt: "Cópias", zh: "份数", cs: "Kopie", es: "Copias", de: "Exemplare", fr: "Copies", tr: "Kopya sayısı", tw: "份數", ko: "매수", uk: "Копії", pl: "Kopie").into(), text: "1".into(), ..Field::default() },
    ];
    let mut job = None;
    form::run(owner, Form { title: title.into(), wide: 420, fields, ok: title.into(), ..Form::default() }, &mut |f, e| {
        let v = f.values();
        match e {
            Event::Changed => { f.say(""); f.ready(copies(&v[2]).is_some()); }
            Event::Ok => if let (Some(copies), Some(p)) = (copies(&v[2]), v[0].parse().ok().and_then(|i: usize| all.get(i))) {
                let dc = unsafe { ready(&p.name, v[1] == "1") };
                if dc.is_null() { f.say(&std::io::Error::last_os_error().to_string()); } else { job = Some(Job { dc, copies, file: kind(p) }); }
            },
            _ => {}
        }
        job.is_some()
    });
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_printer_that_asks_for_a_file_gets_one() {
        let p = |name: &str, port: &str| kind(&Printer { name: name.into(), port: port.into() });
        assert_eq!(p("Microsoft Print to PDF", "PORTPROMPT:"), Some("pdf"));
        assert_eq!(p("Microsoft XPS Document Writer", "PORTPROMPT:"), Some("oxps"));
        assert_eq!(p("Office PDF Laser", "USB001"), None);
    }

    #[test]
    fn copies_are_a_number_from_one() {
        assert_eq!((copies(" 3 "), copies("0"), copies("-1"), copies("x"), copies("1000")), (Some(3), None, None, None, None));
    }

    /// Asks the printers of this PC, whatever they are; nothing is printed.
    #[test]
    fn a_printer_with_a_name_gives_a_page_the_way_it_was_asked() {
        for p in printers().iter().filter(|p| kind(p).is_some()) {
            for lying in [false, true] {
                let dc = unsafe { ready(&p.name, lying) };
                if dc.is_null() { continue; }
                let (w, h) = unsafe { (GetDeviceCaps(dc, HORZRES as i32), GetDeviceCaps(dc, VERTRES as i32)) };
                assert_eq!(w > h, lying, "{}: {w} x {h}", p.name);
                unsafe { DeleteDC(dc) };
            }
        }
    }
}
