//! What the examples that draw pictures need: a computer that is only pretended, and a clock that only
//! moves when we say so.

use crate::pinned::{Pinning, Pixels, ToPin};
use crate::reminders::{Desk, Pictures, Wish};
use crate::shelf::Load;
use crate::{convert, reminders};
use slint::PlatformError;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::{rc::Rc, time::Duration};
use tadock_core::convert::{Kind, Way};
use tadock_core::resize::resize;
use tadock_core::snap::Piece;
use tadock_core::sound::{self, Listener, Own, Part};
use tadock_core::zone::{MANILA, Zone};
use tadock_core::{Keys, Moment, Sound};

thread_local!(static CLOCK: Cell<u64> = const { Cell::new(0) });
thread_local!(static FULL: Cell<bool> = const { Cell::new(false) });
thread_local!(static VIEW: Cell<Option<Rc<MinimalSoftwareWindow>>> = const { Cell::new(None) });
// The pictures of reminders that the screens wait for, and how large they are.
thread_local!(static WANTED: RefCell<Vec<(u32, (u32, u32))>> = const { RefCell::new(Vec::new()) });
thread_local!(static SNAP: RefCell<Option<Pixels>> = const { RefCell::new(None) });

pub struct Paper;
impl Platform for Paper {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let view = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        VIEW.set(Some(view.clone()));
        Ok(view)
    }
    // The clock only moves when we say so, which lets us stop halfway through an animation.
    fn duration_since_start(&self) -> Duration {
        Duration::from_millis(CLOCK.get())
    }
}

/// The window of the screen that was made last.
pub fn newest_view() -> Rc<MinimalSoftwareWindow> {
    VIEW.take().unwrap()
}

/// Lets some time go by, in steps as short as on a real screen.
pub fn pass(ms: u64) {
    let end = CLOCK.get() + ms;
    while CLOCK.get() < end {
        CLOCK.set((CLOCK.get() + 16).min(end));
        slint::platform::update_timers_and_animations();
    }
}

/// From now on there are too many pins, or not anymore.
#[allow(dead_code)]
pub fn too_many_pins(full: bool) {
    FULL.set(full);
}

/// Every reminder with a picture has this one from now on. None: they're all gone.
#[allow(dead_code)]
pub fn snap_is(picture: Option<Pixels>) {
    SNAP.replace(picture);
}

/// The pictures that the screens wait for.
#[allow(dead_code)]
pub fn pictures_come(desk: &Desk) {
    for (number, (w, h)) in WANTED.take() {
        let picture = SNAP.with_borrow(|snap| {
            let old = snap.as_ref()?;
            let from = (old.width() as usize, old.height() as usize);
            let mut new = Pixels::new(w, h);
            new.make_mut_bytes().copy_from_slice(&resize(old.as_bytes(), from, (w as usize, h as usize)));
            Some(new)
        });
        desk.drawn(number, picture);
    }
}

/// What is in every text file here.
const NOTES: &str = "Site visit, Dec 22\n\nMeet at the front gate at 8. Bring an ID and the list of rooms. The guard \
    keeps the keys until we're back.\n\nRooms: 201, 204 and the storage room beside the stairs.";

/// A computer with its own time, light or dark, and with something on its clipboard.
pub struct Pretend {
    pub time: Rc<Cell<Moment>>,
    pub clipboard: &'static str,
    pub dark: bool,
}
impl reminders::Computer for Pretend {
    fn now(&self) -> Moment {
        self.time.get()
    }
    fn zone(&self) -> Zone {
        Zone { name: MANILA.0.into(), ahead: 480, summer: None, here: Some(MANILA.1) }
    }
    fn sound(&self, sound: Sound, volume: u32) {
        println!("(sound) {sound:?}, {volume}%");
    }
    fn copy(&self, text: &str) -> bool {
        println!("(copied) {text}");
        true
    }
    fn clipboard(&self) -> Option<String> {
        Some(self.clipboard.into())
    }
    fn start_with_windows(&self, _on: bool) {}
    fn shortcut(&self, _which: i32, _keys: Option<Keys>) -> bool {
        true
    }
    fn dark(&self) -> bool {
        self.dark
    }
    fn trouble(&self, why: &str) {
        panic!("{why}");
    }
    fn idle(&self) -> Duration {
        Duration::ZERO
    }
    fn pin_again(&self) {}
    fn pin(&self, what: ToPin) -> Pinning {
        match what {
            _ if FULL.get() => Pinning::TooMany,
            ToPin::File { .. } => Pinning::Opens,
            _ => Pinning::Shows,
        }
    }
    fn choose(&self, _wish: Wish) {}
    fn cut_sound(&self, _file: &Path, _part: Part) {}
    fn has(&self, _way: Way) -> bool {
        true
    }
    fn convert(&self, _number: u32, _files: &[PathBuf], _to: Kind, _wait: u32, _folder: Option<&Path>) {}
    fn stop_converting(&self) {}
    fn open(&self, _path: &Path) {}
    fn has_app_for(&self, _ending: &str) -> bool {
        true
    }
    fn rename(&self, _old: &Path, _new: &Path) -> Result<(), &'static str> {
        Ok(())
    }
    fn open_link(&self, _address: &str) {}
    fn copy_file(&self, _path: &Path) -> bool {
        true
    }
    fn copy_picture(&self, _path: &Path) -> bool {
        true
    }
    fn there(&self, path: &Path) -> bool {
        // The picture of a reminder is there for as long as there's one to show.
        let shows = SNAP.with_borrow(Option::is_some) || !path.starts_with("reminders");
        shows && !path.ends_with("Old invoice.pdf")
    }
    fn is_folder(&self, path: &Path) -> bool {
        path.extension().is_none()
    }
    fn size(&self, _path: &Path) -> u64 {
        0
    }
    fn age(&self, _path: &Path) -> Option<i64> {
        None
    }
    fn save_snap(&self, name: &str) -> Option<PathBuf> {
        Some(format!("{name}.png").into())
    }
    fn keep_snap(&self, name: &str) -> Result<PathBuf, &'static str> {
        Ok(format!("reminders/{name}.png").into())
    }
    fn keep_copy(&self, path: &Path, _name: &str) -> Result<PathBuf, &'static str> {
        Ok(path.into())
    }
    fn picture_size(&self, _file: Option<&Path>) -> Option<(u32, u32)> {
        SNAP.with_borrow(|snap| snap.as_ref().map(|snap| (snap.width(), snap.height())))
    }
    fn draw_picture(&self, number: u32, _file: Option<&Path>, size: (u32, u32)) {
        WANTED.with_borrow_mut(|wanted| wanted.push((number, size)));
    }
    fn save_picture_in(&self, _from: Option<&Path>, name: &str, folder: &Path) -> Option<PathBuf> {
        Some(folder.join(format!("{name}.png")))
    }
    fn save_picture(&self, name: &str, _bytes: &[u8]) -> Option<PathBuf> {
        Some(name.into())
    }
    fn text_in(&self, _path: &Path) -> Result<String, &'static str> {
        Ok(NOTES.into())
    }
    fn downloads(&self) -> Option<PathBuf> {
        Some(r"C:\Users\Pau\Downloads".into())
    }
    fn save_text(&self, name: &str, ending: &str, _text: &str, folder: &Path) -> Option<PathBuf> {
        Some(folder.join(format!("{name}.{ending}")))
    }
    fn pull(&self, _load: Load) {}
    fn hide_from_sharing(&self, _on: bool) -> bool {
        true
    }
    fn clean_up(&self, _folder: Pictures, _except: &[PathBuf]) {}
}

/// Lines the way they are read from a screenshot.
pub fn words(lines: &[&str]) -> Vec<Vec<Piece>> {
    let place = |(i, line): (usize, &&str)| {
        let (y, w) = (i as f32 * 20.0, line.len() as f32 * 8.0);
        vec![Piece { text: line.to_string(), x: 0.0, y, w, h: 16.0 }]
    };
    lines.iter().enumerate().map(place).collect()
}

/// A file that was just made.
pub fn made(name: &str, count: usize) -> convert::News {
    convert::News::Made { path: name.into(), count, beside: true }
}

/// A ringtone of half a minute, for the drawing of a sound.
pub fn ringtone() -> Own {
    let wav = Sound::Chime.wav().unwrap_or_default();
    let (form, chime) = sound::open(&wav).expect("the chime is a sound");
    let mut listener = Listener::new(form).expect("the chime is a sound");
    for i in 0..20 {
        // Twice, and then a pause.
        listener.hear(&chime[..form.place(if i % 4 == 3 { 700 } else { 1_100 })]);
        listener.hear(&vec![0; form.place(if i % 2 == 1 { 900 } else { 90 })]);
    }
    listener.done().expect("the chime is a sound")
}
