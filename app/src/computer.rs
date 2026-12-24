//! What TaDock asks Windows for: the time, an alarm, the sound, and starting with the laptop.

use crate::clipboard::{copy, is_secret, paste};
use crate::reminders::Computer;
use crate::window::{MESSAGE_CLOSED, PIN_AGAIN, our_window};
use crate::{office, workshop};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use tadock_core::convert::{Kind, Way};
use tadock_core::{Day, Moment};
use windows_sys::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_LOCK_VIOLATION,
    ERROR_PATH_NOT_FOUND, ERROR_SHARING_VIOLATION, ERROR_SUCCESS, FILETIME, GetLastError, HANDLE, HWND,
    SYSTEMTIME,
};
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_NODEFAULT, SND_SYSTEM};
use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
    RegSetKeyValueW,
};
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetTickCount};
use windows_sys::Win32::System::Threading::{CreateWaitableTimerExW, SetWaitableTimer, TIMER_ALL_ACCESS};
use windows_sys::Win32::System::Time::{SystemTimeToFileTime, TzSpecificLocalTimeToSystemTime};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MB_TOPMOST, MessageBoxW, PostMessageW};

/// The apps in this list open when the user signs in to Windows. No admin rights needed.
const AT_SIGN_IN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "TaDock";

pub struct Laptop;

impl Computer for Laptop {
    fn now(&self) -> Moment {
        let mut t = SYSTEMTIME::default();
        unsafe { GetLocalTime(&mut t) };
        let day =
            Day::new(t.wYear as i32, t.wMonth as u32, t.wDay as u32).expect("the clock has no such day");
        Moment::new(day, t.wHour as u32 * 60 + t.wMinute as u32)
    }

    /// The sound Windows uses for reminders, so it follows the user's own sound settings.
    fn sound(&self) {
        let name = wide("Notification.Reminder");
        let how = SND_ALIAS | SND_ASYNC | SND_NODEFAULT | SND_SYSTEM;
        unsafe { PlaySoundW(name.as_ptr(), null_mut(), how) };
    }

    fn copy(&self, text: &str) -> bool {
        let copied = copy(our_window(), text);
        if !copied {
            say_sorry("Another app is using the clipboard, so nothing was copied. Please try again.");
        }
        copied
    }

    fn clipboard(&self) -> Option<String> {
        if is_secret() { None } else { paste(our_window()).ok() }
    }

    fn start_with_windows(&self, on: bool) {
        let (path, name) = (wide(AT_SIGN_IN), wide(NAME));
        let Ok(app) = std::env::current_exe() else { return };
        let app = wide(&format!("\"{}\"", app.display()));
        unsafe {
            if !on {
                RegDeleteKeyValueW(HKEY_CURRENT_USER, path.as_ptr(), name.as_ptr());
            } else if text(AT_SIGN_IN, NAME) != app {
                let size = size_of_val(app.as_slice()) as u32;
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    path.as_ptr(),
                    name.as_ptr(),
                    REG_SZ,
                    app.as_ptr().cast(),
                    size,
                );
            }
        }
    }

    fn dark(&self) -> bool {
        const LOOK: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
        let (path, name) = (wide(LOOK), wide("AppsUseLightTheme"));
        let (mut light, mut size) = (1u32, size_of::<u32>() as u32);
        unsafe {
            let out = (&raw mut light).cast();
            let found = RegGetValueW(
                HKEY_CURRENT_USER,
                path.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_DWORD,
                null_mut(),
                out,
                &mut size,
            );
            found == ERROR_SUCCESS && light == 0
        }
    }

    fn trouble(&self, why: &str) {
        say_sorry(&format!("TaDock couldn't save that.\n\n{why}"));
    }

    fn idle(&self) -> Duration {
        let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        let known = unsafe { GetLastInputInfo(&mut last) } != 0;
        let idle = unsafe { GetTickCount() }.wrapping_sub(last.dwTime);
        Duration::from_millis(if known { idle as u64 } else { 0 })
    }

    fn pin_again(&self) {
        unsafe { PostMessageW(our_window(), PIN_AGAIN, 0, 0) };
    }

    fn choose(&self) {
        workshop::choose();
    }

    fn has(&self, way: Way) -> bool {
        office::has(way)
    }

    fn convert(&self, number: u32, file: &Path, to: Kind) {
        workshop::start(number, file, to);
    }

    fn stop_converting(&self) {
        workshop::stop();
    }

    fn open(&self, path: &Path) {
        workshop::open(path);
    }

    fn rename(&self, old: &Path, new: &Path) -> Result<(), &'static str> {
        let (old, new) = (wide(&old.to_string_lossy()), wide(&new.to_string_lossy()));
        // Without any wishes, Windows never puts it on top of another file.
        if unsafe { MoveFileExW(old.as_ptr(), new.as_ptr(), 0) } != 0 {
            return Ok(());
        }
        Err(match unsafe { GetLastError() } {
            ERROR_ALREADY_EXISTS | ERROR_FILE_EXISTS => "There’s already a file with that name.",
            ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION => "Close it in the other app first.",
            ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => "The file isn’t there anymore.",
            _ => "Windows doesn’t allow that.",
        })
    }
}

/// How many messages are on the screen.
static MESSAGES: AtomicU32 = AtomicU32::new(0);

/// Shows a message without stopping TaDock.
pub fn say_sorry(text: &str) {
    let (text, name) = (wide(text), wide(NAME));
    let window = our_window() as usize;
    MESSAGES.fetch_add(1, Ordering::Relaxed);
    std::thread::spawn(move || unsafe {
        MessageBoxW(null_mut(), text.as_ptr(), name.as_ptr(), MB_ICONWARNING | MB_TOPMOST);
        MESSAGES.fetch_sub(1, Ordering::Relaxed);
        PostMessageW(window as HWND, MESSAGE_CLOSED, 0, 0);
    });
}

pub fn message_open() -> bool {
    MESSAGES.load(Ordering::Relaxed) > 0
}

/// A piece of text from the registry, still in Windows' own letters.
fn text(path: &str, name: &str) -> Vec<u16> {
    let (path, name) = (wide(path), wide(name));
    let mut out = vec![0u16; 1024];
    let mut size = (out.len() * 2) as u32;
    let found = unsafe {
        let to = out.as_mut_ptr().cast();
        RegGetValueW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            to,
            &mut size,
        )
    };
    out.truncate(if found == ERROR_SUCCESS { size as usize / 2 } else { 0 });
    out
}

/// Where the reminders are saved. Only this user of the laptop can see it.
pub fn folder() -> Option<PathBuf> {
    let folder = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(NAME);
    std::fs::create_dir_all(&folder).ok()?;
    Some(folder)
}

/// Rings at a time on the clock, even if the laptop slept in between. It costs nothing while waiting.
pub struct Alarm(pub HANDLE);

impl Alarm {
    pub fn new() -> Alarm {
        Alarm(unsafe { CreateWaitableTimerExW(null_mut(), null_mut(), 0, TIMER_ALL_ACCESS) })
    }

    pub fn set(&self, at: Moment) {
        let (year, month, day) = at.day().parts();
        let here = SYSTEMTIME {
            wYear: year as u16,
            wMonth: month as u16,
            wDay: day as u16,
            wHour: (at.minute() / 60) as u16,
            wMinute: (at.minute() % 60) as u16,
            ..SYSTEMTIME::default()
        };
        let (mut world, mut file) = (SYSTEMTIME::default(), FILETIME::default());
        unsafe {
            TzSpecificLocalTimeToSystemTime(null_mut(), &here, &mut world);
            SystemTimeToFileTime(&world, &mut file);
            let due = (file.dwHighDateTime as i64) << 32 | file.dwLowDateTime as i64;
            SetWaitableTimer(self.0, &due, 0, None, null_mut(), 0);
        }
    }
}

/// Windows wants text as 16-bit letters with a zero at the end.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
