//! The arrows tool's floating bar: the look of the selected arrow, or of
//! new arrows when none is selected.

use eframe::egui::{self, Align2, Rect};

use crate::app::StudioApp;
use crate::panels::reset_icon;
use crate::pointer::{Pointer, Style};
use crate::slider::SliderDigits;
use crate::theme;

pub fn bar_id() -> egui::Id {
    egui::Id::unique("arrow_bar")
}

/// Floating bar at the bottom of the canvas while the arrows tool is on.
pub fn bar(app: &mut StudioApp, ui: &mut egui::Ui, area: Rect) {
    let free = Rect::from_min_max(area.min + egui::vec2(74.0, 0.0), area.max - egui::vec2(10.0, 18.0));
    egui::Area::new(bar_id())
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(free.center_bottom())
        .constrain(false)
        .order(egui::Order::Foreground)
        .show(ui.ctx(), |ui| {
            crate::canvas::floating_frame().show(ui, |ui| {
                let w = (free.width() - 40.0).clamp(280.0, 560.0);
                ui.set_min_width(w);
                ui.set_max_width(w);
                contents(app, ui);
            });
        });
}

fn contents(app: &mut StudioApp, ui: &mut egui::Ui) {
    let sel = app.note_sel.filter(|i| *i < app.caption.pointers.len());
    ui.label(
        egui::RichText::new(if sel.is_some() {
            "Selected arrow: drag its ends or middle dot to change it, drag the line to move it."
        } else {
            "Drag on the photo to draw an arrow (this look). Drag the caption or camera info to move them."
        })
        .size(12.0)
        .color(theme::TEXT_DIM),
    );
    let palette = app.palette.clone();
    let mut look = sel.map_or(app.note_style, |i| app.caption.pointers[i]);
    let before = look;
    let mut delete = false;
    let mut clear = false;
    let d = Pointer::default();
    ui.horizontal(|ui| {
        ui.selectable_value(&mut look.style, Style::HandDrawn, "Hand-drawn")
            .on_hover_text("Thinner at the start, with a slight wobble");
        ui.selectable_value(&mut look.style, Style::Clean, "Clean");
        ui.selectable_value(&mut look.style, Style::Chalk, "Chalk").on_hover_text("Grainy and patchy, like chalk on a board");
        ui.separator();
        ui.checkbox(&mut look.shadow, "Shadow").on_hover_text("Helps a light arrow show on a bright background");
        ui.separator();
        delete = ui.add_enabled(sel.is_some(), egui::Button::new("Delete")).on_hover_text("Or press Delete").clicked();
        clear = ui.add_enabled(!app.caption.pointers.is_empty(), egui::Button::new("Remove all")).clicked();
    });
    ui.horizontal(|ui| {
        ui.label("Color");
        crate::panels::color_swatches(ui, &mut look.color, &palette);
        ui.color_edit_button_srgb(&mut look.color).on_hover_text("Any color");
    });
    ui.horizontal(|ui| {
        row(ui, &mut look.width, d.width, |v| egui::Slider::new(v, 0.0005..=0.02).text("Thickness").percent());
        row(ui, &mut look.head, d.head, |v| egui::Slider::new(v, 2.0..=20.0).text("Tip").two_digits());
    });
    if sel.is_some() {
        row(ui, &mut look.bend, d.bend, |v| egui::Slider::new(v, -1.0..=1.0).text("Bend").two_digits());
    }
    if look != before {
        if let Some(i) = sel {
            app.caption.pointers[i] = look;
        }
        // New arrows follow the last look chosen.
        app.note_style = Pointer { from: app.note_style.from, to: app.note_style.to, bend: app.note_style.bend, ..look };
    }
    if delete {
        if let Some(i) = sel {
            app.caption.pointers.remove(i);
            app.note_sel = None;
        }
    }
    if clear {
        app.caption.pointers.clear();
        app.note_sel = None;
    }
}

/// A slider with a reset button after it.
fn row(ui: &mut egui::Ui, value: &mut f32, default: f32, slider: impl FnOnce(&mut f32) -> egui::Slider<'_>) {
    ui.horizontal(|ui| {
        crate::slider::steady(ui);
        let r = ui.add(slider(value));
        if reset_icon(ui, *value == default) || crate::slider::double_clicked(ui, &r) {
            *value = default;
        }
    });
}
