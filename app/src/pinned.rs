//! A pinned snap without its window: the picture, the part of it that shows, what is drawn on it, and its
//! name. And the colours for its pens. There is no Windows code in here, so it can be tested anywhere.

use crate::{Inks, PenColours};
use slint::{Color, ComponentHandle, Image, ModelRc, Rgb8Pixel, SharedPixelBuffer, Weak};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use tadock_core::Moment;
use tadock_core::colour::{Rgb, Shade};
use tadock_core::fold::Folded;
use tadock_core::pinned::{Crop, Details, Marks, Pen, Stroke, draw};
use tadock_core::resize::resize;
use tadock_core::store::Shelved;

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

/// Something from the shelf that goes on the screen. `name` is what it's called there.
#[derive(Debug)]
pub enum ToPin {
    /// A pin or a snap that was kept. Its picture is TaDock's own.
    Kept(Fed),
    /// A picture or a PDF. TaDock never changes the file.
    File { on: Shelved, name: String },
    /// `text` is what is in it, also if it's a file.
    Text { on: Shelved, name: String, text: String },
    /// The picture of a reminder, which keeps its own. The pin is a snap like any other, and the shelf doesn't know
    /// it. Without a file, it's the last snap.
    Reminder { name: String, words: String, file: Option<PathBuf> },
}

/// What goes on the shelf when a pin leaves the screen.
#[derive(Debug)]
pub enum Feed {
    /// A snap, as a picture.
    Pin(Fed),
    /// A file or a text goes back to its row, and stays what it is. It also remembers how it looked on the screen.
    /// `name` is what it was called there, and only a text gets that as its new name.
    Back { on: Shelved, name: String, renamed: bool },
}

/// What "Remind me" in the list of a pin is about.
pub enum Reminded {
    /// A snap the way it looks, with everything that is drawn on it. `then` is when the text in it was new.
    Snap { name: String, words: String, picture: Pixels, then: Moment },
    /// A file or a text from the shelf. The pin only shows it, so this is about the real one, like on its row.
    Kept(Shelved),
}

impl Feed {
    pub fn name(&self) -> &str {
        match self {
            Feed::Pin(Fed { name, .. }) | Feed::Back { name, .. } => name,
        }
    }
}

/// How that goes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pinning {
    /// It's there.
    Shows,
    /// Opening it takes a moment. `Desk::pinned` hears how it went.
    Opens,
    /// There are as many pins as there can be.
    TooMany,
}

pub struct Sheet {
    /// How large the whole snap is.
    whole: (i32, i32),
    /// All of it in its own size.
    shot: Shot,
    /// The same, with every line that is done. Only while someone changes it.
    drawn: Option<Pixels>,
    /// The one that is being drawn.
    line: Option<Stroke>,
    strokes: Vec<Stroke>,
    crop: Crop,
}

/// The pixels of a snap. They take less memory while nobody needs them.
enum Shot {
    Open(Pixels),
    Folded(Folded),
    /// It doesn't get smaller, like a very grainy photo.
    Stiff(Pixels),
}

fn size(picture: &Pixels) -> (i32, i32) {
    (picture.width() as i32, picture.height() as i32)
}

fn new_picture((w, h): (i32, i32), fill: impl FnOnce(&mut [u8])) -> Pixels {
    let mut picture = Pixels::new(w as u32, h as u32);
    fill(picture.make_mut_bytes());
    picture
}

impl Sheet {
    pub fn new(shot: Pixels) -> Sheet {
        let whole = size(&shot);
        let (shot, crop) = (Shot::Open(shot), Crop::whole(whole));
        Sheet { whole, shot, drawn: None, line: None, strokes: Vec::new(), crop }
    }

    /// The way it was when it was saved. If the whole snap isn't that large, it's another picture, and it
    /// stays the way it is.
    pub fn from(shot: Pixels, details: &Details) -> Sheet {
        let mut sheet = Sheet::new(shot);
        if details.size == sheet.whole() {
            sheet.crop = details.crop;
            sheet.strokes = details.strokes.clone();
        }
        sheet
    }

    /// With the same crop and the same lines as another picture of the same thing.
    pub fn marked(shot: Pixels, marks: Marks) -> Sheet {
        let mut sheet = Sheet::new(shot);
        let marks = marks.on(sheet.whole());
        (sheet.crop, sheet.strokes) = (marks.crop, marks.strokes);
        sheet
    }

    /// What was done to it.
    pub fn marks(&self) -> Marks {
        Marks { size: self.whole(), crop: self.crop, strokes: self.strokes.clone() }
    }

    /// How large the whole snap is.
    pub fn whole(&self) -> (i32, i32) {
        self.whole
    }

    /// Without anything drawn on it.
    pub fn shot(&self) -> Pixels {
        match &self.shot {
            Shot::Open(shot) | Shot::Stiff(shot) => shot.clone(),
            Shot::Folded(folded) => new_picture(self.whole, |pixels| folded.open(pixels)),
        }
    }

    /// With every line that is done.
    fn drawn(&self) -> Pixels {
        self.drawn.clone().unwrap_or_else(|| {
            let mut drawn = self.shot();
            self.strokes.iter().for_each(|line| draw(drawn.make_mut_bytes(), self.whole, line));
            drawn
        })
    }

    // Memory

    /// Someone changes it now. So its pixels stay at hand, and every step is quick.
    pub fn wake(&mut self) {
        if self.drawn.is_none() {
            self.drawn = Some(self.drawn());
        }
    }

    /// Nobody changes it now, so it takes less memory. `shown` is how large it is on the screen.
    pub fn rest(&mut self, shown: (i32, i32)) {
        self.drawn = None;
        // The screen needs these pixels as they are, so folding them would only add to it.
        if shown == self.whole && !self.is_changed() {
            return;
        }
        if let Shot::Open(shot) = &self.shot {
            let (folded, before) = (Folded::new(shot.as_bytes()), shot.as_bytes().len());
            let smaller = folded.size() < before / 10 * 9;
            self.shot = if smaller { Shot::Folded(folded) } else { Shot::Stiff(shot.clone()) };
        }
    }

    pub fn crop(&self) -> Crop {
        self.crop
    }

    pub fn set_crop(&mut self, crop: Crop) {
        self.crop = crop;
    }

    pub fn is_cropped(&self) -> bool {
        self.crop != Crop::whole(self.whole())
    }

    /// It's cropped, or something is drawn on it.
    pub fn is_changed(&self) -> bool {
        self.is_cropped() || !self.strokes.is_empty()
    }

    /// What is needed to pin it again: where it is, how wide, and the file with the whole snap. `snap`: on the
    /// shelf it's a picture, and not a pin.
    pub fn details(&self, snap: bool, at: (i32, i32), wide: i32, whole: String) -> Details {
        Details { snap, size: self.whole(), crop: self.crop, strokes: self.strokes.clone(), at, wide, whole }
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
            if let Some(drawn) = &mut self.drawn {
                draw(drawn.make_mut_bytes(), self.whole, &line);
            }
            self.strokes.push(line);
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.strokes.is_empty()
    }

    /// Takes the last line back.
    pub fn undo(&mut self) {
        self.strokes.pop();
        self.drawn = None;
    }

    // Pictures of it

    /// Everything of it, or only the part that shows, with what is drawn on it.
    fn part(&self, all: bool) -> Pixels {
        let mut picture = self.drawn();
        if let Some(line) = &self.line {
            draw(picture.make_mut_bytes(), self.whole, line);
        }
        if all || !self.is_cropped() {
            return picture;
        }
        let part = self.crop.of(picture.as_bytes(), picture.width() as usize);
        new_picture((self.crop.w, self.crop.h), |pixels| pixels.copy_from_slice(&part))
    }

    /// The same in another size.
    pub fn picture(&self, all: bool, (w, h): (i32, i32)) -> Image {
        let part = self.part(all);
        if size(&part) == (w, h) {
            return Image::from_rgb8(part);
        }
        let from = (part.width() as usize, part.height() as usize);
        let new = resize(part.as_bytes(), from, (w as usize, h as usize));
        Image::from_rgb8(new_picture((w, h), |pixels| pixels.copy_from_slice(&new)))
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

// The colours

fn paint([r, g, b]: Rgb) -> Color {
    Color::from_rgb_u8(r, g, b)
}

/// The four round buttons.
pub fn inks(pens: [Pen; 4]) -> Inks {
    let [first, second, third, marker] = pens.map(|pen| paint(pen.ink));
    Inks { first, second, third, marker }
}

/// Every colour with this hue. Stronger to the right, and darker to the bottom.
fn shades(hue: f32, (w, h): (u32, u32)) -> Image {
    let part = |at: u32, all: u32| at as f32 / (all.max(2) - 1) as f32;
    let colour = |x, y| Shade { hue, strong: part(x, w), light: 1.0 - part(y, h) }.rgb();
    fill((w, h), colour)
}

/// All hues next to each other. The first and the last one have a round end.
fn hues((w, h): (u32, u32)) -> Image {
    let (end, room) = (h as f32 / 2.0, (w as f32 - h as f32).max(1.0));
    let hue = |x: u32| ((x as f32 + 0.5 - end) / room).clamp(0.0, 1.0);
    fill((w, h), |x, _| Shade { hue: hue(x), strong: 1.0, light: 1.0 }.rgb())
}

fn fill((w, h): (u32, u32), colour: impl Fn(u32, u32) -> Rgb) -> Image {
    let mut picture = Pixels::new(w, h);
    for (i, pixel) in picture.make_mut_slice().iter_mut().enumerate() {
        let [r, g, b] = colour(i as u32 % w, i as u32 / w);
        *pixel = Rgb8Pixel { r, g, b };
    }
    Image::from_rgb8(picture)
}

/// Another colour for a pen.
struct Mixer {
    ui: Weak<PenColours>,
    pen: Pen,
    shade: Cell<Shade>,
    change: Box<dyn Fn(Pen)>,
}

impl Mixer {
    /// Shows this one, and where it is in the field with all colours.
    fn show(&self, ink: Rgb, shade: Shade) {
        let Some(ui) = self.ui.upgrade() else { return };
        let old = self.shade.replace(shade);
        if ui.get_any() && old.hue != shade.hue {
            self.show_shades(&ui);
        }
        ui.set_ink(paint(ink));
        ui.set_hue(shade.hue);
        ui.set_strong(shade.strong);
        ui.set_light(shade.light);
    }

    fn show_shades(&self, ui: &PenColours) {
        let size = |w: f32, h: f32| {
            let scale = ui.window().scale_factor();
            ((w * scale).round() as u32, (h * scale).round() as u32)
        };
        ui.set_shades(shades(self.shade.get().hue, size(ui.get_shades_w(), ui.get_shades_h())));
        if ui.get_hues().size().width == 0 {
            ui.set_hues(hues(size(ui.get_shades_w(), ui.get_hues_h())));
        }
    }

    fn pull(&self, shade: Shade) {
        self.show(shade.rgb(), shade);
        (self.change)(Pen { ink: shade.rgb(), ..self.pen });
    }
}

/// Lets someone pick another colour for this pen. `change` hears about every new one, also while the mouse still
/// pulls. `over` comes when the mouse lets go, and is true if one of the twelve was picked, so this can close.
pub fn offer(ui: &PenColours, pen: Pen, change: impl Fn(Pen) + 'static, over: impl Fn(bool) + 'static) {
    let (others, over) = (pen.others(), Rc::new(over));
    let mixer = Rc::new(Mixer {
        ui: ui.as_weak(),
        pen,
        shade: Cell::new(Shade::of(pen.ink, 0.0)),
        change: Box::new(change),
    });
    ui.set_ready(ModelRc::from(others.map(|other| paint(other.ink))));
    ui.set_any(false);
    mixer.show(pen.ink, mixer.shade.get());

    let (me, done) = (mixer.clone(), over.clone());
    ui.on_pick(move |i| {
        if let Some(other) = others.get(i as usize) {
            me.show(other.ink, Shade::of(other.ink, me.shade.get().hue));
            (me.change)(*other);
            done(true);
        }
    });
    let me = mixer.clone();
    ui.on_more(move || {
        if let Some(ui) = me.ui.upgrade() {
            ui.set_any(!ui.get_any());
            if ui.get_any() {
                me.show_shades(&ui);
            }
        }
    });
    let me = mixer.clone();
    ui.on_pull_shade(move |strong, light| me.pull(Shade { strong, light, ..me.shade.get() }));
    ui.on_pull_hue(move |hue| {
        let old = mixer.shade.get();
        // Black, white and grey look the same in every hue. Whoever looks for one there wants a real colour.
        let grey = old.strong < 0.15 || old.light < 0.15;
        let strong = if mixer.pen.marker { 0.5 } else { 0.85 };
        mixer.pull(if grey { Shade { hue, strong, light: 0.9 } } else { Shade { hue, ..old } });
    });
    ui.on_let_go(move || over(false));
}
