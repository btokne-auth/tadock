//! What TaDock asks Windows for: the time, an alarm, the sound, and starting with the laptop.

use crate::clipboard::{MOST_LETTERS, copy, copy_file, copy_picture, is_secret, paste};
use crate::pin;
use crate::pinned::{Pinning, Pixels, ToPin};
use crate::reader::Shot;
use crate::reminders::{Computer, Pictures, Wish};
use crate::shelf::Load;
use crate::window::{
    DRAWN, LOST, MESSAGE_CLOSED, PIN_AGAIN, hide_from_sharing, last_shot, listen, our_window, pin_fed, pull,
};
use crate::workshop::send;
use crate::{office, sound, workshop};
use std::collections::HashSet;
use std::io::{Error, ErrorKind, Read, Result as Io};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use tadock_core::convert::{Kind, Picture, Way, text_of};
use tadock_core::resize::resize;
use tadock_core::sound::Part;
use tadock_core::zone::{Change, MANILA, Zone};
use tadock_core::{Day, Keys, Moment, Sound, files};
use windows_sys::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_LOCK_VIOLATION,
    ERROR_NO_ASSOCIATION, ERROR_PATH_NOT_FOUND, ERROR_SHARING_VIOLATION, ERROR_SUCCESS, FILETIME,
    GetLastError, HANDLE, HWND, SYSTEMTIME,
};
use windows_sys::Win32::Globalization::{GEOCLASS_NATION, GetUserGeoID};
use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, MoveFileExW};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
    RegSetKeyValueW,
};
use windows_sys::Win32::System::SystemInformation::{
    GetLocalTime, GetTickCount, GetVersionExW, OSVERSIONINFOW,
};
use windows_sys::Win32::System::Threading::{CreateWaitableTimerExW, SetWaitableTimer, TIMER_ALL_ACCESS};
use windows_sys::Win32::System::Time::{
    DYNAMIC_TIME_ZONE_INFORMATION, GetDynamicTimeZoneInformation, SystemTimeToFileTime,
    TzSpecificLocalTimeToSystemTime,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::Shell::{ASSOCF_INIT_IGNOREUNKNOWN, ASSOCSTR_PROGID, AssocQueryStringW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, MB_ICONWARNING, MB_TOPMOST, MessageBoxW, PostMessageW, SM_CXVIRTUALSCREEN,
    SM_CYVIRTUALSCREEN,
};

/// The apps in this list open when the user signs in to Windows. No admin rights needed.
const AT_SIGN_IN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "TaDock";
/// The number that Windows has for the Philippines.
const PHILIPPINES: i32 = 201;

pub struct Laptop;

impl Computer for Laptop {
    fn now(&self) -> Moment {
        let mut t = SYSTEMTIME::default();
        unsafe { GetLocalTime(&mut t) };
        let day =
            Day::new(t.wYear as i32, t.wMonth as u32, t.wDay as u32).expect("the clock has no such day");
        Moment::new(day, t.wHour as u32 * 60 + t.wMinute as u32)
    }

    fn zone(&self) -> Zone {
        let mut zone = DYNAMIC_TIME_ZONE_INFORMATION::default();
        unsafe { GetDynamicTimeZoneInformation(&mut zone) };
        // Without a year it's the same every time, like "the last Sunday of March". Without a month it never changes.
        let change = |at: &SYSTEMTIME| {
            let (month, week, weekday) = (at.wMonth as u32, at.wDay as u32, at.wDayOfWeek as u32);
            let minute = at.wHour as u32 * 60 + at.wMinute as u32;
            (at.wYear == 0 && (1..=12).contains(&month)).then_some(Change { month, week, weekday, minute })
        };
        let summer = change(&zone.DaylightDate).zip(change(&zone.StandardDate));
        let name: String = String::from_utf16_lossy(&zone.TimeZoneKeyName).trim_end_matches('\0').into();
        let in_manila = name == MANILA.0 && unsafe { GetUserGeoID(GEOCLASS_NATION) } == PHILIPPINES;
        Zone {
            name,
            here: in_manila.then_some(MANILA.1),
            ahead: -(zone.Bias + zone.StandardBias),
            // The user can turn this off in Windows.
            summer: summer
                .filter(|_| !zone.DynamicDaylightTimeDisabled)
                .map(|(from, until)| (from, until, zone.StandardBias - zone.DaylightBias)),
        }
    }

    fn sound(&self, sound: Sound, volume: u32) {
        sound::play(sound, volume);
    }

    fn copy(&self, text: &str) -> bool {
        or_sorry(copy(our_window(), text))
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

    fn shortcut(&self, which: i32, keys: Option<Keys>) -> bool {
        listen(which, keys)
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

    fn pin(&self, what: ToPin) -> Pinning {
        let how = pin::how(&what);
        if how != Pinning::TooMany {
            pin_fed(what);
        }
        how
    }

    fn choose(&self, wish: Wish) {
        workshop::choose(wish);
    }

    fn cut_sound(&self, file: &Path, part: Part) {
        workshop::cut_sound(file, part);
    }

    fn has(&self, way: Way) -> bool {
        office::has(way)
    }

    fn convert(&self, number: u32, files: &[PathBuf], to: Kind, wait: u32, folder: Option<&Path>) {
        workshop::start(number, files, to, wait, folder);
    }

    fn stop_converting(&self) {
        workshop::stop();
    }

    fn open(&self, path: &Path) {
        workshop::open(path);
    }

    fn has_app_for(&self, ending: &str) -> bool {
        let (ending, mut long) = (wide(&format!(".{ending}")), 0);
        let (how, what) = (ASSOCF_INIT_IGNOREUNKNOWN, ASSOCSTR_PROGID);
        let answer =
            unsafe { AssocQueryStringW(how, what, ending.as_ptr(), null(), null_mut(), &raw mut long) };
        answer as u32 & 0xFFFF != ERROR_NO_ASSOCIATION
    }

    /// Only the kinds that go to a browser or a mail program. Anything else could start any program.
    fn open_link(&self, address: &str) {
        let kind = address.split_once(':').map(|(kind, _)| kind.to_lowercase());
        if matches!(kind.as_deref(), Some("http" | "https" | "mailto")) {
            workshop::open(Path::new(address));
        }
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

    fn copy_file(&self, path: &Path) -> bool {
        or_sorry(copy_file(our_window(), path))
    }

    fn copy_picture(&self, path: &Path) -> bool {
        let Some(picture) = read_pixels(path) else {
            say_sorry("The picture isn’t there anymore, so nothing was copied.");
            return false;
        };
        or_sorry(copy_picture(our_window(), &picture))
    }

    fn there(&self, path: &Path) -> bool {
        far_away(path) || path.exists()
    }

    fn is_folder(&self, path: &Path) -> bool {
        !far_away(path) && path.is_dir()
    }

    fn size(&self, path: &Path) -> u64 {
        std::fs::metadata(path).map_or(0, |about| about.len())
    }

    fn age(&self, path: &Path) -> Option<i64> {
        let changed = std::fs::metadata(path).ok()?.modified().ok()?;
        Some((changed.elapsed().ok()?.as_secs() / 60) as i64)
    }

    fn save_snap(&self, name: &str) -> Option<PathBuf> {
        let window = our_window() as usize;
        let sorry = move |_, why| say_sorry_to(window, &format!("TaDock couldn't save that.\n\n{why}"));
        write_shot(Pictures::Shelf, name, last_shot()?, sorry)
            .inspect_err(|why| self.trouble(&why.to_string()))
            .ok()
    }

    fn keep_snap(&self, name: &str) -> Result<PathBuf, &'static str> {
        let window = our_window() as usize;
        let lost = move |path, why| send(window, LOST, 0, (path, in_short(&why)));
        let shot = last_shot().ok_or("The picture is gone.")?;
        write_shot(Pictures::Reminders, name, shot, lost).map_err(|why| in_short(&why))
    }

    fn keep_copy(&self, path: &Path, name: &str) -> Result<PathBuf, &'static str> {
        finish_writing(); // it may be from a moment ago
        let gone = |why: Error| match why.kind() {
            ErrorKind::NotFound => "The picture is gone.",
            _ => "Windows couldn’t open it.",
        };
        let bytes = std::fs::read(path).map_err(gone)?;
        save_in(Pictures::Reminders, name, &ending(path), &bytes).map_err(|why| in_short(&why))
    }

    fn picture_size(&self, file: Option<&Path>) -> Option<(u32, u32)> {
        let Some(file) = file else { return last_shot().map(|shot| (shot.w as u32, shot.h as u32)) };
        png_size(file).or_else(|| {
            // It may still be on its way to the disk.
            let waits = WRITING.load(Ordering::Relaxed) > 0 && self.size(file) == 0;
            waits.then(finish_writing).and_then(|()| png_size(file))
        })
    }

    fn draw_picture(&self, number: u32, file: Option<&Path>, (w, h): (u32, u32)) {
        let (window, file, shot) = (our_window() as usize, file.map(PathBuf::from), last_shot());
        std::thread::spawn(move || {
            let picture = match file {
                Some(file) => read_pixels(&file),
                None => shot.map(|shot| shot_pixels(&shot)),
            };
            let resized = |old: Pixels| {
                let (from, to) = ((old.width(), old.height()), (w, h));
                if from == to {
                    return old;
                }
                let [from, to] = [from, to].map(|(w, h)| (w as usize, h as usize));
                let mut new = Pixels::new(w, h);
                new.make_mut_bytes().copy_from_slice(&resize(old.as_bytes(), from, to));
                new
            };
            send(window, DRAWN, number, picture.map(resized));
        });
    }

    fn save_picture_in(&self, from: Option<&Path>, name: &str, folder: &Path) -> Option<PathBuf> {
        let Some(from) = from else { return save_pixels_in(name, &shot_pixels(&*last_shot()?), folder) };
        finish_writing(); // it may be from a moment ago
        match std::fs::read(from) {
            Ok(bytes) => save_new(name, &ending(from), &bytes, folder),
            Err(_) => {
                say_sorry("The picture isn’t there anymore, so nothing was saved.");
                None
            }
        }
    }

    fn save_picture(&self, name: &str, bytes: &[u8]) -> Option<PathBuf> {
        let (stem, ending) = name.rsplit_once('.')?;
        save_in(Pictures::Shelf, stem, ending, bytes).inspect_err(|why| self.trouble(&why.to_string())).ok()
    }

    fn text_in(&self, path: &Path) -> Result<String, &'static str> {
        const TOO_MUCH: &str = "Too much text";
        // Some letters take more than one byte, but never more than four.
        if self.size(path) > 4 * MOST_LETTERS as u64 {
            return Err(TOO_MUCH);
        }
        let bytes = std::fs::read(path).map_err(|_| "Can’t open it")?;
        let text = text_of(&bytes).replace("\r\n", "\n");
        if text.chars().count() > MOST_LETTERS { Err(TOO_MUCH) } else { Ok(text) }
    }

    fn downloads(&self) -> Option<PathBuf> {
        downloads()
    }

    fn save_text(&self, name: &str, ending: &str, text: &str, folder: &Path) -> Option<PathBuf> {
        let text = text.trim_end().replace("\r\n", "\n").replace('\n', "\r\n") + "\r\n";
        save_new(name, ending, text.as_bytes(), folder)
    }

    fn pull(&self, load: Load) {
        pull(load);
    }

    fn hide_from_sharing(&self, on: bool) -> bool {
        // Version 2004 of Windows 10 is the first one that leaves a window out. Before that, everyone would
        // see a black box instead.
        const FIRST: u32 = 19041;
        let size = size_of::<OSVERSIONINFOW>() as u32;
        let mut about = OSVERSIONINFOW { dwOSVersionInfoSize: size, ..Default::default() };
        let new = unsafe { GetVersionExW(&mut about) } != 0 && about.dwBuildNumber >= FIRST;
        !on && hide_from_sharing(false) || on && new && hide_from_sharing(true)
    }

    /// Only the names of the files count, because Windows can write the same folder in more than one way.
    fn clean_up(&self, folder: Pictures, except: &[PathBuf]) {
        let old = others(folder, except);
        if !old.is_empty() {
            workshop::recycle(&old);
        }
    }
}

/// It's on another computer. That one could be off, and then asking about it could take half a minute.
fn far_away(path: &Path) -> bool {
    const REMOTE: u32 = 4;
    let root = path.components().next().map(|drive| Path::new(&drive).to_string_lossy().into_owned() + "\\");
    let root = root.unwrap_or_default();
    root.starts_with(r"\\") || unsafe { GetDriveTypeW(wide(&root).as_ptr()) } == REMOTE
}

pub fn or_sorry(copied: bool) -> bool {
    if !copied {
        say_sorry("Another app is using the clipboard, so nothing was copied. Please try again.");
    }
    copied
}

/// How many pictures are on their way to the disk.
static WRITING: AtomicU32 = AtomicU32::new(0);

/// Saves a snap as a picture. Packing a large one takes a moment, so that goes on beside everything else. If it
/// doesn't work in the end, `lost` hears why.
fn write_shot(
    folder: Pictures,
    name: &str,
    shot: Arc<Shot>,
    lost: impl FnOnce(PathBuf, Error) + Send + 'static,
) -> Io<PathBuf> {
    let folder = pictures_folder(folder).ok_or(ErrorKind::NotFound)?;
    std::fs::create_dir_all(&folder)?;
    let (path, file) = files::start(&folder, name, "png")?;
    let new = path.clone();
    WRITING.fetch_add(1, Ordering::Relaxed);
    std::thread::spawn(move || {
        let pixels = shot.pixels.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
        let bytes = Picture { w: shot.w, h: shot.h, pixels }.to_png();
        let done = files::finish(&new, file, &bytes);
        WRITING.fetch_sub(1, Ordering::Relaxed);
        if let Err(why) = done {
            lost(new, why);
        }
    });
    Ok(path)
}

/// Waits for them, but not forever.
pub fn finish_writing() {
    let start = Instant::now();
    while WRITING.load(Ordering::Relaxed) > 0 && start.elapsed() < Duration::from_secs(3) {
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Why something couldn't be saved, for a line on a card.
fn in_short(why: &Error) -> &'static str {
    match why.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => "The disk is full.",
        ErrorKind::PermissionDenied => "Windows doesn’t allow that.",
        _ => "Windows couldn’t save it.",
    }
}

/// Saves a picture of a pin next to the other screenshots. This waits until it's done, because the pin goes
/// away after it. None if it didn't work. The user already knows then.
pub fn save_pixels(name: &str, picture: &Pixels) -> Option<PathBuf> {
    save_in(Pictures::Shelf, name, "png", &png_of(picture))
        .inspect_err(|why| Laptop.trouble(&why.to_string()))
        .ok()
}

fn png_of(picture: &Pixels) -> Vec<u8> {
    let pixels = picture.as_bytes().chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
    Picture { w: picture.width() as usize, h: picture.height() as usize, pixels }.to_png()
}

/// A new file for the user, in the folder that they picked. The user already knows if it didn't work.
pub fn save_pixels_in(name: &str, picture: &Pixels, folder: &Path) -> Option<PathBuf> {
    save_new(name, "png", &png_of(picture), folder)
}

fn save_new(name: &str, ending: &str, bytes: &[u8], folder: &Path) -> Option<PathBuf> {
    let save = |folder: &Path| files::save(folder, name, ending, bytes);
    // That folder may be gone, or on a disk that isn't there right now.
    let saved = save(folder).or_else(|why| downloads().map_or(Err(why), |folder| save(&folder)));
    saved.inspect_err(|why| Laptop.trouble(&why.to_string())).ok()
}

/// Saves a picture in one of TaDock's own folders.
fn save_in(folder: Pictures, name: &str, ending: &str, bytes: &[u8]) -> Io<PathBuf> {
    let folder = pictures_folder(folder).ok_or(ErrorKind::NotFound)?;
    std::fs::create_dir_all(&folder)?;
    files::save(&folder, name, ending, bytes)
}

/// "png"
fn ending(path: &Path) -> String {
    path.extension().unwrap_or_default().to_string_lossy().into_owned()
}

/// None if it's gone, or not a picture that TaDock saved.
pub fn read_pixels(path: &Path) -> Option<Pixels> {
    Picture::from_png(&std::fs::read(path).ok()?).map(pixels_of)
}

/// Only the start of the file is needed for this.
fn png_size(path: &Path) -> Option<(u32, u32)> {
    let mut start = [0; 29];
    std::fs::File::open(path).ok()?.read_exact(&mut start).ok()?;
    Picture::png_size(&start)
}

/// The same for a picture that may be from a web page. That one can be see-through, or larger than all screens
/// together, and then this is None.
pub fn read_snap(path: &Path) -> Option<Pixels> {
    let (w, h) = png_size(path)?;
    let screens =
        [SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN].map(|side| unsafe { GetSystemMetrics(side) } as u64);
    if w as u64 * h as u64 > screens[0] * screens[1] {
        return None;
    }
    let picture = Picture::from_png(&std::fs::read(path).ok()?)?;
    picture.pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255).then(|| pixels_of(picture))
}

/// What is see-through in it becomes white.
fn pixels_of(picture: Picture) -> Pixels {
    let mut pixels = Pixels::new(picture.w as u32, picture.h as u32);
    for (new, old) in pixels.make_mut_bytes().chunks_exact_mut(3).zip(picture.pixels.chunks_exact(4)) {
        new.copy_from_slice(&Picture::on_paper(old));
    }
    pixels
}

/// The last snap, without the fourth byte of every pixel.
pub fn shot_pixels(shot: &Shot) -> Pixels {
    let mut pixels = Pixels::new(shot.w as u32, shot.h as u32);
    for (new, old) in pixels.make_mut_bytes().chunks_exact_mut(3).zip(shot.pixels.chunks_exact(4)) {
        new.copy_from_slice(&[old[2], old[1], old[0]]);
    }
    pixels
}

/// The other way round, so it can be used like the last snap.
pub fn shot_of(picture: &Pixels) -> Shot {
    let pixels = picture.as_bytes().chunks_exact(3).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
    Shot { w: picture.width() as usize, h: picture.height() as usize, pixels }
}

/// Where screenshots are that only exist on the shelf, and where a reminder keeps its own.
pub fn pictures_folder(which: Pictures) -> Option<PathBuf> {
    let name = match which {
        Pictures::Shelf => "shelf",
        Pictures::Reminders => "reminders",
    };
    folder().map(|folder| folder.join(name))
}

fn pictures_in(folder: Pictures) -> Vec<PathBuf> {
    let files = pictures_folder(folder).and_then(|folder| std::fs::read_dir(folder).ok());
    let paths = files.into_iter().flatten().flatten().map(|file| file.path());
    // Snaps are PNG, and pictures from web pages are anything else.
    let is_picture = |path: &PathBuf| Kind::of(&path.to_string_lossy()).is_some_and(Kind::is_picture);
    paths.filter(is_picture).collect()
}

/// All the pictures in this folder except these. Only the names count, because Windows can write the same folder in
/// more than one way.
fn others(folder: Pictures, except: &[PathBuf]) -> Vec<PathBuf> {
    let name = |path: &PathBuf| path.file_name().map(|name| name.to_string_lossy().to_lowercase());
    let still: HashSet<Option<String>> = except.iter().map(name).collect();
    pictures_in(folder).into_iter().filter(|path| !still.contains(&name(path))).collect()
}

/// The saved list was damaged. These are the pictures for the shelf, also the ones of reminders that aren't in the
/// list anymore. `known` are the ones that still are.
pub fn lost_pictures(known: &[PathBuf]) -> Vec<PathBuf> {
    for path in others(Pictures::Reminders, known) {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let _ = std::fs::read(&path)
            .and_then(|bytes| save_in(Pictures::Shelf, &name, &ending(&path), &bytes))
            .and_then(|_| std::fs::remove_file(&path));
    }
    pictures_in(Pictures::Shelf)
}

/// How many messages are on the screen.
static MESSAGES: AtomicU32 = AtomicU32::new(0);

/// Shows a message without stopping TaDock.
pub fn say_sorry(text: &str) {
    say_sorry_to(our_window() as usize, text);
}

/// The same from another thread, which has to know TaDock's window.
fn say_sorry_to(window: usize, text: &str) {
    let (text, name) = (wide(text), wide(NAME));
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
pub fn text(path: &str, name: &str) -> Vec<u16> {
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

/// The user's Downloads, also when it was moved to another place.
pub fn downloads() -> Option<PathBuf> {
    const FOLDERS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders";
    let moved = text(FOLDERS, "{374DE290-123F-4565-9164-39C4925E467B}");
    let moved = PathBuf::from(String::from_utf16_lossy(&moved).trim_end_matches('\0'));
    let usual = std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join("Downloads"));
    [Some(moved), usual].into_iter().flatten().find(|folder| folder.is_dir())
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
