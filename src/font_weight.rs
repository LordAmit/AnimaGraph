//! How heavy the letters of a text are. A font with a weight range of its
//! own (a variable font) is set to the weight asked for; any other font is
//! drawn thicker for weights above regular (it cannot be made thinner).
//! Weights are the usual numbers: 300 light, 400 regular, 700 bold.

use ab_glyph::{FontRef, VariableFont};

use crate::fonts::FontEntry;

/// The weight a font without a range of its own counts as.
const REGULAR: f32 = 400.0;

/// The heaviest weight offered for a font without a range of its own.
const HEAVIEST: f32 = 900.0;

/// How much thicker a font without a range of its own is drawn for each
/// 100 above regular, on every side of a stroke, in letter heights.
const THICKER: f32 = 0.008;

/// The weights a font can be shown at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub min: f32,
    pub max: f32,
    /// The weight of the font as it is.
    pub own: f32,
    /// The font has a weight range of its own.
    pub variable: bool,
}

impl Range {
    /// For a font without a weight range of its own: regular and thicker.
    const DRAWN: Range = Range { min: REGULAR, max: HEAVIEST, own: REGULAR, variable: false };
}

pub fn range_of(font: &FontRef) -> Range {
    match font.variations().into_iter().find(|a| &a.tag == b"wght") {
        Some(a) if a.max_value > a.min_value => {
            Range { min: a.min_value, max: a.max_value, own: a.default_value, variable: true }
        }
        _ => Range::DRAWN,
    }
}

/// The weights of a font from the font list.
pub fn range(entry: &FontEntry) -> Range {
    crate::fonts::font_bytes(entry)
        .and_then(|bytes| FontRef::try_from_slice(&bytes).ok().map(|f| range_of(&f)))
        .unwrap_or(Range::DRAWN)
}

/// Set `font` to `weight` (0 leaves it as it is). Returns how much thicker
/// the letters still have to be drawn, on every side, in letter heights.
pub fn apply(font: &mut FontRef, weight: f32) -> f32 {
    if weight <= 0.0 {
        return 0.0;
    }
    let range = range_of(font);
    let weight = weight.clamp(range.min, range.max);
    if range.variable {
        font.set_variation(b"wght", weight);
        0.0
    } else {
        thicker(weight)
    }
}

fn thicker(weight: f32) -> f32 {
    ((weight - REGULAR) / 100.0).max(0.0) * THICKER
}

/// The usual name of a weight.
pub fn name(weight: f32) -> &'static str {
    match (weight / 100.0).round() as i32 {
        i32::MIN..=1 => "Thin",
        2 => "Extra light",
        3 => "Light",
        4 => "Regular",
        5 => "Medium",
        6 => "Semibold",
        7 => "Bold",
        8 => "Extra bold",
        _ => "Black",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_font_without_a_range_is_drawn_thicker_above_regular_only() {
        let bytes = crate::fonts::font_bytes(&FontEntry::builtin()).unwrap();
        let mut font = FontRef::try_from_slice(&bytes).unwrap();
        assert_eq!(range_of(&font), Range::DRAWN);
        assert_eq!(apply(&mut font, 0.0), 0.0);
        assert_eq!(apply(&mut font, 400.0), 0.0);
        // Lighter than regular is not possible.
        assert_eq!(apply(&mut font, 200.0), 0.0);
        let bold = apply(&mut font, 700.0);
        assert!((bold - 0.024).abs() < 1e-6);
        // Past the heaviest it stays at the heaviest.
        assert_eq!(apply(&mut font, 2000.0), apply(&mut font, 900.0));
        assert_eq!(range(&FontEntry::builtin()), Range::DRAWN);
    }

    #[test]
    fn weights_have_their_usual_names() {
        assert_eq!(name(300.0), "Light");
        assert_eq!(name(400.0), "Regular");
        assert_eq!(name(560.0), "Semibold");
        assert_eq!(name(700.0), "Bold");
        assert_eq!(name(950.0), "Black");
    }
}
