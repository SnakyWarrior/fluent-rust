//! The networks Windows has a saved profile for, near or not.

use super::*;

/// The networks this PC remembers, by name; None without an adapter.
pub fn saved_all() -> Option<Vec<String>> {
    let (c, guids) = open_all()?;
    let mut all = vec![];
    for g in guids {
        let mut list: *mut WLAN_PROFILE_INFO_LIST = null_mut();
        if unsafe { WlanGetProfileList(c.0, &g, null(), &mut list) } != 0 || list.is_null() { continue; }
        unsafe {
            all.extend(std::slice::from_raw_parts((*list).ProfileInfo.as_ptr(), (*list).dwNumberOfItems as usize).iter().map(|p| utf16(&p.strProfileName)));
            WlanFreeMemory(list as _);
        }
    }
    all.sort_by_key(|n| n.to_lowercase());
    all.dedup();
    Some(all)
}
