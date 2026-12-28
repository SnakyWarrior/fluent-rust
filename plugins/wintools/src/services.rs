//! Services: what runs in the background, started, stopped and given its startup type.
use crate::{board::{self, Board, Command, Fail, Row}, gui::*};
use std::{ptr::{null, null_mut}, time::{Duration, Instant}};
use windows_sys::Win32::System::Services::*;
use winrust_common::{t, tf};

const START: usize = 1;
const STOP: usize = 2;
const RESTART: usize = 3;
const TYPE: usize = 4;

const RUNNING: u32 = 1; // or on its way
const CAN_STOP: u32 = 2;
const DISABLED: u32 = 4;

/// A handle of the service manager, closed at the end.
struct Sc(SC_HANDLE);
impl Drop for Sc { fn drop(&mut self) { unsafe { CloseServiceHandle(self.0) }; } }

fn manager() -> Result<Sc, Fail> {
    let h = unsafe { OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE) };
    if h.is_null() { Err(Fail::last()) } else { Ok(Sc(h)) }
}

fn open(m: &Sc, name: &str, rights: u32) -> Result<Sc, Fail> {
    let h = unsafe { OpenServiceW(m.0, w(name).as_ptr(), rights) };
    if h.is_null() { Err(Fail::last()) } else { Ok(Sc(h)) }
}

/// Startup types in the order they are offered: (name, SERVICE_ start type, delayed).
fn types() -> [(&'static str, u32, bool); 4] {
    [
        (t!("Автоматически", "Automatic", ar: "تلقائي", ja: "自動", pt: "Automático", zh: "自动", es: "Automático", de: "Automatisch", fr: "Automatique", tr: "Otomatik", tw: "自動", ko: "자동", uk: "Автоматично", pl: "Automatyczny"), SERVICE_AUTO_START, false),
        (t!("Автоматически (отложенный запуск)", "Automatic (delayed start)", ar: "تلقائي (بدء متأخر)", ja: "自動 (遅延開始)", pt: "Automático (início atrasado)", zh: "自动（延迟启动）", es: "Automático (inicio retrasado)", de: "Automatisch (verzögerter Start)", fr: "Automatique (début différé)", tr: "Otomatik (gecikmeli başlatma)", tw: "自動 (延遲開始)", ko: "자동(지연된 시작)", uk: "Автоматично (відкладений запуск)", pl: "Automatyczny (opóźnione uruchomienie)"), SERVICE_AUTO_START, true),
        (t!("Вручную", "Manual", ar: "يدوي", ja: "手動", pt: "Manual", zh: "手动", es: "Manual", de: "Manuell", fr: "Manuel", tr: "El ile", tw: "手動", ko: "수동", uk: "Вручну", pl: "Ręczny"), SERVICE_DEMAND_START, false),
        (t!("Отключена", "Disabled", ar: "معطل", ja: "無効", pt: "Desabilitado", zh: "禁用", es: "Deshabilitado", de: "Deaktiviert", fr: "Désactivé", tr: "Devre dışı", tw: "已停用", ko: "사용 안 함", uk: "Вимкнено", pl: "Wyłączony"), SERVICE_DISABLED, false),
    ]
}

fn status_text(state: u32) -> &'static str {
    match state {
        SERVICE_RUNNING => t!("Работает", "Running", ar: "قيد التشغيل", ja: "実行中", pt: "Em execução", zh: "正在运行", es: "En ejecución", de: "Wird ausgeführt", fr: "En cours d’exécution", tr: "Çalışıyor", tw: "執行中", ko: "실행 중", uk: "Працює", pl: "Uruchomiona"),
        SERVICE_STOPPED => "",
        SERVICE_PAUSED => t!("Приостановлена", "Paused", ar: "متوقف مؤقتًا", ja: "一時停止", pt: "Em pausa", zh: "已暂停", es: "En pausa", de: "Angehalten", fr: "Suspendu", tr: "Duraklatıldı", tw: "已暫停", ko: "일시 중지됨", uk: "Призупинено", pl: "Wstrzymana"),
        _ => "…",
    }
}

/// QueryServiceConfig and its kin say how much room they want first.
fn buffer(ask: impl Fn(*mut u8, u32, *mut u32) -> i32) -> Option<Vec<u64>> {
    let mut need = 0;
    ask(null_mut(), 0, &mut need);
    let mut b = vec![0u64; need as usize / 8 + 1];
    (ask(b.as_mut_ptr().cast(), (b.len() * 8) as u32, &mut need) != 0).then_some(b)
}

struct Config { start: usize, account: String, path: String, about: String }

fn config(s: &Sc) -> Option<Config> {
    unsafe {
        let b = buffer(|p, n, need| QueryServiceConfigW(s.0, p.cast(), n, need))?;
        let c = &*b.as_ptr().cast::<QUERY_SERVICE_CONFIGW>();
        let more = |what| buffer(|p, n, need| QueryServiceConfig2W(s.0, what, p, n, need));
        let delayed = more(SERVICE_CONFIG_DELAYED_AUTO_START_INFO).is_some_and(|b| (*b.as_ptr().cast::<SERVICE_DELAYED_AUTO_START_INFO>()).fDelayedAutostart != 0);
        let about = more(SERVICE_CONFIG_DESCRIPTION).map(|b| str_at((*b.as_ptr().cast::<SERVICE_DESCRIPTIONW>()).lpDescription)).unwrap_or_default();
        let start = types().iter().position(|t| t.1 == c.dwStartType && t.2 == (delayed && c.dwStartType == SERVICE_AUTO_START)).unwrap_or(usize::MAX);
        Some(Config { start, account: str_at(c.lpServiceStartName), path: str_at(c.lpBinaryPathName), about })
    }
}

pub(crate) const PROGRAMS: ENUM_SERVICE_TYPE = SERVICE_WIN32;
pub(crate) const DRIVERS: ENUM_SERVICE_TYPE = SERVICE_DRIVER;

fn load() -> Result<Vec<Row>, Fail> { all(PROGRAMS) }

/// The services of a kind, `PROGRAMS` or `DRIVERS`.
pub(crate) fn all(kinds: ENUM_SERVICE_TYPE) -> Result<Vec<Row>, Fail> {
    let m = manager()?;
    let (mut need, mut count, mut from) = (0, 0, 0);
    let mut b: Vec<u64> = vec![0; 32768]; // 256 KB, the most one call gives
    let mut rows = vec![];
    loop {
        let ok = unsafe { EnumServicesStatusExW(m.0, SC_ENUM_PROCESS_INFO, kinds, SERVICE_STATE_ALL, b.as_mut_ptr().cast(), (b.len() * 8) as u32, &mut need, &mut count, &mut from, null()) } != 0;
        let code = unsafe { GetLastError() };
        if !ok && code != ERROR_MORE_DATA { return Err(Fail::os(code)); }
        for s in unsafe { std::slice::from_raw_parts(b.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(), count as usize) } {
            let (name, shown, st) = unsafe { (str_at(s.lpServiceName), str_at(s.lpDisplayName), s.ServiceStatusProcess) };
            let c = open(&m, &name, SERVICE_QUERY_CONFIG).ok().and_then(|h| config(&h));
            let c = c.unwrap_or(Config { start: usize::MAX, account: String::new(), path: String::new(), about: String::new() });
            let kind = types().get(c.start).map_or("", |t| t.0);
            let running = st.dwCurrentState != SERVICE_STOPPED;
            let state = if running { RUNNING } else { 0 } | if st.dwControlsAccepted & SERVICE_ACCEPT_STOP != 0 { CAN_STOP } else { 0 } | if c.start == 3 { DISABLED } else { 0 };
            let id = if st.dwProcessId != 0 { format!(" · PID {}", st.dwProcessId) } else { String::new() };
            rows.push(Row { cells: vec![shown, status_text(st.dwCurrentState).into(), kind.into(), c.account], about: format!("{}\n\n{name}{id}\n{}", c.about, c.path).trim().to_string(), key: name, state, ..Row::default() });
        }
        if ok { return Ok(rows); }
    }
}

fn on(id: usize, r: &Row) -> bool {
    match id {
        START => r.state & (RUNNING | DISABLED) == 0,
        STOP | RESTART => r.state & (RUNNING | CAN_STOP) == RUNNING | CAN_STOP,
        _ => true,
    }
}

/// The running services that need `name`: (name, shown name), in the order they must stop.
fn dependents(m: &Sc, name: &str) -> Vec<(String, String)> {
    let Ok(s) = open(m, name, SERVICE_ENUMERATE_DEPENDENTS) else { return vec![] };
    let (mut need, mut n) = (0, 0);
    unsafe {
        EnumDependentServicesW(s.0, SERVICE_ACTIVE, null_mut(), 0, &mut need, &mut n);
        let mut b = vec![0u64; need as usize / 8 + 1];
        if EnumDependentServicesW(s.0, SERVICE_ACTIVE, b.as_mut_ptr().cast(), (b.len() * 8) as u32, &mut need, &mut n) == 0 { return vec![]; }
        std::slice::from_raw_parts(b.as_ptr().cast::<ENUM_SERVICE_STATUSW>(), n as usize).iter().map(|d| (str_at(d.lpServiceName), str_at(d.lpDisplayName))).collect()
    }
}

fn ask(h: HWND, id: usize, row: Option<&Row>) -> Option<String> {
    let r = row?;
    let name = &r.cells[0];
    match id {
        TYPE => {
            let now = tf!("Сейчас: {}", "Now: {}", ar: "الآن: {}", ja: "現在: {}", pt: "Agora: {}", zh: "当前：{}", es: "Ahora: {}", de: "Derzeit: {}", fr: "Actuellement : {}", tr: "Şu an: {}", tw: "目前：{}", ko: "현재: {}", uk: "Зараз: {}", pl: "Teraz: {}", r.cells[2]);
            board::choose(h, name, &now, &types().map(|t| t.0)).map(|i| i.to_string())
        }
        STOP | RESTART => {
            let also = manager().map(|m| dependents(&m, &r.key)).unwrap_or_default();
            if also.is_empty() { return Some(String::new()); }
            let list = also.into_iter().map(|d| d.1).collect::<Vec<_>>().join("\n");
            let text = tf!("Вместе со службой «{}» остановятся:\n\n{}\n\nПродолжить?", "These services stop together with {}:\n\n{}\n\nContinue?", ar: "ستتوقف هذه الخدمات مع {}:\n\n{}\n\nهل تريد المتابعة؟", ja: "{} とともに次のサービスも停止します:\n\n{}\n\n続行しますか?", pt: "Estes serviços param junto com {}:\n\n{}\n\nContinuar?", zh: "以下服务将随 {} 一起停止：\n\n{}\n\n是否继续？", es: "Estos servicios se detienen junto con {}:\n\n{}\n\n¿Continuar?", de: "Diese Dienste werden zusammen mit {} beendet:\n\n{}\n\nFortfahren?", fr: "Ces services s’arrêtent avec {} :\n\n{}\n\nContinuer ?", tr: "Şu hizmetler {} ile birlikte durur:\n\n{}\n\nDevam edilsin mi?", tw: "下列服務會隨 {} 一起停止：\n\n{}\n\n要繼續嗎？", ko: "다음 서비스가 {}와(과) 함께 중지됩니다.\n\n{}\n\n계속할까요?", uk: "Разом зі службою {} зупиняться:\n\n{}\n\nПродовжити?", pl: "Razem z usługą {} zatrzymają się:\n\n{}\n\nKontynuować?", name, list);
            confirm(h, &text).then(String::new)
        }
        _ => Some(String::new()),
    }
}

/// Waits until the service is in `state`.
fn reach(s: &Sc, state: u32) -> Result<(), Fail> {
    let from = Instant::now();
    loop {
        let mut st: SERVICE_STATUS = unsafe { std::mem::zeroed() };
        if unsafe { QueryServiceStatus(s.0, &mut st) } == 0 { return Err(Fail::last()); }
        if st.dwCurrentState == state { return Ok(()); }
        // it gave up at once
        if state == SERVICE_RUNNING && st.dwCurrentState == SERVICE_STOPPED && st.dwWin32ExitCode != 0 { return Err(Fail::os(st.dwWin32ExitCode)); }
        if from.elapsed() > Duration::from_secs(30) { return Err(Fail::os(ERROR_SERVICE_REQUEST_TIMEOUT)); }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn start(m: &Sc, name: &str) -> Result<(), Fail> {
    let s = open(m, name, SERVICE_START | SERVICE_QUERY_STATUS)?;
    if unsafe { StartServiceW(s.0, 0, null()) } == 0 && unsafe { GetLastError() } != ERROR_SERVICE_ALREADY_RUNNING { return Err(Fail::last()); }
    reach(&s, SERVICE_RUNNING)
}

fn stop(m: &Sc, name: &str) -> Result<(), Fail> {
    let s = open(m, name, SERVICE_STOP | SERVICE_QUERY_STATUS)?;
    let mut st: SERVICE_STATUS = unsafe { std::mem::zeroed() };
    if unsafe { ControlService(s.0, SERVICE_CONTROL_STOP, &mut st) } == 0 && unsafe { GetLastError() } != ERROR_SERVICE_NOT_ACTIVE { return Err(Fail::last()); }
    reach(&s, SERVICE_STOPPED)
}

fn act(id: usize, name: &str, answer: &str) -> Result<(), Fail> {
    let m = manager()?;
    match id {
        START => start(&m, name),
        STOP | RESTART => {
            let also = dependents(&m, name);
            for (d, _) in &also { stop(&m, d)?; }
            stop(&m, name)?;
            if id == STOP { return Ok(()); }
            start(&m, name)?;
            also.iter().rev().try_for_each(|(d, _)| start(&m, d))
        }
        _ => {
            let Some(&(_, kind, delayed)) = answer.parse().ok().and_then(|i: usize| types().get(i).copied()).as_ref() else { return Ok(()) };
            let s = open(&m, name, SERVICE_CHANGE_CONFIG)?;
            unsafe {
                if ChangeServiceConfigW(s.0, SERVICE_NO_CHANGE, kind, SERVICE_NO_CHANGE, null(), null(), null_mut(), null(), null(), null(), null()) == 0 { return Err(Fail::last()); }
                let d = SERVICE_DELAYED_AUTO_START_INFO { fDelayedAutostart: delayed as i32 };
                // of an automatic service only: Windows refuses it for the others
                if kind == SERVICE_AUTO_START && ChangeServiceConfig2W(s.0, SERVICE_CONFIG_DELAYED_AUTO_START_INFO, (&raw const d).cast()) == 0 { return Err(Fail::last()); }
            }
            Ok(())
        }
    }
}

pub fn run() {
    board::run(Board {
        tool: "services",
        title: t!("Службы", "Services", ar: "الخدمات", ja: "サービス", pt: "Serviços", zh: "服务", es: "Servicios", de: "Dienste", fr: "Services", tr: "Hizmetler", tw: "服務", ko: "서비스", uk: "Служби", pl: "Usługi"),
        cols: vec![
            (t!("Имя", "Name", ar: "الاسم", ja: "名前", pt: "Nome", zh: "名称", es: "Nombre", de: "Name", fr: "Nom", tr: "Ad", tw: "名稱", ko: "이름", uk: "Ім’я", pl: "Nazwa"), 400),
            (t!("Состояние", "Status", ar: "الحالة", ja: "状態", pt: "Status", zh: "状态", es: "Estado", de: "Status", fr: "État", tr: "Durum", tw: "狀態", ko: "상태", uk: "Стан", pl: "Stan"), 130),
            (type_label(), 230),
            (t!("Вход от имени", "Log on as", ar: "تسجيل الدخول باسم", ja: "ログオン", pt: "Fazer logon como", zh: "登录为", es: "Iniciar sesión como", de: "Anmelden als", fr: "Ouvrir une session en tant que", tr: "Oturum açma hesabı", tw: "登入身分", ko: "다음으로 로그온", uk: "Вхід як", pl: "Logowanie jako"), 220),
        ],
        places: vec![],
        commands: vec![
            Command { id: START, glyph: "\u{E768}", label: t!("Запустить", "Start", ar: "بدء", ja: "開始", pt: "Iniciar", zh: "启动", es: "Iniciar", de: "Starten", fr: "Démarrer", tr: "Başlat", tw: "啟動", ko: "시작", uk: "Запустити", pl: "Uruchom"), row: true },
            Command { id: STOP, glyph: "\u{E71A}", label: t!("Остановить", "Stop", ar: "إيقاف", ja: "停止", pt: "Parar", zh: "停止", es: "Detener", de: "Beenden", fr: "Arrêter", tr: "Durdur", tw: "停止", ko: "중지", uk: "Зупинити", pl: "Zatrzymaj"), row: true },
            Command { id: RESTART, glyph: "\u{E777}", label: t!("Перезапустить", "Restart", ar: "إعادة التشغيل", ja: "再起動", pt: "Reiniciar", zh: "重启", es: "Reiniciar", de: "Neu starten", fr: "Redémarrer", tr: "Yeniden başlat", tw: "重新啟動", ko: "다시 시작", uk: "Перезапустити", pl: "Uruchom ponownie"), row: true },
            Command { id: TYPE, glyph: "\u{E713}", label: type_label(), row: true },
        ],
        open: TYPE, sort: 0, arg: String::new(), idle: String::new, watch: None, load, on, ask, act,
    });
}

fn type_label() -> &'static str { t!("Тип запуска", "Startup type", ar: "نوع بدء التشغيل", ja: "スタートアップの種類", pt: "Tipo de inicialização", zh: "启动类型", es: "Tipo de inicio", de: "Starttyp", fr: "Type de démarrage", tr: "Başlangıç türü", tw: "啟動類型", ko: "시작 유형", uk: "Тип запуску", pl: "Typ uruchomienia") }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_a_service_can_do_is_offered() {
        let r = |state| Row { key: String::new(), cells: vec![], about: String::new(), state, ..Row::default() };
        let can = |state| [START, STOP, RESTART, TYPE].map(|c| on(c, &r(state)));
        assert_eq!(can(0), [true, false, false, true]);
        assert_eq!(can(DISABLED), [false, false, false, true]);
        assert_eq!(can(RUNNING | CAN_STOP), [false, true, true, true]);
        assert_eq!(can(RUNNING), [false, false, false, true], "some never stop");
    }

    #[test]
    fn the_services_of_this_pc_are_read() {
        let rows = load().ok().expect("a list");
        let rpc = rows.iter().find(|r| r.key.eq_ignore_ascii_case("RpcSs")).expect("RPC is always there");
        assert!(rpc.state & RUNNING != 0 && !rpc.cells[2].is_empty());
    }
}
