//! How slider values are shown and typed: up to two digits after the decimal
//! point (three for angles). Only the text is rounded; a value that is not touched (from a
//! preset, for example) keeps its full precision.

use eframe::egui::{self, Slider};

pub trait SliderDigits: Sized {
    /// Shown as it is stored.
    fn two_digits(self) -> Self {
        self.two_digits_of(1.0)
    }

    /// Shown as it is stored, with up to three digits (angles).
    fn three_digits(self) -> Self;

    /// A fraction shown in percent.
    fn percent(self) -> Self;

    /// Shown as value × `scale`.
    fn two_digits_of(self, scale: f64) -> Self;

    /// A frame number shown and typed in seconds.
    fn frame_seconds(self, fps: f32) -> Self;
}

impl SliderDigits for Slider<'_> {
    fn three_digits(self) -> Self {
        self.custom_formatter(|v, _| digits(v, 3)).custom_parser(|t| number(t).map(|v| (v * 1000.0).round() / 1000.0))
    }

    fn percent(self) -> Self {
        self.two_digits_of(100.0).suffix("%")
    }

    fn two_digits_of(self, scale: f64) -> Self {
        self.custom_formatter(move |v, _| text(v * scale)).custom_parser(move |t| parse(t).map(|v| v / scale))
    }

    fn frame_seconds(self, fps: f32) -> Self {
        let fps = fps as f64;
        self.custom_formatter(move |v, _| format!("{:.2}", v / fps))
            .custom_parser(move |t| number(t).map(|s| (s * fps).round()))
            .suffix("s")
    }
}

/// The slider's bar (not its number box) was double-clicked: put it back
/// to its default, the same as its reset button.
/// (A slider only listens for drags, so the double-click is read from the
/// pointer.)
pub fn double_clicked(ui: &egui::Ui, r: &egui::Response) -> bool {
    if !r.enabled() {
        return false;
    }
    let (double, at) = ui.input(|i| (i.pointer.button_double_clicked(egui::PointerButton::Primary), i.pointer.interact_pos()));
    let bar = egui::Rect::from_min_max(r.rect.min, egui::pos2(r.rect.left() + ui.spacing().slider_width + ui.spacing().interact_size.y / 2.0, r.rect.bottom()));
    double && at.is_some_and(|p| bar.contains(p)) && ui.ctx().layer_id_at(at.unwrap_or_default()) == Some(r.layer_id)
}

/// Make a row's number boxes wide enough for "-99.99", so the label after
/// them stays in place while the number changes.
pub fn steady(ui: &mut egui::Ui) {
    ui.spacing_mut().interact_size.x = 62.0;
}

/// At most two digits after the point, without zeros at the end.
pub fn text(v: f64) -> String {
    digits(v, 2)
}

/// At most `n` digits after the point, without zeros at the end.
pub fn digits(v: f64, n: usize) -> String {
    let t = format!("{v:.n$}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    if t == "-0" { "0".into() } else { t.into() }
}

/// A typed number, rounded to two digits.
fn parse(t: &str) -> Option<f64> {
    number(t).map(|v| (v * 100.0).round() / 100.0)
}

/// A typed number; a unit after it, a decimal comma and a typographic minus
/// are understood.
fn number(t: &str) -> Option<f64> {
    let t: String = t.replace(',', ".").replace('−', "-").split_whitespace().collect();
    t.trim_end_matches(|c: char| !c.is_ascii_digit() && c != '.').parse().ok().filter(|v: &f64| v.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_most_two_digits_are_shown() {
        for (v, t) in [(0.0, "0"), (12.0, "12"), (12.5, "12.5"), (12.346, "12.35"), (-0.001, "0"), (-7.25, "-7.25"), (100.0, "100"), (0.05, "0.05")] {
            assert_eq!(text(v), t);
        }
    }

    #[test]
    fn angles_keep_three_digits() {
        for (v, t) in [(1.2346, "1.235"),(-0.125, "-0.125"), (12.5, "12.5"), (-0.0001, "0")] {
            assert_eq!(digits(v, 3), t);
        }
        let mut v = 0.0f32;
        type_into("1.125", &mut |ui| ui.add(Slider::new(&mut v, -45.0..=45.0).three_digits()).rect);
        assert!((v - 1.125).abs() < 1e-6, "{v}");
    }

    #[test]
    fn typed_numbers_keep_two_digits() {
        for (t, v) in [("12.34", 12.34), ("12.345678", 12.35), ("12,5", 12.5), (" -3.1 % ", -3.1), ("−2", -2.0), ("0.25×", 0.25), ("7°", 7.0), ("1.5 s", 1.5), (".5", 0.5)] {
            assert_eq!(parse(t), Some(v), "{t}");
        }
        for t in ["", "abc", "%", "1.2.3"] {
            assert_eq!(parse(t), None, "{t}");
        }
    }

    #[test]
    fn what_is_shown_can_be_typed_back() {
        for scale in [1.0, 100.0, 200.0] {
            for i in -10000..=10000 {
                let shown = i as f64 / 100.0;
                // The sliders store 32-bit values.
                let stored = (parse(&text(shown)).unwrap() / scale) as f32;
                assert_eq!(text(stored as f64 * scale), text(shown));
            }
        }
    }

    /// One drawn frame of `add` with these events.
    fn frame(ctx: &egui::Context, events: Vec<egui::Event>, add: &mut dyn FnMut(&mut egui::Ui)) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 200.0))),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| add(ui));
        out.textures_delta.clear();
    }

    /// Click the slider's number box, type `typed` and press Enter.
    fn type_into(typed: &str, add: &mut dyn FnMut(&mut egui::Ui) -> egui::Rect) {
        use egui::{Event, Key, Modifiers, PointerButton, vec2};
        let ctx = egui::Context::default();
        let mut rect = egui::Rect::NOTHING;
        let mut draw = |ui: &mut egui::Ui| rect = add(ui);
        frame(&ctx, vec![], &mut draw);
        frame(&ctx, vec![], &mut draw);
        // The number box comes right after the rail.
        let pos = rect.left_center() + vec2(ctx.global_style().spacing.slider_width + 20.0, 0.0);
        let mut draw = |ui: &mut egui::Ui| _ = add(ui);
        let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        frame(&ctx, vec![Event::PointerMoved(pos)], &mut draw);
        frame(&ctx, vec![button(true)], &mut draw);
        frame(&ctx, vec![button(false)], &mut draw);
        frame(&ctx, vec![], &mut draw);
        frame(&ctx, vec![Event::Text(typed.into())], &mut draw);
        let enter = Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        frame(&ctx, vec![enter], &mut draw);
        frame(&ctx, vec![], &mut draw);
    }

    #[test]
    fn typing_into_a_slider_keeps_two_digits() {
        let mut v = 0.0f32;
        type_into("12.34", &mut |ui| ui.add(Slider::new(&mut v, -1.0..=1.0).two_digits_of(100.0)).rect);
        assert!((v - 0.1234).abs() < 1e-6, "{v}");
        let mut v = 0.0f32;
        type_into("6.25", &mut |ui| ui.add(Slider::new(&mut v, 0.0..=0.25).percent()).rect);
        assert!((v - 0.0625).abs() < 1e-6, "{v}");
        // 1.25 seconds at 24 frames a second.
        let mut v = 0usize;
        type_into("1.25", &mut |ui| ui.add(Slider::new(&mut v, 0..=100).frame_seconds(24.0)).rect);
        assert_eq!(v, 30);
    }

    #[test]
    fn drawing_a_slider_leaves_its_value_alone() {
        let mut v = 0.123_456_78f32;
        let ctx = egui::Context::default();
        for _ in 0..3 {
            frame(&ctx, vec![], &mut |ui| drop(ui.add(Slider::new(&mut v, -1.0..=1.0).two_digits_of(100.0))));
        }
        assert_eq!(v, 0.123_456_78);
    }

    /// Double-click a 0..100 slider set to 30, on its bar or on its number
    /// box, resetting it to 0 the way the panels do; returns where it ends.
    fn double_click(on_bar: bool) -> f32 {
        use egui::{Event, Modifiers, PointerButton, vec2};
        let ctx = egui::Context::default();
        let mut v = 30.0f32;
        let mut rect = egui::Rect::NOTHING;
        let mut t = 0.0;
        let mut step = |events: Vec<Event>, v: &mut f32, rect: &mut egui::Rect| {
            t += 0.05;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 200.0))),
                time: Some(t),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                let r = ui.add(Slider::new(v, 0.0..=100.0));
                if double_clicked(ui, &r) {
                    *v = 0.0;
                }
                *rect = r.rect;
            });
            out.textures_delta.clear();
        };
        step(vec![], &mut v, &mut rect);
        step(vec![], &mut v, &mut rect);
        let w = ctx.global_style().spacing.slider_width;
        let pos = rect.left_center() + vec2(if on_bar { w * 0.8 } else { w + 20.0 }, 0.0);
        let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        step(vec![Event::PointerMoved(pos)], &mut v, &mut rect);
        for pressed in [true, false, true, false] {
            step(vec![button(pressed)], &mut v, &mut rect);
        }
        step(vec![], &mut v, &mut rect);
        v
    }

    #[test]
    fn double_clicking_the_bar_puts_the_slider_back() {
        assert_eq!(double_click(true), 0.0);
        // Double-clicking the number box is for typing, not resetting.
        assert_eq!(double_click(false), 30.0);
    }
}
