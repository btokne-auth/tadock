//! What a pin shows that isn't a snap: a picture, a PDF or a text from the shelf, one page at a time. Every page
//! keeps its own crop and its own lines, also while it's back on the shelf. The file itself never changes.

use crate::pinned::{Pixels, Sheet};
use std::collections::BTreeMap;
use tadock_core::pinned::{Bookmark, Leaf};

/// How much of the screen the first page takes at most. The rest is for the work next to it.
const PICTURE: f32 = 0.5;
const PAGE: f32 = 0.75;
/// A page that is shown this much larger than it was made gets made again.
const BLURRY: f32 = 1.03;

/// One page, on its way to a pin.
#[derive(Clone)]
pub struct Shown {
    /// Which one it is, from 0, and how many there are.
    pub at: usize,
    pub count: usize,
    pub picture: Pixels,
    /// How large it really is: a picture in its own pixels, and a page at 100% zoom.
    pub own: (f32, f32),
    /// It can't be made any larger.
    pub most: bool,
}

pub struct Book {
    /// The page that shows, and the one that should.
    at: usize,
    wanted: usize,
    count: usize,
    /// What was done to the pages that aren't on the screen right now.
    leaves: BTreeMap<usize, Leaf>,
    /// How wide a page is if nothing is cut off. 0 until that's known.
    wide: i32,
    /// How many times larger than usual the one that shows was made, and if that's the most there is.
    zoom: f32,
    most: bool,
}

/// How wide it is at first. `zoom` is the one of the screen, and `room` how large that is.
pub fn first_width(page: &Shown, is_picture: bool, room: (f32, f32), zoom: f32) -> f32 {
    let (w, h) = (page.picture.width() as f32, page.picture.height() as f32);
    let (part, own) = if is_picture { (PICTURE, page.own.0) } else { (PAGE, page.own.0 * zoom) };
    own.min(room.0 * part).min(room.1 * part * w / h).max(1.0)
}

/// None if nothing was done to it.
fn leaf(now: &Sheet, wide: i32) -> Option<Leaf> {
    now.is_changed().then(|| Leaf { marks: now.marks(), wide: now.is_cropped().then_some(wide) })
}

impl Book {
    /// Nothing is there yet. `before` is how it looked the last time.
    pub fn new(before: Option<&Bookmark>) -> Book {
        let Bookmark { page, wide, leaves, .. } = before.cloned().unwrap_or_default();
        Book { at: page, wanted: page, count: 0, leaves, wide, zoom: 1.0, most: false }
    }

    /// There's no page yet.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// The page that should show, from 0.
    pub fn wanted(&self) -> usize {
        self.wanted
    }

    /// Another page than the one that shows is on its way.
    pub fn turns(&self) -> bool {
        self.wanted != self.at
    }

    pub fn count(&self) -> usize {
        self.count
    }

    /// Turns a few pages, back if it's less than 0. The one to ask for, or None if there are no more.
    pub fn turn(&mut self, by: isize) -> Option<usize> {
        let last = self.count.saturating_sub(1);
        let new = self.wanted.saturating_add_signed(by).min(last);
        (new != self.wanted).then(|| {
            self.wanted = new;
            new
        })
    }

    /// Someone goes on with the page that shows, so the other one doesn't matter anymore.
    pub fn stay(&mut self) {
        self.wanted = self.at;
    }

    /// How many times larger than usual the page has to be made, so that it's sharp again. `zoom` is how many
    /// times its own pixels it shows. None if it's sharp already, or can't get any better.
    pub fn sharper(&self, zoom: f32) -> Option<f32> {
        (zoom > BLURRY && !self.most && self.wanted == self.at && !self.is_empty())
            .then_some(self.zoom * zoom)
    }

    /// A page is here, and it was made this many times larger than usual. It takes the place of `now`, which is
    /// `wide` on the screen. The new sheet and its width, or None if it isn't needed anymore.
    pub fn show(&mut self, page: Shown, zoom: f32, now: &Sheet, wide: i32) -> Option<(Sheet, i32)> {
        // Too late, unless the file has another number of pages now.
        if page.at != self.wanted && page.count == self.count {
            return None;
        }
        let same = page.at == self.at && !self.is_empty();
        if !same && !self.is_empty() {
            self.put_away(now, wide);
        }
        (self.at, self.wanted, self.count) = (page.at, page.at, page.count.max(1));
        (self.zoom, self.most) = (zoom, page.most);
        if same {
            return Some((Sheet::marked(page.picture, now.marks()), wide));
        }
        Some(match self.leaves.remove(&page.at) {
            Some(leaf) => (Sheet::marked(page.picture, leaf.marks), leaf.wide.unwrap_or(self.wide)),
            None => (Sheet::new(page.picture), self.wide),
        })
    }

    /// It was never on the screen, so nobody knows how wide it should be.
    pub fn is_new(&self) -> bool {
        self.wide == 0
    }

    /// The first page is this wide, and so are the others until someone changes that.
    pub fn begin(&mut self, wide: i32) {
        self.wide = wide;
    }

    /// Remembers what was done to the page that goes away.
    fn put_away(&mut self, now: &Sheet, wide: i32) {
        if !now.is_cropped() {
            self.wide = wide;
        }
        if let Some(leaf) = leaf(now, wide) {
            self.leaves.insert(self.at, leaf);
        }
    }

    /// For the shelf: all pages, with `now` for the one that shows. Where it is on the screen, and its name there,
    /// is up to the pin.
    pub fn bookmark(&self, now: &Sheet, wide: i32) -> Bookmark {
        let mut leaves = self.leaves.clone();
        leaves.extend(leaf(now, wide).map(|leaf| (self.at, leaf)));
        let wide = if now.is_cropped() { self.wide } else { wide };
        Bookmark { page: self.at, wide, leaves, ..Bookmark::default() }
    }
}
