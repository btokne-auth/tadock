//! Clicks and types in the real screens, with a made-up clock. No Windows needed.
//! Run it with: cargo test -p tadock

slint::include_modules!();

#[path = "../src/book.rs"]
mod book;
#[path = "../src/calendar.rs"]
mod calendar;
#[path = "../src/convert.rs"]
#[allow(dead_code)]
mod convert;
#[path = "../src/drawer.rs"]
mod drawer;
#[path = "../src/history.rs"]
mod history;
#[path = "../src/note.rs"]
mod note;
#[path = "../src/pinned.rs"]
#[allow(dead_code)]
mod pinned;
#[path = "../src/reminders.rs"]
#[allow(dead_code)]
mod reminders;
#[path = "../src/rows.rs"]
mod rows;
#[path = "../src/saving.rs"]
mod saving;
#[path = "../src/shelf.rs"]
#[allow(dead_code)]
mod shelf;
#[path = "../src/turned.rs"]
mod turned;
#[path = "../src/viewer.rs"]
mod viewer;

use book::{Book, Shown, first_width};
use convert::{News, Why};
use note::Note;
use pinned::{Fed, Feed, Pinning, Pixels, Reminded, Sheet, ToPin, offer, tidy_name};
use reminders::{Pictures, Wish};
use shelf::Load;
use slint::platform::software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType};
use slint::platform::{Key, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{LogicalPosition, Model, PhysicalSize, PlatformError, Rgb8Pixel, SharedPixelBuffer};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;
use tadock_core::convert::{Kind, Way};
use tadock_core::pinned::{Bookmark, Crop, Details, Pen};
use tadock_core::snap::Piece;
use tadock_core::sound::{BARS, Own, Part};
use tadock_core::store::{self, Store, What};
use tadock_core::zone::{MANILA, Zone};
use tadock_core::{Keys, Moment, Sound};

/// How tall the first groups in the settings are: the cats, General, and Shortcuts.
const CATS: f32 = 138.0;
const GENERAL: f32 = 138.0;
const KEYS: f32 = 102.0;
const TOOLS: f32 = 210.0;
/// The middle of "Check for updates", from the top of the last group.
const CHECK: f32 = 24.0 + 79.0;

/// The middle of a row under Tools, if nothing is scrolled away.
fn tools_row(row: u32) -> f32 {
    96.0 + CATS + GENERAL + KEYS + 42.0 + 36.0 * row as f32
}

thread_local!(static CLOCK: Cell<u64> = const { Cell::new(0) });
thread_local!(static VIEWS: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) });

struct Screen;
impl Platform for Screen {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let view = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        VIEWS.set(Some(view.clone()));
        Ok(view)
    }
    fn duration_since_start(&self) -> Duration {
        Duration::from_millis(CLOCK.get())
    }
}

struct Pretend {
    now: Rc<Cell<Moment>>,
    sounds: Rc<Cell<u32>>,
    played: Rc<Cell<Option<(Sound, u32)>>>,
    copied: Rc<RefCell<String>>,
    idle: Rc<Cell<u64>>,
    pins: Rc<Cell<u32>>,
    to_pin: Rc<RefCell<Option<ToPin>>>,
    full: Rc<Cell<bool>>,
    asked: Rc<RefCell<Vec<String>>>,
    has_word: Rc<Cell<bool>>,
    /// This Windows can leave a window out of what is shared.
    new_windows: Rc<Cell<bool>>,
    pictures: Rc<RefCell<Vec<PathBuf>>>,
    /// How large the snaps are, and which picture the screens wait for.
    shot: Rc<Cell<(u32, u32)>>,
    wanted: Rc<RefCell<Vec<Wanted>>>,
    /// Why nothing can be saved in the folder with the pictures of the reminders.
    refuses: Rc<Cell<Option<&'static str>>>,
    /// How many minutes old every file is.
    age: Rc<Cell<Option<i64>>>,
    /// There is an app that opens a calendar file.
    has_app: Rc<Cell<bool>>,
}
/// Its number, where it is, and how large it should be.
type Wanted = (u32, Option<PathBuf>, (u32, u32));

impl reminders::Computer for Pretend {
    fn zone(&self) -> Zone {
        Zone { name: MANILA.0.into(), ahead: 480, summer: None, here: Some(MANILA.1) }
    }
    fn has_app_for(&self, _ending: &str) -> bool {
        self.has_app.get()
    }
    fn now(&self) -> Moment {
        self.now.get()
    }
    fn sound(&self, sound: Sound, volume: u32) {
        self.sounds.set(self.sounds.get() + 1);
        self.played.set(Some((sound, volume)));
    }
    fn copy(&self, text: &str) -> bool {
        *self.copied.borrow_mut() = text.into();
        true
    }
    fn clipboard(&self) -> Option<String> {
        Some(self.copied.borrow().clone())
    }
    fn start_with_windows(&self, _on: bool) {}
    // Another app has this one.
    fn shortcut(&self, _which: i32, keys: Option<Keys>) -> bool {
        keys != Keys::read("Ctrl + Shift + S")
    }
    fn dark(&self) -> bool {
        false
    }
    fn trouble(&self, why: &str) {
        if self.refuses.get().is_none() {
            panic!("{why}");
        }
        self.asked.borrow_mut().push(format!("sorry: {why}"));
    }
    fn idle(&self) -> Duration {
        Duration::from_secs(self.idle.get())
    }
    fn pin_again(&self) {
        self.pins.set(self.pins.get() + 1);
    }
    fn pin(&self, what: ToPin) -> Pinning {
        if self.full.get() {
            return Pinning::TooMany;
        }
        let (line, how) = match &what {
            ToPin::Kept(Fed { id, name, words, path, .. }) => {
                let id = id.unwrap_or(0);
                (format!("pin {id}: {name}, {}, {}", path.display(), words.len()), Pinning::Shows)
            }
            ToPin::File { on, name } => {
                (format!("open {}: {name}, {}, {}", on.id, on.value, on.words.len()), Pinning::Opens)
            }
            ToPin::Text { on, name, text } => (format!("note {}: {name}, {text}", on.id), Pinning::Shows),
            ToPin::Reminder { name, words, file } => {
                let file = file.as_ref().map_or("the last snap".into(), |file| file.display().to_string());
                (format!("pin the picture of {name}: {file}, {}", words.len()), Pinning::Shows)
            }
        };
        self.asked.borrow_mut().push(line);
        self.to_pin.replace(Some(what));
        how
    }
    fn choose(&self, wish: Wish) {
        let what = match wish {
            Wish::Convert => "choose",
            Wish::Shelf => "choose for the shelf",
            Wish::Sound | Wish::Part => "choose a sound",
            Wish::Folder => "choose a folder",
        };
        self.asked.borrow_mut().push(what.into());
    }
    fn cut_sound(&self, file: &Path, part: Part) {
        self.asked.borrow_mut().push(format!("{} to {} of {}", part.from, part.to, file.display()));
    }
    fn has(&self, way: Way) -> bool {
        way != Way::Word || self.has_word.get()
    }
    fn convert(&self, number: u32, files: &[PathBuf], to: Kind, wait: u32, folder: Option<&Path>) {
        let names: Vec<String> = files.iter().map(|file| file.display().to_string()).collect();
        let wait = if to == Kind::Gif { format!(", {wait}") } else { String::new() };
        let folder = folder.map_or(String::new(), |folder| format!(", in {}", folder.display()));
        let line = format!("{number}: {} to {}{wait}{folder}", names.join(" + "), to.ending());
        self.asked.borrow_mut().push(line);
    }
    fn stop_converting(&self) {
        self.asked.borrow_mut().push("stop".into());
    }
    fn open(&self, path: &Path) {
        self.asked.borrow_mut().push(format!("open {}", path.display()));
    }
    fn rename(&self, old: &Path, new: &Path) -> Result<(), &'static str> {
        if new.ends_with("taken.pdf") {
            return Err("There’s already a file with that name.");
        }
        self.asked.borrow_mut().push(format!("{} is now {}", old.display(), new.display()));
        Ok(())
    }
    fn open_link(&self, address: &str) {
        self.asked.borrow_mut().push(format!("open {address}"));
    }
    fn copy_file(&self, path: &Path) -> bool {
        self.asked.borrow_mut().push(format!("copy {}", path.display()));
        true
    }
    fn copy_picture(&self, path: &Path) -> bool {
        self.asked.borrow_mut().push(format!("copy the picture {}", path.display()));
        true
    }
    fn there(&self, path: &Path) -> bool {
        if path.starts_with("/tadock") {
            return self.pictures.borrow().iter().any(|picture| picture == path);
        }
        !path.to_string_lossy().contains("lost")
    }
    fn is_folder(&self, path: &Path) -> bool {
        path.extension().is_none()
    }
    fn size(&self, _path: &Path) -> u64 {
        300 << 20
    }
    fn age(&self, _path: &Path) -> Option<i64> {
        self.age.get()
    }
    fn save_snap(&self, name: &str) -> Option<PathBuf> {
        let path = Path::new("/tadock/shelf").join(format!("{name}.png"));
        self.pictures.borrow_mut().push(path.clone());
        Some(path)
    }
    fn keep_snap(&self, name: &str) -> Result<PathBuf, &'static str> {
        self.keep(name, "png")
    }
    fn keep_copy(&self, path: &Path, name: &str) -> Result<PathBuf, &'static str> {
        if !self.pictures.borrow().iter().any(|picture| picture == path) {
            return Err("The picture is gone.");
        }
        self.keep(name, path.extension().unwrap().to_str().unwrap())
    }
    fn picture_size(&self, file: Option<&Path>) -> Option<(u32, u32)> {
        let there = file.is_none_or(|file| self.pictures.borrow().iter().any(|picture| picture == file));
        there.then(|| self.shot.get())
    }
    fn draw_picture(&self, number: u32, file: Option<&Path>, size: (u32, u32)) {
        self.wanted.borrow_mut().push((number, file.map(PathBuf::from), size));
    }
    fn save_picture(&self, name: &str, _bytes: &[u8]) -> Option<PathBuf> {
        let path = Path::new("/tadock/shelf").join(name);
        self.pictures.borrow_mut().push(path.clone());
        Some(path)
    }
    fn save_picture_in(&self, from: Option<&Path>, name: &str, folder: &Path) -> Option<PathBuf> {
        let from = from.map_or("the snap".into(), |from| from.display().to_string());
        self.asked.borrow_mut().push(format!("save {from}"));
        self.refuses.get().is_none().then(|| folder.join(format!("{name}.png")))
    }
    fn text_in(&self, path: &Path) -> Result<String, &'static str> {
        match path.file_stem().unwrap().to_str().unwrap() {
            "huge" => Err("Too much text"),
            "empty" => Ok(" \n".into()),
            name => Ok(format!("What is in {name}\nand its second line\n")),
        }
    }
    fn downloads(&self) -> Option<PathBuf> {
        Some("/downloads".into())
    }
    fn save_text(&self, name: &str, ending: &str, text: &str, folder: &Path) -> Option<PathBuf> {
        if self.refuses.get().is_some() {
            return None;
        }
        self.asked.borrow_mut().push(format!("save {name}.{ending}: {text}"));
        Some(folder.join(format!("{name}.{ending}")))
    }
    fn pull(&self, load: Load) {
        self.asked.borrow_mut().push(format!("pull {load:?}"));
    }
    fn hide_from_sharing(&self, _on: bool) -> bool {
        self.new_windows.get()
    }
    fn clean_up(&self, folder: Pictures, except: &[PathBuf]) {
        let folder = match folder {
            Pictures::Shelf => "/tadock/shelf",
            Pictures::Reminders => "/tadock/reminders",
        };
        let names: Vec<_> = except.iter().map(|path| path.file_name()).collect();
        let stays = |picture: &PathBuf| !picture.starts_with(folder) || names.contains(&picture.file_name());
        self.pictures.borrow_mut().retain(stays);
    }
}

impl Pretend {
    /// The next name that is free in the folder with the pictures of the reminders.
    fn keep(&self, name: &str, ending: &str) -> Result<PathBuf, &'static str> {
        if let Some(why) = self.refuses.get() {
            return Err(why);
        }
        let mut pictures = self.pictures.borrow_mut();
        let more = (1..).map(|n| if n == 1 { String::new() } else { format!(" ({n})") });
        let mut paths =
            more.map(|more| Path::new("/tadock/reminders").join(format!("{name}{more}.{ending}")));
        let path = paths.find(|path| !pictures.contains(path)).unwrap();
        pictures.push(path.clone());
        Ok(path)
    }
}

/// TaDock on a pretend laptop.
struct Laptop {
    ui: TaDock,
    desk: Rc<reminders::Desk>,
    view: Rc<MinimalSoftwareWindow>,
    now: Rc<Cell<Moment>>,
    sounds: Rc<Cell<u32>>,
    /// Which one was the last, and how loud.
    played: Rc<Cell<Option<(Sound, u32)>>>,
    copied: Rc<RefCell<String>>,
    /// For how many seconds nobody touched it.
    idle: Rc<Cell<u64>>,
    /// How many pictures are pinned.
    pins: Rc<Cell<u32>>,
    /// There can't be more pins.
    /// The last thing that went from the shelf to the screen.
    to_pin: Rc<RefCell<Option<ToPin>>>,
    full: Rc<Cell<bool>>,
    /// What TaDock asked the computer to do with files.
    asked: Rc<RefCell<Vec<String>>>,
    has_word: Rc<Cell<bool>>,
    new_windows: Rc<Cell<bool>>,
    /// The screenshots in TaDock's own folders.
    pictures: Rc<RefCell<Vec<PathBuf>>>,
    shot: Rc<Cell<(u32, u32)>>,
    wanted: Rc<RefCell<Vec<Wanted>>>,
    refuses: Rc<Cell<Option<&'static str>>>,
    age: Rc<Cell<Option<i64>>>,
    has_app: Rc<Cell<bool>>,
}

impl Laptop {
    fn new() -> Laptop {
        let _ = slint::platform::set_platform(Box::new(Screen));
        let ui = TaDock::new().unwrap();
        let view = VIEWS.take().unwrap();
        ui.show().unwrap();
        view.dispatch_event(WindowEvent::WindowActiveChanged(true));
        let now = Rc::new(Cell::new("2026-12-24 14:15".parse().unwrap()));
        let (sounds, played) = (Rc::new(Cell::new(0)), Rc::<Cell<Option<(Sound, u32)>>>::default());
        let (copied, idle, pins) = (Rc::default(), Rc::default(), Rc::<Cell<u32>>::default());
        let (asked, has_word) = (Rc::<RefCell<Vec<String>>>::default(), Rc::new(Cell::new(true)));
        let (new_windows, full) = (Rc::new(Cell::new(true)), Rc::<Cell<bool>>::default());
        let pictures = Rc::<RefCell<Vec<PathBuf>>>::default();
        let to_pin = Rc::<RefCell<Option<ToPin>>>::default();
        let (shot, wanted, refuses) = (Rc::new(Cell::new((340, 292))), Rc::default(), Rc::default());
        let (age, has_app) = (Rc::<Cell<Option<i64>>>::default(), Rc::new(Cell::new(true)));
        let computer = Pretend {
            now: now.clone(),
            sounds: sounds.clone(),
            played: played.clone(),
            copied: Rc::clone(&copied),
            idle: Rc::clone(&idle),
            pins: pins.clone(),
            to_pin: to_pin.clone(),
            full: full.clone(),
            asked: asked.clone(),
            has_word: has_word.clone(),
            new_windows: new_windows.clone(),
            pictures: pictures.clone(),
            shot: Rc::clone(&shot),
            wanted: Rc::clone(&wanted),
            refuses: Rc::clone(&refuses),
            age: age.clone(),
            has_app: has_app.clone(),
        };
        let desk = reminders::Desk::new(&ui, Store::in_memory().unwrap(), Rc::new(computer));
        desk.check("While your laptop was off");
        let laptop = Laptop {
            ui,
            desk,
            view,
            now,
            sounds,
            played,
            copied,
            idle,
            pins,
            to_pin,
            full,
            asked,
            has_word,
            new_windows,
            pictures,
            shot,
            wanted,
            refuses,
            age,
            has_app,
        };
        laptop.wait(100);
        laptop
    }

    /// Lets time pass for the animations and timers, and draws like the real window does.
    fn wait(&self, ms: u64) {
        for _ in 0..ms.div_ceil(16) {
            CLOCK.set(CLOCK.get() + 16);
            slint::platform::update_timers_and_animations();
            self.ui.get_grows(); // like drawing. If nobody looks at its size, the panel jumps to the next one
        }
        let size = PhysicalSize::new(self.ui.get_canvas_w() as u32, self.ui.get_canvas_h() as u32);
        self.view.set_size(size);
        self.view.draw_if_needed(|_| {});
    }

    fn clock(&self, time: &str) {
        self.now.set(time.parse().unwrap());
        self.desk.check("While your laptop was off");
        self.wait(500);
    }

    /// Counted from the panel's top left corner.
    fn point(&self, x: f32, y: f32) -> LogicalPosition {
        let top = match self.ui.get_mode() {
            Mode::Said | Mode::Aim | Mode::Guide => 34.0,
            Mode::Due | Mode::Missed | Mode::Snapped | Mode::Problem | Mode::Ask => 52.0,
            Mode::Dropped => 58.0,
            Mode::Rest => 30.0,
            Mode::Nap => 28.0,
            _ => 48.0,
        };
        let left = (self.ui.get_canvas_w() - self.ui.get_goal_w()) / 2.0;
        let position = LogicalPosition::new(left + x, top + y);
        self.view.dispatch_event(WindowEvent::PointerMoved { position });
        self.wait(32);
        position
    }

    fn click(&self, x: f32, y: f32) {
        let position = self.point(x, y);
        let button = PointerEventButton::Left;
        self.view.dispatch_event(WindowEvent::PointerPressed { position, button });
        self.view.dispatch_event(WindowEvent::PointerReleased { position, button });
        self.wait(400);
    }

    fn away(&self) {
        self.view.dispatch_event(WindowEvent::PointerExited);
        self.wait(16);
    }

    fn write(&self, text: &str) {
        for c in text.chars() {
            self.press(c.into());
        }
    }

    fn press(&self, text: slint::SharedString) {
        self.view.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        self.view.dispatch_event(WindowEvent::KeyReleased { text });
        self.wait(16);
    }

    fn add(&self, line: &str) {
        self.write(line);
        self.press(Key::Return.into());
    }

    fn names(&self) -> Vec<String> {
        self.ui.global::<Reminders>().get_items().iter().map(|i| i.name.to_string()).collect()
    }

    fn pill(&self) -> String {
        let r = self.ui.global::<Reminders>();
        format!("{} | {}", r.get_pill_name(), r.get_pill_time())
    }

    /// The Escape key goes to the window first, not to Slint.
    fn desk_escape(&self) {
        self.ui.invoke_escaped();
        self.wait(400);
    }

    /// The text of the snap that is on the card.
    fn desk_text(&self) -> String {
        self.ui.global::<Snap>().invoke_copy();
        self.copied.take()
    }

    fn said(&self) -> String {
        let card = self.ui.global::<Card>();
        format!("{} | {}", card.get_said_name(), card.get_said())
    }

    /// A box was dragged around these lines.
    fn snap(&self, lines: &str) {
        self.ui.set_mode(Mode::Aim);
        self.wait(400);
        let place = |(i, line): (usize, &str)| {
            let (y, w) = (i as f32 * 20.0, line.len() as f32 * 8.0);
            vec![Piece { text: line.into(), x: 0.0, y, w, h: 16.0 }]
        };
        self.desk.snap(&lines.lines().enumerate().map(place).collect::<Vec<_>>());
        self.wait(400);
        assert_eq!(self.ui.get_mode(), Mode::Snapped);
    }

    fn found(&self) -> String {
        let snap = self.ui.global::<Snap>();
        format!("{} | {}", snap.get_name(), snap.get_line())
    }

    /// Clicks one of the five tools along the bottom.
    fn tool(&self, i: u32) {
        self.click(50.0 + 81.0 * i as f32, self.ui.get_canvas_h() - 48.0 - 56.0 - 34.0);
    }

    fn add_snippet(&self, name: &str, text: &str) {
        let s = self.ui.global::<Snippets>();
        s.invoke_add();
        s.set_name(name.into());
        s.set_text(text.into());
        s.invoke_save();
        self.wait(100);
    }

    /// The snippets that show. The one that Enter copies has a star.
    fn snippets(&self) -> Vec<String> {
        let mark = |row: Snippet| match row.picked {
            true => format!("*{}", row.name),
            false => row.name.into(),
        };
        self.ui.global::<Snippets>().get_rows().iter().map(mark).collect()
    }

    /// The things on the shelf that show, with what their rows say.
    fn shelf(&self) -> Vec<String> {
        let row = |row: Shelved| format!("{} | {} | {}", row.name, row.line, row.button);
        self.ui.global::<Shelf>().get_rows().iter().map(row).collect()
    }

    /// The rows of the finished ones that show, with what they say. The lit one has a star.
    fn finished(&self) -> Vec<String> {
        let row = |row: Past| {
            let lit = if row.picked { "*" } else { "" };
            format!("{lit}{} | {} | {}", row.name, row.line, row.button)
        };
        self.ui.global::<History>().get_rows().iter().map(row).collect()
    }

    /// The four choices in Case.
    fn pick_case(&self, i: usize) {
        self.click([44.0, 104.0, 172.0, 236.0][i], self.ui.get_canvas_h() - 48.0 - 56.0 - 67.0 - 28.0);
    }

    /// The green button on the Convert screen.
    fn convert(&self) {
        self.click(330.0, 80.0);
    }

    /// Points at a row on the shelf, and clicks there.
    fn click_row(&self, row: u32, x: f32) {
        self.point(100.0, 82.0 + 40.0 * row as f32);
        self.click(x, 82.0 + 40.0 * row as f32);
    }
}

/// Reminders and their pictures
impl Laptop {
    /// What is in the folder with the pictures of reminders.
    fn kept(&self) -> Vec<String> {
        let pictures = self.pictures.borrow();
        let mine = pictures.iter().filter(|path| path.starts_with("/tadock/reminders"));
        mine.map(|path| path.file_name().unwrap().to_string_lossy().into_owned()).collect()
    }

    /// The pictures that the screens wait for are ready. Says how large they had to be.
    fn pictures_come(&self) -> Vec<(u32, u32)> {
        let wanted = self.wanted.take();
        for (number, _, (w, h)) in &wanted {
            self.desk.drawn(*number, Some(Pixels::new(*w, *h)));
        }
        self.wait(200);
        wanted.into_iter().map(|(_, _, size)| size).collect()
    }

    /// The picture on the card of a reminder that is due: how large it shows there. Nothing if it's closed.
    fn on_card(&self) -> Option<(f32, f32)> {
        let view = self.ui.global::<Card>().get_view();
        view.open.then_some((view.w, view.h))
    }

    /// A snap with a time in it becomes a reminder.
    fn remind(&self, lines: &str) {
        self.snap(lines);
        self.ui.global::<Snap>().invoke_remind();
        assert_eq!(self.ui.get_mode(), Mode::Said);
    }

    /// Closes whatever is there.
    fn close(&self) {
        self.away();
        self.ui.invoke_fold();
        self.wait(1000);
    }

    /// The panel's own size.
    fn size(&self) -> (f32, f32) {
        (self.ui.get_goal_w(), self.ui.get_goal_h())
    }

    fn first_item(&self) -> Item {
        self.ui.global::<Reminders>().get_items().row_data(0).unwrap()
    }
}

fn home(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(|name| Path::new("/home/ana").join(name)).collect()
}

/// The last thing that TaDock asked the computer to do with a file.
fn asked(l: &Laptop) -> String {
    l.asked.borrow().last().cloned().unwrap_or_default()
}

fn made(path: &str) -> News {
    News::Made { path: path.into(), count: 1, beside: true }
}

#[test]
fn converting_a_file() {
    let l = Laptop::new();
    let c = l.ui.global::<Convert>();
    l.ui.invoke_open();
    l.wait(400);
    l.tool(1);
    assert_eq!((l.ui.get_mode(), c.get_name().as_str()), (Mode::Convert, ""));
    l.click(350.0, 53.0);
    assert_eq!(asked(&l), "choose");
    // The panel is out of the way while they look for it. Changing their mind changes nothing.
    assert!(l.ui.get_small());
    l.desk.chosen(Wish::Convert, &[]);
    l.wait(1000);
    assert!(l.ui.get_small());
    l.desk.chosen(Wish::Convert, &home(&["Notes.md"]));
    l.wait(400);
    assert_eq!((l.ui.get_mode(), c.get_name().as_str()), (Mode::Convert, "Notes.md"));
    // Change, and then not after all: that file is still there.
    l.click(382.0, 21.0);
    assert!(l.ui.get_small());
    l.desk.chosen(Wish::Convert, &[]);
    l.wait(400);
    assert_eq!((l.ui.get_mode(), c.get_name().as_str()), (Mode::Convert, "Notes.md"));
    l.click(382.0, 21.0);
    l.desk.chosen(Wish::Convert, &home(&["Report 1.2.docx"]));
    l.wait(400);
    let kinds: Vec<String> = c.get_kinds().iter().map(Into::into).collect();
    assert_eq!(
        (c.get_name().as_str(), kinds.join(" "), c.get_picked()),
        ("Report 1.2.docx", "PDF TXT MD".into(), 0)
    );
    // Picking what it becomes only changes what the green button says.
    l.click(107.0, 80.0);
    assert_eq!((c.get_picked(), c.get_action().as_str()), (1, "Convert to TXT"));
    assert_eq!(c.get_about(), "Only the words, without the design");
    l.click(45.0, 80.0);
    assert_eq!((c.get_picked(), c.get_action().as_str()), (0, "Convert to PDF"));
    assert_eq!((asked(&l).as_str(), l.ui.get_mode()), ("choose", Mode::Convert), "nothing started yet");

    // Another window comes to the front, to look something up. The file is still there after.
    l.ui.set_aside(true);
    l.away();
    l.wait(59_000);
    assert_eq!(l.ui.get_mode(), Mode::Convert);
    l.wait(2_000);
    assert!(l.ui.get_small());
    l.ui.invoke_open();
    l.wait(400);
    l.tool(1);
    assert_eq!(c.get_name(), "Report 1.2.docx");

    l.convert();
    assert_eq!((l.ui.get_mode(), c.get_making().as_str()), (Mode::Making, "Making Report 1.2.pdf"));
    assert_eq!(asked(&l), "1: /home/ana/Report 1.2.docx to pdf");
    l.desk.converted(1, News::Part(0.5));
    l.desk.converted(1, News::Part(0.2)); // never goes back
    l.desk.converted(7, made("/other.pdf")); // about something else
    assert_eq!(c.get_part(), 0.5);
    l.desk.converted(1, News::Asks);
    assert_eq!(c.get_making(), "Word has a question for you");
    l.desk.converted(1, made("/home/ana/Report 1.2.pdf"));
    l.wait(1100);
    assert_eq!((l.ui.get_mode(), l.ui.get_takes_keys()), (Mode::Made, false));
    assert_eq!(format!("{}{}", c.get_made(), c.get_made_ending()), "Report 1.2.pdf");
    assert_eq!(c.get_where(), "Next to the original");

    // A click on the name, a new name, Enter.
    l.click(100.0, 22.0);
    assert!(c.get_renaming() && l.ui.get_takes_keys());
    l.write("taken");
    l.press(Key::Return.into());
    assert_eq!(
        (c.get_made().as_str(), c.get_where().as_str()),
        ("Report 1.2", "There’s already a file with that name.")
    );
    l.wait(4100);
    assert_eq!(c.get_where(), "Next to the original");
    l.click(100.0, 22.0);
    l.write("nope");
    l.ui.invoke_escaped();
    l.wait(100);
    assert_eq!((c.get_renaming(), c.get_made().as_str(), l.ui.get_mode()), (false, "Report 1.2", Mode::Made));
    // Undo gives the old name back.
    l.click(100.0, 22.0);
    l.write("Draft");
    l.press(Key::Return.into());
    assert_eq!((c.get_made().as_str(), c.get_where().as_str()), ("Draft", "File renamed"));
    assert!(c.get_renamed());
    l.click(159.0, 44.0);
    assert_eq!(asked(&l), "/home/ana/Draft.pdf is now /home/ana/Report 1.2.pdf");
    assert_eq!((c.get_made().as_str(), c.get_where().as_str()), ("Report 1.2", "Next to the original"));
    assert!(!c.get_renamed());
    l.click(100.0, 22.0);
    l.write("Final: Ana?");
    l.click(330.0, 31.0); // Open, while the name is still being typed
    assert_eq!(
        l.asked.borrow()[l.asked.borrow().len() - 2..],
        ["/home/ana/Report 1.2.pdf is now /home/ana/Final Ana.pdf", "open /home/ana/Final Ana.pdf"]
    );
    l.wait(1000);
    assert!(l.ui.get_small());
    // That one is done, so the screen starts empty.
    l.ui.invoke_open();
    l.wait(400);
    l.tool(1);
    assert_eq!(c.get_name(), "");
}

#[test]
fn converting_without_word() {
    let l = Laptop::new();
    let c = l.ui.global::<Convert>();
    l.has_word.set(false);
    l.desk.chosen(Wish::Convert, &home(&["Report.docx"]));
    l.wait(400);
    assert_eq!(c.get_action(), "Convert to TXT", "it starts with one that works");
    l.click(45.0, 80.0);
    l.convert();
    l.wait(1100);
    assert_eq!(l.ui.get_mode(), Mode::Problem);
    assert_eq!(
        (c.get_problem().as_str(), c.get_why().as_str(), c.get_instead().as_str()),
        ("Can’t make the PDF", "Word isn’t on this laptop.", "Save as TXT")
    );
    assert!(l.asked.borrow().is_empty());
    l.click(280.0, 92.0);
    assert_eq!((l.ui.get_mode(), asked(&l).as_str()), (Mode::Making, "2: /home/ana/Report.docx to txt"));
    // Something is due while it's being made. That goes first, and then the new file shows.
    l.ui.invoke_fold();
    l.ui.invoke_open();
    l.add("call ana 2:20pm");
    l.ui.invoke_fold();
    l.wait(1000);
    l.clock("2026-12-24 14:20");
    assert_eq!(l.ui.get_mode(), Mode::Due);
    l.desk.converted(2, News::Failed(Why::Locked));
    l.wait(1000);
    assert_eq!(l.ui.get_mode(), Mode::Due);
    l.ui.global::<Card>().invoke_done();
    l.away();
    l.wait(5500);
    assert_eq!((l.ui.get_mode(), c.get_why().as_str()), (Mode::Problem, "This file is protected."));
    assert_eq!(c.get_instead(), "", "there is no way around that");
    l.click(180.0, 92.0);
    l.wait(1000);
    assert!(l.ui.get_small());
}

#[test]
fn converting_a_picture() {
    let l = Laptop::new();
    let c = l.ui.global::<Convert>();
    let kinds = |name: &str| {
        l.desk.chosen(Wish::Convert, &home(&[name]));
        l.wait(400);
        let kinds: Vec<String> = c.get_kinds().iter().map(Into::into).collect();
        kinds.join(" ")
    };
    assert_eq!(kinds("photo.JPEG"), "PDF PNG GIF TXT");
    assert_eq!(kinds("party.gif"), "PNG");
    l.convert();
    assert_eq!(c.get_making(), "Making pictures");
    l.desk.converted(1, News::Made { path: "/home/ana/party frames".into(), count: 9, beside: true });
    l.wait(1000);
    assert_eq!(c.get_where(), "9 pictures, next to the original");
    assert_eq!(kinds("meme.webp"), "PNG JPG PDF TXT");
    l.convert();
    assert_eq!(c.get_making(), "Making meme.png");
    l.desk.converted(2, News::Failed(Why::NoPicture));
    l.wait(1000);
    let said = (c.get_problem(), c.get_why(), c.get_instead());
    assert_eq!(said, ("Can’t make the PNG".into(), "Windows can’t open this picture.".into(), "".into()));
}

#[test]
fn a_few_pictures_become_one_file() {
    let l = Laptop::new();
    let c = l.ui.global::<Convert>();
    // Dropped in any order.
    let trip = Load::Files(home(&["Trip 10.png", "Trip 2.jpg", "Trip 1.HEIC"]));
    assert!(l.desk.over(&trip) && l.desk.moved(60.0, 50.0));
    l.desk.dropped(&trip, 60.0, 50.0);
    l.wait(400);
    let kinds: Vec<String> = c.get_kinds().iter().map(Into::into).collect();
    assert_eq!((c.get_name().as_str(), kinds.join(" ")), ("3 pictures", "GIF PDF".into()));
    assert_eq!(c.get_about(), "One GIF that moves, in the order of their names");
    // How long each one shows.
    assert!(c.get_moving() && c.get_speed() == 2);
    l.click(222.0, 123.0);
    assert_eq!(c.get_speed(), 0);
    l.convert();
    assert_eq!(c.get_making(), "Making Trip.gif");
    let wanted = "1: /home/ana/Trip 1.HEIC + /home/ana/Trip 2.jpg + /home/ana/Trip 10.png to gif, 20";
    assert_eq!(asked(&l), wanted);
    l.desk.converted(1, News::Failed(Why::NoPicture));
    l.wait(1000);
    assert_eq!((c.get_problem().as_str(), c.get_instead().as_str()), ("Can’t make the GIF", ""));
    assert_eq!(c.get_why(), "Windows can’t open one of these pictures.");
    l.click(180.0, 92.0);
    l.wait(400);

    // Or one PDF. There's no speed then.
    l.desk.chosen(Wish::Convert, &home(&["a.png", "b.png"]));
    l.wait(400);
    l.click(131.0, 80.0);
    assert_eq!((c.get_action().as_str(), c.get_moving()), ("Convert to PDF", false));
    l.convert();
    assert_eq!(asked(&l), "2: /home/ana/a.png + /home/ana/b.png to pdf");
    l.desk.converted(2, made("/home/ana/a.pdf"));
    l.wait(1000);

    // Anything else goes one at a time.
    l.desk.chosen(Wish::Convert, &home(&["a.png", "Report.docx"]));
    assert_eq!((l.ui.get_mode(), c.get_problem().as_str()), (Mode::Problem, "One file at a time"));
    let many: Vec<String> = (0..101).map(|n| format!("{n}.png")).collect();
    l.desk.chosen(Wish::Convert, &home(&many.iter().map(String::as_str).collect::<Vec<_>>()));
    assert_eq!(c.get_problem(), "Too many pictures");
}

#[test]
fn stopping_a_conversion() {
    let l = Laptop::new();
    let c = l.ui.global::<Convert>();
    l.desk.chosen(Wish::Convert, &home(&["Scan.pdf"]));
    l.wait(400);
    let kinds: Vec<String> = c.get_kinds().iter().map(Into::into).collect();
    assert_eq!(kinds.join(" "), "Word PNG TXT MD");
    l.click(93.0, 80.0);
    assert_eq!(c.get_about(), "Every page as a picture, in a new folder");
    l.convert();
    assert_eq!(c.get_making(), "Making pictures");
    l.point(200.0, 30.0); // Stop shows up under the mouse
    l.click(288.0, 24.0);
    assert_eq!(
        (l.ui.get_mode(), asked(&l).as_str(), c.get_name().as_str()),
        (Mode::Convert, "stop", "Scan.pdf")
    );
    l.desk.converted(1, made("/home/ana/late.png"));
    l.wait(1000);
    assert_eq!((l.ui.get_mode(), c.get_busy()), (Mode::Convert, false));
    // Many pages become a folder. It still knows what was picked.
    l.convert();
    l.desk.converted(2, News::Made { path: "/home/ana/Scan pages".into(), count: 12, beside: true });
    l.wait(1100);
    assert_eq!((c.get_made().as_str(), c.get_made_ending().as_str()), ("Scan pages", ""));
    assert_eq!(c.get_where(), "12 pictures, next to the original");
}

#[test]
fn the_eyes_follow_what_is_dragged() {
    let l = Laptop::new();
    let looks = || (l.ui.get_look_x(), l.ui.get_look_y());
    // Somewhere on the screen, while the cat sleeps: far to the right, and a bit lower.
    assert!(l.ui.get_mode() == Mode::Nap && looks() == (0.0, 0.0));
    let before = l.ui.get_canvas_w();
    l.desk.watch(Some((900.0, 100.0)));
    l.wait(200);
    let (x, y) = looks();
    assert!(x > 0.95 && (0.05..0.3).contains(&y), "{x} {y}");
    // The cat only looks, and the space around it counts for as long as that.
    assert!(l.ui.get_mode() == Mode::Nap && l.ui.get_canvas_w() > before);
    l.desk.watch(Some((-400.0, 700.0)));
    l.wait(200);
    let (x, y) = looks();
    assert!(x < -0.4 && y > 0.8, "{x} {y}");
    l.desk.watch(None);
    l.wait(200);
    assert!(looks() == (0.0, 0.0) && l.ui.get_canvas_w() == before);

    // Over the card, and away from it again.
    let file = Load::Files(home(&["Report.docx"]));
    assert!(l.desk.over(&file) && l.desk.moved(330.0, 60.0));
    l.wait(400);
    let (right, _) = looks();
    l.desk.moved(20.0, 60.0);
    l.wait(200);
    let (left, down) = looks();
    assert!(right > 0.8 && left < -0.3 && down > 0.8, "{right} {left} {down}");
    l.desk.left();
    l.wait(400);
    assert_eq!(looks(), (0.0, 0.0));
    // Without animations, the cat keeps still.
    l.ui.global::<Look>().set_calm(true);
    l.desk.watch(Some((900.0, 100.0)));
    l.wait(200);
    assert_eq!(looks(), (0.0, 0.0));
}

#[test]
fn dropping_a_file_on_the_cat() {
    let l = Laptop::new();
    let zones = l.ui.global::<Dropped>();
    let files = |names: &[&str]| Load::Files(home(names));
    let one = files(&["Report.docx"]);
    // It only passes by.
    assert!(l.desk.over(&one));
    l.wait(400);
    assert_eq!((l.ui.get_mode(), l.ui.get_takes_keys()), (Mode::Dropped, false));
    assert!(l.desk.moved(60.0, 50.0) && zones.get_zone() == 0);
    assert!(l.desk.moved(190.0, -20.0) && zones.get_zone() == 1);
    assert!(l.desk.moved(320.0, 50.0) && zones.get_zone() == 2);
    assert!(!l.desk.moved(420.0, 50.0) && zones.get_zone() == -1);
    l.desk.left();
    l.wait(1000);
    assert!(l.ui.get_small());

    // Let go on Convert.
    assert!(l.desk.over(&one));
    l.desk.dropped(&one, 60.0, 50.0);
    l.wait(400);
    let c = l.ui.global::<Convert>();
    assert_eq!((l.ui.get_mode(), c.get_name().as_str()), (Mode::Convert, "Report.docx"));
    // With that screen open, the whole panel is the place to drop another one.
    let other = files(&["Budget.xlsx"]);
    assert!(l.desk.over(&other) && c.get_over() && l.desk.moved(300.0, 150.0));
    l.desk.dropped(&other, 300.0, 150.0);
    assert_eq!((c.get_name().as_str(), c.get_over()), ("Budget.xlsx", false));
    // Something that isn't for Convert has its three places there, too.
    let song = files(&["song.mp3"]);
    assert!(l.desk.over(&song) && !c.get_over());
    assert_eq!(l.ui.get_mode(), Mode::Dropped);
    l.desk.left();
    l.wait(400);
    assert_eq!((l.ui.get_mode(), c.get_name().as_str()), (Mode::Convert, "Budget.xlsx"));
    assert!(l.desk.over(&song));
    l.desk.dropped(&song, 320.0, 50.0);
    assert_eq!(l.said(), "song.mp3 | On your shelf");
    l.ui.invoke_fold();
    l.wait(1000);

    // Let go on Remind me: tomorrow at 9, or any other time.
    assert!(l.desk.over(&one));
    l.desk.dropped(&one, 190.0, 50.0);
    l.wait(400);
    let p = l.ui.global::<Picker>();
    assert_eq!((l.ui.get_mode(), p.get_name().as_str()), (Mode::Edit, "Report.docx"));
    assert_eq!(p.get_when(), "Tomorrow, 9:00 AM");
    p.invoke_save();
    l.wait(400);
    assert_eq!((l.ui.get_mode(), l.said().as_str()), (Mode::Said, "Report.docx | Tomorrow, 9 AM"));
    l.ui.global::<Card>().invoke_undo();
    l.wait(400);
    assert!(l.names().is_empty() && l.ui.get_small());

    // A few that aren't pictures, a folder, or something that TaDock doesn't know: no Convert.
    for odd in [files(&["a.docx", "b.docx"]), files(&["song.mp3"]), Load::Files(vec![std::env::temp_dir()])] {
        assert!(l.desk.over(&odd));
        assert!(!l.desk.moved(60.0, 50.0) && !zones.get_can_convert());
        l.desk.dropped(&odd, 60.0, 50.0);
        l.wait(1000);
        assert!(l.ui.get_small());
    }
    assert!(!l.desk.over(&files(&[])));
    // A picked file that TaDock doesn't know says so.
    l.desk.chosen(Wish::Convert, &home(&["song.mp3"]));
    assert_eq!((l.ui.get_mode(), c.get_problem().as_str()), (Mode::Problem, "Can’t convert this one"));
}

#[test]
fn picking_a_file_while_something_is_due() {
    let l = Laptop::new();
    let c = l.ui.global::<Convert>();
    l.ui.invoke_open();
    l.add("call ana 2:20pm");
    l.ui.invoke_fold();
    l.wait(1000);
    l.clock("2026-12-24 14:20");
    assert_eq!(l.ui.get_mode(), Mode::Due);
    l.desk.chosen(Wish::Convert, &home(&["Report.docx"]));
    l.wait(1000);
    assert_eq!(l.ui.get_mode(), Mode::Due, "that goes first");
    l.ui.global::<Card>().invoke_done();
    l.away();
    l.wait(5500);
    assert_eq!((l.ui.get_mode(), c.get_name().as_str()), (Mode::Convert, "Report.docx"));

    // Two that end while something else is open: one after the other.
    l.convert();
    l.desk.chosen(Wish::Convert, &home(&["Notes.md"]));
    l.wait(400);
    assert_eq!((l.ui.get_mode(), c.get_name().as_str(), c.get_busy()), (Mode::Convert, "Notes.md", true));
    l.desk.converted(1, made("/home/ana/Report.pdf"));
    l.wait(1000);
    assert_eq!((l.ui.get_mode(), c.get_busy()), (Mode::Convert, false), "nobody closes this screen for them");
    l.convert();
    l.desk.converted(2, made("/home/ana/Notes.pdf"));
    l.wait(1000);
    assert_eq!((l.ui.get_mode(), c.get_made().as_str()), (Mode::Made, "Report"));
    l.away();
    l.wait(21_000);
    assert_eq!((l.ui.get_mode(), c.get_made().as_str()), (Mode::Made, "Notes"));
}

#[test]
fn the_shelf() {
    let l = Laptop::new();
    let s = l.ui.global::<Shelf>();
    l.ui.invoke_open();
    l.wait(400);
    l.tool(4);
    assert_eq!((l.ui.get_mode(), s.get_hint().as_str()), (Mode::Shelf, "Find on your shelf"));
    assert_eq!(s.get_none(), "Drag a file onto TaDock to keep it here");
    l.click(380.0, 32.0); // Add
    assert_eq!((asked(&l).as_str(), l.ui.get_small()), ("choose for the shelf", true));
    l.desk.chosen(Wish::Shelf, &[]);
    assert!(l.ui.get_small());
    l.desk.chosen(Wish::Shelf, &home(&["Report.pdf", "Budget.xlsx"]));
    l.wait(400);
    assert_eq!(l.ui.get_mode(), Mode::Shelf);
    assert_eq!(l.shelf(), ["Report.pdf | 7 days left | Keep", "Budget.xlsx | 7 days left | Keep"]);
    assert!(s.get_rows().iter().all(|row| row.fresh));

    // A click copies the file itself. The other app has the keyboard at once, and TaDock closes.
    l.click_row(1, 100.0);
    assert_eq!((asked(&l).as_str(), l.ui.get_takes_keys()), ("copy /home/ana/Budget.xlsx", false));
    assert_eq!(l.shelf()[1], "Budget.xlsx | Copied | Keep");
    l.wait(900);
    assert!(l.ui.get_small());

    // Keep, and not after all.
    l.ui.invoke_open();
    l.wait(400);
    l.tool(4);
    l.click_row(0, 385.0);
    assert_eq!(l.shelf()[0], "Report.pdf | Stays | Kept");
    l.click_row(0, 385.0);
    assert_eq!(l.shelf()[0], "Report.pdf | 7 days left | Keep");

    // Open, and Remove with Undo.
    l.click_row(0, OPEN);
    assert_eq!(
        (asked(&l).as_str(), l.shelf()[0].as_str()),
        ("open /home/ana/Report.pdf", "Report.pdf | Opening | Keep")
    );
    l.click_row(1, REMOVE);
    assert_eq!(l.shelf()[1], "Budget.xlsx | Removed | Undo");
    assert_eq!(s.get_hint(), "Find in 1 item");
    l.click_row(1, 385.0);
    assert_eq!(l.shelf()[1], "Budget.xlsx | 7 days left | Keep");
    l.click_row(1, REMOVE);
    l.wait(5100);
    assert_eq!(l.shelf().len(), 1);
    // The same file again is there only once.
    l.ui.invoke_fold();
    l.desk.chosen(Wish::Shelf, &home(&["Budget.xlsx", "Report.pdf"]));
    l.wait(400);
    assert_eq!(l.shelf().len(), 2);
    l.write("bud");
    assert_eq!(l.shelf(), ["Budget.xlsx | 7 days left | Keep"]);
    l.press(Key::Return.into());
    assert_eq!(asked(&l), "copy /home/ana/Budget.xlsx");
    l.wait(900);

    // Its time runs, also while nobody looks.
    l.now.set("2026-12-31 11:15".parse().unwrap());
    l.ui.invoke_open();
    l.wait(400);
    l.tool(4);
    assert_eq!(l.shelf()[1], "Report.pdf | 3 hours left | Keep");
    l.click_row(1, 385.0);
    l.write("nope");
    assert_eq!((l.shelf().len(), s.get_none().as_str()), (0, "Nothing called “nope”"));
    l.ui.invoke_escaped();
    assert_eq!((l.shelf().len(), l.ui.get_mode()), (2, Mode::Shelf));
    l.ui.invoke_escaped();
    l.now.set("2026-12-31 14:15".parse().unwrap());
    l.ui.invoke_open();
    l.wait(400);
    l.tool(4);
    assert_eq!(l.shelf(), ["Report.pdf | Stays | Kept"]);
    // The setting: never. Then there's nothing to say, and nothing to keep.
    l.click_row(0, 385.0);
    l.ui.global::<Settings>().invoke_set_shelf(2);
    l.now.set("2027-12-31 14:15".parse().unwrap());
    l.tool(4);
    l.tool(4);
    assert_eq!(l.shelf(), ["Report.pdf |  | "]);
    l.click_row(0, REMOVE + 58.0);
    assert_eq!(l.shelf(), ["Report.pdf | Removed | Undo"]);
    l.click_row(0, 385.0);
    l.ui.global::<Settings>().invoke_set_shelf(0);
    l.tool(4);
    l.tool(4);
    assert!(l.shelf().is_empty());
}

#[test]
fn renaming_on_the_shelf() {
    let l = Laptop::new();
    let s = l.ui.global::<Shelf>();
    l.desk.chosen(Wish::Shelf, &home(&["Report.pdf", "lost.docx"]));
    l.wait(400);
    l.click_row(0, PENCIL);
    assert!(s.get_rows().row_data(0).unwrap().renaming);
    assert_eq!((s.get_new_name().as_str(), s.get_new_ending().as_str()), ("Report", ".pdf"));
    l.write("Report for Ana?");
    l.press(Key::Return.into());
    assert_eq!(asked(&l), "/home/ana/Report.pdf is now /home/ana/Report for Ana.pdf");
    assert_eq!(l.shelf()[0], "Report for Ana.pdf | File renamed | Undo");
    // They look at the file in its folder first, and then change their mind.
    l.ui.invoke_fold();
    l.wait(60_000);
    l.ui.invoke_open();
    l.wait(400);
    l.tool(4);
    assert_eq!(l.shelf()[0], "Report for Ana.pdf | File renamed | Undo");
    l.click_row(0, 385.0);
    assert_eq!(asked(&l), "/home/ana/Report for Ana.pdf is now /home/ana/Report.pdf");
    assert_eq!(l.shelf()[0], "Report.pdf | 7 days left | Keep");

    // Windows doesn't want it: nothing changes, and the row says why.
    l.click_row(0, PENCIL);
    l.write("taken");
    l.press(Key::Return.into());
    assert_eq!(l.shelf()[0], "Report.pdf | There’s already a file with that name. | Keep");
    l.wait(4100);
    assert_eq!(l.shelf()[0], "Report.pdf | 7 days left | Keep");

    // Escape changes nothing. A click somewhere else saves it.
    let count = l.asked.borrow().len();
    l.click_row(0, PENCIL);
    l.write("never mind");
    l.ui.invoke_escaped();
    l.wait(100);
    assert_eq!((l.ui.get_mode(), l.shelf()[0].as_str()), (Mode::Shelf, "Report.pdf | 7 days left | Keep"));
    assert_eq!(l.asked.borrow().len(), count);
    l.click_row(0, PENCIL);
    l.write("Final");
    l.click(100.0, 32.0);
    assert_eq!(asked(&l), "/home/ana/Report.pdf is now /home/ana/Final.pdf");

    l.wait(121_000);
    assert_eq!(l.shelf()[0], "Final.pdf | 7 days left | Keep");

    // A file that was deleted says so, and can only be removed.
    assert_eq!(l.shelf()[1], "lost.docx | Not found | Keep");
    let count = l.asked.borrow().len();
    l.click_row(1, 100.0);
    assert_eq!((l.asked.borrow().len(), l.ui.get_mode()), (count, Mode::Shelf));
    l.wait(4100);
    l.click_row(1, REMOVE);
    assert_eq!(l.shelf()[1], "lost.docx | Removed | Undo");
}

#[test]
fn text_on_the_shelf() {
    let l = Laptop::new();
    let s = l.ui.global::<Shelf>();
    l.desk.chosen(Wish::Shelf, &home(&["Notes.txt", "huge.log", "empty.md", "Report.pdf"]));
    l.wait(400);
    let words: Vec<bool> = s.get_rows().iter().map(|row| row.words).collect();
    assert_eq!(words, [true, true, true, false]);
    // Its text, and not the file.
    l.click_row(0, COPY_TEXT);
    assert_eq!(*l.copied.borrow(), "What is in Notes\nand its second line\n");
    assert_eq!(l.shelf()[0], "Notes.txt | Text copied | Keep");
    assert!(!l.ui.get_takes_keys());
    l.wait(900);
    assert!(l.ui.get_small());
    l.ui.invoke_open();
    l.wait(400);
    l.tool(4);
    l.click_row(1, COPY_TEXT);
    assert_eq!(l.shelf()[1], "huge.log | Too much text | Keep");
    l.click_row(2, COPY_TEXT);
    assert_eq!(l.shelf()[2], "empty.md | No text in it | Keep");
    l.wait(4100);

    // It opens right here.
    l.click_row(0, OPEN);
    assert_eq!((l.ui.get_mode(), s.get_text_name().as_str()), (Mode::Text, "Notes.txt"));
    assert_eq!(s.get_text(), "What is in Notes\nand its second line\n");
    l.write("x"); // reading only
    assert_eq!(s.get_text(), "What is in Notes\nand its second line\n");
    l.ui.invoke_escaped();
    l.wait(400);
    assert_eq!(l.ui.get_mode(), Mode::Shelf);
    l.click_row(0, OPEN);
    s.invoke_open_file();
    assert_eq!((asked(&l).as_str(), l.ui.get_small()), ("open /home/ana/Notes.txt", true));
    l.wait(1000);
    l.ui.invoke_open();
    l.wait(400);
    l.tool(4);
    l.click_row(0, OPEN);
    l.copied.replace(String::new());
    s.invoke_copy_text();
    assert!(s.get_text_copied() && *l.copied.borrow() == "What is in Notes\nand its second line\n");
    l.wait(900);
    assert!(l.ui.get_small());

    // A new snippet with that text. Only Save is left to press.
    l.ui.invoke_open();
    l.wait(400);
    l.tool(4);
    l.click_row(0, OPEN);
    s.invoke_to_snippets();
    l.wait(400);
    let n = l.ui.global::<Snippets>();
    assert_eq!((l.ui.get_mode(), n.get_name().as_str()), (Mode::Snippet, "Notes"));
    // Closed halfway: it's still there.
    l.ui.invoke_fold();
    l.wait(1000);
    l.ui.invoke_open();
    l.wait(400);
    assert_eq!(
        (l.ui.get_mode(), n.get_text().as_str()),
        (Mode::Snippet, "What is in Notes\nand its second line")
    );
    // Another text comes in before that one was saved. Both are there in the end.
    l.ui.invoke_fold();
    l.wait(1000);
    let text = Load::Text("Room 301, ask for Leo\n\n".into());
    assert!(l.desk.over(&text) && l.ui.global::<Dropped>().get_text());
    assert!(l.desk.moved(60.0, 50.0));
    l.desk.dropped(&text, 60.0, 50.0);
    l.wait(400);
    assert_eq!((n.get_name().as_str(), n.get_text().as_str()), ("", "Room 301, ask for Leo"));
    l.write("Room");
    n.invoke_save();
    l.wait(400);
    assert_eq!(l.snippets(), ["Room", "Notes"]);
}

#[test]
fn a_picture_from_a_web_page() {
    let l = Laptop::new();
    let picture = |bytes: &[u8]| Load::Picture {
        address: "https://example.com/cat.jpg".into(),
        name: "cat?.jpg".into(),
        bytes: bytes.into(),
    };
    let zones = l.ui.global::<Dropped>();
    assert!(l.desk.over(&picture(b"")) && !zones.get_can_convert() && !zones.get_text());
    l.desk.dropped(&picture(b"jpg"), 320.0, 50.0);
    assert_eq!((l.said().as_str(), l.pictures.borrow().len()), ("cat?.jpg | On your shelf", 1));
    l.away();
    l.wait(6000);
    // The page keeps it to itself. Then its address is better than nothing.
    assert!(l.desk.over(&picture(b"")));
    l.desk.dropped(&picture(b""), 320.0, 50.0);
    l.away();
    l.wait(6000);
    l.ui.invoke_open();
    l.wait(400);
    l.tool(4);
    l.click_row(1, 100.0);
    assert_eq!(asked(&l), "copy /tadock/shelf/cat.jpg");
    l.wait(900);
    l.ui.invoke_open();
    l.wait(400);
    l.tool(4);
    l.click_row(0, 100.0);
    assert_eq!(*l.copied.borrow(), "https://example.com/cat.jpg");
}

#[test]
fn keeping_a_snap() {
    let l = Laptop::new();
    l.snap("Team lunch bukas 12nn sa Ayala");
    l.click(115.0, 92.0); // Keep
    let said = "Team lunch sa Ayala | Kept with its text";
    assert_eq!((l.ui.get_mode(), l.said().as_str()), (Mode::Said, said));
    assert_eq!(l.pictures.borrow().len(), 1);
    // Undo: the card is back, and the picture is gone.
    l.ui.global::<Card>().invoke_undo();
    l.wait(400);
    assert_eq!((l.ui.get_mode(), l.pictures.borrow().len()), (Mode::Snapped, 0));
    l.click(115.0, 92.0);
    l.away();
    l.wait(6000);
    assert!(l.ui.get_small());
    l.ui.invoke_open();
    l.wait(400);
    l.tool(4);
    assert_eq!(l.shelf(), ["Team lunch sa Ayala | 7 days left | Keep"]);
    l.click_row(0, 100.0);
    assert_eq!(asked(&l), "copy /tadock/shelf/Team lunch sa Ayala.png");
    l.wait(900);
    // Kept ones are never removed by TaDock. When they take a lot of room, it says so.
    l.snap("");
    l.click(160.0, 92.0);
    assert_eq!(l.said(), "Screenshot | On your shelf");
    l.away();
    l.wait(6000);
    l.ui.invoke_open();
    l.wait(400);
    l.tool(4);
    assert_eq!(l.shelf()[0], "Screenshot | 7 days left | Keep");
    l.click_row(0, 385.0);
    l.click_row(1, 385.0);
    assert_eq!(l.ui.global::<Shelf>().get_hint(), "Kept screenshots take 600 MB");
    // Removed for good: the picture goes to the Recycle Bin.
    l.click_row(1, REMOVE);
    assert_eq!(l.pictures.borrow().len(), 2);
    l.ui.invoke_fold();
    assert_eq!(*l.pictures.borrow(), [Path::new("/tadock/shelf/Screenshot.png")]);
}

#[test]
fn a_snap_keeps_its_text() {
    let l = Laptop::new();
    let s = l.ui.global::<Shelf>();
    let open = || {
        l.ui.invoke_open();
        l.wait(400);
        l.tool(4);
    };
    l.snap("Team lunch bukas 12nn\nsa Ayala, 2nd floor");
    let text = l.desk_text();
    l.click(115.0, 92.0); // Keep
    l.ui.invoke_card_over();
    open();
    assert_eq!(s.get_rows().row_data(0).unwrap().what, Kept::Picture);
    // It's also found by a word that is only in the picture.
    l.write("2nd floor");
    assert_eq!((s.get_found(), l.shelf().len()), (1, 1));
    l.press(Key::Escape.into());
    // A click copies the picture. "Copy text" copies the text in it.
    l.click_row(0, COPY_TEXT);
    assert_eq!((l.copied.borrow().as_str(), l.shelf()[0].contains("Text copied")), (text.as_str(), true));
    l.wait(900);
    assert!(l.ui.get_small());
    // Open shows the picture, and next to its name is its text. A mistake of the reader can be corrected.
    open();
    l.click_row(0, OPEN);
    assert_eq!((l.ui.get_mode(), s.get_text_of(), s.get_looks()), (Mode::Text, Kept::Picture, true));
    l.write("nobody types into a picture");
    l.click(TEXT.0, TEXT.1);
    assert_eq!((s.get_text().as_str(), s.get_looks()), (text.as_str(), false));
    l.write(" po");
    l.click(PICTURE.0, PICTURE.1);
    l.write("here neither");
    assert_eq!((s.get_text(), s.get_looks()), (format!("{text} po").into(), true));
    l.click(212.0, 180.0); // a click on the picture
    assert_eq!(asked(&l), "open /tadock/shelf/Team lunch sa Ayala, 2nd floor.png");
    assert!(l.ui.get_small());
    open();
    assert!(l.shelf()[0].ends_with("Text changed | Undo"), "{:?}", l.shelf());
    l.click_row(0, 385.0);
    l.click_row(0, OPEN);
    l.click(TEXT.0, TEXT.1);
    assert_eq!(s.get_text(), text);
    // A file of its own, in Downloads.
    l.click(210.0, s_bottom(&l));
    assert_eq!(asked(&l), format!("save Team lunch sa Ayala, 2nd floor.txt: {text}"));
    let made = l.ui.global::<Convert>();
    assert_eq!((l.ui.get_mode(), made.get_where().as_str()), (Mode::Made, "In your Downloads"));
    assert_eq!(made.get_made_ending(), ".txt");
}

/// What switches between a snap from the shelf and its text, if it isn't a wide one.
const PICTURE: (f32, f32) = (394.0, 33.0);
const TEXT: (f32, f32) = (456.0, 33.0);

/// The middle of the buttons below a text from the shelf. "Save in" is under them, but not for a real file.
fn s_bottom(l: &Laptop) -> f32 {
    let save_in = if l.ui.global::<Shelf>().get_text_of() == Kept::File { 0.0 } else { 34.0 };
    l.ui.get_canvas_h() - 48.0 - 56.0 - 30.0 - save_in
}

#[test]
fn keeping_the_text_in_case() {
    let l = Laptop::new();
    let (c, s) = (l.ui.global::<LetterCase>(), l.ui.global::<Shelf>());
    let bottom = || l.ui.get_canvas_h() - 48.0 - 56.0 - 67.0 - 28.0;
    let shelf = || {
        l.ui.invoke_open();
        l.wait(400);
        l.tool(4);
    };
    l.ui.invoke_open();
    l.wait(400);
    l.tool(3);
    // Nothing to keep yet.
    l.click(300.0, bottom());
    assert_eq!(l.ui.get_mode(), Mode::Case);
    l.write("good morning po, send ko na lang mamaya");
    l.pick_case(2);
    l.click(300.0, bottom());
    let kept = "Good morning po, send ko na lang mamaya";
    assert_eq!((l.ui.get_mode(), l.said()), (Mode::Said, format!("{kept} | On your shelf")));
    // Undo goes back to Case, and the text is still there.
    l.ui.global::<Card>().invoke_undo();
    l.wait(400);
    assert_eq!((l.ui.get_mode(), c.get_text().as_str()), (Mode::Case, kept));
    l.click(300.0, bottom());
    l.ui.invoke_card_over();
    shelf();
    assert_eq!(l.shelf(), [format!("{kept} | 7 days left | Keep")]);
    // It opens, ready to type. The change is saved on the way back, and its name goes with it.
    l.click_row(0, OPEN);
    assert_eq!((l.ui.get_mode(), s.get_text_of(), s.get_text_name().as_str()), (Mode::Text, Kept::Text, ""));
    l.write("!");
    l.press(Key::Escape.into());
    l.desk_escape();
    assert_eq!(l.shelf(), [format!("{kept}! | Text changed | Undo")]);
    l.click_row(0, 385.0);
    assert_eq!(l.shelf(), [format!("{kept} | 7 days left | Keep")]);
    // Closed in the middle of typing: that's saved too.
    l.click_row(0, OPEN);
    l.write(" 3pm");
    l.ui.invoke_fold();
    l.wait(400);
    shelf();
    assert!(l.shelf()[0].starts_with(&format!("{kept} 3pm | Text changed")));
    // With nothing in it, the old text stays, and there's nothing to copy.
    l.click_row(0, OPEN);
    s.set_text("  \n".into());
    l.wait(32);
    l.click(460.0, s_bottom(&l));
    assert!(!s.get_text_copied() && l.ui.get_mode() == Mode::Text);
    l.click(40.0, s_bottom(&l));
    assert!(l.shelf()[0].starts_with(&format!("{kept} 3pm | ")));
    // A name of its own stays, whatever the text becomes. The snippet gets both, with the change.
    l.wait(121_000);
    l.point(100.0, 82.0);
    s.invoke_start_rename(s.get_rows().row_data(0).unwrap().id);
    l.wait(32);
    s.set_new_name("Greeting".into());
    s.invoke_rename(s.get_rows().row_data(0).unwrap().id);
    l.click_row(0, OPEN);
    assert_eq!(s.get_text_name(), "Greeting");
    l.write("!!");
    l.click(330.0, s_bottom(&l));
    let snippets = l.ui.global::<Snippets>();
    assert_eq!((l.ui.get_mode(), snippets.get_name().as_str()), (Mode::Snippet, "Greeting"));
    assert_eq!(snippets.get_text(), format!("{kept} 3pm!!"));
    snippets.invoke_back();
    shelf();
    assert_eq!(l.shelf(), ["Greeting | Text changed | Undo"]);
}

#[test]
fn what_was_finished() {
    let l = Laptop::new();
    let (r, h) = (l.ui.global::<Reminders>(), l.ui.global::<History>());
    let row = |i: u32| 82.0 + 40.0 * i as f32;
    // Nothing was ever finished, so there's no line for it.
    l.ui.invoke_open();
    l.wait(400);
    assert_eq!(r.get_finished(), "");
    for (day, done) in [
        ("2026-12-10 09:00", ["old thing 9:30am", ""]),
        ("2026-12-23 09:00", ["team update 9:30am", "book the meeting room 10am"]),
        ("2026-12-24 14:15", ["send the invoice 3pm", "call the supplier 2:20pm"]),
    ] {
        l.now.set(day.parse().unwrap());
        for line in done.into_iter().filter(|line| !line.is_empty()) {
            l.add(line);
            r.invoke_tick(r.get_items().row_data(0).unwrap().id);
            l.wait(6000);
        }
    }
    assert_eq!(
        (r.get_finished().as_str(), l.pill().as_str()),
        ("2 done today", "Nothing left to do | 2 done today")
    );
    // The line opens them.
    l.click(360.0, 62.0 + 28.0);
    assert_eq!(l.ui.get_mode(), Mode::History);
    l.away();
    let all = [
        "Today | 2 done | Copy",
        "Call the supplier | 2:15 PM | Put back",
        "Send the invoice | 2:15 PM | Put back",
        "Yesterday | 2 done | Copy",
        "Book the meeting room | 9:00 AM | Do again",
        "Team update | 9:00 AM | Do again",
    ];
    assert_eq!(l.finished(), all);
    assert_eq!(
        (h.get_all(), h.get_hint().as_str(), h.get_button().as_str()),
        (8, "Find in 5 done", "Copy week")
    );
    // The down key scrolls to the rest.
    for _ in 0..8 {
        l.press(Key::DownArrow.into());
    }
    assert_eq!(l.finished()[4..], ["Thu, Dec 10 | 1 done | Copy", "*Old thing | 9:00 AM | Do again"]);

    // Remove, with Undo.
    h.invoke_begin();
    l.point(100.0, row(5));
    l.click(390.0, row(5));
    l.away();
    assert_eq!(l.finished()[3], "Yesterday | 1 done | Copy");
    assert_eq!(l.finished()[5], "Team update | Removed | Do again");
    assert_eq!(h.get_hint(), "Find in 4 done");
    l.click(384.0, row(5));
    l.away();
    assert_eq!(l.finished(), all);
    l.point(100.0, row(5));
    l.click(390.0, row(5));
    l.wait(5100);
    assert_eq!((h.get_all(), h.get_hint().as_str()), (7, "Find in 4 done"));

    // Copying the week, one day, and only what was found.
    l.click(370.0, 32.0);
    let week = "Thu, Dec 24\n- Send the invoice\n- Call the supplier\n\nWed, Dec 23\n- Book the meeting room";
    assert_eq!((l.copied.borrow().as_str(), h.get_copied()), (week, true));
    l.wait(900);
    assert!(l.ui.get_small());
    let open = || {
        l.ui.invoke_open();
        l.wait(400);
        l.click(360.0, 62.0 + 28.0);
    };
    open();
    l.click(390.0, row(3));
    assert_eq!(l.copied.borrow().as_str(), "Wed, Dec 23\n- Book the meeting room");
    assert_eq!(l.finished()[3], "*Yesterday | Copied | Copy");
    l.wait(900);
    open();
    l.write("invoice");
    assert_eq!((l.finished().len(), h.get_button().as_str()), (2, "Copy these"));
    // Enter right after a search does nothing by surprise.
    l.away();
    l.press(Key::Return.into());
    assert_eq!(l.ui.get_mode(), Mode::History);
    l.click(370.0, 32.0);
    assert_eq!(l.copied.borrow().as_str(), "Thu, Dec 24\n- Send the invoice");
    l.wait(900);
    open();
    l.write("zzz");
    assert_eq!((l.finished().len(), h.get_none().as_str()), (0, "Nothing done called “zzz”"));
    l.copied.replace("before".into());
    l.click(370.0, 32.0);
    assert_eq!(l.copied.borrow().as_str(), "before");
    l.desk_escape();
    assert_eq!((h.get_find().as_str(), l.finished().len()), ("", 6));

    // Do it again: tomorrow at the same time, unless another one is picked. The old one stays.
    l.point(100.0, row(4));
    l.click(325.0, row(4));
    let p = l.ui.global::<Picker>();
    assert_eq!(l.ui.get_mode(), Mode::Edit);
    assert_eq!(
        (p.get_name().as_str(), p.get_when().as_str()),
        ("Book the meeting room", "Tomorrow, 10:00 AM")
    );
    l.desk_escape();
    assert_eq!(l.ui.get_mode(), Mode::History);
    l.click(100.0, row(4)); // a click on the name does the same
    l.press(Key::Return.into());
    assert_eq!((l.ui.get_mode(), l.names()), (Mode::Open, vec!["Book the meeting room".into()]));
    assert_eq!(h.get_all(), 7);

    // Put back: ticked too early, and its time is still ahead.
    l.click(200.0, 62.0 + 56.0 + 18.0);
    assert_eq!(l.ui.get_mode(), Mode::History);
    l.click(20.0, row(1)); // the tick
    assert_eq!((l.ui.get_mode(), l.names()[0].as_str()), (Mode::Open, "Call the supplier"));
    assert_eq!(r.get_finished(), "1 done today");
    // The back arrow.
    r.invoke_tick(r.get_items().row_data(0).unwrap().id);
    l.wait(6000);
    l.click(200.0, 62.0 + 56.0 + 18.0);
    l.click(30.0, 32.0);
    assert_eq!(l.ui.get_mode(), Mode::Open);

    // Later there's nothing from today, but it still says where to find them.
    l.clock("2026-12-27 09:00");
    l.ui.invoke_open();
    l.wait(400);
    assert_eq!(r.get_finished(), "3 done this week");
    l.clock("2027-01-20 09:00");
    assert_eq!(r.get_finished(), "What you finished");
    l.ui.invoke_fold();
    l.wait(400);
    assert!(!l.pill().contains("What you finished"), "{}", l.pill());
}

#[test]
fn clearing_what_was_finished() {
    let l = Laptop::new();
    let (r, h) = (l.ui.global::<Reminders>(), l.ui.global::<History>());
    let row = |i: u32| 82.0 + 40.0 * i as f32;
    // The button is right above the tools.
    let clear = || {
        l.click(384.0, l.ui.get_canvas_h() - 48.0 - 56.0 - 67.0 - 22.0);
        l.away();
    };
    l.ui.invoke_open();
    l.wait(400);
    for line in ["send the invoice 3pm", "team update 4pm", "call the supplier 5pm"] {
        l.add(line);
        r.invoke_tick(r.get_items().row_data(0).unwrap().id);
        l.wait(6000);
    }
    let open = || {
        l.ui.invoke_open();
        l.wait(400);
        l.click(360.0, 62.0 + 28.0);
        assert_eq!(l.ui.get_mode(), Mode::History);
        l.away();
    };
    open();
    assert!(h.get_can_clear() && !h.get_cleared());
    let tall = l.ui.get_canvas_h();
    // Not while searching, when only a few of them show. The place for it stays, so nothing jumps.
    l.write("team");
    assert!(!h.get_can_clear() && l.ui.get_canvas_h() == tall);
    clear();
    assert!(!h.get_cleared() && h.get_can_copy());
    l.ui.invoke_escaped();
    l.wait(50);
    let before = l.finished();
    assert_eq!(before.len(), 4);
    clear();
    // They stay until the time for Undo is over, and a click on one does nothing.
    assert!(h.get_cleared() && !h.get_can_copy());
    assert_eq!((l.ui.get_canvas_h(), h.get_hint().as_str()), (tall, "Find in 3 done"));
    assert!(l.finished()[1..].iter().all(|row| row.contains("| Removed |")), "{:?}", l.finished());
    l.click(100.0, row(1));
    l.click(30.0, row(1));
    assert_eq!(l.ui.get_mode(), Mode::History);
    clear();
    assert_eq!((h.get_cleared(), l.finished()), (false, before));
    // One that was removed right before stays away, also after Undo.
    l.point(100.0, row(1));
    l.click(390.0, row(1));
    clear();
    clear();
    assert_eq!((h.get_cleared(), h.get_hint().as_str()), (false, "Find in 2 done"));
    // Going back in between doesn't change anything. The list knows it right away.
    clear();
    l.click(30.0, 32.0);
    assert_eq!((l.ui.get_mode(), r.get_finished().as_str()), (Mode::Open, ""));
    l.wait(5100);
    h.invoke_begin();
    l.ui.invoke_open_history();
    l.wait(400);
    assert_eq!((h.get_all(), h.get_hint().as_str()), (0, "Nothing here yet"));
    assert!(!h.get_can_clear() && !h.get_cleared() && l.ui.get_canvas_h() < tall);
    clear(); // there's nothing left, so this does nothing
    assert!(!h.get_cleared());
    // Closed in between: they're gone.
    l.ui.invoke_open_list();
    l.wait(400);
    l.add("pay the bill 6pm");
    r.invoke_tick(r.get_items().row_data(0).unwrap().id);
    l.wait(6000);
    open();
    clear();
    assert!(h.get_cleared());
    l.ui.invoke_fold();
    l.wait(400);
    l.ui.invoke_open();
    l.wait(400);
    assert_eq!(r.get_finished(), "");
}

/// Whatever people type, it says what's wrong, and nothing gets lost or saved by accident.
#[test]
fn wrong_input() {
    let l = Laptop::new();
    let (r, p) = (l.ui.global::<Reminders>(), l.ui.global::<Picker>());
    l.ui.invoke_open();
    l.wait(400);
    // Nothing, or only spaces.
    l.press(Key::Return.into());
    l.add("   ");
    assert!(l.names().is_empty() && !r.get_nudge());
    r.set_typed("".into());
    // Days and times that don't exist. Enter doesn't save them.
    for (typed, says) in [
        ("report feb 30 3pm", "There’s no Feb 30"),
        ("report every 32nd 9am", "There’s no 32nd"),
        ("report 25:00", "There’s no 25:00"),
        ("report 3:75pm", "There’s no 3:75pm"),
        ("report today 9am", "9 AM has passed"),
    ] {
        r.set_typed("".into());
        l.add(typed);
        assert_eq!((r.get_heard(), r.get_chip().as_str()), (Heard::Wrong, says), "{typed}");
        assert!(l.names().is_empty() && r.get_nudge(), "{typed} was saved");
    }
    // The calendar is still there, and only the wrong part is gone.
    r.set_typed("".into());
    l.write("report feb 30 3pm");
    r.invoke_pick();
    l.wait(400);
    assert_eq!((p.get_name().as_str(), p.get_when().as_str()), ("Report", "Tomorrow, 3:00 PM"));
    // The same in the big line there.
    for (typed, says) in [
        ("jun 31", "There’s no Jun 31"),
        ("24:00", "There’s no 24:00"),
        ("sometime", "Try fri 4:30pm"),
        ("", "Type a day or time"),
        ("today 9am", "9 AM has passed"),
    ] {
        p.set_when(typed.into());
        p.invoke_type(typed.into());
        assert_eq!((p.get_bad(), p.get_hint().as_str()), (true, says), "{typed}");
        l.press(Key::Return.into());
        assert_eq!((l.ui.get_mode(), l.names().len()), (Mode::Edit, 0), "{typed} was saved");
    }
    // Without a name it stays the old one, or "Reminder" for a new one.
    p.set_when("fri 4pm".into());
    p.invoke_type("fri 4pm".into());
    p.set_name("   ".into());
    p.invoke_save();
    l.wait(400);
    assert_eq!(l.names(), ["Report"]);
    // A whole message that was pasted. Its start is the name, and all of it is in the note.
    let long = "Hi team, please don't forget to submit the signed copies of the year-end report and \
                its attachments to Ana bukas 3pm, because the auditors come at 4. Thank you!";
    r.set_typed("".into());
    l.add(long);
    assert_eq!(l.names().len(), 2);
    let new = r.get_items().row_data(0).unwrap();
    assert!(new.noted && new.name.ends_with('…') && new.name.chars().count() <= 81, "{}", new.name);
    r.invoke_change(new.id, true);
    l.wait(400);
    assert_eq!(p.get_note(), long);
    l.ui.invoke_open_list();
    l.wait(400);

    // A snippet needs a text.
    let s = l.ui.global::<Snippets>();
    s.invoke_add();
    s.set_name("Empty".into());
    s.set_text(" \n ".into());
    s.invoke_save();
    assert_eq!((l.ui.get_mode(), l.snippets().len()), (Mode::Snippet, 0));
    s.set_text("".into());
    s.invoke_back();
    // Case does nothing with only spaces.
    let c = l.ui.global::<LetterCase>();
    c.set_text("   ".into());
    l.ui.invoke_open_case();
    l.wait(400);
    l.copied.replace("before".into());
    c.invoke_pick(0);
    c.invoke_copy();
    c.invoke_keep();
    assert_eq!((l.ui.get_mode(), c.get_picked(), l.copied.borrow().as_str()), (Mode::Case, -1, "before"));

    // Names for files.
    let shelf = l.ui.global::<Shelf>();
    l.ui.invoke_fold();
    l.wait(400);
    l.desk.chosen(Wish::Shelf, &home(&["Report.pdf"]));
    l.wait(400);
    let id = shelf.get_rows().row_data(0).unwrap().id;
    for (typed, says) in [
        ("  ", "It needs a name"),
        ("???", "Windows can’t use that name"),
        ("con", "Windows can’t use that name"),
        ("taken", "There’s already a file with that name."),
    ] {
        shelf.invoke_start_rename(id);
        shelf.set_new_name(typed.into());
        shelf.invoke_rename(id);
        assert_eq!(l.shelf(), [format!("Report.pdf | {says} | Keep")]);
    }
    l.desk.chosen(Wish::Convert, &home(&["Report.docx"]));
    l.ui.global::<Convert>().invoke_start();
    l.desk.converted(1, made("/home/Report.pdf"));
    l.wait(1000);
    let card = l.ui.global::<Convert>();
    for (typed, says) in [("", "It needs a name"), ("NUL", "Windows can’t use that name")] {
        card.set_renaming(true);
        card.set_new_name(typed.into());
        card.invoke_rename();
        assert_eq!((card.get_made().as_str(), card.get_where().as_str()), ("Report", says));
    }
    l.wait(4100);
    assert_eq!(card.get_where(), "Next to the original");
}

#[test]
fn another_sample_every_time() {
    let l = Laptop::new();
    let r = l.ui.global::<Reminders>();
    let mut seen = Vec::new();
    for _ in reminders::SAMPLES {
        l.ui.invoke_open();
        l.wait(400);
        let sample = r.get_sample().to_string();
        // Someone who types exactly that gets a reminder, whatever day and time it is.
        for now in [
            "2026-12-24 14:15",
            "2026-12-25 12:00",
            "2026-12-25 23:59",
            "2027-02-28 08:00",
            "2028-02-29 17:30",
        ] {
            let heard = tadock_core::read(&sample, now.parse().unwrap());
            assert!(heard.when().is_some() && heard.passed.is_none(), "{sample} at {now}");
            assert!(heard.name.len() > 3, "{sample} has no name");
        }
        assert!(sample.chars().count() <= 32, "{sample} is too long for the field");
        assert!(!seen.contains(&sample), "{sample} came twice");
        seen.push(sample);
        l.ui.invoke_fold();
        l.wait(400);
    }
    l.ui.invoke_open();
    assert_eq!(r.get_sample(), seen[0]);
}

#[test]
fn picking_and_naming_a_cat() {
    let l = Laptop::new();
    let (s, look) = (l.ui.global::<Settings>(), l.ui.global::<Look>());
    let nothing = || l.ui.global::<Reminders>().get_nothing().to_string();
    assert_eq!((look.get_cat(), nothing().as_str()), (Cat::Black, "Nothing left to do"));
    l.ui.set_mode(Mode::Settings);
    l.wait(400);
    // One click is enough, and TaDock stays open to try another one.
    let all = [Cat::Black, Cat::Tilapia, Cat::OrangeTabby, Cat::Calico, Cat::Tuxedo, Cat::Siamese];
    for (i, cat) in all.into_iter().enumerate() {
        l.click(12.0 + 37.0 + 65.0 * i as f32, 96.0 + 24.0 + 36.0);
        assert_eq!((look.get_cat(), l.ui.get_mode()), (cat, Mode::Settings));
    }
    // It's saved: another setting reads all of them again.
    look.set_cat(Cat::Black);
    s.invoke_set_sound(0);
    assert_eq!(look.get_cat(), Cat::Siamese);

    // The name is saved while it's typed.
    let field = || l.click(300.0, 96.0 + 96.0 + 18.0);
    field();
    l.write("Mochi");
    assert_eq!((s.get_cat_name().as_str(), nothing().as_str()), ("Mochi", "Nothing left to do, Mochi"));
    assert_eq!(l.pill(), "Nothing left to do, Mochi | ");
    l.press(Key::Return.into());
    s.set_cat_name("".into());
    s.invoke_set_sound(1);
    assert_eq!((s.get_cat_name().as_str(), l.ui.get_mode()), ("Mochi", Mode::Settings));
    // Escape closes the settings, and the name is still there.
    l.ui.invoke_escaped();
    l.wait(400);
    assert_eq!(nothing(), "Nothing left to do, Mochi");
    l.ui.set_mode(Mode::Settings);
    l.wait(400);
    // Longer than fits on the pill.
    field();
    l.press(Key::End.into());
    l.write(" the very sleepy cat of Santa Rosa");
    assert_eq!(s.get_cat_name(), "Mochi the very sleep");
    // Spaces are no name.
    for _ in 0..20 {
        l.press(Key::Backspace.into());
    }
    assert_eq!((s.get_cat_name().as_str(), nothing().as_str()), ("", "Nothing left to do"));
    l.write("   ");
    assert_eq!(nothing(), "Nothing left to do");
    l.write("Ñoño 1");
    assert_eq!(nothing(), "Nothing left to do, Ñoño 1");
    // With something to do, the pill and the list are about that.
    l.ui.invoke_open();
    l.add("submit form 3pm");
    assert_eq!(l.pill(), "Submit form | 3:00 PM");
}

#[test]
fn settings_on_a_small_screen() {
    let l = Laptop::new();
    l.ui.set_mode(Mode::Settings);
    l.wait(400);
    let height = || l.ui.get_canvas_h() - 48.0 - 56.0;
    // On a small one they scroll, one whole group at a time.
    let sizes = [
        (960.0, 828.0),
        (900.0, 828.0),
        (816.0, 690.0),
        (768.0, 690.0),
        (614.0, 552.0),
        (540.0, 480.0),
        (400.0, 312.0),
    ];
    for (screen, fits) in sizes {
        l.ui.set_screen_h(screen);
        l.wait(400);
        assert_eq!(height(), fits, "{screen}");
        assert!(48.0 + height() < screen);
    }
    l.ui.set_screen_h(552.0);
    l.wait(400);
    let s = l.ui.global::<Settings>();
    let first_switch = |y: f32| {
        let before = s.get_start();
        l.click(390.0, y);
        let other_page = l.ui.get_mode() == Mode::Notices;
        if other_page {
            l.desk_escape();
        }
        assert_eq!(l.ui.get_mode(), Mode::Settings);
        (s.get_start() != before, other_page)
    };
    let scroll = |by: f32| {
        let position = l.point(200.0, 200.0);
        l.view.dispatch_event(WindowEvent::PointerScrolled { position, delta_x: 0.0, delta_y: by });
        l.wait(100);
    };
    // The cats are first.
    assert_eq!(first_switch(96.0 + CATS + 42.0), (true, false));
    scroll(-120.0);
    assert_eq!(first_switch(96.0 + 42.0), (true, false));
    // There's nothing below the last one, and that one also works from here.
    for _ in 0..5 {
        scroll(-120.0);
    }
    assert_eq!(first_switch(96.0 + 42.0), (false, true));
    l.click(100.0, 96.0 + TOOLS + CHECK);
    assert_eq!(asked(&l), "open https://github.com/btokne-auth/tadock/releases");
    for _ in 0..4 {
        scroll(120.0);
    }
    assert_eq!(first_switch(96.0 + CATS + 42.0), (true, false));
}

#[test]
fn dropping_links_and_text() {
    let l = Laptop::new();
    let zones = l.ui.global::<Dropped>();
    let link = Load::Link { address: "https://www.example.com/team/call/".into(), name: String::new() };
    assert!(l.desk.over(&link) && !zones.get_can_convert());
    assert!(!l.desk.moved(60.0, 50.0));
    l.desk.dropped(&link, 320.0, 50.0);
    assert_eq!(l.said(), "example.com/team/call | On your shelf");
    l.ui.global::<Card>().invoke_undo();
    l.wait(400);
    assert!(l.desk.over(&link));
    l.desk.dropped(&link, 320.0, 50.0);
    l.away();
    l.wait(6000);
    // A text that says when: the reminder is almost ready.
    let text = Load::Text("Meeting bukas 3pm sa Zoom".into());
    assert!(l.desk.over(&text));
    l.desk.dropped(&text, 190.0, 50.0);
    l.wait(400);
    let p = l.ui.global::<Picker>();
    assert_eq!((p.get_name().as_str(), p.get_when().as_str()), ("Meeting sa Zoom", "Tomorrow, 3:00 PM"));
    // Nothing was changed, but the text isn't anywhere else.
    l.ui.invoke_escaped();
    l.wait(400);
    assert_eq!((l.ui.get_mode(), l.said().as_str()), (Mode::Said, "Meeting sa Zoom | Not saved"));
    l.ui.global::<Card>().invoke_undo();
    assert_eq!((l.ui.get_mode(), p.get_when().as_str()), (Mode::Edit, "Tomorrow, 3:00 PM"));
    l.ui.invoke_escaped();
    l.wait(6000);
    assert!(l.ui.get_small());
    let long = Load::Text("Good day!\n\nHere are the notes\nfrom the meeting.".into());
    assert!(l.desk.over(&long));
    l.desk.dropped(&long, 320.0, 50.0);
    l.away();
    l.wait(6000);

    l.ui.invoke_open();
    l.wait(400);
    l.tool(4);
    let names = ["Good day! Here are the notes from the meeting.", "example.com/team/call"];
    assert_eq!(l.shelf(), names.map(|name| format!("{name} | 7 days left | Keep")));
    // A text opens right here, and there's no file for it. A link opens in the browser, and its name is
    // only a label.
    let s = l.ui.global::<Shelf>();
    l.click_row(0, OPEN);
    assert_eq!((l.ui.get_mode(), s.get_text_of()), (Mode::Text, Kept::Text));
    assert_eq!(s.get_text(), "Good day!\n\nHere are the notes\nfrom the meeting.");
    assert_eq!(s.get_text_name(), "", "or its first words would show twice");
    s.invoke_close_text();
    l.wait(400);
    l.click_row(1, OPEN);
    assert_eq!(asked(&l), "open https://www.example.com/team/call/");
    l.wait(1700);
    l.click_row(1, PENCIL); // on every row in the same place
    l.write("Team call");
    l.press(Key::Return.into());
    assert_eq!(l.shelf()[1], "Team call | Renamed | Undo");
    l.click_row(1, 100.0);
    assert_eq!(*l.copied.borrow(), "https://www.example.com/team/call/");
    l.wait(900);
    // The text gets a name of its own. That one shows, and a snippet gets it too.
    l.ui.invoke_open();
    l.wait(400);
    l.tool(4);
    l.click_row(0, PENCIL);
    l.write("For the team");
    l.press(Key::Return.into());
    l.click_row(0, OPEN);
    assert_eq!((l.ui.get_mode(), s.get_text_name().as_str()), (Mode::Text, "For the team"));
    s.invoke_to_snippets();
    l.wait(400);
    assert_eq!(l.ui.global::<Snippets>().get_name(), "For the team");
}

#[test]
fn five_hundred_things_on_the_shelf() {
    let l = Laptop::new();
    let s = l.ui.global::<Shelf>();
    let names: Vec<String> = (0..500).map(|n| format!("File {n}.pdf")).collect();
    l.desk.chosen(Wish::Shelf, &home(&names.iter().map(String::as_str).collect::<Vec<_>>()));
    l.wait(400);
    assert_eq!((l.shelf().len(), s.get_hint().as_str()), (5, "Find in 500 items"));
    for _ in 0..7 {
        l.press(Key::DownArrow.into());
    }
    let lit = |l: &Laptop| {
        l.ui.global::<Shelf>().get_rows().iter().find(|row| row.picked).map(|row| row.name.to_string())
    };
    assert_eq!((s.get_above(), lit(&l).as_deref()), (2, Some("File 6.pdf")));
    l.write("499");
    assert_eq!((l.shelf().len(), lit(&l).as_deref()), (1, Some("File 499.pdf")));
    l.press(Key::Return.into());
    assert_eq!(asked(&l), "copy /home/ana/File 499.pdf");
}

#[test]
fn snippets_from_the_keyboard() {
    let l = Laptop::new();
    let s = l.ui.global::<Snippets>();
    l.ui.invoke_open();
    l.wait(400);
    l.tool(2);
    assert_eq!((l.ui.get_mode(), s.get_hint().as_str()), (Mode::Snippets, "Find a snippet"));
    assert!(s.get_can_add() && s.get_none() == "No snippets yet");
    // A name that isn't there yet, and Enter, starts a new one.
    l.add("Zoom link");
    assert_eq!((l.ui.get_mode(), s.get_name().as_str()), (Mode::Snippet, "Zoom link"));
    l.write("https://example.com/j/12");
    l.press(Key::Return.into()); // a new line, because a snippet can have many
    l.write("Passcode: none");
    l.press(Key::Control.into());
    l.view.dispatch_event(WindowEvent::KeyPressed { text: Key::Control.into() });
    l.press(Key::Return.into());
    l.view.dispatch_event(WindowEvent::KeyReleased { text: Key::Control.into() });
    assert_eq!((l.ui.get_mode(), l.snippets()), (Mode::Snippets, vec!["Zoom link".to_string()]));
    let row = s.get_rows().row_data(0).unwrap();
    assert!(row.fresh && row.text == "https://example.com/j/12 Passcode: none");
    assert_eq!((s.get_hint().as_str(), s.get_can_add()), ("Find in 1 snippet", false));

    l.add_snippet("", "Hi! Just following up on this.");
    l.add_snippet("Sign-off", "Best regards,\nPau");
    assert_eq!(l.snippets(), ["Sign-off", "Hi! Just following up…", "Zoom link"]);
    // Down and up pick one. Typing picks the first one that is found.
    let down = || l.press(Key::DownArrow.into());
    down();
    down();
    assert_eq!(l.snippets(), ["Sign-off", "*Hi! Just following up…", "Zoom link"]);
    l.press(Key::UpArrow.into());
    assert_eq!(l.snippets()[0], "*Sign-off");
    l.write("lin");
    assert_eq!(l.snippets(), ["*Zoom link"]);
    // Enter copies all of its lines. The app from before gets the keyboard back right away.
    l.press(Key::Return.into());
    assert_eq!(l.copied.borrow().as_str(), "https://example.com/j/12\nPasscode: none");
    assert!(s.get_copied() && s.get_rows().row_data(0).unwrap().copied);
    assert!(l.ui.get_mode() == Mode::Snippets && !l.ui.get_takes_keys());
    l.wait(900);
    assert!(l.ui.get_small() && !l.ui.get_aside());
    // The next time, it starts with the whole list again.
    l.ui.invoke_open();
    l.wait(400);
    assert_eq!(l.ui.get_mode(), Mode::Open);
    l.tool(2);
    assert!(s.get_find().is_empty() && l.snippets().len() == 3 && l.ui.get_takes_keys());
    // The tool that is open goes back to the reminders.
    l.tool(2);
    assert_eq!(l.ui.get_mode(), Mode::Open);
}

#[test]
fn snippets_with_the_mouse() {
    let l = Laptop::new();
    let s = l.ui.global::<Snippets>();
    l.ui.invoke_open();
    l.wait(400);
    l.tool(2);
    for name in ["Email", "Address", "TIN"] {
        l.add_snippet(name, &format!("my {name}"));
    }
    l.away();
    let row = |i: usize| 62.0 + 20.0 + 40.0 * i as f32;
    // The row under the mouse lights up, and no other one.
    l.point(200.0, row(1));
    assert_eq!(l.snippets(), ["TIN", "*Address", "Email"]);
    l.point(200.0, row(2));
    assert_eq!(l.snippets(), ["TIN", "Address", "*Email"]);
    l.point(200.0, 30.0);
    assert_eq!(l.snippets(), ["TIN", "Address", "Email"]);
    // The pencil.
    l.click(400.0, row(2));
    assert_eq!((l.ui.get_mode(), s.get_name().as_str()), (Mode::Snippet, "Email"));
    assert_eq!((s.get_text().as_str(), s.get_can_delete()), ("my Email", true));
    l.write("!");
    s.invoke_save();
    l.wait(400);
    // It stays where it was. One click copies it.
    assert_eq!(l.snippets().last().unwrap(), "Email");
    l.click(200.0, row(2));
    assert_eq!(l.copied.borrow().as_str(), "my Email!");
    l.wait(900);
    assert!(l.ui.get_small());

    // Delete, take it back, and delete it again.
    l.ui.invoke_open();
    l.wait(400);
    l.tool(2);
    l.click(400.0, row(1));
    l.click(110.0, l.ui.get_canvas_h() - 48.0 - 56.0 - 30.0);
    let second = || s.get_rows().row_data(1).unwrap();
    assert!(l.ui.get_mode() == Mode::Snippets && second().gone);
    assert_eq!(s.get_hint(), "Find in 2 snippets");
    l.copied.replace(String::new());
    l.click(200.0, row(1)); // a deleted one can't be copied
    assert!(l.copied.borrow().is_empty() && l.ui.get_takes_keys());
    l.wait(3000);
    l.click(380.0, row(1));
    assert!(!second().gone && s.get_hint() == "Find in 3 snippets");
    s.invoke_change(second().id);
    s.invoke_delete();
    l.wait(3000);
    assert!(second().gone); // the five seconds started again
    l.wait(2200);
    assert_eq!(l.snippets(), ["TIN", "*Email"]); // now this one is under the mouse
    // Add takes what was typed as the name, also when it was found.
    l.away();
    l.write("Email");
    assert_eq!(l.snippets(), ["*Email"]);
    l.click(380.0, 32.0);
    assert_eq!((l.ui.get_mode(), s.get_name().as_str(), s.get_can_delete()), (Mode::Snippet, "Email", false));
}

/// The panel needs a moment to grow as far as the field in it. When the mouse moves before that, or a key of a
/// shortcut comes up, Slint takes the keyboard away from that field.
#[test]
fn the_keyboard_waits_for_the_panel_to_grow() {
    type Way = (&'static str, fn(&Laptop));
    fn change(l: &Laptop, with_name: bool) {
        l.close();
        l.ui.invoke_open();
        l.wait(400);
        l.ui.global::<Reminders>().invoke_change(1, with_name);
    }
    let ways: [Way; 9] = [
        ("quick add", |l| l.ui.invoke_open()),
        // The picture is so wide that the calendar starts outside of the panel.
        ("time", |l| {
            l.remind("Team lunch bukas 12nn");
            change(l, false);
        }),
        ("name", |l| {
            l.remind("Team lunch bukas 12nn");
            change(l, true);
        }),
        ("time", |l| {
            l.snap("Team lunch bukas 12nn");
            l.ui.global::<Snap>().invoke_edit();
        }),
        ("time", |l| {
            l.remind("Team lunch 3pm");
            l.close();
            l.clock("2026-12-24 15:00");
            l.wait(400);
            l.ui.global::<Card>().invoke_until();
        }),
        // A long note, without a picture. The time is far below it.
        ("time", |l| {
            l.ui.invoke_open();
            l.wait(400);
            l.add("team lunch 3pm");
            l.ui.global::<Reminders>().invoke_change(1, false);
            l.ui.global::<Picker>().set_note("one\ntwo\nthree\nfour\nfive\nsix\nseven\neight".into());
            l.ui.global::<Picker>().invoke_save();
            change(l, false);
        }),
        // From the sleeping cat, which is the smallest.
        ("snippet", |l| {
            l.ui.invoke_open();
            l.wait(400);
            l.tool(2);
            l.add("Leave form");
            l.write("Reason: ");
            l.close();
            l.ui.invoke_open();
        }),
        ("snippet name", |l| {
            l.ui.global::<Snippets>().invoke_begin();
            l.ui.global::<Snippets>().invoke_add();
        }),
        ("case", |l| {
            l.ui.global::<LetterCase>().invoke_begin();
            l.ui.invoke_open_case();
        }),
    ];
    // What the typed line is in.
    let typed = |l: &Laptop| {
        l.write("jan 2 5pm");
        let (picker, snippets) = (l.ui.global::<Picker>(), l.ui.global::<Snippets>());
        let all = [
            ("quick add", l.ui.global::<Reminders>().get_typed()),
            ("time", picker.get_when()),
            ("name", picker.get_name()),
            ("note", picker.get_note()),
            ("snippet", snippets.get_text()),
            ("snippet name", snippets.get_name()),
            ("case", l.ui.global::<LetterCase>().get_text()),
        ];
        let found = all.iter().filter(|(_, text)| text.contains("jan 2 5pm"));
        found.map(|(field, text)| format!("{field}: {text}")).collect::<Vec<_>>().join(", ")
    };
    for (i, (field, open)) in ways.into_iter().enumerate() {
        for after in [0, 16, 48, 160] {
            for key in [false, true] {
                let l = Laptop::new();
                l.shot.set((1362, 706));
                open(&l);
                l.wait(after);
                l.ui.get_grows();
                let position = LogicalPosition::new(l.ui.get_canvas_w() / 2.0 + 60.0, 90.0);
                l.view.dispatch_event(match key {
                    true => WindowEvent::KeyReleased { text: Key::Control.into() },
                    false => WindowEvent::PointerMoved { position },
                });
                l.wait(400);
                let start = if i == 6 { "Reason: " } else { "" };
                assert_eq!(
                    typed(&l),
                    format!("{field}: {start}jan 2 5pm"),
                    "way {i}, after {after} ms, a key: {key}"
                );
            }
        }
    }
}

#[test]
fn an_unfinished_snippet_comes_back() {
    let l = Laptop::new();
    let s = l.ui.global::<Snippets>();
    let open = || {
        l.ui.invoke_open();
        l.wait(400);
    };
    let close = || {
        l.ui.invoke_fold();
        l.wait(400);
    };
    open();
    l.tool(2);
    l.add("Leave form");
    // Nothing was written yet, so there is nothing to keep.
    close();
    open();
    assert_eq!(l.ui.get_mode(), Mode::Open);
    l.tool(2);
    l.add("Leave form");
    l.write("Reason: ");
    close();
    open();
    assert_eq!((l.ui.get_mode(), s.get_text().as_str()), (Mode::Snippet, "Reason: "));
    l.write("vacation");
    s.invoke_save();
    l.wait(400);
    assert_eq!((l.ui.get_mode(), l.snippets()), (Mode::Snippets, vec!["Leave form".to_string()]));

    // It can also stay open while the text is copied from another window. A reminder that is due
    // comes up below it.
    s.invoke_begin();
    l.add("Meeting link");
    l.ui.set_aside(true);
    l.ui.global::<Reminders>().set_typed("drink water 3pm".into());
    l.ui.global::<Reminders>().invoke_add();
    l.clock("2026-12-24 14:50");
    assert!(l.ui.get_mode() == Mode::Snippet && !l.ui.get_takes_keys());
    open(); // the shortcut only goes back to it
    assert!(l.ui.get_mode() == Mode::Snippet && l.ui.get_takes_keys());
    assert_eq!(s.get_name(), "Meeting link");
    l.ui.set_aside(true);
    l.clock("2026-12-24 15:00");
    assert_eq!((l.ui.get_mode(), l.sounds.get()), (Mode::Snippet, 1));
    assert_eq!(banner(&l), "Drink water | Due now, 3:00 PM");
    on_banner(&l, DONE);
    l.away();
    l.wait(6000);
    assert_eq!((banner(&l).as_str(), l.ui.get_takes_keys()), ("", false));
    open();
    assert_eq!((l.ui.get_mode(), s.get_name().as_str()), (Mode::Snippet, "Meeting link"));
    s.invoke_back();
    close();
    open();
    assert_eq!(l.ui.get_mode(), Mode::Open);
}

#[test]
fn a_thousand_snippets() {
    let l = Laptop::new();
    let s = l.ui.global::<Snippets>();
    l.ui.invoke_open();
    l.wait(400);
    l.tool(2);
    for i in 1..=1000 {
        s.invoke_add();
        s.set_name(format!("Reply {i}").into());
        s.set_text("Noted, thank you!".into());
        s.invoke_save();
    }
    l.wait(400);
    let names = |from: i32| (0..5).map(|i| format!("Reply {}", from - i)).collect::<Vec<_>>();
    assert_eq!((l.snippets(), s.get_hint().as_str()), (names(1000), "Find in 1000 snippets"));
    // Scrolling goes by whole rows, and only five are ever made.
    let position = l.point(200.0, 100.0);
    let scroll = |delta_y: f32| {
        l.view.dispatch_event(WindowEvent::PointerScrolled { position, delta_x: 0.0, delta_y });
        l.wait(16);
    };
    scroll(-60.0);
    scroll(-60.0);
    assert_eq!(l.snippets(), ["*Reply 997", "Reply 996", "Reply 995", "Reply 994", "Reply 993"]);
    scroll(-1e6);
    l.away();
    assert_eq!((l.snippets(), s.get_above()), (names(5), 995));
    scroll(1e6);
    l.away();
    assert_eq!(l.snippets(), names(1000));
    // The arrows scroll too, and a search goes back to the top.
    for _ in 0..7 {
        l.press(Key::DownArrow.into());
    }
    assert_eq!(l.snippets(), ["Reply 998", "Reply 997", "Reply 996", "Reply 995", "*Reply 994"]);
    l.write("77");
    assert_eq!(l.snippets(), ["*Reply 977", "Reply 877", "Reply 779", "Reply 778", "Reply 777"]);
    assert_eq!(s.get_found(), 19);
}

#[test]
fn letter_case() {
    let l = Laptop::new();
    let c = l.ui.global::<LetterCase>();
    let shows = || (c.get_text().to_string(), c.get_picked());
    let bottom = || l.ui.get_canvas_h() - 48.0 - 56.0 - 67.0 - 28.0;
    let pick = |i: usize| l.pick_case(i);
    let open = || {
        l.ui.invoke_open();
        l.wait(400);
        l.tool(3);
        assert_eq!(l.ui.get_mode(), Mode::Case);
    };
    // An empty field starts with the text that was copied last.
    l.copied.replace("SUBMIT THE REPORT TO ANA\n".into());
    open();
    assert_eq!(shows(), ("SUBMIT THE REPORT TO ANA".into(), -1));
    // Each case starts from how it was. Picking the same one again takes it back.
    pick(1);
    assert_eq!(shows(), ("submit the report to ana".into(), 1));
    pick(3);
    assert_eq!(shows(), ("Submit the Report to Ana".into(), 3));
    pick(3);
    assert_eq!(shows(), ("SUBMIT THE REPORT TO ANA".into(), -1));
    pick(3);
    // None of that copies anything, or says so.
    assert!(!c.get_copied() && l.copied.borrow().as_str() == "SUBMIT THE REPORT TO ANA\n");
    // Typing goes on at the end.
    l.write("!");
    assert_eq!(shows(), ("Submit the Report to Ana!".into(), -1));
    pick(0);

    // Only Copy does. TaDock closes, and the app from before gets the keyboard right away.
    l.click(370.0, bottom());
    assert_eq!(l.copied.borrow().as_str(), "SUBMIT THE REPORT TO ANA!");
    assert!(c.get_copied() && l.ui.get_mode() == Mode::Case && !l.ui.get_takes_keys());
    l.wait(900);
    assert!(l.ui.get_small());
    // The text stays, whatever was copied in the meantime. Also after a screenshot, which isn't text.
    for copied in ["something else", ""] {
        l.copied.replace(copied.into());
        open();
        assert_eq!(shows(), ("SUBMIT THE REPORT TO ANA!".into(), 0));
        assert!(!c.get_copied());
        l.ui.invoke_fold();
        l.wait(400);
    }
    open();
    pick(0);
    assert_eq!(shows(), ("Submit the Report to Ana!".into(), -1));
}

/// How many pages every topic of the guide has.
const PAGES: [i32; 9] = [3, 4, 4, 5, 4, 2, 2, 5, 4];

#[test]
fn how_to_use() {
    let l = Laptop::new();
    let tour = l.ui.global::<Tour>();
    let at = || (tour.get_topic(), tour.get_page());
    let next = || {
        l.click(300.0, 332.0);
        l.wait(400);
    };
    l.ui.set_mode(Mode::Settings);
    l.wait(400);
    l.click(100.0, 52.0 + 20.0);
    l.wait(400);
    assert_eq!((l.ui.get_mode(), at()), (Mode::Tour, (-1, 0)));
    // One topic, page by page, and then the next one.
    l.click(100.0, 52.0 + 40.0 * 4.0 + 20.0);
    l.wait(400);
    assert_eq!(at(), (4, 0));
    for page in 1..4 {
        next();
        assert_eq!(at(), (4, page));
    }
    next();
    assert_eq!(at(), (5, 0));
    // The same with the keyboard.
    l.press(Key::RightArrow.into());
    assert_eq!(at(), (5, 1));
    l.press(Key::LeftArrow.into());
    assert_eq!(at(), (5, 0));
    l.press(Key::LeftArrow.into());
    assert_eq!(at(), (-1, 0));
    // The last topic in the list.
    l.click(100.0, 52.0 + 40.0 * 8.0 + 20.0);
    assert_eq!(at(), (8, 0));
    l.press(Key::LeftArrow.into());
    l.wait(400);
    // The buttons in a scene are only drawn.
    l.click(100.0, 52.0 + 40.0 * 2.0 + 20.0);
    next();
    assert_eq!(at(), (2, 1));
    let asked = l.asked.borrow().len();
    for (x, y) in [(300.0, 180.0), (60.0, 180.0), (200.0, 120.0)] {
        l.click(x, y);
    }
    assert_eq!((at(), l.asked.borrow().len()), ((2, 1), asked));
    // The scene keeps moving, but not forever. It takes a step twice a second.
    let moves = || {
        (0..2).all(|_| {
            l.wait(600);
            slint::platform::duration_until_next_timer_update().is_some_and(|wait| wait.as_millis() < 500)
        })
    };
    l.wait(20_000);
    assert!(moves());
    l.wait(120_000);
    assert!(!moves() && !l.view.has_active_animations());

    // Escape goes back one step at a time.
    l.ui.invoke_escaped();
    assert_eq!((l.ui.get_mode(), at()), (Mode::Tour, (-1, 1)));
    l.ui.invoke_escaped();
    assert_eq!(l.ui.get_mode(), Mode::Settings);
    // "Try it" opens what the topic is about.
    for (topic, mode) in [
        (0, Mode::Open),
        (1, Mode::Open),
        (4, Mode::Convert),
        (5, Mode::Snippets),
        (6, Mode::Case),
        (7, Mode::Shelf),
        (8, Mode::Settings),
    ] {
        l.ui.invoke_open_tour();
        tour.set_topic(topic);
        tour.set_page(PAGES[topic as usize] - 1);
        l.wait(400);
        l.click(130.0, 332.0);
        assert_eq!(l.ui.get_mode(), mode);
    }
    // From the first page to the very last one, which ends at the reminders.
    l.ui.invoke_open_tour();
    tour.set_topic(0);
    tour.set_page(0);
    l.wait(400);
    for (topic, pages) in PAGES.into_iter().enumerate() {
        for page in 0..pages {
            assert_eq!((l.ui.get_mode(), at()), (Mode::Tour, (topic as i32, page)));
            next();
        }
    }
    assert_eq!((l.ui.get_mode(), at().0), (Mode::Open, -1));
}

/// For people who do this all day: one click less, if they turn it on.
#[test]
fn a_case_that_copies_at_once() {
    let l = Laptop::new();
    let c = l.ui.global::<LetterCase>();
    let settings = l.ui.global::<Settings>();
    assert!(!settings.get_case_copies());
    l.ui.set_mode(Mode::Settings);
    l.wait(400);
    l.click(390.0, tools_row(3));
    assert!(settings.get_case_copies());
    let pick = |i: usize| l.pick_case(i);
    let open = || {
        l.ui.invoke_open();
        l.wait(400);
        l.tool(3);
        assert_eq!(l.ui.get_mode(), Mode::Case);
    };
    l.copied.replace("TEAM LUNCH".into());
    open();
    assert!(c.get_text() == "TEAM LUNCH" && !c.get_copied());
    pick(2);
    assert_eq!((l.copied.borrow().as_str(), c.get_copied()), ("Team lunch", true));
    assert!(!l.ui.get_takes_keys(), "the other app has the keyboard, to paste it there");
    // TaDock stays while the mouse is on it, so another one can be picked.
    l.wait(5000);
    assert_eq!(l.ui.get_mode(), Mode::Case);
    // The mouse on the text: a click there brings the keyboard back.
    l.point(100.0, 32.0);
    assert!(l.ui.get_on_text() && !l.ui.get_takes_keys());
    pick(1);
    assert_eq!(l.copied.borrow().as_str(), "team lunch");
    l.away();
    l.wait(1000);
    assert!(l.ui.get_small());
    // Every case still starts from how it was.
    open();
    pick(3);
    assert_eq!(l.copied.borrow().as_str(), "Team Lunch");
    l.ui.invoke_fold();
    l.wait(400);
    // And it always starts with what was copied last.
    l.copied.replace("see you AT 3PM".into());
    open();
    assert_eq!((c.get_text().as_str(), c.get_picked()), ("see you AT 3PM", -1));
}

#[test]
fn clearing_the_text_in_case() {
    let l = Laptop::new();
    let c = l.ui.global::<LetterCase>();
    let again = || {
        l.ui.invoke_fold();
        l.wait(400);
        l.ui.invoke_open();
        l.wait(400);
        l.tool(3);
        c.get_text().to_string()
    };
    let button = || l.click(378.0, 32.0); // the x, and then "Paste" in the same place
    l.copied.replace("first".into());
    assert_eq!(again(), "first");
    button();
    assert_eq!(c.get_text(), "");
    // It doesn't come back by itself, but one click brings it back.
    assert_eq!(again(), "");
    assert!(c.get_can_paste());
    button();
    assert_eq!(c.get_text(), "first");
    // A double click on the x only clears it.
    let position = l.point(378.0, 32.0);
    let button = PointerEventButton::Left;
    for _ in 0..2 {
        l.view.dispatch_event(WindowEvent::PointerPressed { position, button });
        l.view.dispatch_event(WindowEvent::PointerReleased { position, button });
        l.wait(100);
    }
    assert!(c.get_text().is_empty() && !c.get_can_paste());
    l.wait(400);
    assert!(c.get_can_paste());
    // Something new was copied, so an empty field starts with that.
    l.copied.replace("second".into());
    assert_eq!(again(), "second");
    // Everything is selected at the start, so typing replaces it. Taking it away by hand counts too.
    l.write("ok");
    assert_eq!(c.get_text(), "ok");
    l.press(Key::Backspace.into());
    l.press(Key::Backspace.into());
    assert_eq!((c.get_text().as_str(), again().as_str()), ("", ""));
    // Only a picture was copied, or nothing at all: nothing to paste.
    l.copied.replace(String::new());
    assert!(again().is_empty() && !c.get_can_paste());
    l.tool(2);
    assert_eq!(l.ui.get_mode(), Mode::Snippets);
}

#[test]
fn clicking_done_after_clicking_elsewhere() {
    let l = Laptop::new();
    l.ui.invoke_open();
    l.wait(400);
    l.add("drink water 3pm");
    l.add("stretch 3pm");
    l.write("half typed");
    l.clock("2026-12-24 15:00");
    assert_eq!((l.ui.get_mode(), l.sounds.get()), (Mode::Open, 1)); // never in the middle of typing
    l.away();
    l.ui.invoke_fold();
    l.wait(500);
    assert_eq!(l.ui.get_mode(), Mode::Due);
    assert_eq!(l.ui.global::<Card>().get_line(), "Due now, and 1 more");
    l.click(300.0, 132.0);
    assert_eq!((l.ui.get_mode(), l.said().as_str()), (Mode::Said, "Drink water | Done"));
    // The second one comes after it.
    l.away();
    l.wait(5200);
    assert_eq!((l.ui.get_mode(), l.ui.global::<Card>().get_name().as_str()), (Mode::Due, "Stretch"));
}

#[test]
fn quick_add() {
    let l = Laptop::new();
    let r = l.ui.global::<Reminders>();
    assert_eq!(l.pill(), "Nothing left to do | ");
    l.ui.invoke_open();
    l.wait(400);
    l.write("pasa report bukas 3pm");
    assert_eq!((r.get_heard(), r.get_chip().as_str()), (Heard::Ready, "Tomorrow, 3 PM"));
    l.press(Key::Return.into());
    assert_eq!((l.names(), r.get_typed().as_str()), (vec!["Pasa report".to_string()], ""));
    // No time: Enter only points at the buttons, and one of them adds it.
    l.write("buy groceries");
    assert_eq!((r.get_guess().as_str(), r.get_second_guess().as_str()), ("6 PM", "Tomorrow, 9 AM"));
    l.press(Key::Return.into());
    assert!(r.get_nudge() && l.names().len() == 1);
    r.invoke_add_guess(0);
    assert_eq!(l.names(), ["Buy groceries", "Pasa report"]);
    l.write("call Leo 9am today");
    assert_eq!((r.get_heard(), r.get_chip().as_str()), (Heard::Wrong, "9 AM has passed"));
    r.set_typed("".into());
    l.add("timesheet every friday 5pm");
    assert_eq!(l.pill(), "Buy groceries | 6:00 PM");
    l.ui.invoke_fold();
    l.wait(1000);
    assert_eq!(l.ui.get_mode(), Mode::Nap);
}

#[test]
fn ticking_and_deleting_can_be_taken_back() {
    let l = Laptop::new();
    let r = l.ui.global::<Reminders>();
    l.ui.invoke_open();
    l.wait(400);
    l.add("submit form 3pm");
    l.add("vitamins every day 4pm");
    let item = |i: usize| r.get_items().row_data(i).unwrap();
    // Tick, take it back, tick again.
    l.click(26.0, 62.0 + 28.0);
    assert!(item(0).done && r.get_finished() == "1 done today");
    l.click(26.0, 62.0 + 28.0);
    assert!(!item(0).done && r.get_finished().is_empty());
    l.click(26.0, 62.0 + 28.0);
    l.wait(5200);
    assert_eq!(l.names(), ["Vitamins"]);
    // A repeating one comes back tomorrow.
    r.invoke_tick(item(0).id);
    l.wait(5200);
    assert_eq!((item(0).done, item(0).when.as_str()), (false, "Tomorrow · Every day"));
    // Delete is on the edit screen.
    l.click(120.0, 62.0 + 28.0);
    assert_eq!(l.ui.get_mode(), Mode::Edit);
    l.click(100.0, 408.0 - 30.0);
    assert!(l.ui.get_mode() == Mode::Open && item(0).gone);
    l.click(390.0, 62.0 + 28.0);
    assert!(!item(0).gone && l.names() == ["Vitamins"]);
    let id = item(0).id;
    r.invoke_change(id, true);
    l.ui.global::<Picker>().invoke_delete();
    l.wait(5200);
    assert!(l.names().is_empty() && l.pill() == "Nothing left to do | 2 done today");
}

#[test]
fn changing_the_time() {
    let l = Laptop::new();
    let p = l.ui.global::<Picker>();
    l.ui.invoke_open();
    l.wait(400);
    l.add("submit form 3pm");
    l.add("reply to Ana 5:30pm");
    l.click(390.0, 62.0 + 28.0); // its time
    assert_eq!((p.get_name().as_str(), p.get_when().as_str()), ("Submit form", "Today, 3:00 PM"));
    assert_eq!((p.get_hint().as_str(), p.get_hour()), ("in 45 min", 3));
    // The time is selected, so typing replaces it.
    l.write("fri 4:30pm");
    assert_eq!((p.get_when().as_str(), p.get_hint().as_str()), ("fri 4:30pm", "in 1 day"));
    assert!(p.get_cells().row_data(1).unwrap().picked);
    p.set_when("".into());
    l.write("banana");
    assert!(p.get_bad() && p.get_hint() == "Try fri 4:30pm");
    l.click(400.0, 408.0 - 30.0); // Save does nothing yet
    assert_eq!(l.ui.get_mode(), Mode::Edit);
    // The paw, in steps of 15 minutes. Another reminder is close.
    p.invoke_pick_day(0);
    p.invoke_slide(17.6 / 24.0);
    assert_eq!((p.get_when().as_str(), p.get_hint().as_str()), ("Today, 5:30 PM", "Near Reply to Ana"));
    p.invoke_step(-5);
    assert_eq!(p.get_when(), "Today, 5:25 PM");
    // Gone already: the soonest time that is left.
    p.invoke_slide(0.1);
    assert_eq!(p.get_when(), "Today, 2:20 PM");
    // A whole month, and a far day.
    p.invoke_flip();
    assert_eq!((p.get_whole_month(), p.get_month().as_str()), (true, "December 2026"));
    p.invoke_page(1);
    assert_eq!((p.get_month().as_str(), p.get_cells().row_count()), ("January 2027", 5 + 31));
    p.invoke_pick_day(5 + 14); // after five empty spots
    assert_eq!((p.get_whole_month(), p.get_when().as_str()), (false, "Fri, Jan 15, 2027, 2:20 PM"));
    assert_eq!(p.get_month(), "January 2027");
    p.invoke_pick_hour(1);
    p.invoke_pick_repeat(4);
    assert_eq!(
        (p.get_when().as_str(), p.get_repeat().as_str()),
        ("Fri, Jan 15, 2027, 9:00 AM", "Every 15th")
    );
    p.set_note(" Bring the signed page ".into());
    p.set_name("  ".into()); // an empty name keeps the old one
    p.invoke_save();
    l.wait(400);
    assert_eq!((l.ui.get_mode(), l.names()), (Mode::Open, vec!["Reply to Ana".into(), "Submit form".into()]));
    // Weekdays can't start on a Saturday.
    l.write("gym");
    l.ui.global::<Reminders>().invoke_pick();
    p.invoke_pick_day(2);
    p.invoke_pick_repeat(2);
    assert_eq!((p.get_when().as_str(), p.get_ok().as_str()), ("Mon, Dec 28, 6:00 PM", "Remind me"));
    l.ui.invoke_escaped();
    l.wait(400);
    assert_eq!((l.ui.get_mode(), l.ui.global::<Reminders>().get_typed().as_str()), (Mode::Open, "gym"));
}

#[test]
fn due_snoozed_and_ignored() {
    let l = Laptop::new();
    let card = l.ui.global::<Card>();
    l.ui.invoke_open();
    l.add("submit form 3pm");
    l.ui.invoke_fold();
    l.away();
    l.wait(1000);
    // Ten minutes before, the pill peeks out for a few seconds, without a sound. Then the cat sleeps again.
    assert_eq!((l.ui.get_mode(), l.pill().as_str()), (Mode::Nap, "Submit form | 3:00 PM"));
    assert_eq!(l.desk.next_wake().map(|m| m.to_string()).as_deref(), Some("2026-12-24 14:50"));
    l.clock("2026-12-24 14:50");
    l.wait(6000);
    assert_eq!((l.ui.get_mode(), l.pill().as_str()), (Mode::Rest, "Submit form | in 10 min"));
    l.wait(4000);
    assert_eq!((l.ui.get_mode(), l.pill().as_str()), (Mode::Nap, "Submit form | 3:00 PM"));
    assert_eq!(l.sounds.get(), 0);
    l.clock("2026-12-24 15:00");
    assert_eq!((l.ui.get_mode(), card.get_line().as_str(), l.sounds.get()), (Mode::Due, "Due now", 1));
    card.invoke_snooze(10);
    assert_eq!((l.ui.get_mode(), l.said().as_str()), (Mode::Said, "Submit form | 3:10 PM"));
    card.invoke_undo();
    assert_eq!(l.ui.get_mode(), Mode::Due);
    // Snooze until: closing it halfway brings the card back.
    card.invoke_until();
    assert_eq!(
        (l.ui.get_mode(), l.ui.global::<Picker>().get_when().as_str()),
        (Mode::Edit, "Tomorrow, 9:00 AM")
    );
    l.ui.invoke_fold();
    assert_eq!(l.ui.get_mode(), Mode::Due);
    // Nobody is at the laptop, so the card waits for them, and then for one more minute.
    l.idle.set(200);
    l.wait(190_000);
    assert_eq!(l.ui.get_mode(), Mode::Due);
    l.idle.set(3);
    l.wait(60_000);
    assert_eq!((l.ui.get_mode(), l.ui.global::<Reminders>().get_late()), (Mode::Due, true));
    // Then it was ignored. The cat rests with its eyes open, and doesn't ring again.
    l.wait(60_000);
    l.clock("2026-12-24 15:06");
    assert_eq!(
        (l.ui.get_mode(), l.pill().as_str(), l.sounds.get()),
        (Mode::Rest, "Submit form | Missed 3:00 PM", 1)
    );
    assert!(l.ui.global::<Reminders>().get_late());
    // A click on the line brings the card back, without the sound.
    l.click(100.0, 18.0);
    assert_eq!((l.ui.get_mode(), card.get_name().as_str(), l.sounds.get()), (Mode::Due, "Submit form", 1));
    // Snoozed from the list, it rings again.
    l.ui.global::<Reminders>().invoke_change(1, false);
    assert_eq!(l.ui.global::<Picker>().get_when(), "Today, 4:00 PM");
    l.ui.global::<Picker>().invoke_save();
    l.ui.invoke_fold();
    l.clock("2026-12-24 16:00");
    assert_eq!((l.ui.get_mode(), l.sounds.get()), (Mode::Due, 2));
    card.invoke_until();
    l.ui.global::<Picker>().set_name("Submit the form".into());
    l.ui.global::<Picker>().invoke_save();
    assert_eq!((l.ui.get_mode(), l.said().as_str()), (Mode::Said, "Submit the form | Tomorrow, 9 AM"));
    l.away();
    l.wait(6000);
    assert_eq!((l.ui.get_mode(), l.pill().as_str()), (Mode::Nap, "Submit the form | Tomorrow, 9 AM"));
}

#[test]
fn a_long_note_has_room() {
    let l = Laptop::new();
    let (picker, card) = (l.ui.global::<Picker>(), l.ui.global::<Card>());
    let lines = |count: i32| (1..=count).map(|i| format!("Line {i}")).collect::<Vec<_>>().join("\n");
    l.ui.invoke_open();
    l.add("pack for the trip 3pm");
    l.ui.global::<Reminders>().invoke_change(1, true);
    l.wait(400);
    // The panel without the room for the cat above it and the shadow below it.
    let height = || (l.ui.get_canvas_h() - 48.0 - 56.0).round();
    let empty = height();
    picker.set_note(lines(7).into());
    l.wait(400);
    assert_eq!(height() - empty, 109.0); // six more lines
    // Ten lines at most, and fewer on a small screen, so the buttons never fall off it.
    picker.set_note(lines(30).into());
    l.wait(400);
    assert_eq!(height() - empty, 163.0);
    for (screen, whole_month) in [(614.0, false), (614.0, true), (512.0, true), (512.0, false)] {
        l.ui.set_screen_h(screen);
        if picker.get_whole_month() != whole_month {
            picker.invoke_flip();
        }
        l.wait(400);
        assert!(48.0 + height() <= screen - 12.0, "{} on {screen}", height());
    }
    picker.set_note(lines(6).into());
    picker.invoke_save();
    l.ui.invoke_fold();
    l.clock("2026-12-24 15:00");
    assert_eq!(card.get_note().replace('\u{a0}', " "), "Line 1 · Line 2 · Line 3 · Line 4 · Line 5 · Line 6");
}

#[test]
fn missed_while_the_laptop_was_off() {
    let l = Laptop::new();
    let card = l.ui.global::<Card>();
    l.ui.invoke_open();
    for line in ["water the plants 3pm", "sign the timesheet 4pm", "vitamins every day 9pm"] {
        l.add(line);
    }
    l.ui.invoke_fold();
    l.away();
    l.clock("2026-12-27 08:00");
    assert_eq!((l.ui.get_mode(), l.sounds.get()), (Mode::Missed, 0));
    assert_eq!(card.get_missed(), "3 missed"); // three days of vitamins are still one
    assert_eq!(card.get_missed_names(), "Water the plants, Sign the timesheet, Vitamins");
    l.click(100.0, 146.0 - 30.0);
    l.away();
    l.wait(2000);
    assert_eq!((l.ui.get_mode(), l.pill().as_str()), (Mode::Rest, "3 missed | See them"));
    l.point(32.0, 10.0);
    l.wait(400);
    assert_eq!(l.ui.get_mode(), Mode::Rest); // the mouse is on the cat
    l.click(100.0, 18.0);
    assert_eq!(l.ui.get_mode(), Mode::Open);
    let items = l.ui.global::<Reminders>().get_items();
    assert_eq!(items.row_data(1).unwrap().when, "Missed Thu, Dec 24");
    for item in items.iter() {
        l.ui.global::<Reminders>().invoke_tick(item.id);
    }
    l.wait(5200);
    let left = items.row_data(0).unwrap();
    assert_eq!(
        (left.name.as_str(), left.when.as_str(), items.row_count()),
        ("Vitamins", "Today · Every day", 1)
    );
}

#[test]
fn a_snap_becomes_a_reminder() {
    let l = Laptop::new();
    let (snap, picker) = (l.ui.global::<Snap>(), l.ui.global::<Picker>());
    l.snap("Team lunch bukas 12nn\nsa Ayala ha");
    assert_eq!(l.found(), "Team lunch sa Ayala | Tomorrow, 12:00 PM");
    assert!(snap.get_has_time() && snap.get_has_text());
    l.click(160.0, 122.0 - 30.0); // Copy text
    assert!(snap.get_copied() && *l.copied.borrow() == "Team lunch bukas 12nn sa Ayala ha");
    l.click(300.0, 122.0 - 30.0); // Remind me
    assert_eq!((l.ui.get_mode(), l.said().as_str()), (Mode::Said, "Team lunch sa Ayala | Tomorrow, 12 PM"));
    // Undo removes it and brings the card back.
    l.click(350.0, 22.0);
    assert_eq!((l.ui.get_mode(), l.names().len(), snap.get_copied()), (Mode::Snapped, 0, false));
    // Edit first, then save.
    l.click(256.0, 36.0);
    assert_eq!((l.ui.get_mode(), picker.get_when().as_str()), (Mode::Edit, "Tomorrow, 12:00 PM"));
    assert_eq!(picker.get_note(), "Team lunch bukas 12nn sa Ayala ha");
    l.write("fri 11:30am");
    l.press(Key::Return.into());
    assert_eq!(
        (l.ui.get_mode(), l.said().as_str()),
        (Mode::Said, "Team lunch sa Ayala | Tomorrow, 11:30 AM")
    );
    l.away();
    l.wait(6000);
    assert_eq!((l.ui.get_mode(), l.names()), (Mode::Nap, vec!["Team lunch sa Ayala".to_string()]));
    // The picture says the same as its text, so only the sign for it shows.
    let item = l.first_item();
    assert_eq!((item.when.as_str(), item.sign), ("Tomorrow", Sign::Picture));
}

#[test]
fn a_snap_without_a_time_asks_for_one() {
    let l = Laptop::new();
    let (snap, picker) = (l.ui.global::<Snap>(), l.ui.global::<Picker>());
    l.snap("Pa-send naman ng updated file, salamat!");
    assert_eq!(l.found(), "Pa-send naman ng updated file | No time in this one");
    assert!(!snap.get_has_time());
    l.click(300.0, 122.0 - 30.0);
    assert_eq!((l.ui.get_mode(), picker.get_when().as_str()), (Mode::Edit, "Today, 3:00 PM"));
    // Back, or closing it, returns to the card.
    l.ui.invoke_escaped();
    assert_eq!(l.ui.get_mode(), Mode::Snapped);
    snap.invoke_remind();
    l.ui.invoke_fold();
    assert_eq!((l.ui.get_mode(), l.names().len()), (Mode::Snapped, 0));
    // Closing the card itself isn't an answer, so it waits on the line. Its x is one.
    l.ui.invoke_fold();
    l.away();
    l.wait(1000);
    assert_eq!(
        (l.ui.get_mode(), l.pill().as_str()),
        (Mode::Rest, "Pa-send naman ng updated file | Your snap")
    );
    l.click(100.0, 18.0);
    assert_eq!(l.ui.get_mode(), Mode::Snapped);
    snap.invoke_remove();
    l.away();
    l.wait(1000);
    assert_eq!(l.ui.get_mode(), Mode::Nap);

    // Only a day, and a time that already passed.
    l.snap("Please return the books on Dec 29");
    assert_eq!(l.found(), "Return the books | Tue, Dec 29, no time yet");
    snap.invoke_remind();
    assert_eq!(picker.get_when(), "Tue, Dec 29, 9:00 AM");
    l.snap("Team lunch\nToday, 1:00 PM");
    assert_eq!(l.found(), "Team lunch | 1 PM has passed");
    snap.invoke_remind();
    assert_eq!(picker.get_when(), "Today, 6:00 PM");
    // The time passes while the card is still there.
    l.snap("call the supplier 2:20pm");
    assert_eq!(l.found(), "Call the supplier | Today, 2:20 PM");
    l.now.set("2026-12-24 14:21".parse().unwrap());
    snap.invoke_remind();
    assert_eq!((l.ui.get_mode(), picker.get_when().as_str()), (Mode::Edit, "Today, 6:00 PM"));

    // Only what's under the title was in the box. With the title, that's the name.
    let notice =
        "Date: January 11, 2027\nTime: 9:00 AM - 12:00 PM\nRoom: 305\nBring your ID and a calculator.";
    l.snap(notice);
    assert_eq!(l.found(), "Bring your ID and a calculator | Mon, Jan 11, 2027, 9:00 AM");
    l.snap(&format!("Midterm exam schedule\n{notice}"));
    assert_eq!(l.found(), "Midterm exam schedule | Mon, Jan 11, 2027, 9:00 AM");

    // Only a picture.
    l.snap("");
    assert_eq!(l.found(), "Screenshot | No text in this one");
    assert!(!snap.get_has_text());
    l.click(230.0, 122.0 - 30.0); // there's no Copy text, so Remind me is wider
    assert_eq!((l.ui.get_mode(), picker.get_name().as_str()), (Mode::Edit, "Screenshot"));
}

#[test]
fn pinning_and_unpinning() {
    let l = Laptop::new();
    let (snap, card) = (l.ui.global::<Snap>(), l.ui.global::<Card>());
    let pins = l.pins.clone();
    snap.on_pin(move || pins.set(pins.get() + 1));
    for (times, text) in [(1, "Team lunch bukas 12nn"), (2, "")] {
        l.snap(text);
        l.click(50.0, 122.0 - 30.0);
        assert_eq!(l.pins.get(), times);
        l.desk.drop_snap();
        l.desk.card_over(); // the window does this after pinning it
        assert_eq!((l.ui.get_mode(), l.names().len()), (Mode::Rest, 0));
    }
    // There are ten already. The card says so for a moment, and its other buttons still work.
    l.snap("Team lunch bukas 12nn");
    l.desk.too_many_pins();
    assert_eq!(
        (l.ui.get_mode(), snap.get_sorry().as_str()),
        (Mode::Snapped, "10 pins already. Unpin one first.")
    );
    l.wait(3000);
    l.desk.too_many_pins();
    l.wait(3000);
    assert_eq!(snap.get_sorry(), "10 pins already. Unpin one first.");
    l.wait(1100);
    assert_eq!((snap.get_sorry().as_str(), l.found()), ("", "Team lunch | Tomorrow, 12:00 PM".into()));
    l.desk.too_many_pins();
    l.snap("");
    assert_eq!((snap.get_sorry().as_str(), l.found()), ("", "Screenshot | No text in this one".into()));
    snap.invoke_remove();

    // Unpin can be taken back for a few seconds. The next one replaces it.
    assert!(l.desk.unpinned("Screenshot") && l.desk.unpinned("Team lunch"));
    assert_eq!((l.ui.get_mode(), l.said().as_str()), (Mode::Said, "Team lunch | Unpinned"));
    l.wait(400);
    l.click(350.0, 22.0);
    assert_eq!((l.ui.get_mode(), l.pins.get()), (Mode::Rest, 3));
    l.away();
    assert!(l.desk.unpinned("Team lunch"));
    l.wait(6000);
    assert_eq!(l.ui.get_mode(), Mode::Nap);
    // Never over something else, or while TaDock can't be seen.
    l.ui.invoke_open();
    l.add("submit form 3pm");
    assert!(!l.desk.unpinned("Team lunch"));
    assert_eq!(l.ui.get_mode(), Mode::Open);
    l.ui.invoke_fold();
    l.away();
    l.clock("2026-12-24 15:00");
    assert!(!l.desk.unpinned("Team lunch"));
    assert_eq!((l.ui.get_mode(), card.get_name().as_str()), (Mode::Due, "Submit form"));
    card.invoke_done();
    assert!(!l.desk.unpinned("Team lunch")); // its Undo is still there
    assert_eq!(l.said(), "Submit form | Done");
    l.wait(6000);
    l.ui.set_hidden(true);
    assert!(!l.desk.unpinned("Team lunch"));
    assert_eq!(l.ui.get_mode(), Mode::Nap);
}

/// Draws a pinned picture of `w` x `h` pixels, and gives back the page, its width and where the picture is.
fn pinned(
    zoom: f32,
    w: u32,
    h: u32,
    colour: impl Fn(u32, u32) -> [u8; 3],
) -> (Vec<[u8; 4]>, usize, (usize, usize)) {
    let _ = slint::platform::set_platform(Box::new(Screen));
    let pin = Pinned::new().unwrap();
    let view = VIEWS.take().unwrap();
    pin.show().unwrap();
    let mut picture = SharedPixelBuffer::<Rgb8Pixel>::new(w, h);
    for (i, pixel) in picture.make_mut_slice().iter_mut().enumerate() {
        *pixel = colour(i as u32 % w, i as u32 / w).into();
    }
    pin.set_picture(slint::Image::from_rgb8(picture));
    pin.set_w(w as f32);
    pin.set_h(h as f32);
    view.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: zoom });
    let (wide, high) = (pin.get_canvas_w().round() as u32, pin.get_canvas_h().round() as u32);
    view.set_size(PhysicalSize::new(wide, high));
    let mut page = vec![PremultipliedRgbaColor::default(); (wide * high) as usize];
    view.draw_if_needed(|r| {
        r.render(&mut page, wide as usize);
    });
    let page = page.iter().map(|p| [p.red, p.green, p.blue, p.alpha]).collect();
    let (left, top) = (pin.get_from_x().round(), pin.get_from().round());
    (page, wide as usize, (left as usize, top as usize))
}

#[test]
fn a_pinned_picture_stays_perfectly_sharp() {
    let colour = |x: u32, y: u32| [(x * 7) as u8, (y * 13) as u8, (x * 31 + y * 17) as u8];
    for zoom in [1.0, 1.1, 1.25, 1.33, 1.5, 1.75, 2.0, 2.25, 3.0] {
        for (w, h) in [(550, 320), (411, 97), (301, 9)] {
            let (page, wide, (left, top)) = pinned(zoom, w, h, colour);
            let round = (h.min(w) as f32 / 6.0).min(11.0 * zoom) as u32 + 1; // its corners are cut round
            for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
                if (x < round || x >= w - round) && (y < round || y >= h - round) {
                    continue;
                }
                let [r, g, b] = colour(x, y);
                let there = page[(top + y as usize) * wide + left + x as usize];
                assert_eq!(there, [r, g, b, 255], "{x}, {y} of {w} x {h} at {zoom}");
            }
        }
    }
}

/// The window with the colours, and what it says.
struct Colours {
    ui: PenColours,
    view: Rc<MinimalSoftwareWindow>,
    said: Rc<RefCell<Vec<String>>>,
}

impl Colours {
    fn new(pen: Pen) -> Colours {
        let ui = PenColours::new().unwrap();
        let view = VIEWS.take().unwrap();
        ui.show().unwrap();
        let said = Rc::<RefCell<Vec<String>>>::default();
        let (new, done) = (said.clone(), said.clone());
        offer(
            &ui,
            pen,
            move |pen| new.borrow_mut().push(pen.to_string()),
            move |picked| done.borrow_mut().push(if picked { "picked" } else { "let go" }.into()),
        );
        let colours = Colours { ui, view, said };
        colours.wait();
        colours
    }

    fn wait(&self) {
        CLOCK.set(CLOCK.get() + 400);
        slint::platform::update_timers_and_animations();
        let size = PhysicalSize::new(self.ui.get_canvas_w() as u32, self.ui.get_canvas_h() as u32);
        self.view.set_size(size);
        self.view.draw_if_needed(|_| {});
    }

    /// Presses the mouse at the first place, and lets go at the last. Returns what was said.
    fn drag(&self, places: &[(f32, f32)]) -> Vec<String> {
        self.said.borrow_mut().clear();
        let (button, mut position) = (PointerEventButton::Left, LogicalPosition::default());
        for (i, (x, y)) in places.iter().enumerate() {
            position = LogicalPosition::new(*x, *y);
            self.view.dispatch_event(WindowEvent::PointerMoved { position });
            if i == 0 {
                self.view.dispatch_event(WindowEvent::PointerPressed { position, button });
            }
        }
        self.view.dispatch_event(WindowEvent::PointerReleased { position, button });
        self.wait();
        self.said.borrow().clone()
    }

    /// Where the picked one is among all colours: hue, strong and light, in percent.
    fn at(&self) -> [i32; 3] {
        [self.ui.get_hue(), self.ui.get_strong(), self.ui.get_light()].map(|n| (n * 100.0).round() as i32)
    }
}

#[test]
fn another_colour_for_a_pen() {
    let l = Laptop::new();
    let c = Colours::new(Pen::RED);
    let more = (60.0, 106.0);
    // The twelve that are ready. One click, and the window can close.
    assert_eq!(c.drag(&[(176.0, 36.0)]), ["#2563eb", "picked"]);
    assert_eq!(c.drag(&[(120.0, 64.0)]), ["black", "picked"]);
    assert!(c.drag(&[(8.0, 8.0)]).is_empty() && c.drag(&[(50.0, 78.0)]).is_empty());
    // All the others are below, and only there after a click.
    let small = c.ui.get_canvas_h();
    assert!(c.drag(&[(100.0, 126.0 + 40.0)]).is_empty());
    assert!(c.drag(&[more]).is_empty() && c.ui.get_any());
    assert_eq!(c.ui.get_canvas_h(), c.ui.get_most_h());
    // The pen is still black. In the hues it becomes a real colour, and not another black.
    assert_eq!(c.drag(&[(31.0 + 150.0 * 0.6, 234.0)]), ["#2270e6", "let go"]);
    assert_eq!(c.at(), [60, 85, 90]);
    // The mouse can leave the window while it pulls.
    let said = c.drag(&[(100.0, 170.0), (300.0, 60.0), (600.0, -200.0)]);
    assert_eq!((said.len(), said[1].as_str(), said[2].as_str()), (4, "#0066ff", "#0066ff"));
    assert_eq!((c.drag(&[(24.0, 126.0)]), c.at()), (vec!["white".into(), "let go".into()], [60, 0, 100]));
    assert_eq!(c.drag(&[(100.0, 170.0), (-9.0, 900.0)]).last().unwrap(), "let go");
    assert_eq!(c.at(), [60, 0, 0]);
    c.drag(&[(187.9, 126.1)]);
    assert_eq!(c.drag(&[(100.0, 234.0), (900.0, 234.0)]).pop(), Some("let go".into()));
    assert_eq!(c.at()[0], 100);
    // Closed again. One of the twelve still works.
    assert!(c.drag(&[more]).is_empty() && c.ui.get_canvas_h() == small);
    assert_eq!(c.drag(&[(36.0, 64.0)]), ["#7c3fd6", "picked"]);

    // The marker has lighter ones, and stays a marker.
    let c = Colours::new(Pen::MARKER);
    assert_eq!(c.drag(&[(64.0, 64.0)]), ["marker#ff9fcb", "picked"]);
    assert_eq!(c.drag(&[(92.0, 36.0)]), ["marker", "picked"]);
    let c = Colours::new(Pen { ink: [0, 0, 0], marker: true });
    c.drag(&[more]);
    assert_eq!(c.drag(&[(31.0, 234.0)]), ["marker#e67373", "let go"]);

    // It takes the place of the old one, and it's still there the next time. The other three stay.
    let blue = Pen { ink: [37, 99, 235], marker: false };
    assert_eq!(l.desk.pens(), Pen::FIRST);
    l.desk.set_pen(1, blue);
    assert_eq!(l.desk.pens(), [Pen::RED, blue, Pen::WHITE, Pen::MARKER]);
    l.ui.global::<Settings>().invoke_set_paw(true); // nothing was saved yet, so this is the old one again
    assert_eq!(l.desk.pens(), Pen::FIRST);
    l.desk.set_pen(1, blue);
    l.desk.keep_pens();
    l.ui.global::<Settings>().invoke_set_paw(false);
    assert_eq!(l.desk.pens(), [Pen::RED, blue, Pen::WHITE, Pen::MARKER]);
}

/// A pin with this name, the way the window hands it over. `id` is its place on the shelf from before.
fn fed(l: &Laptop, id: Option<i64>, name: &str, whole: &str) -> Feed {
    let path = Path::new("/tadock/shelf").join(format!("{name}.png"));
    let crop = if whole.is_empty() { "0 0 640 360" } else { "10 10 300 200" };
    l.pictures.borrow_mut().push(path.clone());
    if !whole.is_empty() {
        l.pictures.borrow_mut().push(Path::new("/tadock/shelf").join(whole));
    }
    let details = format!("pin 640 360 {crop} 20 30 300\nwhole {whole}");
    Feed::Pin(Fed { id, name: name.into(), words: "Team lunch bukas 12nn".into(), path, details })
}

/// Drags a pin to a place that is counted from the middle of the screen's top edge, like the window does.
fn drag_pin(l: &Laptop, x: f32, y: f32) -> bool {
    let ui = &l.ui;
    let taken = l.desk.carry(false, || (x + ui.get_goal_w() / 2.0, y - ui.get_goal_top()));
    l.wait(32);
    taken
}

#[test]
fn feeding_a_pin_to_the_cat() {
    let l = Laptop::new();
    let zones = l.ui.global::<Dropped>();
    // The cat watches it from far away, and the card comes when it's close.
    assert!(!drag_pin(&l, 400.0, 500.0) && l.ui.get_watches());
    assert_eq!(l.ui.get_mode(), Mode::Nap);
    assert!(!drag_pin(&l, 90.0, 40.0) && !drag_pin(&l, 0.0, 70.0));
    assert!(drag_pin(&l, 60.0, 50.0));
    assert_eq!((l.ui.get_mode(), zones.get_pin(), zones.get_zone()), (Mode::Dropped, true, 0));
    assert_eq!((l.ui.get_goal_w(), l.ui.get_goal_top()), (300.0, 58.0));
    // All of the card counts, and a little around it. Then it goes away again.
    assert!(drag_pin(&l, -145.0, 140.0) && drag_pin(&l, 145.0, 2.0));
    assert!(!drag_pin(&l, 0.0, 155.0));
    assert_eq!(l.ui.get_mode(), Mode::Rest);
    assert!(!l.desk.carried(true) && !l.ui.get_watches());
    l.away();
    l.wait(1000);
    assert_eq!(l.ui.get_mode(), Mode::Nap);

    // It went over the cat, but the drag was stopped.
    assert!(drag_pin(&l, 0.0, 20.0) && !l.desk.carried(false));
    assert_eq!(l.ui.get_mode(), Mode::Rest);
    // It couldn't be saved. The user knows already, and the card closes.
    assert!(drag_pin(&l, 0.0, 20.0) && l.desk.carried(true));
    assert_eq!((l.desk.feed(None), l.ui.get_mode()), (None, Mode::Rest));

    // On the shelf, with an Undo that also pins it again.
    let crops = fed(&l, None, "Lunch place", "Lunch place, whole.png");
    assert!(drag_pin(&l, 0.0, 20.0) && l.desk.carried(true));
    assert_eq!((l.desk.feed(Some(&crops)), l.ui.get_mode()), (Some(true), Mode::Said));
    assert_eq!(l.said(), "Lunch place | On your shelf");
    l.wait(400);
    l.click(l.ui.get_goal_w() - 33.0, 22.0);
    assert_eq!((l.pins.get(), l.pictures.borrow().len(), l.ui.get_mode()), (1, 0, Mode::Rest));
    let crops = fed(&l, None, "Lunch place", "Lunch place, whole.png");
    assert!(drag_pin(&l, 0.0, 20.0) && l.desk.carried(true));
    l.desk.feed(Some(&crops));
    l.away();
    l.wait(6000);
    assert_eq!((l.ui.get_mode(), l.pictures.borrow().len()), (Mode::Nap, 2));

    // A click on its row puts it back on the screen. It stays on the shelf, and TaDock closes.
    let s = l.ui.global::<Shelf>();
    let open = || {
        l.ui.invoke_open();
        l.wait(400);
        l.tool(4);
    };
    open();
    assert_eq!(l.shelf(), ["Lunch place | 7 days left | Keep"]);
    let row = s.get_rows().row_data(0).unwrap();
    assert!(row.what == Kept::Pin && !row.words && row.opens);
    l.click_row(0, 120.0);
    let id = i64::from(row.id);
    let pinned = format!("pin {id}: Lunch place, /tadock/shelf/Lunch place.png, 21");
    assert_eq!((asked(&l), l.ui.get_small()), (pinned.clone(), true));
    // Enter does the same. It's also found by the text in it.
    open();
    l.write("bukas");
    l.asked.borrow_mut().clear();
    l.press(Key::Return.into());
    assert_eq!((asked(&l), l.ui.get_small()), (pinned.clone(), true));
    // The buttons: Pin, and Copy for the picture as it looks.
    open();
    l.asked.borrow_mut().clear();
    l.click_row(0, PIN_ROW);
    assert_eq!((asked(&l), l.ui.get_small()), (pinned, true));
    // Too many pins: the row says so for a moment, and the shelf stays open.
    open();
    l.asked.borrow_mut().clear();
    l.full.set(true);
    l.click_row(0, 120.0);
    assert_eq!((l.asked.borrow().len(), l.ui.get_small()), (0, false));
    assert_eq!(l.shelf(), ["Lunch place | 10 pins already. Unpin one first. | Keep"]);
    l.wait(4000);
    assert_eq!(l.shelf(), ["Lunch place | 7 days left | Keep"]);
    l.full.set(false);
    l.click_row(0, COPY_TEXT);
    assert_eq!(asked(&l), "copy /tadock/shelf/Lunch place.png");
    l.wait(1000);

    // Fed again with another name: it takes the place of the old one, and stays kept. The pictures of the
    // old one go when there's no Undo anymore.
    s.invoke_keep(id as i32);
    let again = fed(&l, Some(id), "Ayala", "");
    assert_eq!(l.desk.feed(Some(&again)), Some(true));
    assert_eq!((l.said().as_str(), l.pictures.borrow().len()), ("Ayala | Back on your shelf", 3));
    l.wait(400);
    l.click(l.ui.get_goal_w() - 33.0, 22.0);
    assert_eq!((l.pins.get(), l.pictures.borrow().len()), (2, 2));
    open();
    assert_eq!(l.shelf(), ["Lunch place | Stays | Kept"]);
    l.ui.invoke_fold();
    let again = fed(&l, Some(id), "Ayala", "");
    l.desk.feed(Some(&again));
    l.away();
    l.wait(6000);
    assert_eq!(*l.pictures.borrow(), [PathBuf::from("/tadock/shelf/Ayala.png")]);
    open();
    assert_eq!(l.shelf(), ["Ayala | Stays | Kept"]);
    // Its row was removed while it's on the screen, so it's a new one.
    let id = s.get_rows().row_data(0).unwrap().id;
    s.invoke_remove(id);
    l.wait(6000);
    l.ui.invoke_fold();
    assert!(l.pictures.borrow().is_empty());
    let new = fed(&l, Some(id.into()), "Ayala", "");
    assert_eq!((l.desk.feed(Some(&new)), l.said().as_str()), (Some(true), "Ayala | On your shelf"));
    l.wait(6000);
    open();
    assert_eq!(l.shelf(), ["Ayala | 7 days left | Keep"]);
}

#[test]
fn pinning_something_from_the_shelf() {
    let l = Laptop::new();
    let s = l.ui.global::<Shelf>();
    let open = || {
        l.ui.invoke_open();
        l.wait(400);
        l.tool(4);
        l.asked.borrow_mut().clear();
    };
    open();
    l.desk.chosen(Wish::Shelf, &home(&["Report.pdf", "Photo 1.JPG", "Report.docx", "Budget.xlsx", "Plans"]));
    l.wait(400);
    l.desk.chosen(Wish::Shelf, &home(&["Notes.txt", "song.mp3", "empty.md", "lost.png"]));
    l.wait(400);
    // Only what has something to show. Word and Excel files can become a PDF first.
    let pins = |name: &str| {
        s.set_find(name.into());
        s.invoke_search();
        let row = s.get_rows().iter().find(|row| row.name == name).unwrap();
        (row.pins, row.opens)
    };
    for (name, can) in [
        ("Report.pdf", true),
        ("Photo 1.JPG", true),
        ("Notes.txt", true),
        ("empty.md", true),
        ("Report.docx", false),
        ("Budget.xlsx", false),
        ("Plans", false),
        ("song.mp3", false),
    ] {
        assert_eq!(pins(name), (can, true), "{name}");
    }
    assert_eq!(pins("lost.png"), (false, false));

    // A PDF: opening it takes a moment, so the row says that. TaDock closes when it's on the screen.
    s.set_find("Report.pdf".into());
    s.invoke_search();
    let id = i64::from(s.get_rows().row_data(0).unwrap().id);
    l.click_row(0, PIN_ROW);
    assert_eq!(asked(&l), format!("open {id}: Report, /home/ana/Report.pdf, 0"));
    assert_eq!((l.shelf()[0].as_str(), l.ui.get_small()), ("Report.pdf | Opening | Keep", false));
    l.wait(9000);
    assert_eq!(l.shelf()[0], "Report.pdf | Opening | Keep");
    l.desk.pinned(id, None);
    l.wait(400);
    assert!(l.ui.get_small());
    // It couldn't be opened: the row says why for a moment, and the shelf stays open.
    open();
    assert_eq!(l.shelf().iter().filter(|row| row.contains("Opening")).count(), 0);
    s.set_find("Report.pdf".into());
    s.invoke_search();
    for (why, said) in [
        (Why::Locked, "It has a password"),
        (Why::Gone, "Not found"),
        (Why::Damaged, "Can’t open it"),
        (Why::NoPicture, "Can’t open it"),
        (Why::NoPages, "This Windows has no PDF tools"),
    ] {
        l.click_row(0, PIN_ROW);
        l.desk.pinned(id, Some(why));
        assert_eq!(
            (l.shelf()[0].as_str(), l.ui.get_small()),
            (&*format!("Report.pdf | {said} | Keep"), false)
        );
        l.wait(4100);
        assert_eq!(l.shelf()[0], "Report.pdf | 7 days left | Keep");
    }
    // Someone went on with something else meanwhile. That stays open.
    l.click_row(0, PIN_ROW);
    l.tool(2);
    l.desk.pinned(id, None);
    l.wait(400);
    assert_eq!((l.ui.get_mode(), l.ui.get_small()), (Mode::Snippets, false));
    // There are ten already.
    l.ui.invoke_fold();
    open();
    l.full.set(true);
    s.set_find("Report.pdf".into());
    s.invoke_search();
    l.click_row(0, PIN_ROW);
    assert_eq!(l.shelf()[0], "Report.pdf | 10 pins already. Unpin one first. | Keep");
    l.full.set(false);
    l.wait(4100);

    // A text file shows right away. The end of its name isn't part of the pin's name.
    s.set_find("Notes.txt".into());
    s.invoke_search();
    let id = s.get_rows().row_data(0).unwrap().id;
    l.click_row(0, PIN_ROW);
    let text = "What is in Notes\nand its second line\n";
    assert_eq!((asked(&l), l.ui.get_small()), (format!("note {id}: Notes, {text}"), true));
    open();
    s.set_find("empty.md".into());
    s.invoke_search();
    l.click_row(0, PIN_ROW);
    assert_eq!((l.asked.borrow().len(), l.shelf()[0].as_str()), (0, "empty.md | No text in it | Keep"));
    l.ui.invoke_fold();
    l.away();
    l.wait(1000);

    // A text from an app, and a snap that was kept. That one has its text with it.
    l.desk.dropped(&Load::Text("Good day!\n\nThe notes".into()), 320.0, 50.0);
    l.away();
    l.wait(6000);
    open();
    let row = s.get_rows().row_data(0).unwrap();
    assert!(row.pins && row.what == Kept::Text);
    l.click_row(0, PIN_ROW);
    assert_eq!(asked(&l), format!("note {}: Good day! The notes, Good day!\n\nThe notes", row.id));
    l.away();
    l.wait(1000);
    l.snap("Team lunch bukas 12nn");
    l.ui.global::<Snap>().invoke_keep();
    l.away();
    l.wait(6000);
    open();
    let row = s.get_rows().row_data(0).unwrap();
    assert!(row.pins && row.words && row.what == Kept::Picture);
    l.click_row(0, PIN_ROW);
    assert_eq!(asked(&l), format!("open {}: Team lunch, /tadock/shelf/Team lunch.png, 21", row.id));
}

/// The pin that was opened last goes back to the shelf, with the third page open and a line on the second one. Its
/// name on the screen is the last one here.
fn goes_back(l: &Laptop, called: Option<&str>) -> Feed {
    let (on, name) = match l.to_pin.take().expect("nothing was pinned") {
        ToPin::File { on, name } | ToPin::Text { on, name, .. } => (on, name),
        ToPin::Kept(_) | ToPin::Reminder { .. } => panic!("that's a picture"),
    };
    let mut book = Book::new(on.pin.parse().ok().as_ref());
    let (mut now, _) = book.show(page(1, 3, 400), 1.0, &sheet(20, 20), 0).unwrap();
    now.pen_down(Pen::RED, 6.0, (50.0, 50.0));
    now.pen_up();
    book.turn(1);
    let (now, _) = book.show(page(2, 3, 400), 1.0, &now, 500).unwrap();
    let pin = Bookmark { at: (20, 30), ..book.bookmark(&now, 500) }.to_string();
    let renamed = called.is_some();
    Feed::Back { on: store::Shelved { pin, ..on }, name: called.map_or(name, String::from), renamed }
}

#[test]
fn a_file_stays_a_file() {
    let l = Laptop::new();
    let s = l.ui.global::<Shelf>();
    let zones = l.ui.global::<Dropped>();
    let names = || s.get_rows().iter().map(|row| row.name.to_string()).collect::<Vec<_>>();
    let open = || {
        l.ui.invoke_open();
        l.wait(400);
        l.tool(4);
        l.asked.borrow_mut().clear();
    };
    let add = |names: &[&str]| {
        l.ui.invoke_fold();
        l.away();
        l.wait(1000);
        l.desk.chosen(Wish::Shelf, &home(names));
        l.wait(400);
    };
    add(&["Plans", "Report.pdf", "Photo 1.JPG", "Notes.txt"]);
    assert_eq!(names(), ["Plans", "Report.pdf", "Photo 1.JPG", "Notes.txt"]);

    // A PDF on the screen. It was drawn on, and then it's dragged onto the cat.
    let old = s.get_rows().row_data(1).unwrap();
    l.click_row(1, PIN_ROW);
    l.desk.pinned(old.id.into(), None);
    l.wait(400);
    let on_cat = || (l.ui.get_goal_w() / 2.0, 20.0 - l.ui.get_goal_top());
    assert!(l.desk.carry(true, on_cat) && zones.get_back());
    assert!(l.desk.carried(true));
    let back = goes_back(&l, Some("My report"));
    assert_eq!(l.desk.feed(Some(&back)), Some(true));
    assert_eq!(l.said(), "My report | Back on your shelf");
    l.away();
    l.wait(6000);
    // It's still the same file, once, and on top. Its name is the one of the file.
    open();
    assert_eq!(names(), ["Report.pdf", "Plans", "Photo 1.JPG", "Notes.txt"]);
    let row = s.get_rows().row_data(0).unwrap();
    assert!(row.what == Kept::File && row.pins && row.opens && row.file);
    // A click copies the file, like before.
    l.click_row(0, 120.0);
    assert_eq!(asked(&l), "copy /home/ana/Report.pdf");
    l.wait(1000);
    // On the screen again, with all of its pages: the one that was open, and the line on the other one.
    open();
    l.click_row(0, PIN_ROW);
    assert_eq!(asked(&l), format!("open {}: Report, /home/ana/Report.pdf, 0", row.id));
    let mark = |l: &Laptop| match l.to_pin.borrow().as_ref() {
        Some(ToPin::File { on, .. } | ToPin::Text { on, .. }) => on.pin.parse::<Bookmark>().unwrap(),
        _ => panic!("that isn't a file"),
    };
    let pages = mark(&l);
    assert_eq!((pages.page, pages.at, pages.wide), (2, (20, 30), 500));
    assert_eq!((pages.leaves.len(), pages.leaves[&1].marks.strokes.len()), (1, 1));
    l.desk.pinned(row.id.into(), None);
    l.wait(400);

    // Undo: it's on the screen again, and the shelf is the way it was before.
    add(&["Plans"]);
    assert_eq!(names(), ["Plans", "Report.pdf", "Photo 1.JPG", "Notes.txt"]);
    l.ui.invoke_fold();
    l.away();
    l.wait(1000);
    let back = goes_back(&l, None);
    assert_eq!((l.desk.feed(Some(&back)), l.said().as_str()), (Some(true), "Report | Back on your shelf"));
    l.wait(400);
    let undo = || l.click(l.ui.get_goal_w() - 33.0, 22.0);
    undo();
    assert_eq!(l.pins.get(), 1);
    open();
    assert_eq!(names(), ["Plans", "Report.pdf", "Photo 1.JPG", "Notes.txt"]);
    assert_eq!(s.get_rows().row_data(1).unwrap().id, row.id);

    // The x on a pin while the shelf is open: there's no card, but the list is right.
    l.click_row(1, PIN_ROW);
    l.desk.pinned(row.id.into(), Some(Why::Other));
    let back = goes_back(&l, None);
    assert_eq!((l.desk.feed(Some(&back)), l.ui.get_mode()), (Some(false), Mode::Shelf));
    assert_eq!(names(), ["Report.pdf", "Plans", "Photo 1.JPG", "Notes.txt"]);

    // It gets another name on the shelf, or is put there again, while it's on the screen. It's still the same one.
    let row = s.get_rows().row_data(0).unwrap();
    l.click_row(0, PIN_ROW);
    let back = goes_back(&l, None);
    s.invoke_start_rename(row.id);
    s.set_new_name("Final".into());
    s.invoke_rename(row.id);
    let now = l.desk.on_shelf(row.id.into(), What::File, "/home/ana/Report.pdf").unwrap();
    assert_eq!((now.name.as_str(), now.value.as_str()), ("Final.pdf", "/home/ana/Final.pdf"));
    l.desk.feed(Some(&back));
    assert_eq!(names(), ["Final.pdf", "Plans", "Photo 1.JPG", "Notes.txt"]);
    let row = s.get_rows().row_data(0).unwrap();
    l.click_row(0, PIN_ROW);
    let back = goes_back(&l, None);
    add(&["Final.pdf"]);
    let now = l.desk.on_shelf(row.id.into(), What::File, "/home/ana/Final.pdf").unwrap();
    assert!(now.id != i64::from(row.id));
    l.desk.feed(Some(&back));
    assert_eq!(names(), ["Final.pdf", "Plans", "Photo 1.JPG", "Notes.txt"]);

    // It was taken off the shelf. Now it's put there again, and it's still a file.
    let row = s.get_rows().row_data(0).unwrap();
    l.click_row(0, PIN_ROW);
    let back = goes_back(&l, None);
    s.invoke_remove(row.id);
    assert!(l.desk.on_shelf(row.id.into(), What::File, "/home/ana/Final.pdf").is_none());
    l.wait(6000);
    assert_eq!(names(), ["Plans", "Photo 1.JPG", "Notes.txt"]);
    l.ui.invoke_fold();
    l.away();
    l.wait(1000);
    assert_eq!((l.desk.feed(Some(&back)), l.said().as_str()), (Some(true), "Final | On your shelf"));
    l.wait(6000);
    open();
    assert_eq!(names(), ["Final.pdf", "Plans", "Photo 1.JPG", "Notes.txt"]);
    assert!(s.get_rows().row_data(0).unwrap().what == Kept::File);

    // A photo and a text file are the same.
    for (name, at) in [("Photo 1.JPG", PIN_ROW), ("Notes.txt", PIN_ROW)] {
        s.set_find(name.into());
        s.invoke_search();
        let row = s.get_rows().row_data(0).unwrap();
        l.click_row(0, at);
        let back = goes_back(&l, Some("Mine"));
        l.desk.feed_quietly(&back);
        l.ui.invoke_fold();
        open();
        assert_eq!((names().len(), names()[0].as_str()), (4, name));
        let now = s.get_rows().row_data(0).unwrap();
        assert!(now.what == row.what && now.pins && now.words == row.words, "{name}");
        l.click_row(0, at);
        assert_eq!(mark(&l).leaves.len(), 1);
        l.ui.invoke_fold();
        open();
    }
    l.ui.invoke_fold();
    l.away();
    l.wait(1000);

    // A text from an app has no file, so the new name on the screen is its name.
    l.desk.dropped(&Load::Text("Good day!\n\nThe notes".into()), 320.0, 50.0);
    l.away();
    l.wait(6000);
    open();
    l.click_row(0, PIN_ROW);
    let back = goes_back(&l, None);
    l.desk.feed_quietly(&back);
    open();
    assert_eq!(names()[0], "Good day! The notes");
    l.click_row(0, PIN_ROW);
    let back = goes_back(&l, Some("For Leo"));
    l.desk.feed_quietly(&back);
    open();
    assert_eq!((names().len(), names()[0].as_str()), (5, "For Leo"));
    let row = s.get_rows().row_data(0).unwrap();
    l.click_row(0, PIN_ROW);
    assert_eq!(asked(&l), format!("note {}: For Leo, Good day!\n\nThe notes", row.id));
    assert!(row.what == Kept::Text && mark(&l).page == 2);

    // The text is open on the shelf and gets changed while its pin goes back. Nothing gets lost, also with Undo.
    let back = goes_back(&l, None);
    open();
    s.invoke_open(row.id);
    l.wait(400);
    assert_eq!(l.ui.get_mode(), Mode::Text);
    s.set_text("Good evening!".into());
    assert_eq!((l.desk.feed(Some(&back)), l.ui.get_mode()), (Some(false), Mode::Text));
    s.invoke_close_text();
    l.wait(400);
    assert_eq!(l.shelf()[0], "For Leo | Text changed | Undo");
    let now = l.desk.on_shelf(row.id.into(), What::Text, "Good evening!").unwrap();
    assert!(now.id != i64::from(row.id) && now.pin.starts_with("pages 2 "));
    s.invoke_keep(now.id as i32);
    assert!(l.desk.on_shelf(now.id, What::Text, "").is_some_and(|on| on.value == "Good day!\n\nThe notes"));
    // It got another name there, and its pin goes back before there's no Undo anymore.
    s.invoke_start_rename(now.id as i32);
    s.set_new_name("For Ana".into());
    s.invoke_rename(now.id as i32);
    assert_eq!(l.shelf()[0], "For Ana | Renamed | Undo");
    l.click_row(0, PIN_ROW);
    let back = goes_back(&l, None);
    open();
    l.desk.feed(Some(&back));
    assert_eq!(l.shelf()[0], "For Ana | Renamed | Undo");
    s.invoke_keep(s.get_rows().row_data(0).unwrap().id);
    assert_eq!((names().len(), l.shelf()[0].as_str()), (5, "For Leo | 7 days left | Keep"));
}

#[test]
fn a_kept_snap_stays_a_snap() {
    let l = Laptop::new();
    let s = l.ui.global::<Shelf>();
    let open = || {
        l.ui.invoke_open();
        l.wait(400);
        l.tool(4);
        l.asked.borrow_mut().clear();
    };
    l.snap("Team lunch bukas 12nn");
    l.ui.global::<Snap>().invoke_keep();
    l.away();
    l.wait(6000);
    open();
    let row = s.get_rows().row_data(0).unwrap();
    assert!(row.what == Kept::Picture && row.words && row.pins);
    l.click_row(0, PIN_ROW);
    let Some(ToPin::File { on, .. }) = l.to_pin.take() else { panic!("it was never on the screen") };
    l.desk.pinned(on.id, None);
    l.wait(400);
    // It was drawn on, so there are two pictures now, like for a pin.
    let path = Path::new("/tadock/shelf").join("Team lunch (2).png");
    l.pictures.borrow_mut().extend([path.clone(), Path::new("/tadock/shelf").join("Team lunch, whole.png")]);
    let details =
        "snap 640 360 0 0 640 360 20 30 300\nred 3.5 9.0 9.0\nwhole Team lunch, whole.png".to_string();
    let back = Fed { id: Some(on.id), name: on.name.clone(), words: on.words.clone(), path, details };
    assert_eq!(l.desk.feed(Some(&Feed::Pin(back))), Some(true));
    assert_eq!(l.said(), "Team lunch | Back on your shelf");
    l.away();
    l.wait(6000);
    // The first picture isn't needed anymore. The other two are.
    let there = |name: &str| l.pictures.borrow().contains(&Path::new("/tadock/shelf").join(name));
    assert!(!there("Team lunch.png") && there("Team lunch (2).png") && there("Team lunch, whole.png"));
    // It's still a snap: a click and Enter copy it, and its text can be copied.
    open();
    assert_eq!(l.shelf(), ["Team lunch | 7 days left | Keep"]);
    let row = s.get_rows().row_data(0).unwrap();
    assert!(row.what == Kept::Picture && row.words && row.pins);
    l.write("bukas");
    l.press(Key::Return.into());
    assert_eq!(asked(&l), "copy /tadock/shelf/Team lunch (2).png");
    l.wait(1000);
    // And this time everything that is needed to pin it is there already.
    open();
    l.click_row(0, PIN_ROW);
    assert_eq!(asked(&l), format!("pin {}: Team lunch, /tadock/shelf/Team lunch (2).png, 21", row.id));
}

#[test]
fn pages_come_back() {
    // Three pages: a line on the first one, a part of the second one, and the last one is open.
    let mut book = Book::new(None);
    let (mut now, _) = book.show(page(0, 3, 400), 1.0, &sheet(20, 20), 0).unwrap();
    book.begin(500);
    now.pen_down(Pen::RED, 6.0, (50.0, 50.0));
    now.pen_up();
    book.turn(1);
    (now, _) = book.show(page(1, 3, 400), 1.0, &now, 500).unwrap();
    let part = Crop { x: 100, y: 60, w: 200, h: 300 };
    now.set_crop(part);
    // From here, the part that shows is as wide as someone made it. That says nothing about the other pages.
    let mark = book.bookmark(&now, 640);
    assert_eq!((mark.page, mark.wide, mark.leaves[&1].wide, mark.leaves.len()), (1, 500, Some(640), 2));
    book.turn(1);
    (now, _) = book.show(page(2, 3, 400), 1.0, &now, 640).unwrap();
    let mark = book.bookmark(&now, 480);
    assert_eq!((mark.page, mark.wide, mark.leaves.len()), (2, 480, 2));
    // Asking for it changes nothing.
    assert_eq!(book.bookmark(&now, 480), mark);

    // On the screen again. This screen is larger, so the page has more pixels now.
    let mark: Bookmark = mark.to_string().parse().unwrap();
    let mut book = Book::new(Some(&mark));
    assert!(book.is_empty() && !book.is_new() && book.wanted() == 2);
    let (now, wide) = book.show(page(2, 3, 800), 1.0, &sheet(20, 20), 0).unwrap();
    assert_eq!((wide, now.is_changed(), book.turn(1)), (480, false, None));
    book.turn(-1);
    let (now, wide) = book.show(page(1, 3, 800), 1.0, &now, wide).unwrap();
    assert_eq!((wide, now.crop()), (640, Crop { x: 200, y: 120, w: 400, h: 600 }));
    book.turn(-1);
    let (mut now, wide) = book.show(page(0, 3, 800), 1.0, &now, wide).unwrap();
    assert!(wide == 480 && now.can_undo() && !now.is_cropped());
    // The line can still be taken back. Then there's nothing to remember about this page.
    now.undo();
    assert_eq!(book.bookmark(&now, wide).leaves.keys().collect::<Vec<_>>(), [&1]);

    // The file has only one page left. What was on the others stays, in case they come back.
    let mut book = Book::new(Some(&mark));
    let (now, wide) = book.show(page(0, 1, 400), 1.0, &sheet(20, 20), 0).unwrap();
    assert!(book.count() == 1 && now.can_undo());
    let mark = book.bookmark(&now, wide);
    assert_eq!((mark.page, mark.leaves.len()), (0, 2));
}

#[test]
fn feeding_a_pin_while_tadock_is_open() {
    let l = Laptop::new();
    l.ui.invoke_open();
    l.add("submit form 3pm");
    l.wait(400);
    // Over the panel nothing happens. Only the cat itself takes it.
    assert!(!drag_pin(&l, 0.0, 120.0) && l.ui.get_mode() == Mode::Open);
    assert!(drag_pin(&l, -160.0, 30.0) && l.ui.get_mode() == Mode::Dropped);
    // Away from it again: the list is still open.
    assert!(!drag_pin(&l, 300.0, 300.0) && l.ui.get_mode() == Mode::Open);
    assert!(drag_pin(&l, -160.0, 30.0) && l.desk.carried(true));
    assert_eq!(l.desk.feed(Some(&fed(&l, None, "Lunch place", ""))), Some(true));
    assert_eq!(l.said(), "Lunch place | On your shelf");
    l.away();
    l.wait(6000);

    // "Keep on the shelf" in its list, while something else is open: there's no card, and so no Undo.
    l.tool(0);
    l.ui.invoke_open();
    l.ui.global::<Convert>().invoke_begin();
    l.ui.invoke_open_convert();
    l.wait(400);
    assert_eq!(l.desk.feed(Some(&fed(&l, None, "Map", ""))), Some(false));
    assert_eq!(l.ui.get_mode(), Mode::Convert);
    l.ui.invoke_fold();
    // The same while TaDock can't be seen.
    l.away();
    l.wait(1000);
    l.ui.set_hidden(true);
    assert_eq!(l.desk.feed(Some(&fed(&l, None, "Room list", ""))), Some(false));
    l.ui.set_hidden(false);
    l.ui.invoke_open();
    l.wait(400);
    l.tool(4);
    assert_eq!(l.shelf().len(), 3);

    // While a card is up that waits for an answer, the cat doesn't take anything.
    l.ui.invoke_fold();
    l.away();
    l.wait(1000);
    l.clock("2026-12-24 15:00");
    assert_eq!(l.ui.get_mode(), Mode::Due);
    assert!(!drag_pin(&l, -150.0, 30.0) && !l.desk.carried(true));
    assert_eq!(l.ui.get_mode(), Mode::Due);
}

/// A white picture with a black square in its top left corner.
fn sheet(w: u32, h: u32) -> Sheet {
    let mut picture = Pixels::new(w, h);
    picture.make_mut_bytes().fill(255);
    for y in 0..10 {
        let from = (y * w * 3) as usize;
        picture.make_mut_bytes()[from..from + 30].fill(0);
    }
    Sheet::new(picture)
}

#[test]
fn drawing_and_cropping() {
    let mut s = sheet(200, 100);
    let red = |s: &Sheet, x: u32, y: u32| {
        let looks = s.looks();
        let pixel = looks.as_slice()[(y * looks.width() + x) as usize];
        pixel.r > 180 && pixel.g < 80
    };
    assert!(!s.is_changed() && !s.can_undo());
    // The line shows while it's being drawn, and it stays when the pen goes up.
    s.pen_down(Pen::RED, 6.0, (50.0, 50.0));
    assert!(red(&s, 50, 50) && !red(&s, 80, 50));
    assert!(s.pen_to((90.0, 50.0)) && !s.pen_to((90.2, 50.2)));
    assert!(red(&s, 80, 50));
    s.pen_up();
    assert!(red(&s, 80, 50) && s.is_changed() && s.can_undo());
    s.pen_up(); // twice changes nothing
    assert!(!s.pen_to((10.0, 10.0)), "the pen isn't on it");
    s.pen_down(Pen::RED, 6.0, (150.0, 80.0));
    s.pen_up();
    assert!(red(&s, 150, 80));
    s.undo();
    assert!(!red(&s, 150, 80) && red(&s, 80, 50));

    // Only the part that is kept shows, with what is drawn on it. Drawing goes on in the whole snap.
    let part = Crop { x: 60, y: 30, w: 100, h: 60 };
    s.set_crop(part);
    assert_eq!((s.looks().width(), s.looks().height()), (100, 60));
    assert!(red(&s, 20, 20) && !red(&s, 80, 50));
    let looks = s.looks();
    assert!(looks.as_slice().iter().all(|p| p.g > 80 || p.r > 180), "the black corner is still in it");

    // The same after it was on the shelf, and still with an Undo.
    let details = s.details(false, (-5, 20), 80, "Map, whole.png".into()).to_string();
    let details: Details = details.parse().unwrap();
    assert_eq!((details.at, details.wide, details.whole.as_str()), ((-5, 20), 80, "Map, whole.png"));
    let mut again = Sheet::from(s.shot(), &details);
    assert!(again.crop() == part && again.looks().as_bytes() == s.looks().as_bytes());
    again.undo();
    assert!(!red(&again, 20, 20) && !again.can_undo());
    again.undo(); // nothing left to take back
    // Another picture has that name now. It shows as it is.
    let other = Sheet::from(sheet(60, 60).shot(), &details);
    assert!(!other.is_changed() && other.looks().width() == 60);

    // Small pictures of it keep their shape, also of a very long one.
    for (w, h) in [(200, 100), (3000, 20), (20, 3000), (1, 1), (50, 30)] {
        let (_, (small_w, small_h)) = sheet(w.max(10), h.max(10)).glimpse(1.25);
        assert!(
            (1..=135).contains(&small_w) && (1..=83).contains(&small_h),
            "{w} x {h}: {small_w} {small_h}"
        );
    }
}

/// A pin that nobody touches takes less memory. Nobody should be able to tell, except in the Task Manager.
#[test]
fn a_pin_that_rests_looks_the_same() {
    // Then its pixels are made again every time.
    let is_folded = |s: &Sheet| {
        let (one, two) = (s.shot(), s.shot());
        one.as_bytes().as_ptr() != two.as_bytes().as_ptr()
    };
    let everything = |s: &Sheet| {
        let pictures = [(true, (300, 200)), (true, (90, 60)), (false, (120, 80)), (false, (40, 27))]
            .map(|(all, size)| s.picture(all, size).to_rgb8().unwrap().as_bytes().to_vec());
        (pictures, s.shot().as_bytes().to_vec(), s.looks().as_bytes().to_vec(), s.glimpse(1.0).1)
    };
    let mut s = sheet(300, 200);
    // The screen shows it in its own size, so there's nothing to save.
    s.rest((300, 200));
    assert!(!is_folded(&s));
    let part = Crop { x: 60, y: 30, w: 150, h: 100 };
    let draw = |s: &mut Sheet, y: f32| {
        s.pen_down(Pen::RED, 6.0, (70.0, y));
        s.pen_to((160.0, y + 30.0));
        s.pen_up();
    };
    // Whatever was done to it, and also in the middle of it.
    for step in 0..7 {
        match step {
            0 => {}
            1 => draw(&mut s, 50.0),
            2 => s.set_crop(part),
            3 => s.wake(),
            4 => draw(&mut s, 70.0),
            5 => s.undo(),
            _ => s.set_crop(Crop::whole(s.whole())),
        }
        let looks = everything(&s);
        s.rest((120, 80));
        assert!(is_folded(&s) && everything(&s) == looks, "step {step}");
        s.wake();
        assert!(everything(&s) == looks, "step {step}, and in use again");
        s.rest((0, 0));
        assert!(everything(&s) == looks, "step {step}, as a small one");
    }
    assert!(s.can_undo() && s.marks().strokes.len() == 1);

    // Wild dots don't get smaller, so they stay the way they are.
    let (mut dots, mut seed) = (Pixels::new(100, 100), 7_u32);
    for part in dots.make_mut_bytes() {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *part = (seed >> 24) as u8;
    }
    let mut s = Sheet::new(dots);
    let looks = everything(&s);
    s.rest((50, 50));
    assert!(!is_folded(&s) && everything(&s) == looks);
}

/// A white page that is this wide.
fn page(at: usize, count: usize, w: u32) -> Shown {
    Shown { at, count, picture: sheet(w, w * 3 / 2).shot(), own: (400.0, 600.0), most: false }
}

#[test]
fn turning_pages() {
    let mut book = Book::new(None);
    let empty = sheet(20, 20);
    assert!(book.is_empty() && book.is_new() && book.turn(1).is_none() && book.sharper(3.0).is_none());
    let (mut now, wide) = book.show(page(0, 3, 400), 1.0, &empty, 0).unwrap();
    assert_eq!((book.wanted(), book.count(), wide, now.whole()), (0, 3, 0, (400, 600)));
    // It's 500 wide on the screen now. The next pages take that over, also if this one gets cropped first.
    let mut wide = 500;
    book.begin(wide);
    let mut cropped = Book::new(None);
    cropped.show(page(0, 3, 400), 1.0, &empty, 0);
    cropped.begin(500);
    now.set_crop(Crop { x: 0, y: 0, w: 100, h: 600 });
    cropped.turn(1);
    assert_eq!(cropped.show(page(1, 3, 400), 1.0, &now, 90).unwrap().1, 500);
    now.set_crop(Crop::whole(now.whole()));
    assert_eq!((book.turn(-1), book.turn(1), book.turn(1), book.turn(1)), (None, Some(1), Some(2), None));
    // The one in between came too late, and nobody waits for it anymore.
    assert!(book.show(page(1, 3, 400), 1.0, &now, wide).is_none());
    (now, wide) = book.show(page(2, 3, 400), 1.0, &now, wide).unwrap();
    assert_eq!((book.wanted(), wide, now.is_changed()), (2, 500, false));
    // Cropped, drawn on, and larger.
    now.set_crop(Crop { x: 100, y: 60, w: 200, h: 300 });
    now.pen_down(Pen::RED, 6.0, (150.0, 100.0));
    now.pen_up();
    assert_eq!(book.turn(-1), Some(1));
    (now, wide) = book.show(page(1, 3, 400), 1.0, &now, 640).unwrap();
    assert_eq!((wide, now.is_changed()), (500, false), "a part of one page says nothing about the others");
    // Only drawn on, so it's as wide as all others.
    now.pen_down(Pen::RED, 6.0, (50.0, 50.0));
    now.pen_up();
    assert_eq!(book.turn(-1), Some(0));
    (now, wide) = book.show(page(0, 3, 400), 1.0, &now, 450).unwrap();
    assert_eq!((wide, now.is_changed()), (450, false));
    assert_eq!(book.turn(1), Some(1));
    (now, wide) = book.show(page(1, 3, 400), 1.0, &now, 450).unwrap();
    assert!(wide == 450 && now.can_undo() && !now.is_cropped());
    // The last one is still cropped, with its line in the same place.
    assert_eq!(book.turn(1), Some(2));
    (now, wide) = book.show(page(2, 3, 400), 1.0, &now, wide).unwrap();
    assert_eq!((wide, now.crop()), (640, Crop { x: 100, y: 60, w: 200, h: 300 }));
    let red = |s: &Sheet, x: u32, y: u32| s.looks().as_slice()[(y * s.looks().width() + x) as usize].g < 80;
    assert!(red(&now, 50, 40) && !red(&now, 150, 40));

    // It's more than three times its own size, so it's made again, and looks the same.
    assert_eq!((book.sharper(1.0), book.sharper(1.02), book.sharper(3.2)), (None, None, Some(3.2)));
    (now, wide) = book.show(page(2, 3, 1280), 3.2, &now, wide).unwrap();
    assert_eq!((wide, now.crop()), (640, Crop { x: 320, y: 192, w: 640, h: 960 }));
    assert!(red(&now, 160, 128) && !red(&now, 480, 128));
    assert_eq!((book.sharper(1.0), book.sharper(1.5)), (None, Some(3.2 * 1.5)));
    // The next one was asked for, but then someone draws on this one.
    assert_eq!((book.turns(), book.turn(-1), book.turns(), book.sharper(1.5)), (false, Some(1), true, None));
    book.stay();
    assert!(book.show(page(1, 3, 400), 1.0, &now, wide).is_none() && book.wanted() == 2);
    // This is the best that there is.
    (now, _) = book.show(Shown { most: true, ..page(2, 3, 1600) }, 4.0, &now, wide).unwrap();
    assert!(book.sharper(2.0).is_none() && now.crop().w == 800);
    // The file has fewer pages now.
    assert_eq!(book.turn(-1), Some(1));
    (now, _) = book.show(page(0, 1, 400), 1.0, &now, wide).unwrap();
    assert!(book.count() == 1 && book.wanted() == 0 && book.turn(1).is_none() && !now.is_changed());
}

#[test]
fn how_large_a_page_is_at_first() {
    let first = |w: u32, h: u32, own: (f32, f32), is_picture: bool| {
        let page = Shown { at: 0, count: 1, picture: Pixels::new(w, h), own, most: false };
        first_width(&page, is_picture, (1920.0, 1160.0), 1.25) as i32
    };
    // A page of a letter gets as high as three quarters of the screen, and a receipt stays small.
    assert_eq!(first(820, 1160, (794.0, 1123.0), false), 615);
    assert_eq!(first(696, 1160, (288.0, 480.0), false), 360);
    // Slides are wide.
    assert_eq!(first(1920, 1080, (1280.0, 720.0), false), 1440);
    // A photo gets half of it, and a small picture is as large as it is.
    assert_eq!(first(1547, 1160, (4000.0, 3000.0), true), 773);
    assert_eq!(first(300, 200, (300.0, 200.0), true), 300);
    assert_eq!(first(1, 1, (1.0, 1.0), true), 1);
}

#[test]
fn a_text_on_paper() {
    let l = Laptop::new();
    let new = |text: &str| Note::new(text, || VIEWS.take().unwrap());
    let size = |note: &Note, zoom| {
        let page = note.draw(0, zoom);
        (page.width(), page.height())
    };
    assert!(new("").is_none() && new(" \n\t\n").is_none());
    let note = new("Room 204").unwrap();
    assert_eq!((note.count(), size(&note, 1.0), size(&note, 2.0)), (1, (150, 50), (300, 100)));
    // Black letters on light paper, and nothing outside of the text.
    let page = note.draw(0, 1.0);
    let dark = |x: u32, y: u32| page.as_slice()[(y * 150 + x) as usize].r < 90;
    let any = |xs: std::ops::Range<u32>, ys: std::ops::Range<u32>| {
        ys.clone().any(|y| xs.clone().any(|x| dark(x, y)))
    };
    assert!(any(18..90, 14..36) && !any(0..18, 0..50) && !any(100..150, 0..50) && !any(0..150, 0..14));
    // A few lines are one page. More of them are pages that all have the same size.
    assert_eq!((new("a\n").unwrap().count(), new(&"a\n".repeat(22)).unwrap().count()), (1, 1));
    let long = new(&"a line\n".repeat(41)).unwrap();
    assert_eq!((long.count(), size(&long, 1.0)), (3, (150, 20 * 22 + 28)));
    let last = long.draw(2, 1.0);
    assert_eq!((last.width(), last.height()), (150, 468));
    assert!(last.as_bytes() != long.draw(0, 1.0).as_bytes() && long.draw(9, 1.0).width() == 150);
    // Long lines are broken, and a long text gets wider paper.
    let words = "Bring an ID and the list of rooms. ";
    assert!((250..=300).contains(&size(&new(&words.repeat(4)).unwrap(), 1.0).0));
    assert!((330..=380).contains(&size(&new(&words.repeat(40)).unwrap(), 1.0).0));
    drop(l);
}

#[test]
fn names_of_pins() {
    for (typed, name) in [
        ("Lunch place", Some("Lunch place")),
        ("  two \t words\nand a line ", Some("two words and a line")),
        ("", None),
        ("  \n ", None),
        ("\u{7}\u{0}", None),
        ("Quote: \"A/B\"?", Some("Quote: \"A/B\"?")), // fine on the screen, and its file gets another name
        ("Ñoño 🐱", Some("Ñoño 🐱")),
    ] {
        assert_eq!(tidy_name(typed).as_deref(), name, "{typed:?}");
    }
    let long = tidy_name(&"lunch ".repeat(40)).unwrap();
    assert!(long.chars().count() <= 80 && !long.ends_with(' '));
}

#[test]
fn something_is_due_during_a_snap() {
    let l = Laptop::new();
    l.ui.invoke_open();
    l.add("submit form 3pm");
    l.ui.invoke_fold();
    l.ui.set_mode(Mode::Aim);
    l.clock("2026-12-24 15:00");
    assert_eq!((l.ui.get_mode(), l.sounds.get()), (Mode::Aim, 1));
    l.snap("Quiz every friday 10am");
    assert_eq!(l.found(), "Quiz | Every Fri, 10:00 AM");
    l.ui.global::<Snap>().invoke_remind();
    assert_eq!(l.said(), "Quiz | Tomorrow, 10 AM");
    l.away();
    l.wait(5200);
    assert_eq!((l.ui.get_mode(), l.ui.global::<Card>().get_name().as_str()), (Mode::Due, "Submit form"));
    // Nobody touches the card of a snap for a minute.
    l.ui.global::<Card>().invoke_done();
    l.snap("Total: P1,250.00");
    l.away();
    l.wait(61_000);
    assert_eq!((l.ui.get_mode(), l.names().len()), (Mode::Rest, 1));
    assert_eq!(l.pill(), "Total: P1,250.00 | Your snap");
}

#[test]
fn settings_and_waking_up() {
    let l = Laptop::new();
    let s = l.ui.global::<Settings>();
    s.invoke_set_look(2);
    s.invoke_set_sound(0);
    s.invoke_set_start(false);
    assert!(l.ui.global::<Look>().get_dark() && s.get_sound() == 0 && !s.get_start() && s.get_look() == 2);
    assert_eq!(l.desk.next_wake().map(|m| m.to_string()).as_deref(), Some("2026-12-25 00:00"));
    assert_eq!(l.desk.next_wake(), None); // nothing changed since
    l.ui.invoke_open();
    l.add("dentist 5pm");
    assert_eq!(l.desk.next_wake().map(|m| m.to_string()).as_deref(), Some("2026-12-24 16:50"));
    l.ui.invoke_fold();
    l.away();
    l.wait(1000);
    assert_eq!(l.ui.get_mode(), Mode::Nap);
    // The laptop slept through the ten minutes, and woke up a little later.
    l.clock("2026-12-24 16:52");
    assert_eq!((l.ui.get_mode(), l.pill().as_str()), (Mode::Rest, "Dentist | in 8 min"));
    l.clock("2026-12-24 17:00");
    assert_eq!((l.ui.get_mode(), l.sounds.get()), (Mode::Due, 0)); // the sound is off
}

/// The banner: the name, and what is below it. Empty if it isn't there.
fn banner(l: &Laptop) -> String {
    let card = l.ui.global::<Card>();
    let said = card.get_banner_said();
    let line = if said.is_empty() { card.get_banner_line() } else { said };
    if card.get_banner() { format!("{} | {line}", card.get_banner_name()) } else { String::new() }
}

/// Clicks on the banner. `from_right` is counted from its right side.
fn on_banner(l: &Laptop, from_right: f32) {
    let below = l.ui.get_canvas_h() - l.ui.get_goal_top() - 120.0 + 8.0 + 28.0;
    l.click(l.ui.get_goal_w() - from_right, below);
}
const DONE: f32 = 40.0;
const SNOOZE: f32 = 120.0;
const UNDO: f32 = 38.0;

#[test]
fn something_is_due_while_typing_a_snippet() {
    let l = Laptop::new();
    let s = l.ui.global::<Snippets>();
    l.ui.invoke_open();
    l.add("submit form 3pm");
    l.add("call Leo 3pm");
    l.tool(2);
    l.add("Meeting");
    l.wait(400);
    l.write("Meeting link");
    assert_eq!(
        (l.ui.get_mode(), s.get_text().as_str(), banner(&l).as_str()),
        (Mode::Snippet, "Meeting link", "")
    );
    // It shows right away, with a sound. Typing goes on, and nothing moves.
    l.clock("2026-12-24 15:00");
    assert_eq!((l.ui.get_mode(), l.sounds.get()), (Mode::Snippet, 1));
    assert_eq!(banner(&l), "Submit form | Due now, 3:00 PM, and 1 more");
    l.write(" for Monday");
    assert_eq!(s.get_text(), "Meeting link for Monday");
    // Snooze says when it comes back, and it can be undone.
    on_banner(&l, SNOOZE);
    assert_eq!((banner(&l).as_str(), l.ui.get_mode()), ("Submit form | Again at 3:10 PM", Mode::Snippet));
    on_banner(&l, UNDO);
    assert_eq!(banner(&l), "Submit form | Due now, 3:00 PM, and 1 more");
    on_banner(&l, SNOOZE);
    // The next one comes after a few seconds.
    l.wait(5000);
    assert_eq!(banner(&l), "Call Leo | Due now, 3:00 PM");
    on_banner(&l, DONE);
    assert_eq!(banner(&l), "Call Leo | Done");
    l.wait(5000);
    assert_eq!(banner(&l), "");
    assert_eq!(l.names(), ["Submit form"]);
    // The text is still there, and so is the keyboard.
    l.write("!");
    assert_eq!((l.ui.get_mode(), s.get_text().as_str()), (Mode::Snippet, "Meeting link for Monday!"));
    // Nobody answers this time. When TaDock is closed, the large card comes up.
    l.clock("2026-12-24 15:10");
    assert_eq!((banner(&l).as_str(), l.sounds.get()), ("Submit form | Due now, 3:10 PM", 2));
    l.clock("2026-12-24 15:14");
    l.ui.invoke_look_again();
    assert_eq!(banner(&l), "Submit form | Missed, 3:10 PM");
    l.ui.invoke_fold();
    l.wait(400);
    assert_eq!((l.ui.get_mode(), banner(&l).as_str()), (Mode::Due, ""));
    assert_eq!(l.ui.global::<Card>().get_name(), "Submit form");
}

#[test]
fn a_banner_on_every_screen() {
    let l = Laptop::new();
    let r = l.ui.global::<Reminders>();
    l.ui.invoke_open();
    l.add("drink water every day 3pm");
    l.add("team lunch 4pm");
    l.add_snippet("Address", "12 Mabini St.");
    l.clock("2026-12-24 15:00");
    let due = "Drink water | Due now, 3:00 PM";
    let all = [
        Mode::Open,
        Mode::History,
        Mode::Settings,
        Mode::Notices,
        Mode::Tour,
        Mode::Snippets,
        Mode::Snippet,
        Mode::Case,
        Mode::Convert,
        Mode::Shelf,
        Mode::Text,
        Mode::Making,
        Mode::Made,
        Mode::Problem,
        Mode::Missed,
    ];
    for mode in all {
        l.ui.set_mode(mode);
        l.wait(400);
        assert_eq!(banner(&l), due, "{mode:?}");
        // Also on a small screen, every button of it can be reached.
        l.ui.set_screen_h(560.0);
        l.wait(400);
        l.ui.set_screen_h(800.0);
    }
    // Another reminder is open, and a snap was just taken.
    r.invoke_change(2, true);
    l.wait(400);
    assert_eq!((l.ui.get_mode(), banner(&l).as_str()), (Mode::Edit, due));
    l.ui.invoke_escaped();
    l.wait(400);
    // The one that is due is open itself, so there's nothing to say.
    r.invoke_change(1, true);
    l.wait(400);
    assert_eq!((l.ui.get_mode(), banner(&l).as_str()), (Mode::Edit, ""));
    l.ui.invoke_escaped();
    l.wait(400);
    l.snap("Quiz every friday 10am");
    assert_eq!(banner(&l), due);
    // The card of the snap doesn't close while the mouse is on the banner.
    l.point(100.0, 122.0 + 30.0);
    l.wait(70_000);
    assert_eq!(l.ui.get_mode(), Mode::Snapped);
    on_banner(&l, DONE);
    assert_eq!(banner(&l), "Drink water | Next: Tomorrow, 3 PM");
    // Ticked in the list instead.
    l.ui.global::<Snap>().invoke_remove();
    l.ui.invoke_open();
    l.clock("2026-12-24 16:00");
    assert_eq!(banner(&l), "Team lunch | Due now, 4:00 PM");
    r.invoke_tick(2);
    l.wait(400);
    assert_eq!(banner(&l), "");
}

#[test]
fn missed_ones_show_on_an_open_panel() {
    let l = Laptop::new();
    l.ui.invoke_open();
    l.add("water the plants 3pm");
    l.add("sign the timesheet 4pm");
    // A snippet was left open, and the laptop slept.
    l.ui.global::<Snippets>().invoke_add();
    l.wait(400);
    l.ui.set_aside(true);
    l.clock("2026-12-24 18:00");
    assert_eq!((l.ui.get_mode(), l.sounds.get()), (Mode::Snippet, 0));
    assert_eq!(banner(&l), "Water the plants | Missed, 3:00 PM, and 1 more");
    on_banner(&l, DONE);
    l.wait(5200);
    assert_eq!(banner(&l), "Sign the timesheet | Missed, 4:00 PM");
    l.ui.invoke_fold();
    l.wait(400);
    assert_eq!((l.ui.get_mode(), l.ui.global::<Card>().get_missed().as_str()), (Mode::Missed, "1 missed"));
}

#[test]
fn choosing_a_sound() {
    let l = Laptop::new();
    let s = l.ui.global::<Settings>();
    assert_eq!((s.get_sound(), s.get_volume(), s.get_sound_line().as_str()), (1, 100, "Windows sound"));
    l.ui.set_mode(Mode::Settings);
    l.wait(400);
    l.click(200.0, tools_row(0));
    assert_eq!(l.ui.get_mode(), Mode::Notices);
    // A click plays it, so nobody has to wait for a reminder to know how it sounds.
    let pick = |i: i32| l.click(12.0 + 8.0 + 32.0 + 64.0 * i as f32, 52.0 + 42.0);
    for (i, sound) in [(2, Sound::Chime), (3, Sound::Bell), (4, Sound::Meow), (1, Sound::Windows)] {
        pick(i);
        assert_eq!((s.get_sound(), l.played.get()), (i, Some((sound, 100))));
    }
    assert_eq!(l.sounds.get(), 4);
    // The volume plays when the mouse lets go.
    pick(4);
    let at = |part: f32| l.point(12.0 + 110.0 + 8.0 + 210.0 * part, 52.0 + 60.0 + 18.0);
    let button = PointerEventButton::Left;
    l.view.dispatch_event(WindowEvent::PointerPressed { position: at(0.9), button });
    for part in [0.7, 0.5, 0.41] {
        l.view.dispatch_event(WindowEvent::PointerMoved { position: at(part) });
    }
    assert_eq!((s.get_volume(), l.sounds.get()), (40, 5));
    l.view.dispatch_event(WindowEvent::PointerReleased { position: at(0.41), button });
    l.wait(100);
    assert_eq!((l.sounds.get(), l.played.get()), (6, Some((Sound::Meow, 40))));
    assert_eq!(s.get_sound_line(), "Meow, 40%");
    // Past the end is the end, and no volume is no sound.
    l.click(12.0 + 110.0 + 1.0, 52.0 + 60.0 + 18.0);
    assert_eq!((s.get_volume(), s.get_sound_line().as_str(), l.sounds.get()), (0, "No sound", 6));
    l.click(12.0 + 110.0 + 225.0, 52.0 + 60.0 + 18.0);
    assert_eq!((s.get_volume(), l.sounds.get()), (100, 7));
    // Off.
    pick(0);
    assert_eq!((s.get_sound(), s.get_sound_line().as_str(), l.sounds.get()), (0, "No sound", 7));
    l.click(12.0 + 110.0 + 100.0, 52.0 + 60.0 + 18.0);
    assert_eq!((s.get_volume(), l.sounds.get()), (100, 7));

    // The user's own needs a file. The panel makes room for the window to pick one.
    pick(5);
    assert_eq!((asked(&l).as_str(), s.get_sound(), l.ui.get_small()), ("choose a sound", 0, true));
    l.desk.chosen(Wish::Sound, &[]); // changed their mind
    l.wait(400);
    assert_eq!((l.ui.get_mode(), s.get_sound()), (Mode::Notices, 0));
    l.click(370.0, 52.0 + 96.0 + 18.0);
    l.desk.chosen(Wish::Sound, &["/home/ana/notes.docx".into()]);
    l.wait(400);
    assert_eq!((l.ui.get_mode(), s.get_sound()), (Mode::Notices, 0));
    assert_eq!(s.get_sound_note(), "Windows can’t play that one");
    l.click(370.0, 52.0 + 96.0 + 18.0);
    l.desk.chosen(Wish::Sound, &["/home/ana/silence.wav".into(), reminders::PLAYS.into()]);
    l.wait(400);
    assert_eq!((s.get_sound(), s.get_sound_note().as_str()), (0, "There’s nothing to hear in it"));
    l.click(370.0, 52.0 + 96.0 + 18.0);
    l.desk.chosen(Wish::Sound, &["/home/ana/doorbell.mp3".into(), own(30_000, 1_000, 6_000).into()]);
    l.wait(400);
    assert_eq!((s.get_sound(), s.get_own_sound().as_str()), (5, "doorbell.mp3"));
    assert_eq!((s.get_sound_note().as_str(), l.played.get()), ("", Some((Sound::Mine, 100))));
    // It's still there after another one was picked.
    l.asked.take();
    pick(2);
    pick(5);
    assert_eq!((s.get_sound(), s.get_sound_line().as_str(), asked(&l).as_str()), (5, "My own", ""));

    // Try it: a banner, and the sound.
    l.click(390.0, 28.0);
    assert_eq!((banner(&l).as_str(), l.sounds.get()), ("Just a test | Due now, 2:15 PM", 11));
    on_banner(&l, DONE);
    assert_eq!(banner(&l), "");
    l.click(390.0, 28.0);
    l.wait(8000);
    assert_eq!(banner(&l), "");
    // Escape goes back to the settings.
    l.desk_escape();
    assert_eq!(l.ui.get_mode(), Mode::Settings);
}

/// What the second copy says about a sound file, in milliseconds.
fn own(long: u32, from: u32, to: u32) -> String {
    let bars = (0..BARS as u32).map(|i| i * 7 % 36).collect();
    reminders::PLAYS.to_string() + &Own { long, part: Part { from, to }, bars }.to_string()
}

#[test]
fn the_part_of_a_sound_that_plays() {
    let l = Laptop::new();
    let s = l.ui.global::<Settings>();
    let (file, other) = ("/home/ana/song.mp3", "/home/ana/other.mp3");
    let chosen = |wish, file: &str, line: String| l.desk.chosen(wish, &[file.into(), line.into()]);
    l.ui.set_mode(Mode::Notices);
    l.wait(400);
    let low = l.ui.get_canvas_h();
    chosen(Wish::Sound, file, own(93_000, 0, 5_000));
    l.wait(400);
    assert_eq!((s.get_part_line().as_str(), s.get_wave().row_count()), ("The first 5 s", BARS));
    assert!(l.ui.get_canvas_h() > low + 80.0, "there's room for it");
    let sounds = l.sounds.get();

    // Every bar is a second here, and four pixels wide.
    let at = |second: f32| l.point(12.0 + 14.0 + 4.0 * second, 52.0 + 132.0 + 36.0 + 20.0);
    let button = PointerEventButton::Left;
    let press = |second| l.view.dispatch_event(WindowEvent::PointerPressed { position: at(second), button });
    let go = |second| l.view.dispatch_event(WindowEvent::PointerMoved { position: at(second) });
    let let_go = |second| {
        l.view.dispatch_event(WindowEvent::PointerReleased { position: at(second), button });
        l.wait(50);
    };
    // Its end, on the white handle.
    press(6.0);
    go(9.0);
    assert_eq!(s.get_part_line(), "The first 8 s");
    go(12.0);
    assert_eq!((s.get_part_line().as_str(), asked(&l).as_str()), ("The first 11 s", ""));
    let_go(12.0);
    assert_eq!((asked(&l), l.sounds.get()), ("0 to 11000 of /home/ana/song.mp3".into(), sounds));
    // It plays once it's kept.
    chosen(Wish::Part, file, own(93_000, 0, 11_000));
    assert_eq!((l.sounds.get(), l.played.get()), (sounds + 1, Some((Sound::Mine, 100))));
    // Its start, and past fifteen seconds the end comes along.
    press(-1.0);
    go(29.0);
    assert_eq!(s.get_part_line(), "0.3 s, from 0:30");
    go(19.0);
    assert_eq!(s.get_part_line(), "10.3 s, from 0:20");
    go(4.0);
    assert_eq!(s.get_part_line(), "15 s, from 0:05");
    // Let go, and pulled again before that part is there: only the last one is kept after it.
    l.asked.take();
    let_go(4.0);
    press(10.0);
    go(30.0);
    let_go(30.0);
    press(30.0);
    go(50.0);
    let_go(50.0);
    assert_eq!(
        (s.get_part_line().as_str(), asked(&l).as_str()),
        ("15 s, from 0:45", "5000 to 20000 of /home/ana/song.mp3")
    );
    l.asked.take();
    chosen(Wish::Part, file, own(93_000, 5_000, 20_000));
    assert_eq!(
        (s.get_part_line().as_str(), asked(&l).as_str()),
        ("15 s, from 0:45", "45000 to 60000 of /home/ana/song.mp3")
    );
    assert_eq!(l.sounds.get(), sounds + 1);
    chosen(Wish::Part, file, own(93_000, 45_000, 60_000));
    assert_eq!(l.sounds.get(), sounds + 2);
    // A click beside it jumps there. Past the end is the end.
    l.asked.take();
    press(10.0);
    let_go(10.0);
    assert_eq!(
        (s.get_part_line().as_str(), asked(&l).as_str()),
        ("15 s, from 0:02", "2500 to 17500 of /home/ana/song.mp3")
    );
    chosen(Wish::Part, file, own(93_000, 2_500, 17_500));
    press(10.0);
    go(500.0);
    assert_eq!(s.get_part_line(), "15 s, from 1:18");
    go(10.0);
    let_go(10.0);
    assert_eq!((s.get_part_line().as_str(), l.sounds.get()), ("15 s, from 0:02", sounds + 4)); // the same one, so it only plays
    // The wheel is for a tenth of a second.
    l.asked.take();
    let wheel = |delta_y| {
        l.view.dispatch_event(WindowEvent::PointerScrolled { position: at(10.0), delta_x: 0.0, delta_y })
    };
    wheel(60.0);
    assert_eq!(asked(&l), "2600 to 17600 of /home/ana/song.mp3");
    wheel(60.0);
    wheel(-60.0);
    wheel(60.0);
    chosen(Wish::Part, file, own(93_000, 2_600, 17_600));
    assert_eq!(asked(&l).lines().last(), Some("2700 to 17700 of /home/ana/song.mp3"));

    // Another file is picked meanwhile. The part of the old one came later, and took its place.
    chosen(Wish::Sound, other, own(3_000, 0, 3_000));
    l.asked.take();
    chosen(Wish::Part, file, own(93_000, 2_700, 17_700));
    assert_eq!(
        (s.get_part_line().as_str(), asked(&l).as_str()),
        ("All of it, 3 s", "0 to 3000 of /home/ana/other.mp3")
    );
    chosen(Wish::Part, other, own(3_000, 0, 3_000));
    assert_eq!(s.get_part_line(), "All of it, 3 s");
    // The file is damaged now. The old part stays.
    press(50.0);
    let_go(50.0);
    l.desk.chosen(Wish::Part, &[other.into()]);
    assert_eq!(s.get_part_line(), "All of it, 3 s");

    // Only the user's own sound has parts.
    l.click(12.0 + 8.0 + 32.0 + 64.0 * 2.0, 52.0 + 42.0);
    l.wait(400);
    assert_eq!((s.get_sound(), l.ui.get_canvas_h()), (2, low));
    // A file that was moved away still plays, but another part can't be picked.
    chosen(Wish::Sound, "/home/ana/lost.mp3", own(93_000, 0, 5_000));
    l.wait(400);
    assert_eq!((s.get_part_line().as_str(), s.get_part_off()), ("The file isn’t there anymore", true));
    l.asked.take();
    press(3.0);
    go(30.0);
    let_go(30.0);
    assert_eq!((asked(&l).as_str(), s.get_part_from()), ("", 0.0));
}

#[test]
fn heads_up_and_ringing_again() {
    let l = Laptop::new();
    let s = l.ui.global::<Settings>();
    let next = || l.desk.next_wake().map(|m| m.to_string()[11..].to_string()).unwrap_or_default();
    let pill = || if l.ui.get_mode() == Mode::Rest { l.pill() } else { String::new() };
    l.ui.invoke_open();
    l.add("submit form 3pm");
    l.ui.set_mode(Mode::Notices);
    l.wait(400);
    // How long before: 30 minutes, then none, then 5.
    let ahead = |i: i32| l.click(180.0 + 28.0 + 56.0 * i as f32, 190.0 + 24.0 + 18.0);
    ahead(3);
    assert_eq!((s.get_heads_up(), next().as_str()), (3, "14:30"));
    ahead(0);
    assert_eq!((s.get_heads_up(), next().as_str()), (0, "15:00"));
    ahead(1);
    assert_eq!((s.get_heads_up(), next().as_str()), (1, "14:55"));
    let again = |i: i32| l.click(236.0 + 28.0 + 56.0 * i as f32, 190.0 + 60.0 + 18.0);
    again(2);
    assert_eq!(s.get_again(), 2);
    l.ui.invoke_fold();
    l.away();
    l.wait(1000);
    l.clock("2026-12-24 14:50");
    assert_eq!(pill(), "");
    l.clock("2026-12-24 14:55");
    assert_eq!(pill(), "Submit form | in 5 min");
    l.wait(10_000);
    // Nobody answers. It rings again after 15 minutes, four times at most.
    let mut rings = 0;
    for time in ["15:00", "15:15", "15:30", "15:45", "16:00"] {
        assert_eq!(next(), time);
        l.clock(&format!("2026-12-24 {time}"));
        l.desk.check("While your laptop was off"); // looking twice doesn't ring twice
        rings += 1;
        assert_eq!((l.ui.get_mode(), l.sounds.get()), (Mode::Due, rings));
        l.ui.global::<Card>().invoke_later();
        l.away();
        l.wait(2000);
        assert_eq!(l.ui.get_mode(), Mode::Rest);
    }
    assert_eq!(next(), "00:00");
    // Once it's answered, it's quiet.
    let l = Laptop::new();
    l.ui.global::<Settings>().invoke_set_again(1);
    l.ui.invoke_open();
    l.add("submit form 3pm");
    l.clock("2026-12-24 15:00");
    l.clock("2026-12-24 15:05");
    assert_eq!((l.sounds.get(), banner(&l).as_str()), (2, "Submit form | Missed, 3:00 PM"));
    on_banner(&l, SNOOZE);
    l.wait(5000);
    l.clock("2026-12-24 15:10");
    assert_eq!((l.sounds.get(), banner(&l).as_str()), (2, ""));
    l.clock("2026-12-24 15:15");
    assert_eq!((l.sounds.get(), banner(&l).as_str()), (3, "Submit form | Due now, 3:15 PM"));
}

#[test]
fn where_new_files_go() {
    let l = Laptop::new();
    let (c, s) = (l.ui.global::<Convert>(), l.ui.global::<Saving>());
    let folders = || -> Vec<String> {
        let line = |f: Folder| format!("{}{} | {}", if f.picked { "* " } else { "" }, f.name, f.line);
        s.get_folders().iter().map(line).collect()
    };
    let row = |i: u32| l.click(150.0, 54.0 + 24.0 + 48.0 * i as f32);
    let another = || l.click(200.0, l.ui.get_canvas_h() - 48.0 - 56.0 - 30.0);
    let save_in = || l.click(200.0, 102.0 + 16.0);
    let choose = |file: &str| {
        l.desk.chosen(Wish::Convert, &[file.into()]);
        l.wait(400);
    };
    choose("/home/ana/Report.docx");
    assert_eq!((l.ui.get_mode(), s.get_picked().as_str()), (Mode::Convert, "Same folder"));
    // The row under the button opens the page. One click there, and it goes back.
    save_in();
    assert_eq!(l.ui.get_mode(), Mode::Saving);
    assert_eq!(folders(), ["* Same folder | Next to the original", "Downloads | /downloads"]);
    row(1);
    assert_eq!((l.ui.get_mode(), s.get_picked().as_str()), (Mode::Convert, "Downloads"));
    l.convert();
    assert_eq!(asked(&l), "1: /home/ana/Report.docx to pdf, in /downloads");
    l.desk.converted(1, News::Made { path: "/downloads/Report.pdf".into(), count: 1, beside: false });
    l.wait(1000);
    assert_eq!((l.ui.get_mode(), c.get_where().as_str()), (Mode::Made, "In your Downloads"));
    c.invoke_close();
    // A folder of the user's own. The panel makes room for the window to pick it.
    choose("/home/ana/Minutes.pdf");
    save_in();
    another();
    assert_eq!((asked(&l).as_str(), l.ui.get_small()), ("choose a folder", true));
    l.desk.chosen(Wish::Folder, &[]); // changed their mind
    l.wait(400);
    assert_eq!((l.ui.get_mode(), s.get_picked().as_str()), (Mode::Saving, "Downloads"));
    another();
    l.desk.chosen(Wish::Folder, &["/work/Reports".into()]);
    l.wait(400);
    // Back at the file, which is still there.
    assert_eq!((l.ui.get_mode(), c.get_name().as_str()), (Mode::Convert, "Minutes.pdf"));
    assert_eq!(s.get_picked(), "Reports");
    l.convert();
    assert_eq!(asked(&l), "2: /home/ana/Minutes.pdf to docx, in /work/Reports");
    let pages = News::Made { path: "/work/Reports/Minutes pages".into(), count: 3, beside: false };
    l.desk.converted(2, pages);
    l.wait(1000);
    assert_eq!(c.get_where(), "3 pictures, in Reports");
    c.invoke_close();
    l.wait(1000);

    // The same page from the settings, and back there.
    l.ui.set_mode(Mode::Settings);
    l.wait(400);
    let from_settings = || l.click(200.0, tools_row(2));
    from_settings();
    assert_eq!(l.ui.get_mode(), Mode::Saving);
    l.desk_escape();
    assert_eq!(l.ui.get_mode(), Mode::Settings);
    // The last three folders stay in the list, the newest first. Downloads is there already.
    for folder in ["/work/School", "/usb/lost", "/work/School", "/work/Photos", "/downloads"] {
        from_settings();
        another();
        l.desk.chosen(Wish::Folder, &[folder.into()]);
        l.wait(400);
        assert_eq!(l.ui.get_mode(), Mode::Settings);
    }
    from_settings();
    assert_eq!(
        folders(),
        [
            "Same folder | Next to the original",
            "* Downloads | /downloads",
            "Photos | /work/Photos",
            "School | /work/School",
            "lost | It isn’t there right now",
        ]
    );
    row(3);
    assert_eq!((l.ui.get_mode(), s.get_picked().as_str()), (Mode::Settings, "School"));

    // A text goes there, too.
    let shelf = l.ui.global::<Shelf>();
    l.desk.dropped(&Load::Text("Good day!\n\nThe notes".into()), 320.0, 50.0);
    l.away();
    l.wait(6000);
    l.ui.invoke_open();
    l.wait(400);
    l.tool(4);
    l.click_row(0, OPEN);
    assert_eq!(l.ui.get_mode(), Mode::Text);
    shelf.invoke_save_text();
    l.wait(400);
    assert_eq!((l.ui.get_mode(), c.get_where().as_str()), (Mode::Made, "In School"));
    c.invoke_close();
    // Next to the original doesn't work for a text, because it has none.
    l.ui.set_mode(Mode::Settings);
    l.wait(400);
    from_settings();
    row(0);
    l.ui.invoke_open();
    l.wait(400);
    l.tool(4);
    l.click_row(0, OPEN);
    shelf.invoke_save_text();
    l.wait(400);
    assert_eq!((s.get_picked().as_str(), c.get_where().as_str()), ("Same folder", "In your Downloads"));
}

#[test]
fn a_folder_for_a_text() {
    let l = Laptop::new();
    let (s, shelf) = (l.ui.global::<Saving>(), l.ui.global::<Shelf>());
    let folders = || -> Vec<String> {
        s.get_folders().iter().map(|f| format!("{}{}", if f.picked { "* " } else { "" }, f.name)).collect()
    };
    let save_in = || l.click(200.0, l.ui.get_canvas_h() - 48.0 - 56.0 - 26.0);
    let another = || l.click(200.0, l.ui.get_canvas_h() - 48.0 - 56.0 - 30.0);
    let row = |i: u32| l.click(150.0, 54.0 + 24.0 + 48.0 * i as f32);
    l.desk.dropped(&Load::Text("Good day!".into()), 320.0, 50.0);
    l.away();
    l.wait(6000);
    l.ui.invoke_open();
    l.wait(400);
    l.tool(4);
    l.click_row(0, OPEN);
    // Without a folder of the user's own, a text goes to Downloads. "Same folder" makes no sense for it.
    assert_eq!((s.get_picked().as_str(), s.get_for_text().as_str()), ("Same folder", "Downloads"));
    l.write(" See you");
    save_in();
    assert_eq!((l.ui.get_mode(), folders()), (Mode::Saving, vec!["* Downloads".to_string()]));
    // Back to the text, with what was typed.
    l.desk_escape();
    assert_eq!((l.ui.get_mode(), shelf.get_text().as_str()), (Mode::Text, "Good day! See you"));
    // A new folder, made in the window of Windows. The panel is closed while that is open.
    l.write(" at 3");
    save_in();
    another();
    assert_eq!((asked(&l).as_str(), l.ui.get_small()), ("choose a folder", true));
    l.desk.chosen(Wish::Folder, &[]); // changed their mind
    l.wait(400);
    assert_eq!(l.ui.get_mode(), Mode::Saving);
    another();
    l.desk.chosen(Wish::Folder, &["/work/Letters".into()]);
    l.wait(400);
    assert_eq!((l.ui.get_mode(), shelf.get_text().as_str()), (Mode::Text, "Good day! See you at 3"));
    assert_eq!(s.get_for_text(), "Letters");
    l.write("pm");
    l.click(210.0, s_bottom(&l));
    assert!(asked(&l).ends_with("Good day! See you at 3pm"), "{}", asked(&l));
    let made = l.ui.global::<Convert>();
    assert_eq!((l.ui.get_mode(), made.get_where().as_str()), (Mode::Made, "In Letters"));
    made.invoke_close();
    // One that is there already: one click, and back at the text.
    l.ui.invoke_open();
    l.wait(400);
    l.tool(4);
    l.click_row(0, OPEN);
    save_in();
    assert_eq!(folders(), ["Downloads", "* Letters"]);
    row(0);
    assert_eq!((l.ui.get_mode(), s.get_for_text().as_str()), (Mode::Text, "Downloads"));
    // It's one setting for everything.
    assert_eq!(s.get_picked(), "Downloads");
    // If the text left the shelf in the meantime, the shelf opens instead.
    save_in();
    shelf.invoke_remove(1);
    l.wait(60_000);
    s.invoke_back();
    l.wait(400);
    assert_eq!(l.ui.get_mode(), Mode::Shelf);
}

#[test]
fn a_folder_off_the_list() {
    let l = Laptop::new();
    let s = l.ui.global::<Saving>();
    let folders = || -> Vec<String> {
        s.get_folders().iter().map(|f| format!("{}{}", if f.picked { "* " } else { "" }, f.name)).collect()
    };
    let y = |i: u32| 54.0 + 24.0 + 48.0 * i as f32;
    let off = |i: u32| {
        l.point(150.0, y(i));
        l.click(389.0, y(i));
    };
    let undo = || l.click(385.0, 28.0);
    let start = || {
        l.ui.invoke_open();
        l.wait(400);
        l.ui.set_mode(Mode::Settings);
        l.wait(400);
        s.invoke_open();
        l.wait(400);
    };
    for folder in ["/work/School", "/work/Photos", "/work/Reports"] {
        start();
        s.invoke_choose();
        l.desk.chosen(Wish::Folder, &[folder.into()]);
        l.wait(400);
    }
    start();
    assert_eq!(folders(), ["Same folder", "Downloads", "* Reports", "Photos", "School"]);
    // The first two always stay. A click there picks them, also where the x would be.
    off(1);
    assert_eq!((l.ui.get_mode(), s.get_picked().as_str()), (Mode::Settings, "Downloads"));
    start();
    l.click(150.0, y(2));
    start();
    // One that isn't used: only the list gets shorter.
    let before = l.ui.get_canvas_h();
    off(3);
    l.wait(400);
    assert_eq!((l.ui.get_mode(), s.get_removed()), (Mode::Saving, true));
    assert_eq!(folders(), ["Same folder", "Downloads", "* Reports", "School"]);
    assert_eq!(l.ui.get_canvas_h(), before - 48.0);
    undo();
    l.wait(400);
    assert_eq!(folders(), ["Same folder", "Downloads", "* Reports", "Photos", "School"]);
    assert!(!s.get_removed());
    // The one that new files go to: back to how it was at first. Undo brings that back, too.
    off(2);
    assert_eq!((folders()[0].as_str(), s.get_picked().as_str()), ("* Same folder", "Same folder"));
    undo();
    assert_eq!(s.get_picked(), "Reports");
    // All of them, one after the other. Undo is for the last one, and only while the page is open.
    off(4);
    off(3);
    off(2);
    assert_eq!(folders(), ["* Same folder", "Downloads"]);
    undo();
    assert_eq!(folders(), ["Same folder", "Downloads", "* Reports"]);
    off(2);
    l.desk_escape();
    assert_eq!(l.ui.get_mode(), Mode::Settings);
    s.invoke_open();
    l.wait(400);
    assert_eq!((folders().len(), s.get_removed()), (2, false));
    // A long path loses its middle. Its end says which folder it is.
    s.invoke_choose();
    l.desk.chosen(Wish::Folder, &["/home/ana/Documents/school/2026/second term/papers/drafts".into()]);
    l.wait(400);
    start();
    let line = s.get_folders().row_data(2).unwrap().line;
    assert_eq!(line, "/…/school/2026/second term/papers/drafts");
}

#[test]
fn pulling_something_off_the_shelf() {
    let l = Laptop::new();
    let keep = |load: &Load| {
        l.desk.dropped(load, 320.0, 50.0);
        l.wait(400);
    };
    l.snap("Total: P1,250.00");
    l.ui.global::<Snap>().invoke_keep();
    keep(&Load::Text("Good day!\nThe notes".into()));
    keep(&Load::Link { address: "https://www.example.com/team".into(), name: "Team page".into() });
    keep(&Load::Files(vec!["/home/ana/lost.docx".into()]));
    keep(&Load::Files(vec!["/home/ana/Report.docx".into()]));
    l.away();
    l.wait(6000);
    l.ui.invoke_open();
    l.wait(400);
    l.tool(4);
    l.asked.take();
    l.copied.replace(String::new());
    // Holds the mouse button down here on a row, and moves this far before letting go.
    let pull_at = |x: f32, row: i32, far: f32| -> String {
        let y = 82.0 + 40.0 * row as f32;
        let button = PointerEventButton::Left;
        let position = l.point(x, y);
        l.wait(50);
        l.view.dispatch_event(WindowEvent::PointerPressed { position, button });
        for step in 1..=4 {
            let position = LogicalPosition::new(position.x + far * step as f32 / 4.0, position.y + 2.0);
            l.view.dispatch_event(WindowEvent::PointerMoved { position });
            l.wait(16);
        }
        let position = LogicalPosition::new(position.x + far, position.y + 2.0);
        l.view.dispatch_event(WindowEvent::PointerReleased { position, button });
        l.wait(100);
        l.asked.take().join(", ")
    };
    let pull = |row: i32, far: f32| pull_at(100.0, row, far);
    assert_eq!(l.shelf().len(), 5);
    assert_eq!(pull(0, 60.0), r#"pull Files(["/home/ana/Report.docx"])"#);
    assert_eq!(pull(1, 60.0), "", "it isn't there anymore");
    let link = r#"pull Link { address: "https://www.example.com/team", name: "Team page" }"#;
    assert_eq!(pull(2, 60.0), link);
    assert_eq!(pull(3, -60.0), r#"pull Text("Good day!\nThe notes")"#);
    assert_eq!(pull(4, 60.0), r#"pull Files(["/tadock/shelf/Total P1,250.00.png"])"#);
    // It isn't copied, too, and it stays on the shelf.
    assert_eq!((l.copied.borrow().as_str(), l.shelf().len(), l.ui.get_mode()), ("", 5, Mode::Shelf));
    // The buttons on a row can be pulled, too: the pencil, Open, Remove and Keep. None of them is clicked.
    for x in [225.0, 272.0, 325.0, 385.0] {
        assert_eq!(pull_at(x, 0, 60.0), r#"pull Files(["/home/ana/Report.docx"])"#, "from {x}");
        assert_eq!(pull_at(x, 0, -60.0), r#"pull Files(["/home/ana/Report.docx"])"#, "from {x}");
    }
    let row = l.ui.global::<Shelf>().get_rows().row_data(0).unwrap();
    assert!(!row.renaming && !row.gone && !row.kept);
    assert_eq!((l.shelf().len(), l.ui.get_mode()), (5, Mode::Shelf));
    // A hand that shakes a little still clicks.
    assert_eq!(pull(0, 3.0), "copy /home/ana/Report.docx");
    l.wait(1500);
    // Nobody took it, so the shelf is there again.
    assert!(l.ui.get_small());
    l.desk.nobody_took_it();
    l.wait(400);
    assert_eq!((l.ui.get_mode(), l.shelf().len()), (Mode::Shelf, 5));
}

#[test]
fn hiding_from_screen_sharing() {
    let l = Laptop::new();
    let s = l.ui.global::<Settings>();
    l.ui.set_mode(Mode::Settings);
    l.wait(400);
    let switch = || l.click(390.0, 96.0 + CATS + 24.0 + 90.0);
    assert!(!s.get_hides(), "it would also hide TaDock from screenshots");
    switch();
    assert!(s.get_hides() && s.get_hides_note().is_empty());
    s.invoke_set_look(2); // it's saved: this reads all of them again
    assert!(s.get_hides());
    switch();
    assert!(!s.get_hides());
    // An older Windows would show a black box instead, so it stays off and says why.
    l.new_windows.set(false);
    switch();
    assert_eq!((s.get_hides(), s.get_hides_note().as_str()), (false, "Needs a newer Windows"));
}

#[test]
fn a_card_waits_behind_a_long_video() {
    let l = Laptop::new();
    let card = l.ui.global::<Card>();
    l.ui.invoke_open();
    l.add("submit form 3pm");
    l.ui.invoke_fold();
    l.away();
    l.ui.set_hidden(true);
    l.clock("2026-12-24 15:00");
    l.wait(120_000);
    l.now.set("2026-12-24 15:40".parse().unwrap());
    l.ui.set_hidden(false);
    l.desk.show_cards();
    assert_eq!((l.ui.get_mode(), card.get_line().as_str()), (Mode::Due, "Missed"));
    card.invoke_snooze(10); // from now, not from 3:00
    assert_eq!(l.said(), "Submit form | 3:50 PM");
    card.invoke_undo();
    assert_eq!(l.ui.get_mode(), Mode::Due);
}

#[test]
fn own_shortcuts() {
    let l = Laptop::new();
    l.desk.use_shortcuts();
    l.ui.set_mode(Mode::Settings);
    l.wait(400);
    let s = l.ui.global::<Settings>();
    let press = |keys: &str| l.desk.heard_keys(Keys::read(keys));
    l.ui.set_screen_h(900.0);
    l.wait(400);
    let shortcuts = 96.0 + CATS + GENERAL + 24.0;
    let (open, snap) = (shortcuts + 18.0, shortcuts + 54.0);
    assert_eq!(
        (s.get_shortcut().as_str(), s.get_snap_shortcut().as_str()),
        ("Ctrl + Alt + Q", "Ctrl + Alt + W")
    );
    press("Ctrl + Alt + Z"); // nobody asked for keys
    assert_eq!(s.get_shortcut(), "Ctrl + Alt + Q");
    // Keys that can't be used say why, and it goes on waiting.
    l.click(380.0, open);
    assert_eq!(s.get_learning(), 1);
    for (keys, why) in [
        ("Ctrl + C", "Hold Ctrl + Alt, too"),
        ("Alt + F4", "That closes windows"),
        ("Ctrl + Alt + W", "That starts a snap"),
        ("Ctrl + Shift + S", "Used by another app"),
        ("", "Add a key, or try others"),
    ] {
        press(keys);
        assert_eq!((s.get_shortcut_note().as_str(), s.get_learning()), (why, 1));
    }
    press("Ctrl + Alt + Shift + T");
    assert_eq!((s.get_shortcut().as_str(), s.get_learning()), ("Ctrl + Alt + Shift + T", 0));
    assert_eq!((s.get_shortcut_note().as_str(), s.get_shortcut_keys().row_count()), ("", 4));
    // Snap can have the old keys of the other one.
    l.click(380.0, snap);
    press("Ctrl + Alt + Q");
    assert_eq!(s.get_snap_shortcut(), "Ctrl + Alt + Q");
    // A second click stops waiting, and so does leaving the settings.
    l.click(380.0, snap);
    l.click(380.0, snap);
    assert_eq!(s.get_learning(), 0);
    l.click(380.0, snap);
    l.ui.invoke_open();
    l.wait(400);
    assert_eq!((s.get_learning(), s.get_snap_shortcut().as_str()), (0, "Ctrl + Alt + Q"));
    s.invoke_shortcut_off(2);
    assert_eq!(s.get_snap_shortcut(), "");
    // It's all still there after a restart.
    l.desk.use_shortcuts();
    assert_eq!((s.get_shortcut().as_str(), s.get_snap_shortcut().as_str()), ("Ctrl + Alt + Shift + T", ""));
}

#[test]
fn a_wrong_snap_goes_away() {
    let l = Laptop::new();
    let again = Rc::new(Cell::new(0));
    let count = again.clone();
    l.ui.global::<Snap>().on_again(move || count.set(count.get() + 1));
    l.snap("Team lunch bukas 12nn");
    l.click(332.0, 36.0); // another box
    assert_eq!(again.get(), 1);
    l.click(366.0, 36.0); // none at all
    l.away();
    l.wait(1000);
    assert_eq!((l.ui.get_mode(), l.names().len()), (Mode::Nap, 0));
}

// What a reminder is about

/// Reads what was finished, like "Interview, with a picture".
fn finished_ones(l: &Laptop) -> Vec<String> {
    let h = l.ui.global::<History>();
    h.invoke_begin();
    h.get_rows().iter().filter(|row| row.id > 0).map(|row| row.name.to_string()).collect()
}

#[test]
fn a_reminder_keeps_the_picture_of_its_snap() {
    let l = Laptop::new();
    let r = l.ui.global::<Reminders>();
    let backup = std::env::temp_dir().join(format!("tadock-pictures-{}", std::process::id()));
    std::fs::create_dir_all(&backup).unwrap();
    let tidy = |time: &str| {
        l.now.set(time.parse().unwrap());
        l.desk.tidy_up(&backup);
    };
    let chat = "Your interview is in Room 204\nTomorrow, 2:00 PM\nUse the stairs";
    l.remind(chat);
    assert_eq!(l.kept(), ["Your interview is in Room 204.png"]);
    // Undo: the card of the snap is back, and the picture goes with the reminder.
    l.ui.global::<Card>().invoke_undo();
    assert_eq!(l.ui.get_mode(), Mode::Snapped);
    l.close();
    assert!(l.kept().is_empty() && l.names().is_empty());

    // It's a copy of its own. What happens on the shelf never touches it, also if both have the same name.
    l.snap(chat);
    l.ui.global::<Snap>().invoke_keep();
    l.ui.global::<Card>().invoke_undo();
    l.ui.global::<Snap>().invoke_keep();
    l.close();
    l.remind(chat);
    l.close();
    l.ui.invoke_open();
    l.wait(400);
    l.tool(4);
    l.click_row(0, REMOVE); // off the shelf
    assert_eq!(l.shelf(), ["Your interview is in Room 204 | Removed | Undo"]);
    l.close();
    assert_eq!(l.pictures.borrow().len(), 1);
    assert_eq!(l.kept(), ["Your interview is in Room 204.png"]);
    // The row says that there's a picture. Its text isn't a note of the user.
    let item = l.first_item();
    assert_eq!((item.sign, item.noted), (Sign::Picture, false));

    // Another name, another time and another note: it stays. The note is the user's own now.
    r.invoke_change(item.id, true);
    l.ui.global::<Picker>().set_name("Interview".into());
    l.ui.global::<Picker>().set_note("Bring your ID".into());
    l.ui.global::<Picker>().invoke_save();
    let item = l.first_item();
    assert_eq!((item.name.as_str(), item.sign, item.noted), ("Interview", Sign::Picture, true));
    assert_eq!(l.kept().len(), 1);
    // Deleted and brought back, and then deleted for good.
    r.invoke_change(item.id, true);
    l.ui.global::<Picker>().invoke_delete();
    l.desk.tidy_up(&backup);
    r.invoke_undo_delete(item.id);
    l.close();
    assert_eq!((l.first_item().sign, l.kept().len()), (Sign::Picture, 1));
    l.ui.invoke_open();
    r.invoke_change(item.id, true);
    l.ui.global::<Picker>().invoke_delete();
    assert_eq!(l.kept().len(), 1, "it can still come back");
    l.close();
    assert!(l.kept().is_empty() && l.names().is_empty());

    // Done: the picture stays for a week, and what was finished stays for good. Another reminder about the same
    // thing takes it along.
    l.remind(chat);
    l.close();
    let id = l.first_item().id;
    l.ui.invoke_open();
    r.invoke_tick(id);
    l.close();
    tidy("2026-12-31 14:14");
    assert_eq!(l.kept(), ["Your interview is in Room 204.png"]);
    let h = l.ui.global::<History>();
    h.invoke_begin();
    let done = h.get_rows().iter().find(|row| row.id > 0).unwrap().id;
    h.invoke_open(done);
    assert!(l.ui.get_mode() == Mode::Edit && l.ui.global::<Picker>().get_view().open);
    l.ui.global::<Picker>().invoke_back();
    l.close();
    tidy("2026-12-31 14:16");
    assert!(l.kept().is_empty());
    assert_eq!(finished_ones(&l), ["Your interview is in Room 204"]);
    // Nothing is missing in it then, so there's nothing to say.
    h.invoke_open(done);
    let p = l.ui.global::<Picker>();
    assert_eq!((p.get_view().open, p.get_thing().sign), (false, Sign::Nothing));
    assert!(p.get_note().contains("Use the stairs"));
    p.invoke_back();
    l.close();
    std::fs::remove_dir_all(backup).unwrap();
}

#[test]
fn a_repeating_reminder_keeps_its_picture() {
    let l = Laptop::new();
    let backup = std::env::temp_dir().join(format!("tadock-repeats-{}", std::process::id()));
    std::fs::create_dir_all(&backup).unwrap();
    let r = l.ui.global::<Reminders>();
    l.remind("Quiz every friday 10am\nBring a pencil");
    l.close();
    let id = l.first_item().id;
    for day in ["2026-12-25", "2027-01-01", "2027-01-08", "2027-01-15"] {
        l.clock(&format!("{day} 10:00"));
        assert_eq!(l.ui.get_mode(), Mode::Due);
        l.ui.global::<Card>().invoke_done();
        l.close();
        l.desk.tidy_up(&backup);
        assert_eq!(l.kept(), ["Quiz.png"], "{day}");
    }
    // Deleted: the last one that was finished still has it, for a week.
    l.ui.invoke_open();
    r.invoke_change(id, true);
    l.ui.global::<Picker>().invoke_delete();
    l.close();
    assert_eq!(l.kept(), ["Quiz.png"]);
    l.now.set("2027-01-22 10:01".parse().unwrap());
    l.desk.tidy_up(&backup);
    assert!(l.kept().is_empty());
    std::fs::remove_dir_all(backup).unwrap();
}

#[test]
fn a_reminder_is_safe_without_its_picture() {
    let l = Laptop::new();
    let card = l.ui.global::<Card>();
    // Nothing can be saved in that folder, for example because the disk is full.
    l.refuses.set(Some("The disk is full."));
    l.remind("Team lunch bukas 12nn\nsa Ayala ha");
    assert_eq!(l.said(), "Team lunch sa Ayala | Tomorrow, 12 PM");
    assert_eq!(card.get_said_sorry(), "Saved, but without its picture. The disk is full.");
    let (_, high) = l.size();
    assert_eq!(high, 62.0);
    // It stays longer, so there's time to read it. Undo is still where it was.
    l.away();
    l.wait(7000);
    assert_eq!(l.ui.get_mode(), Mode::Said);
    l.click(l.ui.get_goal_w() - 30.0, 31.0);
    assert_eq!((l.ui.get_mode(), l.names().len()), (Mode::Snapped, 0));
    l.ui.global::<Snap>().invoke_remind();
    l.away();
    l.wait(12_000);
    assert_eq!(l.ui.get_mode(), Mode::Nap);
    let item = l.first_item();
    assert_eq!((item.sign, item.noted, l.kept().len()), (Sign::Nothing, true, 0));
    // The card shows its text, like before there were pictures.
    l.clock("2026-12-25 12:00");
    assert_eq!(card.get_note(), "Team lunch bukas 12nn sa Ayala ha");
    assert_eq!((card.get_thing().sign, l.size()), (Sign::Nothing, (392.0, 162.0 + 25.0)));
    card.invoke_done();
    assert_eq!(card.get_said_sorry(), "");
    l.close();

    // The disk is full only while it's written. The card is still there and says so.
    l.refuses.set(None);
    l.remind("Call the supplier dec 28 2pm\nAsk for Mr. Reyes");
    l.refuses.set(Some("The disk is full."));
    let picture = l.pictures.borrow().last().unwrap().clone();
    l.desk.picture_lost(&picture, "The disk is full.");
    assert_eq!(card.get_said_sorry(), "Saved, but without its picture. The disk is full.");
    assert_eq!(l.first_item().sign, Sign::Nothing);
    l.close();
    // Or it's gone already, so a message says it. The reminder is there every time.
    l.refuses.set(None);
    l.remind("Dentist jan 5 9am\nBring the old x-ray");
    let picture = l.pictures.borrow().last().unwrap().clone();
    l.refuses.set(Some("The disk is full."));
    l.close();
    l.desk.picture_lost(&picture, "The disk is full.");
    assert_eq!(asked(&l), "sorry: “Dentist” is there, but without its picture. The disk is full.");
    assert_eq!(l.names(), ["Call the supplier", "Dentist"]);
    // Nobody knows that one, so nothing happens.
    l.desk.picture_lost(Path::new("/tadock/reminders/Something else.png"), "The disk is full.");
    assert_eq!(l.asked.borrow().len(), 1);
}

#[test]
fn the_calendar_with_a_picture() {
    let l = Laptop::new();
    let (p, snap) = (l.ui.global::<Picker>(), l.ui.global::<Snap>());
    l.ui.set_screen_w(1536.0);
    l.ui.set_screen_h(912.0);
    let chat =
        "Your interview is in Room 204\n201 202 203\nStairs 204 205\nUse the stairs, the lift is broken";
    l.snap(chat);
    snap.invoke_remind();
    l.wait(400);
    // Next to the calendar in its own size, and the text is still under the name.
    let view = p.get_view();
    assert!(view.open && p.get_beside() && p.get_note().contains("Use the stairs"));
    assert_eq!((view.w, view.h), (340.0, 292.0));
    let (wide, high) = l.size();
    assert_eq!((wide, high > 408.0), (480.0 + 340.0 + 28.0, true));
    assert_eq!(l.pictures_come(), [(340, 292)]);
    assert_eq!(p.get_view().picture.size().width, 340);
    // Everything on the calendar works, only further to the right.
    let side = 368.0;
    let when = p.get_when();
    l.click(side + 12.0 + 32.0 + 2.0 * 66.0, 192.0 + high - 409.0 + 30.0);
    assert!(p.get_when() != when && p.get_when().starts_with("Sat, Dec 26"), "{}", p.get_when());
    // More lines make the panel higher, and with fewer the picture still fits.
    p.set_note((1..=9).map(|n| format!("Line {n}\n")).collect::<String>().into());
    l.wait(400);
    let more = l.size().1;
    assert!(more > high && l.size().0 == wide);
    p.set_note("".into());
    l.wait(400);
    assert_eq!(l.size(), (wide, 409.0));

    // A click shows it large in the panel. Nothing that is typed then goes into something that doesn't show.
    l.click(side + 100.0, 72.0); // in the note
    l.write("Bring your ID");
    l.click(12.0 + 178.0, 200.0);
    assert!(p.get_large().open);
    assert_eq!(l.size(), (480.0, 292.0 + 146.0));
    assert_eq!(l.pictures_come(), [(340, 292)]);
    l.write("zzz");
    assert_eq!(p.get_note(), "Bring your ID");
    // Escape goes back to the calendar, and the keyboard to the note.
    l.desk_escape();
    assert!(!p.get_large().open && l.ui.get_mode() == Mode::Edit);
    l.write(" and a pen");
    assert_eq!((p.get_note().as_str(), l.size()), ("Bring your ID and a pen", (wide, 409.0)));
    // Pin: it's on the screen, and here it's the calendar again. Nothing is saved yet.
    l.click(12.0 + 178.0, 200.0);
    l.click(100.0, 292.0 + 146.0 - 30.0);
    assert_eq!(asked(&l), "pin the picture of Your interview is in Room 204: the last snap, 91");
    assert!(!p.get_large().open && l.names().is_empty() && l.kept().is_empty());
    // With ten pins it says so, and stays.
    l.full.set(true);
    p.invoke_look();
    p.invoke_pin();
    assert!(p.get_large().open);
    assert_eq!(p.get_sorry(), "10 pins already. Unpin one first.");
    l.wait(4100);
    assert_eq!(p.get_sorry(), "");
    l.click(40.0, 292.0 + 146.0 - 30.0); // Back
    assert!(!p.get_large().open);
    // Enter saves it, with its picture.
    p.set_when("fri 2pm".into());
    p.invoke_type("fri 2pm".into());
    p.invoke_save();
    assert_eq!(l.said(), "Your interview is in Room 204 | Tomorrow, 2 PM");
    assert_eq!(l.kept(), ["Your interview is in Room 204.png"]);
    // Its memory is given back once nobody sees it anymore.
    l.wait(700);
    assert_eq!(p.get_view().picture.size().width, 0);
}

#[test]
fn a_picture_of_any_size() {
    let l = Laptop::new();
    let (p, snap) = (l.ui.global::<Picker>(), l.ui.global::<Snap>());
    // How large the snap is, the screen, if it's beside the calendar, how large it shows, and how large when it
    // was clicked.
    let sizes = [
        ((340, 292), (1536.0, 912.0), true, (340.0, 292.0), (340.0, 292.0)),
        // One message. It fits above the note, and the panel stays narrow.
        ((300, 82), (1536.0, 912.0), false, (300.0, 82.0), (300.0, 82.0)),
        ((900, 250), (1536.0, 912.0), false, (424.0, 118.0), (900.0, 250.0)),
        // The whole screen.
        ((1536, 960), (1536.0, 912.0), true, (440.0, 275.0), (1130.0, 706.0)),
        // A long chat on a phone, and the same on a low screen.
        ((400, 1600), (1536.0, 912.0), true, (92.0, 369.0), (177.0, 706.0)),
        ((400, 1600), (1093.0, 566.0), true, (92.0, 369.0), (90.0, 360.0)),
        // On a low screen there's no room above the note.
        ((300, 82), (1093.0, 566.0), true, (300.0, 82.0), (300.0, 82.0)),
        // A few pixels.
        ((3, 2), (1536.0, 912.0), false, (3.0, 2.0), (3.0, 2.0)),
    ];
    for (shot, (w, h), beside, size, large) in sizes {
        l.ui.set_screen_w(w);
        l.ui.set_screen_h(h);
        l.shot.set(shot);
        l.snap("Bring the blue folder");
        snap.invoke_remind();
        l.wait(400);
        let near =
            |(w, h): (f32, f32), wanted: (f32, f32)| (w - wanted.0).abs() < 1.0 && (h - wanted.1).abs() < 1.0;
        let view = p.get_view();
        assert_eq!((view.open, p.get_beside()), (true, beside), "{shot:?}");
        assert!(near((view.w, view.h), size), "{shot:?} is {} x {}", view.w, view.h);
        assert_eq!(l.pictures_come(), [(view.w as u32, view.h as u32)]);
        let fits = |l: &Laptop| l.size().0 <= w - 16.0 && 48.0 + l.size().1 <= h - 12.0;
        assert!(fits(&l), "{shot:?}: {:?} on {w} x {h}", l.size());
        assert_eq!(l.size().0, if beside { 508.0 + view.w } else { 480.0 });
        // The whole month needs more room, and Save still has to be on the screen.
        p.invoke_flip();
        l.wait(400);
        assert!(48.0 + l.size().1 <= h, "{shot:?}: {:?} on {w} x {h}", l.size());
        p.invoke_flip();
        p.invoke_look();
        l.wait(400);
        let view = p.get_large();
        assert!(near((view.w, view.h), large), "{shot:?} is {} x {}", view.w, view.h);
        assert!(fits(&l), "{shot:?}: {:?} on {w} x {h}", l.size());
        l.close();
        snap.invoke_remove();
        l.close();
        assert_eq!(l.ui.get_mode(), Mode::Nap);
        l.wanted.take();
    }
    // At 125%, every pixel of the snap is one on the screen.
    l.view.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 1.25 });
    l.ui.set_screen_w(1536.0);
    l.ui.set_screen_h(912.0);
    l.shot.set((425, 365));
    l.snap("Bring the blue folder");
    snap.invoke_remind();
    l.wait(400);
    assert_eq!((p.get_view().w, p.get_view().h), (340.0, 292.0));
    assert_eq!(l.pictures_come(), [(425, 365)]);
    l.view.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
}

#[test]
fn every_pixel_of_a_snap_is_one_on_the_screen() {
    let l = Laptop::new();
    let (w, h) = (425, 365);
    let scale = 1.25;
    l.view.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });
    l.ui.set_screen_w(1536.0);
    l.ui.set_screen_h(912.0);
    // Every pixel has another colour than the ones around it, so nothing can be moved or mixed without showing.
    let colour = |x: u32, y: u32| {
        let n = (x * 7919 + y * 104_729 + x * y * 31) ^ (x << 3);
        Rgb8Pixel { r: n as u8, g: (n >> 5) as u8, b: (n >> 11) as u8 }
    };
    let mut noise = Pixels::new(w, h);
    for (i, pixel) in noise.make_mut_slice().iter_mut().enumerate() {
        *pixel = colour(i as u32 % w, i as u32 / w);
    }
    let on_screen = || {
        l.wait(700);
        let size = [l.ui.get_canvas_w(), l.ui.get_canvas_h()].map(|side| (side * scale).ceil() as u32);
        l.view.set_size(PhysicalSize::new(size[0], size[1]));
        l.view.request_redraw();
        let mut page = vec![PremultipliedRgbaColor::default(); (size[0] * size[1]) as usize];
        l.view.draw_if_needed(|renderer| _ = renderer.render(&mut page, size[0] as usize));
        // Finds its middle, and then all of it except the thin line around it.
        let same = |at: usize, x: u32, y: u32| {
            let (now, then) = (page[at], colour(x, y));
            (now.red, now.green, now.blue) == (then.r, then.g, then.b)
        };
        let row = size[0] as usize;
        let place = (0..page.len() - 4).find(|at| (0..4).all(|i| same(at + i as usize, w / 2 + i, h / 2)));
        let corner =
            place.expect("the picture isn't there") as i64 - (w / 2) as i64 - (h / 2) as i64 * row as i64;
        let wrong = (12..h - 12)
            .flat_map(|y| (2..w - 2).map(move |x| (x, y)))
            .filter(|(x, y)| !same((corner + *x as i64 + *y as i64 * row as i64) as usize, *x, *y));
        wrong.count()
    };
    l.shot.set((w, h));
    let come = |l: &Laptop| {
        for (number, _, size) in l.wanted.take() {
            assert_eq!(size, (w, h));
            l.desk.drawn(number, Some(noise.clone()));
        }
    };
    l.snap("Bring the blue folder");
    l.ui.global::<Snap>().invoke_remind();
    come(&l);
    assert_eq!(on_screen(), 0, "beside the calendar");
    l.ui.global::<Picker>().invoke_look();
    come(&l);
    assert_eq!(on_screen(), 0, "large");
    l.ui.global::<Picker>().invoke_save();
    l.close();
    l.clock("2026-12-24 15:00");
    l.ui.global::<Card>().invoke_open();
    come(&l);
    assert_eq!(on_screen(), 0, "on the card");
    l.ui.invoke_open();
    l.wait(400);
    l.ui.global::<Card>().invoke_banner_open();
    come(&l);
    assert_eq!(on_screen(), 0, "on the banner");
    l.view.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
}

#[test]
fn looking_at_the_picture_never_answers_the_reminder() {
    let l = Laptop::new();
    let (card, r) = (l.ui.global::<Card>(), l.ui.global::<Reminders>());
    let look = || l.click(60.0, 77.0);
    l.ui.set_screen_h(912.0);
    l.remind("Your interview is in Room 204\nToday, 3:00 PM\nUse the stairs");
    l.close();
    l.clock("2026-12-24 15:00");
    // Only the name shows, and not what else was in the snap.
    assert_eq!((l.ui.get_mode(), l.size(), card.get_note().as_str()), (Mode::Due, (392.0, 200.0), ""));
    assert_eq!((card.get_thing().button.as_str(), l.on_card()), ("View picture", None));
    look();
    assert_eq!((l.on_card(), l.pictures_come()), (Some((340.0, 292.0)), vec![(340, 292)]));
    assert_eq!((l.size(), card.get_thing().button.as_str()), ((392.0, 516.0), "Hide picture"));
    // The minute waits for as long as it's open, also when the mouse is somewhere else.
    l.away();
    l.wait(200_000);
    assert_eq!((l.ui.get_mode(), l.on_card().is_some()), (Mode::Due, true));
    // Something else rings meanwhile. The picture stays, and the card says that there's more.
    l.ui.invoke_wag();
    l.desk.check("While your laptop was off");
    assert_eq!((l.ui.get_mode(), l.on_card().is_some()), (Mode::Due, true));
    // Hidden again, it gets a minute like always, and then it's missed. It's still in the list.
    look();
    assert_eq!((l.on_card(), l.size()), (None, (392.0, 200.0)));
    l.away();
    l.wait(58_000);
    assert_eq!(l.ui.get_mode(), Mode::Due);
    l.wait(4000);
    assert_eq!((l.ui.get_mode(), r.get_late()), (Mode::Rest, true));
    assert_eq!(l.names(), ["Your interview is in Room 204"]);

    // Snoozed while it's open. Undo brings the card back with its picture closed.
    l.ui.invoke_open();
    r.invoke_change(1, false);
    l.ui.global::<Picker>().invoke_save();
    l.close();
    l.clock("2026-12-24 16:00");
    look();
    l.pictures_come();
    l.click(200.0, 516.0 - 74.0); // 10 min or 30 min
    assert_eq!(l.ui.get_mode(), Mode::Said);
    card.invoke_undo();
    l.wait(400);
    assert_eq!((l.ui.get_mode(), l.on_card(), l.size()), (Mode::Due, None, (392.0, 200.0)));
    // Snooze until: the calendar has the picture, too. Back goes to the card, just as it was.
    look();
    card.invoke_until();
    l.wait(400);
    let p = l.ui.global::<Picker>();
    assert!(l.ui.get_mode() == Mode::Edit && p.get_view().open && p.get_beside());
    l.desk_escape();
    assert_eq!((l.ui.get_mode(), l.on_card().is_some()), (Mode::Due, true));
    // Done, with the picture open.
    l.click(300.0, 516.0 - 30.0);
    assert_eq!((l.said().as_str(), l.names().len()), ("Your interview is in Room 204 | Done", 0));
    assert_eq!(l.kept().len(), 1);
    l.wait(700);
    assert_eq!(card.get_view().picture.size().width, 0, "nobody sees it anymore");
}

#[test]
fn a_real_pin_from_the_card() {
    let l = Laptop::new();
    let card = l.ui.global::<Card>();
    let pin = |l: &Laptop| l.click(392.0 - 30.0, 77.0);
    l.remind("Your interview is in Room 204\nToday, 3:00 PM\nUse the stairs");
    l.close();
    l.clock("2026-12-24 15:00");
    pin(&l); // there's no button yet
    assert!(l.asked.borrow().is_empty());
    l.click(60.0, 77.0);
    pin(&l);
    let place = "/tadock/reminders/Your interview is in Room 204.png";
    assert_eq!(asked(&l), format!("pin the picture of Your interview is in Room 204: {place}, 59"));
    // It's on the screen now, so it closes here. The reminder waits for an answer, and keeps its picture.
    assert_eq!((l.ui.get_mode(), l.on_card()), (Mode::Due, None));
    assert_eq!((l.names().len(), l.kept().len()), (1, 1));
    // Ten pins are there already. It says so, and nothing else happens.
    l.full.set(true);
    l.click(60.0, 77.0);
    pin(&l);
    assert_eq!(card.get_sorry(), "10 pins already. Unpin one first.");
    assert!(l.on_card().is_some() && l.ui.get_mode() == Mode::Due);
    l.wait(4100);
    assert_eq!(card.get_sorry(), "");
    l.full.set(false);
    pin(&l);
    assert_eq!((l.asked.borrow().len(), l.on_card()), (2, None));
}

#[test]
fn two_are_due_together() {
    let l = Laptop::new();
    let card = l.ui.global::<Card>();
    l.remind("Your interview is in Room 204\nToday, 3:00 PM");
    l.close();
    l.remind("Pay the rent today 3pm\nGCash 0917");
    l.close();
    l.ui.invoke_open();
    l.add("water the plants 3pm");
    l.close();
    l.clock("2026-12-24 15:00");
    assert_eq!(card.get_line(), "Due now, and 2 more");
    l.click(60.0, 77.0);
    l.pictures_come();
    assert!(l.on_card().is_some());
    // The next one starts with its picture closed, so nothing private pops up.
    card.invoke_done();
    l.away();
    l.wait(6000);
    assert_eq!((card.get_name().as_str(), card.get_line().as_str()), ("Pay the rent", "Due now, and 1 more"));
    assert_eq!((l.on_card(), card.get_thing().button.as_str()), (None, "View picture"));
    assert_eq!(card.get_view().picture.size().width, 0);
    card.invoke_done();
    l.away();
    l.wait(6000);
    // And the last one is about nothing.
    assert_eq!((card.get_name().as_str(), card.get_thing().sign), ("Water the plants", Sign::Nothing));
    assert_eq!(l.size(), (392.0, 162.0));
}

#[test]
fn a_large_picture_leaves_room_for_the_buttons() {
    let l = Laptop::new();
    for (shot, (w, h), size) in [
        ((1536, 960), (1536.0, 912.0), (760.0, 475.0)),
        ((1536, 960), (1093.0, 566.0), (445.0, 278.0)),
        ((400, 1600), (1536.0, 912.0), (156.0, 624.0)),
        ((400, 1600), (1093.0, 566.0), (69.5, 278.0)),
        ((60, 20), (1093.0, 566.0), (60.0, 20.0)),
    ] {
        l.ui.set_screen_w(w);
        l.ui.set_screen_h(h);
        l.shot.set(shot);
        l.now.set("2026-12-24 14:15".parse().unwrap());
        l.remind("Enroll for the 2nd term\nToday, 3:00 PM");
        l.close();
        l.clock("2026-12-24 15:00");
        l.click(60.0, 77.0);
        let (wide, high) = l.on_card().unwrap();
        assert!((wide - size.0).abs() < 1.0 && (high - size.1).abs() < 1.0, "{shot:?} is {wide} x {high}");
        assert!(l.size().0 <= w - 16.0 && 52.0 + l.size().1 <= h - 12.0, "{:?} on {w} x {h}", l.size());
        assert_eq!(l.size().0, (wide + 40.0).max(392.0));
        l.click(l.size().0 - 100.0, l.size().1 - 30.0); // Done
        assert_eq!(l.said(), "Enroll for the 2nd term | Done");
        l.close();
    }
}

#[test]
fn a_picture_that_is_gone() {
    let l = Laptop::new();
    let (card, p) = (l.ui.global::<Card>(), l.ui.global::<Picker>());
    l.remind("Your interview is in Room 204\nToday, 3:00 PM\nUse the stairs");
    l.close();
    let pictures = l.pictures.take();
    // The card and the calendar say so. The text is there instead, and everything else works.
    l.clock("2026-12-24 15:00");
    let thing = card.get_thing();
    assert_eq!((thing.lost, thing.name.as_str(), thing.button.as_str()), (true, "Picture", ""));
    assert!(card.get_note().contains("Use the stairs"));
    l.click(60.0, 77.0 + l.size().1 - 200.0);
    assert_eq!((l.on_card(), l.ui.get_mode()), (None, Mode::Due));
    card.invoke_until();
    l.wait(400);
    assert!(!p.get_view().open && p.get_thing().lost);
    assert_eq!(l.size().0, 480.0);
    p.invoke_save();
    assert_eq!(l.ui.get_mode(), Mode::Said);
    l.close();
    // It's back, and it works again.
    *l.pictures.borrow_mut() = pictures;
    l.clock("2026-12-25 09:00");
    assert_eq!(card.get_thing().button, "View picture");
    l.click(60.0, 77.0);
    // The file is there, but what is in it is damaged.
    let (number, ..) = l.wanted.borrow_mut().pop().unwrap();
    l.desk.drawn(number, None);
    l.wait(400);
    assert_eq!((l.on_card(), card.get_thing().lost), (None, true));
    assert_eq!((l.ui.get_mode(), l.size()), (Mode::Due, (392.0, 200.0)));
    card.invoke_until();
    l.wait(400);
    p.invoke_look();
    for (number, ..) in l.wanted.take() {
        l.desk.drawn(number, None);
    }
    l.wait(400);
    assert!(!p.get_view().open && !p.get_large().open && p.get_thing().lost);
    p.invoke_back();
    card.invoke_done();
    assert_eq!(l.names().len(), 0);
}

#[test]
fn an_older_picture_never_shows_up_late() {
    let l = Laptop::new();
    let card = l.ui.global::<Card>();
    l.remind("Your interview is in Room 204\nToday, 3:00 PM");
    l.close();
    l.clock("2026-12-24 15:00");
    let shown = || card.get_view().picture.size().width;
    l.click(60.0, 77.0);
    l.click(60.0, 77.0);
    let first = l.wanted.borrow()[0].0;
    l.desk.drawn(first, Some(Pixels::new(9, 9)));
    assert_eq!((l.on_card(), shown()), (None, 0), "it was hidden again");
    l.click(60.0, 77.0);
    l.desk.drawn(first, Some(Pixels::new(9, 9)));
    assert_eq!(shown(), 0, "that was for the time before");
    l.pictures_come();
    assert_eq!(shown(), 340);
    l.desk.drawn(12_345, None);
    assert_eq!(shown(), 340);
    // The card is closed before the picture is there.
    l.click(60.0, 77.0);
    l.click(60.0, 77.0);
    card.invoke_done();
    l.wait(1000);
    l.pictures_come();
    l.close();
    assert_eq!(shown(), 0);
}

#[test]
fn reminders_from_files_and_links() {
    let l = Laptop::new();
    let (card, p) = (l.ui.global::<Card>(), l.ui.global::<Picker>());
    let drop = |load: &Load| {
        assert!(l.desk.over(load));
        l.wait(400);
        l.desk.dropped(load, 190.0, 50.0);
        l.wait(400);
        assert_eq!(l.ui.get_mode(), Mode::Edit);
    };
    let due = |l: &Laptop| {
        l.now.set("2026-12-24 14:15".parse().unwrap());
        p.invoke_type("today 3pm".into());
        p.invoke_save();
        l.close();
        l.clock("2026-12-24 15:00");
        assert_eq!(l.ui.get_mode(), Mode::Due);
    };
    let done = |l: &Laptop| {
        card.invoke_done();
        l.close();
        l.asked.take();
    };
    let link = |address: &str| Load::Link { address: address.into(), name: "Team call".into() };

    // The calendar has a line for it, and the button there opens it, too.
    drop(&Load::Files(home(&["Report.pdf"])));
    let thing = p.get_thing();
    assert_eq!(
        (thing.sign, thing.name.as_str(), thing.button.as_str()),
        (Sign::File, "Report.pdf", "Open file")
    );
    assert_eq!((p.get_view().open, l.size()), (false, (480.0, 409.0 + 45.0)));
    l.click(430.0, 12.0 + 80.0 + 23.0);
    assert_eq!((asked(&l).as_str(), l.ui.get_mode()), ("open /home/ana/Report.pdf", Mode::Edit));
    assert_eq!(p.get_thing().button, "Opening");
    due(&l);
    assert_eq!(l.first_item().sign, Sign::File);
    assert_eq!((card.get_thing().button.as_str(), l.size()), ("Open file", (392.0, 200.0)));
    // A double click opens it once. The card stays, and the minute counts from when the mouse leaves it.
    l.asked.take();
    l.click(60.0, 77.0);
    l.click(60.0, 77.0);
    assert_eq!(*l.asked.borrow(), ["open /home/ana/Report.pdf"]);
    assert_eq!(card.get_thing().button, "Opening");
    l.wait(1700);
    assert_eq!((card.get_thing().button.as_str(), l.ui.get_mode()), ("Open file", Mode::Due));
    l.away();
    l.wait(58_000);
    assert_eq!(l.ui.get_mode(), Mode::Due);
    l.wait(4000);
    assert_eq!((l.ui.get_mode(), l.names().len()), (Mode::Rest, 1));
    l.ui.invoke_open();
    l.ui.global::<Reminders>().invoke_tick(1);
    l.close();

    // It was moved or deleted. A click doesn't do anything then.
    drop(&Load::Files(home(&["lost.pdf"])));
    assert!(p.get_thing().lost);
    due(&l);
    l.asked.take();
    let thing = card.get_thing();
    assert_eq!((thing.lost, thing.name.as_str(), thing.button.as_str()), (true, "lost.pdf", ""));
    l.click(60.0, 77.0);
    card.invoke_open();
    assert!(l.asked.borrow().is_empty() && l.ui.get_mode() == Mode::Due);
    done(&l);

    // A folder, and a few files from the same one.
    drop(&Load::Files(home(&["Photos"])));
    assert_eq!((p.get_thing().sign, p.get_thing().button.as_str()), (Sign::Folder, "Open folder"));
    p.invoke_back();
    drop(&Load::Files(home(&["a.pdf", "b.pdf", "c.pdf"])));
    assert_eq!((p.get_name().as_str(), p.get_thing().name.as_str()), ("a.pdf and 2 more", "ana"));
    due(&l);
    card.invoke_open();
    assert_eq!(asked(&l), "open /home/ana");
    done(&l);
    drop(&Load::Files(vec!["/home/ana/a.pdf".into(), "/other/b.pdf".into()]));
    assert_eq!(p.get_thing().sign, Sign::Nothing);
    p.invoke_back();

    // A link has its address on the line, so the note is free.
    drop(&link("https://www.example.com/team/call?id=1&x=2"));
    let thing = p.get_thing();
    assert_eq!((thing.sign, thing.name.as_str()), (Sign::Link, "example.com/team/call?id=1&x=2"));
    assert_eq!((p.get_name().as_str(), p.get_note().as_str()), ("Team call", ""));
    due(&l);
    assert_eq!((card.get_thing().button.as_str(), card.get_note().as_str()), ("Open link", ""));
    card.invoke_open();
    assert_eq!(asked(&l), "open https://www.example.com/team/call?id=1&x=2");
    done(&l);
    // A picture from a web page opens there. And only web addresses are links.
    let address = "HTTPS://example.com/cat.webp";
    drop(&Load::Picture { address: address.into(), name: "cat.webp".into(), bytes: vec![1, 2, 3] });
    assert_eq!(p.get_thing().sign, Sign::Link);
    p.invoke_back();
    for address in
        ["mailto:ana@example.com", "file:///C:/Windows/notepad.exe", "javascript:alert(1)", "//server/x"]
    {
        drop(&link(address));
        assert_eq!((p.get_thing().sign, p.get_note().as_str()), (Sign::Nothing, address));
        p.invoke_back();
    }
    drop(&Load::Text("Meeting bukas 3pm sa Zoom".into()));
    assert_eq!(p.get_thing().sign, Sign::Nothing);
}

#[test]
fn a_file_that_gets_another_name_on_the_shelf() {
    let l = Laptop::new();
    let (card, p) = (l.ui.global::<Card>(), l.ui.global::<Picker>());
    let files = Load::Files(home(&["Report.pdf"]));
    l.desk.over(&files);
    l.desk.dropped(&files, 320.0, 50.0);
    l.close();
    l.desk.over(&files);
    l.desk.dropped(&files, 190.0, 50.0);
    p.invoke_type("today 3pm".into());
    p.invoke_save();
    l.close();
    // Its real name changes, so the reminder about it follows. Undo, too.
    let s = l.ui.global::<Shelf>();
    s.invoke_begin();
    let id = s.get_rows().row_data(0).unwrap().id;
    s.invoke_start_rename(id);
    s.set_new_name("Year report".into());
    s.invoke_rename(id);
    l.clock("2026-12-24 15:00");
    card.invoke_open();
    assert_eq!(asked(&l), "open /home/ana/Year report.pdf");
    s.invoke_keep(id); // Undo
    l.wait(1700);
    l.desk.check("While your laptop was off");
    card.invoke_open();
    assert_eq!(asked(&l), "open /home/ana/Report.pdf");
}

#[test]
fn the_banner_has_the_picture_too() {
    let l = Laptop::new();
    let card = l.ui.global::<Card>();
    l.ui.set_screen_w(1536.0);
    l.ui.set_screen_h(912.0);
    // From the right side of the banner. Its row is at the top, also when the picture is open below it.
    let on_row = |from_right: f32| {
        let below = l.ui.get_goal_h() + 8.0 + 28.0;
        l.click(l.ui.get_goal_w() - from_right, below);
    };
    let (picture, pin) = (10.0 + 152.0 + 8.0 + 18.0, 10.0 + 152.0 + 44.0 + 30.0);
    let shown = || Some(card.get_banner_view()).filter(|view| view.open).map(|view| (view.w, view.h));
    l.remind("Your interview is in Room 204\nToday, 3:00 PM\nUse the stairs");
    l.close();
    l.ui.invoke_open();
    l.wait(400);
    l.write("pasa rep");
    l.clock("2026-12-24 15:00");
    assert_eq!(banner(&l), "Your interview is in Room 204 | Due now, 3:00 PM");
    let closed = l.ui.get_canvas_h();
    on_row(picture);
    assert_eq!((shown(), l.pictures_come()), (Some((340.0, 292.0)), vec![(340, 292)]));
    assert_eq!(l.ui.get_canvas_h(), closed + 292.0 + 26.0);
    // Typing goes on, and nothing is answered.
    l.write("ort");
    assert_eq!(l.ui.global::<Reminders>().get_typed(), "pasa report");
    assert_eq!(banner(&l), "Your interview is in Room 204 | Due now, 3:00 PM");
    on_row(pin);
    assert!(asked(&l).starts_with("pin the picture of Your interview is in Room 204: /tadock/reminders/"));
    assert_eq!(shown(), None);
    l.full.set(true);
    on_row(picture);
    on_row(pin);
    assert_eq!((card.get_banner_sorry().as_str(), shown().is_some()), ("10 pins already", true));
    // A wide one fits in every panel, and gets larger if there's more room.
    on_row(picture);
    l.shot.set((1200, 600));
    on_row(picture);
    assert_eq!(shown(), Some((388.0, 194.0)));
    l.ui.global::<Reminders>().invoke_pick(); // the calendar
    l.wait(400);
    assert_eq!((l.size().0, shown()), (480.0, Some((444.0, 222.0))));
    l.desk_escape();
    assert_eq!(shown(), Some((388.0, 194.0)));
    // On a low screen it covers the end of the panel, but it's all there.
    l.ui.set_screen_h(566.0);
    on_row(picture);
    l.wait(400);
    // The panel is closed, and the large card comes up with its picture closed.
    l.ui.set_screen_h(912.0);
    l.close();
    assert_eq!((l.ui.get_mode(), l.on_card(), banner(&l).as_str()), (Mode::Due, None, ""));
    assert_eq!(card.get_banner_view().picture.size().width, 0);
    card.invoke_done();
    l.close();

    // It isn't there anymore: it says so in the place of its line, for a moment.
    l.now.set("2026-12-24 14:15".parse().unwrap());
    l.remind("Pay the rent today 3pm\nGCash 0917");
    l.close();
    l.pictures.take();
    l.ui.invoke_open();
    l.wait(400);
    l.clock("2026-12-24 15:00");
    on_row(picture);
    assert_eq!((card.get_banner_sorry().as_str(), shown()), ("Picture not found", None));
    l.wait(4100);
    assert_eq!(card.get_banner_sorry(), "");
    // Done and Snooze are still where they were.
    on_banner(&l, DONE);
    assert_eq!(banner(&l), "Pay the rent | Done");
    l.close();

    // A file opens in its own app, once.
    l.now.set("2026-12-24 14:15".parse().unwrap());
    let files = Load::Files(home(&["Report.pdf"]));
    l.desk.over(&files);
    l.desk.dropped(&files, 190.0, 50.0);
    l.ui.global::<Picker>().invoke_type("today 3pm".into());
    l.ui.global::<Picker>().invoke_save();
    l.close();
    l.ui.invoke_open();
    l.wait(400);
    l.clock("2026-12-24 15:00");
    l.asked.take();
    on_row(picture);
    on_row(picture);
    assert_eq!(*l.asked.borrow(), ["open /home/ana/Report.pdf"]);
    assert_eq!(card.get_banner_sorry(), "Opening");
}

/// What is open on the shelf
impl Laptop {
    /// A snap that was kept, with these lines in it.
    fn keep(&self, lines: &str) {
        self.snap(lines);
        self.ui.global::<Snap>().invoke_keep();
        self.close();
        self.wait(6000);
    }

    fn open_shelf(&self) {
        self.close();
        self.ui.invoke_open();
        self.wait(400);
        self.tool(4);
        self.asked.borrow_mut().clear();
    }

    /// The buttons below what is open.
    fn below(&self, x: f32) {
        let save_in = if self.ui.global::<Shelf>().get_text_of() == Kept::File { 0.0 } else { 34.0 };
        self.click(x, self.size().1 - 30.0 - save_in);
    }

    fn picked(&self) -> String {
        let picker = self.ui.global::<Picker>();
        format!("{} | {} | {}", picker.get_name(), picker.get_when(), picker.get_note())
    }
}

/// Pin, Remind me and Copy picture.
const PIN: f32 = 93.0;
const REMIND: f32 = 136.0;
const COPY: f32 = 420.0;
/// What a row can do. Every row has all of them, in the same places.
const PENCIL: f32 = 170.0;
const PIN_ROW: f32 = 200.0;
const CALENDAR: f32 = 230.0;
const COPY_TEXT: f32 = 260.0;
const OPEN: f32 = 297.0;
const REMOVE: f32 = 335.0;

#[test]
fn a_snap_opens_as_a_picture() {
    let l = Laptop::new();
    let s = l.ui.global::<Shelf>();
    l.keep("Team lunch bukas 12nn");
    let file = PathBuf::from("/tadock/shelf/Team lunch.png");
    let open = || {
        l.open_shelf();
        l.wanted.take();
        l.click_row(0, OPEN);
        assert_eq!((l.ui.get_mode(), s.get_text_name().as_str()), (Mode::Text, "Team lunch"));
    };
    open();
    // The panel has the right size right away, and the picture comes a moment later, in its own pixels.
    assert_eq!(l.size(), (508.0, 292.0 + 180.0));
    assert!(s.get_looks() && s.get_both() && s.get_view().picture.size().width == 0);
    assert_eq!(l.wanted.borrow()[0].1.as_ref(), Some(&file));
    assert_eq!(l.pictures_come(), [(340, 292)]);
    assert_eq!(s.get_view().picture.size(), (340, 292).into());

    // Copy picture says so, and then TaDock closes.
    l.below(COPY);
    assert_eq!(
        (asked(&l).as_str(), s.get_picture_copied()),
        ("copy the picture /tadock/shelf/Team lunch.png", true)
    );
    assert!(!l.ui.get_takes_keys());
    l.wait(900);
    assert!(l.ui.get_small());
    // Someone goes on instead. Then it stays, and the button can be used again.
    open();
    assert!(!s.get_picture_copied());
    l.below(COPY);
    l.click(TEXT.0, TEXT.1);
    l.wait(900);
    assert_eq!((l.ui.get_mode(), s.get_picture_copied(), s.get_looks()), (Mode::Text, false, false));

    // Pin. Reading it can take a moment, and its row says that.
    open();
    let id = i64::from(s.get_rows().row_data(0).unwrap().id);
    l.below(PIN);
    assert_eq!(asked(&l), format!("open {id}: Team lunch, {}, 21", file.display()));
    assert_eq!((l.ui.get_mode(), l.shelf()[0].as_str()), (Mode::Shelf, "Team lunch | Opening | Keep"));
    l.desk.pinned(id, None);
    l.wait(400);
    assert!(l.ui.get_small());
    // There are ten already: it says so for a moment, and the picture stays open.
    open();
    l.full.set(true);
    l.below(PIN);
    assert_eq!((l.ui.get_mode(), s.get_sorry().as_str()), (Mode::Text, "10 pins already. Unpin one first."));
    l.wait(4100);
    assert_eq!(s.get_sorry(), "");
    l.full.set(false);

    // Escape and Back go to the list.
    l.desk_escape();
    assert_eq!(l.ui.get_mode(), Mode::Shelf);
    l.click_row(0, OPEN);
    l.below(40.0);
    assert_eq!(l.ui.get_mode(), Mode::Shelf);
    // Nobody looks at it anymore, so its picture takes no memory.
    l.click_row(0, OPEN);
    l.pictures_come();
    assert_eq!(s.get_view().picture.size().width, 340);
    l.ui.invoke_fold();
    l.wait(1000);
    assert_eq!(s.get_view().picture.size().width, 0);
}

#[test]
fn a_snap_of_any_size_on_the_shelf() {
    let l = Laptop::new();
    let s = l.ui.global::<Shelf>();
    l.keep("Team lunch bukas 12nn");
    l.open_shelf();
    let (w, h) = (l.ui.get_screen_w(), l.ui.get_screen_h());
    for shot in [(340, 292), (1000, 180), (4, 4), (300, 4000), (5000, 40), (1920, 1200), (3840, 2160)] {
        l.shot.set(shot);
        s.invoke_open(s.get_rows().row_data(0).unwrap().id);
        l.wait(400);
        let (own, view, size) = ((shot.0 as f32, shot.1 as f32), s.get_view(), l.size());
        // Never larger than it is, and never pulled into another shape. The buttons are on the screen.
        assert!(view.open && view.w <= own.0 && view.h <= own.1, "{shot:?}");
        let zoom = (view.w / own.0, view.h / own.1);
        assert!(((zoom.0 - zoom.1) * own.0.min(own.1)).abs() <= 1.0, "{shot:?}: {zoom:?}");
        assert!(size.0 <= w - 16.0 && size.1 <= h - 48.0 - 12.0, "{shot:?}: {size:?}");
        assert!(size.0 >= 508.0 && size.1 == view.h + 180.0, "{shot:?}: {size:?}");
        // Its text has the same width, so the button that switches stays under the mouse.
        s.invoke_look(false);
        l.wait(400);
        assert_eq!((l.size().0, l.size().1 < size.1), (size.0, view.h > 60.0), "{shot:?}");
        s.invoke_look(true);
        s.invoke_close_text();
        l.wait(400);
        assert_eq!((l.ui.get_mode(), l.size().0), (Mode::Shelf, 424.0));
    }
}

#[test]
fn a_picture_that_tadock_cannot_show() {
    let l = Laptop::new();
    let s = l.ui.global::<Shelf>();
    let picture =
        |name: &str| Load::Picture { address: String::new(), name: name.into(), bytes: b"picture".into() };
    for name in ["cat.jpg", "chart.png"] {
        l.desk.over(&picture(name));
        l.desk.dropped(&picture(name), 320.0, 50.0);
        l.close();
        l.wait(6000);
    }
    let id = |name: &str| s.get_rows().iter().find(|row| row.name == name).unwrap().id;
    // A photo from a page opens in the user's own app. One that TaDock can read shows here, and it has no text.
    l.open_shelf();
    s.invoke_open(id("cat"));
    l.wait(400);
    assert_eq!((asked(&l).as_str(), l.ui.get_mode()), ("open /tadock/shelf/cat.jpg", Mode::Shelf));
    s.invoke_open(id("chart"));
    l.wait(400);
    assert!(l.ui.get_mode() == Mode::Text && s.get_view().open && s.get_looks() && !s.get_both());
    l.desk_escape();
    // This one would take too much memory.
    l.shot.set((9000, 9000));
    s.invoke_open(id("chart"));
    l.wait(400);
    assert_eq!((asked(&l).as_str(), l.ui.get_mode()), ("open /tadock/shelf/chart.png", Mode::Shelf));
    l.wait(2000);

    // It turns out to be damaged while it's open. Then its own app may know more.
    l.shot.set((340, 292));
    let damaged = || {
        let number = l.wanted.take().last().unwrap().0;
        l.desk.drawn(number, None);
        l.wait(400);
    };
    l.asked.borrow_mut().clear();
    s.invoke_open(id("chart"));
    l.wait(400);
    damaged();
    assert_eq!((asked(&l).as_str(), l.ui.get_mode()), ("open /tadock/shelf/chart.png", Mode::Shelf));
    assert!(l.shelf().contains(&"chart | Opening | Keep".into()));
    // With a text, that one shows, and next to its name is Open picture.
    l.keep("Team lunch bukas 12nn");
    l.open_shelf();
    s.invoke_open(id("Team lunch"));
    l.wait(400);
    damaged();
    assert_eq!((l.ui.get_mode(), s.get_looks(), s.get_view().open), (Mode::Text, false, false));
    assert_eq!((s.get_text().as_str(), l.asked.borrow().len()), ("Team lunch bukas 12nn", 0));
    l.click(450.0, 24.0);
    assert_eq!(asked(&l), "open /tadock/shelf/Team lunch.png");
    // It was closed before that was known, so nothing happens.
    l.open_shelf();
    s.invoke_open(id("Team lunch"));
    l.ui.invoke_fold();
    damaged();
    assert!(l.ui.get_small() && l.asked.borrow().is_empty());
    // It was deleted: its row says so, whatever was open.
    l.open_shelf();
    l.pictures.borrow_mut().retain(|path| !path.ends_with("Team lunch.png"));
    s.invoke_open(id("Team lunch"));
    assert_eq!((l.ui.get_mode(), l.shelf()[0].as_str()), (Mode::Shelf, "Team lunch | Not found | Keep"));
}

#[test]
fn back_from_save_in_to_the_text_of_a_snap() {
    let l = Laptop::new();
    let s = l.ui.global::<Shelf>();
    l.keep("Team lunch bukas 12nn");
    l.open_shelf();
    l.click_row(0, OPEN);
    l.click(TEXT.0, TEXT.1);
    l.write(" sa Ayala");
    s.invoke_save_in();
    l.wait(400);
    assert_eq!(l.ui.get_mode(), Mode::Saving);
    l.desk_escape();
    assert_eq!((l.ui.get_mode(), s.get_looks(), s.get_both()), (Mode::Text, false, true));
    assert_eq!(s.get_text(), "Team lunch bukas 12nn sa Ayala");
    // The next time it's a picture first again, also if TaDock was closed on the other page.
    l.desk_escape();
    l.click_row(0, OPEN);
    assert!(s.get_looks());
    l.click(TEXT.0, TEXT.1);
    s.invoke_save_in();
    l.open_shelf();
    l.click_row(0, OPEN);
    assert!(s.get_looks());
}

#[test]
fn remind_me_on_the_shelf() {
    let l = Laptop::new();
    let (s, p, card) = (l.ui.global::<Shelf>(), l.ui.global::<Picker>(), l.ui.global::<Card>());
    l.desk.chosen(Wish::Shelf, &home(&["Report.pdf", "Plans", "Notes.txt", "lost.pdf"]));
    l.wait(400);
    // Every row has it, except for what is gone.
    l.click_row(0, CALENDAR);
    assert_eq!((l.ui.get_mode(), l.picked().as_str()), (Mode::Edit, "Report.pdf | Tomorrow, 9:00 AM | "));
    let thing = p.get_thing();
    assert_eq!((thing.sign, thing.button.as_str()), (Sign::File, "Open file"));
    // Back goes to the list, the way it was.
    l.desk_escape();
    assert_eq!((l.ui.get_mode(), l.shelf().len()), (Mode::Shelf, 4));
    l.write("rep");
    l.click_row(0, CALENDAR);
    p.invoke_back();
    l.wait(400);
    assert_eq!((l.ui.get_mode(), s.get_find().as_str(), l.shelf().len()), (Mode::Shelf, "rep", 1));
    l.click_row(0, CALENDAR);
    p.invoke_save();
    l.wait(400);
    assert_eq!((l.ui.get_mode(), l.said().as_str()), (Mode::Said, "Report.pdf | Tomorrow, 9 AM"));
    assert_eq!((l.names(), l.first_item().sign), (vec!["Report.pdf".to_string()], Sign::File));
    // Undo takes only the reminder away.
    card.invoke_undo();
    l.wait(400);
    assert!(l.names().is_empty());
    l.open_shelf();
    assert_eq!(l.shelf().len(), 4);
    l.click_row(1, CALENDAR);
    assert_eq!((l.picked().as_str(), p.get_thing().sign), ("Plans | Tomorrow, 9:00 AM | ", Sign::Folder));
    l.desk_escape();
    // A text file has it on its own screen. Back goes there again.
    l.click_row(2, OPEN);
    l.below(REMIND);
    assert_eq!((l.ui.get_mode(), l.picked().as_str()), (Mode::Edit, "Notes.txt | Tomorrow, 9:00 AM | "));
    l.desk_escape();
    assert_eq!((l.ui.get_mode(), s.get_text_name().as_str()), (Mode::Text, "Notes.txt"));
    l.desk_escape();
    // What isn't there anymore says so.
    s.invoke_remind(s.get_rows().row_data(3).unwrap().id);
    assert_eq!((l.ui.get_mode(), l.shelf()[3].as_str()), (Mode::Shelf, "lost.pdf | Not found | Keep"));

    // A link has the name it got here. Anything that isn't a web address could start a program, so that one is
    // only in the note.
    for (address, name, note, sign) in [
        ("https://meet.example.com/abc", "Team call", "", Sign::Link),
        ("ms-settings:network", "Wifi", "ms-settings:network", Sign::Nothing),
    ] {
        l.close();
        let link = Load::Link { address: address.into(), name: name.into() };
        l.desk.over(&link);
        l.desk.dropped(&link, 320.0, 50.0);
        l.open_shelf();
        l.click_row(0, CALENDAR);
        assert_eq!(l.picked(), format!("{name} | Tomorrow, 9:00 AM | {note}"));
        assert_eq!(p.get_thing().sign, sign);
    }
}

#[test]
fn a_text_on_the_shelf_says_when() {
    let l = Laptop::new();
    let s = l.ui.global::<Shelf>();
    let keep = |text: &str| {
        l.close();
        l.desk.over(&Load::Text(text.into()));
        l.desk.dropped(&Load::Text(text.into()), 320.0, 50.0);
    };
    let picked = || {
        l.open_shelf();
        s.invoke_remind(s.get_rows().row_data(0).unwrap().id);
        l.wait(400);
        l.picked()
    };
    keep("Meeting bukas 3pm sa Zoom");
    assert_eq!(picked(), "Meeting sa Zoom | Tomorrow, 3:00 PM | Meeting bukas 3pm sa Zoom");
    // The next day, "bukas" is today, and the day after that, it's over.
    l.now.set("2026-12-25 10:00".parse().unwrap());
    assert_eq!(picked(), "Meeting sa Zoom | Today, 3:00 PM | Meeting bukas 3pm sa Zoom");
    l.now.set("2026-12-26 10:00".parse().unwrap());
    assert_eq!(picked(), "Meeting bukas 3pm sa Zoom | Tomorrow, 9:00 AM | ");
    // Only a day: that morning. What repeats is never over.
    l.now.set("2026-12-24 14:15".parse().unwrap());
    keep("Pasa report sa lunes");
    assert_eq!(picked(), "Pasa report | Mon, Dec 28, 9:00 AM | Pasa report sa lunes");
    keep("Timesheet every friday 5pm");
    l.now.set("2026-12-30 10:00".parse().unwrap());
    assert_eq!(picked(), "Timesheet | Fri, Jan 1, 2027, 5:00 PM | Timesheet every friday 5pm");
    assert_eq!(l.ui.global::<Picker>().get_repeat(), "Every Fri");
    // Its own name stays, and a longer text goes in the note.
    l.now.set("2026-12-24 14:15".parse().unwrap());
    keep("Good day!\n\nThe meeting is on friday 9am.");
    l.open_shelf();
    let id = s.get_rows().row_data(0).unwrap().id;
    s.invoke_start_rename(id);
    s.set_new_name("For the team".into());
    s.invoke_rename(id);
    assert_eq!(picked(), "For the team | Tomorrow, 9:00 AM | Good day!\n\nThe meeting is on friday 9am.");
    keep("The code is 4417");
    assert_eq!(picked(), "The code is 4417 | Tomorrow, 9:00 AM | ");
}

#[test]
fn a_snap_on_the_shelf_becomes_a_reminder() {
    let l = Laptop::new();
    let (s, p, card) = (l.ui.global::<Shelf>(), l.ui.global::<Picker>(), l.ui.global::<Card>());
    l.keep("Team lunch bukas 12nn\nsa Ayala");
    let open = || {
        l.open_shelf();
        l.click_row(0, OPEN);
        l.wanted.take();
        l.below(REMIND);
    };
    open();
    let text = "Team lunch bukas 12nn sa Ayala"; // one line, because the picture was only that wide
    assert_eq!(l.picked(), format!("Team lunch sa Ayala | Tomorrow, 12:00 PM | {text}"));
    assert!(p.get_view().open);
    assert_eq!(l.pictures_come(), [(340, 292)]);
    // Back is the picture again. If it left the shelf meanwhile, it's the list.
    l.desk_escape();
    assert_eq!((l.ui.get_mode(), s.get_looks(), s.get_view().open), (Mode::Text, true, true));
    l.below(REMIND);
    let id = s.get_rows().row_data(0).unwrap().id;
    s.invoke_remove(id);
    l.desk_escape();
    assert_eq!((l.ui.get_mode(), l.shelf()[0].contains("Removed")), (Mode::Shelf, true));
    s.invoke_keep(id);
    // Nothing was saved until now. Then the reminder gets a picture of its own.
    assert!(l.kept().is_empty());
    open();
    p.invoke_save();
    l.wait(400);
    assert_eq!(
        (l.said().as_str(), l.kept()),
        ("Team lunch sa Ayala | Tomorrow, 12 PM", vec!["Team lunch sa Ayala.png".into()])
    );
    assert_eq!(card.get_said_sorry(), "");
    // Undo: its copy goes, and the one on the shelf stays.
    card.invoke_undo();
    l.wait(400);
    assert_eq!((l.kept().len(), l.pictures.borrow().len(), l.names().len()), (0, 1, 0));
    // The other way round: the shelf is cleared, and the reminder still has it.
    open();
    p.invoke_save();
    l.open_shelf();
    s.invoke_remove(s.get_rows().row_data(0).unwrap().id);
    l.wait(6000);
    assert!(l.shelf().is_empty());
    assert_eq!((l.kept().len(), l.pictures.borrow().len(), l.first_item().sign), (1, 1, Sign::Picture));
    l.close();
    l.clock("2026-12-25 12:00");
    assert_eq!((l.ui.get_mode(), card.get_thing().button.as_str()), (Mode::Due, "View picture"));
}

#[test]
fn a_snap_from_the_shelf_that_cannot_be_copied() {
    let l = Laptop::new();
    let (s, p, card) = (l.ui.global::<Shelf>(), l.ui.global::<Picker>(), l.ui.global::<Card>());
    let remind = |name: &str| {
        l.open_shelf();
        s.invoke_remind(s.get_rows().iter().find(|row| row.name == name).unwrap().id);
        l.wait(400);
    };
    l.keep("Team lunch bukas 12nn");
    // The disk is full, or the picture was deleted while the calendar was open. The reminder is there anyway.
    remind("Team lunch");
    l.refuses.set(Some("The disk is full."));
    p.invoke_save();
    l.wait(400);
    assert_eq!(card.get_said_sorry(), "Saved, but without its picture. The disk is full.");
    assert_eq!((l.names().len(), l.first_item().sign), (1, Sign::Nothing));
    l.refuses.set(None);
    remind("Team lunch");
    l.pictures.borrow_mut().clear();
    p.invoke_save();
    l.wait(400);
    assert_eq!(card.get_said_sorry(), "Saved, but without its picture. The picture is gone.");
    assert_eq!(l.names().len(), 2);

    // The text in it was new days ago, and only its file knows that. It may have been pinned in between.
    l.keep("Reply to Ana bukas 5pm");
    l.age.set(Some(3 * 1440));
    remind("Reply to Ana");
    assert_eq!(l.picked(), "Reply to Ana | Tomorrow, 9:00 AM | Reply to Ana bukas 5pm");
    l.age.set(Some(1440));
    remind("Reply to Ana");
    assert_eq!(l.picked(), "Reply to Ana | Today, 5:00 PM | Reply to Ana bukas 5pm");
    l.age.set(None);
    // A text that was changed goes along the way it is now.
    l.open_shelf();
    l.click_row(0, OPEN);
    l.click(TEXT.0, TEXT.1);
    l.write(" or 6pm");
    l.click(PICTURE.0, PICTURE.1);
    l.below(REMIND);
    assert_eq!(p.get_note(), "Reply to Ana bukas 5pm or 6pm");

    // A photo from a page stays a photo, and its own app shows it.
    l.close();
    let photo = Load::Picture { address: String::new(), name: "cat.jpg".into(), bytes: b"jpg".into() };
    l.desk.over(&photo);
    l.desk.dropped(&photo, 320.0, 50.0);
    remind("cat");
    let thing = p.get_thing();
    assert_eq!(
        (thing.sign, thing.name.as_str(), thing.button.as_str()),
        (Sign::Picture, "cat.jpg", "Open picture")
    );
    p.invoke_save();
    l.wait(400);
    assert!(l.kept().contains(&"cat.jpg".into()));
    l.close();
    l.asked.borrow_mut().clear();
    l.clock("2026-12-25 09:00");
    assert_eq!((card.get_name().as_str(), card.get_thing().button.as_str()), ("cat", "Open picture"));
    card.invoke_open();
    assert_eq!(asked(&l), "open /tadock/reminders/cat.jpg");
    card.invoke_done();
    l.close();
    l.ui.global::<History>().invoke_begin();
    let id = l.ui.global::<History>().get_rows().iter().find(|row| row.name == "cat").unwrap().id;
    l.ui.global::<History>().invoke_open(id);
    l.wait(400);
    assert_eq!(p.get_thing().button, "Open picture");
}

#[test]
fn remind_me_on_a_pin() {
    let l = Laptop::new();
    let (p, card) = (l.ui.global::<Picker>(), l.ui.global::<Card>());
    let snap = |name: &str, words: &str, then: &str| Reminded::Snap {
        name: name.into(),
        words: words.into(),
        picture: Pixels::new(340, 292),
        then: then.parse().unwrap(),
    };
    let lunch = snap("Lunch place", "Team lunch bukas 12nn", "2026-12-24 14:10");
    // The cat naps. The picture is the last snap, like for a new one.
    l.desk.remind_pin(&lunch);
    l.wait(400);
    assert_eq!((l.ui.get_mode(), l.ui.get_takes_keys()), (Mode::Edit, true));
    assert_eq!(l.picked(), "Lunch place | Tomorrow, 12:00 PM | Team lunch bukas 12nn");
    assert!(p.get_view().open && l.wanted.borrow()[0].1.is_none());
    // Back closes TaDock, because the pin is still on the screen.
    l.desk_escape();
    assert!(l.ui.get_small() && l.names().is_empty());
    l.desk.remind_pin(&lunch);
    p.invoke_save();
    l.wait(400);
    assert_eq!(
        (l.said().as_str(), l.kept()),
        ("Lunch place | Tomorrow, 12 PM", vec!["Lunch place.png".into()])
    );
    card.invoke_undo();
    l.wait(400);
    assert!(l.names().is_empty() && l.kept().is_empty() && l.ui.get_small());
    // It was pinned two days ago, and it has no text at all.
    l.desk.remind_pin(&snap("Lunch place", "Team lunch bukas 12nn", "2026-12-22 14:10"));
    assert_eq!(l.picked(), "Lunch place | Tomorrow, 9:00 AM | Team lunch bukas 12nn");
    l.close();
    l.desk.remind_pin(&snap("Screenshot", "", "2026-12-24 14:10"));
    assert_eq!(l.picked(), "Screenshot | Tomorrow, 9:00 AM | ");
    l.close();

    // A file or a text from the shelf is what it is on its row.
    l.desk.chosen(Wish::Shelf, &home(&["Report.pdf"]));
    l.wait(400);
    let id = l.ui.global::<Shelf>().get_rows().row_data(0).unwrap().id;
    let on = l.desk.on_shelf(id.into(), What::File, "/home/ana/Report.pdf").unwrap();
    l.desk.remind_pin(&Reminded::Kept(store::Shelved { name: "My report".into(), ..on }));
    l.wait(400);
    assert_eq!(
        (l.picked().as_str(), p.get_thing().name.as_str()),
        ("My report | Tomorrow, 9:00 AM | ", "Report.pdf")
    );
    l.desk_escape();
    assert!(l.ui.get_small());
}

/// Whatever is open or due while someone picks "Remind me" on a pin, nothing gets lost or answered.
#[test]
fn remind_me_on_a_pin_while_something_is_due() {
    let l = Laptop::new();
    let (p, card) = (l.ui.global::<Picker>(), l.ui.global::<Card>());
    let lunch = Reminded::Snap {
        name: "Lunch place".into(),
        words: String::new(),
        picture: Pixels::new(340, 292),
        then: l.now.get(),
    };
    l.ui.invoke_open();
    l.wait(400);
    l.add("drink water 3pm");
    l.close();
    l.clock("2026-12-24 15:00");
    assert_eq!(l.ui.get_mode(), Mode::Due);
    // The card makes room for the calendar, and it's on the banner until then.
    for save in [false, true] {
        l.desk.remind_pin(&lunch);
        l.wait(400);
        assert_eq!((l.ui.get_mode(), banner(&l).as_str()), (Mode::Edit, "Drink water | Due now, 3:00 PM"));
        if save {
            p.invoke_save();
            l.wait(400);
            assert_eq!(l.said(), "Lunch place | Tomorrow, 9 AM");
            l.away();
            l.wait(5100);
        } else {
            l.desk_escape();
        }
        assert_eq!((l.ui.get_mode(), card.get_name().as_str()), (Mode::Due, "Drink water"));
    }
    // The same while another time is picked for it.
    card.invoke_until();
    l.wait(400);
    l.desk.remind_pin(&lunch);
    l.wait(400);
    assert_eq!(
        (l.ui.get_mode(), p.get_name().as_str(), p.get_ok().as_str()),
        (Mode::Edit, "Lunch place", "Remind me")
    );
    l.desk_escape();
    assert_eq!((l.ui.get_mode(), card.get_name().as_str()), (Mode::Due, "Drink water"));
    card.invoke_done();
    l.wait(400);
    assert_eq!(l.names(), ["Lunch place"]);

    // Over a screen that is open, and over the card of a snap.
    l.close();
    l.open_shelf();
    l.desk.remind_pin(&lunch);
    l.wait(400);
    assert_eq!((l.ui.get_mode(), p.get_name().as_str()), (Mode::Edit, "Lunch place"));
    l.desk_escape();
    assert!(l.ui.get_small());
    l.snap("Reply to Ana 5pm");
    l.desk.remind_pin(&lunch);
    l.wait(400);
    l.desk_escape();
    assert_eq!((l.ui.get_small(), l.names().len()), (true, 1));
}

#[test]
fn which_tadock_this_is() {
    let l = Laptop::new();
    let s = l.ui.global::<Settings>();
    // Only the version was changed, or only the day.
    assert_eq!(reminders::RELEASE.0, env!("CARGO_PKG_VERSION"), "change RELEASE in reminders.rs, too");
    let day: Moment = format!("{} 10:00", reminders::RELEASE.1).parse().unwrap();
    assert!(s.get_released().starts_with(tadock_core::say::month(day.day().parts().1)));
    let age = |days: i64| {
        l.close();
        l.now.set(day.plus(days * 1440));
        l.ui.set_mode(Mode::Settings);
        l.wait(400);
        s.get_age().to_string()
    };
    // Its own day, the first month, and a clock that is wrong.
    assert_eq!((age(0), age(29), age(-200)), Default::default());
    assert_eq!(
        (age(38).as_str(), age(100).as_str(), age(800).as_str()),
        ("5 weeks old", "3 months old", "2 years old")
    );

    // One click, one page. The panel is as large as the screen allows, so the button is in its last group.
    l.ui.set_screen_h(960.0);
    l.wait(400);
    let check = 96.0 + CATS + GENERAL + KEYS + TOOLS + CHECK;
    l.point(100.0, check);
    l.asked.borrow_mut().clear();
    for _ in 0..3 {
        l.click(100.0, check);
    }
    let page = "open https://github.com/btokne-auth/tadock/releases";
    assert_eq!((l.asked.take(), s.get_opens()), (vec![page.to_string()], true));
    l.wait(1700);
    assert!(!s.get_opens());
    l.click(100.0, check);
    assert_eq!(asked(&l), page);
}

/// The user's own calendar.
impl Laptop {
    /// Picks one in the settings. 0 is none, 1 is Google, and 2 is another one.
    fn use_calendar(&self, which: i32) {
        self.ui.global::<Settings>().set_calendars(true);
        self.ui.global::<Settings>().invoke_set_calendar(which);
    }

    /// The edit screen for a new line, and after that the calendar row on it.
    fn plan(&self, line: &str) -> String {
        self.ui.invoke_open();
        self.wait(400);
        let r = self.ui.global::<Reminders>();
        r.set_typed(line.into());
        r.invoke_pick();
        self.wait(400);
        self.row()
    }

    /// Adds it, and presses Save in the calendar, too.
    fn plan_in_both(&self, line: &str) {
        self.plan(line);
        self.ui.global::<Picker>().invoke_use_calendar();
        self.wait(600);
        self.did_it();
        assert!(self.said().ends_with("| In your calendar too"), "{}", self.said());
        self.away();
        self.wait(6000);
    }

    /// One that only TaDock knows.
    fn add_reminder(&self, line: &str) {
        self.ui.invoke_open();
        self.wait(400);
        self.add(line);
    }

    /// The green button on the line.
    fn did_it(&self) {
        assert_eq!(self.ui.get_mode(), Mode::Guide);
        self.click(self.size().0 - 97.0, 22.0);
    }

    /// Opens it from the list.
    fn edit(&self, name: &str) -> String {
        self.ui.invoke_open();
        self.wait(400);
        let r = self.ui.global::<Reminders>();
        let item = r.get_items().iter().find(|item| item.name == name).expect(name);
        r.invoke_change(item.id, false);
        self.wait(400);
        self.row()
    }

    fn change(&self, name: &str, when: &str) {
        self.edit(name);
        let p = self.ui.global::<Picker>();
        p.invoke_type(when.into());
        p.invoke_save();
        self.wait(600);
    }

    fn row(&self) -> String {
        let p = self.ui.global::<Picker>();
        format!("{} | {} | {}", p.get_calendar(), p.get_calendar_line(), p.get_calendar_button())
    }

    fn question(&self) -> String {
        assert_eq!(self.ui.get_mode(), Mode::Ask);
        let a = self.ui.global::<Ask>();
        format!("{} | {} | {} | {}", a.get_title(), a.get_said(), a.get_no(), a.get_yes())
    }

    /// The small calendar in the question: "Thu 31 2:00 PM (old, crossed)".
    fn sketch(&self) -> Vec<String> {
        let row = |row: Planned| {
            let signs = [(row.old, "old"), (row.crossed, "crossed")];
            let signs: Vec<&str> = signs.into_iter().filter(|(on, _)| *on).map(|(_, sign)| sign).collect();
            let words = [&row.day, &row.number, &row.time, &row.often].map(ToString::to_string);
            let words = words.into_iter().filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
            if signs.is_empty() { words } else { format!("{words} ({})", signs.join(", ")) }
        };
        self.ui.global::<Ask>().get_rows().iter().map(row).collect()
    }

    /// The line on top: "1/2 Press [Save] in the calendar | I saved it".
    fn line(&self) -> String {
        assert_eq!(self.ui.get_mode(), Mode::Guide);
        let a = self.ui.global::<Ask>();
        let press = |press: Press| match (press.bin, press.more.is_empty()) {
            (true, _) => "[bin]".into(),
            (_, true) => format!("[{}]", press.text),
            _ => format!("[{} {}]", press.text, press.more),
        };
        let presses: Vec<String> = a.get_presses().iter().map(press).collect();
        let words = [a.get_verb().to_string(), presses.join(" "), a.get_tail().to_string()];
        let words = words.into_iter().filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
        format!("{}/{} {words} | {}", a.get_step() + 1, a.get_steps(), a.get_ok())
    }

    /// The pages that were opened since the last time, in short: "add Interview 20261231T060000Z", or "day 2026/12/31".
    fn pages(&self) -> Vec<String> {
        let sign_in = "open https://accounts.google.com/ServiceLogin?service=cl&continue=";
        let page = |asked: String| {
            let page = decoded(asked.strip_prefix(sign_in).unwrap_or(&asked));
            if let Some((_, day)) = page.split_once("/calendar/r/") {
                return day.replacen('/', " ", 1);
            }
            let part =
                |name: &str| page.split(name).nth(1).map(|rest| decoded(rest.split('&').next().unwrap()));
            let Some((name, dates)) = part("&text=").zip(part("&dates=")) else { return page };
            let rule = part("&recur=RRULE%3A").map(|rule| format!(" {rule}")).unwrap_or_default();
            format!("add {name} {}{rule}", dates.split('/').next().unwrap())
        };
        self.asked.take().into_iter().map(page).collect()
    }
}

/// Turns every %26 back into &.
fn decoded(text: &str) -> String {
    let (mut bytes, mut rest) = (Vec::new(), text.as_bytes());
    while let Some((first, more)) = rest.split_first() {
        let byte = more.get(..2).filter(|_| *first == b'%').and_then(|two| std::str::from_utf8(two).ok());
        let byte = byte.and_then(|two| u8::from_str_radix(two, 16).ok());
        bytes.push(byte.unwrap_or(*first));
        rest = if byte.is_some() { &more[2..] } else { more };
    }
    String::from_utf8(bytes).unwrap()
}

#[test]
fn a_reminder_also_goes_in_the_calendar() {
    let l = Laptop::new();
    // Nobody has to use one, so at first there's nothing to see.
    assert_eq!(l.plan("interview bukas 2pm"), " |  | ");
    l.desk_escape();
    l.ui.set_screen_h(960.0);
    l.ui.set_mode(Mode::Settings);
    l.wait(400);
    let s = l.ui.global::<Settings>();
    s.set_calendars(true);
    l.wait(100);
    l.click(373.0, tools_row(3));
    assert_eq!(s.get_calendar(), 2);
    l.click(311.0, tools_row(3));
    assert_eq!(s.get_calendar(), 1);
    l.close();

    assert_eq!(l.plan("interview bukas 2pm"), "Google Calendar |  | Add");
    l.asked.take();
    // The reminder is saved first, and a second click doesn't open a second page.
    l.click(430.0, 115.0);
    l.click(430.0, 115.0);
    assert_eq!(l.pages(), ["add Interview 20261225T060000Z"]);
    assert_eq!(
        (l.names(), l.line().as_str()),
        (vec!["Interview".into()], "1/1 Press [Save] in the calendar | I saved it")
    );
    assert_eq!(l.ui.global::<Reminders>().get_typed(), "");
    // It never takes the keyboard, and it waits for as long as it needs to.
    assert!(!l.ui.get_takes_keys());
    l.away();
    l.wait(600_000);
    assert_eq!(l.ui.get_mode(), Mode::Guide);
    // They closed the page. A click on Save opens it again, but only once.
    for _ in 0..2 {
        l.click(100.0, 22.0);
    }
    assert_eq!(l.pages(), ["add Interview 20261225T060000Z"]);
    l.did_it();
    assert_eq!((l.ui.get_mode(), l.said().as_str()), (Mode::Said, "Interview | In your calendar too"));
    assert!(!l.ui.global::<Card>().get_can_undo(), "it can't take that back in the calendar");
    l.away();
    l.wait(6000);
    assert!(l.ui.get_small());

    // Now it knows. Open shows that day, and nothing else changes.
    assert_eq!(l.edit("Interview"), "Google Calendar | Added | Open");
    l.ui.global::<Picker>().invoke_use_calendar();
    l.wait(400);
    assert_eq!((l.pages(), l.ui.get_mode()), (vec!["day 2026/12/25".to_string()], Mode::Open));
    // It was never saved there, or someone deleted it by hand.
    l.edit("Interview");
    l.click(456.0, 121.0);
    assert_eq!(l.row(), "Google Calendar |  | Add");
    l.desk_escape();
    assert_eq!(l.edit("Interview"), "Google Calendar |  | Add");
    // Without a time that is right, there's nothing to add.
    l.ui.global::<Picker>().invoke_type("today 1pm".into());
    l.ui.global::<Picker>().invoke_use_calendar();
    l.wait(400);
    assert_eq!((l.ui.get_mode(), l.pages()), (Mode::Edit, vec![]));
}

#[test]
fn stopping_before_it_is_saved_there() {
    let l = Laptop::new();
    l.use_calendar(1);
    l.plan("interview bukas 2pm");
    l.ui.global::<Picker>().invoke_use_calendar();
    l.wait(600);
    // The x: TaDock never says "Added" just because a page opened.
    l.click(l.size().0 - 21.0, 22.0);
    l.away();
    l.wait(1000);
    assert!(l.ui.get_small());
    assert_eq!(l.edit("Interview"), "Google Calendar |  | Add");
}

#[test]
fn asking_after_a_change() {
    let l = Laptop::new();
    l.use_calendar(1);
    l.plan_in_both("interview bukas 2pm");
    l.asked.take();
    let (p, a) = (l.ui.global::<Picker>(), l.ui.global::<Ask>());

    // The row already says it while the time or the name changes.
    l.edit("Interview");
    p.invoke_type("bukas 4pm".into());
    assert_eq!(l.row(), "Google Calendar | Added for 2 PM | Update");
    p.invoke_type("bukas 2pm".into());
    assert_eq!(l.row(), "Google Calendar | Added | Open");
    l.click(200.0, 32.0);
    l.write("!");
    assert_eq!(l.row(), "Google Calendar | Added with the old name | Update");
    l.press(Key::Backspace.into());
    assert_eq!(l.row(), "Google Calendar | Added | Open");
    p.invoke_pick_repeat(1);
    assert_eq!(l.row(), "Google Calendar | Added for one day only | Update");
    p.invoke_pick_repeat(0);

    // Another time. It's saved in TaDock before it asks.
    p.invoke_type("bukas 4pm".into());
    p.invoke_save();
    l.wait(100);
    assert_eq!(
        l.question(),
        "Update it in your Google Calendar too? | Saved: Interview | Not now | Update it there"
    );
    assert_eq!(l.sketch(), ["Fri 25 2:00 PM (old, crossed)", "4:00 PM"]);
    assert_eq!((a.get_from(), a.get_to(), a.get_moves()), (0, 1, true));
    assert_eq!(l.first_item().time, "4:00");
    // A second click or Enter right after the first one doesn't answer it.
    assert!(!a.get_ready());
    l.click(290.0, 198.0);
    l.press(Key::Return.into());
    assert_eq!((l.ui.get_mode(), l.pages()), (Mode::Ask, vec![]));
    // It waits. A click somewhere else doesn't close it.
    l.ui.set_aside(true);
    l.away();
    l.wait(600_000);
    assert_eq!(l.ui.get_mode(), Mode::Ask);

    // Not now: the reminder still says it. It was left alone, so the list doesn't open.
    l.click(102.0, 198.0);
    l.away();
    l.wait(1000);
    assert!(l.ui.get_small());
    assert_eq!(l.edit("Interview"), "Google Calendar | Added for 2 PM | Update");
    // Saving it again only asks if something changed that also shows there.
    p.set_note("Bring my ID".into());
    p.invoke_save();
    l.wait(600);
    assert_eq!(l.ui.get_mode(), Mode::Open);
    l.change("Interview", "bukas 5pm");
    assert_eq!(l.sketch(), ["Fri 25 2:00 PM (old, crossed)", "5:00 PM"]);
    // Escape means the same, and the list is there again, like after any other change.
    l.desk_escape();
    assert_eq!((l.ui.get_mode(), l.pages()), (Mode::Open, vec![]));
    // The same as in the calendar again: nothing to ask.
    l.change("Interview", "bukas 2pm");
    assert_eq!(l.ui.get_mode(), Mode::Open);
    assert_eq!(l.edit("Interview"), "Google Calendar | Added | Open");
}

#[test]
fn undo_on_the_question() {
    let l = Laptop::new();
    l.use_calendar(1);
    l.plan_in_both("interview bukas 2pm");
    l.asked.take();
    l.change("Interview", "bukas 4pm");
    l.click(358.0, 48.0);
    assert_eq!((l.ui.get_mode(), l.first_item().time.as_str()), (Mode::Open, "2:00"));
    assert_eq!(l.edit("Interview"), "Google Calendar | Added | Open");
    l.ui.global::<Picker>().invoke_delete();
    l.wait(600);
    assert_eq!(
        l.question(),
        "Remove it from your Google Calendar too? | Deleted: Interview | Keep it there | Remove it there"
    );
    assert_eq!((l.names().len(), l.sketch()), (0, vec!["Fri 25 2:00 PM (old)".to_string()]));
    l.click(358.0, 48.0);
    assert_eq!((l.ui.get_mode(), l.names()), (Mode::Open, vec!["Interview".into()]));
    assert_eq!(l.edit("Interview"), "Google Calendar | Added | Open");
    assert!(l.pages().is_empty(), "the calendar was never touched");
}

#[test]
fn one_step_after_the_other() {
    let l = Laptop::new();
    l.use_calendar(1);
    l.plan_in_both("interview bukas 2pm");
    l.asked.take();
    l.change("Interview", "bukas 4pm");
    // The new one first, so there's never a moment without one.
    l.click(290.0, 198.0);
    assert_eq!(l.pages(), ["add Interview 20261225T080000Z"]);
    assert_eq!(l.line(), "1/2 Press [Save] in the calendar | I saved it");
    // A double click on it doesn't jump over the next step.
    l.wait(300);
    l.did_it();
    assert_eq!(l.pages(), ["day 2026/12/25"]);
    assert_eq!(l.line(), "2/2 Click [2:00 PM Interview] [bin] | I deleted it");
    l.did_it();
    assert_eq!(l.line(), "2/2 Click [2:00 PM Interview] [bin] | I deleted it");
    l.wait(200);
    l.did_it();
    assert_eq!((l.ui.get_mode(), l.said().as_str()), (Mode::Said, "Interview | 4 PM in both"));
    l.away();
    l.wait(6000);
    assert_eq!(l.edit("Interview"), "Google Calendar | Added | Open");

    // Another day, and then only another name: that's at the same time, so the old one goes first.
    l.ui.global::<Picker>().invoke_type("dec 28 4pm".into());
    l.ui.global::<Picker>().invoke_use_calendar();
    l.wait(600);
    assert_eq!(l.line(), "1/2 Press [Save] in the calendar | I saved it", "Update doesn't ask first");
    l.did_it();
    l.wait(300);
    l.did_it();
    assert_eq!(l.said(), "Interview | Mon, 4 PM in both");
    l.away();
    l.wait(6000);
    l.asked.take();
    l.edit("Interview");
    l.ui.global::<Picker>().set_name("Interview, Room 205".into());
    l.ui.global::<Picker>().invoke_save();
    l.wait(600);
    assert_eq!(l.sketch(), ["Mon 28 4:00 PM (old)", "4:00 PM"], "nothing is crossed out but the name");
    l.click(290.0, 198.0);
    assert_eq!(l.line(), "1/2 Click [4:00 PM Interview] [bin] | I deleted it");
    l.wait(300);
    l.did_it();
    assert_eq!(l.pages(), ["day 2026/12/28", "add Interview, Room 205 20261228T080000Z"]);
    l.wait(300);
    l.did_it();
    assert_eq!(l.said(), "Interview, Room 205 | The same in both");
}

#[test]
fn stopped_halfway() {
    let l = Laptop::new();
    l.use_calendar(1);
    l.plan_in_both("interview bukas 2pm");
    l.change("Interview", "bukas 4pm");
    l.click(290.0, 198.0);
    l.wait(300);
    l.did_it();
    l.wait(300);
    l.click(l.size().0 - 21.0, 22.0); // the x
    l.away();
    l.wait(1000);
    // TaDock knows how far they got, and the row has the rest.
    assert_eq!(l.edit("Interview"), "Google Calendar | The old one is still there | Remove");
    l.desk_escape();
    // Changed once more: every old one gets its own step.
    l.asked.take();
    l.change("Interview", "bukas 6pm");
    assert_eq!(l.sketch(), ["Fri 25 2:00 PM (old, crossed)", "4:00 PM (old, crossed)", "6:00 PM"]);
    l.click(102.0, 242.0); // a row more, so the buttons are further down
    assert_eq!(l.edit("Interview"), "Google Calendar | Added for 2 PM and 4 PM | Update");
    // Changed back: only the other one has to go.
    l.ui.global::<Picker>().invoke_type("bukas 4pm".into());
    l.ui.global::<Picker>().invoke_save();
    l.wait(600);
    assert_eq!(
        l.question(),
        "Remove the old one from Google Calendar? | Saved: Interview | Not now | Remove it there"
    );
    assert_eq!(l.sketch(), ["Fri 25 2:00 PM (old)", "4:00 PM"]);
    l.click(290.0, 198.0);
    assert_eq!(l.line(), "1/1 Click [2:00 PM Interview] [bin] | I deleted it");
    l.wait(300);
    l.did_it();
    assert_eq!(
        (l.said().as_str(), l.pages()),
        ("Interview | 4 PM in both", vec!["day 2026/12/25".to_string()])
    );
    l.away();
    l.wait(6000);
    assert_eq!(l.edit("Interview"), "Google Calendar | Added | Open");
}

#[test]
fn deleted_or_done_early() {
    let l = Laptop::new();
    l.use_calendar(1);
    l.plan_in_both("interview bukas 2pm");
    l.asked.take();
    // Ticked in the list, a day before its time.
    l.ui.invoke_open();
    l.wait(400);
    l.click(30.0, 90.0);
    assert_eq!(
        l.question(),
        "Remove it from your Google Calendar too? | Done: Interview | Keep it there | Remove it there"
    );
    assert_eq!(l.ui.global::<Reminders>().get_finished(), "1 done today");
    l.wait(200);
    l.click(102.0, 154.0); // keep it
    assert_eq!((l.ui.get_mode(), l.names().len()), (Mode::Open, 0));
    // It's still in there, so putting the reminder back makes both the same again.
    let h = l.ui.global::<History>();
    h.invoke_begin();
    l.ui.invoke_open_history();
    l.wait(400);
    let id = h.get_rows().iter().find(|row| row.name == "Interview").unwrap().id;
    h.invoke_use(id);
    l.wait(400);
    assert_eq!(l.edit("Interview"), "Google Calendar | Added | Open");
    l.desk_escape();

    // Done early again, and this time it goes from the calendar, too.
    l.click(30.0, 90.0);
    l.wait(200);
    l.click(290.0, 154.0);
    assert_eq!(l.line(), "1/1 Click [2:00 PM Interview] [bin] | I deleted it");
    l.wait(300);
    l.did_it();
    assert_eq!(
        (l.said().as_str(), l.pages()),
        ("Interview | Gone in both", vec!["day 2026/12/25".to_string()])
    );
    l.away();
    l.wait(6000);
    l.ui.invoke_open();
    l.wait(400);
    h.invoke_begin();
    l.ui.invoke_open_history();
    l.wait(400);
    let id = h.get_rows().iter().find(|row| row.name == "Interview").unwrap().id;
    h.invoke_use(id);
    l.wait(400);
    assert_eq!(l.edit("Interview"), "Google Calendar |  | Add", "it isn't in there anymore");

    // Deleted, and kept there: that's the end of it.
    l.ui.global::<Picker>().invoke_use_calendar();
    l.wait(600);
    l.did_it();
    l.away();
    l.wait(6000);
    l.edit("Interview");
    l.ui.global::<Picker>().invoke_delete();
    l.wait(600);
    l.click(102.0, 154.0);
    assert_eq!((l.ui.get_mode(), l.names().len()), (Mode::Open, 0));
}

#[test]
fn nothing_to_ask() {
    let l = Laptop::new();
    l.use_calendar(1);
    // It was never added.
    l.add_reminder("water the plants bukas 7am");
    l.change("Water the plants", "bukas 8am");
    assert_eq!(l.ui.get_mode(), Mode::Open);
    // Its time has passed: due and done, snoozed, or deleted after that.
    l.plan_in_both("call Leo 3pm");
    l.plan_in_both("pasa report 4pm");
    l.clock("2026-12-24 15:00");
    assert_eq!(l.ui.get_mode(), Mode::Due);
    l.ui.global::<Card>().invoke_done();
    l.wait(400);
    assert_eq!(l.said(), "Call Leo | Done");
    assert!(l.ui.global::<Card>().get_can_undo());
    l.away();
    l.wait(6000);
    l.clock("2026-12-24 16:00");
    l.ui.global::<Card>().invoke_snooze(60);
    l.wait(6000);
    // The calendar has reminded already, so this would be a new one there.
    assert_eq!(l.edit("Pasa report"), "Google Calendar |  | Add");
    l.ui.global::<Picker>().invoke_delete();
    l.wait(600);
    assert_eq!(l.ui.get_mode(), Mode::Open);
    // One that repeats goes on in both, however often it's ticked.
    l.plan_in_both("vitamins every day 7am");
    l.ui.invoke_open();
    l.wait(400);
    let r = l.ui.global::<Reminders>();
    r.invoke_tick(r.get_items().iter().find(|item| item.name == "Vitamins").unwrap().id);
    l.wait(600);
    assert_eq!(l.ui.get_mode(), Mode::Open);
    l.wait(6000);
    assert_eq!(l.edit("Vitamins"), "Google Calendar | Added | Open");
    l.asked.take();
    l.ui.global::<Picker>().invoke_use_calendar();
    l.wait(400);
    assert_eq!(
        l.pages(),
        ["day 2026/12/26"],
        "the day that the screen says, and not the one that was ticked"
    );
    // The user doesn't want this anymore: no row, and no question.
    l.use_calendar(0);
    l.edit("Vitamins");
    assert_eq!(l.ui.global::<Picker>().get_calendar(), "");
    l.ui.global::<Picker>().invoke_delete();
    l.wait(600);
    assert_eq!(l.ui.get_mode(), Mode::Open);
}

#[test]
fn what_repeats_in_the_calendar() {
    let l = Laptop::new();
    l.use_calendar(1);
    l.plan_in_both("timesheet every friday 5pm");
    assert_eq!(l.pages().last().unwrap(), "add Timesheet 20261225T090000Z FREQ=WEEKLY;BYDAY=FR");
    // It didn't start yet, so all of it can go.
    l.change("Timesheet", "every friday 6pm");
    assert_eq!(l.sketch(), ["Fri 25 5:00 PM every Fri (old, crossed)", "6:00 PM every Fri"]);
    l.click(290.0, 198.0);
    l.wait(300);
    l.did_it();
    assert_eq!(l.line(), "2/2 Click [5:00 PM Timesheet] [bin] [All events] | I deleted it");
    l.wait(300);
    l.did_it();
    assert_eq!(l.said(), "Timesheet | The same in both");
    l.away();
    l.wait(6000);
    // Two weeks later the old days stay in the calendar.
    l.clock("2027-01-07 10:00");
    l.close();
    l.asked.take();
    l.edit("Timesheet");
    l.ui.global::<Picker>().invoke_delete();
    l.wait(600);
    l.click(290.0, 154.0);
    assert_eq!(l.line(), "1/1 Click [6:00 PM Timesheet] [bin] [This and following events] | I deleted it");
    assert_eq!(l.pages(), ["day 2027/1/8"]);
}

#[test]
fn something_else_comes_first() {
    let l = Laptop::new();
    l.use_calendar(1);
    l.add_reminder("call Leo 3pm");
    l.plan_in_both("interview bukas 2pm");
    // Something is due while TaDock asks. The question comes back after it, and never takes the keyboard for that.
    l.change("Interview", "bukas 4pm");
    let card = l.ui.global::<Card>();
    l.clock("2026-12-24 15:00");
    assert_eq!(
        (l.ui.get_mode(), card.get_name().as_str(), card.get_banner()),
        (Mode::Due, "Call Leo", false)
    );
    card.invoke_snooze(10);
    l.away();
    l.wait(6000);
    assert_eq!(
        l.question(),
        "Update it in your Google Calendar too? | Saved: Interview | Not now | Update it there"
    );
    assert!(!l.ui.get_takes_keys());
    // The same for the line. If nobody answers what is due, it's missed, like always.
    l.click(290.0, 198.0);
    assert_eq!(l.line(), "1/2 Press [Save] in the calendar | I saved it");
    l.clock("2026-12-24 15:10");
    assert_eq!(l.ui.get_mode(), Mode::Due);
    l.away();
    l.wait(61_000);
    assert_eq!(l.line(), "1/2 Press [Save] in the calendar | I saved it");
    // The list can be opened to look something up, and after that the line is back.
    l.ui.invoke_open();
    l.wait(1000);
    assert_eq!((l.ui.get_mode(), l.names().len()), (Mode::Open, 2));
    l.close();
    assert_eq!(l.line(), "1/2 Press [Save] in the calendar | I saved it");
    // So can the calendar for a pin, or a snap.
    l.desk.remind_pin(&Reminded::Kept(shelved("Room 204", "Room 204")));
    l.wait(600);
    assert_eq!(l.ui.get_mode(), Mode::Edit);
    l.desk_escape();
    l.wait(600);
    assert_eq!(l.line(), "1/2 Press [Save] in the calendar | I saved it");
    l.did_it();
    assert_eq!(l.line(), "2/2 Click [2:00 PM Interview] [bin] | I deleted it");
}

/// A text on the shelf.
fn shelved(name: &str, text: &str) -> store::Shelved {
    store::Shelved {
        id: 1,
        what: What::Text,
        name: name.into(),
        value: text.into(),
        words: String::new(),
        pin: String::new(),
        since: "2026-12-24 10:00".parse().unwrap(),
        kept: false,
        gone: false,
    }
}

#[test]
fn closing_the_question_and_the_line() {
    let l = Laptop::new();
    l.use_calendar(1);
    l.plan_in_both("interview bukas 2pm");
    l.asked.take();
    // A click on the cat closes it, and that's a no.
    l.change("Interview", "bukas 4pm");
    l.close();
    assert!(l.ui.get_small());
    assert_eq!(l.edit("Interview"), "Google Calendar | Added for 2 PM | Update");
    l.desk_escape();
    // Opening TaDock with the shortcut is a no, too.
    l.change("Interview", "bukas 5pm");
    l.ui.set_aside(true);
    l.ui.invoke_open();
    l.wait(600);
    assert_eq!(l.ui.get_mode(), Mode::Open);
    l.close();
    assert!(l.ui.get_small());
    // A click on the cat also stops the line.
    l.edit("Interview");
    l.ui.global::<Picker>().invoke_use_calendar();
    l.wait(600);
    l.close();
    assert!(l.ui.get_small());
    assert_eq!(l.pages(), ["add Interview 20261225T090000Z"]);
    assert_eq!(l.edit("Interview"), "Google Calendar | Added for 2 PM | Update");
    // Turning it off in the settings ends whatever is still open.
    l.ui.global::<Picker>().invoke_use_calendar();
    l.wait(600);
    l.ui.invoke_open();
    l.use_calendar(0);
    l.close();
    assert!(l.ui.get_small());
}

#[test]
fn another_calendar_app() {
    let l = Laptop::new();
    l.use_calendar(2);
    assert_eq!(l.plan("dentist bukas 2pm"), "Your calendar |  | Add");
    l.asked.take();
    l.ui.global::<Picker>().invoke_use_calendar();
    l.wait(600);
    let asked = l.asked.take();
    let (file, open) = (&asked[0], &asked[1]);
    assert_eq!((asked.len(), open.as_str()), (2, "open /downloads/Dentist.ics"));
    let part = |file: &str, name: &str| {
        let line = file.lines().find(|line| line.starts_with(name)).unwrap();
        line[name.len()..].trim().to_string()
    };
    assert!(file.starts_with("save Dentist.ics: BEGIN:VCALENDAR"));
    assert_eq!((part(file, "DTSTART:"), part(file, "SEQUENCE:")), ("20261225T060000Z".into(), "0".into()));
    let id = part(file, "UID:");
    assert_eq!(l.line(), "1/1 Save [Dentist] in your calendar | I saved it");
    // The same file opens again, if it's still there.
    l.wait(1200);
    l.click(100.0, 22.0);
    assert_eq!(l.asked.take(), ["open /downloads/Dentist.ics"]);
    l.did_it();
    l.away();
    l.wait(6000);
    // TaDock can't open that app on the right day, so there's no button for it.
    assert_eq!(l.edit("Dentist"), "Your calendar | Added | ");

    // A change is a new file with the same ID and a higher number. Some apps then change the old one, and others don't.
    l.change("Dentist", "dec 28 2pm");
    assert_eq!(l.question(), "Update it in your calendar too? | Saved: Dentist | Not now | Update it there");
    l.asked.take();
    l.click(290.0, 198.0);
    let file = l.asked.borrow()[0].clone();
    assert_eq!((part(&file, "UID:"), part(&file, "SEQUENCE:")), (id.clone(), "1".into()));
    l.wait(300);
    l.did_it();
    assert_eq!(l.line(), "2/2 Delete [Fri, Dec 25, 2:00 PM Dentist] if it’s there | I looked");
    l.asked.take();
    l.click(200.0, 22.0);
    assert!(l.asked.take().is_empty(), "there's nothing to open");
    l.wait(300);
    l.did_it();
    assert_eq!(l.said(), "Dentist | Mon, 2 PM in both");
    l.away();
    l.wait(6000);
    l.edit("Dentist");
    l.ui.global::<Picker>().invoke_delete();
    l.wait(600);
    assert_eq!(
        l.question(),
        "Remove it from your calendar too? | Deleted: Dentist | Keep it there | Remove it there"
    );
    l.click(290.0, 154.0);
    assert_eq!(l.line(), "1/1 Delete [Mon, Dec 28, 2:00 PM Dentist] in your calendar | I deleted it");

    // No app here opens such a file. Then its folder opens, for a calendar on a web page.
    l.wait(300);
    l.did_it();
    l.away();
    l.wait(6000);
    l.has_app.set(false);
    l.plan("laba sa linggo 8am");
    l.asked.take();
    l.ui.global::<Picker>().invoke_use_calendar();
    l.wait(600);
    assert_eq!(l.asked.borrow()[1], "open /downloads");
    assert_eq!(l.line(), "1/1 Import [Laba.ics] into your calendar | I saved it");
    l.click(l.size().0 - 21.0, 22.0);
    // The file can't be saved at all. The reminder is there, and TaDock doesn't pretend anything else.
    l.refuses.set(Some("The disk is full."));
    l.plan("water the plants bukas 7am");
    l.ui.global::<Picker>().invoke_use_calendar();
    l.wait(600);
    assert_eq!(l.ui.get_mode(), Mode::Open);
    assert!(l.names().contains(&"Water the plants".into()));
    assert_eq!(l.edit("Water the plants"), "Your calendar |  | Add");
}

#[test]
fn another_one_is_picked_later() {
    let l = Laptop::new();
    l.use_calendar(1);
    l.plan_in_both("interview bukas 2pm");
    // What was added to Google stays with Google.
    l.use_calendar(2);
    assert_eq!(l.edit("Interview"), "Google Calendar | Added | Open");
    l.asked.take();
    l.ui.global::<Picker>().invoke_type("bukas 4pm".into());
    l.ui.global::<Picker>().invoke_use_calendar();
    l.wait(600);
    assert_eq!(l.pages(), ["add Interview 20261225T080000Z"]);
    l.click(l.size().0 - 21.0, 22.0);
    // Anything else goes to the new one.
    assert_eq!(l.plan("dentist bukas 5pm"), "Your calendar |  | Add");
}

#[test]
fn done_again_while_it_is_in_the_calendar() {
    let l = Laptop::new();
    l.use_calendar(1);
    l.plan_in_both("interview bukas 2pm");
    l.ui.invoke_open();
    l.wait(400);
    l.click(30.0, 90.0);
    l.wait(200);
    l.click(102.0, 154.0); // keep it there
    // A click on its name opens it, to do it again. What is in the calendar comes along.
    let h = l.ui.global::<History>();
    let open = || {
        h.invoke_begin();
        l.ui.invoke_open_history();
        l.wait(400);
        h.invoke_open(h.get_rows().iter().find(|row| row.name == "Interview").unwrap().id);
        l.wait(400);
    };
    open();
    assert_eq!(l.row(), "Google Calendar | Added | Open");
    l.ui.global::<Picker>().invoke_save();
    l.wait(600);
    assert_eq!(l.edit("Interview"), "Google Calendar | Added | Open");
    l.desk_escape();
    // Only one of them can have it.
    open();
    assert_eq!(l.row(), "Google Calendar |  | Add");
}

#[test]
fn a_snap_in_the_calendar_keeps_its_picture() {
    let l = Laptop::new();
    l.use_calendar(1);
    l.snap("Interview in Room 204\nDec 26, 2:00 PM\nBring your ID");
    l.ui.global::<Snap>().invoke_edit();
    l.wait(400);
    assert_eq!(l.row(), "Google Calendar |  | Add");
    l.ui.global::<Picker>().invoke_use_calendar();
    l.wait(600);
    // Only the name, the time and the repeat go there.
    assert_eq!(l.pages(), ["add Interview in Room 204 20261226T060000Z"]);
    l.did_it();
    l.away();
    l.wait(6000);
    assert_eq!((l.kept().len(), l.first_item().sign), (1, Sign::Picture));
    // Deleted, and TaDock still asks: Undo needs the picture, whatever happens meanwhile.
    l.edit("Interview in Room 204");
    l.ui.global::<Picker>().invoke_delete();
    l.wait(600);
    l.desk.tidy_up(Path::new("/nowhere"));
    assert_eq!(l.kept().len(), 1);
    l.click(358.0, 48.0);
    assert_eq!((l.names().len(), l.kept().len()), (1, 1));
    l.edit("Interview in Room 204");
    l.ui.global::<Picker>().invoke_delete();
    l.wait(600);
    l.click(102.0, 154.0);
    assert!(l.kept().is_empty(), "nobody needs it anymore");
}

#[test]
fn changed_while_the_line_is_open() {
    let l = Laptop::new();
    l.use_calendar(1);
    let (p, a) = (l.ui.global::<Picker>(), l.ui.global::<Ask>());
    l.plan("interview bukas 2pm");
    p.invoke_use_calendar();
    l.wait(600);
    // The time was wrong, so they correct it in TaDock. TaDock doesn't know if the page was saved already.
    l.change("Interview", "bukas 4pm");
    assert_eq!(l.ui.get_mode(), Mode::Open);
    l.close();
    assert_eq!(l.line(), "1/1 Press [Save] in the calendar | I saved it");
    l.wait(200);
    // It was, with the old time. So that's not "In your calendar too".
    l.asked.take();
    l.did_it();
    assert_eq!(
        l.question(),
        "Update it in your Google Calendar too? | Changed meanwhile: Interview | Not now | Update it there"
    );
    assert_eq!(l.sketch(), ["Fri 25 2:00 PM (old, crossed)", "4:00 PM"]);
    assert!(!a.get_can_undo() && !l.ui.get_takes_keys());
    l.click(358.0, 48.0); // where Undo would be
    assert_eq!((l.ui.get_mode(), l.pages()), (Mode::Ask, vec![]));
    l.click(290.0, 198.0);
    l.wait(300);
    l.did_it();
    l.wait(300);
    l.did_it();
    assert_eq!(l.said(), "Interview | 4 PM in both");
    l.away();
    l.wait(6000);

    // The same if it was deleted meanwhile. A reminder that is only its text now is nothing to ask about.
    l.edit("Interview");
    p.invoke_type("bukas 5pm".into());
    p.invoke_use_calendar();
    l.wait(600);
    l.edit("Interview");
    p.set_note("Bring my ID".into());
    p.invoke_save();
    l.wait(600);
    l.close();
    assert_eq!(l.line(), "1/2 Press [Save] in the calendar | I saved it");
    l.wait(200);
    l.did_it();
    assert_eq!(l.line(), "2/2 Click [4:00 PM Interview] [bin] | I deleted it");
    l.wait(200);
    l.did_it();
    assert_eq!(l.said(), "Interview | 5 PM in both");
    l.away();
    l.wait(6000);
    l.plan("dentist bukas 9am");
    p.invoke_use_calendar();
    l.wait(600);
    l.edit("Dentist");
    p.invoke_delete();
    l.wait(600);
    assert_eq!(l.ui.get_mode(), Mode::Open, "as far as TaDock knows, it isn't in there");
    l.close();
    l.wait(200);
    l.did_it();
    assert_eq!(
        l.question(),
        "Remove it from your Google Calendar too? | Not in TaDock anymore: Dentist | Keep it there | Remove it there"
    );
    l.asked.take();
    l.wait(200);
    l.click(290.0, 154.0);
    assert_eq!(l.pages(), ["day 2026/12/25"]);
    l.wait(300);
    l.did_it();
    assert_eq!(l.said(), "Dentist | Gone in both");
}

#[test]
fn its_time_comes_while_tadock_asks() {
    let l = Laptop::new();
    l.use_calendar(1);
    let card = l.ui.global::<Card>();
    // Moved to later, and nobody answered until then. Both times are over, so there's nothing left to ask.
    l.plan_in_both("call Leo 2:30pm");
    l.change("Call Leo", "3pm");
    l.clock("2026-12-24 15:00");
    assert_eq!((l.ui.get_mode(), card.get_name().as_str()), (Mode::Due, "Call Leo"));
    card.invoke_done();
    l.wait(400);
    assert_eq!(l.said(), "Call Leo | Done");
    l.away();
    l.wait(6000);
    assert!(l.ui.get_small());

    // Moved to earlier. The calendar would still remind them at the old time.
    l.plan_in_both("pasa report 5pm");
    l.change("Pasa report", "4pm");
    l.clock("2026-12-24 16:00");
    assert_eq!((l.ui.get_mode(), card.get_name().as_str()), (Mode::Due, "Pasa report"));
    card.invoke_snooze(10);
    l.away();
    l.wait(6000);
    assert_eq!(
        l.question(),
        "Remove the old one from Google Calendar? | Saved: Pasa report | Not now | Remove it there"
    );
    assert_eq!(l.sketch(), ["Thu 24 5:00 PM (old)"]);
    assert!(!l.ui.global::<Ask>().get_can_undo() && !l.ui.get_takes_keys());
    l.click(102.0, 154.0);
    l.away();
    l.wait(1000);
    assert!(l.ui.get_small(), "it was left alone, so the list doesn't open");
    // Done, also ten minutes later: now it's about the whole thing.
    l.clock("2026-12-24 16:10");
    card.invoke_done();
    l.wait(600);
    assert_eq!(
        l.question(),
        "Remove it from your Google Calendar too? | Done: Pasa report | Keep it there | Remove it there"
    );
    assert!(!l.ui.get_takes_keys());
    l.asked.take();
    l.click(290.0, 154.0);
    assert_eq!(
        (l.pages(), l.line().as_str()),
        (vec!["day 2026/12/24".to_string()], "1/1 Click [5:00 PM Pasa report] [bin] | I deleted it")
    );
    // Nobody looks at the line until that time is over, too. Then it's gone after the next thing that is due.
    l.close();
    l.add_reminder("laba 6pm");
    l.plan_in_both("gym 7pm");
    l.change("Gym", "7:30pm");
    l.wait(200);
    l.click(290.0, 198.0);
    assert_eq!(l.ui.get_mode(), Mode::Guide);
    for (time, name) in [("18:00", "Laba"), ("19:30", "Gym")] {
        assert_eq!(l.line(), "1/2 Press [Save] in the calendar | I saved it");
        l.clock(&format!("2026-12-24 {time}"));
        assert_eq!((l.ui.get_mode(), card.get_name().as_str()), (Mode::Due, name));
        card.invoke_done();
        l.away();
        l.wait(6000);
    }
    assert!(l.ui.get_small());
}

#[test]
fn done_when_the_calendar_has_more_days() {
    let l = Laptop::new();
    l.use_calendar(1);
    let card = l.ui.global::<Card>();
    l.plan_in_both("vitamins every day 3pm");
    // Only once in TaDock now, and the user didn't want to change the calendar.
    l.edit("Vitamins");
    l.ui.global::<Picker>().invoke_pick_repeat(0);
    l.ui.global::<Picker>().invoke_save();
    l.wait(600);
    assert_eq!(l.sketch(), ["Thu 24 3:00 PM every day (old)", "3:00 PM once"]);
    l.click(102.0, 198.0);
    l.close();
    // Something else is due at the same time. That comes first, and then the question.
    l.add_reminder("call Leo 3pm");
    l.close();
    l.clock("2026-12-24 15:00");
    let first = card.get_name();
    card.invoke_done();
    l.away();
    l.wait(6000);
    assert_eq!(l.ui.get_mode(), Mode::Due);
    assert_ne!(card.get_name(), first);
    card.invoke_done();
    l.away();
    l.wait(6000);
    assert_eq!(
        l.question(),
        "Remove it from your Google Calendar too? | Done: Vitamins | Keep it there | Remove it there"
    );
    l.click(290.0, 154.0);
    assert_eq!(l.line(), "1/1 Click [3:00 PM Vitamins] [bin] [This and following events] | I deleted it");
}

/// It was due before the user went on with something else, so it still waits for its answer after that.
#[test]
fn what_is_due_waits_behind_everything_else() {
    let l = Laptop::new();
    l.use_calendar(1);
    l.plan_in_both("interview tomorrow 2pm");
    l.add_reminder("call Ana 3pm");
    l.close();
    let due = |l: &Laptop| (l.ui.get_mode(), l.ui.global::<Card>().get_name().to_string());
    let ana = (Mode::Due, "Call Ana".to_string());
    l.clock("2026-12-24 15:00");
    assert_eq!(due(&l), ana);
    // Another reminder was changed meanwhile, and the calendar follows. It shows below the question.
    l.change("Interview", "tomorrow 4pm");
    assert_eq!((l.ui.get_mode(), banner(&l).as_str()), (Mode::Ask, "Call Ana | Due now, 3:00 PM"));
    l.ui.global::<Ask>().invoke_answer(true);
    l.wait(400);
    assert_eq!((l.ui.get_mode(), banner(&l).as_str()), (Mode::Guide, ""));
    for _ in 0..2 {
        l.wait(600);
        l.did_it();
    }
    l.wait(400);
    assert_eq!(l.said(), "Interview | 4 PM in both");
    l.away();
    l.wait(6000);
    assert_eq!(due(&l), ana);
    // It's in the list again after "Not now", and on the banner.
    l.change("Interview", "tomorrow 5pm");
    l.ui.global::<Ask>().invoke_answer(false);
    l.wait(400);
    assert_eq!((l.ui.get_mode(), banner(&l).as_str()), (Mode::Open, "Call Ana | Due now, 3:00 PM"));
    l.ui.invoke_fold();
    l.wait(400);

    // The same after a new reminder from the shelf.
    l.clock("2026-12-24 15:10");
    l.change("Call Ana", "3:20pm");
    l.close();
    l.clock("2026-12-24 15:20");
    assert_eq!(due(&l), ana);
    l.ui.invoke_open();
    l.desk.chosen(Wish::Shelf, &home(&["Report.pdf"]));
    l.ui.global::<Shelf>().invoke_begin();
    l.ui.invoke_open_shelf();
    l.wait(400);
    let shelf = l.ui.global::<Shelf>();
    shelf.invoke_remind(shelf.get_rows().row_data(0).unwrap().id);
    l.wait(600);
    l.ui.global::<Picker>().invoke_save();
    l.wait(400);
    assert_eq!(l.said(), "Report.pdf | Tomorrow, 9 AM");
    l.away();
    l.wait(6000);
    assert_eq!(due(&l), ana);
    // Ticked in the list, it's over. The next one that is due has its own card.
    l.add_reminder("water the plants 3:30pm");
    l.ui.global::<Reminders>().invoke_tick(2);
    l.desk.chosen(Wish::Shelf, &home(&["Notes.pdf"]));
    l.ui.global::<Shelf>().invoke_begin();
    l.ui.invoke_open_shelf();
    l.wait(400);
    shelf.invoke_remind(shelf.get_rows().row_data(0).unwrap().id);
    l.wait(600);
    l.ui.global::<Picker>().invoke_save();
    l.wait(400);
    l.away();
    l.wait(6000);
    assert_ne!(l.ui.get_mode(), Mode::Due);
    l.clock("2026-12-24 15:30");
    assert_eq!(due(&l), (Mode::Due, "Water the plants".into()));
}

/// Setting the alarm again never puts off one that is due in that same moment.
#[test]
fn it_rings_while_something_else_is_saved() {
    let l = Laptop::new();
    let next = || l.desk.next_wake().map(|m| m.to_string()).unwrap_or_default();
    l.ui.invoke_open();
    l.add("call Leo 3pm");
    l.clock("2026-12-24 14:55");
    assert_eq!(next(), "2026-12-24 15:00");
    // 3 PM came, but TaDock was still busy with this one when the alarm rang.
    l.now.set("2026-12-24 15:00".parse().unwrap());
    l.add("pay the rent tomorrow 9am");
    assert_eq!((next().as_str(), l.sounds.get()), ("2026-12-24 15:00", 0));
    l.clock("2026-12-24 15:00");
    assert_eq!((banner(&l).as_str(), l.sounds.get()), ("Call Leo | Due now, 3:00 PM", 1));
    assert_eq!(next(), "2026-12-25 00:00");

    // One that comes back with Undo after its time.
    on_banner(&l, DONE);
    l.add("buy milk 4pm");
    l.desk.next_wake();
    let r = l.ui.global::<Reminders>();
    let milk = r.get_items().iter().find(|item| item.name == "Buy milk").unwrap().id;
    r.invoke_change(milk, false);
    l.ui.global::<Picker>().invoke_delete();
    l.now.set("2026-12-24 16:00".parse().unwrap());
    r.invoke_undo_delete(milk);
    assert_eq!(next(), "2026-12-24 16:00");
}

/// It came due while another one was open. Saving that one asks about the calendar, and it stays in sight.
#[test]
fn due_right_before_the_question() {
    let l = Laptop::new();
    l.use_calendar(1);
    l.plan_in_both("interview tomorrow 2pm");
    l.add_reminder("call Ana 3pm");
    l.add_reminder("water the plants 3:10pm");
    l.edit("Interview");
    l.clock("2026-12-24 15:00");
    let due = "Call Ana | Due now, 3:00 PM";
    assert_eq!((l.ui.get_mode(), banner(&l).as_str()), (Mode::Edit, due));
    let p = l.ui.global::<Picker>();
    p.invoke_type("tomorrow 4pm".into());
    p.invoke_save();
    l.wait(600);
    assert_eq!((l.ui.get_mode(), banner(&l).as_str()), (Mode::Ask, due));
    // It can be answered right there, and the question stays.
    on_banner(&l, DONE);
    assert_eq!((l.ui.get_mode(), banner(&l).as_str()), (Mode::Ask, "Call Ana | Done"));
    l.wait(5200);
    assert_eq!((l.ui.get_mode(), banner(&l).as_str()), (Mode::Ask, ""));
    // The next one that is due comes first, and then the question is back.
    l.clock("2026-12-24 15:10");
    assert_eq!((l.ui.get_mode(), l.ui.global::<Card>().get_name().as_str()), (Mode::Due, "Water the plants"));
    l.ui.global::<Card>().invoke_done();
    l.away();
    l.wait(6000);
    assert_eq!((l.ui.get_mode(), banner(&l).as_str()), (Mode::Ask, ""));
}

/// Types all of a field again, the way it comes from Slint.
fn retype(l: &Laptop, name: Option<&str>, note: Option<&str>) {
    let p = l.ui.global::<Picker>();
    if let Some(name) = name {
        p.set_name(name.into());
        p.invoke_name_typed();
    }
    if let Some(note) = note {
        p.set_note(note.into());
        p.invoke_note_typed();
    }
    l.wait(100);
}

/// A file was dropped on "Remind me". It suggests tomorrow, 9 AM.
fn drop_report(l: &Laptop) {
    l.desk.over(&Load::Files(vec!["C:/Report.pdf".into()]));
    l.desk.dropped(&Load::Files(vec!["C:/Report.pdf".into()]), 200.0, 60.0);
    l.wait(400);
    assert_eq!(l.ui.get_mode(), Mode::Edit);
}

#[test]
fn a_time_in_the_name() {
    let l = Laptop::new();
    let p = l.ui.global::<Picker>();
    let list = || l.ui.global::<Reminders>().get_items();
    drop_report(&l);
    assert_eq!(p.get_when(), "Tomorrow, 9:00 AM");
    assert!(!p.get_can_undo_time());

    retype(&l, Some("Report.pdf in 2 mins"), None);
    assert_eq!((p.get_when().as_str(), p.get_can_undo_time()), ("Today, 2:17 PM", true));
    // The words are gone again, and so is that time.
    retype(&l, Some("Report.pdf in"), None);
    assert_eq!((p.get_when().as_str(), p.get_can_undo_time()), ("Tomorrow, 9:00 AM", false));
    // Undo leaves the words in the name, also when it goes on.
    retype(&l, Some("Report.pdf bukas 3pm"), None);
    assert_eq!(p.get_when(), "Tomorrow, 3:00 PM");
    p.invoke_undo_time();
    retype(&l, Some("My Report.pdf bukas 3pm"), None);
    assert_eq!(p.get_when(), "Tomorrow, 9:00 AM");
    p.invoke_save();
    l.wait(400);
    assert_eq!(l.said(), "My Report.pdf bukas 3pm | Tomorrow, 9 AM");

    // Picked by hand after that: the hand wins, and the words still go.
    drop_report(&l);
    retype(&l, Some("Report.pdf in 2 mins"), None);
    p.invoke_step(5);
    assert_eq!((p.get_when().as_str(), p.get_can_undo_time()), ("Today, 2:20 PM", false));
    retype(&l, Some("The Report.pdf in 2 mins"), None);
    assert_eq!(p.get_when(), "Today, 2:20 PM");
    p.invoke_save();
    l.wait(400);
    assert_eq!(l.said(), "The Report.pdf | 2:20 PM");

    // Only a time: the name from before stays. It took a while, so it counts from now.
    drop_report(&l);
    retype(&l, Some("in 2 min"), None);
    l.now.set("2026-12-24 14:21".parse().unwrap());
    p.invoke_save();
    l.wait(400);
    assert_eq!(l.said(), "Report.pdf | 2:23 PM");

    // It's over, or there is no such day. Nothing changes, and the first one says why.
    drop_report(&l);
    retype(&l, Some("Report.pdf today 1pm"), None);
    assert_eq!((p.get_when().as_str(), p.get_hint().as_str()), ("Tomorrow, 9:00 AM", "1 PM has passed"));
    assert!(!p.get_bad());
    retype(&l, Some("Report.pdf feb 30"), None);
    assert_eq!(p.get_when(), "Tomorrow, 9:00 AM");
    assert_ne!(p.get_hint(), "1 PM has passed");
    p.invoke_save();
    l.wait(400);
    assert_eq!(l.said(), "Report.pdf feb 30 | Tomorrow, 9 AM");

    // One that is already in the list. Only a new time leaves its day alone.
    let id = list().iter().find(|i| i.name == "Report.pdf feb 30").unwrap().id;
    l.ui.global::<Reminders>().invoke_change(id, true);
    retype(&l, Some("Report every day 4pm"), None);
    assert_eq!((p.get_when().as_str(), p.get_repeat().as_str()), ("Today, 4:00 PM", "Every day"));
    p.invoke_undo_time();
    assert_eq!((p.get_when().as_str(), p.get_repeat().as_str()), ("Tomorrow, 9:00 AM", "Once"));
    retype(&l, Some("Report 4pm"), None);
    assert_eq!(p.get_when(), "Tomorrow, 4:00 PM");
    p.invoke_save();
    l.wait(400);
    assert!(l.names().contains(&"Report".to_string()), "{:?}", l.names());
}

#[test]
fn a_time_in_the_note() {
    let l = Laptop::new();
    let p = l.ui.global::<Picker>();
    drop_report(&l);
    retype(&l, None, Some("gate closes"));
    assert_eq!(p.get_offer(), "");
    retype(&l, None, Some("gate closes in 2 min"));
    assert_eq!((p.get_offer().as_str(), p.get_when().as_str()), ("Use today, 2:17 PM", "Tomorrow, 9:00 AM"));
    // Looking at another week isn't an answer.
    p.invoke_page(1);
    p.invoke_page(-1);
    assert_eq!(p.get_offer(), "Use today, 2:17 PM");
    // A minute later, too.
    l.now.set("2026-12-24 14:16".parse().unwrap());
    l.ui.invoke_look_again();
    assert_eq!(p.get_offer(), "Use today, 2:18 PM");
    p.invoke_use_time();
    assert_eq!((p.get_when().as_str(), p.get_offer().as_str()), ("Today, 2:18 PM", ""));
    assert!(p.get_can_undo_time());
    p.invoke_undo_time();
    assert_eq!(p.get_when(), "Tomorrow, 9:00 AM");
    retype(&l, None, Some("gate closes bukas 2pm"));
    assert_eq!(p.get_offer(), "Use 2 PM");
    // Picking one by hand is an answer, too. And the note stays as it is.
    p.invoke_pick_hour(3);
    assert_eq!((p.get_when().as_str(), p.get_offer().as_str()), ("Tomorrow, 3:00 PM", ""));
    p.invoke_save();
    l.wait(400);
    assert_eq!(l.said(), "Report.pdf | Tomorrow, 3 PM");
    let id = l.ui.global::<Reminders>().get_items().row_data(0).unwrap().id;
    l.ui.global::<Reminders>().invoke_change(id, false);
    assert_eq!((p.get_note().as_str(), p.get_offer().as_str()), ("gate closes bukas 2pm", ""));
    p.invoke_back();

    // The text of a snap is full of times, and none of them asks.
    l.snap("1:58 PM\nTeam lunch bukas 12nn\nsee you at 5pm");
    l.ui.global::<Snap>().invoke_edit();
    assert_eq!(p.get_offer(), "");
    let note = format!("{}\nin 2 min", p.get_note());
    retype(&l, None, Some(&note));
    assert_eq!(p.get_offer(), "Use today, 2:18 PM");
}

/// Clicks in another window, the way Windows says it.
fn elsewhere(l: &Laptop) {
    l.away();
    if l.ui.get_stays_open() {
        l.ui.set_aside(true);
    } else if l.ui.get_takes_keys() {
        l.ui.invoke_fold();
    }
    l.wait(500);
}

#[test]
fn a_reminder_that_is_not_saved_yet() {
    let l = Laptop::new();
    let p = l.ui.global::<Picker>();
    drop_report(&l);
    retype(&l, Some("Read the report in 45 min"), Some("chapter 5"));
    // Opening its file puts another window in front. This stays, and then waits on the line.
    elsewhere(&l);
    assert_eq!((l.ui.get_mode(), p.get_name().as_str()), (Mode::Edit, "Read the report in 45 min"));
    l.wait(58_000);
    assert_eq!(l.ui.get_mode(), Mode::Edit);
    l.wait(3000);
    assert_eq!((l.ui.get_mode(), l.pill().as_str()), (Mode::Rest, "Read the report | Not saved yet"));
    l.wait(600_000);
    assert_eq!(l.ui.get_mode(), Mode::Rest);
    // Back where it was. Clicking the cat is the same as clicking the line, and closes it again.
    l.click(100.0, 18.0);
    assert_eq!((l.ui.get_mode(), p.get_when().as_str()), (Mode::Edit, "Today, 3:00 PM"));
    assert_eq!((p.get_note().as_str(), p.get_thing().name.as_str()), ("chapter 5", "Report.pdf"));
    l.ui.invoke_fold();
    l.wait(500);
    l.ui.invoke_open();
    assert_eq!((l.ui.get_mode(), p.get_note().as_str()), (Mode::Edit, "chapter 5"));
    // Something else was dropped before this was saved: both of them wait.
    l.ui.invoke_fold();
    l.wait(500);
    let call = Load::Text("call Leo bukas 3pm".into());
    l.desk.over(&call);
    l.desk.dropped(&call, 200.0, 60.0);
    l.wait(400);
    l.ui.invoke_fold();
    l.away();
    l.wait(500);
    assert_eq!(l.pill(), "Call Leo | Not saved yet");
    l.click(100.0, 18.0);
    p.invoke_save();
    l.away();
    l.wait(6000);
    assert_eq!(l.pill(), "Read the report | Not saved yet");
    // Its time went by meanwhile.
    l.now.set("2026-12-24 15:10".parse().unwrap());
    l.click(100.0, 18.0);
    assert_eq!((p.get_when().as_str(), p.get_hint().as_str()), ("Today, 4:00 PM", "3 PM has passed"));
    p.invoke_save();
    l.away();
    l.wait(6000);
    assert_eq!((l.ui.get_mode(), l.names()), (Mode::Nap, vec!["Read the report".into(), "Call Leo".into()]));

    // One from the list. If it's done or deleted meanwhile, there's nothing left to save.
    let r = l.ui.global::<Reminders>();
    let id = l.first_item().id;
    l.ui.invoke_open();
    r.invoke_change(id, true);
    elsewhere(&l);
    l.wait(500);
    assert_eq!(l.ui.get_mode(), Mode::Nap, "nothing was changed, so this just closes");
    l.ui.invoke_open();
    r.invoke_change(id, true);
    retype(&l, Some("Read all of it"), None);
    l.ui.invoke_fold();
    l.away();
    l.wait(500);
    assert_eq!(l.pill(), "Read all of it | Not saved yet");
    l.clock("2026-12-24 16:00");
    l.ui.global::<Card>().invoke_done();
    l.away();
    l.wait(6000);
    assert_eq!((l.ui.get_mode(), l.pill().as_str()), (Mode::Nap, "Call Leo | Tomorrow, 3 PM"));
}

#[test]
fn back_can_be_taken_back() {
    let l = Laptop::new();
    let (p, card) = (l.ui.global::<Picker>(), l.ui.global::<Card>());
    let r = l.ui.global::<Reminders>();
    let banner = || format!("{} | {}", card.get_banner_name(), card.get_banner_said());
    l.ui.invoke_open();
    l.add("submit form 5pm");
    r.invoke_change(1, true);
    p.invoke_back();
    assert!(!card.get_banner(), "nothing was changed");
    r.invoke_change(1, true);
    retype(&l, Some("Submit the long form"), Some("page 2"));
    l.desk_escape();
    assert_eq!((l.ui.get_mode(), card.get_banner()), (Mode::Open, true));
    assert_eq!(banner(), "Submit the long form | Not saved");
    card.invoke_banner_undo();
    l.wait(100);
    assert_eq!((l.ui.get_mode(), p.get_name().as_str()), (Mode::Edit, "Submit the long form"));
    assert_eq!((p.get_note().as_str(), card.get_banner()), ("page 2", false));
    // Undo while something else is open: both are still there.
    p.invoke_back();
    r.invoke_change(1, true);
    retype(&l, Some("Another name"), None);
    card.invoke_banner_undo();
    assert_eq!(p.get_name(), "Submit the long form");
    l.ui.invoke_fold();
    l.wait(500);
    l.ui.invoke_open();
    assert_eq!(p.get_name(), "Submit the long form");
    p.invoke_back();
    l.close();
    l.ui.invoke_open();
    assert_eq!(p.get_name(), "Another name");
    p.invoke_back();
    l.wait(6000);
    r.invoke_change(1, true);
    retype(&l, Some("Submit the long form"), Some("page 2"));
    // After a few seconds it's gone, and nothing waits on the line.
    p.invoke_back();
    l.wait(6000);
    assert!(!card.get_banner());
    l.close();
    assert_eq!((l.ui.get_mode(), l.names()), (Mode::Nap, vec!["Submit form".to_string()]));

    // From the card of a snap. That one still needs its answer.
    let snap = l.ui.global::<Snap>();
    l.snap("Team lunch bukas 12nn");
    snap.invoke_edit();
    retype(&l, Some("Team dinner"), None);
    p.invoke_back();
    l.wait(100);
    assert_eq!((l.ui.get_mode(), banner().as_str()), (Mode::Snapped, "Team dinner | Not saved"));
    card.invoke_banner_undo();
    assert_eq!((l.ui.get_mode(), p.get_name().as_str()), (Mode::Edit, "Team dinner"));
    p.invoke_save();
    l.wait(400);
    assert_eq!((l.said().as_str(), l.kept().len()), ("Team dinner | Tomorrow, 12 PM", 1));

    // "Snooze until" remembers what was picked there, for as long as that one is due.
    l.away();
    l.wait(6000);
    l.clock("2026-12-24 17:00");
    card.invoke_until();
    p.invoke_type("jan 5 8am".into());
    p.invoke_back();
    assert_eq!(l.ui.get_mode(), Mode::Due);
    card.invoke_until();
    assert_eq!(p.get_when(), "Tue, Jan 5, 2027, 8:00 AM");
    elsewhere(&l);
    l.wait(61_000);
    assert_eq!(l.ui.get_mode(), Mode::Due);
    card.invoke_until();
    p.invoke_save();
    assert_eq!(l.said(), "Submit form | Jan 5, 8 AM");
}

#[test]
fn a_snap_waits_for_its_answer() {
    let l = Laptop::new();
    let (p, snap) = (l.ui.global::<Picker>(), l.ui.global::<Snap>());
    l.snap("Team lunch bukas 12nn");
    l.away();
    l.wait(61_000);
    assert_eq!((l.ui.get_mode(), l.pill().as_str()), (Mode::Rest, "Team lunch | Your snap"));
    assert!(l.desk.snap_waits());
    // The list is still one click on the cat away.
    l.ui.invoke_open();
    assert_eq!(l.ui.get_mode(), Mode::Open);
    l.close();
    l.click(100.0, 18.0);
    assert_eq!((l.ui.get_mode(), l.found().as_str()), (Mode::Snapped, "Team lunch | Tomorrow, 12:00 PM"));
    // Changed and not saved: it has its own picture from then on, and the snap itself is answered.
    snap.invoke_edit();
    retype(&l, Some("Team dinner"), None);
    l.ui.invoke_fold();
    l.wait(500);
    assert_eq!((l.pill().as_str(), l.desk.snap_waits()), ("Team dinner | Not saved yet", false));
    assert_eq!(l.kept().len(), 1);
    // Another snap doesn't change that one. And the snap after it puts it on the shelf.
    l.snap("Quiz friday 10am");
    l.ui.invoke_fold();
    l.desk.shelve_snap();
    l.away();
    l.wait(500);
    assert_eq!((l.pill().as_str(), l.kept().len()), ("Team dinner | Not saved yet", 1));
    let shelf = l.ui.global::<Shelf>();
    shelf.invoke_begin();
    assert_eq!(shelf.get_rows().row_data(0).unwrap().name, "Quiz");
    l.click(100.0, 18.0);
    assert!(p.get_view().open);
    p.invoke_save();
    l.away();
    l.wait(6000);
    assert_eq!((l.ui.get_mode(), l.names(), l.kept().len()), (Mode::Nap, vec!["Team dinner".to_string()], 1));

    // Copying the text of a snap is an answer.
    l.snap("Wifi: guest1234");
    snap.invoke_copy();
    l.away();
    l.wait(62_000);
    assert_eq!((l.ui.get_mode(), l.desk.snap_waits()), (Mode::Nap, false));
}

#[test]
fn what_is_due_comes_back_after_a_panel() {
    let l = Laptop::new();
    let (card, case) = (l.ui.global::<Card>(), l.ui.global::<LetterCase>());
    l.ui.invoke_open();
    l.add("submit form 3pm");
    l.close();
    l.clock("2026-12-24 15:00");
    assert_eq!(l.ui.get_mode(), Mode::Due);
    // Case opens in front of its card, and the banner says it there.
    l.ui.invoke_open_case();
    case.set_text("SUBMIT YOUR TIMESHEETS".into());
    l.wait(400);
    assert!(card.get_banner());
    // The text isn't copied yet, so it stays next to the other window. After a minute the card is back.
    elsewhere(&l);
    l.wait(5000);
    assert_eq!((l.ui.get_mode(), card.get_banner()), (Mode::Case, true));
    l.wait(57_000);
    assert_eq!((l.ui.get_mode(), card.get_name().as_str()), (Mode::Due, "Submit form"));
    assert_eq!(case.get_text(), "SUBMIT YOUR TIMESHEETS");
    // Ignored for another minute, it's on the line until someone answers.
    l.wait(61_000);
    assert_eq!((l.ui.get_mode(), l.pill().as_str()), (Mode::Rest, "Submit form | Missed 3:00 PM"));
    l.click(100.0, 18.0);
    card.invoke_done();
    l.away();
    l.wait(6000);
    assert_eq!(l.ui.get_mode(), Mode::Nap);

    // A line in the list that wasn't added.
    let r = l.ui.global::<Reminders>();
    l.ui.invoke_open();
    l.write("call the bank");
    elsewhere(&l);
    assert_eq!(l.ui.get_mode(), Mode::Open);
    l.wait(61_000);
    assert_eq!((l.ui.get_mode(), l.pill().as_str()), (Mode::Rest, "call the bank | Not added yet"));
    l.click(100.0, 18.0);
    assert_eq!((l.ui.get_mode(), r.get_typed().as_str()), (Mode::Open, "call the bank"));
    r.set_typed("".into());
    r.invoke_hear("".into());
    elsewhere(&l);
    l.wait(500);
    assert_eq!(l.ui.get_mode(), Mode::Nap);
}

#[test]
fn saving_a_picture_anywhere() {
    let l = Laptop::new();
    let (s, p, snap) = (l.ui.global::<Shelf>(), l.ui.global::<Picker>(), l.ui.global::<Snap>());
    let made = l.ui.global::<Convert>();
    // From the card of a snap. It stays, because the snap can still become a reminder.
    l.snap("Team lunch bukas 12nn");
    l.click(392.0 - 94.0, 36.0);
    assert_eq!(asked(&l), "save the snap");
    assert_eq!((l.ui.get_mode(), snap.get_sorry().as_str()), (Mode::Snapped, "Saved in your Downloads"));
    l.wait(5000);
    assert_eq!(l.found(), "Team lunch | Tomorrow, 12:00 PM");
    // It's a file now, so it doesn't wait on the line.
    l.away();
    l.wait(62_000);
    assert_eq!((l.ui.get_mode(), l.desk.snap_waits()), (Mode::Nap, false));

    // From the shelf, in the folder that is picked there.
    l.keep("Team lunch bukas 12nn");
    l.open_shelf();
    l.click_row(0, OPEN);
    l.asked.take();
    s.invoke_save_in();
    l.wait(400);
    assert_eq!(l.ui.get_mode(), Mode::Saving);
    l.ui.global::<Saving>().invoke_choose();
    l.wait(400);
    l.desk.chosen(Wish::Folder, &["/work/Snaps".into()]);
    l.wait(400);
    assert_eq!((l.ui.get_mode(), s.get_looks()), (Mode::Text, true));
    l.asked.take();
    l.below(210.0);
    assert_eq!(asked(&l), "save /tadock/shelf/Team lunch.png");
    assert_eq!((l.ui.get_mode(), made.get_where().as_str()), (Mode::Made, "In Snaps"));
    assert_eq!((made.get_made().as_str(), made.get_made_ending().as_str()), ("Team lunch", ".png"));
    // It didn't work, for example because the disk is full. The screen stays.
    l.ui.invoke_card_over();
    l.open_shelf();
    l.click_row(0, OPEN);
    l.refuses.set(Some("The disk is full."));
    l.below(210.0);
    assert_eq!(l.ui.get_mode(), Mode::Text);
    l.refuses.set(None);

    // From the large picture of a reminder.
    s.invoke_remind_open();
    l.wait(400);
    p.invoke_look();
    l.wait(400);
    l.asked.take();
    p.invoke_save_picture();
    l.wait(100);
    assert_eq!(
        (asked(&l).as_str(), p.get_sorry().as_str()),
        ("save /tadock/shelf/Team lunch.png", "Saved in Snaps")
    );
}

#[test]
fn every_row_has_the_same_buttons() {
    let l = Laptop::new();
    let s = l.ui.global::<Shelf>();
    let link = Load::Link { address: "https://example.com".into(), name: "Team call".into() };
    l.desk.over(&link);
    l.desk.dropped(&link, 320.0, 50.0);
    l.ui.invoke_card_over();
    l.keep("Wifi: guest1234");
    l.desk.chosen(Wish::Shelf, &home(&["Report.docx", "Notes.txt", "Photo.jpg"]));
    l.wait(400);
    for row in 0..5 {
        l.open_shelf();
        l.click_row(row, CALENDAR);
        assert_eq!(l.ui.get_mode(), Mode::Edit, "row {row}");
        l.desk_escape();
        l.click_row(row, PENCIL);
        let on = s.get_rows().row_data(row as usize).unwrap();
        assert!(on.renaming, "row {row}");
        l.press(Key::Return.into());
        l.ui.invoke_fold();
        l.wait(300);
    }
}

#[test]
fn no_calendar_for_now() {
    let l = Laptop::new();
    let (r, p) = (l.ui.global::<Reminders>(), l.ui.global::<Picker>());
    // It was picked in a build where that was possible, and a reminder went in there.
    l.use_calendar(1);
    l.ui.invoke_open();
    l.add("interview tomorrow 2pm");
    r.invoke_change(1, false);
    p.invoke_use_calendar();
    l.wait(600);
    l.ui.global::<Ask>().invoke_next();
    l.wait(6000);
    let s = l.ui.global::<Settings>();
    s.set_calendars(false);
    l.ui.invoke_open();
    r.invoke_change(1, false);
    assert_eq!(p.get_calendar(), "");
    p.invoke_type("tomorrow 4pm".into());
    p.invoke_save();
    l.wait(400);
    assert_eq!(l.ui.get_mode(), Mode::Open, "nothing asks about the calendar");
    r.invoke_tick(1);
    assert_eq!(l.ui.get_mode(), Mode::Open);
}
