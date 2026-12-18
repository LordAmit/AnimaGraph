//! Undo and redo for the layout. Each finished change is one step: a photo
//! moved or zoomed in its box, boxes swapped, a file dropped in, a template,
//! shape, gap, margin or colour picked. A change counts as finished once the
//! mouse button is up and the scroll wheel has rested for a moment.

use crate::layout::Layout;

/// Steps kept.
const MAX: usize = 200;
/// Seconds of quiet scroll wheel that end a zoom.
const WHEEL_REST: f64 = 0.4;

pub struct LayoutHistory {
    undo: Vec<Layout>,
    redo: Vec<Layout>,
    /// The layout as it was after the last finished change.
    settled: Option<Layout>,
    last_wheel: f64,
}

impl Default for LayoutHistory {
    fn default() -> Self {
        Self { undo: Vec::new(), redo: Vec::new(), settled: None, last_wheel: f64::NEG_INFINITY }
    }
}

impl LayoutHistory {
    /// Start over for a new layout.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Look at the layout once a frame. `now` is the time in seconds, `held`
    /// whether a mouse button is down and `wheel` whether it scrolled or
    /// pinched this frame.
    pub fn watch(&mut self, current: &Layout, now: f64, held: bool, wheel: bool) {
        if wheel {
            self.last_wheel = now;
        }
        let busy = held || now - self.last_wheel < WHEEL_REST;
        match &self.settled {
            None => self.settled = Some(current.clone()),
            Some(s) if s != current && !busy => self.settle(current),
            _ => {}
        }
    }

    fn settle(&mut self, current: &Layout) {
        if let Some(before) = self.settled.replace(current.clone()) {
            if &before != current {
                self.undo.push(before);
                if self.undo.len() > MAX {
                    self.undo.remove(0);
                }
                self.redo.clear();
            }
        }
    }

    pub fn can_undo(&self, current: &Layout) -> bool {
        !self.undo.is_empty() || self.settled.as_ref().is_some_and(|s| s != current)
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Go back one step; a change still under way counts as finished first.
    pub fn undo(&mut self, current: &mut Layout) -> bool {
        self.settle(current);
        let Some(before) = self.undo.pop() else { return false };
        self.redo.push(std::mem::replace(current, before.clone()));
        self.settled = Some(before);
        true
    }

    pub fn redo(&mut self, current: &mut Layout) -> bool {
        self.settle(current);
        let Some(after) = self.redo.pop() else { return false };
        self.undo.push(std::mem::replace(current, after.clone()));
        self.settled = Some(after);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Template;

    #[test]
    fn a_drag_is_one_step_and_undo_and_redo_walk_through_them() {
        let mut l = Layout::new(&[1, 2, 3]);
        let first = l.clone();
        let mut h = LayoutHistory::default();
        h.watch(&l, 0.0, false, false);
        // A drag across many frames, with the button held.
        for k in 1..10 {
            l.cells[0].center[0] = 0.5 - 0.01 * k as f32;
            h.watch(&l, k as f64 * 0.016, true, false);
        }
        assert!(h.undo.is_empty());
        h.watch(&l, 0.2, false, false);
        let moved = l.clone();
        l.set_template(Template::AllRow);
        h.watch(&l, 0.3, false, false);
        assert_eq!(h.undo.len(), 2);
        assert!(h.undo(&mut l));
        assert_eq!(l, moved);
        assert!(h.undo(&mut l));
        assert_eq!(l, first);
        assert!(!h.undo(&mut l) && h.can_redo());
        assert!(h.redo(&mut l));
        assert_eq!(l, moved);
        // A new change drops what could be redone.
        l.gap = 0.05;
        h.watch(&l, 1.0, false, false);
        assert!(!h.can_redo());
    }

    #[test]
    fn scroll_zooming_settles_after_a_rest_and_undo_mid_change_keeps_it() {
        let mut l = Layout::new(&[1, 2]);
        let first = l.clone();
        let mut h = LayoutHistory::default();
        h.watch(&l, 0.0, false, false);
        for k in 1..6 {
            l.cells[1].zoom = 1.0 + 0.1 * k as f32;
            h.watch(&l, k as f64 * 0.05, false, true);
        }
        h.watch(&l, 0.4, false, false);
        assert!(h.undo.is_empty(), "still zooming");
        h.watch(&l, 0.8, false, false);
        assert_eq!(h.undo.len(), 1);
        // Undo while a zoom has just happened: that zoom is the step undone.
        l.cells[1].zoom = 3.0;
        h.watch(&l, 0.9, false, true);
        assert!(h.can_undo(&l));
        h.undo(&mut l);
        assert!((l.cells[1].zoom - 1.5).abs() < 1e-6);
        h.undo(&mut l);
        assert_eq!(l, first);
    }
}
