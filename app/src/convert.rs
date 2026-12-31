//! Converting files: the Convert screen, the card for a file that is dropped on the cat, and the cards that
//! say how the new file is doing.
//!
//! Like in `reminders.rs`, there is no Windows code in here, so it can be tested anywhere. The computer
//! does the work, and says how it goes with `News`.

use crate::reminders::{Computer, Wish, on};
use crate::saving::Saving;
use crate::shelf::Load;
use crate::{Convert, Dropped, Mode, Names, TaDock};
use slint::{ComponentHandle, Global, ModelRc, SharedString, Timer, VecModel};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};
use tadock_core::convert::{Kind, Trouble, Way};
use tadock_core::{files, letters};

/// "Making Report.pdf" shows at least this long, so it doesn't only flash.
const LEAST: Duration = Duration::from_millis(700);
/// How long "That name is taken" shows.
const SAY: Duration = Duration::from_secs(4);
/// How long every picture in a moving GIF shows, in hundredths of a second.
const WAITS: [u32; 4] = [20, 50, 100, 200];
/// More pictures than this don't go into one file.
const MOST: usize = 100;

/// How a conversion is going.
#[derive(Clone, PartialEq, Debug)]
pub enum News {
    /// From 0 to 1.
    Part(f32),
    /// Word or Excel shows a message, and waits for an answer.
    Asks,
    /// The new file, or a folder with this many pictures. `beside`: it's next to the original.
    Made {
        path: PathBuf,
        count: usize,
        beside: bool,
    },
    Failed(Why),
}

/// Why there is no new file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    NoWord,
    NoExcel,
    /// It's there, but it couldn't do it.
    Word,
    Excel,
    Damaged,
    Locked,
    Empty,
    TooBig,
    /// The file was moved or deleted in the meantime.
    Gone,
    /// Another app is using it, or Windows doesn't allow it.
    NoReading,
    NoSaving,
    Full,
    TookTooLong,
    /// The PDF tools of Windows. Some versions of Windows leave them out.
    NoPages,
    /// Windows doesn't know this kind of picture, or it's damaged.
    NoPicture,
    /// The text reader of Windows doesn't work here.
    NoReader,
    Stopped,
    Other,
}

impl Why {
    const ALL: [(Why, &'static str); 18] = [
        (Why::NoWord, "no-word"),
        (Why::NoExcel, "no-excel"),
        (Why::Word, "word"),
        (Why::Excel, "excel"),
        (Why::Damaged, "damaged"),
        (Why::Locked, "locked"),
        (Why::Empty, "empty"),
        (Why::TooBig, "too-big"),
        (Why::Gone, "gone"),
        (Why::NoReading, "no-reading"),
        (Why::NoSaving, "no-saving"),
        (Why::Full, "full"),
        (Why::TookTooLong, "took-too-long"),
        (Why::NoPages, "no-pages"),
        (Why::NoPicture, "no-picture"),
        (Why::NoReader, "no-reader"),
        (Why::Stopped, "stopped"),
        (Why::Other, "other"),
    ];

    /// One word, for the copy of TaDock that does the work.
    pub fn code(self) -> &'static str {
        Why::ALL.iter().find(|(why, _)| *why == self).map_or("other", |(_, code)| code)
    }

    pub fn from_code(code: &str) -> Why {
        Why::ALL.iter().find(|(_, other)| *other == code).map_or(Why::Other, |(why, _)| *why)
    }

    /// For a row of the shelf, or in the place of a pin's name.
    pub fn in_short(self) -> &'static str {
        match self {
            Why::Locked => "It has a password",
            Why::Empty => "There’s nothing in it",
            Why::TooBig => "It’s too big",
            Why::Gone => "Not found",
            Why::NoReading => "Another app is using it",
            Why::NoPages => "This Windows has no PDF tools",
            Why::TookTooLong => "It took too long",
            _ => "Can’t open it",
        }
    }

    /// `many`: this was about a few pictures.
    fn say(self, many: bool) -> &'static str {
        match self {
            Why::NoPicture if many => "Windows can’t open one of these pictures.",
            Why::Gone if many => "One of them isn’t there anymore.",
            Why::NoReading if many => "Another app is using one of them.",
            Why::TooBig if many => "Together, they are too big.",
            Why::NoWord => "Word isn’t on this laptop.",
            Why::NoExcel => "Excel isn’t on this laptop.",
            Why::Word => "Word couldn’t open this file.",
            Why::Excel => "Excel couldn’t open this file.",
            Why::Damaged => "The file is damaged, or it’s another kind of file.",
            Why::Locked => "This file is protected.",
            Why::Empty => "There’s no text in it.",
            Why::TooBig => "This file is too big.",
            Why::Gone => "The file isn’t there anymore.",
            Why::NoReading => "Another app is using the file.",
            Why::NoSaving => "Windows doesn’t allow saving there.",
            Why::Full => "There’s no space left on the disk.",
            Why::TookTooLong => "It took too long.",
            Why::NoPages => "This Windows has no PDF tools.",
            Why::NoPicture => "Windows can’t open this picture.",
            Why::NoReader => "Windows can’t read text in pictures here.",
            Why::Stopped | Why::Other => "Something went wrong.",
        }
    }
}

impl From<Trouble> for Why {
    fn from(trouble: Trouble) -> Why {
        match trouble {
            Trouble::Damaged => Why::Damaged,
            Trouble::Locked => Why::Locked,
            Trouble::TooBig => Why::TooBig,
            Trouble::Empty => Why::Empty,
        }
    }
}

/// What is on the Convert screen, and what it becomes.
#[derive(Clone, PartialEq)]
struct Chosen {
    /// One file, or a few pictures in the order of their names.
    files: Vec<PathBuf>,
    from: Kind,
    to: Kind,
}

impl Chosen {
    /// What it can become, the one that people want most first.
    fn choices(&self) -> &'static [Kind] {
        if self.many() { &[Kind::Gif, Kind::Pdf] } else { self.from.choices() }
    }

    fn many(&self) -> bool {
        self.files.len() > 1
    }

    /// "Report.docx", or "4 pictures".
    fn name(&self) -> String {
        if self.many() { format!("{} pictures", self.files.len()) } else { name(&self.files[0]) }
    }

    /// What the new file is good for. This shows before anything starts.
    fn about(&self) -> &'static str {
        use Kind::*;
        match (self.from, self.to) {
            (_, Gif) if self.many() => "One GIF that moves, in the order of their names",
            (_, Pdf) if self.many() => "One PDF, with a picture on every page",
            (_, Docx) => "A Word file, so you can edit it",
            (Png | Jpg | Photo, Pdf) => "A PDF with this picture in it",
            (_, Pdf) => "Looks the same everywhere, to send or to print",
            (Pdf, Png) => "Every page as a picture, in a new folder",
            (Gif, Png) => "Every picture in it, in a new folder",
            (_, Png) => "Stays sharp, but the file is bigger",
            (_, Jpg) => "A smaller file, good for photos",
            (_, Gif) => "Stands still. Choose more pictures for one that moves",
            (Png | Jpg | Photo, Txt) => "The words that Windows can read in the picture",
            (_, Txt) => "Only the words, without the design",
            (_, Md) => "The words, with marks for titles and lists",
            _ => "",
        }
    }
}

/// How people call this kind of file.
fn called(kind: Kind) -> String {
    if kind == Kind::Docx { "Word".into() } else { kind.ending().to_uppercase() }
}

/// Files that are becoming another one.
#[derive(Clone)]
struct Job {
    number: u32,
    what: Chosen,
}

/// What a dragged file can become when it's let go.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zone {
    /// Text can't be converted, so that place is for a new snippet then.
    Snippet,
    Convert,
    Remind,
    Keep,
}

pub struct Converter {
    me: Weak<Converter>,
    ui: slint::Weak<TaDock>,
    computer: Rc<dyn Computer>,
    /// Where the new files go.
    saving: Rc<Saving>,
    /// What is on the Convert screen. It stays there until it's converted or changed.
    chosen: RefCell<Option<Chosen>>,
    job: RefCell<Option<Job>>,
    started: Cell<Option<Instant>>,
    count: Cell<u32>,
    /// How they ended. They wait here while TaDock is busy with something else.
    ended: RefCell<Vec<(Job, News)>>,
    /// The user picked these while TaDock was busy.
    picked: RefCell<Vec<PathBuf>>,
    /// The new file, for Open and for changing its name.
    made: RefCell<Option<PathBuf>>,
    /// Its name before it was changed, for Undo.
    made_before: RefCell<Option<PathBuf>>,
    /// Where it is, in words.
    place: RefCell<String>,
    /// The card says for a moment why something didn't work. The number says which time that is.
    excuse: Cell<u32>,
    /// What was open before a file came over the cat.
    before: Cell<Option<Mode>>,
}

/// The last part of the path: "Report.docx".
pub fn name(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

/// "Report" and ".docx". Names like ".gitignore" and folders have no ending.
pub fn parts(path: &Path) -> (String, String) {
    let whole = name(path);
    match whole.rfind('.') {
        Some(at) if at > 0 && !path.is_dir() => (whole[..at].into(), whole[at..].into()),
        _ => (whole, String::new()),
    }
}

/// A long name of a file, for this much room. Its middle is left out, so its ending and the three letters before
/// that always show: "Screenshot 2026…105.txt".
fn fit(name: &str, room: f32, size: f32, weight: i32) -> String {
    let ending = name.rfind('.').filter(|at| *at > 0 && name.len() - at < 8).unwrap_or(name.len());
    let last = name[..ending].char_indices().rev().nth(2).map_or(0, |(at, _)| at);
    letters::fit(name, last, (room - 2.0) / size, weight)
}

/// One file of a kind that TaDock knows, or a few pictures.
fn can_convert(load: &Load) -> bool {
    let Load::Files(files) = load else { return false };
    let kind = |file: &PathBuf| Kind::of(&name(file)).filter(|_| !file.is_dir());
    match &files[..] {
        [one] => kind(one).is_some(),
        many => many.len() <= MOST && many.iter().all(|file| kind(file).is_some_and(Kind::is_picture)),
    }
}

/// Something is on the screen that has to be finished or answered first.
fn is_taken(mode: Mode) -> bool {
    use Mode::*;
    matches!(mode, Due | Missed | Aim | Snapped | Edit | Snippet | Dropped)
}

impl Converter {
    pub fn new(ui: &TaDock, computer: Rc<dyn Computer>, saving: Rc<Saving>) -> Rc<Converter> {
        let converter = Rc::new_cyclic(|me| Converter {
            me: me.clone(),
            ui: ui.as_weak(),
            computer,
            saving,
            chosen: RefCell::default(),
            job: RefCell::default(),
            started: Cell::new(None),
            count: Cell::new(0),
            ended: RefCell::default(),
            picked: RefCell::default(),
            made: RefCell::default(),
            made_before: RefCell::default(),
            place: RefCell::default(),
            excuse: Cell::new(0),
            before: Cell::new(None),
        });
        on!(converter, ui.global::<Convert>(),
            on_begin => |me| me.show();
            on_choose => |me| me.choose();
            on_pick => |me, i| me.pick(i as usize);
            on_start => |me| me.start_chosen();
            on_stop => |me| me.stop();
            on_open => |me| me.open();
            on_rename => |me| me.rename();
            on_undo_rename => |me| me.undo_rename();
            on_use_instead => |me| me.use_instead();
            on_close => |me| me.close();
        );
        ui.global::<Names>().on_fit(|name, room, size, weight| fit(&name, room, size, weight).into());
        converter
    }

    fn ui(&self) -> TaDock {
        self.ui.upgrade().expect("the window is gone")
    }

    fn later(&self, wait: Duration, act: impl FnOnce(&Converter) + 'static) {
        let me = self.me.clone();
        Timer::single_shot(wait, move || {
            if let Some(converter) = me.upgrade() {
                act(&converter);
            }
        });
    }

    fn next_number(&self) -> u32 {
        self.count.set(self.count.get() + 1);
        self.count.get()
    }

    // The Convert screen

    fn show(&self) {
        let ui = self.ui();
        let screen = Convert::get(&ui);
        screen.set_over(false);
        screen.set_busy(self.job.borrow().is_some());
        let chosen = self.chosen.borrow();
        let Some(what) = chosen.as_ref() else { return screen.set_name("".into()) };
        let choices = what.choices();
        let names: Vec<SharedString> = choices.iter().map(|kind| called(*kind).into()).collect();
        screen.set_kinds(ModelRc::new(VecModel::from(names)));
        screen.set_picked(choices.iter().position(|kind| *kind == what.to).unwrap_or(0) as i32);
        screen.set_about(what.about().into());
        screen.set_action(format!("Convert to {}", called(what.to)).into());
        screen.set_moving(what.many() && what.to == Kind::Gif);
        screen.set_name(what.name().into());
    }

    /// Lets the user pick a file. The panel folds, so it's never in front of that window.
    fn choose(&self) {
        self.computer.choose(Wish::Convert);
        self.ui().invoke_fold();
    }

    /// The user picked files in the window of Windows. None if they changed their mind.
    pub fn picked(&self, files: &[PathBuf]) {
        let ui = self.ui();
        if files.is_empty() {
            // The file that was there is still there.
            if ui.get_small() && self.chosen.borrow().is_some() {
                self.show();
                ui.invoke_open_convert();
            }
        } else if is_taken(ui.get_mode()) {
            *self.picked.borrow_mut() = files.into();
        } else {
            self.chosen(files);
        }
    }

    /// The user picked files, or dropped some on Convert. Nothing starts yet.
    pub fn chosen(&self, files: &[PathBuf]) {
        let ui = self.ui();
        let kind = |path: &PathBuf| Kind::of(&name(path)).filter(|_| !path.is_dir());
        let screen = Convert::get(&ui);
        let sorry = |what: &str, why: &str| {
            screen.set_problem(what.into());
            screen.set_why(why.into());
            screen.set_instead("".into());
            ui.set_menu(false);
            ui.set_mode(Mode::Problem);
        };
        let Some(from) = files.first().and_then(kind) else {
            return sorry("Can’t convert this one", "TaDock knows Word, Excel, PDF, pictures and text.");
        };
        let mut what = Chosen { files: files.into(), from, to: from };
        if what.many() {
            if !files.iter().all(|file| kind(file).is_some_and(Kind::is_picture)) {
                return sorry("One file at a time", "Only pictures can become one file together.");
            }
            if files.len() > MOST {
                return sorry("Too many pictures", "TaDock takes up to 100 at a time.");
            }
            what.files.sort_by(|a, b| files::in_order(&name(a), &name(b)));
        }
        // The first one that will work on this laptop.
        let choices = what.choices();
        let works = |to: &&Kind| self.computer.has(from.way(**to));
        what.to = *choices.iter().find(works).unwrap_or(&choices[0]);
        *self.chosen.borrow_mut() = Some(what);
        self.show();
        ui.invoke_open_convert();
    }

    /// Picks what it becomes. Still nothing starts.
    fn pick(&self, i: usize) {
        if let Some(what) = self.chosen.borrow_mut().as_mut()
            && let Some(to) = what.choices().get(i)
        {
            what.to = *to;
        }
        self.show();
    }

    fn start_chosen(&self) {
        let what = self.chosen.borrow().clone();
        if let Some(what) = what.filter(|_| self.job.borrow().is_none()) {
            self.start(what);
        }
    }

    fn start(&self, what: Chosen) {
        let number = self.next_number();
        let job = Job { number, what: what.clone() };
        *self.job.borrow_mut() = Some(job.clone());
        self.started.set(Some(Instant::now()));
        let ui = self.ui();
        let screen = Convert::get(&ui);
        let Chosen { files, from, to } = &what;
        let stem = match what.many() {
            true => files::together(&files.iter().map(|file| parts(file).0).collect::<Vec<_>>()),
            false => parts(&files[0]).0,
        };
        // The pages of a PDF and the frames of a GIF become more than one.
        let pictures = *to == Kind::Png && matches!(from, Kind::Pdf | Kind::Gif);
        let new = if pictures { "pictures".into() } else { format!("{stem}.{}", to.ending()) };
        screen.set_making(format!("Making {new}").into());
        screen.set_part(0.05);
        ui.set_menu(false);
        ui.set_aside(false);
        ui.set_mode(Mode::Making);
        let wait = WAITS[screen.get_speed() as usize % WAITS.len()];
        match from.way(*to) {
            Way::Word if !self.computer.has(Way::Word) => self.end(job, News::Failed(Why::NoWord)),
            Way::Excel if !self.computer.has(Way::Excel) => self.end(job, News::Failed(Why::NoExcel)),
            _ => self.computer.convert(number, files, *to, wait, self.saving.folder().as_deref()),
        }
    }

    /// The computer says how it goes. `number` is which conversion it is about.
    pub fn news(&self, number: u32, news: News) {
        let Some(job) = self.job.borrow().clone().filter(|job| job.number == number) else { return };
        let ui = self.ui();
        let screen = Convert::get(&ui);
        match news {
            News::Part(part) => screen.set_part(part.clamp(screen.get_part(), 1.0)),
            News::Asks => {
                let app = if job.what.from.way(job.what.to) == Way::Excel { "Excel" } else { "Word" };
                screen.set_making(format!("{app} has a question for you").into());
            }
            ended => {
                screen.set_part(1.0);
                self.end(job, ended);
            }
        }
    }

    fn end(&self, job: Job, news: News) {
        let since = self.started.get().map_or(LEAST, |at| at.elapsed());
        let number = job.number;
        let act = move |me: &Converter| {
            if me.job.borrow().as_ref().is_some_and(|job| job.number == number) {
                me.job.take();
                Convert::get(&me.ui()).set_busy(false);
                // This file is done, so the next time the screen starts empty.
                if matches!(news, News::Made { .. }) {
                    me.chosen.borrow_mut().take_if(|what| what.files == job.what.files);
                }
                if news != News::Failed(Why::Stopped) {
                    me.ended.borrow_mut().push((job, news));
                }
                if me.ui().get_mode() == Mode::Making {
                    me.ui().set_mode(Mode::Rest);
                }
                me.ui().invoke_next_card();
            }
        };
        // Let the card be there for a moment first.
        self.later(LEAST.saturating_sub(since).max(Duration::from_millis(1)), act);
    }

    fn stop(&self) {
        let Some(job) = self.job.take() else { return };
        self.computer.stop_converting();
        self.started.set(None);
        // Back to where it started, with the same file.
        *self.chosen.borrow_mut() = Some(job.what);
        self.show();
        self.ui().invoke_open_convert();
    }

    /// Nothing else is on: shows the file that was picked, or how a conversion ended.
    pub fn show_card(&self) {
        let picked = self.picked.take();
        if !picked.is_empty() {
            return self.chosen(&picked);
        }
        if self.ended.borrow().is_empty() {
            return;
        }
        let (job, news) = self.ended.borrow_mut().remove(0);
        let ui = self.ui();
        let screen = Convert::get(&ui);
        ui.set_menu(false);
        match news {
            News::Made { path, count, beside } => {
                let folder = if beside { "Next to the original".into() } else { self.place_of(&path) };
                let where_ = match count {
                    0 | 1 => folder,
                    many => format!("{many} pictures, {}{}", folder[..1].to_lowercase(), &folder[1..]),
                };
                self.show_made(path, where_);
            }
            News::Failed(why) => {
                let Chosen { from, to, .. } = job.what;
                let what = match to {
                    Kind::Docx => "Word file",
                    Kind::Pdf => "PDF",
                    Kind::Png if from == Kind::Pdf => "pictures",
                    Kind::Png => "PNG",
                    Kind::Jpg => "JPG",
                    Kind::Gif => "GIF",
                    _ => "text",
                };
                screen.set_problem(format!("Can’t make the {what}").into());
                screen.set_why(why.say(job.what.many()).into());
                // Without Word or Excel there is still the text.
                let office = matches!(from.way(to), Way::Word | Way::Excel);
                let blocked =
                    matches!(why, Why::Locked | Why::Gone | Why::NoReading | Why::NoSaving | Why::Full);
                let text = office && !blocked && from.choices().contains(&Kind::Txt);
                screen.set_instead(if text { "Save as TXT".into() } else { "".into() });
                *self.chosen.borrow_mut() = Some(job.what);
                ui.set_mode(Mode::Problem);
            }
            News::Part(_) | News::Asks => {}
        }
    }

    fn use_instead(&self) {
        let what = self.chosen.borrow().clone();
        match what {
            Some(what) => self.start(Chosen { to: Kind::Txt, ..what }),
            None => self.close(),
        }
    }

    // The new file

    /// A text was saved as a file of its own.
    pub fn saved(&self, path: &Path) {
        self.show_made(path.into(), self.place_of(path));
    }

    /// The folder that this file is in, in words.
    pub fn place_of(&self, path: &Path) -> String {
        let folder = path.parent().unwrap_or(path);
        let downloads = self.computer.downloads().is_some_and(|downloads| downloads == folder);
        if downloads { "In your Downloads".into() } else { format!("In {}", name(folder)) }
    }

    fn show_made(&self, path: PathBuf, place: String) {
        *self.made.borrow_mut() = Some(path);
        self.made_before.take();
        self.show_name();
        let ui = self.ui();
        Convert::get(&ui).set_renaming(false);
        *self.place.borrow_mut() = place;
        self.show_place();
        ui.set_mode(Mode::Made);
        ui.invoke_wag();
    }

    fn show_name(&self) {
        let (ui, made) = (self.ui(), self.made.borrow());
        let (name, ending) = made.as_deref().map(parts).unwrap_or_default();
        Convert::get(&ui).set_made(name.into());
        Convert::get(&ui).set_made_ending(ending.into());
        Convert::get(&ui).set_renamed(self.made_before.borrow().is_some());
    }

    fn open(&self) {
        // The name that is being typed counts as well.
        self.rename();
        if let Some(path) = self.made.borrow().as_ref() {
            self.computer.open(path);
        }
        self.close();
    }

    /// Gives the new file the name that was typed. The ending stays.
    fn rename(&self) {
        let ui = self.ui();
        let screen = Convert::get(&ui);
        if !screen.get_renaming() {
            return;
        }
        screen.set_renaming(false);
        let Some(old) = self.made.borrow().clone() else { return };
        let (name, ending) = parts(&old);
        match files::tidy(&screen.get_new_name()) {
            None => self.sorry(files::why_not(&screen.get_new_name())),
            Some(new) if new == name => {}
            Some(new) => self.move_made(&old, &old.with_file_name(format!("{new}{ending}")), true),
        }
    }

    /// The card says this for a while, where it says where the file is.
    fn sorry(&self, why: &'static str) {
        let number = self.next_number();
        self.excuse.set(number);
        Convert::get(&self.ui()).set_where(why.into());
        self.later(SAY, move |me| {
            if me.excuse.get() == number {
                me.show_place();
            }
        });
    }

    /// Where the new file is, or that it has a new name.
    fn show_place(&self) {
        self.excuse.set(0);
        let renamed = self.made_before.borrow().is_some();
        let place = if renamed { "File renamed".into() } else { self.place.borrow().clone() };
        Convert::get(&self.ui()).set_where(place.into());
    }

    /// If Windows doesn't want it, nothing changes and the card says why for a while.
    fn move_made(&self, old: &Path, new: &Path, undo: bool) {
        match self.computer.rename(old, new) {
            Ok(()) => {
                *self.made.borrow_mut() = Some(new.into());
                *self.made_before.borrow_mut() = undo.then(|| old.into());
                self.show_place();
            }
            Err(why) => self.sorry(why),
        }
        self.show_name();
    }

    fn undo_rename(&self) {
        let now = self.made.borrow().clone();
        if let (Some(before), Some(now)) = (self.made_before.take(), now) {
            self.move_made(&now, &before, false);
        }
    }

    /// Escape while a name is typed: nothing changes. False if there's nothing to do here.
    pub fn escape(&self) -> bool {
        let ui = self.ui();
        let screen = Convert::get(&ui);
        ui.get_mode() == Mode::Made && screen.get_renaming() && {
            screen.set_new_name(screen.get_made());
            screen.set_renaming(false);
            true
        }
    }

    fn close(&self) {
        self.ui().invoke_card_over();
    }

    /// The card or the panel was closed.
    pub fn closed(&self) {
        self.rename();
        self.made.take();
        self.made_before.take();
    }

    // Something that is dragged over the cat

    /// It came over TaDock. False if it can't be taken right now.
    pub fn over(&self, load: &Load) -> bool {
        let ui = self.ui();
        let mode = ui.get_mode();
        if load.is_empty() || is_taken(mode) || mode == Mode::Making || self.before.get().is_some() {
            return false;
        }
        self.before.set(Some(mode));
        // Convert is open already, and this is something for it.
        if mode == Mode::Convert && can_convert(load) {
            Convert::get(&ui).set_over(true);
            return true;
        }
        let zones = Dropped::get(&ui);
        zones.set_pin(*load == Load::Pin);
        zones.set_text(matches!(load, Load::Text(_)));
        zones.set_can_convert(can_convert(load));
        zones.set_zone(-1);
        ui.set_menu(false);
        ui.set_mode(Mode::Dropped);
        true
    }

    /// The mouse moved to here, counted from the panel's top left corner. What happens when it's let go?
    pub fn move_over(&self, x: f32, y: f32) -> Option<Zone> {
        let ui = self.ui();
        if ui.get_mode() == Mode::Convert {
            return Convert::get(&ui).get_over().then_some(Zone::Convert);
        }
        let zones = Dropped::get(&ui);
        if zones.get_pin() {
            // There's only one place for it. This card is small, and on a wide panel the cat was further to the
            // left, so the space around it counts too.
            let inside = (-64.0..364.0).contains(&x) && (-60.0..92.0).contains(&y);
            zones.set_zone(if inside { 0 } else { -1 });
            return inside.then_some(Zone::Keep);
        }
        // The whole card counts, so nobody has to aim well. Outside of it, nothing happens.
        let inside = (0.0..384.0).contains(&x) && (-60.0..140.0).contains(&y);
        let at = if inside { (x / 128.0) as i32 } else { -1 };
        let zone = match at {
            0 if zones.get_text() => Some(Zone::Snippet),
            0 if zones.get_can_convert() => Some(Zone::Convert),
            1 => Some(Zone::Remind),
            2 => Some(Zone::Keep),
            _ => None,
        };
        zones.set_zone(if zone.is_some() { at } else { -1 });
        zone
    }

    /// A pin is dragged, and `at` says where the mouse is, counted the same way. True if the cat takes it.
    pub fn carry(&self, at: impl Fn() -> (f32, f32)) -> bool {
        let ui = self.ui();
        let on_card = || self.move_over(at().0, at().1).is_some();
        if self.before.get().is_some() {
            let on = on_card();
            if !on {
                self.left();
            }
            return on;
        }
        // The card comes when it's close to the cat. That isn't always in the same place.
        let ((x, y), small) = (at(), ui.get_small());
        let (from, to) = if small { (ui.get_goal_w() / 2.0 - 72.0, 144.0) } else { (4.0, 100.0) };
        let near = (from..from + to).contains(&x) && (-60.0..if small { 32.0 } else { 8.0 }).contains(&y);
        // The panel has another size now, so this asks where the mouse is again.
        near && self.over(&Load::Pin) && on_card()
    }

    /// It went away again.
    pub fn left(&self) {
        let ui = self.ui();
        Convert::get(&ui).set_over(false);
        if let Some(before) = self.before.take()
            && ui.get_mode() == Mode::Dropped
        {
            ui.set_mode(if before == Mode::Nap { Mode::Rest } else { before });
            ui.invoke_next_card();
        }
    }

    /// It was let go. Forgets what was open before.
    pub fn let_go(&self) {
        self.before.take();
        Convert::get(&self.ui()).set_over(false);
    }
}
