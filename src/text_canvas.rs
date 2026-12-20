//! The Text tool on the canvas: click the photo to place a text box, click
//! a box to pick it, drag it to move it, drag the round handle above the
//! picked box to turn it, drag a handle on its side to set its width (see
//! text_resize). Its settings are in a floating bar.

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Stroke, Vec2};

use crate::app::StudioApp;
use crate::note_canvas::{Screen, to_rect};
use crate::text_box::{TextBox, turn};

/// How far the turning handle sits above the box, in screen points.
const HANDLE_GAP: f32 = 22.0;

/// Box `i` on screen (level) and its turn in degrees.
fn screen_box(app: &StudioApp, s: &Screen, i: usize) -> Option<(Rect, f32)> {
    let r = app.text_rects.get(i).copied().flatten()?;
    let angle = app.caption.texts.get(i).map_or(0.0, |t| t.angle);
    Some((to_rect(s, r), angle))
}

/// `p` in the level frame of a box turned `angle` around its middle.
fn level(r: Rect, angle: f32, p: Pos2) -> Pos2 {
    let c = r.center();
    let l = turn([p.x - c.x, p.y - c.y], -angle);
    Pos2::new(c.x + l[0], c.y + l[1])
}

/// The corners of a turned box, in order around it.
fn corners(r: Rect, angle: f32) -> [Pos2; 4] {
    let c = r.center();
    [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].map(|q| {
        let t = turn([q.x - c.x, q.y - c.y], angle);
        Pos2::new(c.x + t[0], c.y + t[1])
    })
}

/// Where the turning handle of a box is.
fn handle(r: Rect, angle: f32) -> Pos2 {
    let t = turn([0.0, -(r.height() / 2.0 + HANDLE_GAP)], angle);
    r.center() + Vec2::new(t[0], t[1])
}

/// The turn that puts the handle under the pointer at `p`.
fn angle_toward(r: Rect, p: Pos2) -> f32 {
    let d = p - r.center();
    d.x.atan2(-d.y).to_degrees()
}

/// The text box under `p`, the top one first.
fn under(app: &StudioApp, s: &Screen, p: Pos2) -> Option<usize> {
    (0..app.text_rects.len())
        .rev()
        .find(|&i| screen_box(app, s, i).is_some_and(|(r, a)| r.expand(4.0).contains(level(r, a, p))))
}

/// Whether `p` is on the picked box's turning handle.
fn on_handle(app: &StudioApp, s: &Screen, p: Pos2) -> bool {
    app.text_sel.and_then(|i| screen_box(app, s, i)).is_some_and(|(r, a)| handle(r.expand(5.0), a).distance(p) < 10.0)
}

/// The side handle of the picked box under `p` (-1 left, 1 right), with the
/// box it belongs to.
fn on_side(app: &StudioApp, s: &Screen, p: Pos2) -> Option<(usize, f32)> {
    let i = app.text_sel?;
    let (r, a) = screen_box(app, s, i)?;
    Some((i, crate::text_resize::side_at(r, a, p)?))
}

pub fn interact(app: &mut StudioApp, response: &egui::Response, s: &Screen, ui: &egui::Ui) {
    if let Some(p) = response.hover_pos() {
        let icon = if app.text_resize.is_some() || on_side(app, s, p).is_some() {
            egui::CursorIcon::ResizeHorizontal
        } else if app.text_turn || app.text_drag.is_some() {
            egui::CursorIcon::Grabbing
        } else if on_handle(app, s, p) || under(app, s, p).is_some() {
            egui::CursorIcon::Grab
        } else {
            egui::CursorIcon::Text
        };
        ui.ctx().set_cursor_icon(icon);
    }
    if response.drag_started_by(egui::PointerButton::Primary) {
        // What was pressed counts, not where the pointer has got to by the
        // time the drag is noticed: a handle is small.
        let p = ui.input(|i| i.pointer.press_origin()).or(response.interact_pointer_pos());
        // A side handle first: it sets the width of the box.
        app.text_resize = p.and_then(|p| on_side(app, s, p)).and_then(|(i, side)| {
            let (r, a) = screen_box(app, s, i)?;
            Some(crate::text_resize::start(r, a, side))
        });
        app.text_turn = app.text_resize.is_none() && p.is_some_and(|p| on_handle(app, s, p));
        app.text_drag = if app.text_turn || app.text_resize.is_some() {
            None
        } else {
            p.and_then(|p| {
                let i = under(app, s, p)?;
                app.text_sel = Some(i);
                app.text_free = app.caption.texts.get(i).map(|t| t.at);
                Some((s.to_norm)(p))
            })
        };
    }
    if let (Some(resize), Some(p), Some(i)) = (app.text_resize, response.interact_pointer_pos(), app.text_sel) {
        if response.dragged_by(egui::PointerButton::Primary) {
            if let Some(t) = app.caption.texts.get_mut(i) {
                crate::text_resize::drag(resize, t, p, s);
            }
        }
    }
    if app.text_turn && response.dragged_by(egui::PointerButton::Primary) {
        if let (Some(p), Some(i)) = (response.interact_pointer_pos(), app.text_sel) {
            if let Some((r, _)) = screen_box(app, s, i) {
                let mut a = angle_toward(r, p);
                // Shift keeps it to steps of 15 degrees.
                if ui.input(|i| i.modifiers.shift) {
                    a = (a / 15.0).round() * 15.0;
                }
                if let Some(t) = app.caption.texts.get_mut(i) {
                    t.angle = (a * 1000.0).round() / 1000.0;
                }
            }
        }
    }
    if let (Some(last), Some(p), Some(i)) = (app.text_drag, response.interact_pointer_pos(), app.text_sel) {
        if response.dragged_by(egui::PointerButton::Primary) {
            let n = (s.to_norm)(p);
            let half = screen_box(app, s, i).map_or(Vec2::ZERO, |(r, a)| crate::keep_inside::reach(r.size(), a));
            if let Some(t) = app.caption.texts.get_mut(i) {
                let free = app.text_free.unwrap_or(t.at);
                let free = [free[0] + n[0] - last[0], free[1] + n[1] - last[1]];
                app.text_free = Some(free);
                // All of it stays on the picture.
                let wanted = (s.to_screen)(free);
                let inside = crate::keep_inside::middle(wanted, half, s.bounds);
                // Its middle is pulled onto the centre of the photo, and of
                // the whole output when a border moves that elsewhere.
                // Option (Alt) drags freely.
                if ui.input(|i| i.modifiers.alt) {
                    t.at = (s.to_norm)(inside);
                    app.text_guides = Default::default();
                } else {
                    let (snapped, mut guides) = crate::center_snap::snap(inside, &[s.picture, s.overlay]);
                    let at = crate::keep_inside::middle(snapped, half, s.bounds);
                    // No guide for a line the edge keeps it from.
                    guides.x = guides.x.filter(|x| (x - at.x).abs() < 0.5);
                    guides.y = guides.y.filter(|y| (y - at.y).abs() < 0.5);
                    t.at = (s.to_norm)(at);
                    app.text_guides = guides;
                }
            }
            app.text_drag = Some(n);
        }
    }
    if response.drag_stopped() {
        app.text_drag = None;
        app.text_turn = false;
        app.text_resize = None;
        app.text_free = None;
        app.text_guides = Default::default();
    }
    if response.clicked_by(egui::PointerButton::Primary) {
        if let Some(p) = response.interact_pointer_pos() {
            if let Some((i, _)) = on_side(app, s, p) {
                // A double click on a side handle: as wide as the text again.
                if response.double_clicked() {
                    if let Some(t) = app.caption.texts.get_mut(i) {
                        t.width = 0.0;
                    }
                }
                return;
            }
            if on_handle(app, s, p) {
                return;
            }
            match under(app, s, p) {
                Some(i) => app.text_sel = Some(i),
                None if app.text_sel.is_some() => {
                    // Clicking away: a box left empty goes.
                    app.caption.texts.retain(|t| !t.text.trim().is_empty());
                    app.text_sel = None;
                }
                // Nothing is put on the empty canvas around the picture.
                None if !s.bounds.contains(p) => {}
                None => {
                    // A new box here, in the look of the last one.
                    let look = app.caption.texts.last().cloned().unwrap_or_default();
                    app.caption.texts.push(TextBox { at: (s.to_norm)(p), text: String::new(), width: 0.0, ..look });
                    app.text_sel = Some(app.caption.texts.len() - 1);
                    app.text_focus = true;
                }
            }
        }
    }
}

/// An outline around the picked box with its turning handle, and around a
/// box under the pointer.
pub fn draw(app: &StudioApp, painter: &egui::Painter, s: &Screen, hover: Option<Pos2>) {
    let hot = hover.and_then(|p| under(app, s, p));
    for i in 0..app.text_rects.len() {
        let Some((level_box, a)) = screen_box(app, s, i) else { continue };
        let r = level_box.expand(crate::text_resize::MARGIN);
        let outline = |stroke: Stroke| {
            let c = corners(r, a);
            painter.add(egui::Shape::closed_line(c.to_vec(), stroke));
        };
        if app.text_sel == Some(i) {
            outline(Stroke::new(1.5, crate::theme::ACCENT));
            let top = handle(r, a);
            let t = turn([0.0, -r.height() / 2.0], a);
            painter.line_segment([r.center() + Vec2::new(t[0], t[1]), top], Stroke::new(1.5, crate::theme::ACCENT));
            painter.circle_filled(top, 6.0, Color32::WHITE);
            painter.circle_stroke(top, 6.0, Stroke::new(1.5, crate::theme::ACCENT));
            crate::text_resize::draw(painter, level_box, a);
        } else if hot == Some(i) {
            outline(Stroke::new(1.0, Color32::from_white_alpha(170)));
        }
    }
    if app.text_drag.is_some() {
        crate::center_snap::draw(painter, s.overlay, app.text_guides);
    }
    // A new, still empty box: a blinking-free caret where it will start.
    if let Some(t) = app.text_sel.and_then(|i| app.caption.texts.get(i)).filter(|t| t.text.trim().is_empty()) {
        let c = (s.to_screen)(t.at);
        painter.line_segment([c - egui::vec2(0.0, 12.0), c + egui::vec2(0.0, 12.0)], Stroke::new(2.0, crate::theme::ACCENT));
    }
}

pub fn bar_id() -> egui::Id {
    egui::Id::unique("text_bar")
}

/// Floating bar for the Text tool: the picked box's text and look.
pub fn bar(app: &mut StudioApp, ui: &mut egui::Ui, area: Rect) {
    let free = Rect::from_min_max(area.min + egui::vec2(74.0, 0.0), area.max - egui::vec2(10.0, 18.0));
    egui::Area::new(bar_id())
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(free.center_bottom())
        .constrain(false)
        .order(egui::Order::Foreground)
        .show(ui.ctx(), |ui| {
            crate::canvas::floating_frame().show(ui, |ui| {
                // A fixed width inside the canvas, so the rows wrap.
                let w = (free.width() - 40.0).clamp(280.0, 560.0);
                ui.set_min_width(w);
                ui.set_max_width(w);
                crate::text_box_panel::settings(app, ui, w);
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_handle_follows_the_turn_and_dragging_it_gives_the_turn_back() {
        let r = Rect::from_center_size(Pos2::new(100.0, 100.0), Vec2::new(80.0, 20.0));
        let up = handle(r, 0.0);
        assert!((up.x - 100.0).abs() < 1e-3 && up.y < 80.0);
        for a in [0.0, 30.0, 90.0, -45.0, 170.0] {
            assert!((angle_toward(r, handle(r, a)) - a).abs() < 1e-3, "{a}");
        }
        // A point inside the turned box is inside once levelled.
        let tip = Pos2::new(100.0, 135.0); // below the middle, outside the level box
        assert!(!r.contains(tip));
        assert!(r.contains(level(r, 90.0, tip)));
    }
}
