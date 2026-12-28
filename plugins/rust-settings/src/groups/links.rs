//! What is added by its address: VPN connections and printers.

use super::*;
use folds::push;
use knobs::hint;
use slow::Slow;
use windows_sys::Win32::{Graphics::Printing::{AddPrinterConnection2W, ClosePrinter, DeletePrinter, DeletePrinterConnectionW, OpenPrinterW, PRINTER_ALL_ACCESS, PRINTER_DEFAULTSW, PRINTER_HANDLE}, NetworkManagement::Rras::{RASCM_Password, RASCM_UserName, RASCREDENTIALSW, RasDeleteEntryW, RasSetCredentialsW}};

// ---- VPN ----

/// What Windows calls each kind of connection.
const KINDS: [&str; 5] = ["Automatic", "Ikev2", "L2tp", "Sstp", "Pptp"];

fn host(s: &str) -> bool { (1..=253).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._:/[]".contains(&b)) && !s.starts_with('-') }

fn add_vpn(owner: HWND) -> Option<String> {
    let fields = vec![
        forms::line(t!("Имя подключения", "Connection name", tw: "連線名稱"), ""),
        forms::line(t!("Имя или адрес сервера", "Server name or address", tw: "伺服器名稱或位址"), "vpn.example.com"),
        forms::pick(t!("Тип VPN", "VPN type", tw: "VPN 類型"), vec![t!("Автоматически", "Automatic", tw: "自動").into(), "IKEv2".into(), "L2TP/IPsec".into(), "SSTP".into(), "PPTP".into()], 0),
        forms::line(t!("Имя пользователя (необязательно)", "User name (optional)", tw: "使用者名稱（選填）"), ""),
        forms::secret(t!("Пароль (необязательно)", "Password (optional)", tw: "密碼（選填）")),
    ];
    let v = forms::ask(owner, t!("Новое VPN-подключение", "Add a VPN connection", tw: "新增 VPN 連線"), t!("Сохранить", "Save", tw: "儲存"), fields, |v| {
        let name = v[0].trim();
        if name.is_empty() || name.chars().count() > 200 || name.chars().any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c)) { return Err(t!("Введите имя без \\ / : * ? \" < > |", "Type a name without \\ / : * ? \" < > |", tw: "請輸入不含 \\ / : * ? \" < > | 的名稱").into()); }
        if ext::vpns().iter().any(|x| x.name.eq_ignore_ascii_case(name)) { return Err(t!("Такое подключение уже есть", "There is one with this name already", tw: "已有相同名稱的連線").into()); }
        if !host(v[1].trim()) { return Err(t!("Неверный адрес сервера", "Not a server address", tw: "伺服器位址無效").into()); }
        Ok(())
    })?;
    std::thread::spawn(move || {
        let (name, kind) = (v[0].trim().to_string(), KINDS[v[2].parse::<usize>().unwrap_or(0).min(4)]);
        let made = orders::shell("Add-VpnConnection -Name $env:FLUENT_A -ServerAddress $env:FLUENT_B -TunnelType $env:FLUENT_C -RememberCredential -Force", &[&name, v[1].trim(), kind]);
        let kept = made && (v[3].is_empty() || keep(&name, &v[3], &v[4]));
        forms::wipe(v);
        note(if !made { t!("Windows не добавила подключение", "Windows did not add the connection", tw: "Windows 未新增連線") } else if kept { t!("Подключение добавлено", "The connection is added", tw: "已新增連線") } else { t!("Подключение добавлено, но пароль не сохранён", "The connection is added, but its password was not kept", tw: "已新增連線，但未儲存密碼") }.into());
    });
    None
}

/// Has Windows keep the name and the password of a connection, as its own window does.
fn keep(name: &str, user: &str, pass: &str) -> bool {
    let book = ext::vpns().into_iter().find(|v| v.name == name).and_then(|v| v.pbk).map(|p| wide(&p));
    unsafe {
        let mut c: RASCREDENTIALSW = std::mem::zeroed();
        c.dwSize = size_of::<RASCREDENTIALSW>() as u32;
        c.dwMask = RASCM_UserName | RASCM_Password;
        for (to, from) in c.szUserName.iter_mut().zip(user.encode_utf16().take(256)) { *to = from; }
        for (to, from) in c.szPassword.iter_mut().zip(pass.encode_utf16().take(256)) { *to = from; }
        let done = RasSetCredentialsW(book.as_ref().map_or(null(), |b| b.as_ptr()), wide(name).as_ptr(), &c, 0) == 0;
        c.szPassword.fill(0);
        done
    }
}

fn which_vpn(owner: HWND, title: &str, ok: &str) -> Option<ext::Vpn> {
    let all = ext::vpns();
    let i = forms::choose(owner, title, t!("Подключение", "Connection", tw: "連線"), ok, all.iter().map(|v| v.name.clone()).collect(), 0)?;
    all.into_iter().nth(i)
}

fn vpn_password(owner: HWND) -> Option<String> {
    let title = t!("Данные для входа", "Sign-in info", tw: "登入資訊");
    let v = which_vpn(owner, title, t!("Далее", "Next", tw: "下一步"))?;
    let a = forms::ask(owner, &v.name, t!("Сохранить", "Save", tw: "儲存"), vec![forms::line(t!("Имя пользователя", "User name", tw: "使用者名稱"), ""), forms::secret(t!("Пароль", "Password", tw: "密碼"))], |_| Ok(()))?;
    let done = keep(&v.name, &a[0], &a[1]);
    forms::wipe(a);
    Some(if done { t!("Сохранено", "Saved", tw: "已儲存") } else { t!("Не удалось сохранить", "Could not save it", tw: "無法儲存") }.into())
}

fn remove_vpn(owner: HWND) -> Option<String> {
    let v = which_vpn(owner, t!("Удаление VPN-подключения", "Remove a VPN connection", tw: "移除 VPN 連線"), t!("Удалить", "Remove", tw: "移除"))?;
    if v.on { return Some(t!("Сначала отключитесь", "Disconnect it first", tw: "請先中斷連線").into()); }
    let book = v.pbk.as_ref().map(|p| wide(p));
    let done = unsafe { RasDeleteEntryW(book.as_ref().map_or(null(), |b| b.as_ptr()), wide(&v.name).as_ptr()) } == 0;
    ping();
    Some(if done { tf!("Удалено: {}", "Removed: {}", tw: "已移除：{}", v.name) } else { t!("Windows не удалила подключение", "Windows did not remove the connection", tw: "Windows 未移除連線").into() })
}

/// What stands under the list of connections.
pub(super) fn vpn(any: bool) -> Vec<Row> {
    let mut rows = vec![push(t!("Новое подключение", "A new connection", tw: "新連線"), t!("Добавить VPN", "Add VPN", tw: "新增 VPN"), Cmd::Run(add_vpn))];
    if any {
        rows.push(push(t!("Имя пользователя и пароль", "User name and password", tw: "使用者名稱與密碼"), t!("Изменить", "Change", tw: "變更"), Cmd::Run(vpn_password)));
        rows.push(push(t!("Удалить подключение", "Remove a connection", tw: "移除連線"), t!("Выбрать", "Choose", tw: "選擇"), Cmd::Run(remove_vpn)));
    }
    rows
}

// ---- printers ----

/// Printers that announce themselves on the network (IPP): name and address.
pub(super) static NEAR: Slow<Vec<(String, String)>> = Slow::new(|| {
    use windows::{Devices::Enumeration::{DeviceInformation, DeviceInformationKind}, Foundation::IPropertyValue, core::{HSTRING, Interface}};
    let find = || -> windows::core::Result<Vec<(String, String)>> {
        unsafe { _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        let what = r#"System.Devices.AepService.ProtocolId:="{4526e8c1-8aac-4153-9b16-55e86ada0e54}" AND System.Devices.Dnssd.Domain:="local" AND System.Devices.Dnssd.ServiceName:="_ipp._tcp""#;
        let more = ["System.Devices.Dnssd.HostName", "System.Devices.Dnssd.PortNumber", "System.Devices.Dnssd.TextAttributes"].map(HSTRING::from);
        let more: windows_collections::IIterable<HSTRING> = more.to_vec().into();
        let all = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(&HSTRING::from(what), &more, DeviceInformationKind::AssociationEndpointService)?.join()?;
        let mut out = vec![];
        for d in all {
            let get = |k: &str| d.Properties().ok()?.Lookup(&HSTRING::from(k)).ok()?.cast::<IPropertyValue>().ok();
            let Some(host) = get("System.Devices.Dnssd.HostName").and_then(|v| v.GetString().ok()).map(|s| s.to_string()) else { continue };
            let port = get("System.Devices.Dnssd.PortNumber").and_then(|v| v.GetUInt16().ok()).unwrap_or(631);
            let mut words = windows::core::Array::new();
            if let Some(v) = get("System.Devices.Dnssd.TextAttributes") { _ = v.GetStringArray(&mut words); }
            let path = words.iter().find_map(|w: &HSTRING| w.to_string().strip_prefix("rp=").map(String::from)).unwrap_or_else(|| "ipp/print".into());
            out.push((d.Name()?.to_string(), format!("http://{host}:{port}/{}", path.trim_start_matches('/'))));
        }
        out.sort();
        out.dedup();
        Ok(out)
    };
    find().unwrap_or_default()
});

/// `\\pc\printer` or `http://…`, `ipp://…`; a plain name or number is the address of a printer that speaks IPP.
fn address(s: &str) -> Option<String> {
    let s = s.trim();
    if let Some(rest) = s.strip_prefix(r"\\") { return (rest.split('\\').count() == 2 && rest.split('\\').all(|p| !p.is_empty()) && !rest.contains(['"', '/', '|', '<', '>', '*', '?'])).then(|| s.to_string()); }
    if let Some((kind, rest)) = s.split_once("://") { return (["http", "https", "ipp", "ipps"].contains(&kind.to_ascii_lowercase().as_str()) && host(rest)).then(|| s.to_string()); }
    host(s).then(|| format!("http://{}:631/ipp/print", s.trim_end_matches('/')))
}

fn add_printer(_: HWND, to: &str) -> Option<String> {
    let to = to.to_string();
    std::thread::spawn(move || {
        let done = if to.starts_with(r"\\") { unsafe { AddPrinterConnection2W(null_mut(), wide(&to).as_ptr(), 0, null()) != 0 } } else { orders::shell("Add-Printer -IppURL $env:FLUENT_A", &[&to]) };
        machines::PRINTERS.again();
        note(if done { t!("Принтер добавлен", "The printer is added", tw: "已新增印表機") } else { t!("Не удалось добавить принтер: проверьте, что он включён", "Could not add the printer: check that it is on", tw: "無法新增印表機：請確認已開啟電源") }.into());
    });
    Some(t!("Добавление принтера…", "Adding the printer…", tw: "正在新增印表機…").into())
}

fn ask_printer(owner: HWND) -> Option<String> {
    let v = forms::ask(owner, t!("Добавить принтер", "Add a printer", tw: "新增印表機"), t!("Добавить", "Add", tw: "新增"), vec![forms::line(t!("Адрес принтера", "The printer's address", tw: "印表機位址"), r"192.168.1.20  /  \\PC\Printer")], |v| {
        address(&v[0]).map(drop).ok_or_else(|| t!("Например 192.168.1.20 или \\\\PC\\Printer", "For example 192.168.1.20 or \\\\PC\\Printer", tw: "例如 192.168.1.20 或 \\\\PC\\Printer").into())
    })?;
    add_printer(owner, &address(&v[0])?)
}

fn remove_printer(_: HWND, name: &str) -> Option<String> {
    let done = unsafe {
        if name.starts_with(r"\\") { DeletePrinterConnectionW(wide(name).as_ptr()) != 0 } else {
            let (mut h, how) = (PRINTER_HANDLE::default(), PRINTER_DEFAULTSW { DesiredAccess: PRINTER_ALL_ACCESS, ..std::mem::zeroed() });
            OpenPrinterW(wide(name).as_ptr(), &mut h, &how) != 0 && { let ok = DeletePrinter(h) != 0; ClosePrinter(h); ok }
        }
    };
    machines::PRINTERS.again();
    Some(if done { tf!("Удалено: {}", "Removed: {}", tw: "已移除：{}", name) } else { t!("Windows не разрешила удалить этот принтер", "Windows did not allow removing this printer", tw: "Windows 不允許移除此印表機").into() })
}

pub(super) fn remove_row(name: &str) -> Row { push(&tf!("Удалить: {}", "Remove {}", tw: "移除 {}", name), t!("Удалить", "Remove", tw: "移除"), Cmd::SureWith(remove_printer, name.into())) }

pub(super) fn new_printers(have: &[String]) -> Vec<Row> {
    let near = NEAR.get();
    let mut inside: Vec<Row> = near.iter().flatten().filter(|n| !have.iter().any(|h| h.contains(&n.0))).map(|n| hint(push(&n.0, t!("Добавить", "Add device", tw: "新增裝置"), Cmd::With(add_printer, n.1.clone())), &n.1)).collect();
    if inside.is_empty() { inside.push(Row::Info(if near.is_none() { t!("Поиск в сети…", "Looking on the network…", tw: "正在搜尋網路…") } else { t!("Новых принтеров в сети не найдено", "No new printers found on the network", tw: "在網路上找不到新的印表機") }.into(), String::new())); }
    inside.push(hint(push(t!("Искать ещё раз", "Look again", tw: "再次搜尋"), t!("Обновить", "Refresh", tw: "重新整理"), Cmd::Run(|_| { NEAR.again(); Some(t!("Поиск в сети…", "Looking on the network…", tw: "正在搜尋網路…").into()) })), t!("Принтер, подключённый по USB, Windows добавляет сама", "Windows adds a printer plugged in over USB by itself", tw: "Windows 會自動新增透過 USB 連接的印表機")));
    inside.push(push(t!("Принтера нет в списке", "The printer isn't listed", tw: "印表機未列出"), t!("Ввести адрес", "Type its address", tw: "輸入位址"), Cmd::Run(ask_printer)));
    folds::plain("add-printer", true, t!("Добавить принтер или сканер", "Add a printer or scanner", tw: "新增印表機或掃描器"), "", "\u{E710}", inside)
}

#[cfg(test)]
#[test]
fn only_addresses_of_printers_and_servers_are_taken() {
    assert_eq!(address("192.168.1.20").as_deref(), Some("http://192.168.1.20:631/ipp/print"));
    assert_eq!((address(r"\\PC\Laser").as_deref(), address("ipp://p.local/ipp/print").as_deref()), (Some(r"\\PC\Laser"), Some("ipp://p.local/ipp/print")));
    for bad in ["", r"\\PC", r"\\PC\a\b", "file://x", "a b", "x;calc", "-IppURL", "http://a b"] { assert!(address(bad).is_none(), "{bad}"); }
    assert!(host("vpn.example.com") && !host("vpn example"));
}
