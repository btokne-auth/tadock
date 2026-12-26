//! What the examples that draw pictures need: a computer that is only pretended, and a clock that only
//! moves when we say so.

use crate::pinned::{Pinning, ToPin};
use crate::reminders::Wish;
use crate::shelf::Load;
use crate::{convert, reminders};
use slint::PlatformError;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use std::path::{Path, PathBuf};
use std::{cell::Cell, rc::Rc, time::Duration};
use tadock_core::convert::{Kind, Way};
use tadock_core::snap::Piece;
use tadock_core::sound::{self, Listener, Own, Part};
use tadock_core::{Keys, Moment, Sound};

thread_local!(static CLOCK: Cell<u64> = const { Cell::new(0) });
thread_local!(static FULL: Cell<bool> = const { Cell::new(false) });
thread_local!(static VIEW: Cell<Option<Rc<MinimalSoftwareWindow>>> = const { Cell::new(None) });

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
    fn rename(&self, _old: &Path, _new: &Path) -> Result<(), &'static str> {
        Ok(())
    }
    fn open_link(&self, _address: &str) {}
    fn copy_file(&self, _path: &Path) -> bool {
        true
    }
    fn there(&self, path: &Path) -> bool {
        !path.ends_with("Old invoice.pdf")
    }
    fn is_folder(&self, path: &Path) -> bool {
        path.extension().is_none()
    }
    fn size(&self, _path: &Path) -> u64 {
        0
    }
    fn save_snap(&self, name: &str) -> Option<PathBuf> {
        Some(format!("{name}.png").into())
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
    fn save_text(&self, name: &str, _text: &str, folder: &Path) -> Option<PathBuf> {
        Some(folder.join(format!("{name}.txt")))
    }
    fn pull(&self, _load: Load) {}
    fn hide_from_sharing(&self, _on: bool) -> bool {
        true
    }
    fn clean_up(&self, _except: &[PathBuf]) {}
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
