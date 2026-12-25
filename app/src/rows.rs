//! A long list that shows a few rows and scrolls. Snippets, the shelf and the history all use it.

use slint::{Model, VecModel};
use std::cell::Cell;

/// Most lists show this many, and then they scroll.
pub const ROWS: usize = 5;

/// Which part of a list shows, and which row is lit.
pub struct Part {
    /// How many rows show.
    pub rows: usize,
    /// How many are scrolled away above.
    above: Cell<usize>,
    /// What Enter uses, counted from the first one that was found.
    lit: Cell<Option<usize>>,
}

impl Part {
    pub fn of(rows: usize) -> Part {
        Part { rows, above: Cell::new(0), lit: Cell::new(None) }
    }

    /// Back to the top. While searching, the first one is always lit.
    pub fn start(&self, searching: bool) {
        self.above.set(0);
        self.lit.set(searching.then_some(0));
    }

    /// How many are scrolled away above, now that this many were found.
    pub fn above(&self, found: usize) -> usize {
        self.above.set(self.above.get().min(found.saturating_sub(self.rows)));
        self.above.get()
    }

    /// Is this one of the rows that show lit?
    pub fn is_lit(&self, row: usize) -> bool {
        self.lit.get() == Some(self.above.get() + row)
    }

    /// True if it moved.
    pub fn scroll(&self, above: usize) -> bool {
        above != self.above.replace(above)
    }

    /// The up and down keys: -1 and 1.
    pub fn arrow(&self, way: i32, found: usize) {
        if found == 0 {
            return;
        }
        let next = match self.lit.get() {
            Some(at) => (at as i32 + way).clamp(0, found as i32 - 1) as usize,
            None => 0,
        };
        self.lit.set(Some(next));
        self.above.set(self.above.get().clamp((next + 1).saturating_sub(self.rows), next));
    }

    /// The mouse is on this row, or on none of them. True if another one is lit now.
    pub fn point(&self, row: i32, found: usize, searching: bool) -> bool {
        let at = usize::try_from(row).map(|row| self.above.get() + row).ok().filter(|at| *at < found);
        // After a search, one of them always stays lit.
        (at.is_some() || !searching) && self.lit.replace(at) != at
    }
}

/// Changes only the rows that are different, so nothing flickers.
pub fn show<T: Clone + PartialEq + 'static>(model: &VecModel<T>, rows: Vec<T>) {
    if rows.len() != model.row_count() {
        return model.set_vec(rows);
    }
    for (i, row) in rows.into_iter().enumerate() {
        if model.row_data(i).as_ref() != Some(&row) {
            model.set_row_data(i, row);
        }
    }
}
