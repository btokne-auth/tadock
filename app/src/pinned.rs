//! A pinned snap without its window: the picture, the part of it that shows, what is drawn on it, and its
//! name. There is no Windows code in here, so it can be tested anywhere.

use slint::{Image, Rgb8Pixel, SharedPixelBuffer};
use std::path::PathBuf;
use tadock_core::pinned::{Crop, Details, Pen, Stroke, draw};
use tadock_core::resize::resize;

pub type Pixels = SharedPixelBuffer<Rgb8Pixel>;

/// The small picture of it is this large at most, at 100% zoom.
const GLIMPSE: (f32, f32) = (108.0, 66.0);
/// The most letters in a name.
const LONGEST_NAME: usize = 80;

/// A pin on its way to the shelf, or back.
#[derive(Clone, Debug)]
pub struct Fed {
    /// Where it is on the shelf, if it was there before.
    pub id: Option<i64>,
    pub name: String,
    /// The text in it.
    pub words: String,
    /// The picture as it looks.
    pub path: PathBuf,
    /// The rest, as `Details`.
    pub details: String,
}

pub struct Sheet {
    /// The whole snap in its own size.
    shot: Pixels,
    /// The same, with every line that is done.
    drawn: Pixels,
    /// The one that is being drawn.
    line: Option<Stroke>,
    strokes: Vec<Stroke>,
    crop: Crop,
}

fn size(picture: &Pixels) -> (i32, i32) {
    (picture.width() as i32, picture.height() as i32)
}

fn new_picture((w, h): (i32, i32), bytes: &[u8]) -> Pixels {
    let mut picture = Pixels::new(w as u32, h as u32);
    picture.make_mut_bytes().copy_from_slice(bytes);
    picture
}

impl Sheet {
    pub fn new(shot: Pixels) -> Sheet {
        let crop = Crop::whole(size(&shot));
        Sheet { drawn: shot.clone(), shot, line: None, strokes: Vec::new(), crop }
    }

    /// The way it was when it was saved. If the whole snap isn't that large, it's another picture, and it
    /// stays the way it is.
    pub fn from(shot: Pixels, details: &Details) -> Sheet {
        let mut sheet = Sheet::new(shot);
        if details.size == sheet.whole() {
            sheet.crop = details.crop;
            sheet.strokes = details.strokes.clone();
            sheet.draw_all();
        }
        sheet
    }

    fn draw_all(&mut self) {
        self.drawn = self.shot.clone();
        for stroke in &self.strokes {
            draw(self.drawn.make_mut_bytes(), size(&self.shot), stroke);
        }
    }

    /// How large the whole snap is.
    pub fn whole(&self) -> (i32, i32) {
        size(&self.shot)
    }

    /// Without anything drawn on it.
    pub fn shot(&self) -> &Pixels {
        &self.shot
    }

    pub fn crop(&self) -> Crop {
        self.crop
    }

    pub fn set_crop(&mut self, crop: Crop) {
        self.crop = crop;
    }

    /// It's cropped, or something is drawn on it.
    pub fn is_changed(&self) -> bool {
        self.crop != Crop::whole(self.whole()) || !self.strokes.is_empty()
    }

    /// What is needed to pin it again: where it is, how wide, and the file with the whole snap.
    pub fn details(&self, at: (i32, i32), wide: i32, whole: String) -> Details {
        Details { size: self.whole(), crop: self.crop, strokes: self.strokes.clone(), at, wide, whole }
    }

    // Drawing

    /// The pen touches the snap here. `wide` and the place count in the pixels of the snap.
    pub fn pen_down(&mut self, pen: Pen, wide: f32, at: (f32, f32)) {
        self.line = Some(Stroke::new(pen, wide, at));
    }

    /// True if there's something new to see.
    pub fn pen_to(&mut self, at: (f32, f32)) -> bool {
        self.line.as_mut().is_some_and(|line| line.go(at))
    }

    /// The line is done.
    pub fn pen_up(&mut self) {
        if let Some(line) = self.line.take() {
            draw(self.drawn.make_mut_bytes(), size(&self.shot), &line);
            self.strokes.push(line);
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.strokes.is_empty()
    }

    /// Takes the last line back.
    pub fn undo(&mut self) {
        self.strokes.pop();
        self.draw_all();
    }

    // Pictures of it

    /// Everything of it, or only the part that shows, with what is drawn on it.
    fn part(&self, all: bool) -> Pixels {
        let mut picture = self.drawn.clone();
        if let Some(line) = &self.line {
            draw(picture.make_mut_bytes(), self.whole(), line);
        }
        if all || self.crop == Crop::whole(self.whole()) {
            return picture;
        }
        new_picture((self.crop.w, self.crop.h), &self.crop.of(picture.as_bytes(), picture.width() as usize))
    }

    /// The same in another size.
    pub fn picture(&self, all: bool, (w, h): (i32, i32)) -> Image {
        let part = self.part(all);
        if size(&part) == (w, h) {
            return Image::from_rgb8(part);
        }
        let from = (part.width() as usize, part.height() as usize);
        Image::from_rgb8(new_picture((w, h), &resize(part.as_bytes(), from, (w as usize, h as usize))))
    }

    /// As it looks now, in its own pixels.
    pub fn looks(&self) -> Pixels {
        self.part(false)
    }

    /// Small enough for a card, and how large that is.
    pub fn glimpse(&self, scale: f32) -> (Image, (i32, i32)) {
        let (w, h) = (self.crop.w as f32, self.crop.h as f32);
        let part = (GLIMPSE.0 * scale / w).min(GLIMPSE.1 * scale / h).min(1.0);
        let new = |side: f32| (side * part).round().max(1.0) as i32;
        let size = (new(w), new(h));
        (self.picture(false, size), size)
    }
}

/// A name on one line, and not too long. None if nothing is left of it.
pub fn tidy_name(name: &str) -> Option<String> {
    let words = name.split(|c: char| c.is_whitespace() || c.is_control()).filter(|word| !word.is_empty());
    let name: String = words.collect::<Vec<_>>().join(" ").chars().take(LONGEST_NAME).collect();
    Some(name.trim_end().to_string()).filter(|name| !name.is_empty())
}
