//! The accounts of this PC: a new one, made by the elevated copy in a window of its own so that no password passes between programs,
//! and a new password for one's own.

use super::*;
use windows_sys::Win32::{
    NetworkManagement::NetManagement::*,
    Security::{Authorization::ConvertStringSidToSidW, LookupAccountSidW},
};

pub(super) const ADMINS: &str = "S-1-5-32-544";
pub(super) const REMOTE: &str = "S-1-5-32-555";
const USERS: &str = "S-1-5-32-545";

/// What Windows calls a built-in group in its own language.
pub(super) fn group(sid: &str) -> Option<String> {
    unsafe {
        let mut p = null_mut();
        if ConvertStringSidToSidW(wide(sid).as_ptr(), &mut p) == 0 { return None; }
        let (mut name, mut n, mut domain, mut d, mut kind) = ([0u16; 256], 256, [0u16; 256], 256, 0);
        let done = LookupAccountSidW(null(), p, name.as_mut_ptr(), &mut n, domain.as_mut_ptr(), &mut d, &mut kind) != 0;
        LocalFree(p as _);
        done.then(|| String::from_utf16_lossy(&name[..(n as usize).min(256)]))
    }
}

/// Why `name` cannot be the name of an account.
fn wrong_name(name: &str) -> Option<&'static str> {
    let n = name.trim();
    (n.is_empty() || n.encode_utf16().count() > 20 || n.ends_with('.') || n.chars().any(|c| c.is_control() || r#""/\[]:;|=,+*?<>@"#.contains(c)))
        .then(|| t!("Имя: от 1 до 20 знаков, без / \\ [ ] : ; | = , + * ? < > @", "A name of 1 to 20 characters, without / \\ [ ] : ; | = , + * ? < > @", tw: "名稱需為 1 到 20 個字元，且不含 / \\ [ ] : ; | = , + * ? < > @"))
}

fn join(name: &str, sid: &str) -> bool {
    let Some(g) = group(sid) else { return false };
    let mut user = wide(name);
    let one = LOCALGROUP_MEMBERS_INFO_3 { lgrmi3_domainandname: user.as_mut_ptr() };
    unsafe { NetLocalGroupAddMembers(null(), wide(&g).as_ptr(), 3, &one as *const _ as _, 1) == 0 }
}

/// In the elevated copy: asks for the name and the password, and makes the account.
pub(super) fn add() -> bool {
    let fields = vec![
        forms::line(t!("Имя пользователя", "User name", tw: "使用者名稱"), ""),
        forms::secret(t!("Пароль (можно оставить пустым)", "Password (may stay empty)", tw: "密碼（可留空）")),
        forms::secret(t!("Пароль ещё раз", "The password again", tw: "再次輸入密碼")),
        forms::pick(t!("Тип учётной записи", "Account type", tw: "帳戶類型"), vec![t!("Обычный пользователь", "Standard user", tw: "標準使用者").into(), t!("Администратор", "Administrator", tw: "系統管理員").into()], 0),
    ];
    let title = t!("Новый пользователь", "New user", tw: "新使用者");
    let answers = forms::ask(null_mut(), title, t!("Создать", "Create", tw: "建立"), fields, |v| {
        if let Some(e) = wrong_name(&v[0]) { return Err(e.into()); }
        if v[1] != v[2] { return Err(t!("Пароли не совпадают", "The passwords are not the same", tw: "密碼不一致").into()); }
        Ok(())
    });
    let Some(v) = answers else { return false };
    let name = v[0].trim().to_string();
    let (mut user, mut pass) = (wide(&name), wide(&v[1]));
    let info = USER_INFO_1 { usri1_name: user.as_mut_ptr(), usri1_password: pass.as_mut_ptr(), usri1_priv: USER_PRIV_USER, usri1_flags: UF_SCRIPT | UF_NORMAL_ACCOUNT, ..unsafe { std::mem::zeroed() } };
    let made = unsafe { NetUserAdd(null(), 1, &info as *const _ as _, null_mut()) } == 0;
    pass.fill(0);
    let admin = v[3] == "1";
    forms::wipe(v);
    made && join(&name, USERS) && (!admin || join(&name, ADMINS))
}

/// A new password for the local account that is signed in.
pub(super) fn password(owner: HWND) -> Option<String> {
    let fields = vec![
        forms::secret(t!("Текущий пароль", "Current password", tw: "目前密碼")),
        forms::secret(t!("Новый пароль", "New password", tw: "新密碼")),
        forms::secret(t!("Новый пароль ещё раз", "The new password again", tw: "再次輸入新密碼")),
    ];
    let v = forms::ask(owner, t!("Изменение пароля", "Change your password", tw: "變更密碼"), t!("Изменить", "Change", tw: "變更"), fields, |v| {
        if v[1] != v[2] { Err(t!("Пароли не совпадают", "The passwords are not the same", tw: "密碼不一致").into()) } else { Ok(()) }
    })?;
    let user = std::env::var("USERNAME").unwrap_or_default();
    let (mut old, mut new) = (wide(&v[0]), wide(&v[1]));
    let code = unsafe { NetUserChangePassword(null(), wide(&user).as_ptr(), old.as_ptr(), new.as_ptr()) };
    old.fill(0);
    new.fill(0);
    forms::wipe(v);
    Some(match code {
        0 => t!("Пароль изменён", "The password is changed", tw: "密碼已變更"),
        86 => t!("Текущий пароль неверен", "The current password is not right", tw: "目前密碼不正確"), // ERROR_INVALID_PASSWORD
        code if code == NERR_PasswordTooShort => t!("Windows не приняла такой пароль: слишком короткий или уже был", "Windows did not take this password: too short, too simple or used before", tw: "Windows 不接受此密碼：太短、太簡單或曾使用過"),
        _ => t!("Не удалось изменить пароль", "Could not change the password", tw: "無法變更密碼"),
    }.into())
}

#[cfg(test)]
#[test]
fn groups_have_names_and_bad_account_names_are_refused() {
    assert!([ADMINS, REMOTE, USERS].iter().all(|s| group(s).is_some_and(|g| !g.is_empty())) && group("S-1-0-9-9").is_none());
    assert!(["", "  ", "a/b", "a@b", "ends.", "a name that is far too long"].iter().all(|n| wrong_name(n).is_some()));
    assert!(wrong_name("Μαρία 2").is_none());
}
