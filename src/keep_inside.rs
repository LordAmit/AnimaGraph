//! Keeping what is dragged (text, arrows) on the picture instead of the
//! empty canvas around it.

use eframe::egui::{Pos2, Rect, Vec2, vec2};

/// How far a box of `size`, turned `angle` degrees, reaches from its middle.
pub fn reach(size: Vec2, angle: f32) -> Vec2 {
    let (s, c) = angle.to_radians().sin_cos();
    let (s, c) = (s.abs(), c.abs());
    vec2(size.x * c + size.y * s, size.x * s + size.y * c) / 2.0
}

/// The middle `c` of something reaching `half` around it, moved as little as
/// needed to have all of it on `area`. Larger than `area`: centred.
pub fn middle(c: Pos2, half: Vec2, area: Rect) -> Pos2 {
    let half = half.min(area.size() / 2.0);
    c.clamp(area.min + half, (area.max - half).max(area.min + half))
}

/// How much of the move `d` keeps `thing` on `area`.
pub fn shift(d: Vec2, thing: Rect, area: Rect) -> Vec2 {
    middle(thing.center() + d, thing.size() / 2.0, area) - thing.center()
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    const AREA: Rect = Rect { min: pos2(100.0, 50.0), max: pos2(500.0, 350.0) };

    #[test]
    fn a_dragged_box_stops_with_all_of_it_on_the_picture() {
        let half = reach(vec2(80.0, 20.0), 0.0);
        assert_eq!(middle(pos2(300.0, 200.0), half, AREA), pos2(300.0, 200.0));
        assert_eq!(middle(pos2(0.0, 900.0), half, AREA), pos2(140.0, 340.0));
        // Turned a quarter, it is tall instead of wide.
        let half = reach(vec2(80.0, 20.0), 90.0);
        let p = middle(pos2(0.0, 900.0), half, AREA);
        assert!((p.x - 110.0).abs() < 1e-3 && (p.y - 310.0).abs() < 1e-3, "{p:?}");
        // Wider than the picture: in the middle of it.
        assert_eq!(middle(pos2(0.0, 200.0), vec2(900.0, 10.0), AREA), pos2(300.0, 200.0));
    }

    #[test]
    fn a_move_is_cut_at_the_edge_and_brings_back_what_is_outside() {
        let arrow = Rect::from_min_max(pos2(120.0, 60.0), pos2(220.0, 160.0));
        assert_eq!(shift(vec2(10.0, 20.0), arrow, AREA), vec2(10.0, 20.0));
        assert_eq!(shift(vec2(-50.0, 20.0), arrow, AREA), vec2(-20.0, 20.0));
        let lost = arrow.translate(vec2(-300.0, 0.0));
        assert_eq!(lost.translate(shift(Vec2::ZERO, lost, AREA)).min.x, 100.0);
    }
}
