//! Drawn arrows on the photo, pointing at something (not the motion arrows
//! used for animation). Each is a gentle curve from a start to an end with
//! an open "V" tip, drawn hand-drawn (slightly thinner at the ends, with a
//! small wobble) or clean. Points are fractions of the whole photo, so the
//! arrows stay on the same spot through crop and any saved size.

use image::RgbaImage;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Style {
    HandDrawn,
    Clean,
    /// Hand-drawn, grainy and patchy, like chalk on a board.
    Chalk,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pointer {
    pub from: [f32; 2],
    pub to: [f32; 2],
    /// Sideways bend of the middle, as a share of the arrow's length
    /// (negative bends the other way, 0 is straight).
    pub bend: f32,
    pub style: Style,
    pub color: [u8; 3],
    /// Line thickness as a fraction of the finished picture's longest side.
    pub width: f32,
    /// Length of the tip's two strokes, in line thicknesses.
    pub head: f32,
    pub shadow: bool,
}

impl Default for Pointer {
    fn default() -> Self {
        Self {
            from: [0.4, 0.4],
            to: [0.6, 0.6],
            bend: 0.25,
            style: Style::HandDrawn,
            color: [255, 255, 255],
            width: 0.0025,
            head: 7.0,
            shadow: false,
        }
    }
}

/// A point of the curve at `t` (0 at the start, 1 at the tip), in the same
/// units as `a` and `b`.
fn curve(a: [f32; 2], b: [f32; 2], bend: f32, t: f32) -> [f32; 2] {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    // Control point: the middle, pushed sideways.
    let c = [(a[0] + b[0]) / 2.0 - dy * bend, (a[1] + b[1]) / 2.0 + dx * bend];
    let u = 1.0 - t;
    [u * u * a[0] + 2.0 * u * t * c[0] + t * t * b[0], u * u * a[1] + 2.0 * u * t * c[1] + t * t * b[1]]
}

impl Pointer {
    /// The bend handle: the curve's middle, in photo fractions of a photo
    /// `w` x `h` (bending is worked out in pixels so it looks the same on
    /// tall and wide photos).
    pub fn middle(&self, w: f32, h: f32) -> [f32; 2] {
        let px = |p: [f32; 2]| [p[0] * w, p[1] * h];
        let m = curve(px(self.from), px(self.to), self.bend, 0.5);
        [m[0] / w, m[1] / h]
    }

    /// The bend that puts the curve's middle nearest to `p` (photo fractions).
    pub fn bend_toward(&self, p: [f32; 2], w: f32, h: f32) -> f32 {
        let (a, b) = ([self.from[0] * w, self.from[1] * h], [self.to[0] * w, self.to[1] * h]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let (px, py) = (p[0] * w - mid[0], p[1] * h - mid[1]);
        // The curve's middle sits halfway to the control point.
        ((-dy * px + dx * py) / len2 * 2.0).clamp(-1.5, 1.5)
    }

    /// The curve as points on a picture, from photo fractions mapped by `to_px`.
    fn points(&self, to_px: &dyn Fn([f32; 2]) -> [f32; 2], wobble: f32) -> Vec<[f32; 2]> {
        let (a, b) = (to_px(self.from), to_px(self.to));
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        let n = ((len / 3.0) as usize).clamp(12, 400);
        // A slow, fixed wiggle along the line for the hand-drawn look.
        let seed = (self.from[0] * 97.0 + self.to[1] * 57.0).fract() * 6.28;
        (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32;
                let mut p = curve(a, b, self.bend, t);
                if wobble > 0.0 {
                    let d = curve(a, b, self.bend, (t + 0.01).min(1.0));
                    let e = curve(a, b, self.bend, (t - 0.01).max(0.0));
                    let (tx, ty) = (d[0] - e[0], d[1] - e[1]);
                    let tl = tx.hypot(ty).max(1e-6);
                    let w = wobble * (t * 9.0 + seed).sin() * (std::f32::consts::PI * t).sin();
                    p = [p[0] - ty / tl * w, p[1] + tx / tl * w];
                }
                p
            })
            .collect()
    }

    /// Distance from `p` (photo fractions) to the arrow, in pixels of a
    /// photo shown `w` x `h`; for picking an arrow with the pointer.
    pub fn distance(&self, p: [f32; 2], w: f32, h: f32) -> f32 {
        let pts = self.points(&|q| [q[0] * w, q[1] * h], 0.0);
        let q = [p[0] * w, p[1] * h];
        pts.windows(2).map(|s| segment_distance(q, s[0], s[1])).fold(f32::INFINITY, f32::min)
    }

    /// Draw onto `out`; `to_px` maps photo fractions to pixels of `out`.
    pub fn draw(&self, out: &mut RgbaImage, to_px: &dyn Fn([f32; 2]) -> [f32; 2]) {
        let base = out.width().max(out.height()) as f32;
        let w = (self.width * base).max(1.0);
        let hand = self.style != Style::Clean;
        let chalk = self.style == Style::Chalk;
        let pts = self.points(to_px, if chalk { w * 0.9 } else if hand { w * 0.6 } else { 0.0 });
        if pts.len() < 2 {
            return;
        }
        // The tip: two strokes back from the end, either side of the line.
        let end = pts[pts.len() - 1];
        let back = pts[pts.len().saturating_sub(4).max(0)];
        let (dx, dy) = (back[0] - end[0], back[1] - end[1]);
        let dl = dx.hypot(dy).max(1e-6);
        let (ux, uy) = (dx / dl, dy / dl);
        let head = self.head * w;
        let spread: f32 = if hand { 0.5 } else { 0.45 };
        let wing = |s: f32| {
            let (c, si) = (spread.cos(), (spread * s).sin());
            [end[0] + (ux * c - uy * si) * head, end[1] + (uy * c + ux * si) * head]
        };
        // Strokes: (points, thickness at each end) — thinner at the start
        // when hand-drawn.
        let mut strokes: Vec<(Vec<[f32; 2]>, bool)> = vec![(pts, hand)];
        strokes.push((vec![wing(1.0), end], false));
        strokes.push((vec![wing(-1.0), end], false));

        if self.shadow {
            let shift = (w * 0.8).max(1.0);
            let mut mask = Coverage::new(out.width(), out.height());
            for (line, taper) in &strokes {
                mask.stroke(&line.iter().map(|p| [p[0] + shift, p[1] + shift]).collect::<Vec<_>>(), w * 1.3, *taper);
            }
            mask.paint(out, [0, 0, 0], 0.35);
        }
        let mut mask = Coverage::new(out.width(), out.height());
        for (line, taper) in &strokes {
            mask.stroke(line, w, *taper);
        }
        if chalk {
            mask.chalk(w);
        }
        mask.paint(out, self.color, 1.0);
    }
}

/// How much of a chalk line is left at pixel (x, y), 0..0.95: fine grain
/// over lighter and heavier patches about `width` (the line's thickness)
/// across, with gaps where the chalk skipped.
pub(crate) fn chalk_keep(x: f32, y: f32, width: f32) -> f32 {
    let cell = (width * 0.8).max(2.0);
    let (gx, gy) = ((x / cell).floor(), (y / cell).floor());
    let (fx, fy) = (x / cell - gx, y / cell - gy);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let h = |a: f32, b: f32| hash(a as i64, b as i64);
    let top = h(gx, gy) + (h(gx + 1.0, gy) - h(gx, gy)) * sx;
    let bottom = h(gx, gy + 1.0) + (h(gx + 1.0, gy + 1.0) - h(gx, gy + 1.0)) * sx;
    let patch = top + (bottom - top) * sy;
    let grain = hash(x as i64 * 7 + 3, y as i64 * 13 + 1);
    let t = 0.45 * patch + 0.55 * grain;
    ((t - 0.18) / 0.4).clamp(0.0, 1.0) * 0.95
}

/// A fixed pseudo-random number in 0..1 for a pair of whole numbers.
fn hash(x: i64, y: i64) -> f32 {
    let mut h = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) as u64;
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65_535.0
}

fn segment_distance(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (abx, aby) = (b[0] - a[0], b[1] - a[1]);
    let t = (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / (abx * abx + aby * aby).max(1e-9)).clamp(0.0, 1.0);
    (p[0] - a[0] - abx * t).hypot(p[1] - a[1] - aby * t)
}

/// How much of each pixel the strokes cover (0..1), kept for the bounding
/// box only, so overlapping strokes do not darken.
struct Coverage {
    w: u32,
    h: u32,
    min: [i64; 2],
    size: [i64; 2],
    cover: Vec<f32>,
}

impl Coverage {
    fn new(w: u32, h: u32) -> Self {
        Self { w, h, min: [0, 0], size: [0, 0], cover: Vec::new() }
    }

    fn grow(&mut self, x0: i64, y0: i64, x1: i64, y1: i64) {
        let (x0, y0) = (x0.max(0), y0.max(0));
        let (x1, y1) = (x1.min(self.w as i64), y1.min(self.h as i64));
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let (ox, oy) = (self.min[0], self.min[1]);
        let (ox1, oy1) = (ox + self.size[0], oy + self.size[1]);
        let (nx, ny) = if self.cover.is_empty() { (x0, y0) } else { (ox.min(x0), oy.min(y0)) };
        let (nx1, ny1) = if self.cover.is_empty() { (x1, y1) } else { (ox1.max(x1), oy1.max(y1)) };
        if !self.cover.is_empty() && nx == ox && ny == oy && nx1 == ox1 && ny1 == oy1 {
            return;
        }
        let mut cover = vec![0.0; ((nx1 - nx) * (ny1 - ny)) as usize];
        for y in 0..self.size[1] {
            for x in 0..self.size[0] {
                cover[((y + oy - ny) * (nx1 - nx) + x + ox - nx) as usize] = self.cover[(y * self.size[0] + x) as usize];
            }
        }
        self.cover = cover;
        self.min = [nx, ny];
        self.size = [nx1 - nx, ny1 - ny];
    }

    /// A line through `pts`, `width` thick (thinner towards both ends with
    /// `taper`), with round ends.
    fn stroke(&mut self, pts: &[[f32; 2]], width: f32, taper: bool) {
        let n = pts.len().max(2) - 1;
        for (i, s) in pts.windows(2).enumerate() {
            let t = (i as f32 + 0.5) / n as f32;
            let r = if taper { width / 2.0 * (0.45 + 0.55 * (std::f32::consts::PI * t).sin().sqrt()) } else { width / 2.0 };
            let (a, b) = (s[0], s[1]);
            let pad = r + 1.0;
            let (x0, y0) = ((a[0].min(b[0]) - pad).floor() as i64, (a[1].min(b[1]) - pad).floor() as i64);
            let (x1, y1) = ((a[0].max(b[0]) + pad).ceil() as i64 + 1, (a[1].max(b[1]) + pad).ceil() as i64 + 1);
            self.grow(x0, y0, x1, y1);
            if self.cover.is_empty() {
                continue;
            }
            for y in y0.max(self.min[1])..y1.min(self.min[1] + self.size[1]) {
                for x in x0.max(self.min[0])..x1.min(self.min[0] + self.size[0]) {
                    let d = segment_distance([x as f32 + 0.5, y as f32 + 0.5], a, b);
                    let c = (r - d + 0.5).clamp(0.0, 1.0);
                    let i = ((y - self.min[1]) * self.size[0] + x - self.min[0]) as usize;
                    if c > self.cover[i] {
                        self.cover[i] = c;
                    }
                }
            }
        }
    }

    /// Grain and patches, so the line looks drawn with chalk: fine speckle
    /// over larger lighter and heavier patches about a line width across.
    fn chalk(&mut self, width: f32) {
        for y in 0..self.size[1] {
            for x in 0..self.size[0] {
                let i = (y * self.size[0] + x) as usize;
                if self.cover[i] > 0.0 {
                    self.cover[i] *= chalk_keep((x + self.min[0]) as f32, (y + self.min[1]) as f32, width);
                }
            }
        }
    }

    fn paint(&self, out: &mut RgbaImage, color: [u8; 3], alpha: f32) {
        for y in 0..self.size[1] {
            for x in 0..self.size[0] {
                let a = self.cover[(y * self.size[0] + x) as usize] * alpha;
                if a <= 0.0 {
                    continue;
                }
                let p = out.get_pixel_mut((x + self.min[0]) as u32, (y + self.min[1]) as u32);
                let da = p[3] as f32 / 255.0;
                let oa = a + da * (1.0 - a);
                for i in 0..3 {
                    p[i] = ((color[i] as f32 * a + p[i] as f32 * da * (1.0 - a)) / oa).round() as u8;
                }
                p[3] = (oa * 255.0).round() as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(img: &RgbaImage, x: u32, y: u32) -> bool {
        img.get_pixel(x, y)[3] > 128
    }

    #[test]
    fn a_straight_arrow_runs_from_start_to_tip_with_a_v_tip() {
        let p = Pointer { from: [0.1, 0.5], to: [0.9, 0.5], bend: 0.0, style: Style::Clean, width: 0.01, ..Pointer::default() };
        let mut out = RgbaImage::new(400, 200);
        p.draw(&mut out, &|q| [q[0] * 400.0, q[1] * 200.0]);
        assert!(on(&out, 50, 100) && on(&out, 200, 100) && on(&out, 355, 100));
        assert!(!on(&out, 200, 150) && !on(&out, 20, 100));
        // The tip's wings reach back above and below the line.
        assert!((330..358).any(|x| on(&out, x, 92)) && (330..358).any(|x| on(&out, x, 108)));
        assert_eq!(out.get_pixel(200, 100).0[..3], [255, 255, 255]);
    }

    #[test]
    fn bending_moves_the_middle_and_the_handle_follows() {
        let p = Pointer { from: [0.2, 0.5], to: [0.8, 0.5], bend: 0.3, ..Pointer::default() };
        let m = p.middle(1000.0, 500.0);
        assert!((m[0] - 0.5).abs() < 1e-3 && m[1] > 0.6, "{m:?}");
        // Dragging the handle back to the same spot gives the same bend.
        assert!((p.bend_toward(m, 1000.0, 500.0) - 0.3).abs() < 1e-3);
        // The curve passes close to its handle, far from the straight middle.
        assert!(p.distance(m, 1000.0, 500.0) < 2.0 && p.distance([0.5, 0.5], 1000.0, 500.0) > 50.0);
    }

    #[test]
    fn hand_drawn_is_thinner_at_the_start_and_the_shadow_darkens_below() {
        let p = Pointer { from: [0.1, 0.3], to: [0.9, 0.3], bend: 0.0, width: 0.02, shadow: true, ..Pointer::default() };
        let mut out = RgbaImage::new(500, 300);
        p.draw(&mut out, &|q| [q[0] * 500.0, q[1] * 300.0]);
        let thick = |x: u32| (0..300).filter(|y| out.get_pixel(x, *y).0 == [255, 255, 255, 255]).count();
        assert!(thick(60) < thick(250), "{} {}", thick(60), thick(250));
        // Shadow: dark, half see-through pixels just below and right of the line.
        assert!((0..300).any(|y| {
            let px = out.get_pixel(250, y);
            px[0] < 30 && px[3] > 40 && px[3] < 200
        }));
    }

    #[test]
    fn chalk_is_the_same_line_with_gaps_and_grain() {
        let line = |style| {
            let p = Pointer { from: [0.1, 0.5], to: [0.9, 0.5], bend: 0.0, style, width: 0.03, ..Pointer::default() };
            let mut out = RgbaImage::new(400, 200);
            p.draw(&mut out, &|q| [q[0] * 400.0, q[1] * 200.0]);
            out
        };
        let (hand, chalk) = (line(Style::HandDrawn), line(Style::Chalk));
        let solid = |img: &RgbaImage| img.pixels().filter(|p| p[3] > 240).count();
        let any = |img: &RgbaImage| img.pixels().filter(|p| p[3] > 0).count();
        // Still a line along the same path, but with far fewer solid pixels.
        assert!(any(&chalk) as f32 > any(&hand) as f32 * 0.7);
        assert!((solid(&chalk) as f32) < solid(&hand) as f32 * 0.6, "{} {}", solid(&chalk), solid(&hand));
        assert!(chalk.get_pixel(200, 100)[3] > 0 || chalk.get_pixel(201, 100)[3] > 0 || chalk.get_pixel(200, 101)[3] > 0);
    }
}
