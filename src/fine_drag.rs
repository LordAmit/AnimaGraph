//! Holding Shift while dragging a slider moves it ten times slower, for
//! fine tuning. Done once for every slider: while Shift is held during such
//! a drag, the pointer's moves are passed on at a tenth of their length.
//! Drags on the photo are left alone (Shift has other uses there).

use eframe::egui::{Event, PointerButton, Pos2, RawInput};

/// How much of the pointer's move counts while Shift is held.
pub const SLOW: f32 = 0.1;

#[derive(Default)]
pub struct FineDrag {
    /// The primary button is down.
    down: bool,
    /// Where the pointer really is, and where it is passed on as being.
    real: Option<Pos2>,
    shown: Option<Pos2>,
    /// Shift is held (from egui's modifier events).
    shift: bool,
}

impl FineDrag {
    /// Change this frame's pointer moves. `slows` tells whether the drag in
    /// progress may be slowed (a slider or another control, not the photo).
    pub fn filter(&mut self, raw: &mut RawInput, slows: bool) {
        for e in &mut raw.events {
            match e {
                Event::ModifiersChanged(m) => self.shift = m.shift,
                Event::PointerMoved(p) => {
                    let real = *p;
                    let slow = slows && self.shift;
                    let shown = match (self.down, self.real, self.shown) {
                        (true, Some(r), Some(s)) => s + (real - r) * if slow { SLOW } else { 1.0 },
                        _ => real,
                    };
                    self.real = Some(real);
                    self.shown = Some(shown);
                    *p = shown;
                }
                Event::PointerButton { pos, button: PointerButton::Primary, pressed, .. } => {
                    if *pressed {
                        self.real = Some(*pos);
                        self.shown = Some(*pos);
                    } else if let (true, Some(s)) = (self.down, self.shown) {
                        // Let go where the slowed pointer is.
                        *pos = s;
                    }
                    self.down = *pressed;
                }
                Event::PointerGone => *self = FineDrag { shift: self.shift, ..FineDrag::default() },
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{self, Modifiers, Slider, pos2, vec2};

    /// Drag a 0..100 slider from its middle 40 points to the right, with or
    /// without Shift, and return where it ends.
    fn drag(shift: bool) -> f32 {
        let ctx = egui::Context::default();
        let mut fine = FineDrag::default();
        let mut v = 50.0f32;
        let mut rect = egui::Rect::NOTHING;
        let mods = if shift { Modifiers::SHIFT } else { Modifiers::NONE };
        let mut run = |events: Vec<Event>, v: &mut f32, rect: &mut egui::Rect| {
            let mut raw = RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(600.0, 200.0))),
                events: [vec![Event::ModifiersChanged(mods)], events].concat(),
                ..Default::default()
            };
            fine.filter(&mut raw, true);
            let mut out = ctx.run_ui(raw, |ui| {
                ui.spacing_mut().slider_width = 200.0;
                *rect = ui.add(Slider::new(v, 0.0..=100.0)).rect;
            });
            out.textures_delta.clear();
        };
        run(vec![], &mut v, &mut rect);
        // The handle at 50 sits in the middle of the 200-point rail.
        let start = pos2(rect.left() + 100.0, rect.center().y);
        let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: mods };
        run(vec![Event::PointerMoved(start)], &mut v, &mut rect);
        run(vec![button(start, true)], &mut v, &mut rect);
        for k in 1..=8 {
            run(vec![Event::PointerMoved(start + vec2(5.0 * k as f32, 0.0))], &mut v, &mut rect);
        }
        run(vec![button(start + vec2(40.0, 0.0), false)], &mut v, &mut rect);
        v
    }

    #[test]
    fn shift_moves_a_slider_a_tenth_as_far() {
        let plain = drag(false) - 50.0;
        let fine = drag(true) - 50.0;
        assert!(plain > 10.0, "{plain}");
        assert!(fine > 0.0 && (fine - plain * SLOW).abs() < plain * 0.05 + 0.5, "{plain} {fine}");
    }

    #[test]
    fn without_a_slowed_drag_the_pointer_is_left_alone() {
        let mut fine = FineDrag::default();
        let mut raw = RawInput::default();
        raw.events = vec![
            Event::ModifiersChanged(Modifiers::SHIFT),
            Event::PointerButton { pos: pos2(10.0, 10.0), button: PointerButton::Primary, pressed: true, modifiers: Modifiers::SHIFT },
            Event::PointerMoved(pos2(60.0, 10.0)),
        ];
        fine.filter(&mut raw, false);
        assert_eq!(raw.events[2], Event::PointerMoved(pos2(60.0, 10.0)));
        // After letting go of a slowed drag, the pointer is back where it really is.
        let mut raw = RawInput::default();
        raw.events = vec![
            Event::PointerMoved(pos2(110.0, 10.0)),
            Event::PointerButton { pos: pos2(110.0, 10.0), button: PointerButton::Primary, pressed: false, modifiers: Modifiers::SHIFT },
            Event::PointerMoved(pos2(120.0, 10.0)),
        ];
        fine.filter(&mut raw, true);
        assert_eq!(raw.events[0], Event::PointerMoved(pos2(65.0, 10.0)));
        assert_eq!(raw.events[2], Event::PointerMoved(pos2(120.0, 10.0)));
    }
}
