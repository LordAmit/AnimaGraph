//! Preferred fonts: the fonts marked with a star in the font list. They
//! are remembered between sessions and listed first.

use std::collections::BTreeSet;

use eframe::egui::{self, Rect, Sense, Vec2};

use crate::fonts::FontEntry;
use crate::icons::Icon;
use crate::theme;

/// The name the built-in font is remembered under (the others are
/// remembered by their file).
const BUILTIN: &str = "(built-in)";

/// What a font is remembered under.
pub fn key(font: &FontEntry) -> String {
    match &font.path {
        Some(p) => p.to_string_lossy().to_string(),
        None => BUILTIN.to_string(),
    }
}

pub fn is_preferred(preferred: &BTreeSet<String>, font: &FontEntry) -> bool {
    preferred.contains(&key(font))
}

/// Mark the font as preferred, or take the mark away.
pub fn toggle(preferred: &mut BTreeSet<String>, font: &FontEntry) {
    let k = key(font);
    if !preferred.remove(&k) {
        preferred.insert(k);
    }
}

/// The preferred fonts among `fonts` in name order, and the others in the
/// order they came in.
pub fn split(fonts: Vec<FontEntry>, preferred: &BTreeSet<String>) -> (Vec<FontEntry>, Vec<FontEntry>) {
    let (mut first, rest): (Vec<_>, Vec<_>) = fonts.into_iter().partition(|f| is_preferred(preferred, f));
    first.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    (first, rest)
}

/// Font files can have commas in their names, so the saved list is split
/// with "|".
pub fn parse(text: &str) -> BTreeSet<String> {
    text.split('|').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()
}

pub fn to_text(preferred: &BTreeSet<String>) -> String {
    preferred.iter().cloned().collect::<Vec<_>>().join("|")
}

/// The star on a font's row. True when it was clicked.
pub fn star(ui: &mut egui::Ui, rect: Rect, id: egui::Id, on: bool) -> bool {
    let resp = ui.interact(rect, id, Sense::click());
    let (icon, color) = match (on, resp.hovered()) {
        (true, _) => (Icon::StarFilled, theme::ARROW),
        (false, true) => (Icon::Star, theme::TEXT),
        (false, false) => (Icon::Star, theme::TEXT_DIM),
    };
    icon.image(15.0, color).paint_at(ui, Rect::from_center_size(rect.center(), Vec2::splat(15.0)));
    resp.on_hover_text(if on {
        "Preferred font. Click to take it out of the preferred fonts."
    } else {
        "Mark as preferred: it is listed at the top from now on."
    })
    .clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts::FontSource;

    fn font(name: &str) -> FontEntry {
        FontEntry { name: name.into(), source: FontSource::Installed, path: Some(format!("/fonts/{name}.ttf").into()) }
    }

    #[test]
    fn a_second_toggle_takes_the_mark_away() {
        let mut set = BTreeSet::new();
        let f = font("Marker");
        toggle(&mut set, &f);
        assert!(is_preferred(&set, &f));
        toggle(&mut set, &f);
        assert!(!is_preferred(&set, &f));
    }

    #[test]
    fn preferred_fonts_come_first_in_name_order() {
        let mut set = BTreeSet::new();
        toggle(&mut set, &font("Zebra"));
        toggle(&mut set, &font("beta"));
        let all = vec![font("Alpha"), font("beta"), font("Gamma"), font("Zebra")];
        let (first, rest) = split(all, &set);
        assert_eq!(first.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["beta", "Zebra"]);
        assert_eq!(rest.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Alpha", "Gamma"]);
    }

    #[test]
    fn the_built_in_font_can_be_preferred() {
        let mut set = BTreeSet::new();
        toggle(&mut set, &FontEntry::builtin());
        assert!(is_preferred(&set, &FontEntry::builtin()));
        assert!(!is_preferred(&set, &font("Marker")));
    }

    #[test]
    fn names_with_commas_survive_saving() {
        let mut set = BTreeSet::new();
        toggle(&mut set, &font("Shantell-VariableFont_BNCE,INFM,wght"));
        toggle(&mut set, &FontEntry::builtin());
        assert_eq!(parse(&to_text(&set)), set);
    }
}
