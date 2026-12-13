//! The Camera info card in Framing: which values, boxes or a line, where,
//! and in which font, size and colours.

use eframe::egui::{self, Color32, CornerRadius, Sense, Stroke, Vec2};

use crate::app::StudioApp;
use crate::camera_info::{CameraInfo, Style};
use crate::caption::{Align, Place};
use crate::exif::Field;
use crate::panels::{fold_title, is_open, reset_icon};
use crate::slider::SliderDigits;
use crate::theme;

pub fn card(app: &mut StudioApp, ui: &mut egui::Ui) {
    let has_file = app.scene.is_some();
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            fold_title(ui, app, "info", "Camera info");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled(has_file, egui::Checkbox::new(&mut app.caption.info.show, "Show"));
            });
        });
        if !is_open(app, "info") {
            return;
        }
        if !has_file {
            ui.disable();
        }
        fields(app, ui);
        let on = app.caption.info.show;
        ui.add_enabled_ui(on, |ui| {
            let palette = app.palette.clone();
            let info = &mut app.caption.info;
            ui.horizontal(|ui| {
                ui.label("Style");
                ui.selectable_value(&mut info.style, Style::Boxes, "Boxes")
                    .on_hover_text("One box per value, a short label under each");
                ui.selectable_value(&mut info.style, Style::Line, "Text line").on_hover_text("All values on one line");
            });
            templates(info, ui);
            place(info, ui);
            let d = CameraInfo::default();
            row(ui, &mut info.offset[0], 0.0, |v| egui::Slider::new(v, -0.5..=0.5).text("Left / right").percent());
            row(ui, &mut info.offset[1], 0.0, |v| egui::Slider::new(v, -0.5..=0.5).text("Up / down").percent());
            row(ui, &mut info.size, d.size, |v| egui::Slider::new(v, 0.003..=0.06).text("Size").percent());
            colour_row(ui, "Text", &mut info.color, &palette);
            if info.style == Style::Boxes {
                ui.label(egui::RichText::new("Boxes").size(12.0).color(theme::TEXT_DIM));
                colour_row(ui, "Fill", &mut info.box_fill, &palette);
                colour_row(ui, "Outline", &mut info.box_outline, &palette);
                row(ui, &mut info.outline, d.outline, |v| egui::Slider::new(v, 0.0..=0.005).text("Outline").percent());
                row(ui, &mut info.corners, d.corners, |v| egui::Slider::new(v, 0.0..=0.5).text("Corners").percent());
                row(ui, &mut info.padding, d.padding, |v| egui::Slider::new(v, 0.0..=2.0).text("Padding").two_digits());
                row(ui, &mut info.gap, d.gap, |v| egui::Slider::new(v, 0.0..=0.05).text("Gap").percent());
                ui.checkbox(&mut info.labels, "Labels under the values")
                    .on_hover_text("mm, F, S, ISO, LENS, CAMERA and DATE in small letters");
            }
        });
        ui.add_enabled_ui(on, |ui| {
            crate::panels::font_picker_for(app, ui, "info_font", |a| &mut a.caption.info.font, true);
        });
    });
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

fn colour_row(ui: &mut egui::Ui, name: &str, c: &mut [u8; 3], palette: &[[u8; 3]]) {
    ui.horizontal(|ui| {
        ui.label(name);
        crate::panels::color_swatches(ui, c, palette);
        ui.color_edit_button_srgb(c).on_hover_text("Any color");
    });
}

/// One button per value; the hover shows the photo's value.
fn fields(app: &mut StudioApp, ui: &mut egui::Ui) {
    let exif = app.scene.as_ref().and_then(|s| s.exif.clone());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        for (i, f) in Field::ALL.iter().enumerate() {
            let value = exif.as_ref().and_then(|e| e.text(*f));
            let r = ui.toggle_value(&mut app.caption.info.fields[i], egui::RichText::new(f.label()).size(12.0));
            let r = r.on_hover_text(match &value {
                Some(v) => format!("Show \"{v}\" from the photo"),
                None => "This photo does not have it".into(),
            });
            if r.changed() && app.caption.info.fields[i] {
                app.caption.info.show = true;
            }
        }
    });
    let note = match &exif {
        None => "This photo has no camera information (EXIF).".to_string(),
        Some(_) if app.caption.info.items.is_empty() => "Pick what to show.".into(),
        Some(_) => {
            let line: Vec<&str> = app.caption.info.items.iter().map(|i| i.line.as_str()).collect();
            format!("Shows: {}", line.join("  ·  "))
        }
    };
    ui.label(egui::RichText::new(note).size(11.5).color(theme::TEXT_DIM));
}

/// Own text for the camera and the lens.
fn templates(info: &mut CameraInfo, ui: &mut egui::Ui) {
    let hint = "{make}, {model}, {camera} and {lens} are replaced by the photo's values";
    for (i, name, text, default) in [(0, "Camera", &mut info.camera_text, "{camera}"), (1, "Lens", &mut info.lens_text, "{lens}")] {
        if !info.fields[i] {
            continue;
        }
        ui.horizontal(|ui| {
            ui.label(name);
            ui.add(egui::TextEdit::singleline(text).desired_width(170.0).hint_text(default)).on_hover_text(hint);
            if reset_icon(ui, text == default) {
                *text = default.into();
            }
        });
    }
}

/// Nine spots: top, middle and bottom; left, centre and right.
fn place(info: &mut CameraInfo, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label("Place");
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(3.0);
            for (place, pname) in [(Place::Top, "top"), (Place::Middle, "middle"), (Place::Bottom, "bottom")] {
                ui.horizontal(|ui| {
                    for (align, aname) in [(Align::Left, "left"), (Align::Center, "centre"), (Align::Right, "right")] {
                        let on = info.place == place && info.align == align;
                        let (rect, r) = ui.allocate_exact_size(Vec2::new(26.0, 18.0), Sense::click());
                        let fill = if on { theme::ACCENT } else if r.hovered() { theme::PANEL_RAISED } else { theme::PANEL };
                        ui.painter().rect_filled(rect, CornerRadius::same(4), fill);
                        ui.painter().rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0, theme::BORDER), egui::StrokeKind::Inside);
                        // A dot where the info goes.
                        let dx = match align {
                            Align::Left => -7.0,
                            Align::Center => 0.0,
                            Align::Right => 7.0,
                        };
                        let dy = match place {
                            Place::Top => -4.0,
                            Place::Middle => 0.0,
                            Place::Bottom => 4.0,
                        };
                        let dot = if on { Color32::WHITE } else { theme::TEXT_DIM };
                        ui.painter().circle_filled(rect.center() + Vec2::new(dx, dy), 2.5, dot);
                        let what = if place == Place::Middle && align == Align::Center {
                            "Middle of the photo".to_string()
                        } else {
                            format!("{pname} {aname}")
                        };
                        if r.on_hover_text(format!("{what}: in the border strip when there is one, otherwise on the photo")).clicked() {
                            info.place = place;
                            info.align = align;
                        }
                    }
                });
            }
        });
    });
}
