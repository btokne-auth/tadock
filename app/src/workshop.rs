//! Where files are converted: in a second copy of TaDock, like the text reader. The memory it needs is
//! given back when it's done, a damaged file can't stop the cat, and a Word that hangs can be stopped.
//!
//! The second copy says how it goes, one line at a time. When its input is closed, it stops.

use crate::computer::{downloads, folder, say_sorry, wide};
use crate::convert::{News, Why};
use crate::office;
use crate::pages::Pages;
use crate::photos::Tools;
use crate::reader::{Shot, read as read_words};
use crate::reminders::{PLAYS, Wish};
use crate::sound;
use crate::window::{CHOSEN, NEWS, our_window};
use std::cell::RefCell;
use std::fs;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write, stdin};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio, exit};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tadock_core::convert::{
    Album, Block, Fonts, Gif, Inside, Kind, Moving, Paper, Picture, Trouble, Way, check, read, to_docx,
    to_md, to_pdf, to_txt,
};
use tadock_core::sound::Part;
use tadock_core::{files, snap};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree,
};
use windows::Win32::UI::Shell::{
    FOS_DONTADDTORECENT, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS,
    FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
};
use windows::core::w;
use windows_sys::Win32::Foundation::{
    ERROR_CANCELLED, ERROR_NO_ASSOCIATION, GetLastError, HWND, RECT, WAIT_OBJECT_0,
};
use windows_sys::Win32::Globalization::{GetLocaleInfoEx, LOCALE_IPAPERSIZE, LOCALE_RETURN_NUMBER};
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, GetCurrentProcess, INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, TerminateProcess,
    WaitForSingleObject,
};
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_ALLOWMULTISELECT, OFN_DONTADDTORECENT, OFN_EXPLORER, OFN_FILEMUSTEXIST,
    OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OPENFILENAMEW,
};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Shell::{
    FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SEE_MASK_FLAG_NO_UI,
    SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, SHFILEOPSTRUCTW, SHFileOperationW, ShellExecuteExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, CreateWindowExW, GetForegroundWindow, PostMessageW, SPI_GETWORKAREA,
    SW_SHOWNORMAL, SetForegroundWindow, SystemParametersInfoW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

/// What the second copy is started with.
pub const CONVERT: &str = "--convert";
pub const CHOOSE: &str = "--choose";
/// Tells that copy which TaDock wants the answer.
const ASKED_BY: &str = "TADOCK_ASKED_BY";
pub const OPEN: &str = "--open";
pub const RECYCLE: &str = "--recycle";
/// Nothing should take longer than this, except a question from Word that nobody answers.
const LONGEST: Duration = Duration::from_secs(600);
/// Files that are larger than this don't fit in the memory of an office laptop.
const LARGEST: u64 = 300 << 20;
/// A moving GIF gets smaller pictures until it isn't larger than this. Most mail and chat apps take 25 MB.
const LARGEST_GIF: usize = 25 << 20;
/// How long the longer side of its pictures can be.
const SIDES: [usize; 3] = [1280, 960, 640];
/// These come with Windows. They have the letters that TaDock's own font doesn't have.
const MORE_FONTS: [&str; 6] =
    ["segoeui.ttf", "seguisym.ttf", "seguiemj.ttf", "msyh.ttc", "malgun.ttf", "YuGothM.ttc"];

thread_local! {
    /// Closing this tells the second copy to stop.
    static WORKING: RefCell<Option<ChildStdin>> = const { RefCell::new(None) };
}
/// Can't be a folder. It means that the new file goes next to the original.
const BESIDE: &str = "?beside";
/// The second copy that shows the window to pick a file. 0 is none.
static CHOOSING: AtomicU32 = AtomicU32::new(0);

// In TaDock itself

pub fn second_copy(what: &str) -> std::io::Result<Command> {
    let mut command = Command::new(std::env::current_exe()?);
    command.arg(what).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW);
    Ok(command)
}

/// Sends something to TaDock's window, which gets it like a message from Windows.
pub fn send<T>(window: usize, message: u32, number: u32, what: T) {
    let what = Box::into_raw(Box::new(what));
    unsafe {
        if PostMessageW(window as HWND, message, number as usize, what as isize) == 0 {
            drop(Box::from_raw(what)); // TaDock is closing
        }
    }
}

/// Starts converting. How it goes comes as `NEWS` with this number. A few pictures become one file, and
/// `wait` is how long each of them shows in it, in hundredths of a second. The new file goes into `folder`,
/// or next to the original.
pub fn start(number: u32, files: &[PathBuf], to: Kind, wait: u32, folder: Option<&Path>) {
    let window = our_window() as usize;
    let started = second_copy(CONVERT).and_then(|mut command| {
        let (first, more) = files.split_first().ok_or(ErrorKind::NotFound)?;
        command.arg(first).arg(to.ending()).arg(wait.to_string());
        command.arg(folder.unwrap_or(Path::new(BESIDE))).args(more);
        let mut helper: Child = command.stdin(Stdio::piped()).spawn()?;
        // So a message from Word can come to the front.
        unsafe { AllowSetForegroundWindow(helper.id()) };
        WORKING.set(helper.stdin.take());
        Ok(helper)
    });
    let Ok(mut helper) = started else { return send(window, NEWS, number, News::Failed(Why::Other)) };
    std::thread::spawn(move || {
        let (mut ended, mut office) = (false, 0);
        let lines = helper.stdout.take().map(BufReader::new).into_iter().flat_map(BufRead::lines);
        for line in lines.map_while(Result::ok) {
            if let Some(process) = line.strip_prefix("office ") {
                office = process.parse().unwrap_or(0);
            }
            if let Some(news) = from_line(&line) {
                ended = matches!(news, News::Made { .. } | News::Failed(_));
                send(window, NEWS, number, news);
            }
        }
        let _ = helper.wait();
        if !ended {
            // It closed without a word, so the file was too much for it. Its Word may still be there.
            office::stop_this(office);
            send(window, NEWS, number, News::Failed(Why::Damaged));
        }
    });
}

pub fn stop() {
    WORKING.take();
}

/// Opens the window of Windows to pick a file or a folder. The answer comes as `CHOSEN`, with what it is for.
pub fn choose(wish: Wish) {
    let open = CHOOSING.load(Ordering::Relaxed);
    if open != 0 {
        // One is enough. It comes back to the front.
        let window = office::shown(open).first().copied().unwrap_or(null_mut());
        unsafe { SetForegroundWindow(window) };
        return;
    }
    let window = our_window() as usize;
    let what = match wish {
        Wish::Convert => "convert",
        Wish::Shelf => "shelf",
        Wish::Sound | Wish::Part => "sound",
        Wish::Folder => "folder",
    };
    let us = std::process::id().to_string();
    let started = second_copy(CHOOSE).and_then(|mut command| command.arg(what).env(ASKED_BY, us).spawn());
    let Ok(helper) = started else {
        return say_sorry("Windows didn't let TaDock open the window to choose a file.");
    };
    CHOOSING.store(helper.id(), Ordering::Relaxed);
    unsafe { AllowSetForegroundWindow(helper.id()) };
    std::thread::spawn(move || {
        let answer = helper.wait_with_output().map(|out| out.stdout).unwrap_or_default();
        CHOOSING.store(0, Ordering::Relaxed);
        let files: Vec<PathBuf> = String::from_utf8_lossy(&answer).lines().map(PathBuf::from).collect();
        send(window, CHOSEN, wish as u32, files);
    });
}

/// Keeps another part of the user's own sound. The answer comes as `CHOSEN`, too.
pub fn cut_sound(file: &Path, part: Part) {
    let window = our_window() as usize;
    let helper = second_copy(CHOOSE).and_then(|mut command| {
        command.arg("sound").arg(file).arg(part.from.to_string()).arg(part.to.to_string()).spawn()
    });
    std::thread::spawn(move || {
        let answer = helper.and_then(|helper| helper.wait_with_output()).map(|out| out.stdout);
        let answer =
            String::from_utf8_lossy(&answer.unwrap_or_default()).lines().map(PathBuf::from).collect();
        send::<Vec<PathBuf>>(window, CHOSEN, Wish::Part as u32, answer);
    });
}

/// Opens a file with the program that the user has for it. In a second copy, because Windows loads a lot
/// for this and keeps it.
pub fn open(path: &Path) {
    if let Ok(helper) = second_copy(OPEN).and_then(|mut command| command.arg(path).spawn()) {
        unsafe { AllowSetForegroundWindow(helper.id()) };
    }
}

/// Moves files of TaDock itself to the Recycle Bin, so they can still be found there.
pub fn recycle(files: &[PathBuf]) {
    for some in files.chunks(50) {
        let _ = second_copy(RECYCLE).and_then(|mut command| command.args(some).spawn());
    }
}

fn from_line(line: &str) -> Option<News> {
    let (what, rest) = line.split_once(' ').unwrap_or((line, ""));
    Some(match what {
        "part" => News::Part(rest.parse().ok()?),
        "asks" => News::Asks,
        "failed" => News::Failed(Why::from_code(rest)),
        "made" => {
            let mut parts = rest.splitn(3, ' ');
            let (count, beside) = (parts.next()?.parse().ok()?, parts.next()? == "beside");
            News::Made { path: parts.next()?.into(), count, beside }
        }
        _ => return None,
    })
}

// In the second copy

/// So two lines never mix.
static OUT: Mutex<()> = Mutex::new(());

fn tell(line: &str) {
    let _one = OUT.lock();
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

fn step(part: f32) {
    tell(&format!("part {part:.3}"));
}

/// Where Word and Excel leave the new file until it's finished.
fn bench() -> PathBuf {
    std::env::temp_dir().join(format!("TaDock-{}", std::process::id()))
}

/// Cleans up and closes.
fn leave(code: i32) -> ! {
    office::stop();
    let _ = fs::remove_dir_all(bench());
    exit(code)
}

/// Where the user wants the new file, if it isn't next to the original.
static WANTED: OnceLock<PathBuf> = OnceLock::new();

/// `TaDock.exe --convert C:\Report.docx pdf`, or with how long a picture shows, a folder and more pictures:
/// `TaDock.exe --convert C:\1.png gif 50 C:\Reports C:\2.png C:\3.png`
pub fn serve() {
    let mut names = std::env::args_os().skip(2);
    let (Some(first), Some(to)) = (names.next(), names.next()) else { exit(2) };
    let wait = names.next().and_then(|wait| wait.to_str()?.parse().ok()).unwrap_or(100);
    if let Some(folder) = names.next().filter(|folder| folder != BESIDE) {
        let _ = WANTED.set(folder.into());
    }
    let from: Vec<PathBuf> = [first].into_iter().chain(names).map(PathBuf::from).collect();
    std::thread::spawn(|| {
        // TaDock closed this, or it isn't there anymore.
        let _ = stdin().read_to_end(&mut Vec::new());
        leave(1);
    });
    std::thread::spawn(|| {
        let (mut waited, mut asked) = (Duration::ZERO, false);
        loop {
            const WAIT: Duration = Duration::from_millis(500);
            std::thread::sleep(WAIT);
            if office::asks() {
                if !asked {
                    tell("asks");
                }
                asked = true;
                continue; // whoever answers it can take their time
            }
            waited += WAIT;
            if waited > LONGEST {
                tell(&format!("failed {}", Why::TookTooLong.code()));
                leave(1);
            }
        }
    });
    let to = to.to_string_lossy();
    let kinds = [Kind::Docx, Kind::Pdf, Kind::Png, Kind::Jpg, Kind::Gif, Kind::Txt, Kind::Md];
    let made = match (kinds.into_iter().find(|kind| kind.ending() == to), &from[..]) {
        (Some(to), [one]) => convert(one, to),
        (Some(to), many) => together(many, to, wait),
        (None, _) => Err((Why::Other, "no such kind".into())),
    };
    match made {
        Ok((path, count, beside)) => {
            let place = if beside { "beside" } else { "away" };
            tell(&format!("made {count} {place} {}", path.display()));
        }
        Err((why, more)) => {
            write_down(&from, &to, why, &more);
            tell(&format!("failed {}", why.code()));
        }
    }
    leave(0);
}

pub type Failed = (Why, String);

/// Keeps the last problems in `converting.txt`, without the names of the files. It never leaves the laptop.
fn write_down(from: &[PathBuf], to: &str, why: Why, more: &str) {
    let Some(path) = folder().map(|folder| folder.join("converting.txt")) else { return };
    let old = fs::read_to_string(&path).unwrap_or_default();
    let kind = from[0].extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let mut more = more.replace(['\r', '\n'], " ");
    for file in from {
        let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        more = more.replace(&*file.to_string_lossy(), "(the file)").replace(&name, "(the file)");
    }
    let count = if from.len() > 1 { format!("{} ", from.len()) } else { String::new() };
    let new = format!("{count}{kind} to {to}: {}. {}", why.code(), more.trim());
    let mut lines: Vec<&str> = old.lines().rev().take(39).collect();
    lines.reverse();
    lines.push(&new);
    let _ = fs::write(path, lines.join("\r\n") + "\r\n");
}

fn io(why: std::io::Error, saving: bool) -> Failed {
    let kind = match why.kind() {
        ErrorKind::NotFound if !saving => Why::Gone,
        ErrorKind::StorageFull => Why::Full,
        ErrorKind::OutOfMemory | ErrorKind::FileTooLarge => Why::TooBig,
        _ if saving => Why::NoSaving,
        _ => Why::NoReading,
    };
    (kind, why.to_string())
}

fn trouble(why: Trouble) -> Failed {
    (why.into(), String::new())
}

/// Where the new file is, how many pictures there are, and if it's beside the original.
type Made = (PathBuf, usize, bool);

fn stem(file: &Path) -> String {
    file.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

pub fn load(file: &Path) -> Result<Vec<u8>, Failed> {
    if fs::metadata(file).map_err(|why| io(why, false))?.len() > LARGEST {
        return Err((Why::TooBig, String::new()));
    }
    fs::read(file).map_err(|why| io(why, false))
}

fn convert(file: &Path, to: Kind) -> Result<Made, Failed> {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let from = Kind::of(&name).ok_or((Why::Damaged, String::new()))?;
    let stem = stem(file);
    let bytes = load(file)?;
    let way = from.way(to);
    match way {
        Way::Here => {
            step(0.2);
            let mut pages: Option<Pages> = None;
            // Pages that were scanned have no words, only a picture of them.
            let mut eyes = |page: usize| {
                if pages.is_none() {
                    pages = Pages::open(&bytes).ok();
                }
                let pages = pages.as_ref()?;
                let words = pages.words(page).ok();
                let count = pages.count().unwrap_or(1).max(1);
                step(0.2 + 0.6 * (page + 1) as f32 / count as f32);
                words
            };
            let blocks = read(from, &bytes, &mut eyes).map_err(trouble)?;
            step(0.8);
            let new = match to {
                Kind::Docx => to_docx(&blocks, &stem, paper()),
                Kind::Pdf => make_pdf(&blocks, &stem),
                Kind::Md => to_md(&blocks),
                _ => to_txt(&blocks),
            };
            save(file, &stem, to, &new).map(|(path, beside)| (path, 1, beside))
        }
        Way::Word | Way::Excel => {
            // A file with a password would only make Word ask for it.
            check(from, &bytes).map_err(trouble)?;
            drop(bytes);
            step(0.1);
            fs::create_dir_all(bench()).map_err(|why| io(why, true))?;
            let new = bench().join(format!("{stem}.{}", to.ending()));
            let whole = std::path::absolute(file).unwrap_or(file.into());
            let started = |process| tell(&format!("office {process}"));
            office::convert(way, (&whole, &new), to, &started, &step)?;
            let bytes = fs::read(&new).map_err(|why| (Why::Other, why.to_string()))?;
            save(file, &stem, to, &bytes).map(|(path, beside)| (path, 1, beside))
        }
        Way::Pages => {
            let pages = Pages::open(&bytes)?;
            let broken = |why: windows::core::Error| (Why::Damaged, why.message());
            let count = pages.count().map_err(broken)?;
            save_all(file, &stem, "pages", count, |page| pages.png(page).map_err(broken))
        }
        Way::Pictures if from == Kind::Gif => {
            let mut gif = Gif::open(&bytes).map_err(trouble)?;
            let count = gif.count();
            save_all(file, &stem, "frames", count, |_| {
                gif.next_picture().map(|picture| picture.to_png()).ok_or((Why::Damaged, String::new()))
            })
        }
        Way::Pictures => {
            step(0.2);
            let new = picture(&bytes, to, &stem)?;
            step(0.9);
            save(file, &stem, to, &new).map(|(path, beside)| (path, 1, beside))
        }
    }
}

/// A few pictures as one file: a GIF that moves, or a PDF with a picture on every page.
fn together(pictures: &[PathBuf], to: Kind, wait: u16) -> Result<Made, Failed> {
    let name = files::together(&pictures.iter().map(|file| stem(file)).collect::<Vec<_>>());
    let tools = Tools::new()?;
    let new = if to == Kind::Gif {
        moving(pictures, &tools, wait)?
    } else {
        // All of them are in the memory in the end.
        let all: u64 =
            pictures.iter().filter_map(|file| fs::metadata(file).ok()).map(|about| about.len()).sum();
        if all > LARGEST {
            return Err((Why::TooBig, String::new()));
        }
        let mut album = Album::new(paper());
        for (i, file) in pictures.iter().enumerate() {
            add_page(&mut album, &load(file)?, &tools)?;
            step(0.05 + 0.9 * (i + 1) as f32 / pictures.len() as f32);
        }
        album.finish(&name)
    };
    save(&pictures[0], &name, to, &new).map(|(path, beside)| (path, 1, beside))
}

/// Most photos go into a PDF as they are, so nothing gets lost.
fn add_page(album: &mut Album, bytes: &[u8], tools: &Tools) -> Result<(), Failed> {
    let added = album.add(Inside::Jpg(bytes)) || album.add(Inside::Pixels(&first_picture(bytes, tools)?));
    if added { Ok(()) } else { Err((Why::Other, String::new())) }
}

/// The picture in a file. Of a GIF that moves, it's the first one.
pub fn first_picture(bytes: &[u8], tools: &Tools) -> Result<Picture, Failed> {
    let gif = Gif::open(bytes).ok().and_then(|mut gif| gif.next_picture().cloned());
    gif.map_or_else(|| tools.open(bytes), Ok)
}

/// It shows one picture after the other. Its size is the one that most of them have, or else the largest.
fn moving(pictures: &[PathBuf], tools: &Tools, wait: u16) -> Result<Vec<u8>, Failed> {
    let sizes: Vec<(usize, usize)> =
        pictures.iter().map(|file| tools.size(&load(file)?)).collect::<Result<_, _>>()?;
    let same = |size| sizes.iter().filter(|other| **other == size).count();
    let best = sizes.iter().rev().max_by_key(|(w, h)| (same((*w, *h)), w * h));
    let (w, h) = *best.ok_or((Why::Other, String::new()))?;
    let long = w.max(h);
    for (i, side) in SIDES.iter().map(|side| *side.min(&long)).enumerate() {
        // The smallest one counts, however large the file gets.
        let last = SIDES.get(i + 1).is_none_or(|next| *next >= long);
        let new = |size: usize| (size * side).div_ceil(long).max(1);
        let (w, h) = (new(w), new(h));
        let mut gif = Moving::new(w, h, wait).ok_or((Why::TooBig, String::new()))?;
        let mut before: Option<Picture> = None;
        for (i, file) in pictures.iter().enumerate() {
            let now = first_picture(&load(file)?, tools)?.on_sheet(w, h);
            // Only the part that is different, so screenshots of the same window stay small.
            let place = before.as_ref().map_or([0, 0, w, h], |before| now.changed(before));
            let (colours, numbers) = now.part(place).best_colours();
            gif.add(place, &colours, &numbers);
            before = Some(now);
            step(0.05 + 0.9 * (i + 1) as f32 / pictures.len() as f32);
            if gif.size() > LARGEST_GIF && !last {
                break;
            }
        }
        if gif.size() <= LARGEST_GIF || last {
            return Ok(gif.finish());
        }
    }
    Err((Why::TooBig, String::new()))
}

/// One picture as another kind.
fn picture(bytes: &[u8], to: Kind, title: &str) -> Result<Vec<u8>, Failed> {
    let tools = Tools::new()?;
    if to == Kind::Pdf {
        let mut album = Album::new(paper());
        return add_page(&mut album, bytes, &tools).map(|()| album.finish(title));
    }
    let picture = tools.open(bytes)?;
    step(0.5);
    match to {
        Kind::Png => Ok(picture.to_png()),
        Kind::Jpg => tools.jpg(picture),
        Kind::Gif => picture.to_gif().ok_or((Why::TooBig, String::new())),
        _ => {
            let mut picture = picture.solid();
            // The reader wants blue first.
            picture.pixels.chunks_exact_mut(4).for_each(|pixel| pixel.swap(0, 2));
            let shot = Shot { w: picture.w, h: picture.h, pixels: picture.pixels };
            let words = read_words(&shot).map_err(|why| (Why::NoReader, why.message()))?;
            let text = snap::text(&words);
            if text.trim().is_empty() {
                return Err((Why::Empty, String::new()));
            }
            Ok((text.trim_end().replace('\n', "\r\n") + "\r\n").into_bytes())
        }
    }
}

/// One picture is one file. More of them go in a folder of their own, "Report pages".
fn save_all(
    file: &Path,
    stem: &str,
    what: &str,
    count: usize,
    mut next: impl FnMut(usize) -> Result<Vec<u8>, Failed>,
) -> Result<Made, Failed> {
    if count == 1 {
        return save(file, stem, Kind::Png, &next(0)?).map(|(path, beside)| (path, 1, beside));
    }
    let (folder, beside) = place(file, |folder| files::make_folder(folder, &format!("{stem} {what}")))?;
    for i in 0..count {
        let saved = next(i).and_then(|picture| {
            files::save(&folder, &format!("{stem} {}", i + 1), "png", &picture).map_err(|why| io(why, true))
        });
        if let Err(why) = saved {
            let _ = fs::remove_dir_all(&folder); // it's new, so everything in it is ours
            return Err(why);
        }
        step((i + 1) as f32 / count as f32);
    }
    Ok((folder, count, beside))
}

fn save(file: &Path, name: &str, to: Kind, bytes: &[u8]) -> Result<(PathBuf, bool), Failed> {
    place(file, |folder| files::save(folder, name, to.ending(), bytes))
}

/// In the folder that the user picked, or next to the original. If it isn't there, or Windows doesn't allow
/// that, or it's a folder that gets emptied, like for a file inside a zip, then in the user's Downloads.
fn place<T>(file: &Path, make: impl Fn(&Path) -> std::io::Result<T>) -> Result<(T, bool), Failed> {
    let beside = file.parent().unwrap_or(Path::new("."));
    let wanted = WANTED.get().map_or(beside, PathBuf::as_path);
    let mut why = None;
    if WANTED.get().is_some() || !beside.starts_with(std::env::temp_dir()) {
        match make(wanted) {
            Ok(made) => return Ok((made, wanted == beside)),
            Err(problem) if problem.kind() == ErrorKind::StorageFull => return Err(io(problem, true)),
            Err(problem) => why = Some(problem),
        }
    }
    match downloads().map(|folder| make(&folder)) {
        Some(Ok(made)) => Ok((made, false)),
        Some(Err(problem)) => Err(io(why.unwrap_or(problem), true)),
        None => match why {
            Some(problem) => Err(io(problem, true)),
            None => make(beside).map(|made| (made, true)).map_err(|problem| io(problem, true)),
        },
    }
}

fn make_pdf(blocks: &[Block], title: &str) -> Vec<u8> {
    let windows = std::env::var_os("WINDIR").map_or(PathBuf::from(r"C:\Windows"), PathBuf::from);
    let font = |name: &str| fs::read(windows.join("Fonts").join(name)).ok();
    let fonts = Fonts {
        normal: include_bytes!("../fonts/Geist-Regular.ttf"),
        bold: include_bytes!("../fonts/Geist-SemiBold.ttf"),
        code: font("consola.ttf"),
        // A font that isn't there has no letters, so the next one is asked.
        more: &|i| MORE_FONTS.get(i).map(|name| font(name).unwrap_or_default()),
    };
    to_pdf(blocks, title, paper(), fonts)
}

/// The paper that people use where the laptop is set to.
fn paper() -> Paper {
    let mut size = 0u32;
    let letters = (size_of::<u32>() / size_of::<u16>()) as i32;
    let what = LOCALE_IPAPERSIZE | LOCALE_RETURN_NUMBER;
    let known = unsafe { GetLocaleInfoEx(null(), what, (&raw mut size).cast(), letters) } != 0;
    if known && size == 1 { Paper::Letter } else { Paper::A4 }
}

/// `TaDock.exe --choose convert`: shows the window to pick files, and prints the answer. With "folder", it's
/// the one to pick a folder. With "sound", it also turns the file into the sound of a reminder. If a file is
/// named after that, nobody is asked. That's how GitHub tries a few sounds.
pub fn serve_choose() {
    let what = std::env::args().nth(2).unwrap_or_default();
    std::thread::spawn(close_with_tadock);
    let files = match std::env::args_os().nth(3) {
        Some(file) => vec![file.into()],
        None if what == "folder" => in_front("Save new files in this folder", ask_folder),
        None => ask(&what),
    };
    files.iter().for_each(|file| println!("{}", file.display()));
    if what == "sound"
        && let Some(own) = files.first().and_then(|file| sound::take(file, part()))
    {
        println!("{PLAYS}{}", own.map(|own| own.to_string()).unwrap_or_default());
    }
}

/// Without the TaDock that asked, nobody needs the answer. A window that stays open would also keep
/// `TaDock.exe` in use, and then it can't be replaced with a newer one.
fn close_with_tadock() {
    let Some(asked) = std::env::var(ASKED_BY).ok().and_then(|id| id.parse().ok()) else { return };
    unsafe {
        let tadock = OpenProcess(PROCESS_SYNCHRONIZE, 0, asked);
        if !tadock.is_null() && WaitForSingleObject(tadock, INFINITE) == WAIT_OBJECT_0 {
            // Right away, whatever the window is doing. There is nothing to save.
            TerminateProcess(GetCurrentProcess(), 0);
        }
    }
}

/// The part of a sound that was picked, after the name of its file.
fn part() -> Option<Part> {
    let mut numbers = std::env::args().skip(4).map(|n| n.parse().ok());
    Some(Part { from: numbers.next()??, to: numbers.next()?? })
}

/// Shows a window of Windows on top of everything and in the middle of the screen. After that, the app from
/// before gets the keyboard back.
fn in_front<T>(title: &str, show: impl FnOnce(HWND) -> T) -> T {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let before = GetForegroundWindow();
        // Such a window goes above the one it belongs to, and on the same place. So this one, which nobody
        // sees, is on top and in the middle.
        let mut screen = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut screen).cast(), 0);
        let (w, h) = (screen.right - screen.left, screen.bottom - screen.top);
        let (class, title) = (wide("STATIC"), wide(title));
        let owner = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            screen.left + w / 5,
            screen.top + h / 5,
            w * 3 / 5,
            h * 3 / 5,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        );
        SetForegroundWindow(owner);
        let answer = show(owner);
        SetForegroundWindow(before);
        // If something was picked, TaDock can take the keyboard after that.
        AllowSetForegroundWindow(ASFW_ANY);
        answer
    }
}

/// The window to pick files. For the shelf, it shows every kind of file.
fn ask(what: &str) -> Vec<PathBuf> {
    let (kinds, title) = match what {
        "shelf" => ("All files\0*.*\0".into(), "Add to your shelf"),
        "sound" => {
            let known = "*.wav;*.mp3;*.m4a;*.aac;*.wma;*.flac;*.ogg";
            (format!("Sounds\0{known}\0All files\0*.*\0"), "Choose a sound for your reminders")
        }
        _ => {
            let known = "*.docx;*.xlsx;*.pdf;*.md;*.markdown;*.txt;*.png;*.jpg;*.jpeg;*.jfif;*.gif;*.webp;*.bmp;\
                         *.tif;*.tiff;*.heic";
            (
                format!("Files TaDock can convert\0{known}\0All files\0*.*\0"),
                "Choose a file, or a few pictures for one GIF or PDF",
            )
        }
    };
    let mut name = vec![0u16; 32_768];
    let picked = in_front(title, |owner| {
        let (kinds, title) = (wide(&kinds), wide(title));
        let mut how: OPENFILENAMEW = unsafe { std::mem::zeroed() };
        how.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        how.hwndOwner = owner;
        how.lpstrFilter = kinds.as_ptr();
        how.lpstrFile = name.as_mut_ptr();
        how.nMaxFile = name.len() as u32;
        how.lpstrTitle = title.as_ptr();
        how.Flags = OFN_EXPLORER
            | OFN_FILEMUSTEXIST
            | OFN_HIDEREADONLY
            | OFN_NOCHANGEDIR
            | OFN_DONTADDTORECENT
            | if what == "sound" { 0 } else { OFN_ALLOWMULTISELECT };
        unsafe { GetOpenFileNameW(&mut how) != 0 }
    });
    if !picked {
        return Vec::new();
    }
    // One file is its whole path. More of them are the folder first, and then every name.
    let parts = name.split(|c| *c == 0).take_while(|part| !part.is_empty());
    let parts: Vec<String> = parts.map(String::from_utf16_lossy).collect();
    match &parts[..] {
        [folder, names @ ..] if !names.is_empty() => {
            names.iter().map(|name| Path::new(folder).join(name)).collect()
        }
        _ => parts.iter().map(PathBuf::from).collect(),
    }
}

/// The window to pick a folder. Empty if the user changed their mind.
fn ask_folder(owner: HWND) -> Vec<PathBuf> {
    let ask = || unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).ok()?;
        let window: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        // Only folders that are really on a disk, so not "This PC".
        window.SetOptions(
            FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR | FOS_DONTADDTORECENT,
        )?;
        window.SetTitle(w!("Save new files in this folder"))?;
        window.SetOkButtonLabel(w!("Save here"))?;
        window.Show(Some(windows::Win32::Foundation::HWND(owner)))?; // an error if nothing was picked
        let name = window.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = PathBuf::from(String::from_utf16_lossy(name.as_wide()));
        CoTaskMemFree(Some(name.0.cast()));
        windows::core::Result::Ok(path)
    };
    ask().into_iter().collect()
}

/// `TaDock.exe --recycle C:\...\Screenshot.png`
pub fn serve_recycle() {
    let files: Vec<String> = std::env::args().skip(2).collect();
    if files.is_empty() {
        return;
    }
    // Every name ends with a zero, and so does the list.
    let list = wide(&(files.join("\0") + "\0"));
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mut how: SHFILEOPSTRUCTW = std::mem::zeroed();
        how.wFunc = FO_DELETE;
        how.pFrom = list.as_ptr();
        how.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT) as u16;
        SHFileOperationW(&mut how);
    }
}

/// `TaDock.exe --open C:\Report.pdf`
pub fn serve_open() {
    let Some(path) = std::env::args_os().nth(2) else { return };
    let (path, open_with) = (wide(&path.to_string_lossy()), wide("openas"));
    let open = |verb, quiet| unsafe {
        let mut how: SHELLEXECUTEINFOW = std::mem::zeroed();
        how.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        how.fMask = SEE_MASK_NOASYNC | quiet; // this copy closes right after
        how.lpVerb = verb;
        how.lpFile = path.as_ptr();
        how.nShow = SW_SHOWNORMAL;
        if ShellExecuteExW(&mut how) != 0 { 0 } else { GetLastError() }
    };
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
    match open(null(), SEE_MASK_FLAG_NO_UI) {
        0 | ERROR_CANCELLED => {}
        // Nothing opens this kind of file yet, so Windows asks which app to use.
        ERROR_NO_ASSOCIATION => _ = open(open_with.as_ptr(), 0),
        // Let Windows say what's wrong.
        _ => _ = open(null(), 0),
    }
}
