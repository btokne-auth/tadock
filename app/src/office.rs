//! Lets Word and Excel do what only they do well. They work without showing anything, and what is already
//! open in them is never touched, because TaDock starts a Word or an Excel of its own.

use crate::computer::wide;
use crate::convert::Why;
use crate::full_screen::class;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use tadock_core::convert::{Kind, Way};
use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, CLSIDFromProgID, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    DISPATCH_FLAGS, DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT, DISPPARAMS, EXCEPINFO,
    IDispatch,
};
use windows::Win32::System::Ole::DISPID_PROPERTYPUT;
use windows::Win32::System::Variant::{VARIANT, VT_BSTR, VT_DISPATCH, VT_ERROR, VT_I2, VT_I4, VT_R8};
use windows::core::{Error, GUID, HRESULT, HSTRING, PCWSTR};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, INVALID_HANDLE_VALUE, LPARAM, RECT};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowRect, GetWindowThreadProcessId, HWND_TOPMOST, IsWindowVisible, SWP_NOMOVE,
    SWP_NOSIZE, SWP_SHOWWINDOW, SetWindowPos,
};

/// It's busy with something else. Ask again in a moment.
const BUSY: [HRESULT; 2] = [HRESULT(0x8001_0001_u32 as i32), HRESULT(0x8001_010A_u32 as i32)];
/// "This one isn't filled in."
const LEFT_OUT: i32 = 0x8002_0004_u32 as i32;
/// "The password is incorrect." The number is from Word.
const WRONG_PASSWORD: HRESULT = HRESULT(0x800A_1520_u32 as i32);
/// A password that nobody has. With it, a protected file gives an error instead of a question.
const NO_PASSWORD: &str = "-";
/// How wide a sheet can be, in points, before Excel cuts it into pieces. On a page that stands up, and on
/// one that lies on its side.
const STANDING: f64 = 490.0;
const LYING: f64 = 740.0;

/// The process of the Word or Excel that TaDock started. 0 is none.
static OURS: AtomicU32 = AtomicU32::new(0);

/// What went wrong, in the words of Word or Excel.
struct Problem {
    code: HRESULT,
    said: String,
}

impl From<Error> for Problem {
    fn from(why: Error) -> Problem {
        Problem { code: why.code(), said: why.message() }
    }
}

type Result<T> = std::result::Result<T, Problem>;

/// Something inside Word or Excel: the program itself, its documents, or one document.
struct Thing(IDispatch);

impl Thing {
    fn ask(&self, name: &str, how: DISPATCH_FLAGS, args: &[VARIANT]) -> Result<VARIANT> {
        let name = HSTRING::from(name);
        // The last one comes first.
        let mut args: Vec<VARIANT> = args.iter().rev().cloned().collect();
        let mut new_value = DISPID_PROPERTYPUT;
        let mut all =
            DISPPARAMS { rgvarg: args.as_mut_ptr(), cArgs: args.len() as u32, ..DISPPARAMS::default() };
        if how == DISPATCH_PROPERTYPUT {
            all.rgdispidNamedArgs = &mut new_value;
            all.cNamedArgs = 1;
        }
        for _ in 0..120 {
            let (mut id, mut answer, mut problem) = (0, VARIANT::default(), EXCEPINFO::default());
            let asked = unsafe {
                self.0.GetIDsOfNames(&GUID::zeroed(), &PCWSTR(name.as_ptr()), 1, 0, &mut id).and_then(|()| {
                    let (answer, problem) = (Some(&raw mut answer), Some(&raw mut problem));
                    self.0.Invoke(id, &GUID::zeroed(), 0, how, &all, answer, problem, None)
                })
            };
            match asked {
                Ok(()) => return Ok(answer),
                Err(why) if BUSY.contains(&why.code()) => std::thread::sleep(Duration::from_millis(250)),
                Err(why) => {
                    let own = problem.scode != 0;
                    let said = if own { problem.bstrDescription.to_string() } else { why.message() };
                    let code = if own { HRESULT(problem.scode) } else { why.code() };
                    return Err(Problem { code, said: format!("{name}: {said}") });
                }
            }
        }
        Err(Problem { code: BUSY[1], said: format!("{name}: always busy") })
    }

    fn run(&self, name: &str, args: &[VARIANT]) -> Result<VARIANT> {
        self.ask(name, DISPATCH_METHOD, args)
    }

    fn set(&self, name: &str, value: impl Into<VARIANT>) -> Result<VARIANT> {
        self.ask(name, DISPATCH_PROPERTYPUT, &[value.into()])
    }

    fn get(&self, name: &str) -> Result<Thing> {
        thing(&self.ask(name, DISPATCH_PROPERTYGET, &[])?)
    }

    /// 0 if it isn't a number.
    fn number(&self, name: &str) -> f64 {
        let answer = self.ask(name, DISPATCH_PROPERTYGET, &[]).unwrap_or_default();
        let inside = unsafe { &answer.Anonymous.Anonymous };
        match inside.vt {
            VT_I2 => unsafe { inside.Anonymous.iVal }.into(),
            VT_I4 => unsafe { inside.Anonymous.lVal }.into(),
            VT_R8 => unsafe { inside.Anonymous.dblVal },
            _ => 0.0,
        }
    }

    fn count(&self) -> i32 {
        self.number("Count") as i32
    }

    /// True if this is a text, and not an empty one.
    fn has_text(&self, name: &str) -> bool {
        let answer = self.ask(name, DISPATCH_PROPERTYGET, &[]).unwrap_or_default();
        let inside = unsafe { &answer.Anonymous.Anonymous };
        inside.vt == VT_BSTR && unsafe { !inside.Anonymous.bstrVal.is_empty() }
    }
}

fn thing(answer: &VARIANT) -> Result<Thing> {
    let inside = unsafe { &answer.Anonymous.Anonymous };
    let found = if inside.vt == VT_DISPATCH { unsafe { (*inside.Anonymous.pdispVal).clone() } } else { None };
    found.map(Thing).ok_or(Problem { code: HRESULT(LEFT_OUT), said: "nothing came back".into() })
}

fn left_out() -> VARIANT {
    let mut empty = VARIANT::default();
    unsafe {
        let inside = &mut *empty.Anonymous.Anonymous;
        inside.vt = VT_ERROR;
        inside.Anonymous.scode = LEFT_OUT;
    }
    empty
}

/// Makes the new file. `started` hears which process Word or Excel is, and `step` how far it is. The text
/// of an error is for `converting.txt`.
pub fn convert(
    way: Way,
    (from, new): (&Path, &Path),
    to: Kind,
    started: &dyn Fn(u32),
    step: &dyn Fn(f32),
) -> std::result::Result<(), (Why, String)> {
    let word = way == Way::Word;
    let (name, program) =
        if word { ("Word.Application", "WINWORD.EXE") } else { ("Excel.Application", "EXCEL.EXE") };
    let failed = |why: Problem| {
        let wrong = why.code == WRONG_PASSWORD;
        let kind = if word { Why::Word } else { Why::Excel };
        (if wrong { Why::Locked } else { kind }, format!("{:08X} {}", why.code.0, why.said))
    };
    let missing = |why: Error| (if word { Why::NoWord } else { Why::NoExcel }, why.message());
    let app = unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let id = CLSIDFromProgID(&HSTRING::from(name)).map_err(missing)?;
        let before = running(program);
        let app = CoCreateInstance(&id, None, CLSCTX_LOCAL_SERVER).map_err(|why| failed(why.into()))?;
        // The only one that wasn't there before is ours. If that isn't clear, it's left alone.
        let new: Vec<u32> = running(program).into_iter().filter(|id| !before.contains(id)).collect();
        let ours = if let [one] = new[..] { one } else { 0 };
        OURS.store(ours, Ordering::Relaxed);
        started(ours);
        Thing(app)
    };
    step(0.25);
    let (from, new) = (from.to_string_lossy().into_owned(), new.to_string_lossy().into_owned());
    let made = work(&app, word, &from, &new, to, step);
    if is_theirs(&app, word) {
        // The user opened something in the meantime, and Windows gave it to this one. So now it's theirs.
        let _ = if word { app.set("DisplayAlerts", -1) } else { app.set("DisplayAlerts", true) };
        let _ = app.set("Visible", true);
        OURS.store(0, Ordering::Relaxed);
        return made.map_err(failed);
    }
    // Closes it, and never saves anything in the original. If it doesn't listen, `stop` does it.
    let closed = if word { app.run("Quit", &[0.into()]) } else { app.run("Quit", &[]) };
    if closed.is_ok() {
        OURS.store(0, Ordering::Relaxed);
    }
    made.map_err(failed)
}

/// True if there is something open in our own Word or Excel that TaDock didn't open.
fn is_theirs(app: &Thing, word: bool) -> bool {
    match OURS.load(Ordering::Relaxed) {
        0 => app.get(if word { "Documents" } else { "Workbooks" }).is_ok_and(|open| open.count() > 0),
        ours => shown(ours).into_iter().any(has_a_document),
    }
}

/// The window of Word or Excel itself, not one of their messages.
fn has_a_document(window: HWND) -> bool {
    matches!(class(window).as_str(), "OpusApp" | "XLMAIN")
}

/// The windows of a process that can be seen.
pub fn shown(process: u32) -> Vec<HWND> {
    unsafe extern "system" fn look(window: HWND, about: LPARAM) -> i32 {
        unsafe {
            let (wanted, found) = &mut *(about as *mut (u32, Vec<HWND>));
            let (mut process, mut at) = (0, RECT { left: 0, top: 0, right: 0, bottom: 0 });
            GetWindowThreadProcessId(window, &mut process);
            GetWindowRect(window, &mut at);
            let has_size = at.right - at.left > 1 && at.bottom - at.top > 1;
            if process == *wanted && has_size && IsWindowVisible(window) != 0 {
                found.push(window);
            }
        }
        1
    }
    let mut about = (process, Vec::new());
    if process != 0 {
        unsafe { EnumWindows(Some(look), &raw mut about as LPARAM) };
    }
    about.1
}

fn work(app: &Thing, word: bool, from: &str, new: &str, to: Kind, step: &dyn Fn(f32)) -> Result<()> {
    // Not showing it, no messages, and no macros. An old version may not know all of these.
    let _ = app.set("Visible", false);
    let _ = if word { app.set("DisplayAlerts", 0) } else { app.set("DisplayAlerts", false) };
    let _ = app.set("AutomationSecurity", 3);
    if word {
        // Don't ask how to convert it, only read it, and keep it out of the list of recent files.
        let how = [from.into(), false.into(), true.into(), false.into(), NO_PASSWORD.into()];
        let document = thing(&app.get("Documents")?.run("Open", &how)?)?;
        step(0.6);
        let made = match to {
            Kind::Pdf => document.run("ExportAsFixedFormat", &[new.into(), 17.into()]),
            _ => document.run("SaveAs2", &[new.into(), 16.into()]),
        };
        step(0.9);
        let _ = document.run("Close", &[0.into()]);
        made.map(|_| ())
    } else {
        // Don't update links to other files, and only read it.
        let how = [from.into(), 0.into(), true.into(), left_out(), NO_PASSWORD.into()];
        let book = thing(&app.get("Workbooks")?.run("Open", &how)?)?;
        fit_on_pages(&book);
        step(0.6);
        let made = book.run("ExportAsFixedFormat", &[0.into(), new.into()]);
        step(0.9);
        let _ = book.run("Close", &[false.into()]);
        made.map(|_| ())
    }
}

/// Excel would cut a wide sheet into pages that nobody can put together again. So it gets smaller until
/// it fits, and a very wide one lies on its side. This isn't saved in the original.
fn fit_on_pages(book: &Thing) {
    let Ok(sheets) = book.get("Worksheets") else { return };
    for i in 1..=sheets.count() {
        // If it doesn't work, that sheet is printed the way Excel would do it.
        let _ = sheets.ask("Item", DISPATCH_PROPERTYGET, &[i.into()]).and_then(|sheet| fit(&thing(&sheet)?));
    }
}

fn fit(sheet: &Thing) -> Result<()> {
    let wide = sheet.get("UsedRange")?.number("Width");
    if wide <= STANDING {
        return Ok(());
    }
    let page = sheet.get("PageSetup")?;
    if page.number("Zoom") != 100.0 || page.has_text("PrintArea") {
        return Ok(()); // someone already set up how this one prints
    }
    if wide > 1.3 * STANDING {
        page.set("Orientation", 2)?;
    }
    // Smaller than 40% would be too hard to read, so then it's more than one page wide after all.
    let pages = (0.4 * wide / LYING).ceil() as i32;
    page.set("Zoom", false)?;
    page.set("FitToPagesWide", pages)?;
    page.set("FitToPagesTall", false)?;
    Ok(())
}

/// The processes of a program.
fn running(program: &str) -> Vec<u32> {
    let mut out = Vec::new();
    unsafe {
        let all = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if all == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut one: PROCESSENTRY32W = std::mem::zeroed();
        one.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(all, &mut one);
        while more != 0 {
            let long = one.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            if String::from_utf16_lossy(&one.szExeFile[..long]).eq_ignore_ascii_case(program) {
                out.push(one.th32ProcessID);
            }
            more = Process32NextW(all, &mut one);
        }
        CloseHandle(all);
    }
    out
}

/// Stops the Word or Excel that TaDock started, and only that one.
pub fn stop() {
    stop_this(OURS.swap(0, Ordering::Relaxed));
}

pub fn stop_this(ours: u32) {
    if ours != 0 && !shown(ours).into_iter().any(has_a_document) {
        unsafe {
            let process = OpenProcess(PROCESS_TERMINATE, 0, ours);
            if !process.is_null() {
                TerminateProcess(process, 1);
                CloseHandle(process);
            }
        }
    }
}

/// True while Word or Excel shows a message, like "Word will now convert your PDF". It isn't supposed
/// to, so it's always a question. This brings it above everything else, so nobody has to look for it.
pub fn asks() -> bool {
    let mut questions = shown(OURS.load(Ordering::Relaxed));
    questions.retain(|window| !has_a_document(*window));
    for window in &questions {
        let same = SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW;
        unsafe { SetWindowPos(*window, HWND_TOPMOST, 0, 0, 0, 0, same) };
    }
    !questions.is_empty()
}

/// Is it installed?
pub fn has(way: Way) -> bool {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{HKEY_CLASSES_ROOT, RRF_RT_REG_SZ, RegGetValueW};
    let name = match way {
        Way::Word => r"Word.Application\CLSID",
        Way::Excel => r"Excel.Application\CLSID",
        Way::Here | Way::Pages | Way::Pictures => return true,
    };
    let (path, mut size) = (wide(name), 0);
    let (root, kind) = (HKEY_CLASSES_ROOT, RRF_RT_REG_SZ);
    unsafe {
        RegGetValueW(root, path.as_ptr(), null(), kind, null_mut(), null_mut(), &mut size) == ERROR_SUCCESS
    }
}
