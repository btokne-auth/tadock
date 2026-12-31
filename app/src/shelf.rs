//! The shelf: files, links, text and screenshots that stay close, to copy them again later.
//!
//! Like in `reminders.rs`, there is no Windows code in here, so it can be tested anywhere.

use crate::convert::{Why, name, parts};
use crate::drawer::{COPIED, FRESH, close};
use crate::pinned::{Fed, Feed, Pinning, ToPin};
use crate::reminders::{Computer, Pictures, Wish, on};
use crate::rows::{Part, ROWS, show};
use crate::viewer::Viewer;
use crate::{Kept, Mode, Shelf as Screen, Shelved as Row, TaDock};
use slint::{ComponentHandle, Global, Model, ModelRc, Timer, VecModel};
use std::cell::{Cell, RefCell};
use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::time::Duration;
use tadock_core::convert::Kind;
use tadock_core::pinned::{Details, is_own, is_pin, too_many_pins};
use tadock_core::store::{About, Shelved, Store, What};
use tadock_core::{files, say};

/// How long something that was removed can be taken back.
const UNDO: Duration = Duration::from_secs(5);
/// The same for a new name or text. People first go and look at the file, so this waits, also while TaDock is
/// closed.
const UNDO_CHANGE: Duration = Duration::from_secs(120);
/// How long it says why something didn't work.
pub const SORRY: Duration = Duration::from_secs(4);
pub const OPENING: Duration = Duration::from_millis(1600);
/// The same while a pin opens. It's gone as soon as the pin is there.
const PINNING: Duration = Duration::from_secs(60);
/// The most letters in a name that is made from a text or a link.
pub const LONGEST_NAME: usize = 80;
/// When the kept screenshots take more than this, the shelf says so.
const MUCH: u64 = 500 << 20;

/// What is dragged over the cat.
#[derive(Clone, PartialEq, Debug)]
pub enum Load {
    Files(Vec<PathBuf>),
    Link {
        address: String,
        name: String,
    },
    Text(String),
    /// A picture on a web page: its address if it has one, its name, and the picture itself once it's let
    /// go.
    Picture {
        address: String,
        name: String,
        bytes: Vec<u8>,
    },
    /// A pinned snap. It can only go on the shelf.
    Pin,
}

/// What was put on the shelf, and how it was there before. For Undo.
pub type Put = Vec<(i64, Option<Shelved>)>;

/// What a row says for a moment instead of its time.
struct Note {
    id: i64,
    number: u32,
    text: String,
    good: bool,
}

pub struct Shelf {
    me: Weak<Shelf>,
    ui: slint::Weak<TaDock>,
    store: Rc<Store>,
    computer: Rc<dyn Computer>,
    viewer: Rc<Viewer>,
    rows: Rc<VecModel<Row>>,
    part: Part,
    copied: Cell<i64>,
    /// Its text was copied, and not the file.
    copied_words: Cell<bool>,
    /// These were just added.
    fresh: RefCell<Vec<i64>>,
    /// The one that is getting a new name. 0 is none.
    renaming: Cell<i64>,
    note: RefCell<Option<Note>>,
    /// The last one that got another name or text, the way it was before. The number says which change it was.
    changed: RefCell<Option<(u32, Shelved)>>,
    /// The snap or the text that is open.
    open: RefCell<Option<Shelved>>,
    /// Another page opened in front of the text of this snap, so that's where it goes back. 0 is none.
    on_text: Cell<i64>,
    /// Removed, but they can still come back. Each time has its own number.
    leaving: RefCell<Vec<(u32, i64)>>,
    count: Cell<u32>,
}

/// A text on one line, and not too long.
pub fn in_short(text: &str) -> String {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match words.char_indices().nth(LONGEST_NAME) {
        Some((end, _)) => format!("{}…", words[..end].trim_end()),
        None => words,
    }
}

/// A web address the way people say it: "docs.example.com/report".
pub fn spoken(address: &str) -> String {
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
            Load::Link { name, .. } | Load::Picture { name, .. } => in_short(name),
            Load::Text(text) => in_short(text),
            Load::Pin => String::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Load::Files(files) => files.is_empty(),
            Load::Link { address, .. } => address.trim().is_empty(),
            Load::Picture { name, .. } => name.is_empty(),
            Load::Text(text) => text.trim().is_empty(),
            Load::Pin => false,
        }
    }
}

/// It's something on the disk, not only text.
fn is_file(on: &Shelved) -> bool {
    matches!(on.what, What::File | What::Picture)
}

/// A file with only text in it, so the text can be copied too.
fn has_words(on: &Shelved) -> bool {
    const KINDS: [&str; 9] = ["txt", "md", "markdown", "csv", "tsv", "log", "json", "ini", "srt"];
    let ending = Path::new(&on.value).extension().unwrap_or_default().to_string_lossy().to_lowercase();
    on.what == What::File && KINDS.contains(&ending.as_str())
}

/// Its name. Empty for a text that is only called the way it starts.
pub fn own_name(on: &Shelved) -> &str {
    if on.what == What::Text && on.name == in_short(&on.value) { "" } else { &on.name }
}

/// The same with another text. Without a name of its own, its name changes too.
fn with_text(on: &Shelved, text: &str) -> Shelved {
    let nameless = own_name(on).is_empty();
    let mut on = on.clone();
    match on.what {
        What::Text => on.value = text.into(),
        _ => on.words = text.into(),
    }
    if nameless {
        on.name = in_short(text);
    }
    on
}

/// The name that shows. Everyone knows that a screenshot is a picture, so that one has no ending.
fn shown(what: What, path: &Path) -> String {
    if what == What::Picture { parts(path).0 } else { name(path) }
}

fn place(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The same as when it was dropped.
pub fn load(on: Shelved) -> Load {
    match on.what {
        What::File | What::Picture => Load::Files(vec![on.value.into()]),
        What::Link => Load::Link { address: on.value, name: on.name },
        What::Text => Load::Text(on.value),
    }
}

/// The picture of a snap, and the text in it.
pub fn about(on: &Shelved) -> About {
    About { words: on.words.clone(), ..About::new(on.what, &on.value) }
}

impl Shelf {
    pub fn new(ui: &TaDock, store: Rc<Store>, computer: Rc<dyn Computer>, viewer: Rc<Viewer>) -> Rc<Shelf> {
        let shelf = Rc::new_cyclic(|me| Shelf {
            me: me.clone(),
            ui: ui.as_weak(),
            store,
            computer,
            viewer,
            rows: Rc::default(),
            part: Part::of(ROWS),
            copied: Cell::new(0),
            copied_words: Cell::new(false),
            fresh: RefCell::default(),
            renaming: Cell::new(0),
            note: RefCell::default(),
            changed: RefCell::default(),
            open: RefCell::default(),
            on_text: Cell::new(0),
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
            on_pin => |shelf, id| shelf.pin(id as i64);
            on_pull => |shelf, id| shelf.pull(id as i64);
            on_copy_words => |shelf, id| shelf.copy_words(id as i64);
            on_open => |shelf, id| shelf.open(id as i64);
            on_remove => |shelf, id| shelf.remove(id as i64);
            on_keep => |shelf, id| shelf.keep(id as i64);
            on_start_rename => |shelf, id| shelf.start_rename(id as i64);
            on_rename => |shelf, id| shelf.rename(id as i64);
            on_add => |shelf| shelf.add();
            on_look => |shelf, picture| shelf.look(picture);
            on_copy_picture => |shelf| shelf.copy_picture();
            on_pin_open => |shelf| shelf.pin_open();
            on_copy_text => |shelf| shelf.copy_text();
            on_open_file => |shelf| shelf.open_file();
            on_close_text => |shelf| shelf.close_text();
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
            Load::Pin => Vec::new(), // see `put_pin`
            Load::Picture { address, name, bytes } => {
                let (stem, ending) = parts(Path::new(name));
                let name = files::tidy(&stem).unwrap_or("Picture".into()) + &ending;
                let path = Some(bytes).filter(|bytes| !bytes.is_empty());
                match path.and_then(|bytes| self.computer.save_picture(&name, bytes)) {
                    Some(path) => put(What::Picture, &shown(What::Picture, &path), &place(&path)),
                    // The page didn't give the picture away, but its address is still good.
                    None if !address.is_empty() => put(What::Link, &load.name(), address),
                    None => None,
                }
                .into_iter()
                .collect()
            }
        }
    }

    /// The last snap. Its picture gets saved in TaDock's own folder, and the text in it stays with it.
    pub fn put_snap(&self, name: &str, text: &str) -> Option<Put> {
        let name = files::from_text(name).unwrap_or("Screenshot".into());
        let path = self.computer.save_snap(&name)?;
        let (what, now) = (What::Picture, self.computer.now());
        let put = self.saved(self.store.shelve(what, &shown(what, &path), &place(&path), now))?;
        if let Some(on) = self.saved(self.store.on_shelf(put.0))?.filter(|_| !text.is_empty()) {
            self.saved(self.store.change_shelved(&with_text(&on, text)));
        }
        Some(vec![put])
    }

    /// A pin, together with what is needed to pin it again. If it came from here, it goes back to its own row, on
    /// top of the others. A snap stays a snap there, a file stays that file, and a text stays a text.
    pub fn put_pin(&self, feed: &Feed) -> Option<Put> {
        let now = self.computer.now();
        let put = match feed {
            Feed::Back { on, name, renamed } => {
                let name = (on.what == What::Text && *renamed).then_some(name.as_str());
                self.store.shelve_again(on, name, now)
            }
            Feed::Pin(fed) => {
                let new = Shelved {
                    id: 0,
                    what: What::Picture,
                    name: fed.name.clone(),
                    value: place(&fed.path),
                    words: fed.words.clone(),
                    pin: fed.details.clone(),
                    since: now,
                    kept: false,
                    gone: false,
                };
                self.store.shelve_pin(fed.id, new)
            }
        };
        let put = self.saved(put)?;
        if let Some(before) = &put.1 {
            self.renumber(before.id, put.0);
        }
        // The list is open, and this wasn't done there.
        if self.ui().get_mode() == Mode::Shelf {
            self.refresh();
        }
        Some(vec![put])
    }

    /// Whatever goes on top gets a new number. It may be open here right now, or wait for Undo.
    fn renumber(&self, old: i64, new: i64) {
        if let Some(on) = self.open.borrow_mut().as_mut().filter(|on| on.id == old) {
            on.id = new;
        }
        if let Some((_, on)) = self.changed.borrow_mut().as_mut().filter(|(_, on)| on.id == old) {
            on.id = new;
        }
        if self.renaming.get() == old {
            self.renaming.set(new);
        }
    }

    /// What this is on the shelf right now, for a pin of it. It may have another name than when it was pinned.
    pub fn now(&self, id: i64, what: What, value: &str) -> Option<Shelved> {
        self.saved(self.store.find_shelved(id, what, value))?.filter(|on| !on.gone)
    }

    /// Undo for all of them.
    pub fn take_back(&self, put: &Put) {
        for (id, before) in put.iter().rev() {
            self.saved(self.store.unshelve(*id, before.as_ref()));
            if let Some(before) = before {
                self.renumber(*id, before.id);
            }
        }
        self.clean_up();
    }

    /// The Add button: the window of Windows to pick files.
    fn add(&self) {
        self.computer.choose(Wish::Shelf);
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
            // A pin that was cropped or drawn on also has the whole snap in a file.
            let whole = |on: &Shelved| on.pin.parse::<Details>().map(|details| details.whole).ok();
            let still = pictures.into_iter().flat_map(|on| [whole(&on), Some(on.value)]).flatten();
            let still: Vec<PathBuf> = still.filter(|path| !path.is_empty()).map(PathBuf::from).collect();
            self.computer.clean_up(Pictures::Shelf, &still);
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

    pub fn begin(&self) {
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
        let changed = self.changed.borrow();
        let changed = changed.as_ref().map(|(_, before)| before).filter(|before| before.id == on.id);
        let copied = self.copied.get() == on.id;
        let lost = is_file(&on) && !self.computer.there(Path::new(&on.value));
        let line = match (note, days) {
            _ if on.gone => "Removed".into(),
            _ if copied && self.copied_words.get() => "Text copied".into(),
            _ if copied => "Copied".into(),
            (Some(note), _) => note.text.clone(),
            _ if lost => "Not found".into(),
            _ if let Some(before) = changed => match before.what {
                What::Text if before.value != on.value => "Text changed".into(),
                What::Picture if before.words != on.words => "Text changed".into(),
                What::File | What::Picture => "File renamed".into(),
                _ => "Renamed".into(),
            },
            (_, Some(days)) if !on.kept => say::left(days * 1440 - on.since.until(self.computer.now())),
            (_, Some(_)) => "Stays".into(),
            // Nothing ever clears, so there is nothing to say.
            _ => String::new(),
        };
        let button = match days {
            _ if on.gone || changed.is_some() => "Undo",
            None => "",
            _ if on.kept => "Kept",
            _ => "Keep",
        };
        Row {
            id: on.id as i32,
            what: self.looks_like(&on),
            name: on.name.as_str().into(),
            file: on.what == What::File,
            line: line.into(),
            button: button.into(),
            good: copied || note.is_some_and(|note| note.good),
            kept: button == "Kept",
            gone: on.gone,
            quiet: on.gone || copied || note.is_some(),
            words: !lost && !is_pin(&on.pin) && (has_words(&on) || !on.words.is_empty()),
            opens: !lost,
            pins: !lost && self.can_pin(&on),
            renaming: self.renaming.get() == on.id && !on.gone,
            picked: self.part.is_lit(i),
            fresh: self.fresh.borrow().contains(&on.id),
        }
    }

    /// For the small drawing in front of its name.
    fn looks_like(&self, on: &Shelved) -> Kept {
        match on.what {
            What::Link => Kept::Link,
            What::Text => Kept::Text,
            What::Picture if is_pin(&on.pin) => Kept::Pin,
            What::Picture => Kept::Picture,
            What::File if Kind::of(&on.value).is_some_and(Kind::is_picture) => Kept::Picture,
            What::File if self.computer.is_folder(Path::new(&on.value)) => Kept::Folder,
            What::File => Kept::File,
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
        match picked {
            Some(row) if row.what == Kept::Pin => self.pin(row.id as i64),
            Some(row) => self.copy(row.id as i64),
            None => {}
        }
    }

    /// The row says this for a while.
    fn say(&self, id: i64, text: &str, wait: Duration, good: bool) {
        let number = self.next_number();
        *self.note.borrow_mut() = Some(Note { id, number, text: text.into(), good });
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
    pub fn get(&self, id: i64) -> Option<Shelved> {
        let on = self.saved(self.store.on_shelf(id))?.filter(|on| !on.gone)?;
        if is_file(&on) && !self.computer.there(Path::new(&on.value)) {
            self.say(id, "Not found", SORRY, false);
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
        if copied {
            self.copied(id, false);
        }
    }

    /// On the screen, and it stays on the shelf, too. It looks the way it was there the last time. A picture, a PDF
    /// or a text can be cropped and drawn on there, and that doesn't change the file.
    fn pin(&self, id: i64) {
        match self.start_pin(id) {
            Some(Pinning::Shows) => self.ui().invoke_fold(),
            Some(Pinning::Opens) => self.say(id, "Opening", PINNING, true),
            Some(Pinning::TooMany) => self.say(id, &too_many_pins(), SORRY, false),
            None => {} // its row says why
        }
    }

    fn start_pin(&self, id: i64) -> Option<Pinning> {
        let on = self.get(id).filter(|on| self.can_pin(on))?;
        let what = if on.what == What::Picture && is_own(&on.pin) {
            let (path, details) = (on.value.into(), on.pin);
            ToPin::Kept(Fed { id: Some(id), name: on.name, words: on.words, path, details })
        } else {
            // The end of a file's name says nothing about what is on the screen.
            let name = if on.what == What::File { parts(Path::new(&on.value)).0 } else { on.name.clone() };
            if on.what == What::Text || has_words(&on) {
                let text = self.words(&on)?;
                ToPin::Text { on, name, text }
            } else {
                ToPin::File { on, name }
            }
        };
        Some(self.computer.pin(what))
    }

    /// It's on the screen now, or it couldn't be opened and the row says why.
    pub fn pinned(&self, id: i64, why: Option<Why>) {
        let waits = self.note.borrow().as_ref().is_some_and(|note| note.id == id && note.good);
        match why {
            Some(why) => self.say(id, why.in_short(), SORRY, false),
            None if waits => {
                self.note.take();
                if self.ui().get_mode() == Mode::Shelf {
                    self.ui().invoke_fold();
                }
            }
            None => {}
        }
    }

    /// There's something to show: a pin, a picture, a PDF or a text.
    fn can_pin(&self, on: &Shelved) -> bool {
        let shows = |kind: Kind| kind.is_picture() || kind == Kind::Pdf;
        match on.what {
            What::Text | What::Picture => true,
            What::Link => false,
            What::File => has_words(on) || Kind::of(&on.value).is_some_and(shows),
        }
    }

    /// The mouse pulls it out of the panel, to another app. It stays on the shelf, too.
    fn pull(&self, id: i64) {
        // A file that isn't there anymore says so on its row.
        if let Some(on) = self.get(id) {
            self.computer.pull(load(on));
        }
    }

    /// Copies the text in it, and not the file or the picture.
    fn copy_words(&self, id: i64) {
        let Some(on) = self.get(id) else { return };
        if self.words(&on).is_some_and(|text| self.computer.copy(&text)) {
            self.copied(id, true);
        }
    }

    fn copied(&self, id: i64, words: bool) {
        self.copied.set(id);
        self.copied_words.set(words);
        self.refresh();
        self.ui().set_aside(true);
        self.later(COPIED, move |shelf| {
            if shelf.copied.get() == id && !close(&shelf.ui(), Mode::Shelf) {
                shelf.copied.set(0);
                shelf.refresh();
            }
        });
    }

    /// The text itself, the one that was kept with a picture, or what is in a text file. If there's none,
    /// the row says why.
    fn words(&self, on: &Shelved) -> Option<String> {
        match on.what {
            What::Text => return Some(on.value.clone()),
            What::Picture => return Some(on.words.clone()),
            _ => {}
        }
        let why = match self.computer.text_in(Path::new(&on.value)) {
            Ok(text) if text.trim().is_empty() => "No text in it",
            Ok(text) => return Some(text),
            Err(why) => why,
        };
        self.say(on.id, why, SORRY, false);
        None
    }

    /// A snap and a text open right here. Everything else opens in its own app.
    fn open(&self, id: i64) {
        let Some(on) = self.get(id) else { return };
        let on_text = self.on_text.replace(0) == id;
        let looks = self.viewer.shelved((on.what == What::Picture).then(|| about(&on)));
        match on.what {
            _ if looks => return self.show(on, !on_text),
            What::Text => return self.show(on, false),
            What::File if has_words(&on) => return self.show(on, false),
            What::Picture if !on.words.is_empty() => return self.show(on, false),
            What::File | What::Picture => self.computer.open(Path::new(&on.value)),
            What::Link => self.computer.open_link(&on.value),
        }
        self.say(id, "Opening", OPENING, true);
    }

    // The screen with a snap or a text

    /// A snap shows its picture first, and its text is one click away. A text can be changed and copied, or become
    /// a snippet.
    fn show(&self, on: Shelved, looks: bool) {
        let Some(text) = self.words(&on) else { return };
        let ui = self.ui();
        let screen = Screen::get(&ui);
        screen.set_looks(looks);
        screen.set_both(on.what == What::Picture && !text.is_empty());
        screen.set_picture_copied(false);
        screen.set_can_pin(self.can_pin(&on));
        screen.set_sorry("".into());
        screen.set_text_of(match on.what {
            What::File => Kept::File,
            What::Picture => Kept::Picture,
            _ => Kept::Text,
        });
        screen.set_text_name(own_name(&on).into());
        screen.set_text(text.as_str().into());
        screen.set_text_copied(false);
        *self.open.borrow_mut() = Some(on);
        ui.invoke_open_text();
    }

    /// The picture of the snap that is open, or its text.
    fn look(&self, picture: bool) {
        let ui = self.ui();
        Screen::get(&ui).set_looks(picture);
        ui.invoke_open_text();
    }

    /// The picture of the snap that is open can't be read. Its text is still good, or its own app may know more.
    pub fn no_picture(&self) {
        let Some(id) = self.open.borrow().as_ref().map(|on| on.id) else { return };
        self.viewer.shelved(None);
        if Screen::get(&self.ui()).get_both() {
            return self.look(false);
        }
        self.close_text();
        if let Some(on) = self.get(id) {
            self.computer.open(Path::new(&on.value));
            self.say(id, "Opening", OPENING, true);
        }
    }

    /// Saves the text that is open, if it was changed. With nothing in it, the old one stays.
    fn save_change(&self) {
        let Some(before) = self.open.borrow().clone() else { return };
        let text = Screen::get(&self.ui()).get_text();
        let old = if before.what == What::Text { &before.value } else { &before.words };
        if before.what == What::File || text.trim().is_empty() || text == old.as_str() {
            return;
        }
        let new = with_text(&before, &text);
        if self.saved(self.store.change_shelved(&new)).is_some() {
            self.can_undo(before);
            *self.open.borrow_mut() = Some(new);
        }
    }

    /// Another page opens in front of it for a moment. What was changed in the text is saved.
    pub fn leave_text(&self) -> Option<i64> {
        self.save_change();
        let id = self.open.take()?.id;
        self.on_text.set(if Screen::get(&self.ui()).get_looks() { 0 } else { id });
        Some(id)
    }

    /// Back from the calendar, to the snap that was open there, or to the list.
    pub fn back_to(&self, open: Option<i64>) {
        if let Some(id) = open {
            self.open(id);
        }
        if self.ui().get_mode() != Mode::Text {
            self.close_text();
        }
    }

    /// A name for a snippet or a file, and the text.
    pub fn opened_text(&self) -> (String, String) {
        self.save_change();
        let name = match self.open.borrow().as_ref() {
            Some(on) if on.what == What::File => parts(Path::new(&on.value)).0,
            on => on.map(own_name).unwrap_or_default().into(),
        };
        (name, Screen::get(&self.ui()).get_text().into())
    }

    /// Makes a TXT file of it, and says where that is.
    pub fn save_text(&self, folder: &Path) -> Option<PathBuf> {
        let (name, text) = self.opened_text();
        let name = files::from_text(&name).or_else(|| files::from_text(&in_short(&text)));
        let name = name.unwrap_or("Text".into());
        self.computer.save_text(&name, "txt", &text, folder)
    }

    /// Makes a PNG file of the snap that is open, and says where that is.
    pub fn save_picture(&self, folder: &Path) -> Option<PathBuf> {
        self.save_change();
        let on = self.open.borrow().clone()?;
        let name = files::from_text(&on.name).unwrap_or("Screenshot".into());
        self.computer.save_picture_in(Some(Path::new(&on.value)), &name, folder)
    }

    fn copy_text(&self) {
        self.save_change();
        if self.computer.copy(&Screen::get(&self.ui()).get_text()) {
            self.open_copied(|screen, copied| screen.set_text_copied(copied));
        }
    }

    /// The picture itself, for a chat or a document.
    fn copy_picture(&self) {
        self.save_change();
        let path = self.open.borrow().as_ref().map(|on| PathBuf::from(&on.value));
        if path.is_some_and(|path| self.computer.copy_picture(&path)) {
            self.open_copied(|screen, copied| screen.set_picture_copied(copied));
        }
    }

    fn open_copied(&self, say: fn(&Screen, bool)) {
        let ui = self.ui();
        say(&Screen::get(&ui), true);
        ui.set_aside(true);
        self.later(COPIED, move |shelf| {
            let ui = shelf.ui();
            if !close(&ui, Mode::Text) {
                say(&Screen::get(&ui), false);
            }
        });
    }

    /// The same as Pin on its row.
    fn pin_open(&self) {
        self.save_change();
        let Some(id) = self.open.borrow().as_ref().map(|on| on.id) else { return };
        match self.start_pin(id) {
            Some(Pinning::Shows) => self.ui().invoke_fold(),
            Some(Pinning::TooMany) => self.viewer.sorry(&too_many_pins()),
            Some(Pinning::Opens) => {
                self.close_text();
                self.say(id, "Opening", PINNING, true);
            }
            None => self.close_text(), // its row says why
        }
    }

    /// With the app that the user has for it.
    fn open_file(&self) {
        self.save_change();
        if let Some(on) = self.open.borrow().as_ref() {
            self.computer.open(Path::new(&on.value));
        }
        self.ui().invoke_fold();
    }

    pub fn close_text(&self) {
        self.save_change();
        self.open.take();
        self.refresh();
        self.ui().invoke_open_shelf();
    }

    /// The green button: keep it, let it clear again, or undo what was just done.
    fn keep(&self, id: i64) {
        let Some(Some(on)) = self.saved(self.store.on_shelf(id)) else { return self.refresh() };
        let changed = self.changed.borrow().as_ref().is_some_and(|(_, before)| before.id == id);
        if on.gone {
            self.leaving.borrow_mut().retain(|(_, other)| *other != id);
            self.saved(self.store.take_off(id, false));
        } else if changed {
            return self.undo_change(&on);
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
                match files::tidy(&typed) {
                    None => return self.say(id, files::why_not(&typed), SORRY, false),
                    Some(new) if new == name => {}
                    Some(new) => self.move_file(&on, &old.with_file_name(format!("{new}{ending}")), true),
                }
            } else {
                let new = Shelved { name: in_short(&typed), ..on.clone() };
                if new.name.is_empty() {
                    return self.say(id, files::why_not(&typed), SORRY, false);
                }
                if new.name != on.name && self.saved(self.store.change_shelved(&new)).is_some() {
                    self.can_undo(on);
                }
            }
        }
        self.refresh();
    }

    /// If Windows doesn't want it, nothing changes and the row says why.
    fn move_file(&self, on: &Shelved, new: &Path, undo: bool) {
        if let Err(why) = self.computer.rename(Path::new(&on.value), new) {
            return self.say(on.id, why, SORRY, false);
        }
        let moved = Shelved { name: shown(on.what, new), value: place(new), ..on.clone() };
        self.saved(self.store.change_shelved(&moved));
        if on.what == What::File {
            self.saved(self.store.file_moved(&on.value, &moved.value)); // reminders about it, too
        }
        if undo {
            self.can_undo(on.clone());
        }
    }

    /// It has another name or text. This is how it was before.
    fn can_undo(&self, before: Shelved) {
        let number = self.next_number();
        *self.changed.borrow_mut() = Some((number, before));
        self.note.take();
        self.later(UNDO_CHANGE, move |shelf| {
            if shelf.changed.borrow().as_ref().is_some_and(|(other, _)| *other == number) {
                shelf.changed.take();
                shelf.refresh();
            }
        });
    }

    fn undo_change(&self, on: &Shelved) {
        if let Some((_, before)) = self.changed.take() {
            if is_file(on) && before.value != on.value {
                self.move_file(on, Path::new(&before.value), false);
            } else {
                self.saved(self.store.change_shelved(&before));
            }
        }
        self.refresh();
    }

    // Closing

    /// Escape. False if it has nothing to do here, so TaDock closes.
    pub fn escape(&self) -> bool {
        let ui = self.ui();
        if ui.get_mode() == Mode::Text {
            self.close_text();
            return true;
        }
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
        self.on_text.set(0);
        self.note.take();
        self.save_change();
        self.open.take();
    }
}
