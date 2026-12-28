//! Faces made of letters, the third page of the panel.
use super::Entry;

const fn e(ch: &'static str, name: &'static str, kw: &'static str) -> Entry { Entry { ch, name, kw, cat: 0 } }

pub(super) const KAOMOJI: &[Entry] = &[
    // happy
    e("(^_^)", "happy", "smile joy"), e("(^▽^)", "very happy", "laugh joy"), e("(≧▽≦)", "overjoyed", "laugh happy"),
    e("(・∀・)", "grin", "happy smile"), e("(´▽`)", "content", "happy smile relief"), e("ヽ(・∀・)ノ", "cheering", "happy hooray arms"),
    e("\\(^o^)/", "hooray", "happy cheer arms"), e("(*^ω^*)", "blushing smile", "happy cute"), e("(◕‿◕)", "sweet smile", "happy cute"),
    e("(✿◠‿◠)", "smile with a flower", "happy cute"), e("(⌒‿⌒)", "gentle smile", "happy"), e("(¬‿¬)", "smirk", "sly wink"),
    // love
    e("(♥‿♥)", "in love", "heart eyes"), e("(´ε` )♡", "kiss", "love heart"), e("(づ￣ ³￣)づ", "hug and kiss", "love arms"),
    e("(っ◔◡◔)っ", "hug", "love arms"), e("(♡˙︶˙♡)", "loving", "heart happy"), e("(づ｡◕‿‿◕｡)づ", "big hug", "love arms cute"),
    // greeting and gestures
    e("(^_^)/", "hello", "wave hi greeting"), e("( ´ ▽ ` )ﾉ", "waving", "hello bye hi"), e("(•‿•)ノ", "greeting", "hello wave hi"),
    e("(^_~)", "wink", "sly"), e("(o_o)b", "thumbs up", "good ok"), e("m(_ _)m", "bowing", "sorry thanks please"),
    e("¯\\_(ツ)_/¯", "shrug", "dunno whatever"), e("ʕ•ᴥ•ʔ", "bear", "animal cute"), e("(=^･ω･^=)", "cat", "animal cute"),
    // surprise and thought
    e("(o_O)", "puzzled", "confused what"), e("(⊙_⊙)", "staring", "surprise shock"), e("Σ(°△°)", "startled", "surprise shock"),
    e("(°o°)", "amazed", "surprise wow"), e("(・・?)", "wondering", "confused question"), e("( ͡° ͜ʖ ͡°)", "knowing look", "sly smirk"),
    e("(-_-;)", "awkward", "sweat nervous"), e("(^_^;)", "nervous smile", "sweat awkward"), e("ಠ_ಠ", "disapproval", "stare angry"),
    // sad
    e("(T_T)", "crying", "sad tears"), e("(;_;)", "weeping", "sad tears cry"), e("(ಥ﹏ಥ)", "sobbing", "sad tears cry"),
    e("(╥_╥)", "in tears", "sad cry"), e("(´･_･`)", "worried", "sad"), e("(◞‸◟)", "downcast", "sad"),
    // angry
    e("(>_<)", "frustrated", "angry pain"), e("(｀Д´)", "furious", "angry shout"), e("(╬ಠ益ಠ)", "enraged", "angry"),
    e("(ノಠ益ಠ)ノ", "raging", "angry arms"), e("(╯°□°)╯︵ ┻━┻", "table flip", "angry throw"), e("┬─┬ノ( º _ ºノ)", "table put back", "calm"),
    // tired and at ease
    e("(-_-)", "unimpressed", "tired bored"), e("(-_-)zzz", "sleeping", "tired sleep"), e("(￣o￣)zzZ", "snoring", "tired sleep"),
    e("(⌐■_■)", "cool", "sunglasses"), e("(•_•)", "blank look", "stare"), e("♪(´ε` )", "whistling", "music song"),
];

#[test]
fn every_face_is_there_once_and_has_a_name() {
    let mut seen = std::collections::HashSet::new();
    assert!(KAOMOJI.iter().all(|k| seen.insert(k.ch) && !k.name.is_empty() && k.kw == k.kw.to_ascii_lowercase()));
}
