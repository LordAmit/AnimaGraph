//! Instagram carousel: one wide photo cut into slides that sit side by side,
//! so swiping through the post pans across the picture. The finished photo
//! (crop, edits, caption and border) is trimmed in the middle to the
//! carousel's shape, then cut into equal slides at Instagram's sizes.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::channel;

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use image::RgbaImage;

use crate::app::{StudioApp, Task, TaskKind, TaskResult};
use crate::export::Format;
use crate::render::Progress;
use crate::still_export::{StillJob, unique_target};

/// Shape of each slide, with Instagram's size for it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slide {
    Portrait45,
    Square,
    Portrait34,
}

impl Slide {
    pub const ALL: [Slide; 3] = [Slide::Portrait45, Slide::Square, Slide::Portrait34];

    pub fn label(self) -> &'static str {
        match self {
            Slide::Portrait45 => "4:5",
            Slide::Square => "1:1",
            Slide::Portrait34 => "3:4",
        }
    }

    /// Instagram's size in pixels.
    pub fn size(self) -> (u32, u32) {
        match self {
            Slide::Portrait45 => (1080, 1350),
            Slide::Square => (1080, 1080),
            Slide::Portrait34 => (1080, 1440),
        }
    }
}

pub const SLIDES: std::ops::RangeInclusive<u32> = 2..=10;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Carousel {
    pub slides: u32,
    pub slide: Slide,
}

impl Default for Carousel {
    fn default() -> Self {
        Self { slides: 2, slide: Slide::Portrait45 }
    }
}

impl Carousel {
    /// Width ÷ height of all the slides side by side.
    pub fn ratio(&self) -> f32 {
        let (w, h) = self.slide.size();
        self.slides as f32 * w as f32 / h as f32
    }

    /// The part of a `w` x `h` picture that is kept: x, y, width, height.
    pub fn kept(&self, w: u32, h: u32) -> [u32; 4] {
        let r = self.ratio();
        if w as f32 / h as f32 > r {
            let kw = ((h as f32 * r).round() as u32).clamp(1, w);
            [(w - kw) / 2, 0, kw, h]
        } else {
            let kh = ((w as f32 / r).round() as u32).clamp(1, h);
            [0, (h - kh) / 2, w, kh]
        }
    }

    /// Size of each slide: Instagram's, or smaller for a small picture
    /// (pictures are not enlarged).
    pub fn slide_size(&self, w: u32, h: u32) -> (u32, u32) {
        let [_, _, kw, _] = self.kept(w, h);
        let (sw, sh) = self.slide.size();
        let each = (kw / self.slides).clamp(1, sw);
        (each, ((each as f32 * sh as f32 / sw as f32).round() as u32).max(1))
    }

    /// The finished picture cut into slides, left to right.
    pub fn split(&self, img: &RgbaImage) -> Vec<RgbaImage> {
        let [x, y, kw, kh] = self.kept(img.width(), img.height());
        let kept = image::imageops::crop_imm(img, x, y, kw, kh).to_image();
        let (sw, sh) = self.slide_size(img.width(), img.height());
        let strip = image::imageops::resize(&kept, sw * self.slides, sh, image::imageops::FilterType::Lanczos3);
        (0..self.slides).map(|i| image::imageops::crop_imm(&strip, i * sw, 0, sw, sh).to_image()).collect()
    }
}

/// The largest centred crop whose finished picture (with `border`) has the
/// proportions `ratio`. The border grows with the crop, so the crop's own
/// proportions are found step by step.
pub fn crop_with_border(ratio: f32, w: u32, h: u32, border: &crate::border::Border) -> crate::crop::CropRect {
    let finished = |r: f32| {
        let c = crate::crop::CropRect::largest(r, [0.5, 0.5], w, h);
        let [_, _, cw, ch] = c.pixels(w, h);
        let [ow, oh, _, _] = border.layout(cw as f32, ch as f32);
        (c, ow / oh)
    };
    let (mut lo, mut hi) = (ratio / 8.0, ratio * 8.0);
    for _ in 0..60 {
        let mid = (lo * hi).sqrt();
        if finished(mid).1 < ratio {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    finished((lo * hi).sqrt()).0
}

/// Write the slides as `name_1`, `name_2`… next to `target`, never over an
/// existing file. Returns the first one.
fn save_slides(slides: &[RgbaImage], format: Format, target: &Path) -> Result<PathBuf, String> {
    let folder = target.parent().unwrap_or(Path::new("."));
    let stem = target.file_stem().map_or("carousel".into(), |s| s.to_string_lossy().into_owned());
    let ext = format.extension().unwrap_or("jpg");
    let mut taken = HashSet::new();
    let mut first = None;
    for (i, s) in slides.iter().enumerate() {
        let path = unique_target(folder, &format!("{stem}_{}", i + 1), ext, &taken);
        crate::export::save_still(format, s, &path)?;
        taken.insert(path.clone());
        first.get_or_insert(path);
    }
    first.ok_or_else(|| "Nothing to save.".into())
}

impl StudioApp {
    /// Does Export cut the open photo into carousel slides now?
    pub fn saves_carousel(&self) -> bool {
        self.carousel_on && self.export_format.is_still() && self.scene.is_some()
    }

    /// Set the crop (largest, centred) so that the finished photo, border
    /// included, has the carousel's proportions and nothing is trimmed.
    pub fn crop_for_carousel(&mut self) {
        let ratio = self.carousel.ratio();
        let border = self.border;
        let Some(s) = &mut self.scene else { return };
        s.checkpoint();
        s.aspect = crate::crop::Aspect::Free;
        let rect = crop_with_border(ratio, s.full.width(), s.full.height(), &border);
        self.set_crop(rect);
        self.pick_tool(crate::app::Tool::Crop);
    }

    /// Ask for a name, then save the slides.
    pub fn export_carousel(&mut self) {
        let Some(scene) = &self.scene else { return };
        let format = self.export_format;
        let ext = format.extension().unwrap_or("jpg");
        let base = scene.name.rsplit_once('.').map_or(scene.name.as_str(), |(a, _)| a);
        let Some(target) = rfd::FileDialog::new()
            .set_title("Save carousel slides (a number is added to each)")
            .set_file_name(format!("{base}_carousel.{ext}"))
            .save_file()
        else {
            return;
        };
        self.save_carousel(target);
    }

    pub fn save_carousel(&mut self, target: PathBuf) {
        let Some(id) = self.scene.as_ref().map(|s| s.id) else { return };
        let Some((scene, edits)) = self.scene_and_edits(id) else { return };
        let format = self.export_format;
        let job = StillJob {
            full: scene.full.clone(),
            crop: scene.crop,
            edits,
            size: crate::export_size::ExportSize::ORIGINAL,
            format,
            target: PathBuf::new(),
        };
        let carousel = self.carousel;
        let progress = Arc::new(Progress::new());
        let p = progress.clone();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let slides = carousel.split(&job.render());
            p.permille.store(500, Ordering::Relaxed);
            let _ = tx.send(TaskResult::Saved(save_slides(&slides, format, &target)));
        });
        self.status = format!("Saving {} carousel slides…", carousel.slides);
        self.task = Some(Task { progress, rx, kind: TaskKind::Export, label: "Saving slides".into() });
    }
}

/// On the canvas: dim what the carousel leaves out and mark where the
/// slides are cut. `out` is the finished picture on screen, `size` its pixels.
pub fn draw_guide(painter: &egui::Painter, out: Rect, size: (f32, f32), c: &Carousel) {
    let (w, h) = (size.0.max(1.0).round() as u32, size.1.max(1.0).round() as u32);
    let [x, y, kw, kh] = c.kept(w, h);
    let k = out.width() / w as f32;
    let kept = Rect::from_min_size(out.min + Vec2::new(x as f32, y as f32) * k, Vec2::new(kw as f32, kh as f32) * k);
    let shade = Color32::from_black_alpha(150);
    for r in [
        Rect::from_min_max(out.min, Pos2::new(kept.left(), out.bottom())),
        Rect::from_min_max(Pos2::new(kept.right(), out.top()), out.max),
        Rect::from_min_max(Pos2::new(kept.left(), out.top()), Pos2::new(kept.right(), kept.top())),
        Rect::from_min_max(Pos2::new(kept.left(), kept.bottom()), Pos2::new(kept.right(), out.bottom())),
    ] {
        if r.width() > 0.5 && r.height() > 0.5 {
            painter.rect_filled(r, 0.0, shade);
        }
    }
    let step = kept.width() / c.slides as f32;
    for i in 1..c.slides {
        let x = kept.left() + step * i as f32;
        let line = [Pos2::new(x, kept.top()), Pos2::new(x, kept.bottom())];
        painter.add(egui::Shape::dashed_line(&line, Stroke::new(3.0, Color32::from_black_alpha(120)), 8.0, 6.0));
        painter.add(egui::Shape::dashed_line(&line, Stroke::new(1.5, Color32::WHITE), 8.0, 6.0));
    }
    for i in 0..c.slides {
        let at = Pos2::new(kept.left() + step * (i as f32 + 0.5), kept.top() + 16.0);
        painter.circle_filled(at, 10.0, Color32::from_black_alpha(160));
        painter.text(at, egui::Align2::CENTER_CENTER, (i + 1).to_string(), egui::FontId::proportional(12.0), Color32::WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_photo_becomes_slides_at_instagram_size_that_join_up() {
        let c = Carousel::default();
        // 3000 x 1500 is wider than two 4:5 slides (1.6): the sides are trimmed.
        let mut img = RgbaImage::new(3000, 1500);
        for (x, _, p) in img.enumerate_pixels_mut() {
            *p = image::Rgba([(x * 255 / 2999) as u8, 0, 0, 255]);
        }
        assert_eq!(c.kept(3000, 1500), [300, 0, 2400, 1500]);
        let slides = c.split(&img);
        assert_eq!(slides.len(), 2);
        assert!(slides.iter().all(|s| s.dimensions() == (1080, 1350)));
        // The right edge of slide 1 meets the left edge of slide 2.
        let (a, b) = (slides[0].get_pixel(1079, 600)[0] as i32, slides[1].get_pixel(0, 600)[0] as i32);
        assert!((a - b).abs() <= 2, "{a} {b}");
        // The trimmed sides are gone: the first slide starts at the 10% grey.
        assert!((slides[0].get_pixel(0, 600)[0] as i32 - 25).abs() <= 3);
    }

    #[test]
    fn a_tall_photo_is_trimmed_top_and_bottom_and_small_photos_are_not_enlarged() {
        let c = Carousel { slides: 3, slide: Slide::Square };
        assert_eq!(c.kept(900, 600), [0, 150, 900, 300]);
        assert_eq!(c.slide_size(900, 600), (300, 300));
        assert_eq!(c.split(&RgbaImage::new(900, 600)).len(), 3);
    }

    #[test]
    fn crop_to_fit_leaves_room_for_the_border() {
        use crate::border::Border;
        let c = Carousel::default();
        for border in [
            Border::default(),
            Border { enabled: true, size: 0.01, ..Border::default() },
            Border { enabled: true, size: 0.05, sides: [true, false, true, false], ..Border::default() },
        ] {
            let crop = crop_with_border(c.ratio(), 4000, 3000, &border);
            let [_, _, cw, ch] = crop.pixels(4000, 3000);
            let [ow, oh, _, _] = border.layout(cw as f32, ch as f32);
            // At most the pixels lost to rounding are trimmed by the carousel.
            let [_, _, kw, kh] = c.kept(ow.round() as u32, oh.round() as u32);
            assert!(ow.round() as u32 - kw <= 2 && oh.round() as u32 - kh <= 2, "{border:?}: {ow}x{oh} kept {kw}x{kh}");
        }
    }

    #[test]
    fn slides_are_saved_with_numbers_and_never_over_a_file() {
        let dir = std::env::temp_dir().join(format!("animagraph_carousel_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("pic_1.png"), b"x").unwrap();
        let slides = vec![RgbaImage::new(4, 5), RgbaImage::new(4, 5)];
        let first = save_slides(&slides, Format::Png, &dir.join("pic.png")).unwrap();
        assert_eq!(first, dir.join("pic_1 2.png"));
        assert!(dir.join("pic_2.png").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
