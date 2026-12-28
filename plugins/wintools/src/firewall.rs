//! Firewall rules: what may come in and go out, in place of "Windows Defender Firewall with Advanced Security" (wf.msc).
//! Several rules may bear one name, so a rule is told by all it says (`Rule::key`), never by its name alone.
use crate::{board::{self, Board, Command, Fail, Field, Place, Row}, gui::*};
use windows::{
    Win32::{Foundation::{VARIANT_BOOL, VARIANT_TRUE}, NetworkManagement::WindowsFirewall::*, System::{Com::*, Ole::IEnumVARIANT, Variant::VARIANT}, UI::Shell::SHLoadIndirectString},
    core::{BSTR, HSTRING, Interface},
};
use winrust_common::{t, tf};

const NEW: usize = 1;
const EDIT: usize = 2;
const TOGGLE: usize = 3;
const DELETE: usize = 4;

const ON: u32 = 1;
const FIXED: u32 = 2; // put there by an organisation: only it can change it

/// The numbers of the protocols that are offered, and their names.
const PROTOCOLS: [(i32, &str); 5] = [(256, "*"), (6, "TCP"), (17, "UDP"), (1, "ICMPv4"), (58, "ICMPv6")];

#[derive(Clone, Default, PartialEq, Debug)]
struct Rule { name: String, about: String, group: String, app: String, service: String, protocol: i32, ports: String, far: String, out: bool, allow: bool, on: bool, profiles: i32 }

impl Rule {
    /// Tells it from the other rules. Whether it is on is not part of it: that changes.
    fn key(&self) -> String {
        [&self.name, &self.group, &self.app, &self.service, &self.ports, &self.far].map(String::as_str).join("\u{1}") + &format!("\u{1}{} {} {} {}", self.protocol, self.out, self.allow, self.profiles)
    }

    fn read(r: &INetFwRule) -> windows::core::Result<Self> {
        unsafe {
            let or = |t: windows::core::Result<BSTR>| t.map(|t| t.to_string()).unwrap_or_default();
            Ok(Self {
                name: r.Name()?.to_string(), about: or(r.Description()), group: or(r.Grouping()), app: or(r.ApplicationName()), service: or(r.ServiceName()),
                protocol: r.Protocol()?, ports: or(r.LocalPorts()), far: or(r.RemoteAddresses()), out: r.Direction()? == NET_FW_RULE_DIR_OUT,
                allow: r.Action()? == NET_FW_ACTION_ALLOW, on: r.Enabled()?.as_bool(), profiles: r.Profiles()?,
            })
        }
    }

    fn row(self) -> Row {
        let key = self.key();
        let what = if self.app.is_empty() { &self.service } else { &self.app };
        let cells = vec![
            named(&self.name), yes(self.on).into(), action(self.allow).into(), protocol(self.protocol), if matches!(self.ports.as_str(), "" | "*") { any().into() } else { self.ports.clone() },
            networks(self.profiles), if what.is_empty() { any().into() } else { what.clone() },
        ];
        let about = [
            named(&self.about), String::new(), named(&self.group), format!("{}: {}", t!("Программа", "Program"), cells[6]), format!("{}: {}", t!("Удалённые адреса", "Remote addresses"), if self.far == "*" { any() } else { &self.far }),
        ].join("\n").trim().to_string();
        Row { key, cells, about, state: if self.on { ON } else { 0 } | if self.group.starts_with("GPO") { FIXED } else { 0 }, place: self.out as usize }
    }
}

fn any() -> &'static str { t!("Любые", "Any") }
fn yes(on: bool) -> &'static str { if on { t!("Да", "Yes") } else { t!("Нет", "No") } }
fn action(allow: bool) -> &'static str { if allow { t!("Разрешить", "Allow") } else { t!("Блокировать", "Block") } }

fn protocol(n: i32) -> String {
    match PROTOCOLS.iter().find(|p| p.0 == n) { Some((256, _)) => any().into(), Some((_, name)) => (*name).into(), None => n.to_string() }
}

/// The kinds of networks a rule is for.
fn networks(bits: i32) -> String {
    let all = [(1, t!("Домен", "Domain")), (2, t!("Частная", "Private")), (4, t!("Общедоступная", "Public"))];
    if all.iter().all(|k| bits & k.0 != 0) { return t!("Все", "All").into(); }
    all.into_iter().filter(|k| bits & k.0 != 0).map(|k| k.1).collect::<Vec<_>>().join(", ")
}

/// "@FirewallAPI.dll,-80200" or "@{an app?ms-resource:…}" as the text it stands for.
fn named(s: &str) -> String {
    if !s.starts_with('@') { return s.into(); }
    let mut b = [0u16; 512];
    match unsafe { SHLoadIndirectString(&HSTRING::from(s), &mut b, None) } { Ok(()) => from_w(&b), Err(_) => s.trim_start_matches("@{").split('_').next().unwrap_or_default().into() } // its app is gone: the name of the app
}

fn rules() -> Result<INetFwRules, Fail> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED); // already done on this thread: fine
        let p: INetFwPolicy2 = CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER)?;
        Ok(p.Rules()?)
    }
}

/// Gives every rule to `one` until it says to stop.
fn each(rules: &INetFwRules, mut one: impl FnMut(INetFwRule) -> bool) -> Result<(), Fail> {
    unsafe {
        let list: IEnumVARIANT = rules._NewEnum()?.cast()?;
        loop {
            let (mut v, mut n) = ([VARIANT::default()], 0);
            if list.Next(&mut v, &mut n).is_err() || n == 0 { return Ok(()); }
            if let Ok(r) = IDispatch::try_from(&v[0]).and_then(|d| d.cast::<INetFwRule>()) && !one(r) { return Ok(()); }
        }
    }
}

fn load() -> Result<Vec<Row>, Fail> {
    let mut rows = vec![];
    each(&rules()?, |r| { rows.extend(Rule::read(&r).map(Rule::row)); true })?;
    Ok(rows)
}

fn find(rules: &INetFwRules, key: &str) -> Result<INetFwRule, Fail> {
    let mut found = None;
    each(rules, |r| {
        if Rule::read(&r).is_ok_and(|x| x.key() == key) { found = Some(r); }
        found.is_none()
    })?;
    found.ok_or_else(|| Fail { text: t!("Этого правила больше нет.", "This rule is gone.").into(), denied: false })
}

fn on(id: usize, r: &Row) -> bool { id == NEW || r.state & FIXED == 0 }

/// "80", "80,443", "5000-5010" and lists of these; nothing: all.
fn ports_fit(ports: &str) -> bool {
    let port = |p: &str| p.trim().parse::<u16>().ok();
    ports.trim().is_empty() || ports.split(',').all(|p| match p.split_once('-') { Some((a, b)) => port(a).zip(port(b)).is_some_and(|(a, b)| a <= b), None => port(p).is_some() })
}

/// What is wrong with the answers of `ask`: name, direction, action, program, protocol, ports.
fn wrong(v: &[String]) -> Result<(), String> {
    if v[0].trim().is_empty() || v[0].contains('|') || v[0].trim().eq_ignore_ascii_case("all") { return Err(t!("Такое имя не подходит.", "This name cannot be used.").into()); }
    let app = v[3].trim();
    if !app.is_empty() && !app.starts_with('%') && !app.eq_ignore_ascii_case("system") && !std::path::Path::new(app).is_file() { return Err(t!("Такой программы нет.", "There is no such program.").into()); }
    let has_ports = matches!(v[4].as_str(), "1" | "2"); // TCP and UDP
    if !v[5].trim().is_empty() && !(has_ports && ports_fit(&v[5])) { return Err(t!("Порты: 80, 443 или 5000-5010, для TCP и UDP.", "Ports are written 80, 443 or 5000-5010, for TCP and UDP.").into()); }
    Ok(())
}

fn ask(h: HWND, id: usize, row: Option<&Row>) -> Option<String> {
    match id {
        TOGGLE => Some((row?.state & ON == 0).to_string()),
        DELETE => confirm(h, &tf!("Удалить правило «{}»?", "Delete the rule {}?", row?.cells[0])).then(String::new),
        _ => {
            let old = row.and_then(|r| rules().ok().and_then(|all| find(&all, &r.key).ok()).and_then(|r| Rule::read(&r).ok()));
            if id == EDIT && old.is_none() { return None; }
            let r = old.unwrap_or(Rule { protocol: 6, allow: true, ..Rule::default() });
            let kinds = PROTOCOLS.map(|p| if p.0 == 256 { any() } else { p.1 });
            // a protocol that is not among those offered stays as it is: the rule is then changed but for this
            let at = PROTOCOLS.iter().position(|p| p.0 == r.protocol)?;
            // words of Windows such as "RPC" are kept by leaving the field alone
            let (ports, words) = if r.ports == "*" { (String::new(), String::new()) } else if ports_fit(&r.ports) { (r.ports.clone(), String::new()) } else { (String::new(), r.ports.clone()) };
            let fields = [
                Field::Line(t!("Имя", "Name"), r.name.clone()),
                Field::Pick(t!("Направление", "Direction"), &[t!("Входящие", "Inbound"), t!("Исходящие", "Outbound")], r.out as usize),
                Field::Pick(t!("Действие", "Action"), &[action(true), action(false)], !r.allow as usize),
                Field::File(t!("Программа (пусто: любая)", "Program (empty: any)"), r.app.clone()),
                Field::Pick(t!("Протокол", "Protocol"), &kinds, at),
                Field::Line(t!("Локальные порты (пусто: любые)", "Local ports (empty: any)"), ports),
            ];
            let mut v = board::form(h, t!("Правило брандмауэра", "Firewall rule"), &fields, wrong)?;
            if v[5].trim().is_empty() && v[4] == at.to_string() { v[5] = words; }
            Some(v.join("\n"))
        }
    }
}

/// Writes the answers of `ask` into a rule.
fn fill(r: &INetFwRule, answer: &str) -> Result<(), Fail> {
    let v: Vec<&str> = answer.split('\n').map(str::trim).collect();
    let [name, out, block, app, kind, ports] = v[..] else { return Ok(()) };
    let kind = PROTOCOLS.get(kind.parse::<usize>().unwrap_or(0)).map_or(256, |p| p.0);
    unsafe {
        r.SetName(&BSTR::from(name))?;
        r.SetDirection(if out == "1" { NET_FW_RULE_DIR_OUT } else { NET_FW_RULE_DIR_IN })?;
        r.SetAction(if block == "1" { NET_FW_ACTION_BLOCK } else { NET_FW_ACTION_ALLOW })?;
        if !app.is_empty() || !r.ApplicationName()?.is_empty() { r.SetApplicationName(&BSTR::from(app))?; }
        if r.Protocol()? != kind {
            // ports of the old protocol would not let it change
            if !r.LocalPorts()?.is_empty() { r.SetLocalPorts(&BSTR::from("*"))?; }
            r.SetProtocol(kind)?;
        }
        if matches!(kind, 6 | 17) { r.SetLocalPorts(&BSTR::from(if ports.is_empty() { "*" } else { ports }))?; }
    }
    Ok(())
}

fn act(id: usize, key: &str, answer: &str) -> Result<(), Fail> {
    let all = rules()?;
    unsafe {
        if id == NEW {
            let r: INetFwRule = CoCreateInstance(&NetFwRule, None, CLSCTX_INPROC_SERVER)?;
            fill(&r, answer)?;
            r.SetEnabled(VARIANT_TRUE)?;
            return Ok(all.Add(&r)?);
        }
        let r = find(&all, key)?;
        match id {
            TOGGLE => r.SetEnabled(if answer == "true" { VARIANT_TRUE } else { VARIANT_BOOL(0) })?,
            EDIT => fill(&r, answer)?,
            _ => {
                // rules are removed by name, and another may bear the same: this one gets a name of its own first
                let (name, own) = (r.Name()?, BSTR::from(format!("winrust-delete-{}", std::process::id())));
                r.SetName(&own)?;
                if let Err(e) = all.Remove(&own) {
                    _ = r.SetName(&name);
                    return Err(e.into());
                }
            }
        }
    }
    Ok(())
}

pub fn run() {
    let place = |label| Place { label, heads: vec![] };
    board::run(Board {
        tool: "firewall",
        title: t!("Брандмауэр", "Firewall"),
        cols: vec![
            (t!("Имя", "Name"), 300), (t!("Включено", "Enabled"), 80), (t!("Действие", "Action"), 95), (t!("Протокол", "Protocol"), 85),
            (t!("Порты", "Local ports"), 110), (t!("Сети", "Profile"), 120), (t!("Программа", "Program"), 320),
        ],
        places: vec![place(t!("Правила для входящих", "Inbound rules")), place(t!("Правила для исходящих", "Outbound rules"))],
        commands: vec![
            Command { id: NEW, glyph: "\u{E710}", label: t!("Создать", "New rule"), row: false },
            Command { id: EDIT, glyph: "\u{E70F}", label: t!("Изменить", "Edit"), row: true },
            Command { id: TOGGLE, glyph: "\u{E7E8}", label: t!("Вкл./откл.", "Turn on or off"), row: true },
            Command { id: DELETE, glyph: "\u{E74D}", label: t!("Удалить", "Delete"), row: true },
        ],
        open: EDIT, sort: 0, arg: String::new(), idle: String::new, watch: None, load, on, ask, act,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ports_are_numbers_ranges_and_lists() {
        for good in ["", "80", "80, 443", "5000-5010,80"] { assert!(ports_fit(good), "{good}"); }
        for bad in ["a", "80,", "70000", "10-5", "RPC"] { assert!(!ports_fit(bad), "{bad}"); }
    }

    #[test]
    fn two_rules_of_one_name_are_told_apart() {
        let a = Rule { name: "x".into(), protocol: 6, ports: "80".into(), profiles: 7, ..Rule::default() };
        let (b, c) = (Rule { ports: "81".into(), ..a.clone() }, Rule { on: true, ..a.clone() });
        assert!(a.key() != b.key() && a.key() == c.key(), "turned on it is still the same rule");
        assert_eq!((networks(7), networks(2)), (t!("Все", "All").to_string(), t!("Частная", "Private").to_string()));
        assert!(!on(DELETE, &Row { state: FIXED, ..Row::default() }) && on(DELETE, &Row::default()));
    }

    #[test]
    fn answers_that_cannot_be_a_rule_are_refused() {
        let v = |name: &str, app: &str, kind: &str, ports: &str| wrong(&[name, "0", "0", app, kind, ports].map(String::from)).is_ok();
        assert!(v("Web", "", "1", "80") && v("Web", "%SystemRoot%\\a.exe", "0", ""));
        assert!(!v("", "", "1", "80") && !v("Web", r"C:\no such.exe", "1", "") && !v("Web", "", "0", "80"));
    }

    /// Only reads the rules of this PC; a new one is made in memory and never added.
    #[test]
    fn rules_are_read_and_a_new_one_is_filled() {
        assert!(load().ok().expect("rules").len() > 10);
        let r: INetFwRule = unsafe { CoCreateInstance(&NetFwRule, None, CLSCTX_INPROC_SERVER) }.unwrap();
        assert!(fill(&r, "Web\n1\n1\n\n1\n80,443").is_ok());
        let x = Rule::read(&r).unwrap();
        assert_eq!((x.name.as_str(), x.out, x.allow, x.protocol, x.ports.as_str()), ("Web", true, false, 6, "80,443"));
        assert!(fill(&r, "Web\n0\n0\n\n0\n").is_ok());
        assert_eq!(Rule::read(&r).unwrap().protocol, 256);
    }
}
