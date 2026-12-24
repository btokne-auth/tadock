//! The frozen screen for a snap. It dims, and the part inside the dragged box stays bright.

use crate::computer::wide;
use crate::picture::Picture;
use crate::reader::Shot;
use crate::window::{no_fading, watch_mouse};
use std::cell::{Cell, RefCell};
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::rc::Rc;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus, VK_ESCAPE};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Sent to TaDock's own window, with one of these numbers in it.
pub const AIM: u32 = WM_APP + 2;
pub const STARTED: usize = 1;
pub const TOO_SMALL: usize = 2;
pub const DONE: usize = 3;
pub const STOPPED: usize = 4;

const NAME: &str = "TaDockSnap";
/// How bright the rest of the screen stays, out of 256.
const DIM: u32 = 148;
/// A smaller box than this was only a click.
const SMALLEST: i32 = 8;

thread_local!(static OPEN: RefCell<Option<Rc<Aim>>> = const { RefCell::new(None) });

pub struct Aim {
    hwnd: HWND,
    /// TaDock's window.
    owner: HWND,
    /// The app that had the keyboard.
    before: HWND,
    /// The screen the way it was, and a darker copy.
    screen: RefCell<Picture>,
    dark: Picture,
    /// The corner of the whole desktop. A second monitor on the left makes this less than zero.
    corner: POINT,
    from: Cell<Option<POINT>>,
    to: Cell<POINT>,
    /// The box is finished. It stays on the screen until the picture is taken out of it.
    done: Cell<bool>,
    line: i32,
}

impl Aim {
    /// Takes the picture and covers every monitor with it. TaDock has to be out of the picture already.
    pub fn open(owner: HWND, before: HWND, scale: f32) -> Option<Rc<Aim>> {
        unsafe {
            let corner =
                POINT { x: GetSystemMetrics(SM_XVIRTUALSCREEN), y: GetSystemMetrics(SM_YVIRTUALSCREEN) };
            let (w, h) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
            let (screen, mut dark) = (Picture::new(w, h), Picture::new(w, h));
            let desktop = GetDC(null_mut());
            let took = BitBlt(screen.dc, 0, 0, w, h, desktop, corner.x, corner.y, SRCCOPY | CAPTUREBLT);
            ReleaseDC(null_mut(), desktop);
            if took == 0 {
                return None;
            }
            BitBlt(dark.dc, 0, 0, w, h, screen.dc, 0, 0, SRCCOPY);
            GdiFlush();
            dark.pixels().iter_mut().for_each(|pixel| pixel.darken(DIM));

            let (app, name) = (GetModuleHandleW(null()), wide(NAME));
            let mut class: WNDCLASSEXW = zeroed();
            class.cbSize = size_of::<WNDCLASSEXW>() as u32;
            class.lpfnWndProc = Some(on_message);
            class.hInstance = app;
            class.hCursor = LoadCursorW(null_mut(), IDC_CROSS);
            class.lpszClassName = name.as_ptr();
            RegisterClassExW(&class); // the second time this does nothing
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                name.as_ptr(),
                name.as_ptr(),
                WS_POPUP,
                corner.x,
                corner.y,
                w,
                h,
                null_mut(),
                null_mut(),
                app,
                null(),
            );
            if hwnd.is_null() {
                return None;
            }
            no_fading(hwnd);
            // Tells Windows that this isn't a full screen app, so nothing else reacts to it.
            SetPropW(hwnd, wide("NonRudeHWND").as_ptr(), 1 as _);
            let aim = Rc::new(Aim {
                hwnd,
                owner,
                before,
                screen: RefCell::new(screen),
                dark,
                corner,
                from: Cell::new(None),
                to: Cell::new(corner),
                done: Cell::new(false),
                line: (1.5 * scale).round().max(1.0) as i32,
            });
            OPEN.set(Some(aim.clone()));
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            SetForegroundWindow(hwnd);
            SetFocus(hwnd);
            Some(aim)
        }
    }

    pub fn window(&self) -> HWND {
        self.hwnd
    }

    /// Closes it and gives the keyboard back.
    pub fn close(&self) {
        OPEN.set(None);
        unsafe {
            let ours = GetForegroundWindow() == self.hwnd;
            if ours && !self.before.is_null() {
                SetForegroundWindow(self.before);
            }
            RemovePropW(self.hwnd, wide("NonRudeHWND").as_ptr());
            DestroyWindow(self.hwnd);
        }
    }

    /// The mouse button went down, here or on TaDock's own pill.
    pub fn start(&self) {
        if self.done.get() {
            return;
        }
        self.from.set(Some(self.mouse()));
        self.to.set(self.mouse());
        unsafe { SetCapture(self.hwnd) };
        self.tell(STARTED);
    }

    /// What is inside the box, and where its top left corner is on the desktop.
    pub fn shot(&self) -> Option<(Shot, POINT)> {
        let area = self.area()?;
        let (w, h) = ((area.right - area.left) as usize, (area.bottom - area.top) as usize);
        let mut screen = self.screen.borrow_mut();
        let wide = screen.w as usize;
        let mut pixels = Vec::with_capacity(w * h * 4);
        for row in screen.pixels().chunks_exact(wide).skip(area.top as usize).take(h) {
            row[area.left as usize..][..w].iter().for_each(|pixel| pixels.extend(pixel.bytes()));
        }
        let at = POINT { x: self.corner.x + area.left, y: self.corner.y + area.top };
        Some((Shot { w, h, pixels }, at))
    }

    fn tell(&self, what: usize) {
        unsafe { PostMessageW(self.owner, AIM, what, 0) };
    }

    /// Where the mouse is in the picture.
    fn mouse(&self) -> POINT {
        let mut at = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut at) };
        POINT {
            x: (at.x - self.corner.x).clamp(0, self.dark.w),
            y: (at.y - self.corner.y).clamp(0, self.dark.h),
        }
    }

    /// The dragged box, if it's more than a click.
    fn area(&self) -> Option<RECT> {
        let (from, to) = (self.from.get()?, self.to.get());
        let area = RECT {
            left: from.x.min(to.x),
            top: from.y.min(to.y),
            right: from.x.max(to.x),
            bottom: from.y.max(to.y),
        };
        (area.right - area.left >= SMALLEST && area.bottom - area.top >= SMALLEST).then_some(area)
    }

    /// Draws again where the box was, and where it is now.
    fn redraw(&self, area: Option<RECT>) {
        if let Some(area) = area {
            unsafe { InvalidateRect(self.hwnd, &grown(area, self.line), 0) };
        }
    }

    fn drag(&self) {
        if self.from.get().is_some() && !self.done.get() {
            let before = self.area();
            self.to.set(self.mouse());
            self.redraw(before);
            self.redraw(self.area());
        }
    }

    /// The mouse button went up, or Windows took the mouse away.
    fn let_go(&self, finished: bool) {
        if self.from.get().is_none() || self.done.get() {
            return;
        }
        self.drag();
        let area = self.area();
        if finished && area.is_some() {
            self.done.set(true);
            self.tell(DONE);
        } else {
            self.from.set(None);
            self.redraw(area);
            self.tell(TOO_SMALL);
        }
    }

    /// Every pixel is drawn only once, so nothing flickers.
    fn paint(&self) {
        unsafe {
            let mut what: PAINTSTRUCT = zeroed();
            let dc = BeginPaint(self.hwnd, &mut what);
            let copy = |from: &Picture, r: RECT| {
                BitBlt(
                    dc,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    from.dc,
                    r.left,
                    r.top,
                    SRCCOPY,
                );
            };
            if let Some(area) = self.area() {
                copy(&self.screen.borrow(), area);
                ExcludeClipRect(dc, area.left, area.top, area.right, area.bottom);
                let line = grown(area, self.line);
                FillRect(dc, &line, GetStockObject(WHITE_BRUSH));
                ExcludeClipRect(dc, line.left, line.top, line.right, line.bottom);
            }
            copy(&self.dark, what.rcPaint);
            EndPaint(self.hwnd, &what);
        }
    }
}

fn grown(r: RECT, by: i32) -> RECT {
    RECT { left: r.left - by, top: r.top - by, right: r.right + by, bottom: r.bottom + by }
}

unsafe extern "system" fn on_message(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(aim) = OPEN.with_borrow(Clone::clone).filter(|aim| aim.hwnd == hwnd) else {
        return unsafe { DefWindowProcW(hwnd, message, w, l) };
    };
    match message {
        WM_PAINT => aim.paint(),
        WM_ERASEBKGND => return 1,
        WM_LBUTTONDOWN => aim.start(),
        WM_MOUSEMOVE => {
            aim.drag();
            watch_mouse();
        }
        WM_LBUTTONUP => {
            aim.let_go(true);
            unsafe { ReleaseCapture() };
        }
        WM_CAPTURECHANGED => aim.let_go(false),
        WM_RBUTTONUP | WM_CLOSE | WM_DISPLAYCHANGE => aim.tell(STOPPED),
        WM_KEYDOWN if w as u16 == VK_ESCAPE => aim.tell(STOPPED),
        // Another app came up, for example with Alt + Tab.
        WM_ACTIVATE if w as u16 as u32 == WA_INACTIVE && l as HWND != aim.owner => aim.tell(STOPPED),
        _ => return unsafe { DefWindowProcW(hwnd, message, w, l) },
    }
    0
}
