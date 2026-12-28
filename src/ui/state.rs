//! Ids, selection and the progress shared with the install thread.
use super::*;

// clickable things
pub(crate) const ID_MAIN: usize = 0; // the primary button of the page
pub(crate) const ID_ROLLBACK: usize = 1;
pub(crate) const ID_OK: usize = 2;
pub(crate) const ID_CANCEL: usize = 3;
pub(crate) const ID_SWITCH: usize = 4;
pub(crate) const ID_LANG: usize = 6;
pub(crate) const ID_UPDATE: usize = 9; // "update available" link in the footer
pub(crate) const ID_BACK: usize = 10;
pub(crate) const ID_TRY: usize = 13; // "try without installing" on the first page, nothing installed yet
pub(crate) const ID_UPD_PAGE: usize = 15; // "Update" picks among the installed components (#539)
pub(crate) const ID_SHORTCUTS: usize = 16; // opens rust-shortcuts.exe when installed
pub(crate) const ID_DEFAULT_APPS: usize = 17; // done page: opens Default apps for WinRust Notepad
pub(crate) const ID_WHOLE: usize = 18; // picks everything that stands in for Windows' own shell
pub(crate) const ID_GEAR: usize = 50; // + plugin index: its settings panel
pub(crate) const ID_CHECK: usize = 100; // + plugin index: the whole window toggles it
pub(crate) const STARTING: usize = usize::MAX - 1; // JOB before apply() picks its first step

pub(crate) const HEAD: u32 = rgb(13, 27, 42); // footer and title bar

thread_local! {
    pub(crate) static PAGE: Cell<u8> = const { Cell::new(0) }; // 0 choosing, 2 working, 3 done
    pub(crate) static DRAGGED: Cell<Dragged> = const { Cell::new(None) }; // see selection::drag
    pub(crate) static REMOVING_ALL: Cell<bool> = const { Cell::new(false) }; // the job is "remove WinRust"
    pub(crate) static UPD_ONLY: Cell<bool> = const { Cell::new(false) }; // the desktop picks components to update, nothing is added or removed (#539)
}
/// Ticks of the "update selected" mode, apart from SELECTED: leaving the mode keeps the install / remove choice as it was.
pub(crate) static PICK: [std::sync::atomic::AtomicBool; PLUGINS.len()] = [const { std::sync::atomic::AtomicBool::new(false) }; PLUGINS.len()];

/// What "update selected" can refresh: installed non-cleanup components whose files differ from this installer (debloat and purge would run again).
pub(crate) fn open_update_page() {
    UPD_ONLY.set(true);
    updatable().for_each(|i| PICK[i].store(STALE[i].load(Relaxed), Relaxed));
    MSG.lock().unwrap().0.clear();
    PAGE.set(0);
    HOVER.set(None);
}

pub(crate) fn updatable() -> impl Iterator<Item = usize> {
    rows().filter(|&i| PLUGINS[i].group != CLEANUP && INSTALLED[i].load(Relaxed))
}

/// Whether an installed component differs from the copy this installer carries: what the Update page offers (#1411).
pub(crate) fn any_stale() -> bool {
    updatable().any(|i| STALE[i].load(Relaxed))
}

/// The picked components, in install order: only those that are really outdated.
pub(crate) fn picked() -> Vec<usize> {
    updatable().filter(|&i| STALE[i].load(Relaxed) && PICK[i].load(Relaxed)).collect()
}
/// What the last job did, (plugin, install?, error) in order: the done page lists it.
pub(crate) static RESULTS: Mutex<Vec<(usize, bool, Option<String>)>> = Mutex::new(Vec::new());

/// Installable components, in install order (topbar comes before rust-explorer, which needs it).
pub(crate) fn ready() -> impl Iterator<Item = usize> {
    (0..PLUGINS.len()).filter(|&i| PLUGINS[i].actions.is_some() && PLUGINS[i].bulk && (offered(PLUGINS[i].name) || INSTALLED[i].load(Relaxed)))
}

/// On request only (command line `install debloat` or its box here), never part of "install everything".
pub(crate) fn extras() -> impl Iterator<Item = usize> {
    (0..PLUGINS.len()).filter(|&i| PLUGINS[i].actions.is_some() && !PLUGINS[i].bulk)
}

/// Every component the window can install, in install order: the components, then the extras.
pub(crate) fn rows() -> impl Iterator<Item = usize> {
    ready().chain(extras())
}

/// What the button would do now: (to remove, to install).
pub(crate) fn diff() -> (Vec<usize>, Vec<usize>) {
    let list: Vec<usize> = rows().collect();
    let (rm, mut add) = plan(&list, |i| INSTALLED[i].load(Relaxed), |i| SELECTED[i].load(Relaxed));
    if wt_action() == WtAction::Reconfigure {
        if let Some(wt) = wt_index() {
            if !add.contains(&wt) && !rm.contains(&wt) {
                add.push(wt);
            }
        }
    }
    if WHOLE.load(Relaxed) {
        add.extend(WHOLE_SHELL.iter().filter_map(|n| index(n)).filter(|&i| INSTALLED[i].load(Relaxed) && SELECTED[i].load(Relaxed) && STALE[i].load(Relaxed)));
        add.sort_unstable();
        add.dedup();
    }
    (rm, add)
}

/// "Whole shell" was clicked: its installed parts that are older than this installer are renewed too, so that they fit together.
static WHOLE: AtomicBool = AtomicBool::new(false);

/// Per-app selection state for the `wintools` bundle, shared with the background install thread.
static WT_UI: Mutex<WtUiState> = Mutex::new(WtUiState::empty());

pub(crate) fn wt_index() -> Option<usize> {
    PLUGINS.iter().position(|p| p.name == "wintools")
}

pub(crate) fn wt_selected() -> winrust_common::wintools::WtSelection {
    WT_UI.lock().unwrap().selected
}

pub(crate) fn wt_action() -> WtAction {
    WT_UI.lock().unwrap().action()
}

pub(crate) fn wt_sync_installed_from_disk() {
    let installed = wt_index().is_some_and(|i| INSTALLED[i].load(Relaxed));
    let saved = wt_installed_selection();
    WT_UI.lock().unwrap().refresh_installed(installed, saved);
}

pub(crate) fn wt_toggle_bundle() -> bool {
    let on = WT_UI.lock().unwrap().toggle_bundle();
    if let Some(wt) = wt_index() {
        SELECTED[wt].store(on, Relaxed);
    }
    on
}

pub(crate) fn wt_toggle_tool(tool: winrust_common::wintools::WtTool) -> bool {
    let on = WT_UI.lock().unwrap().toggle_tool(tool);
    if let Some(wt) = wt_index() {
        SELECTED[wt].store(on, Relaxed);
    }
    on
}

pub(crate) fn wt_toggle_all() -> bool {
    let mut g = WT_UI.lock().unwrap();
    let on = if g.selected.is_all() { g.clear_all() } else { g.select_all() };
    drop(g);
    if let Some(wt) = wt_index() {
        SELECTED[wt].store(on, Relaxed);
    }
    on
}

fn index(name: &str) -> Option<usize> {
    PLUGINS.iter().position(|p| p.name == name)
}

/// Whether everything that stands in for Windows' shell is picked.
pub(crate) fn whole_selected() -> bool {
    WHOLE_SHELL.iter().filter_map(|n| index(n)).all(|i| SELECTED[i].load(Relaxed)) && wt_selected().is_all()
}

/// Picks all of it. The file manager alone goes: the Explorer replacement brings the same one.
pub(crate) fn select_whole() {
    WHOLE.store(true, Relaxed);
    DRAGGED.set(None);
    MSG.lock().unwrap().0.clear();
    if !wt_selected().is_all() { wt_toggle_all(); }
    WHOLE_SHELL.iter().filter_map(|n| index(n)).for_each(|i| SELECTED[i].store(true, Relaxed));
    if let Some(alone) = index("rust-explorer-app") { SELECTED[alone].store(false, Relaxed); }
}

/// The desktop starts as the system is, so a click there is a change the user makes. Only on a system without WinRust the
/// tools that replace nothing are picked already.
pub(crate) fn reset_selection() {
    WHOLE.store(false, Relaxed);
    UPD_ONLY.set(false);
    DRAGGED.set(None);
    PICK.iter().for_each(|p| p.store(false, Relaxed));
    let fresh = !rows().any(|i| INSTALLED[i].load(Relaxed));
    for i in rows() {
        SELECTED[i].store(preselected(PLUGINS[i].name, INSTALLED[i].load(Relaxed), fresh), Relaxed);
    }
    if let Some(wt) = wt_index() {
        let on_disk = INSTALLED[wt].load(Relaxed);
        let st = WtUiState::init(on_disk, wt_installed_selection());
        SELECTED[wt].store(st.bundle_checked(), Relaxed);
        *WT_UI.lock().unwrap() = st;
    }
}

/// The running job's steps, (plugin, install?) in order: the progress page reads it.
pub(crate) static STEPS: Mutex<Vec<(usize, bool)>> = Mutex::new(Vec::new());
