//! Connects the screens to the saved reminders: the list, quick add, the date picker, snaps and the cards.
//!
//! There is no Windows code in here, so the pictures example can run it with a made-up clock.

use crate::convert::{Converter, News, Zone};
use crate::drawer::Drawer;
use crate::rows::show;
use crate::shelf::{Load, Put, Shelf};
use crate::{
    Card, DayCell, Heard as Shown, Item, Look, Mode, Picker, Reminders, Settings, Shelf as Screen, Snap,
    TaDock,
};
use slint::{ComponentHandle, Global, ModelRc, SharedString, Timer, VecModel};
use std::cell::{Cell, RefCell};
use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::time::Duration;
use tadock_core::convert::{Kind, Way};
use tadock_core::snap::{Found, Piece, find};
use tadock_core::store::{Draft, Reminder, Store, Ticked};
use tadock_core::{Day, Heard, Moment, Repeat, read, reading, say};

/// What the computer does for the reminders.
pub trait Computer {
    fn now(&self) -> Moment;
    fn sound(&self);
    /// False if it didn't work. The user already knows then.
    fn copy(&self, text: &str) -> bool;
    /// The text that was copied last. None if it's a password.
    fn clipboard(&self) -> Option<String>;
    fn start_with_windows(&self, on: bool);
    /// True when the user picked dark for their apps.
    fn dark(&self) -> bool;
    fn trouble(&self, why: &str);
    /// How long nobody touched the mouse or the keyboard.
    fn idle(&self) -> Duration;
    /// Puts back the picture that was just unpinned.
    fn pin_again(&self);

    /// Lets the user pick files to convert, or for the shelf. The answer comes later, with
    /// `Desk::files_chosen` or `Desk::files_added`.
    fn choose(&self, for_shelf: bool);
    /// Is the program there that this needs?
    fn has(&self, way: Way) -> bool;
    /// Starts to convert a file, or a few pictures into one. How it goes comes later, with
    /// `Desk::converted` and this number. In a moving GIF, every picture waits this many hundredths of a
    /// second for the next.
    fn convert(&self, number: u32, files: &[PathBuf], to: Kind, wait: u32);
    fn stop_converting(&self);
    /// Opens a file or a folder with the program that Windows uses for it.
    fn open(&self, path: &Path);
    /// Opens a web address in the browser.
    fn open_link(&self, address: &str);
    /// Never on top of another file. If it doesn't work, this says why, for the user.
    fn rename(&self, old: &Path, new: &Path) -> Result<(), &'static str>;

    /// Copies a file itself, ready to paste in a folder or an email. False if it didn't work. The user
    /// already knows then.
    fn copy_file(&self, path: &Path) -> bool;
    /// False if the file isn't there anymore.
    fn there(&self, path: &Path) -> bool;
    fn size(&self, path: &Path) -> u64;
    /// Saves the last snap as a picture in TaDock's own folder. None if it didn't work. The user already
    /// knows then.
    fn save_snap(&self, name: &str) -> Option<PathBuf>;
    /// The same for a picture that was dragged from a web page. `name` has its ending, like "cat.jpg".
    fn save_picture(&self, name: &str, bytes: &[u8]) -> Option<PathBuf>;
    /// What is in a text file. If it doesn't work, this says why, for the user.
    fn text_in(&self, path: &Path) -> Result<String, &'static str>;
    /// Moves the pictures in that folder to the Recycle Bin, except these.
    fn clean_up(&self, except: &[PathBuf]);
}

/// Later than this, a reminder was missed, not just due.
const ON_TIME: i64 = 2;
/// The pill peeks out this many minutes before something is due, for this long.
const HEADS_UP: i64 = 10;
const PEEK: Duration = Duration::from_secs(8);
/// Nobody touched the laptop for this long, so nobody saw the card.
const AWAY: Duration = Duration::from_secs(55);
/// How long something just ticked or deleted stays in the list, so it can be taken back.
const UNDO: Duration = Duration::from_secs(5);
const FRESH: Duration = Duration::from_millis(1200);
/// The list draws this many at most. The soonest ones come first.
const MOST_ROWS: usize = 200;
/// The most letters of a snap that go into the note.
const LONGEST_NOTE: usize = 4000;

/// What to do to take something back.
enum How {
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
    /// Added for something that was dropped on her.
    Dropped(i64),
    /// It's on the shelf now. True if it's from a snap, so its card comes back.
    Shelf(Put, bool),
    /// A picture was unpinned.
    Pin,
}

/// A row on its way out of the list.
struct Leaving {
    number: u32,
    how: How,
}

impl Leaving {
    fn reminder(&self) -> &Reminder {
        match &self.how {
            How::Ticked(ticked) => &ticked.before,
            How::Was(reminder) => reminder,
        }
    }
}

/// What is being changed on the edit screen.
struct Pick {
    /// None is a new reminder.
    id: Option<i64>,
    /// "Snooze until": goes back to the card after.
    snoozing: bool,
    /// From a snap: goes back to that card.
    snapped: bool,
    /// From something that was dropped on her. There is no card to go back to.
    dropped: bool,
    old_name: String,
    at: Moment,
    repeat: Repeat,
    /// "Every 31st" stays 31 in a shorter month, as long as the day isn't changed.
    date: Option<u32>,
    /// The first of the seven days, counted from today.
    first: i32,
    /// The whole month is showing: how many months from this one.
    month: Option<i32>,
    /// Why the typed time can't be used.
    bad: Option<String>,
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
    items: Rc<VecModel<Item>>,
    leaving: RefCell<Vec<Leaving>>,
    count: Cell<u32>,
    fresh: Cell<i64>,
    heard: RefCell<Option<Heard>>,
    pick: RefCell<Option<Pick>>,
    /// The reminder on the due card.
    on_card: Cell<Option<i64>>,
    /// The card came up while nobody was at the laptop.
    unseen: Cell<bool>,
    /// Due or missed, but not shown on a card yet.
    due: RefCell<Vec<i64>>,
    missed: RefCell<Vec<i64>>,
    undo: RefCell<Option<Undo>>,
    /// What the last snap gave, until its card is closed.
    snapped: RefCell<Option<Found>>,
    /// Something was saved or removed, so the next wake-up time may be different.
    changed: Cell<bool>,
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

fn clock(minute: u32) -> String {
    let (time, half) = say::clock(minute);
    format!("{time} {half}")
}

fn list<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items))
}

impl Desk {
    pub fn new(ui: &TaDock, store: Store, computer: Rc<dyn Computer>) -> Rc<Desk> {
        let store = Rc::new(store);
        let desk = Rc::new_cyclic(|me| Desk {
            me: me.clone(),
            ui: ui.as_weak(),
            store: store.clone(),
            computer: computer.clone(),
            drawer: Drawer::new(ui, store.clone(), computer.clone()),
            converter: Converter::new(ui, computer.clone()),
            shelf: Shelf::new(ui, store, computer),
            items: Rc::default(),
            leaving: RefCell::default(),
            count: Cell::new(0),
            fresh: Cell::new(0),
            heard: RefCell::default(),
            pick: RefCell::default(),
            on_card: Cell::new(None),
            unseen: Cell::new(false),
            due: RefCell::default(),
            missed: RefCell::default(),
            undo: RefCell::default(),
            snapped: RefCell::default(),
            changed: Cell::new(true),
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
        on!(self, ui,
            on_opening => |desk| desk.refresh();
            on_folded => |desk| desk.folded();
            on_escaped => |desk| desk.escape();
            on_look_again => |desk| desk.look_again();
            on_card_over => |desk| desk.card_ignored();
            on_next_card => |desk| desk.show_cards();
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
        );
        on!(self, ui.global::<Card>(),
            on_done => |desk| desk.done();
            on_snooze => |desk, minutes| desk.snooze(minutes as i64);
            on_until => |desk| desk.snooze_until();
            on_later => |desk| desk.card_over();
            on_see => |desk| desk.see_missed();
            on_undo => |desk| desk.undo();
        );
        on!(self, ui.global::<Snap>(),
            on_remind => |desk| desk.remind_snap();
            on_edit => |desk| desk.edit_snap();
            on_copy => |desk| desk.copy_snap();
            on_keep => |desk| desk.keep_snap();
        );
        // From the shelf to the snippets.
        on!(self, ui.global::<Screen>(),
            on_to_snippets => |desk| {
                let (name, text) = desk.shelf.opened_text();
                desk.drawer.add_text(&name, &text);
            };
        );
        on!(self, ui.global::<Settings>(),
            on_set_start => |desk, on| desk.set("start", if on { "on" } else { "off" });
            on_set_sound => |desk, on| desk.set("sound", if on { "on" } else { "off" });
            on_set_look => |desk, look| desk.set("look", ["auto", "light", "dark"][look as usize % 3]);
            on_set_shelf => |desk, days| desk.set("shelf", ["1", "7", "never"][days as usize % 3]);
            on_set_case_copies => |desk, on| desk.set("case", if on { "copies" } else { "shows" });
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
        settings.set_sound(self.setting("sound", "on") == "on");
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
        settings.set_case_copies(self.setting("case", "shows") == "copies");
        settings.set_version(env!("CARGO_PKG_VERSION").into());
        self.computer.start_with_windows(start);
        self.follow_look();
    }

    /// Where she sits along the top of the screen, counted from the middle.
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
        for reminder in ringing {
            self.saved(self.store.mark_told(reminder.id));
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
        if sound && Settings::get(&self.ui()).get_sound() {
            self.computer.sound();
        }
        self.refresh();
        self.show_cards();
        self.peek(now);
    }

    /// Ten minutes before something is due, the pill comes out for a few seconds and goes back.
    fn peek(&self, now: Moment) {
        let waiting = self.store.waiting().unwrap_or_default();
        // A little later is fine too, in case the laptop was asleep.
        let soon = waiting.iter().any(|r| (HEADS_UP - 2..=HEADS_UP).contains(&now.until(r.when())));
        if soon && matches!(self.ui().get_mode(), Mode::Nap | Mode::Rest) {
            Reminders::get(&self.ui()).set_peek(true);
            self.refresh();
            self.later(PEEK, |desk| Reminders::get(&desk.ui()).set_peek(false));
            // A second later the pill is gone, so nobody sees "in 10 min" turn back into the time.
            self.later(PEEK + Duration::from_secs(1), |desk| desk.refresh());
        }
    }

    /// Keeps a copy of everything, once a day. If it doesn't work today, it tries again next time. And
    /// clears what was on the shelf long enough.
    pub fn tidy_up(&self, folder: &Path) {
        let _ = self.store.back_up(folder, self.computer.now().day());
        self.shelf.clear();
    }

    /// TaDock just started. `lost` are pictures that were on the shelf when its list was damaged.
    pub fn check_shelf(&self, lost: &[PathBuf]) {
        self.shelf.rescue(lost);
        self.shelf.clean_up();
    }

    /// When to look again: the next reminder, ten minutes before one (the pill peeks out), or midnight.
    /// None if nothing changed since the last time this was asked.
    pub fn next_wake(&self) -> Option<Moment> {
        if !self.changed.replace(false) {
            return None;
        }
        let now = self.computer.now();
        let midnight = Moment::new(now.day().plus(1), 0);
        let waiting = self.store.waiting().unwrap_or_default();
        let next = waiting.iter().map(Reminder::when).find(|at| *at > now);
        let before = waiting.iter().map(|r| r.when().plus(-HEADS_UP)).find(|at| *at > now);
        [before, next, Some(midnight)].into_iter().flatten().min()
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
            noted: !reminder.note.is_empty(),
            done: false,
            gone: false,
            fresh: self.fresh.get() == reminder.id,
        }
    }

    pub fn refresh(&self) {
        let now = self.computer.now();
        let Some(waiting) = self.saved(self.store.waiting()) else { return };
        let done = self.store.done_on(now.day()).unwrap_or(0);
        let ui = self.ui();
        let screen = Reminders::get(&ui);
        screen.set_finished(if done == 0 { "".into() } else { format!("{done} done today").into() });

        let leaving = self.leaving.borrow();
        let here = waiting.iter().filter(|r| !leaving.iter().any(|l| l.reminder().id == r.id));
        let mut rows: Vec<(&Reminder, Item)> = here.take(MOST_ROWS).map(|r| (r, self.item(r, now))).collect();
        rows.extend(leaving.iter().map(|l| {
            let gone = matches!(l.how, How::Was(_));
            (l.reminder(), Item { gone, done: !gone, ..self.item(l.reminder(), now) })
        }));
        rows.sort_by_key(|(r, _)| (r.when(), r.id));
        // The first one has room to say more.
        if let Some((r, item)) = rows.first_mut() {
            let mut line = item.when.to_string();
            if r.repeat != Repeat::Once {
                line += &format!(" · {}", say::repeats(r.repeat, r.due.day(), r.date));
            }
            if !r.note.is_empty() {
                line += &format!(" · {}", r.note.split_whitespace().take(20).collect::<Vec<_>>().join(" "));
            }
            item.when = line.into();
        }
        let rows: Vec<Item> = rows.into_iter().map(|(_, item)| item).collect();
        let new = rows.iter().position(|row| row.fresh).map_or(-1, |i| i as i32);
        show(&self.items, rows);
        screen.set_new(new);

        let late = waiting.iter().take_while(|r| r.when() <= now).count();
        let next = waiting.get(late).filter(|_| screen.get_peek());
        let (name, time) = match (waiting.first(), late) {
            _ if let Some(next) = next => (next.name.clone(), say::row(next.when(), now)),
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
            (None, _) => ("Nothing left to do".into(), screen.get_finished().into()),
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

    fn leave(&self, how: How) {
        let number = self.count.get() + 1;
        self.count.set(number);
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
        let at = leaving.iter().position(|l| l.reminder().id == id)?;
        Some(leaving.remove(at).how)
    }

    fn tick(&self, id: i64) {
        if let Some(how) = self.came_back(id) {
            self.take_back(&how);
        } else if let Some(Some(ticked)) = self.saved(self.store.tick(id, self.computer.now())) {
            self.ui().invoke_wag();
            self.leave(How::Ticked(ticked));
        }
        self.refresh();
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
        if text.trim().is_empty() {
            self.heard.take();
            return screen.set_heard(Shown::Nothing);
        }
        let heard = read(&text, now);
        screen.set_heard(if let Some(gone) = heard.passed {
            screen.set_chip(format!("{} has passed", soon(gone, now)).into());
            Shown::Gone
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
        let draft = Draft { repeat: heard.repeat, date: heard.date, ..Draft::new(&heard.name, at) };
        let Some(id) = self.saved(self.store.add(&draft)) else { return };
        let ui = self.ui();
        Reminders::get(&ui).set_typed("".into());
        ui.invoke_wag();
        self.hear();
        self.light_up(id);
        self.refresh();
    }

    // The edit screen

    /// The calendar button, or the time that was understood.
    fn pick_typed(&self) {
        self.hear();
        let now = self.computer.now();
        let heard = self.heard.borrow();
        let (name, at, repeat, date) = match heard.as_ref() {
            Some(h) => (h.name.clone(), h.when().unwrap_or_else(|| h.suggest(now)[0]), h.repeat, h.date),
            None => (String::new(), next_hour(now), Repeat::Once, None),
        };
        drop(heard);
        self.start_pick(Pick::new(None, &name, at, repeat, date), "", true);
    }

    fn change(&self, id: i64, with_name: bool) {
        let Some(Some(reminder)) = self.saved(self.store.get(id)) else { return self.refresh() };
        let now = self.computer.now();
        // A missed one can't stay in the past, so suggest the next full hour.
        let at = if reminder.when() > now { reminder.when() } else { next_hour(now) };
        let date = (at.day() == reminder.due.day()).then_some(reminder.date);
        self.start_pick(
            Pick::new(Some(id), &reminder.name, at, reminder.repeat, date),
            &reminder.note,
            with_name,
        );
    }

    fn start_pick(&self, mut pick: Pick, note: &str, with_name: bool) {
        let today = self.computer.now().day();
        pick.turn_to(today);
        let ui = self.ui();
        let screen = Picker::get(&ui);
        screen.set_name(pick.old_name.as_str().into());
        screen.set_note(note.into());
        screen.set_can_repeat(!pick.snoozing);
        screen.set_can_delete(pick.id.is_some() && !pick.snoozing);
        screen.set_ok(match (pick.snoozing, pick.id) {
            (true, _) => "Snooze".into(),
            (_, Some(_)) => "Save".into(),
            _ => "Remind me".into(),
        });
        *self.pick.borrow_mut() = Some(pick);
        self.show_pick(false);
        ui.invoke_start_edit(with_name);
    }

    /// Puts the picked day and time on the screen. While she is typing one, her text stays.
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
    }

    /// Changes what is picked, and shows it. A time that has passed becomes the next one possible.
    fn repick(&self, act: impl FnOnce(&mut Pick, Moment)) {
        let now = self.computer.now();
        if let Some(pick) = self.pick.borrow_mut().as_mut() {
            act(pick, now);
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
        }
        self.show_pick(true);
    }

    fn stop_typing(&self) {
        let fine = self.pick.borrow().as_ref().is_some_and(|p| p.bad.is_none());
        if fine {
            self.show_pick(false);
        }
    }

    fn save(&self) {
        let now = self.computer.now();
        if self.pick.borrow().as_ref().is_none_or(|p| p.bad.is_some() || p.at <= now) {
            return self.look_again();
        }
        let Some(pick) = self.pick.take() else { return };
        let ui = self.ui();
        let screen = Picker::get(&ui);
        let name = match screen.get_name().trim() {
            "" => pick.old_name.clone(),
            name => name.to_string(),
        };
        let note = screen.get_note().to_string();
        match pick.id {
            Some(id) if pick.snoozing => {
                let Some(Some(before)) = self.saved(self.store.get(id)) else { return self.card_over() };
                if (&name, note.trim()) != (&before.name, before.note.as_str()) {
                    let same = Draft {
                        name: name.clone(),
                        note,
                        due: before.when(),
                        repeat: before.repeat,
                        date: Some(before.date),
                    };
                    self.saved(self.store.change(id, &same));
                }
                self.saved(self.store.snooze(id, pick.at));
                self.say(&name, &soon(pick.at, now), Undo::Due(How::Was(before)));
            }
            _ if pick.snapped || pick.dropped => {
                let draft = Draft { name, note, due: pick.at, repeat: pick.repeat, date: pick.date };
                self.add_snap(&draft, now, if pick.dropped { Undo::Dropped } else { Undo::Snap });
            }
            id => {
                let draft = Draft { name, note, due: pick.at, repeat: pick.repeat, date: pick.date };
                let saved = match id {
                    Some(id) => self.saved(self.store.change(id, &draft)).map(|_| id),
                    None => self.saved(self.store.add(&draft)),
                };
                if let Some(saved) = saved {
                    if id.is_none() {
                        Reminders::get(&ui).set_typed("".into());
                        self.hear();
                    }
                    self.light_up(saved);
                    ui.invoke_wag();
                }
                ui.invoke_open_list();
            }
        }
    }

    fn delete(&self) {
        let id = self.pick.take().and_then(|p| p.id);
        if let Some(Some(gone)) = id.and_then(|id| self.saved(self.store.remove(id))) {
            self.leave(How::Was(gone));
        }
        self.ui().invoke_open_list();
    }

    fn back(&self) {
        match self.pick.take() {
            Some(pick) if pick.snoozing => self.show_due(),
            Some(pick) if pick.snapped => self.show_snap(),
            Some(pick) if pick.dropped => self.ui().invoke_fold(),
            _ => self.ui().invoke_open_list(),
        }
    }

    // Closing

    fn escape(&self) {
        match self.ui().get_mode() {
            Mode::Edit => self.back(),
            Mode::Settings => self.ui().invoke_open_list(),
            Mode::Tour => self.ui().invoke_leave_page(),
            _ if self.drawer.escape() || self.converter.escape() || self.shelf.escape() => {}
            _ => self.ui().invoke_fold(),
        }
    }

    /// The panel or a card was closed.
    fn folded(&self) {
        self.drawer.folded();
        self.shelf.folded();
        self.converter.closed();
        self.leaving.take();
        self.refresh();
        // Closed without picking a time: the card comes back.
        match self.pick.take() {
            Some(pick) if pick.snoozing => return self.show_due(),
            Some(pick) if pick.snapped => return self.show_snap(),
            _ => {}
        }
        self.snapped.take();
        // Closed the card itself: it waits in the list, and on the pill.
        if self.on_card.take().is_some() {
            self.due.take();
        }
        self.undo.take();
        self.show_cards();
    }

    // The cards

    /// Brings up the next card that is waiting, unless someone is typing.
    pub fn show_cards(&self) {
        let now = self.computer.now();
        let late = |id: &i64| matches!(self.store.get(*id), Ok(Some(r)) if r.when() <= now);
        self.due.borrow_mut().retain(late);
        self.missed.borrow_mut().retain(late);
        let ui = self.ui();
        match ui.get_mode() {
            Mode::Due => self.show_due(),
            Mode::Nap | Mode::Rest if !self.missed.borrow().is_empty() => {
                let ids = self.missed.borrow();
                let names: Vec<String> =
                    ids.iter().filter_map(|id| Some(self.store.get(*id).ok()??.name)).collect();
                let card = Card::get(&ui);
                card.set_missed(format!("{} missed", names.len()).into());
                card.set_missed_names(names.join(", ").into());
                ui.set_menu(false);
                ui.set_mode(Mode::Missed);
            }
            Mode::Nap | Mode::Rest if !self.due.borrow().is_empty() => self.show_due(),
            // She was left open to get text for a snippet. It's still there the next time, and the
            // card comes up as soon as this is closed.
            Mode::Snippet | Mode::Convert if ui.get_aside() && !self.nothing_waits() => ui.invoke_fold(),
            Mode::Nap | Mode::Rest => self.converter.show_card(),
            _ => {}
        }
    }

    fn nothing_waits(&self) -> bool {
        self.due.borrow().is_empty() && self.missed.borrow().is_empty()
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
        card.set_note(in_short(&reminder.note).into());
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
        self.card_over();
    }

    /// The card is closed. Whatever is still due waits in the list, and she keeps her eyes open.
    pub fn card_over(&self) {
        let ui = self.ui();
        match ui.get_mode() {
            Mode::Said | Mode::Aim | Mode::Snapped => {
                self.undo.take();
                self.snapped.take();
            }
            Mode::Made | Mode::Problem => self.converter.closed(),
            Mode::Missed => {
                self.missed.take();
            }
            _ => {
                self.on_card.take();
                self.due.take();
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
        let ui = self.ui();
        let card = Card::get(&ui);
        card.set_said_name(name.into());
        card.set_said(said.into());
        *self.undo.borrow_mut() = Some(undo);
        if let Some(id) = self.on_card.take() {
            self.due.borrow_mut().retain(|other| *other != id);
        }
        self.refresh();
        ui.set_mode(Mode::Said);
        ui.invoke_wag();
    }

    fn done(&self) {
        let now = self.computer.now();
        let Some(id) = self.on_card.get() else { return self.card_over() };
        let Some(Some(ticked)) = self.saved(self.store.tick(id, now)) else { return self.card_over() };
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
        let tomorrow = Moment::new(self.computer.now().day().plus(1), 9 * 60);
        let pick = Pick {
            snoozing: true,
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
            Some(Undo::Shelf(put, snap)) => {
                self.shelf.take_back(&put);
                return if snap { self.show_snap() } else { self.card_over() };
            }
            Some(Undo::Pin) => {
                self.computer.pin_again();
                return self.card_over();
            }
            None => return self.card_over(),
        };
        self.take_back(&how);
        let id = match &how {
            How::Ticked(ticked) => ticked.before.id,
            How::Was(before) => before.id,
        };
        self.due.borrow_mut().insert(0, id);
        self.on_card.set(Some(id));
        self.refresh();
        self.show_due();
    }

    // Snaps

    /// The text in a snap was read. An empty list means there was none.
    pub fn snap(&self, words: &[Vec<Piece>]) {
        *self.snapped.borrow_mut() = Some(find(words, self.computer.now()));
        self.show_snap();
    }

    fn show_snap(&self) {
        let snapped = self.snapped.borrow();
        let Some(found) = snapped.as_ref() else { return };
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
        ui.set_menu(false);
        ui.set_mode(Mode::Snapped);
    }

    /// Saves it right away if there was a time. If not, she asks for one.
    fn remind_snap(&self) {
        let now = self.computer.now();
        let draft = self.snapped.borrow().as_ref().and_then(|found| {
            let heard = found.time.as_ref()?;
            let due = heard.when().filter(|at| *at > now)?;
            let (name, note) = (found.name.clone(), note_from(found));
            Some(Draft { name, note, due, repeat: heard.repeat, date: heard.date })
        });
        match draft {
            Some(draft) => self.add_snap(&draft, now, Undo::Snap),
            None => self.edit_snap(),
        }
    }

    fn add_snap(&self, draft: &Draft, now: Moment, undo: fn(i64) -> Undo) {
        if let Some(id) = self.saved(self.store.add(draft)) {
            self.say(&draft.name, &soon(draft.due, now), undo(id));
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
        let pick = Pick { snapped: true, ..Pick::new(None, &found.name, at, repeat, date) };
        self.start_pick(pick, &note_from(&found), false);
    }

    /// A picture was taken off the screen. True if she can offer to put it back: not while she's busy
    /// with something else, or can't be seen.
    pub fn unpinned(&self, name: &str) -> bool {
        let ui = self.ui();
        let free = ui.get_small() || matches!(*self.undo.borrow(), Some(Undo::Pin));
        if free && !ui.get_hidden() {
            self.say(name, "Unpinned", Undo::Pin);
        }
        free && !ui.get_hidden()
    }

    /// Puts the picture on the shelf.
    fn keep_snap(&self) {
        let name = Snap::get(&self.ui()).get_name();
        if let Some(put) = self.shelf.put_snap(&name) {
            self.say(&name, "On your shelf", Undo::Shelf(put, true));
        }
    }

    fn copy_snap(&self) {
        if let Some(found) = self.snapped.borrow().as_ref() {
            let copied = self.computer.copy(&found.text);
            Snap::get(&self.ui()).set_copied(copied);
        }
    }
}

/// Files: converting them, and dropping them on her. Links and text can be dropped too.
impl Desk {
    /// The user picked files to convert. None if they changed their mind.
    pub fn files_chosen(&self, files: &[PathBuf]) {
        self.converter.picked(files);
    }

    /// The user picked files for the shelf.
    pub fn files_added(&self, files: &[PathBuf]) {
        if !files.is_empty() {
            self.shelf.added(files);
        }
    }

    /// How a conversion is going.
    pub fn converted(&self, number: u32, news: News) {
        self.converter.news(number, news);
    }

    /// Something is dragged over her. False if she can't take it right now.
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

    /// Her eyes follow something that is dragged to here, counted the same way. None: it's over.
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
            (Zone::Remind, _) => self.remind_of(load),
            (Zone::Keep, _) => {
                let put = self.shelf.put(load);
                if put.is_empty() {
                    return self.card_over();
                }
                self.say(&load.name(), "On your shelf", Undo::Shelf(put, false));
            }
        }
    }

    /// A reminder for what was dropped, tomorrow at 9 unless the text itself says when.
    fn remind_of(&self, load: &Load) {
        let now = self.computer.now();
        let tomorrow = Moment::new(now.day().plus(1), 9 * 60);
        let (mut name, mut at, mut repeat, mut date) = (load.name(), tomorrow, Repeat::Once, None);
        let note = match load {
            Load::Files(_) => "",
            Load::Link { address, .. } | Load::Picture { address, .. } => address,
            Load::Text(text) => {
                let heard = read(&name, now);
                if let Some(when) = heard.when().filter(|when| *when > now && !heard.unclear) {
                    (name, at, repeat, date) = (heard.name, when, heard.repeat, heard.date);
                }
                if name == text.trim() { "" } else { text }
            }
        };
        let note: String = note.trim().chars().take(LONGEST_NOTE).collect();
        let pick = Pick { dropped: true, ..Pick::new(None, &name, at, repeat, date) };
        self.start_pick(pick, &note, false);
    }
}

/// A note for the due card, which has room for four lines. Many short ones, like a chat, become one
/// text, so more of it fits. The first space never breaks, so no line starts with a dot.
fn in_short(note: &str) -> String {
    let lines: Vec<&str> = note.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    lines.join(if lines.len() > 4 { "\u{a0}· " } else { "\n" })
}

/// The text of a snap, to keep with the reminder. Not if it says the same as the name.
fn note_from(found: &Found) -> String {
    let text = found.text.replace('\t', "   ");
    if text == found.name { String::new() } else { text.chars().take(LONGEST_NOTE).collect() }
}

impl Pick {
    fn new(id: Option<i64>, name: &str, at: Moment, repeat: Repeat, date: Option<u32>) -> Pick {
        Pick {
            id,
            snoozing: false,
            snapped: false,
            dropped: false,
            old_name: name.into(),
            at,
            repeat,
            date,
            first: 0,
            month: None,
            bad: None,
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
