//! The side handles of the picked text box: dragging one sets the width of
//! the box, and the words move onto as many lines as it takes to fit. The
//! top corner on the other side stays where it is.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

use crate::note_canvas::Screen;
use crate::text_box::{TextBox, turn};

/// How far the outline with the handles sits outside the box, in screen points.
pub const MARGIN: f32 = 5.0;

/// How near the pointer has to be to a handle, in screen points.
const GRIP: f32 = 9.0;

/// A side handle being dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resize {
    /// -1 for the left handle, 1 for the right one.
    side: f32,
    /// The top corner of the box on the other side, on screen.
    anchor: Pos2,
}

fn offset(r: Rect, v: [f32; 2], angle: f32) -> Pos2 {
    let t = turn(v, angle);
    r.center() + Vec2::new(t[0], t[1])
}

/// The two handles of a box at `r` (level) turned `angle`: its side and where it is.
fn handles(r: Rect, angle: f32) -> [(f32, Pos2); 2] {
    let out = r.expand(MARGIN);
    [-1.0, 1.0].map(|side| (side, offset(out, [side * out.width() / 2.0, 0.0], angle)))
}

/// The side whose handle is under `p`.
pub fn side_at(r: Rect, angle: f32, p: Pos2) -> Option<f32> {
    handles(r, angle).into_iter().find(|(_, at)| at.distance(p) < GRIP).map(|(side, _)| side)
}

/// Start dragging the handle on `side` of the box at `r`.
pub fn start(r: Rect, angle: f32, side: f32) -> Resize {
    Resize { side, anchor: offset(r, [-side * r.width() / 2.0, -r.height() / 2.0], angle) }
}

/// The handle follows the pointer at `p`: the box gets the width that
/// reaches it, and stays on the picture.
pub fn drag(resize: Resize, t: &mut TextBox, p: Pos2, s: &Screen) {
    let Resize { side, anchor } = resize;
    // The finished picture's longest side on screen: the scale of the text.
    let long = s.overlay.width().max(s.overlay.height()).max(1.0);
    let along = turn([p.x - anchor.x, p.y - anchor.y], -t.angle)[0] * side - MARGIN;
    t.width = width_for(t, along / long);
    let Some([_, _, w, h]) = t.rect(s.overlay.width(), s.overlay.height(), [0.0, 0.0]) else { return };
    let v = turn([side * w / 2.0, h / 2.0], t.angle);
    let centre = anchor + Vec2::new(v[0], v[1]);
    let half = crate::keep_inside::reach(Vec2::new(w, h), t.angle);
    t.at = (s.to_norm)(crate::keep_inside::middle(centre, half, s.bounds));
}

/// The room for the text in a box `box_width` wide (fractions of the
/// picture's longest side): the box less its padding, and never less than
/// one letter height.
fn width_for(t: &TextBox, box_width: f32) -> f32 {
    (box_width - 2.0 * t.pad_fraction()).max(t.size)
}

/// The two handles on the outline of the picked box.
pub fn draw(painter: &egui::Painter, r: Rect, angle: f32) {
    for (_, at) in handles(r, angle) {
        painter.circle_filled(at, 5.0, Color32::WHITE);
        painter.circle_stroke(at, 5.0, Stroke::new(1.5, crate::theme::ACCENT));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_handles_sit_on_the_sides_and_turn_with_the_box() {
        let r = Rect::from_center_size(Pos2::new(100.0, 100.0), Vec2::new(80.0, 20.0));
        assert_eq!(side_at(r, 0.0, Pos2::new(145.0, 100.0)), Some(1.0));
        assert_eq!(side_at(r, 0.0, Pos2::new(55.0, 101.0)), Some(-1.0));
        assert_eq!(side_at(r, 0.0, Pos2::new(100.0, 100.0)), None);
        // A quarter turn clockwise: the right handle is below the middle.
        assert_eq!(side_at(r, 90.0, Pos2::new(100.0, 145.0)), Some(1.0));
        assert_eq!(side_at(r, 90.0, Pos2::new(145.0, 100.0)), None);
    }

    #[test]
    fn the_other_top_corner_is_the_one_that_stays() {
        let r = Rect::from_center_size(Pos2::new(100.0, 100.0), Vec2::new(80.0, 20.0));
        assert_eq!(start(r, 0.0, 1.0).anchor, Pos2::new(60.0, 90.0));
        assert_eq!(start(r, 0.0, -1.0).anchor, Pos2::new(140.0, 90.0));
    }

    #[test]
    fn the_width_leaves_out_the_padding_and_has_a_least_size() {
        let t = TextBox { size: 0.05, ..TextBox::default() };
        assert!((width_for(&t, 0.4) - 0.4).abs() < 1e-6);
        let framed = TextBox { background: true, padding: 1.0, ..t.clone() };
        assert!((width_for(&framed, 0.4) - 0.3).abs() < 1e-6);
        // Dragged past the other side: one letter height is left.
        assert!((width_for(&t, -0.2) - 0.05).abs() < 1e-6);
    }
}
