//! Which part of a menu's sign is painted in the accent, as Explorer's own menus do: the hub of a gear, the shield, an arrow.
use super::Tint;

/// Boxes in the sign's own 16 x 16 square; none: the sign has one colour.
pub(super) fn of(glyph: &str) -> Tint {
    match glyph {
        "\u{E713}" | "\u{E80A}" => &[[5, 5, 11, 11]],
        "\u{E71B}" => &[[4, 7, 12, 9]],
        "\u{E72C}" => &[[10, 0, 16, 6]],
        "\u{E72E}" => &[[6, 9, 10, 13]],
        "\u{E737}" | "\u{E78B}" => &[[1, 1, 15, 5]],
        "\u{E73A}" => &[[3, 4, 13, 11]],
        "\u{E740}" => &[[8, 0, 16, 8]],
        "\u{E756}" => &[[3, 7, 13, 13]],
        "\u{E762}" => &[[0, 0, 5, 16]],
        "\u{E787}" => &[[3, 6, 13, 13]],
        "\u{E790}" => &[[7, 3, 14, 13]],
        "\u{E7AC}" | "\u{E8F4}" => &[[7, 7, 17, 17]],
        "\u{E7B3}" | "\u{E890}" => &[[5, 6, 12, 13]],
        "\u{E7C3}" | "\u{E8A5}" => &[[8, 0, 15, 7]],
        "\u{E7EF}" => &[[8, 6, 17, 17]],
        "\u{E7F4}" => &[[2, 13, 14, 17]],
        "\u{E81C}" => &[[7, 3, 12, 10]],
        "\u{E838}" => &[[1, 5, 16, 16]],
        "\u{E896}" => &[[3, 0, 13, 14]],
        "\u{E8A7}" => &[[7, 1, 15, 10]],
        "\u{E8A9}" => &[[8, 0, 16, 8], [0, 8, 8, 16]],
        "\u{E8AB}" => &[[0, 8, 16, 17]],
        "\u{E8B3}" => &[[2, 2, 14, 14]],
        INVERT_SIGN => &[[8, 0, 17, 8], [0, 8, 8, 17]],
        "\u{E8B7}" => &[[0, 0, 7, 4]],
        "\u{E8D2}" => &[[6, 3, 17, 17]],
        "\u{E8E5}" => &[[0, 7, 9, 17]],
        "\u{E8E6}" => &[[9, 8, 17, 17]],
        "\u{E8FD}" => &[[0, 2, 3, 13]],
        "\u{E91B}" => &[[8, 4, 12, 7], [2, 8, 13, 13]],
        "\u{E943}" => &[[9, 0, 15, 17]],
        "\u{E946}" => &[[6, 3, 10, 12]],
        "\u{E9D9}" => &[[3, 4, 13, 12]],
        "\u{EDA2}" => &[[11, 6, 14, 10]],
        "\u{E718}" => &[[0, 0, 17, 11], [5, 11, 17, 17]], // all but the needle
        "\u{E77A}" => &BESIDE_SLASH,
        "\u{E8CE}" | "\u{E8CD}" => &[[0, 10, 16, 17]],
        "\u{E7A7}" => &[[1, 0, 7, 6]],
        "\u{E8B5}" => &[[14, 0, 17, 17]],
        "\u{E8EC}" => &[[11, 2, 14, 6]],
        "\u{E80F}" => &[[6, 9, 11, 17]],
        "\u{E771}" => &[[0, 10, 7, 17]],
        _ => &[],
    }
}

/// Four squares with two of them filled: what is selected and what is not change places. The mark behind the glyph asks for the filling.
pub(crate) const INVERT_SIGN: &str = "\u{F0E2}\u{200B}";

/// The squares of a sign that are filled with the accent, in its 16 x 16 square.
pub(super) fn filled(glyph: &str) -> Tint {
    match glyph {
        "\u{E8B3}" => &[[3, 3, 7, 7], [9, 3, 13, 7], [3, 9, 7, 13], [9, 9, 13, 13]],
        INVERT_SIGN => &[[9, 1, 15, 7], [1, 9, 7, 15]],
        _ => &[],
    }
}

/// All but the slash from the upper left to the lower right, and the needle.
const BESIDE_SLASH: [[i32; 4]; 32] = {
    let mut v = [[0; 4]; 32];
    let mut y = 0;
    while y < 16 {
        v[y as usize] = [if y > 10 { 5 } else { 0 }, y, if y == 0 { 0 } else { y - 1 }, y + 1];
        v[y as usize + 16] = [y + 2, y, 17, y + 1];
        y += 1;
    }
    v
};

#[cfg(test)]
#[test]
fn the_gear_of_options_has_an_accent_hub() {
    assert_eq!(super::tint_of("\u{E713}"), [[5, 5, 11, 11]]);
    assert!(super::tint_of("\u{E712}").is_empty());
}
