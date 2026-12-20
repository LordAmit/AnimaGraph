//! The Text tool's floating bar: the picked text box's text and look.

use eframe::egui;

use crate::app::StudioApp;
use crate::caption::Align;
use crate::panels::reset_icon;
use crate::slider::SliderDigits;
use crate::text_box::TextBox;
use crate::theme;

pub fn settings(app: &mut StudioApp, ui: &mut egui::Ui, width: f32) {
    let Some(i) = app.text_sel.filter(|i| *i < app.caption.texts.len()) else {
        ui.label(
            egui::RichText::new("Click on the photo to add text. Click a text to pick it, drag it to move it, drag a handle on its side to set its width.")
                .size(12.5)
                .color(theme::TEXT_DIM),
        );
        if app.copied_text.is_some() && ui.button("Paste text").on_hover_text("Put the copied text on this photo (Cmd/Ctrl+V)").clicked() {
            app.paste_text_box();
        }
        return;
    };
    let palette = app.palette.clone();
    let focus = std::mem::take(&mut app.text_focus);
    let t = &mut app.caption.texts[i];
    let edit = ui.add(
        egui::TextEdit::multiline(&mut t.text)
            .desired_rows(2)
            .desired_width(width - 12.0)
            .hint_text("Type here (Return for a new line)"),
    );
    if focus {
        edit.request_focus();
    }
    let d = TextBox::default();
    ui.horizontal(|ui| {
        row(ui, &mut t.size, d.size, |v| egui::Slider::new(v, 0.005..=0.15).text("Size").percent());
        ui.checkbox(&mut t.shadow, "Shadow");
        ui.checkbox(&mut t.chalk, "Chalk").on_hover_text("Grainy and patchy letters, like chalk on a board");
    });
    ui.horizontal(|ui| {
        row(ui, &mut t.angle, d.angle, |v| {
            egui::Slider::new(v, -180.0..=180.0)
                .text("Angle")
                .suffix("°")
                .three_digits()
        })
        .on_hover_text("Turn the text. You can also drag the round handle above it; hold Shift for steps of 15°.");
        row(ui, &mut t.arc, d.arc, |v| egui::Slider::new(v, -360.0..=360.0).text("Arc").suffix("°").two_digits())
            .on_hover_text("Bend the text along a curve: right arches it up, left hangs it down, 360° is a full circle.");
    });
    ui.horizontal(|ui| {
        weight_row(ui, t);
        row(ui, &mut t.line_spacing, d.line_spacing, |v| egui::Slider::new(v, 0.6..=2.5).text("Line spacing").two_digits())
            .on_hover_text("How far apart the lines are: 1 is the font's own spacing, 1.5 is half a line more");
    });
    ui.horizontal(|ui| {
        row(ui, &mut t.outline, d.outline, |v| egui::Slider::new(v, 0.0..=0.3).text("Outline").percent())
            .on_hover_text("A line around each letter, in percent of the letter height");
        if t.outline > 0.0 {
            crate::panels::color_swatches(ui, &mut t.outline_color, &palette);
            ui.color_edit_button_srgb(&mut t.outline_color).on_hover_text("Any color for the outline");
        }
    });
    if t.width > 0.0 {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("Box width {:.0}% · the words fit it", t.width * 100.0)).size(12.5).color(theme::TEXT_DIM));
            if ui
                .button("Fit to text")
                .on_hover_text("Make the box as wide as its text again (or double-click a side handle)")
                .clicked()
            {
                t.width = 0.0;
            }
        });
    }
    let (mut delete, mut copy, mut paste) = (false, false, false);
    let copied = app.copied_text.is_some();
    ui.horizontal(|ui| {
        for (a, name) in [(Align::Left, "Left"), (Align::Center, "Centre"), (Align::Right, "Right")] {
            ui.selectable_value(&mut t.align, a, name);
        }
        ui.separator();
        ui.checkbox(&mut t.background, "Frame").on_hover_text("A filled box behind the text");
        copy = ui.button("Copy").on_hover_text("Copy this text with its look, to paste it on another photo (Cmd/Ctrl+C)").clicked();
        paste = ui.add_enabled(copied, egui::Button::new("Paste")).on_hover_text("Put the copied text on this photo (Cmd/Ctrl+V)").clicked();
        delete = ui.button("Delete").on_hover_text("Remove this text (or press Delete)").clicked();
    });
    ui.horizontal(|ui| {
        ui.label("Color");
        let c = &mut app.caption.texts[i].color;
        crate::panels::color_swatches(ui, c, &palette);
        ui.color_edit_button_srgb(c).on_hover_text("Any color");
        ui.separator();
        crate::panels::font_picker_for(
            app,
            ui,
            "text_box_font",
            |a| {
                let i = a.text_sel.unwrap_or(0);
                &mut a.caption.texts[i].font
            },
            false,
        );
    });
    let t = &mut app.caption.texts[i];
    if t.background {
        ui.horizontal(|ui| {
            ui.label("Frame");
            crate::panels::color_swatches(ui, &mut t.fill, &palette);
            ui.color_edit_button_srgb(&mut t.fill).on_hover_text("Any color");
            row(ui, &mut t.corners, d.corners, |v| egui::Slider::new(v, 0.0..=0.5).text("Corners").percent());
        });
        ui.horizontal(|ui| {
            row(ui, &mut t.fill_opacity, d.fill_opacity, |v| egui::Slider::new(v, 0.0..=1.0).text("Opacity").percent());
            row(ui, &mut t.padding, d.padding, |v| egui::Slider::new(v, 0.0..=2.0).text("Padding").two_digits());
        });
    }
    if copy {
        app.copy_text_box(ui.ctx());
    } else if paste {
        app.paste_text_box();
    } else if delete {
        app.caption.texts.remove(i);
        app.text_sel = None;
    }
}

/// The weight slider: over the font's own weight range, or from regular to
/// the heaviest for a font that is drawn thicker. Untouched, it stands at
/// the font's own weight.
fn weight_row(ui: &mut egui::Ui, t: &mut TextBox) {
    let range = crate::font_weight::range(&t.font);
    let own = t.weight <= 0.0;
    let mut shown = if own { range.own } else { t.weight.clamp(range.min, range.max) };
    ui.horizontal(|ui| {
        crate::slider::steady(ui);
        let r = ui
            .add(egui::Slider::new(&mut shown, range.min..=range.max).step_by(10.0).fixed_decimals(0).text("Weight"))
            .on_hover_text(format!(
                "How heavy the letters are: {} now. {}",
                crate::font_weight::name(shown),
                if range.variable {
                    "This font has a weight range of its own."
                } else {
                    "This font has one weight, so heavier letters are drawn thicker."
                }
            ));
        if r.changed() {
            t.weight = shown;
        }
        if reset_icon(ui, own) || crate::slider::double_clicked(ui, &r) {
            t.weight = 0.0;
        }
    });
}

/// A slider with a reset button after it.
fn row(ui: &mut egui::Ui, value: &mut f32, default: f32, slider: impl FnOnce(&mut f32) -> egui::Slider<'_>) -> egui::Response {
    ui.horizontal(|ui| {
        crate::slider::steady(ui);
        let r = ui.add(slider(value));
        if reset_icon(ui, *value == default) || crate::slider::double_clicked(ui, &r) {
            *value = default;
        }
        r
    })
    .inner
}
