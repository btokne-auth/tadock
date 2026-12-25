//! A snap that stays on top of other windows until someone unpins it. Drag it to move it, and drag
//! a side or a corner to resize it. It never takes the keyboard from the app in use.

use crate::computer::wide;
use crate::picture::Picture;
use crate::reader::Shot;
use crate::window::{EDGE, WM_MOUSELEAVE, follow_sharing, mouse, newest_view, no_fading, say_when_it_leaves};
use crate::{Look, Pinned};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{PointerEventButton, WindowAdapter, WindowEvent};
use slint::{
    ComponentHandle, Image, LogicalPosition, PhysicalSize, Rgb8Pixel, SharedPixelBuffer, SharedString,
};
use std::cell::{Cell, RefCell};
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::rc::Rc;
use tadock_core::resize::{Side, resize};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Sent to TaDock's own window when someone clicks Unpin, with the window of the pin in it.
pub const UNPIN: u32 = WM_APP + 5;

const NAME: &str = "TaDockPin";
/// A new one takes this much of the screen at most. The rest is for the work next to it.
const MOST_AT_FIRST: f32 = 0.75;
/// It can grow to this many times its own size.
const BIGGEST: f32 = 4.0;
/// How far the mouse has to move before a click on the button becomes a drag.
const DRAG_AFTER: f32 = 6.0;
/// This close to a side or a corner resizes it, and everywhere else moves it.
const NEAR_SIDE: f32 = 8.0;
const NEAR_CORNER: f32 = 24.0;
/// The frame is never narrower than this, so the button always fits. The same as in `pin.slint`.
const NARROWEST: f32 = 80.0;

thread_local!(static PINS: RefCell<Vec<Rc<Pin>>> = const { RefCell::new(Vec::new()) });

/// The mouse button is held down on it.
#[derive(Clone, Copy)]
struct Hold {
    mouse: POINT,
    /// How it was when that started.
    at: POINT,
    size: (i32, i32),
    side: Side,
    moving: bool,
}

pub struct Pin {
    hwnd: HWND,
    /// TaDock's window. It stays above every pin.
    owner: HWND,
    ui: Pinned,
    view: Rc<MinimalSoftwareWindow>,
    /// The snap in its own size.
    shot: SharedPixelBuffer<Rgb8Pixel>,
    name: SharedString,
    /// Where the top left corner of the picture is on the screen, and how big it is now.
    at: Cell<POINT>,
    size: Cell<(i32, i32)>,
    drawn: Cell<(i32, i32)>,
    scale: Cell<f32>,
    hold: Cell<Option<Hold>>,
    mouse_inside: Cell<bool>,
    /// The window that was in use when the mouse button went down.
    in_front: Cell<HWND>,
}

/// Pins a snap right where it was taken. `at` is where its top left corner was.
pub fn add(owner: HWND, shot: &Shot, at: POINT, name: SharedString, dark: bool) {
    if let Some(pin) = Pin::new(owner, shot, at, name) {
        pin.draw(dark);
        put_back(pin);
    }
}

/// Shows one that was taken off.
pub fn put_back(pin: Rc<Pin>) {
    follow_sharing(pin.hwnd);
    pin.raise();
    PINS.with_borrow_mut(|pins| pins.push(pin));
}

/// Takes one off the screen. It's gone for good when nobody keeps what this returns.
pub fn take_off(window: HWND) -> Option<Rc<Pin>> {
    let pin = find(window)?;
    PINS.with_borrow_mut(|pins| pins.retain(|other| other.hwnd != window));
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

/// The windows of all pins that are on the screen.
pub fn windows() -> Vec<HWND> {
    PINS.with_borrow(|pins| pins.iter().map(|pin| pin.hwnd).collect())
}

pub fn take_all_off() {
    PINS.take();
}

/// Draws the ones that changed.
pub fn draw_all(dark: bool) {
    PINS.with_borrow(Clone::clone).iter().for_each(|pin| pin.draw(dark));
}

fn find(window: HWND) -> Option<Rc<Pin>> {
    PINS.with_borrow(|pins| pins.iter().find(|pin| pin.hwnd == window).cloned())
}

impl Pin {
    fn new(owner: HWND, shot: &Shot, at: POINT, name: SharedString) -> Option<Rc<Pin>> {
        let ui = Pinned::new().ok()?;
        let view = newest_view();
        let (w, h) = (shot.w as i32, shot.h as i32);
        let hwnd = unsafe {
            let (app, class_name) = (GetModuleHandleW(null()), wide(NAME));
            let mut class: WNDCLASSEXW = zeroed();
            class.cbSize = size_of::<WNDCLASSEXW>() as u32;
            class.lpfnWndProc = Some(on_message);
            class.hInstance = app;
            class.lpszClassName = class_name.as_ptr();
            RegisterClassExW(&class); // the second time this does nothing
            // Made in its own place, so Windows gives it the zoom level of that screen.
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class_name.as_ptr(),
                class_name.as_ptr(),
                WS_POPUP,
                at.x,
                at.y,
                w,
                h,
                null_mut(),
                null_mut(),
                app,
                null(),
            )
        };
        if hwnd.is_null() {
            return None;
        }
        no_fading(hwnd);
        let mut picture = SharedPixelBuffer::<Rgb8Pixel>::new(shot.w as u32, shot.h as u32);
        for (new, old) in picture.make_mut_slice().iter_mut().zip(shot.pixels.chunks_exact(4)) {
            *new = Rgb8Pixel { r: old[2], g: old[1], b: old[0] };
        }
        let pin = Rc::new(Pin {
            hwnd,
            owner,
            ui,
            view,
            shot: picture,
            name,
            at: Cell::new(at),
            size: Cell::new((0, 0)),
            drawn: Cell::new((0, 0)),
            scale: Cell::new(1.0),
            hold: Cell::new(None),
            mouse_inside: Cell::new(false),
            in_front: Cell::new(null_mut()),
        });
        // This changes windows, so it waits until the click is over.
        pin.ui.on_unpin(move || unsafe {
            PostMessageW(owner, UNPIN, hwnd as WPARAM, 0);
        });
        pin.ui.on_check_mouse(move || {
            if unsafe { WindowFromPoint(mouse()) } != hwnd
                && let Some(pin) = find(hwnd)
            {
                pin.mouse_inside.set(false);
                pin.send(WindowEvent::PointerExited);
            }
        });
        pin.follow_zoom(unsafe { GetDpiForWindow(hwnd) });
        pin.set_size((w, h));
        let room = pin.room();
        let most = |side: i32| side as f32 * MOST_AT_FIRST;
        let most = most(room.right - room.left).min(most(room.bottom - room.top) * w as f32 / h as f32);
        pin.set_width(most.min(w as f32));
        pin.move_inside();
        pin.ui.show().ok()?;
        Some(pin)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    fn follow_zoom(&self, dpi: u32) {
        self.scale.set(dpi.max(96) as f32 / 96.0);
        self.send(WindowEvent::ScaleFactorChanged { scale_factor: self.scale.get() });
        self.view.request_redraw();
    }

    /// What the window covers: the picture, the frame with the button, and the shadow.
    fn area(&self) -> RECT {
        let (at, from) = (self.at.get(), self.ui.get_from().round() as i32);
        let (left, top) = (at.x - from, at.y - from);
        let whole = |size: f32| size.round() as i32;
        RECT {
            left,
            top,
            right: left + whole(self.ui.get_canvas_w()),
            bottom: top + whole(self.ui.get_canvas_h()),
        }
    }

    /// The same without the shadow.
    fn frame(&self) -> RECT {
        let (r, rim) = (self.area(), self.ui.get_rim().round() as i32);
        RECT { left: r.left + rim, top: r.top + rim, right: r.right - rim, bottom: r.bottom - rim }
    }

    /// The screen it is on, without the taskbar.
    fn room(&self) -> RECT {
        unsafe {
            let mut screen: MONITORINFO = zeroed();
            screen.cbSize = size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(MonitorFromRect(&self.frame(), MONITOR_DEFAULTTONEAREST), &mut screen);
            screen.rcWork
        }
    }

    /// Moves it so that all of it is on the screen, and not against the side.
    fn move_inside(&self) {
        let (room, frame, at) = (self.room(), self.frame(), self.at.get());
        let edge = self.px(EDGE);
        let x = (room.right - edge - frame.right).min(0).max(room.left + edge - frame.left);
        let y = (room.bottom - edge - frame.bottom).min(0).max(room.top + edge - frame.top);
        self.move_to(POINT { x: at.x + x, y: at.y + y });
    }

    fn move_to(&self, at: POINT) {
        self.at.set(at);
        let area = self.area();
        let how = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
        unsafe { SetWindowPos(self.hwnd, null_mut(), area.left, area.top, 0, 0, how) };
    }

    /// The height follows, so nothing looks stretched.
    fn set_width(&self, wide: f32) {
        let (w, h) = (self.shot.width() as f32, self.shot.height() as f32);
        let (room, frame, now) = (self.room(), self.frame(), self.size.get());
        // It never gets larger than the screen, or too small to see what it is.
        let around = |screen: i32, frame: i32, picture: i32| (screen - (frame - picture)) as f32;
        let most_w = around(room.right - room.left, frame.right - frame.left, self.wide(now.0));
        let most_h = around(room.bottom - room.top, frame.bottom - frame.top, now.1);
        let most = (w * BIGGEST).min(most_w).min(most_h * w / h);
        let least = w.min(self.px(60.0) as f32).max(h.min(self.px(20.0) as f32) * w / h);
        let wide = wide.max(least).min(most);
        // Close to its own size is its own size, so it's perfectly sharp again.
        let wide = if w <= most && (wide - w).abs() < w * 0.03 { w } else { wide };
        self.set_size((wide.round() as i32, (wide * h / w).round().max(1.0) as i32));
    }

    /// How wide the frame is inside, around a picture this wide.
    fn wide(&self, picture: i32) -> i32 {
        picture.max(self.px(NARROWEST))
    }

    fn set_size(&self, size: (i32, i32)) {
        self.size.set(size);
        self.ui.set_w(size.0 as f32);
        self.ui.set_h(size.1 as f32);
    }

    /// Above the other pins, and right under TaDock.
    fn raise(&self) {
        let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
        unsafe { SetWindowPos(self.hwnd, self.owner, 0, 0, 0, 0, how) };
    }

    fn draw(&self, dark: bool) {
        self.ui.global::<Look>().set_dark(dark);
        let size = self.size.get();
        if size != self.drawn.replace(size) {
            self.ui.set_picture(self.picture(size));
        }
        let area = self.area();
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        let canvas = PhysicalSize::new(w as u32, h as u32);
        if canvas != self.view.size() {
            self.view.set_size(canvas);
        }
        // It hardly ever changes, so the picture with the frame isn't kept. Windows has its own copy.
        self.view.draw_if_needed(|renderer| {
            renderer.set_repaint_buffer_type(RepaintBufferType::NewBuffer);
            let mut paper = Picture::new(w, h);
            renderer.render(paper.pixels(), w as usize);
            paper.show(self.hwnd, POINT { x: area.left, y: area.top }, paper.whole());
        });
    }

    fn picture(&self, (w, h): (i32, i32)) -> Image {
        let own = (self.shot.width(), self.shot.height());
        let (w, h) = (w as u32, h as u32);
        if (w, h) == own {
            return Image::from_rgb8(self.shot.clone());
        }
        let size = |(w, h): (u32, u32)| (w as usize, h as usize);
        let new = resize(self.shot.as_bytes(), size(own), size((w, h)));
        let mut picture = SharedPixelBuffer::new(w, h);
        picture.make_mut_bytes().copy_from_slice(&new);
        Image::from_rgb8(picture)
    }

    fn px(&self, size: f32) -> i32 {
        (size * self.scale.get()).round() as i32
    }

    fn send(&self, event: WindowEvent) {
        self.view.dispatch_event(event);
    }

    /// The side or the corner under the mouse.
    fn side(&self) -> Side {
        if self.ui.get_on_link() {
            return Side::default();
        }
        let (frame, at) = (self.frame(), mouse());
        let size = (frame.right - frame.left, frame.bottom - frame.top);
        let at = (at.x - frame.left, at.y - frame.top);
        Side::at(at, size, self.px(NEAR_SIDE), self.px(NEAR_CORNER))
    }

    /// Follows the mouse while the button is held. True while it is being moved or resized.
    fn drag(&self) -> bool {
        let Some(mut hold) = self.hold.get() else { return false };
        let now = mouse();
        let (x, y) = (now.x - hold.mouse.x, now.y - hold.mouse.y);
        if !hold.moving {
            let still = if self.ui.get_on_link() { self.px(DRAG_AFTER) } else { 0 };
            if x.abs().max(y.abs()) <= still {
                return false;
            }
            hold.moving = true;
            self.hold.set(Some(hold));
            self.send(WindowEvent::PointerExited); // so letting go doesn't count as a click
        }
        if hold.side == Side::default() {
            self.move_to(POINT { x: hold.at.x + x, y: hold.at.y + y });
            return true;
        }
        self.set_width(hold.side.pull((hold.size.0 as f32, hold.size.1 as f32), (x as f32, y as f32)));
        // The opposite side stays where it is. The window moves while it's drawn, so its new place and
        // its new size show at the same moment.
        let size = self.size.get();
        let left = if hold.side.0 < 0 { self.wide(hold.size.0) - self.wide(size.0) } else { 0 };
        let top = if hold.side.1 < 0 { hold.size.1 - size.1 } else { 0 };
        self.at.set(POINT { x: hold.at.x + left, y: hold.at.y + top });
        true
    }

    /// Handles one message from Windows. None means Windows should do its usual thing.
    fn handle(&self, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let spot = || {
            let (x, y) = (l as i16 as f32, (l >> 16) as i16 as f32);
            LogicalPosition::new(x / self.scale.get(), y / self.scale.get())
        };
        let button = PointerEventButton::Left;
        match message {
            WM_MOUSEMOVE => {
                if !self.mouse_inside.replace(true) {
                    say_when_it_leaves(self.hwnd);
                }
                if !self.drag() {
                    self.send(WindowEvent::PointerMoved { position: spot() });
                }
            }
            WM_MOUSELEAVE => {
                self.mouse_inside.set(false);
                if self.hold.get().is_none() {
                    self.send(WindowEvent::PointerExited);
                }
            }
            WM_LBUTTONDOWN => {
                let position = spot();
                self.send(WindowEvent::PointerMoved { position });
                self.hold.set(Some(Hold {
                    mouse: mouse(),
                    at: self.at.get(),
                    size: self.size.get(),
                    side: self.side(),
                    moving: false,
                }));
                self.raise();
                unsafe { SetCapture(self.hwnd) };
                self.send(WindowEvent::PointerPressed { position, button });
            }
            WM_LBUTTONUP => {
                let moved = self.hold.take().is_some_and(|hold| hold.moving);
                unsafe { ReleaseCapture() };
                let position = spot();
                self.send(match moved {
                    true => WindowEvent::PointerMoved { position },
                    false => WindowEvent::PointerReleased { position, button },
                });
            }
            WM_CAPTURECHANGED => {
                if self.hold.take().is_some() {
                    self.send(WindowEvent::PointerExited);
                }
            }
            WM_SETCURSOR if l as u16 as u32 == HTCLIENT => {
                let shape = match self.side() {
                    Side(0, 0) if self.ui.get_on_link() => IDC_ARROW,
                    Side(0, 0) => IDC_SIZEALL,
                    Side(_, 0) => IDC_SIZEWE,
                    Side(0, _) => IDC_SIZENS,
                    Side(x, y) if x == y => IDC_SIZENWSE,
                    _ => IDC_SIZENESW,
                };
                unsafe { SetCursor(LoadCursorW(null_mut(), shape)) };
                return Some(1);
            }
            WM_MOUSEACTIVATE => {
                self.in_front.set(unsafe { GetForegroundWindow() });
                return Some(MA_NOACTIVATE as LRESULT);
            }
            // It was dragged to a screen with another zoom level.
            WM_DPICHANGED => self.follow_zoom(w as u16 as u32),
            // A monitor was unplugged, or its size changed.
            WM_DISPLAYCHANGE => self.move_inside(),
            WM_CLOSE => unsafe {
                PostMessageW(self.owner, UNPIN, self.hwnd as WPARAM, 0);
            },
            _ => return None,
        }
        Some(0)
    }
}

impl Drop for Pin {
    fn drop(&mut self) {
        let _ = self.ui.hide();
        unsafe { DestroyWindow(self.hwnd) };
    }
}

unsafe extern "system" fn on_message(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match find(hwnd).and_then(|pin| pin.handle(message, w, l)) {
        Some(answer) => answer,
        None => unsafe { DefWindowProcW(hwnd, message, w, l) },
    }
}
