//! Snapping something dragged on the picture to the centre lines, with a
//! guide line shown while it sits on one.

use eframe::egui::{Color32, Painter, Pos2, Rect, Stroke, pos2};

/// How close (in screen points) a centre line pulls.
pub const REACH: f32 = 8.0;

/// Centre lines the dragged thing is on: the x of an upright line and the y
/// of a level one, on screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Guides {
    pub x: Option<f32>,
    pub y: Option<f32>,
}

/// `p` pulled onto the nearest centre line of `areas` within `REACH`, each
/// direction on its own.
pub fn snap(p: Pos2, areas: &[Rect]) -> (Pos2, Guides) {
    let near = |v: f32, centres: &mut dyn Iterator<Item = f32>| {
        centres.filter(|c| (v - c).abs() <= REACH).min_by(|a, b| (v - a).abs().total_cmp(&(v - b).abs()))
    };
    let x = near(p.x, &mut areas.iter().map(|r| r.center().x));
    let y = near(p.y, &mut areas.iter().map(|r| r.center().y));
    (pos2(x.unwrap_or(p.x), y.unwrap_or(p.y)), Guides { x, y })
}

/// The guide lines across `area`.
pub fn draw(painter: &Painter, area: Rect, g: Guides) {
    let dark = Stroke::new(3.0, Color32::from_black_alpha(90));
    let line = Stroke::new(1.5, Color32::from_rgb(255, 70, 160));
    for s in [dark, line] {
        if let Some(x) = g.x {
            painter.line_segment([pos2(x, area.top()), pos2(x, area.bottom())], s);
        }
        if let Some(y) = g.y {
            painter.line_segment([pos2(area.left(), y), pos2(area.right(), y)], s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::vec2;

    #[test]
    fn near_the_centre_it_snaps_each_way_on_its_own() {
        let photo = Rect::from_min_size(pos2(100.0, 50.0), vec2(400.0, 300.0)); // centre 300, 200
        let (p, g) = snap(pos2(305.0, 120.0), &[photo]);
        assert_eq!(p, pos2(300.0, 120.0));
        assert_eq!(g, Guides { x: Some(300.0), y: None });
        let (p, g) = snap(pos2(297.0, 206.0), &[photo]);
        assert_eq!((p, g), (pos2(300.0, 200.0), Guides { x: Some(300.0), y: Some(200.0) }));
        // Too far: left alone.
        let (p, g) = snap(pos2(320.0, 230.0), &[photo]);
        assert_eq!((p, g), (pos2(320.0, 230.0), Guides::default()));
    }

    #[test]
    fn with_a_border_the_nearer_centre_wins() {
        // A deep bottom strip puts the card's centre lower than the photo's.
        let photo = Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0));
        let card = Rect::from_min_max(pos2(-20.0, -20.0), pos2(420.0, 330.0));
        let (p, _) = snap(pos2(200.0, 154.0), &[photo, card]);
        assert_eq!(p.y, 155.0);
        let (p, _) = snap(pos2(200.0, 148.0), &[photo, card]);
        assert_eq!(p.y, 150.0);
    }
}
