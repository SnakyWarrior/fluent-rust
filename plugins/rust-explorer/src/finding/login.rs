//! Our own login for a shared folder or a computer of the network, and keeping it where Windows keeps such logins.
use super::*;
use winrust_common::kit::form::{self, Event, Field, Form, What};
use windows_sys::Win32::{NetworkManagement::WNet::{CONNECT_TEMPORARY, NETRESOURCEW, WNetAddConnection2W}, Security::Credentials::*};

/// Answers of a server that another user name or password may change.
fn wants_login(rc: u32) -> bool {
    matches!(rc, ERROR_ACCESS_DENIED | ERROR_INVALID_PASSWORD | ERROR_LOGON_FAILURE | ERROR_BAD_USERNAME | ERROR_NOT_AUTHENTICATED | ERROR_ACCOUNT_RESTRICTION | ERROR_NO_SUCH_USER | ERROR_WRONG_PASSWORD)
}

/// The name a login is kept under: Windows wants to know whose user it is.
fn full_name(server: &str, user: &str) -> String {
    if user.contains(['\\', '@']) { user.into() } else { format!(r"{server}\{user}") }
}

fn keep(server: &str, user: &str, pass: &[u16]) {
    let (mut target, mut name) = (w(server), w(&full_name(server, user)));
    let mut c: CREDENTIALW = unsafe { std::mem::zeroed() };
    (c.Type, c.Persist, c.TargetName, c.UserName) = (CRED_TYPE_DOMAIN_PASSWORD, CRED_PERSIST_ENTERPRISE, target.as_mut_ptr(), name.as_mut_ptr());
    (c.CredentialBlob, c.CredentialBlobSize) = (pass.as_ptr() as *mut u8, (pass.len() * 2) as u32);
    unsafe { CredWriteW(&c, 0) };
}

/// Connects to `remote`; a login is asked for when the server wants one, again until it is right or the user gives up.
pub(super) fn connect(h: HWND, remote: &str, kind: u32) -> u32 {
    let mut name = w(remote);
    let mut r: NETRESOURCEW = unsafe { std::mem::zeroed() };
    (r.dwType, r.lpRemoteName) = (kind, name.as_mut_ptr());
    let rc = unsafe { WNetAddConnection2W(&r, ptr::null(), ptr::null(), CONNECT_TEMPORARY) };
    if !wants_login(rc) { return rc; }
    let server = remote.trim_start_matches('\\').split('\\').next().unwrap_or_default();
    let fields = vec![
        Field { label: t!("Имя пользователя", "User name", ar: "اسم المستخدم", ja: "ユーザー名", pt: "Nome de usuário", zh: "用户名", es: "Nombre de usuario", de: "Benutzername", fr: "Nom d'utilisateur", tr: "Kullanıcı adı", tw: "使用者名稱", uk: "Ім'я користувача", pl: "Nazwa użytkownika").into(), ..Field::default() },
        Field { label: t!("Пароль", "Password", ar: "كلمة المرور", ja: "パスワード", pt: "Senha", zh: "密码", es: "Contraseña", de: "Kennwort", fr: "Mot de passe", tr: "Parola", tw: "密碼", uk: "Пароль", pl: "Hasło").into(), what: What::Secret, ..Field::default() },
        Field { label: t!("Запомнить меня", "Remember my credentials", ar: "تذكر بيانات الاعتماد", ja: "資格情報を記憶する", pt: "Lembrar minhas credenciais", zh: "记住我的凭据", es: "Recordar mis credenciales", de: "Anmeldedaten speichern", fr: "Mémoriser mes informations", tr: "Kimlik bilgilerimi anımsa", tw: "記住我的認證", uk: "Запам'ятати мене", pl: "Zapamiętaj moje poświadczenia").into(), what: What::Pick(vec![drives::no().into(), drives::yes().into()], 0), ..Field::default() },
    ];
    let title = tf!("Вход на {}", "Sign in to {}", ar: "تسجيل الدخول إلى {}", ja: "{} へのサインイン", pt: "Entrar em {}", zh: "登录到 {}", es: "Iniciar sesión en {}", de: "Bei {} anmelden", fr: "Se connecter à {}", tr: "{} oturumu aç", tw: "登入 {}", uk: "Вхід на {}", pl: "Zaloguj się do {}", server);
    let done = form::run(h, Form { title, wide: 420, fields, ..Form::default() }, &mut |f, e| match e {
        Event::Shown | Event::Changed => { f.ready(!f.values()[0].trim().is_empty()); false }
        Event::Ok => {
            let v = f.values();
            let (user, mut pass) = (w(v[0].trim()), w(&v[1]));
            let rc = unsafe { WNetAddConnection2W(&r, pass.as_ptr(), user.as_ptr(), CONNECT_TEMPORARY) };
            if rc == 0 && v[2] == "1" { keep(server, v[0].trim(), &pass[..pass.len() - 1]); }
            pass.fill(0);
            if rc != 0 { f.say(&net_error(rc).to_string()); }
            rc == 0
        }
        _ => false,
    });
    if done { 0 } else { ERROR_CANCELLED }
}

#[cfg(test)]
#[test]
fn only_a_refused_login_is_asked_again() {
    assert!([ERROR_ACCESS_DENIED, ERROR_LOGON_FAILURE, ERROR_INVALID_PASSWORD].into_iter().all(wants_login));
    assert!(![0, ERROR_BAD_NETPATH, ERROR_BAD_NET_NAME, ERROR_SESSION_CREDENTIAL_CONFLICT].into_iter().any(wants_login));
    assert_eq!((full_name("nas", "ann"), full_name("nas", r"home\ann"), full_name("nas", "ann@home")), (r"nas\ann".into(), r"home\ann".into(), "ann@home".into()));
}
