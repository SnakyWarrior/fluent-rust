//! What is in the settings window from top to bottom, and how it is drawn: the cards and controls every small window of ours has.
use super::Win;
use crate::bar::Area;
use crate::options::{self, Opt};
use crate::settings::Settings;
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*};
use winrust_common::{kit::{self, caption, line, strip::Type}, style::{mix, pal, winui}};

// logical pixels
pub const WIDE: i32 = 520;
const PAD: i32 = 16;
const ROW: i32 = 48;
const TALL: i32 = 62; // a row with a line of explanation
const HEAD: i32 = 38; // a title, with the air above it
const NAME: i32 = 48; // from the card's edge to the name, after the sign
const BOX: (i32, i32) = (210, 32); // the control of a choice
const SWITCH: (i32, i32) = (40, 20);
const BUTTONS: i32 = 64;

pub enum What {
    Head(&'static str),
    Card,
    Set(Opt),
    File,
    Restore,
}

/// A part of the window, and its place there (logical).
pub struct Item {
    pub what: What,
    pub at: Area,
}

/// Everything from the top to the bottom, and how high that is.
pub fn layout(set: &Settings) -> (Vec<Item>, i32) {
    let (mut items, mut y) = (vec![], caption::HIGH + 8);
    let area = |y, h| Area { x: PAD, y, w: WIDE - 2 * PAD, h };
    for (title, opts) in options::all(set) {
        if !title.is_empty() {
            items.push(Item { what: What::Head(title), at: area(y, HEAD) });
            y += HEAD;
        }
        let card = items.len();
        items.push(Item { what: What::Card, at: area(y, 0) });
        for o in opts {
            let h = if note(&o).is_empty() { ROW } else { TALL };
            items.push(Item { what: What::Set(o), at: area(y, h) });
            y += h;
        }
        items[card].at.h = y - items[card].at.y;
    }
    let half = (WIDE - 2 * PAD - 8) / 2;
    let b = Area { x: PAD, y: y + 16, w: half, h: 32 };
    items.push(Item { what: What::File, at: b });
    items.push(Item { what: What::Restore, at: Area { x: PAD + half + 8, ..b } });
    (items, y + BUTTONS)
}

/// What is said under a setting's name.
fn note(o: &Opt) -> &'static str {
    if o.key == "show" {
        t!("Исполнитель и название песни отправляются на lrclib.net", "Artist and title of each song go to lrclib.net", ja: "曲のアーティストと曲名は lrclib.net に送信されます", pt: "O artista e o título de cada música vão para lrclib.net", zh: "每首歌的歌手和歌名会发送到 lrclib.net", cs: "Interpret a název každé skladby se posílají na lrclib.net", es: "El artista y el título de cada canción se envían a lrclib.net", de: "Interpret und Titel jedes Lieds gehen an lrclib.net", fr: "L’artiste et le titre de chaque chanson sont envoyés à lrclib.net", tr: "Her şarkının sanatçısı ve adı lrclib.net’e gönderilir", tw: "每首歌的歌手和歌名會傳送到 lrclib.net", ko: "각 노래의 아티스트와 제목이 lrclib.net으로 전송됩니다", uk: "Виконавець і назва кожної пісні надсилаються на lrclib.net", pl: "Wykonawca i tytuł każdego utworu są wysyłane do lrclib.net")
    } else {
        ""
    }
}

impl Item {
    pub fn is_control(&self) -> bool {
        !matches!(self.what, What::Head(_) | What::Card)
    }

    /// The part of it that is drawn as a control.
    pub fn control(&self) -> Area {
        let (w, h) = match &self.what {
            What::Set(o) if o.picks.is_empty() => SWITCH,
            What::Set(_) => BOX,
            _ => return self.at,
        };
        Area { x: self.at.x + self.at.w - w - 16, y: self.at.y + (self.at.h - h) / 2, w, h }
    }
}

fn rect(a: Area) -> RECT { RECT { left: a.x, top: a.y, right: a.x + a.w, bottom: a.y + a.h } }

impl Win {
    pub fn draw(&self, dc: HDC, all: RECT, t: &Type) {
        let (p, (bg, card)) = (pal(), kit::grounds());
        let (d, faint) = (|v: i32| self.px(v), mix(card, p.text, 0.6));
        kit::fill(dc, all, bg);
        caption::paint(self.hwnd, dc, all.right, unsafe { super::icon() }, &t.text);
        for (i, item) in self.items.iter().enumerate() {
            let (all, a) = (rect(self.area(item.at)), rect(self.area(item.control())));
            let (over, held) = (self.hot == Some(i), self.hot == Some(i) && self.down == Some(i));
            let face = winui::Button { accent: false, over: over as u8 as f32, held, off: false };
            match &item.what {
                What::Head(name) => line(dc, t.text.strong, name, RECT { top: all.top + d(8), ..all }, p.text, DT_LEFT | DT_NOPREFIX),
                What::Card => kit::card(dc, all, t.s),
                What::Set(o) => {
                    // a line over every row but the first of its card
                    if !matches!(self.items[i - 1].what, What::Card) { kit::fill(dc, RECT { left: all.left + 1, right: all.right - 1, bottom: all.top + 1, ..all }, kit::divider()); }
                    line(dc, t.sign, options::sign(o.key), RECT { left: all.left + d(16), right: all.left + d(32), ..all }, p.text, DT_CENTER);
                    let name = RECT { left: all.left + d(NAME), right: a.left - d(12), ..all };
                    let says = note(o);
                    if says.is_empty() {
                        line(dc, t.text.body, o.name, name, p.text, DT_LEFT | DT_NOPREFIX);
                    } else {
                        line(dc, t.text.body, o.name, RECT { top: all.top + d(10), bottom: all.top + d(32), ..name }, p.text, DT_LEFT | DT_NOPREFIX);
                        line(dc, t.text.small, says, RECT { top: all.top + d(32), bottom: all.top + d(50), ..name }, faint, DT_LEFT | DT_NOPREFIX);
                    }
                    if o.picks.is_empty() {
                        unsafe { winui::switch(dc, a, t.s, (card, p.text, p.accent), o.on as u8 as f32, over) };
                    } else {
                        let ink = unsafe { winui::button(dc, a, d(8), (card, p.text, p.accent), face) };
                        let now = o.picks.iter().find(|p| p.on).map_or("", |p| &p.name);
                        line(dc, t.text.body, now, RECT { left: a.left + d(12), right: a.right - d(36), ..a }, ink, DT_LEFT | DT_NOPREFIX);
                        line(dc, t.caption, "\u{E70D}", RECT { left: a.right - d(32), ..a }, faint, DT_CENTER);
                    }
                }
                What::File | What::Restore => {
                    let ink = unsafe { winui::button(dc, a, d(8), (bg, p.text, p.accent), face) };
                    let name = if matches!(item.what, What::File) {
                        t!("Открыть файл", "Open the file", ja: "ファイルを開く", pt: "Abrir o arquivo", zh: "打开文件", cs: "Otevřít soubor", es: "Abrir el archivo", de: "Datei öffnen", fr: "Ouvrir le fichier", tr: "Dosyayı aç", tw: "開啟檔案", ko: "파일 열기", uk: "Відкрити файл", pl: "Otwórz plik")
                    } else {
                        t!("Сбросить", "Restore defaults", ja: "既定に戻す", pt: "Restaurar padrões", zh: "恢复默认", cs: "Obnovit výchozí", es: "Restablecer valores", de: "Standard wiederherstellen", fr: "Rétablir par défaut", tr: "Varsayılana dön", tw: "還原預設值", ko: "기본값 복원", uk: "Скинути", pl: "Przywróć domyślne")
                    };
                    line(dc, t.text.body, name, a, ink, DT_CENTER | DT_NOPREFIX);
                }
            }
            if self.focus == Some(i) {
                // a ring around the control: its line on the four sides
                let (o, w) = (d(3), d(2).max(1));
                let r = RECT { left: a.left - o, top: a.top - o, right: a.right + o, bottom: a.bottom + o };
                for side in [RECT { bottom: r.top + w, ..r }, RECT { top: r.bottom - w, ..r }, RECT { right: r.left + w, ..r }, RECT { left: r.right - w, ..r }] { kit::fill(dc, side, p.text); }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::tests::FIRST;

    #[test]
    fn the_parts_follow_each_other_and_fit_in() {
        let (items, high) = layout(&FIRST);
        let mut y = 0;
        for i in items[..items.len() - 2].iter().filter(|i| !matches!(i.what, What::Card)) {
            assert!(i.at.y >= y && i.at.h > 0);
            y = i.at.y + i.at.h;
        }
        let [file, restore] = &items[items.len() - 2..] else { panic!() };
        assert!(file.at.y >= y && file.at.x + file.at.w < restore.at.x && restore.at.x + restore.at.w == WIDE - PAD && restore.at.y + restore.at.h < high);
        assert_eq!(items.iter().filter(|i| matches!(i.what, What::Set(_))).count(), 11); // every setting of the file
        for i in items.iter().filter(|i| i.is_control()) {
            let (c, a) = (i.control(), i.at);
            assert!(c.x >= a.x && c.y >= a.y && c.x + c.w <= a.x + a.w && c.y + c.h <= a.y + a.h);
        }
    }

    #[test]
    fn every_setting_has_a_sign_and_lies_in_its_card() {
        let (items, _) = layout(&FIRST);
        let mut card = 0..0;
        for i in &items {
            match &i.what {
                What::Card => card = i.at.y..i.at.y + i.at.h,
                What::Set(o) => assert!(!options::sign(o.key).is_empty() && card.start <= i.at.y && i.at.y + i.at.h <= card.end, "{}", o.key),
                _ => {}
            }
        }
    }
}
