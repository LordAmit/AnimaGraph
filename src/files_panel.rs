//! The Files panel: every photo, video or photo sequence opened in this
//! session, with a thumbnail. Click one to work on it, or remove it.

use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Vec2};

use crate::app::StudioApp;
use crate::file_order::FileMove;
use crate::icons::Icon;
use crate::theme;

pub fn files_panel(app: &mut StudioApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        theme::section_title(ui, "Files");
        ui.label(
            egui::RichText::new(app.files.len().to_string())
                .size(11.0)
                .color(theme::TEXT_DIM),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let add = egui::Button::image(Icon::Plus.image(16.0, theme::TEXT))
                .fill(theme::PANEL_RAISED)
                .min_size(Vec2::splat(28.0));
            if ui.add(add).on_hover_text("Open more photos or videos").clicked() {
                let ctx = ui.ctx().clone();
                app.open_photo_dialog(&ctx);
            }
        });
    });
    ui.add_space(4.0);

    if app.files.is_empty() {
        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            ui.add(Icon::Image.image(28.0, theme::TEXT_DIM));
            ui.label(
                egui::RichText::new("Photos and videos you open are listed here.")
                    .size(12.0)
                    .color(theme::TEXT_DIM),
            );
        });
        return;
    }

    if app.panel_visible("files") {
        let ctx = ui.ctx().clone();
        let typing = ctx.memory(|m| m.focused()).is_some_and(|id| egui::text_edit::TextEditState::load(&ctx, id).is_some());
        if !typing {
            app.file_keys(&ctx);
        }
    }
    let mut select = None;
    let mut remove = None;
    let mut moved = None;
    let mods = ui.input(|i| i.modifiers);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .max_height(ui.available_height() - 40.0)
        .show(ui, |ui| {
            let mut rows = Vec::with_capacity(app.files.len());
            for i in 0..app.files.len() {
                let active = app.active_file == Some(i);
                let (clicked, removed, rect) = file_row(app, ui, i, active);
                rows.push(rect);
                if clicked {
                    select = Some(i);
                }
                if removed {
                    remove = Some(i);
                }
            }
            moved = drop_line(ui, &rows);
        });
    app.files_scroll = false;

    let ctx = ui.ctx().clone();
    use crate::file_selection::Pick;
    if let Some((from, slot)) = moved {
        app.move_file(from, slot);
    } else if let Some(i) = remove {
        app.remove_file(&ctx, i);
    } else if let Some(i) = select {
        if mods.command {
            app.pick_files(&ctx, Pick::Toggle(i));
        } else if mods.shift {
            app.pick_files(&ctx, Pick::Range(i));
        } else if app.layout_open {
            // In the layout: put the file in the selected box.
            match app.layout_cell {
                Some(cell) => app.place_in_layout(cell, i),
                None => {
                    app.status = "Select a box in the layout first, or drag the file onto a box.".into();
                }
            }
        } else {
            app.pick_files(&ctx, Pick::Click(i));
        }
    }
    if !app.selected_files.is_empty() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.pick_files(&ctx, Pick::Clear);
    }

    ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
        let b = crate::icons::button(Icon::Trash, egui::RichText::new("Remove all").size(12.0), theme::TEXT_DIM)
            .fill(Color32::TRANSPARENT);
        if ui
            .add(b)
            .on_hover_text("Close every file. Loops already made stay in Results.")
            .clicked()
        {
            app.remove_all_files();
        }
        // Layout of several files.
        if app.files.len() >= 2 && !app.layout_open {
            ui.horizontal(|ui| {
                let n = app.layout_candidates().len();
                let words = if app.selected_files.is_empty() { format!("Lay out all {n} files") } else { format!("Lay out {n} files") };
                if ui
                    .add(crate::icons::button(Icon::Image, egui::RichText::new(words).size(12.0), theme::TEXT))
                    .on_hover_text(
                        "Place finished photos together on one picture. Uses the open file and the selected \
                         ones (Cmd/Ctrl-click), or all files when none is selected.",
                    )
                    .clicked()
                {
                    app.new_layout();
                }
                if app.layout.is_some() && ui.small_button("Open layout").on_hover_text("Back to the layout you made").clicked() {
                    app.open_layout();
                }
            });
        }
        // Above Remove all: how many files are picked for Apply and Export.
        if !app.selected_files.is_empty() {
            ui.horizontal(|ui| {
                let n = app.selected_files.len() + 1;
                ui.label(
                    egui::RichText::new(format!("{n} selected"))
                        .size(12.0)
                        .color(theme::ACCENT),
                )
                .on_hover_text(
                    "The shown file is the one picked last. Apply copies its edits to the other selected files; \
                     Export saves them all. Cmd/Ctrl+A picks every file, Shift+Up/Down grows or shrinks the range.",
                );
                if ui.small_button("Clear").on_hover_text("Keep only the shown file (Esc)").clicked() {
                    let ctx = ui.ctx().clone();
                    app.pick_files(&ctx, crate::file_selection::Pick::Clear);
                }
            });
        }
    });
}

/// While a row is dragged: a line in the gap it would go to, and on release
/// the move (from, gap). Dropped outside the list, nothing moves.
fn drop_line(ui: &mut egui::Ui, rows: &[Rect]) -> Option<(usize, usize)> {
    let from = egui::DragAndDrop::payload::<FileMove>(ui.ctx())?.0;
    let p = ui.ctx().pointer_latest_pos()?;
    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    let list = ui.clip_rect();
    if !list.expand2(Vec2::new(0.0, 30.0)).contains(p) || rows.is_empty() {
        return None;
    }
    let slot = crate::file_order::slot_at(rows, p.y);
    let y = if slot == rows.len() { rows[slot - 1].bottom() + 1.0 } else { rows[slot].top() - 1.0 };
    let (l, r) = (rows[0].left() + 4.0, rows[0].right() - 4.0);
    // Only a gap where the file would really move gets the line.
    let changes = crate::file_order::new_place(from, slot) != from;
    if changes {
        ui.painter().line_segment([Pos2::new(l, y), Pos2::new(r, y)], Stroke::new(2.5, theme::ACCENT));
        ui.painter().circle_filled(Pos2::new(l, y), 4.0, theme::ACCENT);
    }
    if ui.input(|i| i.pointer.any_released()) {
        egui::DragAndDrop::clear_payload(ui.ctx());
        return changes.then_some((from, slot));
    }
    None
}

/// One row: thumbnail, name, details and a remove button.
/// Returns (row clicked, remove clicked, where the row is).
fn file_row(app: &StudioApp, ui: &mut egui::Ui, i: usize, active: bool) -> (bool, bool, Rect) {
    let entry = &app.files[i];
    // The shown file is part of a selection of several too.
    let picked = app.selected_files.contains(&i) || (active && !app.selected_files.is_empty());
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 62.0), Sense::click_and_drag());
    if active && app.files_scroll {
        resp.scroll_to_me(None);
    }
    if resp.drag_started() {
        if app.layout_open {
            // In the layout, files are dragged onto a box.
            egui::DragAndDrop::set_payload(ui.ctx(), crate::layout_view::FileDrag(i));
        } else {
            egui::DragAndDrop::set_payload(ui.ctx(), FileMove(i));
        }
    }
    let dragged = egui::DragAndDrop::payload::<FileMove>(ui.ctx()).is_some_and(|p| p.0 == i);
    let resp = resp.on_hover_text(
        "Click to open. Drag to put it in another place in the list. Cmd-click (Ctrl-click) to select several files, \
         Up/Down for the next or previous file, Shift-click or Shift+Up/Down for a range, Cmd/Ctrl+A for all. \
         The file picked last is shown; Apply copies its edits to the other selected files, and Export saves them all.",
    );
    let hovered = resp.hovered();
    let painter = ui.painter();
    let fill = if dragged {
        Color32::from_rgb(24, 24, 30)
    } else if active {
        theme::ACCENT_SOFT
    } else if picked {
        Color32::from_rgb(30, 40, 62)
    } else if hovered {
        Color32::from_rgb(36, 36, 45)
    } else {
        theme::PANEL_RAISED
    };
    painter.rect_filled(rect, CornerRadius::same(10), fill);
    painter.rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(if picked { 1.5 } else { 1.0 }, if active || picked { theme::ACCENT } else { theme::BORDER }),
        egui::StrokeKind::Inside,
    );

    // Thumbnail, fitted into a 64x46 box.
    let [tw, th] = entry.thumb.size();
    let box_size = Vec2::new(64.0, 46.0);
    let s = (box_size.x / tw as f32).min(box_size.y / th as f32);
    let thumb_box = Rect::from_min_size(rect.min + Vec2::new(8.0, 8.0), box_size);
    let thumb_rect = Rect::from_center_size(thumb_box.center(), Vec2::new(tw as f32 * s, th as f32 * s));
    painter.rect_filled(thumb_box, CornerRadius::same(6), theme::BG);
    painter.image(
        entry.thumb.id(),
        thumb_rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    if picked {
        // Check mark on the thumbnail of a selected file.
        let c = thumb_box.left_top() + Vec2::new(9.0, 9.0);
        painter.circle_filled(c, 7.5, theme::ACCENT);
        painter.line_segment([c + Vec2::new(-3.5, 0.0), c + Vec2::new(-1.0, 2.5)], Stroke::new(1.6, Color32::WHITE));
        painter.line_segment([c + Vec2::new(-1.0, 2.5), c + Vec2::new(3.5, -2.5)], Stroke::new(1.6, Color32::WHITE));
    }
    if entry.is_video {
        let badge = Rect::from_min_size(thumb_box.left_bottom() + Vec2::new(3.0, -17.0), Vec2::splat(14.0));
        painter.rect_filled(badge.expand(1.0), CornerRadius::same(3), Color32::from_black_alpha(170));
        egui::Image::new(Icon::Film.source())
            .tint(Color32::WHITE)
            .paint_at(ui, badge);
    }

    // Text.
    let text_x = thumb_box.right() + 8.0;
    let text_w = rect.right() - 34.0 - text_x;
    let name_color = if active { Color32::WHITE } else { theme::TEXT };
    line(painter, Pos2::new(text_x, rect.top() + 16.0), &entry.name, 13.0, name_color, text_w);
    line(painter, Pos2::new(text_x, rect.top() + 32.0), &entry.detail, 10.5, theme::TEXT_DIM, text_w);
    let scene = if active { app.scene.as_ref() } else { entry.scene.as_ref() };
    if let Some(sc) = scene {
        let mut edits = format!("Area {:.0}%", sc.mask_coverage() * 100.0);
        if !sc.is_video() {
            edits.push_str(&format!(" · {} arrows", sc.arrows.len()));
        }
        line(painter, Pos2::new(text_x, rect.top() + 47.0), &edits, 10.5, theme::TEXT_DIM, text_w);
    }

    // Remove button, drawn over the row so it takes its own clicks.
    let btn_rect = Rect::from_center_size(Pos2::new(rect.right() - 18.0, rect.center().y), Vec2::splat(26.0));
    let show_btn = hovered || active || ui.rect_contains_pointer(btn_rect);
    let mut removed = false;
    if show_btn {
        let btn = egui::Button::image(Icon::Trash.image(15.0, theme::TEXT_DIM))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(6));
        let r = theme::overlay(ui, btn_rect, btn)
            .on_hover_text("Remove this file (loops already made stay in Results)");
        removed = r.clicked();
    }
    let mut menu_remove = false;
    resp.context_menu(|ui| {
        if ui.button("Remove").clicked() {
            menu_remove = true;
            ui.close();
        }
    });
    ui.add_space(2.0);
    (resp.clicked() && !removed, removed || menu_remove, rect)
}

/// One line of text, vertically centered on `pos`, cut with "…" at `width`.
fn line(painter: &egui::Painter, pos: Pos2, text: &str, size: f32, color: Color32, width: f32) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), FontId::proportional(size), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(10.0));
    let galley = painter.layout_job(job);
    let top_left = Pos2::new(pos.x, pos.y - galley.size().y / 2.0);
    painter.galley(top_left, galley, color);
}
