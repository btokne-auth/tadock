//! Everything that was finished, by day: to copy it for a report, to do something again, or to remove it.
//!
//! Like in `reminders.rs`, there is no Windows code in here, so it can be tested anywhere.

use crate::drawer::{COPIED, close};
use crate::reminders::{Computer, clock, on};
use crate::rows::{Part, show};
use crate::{History as Screen, Mode, Past as Row, TaDock};
use slint::{ComponentHandle, Global, Model, ModelRc, Timer, VecModel};
use std::cell::{Cell, RefCell};
use std::fmt::Display;
use std::rc::{Rc, Weak};
use std::time::Duration;
use tadock_core::store::{Past, Store};
use tadock_core::{Day, Moment, say};

/// How long something that was removed can be taken back.
const UNDO: Duration = Duration::from_secs(5);
/// A day, and five things that were finished on it.
const ROWS: usize = 6;
/// The number of the button beside the field, where a row has its own.
const BUTTON: i32 = 0;

pub struct History {
    me: Weak<History>,
    ui: slint::Weak<TaDock>,
    store: Rc<Store>,
    computer: Rc<dyn Computer>,
    rows: Rc<VecModel<Row>>,
    part: Part,
    /// What was just copied: the row of a day, or everything.
    copied: Cell<Option<i32>>,
    /// Removed, but they can still come back. Each time has its own number.
    leaving: RefCell<Vec<(u32, i64)>>,
    /// All of it was just cleared, and can still come back. The number says which time that was.
    cleared: Cell<Option<u32>>,
    count: Cell<u32>,
}

/// Days have numbers below 0, so they never look like something that was finished.
fn number(day: Day) -> i32 {
    -1 - first_day().until(day).max(0)
}

fn day_of(number: i32) -> Day {
    first_day().plus(-1 - number)
}

fn first_day() -> Day {
    Day::new(1970, 1, 1).expect("a real day")
}

impl History {
    pub fn new(ui: &TaDock, store: Rc<Store>, computer: Rc<dyn Computer>) -> Rc<History> {
        let history = Rc::new_cyclic(|me| History {
            me: me.clone(),
            ui: ui.as_weak(),
            store,
            computer,
            rows: Rc::default(),
            part: Part::of(ROWS),
            copied: Cell::new(None),
            leaving: RefCell::default(),
            cleared: Cell::new(None),
            count: Cell::new(0),
        });
        on!(history, ui.global::<Screen>(),
            on_begin => |history| history.begin();
            on_search => |history| history.search();
            on_arrow => |history, way| history.arrow(way);
            on_scroll => |history, above| history.scroll(above as usize);
            on_point => |history, row| history.point(row);
            on_copy => |history| history.copy();
            on_clear => |history| history.clear();
            on_remove => |history, id| history.remove(id as i64);
            on_undo_remove => |history, id| history.undo_remove(id as i64);
        );
        ui.global::<Screen>().set_rows(ModelRc::from(history.rows.clone()));
        history
    }

    fn ui(&self) -> TaDock {
        self.ui.upgrade().expect("the window is gone")
    }

    fn saved<T, E: Display>(&self, result: Result<T, E>) -> Option<T> {
        result.map_err(|why| self.computer.trouble(&why.to_string())).ok()
    }

    fn later(&self, wait: Duration, act: impl FnOnce(&History) + 'static) {
        let me = self.me.clone();
        Timer::single_shot(wait, move || {
            if let Some(history) = me.upgrade() {
                act(&history);
            }
        });
    }

    // The list

    fn begin(&self) {
        Screen::get(&self.ui()).set_find("".into());
        self.search();
    }

    fn search(&self) {
        // Nothing is lit yet, so Enter after typing a search does nothing by surprise.
        self.part.start(false);
        self.refresh();
    }

    fn done_this_week(&self, today: Day) -> u32 {
        self.store.done_between(today.plus(-6), today).unwrap_or(0)
    }

    pub fn refresh(&self) {
        let ui = self.ui();
        let screen = Screen::get(&ui);
        let find = screen.get_find();
        let find = find.trim();
        let now = self.computer.now();
        let Some(all) = self.saved(self.store.count_past("", now)) else { return };
        let Some(found) = self.saved(self.store.count_past(find, now)) else { return };
        let above = self.part.above(found);
        let Some(list) = self.saved(self.store.past(find, now, above, ROWS)) else { return };
        show(&self.rows, list.into_iter().enumerate().map(|(i, past)| self.row(i, past, now)).collect());
        screen.set_all(all as i32);
        screen.set_found(found as i32);
        screen.set_above(above as i32);
        let done = self.store.count_finished("", now).unwrap_or(0);
        let cleared = self.cleared.get().is_some();
        screen.set_cleared(cleared);
        screen.set_can_clear(done > 0 && find.is_empty());
        // Everything stays as it was until the time for Undo is over.
        if !cleared {
            screen.set_hint(match done {
                0 => "Nothing here yet".into(),
                done => format!("Find in {done} done").into(),
            });
            screen.set_button(match find {
                "" if self.done_this_week(now.day()) > 0 => "Copy week".into(),
                "" => "Copy all".into(),
                _ => "Copy these".into(),
            });
        }
        screen.set_none(if all == 0 {
            "Tick something off and it shows up here".into()
        } else {
            format!("Nothing done called “{find}”").into()
        });
        screen.set_can_copy(self.store.count_finished(find, now).unwrap_or(0) > 0);
        screen.set_copied(self.copied.get() == Some(BUTTON));
    }

    fn row(&self, i: usize, past: Past, now: Moment) -> Row {
        let picked = self.part.is_lit(i);
        match past {
            Past::Day(day, done) => {
                let id = number(day);
                let copied = self.copied.get() == Some(id);
                Row {
                    id,
                    name: say::near_day(day, now.day()).into(),
                    line: if copied { "Copied".into() } else { format!("{done} done").into() },
                    button: if done > 0 { "Copy".into() } else { "".into() },
                    picked: picked && done > 0,
                    copied,
                    ..Row::default()
                }
            }
            Past::One(one) => Row {
                id: one.id as i32,
                name: one.name.into(),
                line: if one.gone { "Removed".into() } else { clock(one.at.minute()).into() },
                button: if one.due > now { "Put back".into() } else { "Do again".into() },
                noted: !one.note.is_empty(),
                picked,
                copied: false,
                gone: one.gone,
            },
        }
    }

    fn scroll(&self, above: usize) {
        if self.part.scroll(above) {
            self.refresh();
        }
    }

    fn arrow(&self, way: i32) {
        self.part.arrow(way, Screen::get(&self.ui()).get_found() as usize);
        self.refresh();
    }

    fn point(&self, row: i32) {
        if self.part.point(row, Screen::get(&self.ui()).get_found() as usize, false) {
            self.refresh();
        }
    }

    /// The row that was reached with the arrow keys, or that is under the mouse.
    pub fn picked(&self) -> Option<i32> {
        self.rows.iter().find(|row| row.picked && !row.gone).map(|row| row.id)
    }

    // Copying

    /// The button beside the field: the last seven days, or only what was found.
    fn copy(&self) {
        let ui = self.ui();
        let find = Screen::get(&ui).get_find();
        let now = self.computer.now();
        let text = if find.trim().is_empty() && self.done_this_week(now.day()) > 0 {
            self.store.copy_week(now)
        } else {
            self.store.copy_found(&find, now)
        };
        self.copy_this(text.map_err(|why| why.to_string()), BUTTON);
    }

    /// Everything of one day.
    pub fn copy_day(&self, id: i32) {
        let text = self.store.copy_day(day_of(id), self.computer.now());
        self.copy_this(text.map_err(|why| why.to_string()), id);
    }

    /// Says "Copied" there. Then TaDock closes, and the app from before already has the keyboard.
    fn copy_this(&self, text: Result<String, String>, from: i32) {
        let Some(text) = self.saved(text).filter(|text| !text.is_empty()) else { return };
        if !self.computer.copy(&text) {
            return;
        }
        self.copied.set(Some(from));
        self.refresh();
        self.ui().set_aside(true);
        self.later(COPIED, move |history| {
            if history.copied.get() == Some(from) && !close(&history.ui(), Mode::History) {
                history.copied.set(None);
                history.refresh();
            }
        });
    }

    // Removing

    fn next_number(&self) -> u32 {
        self.count.set(self.count.get() + 1);
        self.count.get()
    }

    /// All of it, or bring it back.
    fn clear(&self) {
        if self.cleared.take().is_some() {
            self.saved(self.store.undo_clear());
        } else if self.store.count_finished("", self.computer.now()).unwrap_or(0) > 0
            && self.saved(self.store.clear_history()).is_some()
        {
            // What was removed before this is gone for good.
            self.leaving.take();
            let number = self.next_number();
            self.cleared.set(Some(number));
            self.later(UNDO, move |history| {
                if history.cleared.get() == Some(number) {
                    history.cleared_for_good();
                    history.refresh();
                }
            });
        }
        self.refresh();
    }

    fn cleared_for_good(&self) {
        if self.cleared.take().is_some() {
            self.saved(self.store.clear_for_good());
        }
    }

    fn remove(&self, id: i64) {
        if self.saved(self.store.remove_finished(id, true)).is_none() {
            return;
        }
        let number = self.next_number();
        self.leaving.borrow_mut().push((number, id));
        self.refresh();
        self.later(UNDO, move |history| {
            if history.leaving.borrow().contains(&(number, id)) {
                history.leaving.borrow_mut().retain(|(other, _)| *other != number);
                history.saved(history.store.forget_finished(id));
                history.refresh();
            }
        });
    }

    fn undo_remove(&self, id: i64) {
        self.leaving.borrow_mut().retain(|(_, other)| *other != id);
        self.saved(self.store.remove_finished(id, false));
        self.refresh();
    }

    // Closing

    /// Escape. False if it has nothing to do here.
    pub fn escape(&self) -> bool {
        let ui = self.ui();
        if ui.get_mode() != Mode::History {
            return false;
        }
        if Screen::get(&ui).get_find().is_empty() {
            Screen::get(&ui).invoke_back()
        } else {
            self.begin()
        }
        true
    }

    /// The panel was closed. What was removed is gone now.
    pub fn folded(&self) {
        for (_, id) in self.leaving.take() {
            self.saved(self.store.forget_finished(id));
        }
        self.cleared_for_good();
        self.copied.set(None);
    }
}
