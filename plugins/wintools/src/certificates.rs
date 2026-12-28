//! Certificates of the user, or of the computer (`wintools certificates machine`), in place of certmgr.msc and certlm.msc.
use crate::{board::{self, Board, Command, Fail, Place, Row}, gui::*};
use std::{ptr::{null, null_mut}, sync::atomic::{AtomicBool, Ordering::Relaxed}};
use windows_sys::Win32::{Security::Cryptography::*, System::Time::FileTimeToSystemTime};
use winrust_common::{t, tf};

const IMPORT: usize = 1;
const EXPORT: usize = 2;
const DELETE: usize = 3;

static MACHINE: AtomicBool = AtomicBool::new(false);

/// The stores of Windows, as its console names them.
fn stores() -> [(&'static str, &'static str); 7] {
    [
        ("My", t!("Личное", "Personal")),
        ("Root", t!("Доверенные корневые центры", "Trusted Root Authorities")),
        ("CA", t!("Промежуточные центры", "Intermediate Authorities")),
        ("TrustedPublisher", t!("Доверенные издатели", "Trusted Publishers")),
        ("TrustedPeople", t!("Доверенные лица", "Trusted People")),
        ("AuthRoot", t!("Сторонние корневые центры", "Third-Party Root Authorities")),
        ("Disallowed", t!("Недоверенные сертификаты", "Untrusted Certificates")),
    ]
}

/// A store, closed at the end.
struct Store(HCERTSTORE);
impl Drop for Store { fn drop(&mut self) { unsafe { CertCloseStore(self.0, 0) }; } }

fn open(name: &str, write: bool) -> Result<Store, Fail> {
    let place = if MACHINE.load(Relaxed) { CERT_SYSTEM_STORE_LOCAL_MACHINE_ID } else { CERT_SYSTEM_STORE_CURRENT_USER_ID } << CERT_SYSTEM_STORE_LOCATION_SHIFT;
    let how = place | CERT_STORE_OPEN_EXISTING_FLAG | if write { 0 } else { CERT_STORE_READONLY_FLAG };
    let h = unsafe { CertOpenStore(CERT_STORE_PROV_SYSTEM_W, 0, 0, how, w(name).as_ptr().cast()) };
    if h.is_null() { Err(Fail::last()) } else { Ok(Store(h)) }
}

fn name_of(c: *const CERT_CONTEXT, issuer: bool) -> String {
    let mut b = [0u16; 512];
    unsafe { CertGetNameStringW(c, CERT_NAME_SIMPLE_DISPLAY_TYPE, if issuer { CERT_NAME_ISSUER_FLAG } else { 0 }, null(), b.as_mut_ptr(), 512) };
    from_w(&b)
}

fn property(c: *const CERT_CONTEXT, id: u32) -> Vec<u8> {
    let mut n = 0;
    unsafe {
        if CertGetCertificateContextProperty(c, id, null_mut(), &mut n) == 0 { return vec![]; }
        let mut b = vec![0u8; n as usize];
        if CertGetCertificateContextProperty(c, id, b.as_mut_ptr().cast(), &mut n) == 0 { return vec![]; }
        b.truncate(n as usize);
        b
    }
}

fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }

fn unhex(s: &str) -> Vec<u8> { (0..s.len() / 2).filter_map(|i| u8::from_str_radix(s.get(2 * i..2 * i + 2)?, 16).ok()).collect() }

fn day(t: &FILETIME) -> String {
    let mut s = unsafe { std::mem::zeroed() };
    if unsafe { FileTimeToSystemTime(t, &mut s) } == 0 { String::new() } else { format!("{}-{:02}-{:02}", s.wYear, s.wMonth, s.wDay) }
}

fn row(place: usize, c: *const CERT_CONTEXT) -> Row {
    let i = unsafe { &*(*c).pCertInfo };
    let friendly: Vec<u16> = property(c, CERT_FRIENDLY_NAME_PROP_ID).chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
    let print = hex(&property(c, CERT_SHA1_HASH_PROP_ID));
    let mut number = unsafe { std::slice::from_raw_parts(i.SerialNumber.pbData, i.SerialNumber.cbData as usize) }.to_vec();
    number.reverse();
    let (to, by, until) = (name_of(c, false), name_of(c, true), day(&i.NotAfter));
    let private = !property(c, CERT_KEY_PROV_INFO_PROP_ID).is_empty();
    let mut about = vec![
        format!("{}: {to}", t!("Кому выдан", "Issued to")), format!("{}: {by}", t!("Кем выдан", "Issued by")),
        format!("{}: {} – {until}", t!("Действителен", "Valid"), day(&i.NotBefore)),
        format!("{}: {}", t!("Серийный номер", "Serial number"), hex(&number)), format!("{}: {print}", t!("Отпечаток", "Thumbprint")),
    ];
    if private { about.push(t!("Есть закрытый ключ к этому сертификату.", "You have a private key for this certificate.").into()); }
    Row { key: format!("{place} {print}"), cells: vec![to, by, until, from_w(&friendly)], about: about.join("\n"), place, state: private as u32 }
}

/// Gives the certificates of a store to `one`; a store this PC does not have is empty.
fn each(name: &str, mut one: impl FnMut(*const CERT_CONTEXT)) -> Result<(), Fail> {
    let s = match open(name, false) { Ok(s) => s, Err(e) if e.denied => return Err(e), Err(_) => return Ok(()) };
    let mut at = null();
    loop {
        at = unsafe { CertEnumCertificatesInStore(s.0, at) };
        if at.is_null() { return Ok(()); }
        one(at);
    }
}

fn load() -> Result<Vec<Row>, Fail> {
    let mut rows = vec![];
    for (place, (name, _)) in stores().into_iter().enumerate() { each(name, |c| rows.push(row(place, c)))?; }
    Ok(rows)
}

fn ask(h: HWND, id: usize, row: Option<&Row>) -> Option<String> {
    let place = |place: usize| stores()[place].1;
    match id {
        IMPORT => {
            let file = open_file(h, "*.cer;*.crt;*.der;*.pem|*.cer;*.crt;*.der;*.pem|")?;
            let at = board::choose(h, t!("Куда поместить сертификат?", "Where does the certificate go?"), &file.to_string_lossy(), &stores().map(|s| s.1))?;
            Some(format!("{at}\n{}", file.to_string_lossy()))
        }
        EXPORT => {
            let name: String = row?.cells[0].chars().map(|c| if c.is_control() || r#"\/:*?"<>|"#.contains(c) { '_' } else { c }).collect();
            save_file(h, &format!("{name}.cer"), "*.cer|*.cer|").map(|f| f.to_string_lossy().into_owned())
        }
        _ => {
            let r = row?;
            let what = tf!("Удалить сертификат «{}» из «{}»? Вернуть его можно только из файла.", "Delete the certificate {} from {}? Only a file brings it back.", r.cells[0], place(r.place));
            let key = if r.state != 0 { t!("\n\nВместе с ним станет недоступен его закрытый ключ.", "\n\nIts private key can no longer be used either.") } else { "" };
            confirm(h, &(what + key)).then(String::new)
        }
    }
}

/// The certificate in a file: as it is, or in letters between BEGIN and END.
fn decoded(file: &[u8]) -> Option<Vec<u8>> {
    if !file.starts_with(b"-----") { return Some(file.to_vec()); }
    let mut n = 0;
    let ask = |b: *mut u8, n: &mut u32| unsafe { CryptStringToBinaryA(file.as_ptr(), file.len() as u32, CRYPT_STRING_BASE64HEADER, b, n, null_mut(), null_mut()) } != 0;
    if !ask(null_mut(), &mut n) { return None; }
    let mut b = vec![0; n as usize];
    ask(b.as_mut_ptr(), &mut n).then_some(b)
}

/// The certificate with this thumbprint, as `then` takes it. `then` gets a copy it must free.
fn with(key: &str, write: bool, then: impl FnOnce(*const CERT_CONTEXT) -> Result<(), Fail>) -> Result<(), Fail> {
    let gone = || Fail { text: t!("Этого сертификата больше нет.", "This certificate is gone.").into(), denied: false };
    let (place, print) = key.split_once(' ').ok_or_else(gone)?;
    let s = open(stores().get(place.parse::<usize>().unwrap_or(usize::MAX)).ok_or_else(gone)?.0, write)?;
    let print = unhex(print);
    let blob = CRYPT_INTEGER_BLOB { cbData: print.len() as u32, pbData: print.as_ptr().cast_mut() };
    let c = unsafe { CertFindCertificateInStore(s.0, X509_ASN_ENCODING | PKCS_7_ASN_ENCODING, 0, CERT_FIND_SHA1_HASH, (&raw const blob).cast(), null()) };
    if c.is_null() { Err(gone()) } else { then(c) }
}

fn act(id: usize, key: &str, answer: &str) -> Result<(), Fail> {
    let said = |e: std::io::Error| Fail { denied: false, text: e.to_string() };
    match id {
        IMPORT => {
            let Some((at, file)) = answer.split_once('\n') else { return Ok(()) };
            let not = || Fail { denied: false, text: t!("В этом файле нет сертификата.", "There is no certificate in this file.").into() };
            let b = decoded(&std::fs::read(file).map_err(said)?).ok_or_else(not)?;
            let s = open(stores()[at.parse::<usize>().unwrap_or(0)].0, true)?;
            // for a root Windows asks by itself whether it is to be trusted
            if unsafe { CertAddEncodedCertificateToStore(s.0, X509_ASN_ENCODING, b.as_ptr(), b.len() as u32, CERT_STORE_ADD_NEW, null_mut()) } != 0 { return Ok(()); }
            let e = Fail::last();
            Err(if e.denied { e } else if unsafe { GetLastError() } == CRYPT_E_EXISTS as u32 { Fail { denied: false, text: t!("Этот сертификат там уже есть.", "This certificate is already there.").into() } } else { not() })
        }
        EXPORT => with(key, false, |c| {
            let done = std::fs::write(answer, unsafe { std::slice::from_raw_parts((*c).pbCertEncoded, (*c).cbCertEncoded as usize) });
            unsafe { CertFreeCertificateContext(c) };
            done.map_err(said)
        }),
        _ => with(key, true, |c| if unsafe { CertDeleteCertificateFromStore(c) } == 0 { Err(Fail::last()) } else { Ok(()) }), // frees it as well
    }
}

pub fn run(machine: bool) {
    MACHINE.store(machine, Relaxed);
    board::run(Board {
        tool: "certificates",
        title: if machine { t!("Сертификаты компьютера", "Certificates of this computer") } else { t!("Сертификаты", "Certificates") },
        cols: vec![(t!("Кому выдан", "Issued to"), 290), (t!("Кем выдан", "Issued by"), 290), (t!("Действителен до", "Expires"), 130), (t!("Имя", "Friendly name"), 200)],
        places: stores().map(|s| Place { label: s.1, heads: vec![] }).into(),
        commands: vec![
            Command { id: IMPORT, glyph: "\u{E8B5}", label: t!("Импорт", "Import"), row: false },
            Command { id: EXPORT, glyph: "\u{EDE1}", label: t!("Экспорт", "Export"), row: true },
            Command { id: DELETE, glyph: "\u{E74D}", label: t!("Удалить", "Delete"), row: true },
        ],
        open: 0, sort: 0, arg: if machine { "machine".into() } else { String::new() }, idle: String::new, watch: None, load, on: |_, _| true, ask, act,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbprints_go_to_letters_and_back() {
        assert_eq!((hex(&[0, 171, 255]).as_str(), unhex("00abff")), ("00abff", vec![0, 171, 255]));
    }

    /// Reads the roots every Windows has, and writes one of them to a file; no store is changed.
    #[test]
    fn roots_are_read_and_one_is_exported() {
        let rows = load().ok().expect("certificates");
        let r = rows.iter().find(|r| r.place == 1).expect("a root");
        let file = std::env::temp_dir().join(format!("winrust-cert-{}.cer", std::process::id()));
        assert!(act(EXPORT, &r.key, &file.to_string_lossy()).is_ok());
        let b = std::fs::read(&file).unwrap();
        _ = std::fs::remove_file(&file);
        assert!(b.len() > 200 && b[0] == 0x30);
        assert_eq!(decoded(&b), Some(b.clone()));
        assert_eq!(decoded(b"-----BEGIN CERTIFICATE-----\r\nMAA=\r\n-----END CERTIFICATE-----\r\n"), Some(vec![0x30, 0]));
        assert!(act(EXPORT, "1 00", "x").is_err());
    }
}
