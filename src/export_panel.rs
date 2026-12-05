//! Parts of the Export card: choosing the saved size (with Instagram and
//! custom sizes), and saving every open photo at once.

use eframe::egui;

use crate::app::StudioApp;
use crate::export_size::{CUSTOM_RANGE, ExportSize, Side, natural_size};
use crate::theme;

pub fn size_picker(app: &mut StudioApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label("Size");
        let shown = if app.export_custom { "Custom".into() } else { app.export_size.label() };
        egui::ComboBox::from_id_salt("size").selected_text(shown).width(190.0).show_ui(ui, |ui| {
            let presets = [
                ExportSize::INSTAGRAM,
                ExportSize::long(crate::scene::WORK_SIZE),
                ExportSize::long(1024),
                ExportSize::long(1600),
                ExportSize::long(2048),
                ExportSize::ORIGINAL,
            ];
            for s in presets {
                if ui.selectable_label(!app.export_custom && app.export_size == s, s.label()).clicked() {
                    app.export_size = s;
                    app.export_custom = false;
                }
            }
            if ui.selectable_label(app.export_custom, "Custom…").clicked() {
                app.export_custom = true;
                if app.export_size.px == 0 {
                    app.export_size = ExportSize::long(2048);
                }
            }
        });
    });
    if app.export_custom {
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut app.export_size.px).range(CUSTOM_RANGE).suffix(" px").speed(4.0))
                .on_hover_text("Click to type a size, or drag");
            for side in Side::ALL {
                ui.selectable_value(&mut app.export_size.side, side, side.label());
            }
        });
    }
    let note = |ui: &mut egui::Ui, text: String| {
        ui.label(egui::RichText::new(text).size(12.0).color(theme::TEXT_DIM));
    };
    if let Some(sc) = &app.scene {
        // The whole video is saved from the file, at its own size.
        let source = match app.video_origin() {
            Some(o) if app.export_format.is_video() && app.video_whole => o.size,
            _ => sc.full.dimensions(),
        };
        // A slideshow GIF takes the size of its first photo.
        let first = app.saves_slideshow().then(|| app.slideshow_ids()).flatten().and_then(|ids| app.scene_and_edits(ids[0]));
        let natural = match first {
            Some((s, e)) => natural_size(s.full.dimensions(), s.crop, &e.border),
            None => natural_size(source, sc.crop, &app.border),
        };
        // Carousel: the size is each slide's.
        let natural = if app.saves_carousel() { app.carousel.slide_natural(natural.0, natural.1) } else { natural };
        let (w, h) = app.export_size.output(natural);
        // The carousel's own note gives the slide size.
        if !app.saves_carousel() {
            note(ui, format!("Saves {w} × {h} px, crop and border included"));
        }
        if app.export_size.too_big(natural) {
            note(ui, "The picture is smaller than this size; pictures are not enlarged.".into());
        }
    }
    if app.export_size.px == 0 || app.export_size.px > 1600 {
        note(ui, "Large sizes take longer and use more memory.".into());
    }
}

/// "Save all photos", or progress and Stop while they are being saved.
pub fn save_all(app: &mut StudioApp, ui: &mut egui::Ui) {
    if app.batch.is_some() {
        ui.horizontal(|ui| {
            ui.spinner();
            if let Some(b) = &app.batch {
                ui.label(egui::RichText::new(b.label()).size(12.0).color(theme::TEXT_DIM));
            }
            if ui.button("Stop").on_hover_text("Stop after the photo being saved now").clicked() {
                app.stop_batch();
            }
        });
        return;
    }
    let n = app.photo_ids().len();
    if n < 2 {
        return;
    }
    let still = app.export_format.is_still();
    let button = egui::Button::new(format!("Save all {n} photos…"));
    if ui
        .add_enabled(n > 1 && still && !app.busy(), button)
        .on_hover_text(
            "Saves every open photo into a folder you choose, each with its own edits, in this format and size. \
             Existing files are kept: a number is added to the name.",
        )
        .on_disabled_hover_text(if still {
            "Open at least two photos"
        } else {
            "Choose a still image format (PNG, JPEG or HEIC)"
        })
        .clicked()
    {
        app.export_photos(app.photo_ids());
    }
}

/// How many photos Export saves together, when photos are selected in Files.
pub fn selected_to_save(app: &StudioApp) -> Option<usize> {
    if !app.export_format.is_still() || app.carousel_on {
        return None;
    }
    app.selected_photo_ids().map(|ids| ids.len())
}

/// What the Export button saves, and at which size.
pub fn export_hint(app: &StudioApp, several: Option<usize>) -> String {
    if app.layout_open {
        return "Saves the layout, at the format and size chosen in the layout settings".into();
    }
    let (format, size) = (app.export_format.label(), app.export_size.label());
    if app.saves_carousel() {
        return format!("Saves the open photo as {} {format} slides, each {size}, numbered from the left", app.carousel.slides);
    }
    if app.saves_slideshow() {
        return format!("Saves a GIF of the selected photos, each shown for {} s, at {size}", crate::slider::text(app.slide_seconds as f64));
    }
    match several {
        Some(n) => format!(
            "Saves {} (the open one and those selected in Files) into a folder you choose, each with its own \
             edits. {format}, {size}. Videos are skipped; existing files are kept.",
            crate::batch_export::photos(n)
        ),
        None => format!("{format}, {size}: the format and size chosen in the Export drawer"),
    }
}

/// For a video file: save the whole edited video, or the selected loop.
pub fn video_choice(app: &mut StudioApp, ui: &mut egui::Ui) {
    let is_video = app.scene.as_ref().is_some_and(|s| s.is_video());
    if !is_video {
        return;
    }
    if app.video_origin().is_none() {
        if app.export_format.is_video() {
            note(ui, "Only loops can be saved from GIFs and photo sequences.");
        }
        return;
    }
    if !app.export_format.is_video() {
        note(ui, "To save the whole video with your edits, choose MP4 or MOV video.");
        return;
    }
    ui.horizontal(|ui| {
        ui.label("Save");
        ui.selectable_value(&mut app.video_whole, true, "Edited video").on_hover_text(
            "The whole video, every frame with your edits (Edit, crop, straighten, border, caption), \
             at the size below and with its sound. No loop is made.",
        );
        ui.selectable_value(&mut app.video_whole, false, "Loop").on_hover_text("The loop selected in Results");
    });
    if app.video_whole {
        note(ui, "Whole length: Trim and Speed apply to loops only.");
    }
}

fn note(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(12.0).color(theme::TEXT_DIM));
}

/// With GIF chosen: a slideshow of the selected photos, or the selected loop.
pub fn slideshow_choice(app: &mut StudioApp, ui: &mut egui::Ui) {
    if app.export_format != crate::export::Format::Gif {
        return;
    }
    let Some(ids) = app.slideshow_ids() else {
        note(ui, "To make a GIF of photos, select them in Files (Cmd/Ctrl-click or Shift-click).");
        return;
    };
    let n = ids.len();
    ui.horizontal(|ui| {
        ui.label("Save");
        ui.selectable_value(&mut app.slideshow, true, format!("Slideshow of {n} photos")).on_hover_text(
            "The open photo and the photos selected in Files, in Files order, each with its own edits",
        );
        ui.selectable_value(&mut app.slideshow, false, "Loop").on_hover_text("The loop selected in Results");
    });
    if !app.slideshow {
        return;
    }
    ui.horizontal(|ui| {
        ui.label("Show each photo for");
        let (lo, hi) = (*crate::slideshow::SECONDS.start(), *crate::slideshow::SECONDS.end());
        ui.add(
            egui::DragValue::new(&mut app.slide_seconds)
                .range(lo..=hi)
                .speed(0.01)
                .suffix(" s")
                .custom_formatter(|v, _| crate::slider::text(v))
                .custom_parser(|t| t.trim_end_matches('s').trim().replace(',', ".").parse().ok()),
        )
        .on_hover_text("Click to type a time such as 0.1, or drag");
    });
    let total = app.slide_seconds * n as f32;
    note(ui, &format!("{n} photos, {} s in all, repeating. A photo of another shape is fitted on black.", crate::slider::text(total as f64)));
}

/// Instagram carousel: the open photo cut into slides that join up.
pub fn carousel(app: &mut StudioApp, ui: &mut egui::Ui) {
    use crate::carousel::{SLIDES, Slide};
    if !app.export_format.is_still() || app.scene.is_none() {
        return;
    }
    let r = ui.checkbox(&mut app.carousel_on, "Instagram carousel").on_hover_text(
        "Cut the photo into slides that sit side by side: swiping through the post pans across the picture",
    );
    // Start at Instagram's own width; the Size below can change it.
    if r.changed() && app.carousel_on {
        app.export_size = crate::export_size::ExportSize::INSTAGRAM;
        app.export_custom = false;
    }
    if !app.carousel_on {
        return;
    }
    ui.horizontal(|ui| {
        ui.label("Slides");
        ui.add(egui::DragValue::new(&mut app.carousel.slides).range(SLIDES).speed(0.05))
            .on_hover_text("How many pictures the photo is cut into");
    });
    ui.horizontal(|ui| {
        ui.label("Shape");
        for s in Slide::ALL {
            let (w, h) = s.size();
            let what = if s == Slide::Story { "Stories and Reels" } else { "posts" };
            ui.selectable_value(&mut app.carousel.slide, s, s.label()).on_hover_text(format!("Instagram {what}: {w} × {h} px"));
        }
    });
    let Some(sc) = &app.scene else { return };
    let (w, h) = natural_size(sc.full.dimensions(), sc.crop, &app.border);
    let [_, _, kw, kh] = app.carousel.kept(w, h);
    let (sw, sh) = app.carousel.slide_size(w, h, app.export_size);
    let mut text = format!("{} slides of {sw} × {sh} px.", app.carousel.slides);
    // A pixel of rounding is not worth a note.
    let pct = |cut: u32, of: u32| crate::slider::text(cut as f64 * 100.0 / of as f64);
    if kw + 1 < w {
        text.push_str(&format!(" {}% is cut from the sides.", pct(w - kw, w)));
    } else if kh + 1 < h {
        text.push_str(&format!(" {}% is cut from the top and bottom.", pct(h - kh, h)));
    }
    note(ui, &text);
    if ui
        .button("Crop to fit")
        .on_hover_text("Set the crop so the photo, border included, fits the slides exactly; then move it to choose the part to keep")
        .clicked()
    {
        app.crop_for_carousel();
    }
}

/// Whether saved stills keep the photo's camera information, and its location.
pub fn camera_info(app: &mut StudioApp, ui: &mut egui::Ui) {
    if !app.export_format.is_still() {
        return;
    }
    let before = (app.prefs.keep_exif, app.prefs.keep_location);
    ui.checkbox(&mut app.prefs.keep_exif, "Keep camera info (EXIF)").on_hover_text(
        "Camera, lens, exposure and date are written into the saved picture. Without this the file has none.",
    );
    if app.prefs.keep_exif {
        ui.horizontal(|ui| {
            ui.add_space(22.0);
            ui.checkbox(&mut app.prefs.keep_location, "Include location").on_hover_text(
                "Where the photo was taken (GPS), when the photo has it. Off: the location is left out.",
            );
        });
    }
    if before != (app.prefs.keep_exif, app.prefs.keep_location) {
        app.prefs.save();
    }
    if app.scene.as_ref().is_some_and(|s| s.exif_raw.is_none()) && app.prefs.keep_exif {
        note(ui, "This photo has no camera information to keep.");
    }
}
