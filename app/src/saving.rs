//! Where new files are saved: next to the original, in the user's Downloads, or in a folder they picked.
//! It's asked in one place, and used for every converted file and every saved text.

use crate::convert::name;
use crate::reminders::{Computer, Wish, on};
use crate::{Folder, Mode, Saving as Screen, TaDock};
use slint::{ComponentHandle, Global, ModelRc, VecModel};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use tadock_core::store::Store;

/// The folders that were picked last stay in the list, so nobody has to look for them again.
const MOST: usize = 3;
const BESIDE: &str = "beside";
const DOWNLOADS: &str = "downloads";

#[derive(Clone, PartialEq, Debug)]
enum Spot {
    /// Next to the original. A text has none, so it goes to Downloads.
    Beside,
    Downloads,
    Folder(PathBuf),
}

impl Spot {
    /// How it's saved.
    fn word(&self) -> String {
        match self {
            Spot::Beside => BESIDE.into(),
            Spot::Downloads => DOWNLOADS.into(),
            Spot::Folder(path) => path.to_string_lossy().into_owned(),
        }
    }
}

pub struct Saving {
    me: Weak<Saving>,
    ui: slint::Weak<TaDock>,
    store: Rc<Store>,
    computer: Rc<dyn Computer>,
    /// The screen that this was opened from.
    from: Cell<Mode>,
}

impl Saving {
    pub fn new(ui: &TaDock, store: Rc<Store>, computer: Rc<dyn Computer>) -> Rc<Saving> {
        let saving = Rc::new_cyclic(|me| Saving {
            me: me.clone(),
            ui: ui.as_weak(),
            store,
            computer,
            from: Cell::new(Mode::Settings),
        });
        on!(saving, ui.global::<Screen>(),
            on_open => |me| me.open();
            on_pick => |me, i| me.pick(i as usize);
            on_choose => |me| me.choose();
            on_back => |me| me.back();
        );
        saving.show();
        saving
    }

    fn ui(&self) -> TaDock {
        self.ui.upgrade().expect("the window is gone")
    }

    fn read(&self, name: &str) -> String {
        self.store.setting(name).ok().flatten().unwrap_or_default()
    }

    fn save(&self, name: &str, value: &str) {
        if let Err(why) = self.store.set(name, value) {
            self.computer.trouble(&why.to_string());
        }
    }

    fn picked(&self) -> Spot {
        match self.read("save in").as_str() {
            "" | BESIDE => Spot::Beside,
            DOWNLOADS => Spot::Downloads,
            path => Spot::Folder(path.into()),
        }
    }

    /// The folders that were picked last, the newest first.
    fn folders(&self) -> Vec<PathBuf> {
        self.read("folders").lines().map(PathBuf::from).collect()
    }

    fn spots(&self) -> Vec<Spot> {
        let folders = self.folders().into_iter().map(Spot::Folder);
        [Spot::Beside, Spot::Downloads].into_iter().chain(folders).collect()
    }

    /// Where a converted file goes. None is next to the original.
    pub fn folder(&self) -> Option<PathBuf> {
        match self.picked() {
            Spot::Beside => None,
            Spot::Downloads => self.computer.downloads(),
            Spot::Folder(path) => Some(path),
        }
    }

    /// Where a text goes. It has no original.
    pub fn folder_for_text(&self) -> Option<PathBuf> {
        self.folder().or_else(|| self.computer.downloads())
    }

    // The page

    fn show(&self) {
        let ui = self.ui();
        let picked = self.picked();
        let place = |spot: Spot| {
            let (name, line) = match &spot {
                Spot::Beside => ("Same folder".into(), "Next to the original".into()),
                Spot::Downloads => {
                    let path = self.computer.downloads();
                    let line = path.map_or("It can’t be found".into(), |path| path.display().to_string());
                    ("Downloads".into(), line)
                }
                Spot::Folder(path) if self.computer.there(path) => (name(path), path.display().to_string()),
                Spot::Folder(path) => (name(path), "It isn’t there right now".into()),
            };
            Folder { name: name.into(), line: line.into(), picked: spot == picked }
        };
        let places: Vec<Folder> = self.spots().into_iter().map(place).collect();
        let screen = Screen::get(&ui);
        let line = places.iter().find(|place| place.picked).map(|place| place.name.clone());
        screen.set_picked(line.unwrap_or_default());
        screen.set_folders(ModelRc::new(VecModel::from(places)));
    }

    fn open(&self) {
        let ui = self.ui();
        self.from.set(ui.get_mode());
        self.show();
        ui.invoke_open_saving();
    }

    /// Goes back to where it was asked, because there's nothing more to do here.
    fn pick(&self, i: usize) {
        if let Some(spot) = self.spots().get(i) {
            self.save("save in", &spot.word());
        }
        self.show();
        self.back();
    }

    pub fn back(&self) {
        let ui = self.ui();
        match self.from.get() {
            Mode::Convert => ui.invoke_open_convert(),
            _ => ui.set_mode(Mode::Settings),
        }
    }

    /// The panel folds, so it's never in front of the window to pick a folder.
    fn choose(&self) {
        self.computer.choose(Wish::Folder);
        self.ui().invoke_fold();
    }

    /// The user picked this folder. None if they changed their mind.
    pub fn chosen(&self, folder: Option<&Path>) {
        // Downloads stays Downloads, also when the user moves it to another disk.
        if folder.is_some() && folder == self.computer.downloads().as_deref() {
            self.save("save in", DOWNLOADS);
        } else if let Some(folder) = folder {
            let mut folders = self.folders();
            folders.retain(|other| other != folder);
            folders.insert(0, folder.into());
            folders.truncate(MOST);
            let lines: Vec<String> = folders.iter().map(|path| path.to_string_lossy().into_owned()).collect();
            self.save("folders", &lines.join("\n"));
            self.save("save in", &Spot::Folder(folder.into()).word());
        }
        self.show();
        let ui = self.ui();
        // If something else is going on by now, it's saved, but it doesn't get in the way.
        if ui.get_small() {
            match folder {
                Some(_) => self.back(),
                None => ui.invoke_open_saving(),
            }
        }
    }
}
