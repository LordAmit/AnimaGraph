//! A colored border around the output. It can be even on all sides, keep
//! the picture's shape, or pad the picture out to a chosen aspect ratio
//! without changing the picture itself.

use image::{Rgba, RgbaImage};

use crate::crop::Aspect;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BorderFit {
    /// Same thickness on every side.
    Even,
    /// Thicker on the long sides so the output keeps the picture's shape.
    KeepShape,
    /// Padded out to this aspect ratio, picture centered.
    Ratio(Aspect),
    /// Instant-photo frame: thin top and sides, deep bottom strip.
    Polaroid,
    /// Postcard: the picture centred on a white 16:9 card (9:16 for a tall
    /// picture), the same margin above and below and wider ones at the sides.
    Postcard,
}

/// The bottom strip of the instant-photo frame is this many times the sides
/// (the default; the person can change it).
pub const POLAROID_BOTTOM: f32 = 3.6;
/// Range offered for the bottom strip, in times the sides.
pub const POLAROID_BOTTOM_RANGE: std::ops::RangeInclusive<f32> = 0.5..=8.0;
/// The postcard's card.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Card {
    /// 16:9, standing (9:16) for a tall picture.
    #[default]
    Wide,
    /// An Instagram post at its tallest, 4:5 (1080 x 1350), whatever the picture.
    InstagramPost,
}

impl Card {
    pub const ALL: [Card; 2] = [Card::Wide, Card::InstagramPost];

    pub fn label(self) -> &'static str {
        match self {
            Card::Wide => "16:9",
            Card::InstagramPost => "Instagram post 4:5",
        }
    }

    /// Width ÷ height of the card for a `w` x `h` picture.
    pub fn ratio(self, w: f32, h: f32) -> f32 {
        match self {
            Card::Wide if w >= h => 16.0 / 9.0,
            Card::Wide => 9.0 / 16.0,
            Card::InstagramPost => 4.0 / 5.0,
        }
    }
}

/// Card proportions of real instant films, as height ÷ width.
pub const INSTANT_CARDS: [(&str, f32, &str); 3] = [
    ("Square instant", 107.0 / 88.0, "Square picture card, about 88 × 107 mm"),
    ("Mini instant", 86.0 / 54.0, "Small tall card, about 54 × 86 mm"),
    ("Wide instant", 86.0 / 108.0, "Wide card, about 108 × 86 mm"),
];

impl BorderFit {
    pub fn label(self) -> &'static str {
        match self {
            BorderFit::Even => "Even",
            BorderFit::Polaroid => "Polaroid",
            BorderFit::Postcard => "Postcard",
            BorderFit::KeepShape => "Keep shape",
            BorderFit::Ratio(a) => a.label(),
        }
    }
}

/// Aspect ratios offered as border targets.
pub const RATIO_CHOICES: [Aspect; 8] = [
    Aspect::Square,
    Aspect::Portrait45,
    Aspect::Portrait34,
    Aspect::Portrait23,
    Aspect::Story,
    Aspect::Classic43,
    Aspect::Photo32,
    Aspect::Wide,
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Border {
    pub enabled: bool,
    /// Thickness as a fraction of the picture's shorter side.
    pub size: f32,
    pub color: [u8; 3],
    pub fit: BorderFit,
    /// Polaroid: depth of the bottom strip in times the top and sides.
    pub bottom: f32,
    /// Polaroid: output height ÷ width to reach. When set, the bottom strip
    /// is sized to reach it and `bottom` is not used.
    pub target: Option<f32>,
    /// Rounded photo corners: radius as a fraction of the photo's shorter side.
    pub radius: f32,
    /// Paper corner mounts holding the photo, their length along each edge
    /// (fraction of the photo's shorter side) and colour.
    pub mounts: bool,
    pub mount_size: f32,
    pub mount_color: [u8; 3],
    /// Which sides get the border: top, right, bottom, left (not used by
    /// the Polaroid frame).
    pub sides: [bool; 4],
    /// Postcard: the card's proportions.
    pub card: Card,
}

/// Names of the sides, in the order of `Border::sides`.
pub const SIDES: [&str; 4] = ["Top", "Right", "Bottom", "Left"];

pub const DEFAULT_MOUNT_SIZE: f32 = 0.1;
pub const DEFAULT_MOUNT_COLOR: [u8; 3] = [28, 28, 30];

pub const DEFAULT_SIZE: f32 = 0.05;

impl Default for Border {
    fn default() -> Self {
        Self {
            enabled: false,
            size: DEFAULT_SIZE,
            color: [255, 255, 255],
            fit: BorderFit::Even,
            bottom: POLAROID_BOTTOM,
            target: None,
            radius: 0.0,
            mounts: false,
            mount_size: DEFAULT_MOUNT_SIZE,
            mount_color: DEFAULT_MOUNT_COLOR,
            sides: [true; 4],
            card: Card::Wide,
        }
    }
}

impl Border {
    /// Cream instant-photo frame.
    pub fn polaroid() -> Self {
        Self { enabled: true, size: 0.075, color: [250, 248, 242], fit: BorderFit::Polaroid, ..Self::default() }
    }

    /// White postcard. A 3:2 photo gets a margin above and below of about
    /// an eighth of its height, as in the person's sample card.
    pub fn postcard() -> Self {
        Self { enabled: true, size: 0.124, color: [255, 255, 255], fit: BorderFit::Postcard, ..Self::default() }
    }

    /// Depth of the Polaroid bottom strip, in times the sides, for a
    /// `w` x `h` picture: the chosen depth, or the one that reaches the
    /// target ratio (limited to what the slider offers).
    pub fn polaroid_bottom(&self, w: f32, h: f32) -> f32 {
        let b = self.size.max(0.0) * w.min(h);
        let (lo, hi) = (*POLAROID_BOTTOM_RANGE.start(), *POLAROID_BOTTOM_RANGE.end());
        match self.target {
            Some(t) if b > 0.0 => ((t * (w + 2.0 * b) - h) / b - 1.0).clamp(lo, hi),
            _ => self.bottom,
        }
    }

    /// Whether the target ratio is reached (it may need a strip deeper or
    /// shallower than the slider allows).
    pub fn polaroid_target_reached(&self, w: f32, h: f32) -> bool {
        let Some(t) = self.target else { return true };
        let [ow, oh, _, _] = self.layout(w, h);
        ow > 0.0 && (oh / ow - t).abs() < 0.005
    }

    /// Output size and where the picture sits in it, for a `w` x `h` picture:
    /// (output width, output height, left offset, top offset).
    pub fn layout(&self, w: f32, h: f32) -> [f32; 4] {
        if !self.enabled {
            return [w, h, 0.0, 0.0];
        }
        let b = self.size.max(0.0) * w.min(h);
        if self.fit == BorderFit::Polaroid {
            return [w + 2.0 * b, h + b * (1.0 + self.polaroid_bottom(w, h)), b, b];
        }
        if self.fit == BorderFit::Postcard {
            // The margin all round first, then padded out to the card, the
            // same on both sides: wider sides, or deeper top and bottom.
            let (mut left, mut top) = (b, b);
            let card = self.card.ratio(w, h);
            let (ow, oh) = (w + 2.0 * left, h + 2.0 * top);
            if ow / oh < card {
                left += (oh * card - ow) / 2.0;
            } else {
                top += (ow / card - oh) / 2.0;
            }
            return [w + 2.0 * left, h + 2.0 * top, left, top];
        }
        // Border on each side (top, right, bottom, left); sides switched off get none.
        let (across, down) = match self.fit {
            BorderFit::KeepShape => {
                let s = 2.0 * b / w.min(h);
                (w * s / 2.0, h * s / 2.0)
            }
            _ => (b, b),
        };
        let on = |i: usize, v: f32| if self.sides[i] { v } else { 0.0 };
        let mut m = [on(0, down), on(1, across), on(2, down), on(3, across)];
        if let BorderFit::Ratio(a) = self.fit {
            if let Some(r) = a.ratio(w as u32, h as u32) {
                let (ow, oh) = (w + m[1] + m[3], h + m[0] + m[2]);
                // Padding to reach the ratio goes to the sides that are on
                // (to both when neither is: the ratio comes first).
                let spread = |m: &mut [f32; 4], a: usize, b: usize, extra: f32| match (self.sides[a], self.sides[b]) {
                    (true, false) => m[a] += extra,
                    (false, true) => m[b] += extra,
                    _ => {
                        m[a] += extra / 2.0;
                        m[b] += extra / 2.0;
                    }
                };
                if ow / oh < r {
                    spread(&mut m, 3, 1, oh * r - ow);
                } else {
                    spread(&mut m, 0, 2, ow / r - oh);
                }
            }
        }
        [w + m[1] + m[3], h + m[0] + m[2], m[3], m[0]]
    }

    pub fn apply(&self, img: &RgbaImage) -> RgbaImage {
        if !self.enabled {
            return img.clone();
        }
        let (w, h) = img.dimensions();
        let [ow, oh, ox, oy] = self.layout(w as f32, h as f32);
        let (ow, oh) = (ow.round() as u32, oh.round() as u32);
        let (ox, oy) = (ox.round() as i64, oy.round() as i64);
        let [r, g, b] = self.color;
        let mut out = RgbaImage::from_pixel(ow.max(w), oh.max(h), Rgba([r, g, b, 255]));
        image::imageops::replace(&mut out, img, ox, oy);
        crate::corners::apply(&mut out, [ox as f32, oy as f32, w as f32, h as f32], self);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn even_border_adds_the_same_on_every_side() {
        let b = Border { enabled: true, size: 0.1, ..Border::default() };
        let out = b.apply(&RgbaImage::new(200, 100));
        assert_eq!(out.dimensions(), (220, 120));
        assert_eq!(out.get_pixel(0, 0)[0], 255);
        assert_eq!(out.get_pixel(110, 60)[0], 0);
    }

    #[test]
    fn keep_shape_keeps_the_ratio() {
        let b = Border { enabled: true, size: 0.1, fit: BorderFit::KeepShape, ..Border::default() };
        let [w, h, _, _] = b.layout(200.0, 100.0);
        assert!((w / h - 2.0).abs() < 1e-4);
    }

    #[test]
    fn ratio_pads_to_target_without_resizing_the_picture() {
        let b = Border { enabled: true, size: 0.0, fit: BorderFit::Ratio(Aspect::Square), ..Border::default() };
        let out = b.apply(&RgbaImage::new(160, 90));
        assert_eq!(out.dimensions(), (160, 160));
        // Picture is centered: 35 px bands above and below.
        let story = Border { fit: BorderFit::Ratio(Aspect::Story), size: 0.05, ..b };
        let [w, h, ox, oy] = story.layout(160.0, 90.0);
        assert!((w / h - 9.0 / 16.0).abs() < 1e-4);
        assert!((ox - 0.0).abs() > 0.0 || oy > 0.0);
        assert!(w >= 160.0 && h >= 90.0);
    }

    #[test]
    fn polaroid_has_a_deep_bottom_strip() {
        let b = Border::polaroid();
        let [w, h, ox, oy] = b.layout(400.0, 400.0);
        let side = 0.075 * 400.0;
        assert!((ox - side).abs() < 1e-3 && (oy - side).abs() < 1e-3);
        assert!((w - (400.0 + 2.0 * side)).abs() < 1e-3);
        let bottom = h - oy - 400.0;
        assert!((bottom - side * POLAROID_BOTTOM).abs() < 1e-3);
        let out = b.apply(&RgbaImage::from_pixel(400, 400, Rgba([0, 0, 0, 255])));
        // Picture sits at the top-left offset; the bottom strip is frame color.
        assert_eq!(out.get_pixel(30, 30)[0], 0);
        assert_eq!(out.get_pixel(230, out.height() - 10)[0], 250);
    }

    #[test]
    fn polaroid_bottom_strip_and_target_ratio() {
        let mut b = Border::polaroid();
        b.bottom = 1.0;
        let [w, h, ox, _] = b.layout(400.0, 600.0);
        // A 1x strip is as deep as the sides.
        assert!((h - 600.0 - 2.0 * ox).abs() < 1e-3);
        assert!((w - 460.0).abs() < 1e-3);
        // A target ratio sizes the strip to reach it.
        b.target = Some(86.0 / 54.0);
        let [w, h, _, _] = b.layout(400.0, 600.0);
        assert!((h / w - 86.0 / 54.0).abs() < 1e-3);
        assert!(b.polaroid_target_reached(400.0, 600.0));
        // A wide card cannot be reached by a tall picture: limited, and reported.
        b.target = Some(0.8);
        assert!(!b.polaroid_target_reached(400.0, 600.0));
        assert!((b.polaroid_bottom(400.0, 600.0) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn rounded_corners_and_mounts_are_drawn_in_the_border() {
        let photo = RgbaImage::from_pixel(200, 100, Rgba([0, 0, 0, 255]));
        let b = Border { enabled: true, size: 0.1, radius: 0.2, ..Border::default() };
        let out = b.apply(&photo);
        // Photo starts at (10, 10); its very corner is now border colour.
        assert_eq!(out.get_pixel(10, 10)[0], 255);
        assert_eq!(out.get_pixel(110, 60)[0], 0);
        let m = Border { radius: 0.0, mounts: true, mount_color: [200, 0, 0], ..b };
        let out = m.apply(&photo);
        assert_eq!(out.get_pixel(11, 11).0[..3], [200, 0, 0]);
        assert_eq!(out.get_pixel(110, 60)[0], 0);
    }

    #[test]
    fn sides_can_be_switched_off() {
        // Top and bottom only.
        let b = Border { enabled: true, size: 0.1, sides: [true, false, true, false], ..Border::default() };
        assert_eq!(b.layout(200.0, 100.0), [200.0, 120.0, 0.0, 10.0]);
        let out = b.apply(&RgbaImage::new(200, 100));
        assert_eq!(out.dimensions(), (200, 120));
        assert_eq!(out.get_pixel(0, 5)[0], 255);
        assert_eq!(out.get_pixel(0, 60)[0], 0);
        // Left only.
        let l = Border { sides: [false, false, false, true], ..b };
        assert_eq!(l.layout(200.0, 100.0), [210.0, 100.0, 10.0, 0.0]);
        // A ratio pads only the sides that are on.
        let r = Border { fit: BorderFit::Ratio(Aspect::Square), sides: [true, true, true, false], ..b };
        let [w, h, ox, oy] = r.layout(200.0, 100.0);
        assert!((w - h).abs() < 1e-3 && ox == 0.0 && oy > 10.0, "{w} {h} {ox} {oy}");
        // The Polaroid frame keeps all its sides.
        let p = Border { sides: [false; 4], ..Border::polaroid() };
        assert_eq!(p.layout(400.0, 400.0), Border::polaroid().layout(400.0, 400.0));
    }

    #[test]
    fn a_postcard_is_a_centred_sixteen_by_nine_card() {
        let p = Border::postcard();
        for (w, h) in [(400.0, 300.0), (600.0, 400.0), (900.0, 300.0), (400.0, 400.0), (300.0, 450.0), (200.0, 500.0)] {
            let [ow, oh, ox, oy] = p.layout(w, h);
            let want = if w >= h { 16.0 / 9.0 } else { 9.0 / 16.0 };
            assert!((ow / oh - want).abs() < 1e-4, "{w}x{h}: {ow}x{oh}");
            // Centred, with at least the chosen margin everywhere.
            let (right, bottom) = (ow - ox - w, oh - oy - h);
            assert!((right - ox).abs() < 1e-3 && (bottom - oy).abs() < 1e-3, "{w}x{h}");
            assert!(ox >= 0.12 * w.min(h) - 1e-3 && oy >= 0.12 * w.min(h) - 1e-3, "{w}x{h}: {ox} {oy}");
        }
        // The person's sample: a 3:2 photo 1422 x 946 on a 2096 x 1179 card,
        // 117 above and below, 337 at the sides.
        let [ow, oh, ox, oy] = p.layout(1422.0, 946.0);
        assert!((ow - 2096.0).abs() < 25.0 && (oh - 1179.0).abs() < 15.0, "{ow}x{oh}");
        assert!((oy - 117.0).abs() < 8.0 && (ox - 337.0).abs() < 15.0, "{ox} {oy}");
        // An Instagram post card is 4:5 for a wide or a tall photo, photo centred.
        let ig = Border { card: Card::InstagramPost, ..p };
        for (w, h) in [(1500.0, 1000.0), (1000.0, 1500.0), (1000.0, 1000.0)] {
            let [ow, oh, ox, oy] = ig.layout(w, h);
            assert!((ow / oh - 0.8).abs() < 1e-4, "{w}x{h}: {ow}x{oh}");
            assert!((ow - ox - w - ox).abs() < 1e-3 && (oh - oy - h - oy).abs() < 1e-3);
            assert!(ox >= 0.124 * w.min(h) - 1e-3 && oy >= 0.124 * w.min(h) - 1e-3);
        }
        // Switched-off sides do not apply: a postcard has a margin all round.
        let q = Border { sides: [false; 4], ..p };
        assert_eq!(q.layout(400.0, 300.0), p.layout(400.0, 300.0));
    }

    #[test]
    fn disabled_changes_nothing() {
        let img = RgbaImage::new(30, 20);
        assert_eq!(Border::default().apply(&img).dimensions(), (30, 20));
    }
}
