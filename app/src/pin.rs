//! A snap, or a picture, a PDF or a text from the shelf, that stays on top of other windows until someone unpins it.
//!
//! Drag it to move it, and drag a side or a corner to resize it. It can be cropped and drawn on in any colour, it
//! has a name, and it can be small at the side of the screen. Dropped on the cat, it goes on the shelf. It only
//! takes the keyboard while someone crops it, draws on it or types its name. Nothing of that changes a file.

use crate::book::{Book, Shown, first_width};
use crate::clipboard::{copy, copy_picture};
use crate::computer::{
    Laptop, or_sorry, pictures_folder, read_pixels, read_snap, save_pixels, save_pixels_in, say_sorry,
    shot_pixels, wide,
};
use crate::convert::Why;
use crate::keyboard::{Keyboard, held};
use crate::note::Note;
use crate::picture::Picture;
use crate::pinned::{Fed, Feed, Pinning, Pixels, Reminded, Sheet, ToPin, inks, offer, tidy_name};
use crate::reader::Shot;
use crate::reminders::{Computer as _, Pictures};
use crate::show::{Answer, Shower};
use crate::turned::turned;
use crate::window::{
    WM_MOUSELEAVE, carried, carry, folder_for_new, follow_sharing, keep_pens, last_shot, mouse, newest_view,
    no_fading, on_shelf, panel, pens, saved_where, say_when_it_leaves, set_pen,
};
use crate::{Cat, Look, PenColours, PinList, PinMode, Pinned, Turned};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{PointerEventButton, WindowAdapter, WindowEvent};
use slint::{
    ComponentHandle, Global, Image, LogicalPosition, ModelRc, PhysicalSize, SharedString, Timer, VecModel,
};
use std::cell::{Cell, RefCell};
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::time::{Duration, Instant};
use tadock_core::Moment;
use tadock_core::convert::Kind;
use tadock_core::files;
use tadock_core::pinned::{Bookmark, Crop, Details, MOST_PINS, Pen, beside_panel, free_spot};
use tadock_core::resize::Side;
use tadock_core::store::{Shelved, What};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Sent to TaDock's own window when someone clicks Unpin, with the window of the pin in it.
pub const UNPIN: u32 = WM_APP + 5;
/// The same when a pin goes on the shelf.
pub const FEED: u32 = WM_APP + 12;
/// And for a reminder about it. The pin stays.
pub const REMIND: u32 = WM_APP + 17;
/// Sent to the pin when something in the list was picked. This waits until that click is over.
const PICKED: u32 = WM_APP + 1;
/// The same after a click on the pen that is picked already, with its number.
const RECOLOUR: u32 = WM_APP + 2;

const NAME: &str = "TaDockPin";
const LIST_NAME: &str = "TaDockPinList";
const COLOURS_NAME: &str = "TaDockPenColours";
/// A new one takes this much of the screen at most. The rest is for the work next to it.
const MOST_AT_FIRST: f32 = 0.75;
/// It can grow to this many times its own size.
const BIGGEST: f32 = 4.0;
/// Space kept between it and the sides of the screen, after it was moved there by TaDock.
const EDGE: f32 = 8.0;
/// How far the mouse has to move before a click on a button, or on a small pin, becomes a drag.
const DRAG_AFTER: f32 = 6.0;
/// This close to a side or a corner resizes it, and everywhere else moves it.
const NEAR_SIDE: f32 = 8.0;
const NEAR_CORNER: f32 = 24.0;
/// The same for the box while cropping, and the smallest that it can get on the screen.
const NEAR_BOX: f32 = 10.0;
const SMALLEST_BOX: f32 = 24.0;
/// How much room every small pin has at the side of the screen, from top to bottom. The picture that a paw
/// pulls out needs a little more, so the first and the last one stay away from the corners.
const SLOT: f32 = 68.0;
const CORNER: f32 = 22.0;
/// A pin that is let go with the mouse this close to the side of the screen gets small.
const AT_SIDE: f32 = 26.0;
/// Or when this much of it is outside.
const OUTSIDE: f32 = 0.34;
/// How far the mouse is inside of the card that it holds.
const IN_HAND: (f32, f32) = (24.0, 18.0);
/// How far the colours are from the frame, or from the pens.
const APART: f32 = 6.0;
/// The next one from the shelf goes this far to the right and down, so the one in the middle still shows.
const ASIDE: f32 = 28.0;
/// One turn of the mouse wheel is one page, however far it goes. It's over after a pause like this, and if it goes
/// on and on, there's another page after a while. A touchpad would go through all of them at once.
const PAUSE: Duration = Duration::from_millis(150);
const NEXT_PAGE: Duration = Duration::from_millis(600);
/// How long it says what was copied.
const SAY: Duration = Duration::from_millis(1600);

thread_local! {
    static PINS: RefCell<Vec<Rc<Pin>>> = const { RefCell::new(Vec::new()) };
    static LIST: RefCell<Option<Rc<List>>> = const { RefCell::new(None) };
    static COLOURS: RefCell<Option<Rc<Colours>>> = const { RefCell::new(None) };
    /// The app that had the keyboard before a pin took it.
    static BEFORE: Cell<HWND> = const { Cell::new(null_mut()) };
}

/// How all pins look.
#[derive(Clone, Copy)]
pub struct Style {
    pub dark: bool,
    pub calm: bool,
    pub cat: Cat,
    /// Small ones are a paw, and not a cat.
    pub paw: bool,
    pub pens: [Pen; 4],
}

// A see-through window that Slint draws into

struct Pane {
    hwnd: HWND,
    view: Rc<MinimalSoftwareWindow>,
    scale: Cell<f32>,
    mouse_inside: Cell<bool>,
    /// The mouse button is down, in a window that only has things to click.
    pressed: Cell<bool>,
}

type Proc = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

impl Pane {
    /// The screen in it has to be the last one that was made. `at` is on the screen where it will be, so
    /// Windows gives it the zoom level of that one.
    fn new(name: &str, proc: Proc, kind: WINDOW_EX_STYLE, at: POINT) -> Option<Pane> {
        let view = newest_view();
        let hwnd = unsafe {
            let (app, name) = (GetModuleHandleW(null()), wide(name));
            let mut class: WNDCLASSEXW = zeroed();
            class.cbSize = size_of::<WNDCLASSEXW>() as u32;
            class.lpfnWndProc = Some(proc);
            class.hInstance = app;
            class.lpszClassName = name.as_ptr();
            RegisterClassExW(&class); // the second time this does nothing
            let kind = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | kind;
            let (x, y, none) = (at.x, at.y, null_mut());
            CreateWindowExW(kind, name.as_ptr(), name.as_ptr(), WS_POPUP, x, y, 1, 1, none, none, app, null())
        };
        if hwnd.is_null() {
            return None;
        }
        no_fading(hwnd);
        follow_sharing(hwnd);
        let (mouse_inside, pressed) = (Cell::new(false), Cell::new(false));
        let pane = Pane { hwnd, view, scale: Cell::new(1.0), mouse_inside, pressed };
        pane.follow_zoom(unsafe { GetDpiForWindow(hwnd) });
        Some(pane)
    }

    fn follow_zoom(&self, dpi: u32) {
        self.scale.set(dpi.max(96) as f32 / 96.0);
        self.send(WindowEvent::ScaleFactorChanged { scale_factor: self.scale.get() });
        self.view.request_redraw();
    }

    fn px(&self, size: f32) -> i32 {
        (size * self.scale.get()).round() as i32
    }

    fn send(&self, event: WindowEvent) {
        self.view.dispatch_event(event);
    }

    fn spot(&self, l: LPARAM) -> LogicalPosition {
        let (x, y) = (l as i16 as f32, (l >> 16) as i16 as f32);
        LogicalPosition::new(x / self.scale.get(), y / self.scale.get())
    }

    /// The mouse is on it. True if it just came.
    fn mouse_came(&self) -> bool {
        let new = !self.mouse_inside.replace(true);
        if new {
            say_when_it_leaves(self.hwnd);
        }
        new
    }

    /// The mouse in a window that only has things to click. None if the message is about something else.
    fn click(&self, message: u32, l: LPARAM) -> Option<LRESULT> {
        let (position, button) = (self.spot(l), PointerEventButton::Left);
        match message {
            WM_MOUSEMOVE => {
                self.mouse_came();
                self.send(WindowEvent::PointerMoved { position });
            }
            WM_MOUSELEAVE => {
                self.mouse_inside.set(false);
                if !self.pressed.get() {
                    self.send(WindowEvent::PointerExited);
                }
            }
            WM_LBUTTONDOWN => {
                self.pressed.set(true);
                unsafe { SetCapture(self.hwnd) };
                self.send(WindowEvent::PointerMoved { position });
                self.send(WindowEvent::PointerPressed { position, button });
            }
            WM_LBUTTONUP => {
                self.pressed.set(false);
                unsafe { ReleaseCapture() };
                self.send(WindowEvent::PointerReleased { position, button });
            }
            // Something else took the mouse away.
            WM_CAPTURECHANGED => {
                if self.pressed.replace(false) {
                    self.send(WindowEvent::PointerExited);
                }
            }
            WM_SETCURSOR if l as u16 as u32 == HTCLIENT => {
                unsafe { SetCursor(LoadCursorW(null_mut(), IDC_ARROW)) };
                return Some(1);
            }
            _ => return None,
        }
        Some(0)
    }

    /// Windows doesn't always say when the mouse left. True if it isn't here anymore.
    fn lost_mouse(&self) -> bool {
        let lost = !self.pressed.get() && unsafe { WindowFromPoint(mouse()) } != self.hwnd;
        if lost {
            self.mouse_inside.set(false);
            self.send(WindowEvent::PointerExited);
        }
        lost
    }

    /// Draws what changed. It hardly ever changes, so the picture isn't kept. Windows has its own copy.
    fn draw(&self, area: RECT, solid: f32) {
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        let canvas = PhysicalSize::new(w.max(1) as u32, h.max(1) as u32);
        if canvas != self.view.size() {
            self.view.set_size(canvas);
        }
        self.view.draw_if_needed(|renderer| {
            renderer.set_repaint_buffer_type(RepaintBufferType::NewBuffer);
            let mut paper = Picture::new(w, h);
            renderer.render(paper.pixels(), w as usize);
            let at = POINT { x: area.left, y: area.top };
            paper.show_faded(self.hwnd, at, paper.whole(), (solid.clamp(0.0, 1.0) * 255.0) as u8);
        });
    }
}

/// The screen that is closest to here, without the taskbar.
fn room_at(at: POINT) -> RECT {
    unsafe {
        let mut screen: MONITORINFO = zeroed();
        screen.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST), &mut screen);
        screen.rcWork
    }
}

// The keyboard

fn is_ours(window: HWND) -> bool {
    let mut process = 0;
    unsafe {
        GetWindowThreadProcessId(window, &mut process);
        process == GetCurrentProcessId()
    }
}

fn take_keyboard(window: HWND) {
    unsafe {
        let front = GetForegroundWindow();
        if !is_ours(front) {
            BEFORE.set(front);
        }
        SetForegroundWindow(window);
        SetFocus(window);
    }
}

/// The app from before gets it back from this window, unless the user picked another one meanwhile.
fn give_back_keyboard(from: HWND) {
    unsafe {
        if GetForegroundWindow() == from {
            let before = BEFORE.replace(null_mut());
            if !before.is_null() {
                SetForegroundWindow(before);
            }
        }
    }
}

/// This window has the keyboard now, and not ours. If the user picked it, nothing has to be given back.
fn keyboard_went(to: LPARAM) {
    if !is_ours(to as HWND) {
        BEFORE.set(null_mut());
    }
}

// The pin

/// What the mouse does while its button is held down.
#[derive(Clone, Copy, PartialEq)]
enum Grab {
    Move,
    Resize(Side),
    /// A side of the box, a corner, or all of it.
    Box(Side),
    Pen,
}

#[derive(Clone, Copy)]
struct Hold {
    mouse: POINT,
    grab: Grab,
    /// How it was when that started.
    at: POINT,
    size: (i32, i32),
    crop: Crop,
    small: bool,
    /// It came from the shelf, and can go back there.
    back: bool,
    moving: bool,
}

/// Where a small pin is.
#[derive(Clone, Copy)]
struct Place {
    left: bool,
    /// The top of its room at the side.
    top: i32,
    room: RECT,
}

/// Where a pin comes from.
enum Origin {
    /// If it's the picture of a reminder: which one. That stays where it is, whatever happens to the pin.
    Snap(Option<PathBuf>),
    /// A snap on the shelf. TaDock has its picture, and what is needed to pin it again.
    Kept(Fed),
    /// A picture, a PDF or a text on the shelf. The pin only shows it.
    Shelf(Pages),
}

/// What a pin from the shelf shows, one page at a time.
struct Pages {
    /// What it is there, and what it's called if nobody gives the pin another name.
    on: Shelved,
    name: SharedString,
    book: RefCell<Book>,
    source: Source,
    /// The last page that was asked for: which question that was, and how many times larger than usual.
    asked: Cell<(u32, f32)>,
    /// Where the pin was before it had to move for a taller page, and where it went.
    moved: Cell<Option<[(i32, i32); 2]>>,
    /// How far the mouse wheel went, when that was, and when it turned a page.
    wheel: Cell<(i32, Option<Instant>, Option<Instant>)>,
}

enum Source {
    Picture(Shower),
    Pdf(Shower),
    Text(Note),
}

pub struct Pin {
    pane: Pane,
    /// TaDock's window. It stays above every pin.
    owner: HWND,
    ui: Pinned,
    sheet: RefCell<Sheet>,
    /// The text in it.
    words: String,
    origin: Origin,
    /// When it was put on the screen.
    since: Moment,
    /// It was cropped or drawn on since it's on the screen.
    changed: Cell<bool>,
    /// Which time something shows in the place of its name.
    said: Cell<u32>,
    mode: Cell<PinMode>,
    /// Where the top left corner of the part that shows is on the screen, and how big it is now.
    at: Cell<POINT>,
    size: Cell<(i32, i32)>,
    /// While cropping: the box, and where all of the snap is and how many times its size.
    crop: Cell<Crop>,
    all: Cell<(POINT, f32)>,
    pen: Cell<usize>,
    /// The colours for this pen were open until the mouse button went down.
    had_colours: Cell<Option<usize>>,
    place: Cell<Place>,
    /// Its picture has to be made again.
    stale: Cell<bool>,
    /// It gets small if it's let go here.
    fades: Cell<bool>,
    hold: Cell<Option<Hold>>,
    /// The window that was in use when the mouse button went down.
    in_front: Cell<HWND>,
    keyboard: Keyboard,
}

const DAMAGED: &str = "TaDock can't read that picture. The file may be damaged.";

/// Pins a snap right where it was taken. `at` is where its top left corner was.
pub fn add(owner: HWND, shot: &Shot, at: POINT, name: &str, words: &str, style: Style) {
    if let Some(pin) = Pin::new(owner, Sheet::new(shot_pixels(shot)), at, name, words, Origin::Snap(None)) {
        pin.start_small();
        pin.move_inside();
        pin.draw(style);
        put_back(pin);
    }
}

/// Pins the picture of a reminder next to TaDock, where the reminder still shows.
fn add_beside(owner: HWND, name: &str, words: &str, file: Option<PathBuf>, style: Style) {
    let picture = match &file {
        Some(file) => read_pixels(file),
        None => last_shot().map(|shot| shot_pixels(&shot)),
    };
    let Some(picture) = picture else { return say_sorry(DAMAGED) };
    let at = panel();
    let corner = POINT { x: at.left, y: at.top };
    if let Some(pin) = Pin::new(owner, Sheet::new(picture), corner, name, words, Origin::Snap(file)) {
        pin.start_small();
        pin.go_beside(at);
        pin.draw(style);
        put_back(pin);
    }
}

/// How it went with something from the shelf: its row, and why it can't be opened.
type Went = (i64, Option<Why>);

/// Pins something from the shelf, the way it was there the last time. If it's still on the screen, that one opens.
/// None if it takes a moment. Then `shown` says how it went.
pub fn add_from_shelf(owner: HWND, what: ToPin, style: Style) -> Option<Went> {
    if let Some(pin) = from_shelf(&what) {
        if !pin.waits() {
            pin.open();
        }
        return None;
    }
    let (on, name, words, source) = match what {
        ToPin::Kept(fed) => {
            add_kept(owner, fed, style);
            return None;
        }
        ToPin::Reminder { name, words, file } => {
            add_beside(owner, &name, &words, file, style);
            return None;
        }
        ToPin::Text { on, name, text } => {
            let note = Note::new(&text, newest_view)?;
            (on, name, text, Source::Text(note))
        }
        // A snap is TaDock's own picture. So it stays one with everything that is drawn on it.
        ToPin::File { on, .. } if add_snap(owner, &on, style) => return Some((on.id, None)),
        ToPin::File { on, name } => {
            let is_pdf = Kind::of(&on.value) == Some(Kind::Pdf);
            let kind = if is_pdf { Source::Pdf } else { Source::Picture };
            (on.clone(), name, on.words, kind(Shower::new()))
        }
    };
    let before = on.pin.parse::<Bookmark>().ok();
    let own = before.as_ref().map(|before| before.name.clone()).filter(|own| !own.is_empty());
    let (page, at) = before.as_ref().map_or((0, mouse()), |b| (b.page, POINT { x: b.at.0, y: b.at.1 }));
    let origin = Origin::Shelf(Pages {
        on,
        name: name_of(&name),
        book: RefCell::new(Book::new(before.as_ref())),
        source,
        asked: Cell::new((0, 1.0)),
        moved: Cell::new(None),
        wheel: Cell::new((0, None, None)),
    });
    // Nobody sees it until its first page is there.
    let nothing = Sheet::new(Pixels::new(1, 1));
    let pin = Pin::new(owner, nothing, at, own.as_deref().unwrap_or(&name), &words, origin)?;
    PINS.with_borrow_mut(|pins| pins.push(pin.clone()));
    pin.ask(page, 1.0);
    pin.draw(style);
    None
}

/// A page is here, or why it isn't. The shelf wants to know how it went with the first one.
pub fn shown(number: u32, answer: Answer) -> Option<Went> {
    let its = |pin: &Rc<Pin>| match &pin.origin {
        Origin::Shelf(Pages { source: Source::Picture(shower) | Source::Pdf(shower), .. }) => {
            shower.number == number
        }
        _ => false,
    };
    let pin = PINS.with_borrow(|pins| pins.iter().find(|pin| its(pin)).cloned())?;
    let pages = pin.pages()?;
    let (question, zoom) = pages.asked.get();
    if question != answer.number {
        return None; // someone turned another page meanwhile
    }
    let first = pin.waits().then_some(pages.on.id);
    let why = answer.page.map(|page| pin.show_page(page, zoom)).err();
    if let Source::Picture(shower) | Source::Pdf(shower) = &pages.source {
        // That was the only page, and nobody asked for it again, so the second copy isn't needed anymore.
        if pages.book.borrow().count() == 1 && pages.asked.get().0 == question {
            shower.done();
        }
    }
    match (first, why) {
        (Some(_), Some(_)) => PINS.with_borrow_mut(|pins| pins.retain(|other| !Rc::ptr_eq(other, &pin))),
        (None, Some(why)) => {
            pin.stay();
            pin.say(why.in_short(), true);
        }
        _ => {}
    }
    first.map(|row| (row, why))
}

/// A snap that was kept, and that wasn't on the screen since then. False if it isn't one: a picture from a web page
/// is any kind of file.
fn add_snap(owner: HWND, on: &Shelved, style: Style) -> bool {
    let path = PathBuf::from(&on.value);
    let shot = if on.what == What::Picture { read_snap(&path) } else { None };
    let Some(shot) = shot else { return false };
    let sheet = Sheet::new(shot.clone());
    let (w, h) = sheet.whole();
    let page = Shown { at: 0, count: 1, picture: shot, own: (w as f32, h as f32), most: true };
    let details = sheet.details(true, (0, 0), w, String::new()).to_string();
    let fed = Fed { id: Some(on.id), name: on.name.clone(), words: on.words.clone(), path, details };
    let Some(pin) = Pin::new(owner, sheet, mouse(), &on.name, &on.words, Origin::Kept(fed)) else {
        return true;
    };
    pin.set_width(first_width(&page, true, pin.room_size(), 1.0));
    pin.go_to_middle();
    pin.draw(style);
    put_back(pin);
    true
}

/// Pins a snap again, the way it was.
fn add_kept(owner: HWND, fed: Fed, style: Style) {
    let details = fed.details.parse::<Details>().ok();
    // The whole snap, or the picture on the shelf if that one is gone.
    let whole = details.as_ref().filter(|details| !details.whole.is_empty());
    let whole =
        whole.and_then(|details| read_pixels(&pictures_folder(Pictures::Shelf)?.join(&details.whole)));
    let sheet = match (whole, &details) {
        (Some(whole), Some(details)) => Some(Sheet::from(whole, details)),
        _ => read_pixels(&fed.path).map(Sheet::new),
    };
    let Some(sheet) = sheet else {
        return say_sorry(DAMAGED);
    };
    let at = details.as_ref().map_or(mouse(), |details| POINT { x: details.at.0, y: details.at.1 });
    let (name, words) = (fed.name.clone(), fed.words.clone());
    if let Some(pin) = Pin::new(owner, sheet, at, &name, &words, Origin::Kept(fed)) {
        if let Some(details) = details {
            pin.set_width(details.wide as f32);
        }
        pin.move_inside();
        pin.draw(style);
        put_back(pin);
    }
}

/// What a pin takes along to the shelf. The pictures of a snap get saved for that. None if that didn't work. The
/// user already knows then.
pub fn keep(window: HWND) -> Option<Feed> {
    let pin = find(window)?;
    pin.finish();
    pin.keep()
}

/// What a reminder about this pin needs.
pub fn to_remind(window: HWND) -> Option<Reminded> {
    let pin = find(window)?;
    pin.finish();
    pin.to_remind()
}

/// It came from the shelf and is still there, so that's where it goes when it's closed.
pub fn goes_back(window: HWND) -> bool {
    find(window).is_some_and(|pin| pin.on_shelf().is_some())
}

/// The windows of all pins, the oldest first.
pub fn all() -> Vec<HWND> {
    PINS.with_borrow(|pins| pins.iter().map(|pin| pin.pane.hwnd).collect())
}

/// It couldn't be saved, so it's still there.
pub fn stays(window: HWND) {
    if let Some(pin) = find(window) {
        pin.raise();
    }
}

/// One of them is still on its way to how it should look.
pub fn any_moves() -> bool {
    PINS.with_borrow(|pins| pins.iter().any(|pin| pin.pane.view.has_active_animations()))
}

/// Shows one that was taken off.
pub fn put_back(pin: Rc<Pin>) {
    follow_sharing(pin.pane.hwnd);
    pin.raise();
    PINS.with_borrow_mut(|pins| pins.push(pin));
}

/// Takes one off the screen. It's gone for good when nobody keeps what this returns.
pub fn take_off(window: HWND) -> Option<Rc<Pin>> {
    let pin = find(window)?;
    pin.finish();
    pin.stay();
    pin.ui.set_note(SharedString::new());
    PINS.with_borrow_mut(|pins| pins.retain(|other| other.pane.hwnd != window));
    unsafe {
        let how = SWP_HIDEWINDOW | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
        SetWindowPos(window, null_mut(), 0, 0, 0, 0, how);
        // Windows can still pick another window when one goes away. The app in use keeps the keyboard.
        let front = pin.in_front.replace(null_mut());
        if !front.is_null() && front != GetForegroundWindow() {
            SetForegroundWindow(front);
        }
    }
    Some(pin)
}

/// The windows of all pins that are on the screen, of the list, and of the colours.
pub fn windows() -> Vec<HWND> {
    let list = LIST.with_borrow(|list| list.as_ref().map(|list| list.pane.hwnd));
    let colours = COLOURS.with_borrow(|colours| colours.as_ref().map(|colours| colours.pane.hwnd));
    PINS.with_borrow(|pins| pins.iter().map(|pin| pin.pane.hwnd).chain(list).chain(colours).collect())
}

pub fn take_all_off() {
    LIST.take();
    COLOURS.take();
    PINS.take();
}

/// There are as many as there can be. The small ones count, too.
pub fn is_full() -> bool {
    PINS.with_borrow(|pins| pins.len() >= MOST_PINS)
}

/// The one that shows this, if it's still on the screen. A file that was put on the shelf again meanwhile has another
/// number there.
fn from_shelf(what: &ToPin) -> Option<Rc<Pin>> {
    let its = |pin: &Rc<Pin>| match (&pin.origin, what) {
        (Origin::Kept(its), ToPin::Kept(fed)) => its.id.is_some() && its.id == fed.id,
        (Origin::Kept(its), ToPin::File { on, .. }) => its.id == Some(on.id),
        (Origin::Shelf(Pages { on: its, .. }), ToPin::File { on, .. } | ToPin::Text { on, .. }) => {
            its.id == on.id || (its.what, &its.value) == (on.what, &on.value)
        }
        (Origin::Snap(Some(its)), ToPin::Reminder { file: Some(file), .. }) => its == file,
        _ => false,
    };
    PINS.with_borrow(|pins| pins.iter().find(|pin| its(pin)).cloned())
}

/// What will happen when this gets pinned.
pub fn how(what: &ToPin) -> Pinning {
    match (from_shelf(what), what) {
        (Some(pin), _) if pin.waits() => Pinning::Opens,
        (Some(_), _) => Pinning::Shows,
        (None, _) if is_full() => Pinning::TooMany,
        (None, ToPin::File { .. }) => Pinning::Opens,
        (None, _) => Pinning::Shows,
    }
}

/// Draws the ones that changed.
pub fn draw_all(style: Style) {
    let pins: Vec<Rc<Pin>> = PINS.with_borrow(Clone::clone);
    pins.iter().for_each(|pin| pin.draw(style));
    if let Some(list) = LIST.with_borrow(Clone::clone) {
        list.draw(style);
    }
    if let Some(colours) = COLOURS.with_borrow(Clone::clone) {
        colours.draw(style);
    }
}

/// What a pin is called. A snap without any text in it has no name of its own.
fn name_of(name: &str) -> SharedString {
    tidy_name(name).unwrap_or("Screenshot".into()).into()
}

fn find(window: HWND) -> Option<Rc<Pin>> {
    PINS.with_borrow(|pins| pins.iter().find(|pin| pin.pane.hwnd == window).cloned())
}

impl Pin {
    fn new(owner: HWND, sheet: Sheet, at: POINT, name: &str, words: &str, origin: Origin) -> Option<Rc<Pin>> {
        let ui = Pinned::new().ok()?;
        let pane = Pane::new(NAME, on_message, WS_EX_NOACTIVATE, at)?;
        let (hwnd, crop) = (pane.hwnd, sheet.crop());
        ui.set_name(name_of(name));
        let pin = Rc::new(Pin {
            pane,
            owner,
            ui,
            sheet: RefCell::new(sheet),
            words: words.into(),
            origin,
            since: Laptop.now(),
            changed: Cell::new(false),
            said: Cell::new(0),
            mode: Cell::new(PinMode::Open),
            at: Cell::new(at),
            size: Cell::new((0, 0)),
            crop: Cell::new(crop),
            all: Cell::new((at, 1.0)),
            pen: Cell::new(0),
            had_colours: Cell::new(None),
            place: Cell::new(Place { left: false, top: 0, room: room_at(at) }),
            stale: Cell::new(true),
            fades: Cell::new(false),
            hold: Cell::new(None),
            in_front: Cell::new(null_mut()),
            keyboard: Keyboard::default(),
        });
        let on = |act: fn(&Pin)| {
            move || {
                if let Some(pin) = find(hwnd) {
                    act(&pin);
                }
            }
        };
        let ui = &pin.ui;
        Turned::get(ui).on_path(|path, way, w, h| turned(&path, way, (w, h)).into());
        ui.on_start_crop(on(Pin::start_crop));
        ui.on_start_draw(on(Pin::start_draw));
        ui.on_make_small(on(|pin| pin.make_small(pin.is_left(), pin.middle().y)));
        ui.on_turn(move |by| {
            if let Some(pin) = find(hwnd) {
                pin.turn(by as isize);
            }
        });
        ui.on_start_name(on(Pin::start_name));
        ui.on_name_it(on(Pin::name_it));
        ui.on_show_all(on(|pin| pin.set_box(Crop::whole(pin.sheet.borrow().whole()))));
        ui.on_pick_pen(move |pen| {
            if let Some(pin) = find(hwnd) {
                pin.pick_pen(pen as usize);
            }
        });
        ui.on_undo(on(Pin::undo));
        ui.on_done(on(Pin::done));
        // This takes the window away, so it waits until the click is over.
        ui.on_unpin(move || unsafe {
            PostMessageW(owner, UNPIN, hwnd as WPARAM, 0);
        });
        ui.on_check_mouse(on(Pin::check_mouse));
        pin.set_size((crop.w, crop.h));
        pin.ui.show().ok()?;
        Some(pin)
    }

    pub fn name(&self) -> SharedString {
        self.ui.get_name()
    }

    fn set_mode(&self, mode: PinMode) {
        let before = self.mode.replace(mode);
        if mode != before {
            self.ui.set_mode(mode);
            self.stale.set(true);
        }
        // What the mouse holds is above TaDock, too.
        if mode == PinMode::Held && before != mode {
            self.put_after(HWND_TOPMOST);
        } else if before == PinMode::Held && before != mode {
            self.put_after(self.owner);
        }
    }

    // Where it is

    /// How many times its own size it shows.
    fn zoom(&self) -> f32 {
        self.size.get().0 as f32 / self.sheet.borrow().crop().w as f32
    }

    /// Where the picture in the frame is, and how large. While cropping, that's all of the snap.
    fn shown(&self) -> (POINT, (i32, i32)) {
        if self.mode.get() != PinMode::Crop {
            return (self.at.get(), self.size.get());
        }
        let ((at, zoom), (w, h)) = (self.all.get(), self.sheet.borrow().whole());
        let new = |side: i32| (side as f32 * zoom).round().max(1.0) as i32;
        (at, (new(w), new(h)))
    }

    /// What the window covers: the picture, the frame with the buttons, and the shadow. Or the room of a
    /// small one at the side.
    fn area(&self) -> RECT {
        let whole = |size: f32| size.round() as i32;
        let (w, h) = (whole(self.ui.get_canvas_w()), whole(self.ui.get_canvas_h()));
        let (left, top) = match self.mode.get() {
            PinMode::Small => {
                let Place { left, top, room } = self.place.get();
                let top = top + self.pane.px(SLOT / 2.0) - h / 2;
                (if left { room.left } else { room.right - w }, top)
            }
            PinMode::Held => {
                let (at, rim) = (mouse(), whole(self.ui.get_rim()));
                (at.x - rim - self.pane.px(IN_HAND.0), at.y - rim - self.pane.px(IN_HAND.1))
            }
            _ => {
                let at = self.shown().0;
                (at.x - whole(self.ui.get_from_x()), at.y - whole(self.ui.get_from()))
            }
        };
        RECT { left, top, right: left + w, bottom: top + h }
    }

    /// The same without the shadow.
    fn frame(&self) -> RECT {
        let (r, rim) = (self.area(), self.ui.get_rim().round() as i32);
        RECT { left: r.left + rim, top: r.top + rim, right: r.right - rim, bottom: r.bottom - rim }
    }

    fn middle(&self) -> POINT {
        let r = self.frame();
        POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 }
    }

    /// The screen it is on, without the taskbar.
    fn room(&self) -> RECT {
        room_at(self.middle())
    }

    fn room_size(&self) -> (f32, f32) {
        let room = self.room();
        ((room.right - room.left) as f32, (room.bottom - room.top) as f32)
    }

    /// The left side of the screen is closer.
    fn is_left(&self) -> bool {
        let (room, at) = (self.room(), self.middle());
        at.x < (room.left + room.right) / 2
    }

    /// Moves it so that all of it is on the screen, and not against the side.
    fn move_inside(&self) {
        let (room, frame, at) = (self.room(), self.frame(), self.at.get());
        let edge = self.pane.px(EDGE);
        let x = (room.right - edge - frame.right).min(0).max(room.left + edge - frame.left);
        let y = (room.bottom - edge - frame.bottom).min(0).max(room.top + edge - frame.top);
        self.move_to(POINT { x: at.x + x, y: at.y + y });
    }

    fn move_to(&self, at: POINT) {
        self.at.set(at);
        self.follow();
    }

    /// The window goes where it should be now.
    fn follow(&self) {
        let area = self.area();
        let how = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
        unsafe { SetWindowPos(self.pane.hwnd, null_mut(), area.left, area.top, 0, 0, how) };
        self.ui.set_to_left(self.is_left());
    }

    /// The most that a picture can be so that it fits on the screen with its frame.
    fn most(&self) -> (f32, f32) {
        let (room, frame) = (self.room(), 2.0 * (self.ui.get_from() - self.ui.get_rim()));
        let bar = self.ui.get_canvas_h() - self.ui.get_h() - self.ui.get_from() - self.ui.get_rim();
        let (w, h) = ((room.right - room.left) as f32, (room.bottom - room.top) as f32);
        (w - frame, h - frame / 2.0 - bar)
    }

    /// The height follows, so nothing looks stretched.
    fn set_width(&self, wide: f32) {
        let Crop { w, h, .. } = self.sheet.borrow().crop();
        let (w, h) = (w as f32, h as f32);
        // It never gets larger than the screen, or too small to see what it is.
        let (most_w, most_h) = self.most();
        let most = (w * BIGGEST).min(most_w).min(most_h * w / h);
        let least = w.min(self.pane.px(60.0) as f32).max(h.min(self.pane.px(20.0) as f32) * w / h);
        let wide = wide.max(least).min(most);
        // Close to its own size is its own size, so it's perfectly sharp again.
        let wide = if w <= most && (wide - w).abs() < w * 0.03 { w } else { wide };
        self.set_size((wide.round() as i32, (wide * h / w).round().max(1.0) as i32));
    }

    fn set_size(&self, size: (i32, i32)) {
        if size != self.size.replace(size) {
            self.stale.set(true);
        }
        self.show_size();
    }

    fn show_size(&self) {
        let (_, (w, h)) = self.shown();
        self.ui.set_w(w as f32);
        self.ui.set_h(h as f32);
    }

    /// Above the other pins, and right under TaDock.
    fn raise(&self) {
        self.put_after(self.owner);
        unsafe { ShowWindow(self.pane.hwnd, SW_SHOWNOACTIVATE) };
    }

    /// Right under this window.
    fn put_after(&self, window: HWND) {
        let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        unsafe { SetWindowPos(self.pane.hwnd, window, 0, 0, 0, 0, how) };
    }

    fn draw(&self, style: Style) {
        if self.waits() {
            return;
        }
        let look = Look::get(&self.ui);
        look.set_dark(style.dark);
        look.set_calm(style.calm);
        look.set_cat(style.cat);
        self.ui.set_paw(style.paw);
        self.ui.set_inks(inks(style.pens));
        let mode = self.mode.get();
        let pulled = self.hold.get().is_some_and(|hold| matches!(hold.grab, Grab::Resize(_)));
        let changes = pulled || mode == PinMode::Draw;
        let shown = if mode == PinMode::Small { (0, 0) } else { self.shown().1 };
        if self.stale.replace(false) {
            if changes {
                self.sheet.borrow_mut().wake();
            }
            let sheet = self.sheet.borrow();
            if matches!(mode, PinMode::Small | PinMode::Held) {
                let (glimpse, (w, h)) = sheet.glimpse(self.pane.scale.get());
                self.ui.set_glimpse(glimpse);
                self.ui.set_glimpse_w(w as f32);
                self.ui.set_glimpse_h(h as f32);
            } else {
                self.ui.set_picture(sheet.picture(mode == PinMode::Crop, shown));
            }
            // This one is only needed again when someone opens it.
            if mode == PinMode::Small {
                self.ui.set_picture(Image::default());
            }
            self.pane.view.request_redraw();
        }
        let solid = if self.fades.get() { 0.6 } else { self.ui.get_solid() };
        self.pane.draw(self.area(), solid);
        // It starts outside of the screen, and from here it slides in.
        if self.ui.get_gone() {
            self.ui.set_gone(false);
            self.pane.draw(self.area(), solid);
        }
        if !changes {
            self.sheet.borrow_mut().rest(shown);
        }
    }

    // The pages of something from the shelf

    fn pages(&self) -> Option<&Pages> {
        match &self.origin {
            Origin::Shelf(pages) => Some(pages),
            _ => None,
        }
    }

    /// Its first page isn't here yet.
    fn waits(&self) -> bool {
        self.pages().is_some_and(|pages| pages.book.borrow().is_empty())
    }

    /// Asks for a page. `zoom` is how many times larger than usual, for a small part of it.
    fn ask(&self, page: usize, zoom: f32) {
        let Some(pages) = self.pages() else { return };
        match &pages.source {
            // Usually it's made as large as the screen, so there's more to see when someone crops it.
            Source::Picture(shower) | Source::Pdf(shower) => {
                let (w, h) = self.room_size();
                // The user may have given it another name on the shelf meanwhile.
                let file = || self.on_shelf().map_or(pages.on.value.clone(), |on| on.value).into();
                pages.asked.set((shower.ask(page, (w * zoom, h * zoom), file), zoom));
            }
            Source::Text(note) => {
                // It may have been longer the last time.
                let page = page.min(note.count() - 1);
                let scale = self.pane.scale.get();
                let picture = note.draw(page, scale * zoom);
                let own = |side: u32| side as f32 / (scale * zoom);
                let own = (own(picture.width()), own(picture.height()));
                // Four times as large is more than anyone needs to read it.
                self.show_page(
                    Shown { at: page, count: note.count(), picture, own, most: zoom >= 4.0 },
                    zoom,
                );
            }
        }
    }

    /// A page is here.
    fn show_page(&self, page: Shown, zoom: f32) {
        let Some(pages) = self.pages() else { return };
        // It would change under the pen. It's asked for again when that is done.
        if matches!(self.mode.get(), PinMode::Crop | PinMode::Draw) {
            return;
        }
        let first = self.waits();
        // None: it was on the screen before, so it gets as large as it was there.
        let new_width = pages.book.borrow().is_new().then(|| {
            let is_picture = matches!(pages.source, Source::Picture(_));
            first_width(&page, is_picture, self.room_size(), self.pane.scale.get())
        });
        let turned = pages.book.borrow().turns();
        let new = pages.book.borrow_mut().show(page, zoom, &self.sheet.borrow(), self.size.get().0);
        let Some((sheet, wide)) = new else { return };
        self.sheet.replace(sheet);
        self.stale.set(true);
        self.set_width(new_width.unwrap_or(wide as f32));
        self.show_size();
        self.show_number();
        if first {
            if new_width.is_some() {
                pages.book.borrow_mut().begin(self.size.get().0);
                self.go_to_middle();
            }
            self.move_inside();
            self.raise();
            self.sharpen();
        } else if turned && self.mode.get() == PinMode::Open {
            // A taller page may have to move it. The next one goes back to where it was, unless someone moved it.
            let place = || (self.at.get().x, self.at.get().y);
            let home = pages.moved.get().filter(|[_, to]| *to == place()).map_or(place(), |[from, _]| from);
            self.move_to(POINT { x: home.0, y: home.1 });
            self.move_inside();
            pages.moved.set((place() != home).then(|| [home, place()]));
            self.sharpen();
        }
    }

    /// "2 of 5"
    fn show_number(&self) {
        if let Some(pages) = self.pages() {
            let book = pages.book.borrow();
            self.ui.set_pages(book.count() as i32);
            self.ui.set_page(book.wanted() as i32 + 1);
        }
    }

    /// Turns this many pages, or back if it's less than 0.
    fn turn(&self, by: isize) {
        let page = self.pages().and_then(|pages| pages.book.borrow_mut().turn(by));
        if let Some(page) = page {
            self.show_number();
            self.ask(page, 1.0);
        }
    }

    /// The page that shows is the one that counts, also if another one is on its way.
    fn stay(&self) {
        if let Some(pages) = self.pages().filter(|_| !self.waits()) {
            pages.book.borrow_mut().stay();
            pages.asked.set((0, 1.0));
            self.show_number();
        }
    }

    /// When it shows larger than it was made, it's made again, so it's sharp.
    fn sharpen(&self) {
        let Some(pages) = self.pages() else { return };
        let zoom = pages.book.borrow().sharper(self.zoom());
        if let Some(zoom) = zoom {
            let page = pages.book.borrow().wanted();
            self.ask(page, zoom);
        }
    }

    /// The mouse wheel turns the pages, too.
    fn wheel(&self, by: i32) {
        let Some(pages) = self.pages() else { return };
        let (before, last, turned) = pages.wheel.get();
        let goes_on = last.is_some_and(|last| last.elapsed() < PAUSE);
        let far = if goes_on { before + by } else { by };
        let wait = if goes_on { NEXT_PAGE } else { PAUSE };
        let now = Some(Instant::now());
        if far.abs() < WHEEL_DELTA as i32 || turned.is_some_and(|turned| turned.elapsed() < wait) {
            return pages.wheel.set((far, now, turned));
        }
        pages.wheel.set((0, now, now));
        self.turn(if far < 0 { 1 } else { -1 });
    }

    /// A very large snap starts smaller, so there's still something to see of what is behind it.
    fn start_small(&self) {
        let ((wide, high), (w, h)) = (self.room_size(), self.size.get());
        let (w, h) = (w as f32, h as f32);
        self.set_width(w.min(wide * MOST_AT_FIRST).min(high * MOST_AT_FIRST * w / h));
    }

    /// Next to TaDock, so the two don't cover each other.
    fn go_beside(&self, panel: RECT) {
        let sides = |r: RECT| [r.left, r.top, r.right, r.bottom];
        let (room, frame) = (room_at(self.at.get()), self.frame());
        let (w, h) = (frame.right - frame.left, frame.bottom - frame.top);
        let (x, y) = beside_panel(sides(panel), sides(room), (w, h), self.pane.px(EDGE));
        self.go_to(POINT { x: x + w / 2, y: y + h / 2 });
    }

    fn go_to_middle(&self) {
        let room = self.room();
        self.go_to(POINT { x: (room.left + room.right) / 2, y: (room.top + room.bottom) / 2 });
    }

    /// Its middle goes here, or a little beside the ones that are there already.
    fn go_to(&self, mut middle: POINT) {
        let (at, now) = (self.at.get(), self.middle());
        let taken = |spot: POINT| {
            let near = |a: i32, b: i32| (a - b).abs() < self.pane.px(ASIDE / 2.0);
            let there = |pin: &Rc<Pin>| {
                let its = pin.middle();
                pin.pane.hwnd != self.pane.hwnd && near(its.x, spot.x) && near(its.y, spot.y)
            };
            PINS.with_borrow(|pins| pins.iter().any(there))
        };
        let aside = self.pane.px(ASIDE);
        for _ in 0..MOST_PINS {
            if taken(middle) {
                middle = POINT { x: middle.x + aside, y: middle.y + aside };
            }
        }
        self.move_to(POINT { x: at.x + middle.x - now.x, y: at.y + middle.y - now.y });
        self.move_inside();
    }

    // Cropping

    fn start_crop(&self) {
        self.finish();
        self.stay();
        let (crop, (w, h), zoom, at) = {
            let sheet = self.sheet.borrow();
            (sheet.crop(), sheet.whole(), self.zoom(), self.at.get())
        };
        self.set_mode(PinMode::Crop);
        // All of the snap shows, and the part that is there already stays where it is. If there's no room
        // for that, everything gets smaller.
        let (most_w, most_h) = self.most();
        let fits = zoom.min(most_w / w as f32).min(most_h / h as f32);
        let from = |at: i32, size: i32, start: i32, len: i32| {
            let middle = at as f32 + size as f32 / 2.0;
            (middle - (start as f32 + len as f32 / 2.0) * fits).round() as i32
        };
        let size = self.size.get();
        let at = POINT { x: from(at.x, size.0, crop.x, crop.w), y: from(at.y, size.1, crop.y, crop.h) };
        self.all.set((at, fits));
        self.show_size();
        // All of it has to be on the screen.
        let (room, frame) = (self.room(), self.frame());
        let x = (room.right - frame.right).min(0).max(room.left - frame.left);
        let y = (room.bottom - frame.bottom).min(0).max(room.top - frame.top);
        self.all.set((POINT { x: at.x + x, y: at.y + y }, fits));
        self.set_box(crop);
        self.follow();
        take_keyboard(self.pane.hwnd);
    }

    fn set_box(&self, crop: Crop) {
        self.crop.set(crop);
        let zoom = self.all.get().1;
        // Whole pixels, so its line is sharp.
        let ends = |from: i32, len: i32| {
            let start = (from as f32 * zoom).round();
            (start, ((from + len) as f32 * zoom).round() - start)
        };
        let ((x, w), (y, h)) = (ends(crop.x, crop.w), ends(crop.y, crop.h));
        self.ui.set_crop_x(x);
        self.ui.set_crop_y(y);
        self.ui.set_crop_w(w);
        self.ui.set_crop_h(h);
    }

    /// The side of the box that is under the mouse. None if the mouse is somewhere else.
    fn on_box(&self) -> Option<Side> {
        let near = self.pane.px(NEAR_BOX);
        let ((at, _), at_mouse) = (self.shown(), mouse());
        let [x, y, w, h] =
            [self.ui.get_crop_x(), self.ui.get_crop_y(), self.ui.get_crop_w(), self.ui.get_crop_h()]
                .map(|n| n as i32);
        // Counted from a little outside of the box, so its line is in the middle of what counts.
        let spot = (at_mouse.x - at.x - x + near / 2, at_mouse.y - at.y - y + near / 2);
        let size = (w + near, h + near);
        let inside = (0..size.0).contains(&spot.0) && (0..size.1).contains(&spot.1);
        // In a small box there has to be a place to move it, too.
        let near = near.min(size.0.min(size.1) / 3);
        inside.then(|| Side::at(spot, size, near, (near * 2).min(size.0.min(size.1) / 3)))
    }

    // Drawing

    fn start_draw(&self) {
        self.finish();
        self.stay();
        self.set_mode(PinMode::Draw);
        self.show_size();
        self.follow();
        self.ui.set_can_undo(self.sheet.borrow().can_undo());
        take_keyboard(self.pane.hwnd);
    }

    /// Where the mouse is, counted in the pixels of the snap. And if that is on the picture.
    fn on_snap(&self) -> ((f32, f32), bool) {
        let (at, now, zoom) = (self.at.get(), mouse(), self.zoom());
        let ((x, y), (w, h)) = ((now.x - at.x, now.y - at.y), self.size.get());
        let crop = self.sheet.borrow().crop();
        let spot = |at: i32, start: i32| (at as f32 + 0.5) / zoom + start as f32;
        ((spot(x, crop.x), spot(y, crop.y)), (0..w).contains(&x) && (0..h).contains(&y))
    }

    /// The one that is picked already gets another colour.
    fn pick_pen(&self, pen: usize) {
        let again = self.pen.replace(pen) == pen;
        self.ui.set_pen(pen as i32);
        // If the colours were open, this click only closed them.
        if again && self.had_colours.take() != Some(pen) {
            unsafe { PostMessageW(self.pane.hwnd, RECOLOUR, pen, 0) };
        }
    }

    fn undo(&self) {
        self.sheet.borrow_mut().undo();
        self.ui.set_can_undo(self.sheet.borrow().can_undo());
        self.stale.set(true);
        self.changed.set(true);
    }

    /// The Done button, for both.
    fn done(&self) {
        if self.mode.get() == PinMode::Crop {
            let (crop, zoom, (all, now)) = (self.crop.get(), self.zoom(), self.all.get());
            let place = |at: i32, start: i32| at + (start as f32 * now).round() as i32;
            if crop != self.sheet.borrow().crop() {
                self.changed.set(true);
            }
            self.sheet.borrow_mut().set_crop(crop);
            self.set_mode(PinMode::Open);
            self.at.set(POINT { x: place(all.x, crop.x), y: place(all.y, crop.y) });
            self.set_width(crop.w as f32 * zoom);
            self.stale.set(true);
            give_back_keyboard(self.pane.hwnd);
        }
        self.finish();
        self.move_inside();
        self.sharpen();
    }

    /// Whatever is going on is over: a name, a crop that isn't done, or a drawing.
    fn finish(&self) {
        if self.ui.get_naming() {
            self.name_it();
        }
        if matches!(self.mode.get(), PinMode::Crop | PinMode::Draw) {
            COLOURS.take();
            self.sheet.borrow_mut().pen_up();
            self.set_mode(PinMode::Open);
            self.show_size();
            self.follow();
            give_back_keyboard(self.pane.hwnd);
            self.sharpen();
        }
    }

    // Its name

    fn start_name(&self) {
        self.finish();
        take_keyboard(self.pane.hwnd);
        self.ui.invoke_type_name();
    }

    /// Without a new name, it keeps the old one.
    fn name_it(&self) {
        if self.ui.get_naming() {
            self.ui.set_naming(false);
            if let Some(name) = tidy_name(&self.ui.get_new_name()) {
                self.ui.set_name(name.into());
            }
            give_back_keyboard(self.pane.hwnd);
        }
    }

    // Small

    /// Goes to the side of the screen, as close as possible to this height.
    fn make_small(&self, left: bool, y: i32) {
        self.finish();
        let room = room_at(POINT { y, ..self.middle() });
        self.go_small(Place { left, top: y - self.pane.px(SLOT / 2.0), room });
    }

    fn go_small(&self, Place { left, top, room }: Place) {
        let same = |other: &RECT| (other.left, other.right, other.top) == (room.left, room.right, room.top);
        let taken: Vec<i32> = PINS.with_borrow(|pins| {
            let others = pins.iter().filter(|pin| {
                let there = pin.mode.get() == PinMode::Small && pin.pane.hwnd != self.pane.hwnd;
                there && pin.place.get().left == left && same(&pin.place.get().room)
            });
            others.map(|pin| pin.place.get().top).collect()
        });
        let edge = self.pane.px(CORNER);
        let top = free_spot(&taken, top, self.pane.px(SLOT), (room.top + edge, room.bottom - edge));
        self.place.set(Place { left, top, room });
        self.ui.set_left(left);
        self.ui.set_gone(true);
        self.ui.set_hot(false);
        self.pane.mouse_inside.set(false);
        self.set_mode(PinMode::Small);
        self.follow();
    }

    /// A small one opens where it was before.
    fn open(&self) {
        if self.mode.get() != PinMode::Open {
            self.finish();
            self.set_mode(PinMode::Open);
            self.show_size();
            self.move_inside();
        }
        self.raise();
    }

    // The list

    fn show_list(&self) {
        let text = (!self.words.is_empty()).then_some(Act::CopyText);
        let both = [Some(Act::CopyPicture), text, Some(Act::Save), Some(Act::Remind)].into_iter().flatten();
        let small = self.mode.get() == PinMode::Small;
        let first: Vec<Act> = match small {
            true => [Act::Open].into_iter().chain(both).collect(),
            false => both.chain([Act::Crop, Act::Draw, Act::Rename]).collect(),
        };
        // Taking off something from the shelf, or putting it back there, is the same.
        let back = self.on_shelf().is_some();
        let away: &[Act] = if back { &[Act::Back] } else { &[Act::Keep, Act::Unpin] };
        let last: Vec<Act> = (!small).then_some(&Act::Small).into_iter().chain(away).copied().collect();
        List::open(self.pane.hwnd, self.owner, &first, &last);
    }

    fn act(&self, act: Act) {
        match act {
            Act::Open => self.open(),
            Act::CopyPicture => {
                if or_sorry(copy_picture(self.pane.hwnd, &self.sheet.borrow().looks())) {
                    self.say("Picture copied", false);
                }
            }
            Act::CopyText => {
                if or_sorry(copy(self.pane.hwnd, &self.words)) {
                    self.say("Text copied", false);
                }
            }
            Act::Save => {
                let name = files::from_text(&self.name()).unwrap_or("Screenshot".into());
                let path = save_pixels_in(&name, &self.sheet.borrow().looks(), &folder_for_new());
                if let Some(said) = path.and_then(|path| saved_where(&path)) {
                    self.say(&said, false);
                }
            }
            Act::Remind => unsafe {
                PostMessageW(self.owner, REMIND, self.pane.hwnd as WPARAM, 0);
            },
            Act::Crop => self.start_crop(),
            Act::Draw => self.start_draw(),
            Act::Rename => self.start_name(),
            Act::Small => self.make_small(self.is_left(), self.middle().y),
            Act::Keep | Act::Back => unsafe {
                PostMessageW(self.owner, FEED, self.pane.hwnd as WPARAM, 0);
            },
            Act::Unpin => unsafe {
                PostMessageW(self.owner, UNPIN, self.pane.hwnd as WPARAM, 0);
            },
        }
    }

    /// Shows this in the place of its name for a moment. `sorry`: something didn't work.
    fn say(&self, text: &str, sorry: bool) {
        let (hwnd, number) = (self.pane.hwnd, self.said.get() + 1);
        self.said.set(number);
        self.ui.set_sorry(sorry);
        self.ui.set_note(text.into());
        Timer::single_shot(SAY, move || {
            if let Some(pin) = find(hwnd).filter(|pin| pin.said.get() == number) {
                pin.ui.set_note(SharedString::new());
            }
        });
    }

    // The shelf

    /// What it is on the shelf right now. None if it never was there, or if someone took it off.
    fn on_shelf(&self) -> Option<Shelved> {
        match &self.origin {
            Origin::Snap(_) => None,
            Origin::Kept(fed) => on_shelf(fed.id?, What::Picture, &fed.path.to_string_lossy()),
            Origin::Shelf(Pages { on, .. }) => on_shelf(on.id, on.what, &on.value),
        }
    }

    fn to_remind(&self) -> Option<Reminded> {
        let name = self.name();
        let file = match &self.origin {
            Origin::Shelf(_) if self.waits() => return None,
            Origin::Shelf(pages) => {
                let on = self.on_shelf().unwrap_or(pages.on.clone());
                let name = if name == pages.name { on.name } else { name.into() };
                return Some(Reminded::Kept(Shelved { name, ..on }));
            }
            Origin::Snap(file) => file.as_deref(),
            Origin::Kept(fed) => Some(fed.path.as_path()),
        };
        // It may be from days ago, and only its file knows that.
        let age = file.and_then(|file| Laptop.age(file));
        let then = age.map_or(self.since, |age| Laptop.now().plus(-age));
        let picture = self.sheet.borrow().looks();
        Some(Reminded::Snap { name: name.into(), words: self.words.clone(), picture, then })
    }

    fn keep(&self) -> Option<Feed> {
        let Origin::Shelf(pages) = &self.origin else { return self.keep_picture().map(Feed::Pin) };
        self.keep_pages(pages)
    }

    /// All of its pages, and what was done to them. None if its first page isn't here yet.
    fn keep_pages(&self, pages: &Pages) -> Option<Feed> {
        if self.waits() {
            return None;
        }
        let (at, name, renamed) = (self.at.get(), self.name(), self.name() != pages.name);
        let mut mark = pages.book.borrow().bookmark(&self.sheet.borrow(), self.size.get().0);
        mark.at = (at.x, at.y);
        // The row of a text gets the new name itself.
        if renamed && pages.on.what != What::Text {
            mark.name = name.to_string();
        }
        let on = Shelved { pin: mark.to_string(), ..pages.on.clone() };
        Some(Feed::Back { on, name: name.into(), renamed })
    }

    /// Saves its picture as it looks, and what is needed to pin it again. The part that was cropped away is
    /// only in a second file. That one is never copied or pulled off the shelf.
    fn keep_picture(&self) -> Option<Fed> {
        let (mut name, sheet, row) = (self.name().to_string(), self.sheet.borrow(), self.on_shelf());
        let (at, wide, id) = (self.at.get(), self.size.get().0, row.as_ref().map(|on| on.id));
        let before = match &self.origin {
            Origin::Kept(fed) => Some((name_of(&fed.name), fed.details.parse::<Details>().ok())),
            _ => None,
        };
        let (old_name, details) = before.unwrap_or_default();
        let snap = details.as_ref().is_some_and(|details| details.snap);
        let mut words = self.words.clone();
        let mut path = None;
        if let Some(on) = row {
            // Its text or its name may have changed on the shelf meanwhile. A name from the screen is newer.
            words = on.words;
            if name == old_name.as_str() {
                name = on.name;
                // If nothing about the picture is new, its files stay.
                path = Some(PathBuf::from(on.value)).filter(|path| !self.changed.get() && path.exists());
            }
        }
        let done = |name: String, path: PathBuf, whole: String| {
            let details = sheet.details(snap, (at.x, at.y), wide, whole).to_string();
            Some(Fed { id, name, words, path, details })
        };
        if let (Some(path), Some(details)) = (path, details) {
            return done(name, path, details.whole);
        }
        let file = files::from_text(&name).unwrap_or("Screenshot".into());
        let path = save_pixels(&file, &sheet.looks())?;
        let mut whole = String::new();
        if sheet.is_changed() {
            let file = save_pixels(&format!("{file}, whole"), &sheet.shot())?;
            whole = file.file_name()?.to_string_lossy().into_owned();
        }
        done(name, path, whole)
    }

    // The mouse

    /// The side or the corner under the mouse.
    fn side(&self) -> Side {
        if self.ui.get_on_link() {
            return Side::default();
        }
        let (frame, at) = (self.frame(), mouse());
        let size = (frame.right - frame.left, frame.bottom - frame.top);
        let at = (at.x - frame.left, at.y - frame.top);
        Side::at(at, size, self.pane.px(NEAR_SIDE), self.pane.px(NEAR_CORNER))
    }

    /// What the mouse would do here. None: nothing, or only click.
    fn grab(&self) -> Option<Grab> {
        match self.mode.get() {
            PinMode::Open if self.ui.get_naming() => None,
            PinMode::Open => Some(match self.side() {
                Side(0, 0) => Grab::Move,
                side => Grab::Resize(side),
            }),
            PinMode::Crop if !self.ui.get_on_link() => self.on_box().map(Grab::Box),
            PinMode::Draw if !self.ui.get_on_link() && self.on_snap().1 => Some(Grab::Pen),
            PinMode::Small => Some(Grab::Move),
            _ => None,
        }
    }

    fn press(&self) {
        let Some(grab) = self.grab() else { return };
        if grab == Grab::Pen {
            let (pen, at) = (pens()[self.pen.get() % 4], self.on_snap().0);
            let wide = pen.wide() * self.pane.scale.get() / self.zoom();
            self.sheet.borrow_mut().pen_down(pen, wide, at);
            self.stale.set(true);
        }
        self.hold.set(Some(Hold {
            mouse: mouse(),
            grab,
            at: self.at.get(),
            size: self.size.get(),
            crop: self.crop.get(),
            small: self.mode.get() == PinMode::Small,
            back: matches!(grab, Grab::Move) && self.on_shelf().is_some(),
            moving: matches!(grab, Grab::Pen | Grab::Box(_)),
        }));
    }

    /// Follows the mouse while the button is held. True while it is being moved or changed.
    fn drag(&self) -> bool {
        let Some(mut hold) = self.hold.get() else { return false };
        let now = mouse();
        let (x, y) = (now.x - hold.mouse.x, now.y - hold.mouse.y);
        if !hold.moving {
            let still = if self.ui.get_on_link() || hold.small { self.pane.px(DRAG_AFTER) } else { 0 };
            if x.abs().max(y.abs()) <= still {
                return false;
            }
            hold.moving = true;
            self.hold.set(Some(hold));
            self.pane.send(WindowEvent::PointerExited); // so letting go doesn't count as a click
        }
        match hold.grab {
            Grab::Pen => {
                let at = self.on_snap().0;
                if self.sheet.borrow_mut().pen_to(at) {
                    self.stale.set(true);
                }
            }
            Grab::Box(side) => {
                let zoom = self.all.get().1;
                let by = ((x as f32 / zoom).round() as i32, (y as f32 / zoom).round() as i32);
                let least = (self.pane.px(SMALLEST_BOX) as f32 / zoom).ceil() as i32;
                self.set_box(hold.crop.pulled(side, by, self.sheet.borrow().whole(), least));
            }
            Grab::Resize(side) => {
                let pulled = side.pull((hold.size.0 as f32, hold.size.1 as f32), (x as f32, y as f32));
                self.set_width(pulled);
                // The opposite side stays where it is. The window moves while it's drawn, so its new place
                // and its new size show at the same moment.
                let (old, new) = (hold.size, self.size.get());
                let left = if side.0 < 0 { old.0 - new.0 } else { 0 };
                let top = if side.1 < 0 { old.1 - new.1 } else { 0 };
                self.at.set(POINT { x: hold.at.x + left, y: hold.at.y + top });
            }
            Grab::Move => {
                // Over the cat, and when it was small, it's a card in the hand.
                let fed = carry(now, hold.back);
                self.set_mode(if fed || hold.small { PinMode::Held } else { PinMode::Open });
                self.at.set(match hold.small {
                    true => hold.at,
                    false => POINT { x: hold.at.x + x, y: hold.at.y + y },
                });
                self.show_size();
                self.follow();
                let fades = !fed && self.beside().is_some();
                if fades != self.fades.replace(fades) {
                    self.pane.view.request_redraw();
                }
            }
        }
        true
    }

    /// The side of the screen that it would go to if it was let go now.
    fn beside(&self) -> Option<bool> {
        let (at, near) = (mouse(), self.pane.px(AT_SIDE));
        let room = room_at(at);
        // Another screen may go on there. Then the mouse has to be really close to the side.
        let ends =
            |x: i32| unsafe { MonitorFromPoint(POINT { x, y: at.y }, MONITOR_DEFAULTTONULL).is_null() };
        let reach = |ends: bool| if ends { near } else { near / 3 };
        let (ends_left, ends_right) = (ends(room.left - near), ends(room.right + near));
        if at.x < room.left + reach(ends_left) {
            return Some(true);
        }
        if at.x >= room.right - reach(ends_right) {
            return Some(false);
        }
        if self.mode.get() != PinMode::Open {
            return None;
        }
        let frame = self.frame();
        let much = ((frame.right - frame.left) as f32 * OUTSIDE) as i32;
        if ends_left && room.left - frame.left > much {
            return Some(true);
        }
        (ends_right && frame.right - room.right > much).then_some(false)
    }

    /// The mouse button went up. True if that was the end of a drag, and not a click.
    fn let_go(&self, cancelled: bool) -> bool {
        let Some(hold) = self.hold.take() else { return false };
        self.sheet.borrow_mut().pen_up();
        if hold.grab == Grab::Pen {
            self.ui.set_can_undo(true);
            self.stale.set(true);
            self.changed.set(true);
        }
        if !hold.moving || hold.grab != Grab::Move {
            if matches!(hold.grab, Grab::Resize(_)) {
                self.sharpen();
            }
            return hold.moving;
        }
        let (beside, at) = (self.beside().filter(|_| !cancelled), mouse());
        let fed = carried(!cancelled);
        self.fades.set(false);
        self.pane.view.request_redraw();
        if fed || cancelled {
            // Undo puts it back where it was before.
            self.at.set(hold.at);
            if hold.small {
                self.set_mode(PinMode::Small);
            } else {
                self.set_mode(PinMode::Open);
                self.show_size();
            }
            self.follow();
            if fed {
                // Saving takes a moment. It doesn't show up in the old place meanwhile.
                unsafe {
                    ShowWindow(self.pane.hwnd, SW_HIDE);
                    PostMessageW(self.owner, FEED, self.pane.hwnd as WPARAM, 0);
                }
            }
        } else if let Some(left) = beside {
            self.at.set(hold.at);
            self.go_small(Place { left, top: at.y - self.pane.px(SLOT / 2.0), room: room_at(at) });
        } else if hold.small {
            // It was pulled off the side, so it opens right there.
            let (w, h) = self.size.get();
            self.set_mode(PinMode::Open);
            self.show_size();
            self.at.set(POINT { x: at.x - w / 2, y: at.y - h / 2 });
            self.move_inside();
        }
        true
    }

    fn mouse_left(&self) {
        self.pane.mouse_inside.set(false);
        // While its list is open, it stays the way it is.
        let listed = LIST.with_borrow(|list| list.as_ref().is_some_and(|list| list.pin == self.pane.hwnd));
        self.ui.set_hot(listed);
        self.pane.send(WindowEvent::PointerExited);
    }

    /// Windows doesn't always say when the mouse left.
    fn check_mouse(&self) {
        if unsafe { WindowFromPoint(mouse()) } != self.pane.hwnd && self.hold.get().is_none() {
            self.mouse_left();
        }
    }

    /// Handles one message from Windows. None means Windows should do its usual thing.
    fn handle(&self, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let button = PointerEventButton::Left;
        let busy = matches!(self.mode.get(), PinMode::Crop | PinMode::Draw) || self.ui.get_naming();
        match message {
            WM_MOUSEMOVE => {
                if self.pane.mouse_came() {
                    self.ui.set_hot(true);
                    if self.mode.get() == PinMode::Small {
                        self.raise(); // its name may be on top of the next one
                    }
                }
                if !self.drag() {
                    self.pane.send(WindowEvent::PointerMoved { position: self.pane.spot(l) });
                }
            }
            WM_MOUSELEAVE => {
                if self.hold.get().is_none() {
                    self.mouse_left();
                } else {
                    self.pane.mouse_inside.set(false);
                }
            }
            WM_RBUTTONDOWN => close_list(),
            WM_LBUTTONDOWN => {
                let mine = |open: &&Rc<Colours>| open.pin == self.pane.hwnd;
                self.had_colours
                    .set(COLOURS.with_borrow(|open| open.as_ref().filter(mine).map(|open| open.pen)));
                close_list();
                let position = self.pane.spot(l);
                self.pane.send(WindowEvent::PointerMoved { position });
                if !self.ui.get_on_text() {
                    self.name_it(); // a click next to the field is the end of typing
                }
                self.press();
                self.raise();
                unsafe { SetCapture(self.pane.hwnd) };
                self.pane.send(WindowEvent::PointerPressed { position, button });
            }
            WM_LBUTTONUP => {
                let small = self.mode.get() == PinMode::Small;
                let moved = self.let_go(false);
                unsafe { ReleaseCapture() };
                let position = self.pane.spot(l);
                self.pane.send(match moved {
                    true => WindowEvent::PointerMoved { position },
                    false => WindowEvent::PointerReleased { position, button },
                });
                if small && !moved {
                    self.open();
                }
            }
            WM_RBUTTONUP if !busy && self.hold.get().is_none() => self.show_list(),
            WM_MOUSEWHEEL if self.mode.get() == PinMode::Open && self.hold.get().is_none() => {
                self.wheel((w >> 16) as i16 as i32);
            }
            WM_CAPTURECHANGED => {
                if self.hold.get().is_some() {
                    self.let_go(true);
                    self.pane.send(WindowEvent::PointerExited);
                }
            }
            WM_SETCURSOR if l as u16 as u32 == HTCLIENT => {
                let grab = self.hold.get().map(|hold| hold.grab).or_else(|| self.grab());
                let shape = match grab {
                    _ if self.ui.get_on_text() => IDC_IBEAM,
                    _ if self.ui.get_on_link() || self.mode.get() == PinMode::Small => IDC_ARROW,
                    None => IDC_ARROW,
                    Some(Grab::Pen) => IDC_CROSS,
                    Some(Grab::Move) => IDC_SIZEALL,
                    Some(Grab::Resize(side) | Grab::Box(side)) => match side {
                        Side(0, 0) => IDC_SIZEALL,
                        Side(_, 0) => IDC_SIZEWE,
                        Side(0, _) => IDC_SIZENS,
                        Side(x, y) if x == y => IDC_SIZENWSE,
                        _ => IDC_SIZENESW,
                    },
                };
                unsafe { SetCursor(LoadCursorW(null_mut(), shape)) };
                return Some(1);
            }
            WM_MOUSEACTIVATE => {
                let front = unsafe { GetForegroundWindow() };
                self.in_front.set(front);
                // Back to it from another app, which gets the keyboard after this.
                if busy && !is_ours(front) {
                    BEFORE.set(front);
                }
                return Some(if busy { MA_ACTIVATE } else { MA_NOACTIVATE } as LRESULT);
            }
            WM_ACTIVATE => {
                let active = w as u16 as u32 != WA_INACTIVE;
                self.pane.send(WindowEvent::WindowActiveChanged(active));
                if active {
                    unsafe { SetFocus(self.pane.hwnd) };
                } else {
                    keyboard_went(l);
                    self.name_it();
                    COLOURS.take();
                }
            }
            WM_KEYDOWN if w as u16 == VK_ESCAPE && COLOURS.with_borrow(Option::is_some) => {
                COLOURS.take();
            }
            WM_KEYDOWN if w as u16 == VK_ESCAPE => {
                if self.ui.get_naming() {
                    self.ui.set_new_name(self.name());
                }
                self.finish();
            }
            WM_KEYDOWN if w as u16 == VK_RETURN && busy && !self.ui.get_naming() => self.done(),
            WM_KEYDOWN if w as u16 == b'Z' as u16 && held(VK_CONTROL) && self.mode.get() == PinMode::Draw => {
                if self.sheet.borrow().can_undo() {
                    self.undo();
                }
            }
            WM_KEYDOWN | WM_KEYUP | WM_CHAR | WM_SYSKEYDOWN | WM_SYSKEYUP => {
                if !self.ui.get_naming() || !self.keyboard.hear(&self.pane.view, message, w, l) {
                    return None;
                }
            }
            PICKED => {
                if let Some(act) = Act::ALL.get(w) {
                    self.act(*act);
                }
            }
            RECOLOUR => {
                if self.mode.get() == PinMode::Draw && w < 4 {
                    Colours::open(self, w);
                }
            }
            // It was dragged to a screen with another zoom level.
            WM_DPICHANGED => {
                self.pane.follow_zoom(w as u16 as u32);
                self.stale.set(true);
            }
            // A monitor was unplugged, or its size changed.
            WM_DISPLAYCHANGE => {
                self.finish();
                if self.mode.get() == PinMode::Small {
                    let Place { left, top, room } = self.place.get();
                    let x = if left { room.left } else { room.right - 1 };
                    self.go_small(Place { left, top, room: room_at(POINT { x, y: top }) });
                } else {
                    self.move_inside();
                }
            }
            WM_CLOSE => unsafe {
                PostMessageW(self.owner, UNPIN, self.pane.hwnd as WPARAM, 0);
            },
            _ => return None,
        }
        Some(0)
    }
}

impl Drop for Pin {
    fn drop(&mut self) {
        let _ = self.ui.hide();
        unsafe { DestroyWindow(self.pane.hwnd) };
    }
}

unsafe extern "system" fn on_message(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match find(hwnd).and_then(|pin| pin.handle(message, w, l)) {
        Some(answer) => answer,
        None => unsafe { DefWindowProcW(hwnd, message, w, l) },
    }
}

// The list for a right-click

#[derive(Clone, Copy, PartialEq)]
enum Act {
    Open,
    CopyPicture,
    CopyText,
    Save,
    Remind,
    Crop,
    Draw,
    Rename,
    Small,
    Keep,
    Back,
    Unpin,
}

impl Act {
    const ALL: [Act; 12] = [
        Act::Open,
        Act::CopyPicture,
        Act::CopyText,
        Act::Save,
        Act::Remind,
        Act::Crop,
        Act::Draw,
        Act::Rename,
        Act::Small,
        Act::Keep,
        Act::Back,
        Act::Unpin,
    ];

    fn name(self) -> &'static str {
        match self {
            Act::Open => "Open",
            Act::CopyPicture => "Copy picture",
            Act::CopyText => "Copy text",
            Act::Save => "Save as PNG",
            Act::Remind => "Remind me",
            Act::Crop => "Crop",
            Act::Draw => "Draw",
            Act::Rename => "Rename",
            Act::Small => "Make it small",
            Act::Keep => "Keep on the shelf",
            Act::Back => "Back to the shelf",
            Act::Unpin => "Unpin",
        }
    }
}

struct List {
    pane: Pane,
    ui: PinList,
    owner: HWND,
    pin: HWND,
    at: POINT,
}

impl List {
    /// Shows it at the mouse. It closes as soon as something else is clicked.
    fn open(pin: HWND, owner: HWND, first: &[Act], last: &[Act]) {
        LIST.take();
        let Ok(ui) = PinList::new() else { return };
        let Some(pane) = Pane::new(LIST_NAME, on_list_message, 0, mouse()) else { return };
        let hwnd = pane.hwnd;
        let acts: Vec<Act> = first.iter().chain(last).copied().collect();
        ui.set_names(ModelRc::new(VecModel::from_iter(
            acts.iter().map(|act| SharedString::from(act.name())),
        )));
        ui.set_line(first.len() as i32);
        ui.on_pick(move |i| {
            let act = acts.get(i as usize).and_then(|act| Act::ALL.iter().position(|other| other == act));
            // The pin goes first. If it needs the keyboard, it takes that from here.
            unsafe {
                PostMessageW(pin, PICKED, act.unwrap_or(usize::MAX), 0);
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
        });
        ui.on_check_mouse(|| {
            if let Some(list) = LIST.with_borrow(Clone::clone)
                && list.pane.lost_mouse()
            {
                list.ui.set_hot(false);
            }
        });
        // Inside of the screen, and right beside the mouse if there's room.
        let (at, room) = (mouse(), room_at(mouse()));
        let (w, h, rim) = (pane.px(ui.get_canvas_w()), pane.px(ui.get_canvas_h()), pane.px(ui.get_rim()));
        let x = (at.x - rim).min(room.right - w).max(room.left);
        let y = if at.y - rim + h > room.bottom { at.y + rim - h } else { at.y - rim };
        if ui.show().is_err() {
            return;
        }
        LIST.set(Some(Rc::new(List { pane, ui, owner, pin, at: POINT { x, y: y.max(room.top) } })));
    }

    fn draw(&self, style: Style) {
        Look::get(&self.ui).set_dark(style.dark);
        let (at, size) = (self.at, [self.ui.get_canvas_w(), self.ui.get_canvas_h()]);
        let [w, h] = size.map(|side| self.pane.px(side));
        self.pane.draw(RECT { left: at.x, top: at.y, right: at.x + w, bottom: at.y + h }, 1.0);
        if unsafe { IsWindowVisible(self.pane.hwnd) } == 0 {
            let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
            unsafe { SetWindowPos(self.pane.hwnd, self.owner, 0, 0, 0, 0, how) };
            take_keyboard(self.pane.hwnd);
        }
    }

    fn handle(&self, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        if matches!(message, WM_MOUSEMOVE | WM_MOUSELEAVE) {
            self.ui.set_hot(message == WM_MOUSEMOVE);
        }
        match message {
            WM_KEYDOWN if w as u16 == VK_ESCAPE => close_list(),
            WM_ACTIVATE if w as u16 as u32 == WA_INACTIVE => {
                keyboard_went(l);
                unsafe { PostMessageW(self.pane.hwnd, WM_CLOSE, 0, 0) };
            }
            WM_CLOSE | WM_DISPLAYCHANGE => close_list(),
            _ => return self.pane.click(message, l),
        }
        Some(0)
    }
}

impl Drop for List {
    fn drop(&mut self) {
        let _ = self.ui.hide();
        unsafe { DestroyWindow(self.pane.hwnd) };
    }
}

/// And the colours of a pen.
pub fn close_list() {
    COLOURS.take();
    if let Some(list) = LIST.take() {
        give_back_keyboard(list.pane.hwnd);
        if let Some(pin) = find(list.pin) {
            pin.check_mouse();
        }
    }
}

unsafe extern "system" fn on_list_message(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let list = LIST.with_borrow(|list| list.clone().filter(|list| list.pane.hwnd == hwnd));
    match list.and_then(|list| list.handle(message, w, l)) {
        Some(answer) => answer,
        None => unsafe { DefWindowProcW(hwnd, message, w, l) },
    }
}

// Another colour for a pen

/// It never takes the keyboard, so the pin still hears Esc and Enter.
struct Colours {
    pane: Pane,
    ui: PenColours,
    owner: HWND,
    pin: HWND,
    pen: usize,
    left: i32,
    /// Its bottom if it's above the pens, or its top. Then there's room below, and all of the picture shows.
    y: i32,
    above: bool,
}

impl Colours {
    /// It closes as soon as something else is clicked.
    fn open(pin: &Pin, pen: usize) {
        let (area, frame, room) = (pin.area(), pin.frame(), pin.room());
        let Ok(ui) = PenColours::new() else { return };
        let at = POINT { x: frame.left, y: frame.bottom };
        let Some(pane) = Pane::new(COLOURS_NAME, on_colours_message, WS_EX_NOACTIVATE, at) else { return };
        let hwnd = pane.hwnd;
        // What is picked shows on the pin right away, and it's saved as soon as the mouse lets go.
        offer(
            &ui,
            pens()[pen],
            move |new| set_pen(pen, new),
            move |picked| {
                keep_pens();
                if picked {
                    unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
                }
            },
        );
        ui.on_check_mouse(|| {
            if let Some(colours) = COLOURS.with_borrow(Clone::clone)
                && colours.pane.lost_mouse()
            {
                colours.ui.set_hot(false);
            }
        });
        // There has to be room for all colours, so it doesn't jump when they open.
        let (rim, apart) = (pane.px(ui.get_rim()), pane.px(APART));
        let (wide, tall) = (pane.px(ui.get_canvas_w()), pane.px(ui.get_most_h()));
        let above = frame.bottom + apart + tall - 2 * rim > room.bottom;
        let y = match above {
            true => (area.top + pin.pane.px(pin.ui.get_bar_y()) - apart + rim).max(room.top + tall - rim),
            false => frame.bottom + apart - rim,
        };
        let left = (frame.left - rim).min(room.right + rim - wide).max(room.left - rim);
        if ui.show().is_ok() {
            let (owner, pin) = (pin.owner, pin.pane.hwnd);
            COLOURS.set(Some(Rc::new(Colours { pane, ui, owner, pin, pen, left, y, above })));
        }
    }

    fn draw(&self, style: Style) {
        Look::get(&self.ui).set_dark(style.dark);
        let [w, h] = [self.ui.get_canvas_w(), self.ui.get_canvas_h()].map(|side| self.pane.px(side));
        let top = if self.above { self.y - h } else { self.y };
        self.pane.draw(RECT { left: self.left, top, right: self.left + w, bottom: top + h }, 1.0);
        if unsafe { IsWindowVisible(self.pane.hwnd) } == 0 {
            let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
            unsafe { SetWindowPos(self.pane.hwnd, self.owner, 0, 0, 0, 0, how) };
        }
    }

    fn handle(&self, message: u32, l: LPARAM) -> Option<LRESULT> {
        if matches!(message, WM_MOUSEMOVE | WM_MOUSELEAVE) {
            self.ui.set_hot(message == WM_MOUSEMOVE);
        }
        match message {
            WM_MOUSEACTIVATE => return Some(MA_NOACTIVATE as LRESULT),
            WM_CLOSE | WM_DISPLAYCHANGE => _ = COLOURS.take(),
            _ => return self.pane.click(message, l),
        }
        Some(0)
    }
}

impl Drop for Colours {
    fn drop(&mut self) {
        let _ = self.ui.hide();
        unsafe { DestroyWindow(self.pane.hwnd) };
    }
}

unsafe extern "system" fn on_colours_message(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let colours = COLOURS.with_borrow(|colours| colours.clone().filter(|colours| colours.pane.hwnd == hwnd));
    match colours.and_then(|colours| colours.handle(message, l)) {
        Some(answer) => answer,
        None => unsafe { DefWindowProcW(hwnd, message, w, l) },
    }
}
