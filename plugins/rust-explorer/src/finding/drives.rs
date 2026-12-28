//! Our own windows for network drives: giving a shared folder a letter, taking it back, and keeping a network place in This PC.
use super::*;
use winrust_common::kit::form::{self, Event, Field, Form, What};
use windows_sys::Win32::NetworkManagement::WNet::{CONNECT_UPDATE_PROFILE, NETRESOURCEW, RESOURCETYPE_DISK, WNetAddConnection2W, WNetCancelConnection2W, WNetGetConnectionW};

fn map_title() -> &'static str { t!("Подключить сетевой диск", "Map network drive", ar: "تعيين محرك أقراص الشبكة", ja: "ネットワーク ドライブの割り当て", pt: "Mapear unidade de rede", zh: "映射网络驱动器", es: "Conectar a unidad de red", de: "Netzlaufwerk verbinden", fr: "Connecter un lecteur réseau", tr: "Ağ sürücüsüne bağlan", tw: "連線網路磁碟機", uk: "Підключити мережевий диск", pl: "Mapuj dysk sieciowy") }

pub(super) fn yes() -> &'static str { t!("Да", "Yes", ar: "نعم", ja: "はい", pt: "Sim", zh: "是", es: "Sí", de: "Ja", fr: "Oui", tr: "Evet", tw: "是", uk: "Так", pl: "Tak") }
pub(super) fn no() -> &'static str { t!("Нет", "No", ar: "لا", ja: "いいえ", pt: "Não", zh: "否", es: "No", de: "Nein", fr: "Non", tr: "Hayır", tw: "否", uk: "Ні", pl: "Nie") }

/// Letters no drive has, from Z down as Windows offers them.
fn free_letters() -> Vec<String> {
    let used = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() };
    (b'D'..=b'Z').rev().filter(|c| used & 1 << (c - b'A') == 0).map(|c| format!("{}:", c as char)).collect()
}

/// The letters given to shared folders, with the folders.
fn mapped() -> Vec<(String, String)> {
    (b'A'..=b'Z').filter_map(|c| {
        let letter = format!("{}:", c as char);
        let (mut b, mut n) = ([0u16; 1024], 1024);
        (unsafe { WNetGetConnectionW(w(&letter).as_ptr(), b.as_mut_ptr(), &mut n) } == 0).then(|| (letter, String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(0)])))
    }).collect()
}

/// `\\server\share`, perhaps with folders under it.
fn is_share(s: &str) -> bool {
    s.strip_prefix(r"\\").is_some_and(|r| { let mut p = r.trim_end_matches('\\').split('\\'); p.clone().count() >= 2 && p.all(|x| !x.is_empty()) }) && !s.contains(['"', '<', '>', '|', '*', '/'])
}

fn connect(letter: &str, share: &str, keep: bool, user: &str, pass: &str) -> u32 {
    let (mut local, mut remote) = (w(letter), w(share.trim_end_matches('\\')));
    let (user_w, mut pass_w) = (w(user), w(pass));
    let mut r: NETRESOURCEW = unsafe { std::mem::zeroed() };
    (r.dwType, r.lpLocalName, r.lpRemoteName) = (RESOURCETYPE_DISK, local.as_mut_ptr(), remote.as_mut_ptr());
    let own = user.is_empty();
    let rc = unsafe { WNetAddConnection2W(&r, if own { ptr::null() } else { pass_w.as_ptr() }, if own { ptr::null() } else { user_w.as_ptr() }, if keep { CONNECT_UPDATE_PROFILE } else { 0 }) };
    pass_w.fill(0);
    rc
}

/// Asks for a letter and a folder and connects them. Blocks while the server answers: call it on a thread of its own.
pub(crate) fn map(h: HWND) -> bool {
    let letters = free_letters();
    let fields = vec![
        Field { label: t!("Диск", "Drive", ar: "محرك الأقراص", ja: "ドライブ", pt: "Unidade", zh: "驱动器", es: "Unidad", de: "Laufwerk", fr: "Lecteur", tr: "Sürücü", tw: "磁碟機", uk: "Диск", pl: "Dysk").into(), what: What::Pick(letters.clone(), 0), ..Field::default() },
        Field { label: t!("Папка", "Folder", ar: "المجلد", ja: "フォルダー", pt: "Pasta", zh: "文件夹", es: "Carpeta", de: "Ordner", fr: "Dossier", tr: "Klasör", tw: "資料夾", uk: "Папка", pl: "Folder").into(), hint: r"\\server\share".into(), ..Field::default() },
        Field { label: t!("Подключать снова при входе", "Reconnect at sign-in", ar: "إعادة الاتصال عند تسجيل الدخول", ja: "サインイン時に再接続する", pt: "Reconectar ao entrar", zh: "登录时重新连接", es: "Conectar de nuevo al iniciar sesión", de: "Verbindung bei Anmeldung wiederherstellen", fr: "Se reconnecter lors de la connexion", tr: "Oturum açıldığında yeniden bağlan", tw: "登入時重新連線", uk: "Підключати знову під час входу", pl: "Połącz ponownie przy logowaniu").into(), what: What::Pick(vec![yes().into(), no().into()], 0), ..Field::default() },
        Field { label: t!("Другое имя пользователя (необязательно)", "Another user name (optional)", ar: "اسم مستخدم آخر (اختياري)", ja: "別のユーザー名 (省略可)", pt: "Outro nome de usuário (opcional)", zh: "其他用户名（可选）", es: "Otro nombre de usuario (opcional)", de: "Anderer Benutzername (optional)", fr: "Autre nom d'utilisateur (facultatif)", tr: "Başka bir kullanıcı adı (isteğe bağlı)", tw: "其他使用者名稱（選填）", uk: "Інше ім'я користувача (необов'язково)", pl: "Inna nazwa użytkownika (opcjonalnie)").into(), ..Field::default() },
        Field { label: t!("Пароль", "Password", ar: "كلمة المرور", ja: "パスワード", pt: "Senha", zh: "密码", es: "Contraseña", de: "Kennwort", fr: "Mot de passe", tr: "Parola", tw: "密碼", uk: "Пароль", pl: "Hasło").into(), what: What::Secret, ..Field::default() },
    ];
    let form = Form { title: map_title().into(), wide: 460, fields, ok: t!("Подключить", "Connect", ar: "اتصال", ja: "接続", pt: "Conectar", zh: "连接", es: "Conectar", de: "Verbinden", fr: "Se connecter", tr: "Bağlan", tw: "連線", uk: "Підключити", pl: "Połącz").into(), ..Form::default() };
    form::run(h, form, &mut |f, e| {
        if !matches!(e, Event::Ok) { return false; }
        let v = f.values();
        let share = v[1].trim();
        let Some(letter) = v[0].parse().ok().and_then(|i: usize| letters.get(i)) else { return false };
        if !is_share(share) {
            f.say(t!("Введите папку вида \\\\сервер\\папка", "Type a folder like \\\\server\\share", ar: "اكتب مجلدًا مثل \\\\server\\share", ja: "\\\\server\\share の形式で入力してください", pt: "Digite uma pasta como \\\\servidor\\pasta", zh: "请输入类似 \\\\server\\share 的文件夹", es: "Escriba una carpeta como \\\\servidor\\recurso", de: "Geben Sie einen Ordner wie \\\\server\\freigabe ein", fr: "Entrez un dossier comme \\\\serveur\\partage", tr: "\\\\sunucu\\paylaşım gibi bir klasör yazın", tw: "請輸入類似 \\\\server\\share 的資料夾", uk: "Введіть папку на зразок \\\\сервер\\папка", pl: "Wpisz folder w postaci \\\\serwer\\udział"));
            return false;
        }
        f.say(t!("Подключение…", "Connecting…", ar: "جارٍ الاتصال…", ja: "接続しています…", pt: "Conectando…", zh: "正在连接…", es: "Conectando…", de: "Verbindung wird hergestellt…", fr: "Connexion…", tr: "Bağlanıyor…", tw: "正在連線…", uk: "Підключення…", pl: "Łączenie…"));
        unsafe { windows_sys::Win32::Graphics::Gdi::UpdateWindow(f.window) };
        let rc = connect(letter, share, v[2] == "0", v[3].trim(), &v[4]);
        if rc != 0 { f.say(&net_error(rc).to_string()); }
        rc == 0
    })
}

/// Asks which letter to take back. A drive with open files stays, and Windows' reason is told.
pub(crate) fn unmap(h: HWND) -> bool {
    let all = mapped();
    let title = t!("Отключить сетевой диск", "Disconnect network drive", ar: "قطع اتصال محرك أقراص الشبكة", ja: "ネットワーク ドライブの切断", pt: "Desconectar unidade de rede", zh: "断开网络驱动器", es: "Desconectar unidad de red", de: "Netzlaufwerk trennen", fr: "Déconnecter un lecteur réseau", tr: "Ağ sürücüsünün bağlantısını kes", tw: "中斷網路磁碟機", uk: "Відключити мережевий диск", pl: "Odłącz dysk sieciowy");
    if all.is_empty() {
        unsafe { winrust_common::ask::MessageBoxW(h, w(t!("Сетевых дисков нет", "There are no network drives", ar: "لا توجد محركات أقراص شبكة", ja: "ネットワーク ドライブはありません", pt: "Não há unidades de rede", zh: "没有网络驱动器", es: "No hay unidades de red", de: "Keine Netzlaufwerke vorhanden", fr: "Aucun lecteur réseau", tr: "Ağ sürücüsü yok", tw: "沒有網路磁碟機", uk: "Мережевих дисків немає", pl: "Brak dysków sieciowych")).as_ptr(), w(title).as_ptr(), MB_OK | MB_ICONINFORMATION) };
        return false;
    }
    let form = Form { title: title.into(), wide: 460, fields: vec![Field { what: What::Pick(all.iter().map(|(l, to)| format!("{l}  {to}")).collect(), 0), ..Field::default() }], ..Form::default() };
    form::run(h, form, &mut |f, e| {
        if !matches!(e, Event::Ok) { return false; }
        let Some((letter, _)) = f.values()[0].parse().ok().and_then(|i: usize| all.get(i)) else { return false };
        let rc = unsafe { WNetCancelConnection2W(w(letter).as_ptr(), CONNECT_UPDATE_PROFILE, 0) };
        if rc != 0 { f.say(&net_error(rc).to_string()); }
        rc == 0
    })
}

/// Keeps a network folder at hand: pinned in the left pane, and as a shortcut where Windows keeps such places.
pub(crate) fn add_place(h: HWND) -> bool {
    let fields = vec![
        Field { label: t!("Адрес в сети", "Network address", ar: "عنوان الشبكة", ja: "ネットワーク アドレス", pt: "Endereço de rede", zh: "网络地址", es: "Dirección de red", de: "Netzwerkadresse", fr: "Adresse réseau", tr: "Ağ adresi", tw: "網路位址", uk: "Адреса в мережі", pl: "Adres sieciowy").into(), hint: r"\\server\share".into(), ..Field::default() },
        Field { label: t!("Имя", "Name", ar: "الاسم", ja: "名前", pt: "Nome", zh: "名称", es: "Nombre", de: "Name", fr: "Nom", tr: "Ad", tw: "名稱", uk: "Ім'я", pl: "Nazwa").into(), ..Field::default() },
    ];
    let title = t!("Добавить сетевое размещение", "Add a network location", ar: "إضافة موقع شبكة", ja: "ネットワークの場所を追加", pt: "Adicionar um local de rede", zh: "添加一个网络位置", es: "Agregar una ubicación de red", de: "Netzwerkadresse hinzufügen", fr: "Ajouter un emplacement réseau", tr: "Ağ konumu ekle", tw: "新增網路位置", uk: "Додати мережеве розташування", pl: "Dodaj lokalizację sieciową");
    form::run(h, Form { title: title.into(), wide: 460, fields, ..Form::default() }, &mut |f, e| {
        if !matches!(e, Event::Ok) { return false; }
        let v = f.values();
        let to = v[0].trim().trim_end_matches('\\');
        let name = if v[1].trim().is_empty() { to.rsplit('\\').next().unwrap_or_default().to_string() } else { v[1].trim().to_string() };
        if !is_share(to) || name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) {
            f.say(t!("Введите папку вида \\\\сервер\\папка", "Type a folder like \\\\server\\share", ar: "اكتب مجلدًا مثل \\\\server\\share", ja: "\\\\server\\share の形式で入力してください", pt: "Digite uma pasta como \\\\servidor\\pasta", zh: "请输入类似 \\\\server\\share 的文件夹", es: "Escriba una carpeta como \\\\servidor\\recurso", de: "Geben Sie einen Ordner wie \\\\server\\freigabe ein", fr: "Entrez un dossier comme \\\\serveur\\partage", tr: "\\\\sunucu\\paylaşım gibi bir klasör yazın", tw: "請輸入類似 \\\\server\\share 的資料夾", uk: "Введіть папку на зразок \\\\сервер\\папка", pl: "Wpisz folder w postaci \\\\serwer\\udział"));
            return false;
        }
        let Some(dir) = std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join(r"Microsoft\Windows\Network Shortcuts")) else { return false };
        sh::init();
        let made = fs::create_dir_all(&dir).map_err(|e| e.to_string()).and_then(|_| sh::write_shortcut(Path::new(to), "", jobs::free_name(&dir, &format!("{name}.lnk"), false)));
        if let Err(e) = &made { f.say(e); return false; }
        if let Err(e) = ui::save_pin(Path::new(to), pins::Action::Pin) { f.say(&e.to_string()); return false; }
        true
    })
}

#[cfg(test)]
#[test]
fn a_share_has_a_server_and_a_name() {
    for good in [r"\\pc\docs", r"\\pc\docs\", r"\\pc\docs\more", r"\\10.0.0.2\c$"] { assert!(is_share(good), "{good}"); }
    for bad in ["", r"\\pc", r"\\pc\", r"C:\docs", r"\\\docs", r"\\pc\\x", "//pc/docs", r#"\\pc\a"b"#] { assert!(!is_share(bad), "{bad}"); }
    assert!(free_letters().iter().all(|l| l.len() == 2 && l != "C:"));
}
