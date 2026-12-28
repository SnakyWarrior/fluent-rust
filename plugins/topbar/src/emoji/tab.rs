//! The pages of the panel.
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Tab { Emoji, Symbols, Kaomoji }

impl Tab {
    pub(super) fn pool(self) -> &'static [Entry] { match self { Tab::Emoji => EMOJIS, Tab::Symbols => SYMBOLS, Tab::Kaomoji => KAOMOJI } }
    /// How many stand in a row.
    pub(super) fn cols(self) -> usize { if self == Tab::Kaomoji { 3 } else { COLS } }
}

pub(super) fn labels_tw(tab: Tab) -> &'static [(&'static str, &'static str, &'static str)] {
    match tab { Tab::Emoji => EMOJIS_TW, Tab::Symbols => SYMBOLS_TW, Tab::Kaomoji => &[] }
}
