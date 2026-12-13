//! Turning a picture by any angle and correcting its perspective, in one
//! pass. Vertical perspective widens the top or the bottom (for buildings
//! that lean in when shot from below); horizontal perspective widens the
//! left or the right side. The picture keeps its size and is zoomed in just
//! enough that no empty corners show.

use image::{Rgba, RgbaImage};

/// How far the picture is turned and tilted.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Warp {
    /// Degrees, positive = clockwise, -45 to 45.
    pub angle: f32,
    /// -100 to 100: positive widens the top, negative the bottom.
    pub vertical: f32,
    /// -100 to 100: positive widens the right side, negative the left.
    pub horizontal: f32,
}

/// The tilt at 100 on a slider. At 100 the wide edge is 1 / (1 - 0.4), about
/// 1.67 times as wide as the middle line, before the zoom that hides the corners.
const STRENGTH: f32 = 0.4;

impl Warp {
    pub fn is_none(&self) -> bool {
        self.angle.abs() < 1e-4 && self.vertical.abs() < 1e-4 && self.horizontal.abs() < 1e-4
    }

    /// (gv, gh) of the tilt below. A positive gv widens the top (y = -1);
    /// the horizontal sign is flipped so a positive slider widens the right.
    fn tilt(&self) -> (f32, f32) {
        (self.vertical.clamp(-100.0, 100.0) / 100.0 * STRENGTH, -self.horizontal.clamp(-100.0, 100.0) / 100.0 * STRENGTH)
    }

    /// Where an output point (pixels from the middle, before the zoom)
    /// comes from in the source (pixels from the middle), `None` when it
    /// is beyond the picture's horizon.
    fn source_of(&self, p: [f32; 2], w: f32, h: f32) -> Option<[f32; 2]> {
        // Undo the turn.
        let (s, c) = self.angle.to_radians().sin_cos();
        let q = [c * p[0] + s * p[1], -s * p[0] + c * p[1]];
        // Undo the tilt. The tilt maps n to n / (1 + gv*y + gh*x), with x and
        // y from -1 to 1 across the picture, so the way back is n' * d with
        // d = 1 / (1 - gv*y' - gh*x').
        let (gv, gh) = self.tilt();
        let n = [q[0] / (w / 2.0), q[1] / (h / 2.0)];
        let den = 1.0 - gv * n[1] - gh * n[0];
        if den <= 1e-3 {
            return None;
        }
        let d = 1.0 / den;
        Some([n[0] * d * (w / 2.0), n[1] * d * (h / 2.0)])
    }

    /// Zoom needed so the warped `w` x `h` picture still fills a `w` x `h`
    /// frame.
    pub fn fill_scale(&self, w: f32, h: f32) -> f32 {
        let inside = |zoom: f32| {
            [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].iter().all(|k| {
                let p = [k[0] * w / 2.0 / zoom, k[1] * h / 2.0 / zoom];
                self.source_of(p, w, h).is_some_and(|s| s[0].abs() <= w / 2.0 + 1e-3 && s[1].abs() <= h / 2.0 + 1e-3)
            })
        };
        if inside(1.0) {
            return 1.0;
        }
        // The part of the frame that is filled grows towards the middle, so
        // the smallest zoom that fits can be found by halving.
        let (mut lo, mut hi) = (1.0f32, 2.0f32);
        while !inside(hi) && hi < 64.0 {
            lo = hi;
            hi *= 2.0;
        }
        for _ in 0..40 {
            let mid = (lo + hi) / 2.0;
            if inside(mid) { hi = mid } else { lo = mid }
        }
        hi
    }

    /// The picture warped, zoomed to fill the same size. Smooth (bilinear)
    /// sampling.
    pub fn apply(&self, img: &RgbaImage) -> RgbaImage {
        let (w, h) = img.dimensions();
        if self.is_none() || w < 2 || h < 2 {
            return img.clone();
        }
        let (wf, hf) = (w as f32, h as f32);
        let zoom = self.fill_scale(wf, hf);
        let (cx, cy) = (wf / 2.0, hf / 2.0);
        let src = img.as_raw();
        let stride = w as usize * 4;
        let mut out = vec![0u8; src.len()];
        crate::render::par_chunks(&mut out, stride, |y, row| {
            let dy = (y as f32 + 0.5 - cy) / zoom;
            for x in 0..w as usize {
                let dx = (x as f32 + 0.5 - cx) / zoom;
                let s = self.source_of([dx, dy], wf, hf).unwrap_or([0.0, 0.0]);
                let sx = (s[0] + cx - 0.5).clamp(0.0, wf - 1.0);
                let sy = (s[1] + cy - 0.5).clamp(0.0, hf - 1.0);
                let (x0, y0) = (sx.floor() as usize, sy.floor() as usize);
                let (x1, y1) = ((x0 + 1).min(w as usize - 1), (y0 + 1).min(h as usize - 1));
                let (fx, fy) = (sx - x0 as f32, sy - y0 as f32);
                let at = |xx: usize, yy: usize, k: usize| src[yy * stride + xx * 4 + k] as f32;
                for k in 0..4 {
                    let top = at(x0, y0, k) * (1.0 - fx) + at(x1, y0, k) * fx;
                    let bottom = at(x0, y1, k) * (1.0 - fx) + at(x1, y1, k) * fx;
                    row[x * 4 + k] = (top * (1.0 - fy) + bottom * fy).round() as u8;
                }
            }
        });
        RgbaImage::from_raw(w, h, out).unwrap_or_else(|| RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 255])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vertical stripes: a dark line every 20 pixels.
    fn stripes() -> RgbaImage {
        RgbaImage::from_fn(200, 200, |x, _| if (x / 10) % 2 == 0 { Rgba([255, 255, 255, 255]) } else { Rgba([0, 0, 0, 255]) })
    }

    fn edges(img: &RgbaImage, y: u32) -> usize {
        (1..img.width()).filter(|&x| (img.get_pixel(x, y)[0] > 128) != (img.get_pixel(x - 1, y)[0] > 128)).count()
    }

    #[test]
    fn nothing_set_changes_nothing_and_a_turn_zooms_just_enough() {
        let img = stripes();
        assert_eq!(Warp::default().apply(&img), img);
        // A w x h picture turned by t fills its frame at this zoom.
        let exact = |w: f32, h: f32, deg: f32| {
            let (s, c) = (deg.to_radians().sin().abs(), deg.to_radians().cos().abs());
            ((w * c + h * s) / w).max((w * s + h * c) / h)
        };
        for deg in [5.0, -7.0, 15.0] {
            let turn = Warp { angle: deg, ..Warp::default() };
            assert!((turn.fill_scale(400.0, 300.0) - exact(400.0, 300.0, deg)).abs() < 1e-3, "{deg}");
            assert!((turn.fill_scale(300.0, 400.0) - exact(300.0, 400.0, deg)).abs() < 1e-3, "{deg}");
        }
    }

    #[test]
    fn a_turn_is_clockwise_and_corners_stay_filled() {
        // Left half dark, right half light.
        let img = RgbaImage::from_fn(200, 100, |x, _| if x < 100 { Rgba([0, 0, 0, 255]) } else { Rgba([255, 255, 255, 255]) });
        let out = Warp { angle: 10.0, ..Warp::default() }.apply(&img);
        assert_eq!(out.dimensions(), (200, 100));
        assert!(out.pixels().all(|p| p[3] == 255));
        // Turning clockwise moves the dividing line to the left at the bottom.
        let row = |y: u32| (0..200).find(|&x| out.get_pixel(x, y)[0] > 128).unwrap();
        assert!(row(95) < row(5), "{} {}", row(95), row(5));
    }

    #[test]
    fn vertical_widens_the_top_and_corners_stay_filled() {
        let img = stripes();
        let up = Warp { vertical: 60.0, ..Warp::default() }.apply(&img);
        assert!(up.pixels().all(|p| p[3] == 255));
        // Wider at the top: fewer stripes fit across the top row than the bottom row.
        assert!(edges(&up, 5) < edges(&up, 195), "{} {}", edges(&up, 5), edges(&up, 195));
        let down = Warp { vertical: -60.0, ..Warp::default() }.apply(&img);
        assert!(edges(&down, 5) > edges(&down, 195));
    }

    #[test]
    fn horizontal_widens_one_side_and_the_zoom_grows_with_the_tilt() {
        // Horizontal stripes this time, counted down a column.
        let img = RgbaImage::from_fn(200, 200, |_, y| if (y / 10) % 2 == 0 { Rgba([255, 255, 255, 255]) } else { Rgba([0, 0, 0, 255]) });
        let out = Warp { horizontal: 60.0, ..Warp::default() }.apply(&img);
        let col = |x: u32| (1..200).filter(|&y| (out.get_pixel(x, y)[0] > 128) != (out.get_pixel(x, y - 1)[0] > 128)).count();
        assert!(col(195) < col(5), "{} {}", col(5), col(195));
        let a = Warp { horizontal: 30.0, ..Warp::default() }.fill_scale(400.0, 300.0);
        let b = Warp { horizontal: 90.0, ..Warp::default() }.fill_scale(400.0, 300.0);
        assert!(a > 1.0 && b > a, "{a} {b}");
    }
}
