//! Text boxes placed anywhere on the photo, as many as wanted, each with
//! its own text, font, size and colour, and an optional box behind it.
//! The place is a fraction of the whole photo (the middle of the box), so
//! it stays on the same spot through crop and any saved size.

use ab_glyph::FontRef;
use image::RgbaImage;

use crate::caption::Align;
use crate::fonts::FontEntry;
use crate::text_letters::Letters;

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
    /// Turn in degrees, clockwise, around the middle of the box.
    pub angle: f32,
    /// Thickness of the line around each letter, in letter heights (0 is none).
    pub outline: f32,
    pub outline_color: [u8; 3],
    /// Bend in degrees: positive arches up, negative hangs down, 360 is a
    /// full circle.
    pub arc: f32,
    /// Width of the room for the text, as a fraction of the finished
    /// picture's longest side: the words go onto as many lines as it takes
    /// to fit. 0 leaves the box as wide as its text.
    pub width: f32,
    /// How heavy the letters are (300 light, 400 regular, 700 bold; see
    /// font_weight). 0 leaves the font as it is.
    pub weight: f32,
    /// How far apart the lines are, as a multiple of the font's own
    /// spacing.
    pub line_spacing: f32,
}

/// The letters of a box placed on a picture.
struct Placed {
    letters: Letters,
    /// Top left of the letters.
    origin: [f32; 2],
    /// The box (x, y, width, height).
    rect: [f32; 4],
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
            angle: 0.0,
            outline: 0.0,
            outline_color: [0, 0, 0],
            arc: 0.0,
            width: 0.0,
            weight: 0.0,
            line_spacing: 1.0,
        }
    }
}

impl TextBox {
    /// The letters and the box on a picture whose longest side is `base`,
    /// the middle of the box at `centre`.
    fn layout(&self, font: &FontRef, base: f32, centre: [f32; 2]) -> Placed {
        let px = self.px(base);
        // With a set width the words are put on lines that fit it.
        let room = self.width.max(0.0) * base;
        let spacing = self.line_spacing.clamp(0.3, 4.0);
        let letters = if room > 0.0 {
            let fitted = crate::text_wrap::wrap(&self.text, room, |s| crate::camera_info::width(font, px, s));
            Letters::place_spaced(font, px, &fitted, self.align, self.arc, spacing)
        } else {
            Letters::place_spaced(font, px, &self.text, self.align, self.arc, spacing)
        };
        let pad = if self.background { self.padding.max(0.0) * px } else { 0.0 };
        // The box keeps its set width when the lines are shorter; the
        // lines sit in it by the alignment.
        let inner = letters.size[0].max(room);
        let spare = inner - letters.size[0];
        let dx = match self.align {
            Align::Left => 0.0,
            Align::Center => spare / 2.0,
            Align::Right => spare,
        };
        let (w, h) = (inner + 2.0 * pad, letters.size[1] + 2.0 * pad);
        let (x, y) = (centre[0] - w / 2.0, centre[1] - h / 2.0);
        Placed { letters, origin: [x + pad + dx, y + pad], rect: [x, y, w, h] }
    }

    /// The space around the text inside the box, on each side, as a
    /// fraction of the finished picture's longest side.
    pub fn pad_fraction(&self) -> f32 {
        if self.background { self.padding.max(0.0) * self.size } else { 0.0 }
    }

    /// Letter height in pixels.
    fn px(&self, base: f32) -> f32 {
        (self.size * base).max(4.0)
    }

    /// The font at this box's weight, and how much thicker its letters
    /// still have to be drawn on every side, in letter heights (for a font
    /// without a weight range of its own).
    fn font_at_weight<'a>(&self, bytes: &'a [u8]) -> Option<(FontRef<'a>, f32)> {
        let mut font = FontRef::try_from_slice(bytes).ok()?;
        let thicker = crate::font_weight::apply(&mut font, self.weight);
        Some((font, thicker))
    }

    /// Where the box sits on `out` (x, y, width, height), `None` when empty.
    pub fn rect(&self, ow: f32, oh: f32, centre: [f32; 2]) -> Option<[f32; 4]> {
        if self.text.trim().is_empty() {
            return None;
        }
        let bytes = crate::fonts::font_bytes(&self.font)?;
        let (font, _) = self.font_at_weight(&bytes)?;
        Some(self.layout(&font, ow.max(oh), centre).rect)
    }

    /// Draw onto `out` with its middle at `centre` (pixels of `out`).
    pub fn draw(&self, out: &mut RgbaImage, centre: [f32; 2]) {
        let base = out.width().max(out.height()) as f32;
        if is_level(self.angle) {
            self.draw_flat(out, centre, base);
            return;
        }
        let Some([_, _, w, h]) = self.rect(out.width() as f32, out.height() as f32, centre) else { return };
        // The level box on a layer of its own (room left for the shadow and
        // the outline), then turned onto `out`.
        let m = self.px(base) * (1.0 + self.outline.max(0.0));
        let (lw, lh) = ((w + 2.0 * m).ceil() as u32, (h + 2.0 * m).ceil() as u32);
        let mut layer = RgbaImage::new(lw.max(1), lh.max(1));
        let mid = [lw as f32 / 2.0, lh as f32 / 2.0];
        self.draw_flat(&mut layer, mid, base);
        turn_onto(out, &layer, mid, centre, self.angle);
    }

    fn draw_flat(&self, out: &mut RgbaImage, centre: [f32; 2], base: f32) {
        if self.text.trim().is_empty() {
            return;
        }
        let Some(bytes) = crate::fonts::font_bytes(&self.font) else { return };
        let Some((font, thicker)) = self.font_at_weight(&bytes) else { return };
        let Placed { letters, origin, rect: [x, y, w, h] } = self.layout(&font, base, centre);
        if self.background {
            let r = self.corners.clamp(0.0, 0.5) * w.min(h);
            fill_box(out, [x, y, w, h], r, self.fill, self.fill_opacity.clamp(0.0, 1.0));
        }
        let px = self.px(base);
        let line = self.outline.max(0.0) * px;
        // Heavier letters for a font that has no heavier cut of its own.
        let bold = thicker * px;
        let mask = |shift: f32| {
            let m = letters.mask(&font, [origin[0] + shift, origin[1] + shift], line + bold)?;
            Some(if bold > 0.0 { m.grown(bold) } else { m })
        };
        let Some(fill) = mask(0.0) else { return };
        if self.shadow {
            // The shadow of the letters with their outline.
            if let Some(m) = mask((px * 0.06).max(1.0)) {
                let m = if line > 0.0 { m.grown(line) } else { m };
                m.paint(out, [0, 0, 0], |_, _| 0.55);
            }
        }
        // Letter strokes are about a tenth of the letter height thick.
        let stroke = (px * 0.12).max(1.5);
        let strength = |x: i64, y: i64| if self.chalk { crate::pointer::chalk_keep(x as f32, y as f32, stroke) } else { 1.0 };
        if line > 0.0 {
            fill.grown(line).paint(out, self.outline_color, strength);
        }
        fill.paint(out, self.color, strength);
    }
}

/// No turn worth drawing.
fn is_level(angle: f32) -> bool {
    let a = angle.rem_euclid(360.0);
    a < 1e-3 || 360.0 - a < 1e-3
}

/// `p` turned by `angle` degrees clockwise (y grows downwards).
pub fn turn(p: [f32; 2], angle: f32) -> [f32; 2] {
    let (s, c) = angle.to_radians().sin_cos();
    [p[0] * c - p[1] * s, p[0] * s + p[1] * c]
}

/// Paint `layer`, turned `angle` degrees around its point `mid`, onto `out`
/// with that point at `centre`. Smooth (bilinear) sampling.
fn turn_onto(out: &mut RgbaImage, layer: &RgbaImage, mid: [f32; 2], centre: [f32; 2], angle: f32) {
    let (lw, lh) = (layer.width() as f32, layer.height() as f32);
    let corners = [[0.0, 0.0], [lw, 0.0], [0.0, lh], [lw, lh]].map(|q| {
        let t = turn([q[0] - mid[0], q[1] - mid[1]], angle);
        [t[0] + centre[0], t[1] + centre[1]]
    });
    let (x0, x1) = corners.iter().fold((f32::MAX, f32::MIN), |(a, b), q| (a.min(q[0]), b.max(q[0])));
    let (y0, y1) = corners.iter().fold((f32::MAX, f32::MIN), |(a, b), q| (a.min(q[1]), b.max(q[1])));
    let x0 = (x0.floor() as i64).max(0);
    let y0 = (y0.floor() as i64).max(0);
    let x1 = (x1.ceil() as i64).min(out.width() as i64 - 1);
    let y1 = (y1.ceil() as i64).min(out.height() as i64 - 1);
    let get = |x: i64, y: i64| -> [f32; 4] {
        if x < 0 || y < 0 || x >= layer.width() as i64 || y >= layer.height() as i64 {
            return [0.0; 4];
        }
        let p = layer.get_pixel(x as u32, y as u32);
        let a = p[3] as f32 / 255.0;
        [p[0] as f32 * a, p[1] as f32 * a, p[2] as f32 * a, a]
    };
    for y in y0..=y1 {
        for x in x0..=x1 {
            let d = [x as f32 + 0.5 - centre[0], y as f32 + 0.5 - centre[1]];
            let l = turn(d, -angle);
            let (sx, sy) = (l[0] + mid[0] - 0.5, l[1] + mid[1] - 0.5);
            let (fx, fy) = (sx.floor(), sy.floor());
            let (tx, ty) = (sx - fx, sy - fy);
            let (ix, iy) = (fx as i64, fy as i64);
            let mut acc = [0.0f32; 4];
            for (dx, dy, wgt) in [(0, 0, (1.0 - tx) * (1.0 - ty)), (1, 0, tx * (1.0 - ty)), (0, 1, (1.0 - tx) * ty), (1, 1, tx * ty)] {
                let v = get(ix + dx, iy + dy);
                for k in 0..4 {
                    acc[k] += v[k] * wgt;
                }
            }
            if acc[3] <= 1e-4 {
                continue;
            }
            let color = [0, 1, 2].map(|k| (acc[k] / acc[3]).round().clamp(0.0, 255.0) as u8);
            crate::camera_info::paint(out, x, y, color, acc[3].min(1.0));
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
    fn a_set_width_puts_the_words_on_lines_that_fit() {
        let t = TextBox { text: "one two three four five six seven eight".into(), size: 0.05, ..TextBox::default() };
        let free = t.rect(400.0, 400.0, [200.0, 200.0]).unwrap();
        let narrow = TextBox { width: 0.3, ..t.clone() };
        let r = narrow.rect(400.0, 400.0, [200.0, 200.0]).unwrap();
        // The box is as wide as asked (0.3 of 400), taller than one line,
        // and still around its middle.
        assert!((r[2] - 120.0).abs() < 0.01 && r[3] > free[3] * 2.5, "{r:?} {free:?}");
        assert!((r[0] + r[2] / 2.0 - 200.0).abs() < 0.01 && (r[1] + r[3] / 2.0 - 200.0).abs() < 0.01);
        let mut out = RgbaImage::new(400, 400);
        narrow.draw(&mut out, [200.0, 200.0]);
        let [x0, y0, x1, y1] = drawn(&out);
        assert!(x0 as f32 >= r[0] - 1.0 && x1 as f32 <= r[0] + r[2] + 1.0 && y0 as f32 >= r[1] - 1.0 && y1 as f32 <= r[1] + r[3] + 1.0);
        // Narrower still: more lines. Wider than the text: one line, and
        // the box keeps the width asked for.
        let tall = TextBox { width: 0.15, ..t.clone() }.rect(400.0, 400.0, [200.0, 200.0]).unwrap();
        assert!(tall[3] > r[3]);
        let wide = TextBox { width: 0.9, ..t.clone() }.rect(400.0, 400.0, [200.0, 200.0]).unwrap();
        assert!((wide[2] - 360.0).abs() < 0.01 && (wide[3] - free[3]).abs() < 0.01);
        // In a wide box the alignment moves the line: right ends at the
        // box's right side, left starts at its left side.
        let ink = |align| {
            let mut out = RgbaImage::new(400, 400);
            TextBox { width: 0.9, text: "one two".into(), align, ..t.clone() }.draw(&mut out, [200.0, 200.0]);
            drawn(&out)
        };
        let (l, c, rt) = (ink(Align::Left), ink(Align::Center), ink(Align::Right));
        assert!(l[0] < 30 && rt[2] > 370 && l[0] < c[0] && c[0] < rt[0], "{l:?} {c:?} {rt:?}");
        // A frame's padding goes around the set width.
        let framed = TextBox { width: 0.3, background: true, padding: 1.0, ..t }.rect(400.0, 400.0, [200.0, 200.0]).unwrap();
        assert!((framed[2] - 160.0).abs() < 0.01, "{framed:?}");
    }

    #[test]
    fn line_spacing_moves_the_lines_apart_and_weight_thickens_the_letters() {
        let t = TextBox { text: "one\ntwo\nthree".into(), size: 0.05, ..TextBox::default() };
        let own = t.rect(400.0, 400.0, [200.0, 200.0]).unwrap();
        let wide = TextBox { line_spacing: 1.5, ..t.clone() }.rect(400.0, 400.0, [200.0, 200.0]).unwrap();
        let tight = TextBox { line_spacing: 0.8, ..t.clone() }.rect(400.0, 400.0, [200.0, 200.0]).unwrap();
        // Three lines: two gaps between them change, the last line keeps its room.
        let line = own[3] / 3.0;
        assert!((wide[3] - (own[3] + 2.0 * 0.5 * line)).abs() < 0.01, "{own:?} {wide:?}");
        assert!((tight[3] - (own[3] - 2.0 * 0.2 * line)).abs() < 0.01, "{own:?} {tight:?}");
        assert!((wide[2] - own[2]).abs() < 0.01);
        // One line: spacing changes nothing.
        let one = TextBox { text: "one".into(), ..t.clone() };
        assert_eq!(one.rect(400.0, 400.0, [200.0, 200.0]), TextBox { line_spacing: 2.0, ..one }.rect(400.0, 400.0, [200.0, 200.0]));
        // Bold on the built-in font (no weight range of its own): more
        // ink, on the same place.
        let ink = |t: &TextBox| {
            let mut out = RgbaImage::new(400, 400);
            t.draw(&mut out, [200.0, 200.0]);
            (out.pixels().map(|p| p[3] as u64).sum::<u64>(), drawn(&out))
        };
        let (plain, at) = ink(&t);
        let (bold, bold_at) = ink(&TextBox { weight: 700.0, ..t.clone() });
        assert!(bold as f32 > plain as f32 * 1.2, "{plain} {bold}");
        assert!(at[0] - bold_at[0] <= 2 && bold_at[2] - at[2] <= 2, "{at:?} {bold_at:?}");
        // Regular and lighter leave it as it is.
        assert_eq!(ink(&TextBox { weight: 400.0, ..t.clone() }).0, plain);
        assert_eq!(ink(&TextBox { weight: 200.0, ..t }).0, plain);
    }

    #[test]
    fn a_turned_box_stands_up_when_turned_a_quarter() {
        let t = TextBox { text: "Wide text here".into(), size: 0.05, background: true, ..TextBox::default() };
        let mut flat = RgbaImage::new(400, 400);
        t.draw(&mut flat, [200.0, 200.0]);
        let mut up = RgbaImage::new(400, 400);
        TextBox { angle: 90.0, ..t.clone() }.draw(&mut up, [200.0, 200.0]);
        let [a0, b0, a1, b1] = drawn(&flat);
        let [c0, d0, c1, d1] = drawn(&up);
        // Width and height swap, and the middle stays put.
        assert!(((a1 - a0) as i32 - (d1 - d0) as i32).abs() <= 3 && ((b1 - b0) as i32 - (c1 - c0) as i32).abs() <= 3, "{a0} {b0} {a1} {b1} / {c0} {d0} {c1} {d1}");
        assert!((((c0 + c1) / 2) as i32 - 200).abs() <= 2 && (((d0 + d1) / 2) as i32 - 200).abs() <= 2);
        // A full turn draws the same as none.
        let mut full = RgbaImage::new(400, 400);
        TextBox { angle: 360.0, ..t }.draw(&mut full, [200.0, 200.0]);
        assert_eq!(full, flat);
    }

    #[test]
    fn an_outline_goes_around_the_letters_in_its_own_colour() {
        let t = TextBox { text: "Hi".into(), size: 0.2, ..TextBox::default() };
        let draw = |t: &TextBox| {
            let mut out = RgbaImage::new(400, 300);
            t.draw(&mut out, [200.0, 150.0]);
            out
        };
        let plain = draw(&t);
        let lined = draw(&TextBox { outline: 0.1, outline_color: [200, 0, 0], ..t.clone() });
        let ([a0, b0, a1, b1], [c0, d0, c1, d1]) = (drawn(&plain), drawn(&lined));
        // Letters are 80 px high, so the line is 8 px on every side.
        for (inner, outer) in [(a0, c0), (b0, d0), (c1, a1), (d1, b1)] {
            assert!((7..=9).contains(&(inner as i32 - outer as i32)), "{inner} {outer}");
        }
        // The letters keep their colour, with the line around them.
        for (x, y, p) in plain.enumerate_pixels() {
            if p[3] == 255 {
                assert_eq!(lined.get_pixel(x, y).0, [255, 255, 255, 255]);
            }
        }
        assert_eq!(lined.get_pixel(a0 - 3, (b0 + b1) / 2).0, [200, 0, 0, 255]);
        // Away from the letters there is nothing: no pixel further than the
        // line from any ink, also between words and along an arc.
        for arc in [0.0, 120.0, -90.0] {
            let t = TextBox { text: "Hi  Ho".into(), size: 0.1, arc, ..t.clone() };
            let (plain, lined) = (draw(&t), draw(&TextBox { outline: 0.1, ..t.clone() }));
            let ink: Vec<(i32, i32)> = plain.enumerate_pixels().filter(|(_, _, p)| p[3] > 0).map(|(x, y, _)| (x as i32, y as i32)).collect();
            for (x, y, _) in lined.enumerate_pixels().filter(|(_, _, p)| p[3] > 0) {
                let near = ink.iter().any(|(a, b)| (a - x as i32).pow(2) + (b - y as i32).pow(2) <= 36);
                assert!(near, "arc {arc}: paint at {x} {y}, far from the letters");
            }
        }
    }

    #[test]
    fn a_bent_text_stays_on_its_place_and_fits_its_box() {
        for arc in [90.0, -200.0] {
            let t = TextBox { text: "Along a curved line".into(), size: 0.05, arc, ..TextBox::default() };
            let mut out = RgbaImage::new(600, 600);
            t.draw(&mut out, [300.0, 300.0]);
            let [x, y, w, h] = t.rect(600.0, 600.0, [300.0, 300.0]).unwrap();
            assert!((x + w / 2.0 - 300.0).abs() < 0.01 && (y + h / 2.0 - 300.0).abs() < 0.01);
            let [x0, y0, x1, y1] = drawn(&out);
            assert!(x0 as f32 >= x - 1.0 && y0 as f32 >= y - 1.0 && x1 as f32 <= x + w + 1.0 && y1 as f32 <= y + h + 1.0);
        }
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
