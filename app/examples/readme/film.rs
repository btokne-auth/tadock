//! The camera: the real TaDock in front of a simple desktop, with a mouse and a keyboard.

use crate::pretend::{Pretend, newest_view, pass};
use crate::shelf::Load;
use crate::{Look, Pinned, Reminders, TaDock, reminders, stage};
use slint::platform::software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, Image, LogicalPosition, ModelRc, PhysicalSize, Rgb8Pixel, SharedPixelBuffer};
use slint::{SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use tadock_core::store::{Draft, Store};
use tadock_core::{Moment, read};

/// How much one picture lets go by.
const STEP: u64 = 40;
const TODAY: &str = "2026-12-24 14:15";

/// One layer, as it was drawn last.
#[derive(Default)]
pub struct Layer {
    w: usize,
    h: usize,
    pixels: Vec<PremultipliedRgbaColor>,
}

impl Layer {
    fn of(view: &MinimalSoftwareWindow, w: usize, h: usize) -> Layer {
        let mut new = Layer::default();
        new.draw(view, [w, h]);
        new
    }

    fn draw(&mut self, view: &MinimalSoftwareWindow, [w, h]: [usize; 2]) {
        view.set_size(PhysicalSize::new(w as u32, h as u32));
        view.draw_if_needed(|r| {
            (self.w, self.h) = (w, h);
            self.pixels.clear();
            self.pixels.resize(w * h, PremultipliedRgbaColor::default());
            r.render(&mut self.pixels, w);
        });
    }

    /// Puts it on a picture that is `w` wide.
    fn lay_on(&self, under: &mut [[u32; 3]], w: usize, left: isize, top: isize) {
        for (i, new) in self.pixels.iter().enumerate().filter(|(_, new)| new.alpha > 0) {
            let (x, y) = ((i % self.w) as isize + left, (i / self.w) as isize + top);
            if x < 0 || x >= w as isize || y < 0 {
                continue;
            }
            let Some(old) = under.get_mut(y as usize * w + x as usize) else { return };
            let rest = 255 - new.alpha as u32;
            for (old, new) in old.iter_mut().zip([new.red, new.green, new.blue]) {
                *old = new as u32 + (*old * rest + 127) / 255;
            }
        }
    }
}

pub struct Film {
    pub w: f32,
    h: f32,
    scale: f32,
    dark: bool,
    pub ui: TaDock,
    pub desk: Rc<reminders::Desk>,
    pub time: Rc<Cell<Moment>>,
    pub behind: stage::Behind,
    pub front: stage::Front,
    /// From back to front: the desktop, TaDock, and the mouse.
    layers: [(Rc<MinimalSoftwareWindow>, RefCell<Layer>); 3],
    pub mouse: Cell<(f32, f32)>,
    on_cat: Cell<bool>,
    /// What the mouse holds, and if it's over the cat.
    pub load: RefCell<Option<Load>>,
    pub over: Cell<bool>,
    /// The box of a snap. Everything around it is dimmed.
    pub frozen: Cell<Option<[f32; 4]>>,
    /// TaDock steps aside while the box is drawn.
    pub aside: Cell<bool>,
    pin: RefCell<Option<(Layer, f32, f32)>>,
    pub pulls_pin: Cell<bool>,
    out: RefCell<Option<Child>>,
}

impl Film {
    /// What was copied last is on the clipboard already.
    pub fn new((w, h): (f32, f32), scale: f32, dark: bool, clipboard: &'static str) -> Film {
        let ui = TaDock::new().unwrap();
        let mine = newest_view();
        ui.show().unwrap();
        let behind = stage::Behind::new().unwrap();
        let back = newest_view();
        behind.show().unwrap();
        let front = stage::Front::new().unwrap();
        let top = newest_view();
        front.show().unwrap();
        for view in [&back, &mine, &top] {
            view.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });
            view.dispatch_event(WindowEvent::WindowActiveChanged(true));
            view.set_size(PhysicalSize::new((w * scale) as u32, (h * scale) as u32));
        }
        behind.global::<stage::Look>().set_dark(dark);
        front.global::<stage::Look>().set_dark(dark);
        let time = Rc::new(Cell::new(TODAY.parse::<Moment>().unwrap()));
        let store = Store::in_memory().unwrap();
        for line in ["submit the form 3pm", "reply to Ana 5:30pm"] {
            let heard = read(line, time.get());
            store.add(&Draft::new(&heard.name, heard.when().unwrap())).unwrap();
        }
        let desk = reminders::Desk::new(&ui, store, Rc::new(Pretend { time: time.clone(), clipboard, dark }));
        let film = Film {
            w,
            h,
            scale,
            dark,
            ui,
            desk,
            time,
            behind,
            front,
            layers: [back, mine, top].map(|view| (view, RefCell::default())),
            mouse: Cell::new((w + 40.0, h + 40.0)),
            on_cat: Cell::new(false),
            load: RefCell::new(None),
            over: Cell::new(false),
            frozen: Cell::new(None),
            aside: Cell::new(false),
            pin: RefCell::new(None),
            pulls_pin: Cell::new(false),
            out: RefCell::new(None),
        };
        film.mouse_is_at(w + 40.0, h + 40.0);
        pass(1000);
        film
    }

    // The mouse and the keyboard

    /// A place on TaDock's panel, counted from its left side and from the top of the screen.
    pub fn on_panel(&self, x: f32, y: f32) -> (f32, f32) {
        ((self.w - self.ui.get_goal_w()) / 2.0 + x, y)
    }

    /// Where TaDock's window starts.
    fn left(&self) -> f32 {
        (self.w - self.layers[1].1.borrow().w as f32 / self.scale) / 2.0
    }

    pub fn mouse_is_at(&self, x: f32, y: f32) {
        let (old_x, old_y) = self.mouse.replace((x, y));
        self.front.set_mouse_x(x);
        self.front.set_mouse_y(y);
        if let Some((_, left, top)) = self.pin.borrow_mut().as_mut().filter(|_| self.pulls_pin.get()) {
            (*left, *top) = (*left + x - old_x, *top + y - old_y);
            return;
        }
        if let Some(load) = &*self.load.borrow() {
            return self.hold(load, x, y);
        }
        if let Some(cut) = self.frozen.get() {
            if self.front.get_down() {
                self.frozen.set(Some([cut[0], cut[1], x, y]));
            }
            return;
        }
        // Only what can be seen of TaDock feels the mouse, like in Windows.
        let left = self.left();
        let page = self.layers[1].1.borrow();
        let (px, py) = (((x - left) * self.scale) as isize, (y * self.scale) as isize);
        let there = (0..page.w as isize).contains(&px)
            && (0..page.h as isize).contains(&py)
            && page.pixels[py as usize * page.w + px as usize].alpha > 0;
        let view = &self.layers[1].0;
        if there {
            view.dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(x - left, y) });
        } else if self.on_cat.get() {
            view.dispatch_event(WindowEvent::PointerExited);
        }
        self.on_cat.set(there);
    }

    /// Something is dragged. The eyes follow it, and close to the cat the three places come up.
    fn hold(&self, load: &Load, x: f32, y: f32) {
        if !self.over.get() && (x - self.w / 2.0).abs() < 72.0 && y < 62.0 {
            self.over.set(self.desk.over(load));
        }
        let (px, _) = self.on_panel(0.0, 0.0);
        let (px, py) = (x - px, y - self.ui.get_goal_top());
        if self.over.get() {
            self.desk.moved(px, py);
        } else {
            self.desk.watch(Some((px, py)));
        }
    }

    /// Moves the mouse like a hand: slowly at first and at the end.
    pub fn go(&self, (x, y): (f32, f32), ms: u64) {
        let (from_x, from_y) = self.mouse.get();
        let steps = ms / STEP;
        for step in 1..=steps {
            let t = step as f32 / steps as f32;
            let t = t * t * (3.0 - 2.0 * t);
            self.mouse_is_at(from_x + (x - from_x) * t, from_y + (y - from_y) * t);
            self.roll(STEP);
        }
    }

    pub fn press(&self, down: bool) {
        self.front.set_down(down);
        let left = self.left();
        let (x, y) = self.mouse.get();
        let (position, button) = (LogicalPosition::new(x - left, y), PointerEventButton::Left);
        if self.on_cat.get() {
            self.layers[1].0.dispatch_event(if down {
                WindowEvent::PointerPressed { position, button }
            } else {
                WindowEvent::PointerReleased { position, button }
            });
        }
    }

    pub fn click(&self) {
        self.press(true);
        self.roll(120);
        self.press(false);
        self.roll(80);
    }

    pub fn key(&self, key: SharedString) {
        let view = &self.layers[1].0;
        view.dispatch_event(WindowEvent::KeyPressed { text: key.clone() });
        view.dispatch_event(WindowEvent::KeyReleased { text: key });
    }

    pub fn write(&self, text: &str) {
        for (i, letter) in text.chars().enumerate() {
            self.key(letter.into());
            self.roll(if letter == ' ' || i % 3 == 0 { 80 } else { 40 });
        }
    }

    /// Shows keys that are pressed together, and does what they do.
    pub fn keys(&self, names: &[&str], then: impl Fn()) {
        self.front.set_keys(ModelRc::new(VecModel::from_iter(names.iter().map(|name| (*name).into()))));
        for i in 1..=4 {
            self.front.set_keys_shown(i as f32 / 4.0);
            self.roll(STEP);
        }
        self.roll(240);
        self.front.set_pressed(true);
        self.roll(200);
        then();
        self.roll(160);
        self.front.set_pressed(false);
        self.roll(240);
        for i in (0..4).rev() {
            self.front.set_keys_shown(i as f32 / 4.0);
            self.roll(STEP);
        }
    }

    /// Draws the box of a snap from where the mouse is to here. TaDock steps aside for it.
    pub fn draw_box(&self, to: (f32, f32), ms: u64) {
        let (x, y) = self.mouse.get();
        self.aside.set(true);
        self.frozen.set(Some([x, y, x, y]));
        self.front.set_down(true);
        self.go(to, ms);
        self.front.set_down(false);
        self.front.set_cross(false);
        self.frozen.set(None);
        self.aside.set(false);
    }

    /// Lets go of what the mouse holds.
    pub fn let_go(&self) {
        let load = self.load.take().unwrap();
        let (x, y) = self.mouse.get();
        let (left, _) = self.on_panel(0.0, 0.0);
        self.front.set_file("".into());
        self.front.set_down(false);
        self.desk.dropped(&load, x - left, y - self.ui.get_goal_top());
        self.over.set(false);
    }

    /// Ticks the reminders that were added first.
    pub fn done_with(&self, how_many: i32) {
        (1..=how_many).for_each(|i| self.ui.global::<Reminders>().invoke_tick(i));
    }

    /// Says something about the time that went by.
    pub fn caption(&self, text: &str, ms: u64) {
        self.front.set_caption(text.into());
        for i in (1..=5).chain(std::iter::repeat_n(5, (ms / STEP) as usize)).chain((0..5).rev()) {
            self.front.set_caption_shown(i as f32 / 5.0);
            self.roll(STEP);
        }
    }

    /// Pins a part of another picture right where it was, the way a snap is pinned.
    pub fn pin(&self, other: &Film, [left, top, w, h]: [f32; 4]) {
        let [x, y, w, h] = [left, top, w, h].map(|n| (n * self.scale) as usize);
        let (all, line) = (other.picture(), (other.w * other.scale) as usize);
        let pin = Pinned::new().unwrap();
        let view = newest_view();
        pin.show().unwrap();
        pin.global::<Look>().set_dark(self.dark);
        let mut part = SharedPixelBuffer::<Rgb8Pixel>::new(w as u32, h as u32);
        for (i, pixel) in part.make_mut_slice().iter_mut().enumerate() {
            let from = 4 * ((y + i / w) * line + x + i % w);
            *pixel = Rgb8Pixel { r: all[from], g: all[from + 1], b: all[from + 2] };
        }
        pin.set_picture(Image::from_rgb8(part));
        pin.set_w(w as f32);
        pin.set_h(h as f32);
        view.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: self.scale });
        let (w, h) = (pin.get_canvas_w().round() as usize, pin.get_canvas_h().round() as usize);
        let from = pin.get_from() / self.scale;
        self.pin.replace(Some((Layer::of(&view, w, h), left - from, top - from)));
    }

    // The camera

    /// Draws again what changed.
    pub fn draw(&self) {
        let all = [self.w, self.h].map(|side| (side * self.scale) as usize);
        for (view, page) in [&self.layers[0], &self.layers[2]] {
            page.borrow_mut().draw(view, all);
        }
        // Like the real window: it grows at once, and only gets smaller when nothing moves anymore.
        let (view, page) = &self.layers[1];
        let page = &mut *page.borrow_mut();
        let w = (self.ui.get_canvas_w() * self.scale / 2.0).ceil() as usize * 2;
        let h = (self.ui.get_canvas_h() * self.scale).ceil() as usize;
        page.draw(view, [w.max(page.w), h.max(page.h)]);
        if !view.has_active_animations() {
            page.draw(view, [w, h]);
        }
    }

    /// Everything on top of each other, with round corners.
    fn picture(&self) -> Vec<u8> {
        self.draw();
        let (w, h) = ((self.w * self.scale) as usize, (self.h * self.scale) as usize);
        let mut out: Vec<[u32; 3]> = {
            let back = self.layers[0].1.borrow();
            back.pixels.iter().map(|p| [p.red as u32, p.green as u32, p.blue as u32]).collect()
        };
        if let Some((page, x, y)) = &*self.pin.borrow() {
            page.lay_on(&mut out, w, (x * self.scale) as isize, (y * self.scale) as isize);
        }
        if let Some([x0, y0, x1, y1]) = self.frozen.get() {
            let [x0, x1] = [x0.min(x1), x0.max(x1)].map(|x| (x * self.scale) as usize);
            let [y0, y1] = [y0.min(y1), y0.max(y1)].map(|y| (y * self.scale) as usize);
            let line = (1.5 * self.scale) as usize;
            for (i, old) in out.iter_mut().enumerate() {
                let (x, y) = (i % w, i / w);
                let near = |a: usize, from: usize, to: usize, by: usize| a + by >= from && a < to + by;
                if !(near(x, x0, x1, 0) && near(y, y0, y1, 0)) || x0 == x1 {
                    let edge = near(x, x0, x1, line) && near(y, y0, y1, line) && x0 != x1;
                    *old = if edge { [255; 3] } else { old.map(|c| c * 58 / 100) };
                }
            }
        }
        if !self.aside.get() {
            let mine = self.layers[1].1.borrow();
            mine.lay_on(&mut out, w, (w as isize - mine.w as isize) / 2, 0);
        }
        self.layers[2].1.borrow().lay_on(&mut out, w, 0, 0);
        let round = 14.0 * self.scale;
        let mut bytes = Vec::with_capacity(w * h * 4);
        for (i, [r, g, b]) in out.into_iter().enumerate() {
            let (x, y) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
            let far = |at: f32, end: f32| (round - at).max(at - (end - round)).max(0.0);
            let (x, y) = (far(x, w as f32), far(y, h as f32));
            let seen = (round + 0.5 - (x * x + y * y).sqrt()).clamp(0.0, 1.0);
            bytes.extend([r as u8, g as u8, b as u8, (seen * 255.0) as u8]);
        }
        bytes
    }

    pub fn roll(&self, ms: u64) {
        for _ in 0..ms / STEP {
            pass(STEP);
            let Some(out) = &mut *self.out.borrow_mut() else {
                self.draw();
                continue;
            };
            let mut picture = self.picture();
            // Nobody sees this in the shadows, but the file gets a seventh smaller.
            picture.chunks_exact_mut(4).flat_map(|pixel| &mut pixel[..3]).for_each(|colour| *colour |= 1);
            out.stdin.as_mut().unwrap().write_all(&picture).unwrap();
        }
    }

    /// Everything after this is in the moving picture, until `cut`.
    pub fn start(&self, name: &str, how: &[&str]) {
        let (w, h) = ((self.w * self.scale) as usize, (self.h * self.scale) as usize);
        self.out.replace(Some(ffmpeg(name, "webp", self.dark, (w, h), how)));
    }

    pub fn cut(&self) {
        finish(self.out.take().unwrap());
    }

    pub fn still(&self, name: &str) {
        pass(700);
        let (w, h) = ((self.w * self.scale) as usize, (self.h * self.scale) as usize);
        let mut out = ffmpeg(name, "png", self.dark, (w, h), &["-frames:v", "1"]);
        out.stdin.as_mut().unwrap().write_all(&self.picture()).unwrap();
        finish(out);
    }
}

/// Saves pictures that are written to it, as docs/pictures/name-light or name-dark.
fn ffmpeg(name: &str, kind: &str, dark: bool, (w, h): (usize, usize), how: &[&str]) -> Child {
    let name = format!("docs/pictures/{name}-{}.{kind}", if dark { "dark" } else { "light" });
    println!("{name}");
    let (size, rate) = (format!("{w}x{h}"), (1000 / STEP).to_string());
    Command::new("ffmpeg")
        .args(["-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &size])
        .args(["-r", &rate, "-i", "-"])
        .args(how)
        .arg(name)
        .stdin(Stdio::piped())
        .spawn()
        .expect("ffmpeg is needed for this")
}

fn finish(mut out: Child) {
    drop(out.stdin.take());
    assert!(out.wait().unwrap().success());
}

/// The five moods and the six cats, one small picture each. Nothing is behind the cat here.
pub fn cats(dark: bool) {
    use stage::Cat::*;
    use stage::Mood::*;
    const SCALE: f32 = 2.0;
    for (name, kind, mood) in [
        ("asleep", Black, Asleep),
        ("awake", Black, Awake),
        ("curious", Black, Curious),
        ("happy", Black, Happy),
        ("worried", Black, Worried),
        ("cat-black", Black, Awake),
        ("cat-tilapia", Tilapia, Awake),
        ("cat-orange-tabby", OrangeTabby, Awake),
        ("cat-calico", Calico, Awake),
        ("cat-tuxedo", Tuxedo, Awake),
        ("cat-siamese", Siamese, Awake),
    ] {
        let cat = stage::Portrait::new().unwrap();
        let view = newest_view();
        cat.show().unwrap();
        cat.global::<stage::Look>().set_dark(dark);
        cat.global::<stage::Look>().set_cat(kind);
        cat.set_mood(mood);
        // A curious cat looks at a file.
        let look = if mood == Curious { 0.8 } else { 0.0 };
        cat.set_look_x(look);
        cat.set_look_y(look);
        cat.set_file(mood == Curious);
        view.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: SCALE });
        let (w, h) = ((156.0 * SCALE) as usize, (104.0 * SCALE) as usize);
        let mut out = ffmpeg(name, "png", dark, (w, h), &["-frames:v", "1"]);
        let bytes: Vec<u8> = Layer::of(&view, w, h)
            .pixels
            .iter()
            .flat_map(|p| {
                let whole = |c: u8| (c as u32 * 255 / p.alpha.max(1) as u32).min(255) as u8;
                [whole(p.red), whole(p.green), whole(p.blue), p.alpha]
            })
            .collect();
        out.stdin.as_mut().unwrap().write_all(&bytes).unwrap();
        finish(out);
    }
}
