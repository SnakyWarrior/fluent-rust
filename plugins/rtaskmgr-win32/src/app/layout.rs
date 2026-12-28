use super::*;

/// Asks for the paint that found the state in use.
pub const REPAINT_TIMER: usize = 78;
pub const TOAST_TIMER: usize = 79;

/// A button of the header without its label: only the icon, the label is its tooltip.
pub const ICON_BTN_W: f64 = 36.0;

/// The header's buttons lose their labels from the left until together they fit in `room`, so that they never reach the search.
fn fit_buttons(widths: &mut [i32], icon: i32, room: i32) {
    for i in 0..widths.len() {
        if widths.iter().sum::<i32>() <= room {
            return;
        }
        widths[i] = widths[i].min(icon);
    }
}

/// Where the text of the title's search starts.
pub const SEARCH_TEXT: f64 = 47.0;

/// Windows 11's search in the title, over the middle of what the buttons of the window leave.
fn title_search(g: &G, w: i32) -> R {
    let from = g.px(56.0 + 24.0) + g.text_w(t!("Диспетчер задач", "Task Manager", ar: "إدارة المهام", ja: "タスク マネージャー", pt: "Gerenciador de Tarefas", zh: "任务管理器", es: "Administrador de tareas", de: "Task-Manager", fr: "Gestionnaire des tâches", tr: "Görev Yöneticisi", tw: "工作管理員", uk: "Диспетчер завдань", pl: "Menedżer zadań"), Font::Small);
    let to = winrust_common::kit::frame::room(w, g.s as f32);
    let wide = g.px(600.0).min(to - from).max(0);
    let l = ((w - g.px(30.0) - wide) / 2).min(to - wide).max(from);
    R::new(l, g.px(9.0), l + wide, g.px(41.0))
}

/// The button that opens the names, and the pages under it, 40 px apart; the settings lie at the bottom.
fn fluent_nav(top: i32, nav_w: i32, h: i32, px: &impl Fn(f64) -> i32) -> (R, Vec<R>) {
    let item = |y: i32| R::new(px(4.0), y, nav_w - px(4.0), y + px(36.0));
    let mut next = top + px(45.0);
    let items = NAV.iter().map(|n| {
        if n.0 == Page::Settings {
            return item((h - px(41.0)).max(top));
        }
        let r = item(next);
        next += px(40.0);
        r
    });
    let items = items.collect();
    (R::new(px(4.0), top + px(5.0), px(44.0), top + px(41.0)), items)
}

/// What the sign and the edges of a card on "What's slow" take from its text.
pub const HINT_PAD: f64 = 64.0;

impl App {
    pub fn search_focused(&self) -> bool {
        unsafe { self.search.handle.hwnd().is_some_and(|h| GetFocus() == h) }
    }

    // ================= раскладка =================
    pub fn compute_layout(&self, g: &G, ui: &Ui, d: &Data, w: i32, h: i32) -> Lay {
        let s = g.s;
        let px = |v: f64| (v * s).round() as i32;
        let fluent = fluent();
        let top = if fluent { px(TITLE_H) } else { 0 };
        let nav_w = px(if !ui.nav_open { NAV_W } else if fluent { NAV_W_FLUENT } else { NAV_W_OPEN });
        let nav = R::new(0, 0, nav_w, h);
        let (nav_toggle, nav_items) = if fluent {
            fluent_nav(top, nav_w, h, &px)
        } else {
            (R::new(0, px(6.0), px(NAV_W), px(6.0 + 44.0)), (0..NAV.len()).map(|i| R::new(0, px(56.0 + i as f64 * 44.0), nav_w, px(56.0 + i as f64 * 44.0 + 44.0))).collect())
        };
        let band = R::new(nav_w, top, w, top + px(if fluent { BAND_H_FLUENT } else { BAND_H }));
        let title = R::new(band.l + px(if fluent { 16.0 } else { 20.0 }), top, band.l + px(320.0), band.b);
        // кнопки справа налево
        let mut buttons = vec![];
        let mut right = band.r - px(if fluent { 6.0 } else { 12.0 });
        // like Windows' own: with Explorer selected on "Processes" the button restarts it instead of taking the desktop away
        let restart = ui.page == Page::Processes && ui.sel.as_ref().and_then(|k| ui.rows.iter().find(|r| &r.key == k)).is_some_and(crate::restart::offered);
        let mut all = page_buttons(ui.page);
        if let Some(b) = all.iter_mut().find(|b| restart && b.0 == Btn::EndTask) {
            *b = (Btn::Restart, crate::restart::label(), '\u{E72C}');
        }
        let mut widths: Vec<i32> = all.iter().map(|b| if b.1.is_empty() { px(ICON_BTN_W) } else if fluent { g.text_w(b.1, Font::Small) + px(44.0) } else { g.text_w(b.1, Font::Ui) + px(48.0) }).collect();
        let search_l = title.l + (g.text_w(page_title(ui.page), Font::Title) + px(20.0)).max(px(190.0));
        let cue_w = g.text_w(search_placeholder(), Font::Ui);
        let need_search = search_min_w(cue_w, s);
        if fluent {
            let room = right - search_l - px(8.0) * all.len() as i32;
            fit_buttons(&mut widths, px(ICON_BTN_W), room);
        } else if ui.page_has_search() {
            let room = right - search_l - need_search - px(12.0) - px(4.0) * all.len() as i32;
            fit_buttons(&mut widths, px(ICON_BTN_W), room);
        }
        for ((btn, label, glyph), bw) in all.into_iter().zip(widths).rev() {
            if fluent && btn == Btn::RunTask && !buttons.is_empty() {
                right -= px(3.0); // the line after it
            }
            let y = top + px(if fluent { 9.0 } else { 10.0 });
            let r = R::new(right - bw, y, right, y + px(32.0));
            buttons.push((r, btn, label, glyph));
            right -= bw + px(if fluent { 5.0 } else { 4.0 });
        }
        buttons.reverse();
        let btn_left = buttons.first().map_or(band.r, |b| b.0.l);
        let sw = px(SEARCH_MAX_LOGICAL).max(need_search).min((btn_left - px(12.0) - search_l).max(px(SEARCH_MIN_LOGICAL)));
        let sx = ((band.l + btn_left) / 2 - sw / 2 + px(60.0)).min(btn_left - px(12.0) - sw).max(search_l);
        let search = if fluent { title_search(g, w) } else { R::new(sx, px(10.0), sx + sw, px(10.0 + 32.0)) };
        let sw = search.w();
        let search_cue = search_cue_for_width(sw, cue_w, s, lang!());
        let body = R::new(nav_w, band.b, w, h);
        let mut lay = Lay {
            client: R::new(0, 0, w, h),
            nav,
            nav_toggle,
            nav_items,
            band,
            title,
            search,
            search_cue,
            buttons,
            body,
            header: R::new(0, 0, 0, 0),
            rows_area: R::new(0, 0, 0, 0),
            cols: vec![],
            col_x: vec![],
            vbar: R::new(0, 0, 0, 0),
            perf_list: R::new(0, 0, 0, 0),
            perf_items: vec![],
            perf_main: R::new(0, 0, 0, 0),
            perf_content_h: 0.0,
            perf_last_bottom: 0,
            setting_cards: vec![],
            run_panel: R::new(0, 0, 0, 0),
            run_label: R::new(0, 0, 0, 0),
            run_input: R::new(0, 0, 0, 0),
            run_ok: R::new(0, 0, 0, 0),
            run_cancel: R::new(0, 0, 0, 0),
            run_browse: R::new(0, 0, 0, 0),
        };
        if ui.has_table() {
            let cols = columns(ui.page);
            let hh = px(if ui.page != Page::Processes { 36.0 } else if fluent { 52.0 } else { 56.0 });
            lay.header = R::new(body.l, body.t, body.r, body.t + hh);
            lay.rows_area = R::new(body.l, body.t + hh, body.r, body.b);
            lay.cols = order::shown(&order::whole(d.cfg.cols.get(&(ui.page as usize)), cols.len()));
            let fixed: f64 = lay.cols.iter().map(|&i| col_width(&d.cfg, ui.page, i, cols[i].w)).sum();
            let rest = (body.w() as f64 - fixed * s).max(px(140.0) as f64);
            let mut x = body.l;
            lay.col_x.push(x);
            for &i in &lay.cols {
                let w = col_width(&d.cfg, ui.page, i, cols[i].w);
                x += if cols[i].w == 0.0 { rest as i32 } else { px(w) };
                lay.col_x.push(x);
            }
            lay.vbar = lay.rows_area;
        }
        match ui.page {
            Page::Performance => {
                // «Сводка графиков»: список ресурсов убран, график занимает всю страницу
                if d.cfg.summary {
                    lay.perf_list = R::new(body.l, body.t, body.l, body.b);
                    lay.perf_main = R::new(body.l + px(16.0), body.t + px(8.0), body.r - px(16.0), body.b - px(8.0));
                } else {
                    let list_w = px(268.0).min((body.w() / 3).max(px(200.0)));
                    lay.perf_list = R::new(body.l, body.t, body.l + list_w, body.b);
                    let n = perf_kinds(d).len().max(1) as i32;
                    let item_h = px(76.0).min((body.h() - px(16.0)) / n); // при множестве устройств пункты сжимаются
                    lay.perf_items = (0..n).map(|i| R::new(lay.perf_list.l + px(6.0), body.t + px(8.0) + i * item_h, lay.perf_list.r - px(6.0), body.t + px(8.0) + (i + 1) * item_h)).collect();
                    lay.perf_main = R::new(lay.perf_list.r + px(24.0), body.t + px(16.0), body.r - px(24.0), body.b - px(12.0));
                    lay.vbar = R::new(lay.perf_list.r + px(1.0), lay.perf_main.t, body.r, lay.perf_main.b);
                    let pl = perf_layout(lay.perf_main, s, perf_metrics(d, ui.perf_sel));
                    lay.perf_content_h = pl.content_h as f64;
                    lay.perf_last_bottom = pl.last_bottom;
                }
            }
            Page::Settings => {
                let ids = [SettingId::Theme, SettingId::Tray, SettingId::Autostart, SettingId::Etw, SettingId::GpuTemp, SettingId::AskEnd];
                let cw = (body.w() - px(48.0)).min(px(900.0));
                lay.setting_cards = ids.iter().enumerate().map(|(i, id)| (R::new(body.l + px(24.0), body.t + px(16.0) + i as i32 * px(76.0), body.l + px(24.0) + cw, body.t + px(16.0) + i as i32 * px(76.0) + px(66.0)), *id)).collect();
            }
            _ => {}
        }
        // окно «Запустить новую задачу» — по центру рабочей области
        if ui.run {
            let w = px(560.0).min(body.w() - px(40.0));
            let h = px(196.0);
            let x = body.l + (body.w() - w) / 2;
            let y = body.t + ((body.h() - h) / 2 - px(56.0)).max(px(16.0));
            lay.run_panel = R::new(x, y, x + w, y + h);
            lay.run_label = R::new(x + px(24.0), y + px(56.0), x + px(24.0) + px(58.0), y + px(56.0) + px(30.0));
            lay.run_input = R::new(x + px(24.0) + px(66.0), y + px(56.0), x + w - px(24.0), y + px(56.0) + px(30.0));
            // кнопки справа налево: «Обзор…», «Отмена», «ОК» (как в «Выполнить»)
            let bw = px(96.0);
            let (bt, bb) = (y + h - px(26.0) - px(30.0), y + h - px(26.0));
            lay.run_browse = R::new(x + w - px(24.0) - bw, bt, x + w - px(24.0), bb);
            lay.run_cancel = R::new(lay.run_browse.l - px(12.0) - bw, bt, lay.run_browse.l - px(12.0), bb);
            lay.run_ok = R::new(lay.run_cancel.l - px(12.0) - bw, bt, lay.run_cancel.l - px(12.0), bb);
        }
        lay
    }

    pub(super) fn scroll_area_h(&self, ui: &Ui, lay: &Lay) -> f64 {
        match ui.page {
            Page::Performance => lay.perf_main.h() as f64,
            _ if ui.has_table() => lay.rows_area.h() as f64,
            _ => lay.body.h() as f64,
        }
    }

    pub(super) fn content_height(&self, g: &G, ui: &Ui, lay: &Lay, d: &Data) -> f64 {
        match ui.page {
            Page::Performance => lay.perf_content_h,
            Page::Insights => {
                let w = (lay.body.w() - g.px(48.0)).min(g.px(900.0));
                d.hints().iter().map(|h| (g.wrap_h(h, Font::Ui, w - g.px(HINT_PAD)) + g.px(34.0)) as f64).sum::<f64>() + g.px(32.0) as f64
            }
            _ => ui.rows.len() as f64 * g.px(ROW_H) as f64,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fit_buttons;

    #[test]
    fn labels_go_from_the_left_until_the_buttons_fit() {
        let fit = |room| {
            let mut w = [200, 130, 190, 36];
            fit_buttons(&mut w, 36, room);
            w
        };
        assert_eq!(fit(556), [200, 130, 190, 36], "all fit");
        assert_eq!(fit(555), [36, 130, 190, 36]);
        assert_eq!(fit(300), [36, 36, 190, 36]);
        assert_eq!(fit(0), [36; 4], "never narrower than the icons");
    }
}
