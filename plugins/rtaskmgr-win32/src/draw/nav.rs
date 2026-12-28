//! Around the page: the title of the window with the search in it, the pages on the left, the name of the page with its buttons.
use crate::{app::*, data::*, model::*, ui::*};
use winrust_common::{kit::frame, style::{self, winui}};
use windows_sys::Win32::{Foundation::RECT, UI::WindowsAndMessaging::HTCLOSE};
use super::{CAPTION_H, NAV_W};

fn rect(r: R) -> RECT { RECT { left: r.l, top: r.t, right: r.r, bottom: r.b } }

/// Windows 11's sign of a page; the other styles have those of `NAV`.
fn sign(page: Page, was: char) -> char {
    match page {
        _ if !fluent() => was,
        Page::Processes => '\u{ECAA}',
        Page::Performance => '\u{E9D9}',
        Page::Users => '\u{E716}',
        Page::Details => '\u{E8FD}',
        Page::Services => '\u{EA86}',
        _ => was,
    }
}

impl App {
    // ---------------- the title (Windows 11 styles) ----------------
    pub fn draw_title(&self, g: &G, ui: &Ui, lay: &Lay) {
        let (th, top) = (g.th, lay.band.t);
        let all = R::new(0, 0, lay.client.r, top);
        if top == 0 || !g.shown(all) {
            return;
        }
        g.fill(all, th.nav);
        let mid = |l: f64, r: f64, high: f64| R::new(g.px(l), g.px(25.0 - high / 2.0), g.px(r), g.px(25.0 + high / 2.0));
        g.icon(self.tray_icon.handle as isize, g.px(18.0), g.px(17.0), g.px(16.0));
        g.text(mid(56.0, 300.0, 20.0), t!("Диспетчер задач", "Task Manager", ar: "إدارة المهام", ja: "タスク マネージャー", pt: "Gerenciador de Tarefas", zh: "任务管理器", es: "Administrador de tareas", de: "Task-Manager", fr: "Gestionnaire des tâches", tr: "Görev Yöneticisi", tw: "工作管理員", uk: "Диспетчер завдань", pl: "Menedżer zadań"), Font::Small, th.text);
        if ui.page_has_search() {
            self.draw_search(g, ui, lay.search);
        }
        let zoomed = self.win.handle.hwnd().is_some_and(|h| unsafe { winapi::um::winuser::IsZoomed(h) != 0 });
        let (hot, held) = frame::state();
        for (h, r) in frame::buttons(all.r, g.s as f32, CAPTION_H) {
            let (r, red) = (R::new(r.left, r.top, r.right, r.bottom), h == HTCLOSE && hot == h);
            if hot == h {
                g.fill(r, if red { Rgb(196, 43, 28) } else if held == h { th.nav.lerp(th.text, 0.04) } else { th.nav.lerp(th.text, 0.08) });
            }
            g.text_center(r, frame::sign(h, zoomed), Font::Caption, if red { Rgb(255, 255, 255) } else { th.text });
        }
    }

    /// WinUI's search box. Its field is a window of its own only while it is typed in; else what it says is drawn here.
    fn draw_search(&self, g: &G, ui: &Ui, r: R) {
        let th = g.th;
        let typing = self.search_focused();
        let white = Rgb(255, 255, 255);
        let over = ui.hit == Hit::Search;
        let fill = if typing { th.field } else { th.nav.lerp(white, match (th.dark, over) { (true, false) => 0.055, (true, true) => 0.08, (false, false) => 0.7, _ => 0.5 }) };
        g.round(r, g.px(4.0), Some(fill), Some(fill.lerp(th.text, 0.05)));
        if typing {
            style::keep_solid(g.dc as _, rect(r), g.px(8.0));
            g.with_clip(R::new(r.l, r.b - g.px(2.0), r.r, r.b), || g.round(r, g.px(4.0), Some(th.accent), None));
        }
        g.glyph(R::new(r.l + g.px(10.0), r.t, r.l + g.px(30.0), r.b), '\u{E721}', th.text.lerp(th.nav, 0.2), true);
        if !typing {
            let (text, ink) = if ui.search.is_empty() { (lay_cue(ui), th.dim) } else { (ui.search.as_str(), th.text) };
            g.text(R::new(r.l + g.px(SEARCH_TEXT), r.t, r.r - g.px(12.0), r.b), text, Font::Ui, ink);
        }
    }

    // ---------------- боковая панель ----------------
    pub fn draw_nav(&self, g: &G, ui: &Ui, lay: &Lay) {
        let th = g.th;
        if !g.shown(lay.nav) {
            return;
        }
        let fluent = fluent();
        g.fill(lay.nav, th.nav);
        let mark = |on: bool, hov: bool| if hov && winui::held(true) && fluent { Some(th.sel.lerp(th.nav, 0.4)) } else if on { Some(th.sel) } else { hov.then_some(th.hover) };
        if let Some(c) = mark(false, ui.hit == Hit::NavToggle) {
            g.round(if fluent { lay.nav_toggle } else { lay.nav_toggle.inset(g.px(2.0)) }, g.px(4.0), Some(c), None);
        }
        g.glyph(lay.nav_toggle, '\u{E700}', th.text, false);
        for (i, r) in lay.nav_items.iter().enumerate() {
            let (page, icon, label) = NAV[i];
            let sel = page == ui.page;
            if let Some(c) = mark(sel, ui.hit == Hit::Nav(i)) {
                g.round(if fluent { *r } else { r.inset(g.px(3.0)) }, g.px(5.0), Some(c), None);
            }
            let ir = R::new(0, r.t, g.px(NAV_W), r.b);
            g.glyph(ir, sign(page, icon), if sel && !fluent { th.accent } else { th.text }, false);
            if ui.nav_open {
                g.text(R::new(g.px(NAV_W), r.t, r.r - g.px(8.0), r.b), label, Font::Ui, th.text);
            }
        }
        if let Some((i, r)) = lay.nav_items.iter().enumerate().find(|(i, _)| NAV[*i].0 == ui.page) {
            thread_local! { static MARK: std::cell::RefCell<winrust_common::drip::Drip> = const { std::cell::RefCell::new(winrust_common::drip::Drip::new()) }; }
            let long = g.px(16.0) as f32;
            let (a, b, moves) = MARK.with_borrow_mut(|m| m.at(i as isize, (r.t + r.h() / 2) as f32 - long / 2.0, long));
            let x = r.l + if fluent { 0 } else { g.px(3.0) };
            g.round(R::new(x, a.round() as i32, x + g.px(3.0), b.round() as i32), g.px(2.0), Some(th.accent), None);
            if moves && let Some(h) = self.win.handle.hwnd() { unsafe { winrust_common::frames::next(h as _, REPAINT_TIMER) }; }
        }
    }

    /// The page is a sheet on the Mica, round at the one corner that is not the window's.
    pub fn draw_corner(&self, g: &G, lay: &Lay) {
        let d = g.px(8.0);
        let at = R::new(lay.band.l, lay.band.t, lay.band.l + d, lay.band.t + d);
        if !fluent() || !g.shown(at) {
            return;
        }
        g.fill(at, g.th.nav);
        g.with_clip(at, || unsafe { winui::round(g.dc as _, rect(R::new(at.l, at.t, at.l + 4 * d, at.t + 4 * d)), g.th.bg.c(), 2 * d) });
    }

    // ---------------- шапка страницы ----------------
    pub fn draw_band(&self, g: &G, ui: &Ui, d: &Data, lay: &Lay) {
        let (th, fluent) = (g.th, fluent());
        if !g.shown(lay.band) {
            return;
        }
        g.fill(lay.band, th.bg);
        g.text(lay.title, page_title(ui.page), Font::Title, th.text);
        if ui.page_has_search() && !fluent {
            g.round(lay.search, g.px(5.0), Some(th.panel), Some(th.border));
            g.hline(lay.search.l + g.px(5.0), lay.search.r - g.px(5.0), lay.search.b - 1, th.accent.lerp(th.panel, 0.4));
            g.glyph(R::new(lay.search.r - g.px(32.0), lay.search.t, lay.search.r - g.px(4.0), lay.search.b), '\u{E721}', th.dim, true);
        }
        for (i, (r, btn, label, glyph)) in lay.buttons.iter().enumerate() {
            let enabled = self.btn_enabled(ui, d, *btn);
            let hov = enabled && ui.hit == Hit::Button(*btn);
            let back = if !hov { th.bg } else if winui::held(true) { th.hover.lerp(th.bg, 0.4) } else { th.hover };
            if hov {
                g.round(*r, g.px(5.0), Some(back), None);
            }
            let c = if enabled { th.text } else { th.dim.lerp(th.bg, 0.35) };
            let full = r.w() > g.px(ICON_BTN_W);
            if fluent {
                let at = if full { R::new(r.l + g.px(10.0), r.t, r.l + g.px(26.0), r.b) } else { *r };
                self.button_sign(g, at, *btn, *glyph, c, back);
                if full {
                    g.text(R::new(r.l + g.px(34.0), r.t, r.r, r.b), label, Font::Small, c);
                }
                // what starts something new stands apart from what is done to the chosen row
                if *btn == Btn::RunTask && let Some(next) = lay.buttons.get(i + 1) {
                    g.vline((r.r + next.0.l) / 2, r.t + g.px(4.0), r.b - g.px(4.0), th.border);
                }
                continue;
            }
            g.glyph(R::new(r.l + g.px(8.0), r.t, r.l + g.px(30.0), r.b), *glyph, if enabled && *btn == Btn::Efficiency { Rgb(48, 209, 88) } else { c }, true);
            if full {
                g.text(R::new(r.l + g.px(32.0), r.t, r.r - g.px(8.0), r.b), label, Font::Ui, c);
            }
        }
        g.hline(lay.band.l, lay.band.r, lay.band.b - 1, if fluent { th.bg.lerp(th.text, 0.03) } else { th.border });
    }

    fn button_sign(&self, g: &G, at: R, btn: Btn, was: char, c: Rgb, back: Rgb) {
        let one = match btn {
            Btn::RunTask => '\u{ECAA}',
            Btn::EndTask => '\u{E733}',
            Btn::Efficiency => '\u{EC0A}',
            _ => was,
        };
        g.glyph(at, one, c, false);
        if btn == Btn::RunTask {
            // the plus on a disc in the corner of the tiles
            let (x, y) = (at.l + g.px(12.0), (at.t + at.b) / 2 + g.px(4.0));
            let disc = |d: i32, ink| g.round(R::new(x - d, y - d, x + d, y + d), d, Some(ink), None);
            disc(g.px(6.0), back);
            disc(g.px(5.0), c);
            let (arm, thick) = (g.px(2.0), g.px(1.0).max(1));
            g.fill(R::new(x - arm, y, x + arm + thick, y + thick), back);
            g.fill(R::new(x, y - arm, x + thick, y + arm + thick), back);
        }
    }
}

fn lay_cue(ui: &Ui) -> &'static str { ui.lay.as_ref().map_or("", |l| l.search_cue) }
