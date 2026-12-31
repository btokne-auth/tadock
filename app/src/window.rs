//! The see-through window TaDock lives in.
//!
//! Slint draws the notch into a picture in memory, without the graphics card, and `picture.rs` puts
//! that on the screen. This file looks after the window: the mouse, the keyboard, when to show, and
//! when to stay out of the way.

use crate::aim::{self, AIM, Aim};
use crate::clipboard::{TooLong, copy, paste};
use crate::computer::{
    Alarm, Laptop, finish_writing, folder, lost_pictures, message_open, say_sorry, shot_of, wide,
};
use crate::convert::News;
use crate::full_screen::{FullScreen, class};
use crate::keyboard::{Keyboard, held, is_held_key};
use crate::picture::Picture;
use crate::pin::{self, FEED, Pin, REMIND, Style, UNPIN};
use crate::pinned::{Pixels, Reminded, ToPin};
use crate::reader::{Shot, Words, ask};
use crate::reminders::{Computer as _, Desk, Wish};
use crate::shelf::Load;
use crate::show::{Answer, SHOWN};
use crate::turned::turned;
use crate::{Ask, Look, Mode, Settings, Snap, TaDock, Turned, drag, drop};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Clipboard, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, PlatformError};
use std::cell::{Cell, OnceCell, RefCell};
use std::mem::{size_of, zeroed};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};
use tadock_core::pinned::Pen;
use tadock_core::store::{Opened, Shelved, Store, What};
use tadock_core::{Keys, Moment};
use windows_sys::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, WAIT_OBJECT_0, WPARAM,
};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DwmFlush, DwmSetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::{ABM_NEW, ABM_REMOVE, ABN_FULLSCREENAPP, APPBARDATA, SHAppBarMessage};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const NAME: &str = "TaDock";
/// Windows sends this when another app goes full screen, or leaves it.
const FULL_SCREEN: u32 = WM_APP + 1;
/// Runs while an app may be full screen, and once after another window comes to the front.
const LOOK_AGAIN_TIMER: usize = 1;
/// Follows what is dragged, but only until the mouse button is let go. How often, in milliseconds.
const WATCH_TIMER: usize = 2;
const WATCH_EVERY: u32 = 33;
/// While something is pulled off the shelf, Windows doesn't come back to the usual loop, so this draws.
const FRAME_TIMER: usize = 3;
const FRAME_EVERY: u32 = 15;
/// Someone clicked Snap.
const START_SNAP: u32 = WM_APP + 3;
/// Windows is done reading the text in a snap.
const READ_DONE: u32 = WM_APP + 4;
/// Someone clicked Pin on the card of a snap, or Undo after Unpin. (WM_APP + 5 is Unpin.)
const PIN: u32 = WM_APP + 6;
pub const PIN_AGAIN: u32 = WM_APP + 7;
/// The user closed a message from TaDock.
pub const MESSAGE_CLOSED: u32 = WM_APP + 8;
/// How a conversion is going, and the files that were picked. Both come from another thread.
pub const NEWS: u32 = WM_APP + 9;
pub const CHOSEN: u32 = WM_APP + 10;
/// Something is pulled off the shelf.
const PULL: u32 = WM_APP + 11;
/// Someone clicked a pin on the shelf. (WM_APP + 12 puts one there.)
const PIN_FED: u32 = WM_APP + 13;
/// The picture of a reminder is ready to show, or it couldn't be saved. (WM_APP + 14 is a page of a pin, and
/// WM_APP + 17 is a reminder about one.) Both come
/// from another thread.
pub const DRAWN: u32 = WM_APP + 15;
pub const LOST: u32 = WM_APP + 16;
/// Windows sends this when the mouse leaves the window.
pub const WM_MOUSELEAVE: u32 = 0x02A3;
/// Ctrl + Alt + Q opens TaDock from anywhere, and Ctrl + Alt + W starts a snap.
const SHORTCUT: i32 = 1;
const SNAP_SHORTCUT: i32 = 2;
/// How far the mouse has to move before a click on the cat becomes a slide.
const SLIDE_AFTER: f32 = 6.0;
/// Space kept between TaDock and the sides of the screen.
pub const EDGE: f32 = 8.0;

thread_local!(static NOTCH: OnceCell<Rc<Notch>> = const { OnceCell::new() });
thread_local!(static VIEW: Cell<Option<Rc<MinimalSoftwareWindow>>> = const { Cell::new(None) });
// What the mouse is about to pull off the shelf, and what is about to be pinned again.
thread_local!(static PULLED: RefCell<Option<Load>> = const { RefCell::new(None) });
thread_local!(static PINNED: RefCell<Option<ToPin>> = const { RefCell::new(None) });
/// TaDock's windows are left out when the screen is shared or recorded.
static UNSEEN: AtomicBool = AtomicBool::new(false);

/// What Slint asks from the computer: a window, a clock and the clipboard.
struct Computer {
    started: Instant,
}

impl Platform for Computer {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let view = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
        VIEW.set(Some(view.clone()));
        Ok(view)
    }
    fn duration_since_start(&self) -> Duration {
        self.started.elapsed()
    }
    fn click_interval(&self) -> Duration {
        Duration::from_millis(unsafe { GetDoubleClickTime() } as u64)
    }
    fn set_clipboard_text(&self, text: &str, clipboard: Clipboard) {
        if matches!(clipboard, Clipboard::DefaultClipboard) {
            copy(our_window(), text);
        }
    }
    fn clipboard_text(&self, clipboard: Clipboard) -> Option<String> {
        if !matches!(clipboard, Clipboard::DefaultClipboard) {
            return None;
        }
        match paste(our_window()) {
            Ok(text) => Some(text).filter(|text| !text.is_empty()),
            Err(TooLong) => {
                say_sorry(
                    "That's too much text to paste here. TaDock takes up to 100,000 letters at a time.",
                );
                None
            }
        }
    }
}

/// What Slint draws the newest screen with. It's there right after that screen is made.
pub fn newest_view() -> Rc<MinimalSoftwareWindow> {
    VIEW.take().expect("Slint didn't ask for a window")
}

/// The mouse button is held down on the cat.
#[derive(Clone, Copy)]
struct Grab {
    from: i32,
    place: i32,
    sliding: bool,
}

struct Notch {
    hwnd: HWND,
    ui: TaDock,
    desk: Rc<Desk>,
    alarm: Alarm,
    folder: PathBuf,
    view: Rc<MinimalSoftwareWindow>,
    picture: RefCell<Picture>,
    /// The picture is new, so everything has to be drawn once.
    fresh: Cell<bool>,
    /// The cat moved, so the window has to follow even if nothing was redrawn.
    moved: Cell<bool>,
    /// The main screen, without the taskbar.
    screen: Cell<RECT>,
    scale: Cell<f32>,
    /// How far the cat sits from the middle of the screen, in pixels.
    place: Cell<i32>,
    grab: Cell<Option<Grab>>,
    mouse_inside: Cell<bool>,
    in_use: Cell<bool>,
    /// The frozen screen, while a box is being dragged on it.
    aim: RefCell<Option<Rc<Aim>>>,
    /// TaDock steps aside while the mouse draws the box.
    dragging: Cell<bool>,
    /// The words in the last snap, once they are read.
    words: RefCell<Option<Receiver<Words>>>,
    /// The picture in it and where it was, in case it gets pinned.
    shot: RefCell<Option<(Arc<Shot>, POINT)>>,
    /// The last key was for a shortcut in the settings, so its letter isn't typed anywhere.
    deaf: Cell<bool>,
    /// Only Ctrl, Alt, Shift or the Windows key so far.
    alone: Cell<bool>,
    /// The pin that was just taken off, for as long as there is an Undo.
    unpinned: RefCell<Option<Rc<Pin>>>,
    /// TaDock was asked for with a shortcut, so it shows even over a full screen app.
    asked: Cell<bool>,
    /// Knows when to stay out of the way.
    full_screen: FullScreen,
    /// "Hide for 1 hour": until when.
    away: Cell<Option<Moment>>,
    /// The app that was in use before TaDock opened, to go back to it after.
    app_before: Cell<HWND>,
    keyboard: Keyboard,
    /// Messages that Windows gives a number to while running.
    wake: u32,
    taskbar_back: u32,
}

pub fn run() {
    std::panic::set_hook(Box::new(|problem| {
        let text =
            format!("TaDock had a problem and has to close.\n\nPlease send a picture of this:\n{problem}");
        // On its own thread, so nothing else in TaDock goes on while this is open.
        let message = std::thread::spawn(move || unsafe {
            let (text, name) = (wide(&text), wide(NAME));
            MessageBoxW(null_mut(), text.as_ptr(), name.as_ptr(), MB_ICONWARNING | MB_TOPMOST)
        });
        let _ = message.join();
    }));

    unsafe {
        // Only one TaDock at a time. Starting it again opens the one already running.
        CreateMutexW(null(), 0, wide(r"Local\TaDock").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let running = FindWindowW(wide(NAME).as_ptr(), null());
            if !running.is_null() {
                AllowSetForegroundWindow(ASFW_ANY);
                PostMessageW(running, message_named("TaDockOpen"), 0, 0);
            }
            return;
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let Some((folder, store, opened)) = open_reminders() else { return };

    let computer = Computer { started: Instant::now() };
    slint::platform::set_platform(Box::new(computer)).expect("Slint was already set up");
    let ui = TaDock::new().expect("the notch could not be made");
    let desk = Desk::new(&ui, store, Rc::new(Laptop));

    let notch = Rc::new(Notch {
        hwnd: make_window(),
        place: Cell::new(desk.place()),
        ui,
        desk,
        alarm: Alarm::new(),
        folder,
        view: newest_view(),
        picture: RefCell::new(Picture::new(2, 2)),
        fresh: Cell::new(true),
        moved: Cell::new(true),
        screen: Cell::new(unsafe { zeroed() }),
        scale: Cell::new(1.0),
        grab: Cell::new(None),
        mouse_inside: Cell::new(false),
        in_use: Cell::new(false),
        aim: RefCell::new(None),
        dragging: Cell::new(false),
        words: RefCell::new(None),
        shot: RefCell::new(None),
        unpinned: RefCell::new(None),
        deaf: Cell::new(false),
        alone: Cell::new(false),
        asked: Cell::new(false),
        full_screen: FullScreen::default(),
        away: Cell::new(None),
        app_before: Cell::new(null_mut()),
        keyboard: Keyboard::default(),
        wake: message_named("TaDockOpen"),
        taskbar_back: message_named("TaskbarCreated"),
    });
    let _ = NOTCH.with(|n| n.set(notch.clone()));
    notch.connect();
    notch.look_around();
    notch.ui.show().expect("the notch could not be shown");
    notch.watch_full_screen(ABM_NEW);
    drop::listen(notch.hwnd);
    unsafe {
        // Windows calls this each time another window comes to the front. Nothing runs in between.
        let how = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        let event = EVENT_SYSTEM_FOREGROUND;
        SetWinEventHook(event, event, null_mut(), Some(another_window), 0, 0, how);
        // And each time a window holds on to the mouse. That's how TaDock knows that something is dragged.
        let (from, to) = (EVENT_SYSTEM_CAPTURESTART, EVENT_SYSTEM_CAPTUREEND);
        SetWinEventHook(from, to, null_mut(), Some(mouse_held), 0, 0, how);
        ShowWindow(notch.hwnd, SW_SHOWNOACTIVATE);
    }
    notch.desk.use_shortcuts();
    notch.desk.use_sharing();
    // Pictures that the list doesn't know, because it was damaged.
    let known = if opened == Opened::Fine { None } else { notch.desk.pictures() };
    let lost = known.map(|known| lost_pictures(&known)).unwrap_or_default();
    match opened {
        Opened::Fine => {}
        Opened::FromBackup => say_sorry(
            "The file with your reminders was damaged, so TaDock went back to an earlier copy.\n\n\
             Please check if something new is missing.",
        ),
        Opened::StartedOver => say_sorry(&format!(
            "The file with your reminders was damaged, and there was no copy of it yet. The list starts empty.\n\n\
             The damaged file is still in {}.",
            notch.folder.display()
        )),
    }
    notch.time_to_look();
    notch.desk.check_shelf(&lost);
    notch.keep_running();
}

/// Opens the saved reminders. Right after signing in, another program may still be holding the
/// file, so this keeps trying for a few seconds.
fn open_reminders() -> Option<(PathBuf, Store, Opened)> {
    let mut why = "Windows didn't say where to save them.".to_string();
    if let Some(folder) = folder() {
        for _ in 0..5 {
            match Store::open(&folder) {
                Ok((store, opened)) => return Some((folder, store, opened)),
                Err(problem) => why = problem.to_string(),
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }
    let text = format!(
        "TaDock can't open your reminders right now, so it will close. Nothing was deleted.\n\n\
         Please try again in a minute.\n\n{why}"
    );
    unsafe {
        MessageBoxW(null_mut(), wide(&text).as_ptr(), wide(NAME).as_ptr(), MB_ICONWARNING | MB_TOPMOST)
    };
    None
}

fn make_window() -> HWND {
    unsafe {
        let app = GetModuleHandleW(null());
        let name = wide(NAME);
        let mut class: WNDCLASSEXW = zeroed();
        class.cbSize = size_of::<WNDCLASSEXW>() as u32;
        class.lpfnWndProc = Some(on_message);
        class.hInstance = app;
        class.lpszClassName = name.as_ptr();
        RegisterClassExW(&class);
        // On top of other windows, with no button on the taskbar and no title bar.
        let kind = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
        let hwnd = CreateWindowExW(
            kind,
            name.as_ptr(),
            name.as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            app,
            null(),
        );
        assert!(!hwnd.is_null(), "Windows could not make the window");
        no_fading(hwnd);
        hwnd
    }
}

/// Showing and hiding happens at once. A snap has to be sure that TaDock is out of the picture.
pub fn no_fading(hwnd: HWND) {
    let yes: i32 = 1;
    let size = size_of::<i32>() as u32;
    unsafe {
        DwmSetWindowAttribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED as u32, (&raw const yes).cast(), size)
    };
}

impl Notch {
    /// Connects the buttons on the panel to the code.
    fn connect(self: &Rc<Self>) {
        let me = Rc::downgrade(self);
        let with = move |act: fn(&Notch)| {
            let me = me.clone();
            move || {
                if let Some(notch) = me.upgrade() {
                    act(&notch);
                }
            }
        };
        self.ui.global::<Turned>().on_path(|path, way, w, h| turned(&path, way, (w, h)).into());
        self.ui.on_check_mouse(with(|n| {
            if unsafe { WindowFromPoint(mouse()) } != n.hwnd {
                n.mouse_inside.set(false);
                n.send(WindowEvent::PointerExited);
            }
        }));
        self.ui.on_hide_for_an_hour(with(|n| {
            let back = Laptop.now().plus(60);
            n.away.set(Some(back));
            n.alarm.set(back);
            n.show_or_hide();
        }));
        self.ui.on_quit(with(|n| unsafe {
            DestroyWindow(n.hwnd);
        }));
        // These change windows, so they wait until this click is over.
        let snap = self.ui.global::<Snap>();
        snap.on_pin(with(|n| unsafe {
            PostMessageW(n.hwnd, PIN, 0, 0);
        }));
        snap.on_start(with(|n| unsafe {
            PostMessageW(n.hwnd, START_SNAP, 0, 0);
        }));
        snap.on_again(with(|n| {
            n.desk.drop_snap(); // the box was wrong, so nobody wants this one
            unsafe { PostMessageW(n.hwnd, START_SNAP, 0, 0) };
        }));
        snap.on_cancel(with(|n| unsafe {
            PostMessageW(n.hwnd, AIM, aim::STOPPED, 0);
        }));
    }

    /// Runs until TaDock quits. While nothing happens it sleeps, and uses no processor at all.
    fn keep_running(&self) {
        let mut message: MSG = unsafe { zeroed() };
        loop {
            unsafe {
                while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if message.message == WM_QUIT {
                        return;
                    }
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
            slint::platform::update_timers_and_animations();
            self.follow_mode();
            self.fit(true);
            self.draw();
            pin::draw_all(self.style());
            if self.view.has_active_animations() || pin::any_moves() {
                // Wait for the screen's next frame. The short sleep is for computers that don't wait.
                let asked = Instant::now();
                unsafe { DwmFlush() };
                std::thread::sleep(Duration::from_millis(6).saturating_sub(asked.elapsed()));
                continue;
            }
            // Everything stopped moving, so give back the room it no longer needs.
            self.fit(false);
            self.draw();
            if let Some(next) = self.desk.next_wake() {
                self.alarm.set(self.away.get().unwrap_or(next));
            }
            let wait = slint::platform::duration_until_next_timer_update()
                .map_or(u32::MAX, |d| d.as_millis().min(u32::MAX as u128 - 1) as u32 + 1);
            let woke = unsafe {
                MsgWaitForMultipleObjectsEx(1, &self.alarm.0, wait, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
            };
            if woke == WAIT_OBJECT_0 {
                self.time_to_look();
            }
        }
    }

    /// How pins look.
    fn style(&self) -> Style {
        let look = self.ui.global::<Look>();
        let paw = self.ui.global::<Settings>().get_paw();
        let pens = self.desk.pens();
        Style { dark: look.get_dark(), calm: look.get_calm(), cat: look.get_cat(), paw, pens }
    }

    /// The alarm rang, the laptop woke up, or its clock was changed.
    fn time_to_look(&self) {
        let now = Laptop.now();
        match self.away.get() {
            // Not yet. If the clock was set back, it's still an hour at most.
            Some(back) if back > now => {
                let back = back.min(now.plus(60));
                self.away.set(Some(back));
                self.alarm.set(back);
            }
            Some(_) => self.come_back(),
            None => self.desk.check("While your laptop was off"),
        }
        self.desk.tidy_up(&self.folder);
    }

    /// The hour is over, or the user wants the cat back sooner.
    fn come_back(&self) {
        if self.away.take().is_some() {
            self.show_or_hide();
            self.desk.check("While TaDock was hidden");
        }
    }

    /// Reads the screen, its zoom level, and the colours and animations picked in Windows.
    fn look_around(&self) {
        unsafe {
            let mut screen: MONITORINFO = zeroed();
            screen.cbSize = size_of::<MONITORINFO>() as u32;
            let main = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
            GetMonitorInfoW(main, &mut screen);
            self.screen.set(screen.rcWork);
            let scale = GetDpiForWindow(self.hwnd).max(96) as f32 / 96.0;
            self.ui.set_screen_w((screen.rcWork.right - screen.rcWork.left) as f32 / scale);
            self.ui.set_screen_h((screen.rcWork.bottom - screen.rcWork.top) as f32 / scale);
            if scale != self.scale.replace(scale) || self.fresh.get() {
                self.fresh.set(true);
                self.view.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });
            }
            let mut animate: i32 = 1;
            SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut animate).cast(), 0);
            let look = self.ui.global::<Look>();
            look.set_calm(animate == 0);
        }
        self.desk.follow_look();
        self.put(self.place.get());
        self.moved.set(true);
        self.view.request_redraw();
    }

    fn px(&self, size: f32) -> i32 {
        (size * self.scale.get()).round() as i32
    }

    /// The furthest something this wide can sit from the middle and still be inside the screen.
    fn furthest(&self, wide: i32) -> i32 {
        let screen = self.screen.get();
        ((screen.right - screen.left - wide) / 2 - self.px(EDGE)).max(0)
    }

    fn put(&self, place: i32) {
        let most = self.furthest(self.px(64.0));
        let place = place.clamp(-most, most);
        if place != self.place.replace(place) {
            self.moved.set(true);
        }
    }

    /// Gives the window just enough room for what it shows. Wide panels move back inside the screen.
    fn fit(&self, only_grow: bool) {
        let scale = self.scale.get();
        let most = self.furthest(self.px(self.ui.get_goal_w()));
        let place = self.place.get();
        let shift = (place.clamp(-most, most) - place) as f32 / scale;
        if shift != self.ui.get_shift() {
            self.ui.set_shift(shift);
        }
        let (w, h) = {
            let now = self.picture.borrow();
            // Always an even width, so the middle never falls between two pixels.
            let w = (self.ui.get_canvas_w() * scale / 2.0).ceil() as i32 * 2;
            let h = (self.ui.get_canvas_h() * scale).ceil() as i32;
            let (w, h) = if only_grow { (w.max(now.w), h.max(now.h)) } else { (w, h) };
            if (w, h) == (now.w, now.h) {
                return;
            }
            (w, h)
        };
        self.picture.replace(Picture::new(w, h));
        self.fresh.set(true);
        self.view.set_size(PhysicalSize::new(w as u32, h as u32));
        self.view.request_redraw();
    }

    /// Draws what changed and hands the picture to Windows.
    fn draw(&self) {
        let mut picture = self.picture.borrow_mut();
        let mut changed = picture.whole();
        let drew = self.view.draw_if_needed(|renderer| {
            let fresh = self.fresh.replace(false);
            if fresh {
                renderer.set_repaint_buffer_type(RepaintBufferType::NewBuffer);
            }
            let row = picture.w as usize;
            let area = renderer.render(picture.pixels(), row);
            if fresh {
                renderer.set_repaint_buffer_type(RepaintBufferType::ReusedBuffer);
            } else {
                let (from, size) = (area.bounding_box_origin(), area.bounding_box_size());
                changed = RECT {
                    left: from.x,
                    top: from.y,
                    right: from.x + size.width as i32,
                    bottom: from.y + size.height as i32,
                };
            }
        });
        if !drew && !self.moved.get() {
            return;
        }
        if self.moved.replace(false) {
            changed = picture.whole();
        }
        let screen = self.screen.get();
        let middle = (screen.left + screen.right) / 2 + self.place.get();
        picture.show(self.hwnd, POINT { x: middle - picture.w / 2, y: screen.top }, changed);
    }

    /// Opening takes the keyboard. Closing gives it back to the app that had it.
    fn follow_mode(&self) {
        // A picture takes room, so it goes as soon as nothing can ask for it again.
        match self.ui.get_mode() {
            Mode::Aim | Mode::Snapped | Mode::Edit | Mode::Said => {}
            _ if self.desk.snap_waits() => {}
            _ => {
                self.shot.take();
            }
        }
        if self.ui.get_mode() != Mode::Said {
            self.unpinned.take();
        }
        if self.asked.get() && self.ui.get_small() {
            self.asked.set(false); // done with TaDock
            if self.full_screen.hides_it() {
                self.show_or_hide();
            }
        }
        // The line that says what to press also shows if the browser takes the whole screen.
        if self.ui.get_mode() == Mode::Guide && !self.asked.replace(true) && self.full_screen.hides_it() {
            self.show_or_hide();
        }
        let in_use = self.ui.get_takes_keys() || self.ui.get_menu();
        if in_use == self.in_use.replace(in_use) {
            return;
        }
        unsafe {
            if in_use {
                let front = GetForegroundWindow();
                if front != self.hwnd {
                    self.app_before.set(front);
                    SetForegroundWindow(self.hwnd);
                }
                SetFocus(self.hwnd);
                // Windows doesn't always give the keyboard away, for example after a file was dropped.
                if self.ui.get_stays_open() && GetForegroundWindow() != self.hwnd {
                    self.ui.set_aside(true);
                }
            } else {
                let before = self.app_before.replace(null_mut());
                // The calendar opens right now. Windows only lets it come to the front if TaDock is there until then.
                let opens = self.ui.get_mode() == Mode::Guide && self.ui.global::<Ask>().get_opens();
                if GetForegroundWindow() == self.hwnd && !before.is_null() && !opens {
                    SetForegroundWindow(before);
                }
            }
        }
    }

    /// Asks Windows to tell us when an app goes full screen. No checking on a timer needed.
    fn watch_full_screen(&self, what: u32) {
        unsafe {
            let mut us: APPBARDATA = zeroed();
            us.cbSize = size_of::<APPBARDATA>() as u32;
            us.hWnd = self.hwnd;
            us.uCallbackMessage = FULL_SCREEN;
            SHAppBarMessage(what, &mut us);
        }
    }

    /// Another window came to the front. Some only move up a moment later, so look twice.
    fn another_window(&self) {
        self.check_full_screen();
        self.stay_on_top();
        unsafe { SetTimer(self.hwnd, LOOK_AGAIN_TIMER, 200, None) };
    }

    /// Windows spoke up, another window came to the front, or it's time to look again.
    fn check_full_screen(&self) {
        let frozen = self.aim.borrow().as_ref().map(|aim| aim.window());
        let changed = self.full_screen.look(self.hwnd, frozen);
        unsafe {
            match self.full_screen.look_again() {
                Some(wait) => SetTimer(self.hwnd, LOOK_AGAIN_TIMER, wait, None),
                None => KillTimer(self.hwnd, LOOK_AGAIN_TIMER) as usize,
            };
        }
        if changed {
            if self.full_screen.hides_it() {
                self.full_screen.write_down(&self.folder, &Laptop.now().to_string());
            }
            self.show_or_hide();
        }
    }

    /// Hides for a full screen app, or for an hour. Comes back on top after it.
    fn show_or_hide(&self) {
        let hide = self.has_to_hide();
        self.ui.set_hidden(hide);
        if !hide {
            self.desk.show_cards();
        }
        unsafe { ShowWindow(self.hwnd, if hide { SW_HIDE } else { SW_SHOWNOACTIVATE }) };
        self.stay_on_top();
    }

    fn has_to_hide(&self) -> bool {
        let behind = self.full_screen.hides_it() && !self.asked.get();
        behind || self.away.get().is_some() || self.dragging.get()
    }

    /// Above every other window, also the ones that opened later.
    fn stay_on_top(&self) {
        if !self.has_to_hide() {
            let same = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            unsafe { SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, same) };
        }
    }

    /// Something is dragged from one app to another, somewhere on the screen. The eyes follow it.
    fn watch_drag(&self, on: bool) {
        if on && !self.has_to_hide() {
            unsafe { SetTimer(self.hwnd, WATCH_TIMER, WATCH_EVERY, None) };
            if self.ui.get_small() {
                self.stay_on_top(); // Windows 11 can open a tray up here when a file is dragged
            }
            self.watch_mouse();
        } else {
            unsafe { KillTimer(self.hwnd, WATCH_TIMER) };
            self.desk.watch(None);
        }
    }

    fn watch_mouse(&self) {
        let at = mouse();
        self.desk.watch(Some(on_panel(self, at.x, at.y)));
    }

    /// Something is pulled off the shelf. Windows takes over until the mouse button goes up.
    fn pull(&self) {
        let Some(load) = PULLED.take() else { return };
        self.send(WindowEvent::PointerExited); // so letting go doesn't count as a click
        unsafe {
            ReleaseCapture();
            SetTimer(self.hwnd, FRAME_TIMER, FRAME_EVERY, None);
        }
        let taken = drag::pull(&load);
        unsafe { KillTimer(self.hwnd, FRAME_TIMER) };
        if self.ui.get_small() {
            self.watch_drag(false);
            if !taken {
                self.desk.nobody_took_it();
            }
        }
    }

    /// While the mouse is still on the panel, letting go changes nothing. Outside of it, TaDock makes room
    /// for whatever is behind it, and the eyes follow.
    fn pulled_along(&self) {
        if !self.ui.get_small() && unsafe { WindowFromPoint(mouse()) } != self.hwnd {
            self.ui.invoke_fold();
            self.watch_drag(true);
        }
    }

    /// Freezes the screen, so a box can be dragged on it. Asked for again, it stops.
    fn start_snap(&self) {
        if self.stop_snap() {
            return;
        }
        self.words.take(); // the one before may still be read, but it's too late now
        self.come_back();
        let front = unsafe { GetForegroundWindow() };
        let before = if front == self.hwnd { self.app_before.get() } else { front };
        match self.ui.get_mode() {
            // What waits for an answer comes back after this.
            Mode::Ask | Mode::Guide | Mode::Due => self.ui.set_mode(Mode::Rest),
            _ if !self.ui.get_small() => self.ui.invoke_fold(),
            _ => {}
        }
        self.desk.shelve_snap();
        self.shot.take();
        // Two frames after hiding, TaDock is out of the picture. The sleep is for computers that don't wait.
        let hid = Instant::now();
        unsafe {
            ShowWindow(self.hwnd, SW_HIDE);
            DwmFlush();
            DwmFlush();
        }
        std::thread::sleep(Duration::from_millis(40).saturating_sub(hid.elapsed()));
        if let Some(aim) = Aim::open(self.hwnd, before, self.scale.get()) {
            self.aim.replace(Some(aim));
            self.asked.set(true);
            self.ui.global::<Snap>().set_reading(false);
            self.ui.set_menu(false);
            self.ui.set_mode(Mode::Aim);
        }
        self.show_or_hide();
    }

    /// Esc, Cancel, or another app came up. True if a box was being dragged.
    fn stop_snap(&self) -> bool {
        let Some(aim) = self.aim.take() else { return false };
        aim.close();
        self.desk.watch(None);
        self.dragging.set(false);
        self.desk.card_over();
        self.show_or_hide();
        true
    }

    /// The box is done. Lets Windows read what's in it, while TaDock goes on.
    fn read_snap(&self) {
        let Some(aim) = self.aim.take() else { return };
        let shot = aim.shot();
        aim.close();
        self.desk.watch(None);
        self.dragging.set(false);
        self.show_or_hide();
        let Some((shot, at)) = shot else { return self.desk.card_over() };
        let shot = Arc::new(shot);
        self.shot.replace(Some((shot.clone(), at)));
        self.ui.global::<Snap>().set_reading(true);
        let (send, words) = channel();
        self.words.replace(Some(words));
        let window = self.hwnd as usize;
        std::thread::spawn(move || {
            let _ = send.send(ask(&shot));
            unsafe { PostMessageW(window as HWND, READ_DONE, 0, 0) };
        });
    }

    fn read_done(&self) {
        // Nothing here yet means that this was an older snap.
        let words = self.words.borrow().as_ref().and_then(|words| words.try_recv().ok());
        let Some(words) = words else { return };
        self.words.take();
        if self.ui.get_mode() != Mode::Aim {
            return; // closed in the meantime
        }
        match words {
            Some(words) => self.desk.snap(&words),
            // It can still be pinned, or used for a reminder.
            None => {
                self.desk.snap(&[]);
                say_sorry(
                    "Windows couldn't read that.\n\nIf this keeps happening, open Settings, Time & language, \
                     Language & region, and add English. That is what Windows reads text with.",
                );
            }
        }
    }

    /// The picture stays on the screen, right where the box was.
    fn pin_snap(&self) {
        if pin::is_full() {
            return self.desk.too_many_pins();
        }
        let Some((shot, at)) = self.shot.take() else { return };
        let name = self.ui.global::<Snap>().get_name();
        pin::add(self.hwnd, &shot, at, &name, &self.desk.snap_text(), self.style());
        self.desk.drop_snap();
        self.desk.card_over();
    }

    /// Something from the shelf goes back there, with everything that was done to it. Anything else is gone.
    fn unpin(&self, window: HWND) {
        if !(pin::goes_back(window) && self.feed(window)) {
            let pin = pin::take_off(window);
            self.unpinned.replace(pin.filter(|pin| self.desk.unpinned(&pin.name())));
        }
    }

    /// A pin goes on the shelf, and off the screen. False if that didn't work, so it's still there.
    fn feed(&self, window: HWND) -> bool {
        let fed = self.desk.feed(pin::keep(window).as_ref());
        match fed {
            Some(undo) => _ = self.unpinned.replace(pin::take_off(window).filter(|_| undo)),
            None => pin::stays(window),
        }
        fed.is_some()
    }

    /// Opens the calendar for a reminder about a pin. The picture of a snap is saved with it, the same way as the
    /// one of a new snap.
    fn remind_pin(&self, window: HWND) {
        let Some(what) = pin::to_remind(window) else { return };
        self.come_back();
        if let Reminded::Snap { picture, .. } = &what {
            self.desk.put_away_open();
            self.desk.shelve_snap();
            self.shot.replace(Some((Arc::new(shot_of(picture)), mouse())));
        }
        self.desk.remind_pin(&what);
        self.asked.set(true);
        self.show_or_hide();
    }

    /// TaDock closes, or the laptop does. The same as pressing the x on every pin, but nobody sees it anymore.
    fn put_all_back(&self) {
        self.desk.shelve_snap();
        for window in pin::all() {
            if pin::goes_back(window)
                && let Some(feed) = pin::keep(window)
            {
                self.desk.feed_quietly(&feed);
            }
        }
        pin::take_all_off();
        self.unpinned.take();
        finish_writing();
    }

    /// Something from the shelf goes on the screen.
    fn pin_fed(&self) {
        if let Some(what) = PINNED.take()
            && let Some((row, why)) = pin::add_from_shelf(self.hwnd, what, self.style())
        {
            self.desk.pinned(row, why);
        }
    }

    fn send(&self, event: WindowEvent) {
        self.view.dispatch_event(event);
    }

    fn spot(&self, l: LPARAM) -> LogicalPosition {
        let (x, y) = (l as i16 as f32, (l >> 16) as i16 as f32);
        LogicalPosition::new(x / self.scale.get(), y / self.scale.get())
    }

    /// Follows the mouse while the button is held. True while the cat is being slid.
    fn slide(&self) -> bool {
        let Some(mut grab) = self.grab.get() else { return false };
        let x = mouse().x;
        if !grab.sliding && (x - grab.from).abs() < self.px(SLIDE_AFTER) {
            return false;
        }
        if !grab.sliding {
            grab.sliding = true;
            self.grab.set(Some(grab));
            self.ui.set_sliding(true);
            self.send(WindowEvent::PointerExited); // so letting go doesn't count as a click
        }
        self.put(grab.place + x - grab.from);
        true
    }

    /// The mouse button went up. True if that was the end of a slide.
    fn let_go(&self) -> bool {
        let slid = self.grab.take().is_some_and(|g| g.sliding);
        if slid {
            self.desk.remember_place(self.place.get());
        }
        self.ui.set_sliding(false);
        slid
    }

    /// Handles one message from Windows. None means Windows should do its usual thing.
    fn handle(&self, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match message {
            WM_MOUSEMOVE => {
                if !self.mouse_inside.replace(true) {
                    say_when_it_leaves(self.hwnd);
                }
                if !self.slide() {
                    self.send(WindowEvent::PointerMoved { position: self.spot(l) });
                }
                if self.aim.borrow().is_some() {
                    self.watch_mouse();
                }
            }
            WM_MOUSELEAVE => {
                self.mouse_inside.set(false);
                if self.grab.get().is_none() {
                    self.send(WindowEvent::PointerExited);
                }
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
                pin::close_list();
                let left = message == WM_LBUTTONDOWN;
                let position = self.spot(l);
                self.send(WindowEvent::PointerMoved { position });
                // The box can also start on the cat, in case it sits on top of the thing to snap.
                if self.aim.borrow().is_some() && !self.ui.get_on_link() {
                    if left {
                        self.aim.borrow().as_ref().inspect(|aim| aim.start());
                    } else {
                        self.stop_snap();
                    }
                    return Some(0);
                }
                if left {
                    let to_type = self.ui.get_mode() == Mode::Case && self.ui.get_on_text();
                    // The banner only wants an answer. The other window keeps the keyboard.
                    if (self.ui.get_stays_open() || to_type) && !self.ui.get_on_banner() {
                        self.ui.set_aside(false); // back from the other window
                    }
                    unsafe { SetCapture(self.hwnd) };
                    if self.ui.get_on_cat() || self.ui.get_small() {
                        self.grab.set(Some(Grab {
                            from: mouse().x,
                            place: self.place.get(),
                            sliding: false,
                        }));
                    }
                }
                let button = if left { PointerEventButton::Left } else { PointerEventButton::Right };
                self.send(WindowEvent::PointerPressed { position, button });
            }
            WM_LBUTTONUP | WM_RBUTTONUP => {
                let left = message == WM_LBUTTONUP;
                let position = self.spot(l);
                let slid = left && self.let_go();
                if left {
                    unsafe { ReleaseCapture() };
                }
                if slid {
                    self.send(WindowEvent::PointerMoved { position });
                } else {
                    let button = if left { PointerEventButton::Left } else { PointerEventButton::Right };
                    self.send(WindowEvent::PointerReleased { position, button });
                }
            }
            WM_CAPTURECHANGED => {
                if self.let_go() {
                    self.send(WindowEvent::PointerExited);
                }
            }
            WM_MOUSEWHEEL => {
                let mut at = POINT { x: l as i16 as i32, y: (l >> 16) as i16 as i32 };
                unsafe { ScreenToClient(self.hwnd, &mut at) };
                let s = self.scale.get();
                self.send(WindowEvent::PointerScrolled {
                    position: LogicalPosition::new(at.x as f32 / s, at.y as f32 / s),
                    delta_x: 0.0,
                    delta_y: (w >> 16) as i16 as f32 / 120.0 * 60.0,
                });
            }
            WM_SETCURSOR if l as u16 as u32 == HTCLIENT => {
                let shape = match self.aim.borrow().is_some() && !self.ui.get_on_link() {
                    true => IDC_CROSS,
                    false if self.ui.get_on_text() => IDC_IBEAM,
                    false => IDC_ARROW,
                };
                unsafe { SetCursor(LoadCursorW(null_mut(), shape)) };
                return Some(1);
            }
            // While the cat rests, touching it never takes the keyboard from the app in use.
            WM_MOUSEACTIVATE => {
                return Some(if self.in_use.get() { MA_ACTIVATE } else { MA_NOACTIVATE } as LRESULT);
            }
            WM_ACTIVATE => {
                let active = w as u16 as u32 != WA_INACTIVE;
                self.send(WindowEvent::WindowActiveChanged(active));
                if active && self.in_use.get() {
                    unsafe { SetFocus(self.hwnd) };
                }
                // A message from TaDock itself never closes what someone is typing in.
                if !active && !message_open() {
                    self.app_before.set(null_mut()); // the user already picked another app
                    if self.ui.get_stays_open() {
                        self.ui.set_aside(true); // the text or the file for it may come from there
                    } else if self.ui.get_takes_keys() || self.ui.get_menu() {
                        self.ui.invoke_fold();
                    }
                }
            }

            // New keys for a shortcut. Nothing else hears them.
            WM_KEYDOWN | WM_SYSKEYDOWN if self.desk.is_learning() => {
                self.deaf.set(true);
                let code = w as u16;
                if code == VK_ESCAPE {
                    self.desk.stop_learning();
                } else if is_held_key(code) {
                    self.alone.set(true);
                } else {
                    self.alone.set(false);
                    self.desk.heard_keys(Some(Keys {
                        ctrl: held(VK_CONTROL),
                        alt: held(VK_MENU),
                        shift: held(VK_SHIFT),
                        win: held(VK_LWIN) || held(VK_RWIN),
                        code,
                    }));
                }
            }
            WM_KEYUP | WM_SYSKEYUP if self.desk.is_learning() => {
                let none = ![VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN].into_iter().any(held);
                if is_held_key(w as u16) && none && self.alone.take() {
                    self.desk.heard_keys(None);
                }
            }
            // The letter that belongs to those keys.
            WM_CHAR if self.deaf.get() => {}
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                self.deaf.set(false);
                match w as u16 {
                    VK_ESCAPE => self.ui.invoke_escaped(),
                    VK_F4 if message == WM_SYSKEYDOWN => self.ui.invoke_fold(),
                    _ if self.keyboard.hear(&self.view, message, w, l) => {}
                    _ => return None,
                }
            }
            WM_KEYUP | WM_SYSKEYUP | WM_CHAR => {
                if !self.keyboard.hear(&self.view, message, w, l) {
                    return None;
                }
            }
            // Alt on its own would open a menu that doesn't exist.
            WM_SYSCOMMAND if w & 0xFFF0 == SC_KEYMENU as usize => {}

            WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                self.look_around();
                return None;
            }
            WM_HOTKEY if w == SHORTCUT as usize => {
                if self.ui.get_takes_keys() {
                    self.ui.invoke_fold();
                } else {
                    self.come_back();
                    self.ui.invoke_open();
                    self.asked.set(true);
                    self.show_or_hide();
                }
            }
            WM_HOTKEY if w == SNAP_SHORTCUT as usize => self.start_snap(),
            START_SNAP => self.start_snap(),
            READ_DONE => self.read_done(),
            PIN => self.pin_snap(),
            UNPIN => self.unpin(w as HWND),
            FEED => _ = self.feed(w as HWND),
            REMIND => self.remind_pin(w as HWND),
            PIN_FED => self.pin_fed(),
            MESSAGE_CLOSED if self.in_use.get() => unsafe {
                SetForegroundWindow(self.hwnd);
            },
            NEWS => {
                let news = unsafe { Box::from_raw(l as *mut News) };
                self.desk.converted(w as u32, *news);
            }
            SHOWN => {
                let answer = unsafe { Box::from_raw(l as *mut Answer) };
                if let Some((row, why)) = pin::shown(w as u32, *answer) {
                    self.desk.pinned(row, why);
                }
            }
            DRAWN => {
                let picture = unsafe { Box::from_raw(l as *mut Option<Pixels>) };
                self.desk.drawn(w as u32, *picture);
            }
            LOST => {
                let lost = unsafe { Box::from_raw(l as *mut (PathBuf, &'static str)) };
                self.desk.picture_lost(&lost.0, lost.1);
            }
            CHOSEN => {
                let files = unsafe { Box::from_raw(l as *mut Vec<PathBuf>) };
                let wishes = [Wish::Convert, Wish::Shelf, Wish::Sound, Wish::Part, Wish::Folder];
                if let Some(wish) = wishes.into_iter().find(|wish| *wish as usize == w) {
                    self.desk.chosen(wish, &files);
                }
            }
            PULL => self.pull(),
            WM_TIMER if w == FRAME_TIMER => {
                slint::platform::update_timers_and_animations();
                self.fit(self.view.has_active_animations());
                self.draw();
            }
            PIN_AGAIN => {
                self.unpinned.take().into_iter().for_each(pin::put_back);
            }
            AIM if self.aim.borrow().is_some() => match w {
                aim::STARTED | aim::TOO_SMALL => {
                    self.dragging.set(w == aim::STARTED);
                    self.show_or_hide();
                }
                aim::DONE => self.read_snap(),
                _ => {
                    self.stop_snap();
                }
            },
            // The laptop woke up, or someone changed the clock or the time zone.
            WM_TIMECHANGE => self.time_to_look(),
            WM_POWERBROADCAST if w as u32 == PBT_APMRESUMEAUTOMATIC => self.time_to_look(),

            FULL_SCREEN if w as u32 == ABN_FULLSCREENAPP => {
                self.full_screen.windows_says(l != 0);
                self.check_full_screen();
            }
            // Windows only speaks up once. This catches a maximized app that goes full screen after
            // that, or leaves it.
            WM_TIMER if w == LOOK_AGAIN_TIMER => {
                self.check_full_screen();
                self.stay_on_top();
            }
            WM_TIMER if w == WATCH_TIMER => {
                let down = |button: VIRTUAL_KEY| unsafe { GetAsyncKeyState(button as i32) < 0 };
                self.watch_drag(down(VK_LBUTTON) || down(VK_RBUTTON));
            }
            WM_CLOSE => unsafe {
                DestroyWindow(self.hwnd);
            },
            // Windows closes, and ends TaDock right after this.
            WM_ENDSESSION if w != 0 => self.put_all_back(),
            WM_DESTROY => {
                self.put_all_back();
                self.watch_full_screen(ABM_REMOVE);
                unsafe { PostQuitMessage(0) };
            }
            other if other == self.wake => {
                self.come_back();
                self.ui.invoke_open();
            }
            // The taskbar restarted, and forgot that we asked about full screen.
            other if other == self.taskbar_back => self.watch_full_screen(ABM_NEW),
            _ => return None,
        }
        Some(0)
    }
}

unsafe extern "system" fn another_window(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _window: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    if let Some(notch) = NOTCH.with(|n| n.get().cloned()) {
        notch.another_window();
    }
}

/// A window holds on to the mouse, or lets go of it. While something is dragged from one app to another,
/// that is always the same window of Windows itself.
unsafe extern "system" fn mouse_held(
    _hook: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    if class(window) == "CLIPBRDWNDCLASS" {
        with_notch(|notch| notch.watch_drag(event == EVENT_SYSTEM_CAPTURESTART));
    }
}

unsafe extern "system" fn on_message(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let notch = NOTCH.with(|n| n.get().cloned());
    match notch.and_then(|n| n.handle(message, w, l)) {
        Some(answer) => answer,
        None => unsafe { DefWindowProcW(hwnd, message, w, l) },
    }
}

/// A place on the screen, counted from the top left corner of the panel.
fn on_panel(notch: &Notch, x: i32, y: i32) -> (f32, f32) {
    let (screen, scale) = (notch.screen.get(), notch.scale.get());
    let middle = (screen.left + screen.right) / 2 + notch.place.get();
    let left = notch.ui.get_shift() - notch.ui.get_goal_w() / 2.0;
    ((x - middle) as f32 / scale - left, (y - screen.top) as f32 / scale - notch.ui.get_goal_top())
}

/// Where TaDock's panel is on the screen.
pub fn panel() -> RECT {
    let place = |notch: &Notch| {
        // The panel's own top left corner is where nothing is left to count.
        let (x, y) = on_panel(notch, 0, 0);
        let scale = notch.scale.get();
        let px = |size: f32| (size * scale).round() as i32;
        let (left, top) = (px(-x), px(-y));
        let (w, h) = (px(notch.ui.get_goal_w()), px(notch.ui.get_goal_h()));
        Some(RECT { left, top, right: left + w, bottom: top + h })
    };
    with_notch(place).unwrap_or_default()
}

fn with_notch<T: Default>(act: impl FnOnce(&Notch) -> T) -> T {
    NOTCH.with(|n| n.get().cloned()).map(|notch| act(&notch)).unwrap_or_default()
}

/// The mouse pulls this off the shelf. Windows takes over for that, so it waits until this click is handled.
pub fn pull(load: Load) {
    PULLED.replace(Some(load));
    unsafe { PostMessageW(our_window(), PULL, 0, 0) };
}

pub fn pulled_along() {
    with_notch(Notch::pulled_along);
}

/// This is on the shelf, and someone clicked it. A new window waits until that click is handled.
pub fn pin_fed(what: ToPin) {
    PINNED.replace(Some(what));
    unsafe { PostMessageW(our_window(), PIN_FED, 0, 0) };
}

/// What pins are drawn on with.
pub fn pens() -> [Pen; 4] {
    with_notch(|notch| Some(notch.desk.pens())).unwrap_or(Pen::FIRST)
}

/// One of them has another colour now. It's saved with `keep_pens`.
pub fn set_pen(which: usize, pen: Pen) {
    with_notch(|notch| notch.desk.set_pen(which, pen));
}

pub fn keep_pens() {
    with_notch(|notch| notch.desk.keep_pens());
}

/// What something that was pinned from the shelf is there right now. None if it was taken off.
pub fn on_shelf(id: i64, what: What, value: &str) -> Option<Shelved> {
    with_notch(|notch| notch.desk.on_shelf(id, what, value))
}

/// Where a new file goes, and how a pin says that something is there now.
pub fn folder_for_new() -> PathBuf {
    with_notch(|notch| Some(notch.desk.folder())).unwrap_or_default()
}

pub fn saved_where(path: &Path) -> Option<String> {
    with_notch(|notch| Some(notch.desk.saved_where(path)))
}

/// A pin is dragged, and the mouse is here now. True if the cat would take it. `back`: it came from the shelf.
pub fn carry(at: POINT, back: bool) -> bool {
    with_notch(|notch| !notch.has_to_hide() && notch.desk.carry(back, || on_panel(notch, at.x, at.y)))
}

/// It was let go, or the drag stopped and `dropped` is false. True if the cat takes it. Then TaDock gets `FEED`.
pub fn carried(dropped: bool) -> bool {
    with_notch(|notch| notch.desk.carried(dropped))
}

/// Leaves a window out of what is shared, if the user wants that. False if Windows doesn't do it.
pub fn follow_sharing(hwnd: HWND) -> bool {
    let how = if UNSEEN.load(Ordering::Relaxed) { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
    unsafe { SetWindowDisplayAffinity(hwnd, how) != 0 }
}

/// The same for all of them, from now on.
pub fn hide_from_sharing(on: bool) -> bool {
    UNSEEN.store(on, Ordering::Relaxed);
    let works = follow_sharing(our_window());
    UNSEEN.store(on && works, Ordering::Relaxed);
    pin::windows().into_iter().for_each(|pin| _ = follow_sharing(pin));
    works
}

/// Something is dragged over TaDock. False if it can't be taken.
pub fn drag_over(load: &Load) -> bool {
    with_notch(|notch| notch.desk.over(load))
}

/// The mouse is here now. False if nothing would happen with it.
pub fn drag_moved(x: i32, y: i32) -> bool {
    with_notch(|notch| {
        let (x, y) = on_panel(notch, x, y);
        notch.desk.moved(x, y)
    })
}

pub fn drag_left() {
    with_notch(|notch| notch.desk.left());
}

pub fn dropped(load: &Load, x: i32, y: i32) {
    with_notch(|notch| {
        let (x, y) = on_panel(notch, x, y);
        notch.desk.dropped(load, x, y);
    });
}

/// The mouse moved over the frozen screen.
pub fn watch_mouse() {
    with_notch(Notch::watch_mouse);
}

/// The picture in the last snap, while its card is there.
pub fn last_shot() -> Option<Arc<Shot>> {
    with_notch(|notch| notch.shot.borrow().as_ref().map(|(shot, _)| shot.clone()))
}

fn message_named(name: &str) -> u32 {
    unsafe { RegisterWindowMessageW(wide(name).as_ptr()) }
}

pub fn our_window() -> HWND {
    NOTCH.with(|n| n.get().map_or(null_mut(), |n| n.hwnd))
}

/// Asks Windows for one WM_MOUSELEAVE.
pub fn say_when_it_leaves(window: HWND) {
    let mut leave = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: window,
        dwHoverTime: 0,
    };
    unsafe { TrackMouseEvent(&mut leave) };
}

pub fn mouse() -> POINT {
    let mut at = POINT { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut at) };
    at
}

/// Listens to a shortcut in every app. False if another app has it.
pub fn listen(which: i32, keys: Option<Keys>) -> bool {
    let id = if which == 1 { SHORTCUT } else { SNAP_SHORTCUT };
    unsafe { UnregisterHotKey(our_window(), id) };
    let Some(keys) = keys else { return true };
    let mut how = MOD_NOREPEAT;
    for (on, key) in
        [(keys.ctrl, MOD_CONTROL), (keys.alt, MOD_ALT), (keys.shift, MOD_SHIFT), (keys.win, MOD_WIN)]
    {
        how |= if on { key } else { 0 };
    }
    unsafe { RegisterHotKey(our_window(), id, how, keys.code as u32) != 0 }
}
