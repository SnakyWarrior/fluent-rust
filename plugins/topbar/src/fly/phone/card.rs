//! The card Phone Link writes for Windows' own Start (an Adaptive Card with its pictures inside), read into what the panel shows.
//! It is a file of this user's own on this PC; nothing is asked of the phone or of the network.
use serde_json::Value;

/// A picture as rows of ARGB pixels, and the size it is shown at (logical px). `sign`: small enough to be one, and how light its
/// greys are.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Pic { pub(super) px: Vec<u32>, pub(super) size: (i32, i32), pub(super) w: i32, pub(super) h: i32, pub(super) sign: Option<u8> }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// The phone itself.
    Phone,
    /// Words of the card: its title, or the heading of a list.
    Title, Heading,
    /// A small sign of the phone's state.
    Sign,
    /// A line that opens something.
    Row,
    /// The buttons below everything.
    Foot,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Item {
    pub(super) kind: Kind,
    pub(super) pics: Vec<Pic>,
    pub(super) words: Vec<String>,
    pub(super) url: String,
    /// The newest message of the app a line is for.
    pub(super) newest: String,
    pub(super) scrolls: bool,
}

/// The items of the card `text`; `decode` makes a picture of a file's bytes. Empty: it is none.
pub(super) fn read(text: &str, decode: &dyn Fn(&[u8]) -> Option<(Vec<u32>, i32, i32)>) -> Vec<Item> {
    let Ok(v) = serde_json::from_str::<Value>(text.trim_start_matches('\u{FEFF}')) else { return vec![] };
    let mut out = vec![];
    walk(&v["body"], false, decode, &mut out);
    for a in v["companionActions"].as_array().into_iter().flatten().filter(|a| allowed(str(a, "url"))) {
        out.push(Item { kind: Kind::Foot, pics: vec![], words: vec![str(a, "glyph").into(), str(a, "title").into()], url: str(a, "url").into(), newest: String::new(), scrolls: false });
    }
    out
}

fn str<'a>(v: &'a Value, key: &str) -> &'a str { v[key].as_str().unwrap_or_default() }

/// Phone Link's own pages, and Windows' page for what stands beside Start.
pub(super) fn allowed(url: &str) -> bool { winrust_common::phone::ours(url) || url.starts_with("ms-settings:personalization-start") }

fn walk(v: &Value, scrolls: bool, decode: &dyn Fn(&[u8]) -> Option<(Vec<u32>, i32, i32)>, out: &mut Vec<Item>) {
    if let Some(all) = v.as_array() {
        for v in all { walk(v, scrolls, decode, out); }
        return;
    }
    let scrolls = scrolls || str(v, "customStyle") == "scroll";
    let url = str(&v["selectAction"], "url");
    let item = |kind, pics, words, url: &str, newest| Item { kind, pics, words, url: url.into(), newest, scrolls };
    if allowed(url) || str(v, "type") == "ImageSet" {
        let (mut pics, mut words) = (vec![], vec![]);
        inside(v, decode, &mut pics, &mut words);
        let kind = if !words.is_empty() { Kind::Row } else if pics.len() > 1 || pics.iter().any(|p| p.size.1 > 24) { Kind::Phone } else { Kind::Sign };
        if !pics.is_empty() || !words.is_empty() {
            let (mut none, mut said) = (vec![], vec![]);
            inside(&v["preview"]["body"], &|_| None, &mut none, &mut said);
            said.truncate(2);
            out.push(item(kind, pics, words, url, said.join(": ")));
        }
        return;
    }
    match str(v, "type") {
        "TextBlock" if !str(v, "text").is_empty() => {
            let kind = if str(v, "horizontalAlignment").eq_ignore_ascii_case("center") { Kind::Title } else { Kind::Heading };
            out.push(item(kind, vec![], vec![str(v, "text").into()], "", String::new()));
        }
        "ActionSet" => for a in v["actions"].as_array().into_iter().flatten().filter(|a| allowed(str(a, "url"))) {
            out.push(item(Kind::Row, vec![], vec![str(a, "title").into()], str(a, "url"), String::new()));
        },
        "Image" => if let Some(p) = pic(v, decode) { out.push(item(Kind::Phone, vec![p], vec![], "", String::new())); },
        _ => for key in ["columns", "items"] { if v[key].is_array() { walk(&v[key], scrolls, decode, out); } },
    }
}

/// The pictures and words anywhere in `v`, without its preview.
fn inside(v: &Value, decode: &dyn Fn(&[u8]) -> Option<(Vec<u32>, i32, i32)>, pics: &mut Vec<Pic>, words: &mut Vec<String>) {
    if let Some(all) = v.as_array() {
        for v in all { inside(v, decode, pics, words); }
        return;
    }
    match str(v, "type") {
        "TextBlock" if !str(v, "text").is_empty() => words.push(str(v, "text").into()),
        "Image" => pics.extend(pic(v, decode)),
        _ => for key in ["columns", "items", "images"] { if v[key].is_array() { inside(&v[key], decode, pics, words); } },
    }
}

fn pic(v: &Value, decode: &dyn Fn(&[u8]) -> Option<(Vec<u32>, i32, i32)>) -> Option<Pic> {
    let data = str(v, "url").split_once(";base64,").filter(|(head, _)| head.starts_with("data:image/"))?.1;
    let (mut px, w, h) = decode(&base64(data)?)?;
    let side = |key: &str| str(v, key).trim_end_matches("px").parse::<i32>().ok().filter(|n| (1..=256).contains(n));
    let wide = side("width").unwrap_or(w.min(64));
    let size = (wide, side("height").unwrap_or(wide * h / w.max(1)));
    if let Some(r) = side("cornerRadius") { round(&mut px, w, h, r as f32 * w as f32 / wide as f32); }
    let greys = px.iter().filter(|p| *p >> 24 > 40 && grey(**p)).fold((0u32, 0), |m, p| (m.0 + (p & 0xFF), m.1 + 1));
    let sign = (size.1 <= 24).then(|| greys.0.checked_div(greys.1).unwrap_or(0) as u8);
    Some(Pic { px, size, w, h, sign })
}

/// A pixel without a colour of its own.
pub(super) fn grey(p: u32) -> bool { let [b, g, r, _] = p.to_le_bytes(); b.max(g).max(r) - b.min(g).min(r) < 24 }

/// Rounds the corners of a picture, `r` their radius in its pixels.
pub(super) fn round(px: &mut [u32], w: i32, h: i32, r: f32) {
    let off = |v: i32, n: i32| { let v = v as f32 + 0.5; (r - v).max(v - (n as f32 - r)).max(0.0) };
    for (i, p) in px.iter_mut().enumerate() {
        let out = off(i as i32 % w, w).hypot(off(i as i32 / w, h)) - r;
        let part = (0.5 - out).clamp(0.0, 1.0);
        if part < 1.0 { *p = *p & 0x00FF_FFFF | (((*p >> 24) as f32 * part) as u32) << 24; }
    }
}

fn base64(s: &str) -> Option<Vec<u8>> {
    let (mut out, mut acc, mut bits) = (Vec::with_capacity(s.len() * 3 / 4), 0u32, 0);
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace()) {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, b'=' => break, _ => return None };
        acc = acc << 6 | v as u32;
        bits += 6;
        if bits >= 8 { bits -= 8; out.push((acc >> bits) as u8); }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARD: &str = r#"{"type":"AdaptiveCard","body":[
        {"type":"ColumnSet","columns":[{"type":"Column","items":[{"type":"ImageSet","images":[
            {"type":"Image","url":"data:image/png;base64,QUJD","width":"36px","height":"60px"},{"type":"Image","url":"data:image/png;base64,QUJD","width":"36px","height":"64px"}]}],
            "selectAction":{"type":"Action.OpenUrl","url":"ms-phone:remoting?x=1"}}]},
        {"type":"TextBlock","text":"My phone","horizontalAlignment":"Center"},
        {"type":"ColumnSet","columns":[{"type":"Column","items":[{"type":"Image","url":"data:image/png;base64,QUJD","width":"16px"}],"selectAction":{"url":"ms-phone:?battery"}}]},
        {"type":"Container","customStyle":"scroll","items":[
            {"type":"ColumnSet","columns":[{"type":"Column","items":[{"type":"TextBlock","text":"Messages"}]}],"selectAction":{"url":"ms-phone:messages"}},
            {"type":"TextBlock","text":"Recent"},
            {"type":"ColumnSet","columns":[{"type":"Column","items":[{"type":"TextBlock","text":"Chat"},{"type":"TextBlock","text":"2 new"}]}],"selectAction":{"url":"ms-phone:remoting"},
             "preview":{"body":[{"type":"TextBlock","text":"Ann"},{"type":"TextBlock","text":"hello"},{"type":"TextBlock","text":"2h ago"}]}},
            {"type":"ColumnSet","columns":[{"type":"Column","items":[{"type":"TextBlock","text":"Elsewhere"}]}],"selectAction":{"url":"https://example.com"}}]}],
        "companionActions":[{"title":"Open","url":"ms-phone:?a","glyph":"x"},{"title":"No","url":"file:///c:/x.exe"}]}"#;

    fn dots(_: &[u8]) -> Option<(Vec<u32>, i32, i32)> { Some((vec![0xFFFF_FFFF; 4], 2, 2)) }

    #[test]
    fn the_card_of_phone_link_becomes_a_list() {
        let v = read(CARD, &dots);
        use Kind::*;
        // what leads anywhere else is only words
        assert_eq!(v.iter().map(|i| i.kind).collect::<Vec<_>>(), [Phone, Title, Sign, Row, Heading, Row, Heading, Foot]);
        assert_eq!((v[0].pics.len(), v[0].pics[1].size, v[0].url.as_str()), (2, (36, 64), "ms-phone:remoting?x=1"));
        assert_eq!((v[2].pics[0].size, v[2].pics[0].sign, v[2].scrolls), ((16, 16), Some(255), false));
        assert_eq!((v[5].words.join("|"), v[5].newest.as_str(), v[5].scrolls), ("Chat|2 new".into(), "Ann: hello", true));
        assert_eq!((v[6].url.as_str(), v[7].words[1].as_str()), ("", "Open"));
        assert!(read("{", &dots).is_empty() && read("{}", &dots).is_empty() && read("[1]", &dots).is_empty());
    }

    #[test]
    fn base64_and_corners() {
        assert_eq!(base64("QUJDRA=="), Some(b"ABCD".to_vec()));
        assert_eq!(base64("QU?D"), None);
        let mut px = vec![0xFF12_3456u32; 64];
        round(&mut px, 8, 8, 4.0);
        assert!(px[0] >> 24 == 0 && px[4] >> 24 > 0xF0 && px[36] == 0xFF12_3456);
    }
}
