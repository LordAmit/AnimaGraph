//! Copying a text box and pasting it on the same or another photo, with its
//! whole look. Its words also go to the computer's clipboard, so they can be
//! pasted in other apps, and so a later copy made elsewhere takes over.

use eframe::egui::{self, Event, Rect, pos2, vec2};

use crate::app::{StudioApp, Tool, View};
use crate::border::Border;
use crate::crop::CropRect;
use crate::text_box::TextBox;

/// How far from a box at the same spot a pasted one is put (photo fractions).
const STEP: f32 = 0.03;

/// Where to paste `t` among `there` on a photo of `size` pixels: the same
/// spot (also on the border), with all of it on the finished picture, and
/// not exactly on top of another box.
fn spot(t: &TextBox, there: &[TextBox], size: [f32; 2], crop: CropRect, border: &Border) -> [f32; 2] {
    let (w, h) = (crop.w * size[0], crop.h * size[1]);
    let [ow, oh, ox, oy] = border.layout(w, h);
    let half = t.rect(ow, oh, [0.0, 0.0]).map_or(vec2(0.0, 0.0), |r| crate::keep_inside::reach(vec2(r[2], r[3]), t.angle));
    let inside = |p: [f32; 2]| {
        let c = pos2(ox + (p[0] - crop.x) * size[0], oy + (p[1] - crop.y) * size[1]);
        let c = crate::keep_inside::middle(c, half, Rect::from_min_size(pos2(0.0, 0.0), vec2(ow, oh)));
        [crop.x + (c.x - ox) / size[0], crop.y + (c.y - oy) / size[1]]
    };
    let mut at = inside(t.at);
    for _ in 0..20 {
        if !there.iter().any(|o| (o.at[0] - at[0]).abs() < STEP / 2.0 && (o.at[1] - at[1]).abs() < STEP / 2.0) {
            break;
        }
        at = inside([at[0] + STEP, at[1] + STEP]);
    }
    at
}

impl StudioApp {
    /// Copy the picked text box.
    pub fn copy_text_box(&mut self, ctx: &egui::Context) {
        let Some(t) = self.text_sel.and_then(|i| self.caption.texts.get(i)).filter(|t| !t.text.trim().is_empty()) else { return };
        ctx.copy_text(t.text.clone());
        self.copied_text = Some(t.clone());
        self.status = "Text copied. Open another photo and paste it there.".into();
    }

    /// Put the copied text box on the photo shown now and pick it.
    pub fn paste_text_box(&mut self) {
        let (Some(t), Some(s)) = (self.copied_text.clone(), &self.scene) else { return };
        let at = spot(&t, &self.caption.texts, [s.full.width() as f32, s.full.height() as f32], s.crop, &self.border);
        self.view = View::Edit;
        self.pick_tool(Tool::Text);
        self.caption.texts.push(TextBox { at, ..t });
        self.text_sel = Some(self.caption.texts.len() - 1);
        self.status = "Text pasted.".into();
    }

    /// Cmd/Ctrl+C and Cmd/Ctrl+V. While typing they belong to the text
    /// field, except copying with nothing marked there: that copies the box.
    pub fn text_clipboard_keys(&mut self, ctx: &egui::Context) {
        if self.layout_open || self.scene.is_none() {
            return;
        }
        let field = ctx.memory(|m| m.focused()).and_then(|id| egui::text_edit::TextEditState::load(ctx, id));
        let typing = field.is_some();
        let marked = field.and_then(|f| f.cursor.char_range()).is_some_and(|r| !r.is_empty());
        let (copy, paste) = ctx.input(|i| {
            let copy = i.events.iter().any(|e| matches!(e, Event::Copy));
            let paste = i.events.iter().find_map(|e| if let Event::Paste(words) = e { Some(words.clone()) } else { None });
            (copy, paste)
        });
        if copy && !marked && self.view == View::Edit && self.tool == Tool::Text {
            self.copy_text_box(ctx);
        }
        let ours = |words: &String| self.copied_text.as_ref().is_some_and(|t| t.text.trim() == words.trim());
        if !typing && paste.as_ref().is_some_and(ours) {
            self.paste_text_box();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pasted_text_keeps_its_spot_but_not_on_top_of_another() {
        let size = [1500.0, 1000.0];
        let none = Border::default();
        let close = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4;
        let t = TextBox { at: [0.3, 0.8], ..TextBox::default() };
        assert!(close(spot(&t, &[], size, CropRect::FULL, &none), [0.3, 0.8]));
        // On the same photo it goes a little lower and to the right, again and again.
        let mut there = vec![t.clone()];
        for _ in 0..3 {
            let at = spot(&t, &there, size, CropRect::FULL, &none);
            assert!(there.iter().all(|o| !close(o.at, at)), "{at:?}");
            there.push(TextBox { at, ..t.clone() });
        }
        // Outside the other photo's crop: all of it is brought onto the part
        // that is kept.
        let crop = CropRect { x: 0.4, y: 0.1, w: 0.5, h: 0.5 };
        let at = spot(&t, &[], size, crop, &none);
        assert!(at[0] > 0.4 && at[0] < 0.45 && at[1] < 0.6 && at[1] > 0.55, "{at:?}");
        // On a postcard's margin it stays there; without a border it moves in.
        let low = TextBox { at: [0.5, 1.06], ..t };
        assert!(close(spot(&low, &[], size, CropRect::FULL, &Border::postcard()), [0.5, 1.06]));
        assert!(spot(&low, &[], size, CropRect::FULL, &none)[1] < 1.0);
    }
}
