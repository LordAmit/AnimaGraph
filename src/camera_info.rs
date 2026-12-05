//! Camera information drawn on the picture or in its border: a row of small
//! boxes (value on top, a short label under it) or one line of text. It has
//! its own font, size, colours and place, apart from the caption.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use image::RgbaImage;

use crate::caption::{Align, Place};
use crate::exif::{Exif, Field};
use crate::fonts::FontEntry;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Style {
    /// One box per value, a short label under each value.
    Boxes,
    /// All values on one line.
    Line,
}

/// One value to draw: as a box (value and label) and as text on a line.
#[derive(Clone, PartialEq, Debug)]
pub struct Item {
    pub value: String,
    pub label: &'static str,
    pub line: String,
}

#[derive(Clone, PartialEq, Debug)]
pub struct CameraInfo {
    pub show: bool,
    /// Which values, one switch per `exif::Field`.
    pub fields: [bool; 7],
    pub style: Style,
    pub font: FontEntry,
    /// Letter height as a fraction of the finished picture's longest side.
    pub size: f32,
    pub color: [u8; 3],
    pub place: Place,
    pub align: Align,
    /// Moved right and down, as fractions of the longest side.
    pub offset: [f32; 2],
    pub box_fill: [u8; 3],
    pub box_outline: [u8; 3],
    /// Outline thickness as a fraction of the longest side.
    pub outline: f32,
    /// Corner rounding as a fraction of the box height (0.5 is fully round).
    pub corners: f32,
    /// Space inside a box on each side, in letter heights.
    pub padding: f32,
    /// Space between boxes as a fraction of the longest side.
    pub gap: f32,
    pub labels: bool,
    /// Text for the camera and lens; {make}, {model}, {camera} and {lens}
    /// are replaced by the photo's values.
    pub camera_text: String,
    pub lens_text: String,
    /// The values for the photo it is drawn on (filled in by the app).
    pub items: Vec<Item>,
}

pub const DEFAULT_SIZE: f32 = 0.012;

impl Default for CameraInfo {
    fn default() -> Self {
        Self {
            show: false,
            fields: [false, false, true, true, true, true, false],
            style: Style::Boxes,
            font: FontEntry::builtin(),
            size: DEFAULT_SIZE,
            color: [30, 41, 59],
            place: Place::Bottom,
            align: Align::Center,
            offset: [0.0, 0.0],
            box_fill: [255, 255, 255],
            box_outline: [226, 232, 240],
            outline: 0.001,
            corners: 0.2,
            padding: 0.8,
            gap: 0.01,
            labels: true,
            camera_text: "{camera}".into(),
            lens_text: "{lens}".into(),
            items: Vec::new(),
        }
    }
}

/// Text with {make}, {model}, {camera} and {lens} replaced.
fn fill(template: &str, e: &Exif) -> String {
    let get = |v: Option<String>| v.unwrap_or_default();
    template
        .replace("{make}", &get(e.make.clone()))
        .replace("{model}", &get(e.model.clone()))
        .replace("{camera}", &get(e.text(Field::Camera)))
        .replace("{lens}", &get(e.lens.clone()))
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

impl CameraInfo {
    /// Whether anything is drawn.
    pub fn visible(&self) -> bool {
        self.show && !self.items.is_empty()
    }

    /// The values of `exif` that are switched on, in order.
    pub fn items_for(&self, exif: Option<&Exif>) -> Vec<Item> {
        let Some(e) = exif else { return Vec::new() };
        let mut out = Vec::new();
        for (f, on) in Field::ALL.iter().zip(self.fields) {
            if !on {
                continue;
            }
            let Some(line) = e.text(*f) else { continue };
            let (value, label) = match f {
                Field::Camera => (fill(&self.camera_text, e), "CAMERA"),
                Field::Lens => (fill(&self.lens_text, e), "LENS"),
                Field::FocalLength => {
                    let mm = e.focal_mm.unwrap_or(0.0);
                    (crate::slider::text((mm * 10.0).round() as f64 / 10.0), "mm")
                }
                Field::Aperture => (line.trim_start_matches("f/").to_string(), "F"),
                Field::Shutter => (line.trim_end_matches('s').to_string(), "S"),
                Field::Iso => (line.trim_start_matches("ISO ").to_string(), "ISO"),
                Field::Date => (line.clone(), "DATE"),
            };
            if value.is_empty() {
                continue;
            }
            let line = match f {
                Field::Camera | Field::Lens => value.clone(),
                _ => line,
            };
            out.push(Item { value, label, line });
        }
        out
    }

    /// Where the block goes on a finished picture `ow` x `oh` with the photo
    /// at `photo`: x, y, width, height. `None` when nothing is drawn.
    pub fn block(&self, ow: f32, oh: f32, photo: [f32; 4]) -> Option<[f32; 4]> {
        if !self.visible() {
            return None;
        }
        let bytes = crate::fonts::font_bytes(&self.font)?;
        let font = FontRef::try_from_slice(&bytes).ok()?;
        let l = self.layout(&font, ow, oh, photo);
        Some([l.x0, l.top, l.block_w, l.block_h])
    }

    fn layout(&self, font: &FontRef, ow: f32, oh: f32, photo: [f32; 4]) -> Layout {
        let base = ow.max(oh);
        let px = (self.size * base).max(4.0);
        let small = px * 0.6;

        // Sizes of what is drawn.
        let boxes = self.style == Style::Boxes;
        let pad = self.padding.max(0.0) * px;
        let box_h = if self.labels { px * 2.0 } else { px * 1.5 };
        let gap = self.gap.max(0.0) * base;
        let line = self.items.iter().map(|i| i.line.as_str()).collect::<Vec<_>>().join("  ·  ");
        let widths: Vec<f32> = self
            .items
            .iter()
            .map(|i| {
                let v = width(font, px, &i.value);
                let l = if self.labels { width(font, small, i.label) } else { 0.0 };
                v.max(l) + 2.0 * pad
            })
            .collect();
        let (block_w, block_h) = if boxes {
            (widths.iter().sum::<f32>() + gap * (widths.len().saturating_sub(1)) as f32, box_h)
        } else {
            (width(font, px, &line), px * 1.3)
        };

        // Where: in a border strip that is deep enough, otherwise just
        // inside the photo; then moved by the offsets.
        let [x, y, w, h] = photo;
        let margin = px;
        let left = if x >= margin { x } else { margin };
        let right = if ow - (x + w) >= margin { x + w } else { ow - margin };
        let x0 = match self.align {
            Align::Left => left,
            Align::Center => (ow - block_w) / 2.0,
            Align::Right => right - block_w,
        };
        let below = oh - (y + h);
        let cy = match self.place {
            Place::Top if y >= block_h * 1.2 => y / 2.0,
            Place::Top => y + margin + block_h / 2.0,
            Place::Middle => y + h / 2.0,
            Place::Bottom if below >= block_h * 1.2 => oh - below / 2.0,
            Place::Bottom => y + h - margin - block_h / 2.0,
        };
        let x0 = x0 + self.offset[0] * base;
        let top = cy - block_h / 2.0 + self.offset[1] * base;
        Layout { base, px, small, boxes, box_h, gap, widths, line, x0, top, block_w, block_h }
    }

    /// Draw onto `out` (the finished picture, border included), where the
    /// photo itself sits at `photo` (x, y, width, height).
    pub fn draw(&self, out: &mut RgbaImage, photo: [f32; 4]) {
        if !self.visible() {
            return;
        }
        let Some(bytes) = crate::fonts::font_bytes(&self.font) else { return };
        let Ok(font) = FontRef::try_from_slice(&bytes) else { return };
        let (ow, oh) = (out.width() as f32, out.height() as f32);
        let Layout { base, px, small, boxes, box_h, gap, widths, line, x0, top, block_h, .. } = self.layout(&font, ow, oh, photo);

        let ink = self.color;
        if boxes {
            let mut bx = x0;
            let radius = self.corners.clamp(0.0, 0.5) * box_h;
            let stroke = self.outline.max(0.0) * base;
            for (item, bw) in self.items.iter().zip(&widths) {
                rounded_box(out, [bx, top, *bw, box_h], radius, self.box_fill, self.box_outline, stroke);
                let mid = bx + bw / 2.0;
                if self.labels {
                    // Value above the middle, label below it.
                    let vb = top + box_h * 0.52;
                    text(out, &font, px, &item.value, mid - width(&font, px, &item.value) / 2.0, vb, ink, 1.0);
                    let lb = top + box_h * 0.86;
                    text(out, &font, small, item.label, mid - width(&font, small, item.label) / 2.0, lb, ink, 0.67);
                } else {
                    let ascent = font.as_scaled(PxScale::from(px)).ascent();
                    let vb = top + (box_h + ascent * 0.72) / 2.0;
                    text(out, &font, px, &item.value, mid - width(&font, px, &item.value) / 2.0, vb, ink, 1.0);
                }
                bx += bw + gap;
            }
        } else {
            let ascent = font.as_scaled(PxScale::from(px)).ascent();
            text(out, &font, px, &line, x0, top + (block_h + ascent * 0.72) / 2.0, ink, 1.0);
        }
    }
}

/// Sizes and place of the block on the picture.
struct Layout {
    base: f32,
    px: f32,
    small: f32,
    boxes: bool,
    box_h: f32,
    gap: f32,
    widths: Vec<f32>,
    line: String,
    x0: f32,
    top: f32,
    block_w: f32,
    block_h: f32,
}

/// Width of `s` at `px` letter height.
pub(crate) fn width(font: &FontRef, px: f32, s: &str) -> f32 {
    let scaled = font.as_scaled(PxScale::from(px));
    let mut w = 0.0;
    let mut prev = None;
    for ch in s.chars() {
        let id = font.glyph_id(ch);
        if let Some(p) = prev {
            w += scaled.kern(p, id);
        }
        w += scaled.h_advance(id);
        prev = Some(id);
    }
    w
}

/// Paint `color` over a pixel with coverage `a` (0..1).
pub(crate) fn paint(out: &mut RgbaImage, x: i64, y: i64, color: [u8; 3], a: f32) {
    if a <= 0.0 || x < 0 || y < 0 || x >= out.width() as i64 || y >= out.height() as i64 {
        return;
    }
    let p = out.get_pixel_mut(x as u32, y as u32);
    let da = p[3] as f32 / 255.0;
    let oa = a + da * (1.0 - a);
    if oa <= 0.0 {
        return;
    }
    for i in 0..3 {
        let v = (color[i] as f32 * a + p[i] as f32 * da * (1.0 - a)) / oa;
        p[i] = v.round().clamp(0.0, 255.0) as u8;
    }
    p[3] = (oa * 255.0).round() as u8;
}

/// Text with its baseline at `baseline`, starting at `x`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn text(out: &mut RgbaImage, font: &FontRef, px: f32, s: &str, x: f32, baseline: f32, color: [u8; 3], alpha: f32) {
    let scaled = font.as_scaled(PxScale::from(px));
    let mut pen = x;
    let mut prev = None;
    for ch in s.chars() {
        let id = font.glyph_id(ch);
        if let Some(p) = prev {
            pen += scaled.kern(p, id);
        }
        let glyph = id.with_scale_and_position(PxScale::from(px), point(pen, baseline));
        pen += scaled.h_advance(id);
        prev = Some(id);
        let Some(outline) = font.outline_glyph(glyph) else { continue };
        let b = outline.px_bounds();
        outline.draw(|gx, gy, c| paint(out, b.min.x as i64 + gx as i64, b.min.y as i64 + gy as i64, color, c * alpha));
    }
}

/// A filled box with rounded corners and an outline, smooth at the edges.
fn rounded_box(out: &mut RgbaImage, [x, y, w, h]: [f32; 4], r: f32, fill: [u8; 3], line: [u8; 3], stroke: f32) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let (x0, y0) = ((x - stroke - 1.0).floor() as i64, (y - stroke - 1.0).floor() as i64);
    let (x1, y1) = ((x + w + stroke + 1.0).ceil() as i64, (y + h + stroke + 1.0).ceil() as i64);
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    for py in y0..=y1 {
        for px in x0..=x1 {
            // Distance from the box edge (negative inside).
            let qx = ((px as f32 + 0.5 - cx).abs() - (w / 2.0 - r)).max(0.0);
            let qy = ((py as f32 + 0.5 - cy).abs() - (h / 2.0 - r)).max(0.0);
            let inner = ((px as f32 + 0.5 - cx).abs() - (w / 2.0 - r)).max((py as f32 + 0.5 - cy).abs() - (h / 2.0 - r)).min(0.0);
            let d = qx.hypot(qy) + inner - r;
            paint(out, px, py, fill, (0.5 - d).clamp(0.0, 1.0));
            if stroke > 0.0 {
                let band = (stroke / 2.0 + 0.5 - d.abs()).clamp(0.0, 1.0);
                paint(out, px, py, line, band);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sony() -> Exif {
        Exif {
            make: Some("SONY".into()),
            model: Some("ILCE-7M3".into()),
            lens: Some("FE 35mm F1.8".into()),
            focal_mm: Some(35.0),
            aperture: Some(1.8),
            seconds: Some(1.0 / 250.0),
            iso: Some(100),
            ..Exif::default()
        }
    }

    #[test]
    fn values_and_labels_follow_the_switches_and_templates() {
        let mut c = CameraInfo { fields: [true; 7], ..CameraInfo::default() };
        let items = c.items_for(Some(&sony()));
        let boxes: Vec<(&str, &str)> = items.iter().map(|i| (i.value.as_str(), i.label)).collect();
        assert_eq!(boxes, [("SONY ILCE-7M3", "CAMERA"), ("FE 35mm F1.8", "LENS"), ("35", "mm"), ("1.8", "F"), ("1/250", "S"), ("100", "ISO")]);
        assert_eq!(items[3].line, "f/1.8");
        c.camera_text = "Shot on {model}".into();
        assert_eq!(c.items_for(Some(&sony()))[0].value, "Shot on ILCE-7M3");
        assert!(CameraInfo::default().items_for(None).is_empty());
    }

    #[test]
    fn boxes_are_drawn_in_the_bottom_border_and_move_with_the_offset() {
        let mut c = CameraInfo { show: true, size: 0.03, ..CameraInfo::default() };
        c.items = c.items_for(Some(&sony()));
        // A 400 x 300 photo in a 400 x 400 picture: a 100 px strip below.
        let draw = |c: &CameraInfo| {
            let mut out = RgbaImage::new(400, 400);
            c.draw(&mut out, [0.0, 0.0, 400.0, 300.0]);
            out
        };
        let out = draw(&c);
        let drawn_rows: Vec<u32> = (0..400).filter(|y| (0..400).any(|x| out.get_pixel(x, *y)[3] > 0)).collect();
        assert!(!drawn_rows.is_empty() && drawn_rows.iter().all(|y| *y > 300), "inside the strip");
        let mid = (drawn_rows[0] + drawn_rows[drawn_rows.len() - 1]) / 2;
        assert!((mid as i32 - 350).abs() <= 3, "centred in the strip: {mid}");
        // Boxes are white with dark letters.
        let colours: Vec<[u8; 4]> = (0..400).map(|x| out.get_pixel(x, 350).0).filter(|p| p[3] == 255).collect();
        assert!(colours.iter().any(|p| p[0] == 255) && colours.iter().any(|p| p[0] < 120));
        // Moved up by 10% of the longest side: 40 px.
        let up = draw(&CameraInfo { offset: [0.0, -0.1], ..c.clone() });
        assert!((0..400).any(|x| up.get_pixel(x, 310)[3] > 0) && (0..400).all(|x| up.get_pixel(x, 385)[3] == 0));
    }

    #[test]
    fn without_a_border_it_sits_inside_the_photo() {
        let mut c = CameraInfo { show: true, style: Style::Line, align: Align::Left, place: Place::Top, ..CameraInfo::default() };
        c.items = c.items_for(Some(&sony()));
        let mut out = RgbaImage::new(500, 300);
        c.draw(&mut out, [0.0, 0.0, 500.0, 300.0]);
        let first_x = (0..500).find(|x| (0..300).any(|y| out.get_pixel(*x, y)[3] > 0)).unwrap();
        let first_y = (0..300).find(|y| (0..500).any(|x| out.get_pixel(x, *y)[3] > 0)).unwrap();
        assert!((5..20).contains(&first_x) && (5..20).contains(&first_y), "{first_x} {first_y}");
    }
}
