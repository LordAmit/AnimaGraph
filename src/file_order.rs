//! Reordering the Files panel by dragging a row to a new place. The shown
//! file and the picked files stay the same files after the move.

use eframe::egui;

use crate::app::StudioApp;

/// What is carried while a row is dragged to a new place.
#[derive(Clone, Copy, Debug)]
pub struct FileMove(pub usize);

/// Where a file ends up when the row at `from` is dropped in the gap
/// before row `slot` (`slot == n` is after the last row).
pub fn new_place(from: usize, slot: usize) -> usize {
    if slot > from { slot - 1 } else { slot }
}

/// For each old place, its place after moving `from` to `to`.
pub fn remap(from: usize, to: usize, n: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..n).collect();
    let f = order.remove(from);
    order.insert(to, f);
    let mut map = vec![0; n];
    for (new, old) in order.into_iter().enumerate() {
        map[old] = new;
    }
    map
}

/// The gap a pointer at height `y` points to, given the rows top to bottom.
pub fn slot_at(rows: &[egui::Rect], y: f32) -> usize {
    rows.iter().position(|r| y < r.center().y).unwrap_or(rows.len())
}

impl StudioApp {
    /// Move the file at `from` into the gap before `slot`.
    pub fn move_file(&mut self, from: usize, slot: usize) {
        let n = self.files.len();
        if from >= n || slot > n {
            return;
        }
        let to = new_place(from, slot);
        if to == from {
            return;
        }
        let map = remap(from, to, n);
        let f = self.files.remove(from);
        self.files.insert(to, f);
        let m = |i: usize| map.get(i).copied().unwrap_or(i);
        self.active_file = self.active_file.map(m);
        self.select_anchor = self.select_anchor.map(m);
        self.selected_files = self.selected_files.iter().map(|&i| m(i)).collect();
        self.file_picks.remap(&m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropping_a_row_moves_it_and_the_others_close_up() {
        // Row 0 dropped after row 2 (in the gap before row 3).
        assert_eq!(new_place(0, 3), 2);
        assert_eq!(remap(0, 2, 4), vec![2, 0, 1, 3]);
        // Row 3 dropped at the top.
        assert_eq!(new_place(3, 0), 0);
        assert_eq!(remap(3, 0, 4), vec![1, 2, 3, 0]);
        // Dropped next to itself: no move.
        assert_eq!(new_place(1, 1), 1);
        assert_eq!(new_place(1, 2), 1);
    }

    #[test]
    fn the_gap_is_the_one_nearest_the_pointer() {
        let rows: Vec<egui::Rect> =
            (0..3).map(|i| egui::Rect::from_min_size(egui::pos2(0.0, i as f32 * 64.0), egui::vec2(100.0, 62.0))).collect();
        assert_eq!(slot_at(&rows, 10.0), 0);
        assert_eq!(slot_at(&rows, 40.0), 1);
        assert_eq!(slot_at(&rows, 100.0), 2);
        assert_eq!(slot_at(&rows, 500.0), 3);
    }
}
