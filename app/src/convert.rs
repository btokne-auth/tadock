//! Converting files: the Convert screen, the card for a file that is dropped on her, and the cards that
//! say how the new file is doing.
//!
//! Like in `reminders.rs`, there is no Windows code in here, so it can be tested anywhere. The computer
//! does the work, and says how it goes with `News`.

use crate::reminders::{Computer, on};
use crate::shelf::Load;
use crate::{Convert, Dropped, Mode, TaDock};
use slint::{ComponentHandle, Global, ModelRc, SharedString, Timer, VecModel};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};
use tadock_core::convert::{Kind, Trouble, Way};
use tadock_core::files;

/// "Making Report.pdf" shows at least this long, so it doesn't only flash.
const LEAST: Duration = Duration::from_millis(700);
/// How long "That name is taken" shows.
const SAY: Duration = Duration::from_secs(4);

/// How a conversion is going.
#[derive(Clone, PartialEq, Debug)]
pub enum News {
    /// From 0 to 1.
    Part(f32),
    /// Word or Excel shows a message, and waits for an answer.
    Asks,
    /// The new file, or a folder with this many pictures. False: it couldn't be saved beside the original.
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

    fn say(self) -> &'static str {
        match self {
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

/// A file that is becoming another one.
#[derive(Clone)]
struct Job {
    number: u32,
    file: PathBuf,
    from: Kind,
    to: Kind,
}

/// What a dragged file can become when it's let go.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zone {
    Convert,
    Remind,
    Keep,
}

pub struct Converter {
    me: Weak<Converter>,
    ui: slint::Weak<TaDock>,
    computer: Rc<dyn Computer>,
    /// The file on the Convert screen. It stays there until it's converted or changed.
    file: RefCell<Option<(PathBuf, Kind)>>,
    job: RefCell<Option<Job>>,
    started: Cell<Option<Instant>>,
    count: Cell<u32>,
    /// How they ended. They wait here while TaDock is busy with something else.
    ended: RefCell<Vec<(Job, News)>>,
    /// The user picked this one while TaDock was busy.
    picked: RefCell<Option<PathBuf>>,
    /// The new file, for Open and for changing its name.
    made: RefCell<Option<PathBuf>>,
    /// What was open before a file came over her.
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

/// Something is on the screen that has to be finished or answered first.
fn is_taken(mode: Mode) -> bool {
    use Mode::*;
    matches!(mode, Due | Missed | Aim | Snapped | Edit | Snippet | Dropped)
}

impl Converter {
    pub fn new(ui: &TaDock, computer: Rc<dyn Computer>) -> Rc<Converter> {
        let converter = Rc::new_cyclic(|me| Converter {
            me: me.clone(),
            ui: ui.as_weak(),
            computer,
            file: RefCell::default(),
            job: RefCell::default(),
            started: Cell::new(None),
            count: Cell::new(0),
            ended: RefCell::default(),
            picked: RefCell::default(),
            made: RefCell::default(),
            before: Cell::new(None),
        });
        on!(converter, ui.global::<Convert>(),
            on_begin => |me| me.show();
            on_choose => |me| me.choose();
            on_pick => |me, i| me.pick(i as usize);
            on_stop => |me| me.stop();
            on_open => |me| me.open();
            on_rename => |me| me.rename();
            on_use_instead => |me| me.use_instead();
            on_close => |me| me.close();
        );
        ui.global::<Convert>().set_kinds_line("Word, Excel, PDF, images, text".into());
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

    // The Convert screen

    fn show(&self) {
        let ui = self.ui();
        let screen = Convert::get(&ui);
        screen.set_over(false);
        screen.set_busy(self.job.borrow().is_some());
        let file = self.file.borrow();
        let Some((path, kind)) = file.as_ref() else { return screen.set_name("".into()) };
        let choices = kind.choices();
        let names: Vec<SharedString> = choices.iter().map(|k| k.ending().to_uppercase().into()).collect();
        screen.set_kinds(ModelRc::new(VecModel::from(names)));
        // The green one is the first that will work on this laptop.
        let works = |to: &Kind| self.computer.has(kind.way(*to));
        screen.set_best(choices.iter().position(works).unwrap_or(0) as i32);
        screen.set_name(name(path).as_str().into());
    }

    /// Lets the user pick a file. The panel folds, so it's never in front of that window.
    fn choose(&self) {
        self.computer.choose(false);
        self.ui().invoke_fold();
    }

    /// The user picked a file in the window of Windows. None if they changed their mind.
    pub fn picked(&self, path: Option<&Path>) {
        let ui = self.ui();
        match path {
            Some(path) if is_taken(ui.get_mode()) => *self.picked.borrow_mut() = Some(path.into()),
            Some(path) => self.chosen(path),
            // The file that was there is still there.
            None if ui.get_small() && self.file.borrow().is_some() => {
                self.show();
                ui.invoke_open_convert();
            }
            None => {}
        }
    }

    /// The user picked a file, or dropped one on Convert. Nothing starts yet.
    pub fn chosen(&self, path: &Path) {
        let ui = self.ui();
        match Kind::of(&name(path)).filter(|_| !path.is_dir()) {
            Some(kind) => {
                *self.file.borrow_mut() = Some((path.into(), kind));
                self.show();
                ui.invoke_open_convert();
            }
            None => {
                let screen = Convert::get(&ui);
                screen.set_problem("Can’t convert this one".into());
                screen.set_why("TaDock knows Word, Excel, PDF, images and text.".into());
                screen.set_instead("".into());
                ui.set_menu(false);
                ui.set_mode(Mode::Problem);
            }
        }
    }

    fn pick(&self, i: usize) {
        if self.job.borrow().is_some() {
            return;
        }
        let Some((file, from)) = self.file.borrow().clone() else { return };
        let Some(to) = from.choices().get(i).copied() else { return };
        self.start(&file, from, to);
    }

    fn start(&self, file: &Path, from: Kind, to: Kind) {
        let number = self.count.get() + 1;
        self.count.set(number);
        let job = Job { number, file: file.into(), from, to };
        *self.job.borrow_mut() = Some(job.clone());
        self.started.set(Some(Instant::now()));
        let ui = self.ui();
        let screen = Convert::get(&ui);
        // The pages of a PDF and the frames of a GIF become more than one.
        let many = to == Kind::Png && matches!(from, Kind::Pdf | Kind::Gif);
        let what = if many { "pictures".into() } else { format!("{}.{}", parts(file).0, to.ending()) };
        screen.set_making(format!("Making {what}").into());
        screen.set_part(0.05);
        ui.set_menu(false);
        ui.set_aside(false);
        ui.set_mode(Mode::Making);
        match from.way(to) {
            Way::Word if !self.computer.has(Way::Word) => self.end(job, News::Failed(Why::NoWord)),
            Way::Excel if !self.computer.has(Way::Excel) => self.end(job, News::Failed(Why::NoExcel)),
            _ => self.computer.convert(number, file, to),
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
                let app = if job.from.way(job.to) == Way::Excel { "Excel" } else { "Word" };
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
                    me.file.borrow_mut().take_if(|(path, _)| *path == job.file);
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
        *self.file.borrow_mut() = Some((job.file, job.from));
        self.show();
        self.ui().invoke_open_convert();
    }

    /// She is free: shows the file that was picked, or how a conversion ended.
    pub fn show_card(&self) {
        if let Some(path) = self.picked.take() {
            return self.chosen(&path);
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
                let folder = if beside { "Next to the original" } else { "In your Downloads" };
                let where_ = match count {
                    0 | 1 => folder.to_string(),
                    many => format!("{many} pictures, {}{}", folder[..1].to_lowercase(), &folder[1..]),
                };
                *self.made.borrow_mut() = Some(path);
                self.show_name();
                screen.set_where(where_.into());
                screen.set_renaming(false);
                ui.set_mode(Mode::Made);
                ui.invoke_wag();
            }
            News::Failed(why) => {
                let what = match job.to {
                    Kind::Docx => "Word file",
                    Kind::Pdf => "PDF",
                    Kind::Png if job.from == Kind::Pdf => "pictures",
                    Kind::Png => "PNG",
                    Kind::Jpg => "JPG",
                    Kind::Gif => "GIF",
                    _ => "text",
                };
                screen.set_problem(format!("Can’t make the {what}").into());
                screen.set_why(why.say().into());
                // Without Word or Excel there is still the text.
                let office = matches!(job.from.way(job.to), Way::Word | Way::Excel);
                let blocked =
                    matches!(why, Why::Locked | Why::Gone | Why::NoReading | Why::NoSaving | Why::Full);
                let text = office && !blocked && job.from.choices().contains(&Kind::Txt);
                screen.set_instead(if text { "Save as TXT".into() } else { "".into() });
                *self.file.borrow_mut() = Some((job.file, job.from));
                ui.set_mode(Mode::Problem);
            }
            News::Part(_) | News::Asks => {}
        }
    }

    fn use_instead(&self) {
        let file = self.file.borrow().clone();
        match file {
            Some((file, from)) => self.start(&file, from, Kind::Txt),
            None => self.close(),
        }
    }

    // The new file

    fn show_name(&self) {
        let (ui, made) = (self.ui(), self.made.borrow());
        let (name, ending) = made.as_deref().map(parts).unwrap_or_default();
        Convert::get(&ui).set_made(name.into());
        Convert::get(&ui).set_made_ending(ending.into());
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
        let Some(new) = files::tidy(&screen.get_new_name()).filter(|new| *new != name) else { return };
        let path = old.with_file_name(format!("{new}{ending}"));
        match self.computer.rename(&old, &path) {
            Ok(()) => {
                *self.made.borrow_mut() = Some(path);
                self.show_name();
            }
            Err(why) => {
                let before = screen.get_where();
                screen.set_where(why.into());
                self.later(SAY, move |me| Convert::get(&me.ui()).set_where(before));
            }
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
    }

    // Something that is dragged over her

    /// It came over TaDock. False if she can't take it right now.
    pub fn over(&self, load: &Load) -> bool {
        let ui = self.ui();
        let mode = ui.get_mode();
        if load.is_empty() || is_taken(mode) || mode == Mode::Making || self.before.get().is_some() {
            return false;
        }
        self.before.set(Some(mode));
        if mode == Mode::Convert {
            Convert::get(&ui).set_over(self.can_convert(load));
        } else {
            let zones = Dropped::get(&ui);
            zones.set_can_convert(self.can_convert(load));
            zones.set_zone(-1);
            ui.set_menu(false);
            ui.set_mode(Mode::Dropped);
        }
        true
    }

    /// One file at a time, and only the kinds that TaDock knows.
    fn can_convert(&self, load: &Load) -> bool {
        matches!(load, Load::Files(files) if files.len() == 1
            && Kind::of(&name(&files[0])).is_some() && !files[0].is_dir())
    }

    /// The mouse moved to here, counted from the panel's top left corner. What happens when it's let go?
    pub fn move_over(&self, x: f32, y: f32) -> Option<Zone> {
        let ui = self.ui();
        if ui.get_mode() == Mode::Convert {
            return Convert::get(&ui).get_over().then_some(Zone::Convert);
        }
        let zones = Dropped::get(&ui);
        // The whole card counts, so nobody has to aim well. Outside of it, nothing happens.
        let inside = (0.0..384.0).contains(&x) && (-60.0..140.0).contains(&y);
        let at = if inside { (x / 128.0) as i32 } else { -1 };
        let zone = match at {
            0 if zones.get_can_convert() => Some(Zone::Convert),
            1 => Some(Zone::Remind),
            2 => Some(Zone::Keep),
            _ => None,
        };
        zones.set_zone(if zone.is_some() { at } else { -1 });
        zone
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
