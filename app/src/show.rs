//! Opens a picture or a PDF for a pin, in a second copy of TaDock. That copy keeps the file open while someone
//! turns its pages, and closes a little later. So TaDock itself only needs the memory of the page that shows.

use crate::book::Shown;
use crate::convert::Why;
use crate::pages::Pages;
use crate::photos::Tools;
use crate::pinned::Pixels;
use crate::window::our_window;
use crate::workshop::{Failed, first_picture, load, second_copy, send};
use slint::{Timer, TimerMode};
use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader, Write, stdin, stdout};
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Stdio, exit};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;
use tadock_core::convert::Kind;
use tadock_core::resize::resize;
use windows_sys::Win32::UI::WindowsAndMessaging::WM_APP;

/// What the second copy is started with.
pub const SHOW: &str = "--show";
/// Sent to TaDock's window when a page is here, with the number of the `Shower`. It comes with an `Answer`.
pub const SHOWN: u32 = WM_APP + 14;
/// The second copy closes this long after the last page, or right away if there are no others.
const PATIENCE: Duration = Duration::from_secs(10);
/// And if one page takes longer than this, it never comes.
const LONGEST: Duration = Duration::from_secs(60);
/// No page gets more pixels than this. That's sharp enough for a small part of it that fills the screen.
const MOST: f32 = 8e6;

/// A page, or why it didn't work. The number says which question this is about.
pub struct Answer {
    pub number: u32,
    pub page: Result<Shown, Why>,
}

// In TaDock itself

/// The pages of one file.
pub struct Shower {
    pub number: u32,
    /// The last question.
    asked: Cell<u32>,
    helper: Rc<RefCell<Option<Helper>>>,
    rest: Timer,
}

/// The second copy. It closes when this is dropped.
struct Helper {
    way_in: ChildStdin,
    /// The last question it got. The thread that waits for its answers knows that, too.
    asked: Arc<AtomicU32>,
}

impl Helper {
    /// False if it closed meanwhile.
    fn ask(&mut self, number: u32, line: &str) -> bool {
        let before = self.asked.swap(number, Ordering::Relaxed);
        let there = self.way_in.write_all(line.as_bytes()).is_ok();
        if !there {
            self.asked.store(before, Ordering::Relaxed);
        }
        there
    }
}

thread_local!(static LAST: Cell<u32> = const { Cell::new(0) });

impl Shower {
    pub fn new() -> Shower {
        let number = LAST.get() + 1;
        LAST.set(number);
        Shower { number, asked: Cell::default(), helper: Rc::default(), rest: Timer::default() }
    }

    /// Asks for a page, as large as possible inside of this. The answer comes as `SHOWN`, with the number that
    /// this returns. `file` says where the file is now, if it has to be opened again.
    pub fn ask(&self, page: usize, (w, h): (f32, f32), file: impl FnOnce() -> PathBuf) -> u32 {
        let number = self.asked.get() + 1;
        self.asked.set(number);
        let line = format!("{number} {page} {} {}\n", w.round(), h.round());
        let tell = || self.helper.borrow_mut().as_mut().is_some_and(|helper| helper.ask(number, &line));
        if !tell() && !(self.start(&file()).is_ok() && tell()) {
            send(our_window() as usize, SHOWN, self.number, Answer { number, page: Err(Why::Other) });
        }
        let helper = self.helper.clone();
        self.rest.start(TimerMode::SingleShot, PATIENCE, move || _ = helper.take());
        number
    }

    /// Nobody will turn to another page, so the second copy can close now.
    pub fn done(&self) {
        self.rest.stop();
        self.helper.take();
    }

    fn start(&self, file: &Path) -> std::io::Result<()> {
        let mut helper = second_copy(SHOW)?.arg(file).stdin(Stdio::piped()).spawn()?;
        let asked = Arc::<AtomicU32>::default();
        *self.helper.borrow_mut() = helper.stdin.take().map(|way_in| Helper { way_in, asked: asked.clone() });
        let (window, to) = (our_window() as usize, self.number);
        let out = helper.stdout.take();
        std::thread::spawn(move || {
            let mut out = BufReader::new(out.into_iter().next().expect("it was asked for"));
            let mut answered = 0;
            while let Some(answer) = read_answer(&mut out) {
                answered = answer.number;
                send(window, SHOWN, to, answer);
            }
            let _ = helper.wait();
            // It closed without a word, so this file was too much for it.
            let number = asked.load(Ordering::Relaxed);
            if number > answered {
                send(window, SHOWN, to, Answer { number, page: Err(Why::Damaged) });
            }
        });
        Ok(())
    }
}

/// "3 page 0 of 5, 820 1160 794 1123 more", and then the pixels. Or "3 failed locked".
fn read_answer(out: &mut impl BufRead) -> Option<Answer> {
    let mut line = String::new();
    out.read_line(&mut line).ok()?;
    let words: Vec<&str> = line.split_whitespace().collect();
    let number = words.first()?.parse().ok()?;
    if *words.get(1)? == "failed" {
        return Some(Answer { number, page: Err(Why::from_code(words.get(2)?)) });
    }
    let [_, at, count, w, h, own_w, own_h, more] = words[..] else { return None };
    let (w, h) = (w.parse().ok()?, h.parse().ok()?);
    let mut picture = Pixels::new(w, h);
    out.read_exact(picture.make_mut_bytes()).ok()?;
    let own = (own_w.parse().ok()?, own_h.parse().ok()?);
    let page = Shown { at: at.parse().ok()?, count: count.parse().ok()?, picture, own, most: more == "most" };
    Some(Answer { number, page: Ok(page) })
}

// In the second copy

/// What is in the file. A picture is here already, and a PDF draws its pages when someone asks.
enum Opened {
    Picture { size: (usize, usize), pixels: Vec<u8> },
    Pages(Pages),
}

impl Opened {
    fn open(file: &Path) -> Result<Opened, Failed> {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let bytes = load(file)?;
        if Kind::of(&name) == Some(Kind::Pdf) {
            return Pages::open(&bytes).map(Opened::Pages);
        }
        let picture = first_picture(&bytes, &Tools::new()?)?.solid();
        let pixels = picture.pixels.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
        Ok(Opened::Picture { size: (picture.w, picture.h), pixels })
    }

    /// One page, or the last one if there aren't that many.
    fn page(&self, page: usize, room: (f32, f32)) -> Result<Shown, Failed> {
        let inside = |(w, h): (f32, f32)| (room.0 / w).min(room.1 / h).min((MOST / (w * h)).sqrt());
        match self {
            Opened::Picture { size, pixels } => {
                let own = (size.0 as f32, size.1 as f32);
                let zoom = inside(own).min(1.0);
                let new = |side: f32| (side * zoom).round().max(1.0) as usize;
                let (w, h) = (new(own.0), new(own.1));
                let mut picture = Pixels::new(w as u32, h as u32);
                if (w, h) == *size {
                    picture.make_mut_bytes().copy_from_slice(pixels);
                } else {
                    picture.make_mut_bytes().copy_from_slice(&resize(pixels, *size, (w, h)));
                }
                let most = zoom >= 1.0 || w * h >= (MOST * 0.98) as usize;
                Ok(Shown { at: 0, count: 1, picture, own, most })
            }
            Opened::Pages(pages) => {
                let broken = |why: windows::core::Error| (Why::Damaged, why.message());
                let count = pages.count().map_err(broken)?;
                let at = page.min(count.checked_sub(1).ok_or((Why::Empty, String::new()))?);
                let own = pages.size(at).map_err(broken)?;
                let zoom = inside(own);
                let picture = pages.pixels(at, own.0 * zoom).map_err(broken)?;
                let most = picture.width() * picture.height() >= (MOST * 0.98) as u32;
                Ok(Shown { at, count, picture, own, most })
            }
        }
    }
}

/// `TaDock.exe --show C:\Report.pdf`: every line that comes in is a question, like "3 0 820 1160": number 3, the
/// first page, and as large as possible inside of 820 x 1160 pixels.
pub fn serve() {
    let Some(file) = std::env::args_os().nth(2).map(PathBuf::from) else { exit(2) };
    let (ask, asked) = channel();
    std::thread::spawn(move || {
        for line in stdin().lines().map_while(Result::ok) {
            let _ = ask.send(line);
        }
    });
    let (busy, done) = channel::<bool>();
    std::thread::spawn(move || {
        let mut works = false;
        loop {
            match done.recv_timeout(if works { LONGEST } else { Duration::MAX }) {
                Ok(now) => works = now,
                Err(RecvTimeoutError::Timeout) => exit(1),
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
    let mut opened = None;
    while let Ok(mut line) = asked.recv() {
        // When someone clicks fast, only the last page counts.
        while let Ok(newer) = asked.try_recv() {
            line = newer;
        }
        let words: Vec<usize> = line.split(' ').map_while(|word| word.trim().parse().ok()).collect();
        let [number, page, w, h] = words[..] else { continue };
        let _ = busy.send(true);
        let opened = opened.get_or_insert_with(|| Opened::open(&file));
        let answer = match opened {
            Ok(opened) => opened.page(page, (w.max(1) as f32, h.max(1) as f32)).map_err(|why| why.0),
            Err(why) => Err(why.0),
        };
        let _ = busy.send(false);
        let mut out = stdout().lock();
        let sent = match answer {
            Ok(Shown { at, count, picture, own, most }) => {
                let more = if most { "most" } else { "more" };
                let (w, h) = (picture.width(), picture.height());
                writeln!(out, "{number} {at} {count} {w} {h} {} {} {more}", own.0, own.1)
                    .and_then(|()| out.write_all(picture.as_bytes()))
            }
            Err(why) => writeln!(out, "{number} failed {}", why.code()),
        };
        if sent.and_then(|()| out.flush()).is_err() {
            return; // the pin is gone
        }
    }
}
