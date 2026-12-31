//! Connects the screens to the saved reminders: the list, quick add, the date picker, snaps and the cards.
//!
//! There is no Windows code in here, so the pictures example can run it with a made-up clock.

use crate::calendar::{Of, Planner};
use crate::convert::{Converter, News, Why, Zone, name};
use crate::drawer::Drawer;
use crate::history::History;
use crate::pinned::{Feed, Pinning, Pixels, Reminded, ToPin};
use crate::rows::show;
use crate::saving::Saving;
use crate::shelf::{self, LONGEST_NAME, Load, OPENING, Put, SORRY, Shelf, in_short as named, own_name};
use crate::viewer::{Source, Viewer};
use crate::{
    Ask, Card, Cat, DayCell, Dropped, Heard as Shown, History as Finished, Item, LetterCase, Look, Mode,
    Picker, Reminders, Settings, Shelf as Screen, Snap, TaDock,
};
use slint::{ComponentHandle, Global, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::{Cell, RefCell};
use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::time::Duration;
use tadock_core::calendar::Event;
use tadock_core::convert::{Kind, Way};
use tadock_core::pinned::{Pen, pens_in_words, read_pens, too_many_pins};
use tadock_core::snap::{Found, Piece, find, find_again};
use tadock_core::sound::{Hold, Own, Part};
use tadock_core::store::{About, Draft, Reminder, Shelved, Store, Ticked, What};
use tadock_core::typed::{name_without, typed};
use tadock_core::zone;
use tadock_core::{Day, Heard, Keys, Moment, Repeat, Sound, files, read, reading, say};

/// What the user picks a file for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wish {
    /// One to convert, or a few pictures.
    Convert,
    Shelf,
    /// The sound of a reminder. TaDock keeps the part of it that plays, so the answer is the file, and then a
    /// line that starts with `PLAYS`, if Windows can read it. The rest of that line is a `sound::Own`, or
    /// nothing if there's nothing to hear.
    Sound,
    /// Another part of the same file, after `Computer::cut_sound`. The answer looks the same.
    Part,
    /// A folder for new files.
    Folder,
}

/// TaDock's own folders for pictures. They never share one, so clearing the shelf can't take the picture of a
/// reminder along.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pictures {
    Shelf,
    Reminders,
}

/// Can't be a file, because a name never has this in it.
pub const PLAYS: &str = "?plays";

/// What the computer does for the reminders.
pub trait Computer {
    fn now(&self) -> Moment;
    /// The time zone that is picked in Windows.
    fn zone(&self) -> zone::Zone;
    /// `volume` goes from 0 to 100.
    fn sound(&self, sound: Sound, volume: u32);
    /// False if it didn't work. The user already knows then.
    fn copy(&self, text: &str) -> bool;
    /// The text that was copied last. None if it's a password.
    fn clipboard(&self) -> Option<String>;
    fn start_with_windows(&self, on: bool);
    /// Listens to these keys in every app, instead of the ones before. 1 opens TaDock, 2 takes a snap. False if
    /// another app already has them.
    fn shortcut(&self, which: i32, keys: Option<Keys>) -> bool;
    /// True when the user picked dark for their apps.
    fn dark(&self) -> bool;
    fn trouble(&self, why: &str);
    /// How long nobody touched the mouse or the keyboard.
    fn idle(&self) -> Duration;
    /// Puts back the picture that was just unpinned.
    fn pin_again(&self);
    /// Pins something from the shelf. If it's still on the screen, that one comes to the front.
    fn pin(&self, what: ToPin) -> Pinning;

    /// Lets the user pick a file or a folder. The answer comes later, with `Desk::chosen`.
    fn choose(&self, wish: Wish);
    /// Keeps another part of the user's own sound. The answer comes later, with `Desk::chosen`.
    fn cut_sound(&self, file: &Path, part: Part);
    /// Is the program there that this needs?
    fn has(&self, way: Way) -> bool;
    /// Starts to convert a file, or a few pictures into one. How it goes comes later, with
    /// `Desk::converted` and this number. In a moving GIF, every picture waits this many hundredths of a
    /// second for the next. `folder` is where the new one goes. None is next to the original.
    fn convert(&self, number: u32, files: &[PathBuf], to: Kind, wait: u32, folder: Option<&Path>);
    fn stop_converting(&self);
    /// Opens a file or a folder with the program that Windows uses for it.
    fn open(&self, path: &Path);
    /// Is there one for files with this ending?
    fn has_app_for(&self, ending: &str) -> bool;
    /// Opens a web address in the browser.
    fn open_link(&self, address: &str);
    /// Never on top of another file. If it doesn't work, this says why, for the user.
    fn rename(&self, old: &Path, new: &Path) -> Result<(), &'static str>;

    /// Copies a file itself, ready to paste in a folder or an email. False if it didn't work. The user
    /// already knows then.
    fn copy_file(&self, path: &Path) -> bool;
    /// The same for what is in a picture that TaDock can show, ready to paste in a chat or a document.
    fn copy_picture(&self, path: &Path) -> bool;
    /// False if the file isn't there anymore.
    fn there(&self, path: &Path) -> bool;
    fn is_folder(&self, path: &Path) -> bool;
    fn size(&self, path: &Path) -> u64;
    /// How many minutes ago it was written. None if nobody knows.
    fn age(&self, path: &Path) -> Option<i64>;
    /// Saves the last snap as a picture in TaDock's own folder. None if it didn't work. The user already
    /// knows then.
    fn save_snap(&self, name: &str) -> Option<PathBuf>;
    /// The same for a reminder. If it doesn't work, this says why, for the user. Writing a large one goes on after
    /// this, and if that doesn't work, `Desk::picture_lost` hears it.
    fn keep_snap(&self, name: &str) -> Result<PathBuf, &'static str>;
    /// The same for a picture that is a file already, like on the shelf. This one isn't changed.
    fn keep_copy(&self, path: &Path, name: &str) -> Result<PathBuf, &'static str>;
    /// How many pixels a saved snap has, and None is the last one. Nothing if it's gone, or a picture that TaDock
    /// can't show.
    fn picture_size(&self, file: Option<&Path>) -> Option<(u32, u32)>;
    /// Makes that picture this large. It comes later, with `Desk::drawn` and this number.
    fn draw_picture(&self, number: u32, file: Option<&Path>, size: (u32, u32));
    /// The same for a picture that was dragged from a web page. `name` has its ending, like "cat.jpg".
    fn save_picture(&self, name: &str, bytes: &[u8]) -> Option<PathBuf>;
    /// Makes a file of a picture that TaDock has, in a folder that the user picked. Never on top of another file. None
    /// for `from` is the last snap. If it doesn't work, the user already knows.
    fn save_picture_in(&self, from: Option<&Path>, name: &str, folder: &Path) -> Option<PathBuf>;
    /// What is in a text file. If it doesn't work, this says why, for the user.
    fn text_in(&self, path: &Path) -> Result<String, &'static str>;
    /// The user's Downloads. None if there is no such folder.
    fn downloads(&self) -> Option<PathBuf>;
    /// Saves a text in this folder, or in Downloads if that isn't there. `ending` is the kind of file, like "txt".
    /// None if it didn't work. The user already knows then.
    fn save_text(&self, name: &str, ending: &str, text: &str, folder: &Path) -> Option<PathBuf>;
    /// The mouse holds this now, to let it go in another app. TaDock steps aside for it.
    fn pull(&self, load: Load);
    /// Leaves TaDock out of everything that shares or records the screen. False if this Windows can't.
    fn hide_from_sharing(&self, on: bool) -> bool;
    /// Moves the pictures in that folder to the Recycle Bin, except the ones with these names.
    fn clean_up(&self, folder: Pictures, except: &[PathBuf]);
}

/// Later than this, a reminder was missed, not just due.
const ON_TIME: i64 = 2;
/// The pill peeks out this many minutes before something is due. The user picks one of these.
const HEADS_UP: [(&str, i64); 4] = [("off", 0), ("5", 5), ("10", 10), ("30", 30)];
/// For this long.
const PEEK: Duration = Duration::from_secs(8);
/// A reminder that nobody answered can ring again, every so many minutes.
const AGAIN: [(&str, i64); 3] = [("never", 0), ("5", 5), ("15", 15)];
/// But not longer than this, in case nobody is there.
const RING_FOR: i64 = 60;
/// "10 min" on the banner.
const SHORT_SNOOZE: i64 = 10;
/// Nobody touched the laptop for this long, so nobody saw the card.
const AWAY: Duration = Duration::from_secs(55);
/// How long something just ticked or deleted stays in the list, so it can be taken back.
const UNDO: Duration = Duration::from_secs(5);
const FRESH: Duration = Duration::from_millis(1200);
/// The picture of a reminder stays for so many days after it was finished.
const PICTURE_STAYS: i64 = 7;
/// The list draws this many at most. The soonest ones come first.
const MOST_ROWS: usize = 200;
/// The most letters of a snap that go into the note.
const LONGEST_NOTE: usize = 4000;
/// What someone could type. The empty field shows another one every time TaDock opens.
pub const SAMPLES: [&str; 8] = [
    "Pasa report bukas 3pm",
    "Call Leo in 20 min",
    "Team lunch sa biyernes 12nn",
    "Water the plants every day 7am",
    "Laba sa linggo 8am",
    "Timesheet every friday 5pm",
    "Dentist next tuesday 10am",
    "Bayad kuryente every 15th 9am",
];

/// What to do to take something back.
pub enum How {
    Ticked(Ticked),
    /// Deleted or snoozed. This is how it was before.
    Was(Reminder),
}

/// The Undo on the small card.
enum Undo {
    /// Done or snoozed, so the reminder is due again.
    Due(How),
    /// Added from a snap, so its card comes back.
    Snap(i64),
    /// Added for something that was dropped on the cat, or that is on the shelf.
    Dropped(i64),
    /// It's on the shelf now. Afterwards, this is open again: the card of the snap, or Case.
    Shelf(Put, Option<Mode>),
    /// A picture was unpinned.
    Pin,
    /// It went on the shelf, so it's not on the screen anymore.
    Fed(Put),
    /// Nothing was saved, and what was typed is still here.
    Draft(Box<Unsaved>),
}

impl How {
    /// The reminder that comes back.
    pub fn reminder(&self) -> &Reminder {
        match self {
            How::Ticked(ticked) => &ticked.before,
            How::Was(reminder) => reminder,
        }
    }
}

/// A row on its way out of the list.
struct Leaving {
    number: u32,
    how: How,
}

/// The most letters in the name of the cat, so it always fits on the pill.
const LONGEST_CAT: usize = 20;

/// Where the two shortcuts are saved, and what they are at first.
const SHORTCUTS: [(&str, &str); 2] = [("shortcut", "Ctrl + Alt + Q"), ("snap shortcut", "Ctrl + Alt + W")];

/// This version, and the day it comes out. TaDock never looks for a newer one by itself, so this is how it knows that
/// it's old. A test makes sure that nobody changes only one of them.
pub const RELEASE: (&str, &str) = ("0.1.4", "2026-12-31");
/// Where people get it.
const RELEASES: &str = "https://github.com/btokne-auth/tadock/releases";

fn released() -> Day {
    format!("{} 00:00", RELEASE.1).parse::<Moment>().expect("the release has a day").day()
}

const CATS: [Cat; 6] = [Cat::Black, Cat::Tilapia, Cat::OrangeTabby, Cat::Calico, Cat::Tuxedo, Cat::Siamese];

/// How the picked cat is saved.
fn cat_word(cat: Cat) -> &'static str {
    match cat {
        Cat::Black => "black",
        Cat::Tilapia => "tilapia",
        Cat::OrangeTabby => "orange tabby",
        Cat::Calico => "calico",
        Cat::Tuxedo => "tuxedo",
        Cat::Siamese => "siamese",
    }
}

/// What opened the edit screen. Back goes there again.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    List,
    /// "Snooze until" on the card of a reminder that is due.
    Due,
    /// The card of a snap.
    Snap,
    /// Something that was dropped on the cat. There is no card to go back to.
    Drop,
    /// Something on the shelf. It was open there, or this came from its row.
    Shelf {
        id: i64,
        open: bool,
    },
    /// A pin, which is still on the screen.
    Pin,
    /// Something that was finished before.
    History,
}

/// What is being changed on the edit screen.
struct Pick {
    /// None is a new reminder.
    id: Option<i64>,
    origin: Origin,
    old_name: String,
    at: Moment,
    repeat: Repeat,
    /// "Every 31st" stays 31 in a shorter month, as long as the day isn't changed.
    date: Option<u32>,
    about: Option<Source>,
    /// What is in the user's calendar already, for one that was finished and is done again. Anything else that isn't
    /// new knows it by itself.
    calendar: Vec<Event>,
    /// Its number in the history then.
    finished: Option<i64>,
    /// The first of the seven days, counted from today.
    first: i32,
    /// The whole month is showing: how many months from this one.
    month: Option<i32>,
    /// Why the typed time can't be used.
    bad: Option<String>,
    /// What the name says about when, and the moment it was read. The big line follows it.
    said: Option<(Moment, Heard)>,
    /// The time in the name is over, so the big line can't follow it.
    gone: Option<Moment>,
    /// How it was before the name or the note changed it, for as long as Undo shows.
    before: Option<(Moment, Repeat, Option<u32>)>,
    /// After Undo the words about when are only a part of the name.
    as_text: bool,
    /// The note at first, and the one that the user already answered "Use 7:32 PM" for.
    old_note: String,
    /// The time and how often it repeats, when this opened.
    first_at: (Moment, Repeat),
    seen_note: Option<String>,
}

/// The edit screen as it was when it closed, before anything was saved.
struct Unsaved {
    pick: Pick,
    name: String,
    note: String,
}

/// What the small banner can take back.
enum Back {
    How(How),
    /// Back was pressed, and this wasn't saved.
    Draft(Box<Unsaved>),
}

/// What was saved on the edit screen.
struct Saved {
    id: i64,
    name: String,
    due: Moment,
    /// How it was before. None if it's new.
    before: Option<Reminder>,
    /// Why its picture couldn't be saved.
    lost: Option<&'static str>,
}

pub struct Desk {
    me: Weak<Desk>,
    ui: slint::Weak<TaDock>,
    store: Rc<Store>,
    computer: Rc<dyn Computer>,
    /// Snippets and letter case.
    drawer: Rc<Drawer>,
    converter: Rc<Converter>,
    shelf: Rc<Shelf>,
    history: Rc<History>,
    /// What a reminder is about: its picture, its file or its link.
    viewer: Rc<Viewer>,
    /// Where new files go.
    saving: Rc<Saving>,
    /// The user's own calendar.
    planner: Rc<Planner>,
    items: Rc<VecModel<Item>>,
    leaving: RefCell<Vec<Leaving>>,
    count: Cell<u32>,
    fresh: Cell<i64>,
    heard: RefCell<Option<Heard>>,
    pick: RefCell<Option<Pick>>,
    /// The reminder on the due card.
    on_card: Cell<Option<i64>>,
    /// The one on the banner, which shows while TaDock is in use.
    on_banner: Cell<Option<i64>>,
    /// What a button on the banner just did. The number says which time that was.
    banner_undo: RefCell<Option<(u32, Back)>>,
    /// The banner only shows how it looks.
    trying: Cell<Option<u32>>,
    /// When something rang again for the last time.
    rang: Cell<Option<Moment>>,
    /// The disk didn't let TaDock note that something rang. The user already knows then.
    cant_note: Cell<bool>,
    /// The card came up while nobody was at the laptop.
    unseen: Cell<bool>,
    /// Due or missed, but not shown on a card yet.
    due: RefCell<Vec<i64>>,
    missed: RefCell<Vec<i64>>,
    undo: RefCell<Option<Undo>>,
    /// What the last snap gave, until its card is closed.
    snapped: RefCell<Option<Found>>,
    /// Nobody said yet what to do with that snap. It waits on the line then, however long that takes.
    snap_waits: Cell<bool>,
    /// It's a file now, so nothing is lost if its card goes.
    snap_saved: Cell<bool>,
    /// What was typed on the edit screen and not saved, the last one first. They wait on the line, too.
    drafts: RefCell<Vec<Unsaved>>,
    /// "Snooze until" of a reminder that is still due.
    snoozing: RefCell<Option<Unsaved>>,
    /// Something was saved or removed, so the next wake-up time may be different.
    changed: Cell<bool>,
    /// Which sample is in the empty field.
    sample: Cell<usize>,
    /// What pins are drawn on with.
    pens: Cell<[Pen; 4]>,
    /// The card of a snap says for a moment that there are too many pins.
    too_many: Timer,
    /// The user's own sound, with the part that is picked on the screen.
    own: RefCell<Option<Own>>,
    /// The part that is being kept right now.
    cutting: Cell<Option<Part>>,
}

/// Runs a function when a button is pressed.
macro_rules! on {
    ($of:expr, $from:expr, $($event:ident => |$me:ident $(, $value:ident)*| $act:expr;)*) => {{
        let from = $from;
        $({
            let me = $of.me.clone();
            from.$event(move |$($value),*| {
                if let Some($me) = me.upgrade() {
                    $act;
                }
            });
        })*
    }};
}
pub(crate) use on;

/// The next full hour that is at least half an hour away.
fn next_hour(now: Moment) -> Moment {
    let ahead = now.plus(89);
    ahead.plus(-(ahead.minute() as i64 % 60))
}

/// For the small green buttons: "6 PM" today, "Tomorrow, 9 AM" after that.
fn soon(at: Moment, now: Moment) -> String {
    if at.day() == now.day() { say::time(at.minute()) } else { say::soon(at, now.day()) }
}

pub fn clock(minute: u32) -> String {
    let (time, half) = say::clock(minute);
    format!("{time} {half}")
}

fn list<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items))
}

impl Desk {
    pub fn new(ui: &TaDock, store: Store, computer: Rc<dyn Computer>) -> Rc<Desk> {
        let store = Rc::new(store);
        let saving = Saving::new(ui, store.clone(), computer.clone());
        let viewer = Viewer::new(ui, computer.clone());
        let desk = Rc::new_cyclic(|me| Desk {
            me: me.clone(),
            ui: ui.as_weak(),
            store: store.clone(),
            computer: computer.clone(),
            drawer: Drawer::new(ui, store.clone(), computer.clone()),
            converter: Converter::new(ui, computer.clone(), saving.clone()),
            shelf: Shelf::new(ui, store.clone(), computer.clone(), viewer.clone()),
            planner: Planner::new(ui, store.clone(), computer.clone(), saving.clone()),
            history: History::new(ui, store, computer),
            viewer,
            saving: saving.clone(),
            items: Rc::default(),
            leaving: RefCell::default(),
            count: Cell::new(0),
            fresh: Cell::new(0),
            heard: RefCell::default(),
            pick: RefCell::default(),
            on_card: Cell::new(None),
            on_banner: Cell::new(None),
            banner_undo: RefCell::default(),
            trying: Cell::new(None),
            rang: Cell::new(None),
            cant_note: Cell::new(false),
            unseen: Cell::new(false),
            due: RefCell::default(),
            missed: RefCell::default(),
            undo: RefCell::default(),
            snapped: RefCell::default(),
            snap_waits: Cell::new(false),
            snap_saved: Cell::new(false),
            drafts: RefCell::default(),
            snoozing: RefCell::default(),
            changed: Cell::new(true),
            sample: Cell::new(0),
            pens: Cell::new(Pen::FIRST),
            too_many: Timer::default(),
            own: RefCell::default(),
            cutting: Cell::new(None),
        });
        desk.connect(ui);
        desk.load_settings();
        desk
    }

    fn ui(&self) -> TaDock {
        self.ui.upgrade().expect("the window is gone")
    }

    /// Saving can fail, for example when the disk is full. Then say so, instead of pretending.
    fn saved<T, E: Display>(&self, result: Result<T, E>) -> Option<T> {
        self.changed.set(true);
        result.map_err(|why| self.computer.trouble(&why.to_string())).ok()
    }

    fn later(&self, wait: Duration, act: impl FnOnce(&Desk) + 'static) {
        let me = self.me.clone();
        Timer::single_shot(wait, move || {
            if let Some(desk) = me.upgrade() {
                act(&desk);
            }
        });
    }

    fn connect(&self, ui: &TaDock) {
        let me = self.me.clone();
        ui.on_resume(move || me.upgrade().is_some_and(|desk| desk.resume()));
        on!(self, ui,
            on_opening => |desk| desk.refresh();
            on_see_waiting => |desk| desk.see_waiting();
            on_folded => |desk| desk.folded();
            on_escaped => |desk| desk.escape();
            on_look_again => |desk| desk.look_again();
            on_card_over => |desk| desk.card_ignored();
            on_next_card => |desk| desk.show_cards();
            on_other_screen => |desk| {
                desk.show_banner();
                desk.viewer.screen_changed();
                desk.show_age();
            };
        );
        on!(self, ui.global::<Reminders>(),
            on_hear => |desk, _text| desk.hear();
            on_add => |desk| desk.add();
            on_add_guess => |desk, i| desk.add_guess(i as usize);
            on_pick => |desk| desk.pick_typed();
            on_tick => |desk, id| desk.tick(id as i64);
            on_undo_delete => |desk, id| desk.undo_delete(id as i64);
            on_change => |desk, id, name| desk.change(id as i64, name);
        );
        on!(self, ui.global::<Picker>(),
            on_type => |desk, text| desk.type_when(&text);
            on_stop_typing => |desk| desk.stop_typing();
            on_step => |desk, minutes| desk.step(minutes as i64);
            on_slide => |desk, spot| desk.slide(spot);
            on_pick_day => |desk, i| desk.pick_day(i);
            on_pick_hour => |desk, i| desk.pick_minute(360 + 180 * i as u32);
            on_page => |desk, way| desk.page(way);
            on_flip => |desk| desk.flip();
            on_pick_repeat => |desk, i| desk.pick_repeat(i as usize);
            on_save => |desk| desk.save();
            on_delete => |desk| desk.delete();
            on_back => |desk| desk.back();
            on_name_typed => |desk| desk.name_typed();
            on_note_typed => |desk| desk.note_typed();
            on_use_time => |desk| desk.use_time();
            on_undo_time => |desk| desk.undo_time();
            on_save_picture => |desk| desk.save_picture();
            on_use_calendar => |desk| desk.use_calendar();
            on_forget_calendar => |desk| desk.forget_calendar();
        );
        on!(self, ui.global::<Ask>(),
            on_answer => |desk, yes| desk.answer(yes);
            on_undo => |desk| desk.undo_question();
            on_leave => |desk| desk.planner.leave();
            on_next => |desk| desk.next_step();
            on_again => |desk| desk.planner.again();
            on_stop => |desk| desk.stop_steps();
        );
        on!(self, ui.global::<Card>(),
            on_done => |desk| desk.done();
            on_snooze => |desk, minutes| desk.snooze(minutes as i64);
            on_until => |desk| desk.snooze_until();
            on_later => |desk| desk.card_over();
            on_see => |desk| desk.see_missed();
            on_undo => |desk| desk.undo();
            on_banner_done => |desk| desk.banner_done();
            on_banner_snooze => |desk| desk.banner_snooze();
            on_banner_undo => |desk| desk.banner_back();
        );
        on!(self, ui.global::<Snap>(),
            on_remind => |desk| desk.remind_snap();
            on_edit => |desk| desk.edit_snap();
            on_copy => |desk| desk.copy_snap();
            on_keep => |desk| desk.keep_snap();
            on_save => |desk| desk.save_snap();
            on_remove => |desk| {
                desk.drop_snap();
                desk.card_over();
            };
        );
        on!(self, ui.global::<Finished>(),
            on_use => |desk, id| desk.use_finished(id);
            on_enter => |desk| if let Some(id) = desk.history.picked() { desk.use_finished(id) };
            on_open => |desk, id| desk.do_again(id as i64);
            on_back => |desk| {
                desk.refresh(); // how many are done
                desk.ui().invoke_open_list();
            };
        );
        // From the shelf to the calendar, to the snippets, or to a file of its own.
        on!(self, ui.global::<Screen>(),
            on_remind => |desk, id| desk.remind_shelved(id as i64, false);
            on_remind_open => |desk| {
                if let Some(id) = desk.shelf.leave_text() {
                    desk.remind_shelved(id, true);
                }
            };
            on_to_snippets => |desk| {
                let (name, text) = desk.shelf.opened_text();
                desk.drawer.add_text(&name, &text);
            };
            on_save_in => |desk| {
                if let Some(id) = desk.shelf.leave_text() {
                    desk.saving.open_for(id);
                }
            };
            on_save_text => |desk| {
                if let Some(path) = desk.shelf.save_text(&desk.folder()) {
                    desk.converter.saved(&path);
                }
            };
            on_save_picture => |desk| {
                if let Some(path) = desk.shelf.save_picture(&desk.folder()) {
                    desk.converter.saved(&path);
                }
            };
        );
        on!(self, ui.global::<LetterCase>(),
            on_keep => |desk| desk.keep_case();
        );
        on!(self, ui.global::<Settings>(),
            on_set_start => |desk, on| desk.set("start", if on { "on" } else { "off" });
            on_set_sound => |desk, i| desk.pick_sound(i);
            on_set_volume => |desk, volume| {
                desk.set("volume", &volume.clamp(0, 100).to_string());
                desk.play();
            };
            on_choose_sound => |desk| desk.choose_sound();
            on_pull_part => |desk, hold, to| desk.pull_part(hold, to);
            on_nudge_part => |desk, way| desk.nudge_part(way);
            on_part_picked => |desk| desk.part_picked();
            on_set_heads_up => |desk, i| desk.set("heads up", HEADS_UP[i as usize % 4].0);
            on_set_again => |desk, i| desk.set("again", AGAIN[i as usize % 3].0);
            on_try_banner => |desk| desk.try_banner();
            on_set_look => |desk, look| desk.set("look", ["auto", "light", "dark"][look as usize % 3]);
            on_set_cat => |desk, cat| desk.set("cat", cat_word(cat));
            on_set_paw => |desk, on| desk.set("small pins", if on { "paw" } else { "cat" });
            on_name_cat => |desk, name| desk.name_cat(&name);
            on_set_calendar => |desk, which| desk.planner.pick(which);
            on_set_shelf => |desk, days| desk.set("shelf", ["1", "7", "never"][days as usize % 3]);
            on_set_case_copies => |desk, on| desk.set("case", if on { "copies" } else { "shows" });
            on_set_hides => |desk, on| desk.set_hides(on);
            on_learn => |desk, which| desk.learn(which);
            on_check_updates => |desk| desk.check_updates();
            on_shortcut_off => |desk, which| desk.new_shortcut(which, None);
        );
        ui.global::<Reminders>().set_items(ModelRc::from(self.items.clone()));
    }

    // Settings

    fn setting(&self, name: &str, usual: &str) -> String {
        self.store.setting(name).ok().flatten().unwrap_or_else(|| usual.into())
    }

    fn set(&self, name: &str, value: &str) {
        self.saved(self.store.set(name, value));
        self.load_settings();
    }

    fn load_settings(&self) {
        let ui = self.ui();
        let settings = Settings::get(&ui);
        let start = self.setting("start", "on") == "on";
        settings.set_start(start);
        let (sound, volume) = (self.sound(), self.volume());
        let i = sound.map_or(0, |sound| 1 + Sound::ALL.iter().position(|other| *other == sound).unwrap_or(0));
        settings.set_sound(i as i32);
        settings.set_volume(volume as i32);
        settings.set_own_sound(self.setting("own sound", "").into());
        self.load_part();
        settings.set_sound_line(match sound {
            None => "No sound".into(),
            Some(_) if volume == 0 => "No sound".into(),
            Some(sound) => {
                let name = match sound {
                    Sound::Windows => "Windows sound",
                    Sound::Chime => "Chime",
                    Sound::Bell => "Bell",
                    Sound::Meow => "Meow",
                    Sound::Mine => "My own",
                };
                if volume == 100 { name.into() } else { format!("{name}, {volume}%").into() }
            }
        });
        settings.set_heads_up(self.which("heads up", "10", &HEADS_UP));
        settings.set_again(self.which("again", "never", &AGAIN));
        settings.set_look(match self.setting("look", "auto").as_str() {
            "light" => 1,
            "dark" => 2,
            _ => 0,
        });
        settings.set_shelf(match self.setting("shelf", "7").as_str() {
            "1" => 0,
            "never" => 2,
            _ => 1,
        });
        self.planner.load_settings();
        settings.set_case_copies(self.setting("case", "shows") == "copies");
        settings.set_paw(self.setting("small pins", "cat") == "paw");
        self.pens.set(read_pens(&self.setting("pens", "")));
        settings.set_hides(self.setting("sharing", "shown") == "hidden");
        settings.set_cat_name(self.setting("cat name", "").into());
        settings.set_version(RELEASE.0.into());
        settings.set_released(say::with_year(released()).into());
        Look::get(&ui).set_cat(
            CATS.into_iter().find(|cat| cat_word(*cat) == self.setting("cat", "")).unwrap_or_default(),
        );
        self.computer.start_with_windows(start);
        self.follow_look();
    }

    /// The laptop can be on for weeks, so this is counted every time the settings open.
    fn show_age(&self) {
        let ui = self.ui();
        if ui.get_mode() == Mode::Settings {
            let age = say::old(released(), self.computer.now().day()).unwrap_or_default();
            Settings::get(&ui).set_age(age.into());
        }
    }

    /// Opens the page with all versions in the browser. A second click right after it doesn't open it again.
    fn check_updates(&self) {
        let ui = self.ui();
        let settings = Settings::get(&ui);
        if !settings.get_opens() {
            settings.set_opens(true);
            self.computer.open_link(RELEASES);
            self.later(OPENING, |desk| Settings::get(&desk.ui()).set_opens(false));
        }
    }

    /// Which one of these is saved.
    fn which(&self, name: &str, usual: &str, all: &[(&str, i64)]) -> i32 {
        let saved = self.setting(name, usual);
        let find = |word: &str| all.iter().position(|(other, _)| *other == word);
        find(&saved).or_else(|| find(usual)).unwrap_or(0) as i32
    }

    /// The pill comes out this many minutes before something is due. None if it never does.
    fn heads_up(&self) -> Option<i64> {
        Some(HEADS_UP[self.which("heads up", "10", &HEADS_UP) as usize].1).filter(|minutes| *minutes > 0)
    }

    /// How often a reminder rings again that nobody answered.
    fn rings_again(&self) -> Option<i64> {
        Some(AGAIN[self.which("again", "never", &AGAIN) as usize].1).filter(|minutes| *minutes > 0)
    }

    // Sound

    /// What plays when something is due. None is silence.
    fn sound(&self) -> Option<Sound> {
        match self.setting("sound", "on").as_str() {
            "off" => None,
            word => Some(Sound::read(word).unwrap_or(Sound::Windows)),
        }
    }

    fn volume(&self) -> u32 {
        self.setting("volume", "100").parse().unwrap_or(100).min(100)
    }

    fn play(&self) {
        let volume = self.volume();
        if let Some(sound) = self.sound().filter(|_| volume > 0) {
            self.computer.sound(sound, volume);
        }
    }

    /// Picks a sound and plays it. The user's own needs a file first.
    fn pick_sound(&self, i: i32) {
        let sound = (i > 0).then(|| Sound::ALL[(i as usize - 1) % Sound::ALL.len()]);
        if sound == Some(Sound::Mine) && self.setting("own sound", "").is_empty() {
            return self.choose_sound();
        }
        self.set("sound", sound.map_or("off", Sound::word));
        self.play();
    }

    /// The panel folds, so it's never in front of the window to pick a file.
    fn choose_sound(&self) {
        self.computer.choose(Wish::Sound);
        self.ui().invoke_fold();
    }

    /// The user picked a sound file, or nothing if they changed their mind. `own` is None if Windows can't
    /// play it.
    fn sound_chosen(&self, file: Option<(&Path, Option<&str>)>) {
        let ui = self.ui();
        let settings = Settings::get(&ui);
        settings.set_sound_note("".into());
        if let Some((file, own)) = file {
            match own.map(Own::read) {
                Some(Some(own)) => {
                    self.cutting.set(None); // that was for the file from before
                    self.saved(self.store.set("own sound", &name(file)));
                    self.saved(self.store.set("own file", &file.to_string_lossy()));
                    self.saved(self.store.set("own part", &own.to_string()));
                    self.set("sound", Sound::Mine.word());
                    self.play();
                }
                Some(None) => settings.set_sound_note("There’s nothing to hear in it".into()),
                None => settings.set_sound_note("Windows can’t play that one".into()),
            }
        }
        // Back to where it was asked, if nothing else is going on.
        if ui.get_small() {
            ui.invoke_open_notices();
        }
    }

    // The part of the user's own sound that plays

    fn own_file(&self) -> PathBuf {
        self.setting("own file", "").into()
    }

    /// Shows the part that was picked last. Not while someone is picking another one.
    fn load_part(&self) {
        if self.cutting.get().is_none() {
            *self.own.borrow_mut() = Own::read(&self.setting("own part", ""));
            self.show_part();
        }
    }

    fn show_part(&self) {
        let ui = self.ui();
        let settings = Settings::get(&ui);
        let own = self.own.borrow();
        let Some(own) = own.as_ref() else {
            // It was picked before TaDock could do this.
            settings.set_wave(ModelRc::default());
            return settings.set_part_line("Pick the file again to choose".into());
        };
        let gone = !self.computer.there(&self.own_file());
        let spot = |at: u32| at as f32 / own.long as f32;
        if settings.get_wave().iter().ne(own.bars.iter().map(|bar| *bar as i32)) {
            settings.set_wave(list(own.bars.iter().map(|bar| *bar as i32).collect()));
        }
        settings.set_part_from(spot(own.part.from));
        settings.set_part_to(spot(own.part.to));
        settings.set_part_off(gone);
        settings.set_part_line(if gone {
            "The file isn’t there anymore".into()
        } else {
            own.part.say(own.long).into()
        });
    }

    /// Its start (-1), its end (1) or all of it (0) is pulled to here, from 0 to 1.
    fn pull_part(&self, hold: i32, to: f32) {
        if let Some(own) = self.own.borrow_mut().as_mut() {
            let hold = match hold {
                -1 => Hold::Start,
                0 => Hold::Middle,
                _ => Hold::End,
            };
            let hundredths = (to as f64 * own.long as f64 / 10.0).round();
            own.part = own.part.pulled(hold, hundredths as i64 * 10, own.long);
        }
        self.show_part();
    }

    /// The mouse wheel, for a sound that is so long that the mouse can't pick it exactly.
    fn nudge_part(&self, way: i32) {
        if let Some(own) = self.own.borrow_mut().as_mut() {
            own.part = own.part.pulled(Hold::Middle, own.part.from as i64 + 100 * way as i64, own.long);
        }
        self.show_part();
        self.part_picked();
    }

    /// Keeps this part, and plays it. If another one is still being kept, it waits for that.
    fn part_picked(&self) {
        if self.cutting.get().is_some() {
            return;
        }
        let Some(part) = self.own.borrow().as_ref().map(|own| own.part) else { return };
        if Own::read(&self.setting("own part", "")).is_some_and(|own| own.part == part) {
            return self.play();
        }
        self.cutting.set(Some(part));
        self.computer.cut_sound(&self.own_file(), part);
    }

    fn part_kept(&self, file: Option<(&Path, Option<&str>)>) {
        self.cutting.set(None);
        let same = file.is_some_and(|(file, _)| file == self.own_file());
        let own = file.and_then(|(_, own)| own.and_then(Own::read)).filter(|_| same);
        if let Some(own) = own {
            self.saved(self.store.set("own part", &own.to_string()));
            // The mouse may have picked another one since.
            self.part_picked();
        } else if !same && file.is_some_and(|(_, own)| own.is_some()) {
            // It was a part of the file from before, and it took the place of the new one.
            if let Some(own) = self.own.borrow().as_ref() {
                self.cutting.set(Some(own.part));
                self.computer.cut_sound(&self.own_file(), own.part);
            }
        } else {
            self.load_part(); // the old one is still there
        }
    }

    // Sharing the screen

    fn set_hides(&self, on: bool) {
        let works = self.computer.hide_from_sharing(on);
        let note = if works { "" } else { "Needs a newer Windows" };
        Settings::get(&self.ui()).set_hides_note(note.into());
        self.set("sharing", if on && works { "hidden" } else { "shown" });
    }

    /// TaDock's window is there now, so it can be left out of what is shared.
    pub fn use_sharing(&self) {
        if Settings::get(&self.ui()).get_hides() {
            self.computer.hide_from_sharing(true);
        }
    }

    /// What was pulled off the shelf came back, because nobody took it.
    pub fn nobody_took_it(&self) {
        self.shelf.begin();
        self.ui().invoke_open_shelf();
    }

    // Shortcuts

    fn shortcut(&self, which: i32) -> Option<Keys> {
        let (name, usual) = SHORTCUTS[which as usize - 1];
        match self.setting(name, usual).as_str() {
            "off" => None,
            saved => Keys::read(saved).or_else(|| Keys::read(usual)),
        }
    }

    /// Starts to listen to both, and shows them in the settings.
    pub fn use_shortcuts(&self) {
        let ui = self.ui();
        let settings = Settings::get(&ui);
        for which in [1, 2] {
            let keys = self.shortcut(which);
            let works = self.computer.shortcut(which, keys);
            let text = keys.map(|keys| keys.to_string()).unwrap_or_default();
            if which == 1 {
                let usual = SHORTCUTS[0].1;
                let each = if text.is_empty() { usual } else { &text }.split(" + ").map(SharedString::from);
                settings.set_shortcut_keys(ModelRc::new(VecModel::from_iter(each)));
                settings.set_shortcut(text.into());
            } else {
                settings.set_snap_shortcut(text.into());
            }
            self.shortcut_note(which, if works { "" } else { "Used by another app" });
        }
    }

    fn shortcut_note(&self, which: i32, note: &str) {
        let ui = self.ui();
        let settings = Settings::get(&ui);
        match which {
            1 => settings.set_shortcut_note(note.into()),
            _ => settings.set_snap_note(note.into()),
        }
    }

    /// Waits for new keys. Both shortcuts rest meanwhile, so their own keys can be pressed, too.
    fn learn(&self, which: i32) {
        self.use_shortcuts();
        Settings::get(&self.ui()).set_learning(which);
        if which != 0 {
            self.computer.shortcut(1, None);
            self.computer.shortcut(2, None);
            self.shortcut_note(which, "");
        }
    }

    pub fn is_learning(&self) -> bool {
        Settings::get(&self.ui()).get_learning() != 0
    }

    pub fn stop_learning(&self) {
        self.learn(0);
    }

    /// The user pressed these for the shortcut that waits. None if there was only Ctrl, Alt or Shift: then
    /// another app may have taken the rest.
    pub fn heard_keys(&self, keys: Option<Keys>) {
        let which = Settings::get(&self.ui()).get_learning();
        if which == 0 {
            return;
        }
        let Some(keys) = keys else { return self.shortcut_note(which, "Add a key, or try others") };
        let other = 3 - which;
        let trouble = keys.trouble().or_else(|| {
            if self.shortcut(other) == Some(keys) {
                Some(if other == 1 { "That opens TaDock" } else { "That starts a snap" })
            } else if !self.computer.shortcut(which, Some(keys)) {
                Some("Used by another app")
            } else {
                None
            }
        });
        match trouble {
            Some(why) => self.shortcut_note(which, why),
            None => self.new_shortcut(which, Some(keys)),
        }
    }

    fn new_shortcut(&self, which: i32, keys: Option<Keys>) {
        let text = keys.map_or("off".into(), |keys| keys.to_string());
        self.saved(self.store.set(SHORTCUTS[which as usize - 1].0, &text));
        self.learn(0);
    }

    /// The user calls the cat something. It's saved while it's typed, so there's no button for it.
    fn name_cat(&self, typed: &str) {
        let short: String = typed.chars().take(LONGEST_CAT).collect();
        if short != typed {
            Settings::get(&self.ui()).set_cat_name(short.as_str().into());
        }
        self.saved(self.store.set("cat name", short.trim()));
        self.refresh();
    }

    /// What the list and the pill say when nothing is waiting.
    fn nothing_left(&self) -> String {
        match self.setting("cat name", "").as_str() {
            "" => "Nothing left to do".into(),
            name => format!("Nothing left to do, {name}"),
        }
    }

    /// Where the cat sits along the top of the screen, counted from the middle.
    pub fn place(&self) -> i32 {
        self.setting("place", "0").parse().unwrap_or(0)
    }

    pub fn remember_place(&self, place: i32) {
        self.saved(self.store.set("place", &place.to_string()));
    }

    /// Light or dark, from the settings or from Windows.
    pub fn follow_look(&self) {
        let ui = self.ui();
        let dark = match Settings::get(&ui).get_look() {
            1 => false,
            2 => true,
            _ => self.computer.dark(),
        };
        Look::get(&ui).set_dark(dark);
    }

    // Waking up

    /// Looks for reminders that are due. Called when it's time, and after the laptop slept or
    /// TaDock was hidden. `why` says what was going on if some were missed.
    pub fn check(&self, why: &str) {
        let now = self.computer.now();
        let Some(ringing) = self.saved(self.store.ringing(now)) else { return };
        let mut sound = false;
        self.cant_note.set(false);
        for reminder in ringing {
            if self.saved(self.store.mark_told(reminder.id)).is_none() {
                self.cant_note.set(true);
            }
            if reminder.when().until(now) <= ON_TIME {
                self.due.borrow_mut().push(reminder.id);
                sound = true;
            } else {
                self.missed.borrow_mut().push(reminder.id);
            }
        }
        if !self.missed.borrow().is_empty() {
            Card::get(&self.ui()).set_missed_why(why.into());
        }
        // Once in a minute, however often this looks.
        if let Some(every) = self.rings_again()
            && self.rang.replace(Some(now)) != Some(now)
        {
            for reminder in self.store.waiting().unwrap_or_default() {
                let late = reminder.when().until(now);
                let again = late > 0 && late <= RING_FOR && late % every == 0;
                if !again || self.missed.borrow().contains(&reminder.id) {
                    continue;
                }
                sound = true;
                let mut due = self.due.borrow_mut();
                if !due.contains(&reminder.id) {
                    due.push(reminder.id);
                }
            }
        }
        if sound {
            self.play();
        }
        self.refresh();
        self.show_cards();
        self.peek(now);
    }

    /// Some minutes before something is due, the pill comes out for a few seconds and goes back.
    fn peek(&self, now: Moment) {
        let Some(ahead) = self.heads_up() else { return };
        let waiting = self.store.waiting().unwrap_or_default();
        // A little later is fine too, in case the laptop was asleep.
        let soon = waiting.iter().any(|r| (ahead - 2..=ahead).contains(&now.until(r.when())));
        if soon && matches!(self.ui().get_mode(), Mode::Nap | Mode::Rest) {
            Reminders::get(&self.ui()).set_peek(true);
            self.refresh();
            self.later(PEEK, |desk| Reminders::get(&desk.ui()).set_peek(false));
            // A second later the pill is gone, so nobody sees "in 10 min" turn back into the time.
            self.later(PEEK + Duration::from_secs(1), |desk| desk.refresh());
        }
    }

    /// Keeps a copy of everything, once a day. If it doesn't work today, it tries again next time. And
    /// clears what was on the shelf long enough, and the pictures of what was finished a while ago.
    pub fn tidy_up(&self, folder: &Path) {
        let now = self.computer.now();
        let _ = self.store.back_up(folder, now.day());
        self.shelf.clear();
        self.saved(self.store.forget_pictures(now.plus(-PICTURE_STAYS * 1440)));
        self.clean_up();
    }

    /// TaDock just started. `lost` are pictures that its list doesn't know, because it was damaged.
    pub fn check_shelf(&self, lost: &[PathBuf]) {
        self.shelf.rescue(lost);
        self.shelf.clean_up();
        self.clean_up();
    }

    /// The pictures that reminders are about, also the ones that can still come back.
    pub fn pictures(&self) -> Option<Vec<PathBuf>> {
        let mut still = self.saved(self.store.reminder_pictures())?;
        let (leaving, undo, banner) = (self.leaving.borrow(), self.undo.borrow(), self.banner_undo.borrow());
        let card = if let Some(Undo::Due(how)) = &*undo { Some(how) } else { None };
        let on_banner = if let Some((_, Back::How(how))) = &*banner { Some(how) } else { None };
        let hows = leaving.iter().map(|leaving| &leaving.how).chain(card).chain(on_banner);
        still.extend(hows.filter_map(|how| Some(how.reminder().about.as_ref()?.value.clone())));
        still.extend(self.planner.with_undo(|r| r.about.as_ref().map(|about| about.value.clone())).flatten());
        let (pick, drafts, snoozing) = (self.pick.borrow(), self.drafts.borrow(), self.snoozing.borrow());
        let not_saved = match (&*undo, &*banner) {
            (Some(Undo::Draft(unsaved)), _) | (_, Some((_, Back::Draft(unsaved)))) => Some(&unsaved.pick),
            _ => None,
        };
        let open =
            drafts.iter().chain(&*snoozing).map(|unsaved| &unsaved.pick).chain(&*pick).chain(not_saved);
        still.extend(open.filter_map(|pick| match &pick.about {
            Some(Source::Saved(about)) => Some(about.value.clone()),
            _ => None,
        }));
        Some(still.into_iter().map(PathBuf::from).collect())
    }

    /// Nobody can ask for the other ones anymore, so they go to the Recycle Bin.
    fn clean_up(&self) {
        if let Some(still) = self.pictures() {
            self.computer.clean_up(Pictures::Reminders, &still);
        }
    }

    /// When to look again: the next reminder, some minutes before one (the pill peeks out), when one rings
    /// again, or midnight. Right away if one is due and didn't ring yet.
    /// None if nothing changed since the last time this was asked.
    pub fn next_wake(&self) -> Option<Moment> {
        if !self.changed.replace(false) {
            return None;
        }
        let now = self.computer.now();
        // Something came due while TaDock was still drawing or saving. The alarm for it is about to be set to a later
        // time, so it would never ring.
        let just_due = || self.store.ringing(now).is_ok_and(|ringing| !ringing.is_empty());
        if !self.cant_note.get() && just_due() {
            return Some(now);
        }
        let midnight = Moment::new(now.day().plus(1), 0);
        let waiting = self.store.waiting().unwrap_or_default();
        let next = waiting.iter().map(Reminder::when).find(|at| *at > now);
        let before = self
            .heads_up()
            .and_then(|ahead| waiting.iter().map(|r| r.when().plus(-ahead)).find(|at| *at > now));
        let again = self.rings_again().and_then(|every| {
            let late = waiting.iter().map(|r| (r.when(), r.when().until(now))).filter(|(_, late)| *late >= 0);
            let next = late.map(|(at, late)| (at, (late / every + 1) * every));
            next.filter(|(_, wait)| *wait <= RING_FOR).map(|(at, wait)| at.plus(wait)).min()
        });
        [before, next, again, Some(midnight)].into_iter().flatten().min()
    }

    // The list and the pill

    fn item(&self, reminder: &Reminder, now: Moment) -> Item {
        let at = reminder.when();
        let (time, half) = say::clock(at.minute());
        let just_now = at == now; // the card is showing it right now
        Item {
            id: reminder.id as i32,
            name: reminder.name.as_str().into(),
            when: if just_now { "Due now".into() } else { say::row(at, now).into() },
            time: time.into(),
            half: half.into(),
            repeats: reminder.repeat != Repeat::Once,
            sign: self.viewer.sign(reminder.about.as_ref()),
            noted: !own_note(reminder).is_empty(),
            done: false,
            gone: false,
            fresh: self.fresh.get() == reminder.id,
        }
    }

    pub fn refresh(&self) {
        let now = self.computer.now();
        let Some(waiting) = self.saved(self.store.waiting()) else { return };
        let done = |days: i32| self.store.done_between(now.day().plus(1 - days), now.day()).unwrap_or(0);
        let all = self.store.count_finished("", now).unwrap_or(0);
        let today = if done(1) > 0 { format!("{} done today", done(1)) } else { String::new() };
        let ui = self.ui();
        let screen = Reminders::get(&ui);
        screen.set_finished(match done(7) {
            _ if !today.is_empty() => today.as_str().into(),
            0 if all == 0 => "".into(),
            0 => "What you finished".into(),
            week => format!("{week} done this week").into(),
        });

        let leaving = self.leaving.borrow();
        let here = waiting.iter().filter(|r| !leaving.iter().any(|l| l.how.reminder().id == r.id));
        let mut rows: Vec<(&Reminder, Item)> = here.take(MOST_ROWS).map(|r| (r, self.item(r, now))).collect();
        rows.extend(leaving.iter().map(|l| {
            let (gone, reminder) = (matches!(l.how, How::Was(_)), l.how.reminder());
            (reminder, Item { gone, done: !gone, ..self.item(reminder, now) })
        }));
        rows.sort_by_key(|(r, _)| (r.when(), r.id));
        // The first one has room to say more.
        if let Some((r, item)) = rows.first_mut() {
            let mut line = item.when.to_string();
            if r.repeat != Repeat::Once {
                line += &format!(" · {}", say::repeats(r.repeat, r.due.day(), r.date));
            }
            let note = own_note(r);
            if !note.is_empty() {
                line += &format!(" · {}", note.split_whitespace().take(20).collect::<Vec<_>>().join(" "));
            }
            item.when = line.into();
        }
        let rows: Vec<Item> = rows.into_iter().map(|(_, item)| item).collect();
        let new = rows.iter().position(|row| row.fresh).map_or(-1, |i| i as i32);
        show(&self.items, rows);
        screen.set_new(new);

        screen.set_nothing(self.nothing_left().into());
        self.forget_old_drafts();
        self.show_line();
        self.show_banner();
    }

    /// The line at the top: what still waits for the user, or what comes next.
    fn show_line(&self) {
        let (ui, now) = (self.ui(), self.computer.now());
        let screen = Reminders::get(&ui);
        let waiting = self.store.waiting().unwrap_or_default();
        let done = self.store.done_between(now.day(), now.day()).unwrap_or(0);
        let today = if done > 0 { format!("{done} done today") } else { String::new() };
        let late = waiting.iter().take_while(|r| r.when() <= now).count();
        // What was typed and not saved comes first. Its screen also says what is late.
        let unanswered = if let Some(unsaved) = self.drafts.borrow().first() {
            let name = unsaved.pick.name(&unsaved.name);
            let name = if name.is_empty() { unsaved.pick.old_name.clone() } else { name };
            Some((if name.is_empty() { "Your reminder".into() } else { name }, "Not saved yet"))
        } else if let Some(found) = self.snapped.borrow().as_ref().filter(|_| self.snap_waits.get()) {
            Some((found.name.clone(), "Your snap"))
        } else {
            let typed = screen.get_typed();
            (!typed.trim().is_empty()).then(|| (in_short(&typed), "Not added yet"))
        };
        screen.set_waits(unanswered.is_some() || late > 0);
        let next = waiting.get(late).filter(|_| screen.get_peek());
        let (name, time) = match (waiting.first(), late) {
            _ if let Some(next) = next => (next.name.clone(), say::row(next.when(), now)),
            _ if let Some((name, what)) = unanswered => (name, what.into()),
            (Some(first), 0) => {
                let at = first.when();
                let today = at.day() == now.day();
                (first.name.clone(), if today { clock(at.minute()) } else { soon(at, now) })
            }
            (Some(first), 1) => {
                let at = first.when();
                let today = at.day() == now.day();
                (
                    first.name.clone(),
                    if today { format!("Missed {}", clock(at.minute())) } else { say::row(at, now) },
                )
            }
            (Some(_), _) => (format!("{late} missed"), "See them".into()),
            (None, _) => (self.nothing_left(), today),
        };
        screen.set_pill_name(name.into());
        screen.set_pill_time(time.into());
        screen.set_late(late > 0);
    }

    /// While a screen is open: keeps "in 45 min" and the picker true.
    fn look_again(&self) {
        self.refresh();
        if self.ui().get_mode() == Mode::Edit {
            self.show_pick(true);
        }
    }

    /// Lights up a row for a moment, so the eye finds it.
    fn light_up(&self, id: i64) {
        self.fresh.set(id);
        self.later(FRESH, move |desk| {
            if desk.fresh.get() == id {
                desk.fresh.set(0);
                desk.refresh();
            }
        });
    }

    fn next_number(&self) -> u32 {
        self.count.set(self.count.get() + 1);
        self.count.get()
    }

    fn leave(&self, how: How) {
        let number = self.next_number();
        self.leaving.borrow_mut().push(Leaving { number, how });
        self.later(UNDO, move |desk| {
            desk.leaving.borrow_mut().retain(|l| l.number != number);
            desk.refresh();
        });
        self.refresh();
    }

    /// Takes a row back out of the ones that are leaving.
    fn came_back(&self, id: i64) -> Option<How> {
        let mut leaving = self.leaving.borrow_mut();
        let at = leaving.iter().position(|l| l.how.reminder().id == id)?;
        Some(leaving.remove(at).how)
    }

    fn tick(&self, id: i64) {
        if let Some(how) = self.came_back(id) {
            self.take_back(&how);
        } else if let Some(Some(ticked)) = self.saved(self.store.tick(id, self.computer.now())) {
            self.ui().invoke_wag();
            if !self.asks_after_done(&ticked) {
                self.leave(How::Ticked(ticked));
            }
        }
        self.refresh();
    }

    /// Done before its time in the user's calendar, so that would still remind them. What repeats goes on there, too.
    fn asks_after_done(&self, ticked: &Ticked) -> bool {
        let (of, again) = (Of::Finished(ticked.history), How::Ticked(ticked.clone()));
        ticked.next.is_none() && self.planner.asks(of, &ticked.before, None, "Done", again)
    }

    fn undo_delete(&self, id: i64) {
        if let Some(how) = self.came_back(id) {
            self.take_back(&how);
        }
        self.refresh();
    }

    fn take_back(&self, how: &How) {
        match how {
            How::Ticked(ticked) => self.saved(self.store.untick(ticked)),
            How::Was(reminder) => self.saved(self.store.put(reminder)),
        };
    }

    // Quick add

    fn hear(&self) {
        let ui = self.ui();
        let screen = Reminders::get(&ui);
        let text = screen.get_typed();
        let now = self.computer.now();
        screen.set_nudge(false);
        self.show_line();
        if text.trim().is_empty() {
            self.heard.take();
            return screen.set_heard(Shown::Nothing);
        }
        let heard = read(&text, now);
        screen.set_heard(if let Some(what) = &heard.no_such {
            screen.set_chip(format!("There’s no {what}").into());
            Shown::Wrong
        } else if let Some(gone) = heard.passed {
            screen.set_chip(format!("{} has passed", soon(gone, now)).into());
            Shown::Wrong
        } else if let Some(at) = heard.when() {
            let date = heard.date.unwrap_or(at.day().parts().2);
            screen.set_chip(if heard.repeat == Repeat::Once {
                soon(at, now).into()
            } else {
                format!("{}, {}", say::repeats(heard.repeat, at.day(), date), say::time(at.minute())).into()
            });
            Shown::Ready
        } else {
            let [guess, second] = heard.suggest(now);
            screen.set_guess(soon(guess, now).into());
            screen.set_second_guess(soon(second, now).into());
            Shown::Asks
        });
        *self.heard.borrow_mut() = Some(heard);
    }

    fn add(&self) {
        // The clock may have moved since the last letter.
        self.hear();
        let at = self.heard.borrow().as_ref().map(|h| h.when());
        match at {
            Some(Some(at)) => self.add_at(at),
            Some(None) => Reminders::get(&self.ui()).set_nudge(true),
            None => {}
        }
    }

    fn add_guess(&self, i: usize) {
        self.hear();
        let guess = self.heard.borrow().as_ref().map(|h| h.suggest(self.computer.now())[i.min(1)]);
        if let Some(at) = guess {
            self.add_at(at);
        }
    }

    fn add_at(&self, at: Moment) {
        let Some(heard) = self.heard.take() else { return };
        let ui = self.ui();
        let (name, note) = split(&heard.name, &Reminders::get(&ui).get_typed());
        let draft = Draft { note, repeat: heard.repeat, date: heard.date, ..Draft::new(&name, at) };
        let Some(id) = self.saved(self.store.add(&draft)) else { return };
        Reminders::get(&ui).set_typed("".into());
        ui.invoke_wag();
        self.hear();
        self.light_up(id);
        self.refresh();
    }

    /// Another one for the next time TaDock opens.
    fn next_sample(&self) {
        self.sample.set((self.sample.get() + 1) % SAMPLES.len());
        Reminders::get(&self.ui()).set_sample(SAMPLES[self.sample.get()].into());
    }

    // What was finished

    /// The button on its row: copies a day, puts something back that was ticked too early, or does it again.
    fn use_finished(&self, id: i32) {
        if id < 0 {
            return self.history.copy_day(id);
        }
        let id = id as i64;
        let Some(Some(old)) = self.saved(self.store.one_finished(id)) else { return self.history.refresh() };
        if old.due <= self.computer.now() {
            return self.do_again(id);
        }
        if let Some(Some(back)) = self.saved(self.store.put_back(id)) {
            self.light_up(back.id);
            self.ui().invoke_open_list();
        }
    }

    /// A new reminder with the same name and note: for the time it had, or else the same time tomorrow.
    /// The old one stays in the history.
    fn do_again(&self, id: i64) {
        let Some(Some(old)) = self.saved(self.store.one_finished(id)) else { return self.history.refresh() };
        let now = self.computer.now();
        let tomorrow = Moment::new(now.day().plus(1), old.due.minute());
        let at = if old.due > now { old.due } else { tomorrow };
        // Its picture is gone after a while, and that's nothing to worry about.
        let gone = |about: &About| about.what == What::Picture && self.viewer.is_lost(about);
        let about = old.about.filter(|about| !gone(about)).map(Source::Saved);
        let pick = Pick {
            origin: Origin::History,
            about,
            calendar: self.planner.known(&old.calendar),
            finished: Some(id),
            ..Pick::new(None, &old.name, at, Repeat::Once, None)
        };
        self.start_pick(pick, &old.note, false);
    }

    // The edit screen

    /// The calendar button, or the time that was understood.
    fn pick_typed(&self) {
        self.hear();
        let now = self.computer.now();
        let heard = self.heard.borrow();
        let ((name, note), at, repeat, date) = match heard.as_ref() {
            Some(h) => {
                let words = split(&h.name, &Reminders::get(&self.ui()).get_typed());
                (words, h.when().unwrap_or_else(|| h.suggest(now)[0]), h.repeat, h.date)
            }
            None => (Default::default(), next_hour(now), Repeat::Once, None),
        };
        drop(heard);
        self.start_pick(Pick::new(None, &name, at, repeat, date), &note, true);
    }

    fn change(&self, id: i64, with_name: bool) {
        let Some(Some(reminder)) = self.saved(self.store.get(id)) else { return self.refresh() };
        let now = self.computer.now();
        // A missed one can't stay in the past, so suggest the next full hour.
        let at = if reminder.when() > now { reminder.when() } else { next_hour(now) };
        let date = (at.day() == reminder.due.day()).then_some(reminder.date);
        let pick = Pick::new(Some(id), &reminder.name, at, reminder.repeat, date);
        let about = reminder.about.map(Source::Saved);
        self.start_pick(Pick { about, ..pick }, &reminder.note, with_name);
    }

    fn start_pick(&self, mut pick: Pick, note: &str, with_name: bool) {
        pick.old_note = note.into();
        let name = pick.old_name.clone();
        self.open_pick(Unsaved { pick, name, note: note.into() }, with_name);
    }

    fn open_pick(&self, Unsaved { mut pick, name, note }: Unsaved, with_name: bool) {
        // Something else was open here, and nobody saved it.
        self.put_away_open();
        let now = self.computer.now();
        // It waited for so long that its time is over.
        if pick.at <= now {
            (pick.gone, pick.at, pick.before) = (Some(pick.at), next_hour(now), None);
        }
        pick.turn_to(now.day());
        let ui = self.ui();
        let screen = Picker::get(&ui);
        screen.set_name(name.into());
        screen.set_note(note.into());
        let snoozing = pick.origin == Origin::Due;
        screen.set_can_repeat(!snoozing);
        screen.set_can_delete(pick.id.is_some() && !snoozing);
        screen.set_ok(match pick.id {
            _ if snoozing => "Snooze".into(),
            Some(_) => "Save".into(),
            None => "Remind me".into(),
        });
        let about = pick.about.clone();
        *self.pick.borrow_mut() = Some(pick);
        self.show_pick(false);
        self.viewer.calendar(about);
        ui.invoke_start_edit(with_name);
    }

    /// Puts the picked day and time on the screen. While the user is typing one, that text stays.
    fn show_pick(&self, keep_text: bool) {
        let pick = self.pick.borrow();
        let Some(pick) = pick.as_ref() else { return };
        let now = self.computer.now();
        let today = now.day();
        let others: Vec<Reminder> =
            self.store.waiting().unwrap_or_default().into_iter().filter(|r| Some(r.id) != pick.id).collect();
        let ui = self.ui();
        let screen = Picker::get(&ui);
        let (day, minute) = (pick.at.day(), pick.at.minute());

        if !keep_text {
            screen.set_when(format!("{}, {}", say::near_day(day, today), clock(minute)).into());
        }
        let near = others.iter().find(|r| r.when().until(pick.at).abs() < 15);
        screen.set_bad(pick.bad.is_some());
        screen.set_hint(match (&pick.bad, near) {
            (Some(why), _) => why.as_str().into(),
            _ if let Some(gone) = pick.gone => format!("{} has passed", soon(gone, now)).into(),
            (_, Some(other)) => format!("Near {}", other.name).into(),
            _ => say::away(pick.at, now).into(),
        });

        let cell = |day: Day| DayCell {
            weekday: if day == today { "Today".into() } else { say::weekday(day).into() },
            number: day.parts().2.to_string().into(),
            dots: others.iter().filter(|r| r.when().day() == day).count().min(3) as i32,
            picked: day == pick.at.day(),
            today: day == today,
            off: day < today,
        };
        let cells: Vec<DayCell> = match pick.month {
            None => {
                let first = today.plus(pick.first);
                screen.set_month(say::months(first, first.plus(6)).into());
                (0..7).map(|i| cell(first.plus(i))).collect()
            }
            Some(months) => {
                let first = today.in_months(months, 1);
                let next = today.in_months(months + 1, 1);
                screen.set_month(say::months(first, first).into());
                let blank = (0..first.weekday()).map(|_| DayCell::default());
                blank.chain((0..first.until(next)).map(|i| cell(first.plus(i)))).collect()
            }
        };
        screen.set_cells(list(cells));
        screen.set_whole_month(pick.month.is_some());
        screen.set_can_go_back(pick.month.unwrap_or(pick.first) > 0);
        screen.set_spot(minute as f32 / 1440.0);
        screen.set_past(if day == today { now.minute() as f32 / 1440.0 } else { 0.0 });
        screen.set_others(list(
            others
                .iter()
                .filter(|r| r.when().day() == day)
                .map(|r| r.when().minute() as f32 / 1440.0)
                .collect(),
        ));
        let on_the_hour = minute >= 360 && (minute - 360).is_multiple_of(180);
        screen.set_hour(if on_the_hour { (minute as i32 - 360) / 180 } else { -1 });

        let date = pick.date.unwrap_or(day.parts().2);
        let name = |repeat: Repeat| SharedString::from(say::repeats(repeat, day, date));
        screen.set_repeat(name(pick.repeat));
        screen.set_repeats(list(Repeat::ALL.map(name).to_vec()));
        screen.set_repeat_picked(Repeat::ALL.iter().position(|r| *r == pick.repeat).unwrap_or(0) as i32);
        self.show_offer_of(pick);
        self.show_unsaved(pick);
        // A snooze never goes in the calendar.
        let now = (pick.origin != Origin::Due).then(|| self.preview(pick));
        self.planner.show_row(now.as_ref());
    }

    /// A time in the name counts right away: "Report.pdf in 2 min".
    fn name_typed(&self) {
        let (name, now) = (Picker::get(&self.ui()).get_name(), self.computer.now());
        let changed = self.pick.borrow_mut().as_mut().is_some_and(|pick| pick.hear_name(&name, now));
        if changed {
            self.show_pick(false)
        } else {
            self.show_row()
        }
        self.note_typed();
    }

    fn note_typed(&self) {
        if let Some(pick) = &*self.pick.borrow() {
            self.show_offer_of(pick);
            self.show_unsaved(pick);
        }
    }

    // What isn't saved yet

    /// True if something was typed or picked on the edit screen.
    fn is_changed(&self, pick: &Pick) -> bool {
        let ui = self.ui();
        let screen = Picker::get(&ui);
        let (name, note) = (screen.get_name(), screen.get_note());
        let same = name.trim() == pick.old_name.trim() && note.trim() == pick.old_note.trim();
        !same || (pick.at, pick.repeat) != pick.first_at || pick.bad.is_some()
    }

    /// Then a click in another window leaves it open.
    fn show_unsaved(&self, pick: &Pick) {
        let unsaved = self.is_changed(pick) || (pick.id.is_none() && !pick.old_name.is_empty());
        Picker::get(&self.ui()).set_unsaved(unsaved);
    }

    /// Takes what is on the edit screen, if the user would miss it. What was dropped on the cat isn't anywhere else, so
    /// that also counts if nothing was changed.
    fn unsaved(&self) -> Option<Unsaved> {
        let pick = self.pick.take()?;
        if !self.is_changed(&pick) && pick.origin != Origin::Drop {
            self.pick.replace(Some(pick));
            return None;
        }
        let ui = self.ui();
        let screen = Picker::get(&ui);
        let (name, note) = (screen.get_name().into(), screen.get_note().into());
        Some(Unsaved { pick, name, note })
    }

    /// Something else needs the place of the last snap, or the edit screen.
    pub fn put_away_open(&self) {
        if let Some(unsaved) = self.unsaved() {
            self.put_away(unsaved);
        }
    }

    /// It waits until the user comes back to it.
    fn put_away(&self, mut unsaved: Unsaved) {
        let pick = &mut unsaved.pick;
        if pick.origin == Origin::Due {
            self.snoozing.replace(Some(unsaved));
            return;
        }
        // The last snap is only there until the next one, and something on the shelf clears after a while.
        if let Some(about) = &pick.about
            && !matches!(about, Source::Saved(_))
        {
            let name = pick.name(&unsaved.name);
            pick.about = match self.own_picture(&name, about.clone()) {
                Ok(about) => Some(Source::Saved(about)),
                Err(why) => {
                    self.computer
                        .trouble(&format!("“{name}” is still there, but without its picture. {why}"));
                    None
                }
            };
        }
        match pick.origin {
            Origin::Snap => {
                pick.origin = Origin::Drop;
                self.drop_snap();
            }
            // It was picked up from there.
            Origin::List if pick.id.is_none() => {
                Reminders::get(&self.ui()).set_typed("".into());
                self.hear();
            }
            _ => {}
        }
        self.drafts.borrow_mut().insert(0, unsaved);
    }

    /// Opens what wasn't saved again. False if there's nothing.
    fn resume(&self) -> bool {
        self.forget_old_drafts();
        if self.drafts.borrow().is_empty() {
            return false;
        }
        let unsaved = self.drafts.borrow_mut().remove(0);
        self.open_pick(unsaved, false);
        self.refresh();
        true
    }

    /// A reminder that was finished or deleted meanwhile can't be changed anymore.
    fn forget_old_drafts(&self) {
        let there = |id: i64| !matches!(self.store.get(id), Ok(None));
        self.drafts.borrow_mut().retain(|draft| draft.pick.id.is_none_or(there));
        let late = |draft: &Unsaved| draft.pick.id.is_some_and(there);
        self.snoozing.borrow_mut().take_if(|draft| !late(draft));
    }

    /// The snap got its answer.
    pub fn drop_snap(&self) {
        self.snap_waits.set(false);
        self.banner_undo.borrow_mut().take_if(|(_, back)| matches!(back, Back::Draft(_)));
    }

    /// Its picture has to stay for as long as this is true.
    pub fn snap_waits(&self) -> bool {
        self.snap_waits.get()
    }

    /// Another snap is about to come, so the one that still waits goes on the shelf.
    pub fn shelve_snap(&self) {
        if self.snap_waits.replace(false)
            && let Some(found) = self.snapped.take()
        {
            self.shelf.put_snap(&found.name, &found.text);
            self.refresh();
        }
    }

    /// A click on the line opens what it's about.
    fn see_waiting(&self) {
        if self.resume() {
            return;
        }
        let ui = self.ui();
        if self.snap_waits.get() {
            return self.show_snap();
        }
        let now = self.computer.now();
        let waiting = self.store.waiting().unwrap_or_default();
        let late: Vec<i64> = waiting.iter().filter(|r| r.when() <= now).map(|r| r.id).collect();
        // More than one: the list has room for all of them.
        if late.len() != 1
            || !Reminders::get(&ui).get_typed().trim().is_empty()
            || Reminders::get(&ui).get_peek()
        {
            return ui.invoke_open_list();
        }
        self.due.replace(late);
        self.show_due();
    }

    /// What the note says about when. It only asks, because a note often has other times in it: "gate closes 2pm".
    fn offer(&self, pick: &Pick) -> Option<(Heard, Moment)> {
        let (note, now) = (Picker::get(&self.ui()).get_note(), self.computer.now());
        if pick.seen_note.as_deref() == Some(note.as_str()) {
            return None;
        }
        let heard = typed(&pick.old_note, &note, now)?;
        let at = pick.at_for(&heard, now).filter(|at| *at > now)?;
        let same = at == pick.at && (heard.repeat == Repeat::Once || heard.repeat == pick.repeat);
        (!same).then_some((heard, at))
    }

    fn show_offer_of(&self, pick: &Pick) {
        let (ui, now) = (self.ui(), self.computer.now());
        let screen = Picker::get(&ui);
        let use_it = |(_, at): (Heard, Moment)| match soon(at, now) {
            // The big line already says which day that is.
            _ if at.day() == pick.at.day() => format!("Use {}", say::time(at.minute())),
            when if at.day() == now.day() => format!("Use today, {when}"),
            when if when.starts_with("Tomorrow") => format!("Use {}", when.replacen('T', "t", 1)),
            when => format!("Use {when}"),
        };
        screen.set_offer(self.offer(pick).map(use_it).unwrap_or_default().into());
        screen.set_can_undo_time(pick.before.is_some());
    }

    /// "Use 7:32 PM"
    fn use_time(&self) {
        let offer = self.pick.borrow().as_ref().and_then(|pick| self.offer(pick));
        if let (Some((heard, at)), Some(pick)) = (offer, self.pick.borrow_mut().as_mut()) {
            pick.seen_note = Some(Picker::get(&self.ui()).get_note().into());
            pick.follow(&heard, at, self.computer.now());
        }
        self.show_pick(false);
    }

    /// Back to the time from before. The words in the name stay there then.
    fn undo_time(&self) {
        let now = self.computer.now();
        if let Some(pick) = self.pick.borrow_mut().as_mut() {
            pick.back_to_before(now);
            pick.as_text = pick.said.is_some();
        }
        self.show_pick(false);
    }

    /// The same for only the row about the user's calendar, after the name changed.
    fn show_row(&self) {
        let pick = self.pick.borrow();
        let now = pick.as_ref().filter(|pick| pick.origin != Origin::Due).map(|pick| self.preview(pick));
        self.planner.show_row(now.as_ref());
    }

    /// What the edit screen says right now.
    fn draft(&self, pick: &Pick) -> Draft {
        let ui = self.ui();
        let screen = Picker::get(&ui);
        let name = match pick.name(&screen.get_name()) {
            name if name.is_empty() => pick.old_name.clone(),
            name => name,
        };
        // A change keeps what it's about, and what is new gets its picture after it's saved.
        let about = if let Some(Source::Saved(about)) = &pick.about { Some(about.clone()) } else { None };
        Draft {
            name,
            note: screen.get_note().to_string(),
            due: pick.at,
            repeat: pick.repeat,
            date: pick.date,
            about,
            calendar: pick.calendar.clone(),
        }
    }

    /// The reminder, the way it would be if this was saved.
    fn preview(&self, pick: &Pick) -> Reminder {
        let (draft, before) = (self.draft(pick), pick.id.and_then(|id| self.store.get(id).ok()?));
        before.map_or_else(|| draft.as_new(), |before| before.changed(&draft))
    }

    /// Changes what is picked, and shows it. A time that has passed becomes the next one possible.
    fn repick(&self, act: impl FnOnce(&mut Pick, Moment)) {
        let now = self.computer.now();
        if let Some(pick) = self.pick.borrow_mut().as_mut() {
            let before = (pick.at, pick.repeat);
            act(pick, now);
            // Only looking at another week changes nothing.
            if (pick.at, pick.repeat) != before {
                self.own_time(pick);
            }
        }
        self.show_pick(false);
    }

    fn pick_day(&self, i: i32) {
        self.repick(|pick, now| {
            let today = now.day();
            let day = match pick.month.take() {
                None => today.plus(pick.first + i),
                Some(months) => {
                    let first = today.in_months(months, 1);
                    first.plus(i - first.weekday() as i32)
                }
            };
            let at = Moment::new(day, pick.at.minute());
            pick.set(if at > now { at } else { next_hour(now) }, now);
        });
    }

    fn pick_minute(&self, minute: u32) {
        self.repick(|pick, now| pick.set(Moment::new(pick.at.day(), minute), now));
    }

    fn slide(&self, spot: f32) {
        self.pick_minute(((spot * 96.0).round().clamp(0.0, 95.0)) as u32 * 15);
    }

    /// The small arrows move in steps of 5, the mouse wheel in 15.
    fn step(&self, minutes: i64) {
        self.repick(|pick, now| {
            let size = minutes.abs().max(1);
            let over = pick.at.minute() as i64 % size;
            let step = if minutes > 0 {
                size - over
            } else if over > 0 {
                -over
            } else {
                -size
            };
            pick.set(pick.at.plus(step), now);
        });
    }

    fn page(&self, way: i32) {
        self.repick(|pick, _| match &mut pick.month {
            Some(month) => *month = (*month + way).max(0),
            None => pick.first = (pick.first + 7 * way).max(0),
        });
    }

    fn flip(&self) {
        self.repick(|pick, now| {
            let ((y1, m1, _), (y2, m2, _)) = (now.day().parts(), pick.at.day().parts());
            pick.month = match pick.month {
                None => Some((y2 - y1) * 12 + m2 as i32 - m1 as i32),
                Some(_) => None,
            };
            pick.turn_to(now.day());
        });
    }

    fn pick_repeat(&self, i: usize) {
        self.repick(|pick, now| {
            pick.repeat = Repeat::ALL[i.min(4)];
            while pick.repeat == Repeat::Weekdays && pick.at.day().is_weekend() {
                pick.set(pick.at.plus(1440), now);
            }
        });
    }

    /// Someone types over the big line: "fri 4:30pm", or only "4".
    fn type_when(&self, text: &str) {
        let now = self.computer.now();
        if let Some(pick) = self.pick.borrow_mut().as_mut() {
            pick.hear(text, now);
            self.own_time(pick);
        }
        self.show_pick(true);
    }

    /// The user picked a time by hand, so that one counts. Nothing asks about the other one anymore.
    fn own_time(&self, pick: &mut Pick) {
        (pick.before, pick.gone) = (None, None);
        pick.seen_note = Some(Picker::get(&self.ui()).get_note().into());
    }

    fn stop_typing(&self) {
        let fine = self.pick.borrow().as_ref().is_some_and(|p| p.bad.is_none());
        if fine {
            self.show_pick(false);
        }
    }

    /// What is on the edit screen, if it can be saved. If not, that screen says why.
    fn picked(&self) -> Option<Pick> {
        let now = self.computer.now();
        if let Some(pick) = self.pick.borrow_mut().as_mut() {
            pick.look_at_clock(&Picker::get(&self.ui()).get_name(), now);
        }
        if self.pick.borrow().as_ref().is_none_or(|p| p.bad.is_some() || p.at <= now) {
            self.look_again();
            return None;
        }
        self.pick.take()
    }

    /// Saves it. Nothing if that didn't work, and the user already knows then.
    fn save_picked(&self, pick: Pick) -> Option<Saved> {
        let draft = self.draft(&pick);
        let (id, before, lost) = match pick.id {
            Some(id) => (id, self.saved(self.store.change(id, &draft))?, None),
            None => {
                let (id, lost) = self.add_new(&draft, pick.about)?;
                (id, None, lost)
            }
        };
        if pick.id.is_none() && pick.origin == Origin::List {
            Reminders::get(&self.ui()).set_typed("".into());
            self.hear();
        }
        // The new one knows what is in the calendar now, so the old one doesn't anymore.
        if let Some(old) = pick.finished.filter(|_| !pick.calendar.is_empty()) {
            self.saved(self.store.set_finished_calendar(old, &[]));
        }
        Some(Saved { id, name: draft.name, due: draft.due, before, lost })
    }

    fn save(&self) {
        let Some(pick) = self.picked() else { return };
        if pick.origin == Origin::Due {
            return self.snooze_picked(&pick);
        }
        let from = pick.origin;
        let saved = self.save_picked(pick);
        let ui = self.ui();
        if !matches!(from, Origin::List | Origin::History) {
            // The small card says what it is now, with Undo. If it couldn't be saved, there's nothing to say.
            let Some(saved) = saved else { return self.card_over() };
            let undo = if from == Origin::Snap { Undo::Snap(saved.id) } else { Undo::Dropped(saved.id) };
            if from == Origin::Snap {
                self.drop_snap();
            }
            return self.say_added(&saved, undo);
        }
        if let Some(saved) = saved {
            self.light_up(saved.id);
            ui.invoke_wag();
            if let Some(before) = saved.before
                && let Some(Some(after)) = self.saved(self.store.get(saved.id))
                && self.planner.asks(
                    Of::Waiting(saved.id),
                    &before,
                    Some(&after),
                    "Saved",
                    How::Was(before.clone()),
                )
            {
                return self.refresh();
            }
        }
        ui.invoke_open_list();
    }

    /// "Snooze until". Its name and its text can change, too.
    fn snooze_picked(&self, pick: &Pick) {
        let before = pick.id.and_then(|id| self.saved(self.store.get(id))?);
        let Some(before) = before else { return self.card_over() };
        let Draft { name, note, .. } = self.draft(pick);
        if (&name, note.trim()) != (&before.name, before.note.as_str()) {
            let same = Draft {
                note,
                repeat: before.repeat,
                date: Some(before.date),
                ..Draft::new(&name, before.when())
            };
            self.saved(self.store.change(before.id, &same));
        }
        self.saved(self.store.snooze(before.id, pick.at));
        self.say(&name, &soon(pick.at, self.computer.now()), Undo::Due(How::Was(before)));
    }

    fn delete(&self) {
        let id = self.pick.take().and_then(|p| p.id);
        if let Some(Some(gone)) = id.and_then(|id| self.saved(self.store.remove(id))) {
            if self.planner.asks(Of::Gone, &gone, None, "Deleted", How::Was(gone.clone())) {
                return self.refresh();
            }
            self.leave(How::Was(gone));
        }
        self.ui().invoke_open_list();
    }

    // The user's own calendar

    /// The button on its row. The reminder is saved first, so nothing gets lost without internet.
    fn use_calendar(&self) {
        let Some(pick) = self.picked() else { return };
        let ui = self.ui();
        let saved = self.save_picked(pick);
        self.drop_snap(); // its card doesn't come back after this
        self.snapped.take();
        let reminder = saved.as_ref().and_then(|saved| self.saved(self.store.get(saved.id))?);
        if let (Some(saved), Some(reminder)) = (saved, reminder) {
            self.light_up(saved.id);
            ui.invoke_wag();
            self.refresh();
            if let Some(why) = saved.lost {
                self.no_picture(&saved.name, why);
            }
            if self.planner.start(saved.id, &reminder) {
                return;
            }
        }
        ui.invoke_open_list();
    }

    /// The user says that it isn't in there, so "Add" is back.
    fn forget_calendar(&self) {
        if let Some(pick) = self.pick.borrow_mut().as_mut() {
            pick.calendar.clear();
            if let Some(id) = pick.id {
                self.saved(self.store.set_calendar(id, &[]));
            }
            if let Some(id) = pick.finished {
                self.saved(self.store.set_finished_calendar(id, &[]));
            }
        }
        self.show_row();
    }

    /// The answer to "Update it in your calendar too?"
    fn answer(&self, yes: bool) {
        if yes && self.planner.yes() {
            return;
        }
        // Back to the list, like after saving anything else. But not if the user went on with something else
        // meanwhile.
        let ui = self.ui();
        let busy = ui.get_left_alone();
        self.planner.leave();
        self.clean_up(); // the picture of what was deleted
        if busy {
            ui.set_mode(Mode::Rest);
            self.show_cards();
        } else {
            ui.invoke_open_list();
        }
    }

    /// Undo on the question. The calendar was never touched.
    fn undo_question(&self) {
        let Some(how) = self.planner.undo() else { return };
        self.take_back(&how);
        self.light_up(how.reminder().id);
        self.refresh();
        self.ui().invoke_open_list();
    }

    /// "I saved it": shows the next step, or that it's all done.
    fn next_step(&self) {
        if let Some((name, said)) = self.planner.next() {
            self.clean_up();
            self.show_said(&name, &said, None);
        }
    }

    /// The x on the line.
    fn stop_steps(&self) {
        self.planner.leave();
        self.clean_up();
        self.ui().set_mode(Mode::Rest);
        self.show_cards();
    }

    fn back(&self) {
        let unsaved = self.unsaved();
        let from = unsaved.as_ref().map(|unsaved| unsaved.pick.origin);
        let from = from.or(self.pick.take().map(|pick| pick.origin)).unwrap_or(Origin::List);
        self.go_back(from);
        match unsaved {
            Some(unsaved) if from == Origin::Due => _ = self.snoozing.replace(Some(unsaved)),
            Some(unsaved) => self.not_saved(unsaved),
            None => {}
        }
    }

    /// Back is for leaving, so this doesn't wait on the line. But for a few seconds it can come back.
    fn not_saved(&self, unsaved: Unsaved) {
        let name = unsaved.pick.name(&unsaved.name);
        let name = if name.is_empty() { "Your reminder".into() } else { name };
        let ui = self.ui();
        if matches!(unsaved.pick.origin, Origin::Drop | Origin::Pin) {
            return self.say(&name, "Not saved", Undo::Draft(Box::new(unsaved)));
        }
        self.banner_undo.replace(None);
        Card::get(&ui).set_banner_name(name.into());
        self.banner_says("Not saved", Back::Draft(Box::new(unsaved)));
        self.show_banner();
    }

    fn go_back(&self, from: Origin) {
        match from {
            Origin::List => self.ui().invoke_open_list(),
            Origin::Due => self.show_due(),
            Origin::Snap => self.show_snap(),
            Origin::Drop | Origin::Pin => self.ui().invoke_fold(),
            Origin::Shelf { id, open } => self.shelf.back_to(open.then_some(id)),
            Origin::History => {
                self.history.refresh();
                self.ui().invoke_open_history();
            }
        }
    }

    // Closing

    fn escape(&self) {
        match self.ui().get_mode() {
            Mode::Edit if self.viewer.leave() => {}
            Mode::Edit => self.back(),
            Mode::Ask => self.answer(false),
            Mode::Guide => {}
            Mode::Settings => self.ui().invoke_open_list(),
            Mode::Notices => self.ui().set_mode(Mode::Settings),
            Mode::Saving => self.saving.back(),
            Mode::Tour => self.ui().invoke_leave_page(),
            _ if self.history.escape()
                || self.drawer.escape()
                || self.converter.escape()
                || self.shelf.escape() => {}
            _ => self.ui().invoke_fold(),
        }
    }

    /// The panel or a card was closed.
    fn folded(&self) {
        self.drawer.folded();
        self.shelf.folded();
        self.history.folded();
        self.converter.closed();
        self.leaving.take();
        self.next_sample();
        let from = self.unsaved().map(|unsaved| {
            let from = unsaved.pick.origin;
            self.put_away(unsaved);
            // This one waits on the line now.
            if from == Origin::Due { from } else { Origin::List }
        });
        self.refresh();
        // Closed without picking a time: the card comes back.
        match from.or(self.pick.take().map(|pick| pick.origin)) {
            Some(Origin::Due) => return self.show_due(),
            Some(Origin::Snap) => return self.show_snap(),
            _ => {}
        }
        if !self.snap_waits.get() {
            self.snapped.take();
        }
        // Closed the card itself: it waits in the list, and on the line. After anything else it comes back, because
        // nobody answered it.
        if self.ui().get_folded_from() == Mode::Due {
            self.on_card.take();
            self.due.take();
        }
        self.undo.take();
        self.banner_undo.take();
        self.trying.take();
        self.clean_up();
        self.show_cards();
    }

    // The cards

    /// Brings up the next card that is waiting, unless someone is typing.
    pub fn show_cards(&self) {
        let now = self.computer.now();
        let late = |id: &i64| matches!(self.store.get(*id), Ok(Some(r)) if r.when() <= now);
        self.due.borrow_mut().retain(late);
        self.missed.borrow_mut().retain(late);
        if self.on_card.get().is_some_and(|id| !self.due.borrow().contains(&id)) {
            self.on_card.take(); // it was answered somewhere else, like in the list
        }
        let ui = self.ui();
        // What is due comes first, and then the question about the calendar or the line for it is back.
        let mode = ui.get_mode();
        let free = matches!(mode, Mode::Nap | Mode::Rest | Mode::Ask | Mode::Guide);
        match mode {
            Mode::Due => self.show_due(),
            _ if free && !self.missed.borrow().is_empty() => {
                let ids = self.missed.borrow();
                let names: Vec<String> =
                    ids.iter().filter_map(|id| Some(self.store.get(*id).ok()??.name)).collect();
                let card = Card::get(&ui);
                card.set_missed(format!("{} missed", names.len()).into());
                card.set_missed_names(names.join(", ").into());
                ui.set_menu(false);
                ui.set_mode(Mode::Missed);
            }
            _ if free && !self.due.borrow().is_empty() => self.show_due(),
            Mode::Nap | Mode::Rest if self.planner.show() => {}
            Mode::Nap | Mode::Rest => self.converter.show_card(),
            _ => {}
        }
        self.show_banner();
    }

    // The banner

    /// Something is due while TaDock is in use. Then it shows on a small banner under the panel, and
    /// whatever is being typed can go on.
    fn show_banner(&self) {
        let ui = self.ui();
        let (card, mode) = (Card::get(&ui), ui.get_mode());
        // At rest, the large card comes up. The others are over in a few seconds, and then it does, too. Below the line
        // that says what to press is the page where to press it.
        let at_rest = matches!(mode, Mode::Nap | Mode::Rest | Mode::Due | Mode::Guide);
        let busy = !at_rest && !matches!(mode, Mode::Said | Mode::Aim | Mode::Dropped);
        if !busy {
            self.banner_undo.take();
        } else if self.banner_undo.borrow().is_some() {
            return card.set_banner(true); // what was just done, for a moment
        }
        card.set_banner_said("".into());
        let now = self.computer.now();
        let late = if busy { self.not_answered(mode, now) } else { Vec::new() };
        self.on_banner.set(late.first().map(|r| r.id));
        if let Some(first) = late.first() {
            let at = first.when();
            let line = if at.until(now) <= ON_TIME { "Due now" } else { "Missed" };
            let more = if late.len() > 1 { format!(", and {} more", late.len() - 1) } else { String::new() };
            card.set_banner_name(first.name.as_str().into());
            card.set_banner_line(format!("{line}, {}{more}", clock(at.minute())).into());
            self.viewer.banner(Some((first.id, first.about.clone())));
        } else if busy && self.trying.get().is_some() {
            card.set_banner_name("Just a test".into());
            card.set_banner_line(format!("Due now, {}", clock(now.minute())).into());
            self.viewer.banner(None);
        } else {
            self.viewer.banner(None);
        }
        card.set_banner(!late.is_empty() || (busy && self.trying.get().is_some()));
    }

    /// What is due or was missed, except what this screen is already about.
    fn not_answered(&self, mode: Mode, now: Moment) -> Vec<Reminder> {
        let open = self.pick.borrow().as_ref().and_then(|pick| pick.id);
        let mut ids = self.due.borrow().clone();
        if mode != Mode::Missed {
            ids.extend(self.missed.borrow().iter());
        }
        let known = ids.into_iter().filter(|id| Some(*id) != open);
        known.filter_map(|id| self.store.get(id).ok()?).filter(|r| r.when() <= now).collect()
    }

    /// Shows the banner and plays the sound, so nobody has to wait for a real reminder to see how it is.
    fn try_banner(&self) {
        let number = self.next_number();
        self.trying.set(Some(number));
        self.play();
        self.show_banner();
        self.later(PEEK, move |desk| {
            if desk.trying.get() == Some(number) {
                desk.trying.take();
                desk.show_banner();
            }
        });
    }

    fn banner_done(&self) {
        self.trying.take();
        let now = self.computer.now();
        if let Some(id) = self.on_banner.get()
            && let Some(Some(ticked)) = self.saved(self.store.tick(id, now))
        {
            let said = ticked.next.map_or("Done".into(), |next| format!("Next: {}", soon(next, now)));
            self.banner_answered(&said, How::Ticked(ticked));
        }
        self.refresh();
    }

    fn banner_snooze(&self) {
        self.trying.take();
        let until = self.computer.now().plus(SHORT_SNOOZE);
        if let Some(id) = self.on_banner.get()
            && let Some(Some(before)) = self.saved(self.store.snooze(id, until))
        {
            self.banner_answered(&format!("Again at {}", clock(until.minute())), How::Was(before));
        }
        self.refresh();
    }

    fn banner_answered(&self, said: &str, how: How) {
        let answered = self.on_banner.get();
        self.due.borrow_mut().retain(|id| Some(*id) != answered);
        self.missed.borrow_mut().retain(|id| Some(*id) != answered);
        if self.on_card.get() == answered {
            self.on_card.take(); // its large card was up before
        }
        self.banner_says(said, Back::How(how));
    }

    /// Says what happened for a few seconds, with Undo. After that the next one shows, if there is one.
    fn banner_says(&self, said: &str, back: Back) {
        let number = self.next_number();
        self.banner_undo.replace(Some((number, back)));
        let ui = self.ui();
        Card::get(&ui).set_banner_said(said.into());
        ui.invoke_wag();
        self.later(UNDO, move |desk| {
            let same = matches!(&*desk.banner_undo.borrow(), Some((other, _)) if *other == number);
            if same {
                desk.banner_undo.take();
                desk.show_banner();
            }
        });
    }

    fn banner_back(&self) {
        let how = match self.banner_undo.take() {
            Some((_, Back::How(how))) => how,
            Some((_, Back::Draft(unsaved))) => {
                return self.open_pick(*unsaved, false);
            }
            None => return,
        };
        self.take_back(&how);
        self.due.borrow_mut().insert(0, how.reminder().id);
        self.refresh();
    }

    /// Shows the first reminder that is due, and says how many more there are.
    fn show_due(&self) {
        let ids = self.due.borrow().clone();
        let id = self.on_card.get().or(ids.first().copied());
        let Some(reminder) = id.and_then(|id| self.store.get(id).ok()?) else { return self.card_over() };
        let more = ids.iter().filter(|other| **other != reminder.id).count();
        let ui = self.ui();
        let card = Card::get(&ui);
        let (time, half) = say::clock(reminder.when().minute());
        card.set_name(reminder.name.as_str().into());
        let there = self.viewer.card(reminder.id, reminder.about.as_ref());
        card.set_note(in_short(if there { own_note(&reminder) } else { &reminder.note }).into());
        let line = if reminder.when().until(self.computer.now()) <= ON_TIME { "Due now" } else { "Missed" };
        card.set_line(if more == 0 { line.into() } else { format!("{line}, and {more} more").into() });
        card.set_time(time.into());
        card.set_half(half.into());
        if self.on_card.replace(Some(reminder.id)) != Some(reminder.id) {
            self.unseen.set(false);
        }
        ui.set_menu(false);
        ui.set_mode(Mode::Due);
    }

    /// A card was up for a while and nobody touched it. If nobody was at the laptop, it waits for
    /// them to come back, and then for one more minute.
    fn card_ignored(&self) {
        let away = self.computer.idle() >= AWAY;
        if self.ui().get_mode() == Mode::Due && (self.unseen.replace(away) || away) {
            return;
        }
        // Copying its text or saving its picture is an answer, too. Without any, it waits on the line.
        let ui = self.ui();
        if ui.get_mode() == Mode::Snapped && (Snap::get(&ui).get_copied() || self.snap_saved.get()) {
            self.drop_snap();
        }
        self.card_over();
    }

    /// The card is closed. Whatever is still due waits in the list, and the cat keeps its eyes open.
    pub fn card_over(&self) {
        let ui = self.ui();
        match ui.get_mode() {
            Mode::Said | Mode::Aim | Mode::Snapped => {
                // A pin took the place of an older one. Its pictures aren't needed anymore.
                if matches!(self.undo.take(), Some(Undo::Fed(put)) if put.iter().any(|(_, old)| old.is_some()))
                {
                    self.shelf.clean_up();
                }
                if !self.snap_waits.get() {
                    self.snapped.take();
                }
                self.clean_up(); // the picture of a reminder that was taken back
            }
            Mode::Made | Mode::Problem => self.converter.closed(),
            Mode::Missed => {
                self.missed.take();
            }
            _ => {
                self.on_card.take();
                self.due.take();
                self.viewer.card_over();
            }
        }
        ui.set_mode(Mode::Rest);
        self.refresh();
        self.show_cards();
    }

    fn see_missed(&self) {
        self.missed.take();
        self.ui().invoke_open_list();
    }

    /// The small card that says what happened, with Undo.
    fn say(&self, name: &str, said: &str, undo: Undo) {
        self.show_said(name, said, Some(undo));
    }

    fn show_said(&self, name: &str, said: &str, undo: Option<Undo>) {
        let ui = self.ui();
        let card = Card::get(&ui);
        card.set_said_name(name.into());
        card.set_said(said.into());
        card.set_said_sorry("".into());
        card.set_can_undo(undo.is_some());
        // Anything else leaves what is due waiting for its answer.
        if matches!(undo, Some(Undo::Due(_))) {
            self.answered();
        }
        *self.undo.borrow_mut() = undo;
        self.refresh();
        ui.set_mode(Mode::Said);
        ui.invoke_wag();
    }

    /// The one on the card of what is due got its answer.
    fn answered(&self) {
        if let Some(id) = self.on_card.take() {
            self.due.borrow_mut().retain(|other| *other != id);
            self.viewer.card_over();
        }
    }

    fn done(&self) {
        let now = self.computer.now();
        let Some(id) = self.on_card.get() else { return self.card_over() };
        let Some(Some(ticked)) = self.saved(self.store.tick(id, now)) else { return self.card_over() };
        // It was moved to an earlier time, and the calendar still has the old one.
        if self.asks_after_done(&ticked) {
            self.answered();
            self.ui().set_aside(true); // the card never had the keyboard
            self.refresh();
            return self.show_cards(); // something else may be due, too
        }
        let said = ticked.next.map_or("Done".into(), |next| format!("Next: {}", soon(next, now)));
        let name = ticked.before.name.clone();
        self.say(&name, &said, Undo::Due(How::Ticked(ticked)));
    }

    fn snooze(&self, minutes: i64) {
        let now = self.computer.now();
        let until = now.plus(minutes);
        let Some(id) = self.on_card.get() else { return self.card_over() };
        let Some(Some(before)) = self.saved(self.store.snooze(id, until)) else { return self.card_over() };
        let name = before.name.clone();
        self.say(&name, &soon(until, now), Undo::Due(How::Was(before)));
    }

    fn snooze_until(&self) {
        let reminder = self.on_card.get().and_then(|id| self.store.get(id).ok()?);
        let Some(reminder) = reminder else { return self.card_over() };
        // It was open before, and something was typed or picked there.
        if let Some(before) = self.snoozing.take().filter(|before| before.pick.id == Some(reminder.id)) {
            return self.open_pick(before, false);
        }
        let tomorrow = Moment::new(self.computer.now().day().plus(1), 9 * 60);
        let pick = Pick {
            origin: Origin::Due,
            about: reminder.about.map(Source::Saved),
            ..Pick::new(Some(reminder.id), &reminder.name, tomorrow, Repeat::Once, None)
        };
        self.start_pick(pick, &reminder.note, false);
    }

    /// Undo on the small card: back to how it was.
    fn undo(&self) {
        let how = match self.undo.take() {
            Some(Undo::Due(how)) => how,
            Some(Undo::Snap(id)) => {
                self.saved(self.store.remove(id));
                self.refresh();
                return self.show_snap();
            }
            Some(Undo::Dropped(id)) => {
                self.saved(self.store.remove(id));
                return self.card_over();
            }
            Some(Undo::Shelf(put, before)) => {
                self.shelf.take_back(&put);
                return match before {
                    Some(Mode::Case) => self.ui().invoke_open_case(),
                    Some(_) => self.show_snap(),
                    None => self.card_over(),
                };
            }
            Some(Undo::Pin) => {
                self.computer.pin_again();
                return self.card_over();
            }
            Some(Undo::Fed(put)) => {
                self.shelf.take_back(&put);
                self.computer.pin_again();
                return self.card_over();
            }
            Some(Undo::Draft(unsaved)) => return self.open_pick(*unsaved, false),
            None => return self.card_over(),
        };
        self.take_back(&how);
        let id = how.reminder().id;
        self.due.borrow_mut().insert(0, id);
        self.on_card.set(Some(id));
        self.refresh();
        self.show_due();
    }

    // Snaps

    /// The text in a snap was read. An empty list means there was none.
    pub fn snap(&self, words: &[Vec<Piece>]) {
        *self.snapped.borrow_mut() = Some(find(words, self.computer.now()));
        self.snap_saved.set(false);
        self.show_snap();
    }

    fn show_snap(&self) {
        let snapped = self.snapped.borrow();
        let Some(found) = snapped.as_ref() else { return };
        self.snap_waits.set(true);
        let now = self.computer.now();
        let time = found.time.as_ref();
        let when = time.and_then(|heard| Some((heard, heard.when().filter(|at| *at > now)?)));
        let line = match (when, time) {
            (Some((heard, at)), _) => {
                let date = heard.date.unwrap_or(at.day().parts().2);
                let day = match heard.repeat {
                    Repeat::Once => say::near_day(at.day(), now.day()),
                    repeat => say::repeats(repeat, at.day(), date),
                };
                format!("{day}, {}", clock(at.minute()))
            }
            (_, Some(heard)) => match (heard.passed.or(heard.when()), heard.day) {
                (Some(gone), _) => format!("{} has passed", soon(gone, now)),
                (_, Some(day)) => format!("{}, no time yet", say::near_day(day, now.day())),
                _ => "No time in this one".into(),
            },
            _ if found.text.is_empty() => "No text in this one".into(),
            _ => "No time in this one".into(),
        };
        let ui = self.ui();
        let card = Snap::get(&ui);
        card.set_name(found.name.as_str().into());
        card.set_line(line.into());
        card.set_has_time(when.is_some());
        card.set_has_text(!found.text.is_empty());
        card.set_copied(false);
        card.set_sorry("".into());
        ui.set_menu(false);
        ui.set_mode(Mode::Snapped);
    }

    /// Saves it right away if there was a time. If not, TaDock asks for one.
    fn remind_snap(&self) {
        let now = self.computer.now();
        let draft = self.snapped.borrow().as_ref().and_then(|found| {
            let heard = found.time.as_ref()?;
            let due = heard.when().filter(|at| *at > now)?;
            let (name, note) = (found.name.clone(), note_from(found));
            Some((
                Draft { note, repeat: heard.repeat, date: heard.date, ..Draft::new(&name, due) },
                Source::Snap(words_of(&found.text)),
            ))
        });
        let Some((draft, about)) = draft else { return self.edit_snap() };
        if let Some((id, lost)) = self.add_new(&draft, Some(about)) {
            self.drop_snap();
            let saved = Saved { id, name: draft.name, due: draft.due, before: None, lost };
            self.say_added(&saved, Undo::Snap(id));
        }
    }

    /// Adds a reminder. Its picture is saved after it, so whatever happens to that, the reminder is there. Gives back
    /// its number, and why there's no picture if that didn't work.
    fn add_new(&self, draft: &Draft, about: Option<Source>) -> Option<(i64, Option<&'static str>)> {
        let id = self.saved(self.store.add(draft))?;
        let picture = about.filter(|about| !matches!(about, Source::Saved(_)));
        let kept = picture.map(|picture| self.keep_picture(id, &draft.name, picture));
        Some((id, kept.and_then(Result::err)))
    }

    fn say_added(&self, saved: &Saved, undo: Undo) {
        self.say(&saved.name, &soon(saved.due, self.computer.now()), undo);
        if let Some(why) = saved.lost {
            self.say_lost(why);
        }
    }

    /// The reminder gets its own copy of the picture.
    fn keep_picture(&self, id: i64, name: &str, picture: Source) -> Result<(), &'static str> {
        let about = self.own_picture(name, picture)?;
        self.store.set_about(id, Some(&about)).map_err(|_| "Windows couldn’t save it.")
    }

    fn own_picture(&self, name: &str, picture: Source) -> Result<About, &'static str> {
        let name = files::from_text(name).unwrap_or("Screenshot".into());
        let (path, words) = match picture {
            Source::Snap(words) => (self.computer.keep_snap(&name)?, words),
            Source::Copy(about) | Source::Saved(about) => {
                (self.computer.keep_copy(Path::new(&about.value), &name)?, about.words)
            }
        };
        Ok(About { words, ..About::new(What::Picture, &path.to_string_lossy()) })
    }

    /// The small card is there, and also says that.
    fn say_lost(&self, why: &str) {
        let sorry = format!("Saved, but without its picture. {why}");
        Card::get(&self.ui()).set_said_sorry(sorry.into());
    }

    /// The picture of a reminder couldn't be written, for example because the disk is full.
    pub fn picture_lost(&self, path: &Path, why: &str) {
        let value = path.to_string_lossy();
        let mut waiting = self.store.waiting().unwrap_or_default().into_iter();
        let lost = waiting.find(|r| r.about.as_ref().is_some_and(|about| about.value == value));
        let Some(reminder) = lost else { return };
        self.saved(self.store.set_about(reminder.id, None));
        self.refresh();
        let still = matches!(&*self.undo.borrow(), Some(Undo::Snap(id)) if *id == reminder.id);
        if still && self.ui().get_mode() == Mode::Said {
            self.say_lost(why);
        } else {
            self.no_picture(&reminder.name, why);
        }
    }

    /// The same as a message, for when there's no card that could say it.
    fn no_picture(&self, name: &str, why: &str) {
        self.computer.trouble(&format!("“{name}” is there, but without its picture. {why}"));
    }

    /// A picture that `Viewer` asked for is here. None if it can't be read.
    pub fn drawn(&self, number: u32, picture: Option<Pixels>) {
        if !self.viewer.drawn(number, picture) {
            self.shelf.no_picture();
        }
    }

    fn edit_snap(&self) {
        let now = self.computer.now();
        let snapped = self.snapped.borrow().clone();
        let Some(found) = snapped else { return self.card_over() };
        let (at, repeat, date) = match &found.time {
            Some(heard) => {
                let at = heard.when().filter(|at| *at > now).unwrap_or_else(|| heard.suggest(now)[0]);
                (at, heard.repeat, heard.date)
            }
            None => (next_hour(now), Repeat::Once, None),
        };
        let about = Some(Source::Snap(words_of(&found.text)));
        let pick = Pick { origin: Origin::Snap, about, ..Pick::new(None, &found.name, at, repeat, date) };
        self.start_pick(pick, &note_from(&found), false);
    }

    /// The text in the last snap, while its card is there.
    pub fn snap_text(&self) -> String {
        self.snapped.borrow().as_ref().map(|found| found.text.clone()).unwrap_or_default()
    }

    /// The snap wasn't pinned, because there are as many pins as there can be. It can still be kept, and pinned
    /// later.
    pub fn too_many_pins(&self) {
        self.snap_says(&too_many_pins());
    }

    /// On its card, for a moment.
    fn snap_says(&self, what: &str) {
        Snap::get(&self.ui()).set_sorry(what.into());
        let me = self.me.clone();
        self.too_many.start(TimerMode::SingleShot, SORRY, move || {
            if let Some(desk) = me.upgrade() {
                Snap::get(&desk.ui()).set_sorry("".into());
            }
        });
    }

    /// Something from the shelf is on the screen now, or it couldn't be opened.
    pub fn pinned(&self, row: i64, why: Option<Why>) {
        self.shelf.pinned(row, why);
    }

    pub fn pens(&self) -> [Pen; 4] {
        self.pens.get()
    }

    /// One of them has another colour now, also for the next pins.
    pub fn set_pen(&self, which: usize, pen: Pen) {
        let mut pens = self.pens.get();
        if let Some(old) = pens.get_mut(which) {
            *old = pen;
        }
        self.pens.set(pens);
    }

    /// Saves them, once the mouse has let go.
    pub fn keep_pens(&self) {
        self.set("pens", &pens_in_words(self.pens.get()));
    }

    /// A picture was taken off the screen. True if TaDock can offer to put it back: not while it's busy
    /// with something else, or can't be seen.
    pub fn unpinned(&self, name: &str) -> bool {
        self.pin_gone(name, "Unpinned", Undo::Pin)
    }

    fn pin_gone(&self, name: &str, said: &str, undo: Undo) -> bool {
        let ui = self.ui();
        let free = ui.get_small()
            || ui.get_mode() == Mode::Dropped
            || matches!(*self.undo.borrow(), Some(Undo::Pin | Undo::Fed(_)));
        if free && !ui.get_hidden() {
            self.say(name, said, undo);
        }
        free && !ui.get_hidden()
    }

    /// A pin is dragged, and `at` says where the mouse is, counted from the panel's top left corner. The eyes
    /// follow it. True if the cat would take it here. `back`: it's from the shelf, and goes back there.
    pub fn carry(&self, back: bool, at: impl Fn() -> (f32, f32)) -> bool {
        self.watch(Some(at()));
        Dropped::get(&self.ui()).set_back(back);
        self.converter.carry(at)
    }

    /// It was let go, or the drag stopped and `dropped` is false. True if the cat takes it. Then `feed` comes
    /// right after this.
    pub fn carried(&self, dropped: bool) -> bool {
        self.watch(None);
        let ui = self.ui();
        let over = Dropped::get(&ui).get_pin() && ui.get_mode() == Mode::Dropped;
        if over && !dropped {
            self.converter.left();
        }
        over && dropped
    }

    /// What something that was pinned from the shelf is there right now. None if it was taken off.
    pub fn on_shelf(&self, id: i64, what: What, value: &str) -> Option<Shelved> {
        self.shelf.now(id, what, value)
    }

    /// A pin goes on the shelf, or back there. None if that couldn't be saved, so it stays on the screen. If not,
    /// this says the same as `unpinned`.
    pub fn feed(&self, feed: Option<&Feed>) -> Option<bool> {
        let Some((feed, put)) = feed.and_then(|feed| Some((feed, self.shelf.put_pin(feed)?))) else {
            self.converter.left();
            return None;
        };
        self.converter.let_go();
        let back = put.iter().any(|(_, before)| before.is_some());
        let said = if back { "Back on your shelf" } else { "On your shelf" };
        Some(self.pin_gone(feed.name(), said, Undo::Fed(put)))
    }

    /// TaDock closes, so there's no card and no Undo.
    pub fn feed_quietly(&self, feed: &Feed) {
        self.shelf.put_pin(feed);
    }

    /// Where a file goes that has no original next to it.
    pub fn folder(&self) -> PathBuf {
        self.saving.folder_for_text().unwrap_or_default()
    }

    /// "Saved in your Downloads"
    pub fn saved_where(&self, path: &Path) -> String {
        format!("Saved {}", self.converter.place_of(path).replacen('I', "i", 1))
    }

    /// Makes a file of the snap. Its card stays, because it can still become a reminder.
    fn save_snap(&self) {
        let name = files::from_text(&Snap::get(&self.ui()).get_name()).unwrap_or("Screenshot".into());
        if let Some(path) = self.computer.save_picture_in(None, &name, &self.folder()) {
            self.snap_saved.set(true);
            self.snap_says(&self.saved_where(&path));
        }
    }

    /// The same for the picture of the reminder on the calendar screen.
    fn save_picture(&self) {
        let Some(from) = self.viewer.picture() else { return };
        let name = files::from_text(&Picker::get(&self.ui()).get_name()).unwrap_or("Screenshot".into());
        if let Some(path) = self.computer.save_picture_in(from.as_deref(), &name, &self.folder()) {
            self.viewer.tell(&self.saved_where(&path));
        }
    }

    /// Puts the picture on the shelf, together with the text in it.
    fn keep_snap(&self) {
        let name = Snap::get(&self.ui()).get_name();
        let text = self.snap_text();
        if let Some(put) = self.shelf.put_snap(&name, &text) {
            self.drop_snap();
            let said = if text.is_empty() { "On your shelf" } else { "Kept with its text" };
            self.say(&name, said, Undo::Shelf(put, Some(Mode::Snapped)));
        }
    }

    /// Puts the text in Case on the shelf, just as it is there.
    fn keep_case(&self) {
        let text = LetterCase::get(&self.ui()).get_text();
        self.keep(&Load::Text(text.trim_matches('\n').into()), Some(Mode::Case));
    }

    /// `before` is what opens again after Undo.
    fn keep(&self, load: &Load, before: Option<Mode>) {
        let put = if load.is_empty() { Vec::new() } else { self.shelf.put(load) };
        if !put.is_empty() {
            self.say(&load.name(), "On your shelf", Undo::Shelf(put, before));
        } else if before.is_none() {
            self.card_over();
        }
    }

    fn copy_snap(&self) {
        if let Some(found) = self.snapped.borrow().as_ref() {
            let copied = self.computer.copy(&found.text);
            Snap::get(&self.ui()).set_copied(copied);
        }
    }
}

/// Files: converting them, and dropping them on the cat. Links and text can be dropped too.
impl Desk {
    /// The user picked something in the window of Windows. Nothing, if they changed their mind.
    pub fn chosen(&self, wish: Wish, files: &[PathBuf]) {
        match wish {
            Wish::Convert => self.converter.picked(files),
            Wish::Shelf if files.is_empty() => {}
            Wish::Shelf => self.shelf.added(files),
            Wish::Sound | Wish::Part => {
                let own = files.get(1).and_then(|line| line.to_str()?.strip_prefix(PLAYS));
                let file = files.first().map(|file| (file.as_path(), own));
                if wish == Wish::Sound { self.sound_chosen(file) } else { self.part_kept(file) }
            }
            Wish::Folder => self.saving.chosen(files.first().map(PathBuf::as_path)),
        }
    }

    /// How a conversion is going.
    pub fn converted(&self, number: u32, news: News) {
        self.converter.news(number, news);
    }

    /// Something is dragged over the cat. False if TaDock can't take it right now.
    pub fn over(&self, load: &Load) -> bool {
        self.converter.over(load)
    }

    /// Where it is now, counted from the panel's top left corner. False if nothing would happen here.
    pub fn moved(&self, x: f32, y: f32) -> bool {
        self.watch(Some((x, y)));
        self.converter.move_over(x, y).is_some()
    }

    pub fn left(&self) {
        self.watch(None);
        self.converter.left();
    }

    /// The eyes follow something that is dragged to here, counted the same way. None: it's over.
    pub fn watch(&self, at: Option<(f32, f32)>) {
        let ui = self.ui();
        if let Some((x, y)) = at {
            ui.set_seen_x(x);
            ui.set_seen_y(y);
        }
        ui.set_watches(at.is_some());
    }

    pub fn dropped(&self, load: &Load, x: f32, y: f32) {
        self.watch(None);
        let Some(zone) = self.converter.move_over(x, y) else { return self.left() };
        self.converter.let_go();
        match (zone, load) {
            (Zone::Convert, Load::Files(files)) => self.converter.chosen(files),
            (Zone::Snippet, Load::Text(text)) => self.drawer.add_text("", text),
            (Zone::Convert | Zone::Snippet, _) => self.card_over(),
            (Zone::Remind, _) => self.remind_of(load, &load.name(), Origin::Drop),
            (Zone::Keep, _) => self.keep(load, None),
        }
    }

    /// A reminder for what was dropped, or for a file or a link on the shelf. `name` is what it's called.
    fn remind_of(&self, load: &Load, name: &str, origin: Origin) {
        let about = about(load);
        let note = match load {
            Load::Text(text) => return self.remind_of_text(text, "", self.computer.now(), origin),
            Load::Link { address, .. } | Load::Picture { address, .. } if about.is_none() => address,
            _ => "",
        };
        self.pick_for(name, note, None, about.map(Source::Saved), origin);
    }

    /// `own` is the name that the user gave it, or nothing. `then` is when the text was new.
    fn remind_of_text(&self, text: &str, own: &str, then: Moment, origin: Origin) {
        let short = named(text);
        let time = ahead(|then| Some(read(&short, then)), then, self.computer.now());
        let name = match &time {
            _ if !own.is_empty() => own,
            Some((_, heard)) => &heard.name,
            None => &short,
        };
        self.pick_for(name, if name == text.trim() { "" } else { text }, time.as_ref(), None, origin);
    }

    /// A reminder for something on the shelf, which stays there.
    fn remind_shelved(&self, id: i64, open: bool) {
        let Some(on) = self.shelf.get(id) else {
            // Its row says that it's gone.
            if open {
                self.shelf.close_text();
            }
            return;
        };
        self.remind_of_kept(on, Origin::Shelf { id, open });
    }

    fn remind_of_kept(&self, on: Shelved, origin: Origin) {
        match on.what {
            What::Text => self.remind_of_text(&on.value, own_name(&on), on.since, origin),
            What::File | What::Link => {
                let name = on.name.clone();
                self.remind_of(&shelf::load(on), &name, origin);
            }
            What::Picture => {
                // It may have been on the screen in between, or it was put there again. Its file knows when it
                // was new.
                let age = self.computer.age(Path::new(&on.value));
                let then = age.map_or(on.since, |age| on.since.min(self.computer.now().plus(-age)));
                let copy = |words| Source::Copy(About { words, ..shelf::about(&on) });
                self.remind_of_picture(&on.name, &on.words, then, copy, origin);
            }
        }
    }

    /// The text in the picture may say when.
    fn remind_of_picture(
        &self,
        name: &str,
        words: &str,
        then: Moment,
        picture: impl FnOnce(String) -> Source,
        origin: Origin,
    ) {
        let words = words_of(words);
        let time = ahead(|then| find_again(&words, then).time, then, self.computer.now());
        let note = if words == name { "" } else { &words };
        self.pick_for(name, note, time.as_ref(), Some(picture(words.clone())), origin);
    }

    /// "Remind me" in the list of a pin, which stays on the screen. The picture of a snap is the last snap now.
    pub fn remind_pin(&self, what: &Reminded) {
        let ui = self.ui();
        // What waits for an answer comes back after this.
        if !ui.get_small() && !matches!(ui.get_mode(), Mode::Due | Mode::Ask | Mode::Guide) {
            ui.invoke_fold();
        }
        // What is due still waits for an answer, so it comes back after this.
        if self.on_card.take().is_some() {
            self.viewer.card_over();
        }
        match what {
            Reminded::Snap { name, words, then, .. } => {
                self.remind_of_picture(name, words, *then, Source::Snap, Origin::Pin);
            }
            Reminded::Kept(on) => self.remind_of_kept(on.clone(), Origin::Pin),
        }
    }

    /// Opens the calendar: tomorrow at 9, unless there's a better time.
    fn pick_for(
        &self,
        name: &str,
        note: &str,
        time: Option<&(Moment, Heard)>,
        about: Option<Source>,
        origin: Origin,
    ) {
        let tomorrow = Moment::new(self.computer.now().day().plus(1), 9 * 60);
        let when = time.map(|(at, heard)| (*at, heard.repeat, heard.date));
        let (at, repeat, date) = when.unwrap_or((tomorrow, Repeat::Once, None));
        let note: String = note.trim().chars().take(LONGEST_NOTE).collect();
        let pick = Pick { origin, about, ..Pick::new(None, name, at, repeat, date) };
        self.start_pick(pick, &note, false);
    }
}

/// What a text says about when, if that is still ahead. `read` reads it as if this was the moment it was new, and
/// `then` is when it was. What repeats never gets old.
fn ahead(read: impl Fn(Moment) -> Option<Heard>, then: Moment, now: Moment) -> Option<(Moment, Heard)> {
    let first = read(then).filter(|heard| !heard.unclear)?;
    let heard = if first.repeat == Repeat::Once { first } else { read(now)? };
    // With only a day, it's that morning.
    let day = heard.day.filter(|day| heard.said_day && *day > now.day());
    let at = heard.when().or_else(|| Some(Moment::new(day?, 9 * 60)))?;
    (at > now).then_some((at, heard))
}

/// The name and the note for a typed line. When a whole message was pasted, its start becomes the name, and
/// all of it goes in the note.
fn split(name: &str, typed: &str) -> (String, String) {
    if name.chars().count() > LONGEST_NAME {
        (named(name), typed.into())
    } else {
        (name.into(), String::new())
    }
}

/// A note for the due card, which has room for four lines. Many short ones, like a chat, become one
/// text, so more of it fits. The first space never breaks, so no line starts with a dot.
fn in_short(note: &str) -> String {
    let lines: Vec<&str> = note.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    lines.join(if lines.len() > 4 { "\u{a0}· " } else { "\n" })
}

/// The text in a snap, to keep with the reminder.
fn words_of(text: &str) -> String {
    let text: String = text.replace('\t', "   ").chars().take(LONGEST_NOTE).collect();
    text.trim().into()
}

/// The same for the note, so it can be changed. Not if it says the same as the name.
fn note_from(found: &Found) -> String {
    let words = words_of(&found.text);
    if words == found.name { String::new() } else { words }
}

/// What the user wrote. The text that was read in a picture isn't shown together with it: that would be the same
/// twice. Without the picture, it's all there is.
fn own_note(reminder: &Reminder) -> &str {
    let same = |about: &About| about.what == What::Picture && about.words == reminder.note;
    if reminder.about.as_ref().is_some_and(same) { "" } else { &reminder.note }
}

/// What a reminder for something that was dropped is about, so it can be opened when it's due. A few files that are
/// in the same folder: that folder. Only web addresses count as a link, because anything else could start a
/// program.
fn about(load: &Load) -> Option<About> {
    let place = |path: &Path| About::new(What::File, &path.to_string_lossy());
    match load {
        Load::Files(files) if files.len() == 1 => Some(place(&files[0])),
        Load::Files(files) => {
            let folder = files.first()?.parent()?;
            files.iter().all(|path| path.parent() == Some(folder)).then(|| place(folder))
        }
        Load::Link { address, .. } | Load::Picture { address, .. } => {
            let (kind, _) = address.trim().split_once("://")?;
            let is_web = ["http", "https"].contains(&kind.to_lowercase().as_str());
            is_web.then(|| About::new(What::Link, address.trim()))
        }
        Load::Text(_) | Load::Pin => None,
    }
}

impl Pick {
    fn new(id: Option<i64>, name: &str, at: Moment, repeat: Repeat, date: Option<u32>) -> Pick {
        Pick {
            id,
            origin: Origin::List,
            old_name: name.into(),
            at,
            repeat,
            date,
            about: None,
            calendar: Vec::new(),
            finished: None,
            first: 0,
            month: None,
            bad: None,
            said: None,
            gone: None,
            before: None,
            as_text: false,
            old_note: String::new(),
            first_at: (at, repeat),
            seen_note: None,
        }
    }

    /// The name as it will be saved, without the words that the big line follows.
    fn name(&self, text: &str) -> String {
        match &self.said {
            Some((then, heard)) if !self.as_text && heard.passed.is_none() => {
                name_without(&self.old_name, text, *then)
            }
            _ => text.trim().into(),
        }
    }

    /// When that is. What wasn't said stays the way it's picked.
    fn at_for(&self, heard: &Heard, now: Moment) -> Option<Moment> {
        if heard.passed.is_some() {
            return None;
        }
        let minute = heard.minute.unwrap_or(self.at.minute());
        let day = match heard.day {
            Some(day) if heard.said_day || heard.repeat != Repeat::Once || self.id.is_none() => day,
            _ => self.at.day(),
        };
        let at = Moment::new(day, minute);
        // Only a time, and today that's over: tomorrow then.
        Some(if at <= now && !heard.said_day { Moment::new(now.day().plus(1), minute) } else { at })
    }

    fn follow(&mut self, heard: &Heard, at: Moment, now: Moment) {
        let before = (self.at, self.repeat, self.date);
        self.before.get_or_insert(before);
        if heard.repeat != Repeat::Once && self.origin != Origin::Due {
            self.repeat = heard.repeat;
        }
        if at.day() != self.at.day() {
            self.date = heard.date;
        }
        self.at = at;
        (self.bad, self.month) = (None, None);
        self.turn_to(now.day());
    }

    fn back_to_before(&mut self, now: Moment) {
        if let Some(before) = self.before.take() {
            (self.at, self.repeat, self.date) = before;
            self.bad = None;
            self.turn_to(now.day());
        }
    }

    /// True if the name says something else about when than before.
    fn hear_name(&mut self, text: &str, now: Moment) -> bool {
        // Read the way it was the first time, or "in 2 min" would be something new every minute.
        let still = |(then, heard): &(Moment, Heard)| {
            typed(&self.old_name, text, *then)
                .is_some_and(|again| Heard { name: heard.name.clone(), ..again } == *heard)
        };
        if self.said.as_ref().is_some_and(still) {
            return false;
        }
        let heard = typed(&self.old_name, text, now);
        if heard.is_none() && self.said.is_none() {
            return self.gone.take().is_some();
        }
        self.back_to_before(now);
        self.as_text = false;
        self.gone = heard.as_ref().and_then(|heard| heard.passed);
        let at = heard.as_ref().and_then(|heard| self.at_for(heard, now)).filter(|at| *at > now);
        if let (Some(heard), Some(at)) = (&heard, at) {
            self.follow(heard, at, now);
        }
        // Words that couldn't be used stay in the name.
        self.said = heard.filter(|_| at.is_some()).map(|heard| (now, heard));
        true
    }

    /// "in 2 min" was typed a while ago. It counts from now, or it couldn't be saved anymore.
    fn look_at_clock(&mut self, text: &str, now: Moment) {
        if self.at <= now && self.before.is_some() && !self.as_text && self.said.is_some() {
            let old = self.said.take();
            self.hear_name(text, now);
            if self.said.is_none() {
                self.said = old;
            }
        }
    }

    /// Turns the seven days to the ones with the picked day, if it isn't showing already.
    fn turn_to(&mut self, today: Day) {
        let away = today.until(self.at.day());
        if !(self.first..self.first + 7).contains(&away) {
            self.first = away.div_euclid(7) * 7;
        }
    }

    fn set(&mut self, at: Moment, now: Moment) {
        // The next five minutes is the soonest.
        let soonest = now.plus(5 - now.minute() as i64 % 5);
        let at = at.max(soonest);
        if at.day() != self.at.day() {
            self.date = None;
        }
        self.at = at;
        self.bad = None;
        self.turn_to(now.day());
    }

    fn hear(&mut self, text: &str, now: Moment) {
        let own = self.at.minute();
        let heard = read(text, now);
        if let Some(what) = heard.no_such {
            self.bad = Some(format!("There’s no {what}"));
            return;
        }
        if let Some(gone) = heard.passed {
            self.bad = Some(format!("{} has passed", say::time(gone.minute())));
            return;
        }
        let bare = if heard.said_day { heard.name.as_str() } else { text };
        let minute = heard.minute.or_else(|| reading::bare_time(bare, own));
        if minute.is_none() && !heard.said_day {
            let why = if text.trim().is_empty() { "Type a day or time" } else { "Try fri 4:30pm" };
            self.bad = Some(why.into());
            return;
        }
        let day = heard.day.filter(|_| heard.said_day).unwrap_or(self.at.day());
        let mut at = Moment::new(day, minute.unwrap_or(own));
        if at <= now && !heard.said_day {
            at = at.plus(1440);
        }
        if at <= now {
            self.bad = Some(format!("{} has passed", say::time(at.minute())));
            return;
        }
        if heard.repeat != Repeat::Once {
            self.repeat = heard.repeat;
        }
        let day = self.at.day();
        self.at = at;
        self.bad = None;
        self.month = None;
        if at.day() != day {
            self.date = heard.date;
        }
        self.turn_to(now.day());
    }
}
