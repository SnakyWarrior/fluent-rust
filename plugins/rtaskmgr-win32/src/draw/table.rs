use crate::{app::*, data::*, model::*, ui::*};
use super::{ROW_H, draw_vbar};

fn has_icon(page: Page, row: &Row) -> bool {
    row.icon_path.is_some() || page == Page::Processes || fluent() && matches!(page, Page::Details | Page::Startup) || (page == Page::Users && row.depth > 0)
}

/// Where the text of the first column starts, from the left edge of its cell: after the arrow of a group and the icon.
pub fn name_x(g: &G, page: Page, row: &Row) -> i32 {
    let tree = matches!(page, Page::Processes | Page::Users);
    if fluent() {
        let icon = if has_icon(page, row) { g.px(22.0) } else { 0 };
        return g.px(if tree { 37.0 } else { 16.0 }) + row.depth as i32 * g.px(22.0) + icon;
    }
    let arrow = if tree { g.px(18.0) } else { 0 };
    let icon = if has_icon(page, row) { g.px(16.0) + g.px(8.0) } else { 0 };
    g.px(8.0) + g.px(4.0) + row.depth as i32 * g.px(22.0) + arrow + icon
}

impl App {
    // ---------------- таблица ----------------
    pub fn draw_table(&self, g: &G, ui: &Ui, d: &Data, lay: &Lay) {
        let th = g.th;
        let page = ui.page;
        let cols = columns(page);
        let xs = &lay.col_x;
        let area = lay.rows_area;
        let (fluent, font) = (fluent(), cell_font());

        self.draw_header(g, ui, d, lay);
        // граница, под которой курсор (или которую тянут): тонкая линия акцентом
        if let Hit::ColResize(i) = ui.hit {
            if i < lay.col_x.len() {
                g.vline(lay.col_x[i] - 1, lay.header.t, lay.header.b, th.accent);
            }
        }
        // where the dragged column would land
        if let Some(x) = self.drop_line(ui, lay) {
            g.fill(R::new(x - g.px(2.0), lay.header.t, x + g.px(1.0), lay.header.b), th.accent);
        }

        // строки
        let row_h = g.px(ROW_H);
        g.clip(area);
        for i in looks::rows_shown(ui, area, row_h) {
            let (row, y) = (&ui.rows[i], area.t + i as i32 * row_h - ui.scroll as i32);
            if !g.shown(R::new(area.l, y, area.r, y + row_h)) {
                continue;
            }
            if row.header {
                // a section heading: the name over the whole row, no cells
                g.fill(R::new(area.l, y, area.r, y + row_h), th.bg);
                g.text(R::new(xs[0] + g.px(if fluent { 16.0 } else { 12.0 }), y, area.r, y + row_h), row.cells.first().map_or("", String::as_str), Font::Semibold, th.accent);
                if !fluent {
                    g.hline(area.l, area.r, y + row_h - 1, th.border);
                }
                continue;
            }
            let selected = ui.sel.as_deref() == Some(row.key.as_str());
            let hovered = matches!(ui.hit, Hit::Row(j) | Hit::Chevron(j) if j == i);
            let base = if selected { th.sel } else if hovered { th.hover } else { th.bg };
            g.fill(R::new(area.l, y, if fluent { area.r } else { xs[lay.cols.len()].min(area.r) }, y + row_h), base);
            for (i, &ci) in lay.cols.iter().enumerate() {
                let c = &cols[ci];
                let cell = R::new(xs[i], y, xs[i + 1], y + row_h);
                if !g.shown(cell) {
                    continue;
                }
                let mut tc = th.text;
                if let Some(Some((v, scale))) = row.heat.get(ci) {
                    let h = heat(&th, *v, *scale);
                    let back = if selected { h.lerp(th.text, 0.07) } else if hovered { h.lerp(th.text, 0.04) } else { h };
                    g.fill(cell, back);
                    if *v < 0.05 && !fluent {
                        tc = th.dim.readable_on(back, th.text);
                    }
                }
                let text = row.cells.get(ci).map(String::as_str).unwrap_or("");
                let inner = R::new(cell.l + g.px(8.0), cell.t, cell.r - g.px(8.0), cell.b);
                if ci == 0 {
                    let text_x = cell.l + name_x(g, page, row);
                    if row.expandable && matches!(page, Page::Processes | Page::Users) {
                        let x = cell.l + row.depth as i32 * g.px(22.0) + g.px(if fluent { 13.0 } else { 8.0 });
                        g.glyph(R::new(x, y, x + g.px(18.0), y + row_h), if row.expanded { '\u{E70D}' } else { '\u{E76C}' }, if fluent { th.text } else { th.dim }, true);
                    }
                    if has_icon(page, row) {
                        let sz = g.px(16.0);
                        let ico = row.icon_path.as_deref().and_then(|p| d.res.get(p)).map_or(0, |r| r.icon);
                        g.icon(if ico != 0 { ico } else { d.res.generic_icon }, text_x - g.px(if fluent { 22.0 } else { 24.0 }), y + (row_h - sz) / 2, sz);
                    }
                    g.text(R::new(text_x, y, inner.r, y + row_h), text, font, th.text);
                } else if page == Page::Processes && ci == cols.len() - 1 && row.sev > 0 {
                    let col = match row.sev {
                        3 => th.bad,
                        2 => th.warn,
                        _ => th.dim,
                    };
                    g.text(inner, text, font, col.readable_on(base, th.text));
                } else if fluent && page == Page::Processes && ci == 1 && row.leaf {
                    // Windows says it with the leaf
                    g.glyph(R::new(cell.r - g.px(26.0), y, cell.r - g.px(8.0), y + row_h), '\u{EC0A}', if th.dark { Rgb(108, 203, 95) } else { Rgb(15, 123, 15) }, false);
                } else if c.align == Align::Right {
                    g.text_right(inner, text, font, tc);
                } else {
                    g.text(inner, text, font, tc);
                }
            }
            for i in 1..lay.cols.len() {
                let hot = [i, i - 1].map(|i| cols[lay.cols[i]].metric.is_some());
                if if fluent { hot != [true; 2] } else { hot != [false; 2] } {
                    g.vline(xs[i], y, y + row_h, th.border);
                }
            }
        }
        g.unclip();

        if ui.rows.is_empty() {
            let ticks = if page == Page::Startup { u32::from(d.startup.is_some()) } else { d.ticks }; // it has a reading of its own
            let msg = empty_table_msg(page, ticks, &ui.search);
            g.text_center(R::new(area.l, area.t + g.px(30.0), area.r, area.t + g.px(70.0)), msg, Font::Ui, th.dim);
        }

        // полоса прокрутки
        draw_vbar(g, lay.vbar, ui.rows.len() as f64 * row_h as f64, ui.scroll, ui.drag.is_some() || ui.hit == Hit::VBar);
    }

    // ---------------- «Что тормозит» ----------------
}

fn empty_table_msg(page: Page, ticks: u32, search: &str) -> &'static str {
    if !search.is_empty() {
        t!("Ничего не найдено", "Nothing found", ja: "見つかりません", pt: "Nada encontrado", zh: "未找到任何内容", es: "No se encontró nada", de: "Nichts gefunden", fr: "Aucun résultat", tr: "Bir şey bulunamadı", tw: "找不到任何項目", ko: "검색 결과가 없습니다", uk: "Нічого не знайдено", ar: "لم يتم العثور على شيء", pl: "Nic nie znaleziono")
    } else if ticks == 0 && matches!(page, Page::Processes | Page::Users | Page::Details | Page::Services | Page::Startup) {
        t!("Загрузка…", "Loading…", ja: "読み込み中…", pt: "Carregando…", zh: "加载中…", cs: "Načítání…", es: "Cargando…", de: "Wird geladen…", fr: "Chargement…", tr: "Yükleniyor…", tw: "載入中…", ko: "불러오는 중…", uk: "Завантаження…", ar: "جارٍ التحميل…", pl: "Ładowanie…")
    } else {
        t!("Нет данных", "No data", ar: "لا توجد بيانات", ja: "データなし", pt: "Sem dados", zh: "无数据", es: "Sin datos", de: "Keine Daten", fr: "Aucune donnée", tr: "Veri yok", tw: "無資料", uk: "Немає даних", pl: "Brak danych")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_table_msg_shows_loading_only_before_first_tick_on_live_pages() {
        for page in [Page::Processes, Page::Users, Page::Details, Page::Services, Page::Startup] {
            assert_eq!(empty_table_msg(page, 0, ""), "Загрузка…");
            assert_eq!(empty_table_msg(page, 1, ""), "Нет данных");
            assert_eq!(empty_table_msg(page, 0, "abc"), "Ничего не найдено");
            assert_eq!(empty_table_msg(page, 1, "abc"), "Ничего не найдено");
        }
        for page in [Page::History, Page::Rules, Page::Boost] {
            assert_eq!(empty_table_msg(page, 0, ""), "Нет данных");
            assert_eq!(empty_table_msg(page, 1, ""), "Нет данных");
            assert_eq!(empty_table_msg(page, 0, "abc"), "Ничего не найдено");
        }
    }

    #[test]
    fn initial_frame_before_first_tick_builds_every_page_safely() {
        let d = Data::new(crate::store::Settings::default());
        assert_eq!(d.ticks, 0);
        let expanded = std::collections::HashSet::new();
        for page in [Page::Processes, Page::Users, Page::Details, Page::Services] {
            let ctx = BuildCtx { page, search: "", expanded: &expanded, sort: default_sort(page) };
            assert!(build_rows(&d, &ctx).is_empty(), "{page:?}");
        }
        let boost = BuildCtx { page: Page::Boost, search: "", expanded: &expanded, sort: default_sort(Page::Boost) };
        assert!(!build_rows(&d, &boost).is_empty());
        for page in [Page::Startup, Page::History, Page::Rules] {
            let ctx = BuildCtx { page, search: "", expanded: &expanded, sort: default_sort(page) };
            let _ = build_rows(&d, &ctx);
        }
        let items = crate::draw::perf_items(&d);
        assert!(items.len() >= 2);
        assert!(!d.hints().is_empty());
    }
}
