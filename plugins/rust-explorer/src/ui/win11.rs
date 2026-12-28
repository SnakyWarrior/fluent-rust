//! File Explorer's title strip, navigation row and command bar.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TRACKMOUSEEVENT, TrackMouseEvent, TME_LEAVE, TME_NONCLIENT};

thread_local! { static ACTIVE: Cell<bool> = const { Cell::new(false) }; }
#[cfg(test)]
pub(super) fn set_test_layout(on: bool) { ACTIVE.set(on); }
pub(crate) fn enabled() -> bool { ACTIVE.get() }
pub(crate) fn load() { ACTIVE.set(!place_file().with_file_name("classic-layout").is_file()); }
pub(super) const HEIGHT: i32 = 135; // title strip, navigation row and command bar, DIP
pub(crate) fn title() -> &'static str {
    t!("Макет Windows 11", "Windows 11 layout", ar: "تخطيط Windows 11", ja: "Windows 11 レイアウト", pt: "Layout do Windows 11", zh: "Windows 11 布局", cs: "Rozložení Windows 11", es: "Diseño de Windows 11", de: "Windows 11-Layout", fr: "Disposition Windows 11", tr: "Windows 11 düzeni", tw: "Windows 11 版面配置", ko: "Windows 11 레이아웃", uk: "Макет Windows 11")
}

pub(crate) fn toggle(h: HWND) {
    if desk() { return; }
    flip_marker(&place_file().with_file_name("classic-layout"));
    load();
    crate::load_compact();
    NEW_W.set(0);
    CAP_DOWN.set(0);
    CAP_HOT.set(0);
    HOT.set(NONE);
    SCOPE_RECT.set(RECT::default());
    unsafe {
        prepare_browser_frame(h);
        restyle(h); // fonts, row height and columns are the layout's own
        nav_refresh();
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        layout_children(r.right, r.bottom);
        place_edit(ST.with_borrow(|st| st.tab));
        RedrawWindow(h, ptr::null(), ptr::null_mut(), RDW_INVALIDATE | RDW_FRAME | RDW_ALLCHILDREN);
    }
}

pub(super) const SORT: i32 = 21;
pub(super) const SHARE: i32 = 22;

pub(crate) unsafe fn build_sort_menu() -> HMENU {
    let sort = CreatePopupMenu();
    let (col, asc) = (SORT_COL.load(Relaxed), SORT_ASC.load(Relaxed));
    // columns of sort_rows: 0 name, 1 modified, 2 type, 3 size
    let cols = [
        (0usize, "\u{E8D2}", t!("По имени", "Name", ar: "الاسم", ja: "名前", pt: "Nome", zh: "名称", es: "Nombre", fr: "Nom", tr: "Ad", tw: "名稱", uk: "За назвою", de: "Name", pl: "Nazwa")),
        (1, "\u{E787}", t!("По дате изменения", "Date modified", ar: "تاريخ التعديل", ja: "更新日時", pt: "Data de modificação", zh: "修改日期", es: "Fecha de modificación", de: "Änderungsdatum", fr: "Date de modification", tr: "Değiştirilme tarihi", tw: "修改日期", uk: "За датою зміни", pl: "Data modyfikacji")),
        (2, "\u{E7C3}", t!("По типу", "Type", ar: "النوع", ja: "種類", pt: "Tipo", zh: "类型", es: "Tipo", de: "Typ", tr: "Tür", tw: "類型", uk: "За типом", pl: "Typ")),
        (3, "\u{E9D9}", t!("По размеру", "Size", ar: "الحجم", ja: "サイズ", pt: "Tamanho", zh: "大小", es: "Tamaño", de: "Größe", fr: "Taille", tr: "Boyut", tw: "大小", uk: "За розміром", pl: "Rozmiar")),
    ];
    for (c, glyph, lbl) in cols { menu::item(sort, 20 + c, glyph, lbl, col == c); }
    menu::sep(sort);
    menu::item(sort, 30, "\u{E74A}", t!("По возрастанию", "Ascending", ar: "تصاعدي", ja: "昇順", pt: "Crescente", zh: "升序", es: "Ascendente", de: "Aufsteigend", fr: "Croissant", tr: "Artan", tw: "遞增", uk: "За зростанням", pl: "Rosnąco"), asc);
    menu::item(sort, 31, "\u{E74B}", t!("По убыванию", "Descending", ar: "تنازلي", ja: "降順", pt: "Decrescente", zh: "降序", es: "Descendente", de: "Absteigend", fr: "Décroissant", tr: "Azalan", tw: "遞減", uk: "За спаданням", pl: "Malejąco"), !asc);
    sort
}

pub(crate) unsafe fn sort_menu(h: HWND) {
    let list = ST.with_borrow(|st| st.list);
    let (m, groups) = (build_sort_menu(), CreatePopupMenu());
    menu::sep(m);
    crate::group_rows(groups);
    crate::group_menu(m, groups);
    menu::under(menu_anchor(SORT));
    let id = menu::track(h, m);
    match id {
        13 | 58 => { crate::group_pick(id); reload_kept(h); }
        20..=23 => sort_column(h, list, id as usize - 20, SORT_ASC.load(Relaxed)),
        30 | 31 => sort_column(h, list, SORT_COL.load(Relaxed), id == 30),
        _ => {}
    }
}

thread_local! {
    static CAP_DOWN: Cell<u32> = const { Cell::new(0) };
    static CAP_HOT: Cell<u32> = const { Cell::new(0) };
}

fn caption_rect(cw: i32, index: i32) -> RECT {
    rc(cw - sc(46 * index), 0, cw - sc(46 * (index - 1)), sc(29))
}

// Keep the system resize borders. Blank tab-strip space and caption buttons
// go through the native non-client path for dragging, the system menu and Snap.
pub(crate) unsafe fn window_frame(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if !enabled() { return None; }
    match m {
        WM_NCCALCSIZE if wp != 0 && GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION != 0 => {
            let r = lp as *mut RECT;
            let old = *r;
            DefWindowProcW(h, m, wp, lp);
            (*r).top = old.top + if IsZoomed(h) != 0 { (*r).left - old.left } else { 1 }; // at 0 Windows draws its own buttons under ours
            Some(0)
        }
        WM_GETMINMAXINFO => {
            let info = &mut *(lp as *mut MINMAXINFO);
            info.ptMinTrackSize = POINT { x: sc(440), y: sc(280) };
            Some(0)
        }
        WM_NCHITTEST => {
            let mut p = POINT { x: lp as i16 as i32, y: (lp >> 16) as i16 as i32 };
            ScreenToClient(h, &mut p);
            let mut r = RECT::default();
            GetClientRect(h, &mut r);
            if !inside(&r, p.x, p.y) { return None; }
            if p.y >= sc(40) { return Some(HTCLIENT as isize); }
            for (i, code) in [(1, HTCLOSE), (2, HTMAXBUTTON), (3, HTMINBUTTON)] {
                if inside(&caption_rect(r.right, i), p.x, p.y) { return Some(code as isize); }
            }
            if p.y < sc(5) && IsZoomed(h) == 0 { return Some(HTTOP as isize); }
            let n = ST.with(|s| s.try_borrow().map_or(1, |s| s.tabs.len()));
            Some(if hit(&layout(r.right, n), p.x, p.y) == NONE { HTCAPTION } else { HTCLIENT } as isize)
        }
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if matches!(wp as u32, HTCLOSE | HTMINBUTTON | HTMAXBUTTON) => {
            CAP_DOWN.set(wp as u32);
            Some(0)
        }
        WM_NCLBUTTONUP if CAP_DOWN.get() != 0 => {
            if CAP_DOWN.replace(0) == wp as u32 {
                let cmd = match wp as u32 {
                    HTMINBUTTON => SC_MINIMIZE,
                    HTMAXBUTTON if IsZoomed(h) != 0 => SC_RESTORE,
                    HTMAXBUTTON => SC_MAXIMIZE,
                    _ => SC_CLOSE,
                };
                PostMessageW(h, WM_SYSCOMMAND, cmd as usize, 0);
            }
            Some(0)
        }
        WM_NCMOUSEMOVE | 0x02A2 => {
            let hot = if m == WM_NCMOUSEMOVE { wp as u32 } else { 0 };
            if hot == 0 { CAP_DOWN.set(0); }
            if CAP_HOT.replace(hot) != hot {
                if hot != 0 {
                    let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_NONCLIENT | TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                    TrackMouseEvent(&mut track);
                }
                let bar = ST.with(|s| s.try_borrow().map_or(ptr::null_mut(), |s| s.tab));
                if !bar.is_null() { InvalidateRect(bar, ptr::null(), 0); }
            }
            matches!(hot, HTCLOSE | HTMINBUTTON | HTMAXBUTTON).then_some(0)
        }
        _ => None,
    }
}

pub(super) unsafe fn caption(dc: HDC, bar: HWND, cw: i32) {
    let max = if IsZoomed(GetParent(bar)) != 0 { "\u{E923}" } else { "\u{E922}" };
    let old = SelectObject(dc, kept_font(10, 400, "Segoe MDL2 Assets") as HFONT);
    for (i, code, glyph) in [(1, HTCLOSE, "\u{E8BB}"), (2, HTMAXBUTTON, max), (3, HTMINBUTTON, "\u{E921}")] {
        let r = caption_rect(cw, i);
        let hot = CAP_HOT.get() == code;
        if hot { fill(dc, r, if i == 1 { 0x231ac4 } else { pal().hover }, 0); }
        text(dc, glyph, r, if hot && i == 1 { 0xffffff } else { pal().text }, DT_CENTER);
    }
    SelectObject(dc, old);
}

pub(super) unsafe fn folder_icon(dc: HDC, x: i32, y: i32, index: i32) {
    let list = small_icons();
    if list == 0 || index < 0 { return; }
    ImageList_DrawEx(list as _, index, dc, x - sc(8), y - sc(8), sc(16), sc(16), CLR_NONE as u32, CLR_NONE as u32, ILD_TRANSPARENT);
}

pub(super) fn folder_index() -> i32 {
    thread_local!(static ICON: i32 = stock_icon(windows_sys::Win32::UI::Shell::SIID_FOLDER));
    ICON.with(|i| *i)
}

/// Use the sidebar's cached labels and system icons. Never open a drive during a repaint.
pub(super) fn root_display(path: &Path) -> Option<(String, i32)> {
    if path.parent().is_some() { return None; }
    DRIVES.with_borrow(|drives| drives.iter().find(|d| path.as_os_str().eq_ignore_ascii_case(Path::new(&d.root).as_os_str()))
        .map(|d| (d.title.clone(), drive_icon(d))))
}

pub(super) fn tab_display(path: &PathBuf) -> (String, i32) {
    if this_pc(path) {
        thread_local!(static PC: i32 = stock_icon(SIID_DESKTOPPC));
        return (pc_label().into(), PC.with(|v| *v));
    }
    root_display(path).unwrap_or_else(|| (label(path), folder_index()))
}

pub(super) fn details_label() -> &'static str { t!("Сведения", "Details", ar: "التفاصيل", de: "Details", ja: "詳細", pt: "Detalhes", zh: "详细信息", es: "Detalles", fr: "Détails", tr: "Ayrıntılar", tw: "詳細資料", uk: "Відомості") }

/// Under the pointer, or its menu is open.
unsafe fn lit(key: i32, r: RECT) -> bool {
    HOT.get() == key || menu::over_button().is_some_and(|b| {
        let mut p = POINT { x: b.left, y: b.top };
        ScreenToClient(chrome_window(), &mut p);
        (p.x, p.y) == (r.left, r.top)
    })
}

/// A button with a sign and, where there is room, a name; all but the details pane's switch open a menu.
unsafe fn dropdown(dc: HDC, key: i32, r: RECT, glyph: &str, tint: Tint, title: &str) {
    if r.right <= r.left { return; }
    let wide = r.right - r.left > sc(44);
    let toggle = key == SIDE;
    if toggle && crate::details::enabled() { fill(dc, r, pal().active, sc(8)); }
    glow(dc, key, r, pal().bg, pal().hover, sc(8), lit(key, r));
    let old = SelectObject(dc, kept_font(16, 400, winrust_common::style::icon_face()) as HFONT);
    let sign = if wide { rc(r.left, r.top, r.left + sc(34), r.bottom) } else { r };
    if glyph.is_empty() { lines(dc, sign, 16, 4, pal().text); } else if key == NEW { plus_ring(dc, sign); } else { two_tone(dc, glyph, sign, tint, true); }
    if wide {
        SelectObject(dc, kept_font(12, 400, ui_face()) as HFONT);
        let end = r.left + sc(34) + label_width(dc, title);
        text(dc, title, rc(r.left + sc(34), r.top, r.right, r.bottom), pal().text, DT_LEFT);
        if !toggle {
            SelectObject(dc, kept_font(8, 400, winrust_common::style::icon_face()) as HFONT);
            text(dc, "\u{E70D}", rc(end, r.top, end + sc(20), r.bottom), pal().text, DT_CENTER);
        }
    }
    SelectObject(dc, old);
}

/// New's sign, a plus in a ring. Drawn: the font's own ring is fitted to whole pixels at this size and comes out with corners.
unsafe fn plus_ring(dc: HDC, r: RECT) {
    use windows_sys::Win32::Graphics::GdiPlus::*;
    let (mut g, mut pen): (*mut GpGraphics, *mut GpPen) = (ptr::null_mut(), ptr::null_mut());
    if GdipCreateFromHDC(dc, &mut g) != 0 { return; }
    let argb = |c: u32| 0xFF00_0000 | (c & 0xFF) << 16 | c & 0xFF00 | c >> 16 & 0xFF;
    // the middle of a pixel: the plus and the ring's four sides lie on whole ones
    let (x, y) = (((r.left + r.right) / 2) as f32 + 0.5, ((r.top + r.bottom) / 2) as f32 + 0.5);
    let (ring, arm) = (sc(7) as f32, sc(3) as f32 + 0.5);
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
    GdipCreatePen1(argb(pal().text), sc(1) as f32, UnitPixel, &mut pen);
    GdipDrawEllipse(g, pen, x - ring, y - ring, 2.0 * ring, 2.0 * ring);
    GdipSetPenColor(pen, argb(accent()));
    GdipDrawLine(g, pen, x - arm, y, x + arm, y);
    GdipDrawLine(g, pen, x, y - arm, x, y + arm);
    GdipDeletePen(pen);
    GdipDeleteGraphics(g);
}

pub(super) unsafe fn commands(dc: HDC, l: &Layout, can_back: bool, can_fwd: bool, focused: bool, query: Option<&str>, folder: &str) {
    let hot = HOT.get();
    let f_glyph = kept_font(16, 400, winrust_common::style::icon_face()) as HFONT;
    let f_nav = kept_font(14, 400, winrust_common::style::icon_face()) as HFONT;
    let f_txt = kept_font(14, 400, ui_face()) as HFONT;
    let (list, thumbs) = ST.with(|s| s.try_borrow().map_or((ptr::null_mut(), false), |s| (s.list, s.thumbs)));
    let selected = !list.is_null() && SendMessageW(list, LVM_GETSELECTEDCOUNT, 0, 0) > 0;
    SelectObject(dc, f_glyph);
    for (k, r, g, tint, enabled) in [(BACK, l.back, "\u{E72B}", &[][..], can_back), (FWD, l.fwd, "\u{E72A}", &[], can_fwd), (UP, l.up, "\u{E74A}", &[], true), (RELOAD, l.reload, "\u{E72C}", &[], true), (SHARE, l.share, "\u{E72D}", TINT_SHARE, selected), (MORE, l.more, "\u{E712}", &[], true)] {
        if r.right <= r.left { continue; }
        if enabled { glow(dc, k, r, pal().bg, pal().hover, sc(8), lit(k, r)); }
        SelectObject(dc, if r.top < sc(88) { f_nav } else { f_glyph });
        two_tone(dc, g, r, tint, enabled);
    }
    dropdown(dc, NEW, l.new, "\u{ECC8}", &[], new_label());
    dropdown(dc, SORT, l.sort, "\u{E8CB}", TINT_SORT, tip_text(SORT));
    dropdown(dc, VIEW, l.view, if thumbs { "\u{E80A}" } else { "" }, &[], viewmode::title());
    dropdown(dc, SIDE, l.side, "\u{E90D}", TINT_SIDE, details_label());
    let mut seams = vec![l.view.right + sc(5)];
    if let Some(r) = l.cmds.get(6) { seams.push(r.right + sc(5)); }
    if let (Some(first), Some(last)) = (l.cmds.first(), l.cmds.get(4)) { seams.extend([first.left - sc(9), last.right + sc(8)]); }
    for x in seams { fill(dc, rc(x, sc(95), x + 1, sc(127)), mix(pal().bg, pal().text, 0.1), 0); }
    for (i, r) in l.cmds.iter().enumerate() {
        glow(dc, CMD + i as i32, *r, pal().bg, pal().hover, sc(8), hot == CMD + i as i32);
        two_tone(dc, CMD_GLYPHS[i], *r, TINT_CMDS[i], selected || i == 2 || i > 4);
    }

    let typing = focused && asking();
    for (r, active) in [(l.pill, focused && !typing), (l.search, typing)] {
        fill(dc, r, pill(), sc(8));
        if active { fill(dc, rc(r.left + 1, r.bottom - sc(2), r.right - 1, r.bottom), pal().accent, sc(2)); }
    }
    let srch = l.search;
    SelectObject(dc, kept_font(12, 400, winrust_common::style::icon_face()) as HFONT);
    text(dc, "\u{E721}", rc(srch.right - sc(36), srch.top, srch.right, srch.bottom), pal().text, DT_CENTER);
    if !typing {
        SelectObject(dc, f_txt);
        let hint = format!("{} {}", tip_text(SEARCH), folder);
        let query = query.filter(|_| !recent());
        text(dc, query.unwrap_or(&hint), rc(srch.left + sc(15), srch.top, srch.right - sc(36), srch.bottom), if query.is_some() { pal().text } else { pal().dim }, DT_LEFT);
    }
    SelectObject(dc, f_glyph);
    text(dc, "\u{E7F4}", rc(l.pill.left + sc(7), l.pill.top, l.pill.left + sc(35), l.pill.bottom), pal().text, DT_CENTER);
}
