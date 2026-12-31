//! What a reminder is about: its picture, its file or its link. It shows on the calendar screen, on the card of a
//! reminder that is due, and on the small banner. Looking at it never answers the reminder. The picture of a snap on
//! the shelf shows the same way.
//!
//! Like in `reminders.rs`, there is no Windows code in here, so it can be tested anywhere.

use crate::convert::name;
use crate::pinned::{Pinning, Pixels, ToPin};
use crate::reminders::{Computer, on};
use crate::shelf::{OPENING, SORRY, spoken};
use crate::{Card, Mode, Picker, Shelf, Sign, TaDock, Thing, View};
use slint::{ComponentHandle, Global, Image, SharedString, Timer};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::time::Duration;
use tadock_core::pinned::{MOST_PINS, too_many_pins};
use tadock_core::store::{About, What};
use tadock_core::view::{Place, Size, large, on_banner, on_calendar, on_card};

/// The screens fade out first. After that, nobody needs the pictures on them.
const FADED: Duration = Duration::from_millis(600);
/// The button says this for a moment, so nobody opens the same thing twice.
const OPENS: &str = "Opening";
/// As many as the largest screens have. A picture with more opens in its own app.
const MOST_PIXELS: u64 = 1 << 25;

/// What a reminder on the calendar screen is about.
#[derive(Clone, PartialEq, Debug)]
pub enum Source {
    /// The last snap, with the text in it. Its picture is saved together with the reminder.
    Snap(String),
    /// A picture that TaDock has somewhere else, like the one of a snap on the shelf. The reminder gets a copy of its
    /// own when it's saved.
    Copy(About),
    Saved(About),
}

impl Source {
    fn about(&self) -> Option<&About> {
        match self {
            Source::Snap(_) => None,
            Source::Copy(about) | Source::Saved(about) => Some(about),
        }
    }

    /// Where the picture is. None is the last snap.
    fn file(&self) -> Option<&Path> {
        self.about().map(|about| Path::new(&about.value))
    }

    /// The same for a pin. That one is a snap like any other, and the reminder keeps its own.
    fn to_pin(&self, name: SharedString) -> ToPin {
        let words = match self {
            Source::Snap(words) => words,
            Source::Copy(about) | Source::Saved(about) => &about.words,
        };
        ToPin::Reminder { name: name.into(), words: words.clone(), file: self.file().map(PathBuf::from) }
    }
}

/// Where a picture can show.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Frame {
    Calendar,
    Large,
    Card,
    Banner,
    /// A snap that is open on the shelf.
    Shelf,
}

const FRAMES: [Frame; 5] = [Frame::Calendar, Frame::Large, Frame::Card, Frame::Banner, Frame::Shelf];

/// The number of a reminder, and what it's about.
type On = (i64, Option<About>);

pub struct Viewer {
    me: Weak<Viewer>,
    ui: slint::Weak<TaDock>,
    computer: Rc<dyn Computer>,
    calendar: RefCell<Option<Source>>,
    card: RefCell<Option<On>>,
    banner: RefCell<Option<On>>,
    /// The last picture that was asked for in every frame.
    asked: [Cell<u32>; 5],
    /// The last time something was opened, or couldn't be pinned.
    opened: Cell<u32>,
    sorry: Cell<u32>,
    count: Cell<u32>,
}

impl Viewer {
    pub fn new(ui: &TaDock, computer: Rc<dyn Computer>) -> Rc<Viewer> {
        let viewer = Rc::new_cyclic(|me| Viewer {
            me: me.clone(),
            ui: ui.as_weak(),
            computer,
            calendar: RefCell::default(),
            card: RefCell::default(),
            banner: RefCell::default(),
            asked: Default::default(),
            opened: Cell::new(0),
            sorry: Cell::new(0),
            count: Cell::new(0),
        });
        on!(viewer, ui.global::<Picker>(),
            on_look => |viewer| viewer.look();
            on_leave => |viewer| viewer.leave();
            on_open => |viewer| viewer.open(Frame::Calendar);
            on_pin => |viewer| viewer.pin(Frame::Large);
        );
        on!(viewer, ui.global::<Card>(),
            on_open => |viewer| viewer.open(Frame::Card);
            on_pin => |viewer| viewer.pin(Frame::Card);
            on_banner_open => |viewer| viewer.open(Frame::Banner);
            on_banner_pin => |viewer| viewer.pin(Frame::Banner);
        );
        viewer
    }

    fn ui(&self) -> TaDock {
        self.ui.upgrade().expect("the window is gone")
    }

    fn later(&self, wait: Duration, act: impl FnOnce(&Viewer) + 'static) {
        let me = self.me.clone();
        Timer::single_shot(wait, move || {
            if let Some(viewer) = me.upgrade() {
                act(&viewer);
            }
        });
    }

    fn next_number(&self) -> u32 {
        self.count.set(self.count.get() + 1);
        self.count.get()
    }

    // What it is

    /// The small drawing for it.
    pub fn sign(&self, about: Option<&About>) -> Sign {
        match about.map(|about| (about.what, Path::new(&about.value))) {
            None => Sign::Nothing,
            Some((What::Picture, _)) => Sign::Picture,
            Some((What::Link, _)) => Sign::Link,
            Some((_, path)) if self.computer.is_folder(path) => Sign::Folder,
            _ => Sign::File,
        }
    }

    /// TaDock can show it by itself, or could if it was still there. One from a web page can be any kind, and then it
    /// opens in the app that the user has for it, like a file.
    fn shows_here(&self, about: &About) -> bool {
        let path = Path::new(&about.value);
        let is_png = about.what == What::Picture && about.value.to_lowercase().ends_with(".png");
        is_png && (self.computer.picture_size(Some(path)).is_some() || !self.computer.there(path))
    }

    fn shows(&self, source: &Source) -> bool {
        source.about().is_none_or(|about| self.shows_here(about))
    }

    fn thing(&self, about: &About) -> Thing {
        let (sign, path) = (self.sign(Some(about)), Path::new(&about.value));
        let (what, button) = match sign {
            Sign::Picture if self.shows_here(about) => ("Picture".into(), "View picture"),
            Sign::Picture => (name(path), "Open picture"),
            Sign::Link => (spoken(&about.value), "Open link"),
            Sign::Folder => (name(path), "Open folder"),
            _ => (name(path), "Open file"),
        };
        let lost = self.is_lost(about);
        Thing { sign, name: what.into(), lost, button: if lost { "" } else { button }.into() }
    }

    /// Its picture or its file isn't there anymore.
    pub fn is_lost(&self, about: &About) -> bool {
        about.what != What::Link && !self.computer.there(Path::new(&about.value))
    }

    /// What this screen is about.
    fn source(&self, frame: Frame) -> Option<Source> {
        let on = match frame {
            Frame::Calendar | Frame::Large => return self.calendar.borrow().clone(),
            Frame::Shelf => return None, // `shelf.rs` knows
            Frame::Card => &self.card,
            Frame::Banner => &self.banner,
        };
        Some(Source::Saved(on.borrow().as_ref()?.1.clone()?))
    }

    fn view(&self, frame: Frame) -> View {
        let ui = self.ui();
        match frame {
            Frame::Calendar => Picker::get(&ui).get_view(),
            Frame::Large => Picker::get(&ui).get_large(),
            Frame::Card => Card::get(&ui).get_view(),
            Frame::Banner => Card::get(&ui).get_banner_view(),
            Frame::Shelf => Shelf::get(&ui).get_view(),
        }
    }

    fn set_view(&self, frame: Frame, view: View) {
        let ui = self.ui();
        match frame {
            Frame::Calendar => Picker::get(&ui).set_view(view),
            Frame::Large => Picker::get(&ui).set_large(view),
            Frame::Card => Card::get(&ui).set_view(view),
            Frame::Banner => Card::get(&ui).set_banner_view(view),
            Frame::Shelf => Shelf::get(&ui).set_view(view),
        }
    }

    fn shown_thing(&self, frame: Frame) -> Thing {
        let ui = self.ui();
        match frame {
            Frame::Calendar | Frame::Large => Picker::get(&ui).get_thing(),
            Frame::Card => Card::get(&ui).get_thing(),
            Frame::Banner => Card::get(&ui).get_banner_thing(),
            Frame::Shelf => Thing::default(), // its row says what it is
        }
    }

    fn set_thing(&self, frame: Frame, thing: Thing) {
        let ui = self.ui();
        match frame {
            Frame::Calendar | Frame::Large => Picker::get(&ui).set_thing(thing),
            Frame::Card => Card::get(&ui).set_thing(thing),
            Frame::Banner => Card::get(&ui).set_banner_thing(thing),
            Frame::Shelf => {}
        }
    }

    // Pictures

    /// How large it is there, in the points of the screen. None if the picture is gone or broken.
    fn size(&self, frame: Frame, source: &Source) -> Option<Size> {
        let (w, h) = self.computer.picture_size(source.file())?;
        let ui = self.ui();
        let scale = ui.window().scale_factor();
        let picture = (w as f32 / scale, h as f32 / scale);
        // The room below the top of the panel, with a little space around it.
        let room = |top: f32| (ui.get_screen_w() - 16.0, ui.get_screen_h() - top - 12.0);
        Some(match frame {
            Frame::Calendar => {
                let (place, size) = on_calendar(picture, ui.get_calendar_h(), room(48.0));
                Picker::get(&ui).set_beside(place == Place::Beside);
                size
            }
            Frame::Large => large(picture, room(48.0)),
            // Where a new file of it goes has a line of its own there.
            Frame::Shelf => large(picture, room(48.0 + 34.0)),
            Frame::Card => on_card(picture, ui.get_card_h(), room(52.0)),
            Frame::Banner => on_banner(picture, ui.get_goal_w(), room(48.0)),
        })
    }

    /// Makes room for the picture, and asks for it in exactly this size. Until it's here, `now` shows.
    fn show(&self, frame: Frame, source: &Source, size: Size, now: Image) {
        let scale = self.ui().window().scale_factor();
        let pixels = |side: f32| (side * scale).round().max(1.0);
        let (w, h) = (pixels(size.0), pixels(size.1));
        let number = self.next_number();
        self.asked[frame as usize].set(number);
        self.set_view(frame, View { open: true, picture: now, w: w / scale, h: h / scale });
        self.computer.draw_picture(number, source.file(), (w as u32, h as u32));
    }

    /// A picture is here, or it can't be read. False if that was the one of a snap on the shelf.
    pub fn drawn(&self, number: u32, picture: Option<Pixels>) -> bool {
        let Some(frame) = FRAMES.into_iter().find(|frame| self.asked[*frame as usize].get() == number) else {
            return true; // another one was asked for since then
        };
        let view = self.view(frame);
        match picture {
            _ if !view.open => {}
            Some(picture) => self.set_view(frame, View { picture: Image::from_rgb8(picture), ..view }),
            None if frame == Frame::Shelf => return false,
            None => self.lost(frame),
        }
        true
    }

    /// The picture was there a moment ago, but it isn't anymore, or it's damaged.
    fn lost(&self, frame: Frame) {
        if frame == Frame::Large {
            self.leave();
        }
        let frame = if frame == Frame::Large { Frame::Calendar } else { frame };
        self.set_view(frame, View::default());
        let thing = self.shown_thing(frame);
        let lost = Thing { sign: Sign::Picture, name: "Picture".into(), lost: true, button: "".into() };
        match frame {
            Frame::Banner => self.say(frame, "Picture not found".into(), SORRY),
            _ if thing.lost => {}
            _ => self.set_thing(frame, lost),
        }
    }

    // The calendar screen

    /// Shows what a reminder is about, together with everything that can be changed about it. Its name and its
    /// note are there already, because the picture gets as high as the rest.
    pub fn calendar(&self, source: Option<Source>) {
        self.set_view(Frame::Calendar, View::default());
        self.set_view(Frame::Large, View::default());
        self.set_thing(Frame::Calendar, Thing::default());
        Picker::get(&self.ui()).set_sorry("".into());
        match &source {
            Some(source) if self.shows(source) => match self.size(Frame::Calendar, source) {
                Some(size) => self.show(Frame::Calendar, source, size, Image::default()),
                None => self.lost(Frame::Calendar),
            },
            Some(Source::Copy(about) | Source::Saved(about)) => {
                self.set_thing(Frame::Calendar, self.thing(about))
            }
            _ => {}
        }
        *self.calendar.borrow_mut() = source;
    }

    /// As large as it fits, in the place of the calendar.
    fn look(&self) {
        let Some(source) = self.source(Frame::Large) else { return };
        let Some(size) = self.size(Frame::Large, &source) else { return self.lost(Frame::Calendar) };
        self.ui().invoke_pause_edit();
        self.show(Frame::Large, &source, size, self.view(Frame::Calendar).picture);
        self.fit_banner();
    }

    /// The picture on the calendar screen. The path is None for the last snap.
    pub fn picture(&self) -> Option<Option<PathBuf>> {
        let source = self.source(Frame::Large).filter(|source| self.shows(source))?;
        Some(source.file().map(PathBuf::from))
    }

    /// Says something next to the buttons below the large one, for a moment.
    pub fn tell(&self, what: &str) {
        self.say(Frame::Large, what.into(), SORRY);
    }

    /// Back to the calendar. False if the large picture wasn't there.
    pub fn leave(&self) -> bool {
        let there = self.view(Frame::Large).open;
        if there {
            self.set_view(Frame::Large, View::default());
            self.ui().invoke_resume_edit();
            self.fit_banner();
        }
        there
    }

    // The shelf

    /// Shows the picture of a snap as large as it fits. None is for something else. False if TaDock can't show this
    /// one by itself.
    pub fn shelved(&self, about: Option<About>) -> bool {
        let source = about.filter(|about| self.shows_here(about)).map(Source::Copy);
        // A page can have a really large one, and then it takes too much memory.
        let fits = |(w, h): (u32, u32)| w as u64 * h as u64 <= MOST_PIXELS;
        let fine = |source: &&Source| self.computer.picture_size(source.file()).is_some_and(fits);
        let size =
            source.as_ref().filter(fine).and_then(|source| Some((source, self.size(Frame::Shelf, source)?)));
        match size {
            Some((source, size)) => self.show(Frame::Shelf, source, size, Image::default()),
            None => self.set_view(Frame::Shelf, View::default()),
        }
        size.is_some()
    }

    /// The snap that is open there couldn't be pinned, and this is why.
    pub fn sorry(&self, why: &str) {
        self.say(Frame::Shelf, why.into(), SORRY);
    }

    // The card and the banner

    /// The card of a reminder that is due. Its picture starts closed, so nothing private pops up by itself. False
    /// if it isn't there anymore.
    pub fn card(&self, id: i64, about: Option<&About>) -> bool {
        let on = Some((id, about.cloned()));
        if self.view(Frame::Card).open && *self.card.borrow() == on {
            return true; // someone is looking at it
        }
        let thing = about.map(|about| self.thing(about)).unwrap_or_default();
        let there = !thing.lost;
        *self.card.borrow_mut() = on;
        self.set_view(Frame::Card, View::default());
        self.set_thing(Frame::Card, thing);
        Card::get(&self.ui()).set_sorry("".into());
        there
    }

    /// It was answered or closed. If it comes back, it starts closed again.
    pub fn card_over(&self) {
        self.card.take();
    }

    /// The banner is about this reminder now, or it isn't there.
    pub fn banner(&self, on: Option<On>) {
        if *self.banner.borrow() == on {
            return;
        }
        let thing = on.as_ref().and_then(|(_, about)| Some(self.thing(about.as_ref()?))).unwrap_or_default();
        *self.banner.borrow_mut() = on;
        self.set_view(Frame::Banner, View::default());
        self.set_thing(Frame::Banner, thing);
        Card::get(&self.ui()).set_banner_sorry("".into());
    }

    /// The panel above the banner is as wide as before, or its picture gets another size.
    fn fit_banner(&self) {
        let view = self.view(Frame::Banner);
        let Some(source) = self.source(Frame::Banner).filter(|_| view.open) else { return };
        if let Some(size) = self.size(Frame::Banner, &source)
            && (size.0 - view.w).abs().max((size.1 - view.h).abs()) > 1.0
        {
            self.show(Frame::Banner, &source, size, view.picture);
        }
    }

    /// The button on the card, the one on the banner, or the one on the calendar screen: shows the picture or
    /// hides it, or opens the file or the link in its own app.
    fn open(&self, frame: Frame) {
        let Some(source) = self.source(frame) else { return };
        if self.view(frame).open {
            self.set_view(frame, View::default());
        } else if let Some(about) = source.about().filter(|about| !self.shows_here(about)) {
            return self.open_outside(frame, about);
        } else {
            match self.size(frame, &source) {
                Some(size) => self.show(frame, &source, size, Image::default()),
                None => return self.lost(frame),
            }
        }
        let button = if self.view(frame).open { "Hide picture" } else { "View picture" };
        self.set_thing(frame, Thing { button: button.into(), ..self.shown_thing(frame) });
    }

    fn open_outside(&self, frame: Frame, about: &About) {
        let thing = self.thing(about); // it may be back, or gone since it was last looked for
        if self.shown_thing(frame).button == OPENS {
            return;
        }
        if thing.lost {
            if frame == Frame::Banner {
                return self.say(frame, format!("{} not found", thing.name).into(), SORRY);
            }
            return self.set_thing(frame, thing);
        }
        match about.what {
            What::Link => self.computer.open_link(&about.value),
            _ => self.computer.open(Path::new(&about.value)),
        }
        if frame == Frame::Banner {
            self.say(frame, OPENS.into(), OPENING);
        }
        let number = self.next_number();
        self.opened.set(number);
        self.set_thing(frame, Thing { button: OPENS.into(), ..thing.clone() });
        self.later(OPENING, move |viewer| {
            if viewer.opened.get() == number && viewer.shown_thing(frame).button == OPENS {
                viewer.set_thing(frame, thing);
            }
        });
    }

    /// On top of other windows, as a pin of its own. The reminder keeps its picture, and it still waits for an
    /// answer.
    fn pin(&self, frame: Frame) {
        let Some(source) = self.source(frame).filter(|source| self.shows(source)) else { return };
        let ui = self.ui();
        let name = match frame {
            Frame::Calendar | Frame::Large => Picker::get(&ui).get_name(),
            Frame::Card => Card::get(&ui).get_name(),
            Frame::Banner => Card::get(&ui).get_banner_name(),
            Frame::Shelf => return, // `shelf.rs` does that
        };
        if self.computer.pin(source.to_pin(name)) == Pinning::TooMany {
            let short = format!("{MOST_PINS} pins already");
            let why = if frame == Frame::Banner { short } else { too_many_pins() };
            return self.say(frame, why.into(), SORRY);
        }
        if frame == Frame::Large {
            self.leave();
        } else {
            self.open(frame); // it's on the screen now, so it closes here
        }
    }

    /// Says something for a while.
    fn say(&self, frame: Frame, text: SharedString, wait: Duration) {
        let set = move |viewer: &Viewer, text: SharedString| {
            let ui = viewer.ui();
            match frame {
                Frame::Calendar | Frame::Large => Picker::get(&ui).set_sorry(text),
                Frame::Card => Card::get(&ui).set_sorry(text),
                Frame::Banner => Card::get(&ui).set_banner_sorry(text),
                Frame::Shelf => Shelf::get(&ui).set_sorry(text),
            }
        };
        let number = self.next_number();
        self.sorry.set(number);
        set(self, text);
        self.later(wait, move |viewer| {
            if viewer.sorry.get() == number {
                set(viewer, "".into());
            }
        });
    }

    // Closing

    /// Another screen came up. What was on the last one fades out first, and then its pictures can go.
    pub fn screen_changed(&self) {
        self.fit_banner();
        self.later(FADED, |viewer| {
            let ui = viewer.ui();
            let mode = ui.get_mode();
            for (frame, there) in [
                (Frame::Calendar, mode == Mode::Edit),
                (Frame::Large, mode == Mode::Edit),
                (Frame::Card, mode == Mode::Due),
                (Frame::Banner, Card::get(&ui).get_banner()),
                (Frame::Shelf, mode == Mode::Text),
            ] {
                let view = viewer.view(frame);
                if !there && view.picture.size().width > 0 {
                    viewer.set_view(frame, View { picture: Image::default(), ..view });
                }
            }
        });
    }
}
