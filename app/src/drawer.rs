//! The drawer: snippets, and changing the case of letters.
//!
//! Like in `reminders.rs`, there is no Windows code in here, so it can be tested anywhere.

use crate::reminders::Computer;
use crate::{LetterCase, Mode, Snippet as Row, Snippets, TaDock};
use slint::{ComponentHandle, Global, Model, ModelRc, Timer, VecModel};
use std::cell::{Cell, RefCell};
use std::fmt::Display;
use std::rc::{Rc, Weak};
use std::time::Duration;
use tadock_core::case::Case;
use tadock_core::store::{Snippet, Store};

/// The list shows this many, and then it scrolls.
const ROWS: usize = 5;
/// How long a deleted one can come back.
const UNDO: Duration = Duration::from_secs(5);
const FRESH: Duration = Duration::from_millis(1200);
/// "Copied" shows this long. Then TaDock closes, so it can be pasted right away.
const COPIED: Duration = Duration::from_millis(800);
/// "Paste" shows up a moment after the text was cleared, so a double click doesn't bring it right back.
const PASTE_AGAIN: Duration = Duration::from_millis(400);

pub struct Drawer {
    me: Weak<Drawer>,
    ui: slint::Weak<TaDock>,
    store: Rc<Store>,
    computer: Rc<dyn Computer>,
    rows: Rc<VecModel<Row>>,
    /// How many are scrolled away above the list.
    above: Cell<usize>,
    /// What Enter copies, counted from the first one that was found.
    picked: Cell<Option<usize>>,
    copied: Cell<i64>,
    fresh: Cell<i64>,
    /// Deleted, but they can still come back. Each delete has its own number.
    leaving: RefCell<Vec<(u32, i64)>>,
    count: Cell<u32>,
    /// The add screen is open, or was closed halfway. This is what it started with.
    adding: RefCell<Option<Snippet>>,
    /// The text before a case was picked. Another case starts from this one again.
    original: RefCell<Option<String>>,
    /// What was on the clipboard when the text was cleared, so it doesn't come back by itself.
    cleared: RefCell<String>,
}

impl Drawer {
    pub fn new(ui: &TaDock, store: Rc<Store>, computer: Rc<dyn Computer>) -> Rc<Drawer> {
        let drawer = Rc::new_cyclic(|me| Drawer {
            me: me.clone(),
            ui: ui.as_weak(),
            store,
            computer,
            rows: Rc::default(),
            above: Cell::new(0),
            picked: Cell::new(None),
            copied: Cell::new(0),
            fresh: Cell::new(0),
            leaving: RefCell::default(),
            count: Cell::new(0),
            adding: RefCell::default(),
            original: RefCell::default(),
            cleared: RefCell::default(),
        });
        drawer.connect(ui);
        drawer
    }

    fn ui(&self) -> TaDock {
        self.ui.upgrade().expect("the window is gone")
    }

    fn saved<T, E: Display>(&self, result: Result<T, E>) -> Option<T> {
        result.map_err(|why| self.computer.trouble(&why.to_string())).ok()
    }

    fn later(&self, wait: Duration, act: impl FnOnce(&Drawer) + 'static) {
        let me = self.me.clone();
        Timer::single_shot(wait, move || {
            if let Some(drawer) = me.upgrade() {
                act(&drawer);
            }
        });
    }

    fn connect(&self, ui: &TaDock) {
        crate::reminders::on!(self, ui.global::<Snippets>(),
            on_begin => |drawer| drawer.begin();
            on_search => |drawer| drawer.search();
            on_enter => |drawer| drawer.enter();
            on_arrow => |drawer, way| drawer.arrow(way);
            on_scroll => |drawer, above| drawer.scroll(above as usize);
            on_point => |drawer, row| drawer.point(row);
            on_copy => |drawer, id| drawer.copy(id as i64);
            on_add => |drawer| drawer.add();
            on_change => |drawer, id| drawer.change(id as i64);
            on_undo_delete => |drawer, id| drawer.undo_delete(id as i64);
            on_save => |drawer| drawer.save();
            on_delete => |drawer| drawer.delete();
            on_back => |drawer| drawer.back();
        );
        crate::reminders::on!(self, ui.global::<LetterCase>(),
            on_begin => |drawer| drawer.begin_case();
            on_edited => |drawer| drawer.edited();
            on_clear => |drawer| drawer.clear_case();
            on_paste => |drawer| drawer.paste_case();
            on_pick => |drawer, i| drawer.pick_case(i);
            on_copy => |drawer| drawer.copy_case();
        );
        ui.global::<Snippets>().on_blank(|text| text.trim().is_empty());
        ui.global::<Snippets>().set_rows(ModelRc::from(self.rows.clone()));
    }

    // The list of snippets

    /// Someone opened the list.
    fn begin(&self) {
        Snippets::get(&self.ui()).set_find("".into());
        self.search();
    }

    fn search(&self) {
        let typed = !Snippets::get(&self.ui()).get_find().trim().is_empty();
        self.above.set(0);
        self.picked.set(typed.then_some(0));
        self.refresh();
    }

    fn refresh(&self) {
        let ui = self.ui();
        let screen = Snippets::get(&ui);
        let find = screen.get_find();
        let find = find.trim();
        let Some(all) = self.saved(self.store.count_snippets("")) else { return };
        let Some(found) = self.saved(self.store.count_snippets(find)) else { return };
        self.above.set(self.above.get().min(found.saturating_sub(ROWS)));
        let above = self.above.get();
        let Some(list) = self.saved(self.store.snippets(find, above, ROWS)) else { return };
        let picked = self.picked.get();
        let rows: Vec<Row> = list
            .into_iter()
            .enumerate()
            .map(|(i, snippet)| Row {
                id: snippet.id as i32,
                name: snippet.name.as_str().into(),
                text: snippet.text.as_str().into(),
                picked: picked == Some(above + i),
                copied: self.copied.get() == snippet.id,
                fresh: self.fresh.get() == snippet.id,
                gone: snippet.gone,
            })
            .collect();
        if rows.len() == self.rows.row_count() {
            for (i, row) in rows.into_iter().enumerate() {
                if self.rows.row_data(i).as_ref() != Some(&row) {
                    self.rows.set_row_data(i, row);
                }
            }
        } else {
            self.rows.set_vec(rows);
        }
        screen.set_all(all as i32);
        screen.set_found(found as i32);
        screen.set_above(above as i32);
        screen.set_copied(self.copied.get() != 0);
        screen.set_can_add(all == 0 || (found == 0 && !find.is_empty()));
        screen.set_hint(match all.saturating_sub(self.leaving.borrow().len()) {
            0 => "Find a snippet".into(),
            1 => "Find in 1 snippet".into(),
            many => format!("Find in {many} snippets").into(),
        });
        screen.set_none(if all == 0 {
            "No snippets yet".into()
        } else {
            format!("No snippet called “{find}”").into()
        });
    }

    fn scroll(&self, above: usize) {
        if above != self.above.replace(above) {
            self.refresh();
        }
    }

    fn arrow(&self, way: i32) {
        let found = Snippets::get(&self.ui()).get_found();
        if found == 0 {
            return;
        }
        let next = match self.picked.get() {
            Some(at) => (at as i32 + way).clamp(0, found - 1) as usize,
            None => 0,
        };
        self.picked.set(Some(next));
        self.above.set(self.above.get().clamp((next + 1).saturating_sub(ROWS), next));
        self.refresh();
    }

    /// The mouse is on this row, or on none of them.
    fn point(&self, row: i32) {
        let ui = self.ui();
        let screen = Snippets::get(&ui);
        let found = screen.get_found() as usize;
        let at = usize::try_from(row).map(|row| self.above.get() + row).ok().filter(|at| *at < found);
        // After a search, one of them always stays picked.
        if at.is_none() && !screen.get_find().trim().is_empty() || self.picked.replace(at) == at {
            return;
        }
        for (i, mut row) in self.rows.iter().enumerate() {
            let picked = at == Some(self.above.get() + i);
            if row.picked != picked {
                row.picked = picked;
                self.rows.set_row_data(i, row);
            }
        }
    }

    /// Copies the picked one. If nothing was found, it starts a new one with that name.
    fn enter(&self) {
        let ui = self.ui();
        let screen = Snippets::get(&ui);
        if screen.get_found() == 0 && !screen.get_find().trim().is_empty() {
            return self.add();
        }
        let picked = self.rows.iter().find(|row| row.picked && !row.gone);
        if let Some(row) = picked {
            self.copy(row.id as i64);
        }
    }

    fn copy(&self, id: i64) {
        let Some(Some(snippet)) = self.saved(self.store.snippet(id)) else { return self.refresh() };
        if !self.computer.copy(&snippet.text) {
            return;
        }
        self.copied.set(id);
        self.refresh();
        self.done();
        self.later(COPIED, move |drawer| {
            if drawer.copied.get() == id && !drawer.close(Mode::Snippets) {
                drawer.copied.set(0);
                drawer.refresh();
            }
        });
    }

    /// Something was copied. The app from before gets the keyboard right away, so Ctrl + V works
    /// there, while "Copied" still shows for a moment.
    fn done(&self) {
        self.ui().set_aside(true);
    }

    /// Closes TaDock, unless it was used for something else in the meantime.
    fn close(&self, from: Mode) -> bool {
        let ui = self.ui();
        let done = ui.get_mode() == from && ui.get_aside();
        if done {
            ui.invoke_fold();
        }
        done
    }

    fn undo_delete(&self, id: i64) {
        self.leaving.borrow_mut().retain(|(_, other)| *other != id);
        self.saved(self.store.delete_snippet(id, false));
        self.refresh();
    }

    // The screen to add or change one

    fn show(&self, snippet: Snippet) {
        let ui = self.ui();
        let screen = Snippets::get(&ui);
        screen.set_name(snippet.name.as_str().into());
        screen.set_text(snippet.text.as_str().into());
        screen.set_can_delete(snippet.id != 0);
        let nameless = snippet.name.is_empty();
        self.adding.replace(Some(snippet));
        ui.invoke_open_snippet(nameless);
    }

    /// A new one. What was typed in the search becomes its name.
    fn add(&self) {
        let name = Snippets::get(&self.ui()).get_find().trim().into();
        self.show(Snippet { id: 0, name, text: String::new(), gone: false });
    }

    fn change(&self, id: i64) {
        match self.saved(self.store.snippet(id)) {
            Some(Some(snippet)) => self.show(snippet),
            _ => self.refresh(),
        }
    }

    fn save(&self) {
        let ui = self.ui();
        let screen = Snippets::get(&ui);
        let (name, text) = (screen.get_name(), screen.get_text());
        let text = text.trim_matches('\n');
        if text.trim().is_empty() {
            return;
        }
        let Some(before) = self.adding.borrow().clone() else { return self.back() };
        let id = match before.id {
            0 => self.saved(self.store.add_snippet(&name, text)),
            id => self.saved(self.store.change_snippet(id, &name, text)).map(|()| id),
        };
        let Some(id) = id else { return };
        if before.id == 0 {
            screen.set_find("".into()); // the new one is on top of the whole list
            self.above.set(0);
            self.picked.set(None);
        }
        self.fresh.set(id);
        self.later(FRESH, move |drawer| {
            if drawer.fresh.get() == id {
                drawer.fresh.set(0);
                drawer.refresh();
            }
        });
        ui.invoke_wag();
        self.back();
    }

    fn delete(&self) {
        let id = self.adding.borrow().as_ref().map_or(0, |snippet| snippet.id);
        if id != 0 && self.saved(self.store.delete_snippet(id, true)).is_some() {
            let number = self.count.get() + 1;
            self.count.set(number);
            self.leaving.borrow_mut().push((number, id));
            self.later(UNDO, move |drawer| {
                let still = drawer.leaving.borrow().contains(&(number, id));
                if still {
                    drawer.leaving.borrow_mut().retain(|(other, _)| *other != number);
                    drawer.saved(drawer.store.forget_snippet(id));
                    drawer.refresh();
                }
            });
        }
        self.back();
    }

    fn back(&self) {
        self.adding.take();
        self.refresh();
        self.ui().invoke_open_snippets();
    }

    // Letter case

    /// The text stays until the user clears it. An empty field starts with what was copied last.
    fn begin_case(&self) {
        let ui = self.ui();
        let screen = LetterCase::get(&ui);
        screen.set_copied(false);
        let copied = self.clipboard();
        if screen.get_text().is_empty() && copied != *self.cleared.borrow() {
            screen.set_text(copied.as_str().into());
            self.start_over();
        }
    }

    /// The text that was copied last. Empty if there isn't any, and then there's no "Paste" either.
    fn clipboard(&self) -> String {
        let text = self.computer.clipboard().unwrap_or_default();
        let text = if text.trim().is_empty() { "" } else { text.trim_matches('\n') };
        LetterCase::get(&self.ui()).set_can_paste(!text.is_empty());
        text.into()
    }

    /// This is a new text, and no case was picked for it yet.
    fn start_over(&self) {
        let ui = self.ui();
        let screen = LetterCase::get(&ui);
        self.original.take();
        screen.set_picked(-1);
        screen.set_copied(false);
    }

    fn edited(&self) {
        self.start_over();
        let ui = self.ui();
        let screen = LetterCase::get(&ui);
        if screen.get_text().is_empty() {
            self.cleared.replace(self.clipboard());
            screen.set_can_paste(false);
            self.later(PASTE_AGAIN, |drawer| {
                drawer.clipboard();
            });
        }
    }

    fn clear_case(&self) {
        LetterCase::get(&self.ui()).set_text("".into());
        self.edited();
    }

    fn paste_case(&self) {
        let text = self.clipboard();
        LetterCase::get(&self.ui()).set_text(text.as_str().into());
        self.start_over();
    }

    /// Changes the text. The same one again brings back how it was. Only the Copy button copies it.
    fn pick_case(&self, i: i32) {
        let ui = self.ui();
        let screen = LetterCase::get(&ui);
        let original = self.original.take().unwrap_or_else(|| screen.get_text().into());
        if original.trim().is_empty() {
            return;
        }
        let again = i == screen.get_picked();
        let text = if again { original.clone() } else { Case::ALL[i as usize % 4].of(&original) };
        self.original.replace(Some(original));
        screen.set_picked(if again { -1 } else { i });
        screen.set_text(text.as_str().into());
        screen.set_copied(false);
    }

    fn copy_case(&self) {
        let ui = self.ui();
        let screen = LetterCase::get(&ui);
        let text = screen.get_text();
        if !text.trim().is_empty() && self.computer.copy(&text) {
            screen.set_copied(true);
            self.done();
            self.later(COPIED, |drawer| {
                drawer.close(Mode::Case);
            });
        }
    }

    // Closing

    /// Escape. False if it has nothing to do here, so TaDock closes.
    pub fn escape(&self) -> bool {
        let ui = self.ui();
        match ui.get_mode() {
            Mode::Snippet => self.back(),
            Mode::Snippets if !Snippets::get(&ui).get_find().is_empty() => self.begin(),
            _ => return false,
        }
        true
    }

    /// The panel was closed.
    pub fn folded(&self) {
        let ui = self.ui();
        for (_, id) in self.leaving.take() {
            self.saved(self.store.forget_snippet(id));
        }
        self.copied.set(0);
        // Closed halfway: what was typed is still there the next time.
        let screen = Snippets::get(&ui);
        let (name, text) = (screen.get_name(), screen.get_text());
        let changed = |before: &Snippet| name != before.name.as_str() || text != before.text.as_str();
        let unfinished =
            self.adding.borrow().as_ref().is_some_and(|before| ui.get_aside() || changed(before));
        screen.set_unfinished(unfinished);
        if !unfinished {
            self.adding.take();
        }
    }
}
