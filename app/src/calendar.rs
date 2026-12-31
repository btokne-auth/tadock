//! The user's own calendar, if they want that. A row on the calendar screen says what is in there. After a change,
//! TaDock asks if that should follow, and then one line on top of the browser shows what to press.
//!
//! TaDock can't look in there, and it never goes online by itself. It opens the right page or makes a file, and
//! remembers what the user says they did. There is no Windows code in here, so it can be tested anywhere.

use crate::reminders::{Computer, How};
use crate::saving::Saving;
use crate::shelf::OPENING;
use crate::{Ask, Mode, Picker, Planned, Press, Settings, TaDock};
use slint::{Global, ModelRc, Timer, VecModel};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::time::Duration;
use tadock_core::calendar::{
    App, Event, Stand, Step, added, file, google_day, google_link, plan, sketch, stand,
};
use tadock_core::store::{Reminder, Store};
use tadock_core::{Day, Moment, Repeat, files, say};

/// A second click right after the first one never answers anything.
const SETTLED: Duration = Duration::from_millis(500);
/// How the choice is saved.
const SETTING: &str = "calendar";
/// The ending of a calendar file.
const FILE: &str = "ics";

/// Where TaDock remembers what is in the calendar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Of {
    /// With a reminder that is waiting.
    Waiting(i64),
    /// In the history, because it was finished before its time.
    Finished(i64),
    /// Nowhere. It was deleted.
    Gone,
}

/// Something to do in the calendar, so that it says the same as TaDock again.
struct Work {
    of: Of,
    name: String,
    /// What should be in there at the end. None if the reminder is gone.
    now: Option<Event>,
    /// What is in there, as far as TaDock knows.
    known: Vec<Event>,
    steps: Vec<Step>,
    /// The step that the line shows. None while TaDock still asks.
    at: Option<usize>,
    /// What happened in TaDock: "Saved: Interview". And how to take it back, but only while it asks.
    said: String,
    undo: Option<How>,
}

impl Work {
    fn step(&self) -> Option<&Step> {
        self.steps.get(self.at?)
    }
}

pub struct Planner {
    me: Weak<Planner>,
    ui: slint::Weak<TaDock>,
    store: Rc<Store>,
    computer: Rc<dyn Computer>,
    saving: Rc<Saving>,
    work: RefCell<Option<Work>>,
    /// The calendar file of this step.
    file: RefCell<Option<PathBuf>>,
    count: Cell<i32>,
}

impl Planner {
    pub fn new(ui: &TaDock, store: Rc<Store>, computer: Rc<dyn Computer>, saving: Rc<Saving>) -> Rc<Planner> {
        let ui = slint::ComponentHandle::as_weak(ui);
        Rc::new_cyclic(|me| Planner {
            me: me.clone(),
            ui,
            store,
            computer,
            saving,
            work: RefCell::default(),
            file: RefCell::default(),
            count: Cell::new(0),
        })
    }

    fn ui(&self) -> TaDock {
        self.ui.upgrade().expect("the window is gone")
    }

    fn later(&self, wait: Duration, act: impl FnOnce(&Planner) + 'static) {
        let me = self.me.clone();
        Timer::single_shot(wait, move || {
            if let Some(planner) = me.upgrade() {
                act(&planner);
            }
        });
    }

    // The settings

    /// None at first, so nothing changes for people who don't use one.
    fn picked(&self) -> Option<App> {
        if !Settings::get(&self.ui()).get_calendars() {
            return None;
        }
        App::from_word(&self.store.setting(SETTING).ok()??)
    }

    pub fn load_settings(&self) {
        let picked = self.picked().map_or(0, |app| if app == App::Google { 1 } else { 2 });
        Settings::get(&self.ui()).set_calendar(picked);
    }

    pub fn pick(&self, which: i32) {
        let word = match which {
            1 => App::Google.word(),
            2 => App::Other.word(),
            _ => "none",
        };
        if let Err(why) = self.store.set(SETTING, word) {
            self.computer.trouble(&why.to_string());
        }
        if self.picked().is_none() {
            self.work.take(); // then there's nothing to ask anymore
        }
        self.load_settings();
    }

    // What is in there

    /// What can still remind the user there.
    pub fn known(&self, events: &[Event]) -> Vec<Event> {
        let now = self.computer.now();
        events.iter().filter(|event| !event.is_over(now)).cloned().collect()
    }

    /// The reminder the way it would be in the calendar. None if the user doesn't use one. What was added to one
    /// calendar stays with that one, also if another one is picked now.
    fn event(&self, reminder: &Reminder, known: &[Event]) -> Option<Event> {
        let picked = self.picked()?;
        Some(Event::of(reminder, known.last().map_or(picked, |event| event.app)))
    }

    /// The row on the calendar screen, for a reminder that would be like this. None hides it.
    pub fn show_row(&self, now: Option<&Reminder>) {
        let ui = self.ui();
        let screen = Picker::get(&ui);
        let known = now.map(|now| self.known(&now.calendar)).unwrap_or_default();
        let Some(event) = now.and_then(|now| self.event(now, &known)) else {
            return screen.set_calendar("".into());
        };
        let google = event.app == App::Google;
        screen.set_calendar(if google { "Google Calendar".into() } else { "Your calendar".into() });
        let (line, button) = match stand(&known, &event) {
            Stand::Missing => ("".into(), "Add"),
            Stand::Same => ("Added".into(), if google { "Open" } else { "" }),
            Stand::Differs => {
                (format!("Added {}", added(&known, &event, self.computer.now().day())), "Update")
            }
            Stand::Leftover => ("The old one is still there".into(), "Remove"),
        };
        screen.set_calendar_line(line.into());
        screen.set_calendar_button(button.into());
    }

    // The question

    /// A reminder changed in TaDock, or it's gone and `now` is None. True if TaDock asks about the calendar, because
    /// that says something else now. `said` is what happened, and `undo` takes it back.
    pub fn asks(&self, of: Of, before: &Reminder, now: Option<&Reminder>, said: &str, undo: How) -> bool {
        let known = self.known(&before.calendar);
        let Some(was) = self.event(before, &known) else { return false };
        let after = now.and_then(|now| self.event(now, &known));
        // Its text doesn't go in there, and what was left like that before isn't asked again.
        if after.as_ref().is_some_and(|after| after.same(&was)) {
            return false;
        }
        let name = now.unwrap_or(before).name.clone();
        let said = format!("{said}: {name}");
        self.ask(Work { of, name, now: after, known, steps: Vec::new(), at: None, said, undo: Some(undo) })
    }

    /// Shows the question. False if there's nothing to do in the calendar, or if nothing was ever added.
    fn ask(&self, work: Work) -> bool {
        let known = work.known;
        let after = work.now.map(|event| self.numbered(event, &known));
        let steps = plan(&known, after.as_ref());
        let Some(picture) = sketch(&known, after.as_ref(), self.computer.now()) else { return false };
        if steps.is_empty() {
            return false;
        }
        let ui = self.ui();
        let ask = Ask::get(&ui);
        let waiting = matches!(work.of, Of::Waiting(_));
        let google = known.iter().all(|event| event.app == App::Google);
        let title = match (waiting, picture.moves, google) {
            (false, _, true) => "Remove it from your Google Calendar too?",
            (false, _, false) => "Remove it from your calendar too?",
            (_, true, true) => "Update it in your Google Calendar too?",
            (_, true, false) => "Update it in your calendar too?",
            (_, false, true) => "Remove the old one from Google Calendar?",
            (_, false, false) => "Remove the old one from your calendar?",
        };
        ask.set_title(title.into());
        ask.set_said(work.said.as_str().into());
        ask.set_can_undo(work.undo.is_some());
        let rows = picture.rows.into_iter().map(|row| Planned {
            day: row.day.0.into(),
            number: row.day.1.into(),
            time: row.time.into(),
            often: row.often.into(),
            name: row.name.into(),
            old: row.old,
            crossed: row.crossed,
        });
        ask.set_rows(ModelRc::new(VecModel::from_iter(rows)));
        ask.set_from(picture.from as i32);
        ask.set_to(picture.to as i32);
        ask.set_moves(picture.moves);
        ask.set_no(if waiting { "Not now" } else { "Keep it there" }.into());
        ask.set_yes(if picture.moves { "Update it there" } else { "Remove it there" }.into());
        self.work.replace(Some(Work { now: after, known, steps, at: None, ..work }));
        ui.set_menu(false);
        ui.set_aside(false);
        ui.set_mode(Mode::Ask);
        self.settle();
        true
    }

    /// Every file for the same reminder has the same ID and a higher number, so a calendar can tell what is new.
    fn numbered(&self, event: Event, known: &[Event]) -> Event {
        if event.app == App::Google {
            return event;
        }
        let last = known.iter().filter(|old| !old.id.is_empty()).max_by_key(|old| old.version);
        match last {
            Some(last) => Event { id: last.id.clone(), version: last.version + 1, ..event },
            None => Event { id: self.store.new_id().unwrap_or_default(), ..event },
        }
    }

    /// Something new is on the screen. For a moment, a click doesn't answer it.
    fn settle(&self) {
        let count = self.count.get() + 1;
        self.count.set(count);
        let ui = self.ui();
        Ask::get(&ui).set_ready(false);
        Ask::get(&ui).set_count(count);
        self.later(SETTLED, move |planner| {
            if planner.count.get() == count {
                Ask::get(&planner.ui()).set_ready(true);
            }
        });
    }

    /// The question or the line comes back after something else was more important. False if there is none, or if all of
    /// it is over by now.
    pub fn show(&self) -> bool {
        let ui = self.ui();
        let now = self.computer.now();
        let Some(work) = self.work.take() else { return false };
        // Its time came meanwhile, so there's nothing to add anymore. What is still to come in there is an old one.
        if work.now.as_ref().is_none_or(|event| event.is_over(now)) {
            let known = self.known(&work.known);
            if known.is_empty() {
                self.file.take();
                return false;
            }
            if work.now.is_some() {
                let asks = self.ask(Work { now: None, known, undo: None, ..work });
                ui.set_aside(true);
                return asks;
            }
        }
        self.work.replace(Some(work));
        let work = self.work.borrow();
        let Some(work) = work.as_ref() else { return false };
        ui.set_menu(false);
        if work.at.is_none() {
            ui.set_aside(true); // someone may be typing somewhere else by now
        }
        ui.set_mode(if work.at.is_none() { Mode::Ask } else { Mode::Guide });
        self.settle();
        true
    }

    /// The user takes back what they did in TaDock. The calendar was never touched.
    pub fn undo(&self) -> Option<How> {
        self.work.borrow().as_ref()?.undo.as_ref()?;
        self.work.take()?.undo
    }

    /// Nothing changes in the calendar, or no more than what was done already. What is left stays with the reminder.
    pub fn leave(&self) {
        self.work.take();
        self.file.take();
    }

    /// The reminder that can still come back, for as long as TaDock asks.
    pub fn with_undo<T>(&self, act: impl FnOnce(&Reminder) -> T) -> Option<T> {
        self.work.borrow().as_ref()?.undo.as_ref().map(|how| act(how.reminder()))
    }

    // The steps

    /// The button on the row, after the reminder was saved. Gives back false if nothing is left to do there but to look,
    /// or if the file for it couldn't be made.
    pub fn start(&self, id: i64, reminder: &Reminder) -> bool {
        let known = self.known(&reminder.calendar);
        let Some(event) = self.event(reminder, &known) else { return false };
        if stand(&known, &event) == Stand::Same {
            if event.app == App::Google {
                self.computer.open_link(&google_day(event.next(self.computer.now()).day()));
            }
            return false;
        }
        let now = self.numbered(event, &known);
        let steps = if known.is_empty() { vec![Step::Add(now.clone())] } else { plan(&known, Some(&now)) };
        let name = reminder.name.clone();
        self.work.replace(Some(Work {
            of: Of::Waiting(id),
            name,
            now: Some(now),
            known,
            steps,
            at: None,
            said: String::new(),
            undo: None,
        }));
        self.go_on(0)
    }

    /// "Update it there". The same as above.
    pub fn yes(&self) -> bool {
        self.work.borrow().is_some() && self.go_on(0)
    }

    /// Opens the page for this step, and shows what to press there.
    fn go_on(&self, step: usize) -> bool {
        if let Some(work) = self.work.borrow_mut().as_mut() {
            work.at = Some(step);
            work.undo = None;
        }
        self.file.take();
        if !self.open() {
            self.leave();
            return false;
        }
        self.show_line();
        let ui = self.ui();
        ui.set_menu(false);
        ui.set_mode(Mode::Guide);
        self.settle();
        true
    }

    /// The page or the file of this step. False if the file couldn't be saved. The user already knows then.
    fn open(&self) -> bool {
        let work = self.work.borrow();
        let Some(step) = work.as_ref().and_then(Work::step) else { return false };
        let now = self.computer.now();
        match step {
            Step::Add(event) if event.app == App::Google => {
                self.computer.open_link(&google_link(event, &self.computer.zone(), now.day()));
            }
            Step::Remove(event) if event.app == App::Google => {
                self.computer.open_link(&google_day(event.next(now).day()));
            }
            Step::Add(event) => return self.open_file(event, now),
            // TaDock doesn't know how to open another calendar on the right day.
            Step::Remove(_) => return true,
        }
        self.opens();
        true
    }

    fn open_file(&self, event: &Event, now: Moment) -> bool {
        let old = self.file.take().filter(|path| self.computer.there(path));
        let path = old.or_else(|| {
            let name = files::from_text(&event.name).unwrap_or("Reminder".into());
            let folder = self.saving.folder_for_text().unwrap_or_default();
            self.computer.save_text(&name, FILE, &file(event, &self.computer.zone(), now), &folder)
        });
        let Some(path) = path else { return false };
        if self.computer.has_app_for(FILE) {
            self.computer.open(&path);
        } else {
            self.computer.open(path.parent().unwrap_or(Path::new("")));
        }
        self.file.replace(Some(path));
        self.opens();
        true
    }

    /// The browser needs a moment. Until then, another click doesn't open the same thing twice.
    fn opens(&self) {
        Ask::get(&self.ui()).set_opens(true);
        self.later(OPENING, |planner| Ask::get(&planner.ui()).set_opens(false));
    }

    /// Someone closed the calendar, and clicks on what to press there.
    pub fn again(&self) {
        if !Ask::get(&self.ui()).get_opens() {
            self.open();
        }
    }

    fn show_line(&self) {
        let work = self.work.borrow();
        let Some((work, step)) = work.as_ref().and_then(|work| Some((work, work.step()?))) else { return };
        let now = self.computer.now();
        let today = now.day();
        let press = |text: &str, more: &str| Press { text: text.into(), more: more.into(), bin: false };
        let clock = |event: &Event| {
            let (time, half) = say::clock(event.at.minute());
            format!("{time} {half}")
        };
        let (verb, presses, tail, ok) = match step {
            Step::Add(event) if event.app == App::Google => {
                ("Press", vec![press("Save", "")], "in the calendar", "I saved it")
            }
            Step::Add(event) => {
                let file = self.file.borrow();
                let path = file.as_ref().and_then(|path| path.file_name());
                match path {
                    Some(name) if !self.computer.has_app_for(FILE) => {
                        // No app here can open it, but the calendar on a web page can.
                        (
                            "Import",
                            vec![press(&name.to_string_lossy(), "")],
                            "into your calendar",
                            "I saved it",
                        )
                    }
                    _ => ("Save", vec![press(&event.name, "")], "in your calendar", "I saved it"),
                }
            }
            Step::Remove(event) if event.app == App::Google => {
                let bin = Press { bin: true, ..Press::default() };
                let mut presses = vec![press(&clock(event), &event.name), bin];
                if event.repeat != Repeat::Once {
                    // The days that are over stay in the calendar.
                    let all = if event.at > now { "All events" } else { "This and following events" };
                    presses.push(press(all, ""));
                }
                ("Click", presses, "", "I deleted it")
            }
            Step::Remove(event) => {
                // The new one may have taken its place already.
                let maybe = work.now.is_some();
                let when = format!("{}{}", self.day_of(event, work.now.as_ref(), today), clock(event));
                let (tail, ok) = if maybe {
                    ("if it’s there", "I looked")
                } else {
                    ("in your calendar", "I deleted it")
                };
                ("Delete", vec![press(&when, &event.name)], tail, ok)
            }
        };
        let ui = self.ui();
        let ask = Ask::get(&ui);
        ask.set_steps(work.steps.len() as i32);
        ask.set_step(work.at.unwrap_or(0) as i32);
        ask.set_verb(verb.into());
        ask.set_presses(ModelRc::new(VecModel::from(presses)));
        ask.set_tail(tail.into());
        ask.set_ok(ok.into());
        let other = matches!(step, Step::Remove(event) if event.app == App::Other);
        ask.set_can_open(!other);
    }

    /// "Thu, Dec 31, ", for a calendar that isn't on the right day by itself. Not if the new one is on that day, too.
    fn day_of(&self, event: &Event, new: Option<&Event>, today: Day) -> String {
        let now = self.computer.now();
        let day = event.next(now).day();
        if new.is_some_and(|new| new.next(now).day() == day) {
            return String::new();
        }
        format!("{}, ", say::full_day(day, today))
    }

    /// The user did this step. Gives back the name and what to say about it if that was the last one, and nothing is left
    /// to ask.
    pub fn next(&self) -> Option<(String, String)> {
        let done = {
            let mut work = self.work.borrow_mut();
            let work = work.as_mut()?;
            match work.step()?.clone() {
                Step::Add(event) => work.known.push(event),
                Step::Remove(event) => work.known.retain(|other| *other != event),
            }
            let saved = match work.of {
                Of::Waiting(id) => self.store.set_calendar(id, &work.known),
                Of::Finished(id) => self.store.set_finished_calendar(id, &work.known),
                Of::Gone => Ok(()),
            };
            if let Err(why) = saved {
                self.computer.trouble(&why.to_string());
            }
            work.at.map_or(0, |at| at + 1)
        };
        let over = self.work.borrow().as_ref().is_some_and(|work| done >= work.steps.len());
        if !over {
            self.go_on(done);
            return None;
        }
        self.file.take();
        let work = self.work.take()?;
        if self.asks_again(&work) {
            return None;
        }
        let said = both(&work, self.computer.now().day());
        Some((work.name, said))
    }

    /// TaDock's list can be open next to the line. If the reminder was changed or deleted there meanwhile, that's the next
    /// question.
    fn asks_again(&self, work: &Work) -> bool {
        let Of::Waiting(id) = work.of else { return false };
        let Ok(reminder) = self.store.get(id) else { return false };
        let clock = self.computer.now();
        let known = self.known(&work.known);
        let now = reminder.as_ref().and_then(|now| self.event(now, &known));
        let (of, name, said) = match reminder {
            Some(now) => (work.of, now.name, "Changed meanwhile"),
            None => (Of::Gone, work.name.clone(), "Not in TaDock anymore"),
        };
        let asks = self.ask(Work {
            of,
            now: now.filter(|event| !event.is_over(clock)),
            known,
            steps: Vec::new(),
            at: None,
            said: format!("{said}: {name}"),
            name,
            undo: None,
        });
        if asks {
            self.ui().set_aside(true); // the browser has the keyboard
        }
        asks
    }
}

/// How it is in the end: "4 PM in both".
fn both(work: &Work, today: Day) -> String {
    let Some(now) = &work.now else {
        let still = matches!(work.of, Of::Waiting(_));
        return if still { "The old one is gone" } else { "Gone in both" }.into();
    };
    let old =
        work.steps.iter().find_map(|step| if let Step::Remove(event) = step { Some(event) } else { None });
    match old {
        None => "In your calendar too".into(),
        Some(old) if now.repeat != Repeat::Once || old.at == now.at => "The same in both".into(),
        Some(old) if old.at.day() == now.at.day() => format!("{} in both", say::time(now.at.minute())),
        Some(_) => format!("{} in both", say::soon(now.at, today)),
    }
}
