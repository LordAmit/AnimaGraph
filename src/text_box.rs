//! Text boxes placed anywhere on the photo, as many as wanted, each with
//! its own text, font, size and colour, and an optional box behind it.
//! The place is a fraction of the whole photo (the middle of the box), so
//! it stays on the same spot through crop and any saved size.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use image::RgbaImage;

use crate::caption::Align;
use crate::fonts::FontEntry;

#[derive(Clone, PartialEq, Debug)]
pub struct TextBox {
    /// Middle of the box, as fractions of the whole photo.
    pub at: [f32; 2],
    pub text: String,
    pub font: FontEntry,
    /// Letter height as a fraction of the finished picture's longest side.
    pub size: f32,
    pub color: [u8; 3],
    pub align: Align,
    pub shadow: bool,
    /// Grainy and patchy letters, like chalk on a board.
    pub chalk: bool,
    /// A box behind the text.
    pub background: bool,
    pub fill: [u8; 3],
    pub fill_opacity: f32,
    /// Space around the text inside the box, in letter heights.
    pub padding: f32,
    /// Corner rounding as a fraction of the box's shorter side (0.5 is fully round).
    pub corners: f32,
}

impl Default for TextBox {
    fn default() -> Self {
        Self {
            at: [0.5, 0.5],
            text: "Text".into(),
            font: FontEntry::builtin(),
            size: 0.03,
            color: [255, 255, 255],
            align: Align::Left,
            shadow: false,
            chalk: false,
            background: false,
            fill: [0, 0, 0],
            fill_opacity: 0.5,
            padding: 0.4,
            corners: 0.15,
        }
    }
}

impl TextBox {
    fn lines(&self) -> Vec<&str> {
        self.text.lines().collect()
    }

    /// Letter size, line height, line widths and the box (x, y, w, h) on a
    /// picture whose longest side is `base`, the middle at `centre`.
    fn layout(&self, font: &FontRef, base: f32, centre: [f32; 2]) -> (f32, f32, Vec<f32>, [f32; 4]) {
        let px = (self.size * base).max(4.0);
        let scaled = font.as_scaled(PxScale::from(px));
        let line_h = scaled.height() + scaled.line_gap();
        let widths: Vec<f32> = self.lines().iter().map(|l| crate::camera_info::width(font, px, l)).collect();
        let text_w = widths.iter().copied().fold(0.0, f32::max);
        let text_h = line_h * widths.len() as f32;
        let pad = if self.background { self.padding.max(0.0) * px } else { 0.0 };
        let (w, h) = (text_w + 2.0 * pad, text_h + 2.0 * pad);
        (px, line_h, widths, [centre[0] - w / 2.0, centre[1] - h / 2.0, w, h])
    }

    /// Where the box sits on `out` (x, y, width, height), `None` when empty.
    pub fn rect(&self, ow: f32, oh: f32, centre: [f32; 2]) -> Option<[f32; 4]> {
        if self.text.trim().is_empty() {
            return None;
        }
        let bytes = crate::fonts::font_bytes(&self.font)?;
        let font = FontRef::try_from_slice(&bytes).ok()?;
        Some(self.layout(&font, ow.max(oh), centre).3)
    }

    /// Draw onto `out` with its middle at `centre` (pixels of `out`).
    pub fn draw(&self, out: &mut RgbaImage, centre: [f32; 2]) {
        if self.text.trim().is_empty() {
            return;
        }
        let Some(bytes) = crate::fonts::font_bytes(&self.font) else { return };
        let Ok(font) = FontRef::try_from_slice(&bytes) else { return };
        let base = out.width().max(out.height()) as f32;
        let (px, line_h, widths, [x, y, w, h]) = self.layout(&font, base, centre);
        if self.background {
            let r = self.corners.clamp(0.0, 0.5) * w.min(h);
            fill_box(out, [x, y, w, h], r, self.fill, self.fill_opacity.clamp(0.0, 1.0));
        }
        let pad = if self.background { self.padding.max(0.0) * px } else { 0.0 };
        let ascent = font.as_scaled(PxScale::from(px)).ascent();
        let inner = w - 2.0 * pad;
        for (i, (line, lw)) in self.lines().iter().zip(&widths).enumerate() {
            let lx = x + pad + match self.align {
                Align::Left => 0.0,
                Align::Center => (inner - lw) / 2.0,
                Align::Right => inner - lw,
            };
            let baseline = y + pad + i as f32 * line_h + ascent;
            if self.shadow {
                let s = (px * 0.06).max(1.0);
                crate::camera_info::text(out, &font, px, line, lx + s, baseline + s, [0, 0, 0], 0.55);
            }
            if !self.chalk {
                crate::camera_info::text(out, &font, px, line, lx, baseline, self.color, 1.0);
            }
        }
        if self.chalk {
            self.draw_chalk(out, &font, px, line_h, &widths, [x, y, w, h], pad);
        }
    }

    /// The letters drawn apart, then put down with the chalk texture.
    #[allow(clippy::too_many_arguments)]
    fn draw_chalk(&self, out: &mut RgbaImage, font: &FontRef, px: f32, line_h: f32, widths: &[f32], [x, y, w, h]: [f32; 4], pad: f32) {
        let m = px;
        let (ox, oy) = ((x - m).floor(), (y - m).floor());
        let (lw, lh) = ((w + 2.0 * m).ceil().max(1.0) as u32, (h + 2.0 * m).ceil().max(1.0) as u32);
        let mut layer = RgbaImage::new(lw, lh);
        let ascent = font.as_scaled(PxScale::from(px)).ascent();
        let inner = w - 2.0 * pad;
        for (i, (line, w_line)) in self.lines().iter().zip(widths).enumerate() {
            let lx = x + pad + match self.align {
                Align::Left => 0.0,
                Align::Center => (inner - w_line) / 2.0,
                Align::Right => inner - w_line,
            };
            let baseline = y + pad + i as f32 * line_h + ascent;
            crate::camera_info::text(&mut layer, font, px, line, lx - ox, baseline - oy, self.color, 1.0);
        }
        // Letter strokes are about a tenth of the letter height thick.
        let stroke = (px * 0.12).max(1.5);
        for (lxp, lyp, p) in layer.enumerate_pixels() {
            if p[3] == 0 {
                continue;
            }
            let (gx, gy) = (ox as i64 + lxp as i64, oy as i64 + lyp as i64);
            let keep = crate::pointer::chalk_keep(gx as f32, gy as f32, stroke);
            crate::camera_info::paint(out, gx, gy, [p[0], p[1], p[2]], p[3] as f32 / 255.0 * keep);
        }
    }
}

/// A rounded box of `color` at `alpha`, smooth at the edges.
fn fill_box(out: &mut RgbaImage, [x, y, w, h]: [f32; 4], r: f32, color: [u8; 3], alpha: f32) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    for py in (y.floor() as i64 - 1)..=((y + h).ceil() as i64 + 1) {
        for px in (x.floor() as i64 - 1)..=((x + w).ceil() as i64 + 1) {
            let dx = (px as f32 + 0.5 - cx).abs() - (w / 2.0 - r);
            let dy = (py as f32 + 0.5 - cy).abs() - (h / 2.0 - r);
            let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r;
            crate::camera_info::paint(out, px, py, color, (0.5 - d).clamp(0.0, 1.0) * alpha);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(out: &RgbaImage) -> [u32; 4] {
        let mut b = [u32::MAX, u32::MAX, 0, 0];
        for (x, y, p) in out.enumerate_pixels() {
            if p[3] > 0 {
                b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
            }
        }
        b
    }

    #[test]
    fn the_text_is_centred_on_its_place_and_the_box_wraps_it() {
        let t = TextBox { text: "Hello\nthere".into(), size: 0.05, ..TextBox::default() };
        let mut out = RgbaImage::new(400, 300);
        t.draw(&mut out, [200.0, 150.0]);
        let [x0, y0, x1, y1] = drawn(&out);
        assert!(((x0 + x1) as i32 / 2 - 200).abs() < 25 && ((y0 + y1) as i32 / 2 - 150).abs() < 15, "{x0} {y0} {x1} {y1}");
        // With a box: the drawn area grows by the padding and the rect matches it.
        let b = TextBox { background: true, ..t.clone() };
        let mut out = RgbaImage::new(400, 300);
        b.draw(&mut out, [200.0, 150.0]);
        let [bx0, by0, bx1, by1] = drawn(&out);
        assert!(bx0 < x0 && by0 < y0 && bx1 > x1 && by1 > y1);
        let r = b.rect(400.0, 300.0, [200.0, 150.0]).unwrap();
        assert!((r[0] - bx0 as f32).abs() < 2.0 && (r[0] + r[2] - bx1 as f32).abs() < 2.0, "{r:?}");
        // Half see-through black box.
        assert!(out.get_pixel(bx0 + 2, (by0 + by1) / 2)[3] > 100 && out.get_pixel(bx0 + 2, (by0 + by1) / 2)[3] < 160);
        assert!(TextBox { text: " ".into(), ..t }.rect(400.0, 300.0, [0.0, 0.0]).is_none());
    }

    #[test]
    fn chalk_letters_are_the_same_text_with_gaps() {
        let t = TextBox { text: "Chalk".into(), size: 0.15, ..TextBox::default() };
        let draw = |t: &TextBox| {
            let mut out = RgbaImage::new(400, 200);
            t.draw(&mut out, [200.0, 100.0]);
            out
        };
        let (plain, chalk) = (draw(&t), draw(&TextBox { chalk: true, ..t.clone() }));
        let solid = |img: &RgbaImage| img.pixels().filter(|p| p[3] > 240).count();
        let any = |img: &RgbaImage| img.pixels().filter(|p| p[3] > 0).count();
        assert!(any(&chalk) as f32 > any(&plain) as f32 * 0.6, "{} {}", any(&chalk), any(&plain));
        assert!((solid(&chalk) as f32) < solid(&plain) as f32 * 0.6, "{} {}", solid(&chalk), solid(&plain));
        // Only where the plain letters are.
        assert!(chalk.enumerate_pixels().all(|(x, y, p)| p[3] == 0 || plain.get_pixel(x, y)[3] > 0));
    }
}
