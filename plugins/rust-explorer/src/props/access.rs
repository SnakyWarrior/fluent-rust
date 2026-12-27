//! Who may do what with an item: the owner and the entries of its list of rights, by the names Windows gives them.
use super::*;
use windows_sys::Win32::Security::{ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT}, DACL_SECURITY_INFORMATION, GetAce, LookupAccountSidW, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID};

const INHERIT_ONLY: u8 = 0x08;

/// Windows' name for a set of rights on a file or folder.
fn rights(mask: u32) -> &'static str {
    // the general rights, as the file system reads them
    let mask = [(0x1000_0000, 0x1F_01FF), (0x8000_0000, 0x12_0089), (0x4000_0000, 0x12_0116), (0x2000_0000, 0x12_00A0)].into_iter().fold(mask & 0x0FFF_FFFF, |m, (g, all)| if mask & g != 0 { m | all } else { m });
    let has = |all: u32| mask & all == all;
    if has(0x1F_01FF) { texts::full() } else if has(0x13_01BF) { texts::modify() } else if has(0x12_00A9) { if has(0x116) { texts::read_write() } else { texts::read_run() } } else if has(0x12_0089) { if has(0x116) { texts::read_write() } else { texts::read() } } else if has(0x116) { texts::write() } else { texts::special() }
}

unsafe fn account(sid: PSID) -> String {
    let (mut name, mut domain, mut n, mut d, mut kind) = ([0u16; 256], [0u16; 256], 256, 256, 0);
    unsafe {
        if LookupAccountSidW(ptr::null(), sid, name.as_mut_ptr(), &mut n, domain.as_mut_ptr(), &mut d, &mut kind) == 0 { return texts::unknown_account().into(); }
        String::from_utf16_lossy(&name[..n as usize])
    }
}

/// (who, what): the owner first. Empty when it may not be read.
pub(super) fn list(path: &Path) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = vec![];
    unsafe {
        let (mut owner, mut acl, mut all): (PSID, *mut ACL, PSECURITY_DESCRIPTOR) = (ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
        if GetNamedSecurityInfoW(w(&path.to_string_lossy()).as_ptr(), SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION, &mut owner, ptr::null_mut(), &mut acl, ptr::null_mut(), &mut all) != 0 { return out; }
        if !owner.is_null() { out.push(vec![account(owner), texts::owner().into()]); }
        for i in 0..if acl.is_null() { 0 } else { u32::from((*acl).AceCount) } {
            let mut ace = ptr::null_mut();
            if GetAce(acl, i, &mut ace) == 0 { continue; }
            let head = &*(ace as *const ACE_HEADER);
            if head.AceType > 1 { continue; } // 0 allows, 1 denies; the others are conditions and marks
            let entry = ace as *const ACCESS_ALLOWED_ACE;
            let mut what = rights((*entry).Mask).to_owned();
            if head.AceType == 1 { what = format!("{}: {what}", texts::denied()); }
            if head.AceFlags & INHERIT_ONLY != 0 { what = format!("{what} ({})", texts::contents_only()); }
            let who = account(&raw const (*entry).SidStart as PSID);
            if !out.iter().any(|r| r[0] == who && r[1] == what) { out.push(vec![who, what]); }
        }
        windows_sys::Win32::Foundation::LocalFree(all as _);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rights_have_windows_names() {
        for (mask, name) in [(0x1F_01FF, texts::full()), (0x1000_0000, texts::full()), (0x13_01BF, texts::modify()), (0x12_00A9, texts::read_run()), (0xA000_0000, texts::read_run()), (0x12_0089, texts::read()), (0x10_0116, texts::write()), (0x10_0000, texts::special())] {
            assert_eq!(rights(mask), name, "{mask:x}");
        }
    }

    #[test]
    fn the_windows_folder_has_an_owner_and_rights() {
        let l = list(Path::new(r"C:\Windows"));
        assert!(l.len() > 2 && l[0][1] == texts::owner() && l.iter().all(|r| !r[0].is_empty()), "{l:?}");
        assert!(list(Path::new(r"C:\no such thing")).is_empty());
    }
}
