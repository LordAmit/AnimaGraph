//! The Arrows tool on the canvas: draw arrows, change and move them, and
//! drag the caption or the camera information to any spot.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

use crate::app::StudioApp;
use crate::pointer::Pointer;

/// What a drag on the canvas is doing.
#[derive(Clone, Copy, Debug)]
pub enum Drag {
    /// End 0 (start) or 1 (tip) of an arrow.
    End(usize, usize),
    Bend(usize),
    /// Moving a whole arrow; the last pointer position (photo fractions).
    Move(usize, [f32; 2]),
    /// Moving the caption text or the camera information; the last pointer
    /// position on screen.
    Text(Pos2),
    Info(Pos2),
}

/// How close (screen points) counts as touching.
const REACH: f32 = 10.0;

/// Where things are on screen.
pub struct Screen<'a> {
    /// The whole photo.
    pub photo: Rect,
    /// Where the caption layer is drawn.
    pub overlay: Rect,
    /// The picture part of the caption layer (for the text's own scale).
    pub picture: Rect,
    /// The finished picture, border included: nothing is dragged off it.
    pub bounds: Rect,
    pub to_norm: &'a dyn Fn(Pos2) -> [f32; 2],
    pub to_screen: &'a dyn Fn([f32; 2]) -> Pos2,
}

fn long(r: Rect) -> f32 {
    r.width().max(r.height()).max(1.0)
}

/// The caption's text and camera information boxes on screen.
fn layer_rects(app: &StudioApp, s: &Screen) -> [Option<Rect>; 2] {
    app.caption_rects.map(|r| r.map(|r| to_rect(s, r)))
}

/// A rect given as fractions of the caption layer, on screen.
pub fn to_rect(s: &Screen, [x, y, w, h]: [f32; 4]) -> Rect {
    let o = s.overlay;
    Rect::from_min_size(o.min + Vec2::new(x * o.width(), y * o.height()), Vec2::new(w * o.width(), h * o.height()))
}

pub fn interact(app: &mut StudioApp, response: &egui::Response, s: &Screen, ui: &egui::Ui) {
    let (pw, ph) = (s.photo.width().max(1.0), s.photo.height().max(1.0));
    let hover = response.hover_pos();
    let rects = layer_rects(app, s);

    // What is under the pointer.
    let pick = |app: &StudioApp, p: Pos2| -> Option<Drag> {
        let n = (s.to_norm)(p);
        if let Some(i) = app.note_sel.filter(|i| *i < app.caption.pointers.len()) {
            let a = &app.caption.pointers[i];
            for (k, q) in [a.from, a.to].into_iter().enumerate() {
                if (s.to_screen)(q).distance(p) < REACH {
                    return Some(Drag::End(i, k));
                }
            }
            if (s.to_screen)(a.middle(pw, ph)).distance(p) < REACH {
                return Some(Drag::Bend(i));
            }
        }
        let near = app
            .caption
            .pointers
            .iter()
            .enumerate()
            .map(|(i, a)| (i, a.distance(n, pw, ph)))
            .filter(|(_, d)| *d < REACH)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = near {
            return Some(Drag::Move(i, n));
        }
        if rects[1].is_some_and(|r| r.expand(4.0).contains(p)) && app.caption.info.visible() {
            return Some(Drag::Info(p));
        }
        if rects[0].is_some_and(|r| r.expand(4.0).contains(p)) && app.caption.enabled {
            return Some(Drag::Text(p));
        }
        None
    };

    if let Some(p) = hover {
        let icon = match app.note_drag.or_else(|| pick(app, p)) {
            Some(Drag::Text(_) | Drag::Info(_) | Drag::Move(..)) => egui::CursorIcon::Grab,
            Some(_) => egui::CursorIcon::PointingHand,
            None => egui::CursorIcon::Crosshair,
        };
        ui.ctx().set_cursor_icon(icon);
    }

    let primary = |r: &egui::Response| r.drag_started_by(egui::PointerButton::Primary);
    if primary(response) {
        if let Some(p) = response.interact_pointer_pos() {
            app.note_drag = match pick(app, p) {
                Some(Drag::Move(i, n)) => {
                    app.note_sel = Some(i);
                    Some(Drag::Move(i, n))
                }
                Some(d) => Some(d),
                None => {
                    // A new arrow from here, in the chosen look.
                    let n = (s.to_norm)(s.bounds.clamp(p));
                    app.caption.pointers.push(Pointer { from: n, to: n, ..app.note_style });
                    let i = app.caption.pointers.len() - 1;
                    app.note_sel = Some(i);
                    Some(Drag::End(i, 1))
                }
            };
        }
    }
    if response.dragged_by(egui::PointerButton::Primary) {
        if let (Some(d), Some(p)) = (app.note_drag, response.interact_pointer_pos()) {
            let n = (s.to_norm)(s.bounds.clamp(p));
            match d {
                Drag::End(i, k) => {
                    if let Some(a) = app.caption.pointers.get_mut(i) {
                        if k == 0 { a.from = n } else { a.to = n }
                    }
                }
                Drag::Bend(i) => {
                    if let Some(a) = app.caption.pointers.get_mut(i) {
                        a.bend = a.bend_toward(n, pw, ph);
                    }
                }
                Drag::Move(i, last) => {
                    if let Some(a) = app.caption.pointers.get_mut(i) {
                        // Only as far as all of it stays on the picture; what
                        // was not moved is kept for when the pointer is back.
                        let ends = [a.from, a.to, a.middle(pw, ph)].map(|q| (s.to_screen)(q));
                        let d = crate::keep_inside::shift(p - (s.to_screen)(last), Rect::from_points(&ends), s.bounds);
                        let d = [d.x / pw, d.y / ph];
                        a.from = [a.from[0] + d[0], a.from[1] + d[1]];
                        a.to = [a.to[0] + d[0], a.to[1] + d[1]];
                        app.note_drag = Some(Drag::Move(i, [last[0] + d[0], last[1] + d[1]]));
                    }
                }
                Drag::Text(last) => {
                    // The text's offset is measured on the picture it is drawn on.
                    let base = if app.caption.on_border(&app.border) { long(s.overlay) } else { long(s.picture) };
                    let moved = rects[0].map_or(p - last, |r| crate::keep_inside::shift(p - last, r, s.bounds));
                    let d = moved / base;
                    app.caption.offset[0] += d.x;
                    app.caption.offset[1] += d.y;
                    app.note_drag = Some(Drag::Text(last + moved));
                }
                Drag::Info(last) => {
                    let moved = rects[1].map_or(p - last, |r| crate::keep_inside::shift(p - last, r, s.bounds));
                    let d = moved / long(s.overlay);
                    app.caption.info.offset[0] += d.x;
                    app.caption.info.offset[1] += d.y;
                    app.note_drag = Some(Drag::Info(last + moved));
                }
            }
        }
    }
    if response.drag_stopped() {
        // A click-sized new arrow is dropped.
        if let Some(Drag::End(i, 1)) = app.note_drag {
            if let Some(a) = app.caption.pointers.get(i) {
                let len = ((a.to[0] - a.from[0]) * pw).hypot((a.to[1] - a.from[1]) * ph);
                if len < 12.0 {
                    app.caption.pointers.remove(i);
                    app.note_sel = None;
                }
            }
        }
        app.note_drag = None;
    }
    if response.clicked() {
        let picked = response.interact_pointer_pos().and_then(|p| pick(app, p));
        app.note_sel = match picked {
            Some(Drag::Move(i, _) | Drag::End(i, _) | Drag::Bend(i)) => Some(i),
            _ => None,
        };
    }
}

/// Handles of the selected arrow, and an outline around text that can be moved.
pub fn draw(app: &StudioApp, painter: &egui::Painter, s: &Screen, hover: Option<Pos2>) {
    let (pw, ph) = (s.photo.width().max(1.0), s.photo.height().max(1.0));
    if let Some(a) = app.note_sel.and_then(|i| app.caption.pointers.get(i)) {
        for (q, r) in [(a.from, 5.5), (a.to, 5.5), (a.middle(pw, ph), 4.5)] {
            let c = (s.to_screen)(q);
            painter.circle_filled(c, r + 1.5, Color32::from_black_alpha(150));
            painter.circle_filled(c, r, Color32::WHITE);
            painter.circle_filled(c, r - 2.5, crate::theme::ACCENT);
        }
    }
    let rects = layer_rects(app, s);
    for (r, on) in rects.iter().zip([app.caption.enabled, app.caption.info.visible()]) {
        if let (Some(r), true) = (r, on) {
            let hot = hover.is_some_and(|p| r.expand(4.0).contains(p)) || matches!(app.note_drag, Some(Drag::Text(_) | Drag::Info(_)));
            if hot {
                let r = r.expand(4.0);
                let line = Stroke::new(1.2, Color32::from_white_alpha(200));
                let corners = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
                painter.add(egui::Shape::dashed_line(&corners, line, 5.0, 4.0));
            }
        }
    }
}
