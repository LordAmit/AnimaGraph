//! The Text tool on the canvas: click the photo to place a text box, click
//! a box to pick it, drag it to move it. Its settings are in a floating bar.

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Stroke};

use crate::app::StudioApp;
use crate::note_canvas::{Screen, to_rect};
use crate::text_box::TextBox;

/// The text box under `p`, the top one first.
fn under(app: &StudioApp, s: &Screen, p: Pos2) -> Option<usize> {
    app.text_rects.iter().enumerate().rev().find_map(|(i, r)| r.map(|r| to_rect(s, r)).filter(|r| r.expand(4.0).contains(p)).map(|_| i))
}

pub fn interact(app: &mut StudioApp, response: &egui::Response, s: &Screen, ui: &egui::Ui) {
    if let Some(p) = response.hover_pos() {
        let icon = if app.text_drag.is_some() {
            egui::CursorIcon::Grabbing
        } else if under(app, s, p).is_some() {
            egui::CursorIcon::Grab
        } else {
            egui::CursorIcon::Text
        };
        ui.ctx().set_cursor_icon(icon);
    }
    if response.drag_started_by(egui::PointerButton::Primary) {
        app.text_drag = response.interact_pointer_pos().and_then(|p| {
            let i = under(app, s, p)?;
            app.text_sel = Some(i);
            Some((s.to_norm)(p))
        });
    }
    if let (Some(last), Some(p), Some(i)) = (app.text_drag, response.interact_pointer_pos(), app.text_sel) {
        if response.dragged_by(egui::PointerButton::Primary) {
            let n = (s.to_norm)(p);
            if let Some(t) = app.caption.texts.get_mut(i) {
                t.at = [t.at[0] + n[0] - last[0], t.at[1] + n[1] - last[1]];
            }
            app.text_drag = Some(n);
        }
    }
    if response.drag_stopped() {
        app.text_drag = None;
    }
    if response.clicked_by(egui::PointerButton::Primary) {
        if let Some(p) = response.interact_pointer_pos() {
            match under(app, s, p) {
                Some(i) => app.text_sel = Some(i),
                None if app.text_sel.is_some() => {
                    // Clicking away: a box left empty goes.
                    app.caption.texts.retain(|t| !t.text.trim().is_empty());
                    app.text_sel = None;
                }
                None => {
                    // A new box here, in the look of the last one.
                    let look = app.caption.texts.last().cloned().unwrap_or_default();
                    app.caption.texts.push(TextBox { at: (s.to_norm)(p), text: String::new(), ..look });
                    app.text_sel = Some(app.caption.texts.len() - 1);
                    app.text_focus = true;
                }
            }
        }
    }
}

/// An outline around the picked box, and around a box under the pointer.
pub fn draw(app: &StudioApp, painter: &egui::Painter, s: &Screen, hover: Option<Pos2>) {
    let hot = hover.and_then(|p| under(app, s, p));
    for (i, r) in app.text_rects.iter().enumerate() {
        let Some(r) = r.map(|r| to_rect(s, r).expand(5.0)) else { continue };
        if app.text_sel == Some(i) {
            painter.rect_stroke(r, 3.0, Stroke::new(1.5, crate::theme::ACCENT), egui::StrokeKind::Middle);
        } else if hot == Some(i) {
            painter.rect_stroke(r, 3.0, Stroke::new(1.0, Color32::from_white_alpha(170)), egui::StrokeKind::Middle);
        }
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
