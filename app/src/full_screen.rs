//! Knows when an app really uses the whole main screen, like a video, a game or a slideshow.
//!
//! Windows tells us, but its word isn't enough. With a taskbar that hides by itself, it also says so
//! for windows that are only maximized. And while switching windows, Alt + Tab, the Start menu or the
//! desktop is in front for a moment, and those are as big as the screen too.

use std::cell::Cell;
use std::mem::{size_of, zeroed};
use std::path::Path;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::w;

/// An app has to stay full screen this long before TaDock hides. Nothing in between windows does.
const SURE: Duration = Duration::from_millis(600);
/// Look again this often until it's sure, and after that for as long as Windows says "full screen".
const NOT_SURE_YET: u32 = 200;
const NOW_AND_THEN: u32 = 1000;

/// Windows' own programs can cover the whole screen too: the desktop, Alt + Tab, Start, Search, the
/// lock screen, and the screenshot tool, which freezes the screen.
const WINDOWS_OWN: &[&str] = &[
    "explorer.exe",
    "startmenuexperiencehost.exe",
    "searchhost.exe",
    "searchapp.exe",
    "shellexperiencehost.exe",
    "shellhost.exe",
    "lockapp.exe",
    "snippingtool.exe",
    "screenclippinghost.exe",
];
/// How many lines the list of what TaDock hid behind can have.
const MOST_LINES: usize = 40;

#[derive(Clone, Copy, PartialEq)]
enum Front {
    /// Between two windows, or a frozen screen of our own.
    Unknown,
    Normal,
    FullScreen(HWND),
}

#[derive(Default)]
pub struct FullScreen {
    /// Windows says that something may be full screen.
    maybe: Cell<bool>,
    /// The app that looks full screen, and since when.
    seen: Cell<Option<(HWND, Instant)>>,
    hidden: Cell<bool>,
}

impl FullScreen {
    /// True while TaDock has to stay out of the way.
    pub fn hides_it(&self) -> bool {
        self.hidden.get()
    }

    pub fn windows_says(&self, maybe: bool) {
        self.maybe.set(maybe);
    }

    /// Looks at the window in front. True if TaDock has to hide now, or can come back.
    pub fn look(&self, ours: HWND, frozen: Option<HWND>) -> bool {
        let app = match front(ours, frozen) {
            Front::Unknown => return false,
            Front::Normal => None,
            Front::FullScreen(app) => Some(app),
        };
        let since = |app| match self.seen.get() {
            Some((same, since)) if same == app => since,
            _ => Instant::now(),
        };
        self.seen.set(app.map(|app| (app, since(app))));
        // From one full screen app to the next, TaDock stays hidden.
        let hide = self.seen.get().is_some_and(|(_, since)| self.hidden.get() || since.elapsed() >= SURE);
        hide != self.hidden.replace(hide)
    }

    /// In how many milliseconds to look again. None if there is no reason to.
    pub fn look_again(&self) -> Option<u32> {
        match (self.seen.get(), self.hidden.get()) {
            (Some(_), false) => Some(NOT_SURE_YET),
            (_, true) => Some(NOW_AND_THEN),
            _ => self.maybe.get().then_some(NOW_AND_THEN),
        }
    }

    /// Writes down what TaDock hid behind. If it ever hides when it shouldn't, this says why.
    /// It has no window titles, and it stays on the laptop.
    pub fn write_down(&self, folder: &Path, now: &str) {
        let Some((app, _)) = self.seen.get() else { return };
        let (style, extra, area) = shape(app);
        let line = format!(
            "{now} hid behind {}, {}, {},{} to {},{}, {style:08X} {extra:08X}",
            program(app),
            class(app),
            area.left,
            area.top,
            area.right,
            area.bottom
        );
        let file = folder.join("hidden.txt");
        let before = std::fs::read_to_string(&file).unwrap_or_default();
        let mut lines: Vec<&str> = before.lines().collect();
        lines.push(&line);
        let last = lines.len().saturating_sub(MOST_LINES);
        let _ = std::fs::write(file, lines[last..].join("\r\n"));
    }
}

fn front(ours: HWND, frozen: Option<HWND>) -> Front {
    unsafe {
        let app = GetForegroundWindow();
        if app.is_null() || Some(app) == frozen {
            return Front::Unknown;
        }
        let main = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        if app == ours || MonitorFromWindow(app, MONITOR_DEFAULTTONULL) != main {
            return Front::Normal;
        }
        let mut screen: MONITORINFO = zeroed();
        screen.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(main, &mut screen);
        let (style, extra, area) = shape(app);
        let all = screen.rcMonitor;
        let covers = area.left <= all.left
            && area.top <= all.top
            && area.right >= all.right
            && area.bottom >= all.bottom;
        // Apps can also tell Windows that a window as big as the screen isn't full screen.
        let says_no = !GetPropW(app, w!("NonRudeHWND")).is_null();
        if !covers || says_no || extra & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0 {
            return Front::Normal;
        }
        let class = class(app);
        // Full screen has no frame. Only apps from the Store keep theirs.
        let framed = style & WS_CAPTION == WS_CAPTION || style & WS_THICKFRAME != 0;
        let from_store = class == "ApplicationFrameWindow" && IsZoomed(app) == 0;
        if framed && !from_store {
            return Front::Normal;
        }
        // File Explorer can be full screen for real, with F11.
        let own = WINDOWS_OWN.contains(&program(app).to_lowercase().as_str()) && class != "CabinetWClass";
        if own { Front::Normal } else { Front::FullScreen(app) }
    }
}

fn shape(app: HWND) -> (u32, u32, RECT) {
    unsafe {
        let mut area = zeroed();
        GetWindowRect(app, &mut area);
        (GetWindowLongW(app, GWL_STYLE) as u32, GetWindowLongW(app, GWL_EXSTYLE) as u32, area)
    }
}

/// What kind of window it is, like "Chrome_WidgetWin_1".
pub fn class(app: HWND) -> String {
    let mut name = [0u16; 128];
    let length = unsafe { GetClassNameW(app, name.as_mut_ptr(), name.len() as i32) };
    String::from_utf16_lossy(&name[..length.max(0) as usize])
}

/// The name of its program, like "opera.exe". Empty if Windows won't say.
fn program(app: HWND) -> String {
    unsafe {
        let mut id = 0;
        GetWindowThreadProcessId(app, &mut id);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
        if process.is_null() {
            return String::new();
        }
        let mut path = [0u16; 1024];
        let mut length = path.len() as u32;
        let found = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut length);
        CloseHandle(process);
        let path =
            if found == 0 { String::new() } else { String::from_utf16_lossy(&path[..length as usize]) };
        path.rsplit('\\').next().unwrap_or_default().to_string()
    }
}
