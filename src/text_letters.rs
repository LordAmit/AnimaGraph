//! The letters of a text box: where each one goes, on straight lines or bent
//! along an arc, how they are filled in, and the outline grown around them.

use ab_glyph::{Font, FontRef, GlyphId, OutlineCurve, Point, PxScale, ScaleFont, point};
use ab_glyph_rasterizer::Rasterizer;

use crate::caption::Align;

/// Height above the baseline that keeps its length when a line is bent, in
/// letter heights: about the middle of small letters.
const MIDDLE: f32 = 0.3;

struct Letter {
    id: GlyphId,
    /// The point of the letter that is placed (right of and below its start
    /// on the baseline, in pixels).
    pivot: [f32; 2],
    /// Where that point goes, from the top left of the text.
    at: [f32; 2],
    /// Turn around that point, in degrees clockwise.
    turn: f32,
}

/// Placed letters, and the width and height they take up.
pub struct Letters {
    list: Vec<Letter>,
    px: f32,
    pub size: [f32; 2],
}

/// How much of each pixel the letters cover (0 to 1), with the place of the
/// first pixel on the picture.
pub struct Mask {
    pub x: i64,
    pub y: i64,
    pub w: usize,
    pub h: usize,
    pub cover: Vec<f32>,
}

impl Letters {
    /// `arc` is how far the widest line bends, in degrees: positive arches
    /// up, negative hangs down, 360 is a full circle.
    #[cfg(test)]
    pub fn place(font: &FontRef, px: f32, text: &str, align: Align, arc: f32) -> Self {
        Self::place_spaced(font, px, text, align, arc, 1.0)
    }

    /// As `place`, with the lines `spacing` times as far apart as the font
    /// puts them (1 is the font's own spacing).
    pub fn place_spaced(font: &FontRef, px: f32, text: &str, align: Align, arc: f32, spacing: f32) -> Self {
        let scaled = font.as_scaled(PxScale::from(px));
        let own_h = scaled.height() + scaled.line_gap();
        let line_h = own_h * spacing;
        let lines: Vec<&str> = text.lines().collect();
        let widths: Vec<f32> = lines.iter().map(|l| crate::camera_info::width(font, px, l)).collect();
        let w = widths.iter().copied().fold(0.0, f32::max);
        // The last line takes the room the font gives a line.
        let h = if lines.is_empty() { 0.0 } else { line_h * (lines.len() - 1) as f32 + own_h };
        let bent = arc.abs() >= 0.05 && w > 0.0;
        let up = arc > 0.0;
        // Radius of the arc through the middle of the text.
        let radius = w / arc.abs().max(0.05).to_radians();
        let mut list = Vec::new();
        // Corners of the letters' cells, for the size of bent text.
        let (mut min, mut max) = ([f32::MAX; 2], [f32::MIN; 2]);
        for (i, (line, lw)) in lines.iter().zip(&widths).enumerate() {
            let mut pen = match align {
                Align::Left => 0.0,
                Align::Center => (w - lw) / 2.0,
                Align::Right => w - lw,
            };
            let baseline = i as f32 * line_h + scaled.ascent();
            // This line's own radius: the outer lines are longer arcs.
            let off = baseline - MIDDLE * px - h / 2.0;
            let r = (if up { radius - off } else { radius + off }).max(px * 0.5);
            let mut prev = None;
            for ch in line.chars() {
                let id = font.glyph_id(ch);
                if let Some(p) = prev {
                    pen += scaled.kern(p, id);
                }
                prev = Some(id);
                let adv = scaled.h_advance(id);
                if bent {
                    let a = (pen + adv / 2.0 - w / 2.0) / r;
                    let (at, turn) = if up {
                        ([r * a.sin(), radius - r * a.cos()], a.to_degrees())
                    } else {
                        ([r * a.sin(), r * a.cos() - radius], -a.to_degrees())
                    };
                    let pivot = [adv / 2.0, -MIDDLE * px];
                    for (cx, cy) in [(0.0, -scaled.ascent()), (adv, -scaled.ascent()), (0.0, -scaled.descent()), (adv, -scaled.descent())] {
                        let c = crate::text_box::turn([cx - pivot[0], cy - pivot[1]], turn);
                        for k in 0..2 {
                            min[k] = min[k].min(c[k] + at[k]);
                            max[k] = max[k].max(c[k] + at[k]);
                        }
                    }
                    list.push(Letter { id, pivot, at, turn });
                } else {
                    list.push(Letter { id, pivot: [0.0, 0.0], at: [pen, baseline], turn: 0.0 });
                }
                pen += adv;
            }
        }
        if !bent || list.is_empty() {
            return Self { list, px, size: [w, h] };
        }
        for l in &mut list {
            l.at = [l.at[0] - min[0], l.at[1] - min[1]];
        }
        Self { list, px, size: [max[0] - min[0], max[1] - min[1]] }
    }

    /// The letters filled in, with the top left of the text at `origin` and
    /// `margin` empty pixels around them. `None` when there is no ink.
    pub fn mask(&self, font: &FontRef, origin: [f32; 2], margin: f32) -> Option<Mask> {
        let scaled = font.as_scaled(PxScale::from(self.px));
        let (sx, sy) = (scaled.h_scale_factor(), scaled.v_scale_factor());
        let mut curves = Vec::new();
        let (mut min, mut max) = ([f32::MAX; 2], [f32::MIN; 2]);
        for l in &self.list {
            let Some(outline) = font.outline(l.id) else { continue };
            let mut put = |p: Point| {
                let q = crate::text_box::turn([p.x * sx - l.pivot[0], -p.y * sy - l.pivot[1]], l.turn);
                let q = [q[0] + l.at[0] + origin[0], q[1] + l.at[1] + origin[1]];
                for k in 0..2 {
                    min[k] = min[k].min(q[k]);
                    max[k] = max[k].max(q[k]);
                }
                point(q[0], q[1])
            };
            for c in &outline.curves {
                curves.push(match c {
                    OutlineCurve::Line(a, b) => OutlineCurve::Line(put(*a), put(*b)),
                    OutlineCurve::Quad(a, b, c) => OutlineCurve::Quad(put(*a), put(*b), put(*c)),
                    OutlineCurve::Cubic(a, b, c, d) => OutlineCurve::Cubic(put(*a), put(*b), put(*c), put(*d)),
                });
            }
        }
        if curves.is_empty() {
            return None;
        }
        let m = margin.max(0.0).ceil() + 1.0;
        let (x, y) = (min[0].floor() - m, min[1].floor() - m);
        let (w, h) = ((max[0].ceil() + m - x) as usize, (max[1].ceil() + m - y) as usize);
        let mut raster = Rasterizer::new(w, h);
        let o = point(x, y);
        for c in curves {
            match c {
                OutlineCurve::Line(a, b) => raster.draw_line(a - o, b - o),
                OutlineCurve::Quad(a, b, c) => raster.draw_quad(a - o, b - o, c - o),
                OutlineCurve::Cubic(a, b, c, d) => raster.draw_cubic(a - o, b - o, c - o, d - o),
            }
        }
        let mut cover = vec![0.0; w * h];
        // Adding up the curves leaves specks next to nothing in empty pixels;
        // those are no ink (an outline would grow from them).
        raster.for_each_pixel(|i, a| cover[i] = if a < 0.004 { 0.0 } else { a.min(1.0) });
        Some(Mask { x: x as i64, y: y as i64, w, h, cover })
    }
}

impl Mask {
    /// The same letters `r` pixels thicker all round, smooth at the edges.
    pub fn grown(&self, r: f32) -> Mask {
        // Squared distance to the letters' edge: 0 inside, a part of a pixel
        // on the edge, then along the columns and the rows.
        let far = 1e12f32;
        let mut d: Vec<f32> = self.cover.iter().map(|&a| if a <= 0.0 { far } else { (0.5 - a).max(0.0).powi(2) }).collect();
        for x in 0..self.w {
            let col: Vec<f32> = (0..self.h).map(|y| d[y * self.w + x]).collect();
            for (y, v) in nearest(&col).into_iter().enumerate() {
                d[y * self.w + x] = v;
            }
        }
        for y in 0..self.h {
            let row = nearest(&d[y * self.w..(y + 1) * self.w]);
            d[y * self.w..(y + 1) * self.w].copy_from_slice(&row);
        }
        let cover = d.iter().zip(&self.cover).map(|(d, &a)| (r + 0.5 - d.sqrt()).clamp(0.0, 1.0).max(a)).collect();
        Mask { x: self.x, y: self.y, w: self.w, h: self.h, cover }
    }

    /// Paint it in `color`; `alpha` gives the strength at each pixel.
    pub fn paint(&self, out: &mut image::RgbaImage, color: [u8; 3], alpha: impl Fn(i64, i64) -> f32) {
        for (i, &a) in self.cover.iter().enumerate() {
            if a > 0.0 {
                let (x, y) = (self.x + (i % self.w) as i64, self.y + (i / self.w) as i64);
                crate::camera_info::paint(out, x, y, color, a * alpha(x, y));
            }
        }
    }
}

/// For each place, the smallest `f[q] + (place - q)²` (lower envelope of
/// parabolas, one pass each way).
fn nearest(f: &[f32]) -> Vec<f32> {
    let n = f.len();
    let mut v = vec![0usize; n];
    let mut z = vec![0.0f64; n + 1];
    let at = |q: usize| f[q] as f64 + (q * q) as f64;
    let mut k = 0;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    for q in 1..n {
        let mut s = (at(q) - at(v[k])) / (2.0 * (q - v[k]) as f64);
        while s <= z[k] {
            k -= 1;
            s = (at(q) - at(v[k])) / (2.0 * (q - v[k]) as f64);
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f64::INFINITY;
    }
    k = 0;
    (0..n)
        .map(|q| {
            while z[k + 1] < q as f64 {
                k += 1;
            }
            let d = q as f32 - v[k] as f32;
            d * d + f[v[k]]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_font(test: impl Fn(&FontRef)) {
        let bytes = crate::fonts::font_bytes(&crate::fonts::FontEntry::builtin()).unwrap();
        test(&FontRef::try_from_slice(&bytes).unwrap());
    }

    /// Average height of the ink in the middle and at the two ends.
    fn heights(m: &Mask) -> (f32, f32, f32) {
        let mean = |x0: usize, x1: usize| {
            let (mut sum, mut n) = (0.0, 0.0);
            for y in 0..m.h {
                for x in x0..x1 {
                    sum += m.cover[y * m.w + x] * y as f32;
                    n += m.cover[y * m.w + x];
                }
            }
            sum / n
        };
        let t = m.w / 8;
        (mean(0, t), mean(m.w / 2 - t / 2, m.w / 2 + t / 2), mean(m.w - t, m.w))
    }

    #[test]
    fn an_arc_lifts_the_middle_or_the_ends() {
        with_font(|font| {
            let place = |arc| Letters::place(font, 40.0, "nnnnnnnnnnnnnnnn", Align::Left, arc);
            let flat = place(0.0);
            let up = place(120.0);
            let (l, m, r) = heights(&up.mask(font, [0.0, 0.0], 0.0).unwrap());
            assert!(m < l - 20.0 && m < r - 20.0 && (l - r).abs() < 4.0, "{l} {m} {r}");
            let (l, m, r) = heights(&place(-120.0).mask(font, [0.0, 0.0], 0.0).unwrap());
            assert!(m > l + 20.0 && m > r + 20.0 && (l - r).abs() < 4.0, "{l} {m} {r}");
            // Bent text is narrower and taller.
            assert!(up.size[0] < flat.size[0] && up.size[1] > flat.size[1]);
            // A tiny bend is next to none.
            let slight = place(0.1);
            assert!((slight.size[0] - flat.size[0]).abs() < 1.0, "{:?} {:?}", slight.size, flat.size);
        });
    }

    #[test]
    fn a_full_circle_is_about_as_wide_as_it_is_tall() {
        with_font(|font| {
            for arc in [360.0, -360.0] {
                let l = Letters::place(font, 30.0, "round and round and round it goes ", Align::Left, arc);
                assert!((l.size[0] / l.size[1] - 1.0).abs() < 0.1, "{arc}: {:?}", l.size);
            }
            // Several lines on a tight arc still give a picture.
            let l = Letters::place(font, 30.0, "a\nb\nc\nd", Align::Center, 360.0);
            assert!(l.mask(font, [0.0, 0.0], 2.0).is_some());
        });
    }

    #[test]
    fn grown_letters_reach_as_far_as_asked() {
        // One filled square of 3 x 3 in the middle of 21 x 21.
        let mut cover = vec![0.0; 21 * 21];
        for y in 9..12 {
            for x in 9..12 {
                cover[y * 21 + x] = 1.0;
            }
        }
        let g = Mask { x: 0, y: 0, w: 21, h: 21, cover }.grown(4.0);
        let at = |x: usize, y: usize| g.cover[y * 21 + x];
        // The square ends at 11: solid up to 14, half at 15, nothing at 16.
        assert_eq!([at(10, 10), at(14, 10), at(15, 10), at(16, 10)], [1.0, 1.0, 0.5, 0.0]);
        // Round corners: the diagonal reaches less far than a square would.
        assert_eq!([at(13, 13), at(15, 15)], [1.0, 0.0]);
    }
}
