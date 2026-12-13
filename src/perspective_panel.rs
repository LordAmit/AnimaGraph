//! The Perspective section in Edit: vertical and horizontal perspective
//! sliders. Dragging shows a quick preview with a grid; letting go finishes
//! it as one undo step (the same way as Straighten).

use eframe::egui;

use crate::app::StudioApp;
use crate::panels::reset_icon;
use crate::perspective::Warp;
use crate::slider::SliderDigits;
use crate::theme;

pub fn section(app: &mut StudioApp, ui: &mut egui::Ui) {
    let current = app.scene.as_ref().map_or(Warp::default(), |s| s.warp());
    let ctx = ui.ctx().clone();
    let rows: [(&str, &str, fn(&mut Warp) -> &mut f32); 2] = [
        (
            "Vertical",
            "Positive widens the top, negative the bottom. Use it for buildings or walls that lean in \
             or out because the camera was tilted up or down.",
            |w| &mut w.vertical,
        ),
        (
            "Horizontal",
            "Positive widens the right side, negative the left. Use it when the camera faced the subject \
             at an angle from the side.",
            |w| &mut w.horizontal,
        ),
    ];
    for (name, hint, field) in rows {
        let mut next = current;
        ui.horizontal(|ui| {
            crate::slider::steady(ui);
            let v = field(&mut next);
            let r = ui
                .add_enabled(!app.busy(), egui::Slider::new(v, -100.0..=100.0).text(name).two_digits())
                .on_hover_text(hint);
            if r.changed() && next != current {
                app.set_warp(&ctx, next, r.dragged());
            }
            if r.drag_stopped() {
                app.finish_angle(&ctx);
            }
            if reset_icon(ui, *field(&mut current.clone()) == 0.0) || crate::slider::double_clicked(ui, &r) {
                let mut zero = current;
                *field(&mut zero) = 0.0;
                app.set_warp(&ctx, zero, false);
            }
        });
    }
    ui.label(
        egui::RichText::new("The picture is zoomed in just enough that no empty corners show.")
            .size(11.0)
            .color(theme::TEXT_DIM),
    );
}
