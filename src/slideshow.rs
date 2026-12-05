//! A GIF made of the selected photos, one after the other, each shown for
//! the same time and each with its own edits. The GIF repeats forever.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::channel;

use image::RgbaImage;

use crate::app::{StudioApp, Task, TaskKind, TaskResult};
use crate::export::Format;
use crate::render::Progress;
use crate::still_export::StillJob;

/// Shortest and longest time a photo can be shown, in seconds (GIF players
/// show shorter times than 0.02 s much slower).
pub const SECONDS: std::ops::RangeInclusive<f32> = 0.02..=10.0;

pub struct Slideshow {
    /// One finished photo each (their targets are not used).
    pub photos: Vec<StillJob>,
    pub seconds: f32,
    pub target: PathBuf,
}

impl Slideshow {
    /// Write the GIF. Every photo is fitted, centred, into the size of the
    /// first one; the space around a photo of another shape is black.
    pub fn run(self, progress: &Progress) -> Result<PathBuf, String> {
        use image::codecs::gif::{GifEncoder, Repeat};
        let file = std::fs::File::create(&self.target).map_err(|e| e.to_string())?;
        let mut enc = GifEncoder::new_with_speed(std::io::BufWriter::new(file), 10);
        enc.set_repeat(Repeat::Infinite).map_err(|e| e.to_string())?;
        let ms = (self.seconds.clamp(*SECONDS.start(), *SECONDS.end()) * 1000.0).round() as u32;
        let delay = image::Delay::from_numer_denom_ms(ms, 1);
        let mut canvas = None;
        let n = self.photos.len();
        for (i, job) in self.photos.iter().enumerate() {
            if progress.cancel.load(Ordering::Relaxed) {
                drop(enc);
                let _ = std::fs::remove_file(&self.target);
                return Err("Canceled".into());
            }
            let img = job.render();
            let size = *canvas.get_or_insert(img.dimensions());
            let frame = if img.dimensions() == size { img } else { fit_onto(&img, size) };
            enc.encode_frame(image::Frame::from_parts(frame, 0, 0, delay)).map_err(|e| e.to_string())?;
            progress.permille.store(((i + 1) * 1000 / n.max(1)) as u32, Ordering::Relaxed);
        }
        Ok(self.target)
    }
}

/// `img` scaled to fit inside `size`, centred on black.
fn fit_onto(img: &RgbaImage, (w, h): (u32, u32)) -> RgbaImage {
    let k = (w as f32 / img.width() as f32).min(h as f32 / img.height() as f32);
    let (iw, ih) = (((img.width() as f32 * k).round() as u32).clamp(1, w), ((img.height() as f32 * k).round() as u32).clamp(1, h));
    let scaled = image::imageops::resize(img, iw, ih, image::imageops::FilterType::Lanczos3);
    let mut out = RgbaImage::from_pixel(w, h, image::Rgba([0, 0, 0, 255]));
    image::imageops::overlay(&mut out, &scaled, ((w - iw) / 2) as i64, ((h - ih) / 2) as i64);
    out
}

impl StudioApp {
    /// The photos of a slideshow GIF (the open one and those selected in
    /// Files, in Files order), when GIF is chosen and at least two are selected.
    pub fn slideshow_ids(&self) -> Option<Vec<u64>> {
        (self.export_format == Format::Gif).then(|| self.selected_photo_ids()).flatten().filter(|ids| ids.len() >= 2)
    }

    /// Does Export save a slideshow GIF now?
    pub fn saves_slideshow(&self) -> bool {
        self.slideshow && self.slideshow_ids().is_some()
    }

    /// Ask where, then save the slideshow GIF.
    pub fn export_slideshow(&mut self) {
        let Some(target) = rfd::FileDialog::new()
            .set_title("Save slideshow GIF")
            .set_file_name("slideshow.gif")
            .add_filter(Format::Gif.label(), &["gif"])
            .save_file()
        else {
            return;
        };
        self.save_slideshow(target);
    }

    /// Save the slideshow GIF to `target` in the background.
    pub fn save_slideshow(&mut self, target: PathBuf) {
        let Some(ids) = self.slideshow_ids() else { return };
        let photos: Vec<StillJob> = ids
            .into_iter()
            .filter_map(|id| self.scene_and_edits(id))
            .map(|(scene, edits)| StillJob {
                full: scene.full.clone(),
                crop: scene.crop,
                edits,
                size: self.export_size,
                format: Format::Png,
                target: PathBuf::new(),
                metadata: None,
            })
            .collect();
        let n = photos.len();
        let job = Slideshow { photos, seconds: self.slide_seconds, target };
        let progress = Arc::new(Progress::new());
        let p = progress.clone();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(TaskResult::Saved(job.run(&p)));
        });
        self.status = format!("Making a GIF of {}…", crate::batch_export::photos(n));
        self.task = Some(Task { progress, rx, kind: TaskKind::Export, label: "Saving GIF".into() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::AnimationDecoder;

    fn photo(w: u32, h: u32, grey: u8) -> StillJob {
        StillJob {
            full: Arc::new(RgbaImage::from_pixel(w, h, image::Rgba([grey, grey, grey, 255]))),
            crop: crate::crop::CropRect::FULL,
            edits: Default::default(),
            size: crate::export_size::ExportSize::ORIGINAL,
            format: Format::Png,
            target: PathBuf::new(),
            metadata: None,
        }
    }

    #[test]
    fn each_photo_is_one_frame_shown_for_the_chosen_time() {
        let path = std::env::temp_dir().join(format!("animagraph_slideshow_{}.gif", std::process::id()));
        let show = Slideshow { photos: vec![photo(60, 40, 40), photo(60, 40, 200), photo(20, 40, 120)], seconds: 0.1, target: path.clone() };
        show.run(&Progress::new()).unwrap();
        let file = std::io::BufReader::new(std::fs::File::open(&path).unwrap());
        let frames = image::codecs::gif::GifDecoder::new(file).unwrap().into_frames().collect_frames().unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(frames.len(), 3);
        for f in &frames {
            assert_eq!(f.delay().numer_denom_ms(), (100, 1));
            assert_eq!(f.buffer().dimensions(), (60, 40));
        }
        // The tall third photo is fitted in the middle, black at the sides.
        let third = frames[2].buffer();
        assert!(third.get_pixel(30, 20)[0] > 100 && third.get_pixel(2, 20)[0] < 10);
    }
}
