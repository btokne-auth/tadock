//! A text as pages of paper, so it can be pinned, cropped and drawn on like a picture.

use crate::NotePage;
use crate::pinned::Pixels;
use slint::platform::WindowEvent;
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::{ComponentHandle, ModelRc, PhysicalSize, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use tadock_core::letters::{known, lines};

/// Gives the window that Slint draws the newest screen with.
type View = fn() -> Rc<MinimalSoftwareWindow>;

/// A short text goes on narrow paper, and a long one on wider pages with this many lines.
const NARROW: f32 = 300.0;
const WIDE: f32 = 380.0;
const SHORT: usize = 14;
const LINES: usize = 20;
/// The narrowest one, for a word or two.
const LEAST: f32 = 150.0;

pub struct Note {
    pages: Vec<Vec<SharedString>>,
    /// The width and height of every page, at 100% zoom.
    size: (f32, f32),
    view: View,
}

impl Note {
    /// None if there's nothing in it.
    pub fn new(text: &str, view: View) -> Option<Note> {
        let page = NotePage::new().ok()?;
        view(); // it only measures letters
        let (size, sides) = (page.get_size(), 2.0 * page.get_side());
        let others = RefCell::new(HashMap::<char, f32>::new());
        let other = |c: char| {
            *others.borrow_mut().entry(c).or_insert_with(|| {
                page.set_letter(SharedString::from(c));
                page.get_letter_w() / size
            })
        };
        let letter = |c: char| known(c, 400).unwrap_or_else(|| other(c));
        let mut all = lines(text, (NARROW - sides) / size, letter);
        if all.len() > SHORT {
            all = lines(text, (WIDE - sides) / size, letter);
        }
        let longest = all.iter().map(|line| line.chars().map(letter).sum::<f32>()).reduce(f32::max)?;
        // One or two lines more than fit don't get a page of their own.
        let each = if all.len() <= LINES + 2 { all.len() } else { LINES };
        let pages: Vec<Vec<SharedString>> =
            all.chunks(each).map(|page| page.iter().map(SharedString::from).collect()).collect();
        let wide = (longest * size + sides).ceil().max(LEAST);
        let tall = each as f32 * page.get_line_h() + 2.0 * page.get_above();
        Some(Note { pages, size: (wide, tall), view })
    }

    pub fn count(&self) -> usize {
        self.pages.len()
    }

    /// One page. A zoom of 2 is twice as large, and just as sharp.
    pub fn draw(&self, page: usize, zoom: f32) -> Pixels {
        let new = |side: f32| (side * zoom).round().max(1.0) as u32;
        let (w, h) = (new(self.size.0), new(self.size.1));
        let mut picture = Pixels::new(w, h);
        picture.make_mut_bytes().fill(255);
        let (Ok(paper), Some(lines)) = (NotePage::new(), self.pages.get(page)) else { return picture };
        let view = (self.view)();
        paper.set_lines(ModelRc::new(VecModel::from(lines.clone())));
        if paper.show().is_ok() {
            view.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: zoom });
            view.set_size(PhysicalSize::new(w, h));
            view.draw_if_needed(|renderer| _ = renderer.render(picture.make_mut_slice(), w as usize));
            let _ = paper.hide();
        }
        picture
    }
}
