//! Windows Update through the Windows Update Agent COM API (documented): look for updates, download and install them.
//! Searching and installing take minutes, so they run in a thread; the window shows `state()`. Installing needs administrator
//! rights: the elevated copy does it (agent.rs) and the thread here reads how far it is.
//! Like the Settings app, the updates Windows installs by itself ("Available updates") are kept apart from the optional
//! ones ("Optional updates": drivers, previews and the like), which are installed only when picked one by one (#335).
use crate::security;
use agent::Step;
use std::sync::Mutex;
use crate::groups::slow::Slow;
use windows::{
    Win32::System::{
        Variant::{VT_DATE, VariantTimeToSystemTime},
        Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
        UpdateAgent::*,
    },
    core::{BSTR, Interface},
};
use windows_sys::Win32::Foundation::SYSTEMTIME;

pub mod agent;
pub mod past;
pub mod when;

/// Where Windows' own page keeps its settings.
const UX: &str = r"SOFTWARE\Microsoft\WindowsUpdate\UX\Settings";

/// An update waiting to be installed.
#[derive(Clone)]
pub struct Found {
    pub id: String, // UpdateID: the same update after another search
    pub title: String,
    pub optional: bool,
    pub driver: bool,
    pub terms: Option<String>, // licence terms nobody has accepted yet
}

#[derive(Clone, Default)]
pub struct State {
    pub busy: Option<String>,      // what is going on right now
    pub found: Option<Vec<Found>>, // the updates waiting; None: not looked yet
    pub picked: Vec<String>,       // the optional updates picked to install, by id
    pub note: String,              // the result of the last action
    pub steps: Vec<(String, Step)>, // how far each update is, by id
    looked: bool,                  // what Windows found last was read once
}

static STATE: Mutex<State> = Mutex::new(State { busy: None, found: None, picked: Vec::new(), note: String::new(), steps: Vec::new(), looked: false });

pub fn state() -> State {
    STATE.lock().map(|s| s.clone()).unwrap_or_default()
}

fn with<T>(f: impl FnOnce(&mut State) -> T) {
    if let Ok(mut s) = STATE.lock() {
        f(&mut s);
    }
}

/// Picks an optional update to install, or unpicks it.
pub fn pick(id: &str) {
    with(|s| match s.picked.iter().position(|p| p == id) {
        Some(i) => _ = s.picked.remove(i),
        None => s.picked.push(id.to_string()),
    });
}

fn session() -> windows::core::Result<IUpdateSession> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&UpdateSession, None, CLSCTX_INPROC_SERVER)
    }
}

/// `online` false: what Windows found last, without asking anybody.
fn search(s: &IUpdateSession, online: bool) -> windows::core::Result<IUpdateCollection> {
    // no Type filter: drivers and firmware too, as Windows Update itself offers them (#100); they land among the optional ones
    unsafe {
        let q = s.CreateUpdateSearcher()?;
        q.SetOnline(online.into())?;
        q.Search(&BSTR::from("IsInstalled=0 and IsHidden=0"))?.Updates()
    }
}

/// A date as the agent gives it (UTC), in local time.
fn local(date: f64) -> Option<SYSTEMTIME> {
    unsafe {
        let (mut utc, mut t) = (std::mem::zeroed(), windows::Win32::Foundation::SYSTEMTIME::default());
        if VariantTimeToSystemTime(date, &mut utc) == 0 { return None; }
        windows::Win32::System::Time::SystemTimeToTzSpecificLocalTime(None, &utc, &mut t).ok()?;
        Some(SYSTEMTIME { wYear: t.wYear, wMonth: t.wMonth, wDayOfWeek: t.wDayOfWeek, wDay: t.wDay, wHour: t.wHour, wMinute: t.wMinute, wSecond: t.wSecond, wMilliseconds: 0 })
    }
}

/// A day as the user's region writes it.
pub fn day(t: &SYSTEMTIME) -> String {
    let mut buf = [0u16; 80];
    let n = unsafe { windows_sys::Win32::Globalization::GetDateFormatEx(std::ptr::null(), 1, t, std::ptr::null(), buf.as_mut_ptr(), 80, std::ptr::null()) }; // DATE_SHORTDATE
    String::from_utf16_lossy(&buf[..(n - 1).max(0) as usize])
}

/// When Windows last looked for updates by itself or on request (local time).
pub fn last_time() -> Option<SYSTEMTIME> {
    unsafe {
        let au: IAutomaticUpdates2 = CoCreateInstance(&AutomaticUpdates, None, CLSCTX_INPROC_SERVER).ok()?;
        let v = au.Results().ok()?.LastSearchSuccessDate().ok()?;
        let v = &v.Anonymous.Anonymous;
        if v.vt != VT_DATE { return None; }
        local(v.Anonymous.date)
    }
}

/// The day of it, "2026-12-22".
pub fn last_check() -> Option<String> { last_time().map(|t| format!("{}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)) }

/// Whether an update waits for a restart.
pub static RESTART: Slow<bool> = Slow::new(|| unsafe {
    _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    CoCreateInstance::<_, ISystemInformation>(&SystemInformation, None, CLSCTX_INPROC_SERVER).and_then(|s| s.RebootRequired()).is_ok_and(|b| b.as_bool())
});

/// Optional: Windows would not install it by itself. It is not selected automatically (`AutoSelectOnWebSites`: driver
/// offers, previews) or is offered only to someone who browses for it (`IUpdate3::BrowseOnly`).
fn is_optional(u: &IUpdate) -> bool {
    unsafe {
        let browse_only = u.cast::<IUpdate3>().and_then(|u| u.BrowseOnly()).is_ok_and(|b| b.as_bool());
        browse_only || u.AutoSelectOnWebSites().is_ok_and(|b| !b.as_bool())
    }
}

fn describe(u: &IUpdate) -> Option<Found> {
    unsafe {
        Some(Found {
            id: u.Identity().ok()?.UpdateID().ok()?.to_string(),
            title: u.Title().ok()?.to_string(),
            optional: is_optional(u),
            driver: u.Type().is_ok_and(|t| t == utDriver),
            terms: u.EulaAccepted().is_ok_and(|b| !b.as_bool()).then(|| u.EulaText().map(|t| t.to_string()).unwrap_or_default()),
        })
    }
}

fn list(c: &IUpdateCollection) -> Vec<Found> {
    unsafe { (0..c.Count().unwrap_or(0)).filter_map(|i| c.get_Item(i).ok()).filter_map(|u| describe(&u)).collect() }
}

/// How many updates Windows would install by itself.
pub fn available(found: &[Found]) -> usize {
    found.iter().filter(|f| !f.optional).count()
}

fn err_text(e: &windows::core::Error) -> String {
    if e.code().0 as u32 == 0x8007_0005 {
        t!("Нужны права администратора", "Administrator rights are needed", ar: "يلزم توفر حقوق المسؤول", ja: "管理者権限が必要です", pt: "São necessários direitos de administrador", zh: "需要管理员权限", es: "Se necesitan permisos de administrador", de: "Administratorrechte sind erforderlich", fr: "Droits d’administrateur requis", tr: "Yönetici izni gerekiyor", tw: "需要系統管理員權限", uk: "Потрібні права адміністратора", pl: "Wymagane są uprawnienia administratora").into()
    } else {
        e.message()
    }
}

/// Reads once what Windows found last; nothing is asked of the internet. An install an earlier window started is followed on.
pub fn first_look(done: impl Fn() + Send + 'static) {
    let mut now = false;
    with(|s| now = !std::mem::replace(&mut s.looked, true));
    if !now { return; }
    if agent::running() { return follow(done, |_| while agent::running() { std::thread::sleep(POLL); }); }
    std::thread::spawn(move || {
        let Ok(c) = session().and_then(|s| search(&s, false)) else { return };
        let t = list(&c);
        with(|s| if s.found.is_none() { s.found = Some(t); });
        done();
    });
}

fn start(what: &str, done: impl FnOnce() + Send + 'static, job: impl FnOnce() -> String + Send + 'static) {
    let mut busy = true;
    with(|s| {
        busy = s.busy.is_some();
        if !busy {
            s.busy = Some(what.to_string());
        }
    });
    if busy {
        return;
    }
    std::thread::spawn(move || {
        let note = job();
        with(|s| (s.busy, s.note) = (None, note));
        done();
    });
}

/// Looks for updates.
pub fn check(done: impl FnOnce() + Send + 'static) {
    start(t!("Поиск обновлений…", "Checking for updates…", ar: "جارٍ التحقق من وجود تحديثات…", ja: "更新プログラムを確認しています…", pt: "Verificando atualizações…", zh: "正在检查更新…", es: "Buscando actualizaciones…", de: "Suche nach Updates …", fr: "Recherche de mises à jour…", tr: "Güncellemeler denetleniyor…", tw: "正在檢查更新…", uk: "Пошук оновлень…", pl: "Sprawdzanie aktualizacji…"), done, || match session().and_then(|s| search(&s, true)) {
        Ok(c) => {
            let t = list(&c);
            let n = available(&t);
            let note = if t.is_empty() {
                t!("Обновлений нет: установлены все", "You're up to date", ar: "جهازك محدّث", ja: "最新の状態です", pt: "Você está atualizado", zh: "已安装所有更新", es: "Estás al día", de: "Sie sind auf dem neuesten Stand", fr: "Votre système est à jour", tr: "Her şey güncel", tw: "您的裝置已是最新狀態", uk: "Оновлень немає: усе встановлено", pl: "Wszystko jest aktualne").into()
            } else {
                tf!("Найдено обновлений: {}", "Updates found: {}", ar: "التحديثات الموجودة: {}", ja: "見つかった更新プログラム: {}", pt: "Atualizações encontradas: {}", zh: "找到更新：{}", es: "Actualizaciones encontradas: {}", de: "Gefundene Updates: {}", fr: "Mises à jour trouvées : {}", tr: "Bulunan güncellemeler: {}", tw: "找到更新：{}", uk: "Знайдено оновлень: {}", pl: "Znalezione aktualizacje: {}", n) + &if n < t.len() { tf!(", необязательных: {}", ", optional: {}", ar: "، اختياري: {}", ja: "、オプション: {}", pt: ", opcionais: {}", zh: "，可选：{}", es: ", opcionales: {}", tw: "，選用：{}", uk: ", необов'язкових: {}", fr: ", facultatives : {}", de: ", optional: {}", tr: ", isteğe bağlı: {}", pl: ", opcjonalne: {}", t.len() - n) } else { String::new() }
            };
            with(|s| {
                s.picked.retain(|p| t.iter().any(|f| f.optional && &f.id == p)); // a pick survives a new search
                s.found = Some(t);
                s.steps.retain(|x| x.1 == Step::Restart);
                s.looked = true;
            });
            RESTART.again();
            note
        }
        Err(e) => tf!("Не удалось проверить: {}", "Could not check: {}", ar: "تعذّر التحقق: {}", ja: "確認できませんでした: {}", pt: "Não foi possível verificar: {}", zh: "无法检查：{}", es: "No se pudo comprobar: {}", de: "Prüfung nicht möglich: {}", fr: "Impossible de rechercher les mises à jour : {}", tr: "Denetlenemedi: {}", tw: "無法檢查：{}", uk: "Не вдалося перевірити: {}", pl: "Nie udało się sprawdzić: {}", err_text(&e)),
    });
}

/// Shows an update's licence terms; they are accepted only by the user's "Yes".
fn agrees(title: &str, terms: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IDYES, MB_DEFBUTTON2, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO};
    // shortcut: a message box cannot scroll, long terms are cut; a scrolling dialog if real updates need it
    let cut: String = terms.chars().take(2000).collect();
    let text = tf!("{cut}\n\nПринять условия лицензии и установить?", "{cut}\n\nAccept the licence terms and install?", ar: "{cut}\n\nهل تقبل شروط الترخيص وتثبّت؟", ja: "{cut}\n\nライセンス条項に同意してインストールしますか?", pt: "{cut}\n\nAceitar os termos de licença e instalar?", zh: "{cut}\n\n接受许可条款并安装吗？", es: "{cut}\n\n¿Aceptar los términos de licencia e instalar?", de: "{cut}\n\nLizenzbedingungen akzeptieren und installieren?", fr: "{cut}\n\nAccepter les termes de la licence et installer ?", tr: "{cut}\n\nLisans koşulları kabul edilip yüklensin mi?", tw: "{cut}\n\n接受授權條款並安裝嗎？", uk: "{cut}\n\nПрийняти умови ліцензії та встановити?", pl: "{cut}\n\nZaakceptować postanowienia licencyjne i zainstalować?");
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let flags = MB_YESNO | MB_DEFBUTTON2 | MB_SETFOREGROUND | MB_TOPMOST;
    unsafe { winrust_common::ask::MessageBoxW(std::ptr::null_mut(), wide(&text).as_ptr(), wide(title).as_ptr(), flags) == IDYES }
}

const POLL: std::time::Duration = std::time::Duration::from_millis(700);

/// Downloads and installs the updates Windows would install by itself (`picked` false), or the optional ones picked.
pub fn install(picked: bool, done: impl Fn() + Send + 'static) {
    let s = state();
    let want: Vec<Found> = s.found.unwrap_or_default().into_iter().filter(|f| if picked { f.optional && s.picked.contains(&f.id) } else { !f.optional }).filter(|f| !s.steps.contains(&(f.id.clone(), Step::Restart))).collect();
    follow(done, move |tell| {
        let ids: Vec<String> = want.into_iter().filter(|f| f.terms.as_ref().is_none_or(|t| agrees(&f.title, t))).map(|f| f.id).take(60).collect();
        if ids.is_empty() { return; }
        with(|s| s.steps = ids.iter().map(|id| (id.clone(), Step::Waiting)).collect());
        tell();
        let copy = std::thread::spawn(move || security::elevated(&["--order".into(), "update".into(), ids.join(",")]));
        while !copy.is_finished() { std::thread::sleep(POLL); }
        if !matches!(copy.join(), Ok(Some(_))) { with(|s| s.steps.clear()); } // Windows asked, and the user said no
    });
}

/// Shows how far the elevated copy is for as long as `wait` lasts, then what came of it.
fn follow(done: impl Fn() + Send + 'static, wait: impl FnOnce(&dyn Fn()) + Send + 'static) {
    let done = std::sync::Arc::new(Mutex::new(done));
    let ping = { let d = done.clone(); move || if let Ok(d) = d.lock() { d(); } };
    let say = ping.clone();
    start(t!("Установка обновлений", "Installing updates", ar: "جارٍ تثبيت التحديثات", ja: "更新プログラムをインストールしています", pt: "Instalando atualizações", zh: "正在安装更新", es: "Instalando actualizaciones", de: "Updates werden installiert", fr: "Installation des mises à jour", tr: "Güncellemeler yükleniyor", tw: "正在安裝更新", uk: "Встановлення оновлень", pl: "Instalowanie aktualizacji"), ping, move || {
        let over = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let watch = { let (over, say) = (over.clone(), say.clone()); std::thread::spawn(move || while !over.load(std::sync::atomic::Ordering::Relaxed) {
            if agent::running() && refresh() { say(); }
            std::thread::sleep(POLL);
        }) };
        wait(&say);
        over.store(true, std::sync::atomic::Ordering::Relaxed);
        _ = watch.join();
        if !state().steps.is_empty() { refresh(); }
        RESTART.again();
        past::HISTORY.again();
        finish()
    });
}

/// Takes over what the elevated copy wrote; true: something is new.
fn refresh() -> bool {
    let now = agent::steps();
    let mut new = false;
    with(|s| { new = !now.is_empty() && s.steps != now; if new { s.steps = now; } });
    new
}

/// What came of an install, in a few words; what is in is no longer in the list, what needs a restart or failed is.
fn finish() -> String {
    let s = state();
    if s.steps.is_empty() { return t!("Установка отменена", "Installation cancelled", tw: "已取消安裝").into(); }
    let is = |id: &str, w: fn(&Step) -> bool| s.steps.iter().any(|x| x.0.eq_ignore_ascii_case(id) && w(&x.1));
    with(|n| {
        if let Some(f) = n.found.as_mut() { f.retain(|f| !is(&f.id, |w| *w == Step::Done)); }
        n.picked.retain(|p| !is(p, |w| matches!(w, Step::Done | Step::Restart)));
        n.steps.retain(|x| x.1 != Step::Done);
    });
    let failed = s.steps.iter().filter(|x| !matches!(x.1, Step::Done | Step::Restart)).count();
    if failed > 0 { return tf!("Не установлено обновлений: {} из {}", "{} of {} updates were not installed", ar: "لم يُثبّت {} من {} تحديثات", ja: "{} / {} 件の更新プログラムをインストールできませんでした", pt: "{} de {} atualizações não foram instaladas", zh: "有 {} 个更新未安装（共 {} 个）", es: "No se instalaron {} de {} actualizaciones", de: "{} von {} Updates wurden nicht installiert", fr: "{} mises à jour sur {} n’ont pas été installées", tr: "{}/{} güncelleme yüklenemedi", tw: "有 {} 個更新未安裝（共 {} 個）", uk: "Не встановлено оновлень: {} із {}", pl: "Niezainstalowane aktualizacje: {} z {}", failed, s.steps.len()); }
    String::new()
}
