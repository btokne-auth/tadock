//! The shelf: files, links, text and screenshots that stay close, to copy them again later.
//!
//! Like in `reminders.rs`, there is no Windows code in here, so it can be tested anywhere.

use crate::convert::{name, parts};
use crate::drawer::{COPIED, FRESH, close};
use crate::reminders::{Computer, on};
use crate::rows::{Part, ROWS, show};
use crate::{Mode, Shelf as Screen, Shelved as Row, TaDock};
use slint::{ComponentHandle, Global, Model, ModelRc, Timer, VecModel};
use std::cell::{Cell, RefCell};
use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::time::Duration;
use tadock_core::store::{Shelved, Store, What};
use tadock_core::{files, say};

/// How long something that was removed or renamed can be taken back.
const UNDO: Duration = Duration::from_secs(5);
/// How long it says why something didn't work.
const SORRY: Duration = Duration::from_secs(4);
const OPENING: Duration = Duration::from_millis(1600);
/// The most letters in a name that is made from a text or a link.
const LONGEST_NAME: usize = 80;
/// When the kept screenshots take more than this, the shelf says so.
const MUCH: u64 = 500 << 20;

/// What is dragged over her.
#[derive(Clone, PartialEq, Debug)]
pub enum Load {
    Files(Vec<PathBuf>),
    Link { address: String, name: String },
    Text(String),
}

/// What was put on the shelf, and how it was there before. For Undo.
pub type Put = Vec<(i64, Option<Shelved>)>;

/// What a row says for a moment instead of its time.
struct Note {
    id: i64,
    number: u32,
    text: String,
    good: bool,
    /// It was renamed. This is how it was before.
    before: Option<Shelved>,
}

pub struct Shelf {
    me: Weak<Shelf>,
    ui: slint::Weak<TaDock>,
    store: Rc<Store>,
    computer: Rc<dyn Computer>,
    rows: Rc<VecModel<Row>>,
    part: Part,
    copied: Cell<i64>,
    /// These were just added.
    fresh: RefCell<Vec<i64>>,
    /// The one that is getting a new name. 0 is none.
    renaming: Cell<i64>,
    note: RefCell<Option<Note>>,
    /// Removed, but they can still come back. Each time has its own number.
    leaving: RefCell<Vec<(u32, i64)>>,
    count: Cell<u32>,
}

/// A text on one line, and not too long.
fn in_short(text: &str) -> String {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match words.char_indices().nth(LONGEST_NAME) {
        Some((end, _)) => format!("{}…", words[..end].trim_end()),
        None => words,
    }
}

/// A web address the way people say it: "docs.example.com/report".
fn spoken(address: &str) -> String {
    let short = address.split_once("://").map_or(address, |(_, rest)| rest);
    in_short(short.strip_prefix("www.").unwrap_or(short).trim_end_matches('/'))
}

impl Load {
    /// A name for it, like "Report.docx" or "Report.docx and 2 more".
    pub fn name(&self) -> String {
        match self {
            Load::Files(files) => {
                let first = files.first().map(|path| name(path)).unwrap_or_default();
                if files.len() < 2 { first } else { format!("{first} and {} more", files.len() - 1) }
            }
            Load::Link { address, name } if name.trim().is_empty() => spoken(address),
            Load::Link { name, .. } => in_short(name),
            Load::Text(text) => in_short(text),
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Load::Files(files) => files.is_empty(),
            Load::Link { address, .. } => address.trim().is_empty(),
            Load::Text(text) => text.trim().is_empty(),
        }
    }
}

/// It's something on the disk, not only text.
fn is_file(on: &Shelved) -> bool {
    matches!(on.what, What::File | What::Picture)
}

/// The name that shows. Everyone knows that a screenshot is a picture, so that one has no ending.
fn shown(what: What, path: &Path) -> String {
    if what == What::Picture { parts(path).0 } else { name(path) }
}

fn place(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

impl Shelf {
    pub fn new(ui: &TaDock, store: Rc<Store>, computer: Rc<dyn Computer>) -> Rc<Shelf> {
        let shelf = Rc::new_cyclic(|me| Shelf {
            me: me.clone(),
            ui: ui.as_weak(),
            store,
            computer,
            rows: Rc::default(),
            part: Part::default(),
            copied: Cell::new(0),
            fresh: RefCell::default(),
            renaming: Cell::new(0),
            note: RefCell::default(),
            leaving: RefCell::default(),
            count: Cell::new(0),
        });
        on!(shelf, ui.global::<Screen>(),
            on_begin => |shelf| shelf.begin();
            on_search => |shelf| shelf.search();
            on_enter => |shelf| shelf.enter();
            on_arrow => |shelf, way| shelf.arrow(way);
            on_scroll => |shelf, above| shelf.scroll(above as usize);
            on_point => |shelf, row| shelf.point(row);
            on_copy => |shelf, id| shelf.copy(id as i64);
            on_open => |shelf, id| shelf.open(id as i64);
            on_remove => |shelf, id| shelf.remove(id as i64);
            on_keep => |shelf, id| shelf.keep(id as i64);
            on_start_rename => |shelf, id| shelf.start_rename(id as i64);
            on_rename => |shelf, id| shelf.rename(id as i64);
            on_add => |shelf| shelf.add();
        );
        ui.global::<Screen>().set_rows(ModelRc::from(shelf.rows.clone()));
        shelf
    }

    fn ui(&self) -> TaDock {
        self.ui.upgrade().expect("the window is gone")
    }

    fn saved<T, E: Display>(&self, result: Result<T, E>) -> Option<T> {
        result.map_err(|why| self.computer.trouble(&why.to_string())).ok()
    }

    fn later(&self, wait: Duration, act: impl FnOnce(&Shelf) + 'static) {
        let me = self.me.clone();
        Timer::single_shot(wait, move || {
            if let Some(shelf) = me.upgrade() {
                act(&shelf);
            }
        });
    }

    fn next_number(&self) -> u32 {
        self.count.set(self.count.get() + 1);
        self.count.get()
    }

    // Putting things on it

    /// Everything that was dropped goes on top, the first one highest.
    pub fn put(&self, load: &Load) -> Put {
        let now = self.computer.now();
        let put = |what, name: &str, value: &str| self.saved(self.store.shelve(what, name, value, now));
        match load {
            Load::Files(files) => {
                files.iter().rev().filter_map(|path| put(What::File, &name(path), &place(path))).collect()
            }
            Load::Link { address, .. } => put(What::Link, &load.name(), address.trim()).into_iter().collect(),
            Load::Text(text) => put(What::Text, &load.name(), text).into_iter().collect(),
        }
    }

    /// The last snap. Its picture gets saved in TaDock's own folder.
    pub fn put_snap(&self, name: &str) -> Option<Put> {
        let name = files::tidy(name).unwrap_or("Screenshot".into());
        let path = self.computer.save_snap(&name)?;
        let (what, now) = (What::Picture, self.computer.now());
        Some(vec![self.saved(self.store.shelve(what, &shown(what, &path), &place(&path), now))?])
    }

    /// Undo for both.
    pub fn take_back(&self, put: &Put) {
        for (id, before) in put.iter().rev() {
            self.saved(self.store.unshelve(*id, before.as_ref()));
        }
        self.clean_up();
    }

    /// The Add button: the window of Windows to pick files.
    fn add(&self) {
        self.computer.choose(true);
        self.ui().invoke_fold();
    }

    /// The user picked these with Add. Shows them, if nothing else is going on.
    pub fn added(&self, files: &[PathBuf]) {
        let put = self.put(&Load::Files(files.to_vec()));
        if self.ui().get_small() {
            *self.fresh.borrow_mut() = put.iter().map(|(id, _)| *id).collect();
            self.later(FRESH, |shelf| {
                shelf.fresh.take();
                shelf.refresh();
            });
            self.begin();
            self.ui().invoke_open_shelf();
        }
    }

    // Clearing

    /// How many days things stay. None if they never clear.
    fn days(&self) -> Option<i64> {
        self.store.setting("shelf").ok().flatten().unwrap_or("7".into()).parse().ok()
    }

    /// Clears what has been there long enough.
    pub fn clear(&self) {
        let Some(days) = self.days() else { return };
        let before = self.computer.now().plus(-days * 1440);
        if self.saved(self.store.clear_shelf(before)) == Some(true) {
            self.clean_up();
        }
    }

    /// Screenshots that aren't on the shelf anymore go to the Recycle Bin.
    pub fn clean_up(&self) {
        if let Some(pictures) = self.saved(self.store.pictures()) {
            let still: Vec<PathBuf> = pictures.into_iter().map(|on| on.value.into()).collect();
            self.computer.clean_up(&still);
        }
    }

    /// The saved list was damaged. The pictures in TaDock's folder are still there, so they go back on.
    pub fn rescue(&self, pictures: &[PathBuf]) {
        for path in pictures {
            let (what, now) = (What::Picture, self.computer.now());
            self.saved(self.store.shelve(what, &shown(what, path), &place(path), now));
        }
    }

    // The list

    fn begin(&self) {
        self.clear();
        Screen::get(&self.ui()).set_find("".into());
        self.search();
    }

    fn searching(&self) -> bool {
        !Screen::get(&self.ui()).get_find().trim().is_empty()
    }

    fn search(&self) {
        self.part.start(self.searching());
        self.refresh();
    }

    fn refresh(&self) {
        let ui = self.ui();
        let screen = Screen::get(&ui);
        let find = screen.get_find();
        let find = find.trim();
        let Some(all) = self.saved(self.store.count_shelf("")) else { return };
        let Some(found) = self.saved(self.store.count_shelf(find)) else { return };
        let above = self.part.above(found);
        let Some(list) = self.saved(self.store.shelf(find, above, ROWS)) else { return };
        let days = self.days();
        show(&self.rows, list.into_iter().enumerate().map(|(i, on)| self.row(i, on, days)).collect());
        screen.set_all(all as i32);
        screen.set_found(found as i32);
        screen.set_above(above as i32);
        screen.set_copied(self.copied.get() != 0);
        screen.set_hint(match all.saturating_sub(self.leaving.borrow().len()) {
            0 => "Find on your shelf".into(),
            _ if let Some(size) = self.much() => format!("Kept screenshots take {size} MB").into(),
            1 => "Find in 1 item".into(),
            many => format!("Find in {many} items").into(),
        });
        screen.set_none(if all == 0 {
            "Drag a file onto TaDock to keep it here".into()
        } else {
            format!("Nothing called “{find}”").into()
        });
    }

    fn row(&self, i: usize, on: Shelved, days: Option<i64>) -> Row {
        let note = self.note.borrow();
        let note = note.as_ref().filter(|note| note.id == on.id && !on.gone);
        let renamed = note.is_some_and(|note| note.before.is_some());
        let copied = self.copied.get() == on.id;
        let lost = is_file(&on) && !self.computer.there(Path::new(&on.value));
        let line = match (note, days) {
            _ if on.gone => "Removed".into(),
            _ if copied => "Copied".into(),
            (Some(note), _) => note.text.clone(),
            _ if lost => "Not found".into(),
            (_, Some(days)) if !on.kept => say::left(days * 1440 - on.since.until(self.computer.now())),
            _ => "Stays".into(),
        };
        let button = if on.gone || renamed {
            "Undo"
        } else if on.kept {
            "Kept"
        } else {
            "Keep"
        };
        Row {
            id: on.id as i32,
            name: on.name.as_str().into(),
            line: line.into(),
            button: button.into(),
            good: copied || note.is_some_and(|note| note.good),
            kept: button == "Kept",
            gone: on.gone,
            quiet: on.gone || copied || note.is_some(),
            opens: !lost && on.what != What::Text,
            renaming: self.renaming.get() == on.id && !on.gone,
            picked: self.part.is_lit(i),
            fresh: self.fresh.borrow().contains(&on.id),
        }
    }

    /// How many MB the kept screenshots take, if that is a lot. TaDock never removes those by itself.
    fn much(&self) -> Option<u64> {
        let pictures = self.store.pictures().unwrap_or_default();
        let sizes = pictures.iter().filter(|on| on.kept).map(|on| self.computer.size(Path::new(&on.value)));
        Some(sizes.sum::<u64>()).filter(|size| *size > MUCH).map(|size| size >> 20)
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
        if self.part.point(row, Screen::get(&self.ui()).get_found() as usize, self.searching()) {
            let rows = self.rows.iter().enumerate();
            show(&self.rows, rows.map(|(i, row)| Row { picked: self.part.is_lit(i), ..row }).collect());
        }
    }

    fn enter(&self) {
        let picked = self.rows.iter().find(|row| row.picked && !row.gone);
        if let Some(row) = picked {
            self.copy(row.id as i64);
        }
    }

    /// The row says this for a while.
    fn say(&self, id: i64, text: &str, wait: Duration, good: bool, before: Option<Shelved>) {
        let number = self.next_number();
        *self.note.borrow_mut() = Some(Note { id, number, text: text.into(), good, before });
        self.refresh();
        self.later(wait, move |shelf| {
            if shelf.note.borrow().as_ref().is_some_and(|note| note.number == number) {
                shelf.note.take();
                shelf.refresh();
            }
        });
    }

    // What a row can do

    /// Still on the shelf. If it's a file that isn't there anymore, the row says so and this is None.
    fn get(&self, id: i64) -> Option<Shelved> {
        let on = self.saved(self.store.on_shelf(id))?.filter(|on| !on.gone)?;
        if is_file(&on) && !self.computer.there(Path::new(&on.value)) {
            self.say(id, "Not found", SORRY, false, None);
            return None;
        }
        Some(on)
    }

    /// Copies the file itself, or the text. Then TaDock closes, and the app from before has the keyboard.
    fn copy(&self, id: i64) {
        let Some(on) = self.get(id) else { return };
        let copied = match on.what {
            What::File | What::Picture => self.computer.copy_file(Path::new(&on.value)),
            What::Link | What::Text => self.computer.copy(&on.value),
        };
        if !copied {
            return;
        }
        self.copied.set(id);
        self.refresh();
        self.ui().set_aside(true);
        self.later(COPIED, move |shelf| {
            if shelf.copied.get() == id && !close(&shelf.ui(), Mode::Shelf) {
                shelf.copied.set(0);
                shelf.refresh();
            }
        });
    }

    fn open(&self, id: i64) {
        let Some(on) = self.get(id) else { return };
        match on.what {
            What::File | What::Picture => self.computer.open(Path::new(&on.value)),
            What::Link => self.computer.open_link(&on.value),
            What::Text => return,
        }
        self.say(id, "Opening", OPENING, true, None);
    }

    /// The green button: keep it, let it clear again, or undo what was just done.
    fn keep(&self, id: i64) {
        let Some(Some(on)) = self.saved(self.store.on_shelf(id)) else { return self.refresh() };
        let renamed = self.note.borrow().as_ref().is_some_and(|note| note.id == id && note.before.is_some());
        if on.gone {
            self.leaving.borrow_mut().retain(|(_, other)| *other != id);
            self.saved(self.store.take_off(id, false));
        } else if renamed {
            return self.undo_rename(&on);
        } else {
            self.saved(self.store.keep(id, !on.kept, self.computer.now()));
        }
        self.refresh();
    }

    /// Only takes it off the shelf. The file stays where it is.
    fn remove(&self, id: i64) {
        if self.saved(self.store.take_off(id, true)).is_none() {
            return;
        }
        let number = self.next_number();
        self.leaving.borrow_mut().push((number, id));
        self.refresh();
        self.later(UNDO, move |shelf| {
            if shelf.leaving.borrow().contains(&(number, id)) {
                shelf.leaving.borrow_mut().retain(|(other, _)| *other != number);
                shelf.saved(shelf.store.forget_shelved(id));
                shelf.clean_up();
                shelf.refresh();
            }
        });
    }

    // Names

    fn start_rename(&self, id: i64) {
        self.rename(self.renaming.get());
        let Some(on) = self.get(id) else { return };
        let (name, ending) = match on.what {
            What::File => parts(Path::new(&on.value)),
            _ => (on.name, String::new()),
        };
        let ui = self.ui();
        Screen::get(&ui).set_new_name(name.into());
        Screen::get(&ui).set_new_ending(ending.into());
        self.renaming.set(id);
        self.refresh();
    }

    /// Gives it the name that was typed. For a file, that is the name of the real file.
    fn rename(&self, id: i64) {
        if id == 0 || id != self.renaming.get() {
            return;
        }
        self.renaming.set(0);
        let typed = Screen::get(&self.ui()).get_new_name();
        if let Some(on) = self.get(id) {
            if is_file(&on) {
                let old = PathBuf::from(&on.value);
                let (name, ending) = parts(&old);
                if let Some(new) = files::tidy(&typed).filter(|new| *new != name) {
                    self.move_file(&on, &old.with_file_name(format!("{new}{ending}")), true);
                }
            } else {
                let new = in_short(&typed);
                if !new.is_empty()
                    && new != on.name
                    && self.saved(self.store.rename_shelved(id, &new, &on.value)).is_some()
                {
                    self.say(id, "Renamed", UNDO, false, Some(on));
                }
            }
        }
        self.refresh();
    }

    /// If Windows doesn't want it, nothing changes and the row says why.
    fn move_file(&self, on: &Shelved, new: &Path, undo: bool) {
        if let Err(why) = self.computer.rename(Path::new(&on.value), new) {
            return self.say(on.id, why, SORRY, false, None);
        }
        self.saved(self.store.rename_shelved(on.id, &shown(on.what, new), &place(new)));
        if undo {
            self.say(on.id, "File renamed", UNDO, false, Some(on.clone()));
        }
    }

    fn undo_rename(&self, on: &Shelved) {
        if let Some(before) = self.note.take().and_then(|note| note.before) {
            if is_file(on) {
                self.move_file(on, Path::new(&before.value), false);
            } else {
                self.saved(self.store.rename_shelved(on.id, &before.name, &before.value));
            }
        }
        self.refresh();
    }

    // Closing

    /// Escape. False if it has nothing to do here, so TaDock closes.
    pub fn escape(&self) -> bool {
        let ui = self.ui();
        if ui.get_mode() != Mode::Shelf {
            return false;
        }
        if self.renaming.replace(0) != 0 {
            self.refresh();
            ui.invoke_open_shelf();
        } else if self.searching() {
            self.begin();
        } else {
            return false;
        }
        true
    }

    /// The panel was closed.
    pub fn folded(&self) {
        self.rename(self.renaming.get());
        let leaving = self.leaving.take();
        for (_, id) in &leaving {
            self.saved(self.store.forget_shelved(*id));
        }
        if !leaving.is_empty() {
            self.clean_up();
        }
        self.copied.set(0);
        self.note.take();
    }
}
