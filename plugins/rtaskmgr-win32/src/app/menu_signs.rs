//! Building a menu, and the sign (Segoe Fluent Icons) of each command in it; `style::popup` paints them.
use super::*;
use std::ptr::null;
use winapi::shared::windef::HMENU;

/// A submenu has the sign of what it holds. `None`: a row without one.
fn sign_of(it: &MI) -> Option<char> {
    match it {
        MI::Item(_, a) | MI::Check(_, a, _) | MI::Radio(_, a, _) => sign(a),
        MI::Sub(_, sub) => Some(match sub.iter().find_map(|i| match i { MI::Item(_, a) | MI::Check(_, a, _) | MI::Radio(_, a, _) => Some(a), _ => None }) {
            Some(Act::SetTheme(_)) => '\u{E790}',
            Some(Act::Prio(_) | Act::RulePriority(_)) => '\u{E8CB}',
            Some(Act::Affinity(_)) => '\u{EEA1}',
            Some(Act::CpuGraph(_)) => '\u{E9D9}',
            Some(Act::SetSpeed(_)) => '\u{E916}',
            _ => '\u{E890}',
        }),
        MI::Dim(_) | MI::Sep => None,
    }
}

fn sign(a: &Act) -> Option<char> {
    use winapi::um::winbase::{ABOVE_NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS, IDLE_PRIORITY_CLASS};
    Some(match a {
        Act::RunTask => '\u{E710}',
        Act::EndTask | Act::EndTree | Act::SvcStop | Act::StartDisable => '\u{E71A}',
        Act::Restart | Act::RefreshNow | Act::ResetCols => '\u{E72C}',
        Act::Efficiency => '\u{EC0A}',
        Act::Suspend(true) | Act::SetSpeed(3) => '\u{E769}',
        Act::Suspend(false) | Act::SvcStart | Act::StartEnable => '\u{E768}',
        Act::Prio(HIGH_PRIORITY_CLASS) | Act::RulePriority(HIGH_PRIORITY_CLASS) => '\u{E74A}',
        Act::Prio(ABOVE_NORMAL_PRIORITY_CLASS) | Act::RulePriority(ABOVE_NORMAL_PRIORITY_CLASS) => '\u{E70E}',
        Act::Prio(BELOW_NORMAL_PRIORITY_CLASS) | Act::RulePriority(BELOW_NORMAL_PRIORITY_CLASS) => '\u{E70D}',
        Act::Prio(IDLE_PRIORITY_CLASS) | Act::RulePriority(IDLE_PRIORITY_CLASS) => '\u{E74B}',
        Act::Prio(_) | Act::RulePriority(_) => '\u{E738}',
        Act::Affinity(false) | Act::CpuGraph(1) => '\u{E80A}',
        Act::Affinity(true) => '\u{E746}',
        Act::CpuGraph(_) | Act::ToggleSummary => '\u{E9D9}',
        Act::OpenDir => '\u{E838}',
        Act::CopyCmd | Act::CopyPerf | Act::CopyRow => '\u{E8C8}',
        Act::Properties => '\u{E90F}',
        Act::Details => '\u{E8FD}',
        Act::RuleLower => '\u{E74B}',
        Act::RuleNotify => '\u{EA8F}',
        Act::RuleDelete => '\u{E74D}',
        Act::Export => '\u{E74E}',
        Act::SetTheme(0) => '\u{E706}',
        Act::SetTheme(1) => '\u{E708}',
        Act::SetTheme(_) => '\u{E7F4}',
        Act::SetSpeed(0) => '\u{EC4A}',
        Act::SetSpeed(1) => '\u{EC49}',
        Act::SetSpeed(_) => '\u{EC48}',
        Act::ShowWindow => '\u{E8A7}',
        Act::RelaunchAdmin => '\u{E7EF}',
        Act::Exit => '\u{E711}',
        Act::Go(_) => '\u{E713}',
        _ => return None,
    })
}

fn label(sign: Option<char>, text: &str) -> Vec<u16> {
    sign.into_iter().collect::<String>().encode_utf16().chain(text.encode_utf16()).chain([0]).collect()
}

pub(super) fn build_menu(items: &[MI], acts: &mut Vec<Act>) -> HMENU {
    unsafe {
        let m = CreatePopupMenu();
        for it in items {
            match it {
                MI::Item(t, a) => {
                    acts.push(*a);
                    AppendMenuW(m, MF_STRING, acts.len(), label(sign_of(it), t).as_ptr());
                }
                MI::Check(t, a, on) => {
                    acts.push(*a);
                    AppendMenuW(m, MF_STRING | if *on { MF_CHECKED } else { 0 }, acts.len(), label(sign_of(it), t).as_ptr());
                }
                MI::Radio(t, a, on) => {
                    acts.push(*a);
                    let mut text = label(sign_of(it), t);
                    let mut mii: MENUITEMINFOW = std::mem::zeroed();
                    mii.cbSize = size_of::<MENUITEMINFOW>() as u32;
                    mii.fMask = MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_STRING;
                    mii.fType = MFT_STRING | MFT_RADIOCHECK;
                    mii.fState = if *on { MFS_CHECKED } else { 0 };
                    mii.wID = acts.len() as u32;
                    mii.dwTypeData = text.as_mut_ptr();
                    InsertMenuItemW(m, GetMenuItemCount(m) as u32, 1, &mii);
                }
                MI::Dim(t) => {
                    AppendMenuW(m, MF_STRING | MF_GRAYED, 0, label(sign_of(it), t).as_ptr());
                }
                MI::Sep => {
                    AppendMenuW(m, MF_SEPARATOR, 0, null());
                }
                MI::Sub(t, sub) => {
                    let h = build_menu(sub, acts);
                    AppendMenuW(m, MF_POPUP, h as usize, label(sign_of(it), t).as_ptr());
                }
            }
        }
        m
    }
}
