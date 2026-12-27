//! The search in the title bar: its field, the words in it, and the list of what it found under it.
use super::*;

/// The most results on screen at once.
pub(super) const HITS: usize = 8;
const HIT_H: i32 = 40;

pub(super) fn search_placeholder_for(l: winrust_common::Lang) -> &'static str {
    use winrust_common::Lang::*;
    match l {
        Ru => "Найти параметр", En => "Find a setting", Ja => "設定の検索", Pt => "Localizar uma configuração",
        Zh => "查找设置", Cs => "Najít nastavení", Es => "Buscar una configuración", De => "Einstellung suchen",
        Fr => "Rechercher un paramètre", Tr => "Ayar bulun", ZhTw => "尋找設定", Ko => "설정 검색", Uk => "Знайти параметр", Ar => "البحث عن إعداد", Pl => "Znajdź ustawienie",
    }
}

/// The search box: centred in the title bar, between the back arrow and the caption buttons.
pub(super) fn search_pill(cw: i32, dpi: i32) -> RECT {
    let p = |v: i32| v * dpi / 96;
    let (from, to) = (p(130), chrome::title_right(cw, dpi) - p(8));
    let w = p(516).min(to - from).max(p(80));
    let left = (cw / 2 - w / 2).min(to - w).max(from);
    RECT { left, top: p(8), right: left + w, bottom: p(40) }
}

/// The text field inside the box.
pub(super) fn field(cw: i32, dpi: i32) -> RECT {
    let (r, p) = (search_pill(cw, dpi), |v: i32| v * dpi / 96);
    RECT { left: r.left + p(41), top: r.top + p(7), right: r.right - p(16), bottom: r.bottom - p(5) }
}

/// Where `n` results show (device px) and how many of them; None when nothing is searched.
pub(super) fn list_rect(a: &App, cw: i32, n: usize) -> Option<(RECT, usize)> {
    let p = |v: i32| v * a.dpi / 96;
    let s = search_pill(cw, a.dpi);
    (!a.nav_query.trim().is_empty()).then(|| {
        let shown = n.min(HITS);
        (RECT { top: s.bottom + p(4), bottom: s.bottom + p(4 + 8 + HIT_H * shown.max(1) as i32), ..s }, shown)
    })
}

/// The result under (x, y): None beside the list, Some(None) on it but on no line.
pub(super) fn hit_at(a: &App, cw: i32, x: i32, y: i32) -> Option<Option<usize>> {
    let n = if a.nav_query.trim().is_empty() { return None } else { hits(a).len() };
    let (r, shown) = list_rect(a, cw, n)?;
    if x < r.left || x >= r.right || y < r.top || y >= r.bottom {
        return None;
    }
    let k = (y - r.top - 4 * a.dpi / 96).max(0) / (HIT_H * a.dpi / 96).max(1);
    Some(((k as usize) < shown).then_some(a.hits_top + k as usize))
}

pub(super) fn hits(a: &App) -> Vec<find::Hit> { find::hits_with(&a.pages, &a.nav_query, page_visible) }

/// "Display" for a page's setting, "System" for a page: where a result leads.
fn place_of(e: &find::Hit, pages: &[Page]) -> String {
    let up = |i: usize| groups::parent(i).map(|p| pages[p].title.clone()).unwrap_or_default();
    match (e.name.is_empty(), e.section.is_empty()) {
        (true, _) => up(e.page),
        (_, true) => pages[e.page].title.clone(),
        _ => format!("{} \u{203A} {}", pages[e.page].title, e.section),
    }
}

/// The list over the page, drawn last.
pub(crate) unsafe fn paint_hits(mem: HDC, a: &App, t: &Theme, cw: i32) {
    let list = if a.nav_query.trim().is_empty() { return } else { hits(a) };
    let Some((r, shown)) = list_rect(a, cw, list.len()) else { return };
    let p = |v: i32| v * a.dpi / 96;
    let rd = |v: i32| if t.square { 0 } else { p(v) };
    let line = |k: usize| RECT { left: r.left + p(4), top: r.top + p(4 + HIT_H * k as i32), right: r.right - p(4), bottom: r.top + p(4 + HIT_H * (k as i32 + 1) - 2) };
    unsafe {
        glass::with_canvas(mem, |g| {
            for n in [6, 4, 2] {
                let s = inset(r, -p(n));
                glass::fill_rounded_on(g, RECT { top: s.top + p(4), bottom: s.bottom + p(4), ..s }, 0, if t.light { 0.04 } else { 0.11 }, rd(16) + p(2 * n));
            }
            glass::fill_rounded_on(g, r, t.card, 1.0, rd(16));
            glass::outline(g, r, t.fg, 0.10, 1.0, rd(16));
            for (k, e) in list.iter().skip(a.hits_top).take(shown).enumerate() {
                let b = line(k);
                if a.nav_hover == Some(Nav::Hit(a.hits_top + k)) {
                    glass::fill_rounded_on(g, b, t.fg, 0.07, rd(8));
                }
                let (cy, s) = ((b.top + b.bottom) / 2, p(18));
                icons::paint(g, groups::of(e.page), RECT { left: b.left + p(12), top: cy - s / 2, right: b.left + p(12) + s, bottom: cy - s / 2 + s });
            }
        });
        let mut ink = Ink::new(r, 1.0);
        for (k, e) in list.iter().skip(a.hits_top).take(shown).enumerate() {
            let b = line(k);
            let name = if e.name.is_empty() { &a.pages[e.page].title } else { &e.name };
            let to = RECT { left: b.left + p(42), right: b.right - p(12), ..b };
            let w = text_width(mem, a.fonts[0], name).min((to.right - to.left) * 3 / 5);
            ink.body(14.0, name, RECT { right: to.left + w + p(2), ..to }, t.fg, DT_LEFT);
            ink.body(12.0, &place_of(e, &a.pages), RECT { left: to.left + w + p(16), ..to }, t.dim, DT_RIGHT);
        }
        if list.is_empty() {
            ink.body(14.0, t!("Ничего не найдено", "No results", ar: "لم يتم العثور على شيء", ja: "見つかりませんでした", pt: "Nada encontrado", zh: "未找到结果", es: "Sin resultados", de: "Keine Ergebnisse", fr: "Aucun résultat", tr: "Sonuç yok", tw: "找不到結果", ko: "결과 없음", uk: "Нічого не знайдено", pl: "Brak wyników"), RECT { left: r.left + p(16), ..r }, t.dim, DT_LEFT);
        }
        ink.flush(mem, r, a);
    }
}

/// Keys of the search field: Up and Down pick a result, Enter opens the picked one, or the first; Enter and Esc end the search.
pub(crate) unsafe fn key(hwnd: HWND, k: VIRTUAL_KEY) {
    let picked = APP.with_borrow(|a| if let Some(Nav::Hit(i)) = a.nav_hover { Some(i) } else { None });
    unsafe {
        if matches!(k, VK_UP | VK_DOWN) {
            APP.with_borrow_mut(|a| {
                let Some(last) = hits(a).len().checked_sub(1) else { return };
                let to = picked.map_or(0, |i| if k == VK_UP { i.saturating_sub(1) } else { (i + 1).min(last) });
                (a.nav_hover, a.hits_top) = (Some(Nav::Hit(to)), first_shown(to, a.hits_top));
            });
            InvalidateRect(hwnd, null(), 0);
            return;
        }
        if k == VK_RETURN {
            return open(hwnd, picked.unwrap_or(0));
        }
        close_search(hwnd);
    }
}

/// The first line shown so that line `i` is on screen, moving the least.
fn first_shown(i: usize, top: usize) -> usize {
    top.max((i + 1).saturating_sub(HITS)).min(i)
}

/// The wheel over the list: `by` lines.
pub(crate) fn wheel(a: &mut App, by: i32) -> bool {
    if a.nav_query.trim().is_empty() {
        return false;
    }
    let max = hits(a).len().saturating_sub(HITS);
    (a.hits_top, a.nav_hover) = (a.hits_top.saturating_add_signed(by as isize).min(max), None);
    true
}

/// Opens result `i`; a row the search found is scrolled to and marked.
pub(crate) unsafe fn open(hwnd: HWND, i: usize) {
    let hit = APP.with_borrow(|a| hits(a).into_iter().nth(i));
    unsafe {
        close_search(hwnd);
        if let Some(e) = hit { find::open(hwnd, e.page, e.section, e.name) }
    }
}

/// Puts the cursor in the search box.
pub(crate) unsafe fn focus_search(hwnd: HWND) {
    unsafe {
        let mut ed = GetDlgItem(hwnd, NAV_SEARCH);
        if ed.is_null() {
            let (dpi, font) = APP.with_borrow(|a| (a.dpi, a.fonts[0]));
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rc);
            let e = field(rc.right, dpi);
            ed = CreateWindowExW(0, wide("EDIT").as_ptr(), null(), WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32, e.left, e.top, e.right - e.left, e.bottom - e.top, hwnd, NAV_SEARCH as HMENU, GetModuleHandleW(null()), null());
            if ed.is_null() {
                return;
            }
            winrust_common::style::solid_child(ed);
            SendMessageW(ed, WM_SETFONT, font as usize, 0);
            SendMessageW(ed, EM_LIMITTEXT, 100, 0);
            EDIT_PROC.store(SetWindowLongPtrW(ed, GWLP_WNDPROC, edit_proc as *const () as isize), std::sync::atomic::Ordering::Relaxed);
        }
        SetFocus(ed);
        SendMessageW(ed, EM_SETSEL, 0, -1);
        InvalidateRect(hwnd, null(), 0);
    }
}

/// The window's size changed: the field follows its box.
pub(crate) unsafe fn place_search(hwnd: HWND) {
    unsafe {
        let ed = GetDlgItem(hwnd, NAV_SEARCH);
        if ed.is_null() { return; }
        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rc);
        let e = field(rc.right, APP.with_borrow(|a| a.dpi));
        MoveWindow(ed, e.left, e.top, e.right - e.left, e.bottom - e.top, 1);
    }
}

/// Empties the search and takes its field away.
pub(crate) unsafe fn close_search(hwnd: HWND) {
    unsafe {
        let ed = GetDlgItem(hwnd, NAV_SEARCH);
        if !ed.is_null() {
            if GetFocus() == ed {
                SetFocus(hwnd);
            }
            DestroyWindow(ed);
        }
        APP.with_borrow_mut(|a| {
            a.nav_query.clear();
            (a.hits_top, a.nav_hover) = (0, None);
        });
        InvalidateRect(hwnd, null(), 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_stays_between_the_arrow_and_the_caption_buttons() {
        for dpi in [96, 120, 144, 192] {
            for w in [680, 940, 1200, 2200] {
                let r = search_pill(w * dpi / 96, dpi);
                assert!(r.left >= 130 * dpi / 96 && r.right < chrome::title_right(w * dpi / 96, dpi) && r.right - r.left <= 516 * dpi / 96, "{w} {dpi}");
            }
        }
        assert_eq!((search_pill(1200, 96).left, search_pill(1200, 96).right), (342, 858)); // where Windows has it
    }

    #[test]
    fn a_picked_result_is_scrolled_into_view_only_when_it_is_outside() {
        assert_eq!((first_shown(2, 0), first_shown(8, 0), first_shown(1, 5), first_shown(6, 5)), (0, 1, 1, 5));
    }

    #[test]
    fn the_hint_fits_its_box_in_every_language() {
        use winrust_common::Lang::*;
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            for dpi in [96, 144, 192] {
                let font = CreateFontW(-(14 * dpi / 96), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr()) as isize;
                let f = field(680 * dpi / 96, dpi);
                for l in [En, Ru, Ja, Pt, Zh, Cs, Es, De, Fr, Tr, ZhTw, Ko, Uk, Ar, Pl] {
                    let w = text_width(dc, font, search_placeholder_for(l));
                    assert!(w <= f.right - f.left, "{l:?} at {dpi}: {w}");
                }
                DeleteObject(font as _);
            }
            DeleteDC(dc);
        }
    }
}
