//! With Explorer replaced, the parts of Windows' shell that only stood beside it stay off too: its Start menu and the widgets.
//! Phone Link is left alone (the phone beside our Start is it). Settings > Windows parts has a switch for each.
use crate::*;
use winrust_common::{shell_block as block, tf};

const PARTS: [&str; 3] = ["StartMenuExperienceHost.exe", "Widgets.exe", "WidgetService.exe"];

fn journal() -> Result<Journal, String> {
    Journal::open("rust-explorer", Vec::new)
}

/// Off, the old values in the journal first. One that somebody else set is left alone. topbar's guard ends what Windows starts anyway.
pub(super) fn turn_off() -> Result<(), String> {
    let j = journal()?;
    for exe in PARTS {
        if block::debugger(exe).is_none() {
            j.set_reg(&block::ifeo_key(exe), "Debugger", "REG_SZ", &block::noop_debugger())?;
        }
    }
    block::kill_matching(block::blocked_mask());
    Ok(())
}

/// As they were before the install.
pub(super) fn give_back() -> Result<(), String> {
    let j = journal()?;
    j.give_back()?;
    j.finish_if(true);
    Ok(())
}

/// What the question before the install adds: what goes with Explorer, the way back, and the programs that stop working.
pub(crate) fn rx_notes() -> String {
    let own = tf!("Проводник Windows уходит при следующем входе. Вместе с ним выключаются меню «Пуск» и мини-приложения Windows; удаление их возвращает. {} в любой момент возвращает Проводник Windows.", "Windows' Explorer goes at your next sign-in. Its Start menu and widgets go off with it; removing brings them back. {} brings Windows' Explorer back at any time.", tw: "Windows 檔案總管會在下次登入時停用。Windows 的開始功能表與小工具會與檔案總管一併關閉；移除後即會還原。隨時可按 {} 還原 Windows 檔案總管。", "Ctrl + Alt + Shift + E");
    match super::rx_guests_note() { Some(guests) => format!("{own}\n{guests}"), None => own }
}
