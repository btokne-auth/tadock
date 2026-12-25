//! Drags a file onto the cat with the mouse, the way a person does it, and says how it went. Like the
//! other two, it needs a real Windows, so GitHub runs it after every build:
//! cargo run --release --example dragging

#[cfg(windows)]
fn main() {
    drag::try_it();
}

#[cfg(not(windows))]
fn main() {
    println!("This needs Windows.");
}

#[cfg(windows)]
#[allow(non_snake_case)] // Microsoft's own names
mod drag {
    use std::ffi::c_void;
    use std::fs;
    use std::io::Write;
    use std::path::PathBuf;
    use std::process::Command;
    use std::ptr::{null, null_mut};
    use std::sync::Mutex;
    use std::time::Duration;
    use tadock_core::convert::Picture;
    use windows::Win32::Foundation::{
        DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, S_OK,
    };
    use windows::Win32::System::Com::IDataObject;
    use windows::Win32::System::Ole::{
        DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, DoDragDrop, IDropSource,
        IDropSource_Impl, OleInitialize,
    };
    use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
    use windows::core::{
        BOOL, GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface, Result, implement, interface,
    };
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    use windows_sys::Win32::UI::Shell::SHCreateItemFromParsingName;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const FILE: &str = "Dragged by the test.txt";
    /// What Windows said when the file was let go, and the windows that held the mouse until then.
    static ENDED: Mutex<Option<String>> = Mutex::new(None);
    static HELD: Mutex<Vec<String>> = Mutex::new(Vec::new());

    /// Shows up on the page of the build, so it's easy to look at.
    fn report(line: &str) {
        println!("{line}");
        if let Some(page) = std::env::var_os("GITHUB_STEP_SUMMARY") {
            let file = fs::OpenOptions::new().append(true).create(true).open(page);
            let _ = file.and_then(|mut file| writeln!(file, "{line}\n"));
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    fn rest(ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }

    /// The hand that holds the file: it lets go when the mouse button goes up.
    #[implement(IDropSource)]
    struct Hand;

    impl IDropSource_Impl for Hand_Impl {
        fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
            const LEFT_BUTTON: u32 = 1;
            match (escape.as_bool(), keys.0 & LEFT_BUTTON != 0) {
                (true, _) => DRAGDROP_S_CANCEL,
                (_, true) => S_OK,
                (_, false) => DRAGDROP_S_DROP,
            }
        }

        fn GiveFeedback(&self, _effect: DROPEFFECT) -> HRESULT {
            DRAGDROP_S_USEDEFAULTCURSORS
        }
    }

    fn file() -> PathBuf {
        std::env::temp_dir().join(FILE)
    }

    /// A file or a folder, the way Explorer knows it. It can do more, but only this is needed.
    #[interface("43826d1e-e718-42ee-bc55-a1e261c37bfe")]
    unsafe trait IShellItem: IUnknown {
        fn BindToHandler(
            &self,
            context: *mut c_void,
            how: *const GUID,
            kind: *const GUID,
            out: *mut *mut c_void,
        ) -> HRESULT;
    }

    /// The file the way Explorer hands it over when someone starts to drag it.
    fn the_file() -> Result<IDataObject> {
        /// "Everything that belongs to it when it's dragged."
        const TO_DRAG: GUID = GUID::from_u128(0xB8C0BD9F_ED24_455C_83E6_D5390C4FE8C4);
        let path = wide(&file().to_string_lossy());
        unsafe {
            let (mut item, mut out) = (null_mut(), null_mut());
            let kind = IShellItem::IID;
            let kind = &raw const kind;
            HRESULT(SHCreateItemFromParsingName(path.as_ptr(), null_mut(), kind.cast(), &mut item)).ok()?;
            let item = IShellItem::from_raw(item);
            item.BindToHandler(null_mut(), &TO_DRAG, &IDataObject::IID, &mut out).ok()?;
            Ok(IDataObject::from_raw(out))
        }
    }

    fn drag() -> String {
        let file = match the_file() {
            Ok(file) => file,
            Err(why) => return format!("no file to drag, {why}"),
        };
        let hand: IDropSource = Hand.into();
        let mut effect = DROPEFFECT(0);
        let all = DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK;
        let ended = unsafe { DoDragDrop(&file, &hand, all, &mut effect) };
        match (ended, effect) {
            (DRAGDROP_S_DROP, DROPEFFECT(0)) => "nobody took it".into(),
            (DRAGDROP_S_DROP, DROPEFFECT(how)) => format!("taken ({how})"),
            (DRAGDROP_S_CANCEL, _) => "stopped".into(),
            (why, _) => why.message(),
        }
    }

    unsafe extern "system" fn on_message(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match message {
            WM_LBUTTONDOWN => {
                let ended = drag();
                *ENDED.lock().unwrap() = Some(ended);
                0
            }
            WM_DESTROY => {
                unsafe { PostQuitMessage(0) };
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, message, w, l) },
        }
    }

    unsafe extern "system" fn mouse_held(
        _hook: HWINEVENTHOOK,
        _event: u32,
        window: HWND,
        _object: i32,
        _child: i32,
        _thread: u32,
        _time: u32,
    ) {
        let mut name = [0u16; 128];
        let long = unsafe { GetClassNameW(window, name.as_mut_ptr(), name.len() as i32) };
        let name = String::from_utf16_lossy(&name[..long.max(0) as usize]);
        let mut held = HELD.lock().unwrap();
        if !held.contains(&name) {
            held.push(name);
        }
    }

    fn mouse(x: i32, y: i32, more: MOUSE_EVENT_FLAGS) {
        unsafe {
            let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let mut one: INPUT = std::mem::zeroed();
            one.r#type = INPUT_MOUSE;
            // The whole screen is 65536 wide and high here.
            one.Anonymous.mi.dx = (x * 65536 + 32768) / w;
            one.Anonymous.mi.dy = (y * 65536 + 32768) / h;
            one.Anonymous.mi.dwFlags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | more;
            SendInput(1, &one, size_of::<INPUT>() as i32);
        }
    }

    /// Slowly from one place to another, like a hand.
    fn slide(from: (i32, i32), to: (i32, i32)) {
        for i in 1..=30 {
            mouse(from.0 + (to.0 - from.0) * i / 30, from.1 + (to.1 - from.1) * i / 30, 0);
            rest(20);
        }
    }

    /// A part of the screen, the way people see it.
    fn look(x: i32, y: i32, w: i32, h: i32) -> Picture {
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        unsafe {
            let screen = GetDC(null_mut());
            let paper = CreateCompatibleDC(screen);
            let picture = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(paper, picture);
            BitBlt(paper, 0, 0, w, h, screen, x, y, SRCCOPY | CAPTUREBLT);
            SelectObject(paper, old);
            let mut about: BITMAPINFO = std::mem::zeroed();
            about.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            (about.bmiHeader.biWidth, about.bmiHeader.biHeight) = (w, -h);
            (about.bmiHeader.biPlanes, about.bmiHeader.biBitCount) = (1, 32);
            GetDIBits(paper, picture, 0, h as u32, pixels.as_mut_ptr().cast(), &mut about, DIB_RGB_COLORS);
            DeleteObject(picture);
            DeleteDC(paper);
            ReleaseDC(null_mut(), screen);
        }
        pixels
            .chunks_exact_mut(4)
            .for_each(|pixel| (pixel[0], pixel[2], pixel[3]) = (pixel[2], pixel[0], 255));
        Picture { w: w as usize, h: h as usize, pixels }
    }

    /// How much of the eyes shows.
    fn eyes(middle: i32) -> usize {
        let head = look(middle - 21, 0, 42, 50);
        let yellow = |p: &&[u8]| p[0] > 200 && (160..235).contains(&p[1]) && p[2] < 130;
        head.pixels.chunks_exact(4).filter(yellow).count()
    }

    pub fn try_it() {
        fs::write(file(), "It's only a test.").unwrap();
        // target/release/examples/dragging.exe, and TaDock.exe is one folder up.
        let me = std::env::current_exe().unwrap();
        let app = me.ancestors().nth(2).unwrap().join("TaDock.exe");
        let mut cat = Command::new(app).spawn().unwrap();
        rest(6000);

        let (class, title) = (wide("DragTest"), wide("A folder with a file"));
        let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        let hand = std::thread::spawn(move || {
            let (middle, start, on_cat) = (w / 2, (w / 3, h - 200), (w / 2, 38));
            rest(1500);
            let asleep = eyes(middle);
            mouse(start.0, start.1, 0);
            rest(300);
            mouse(start.0, start.1, MOUSEEVENTF_LEFTDOWN);
            rest(300);
            slide(start, (start.0 + 60, start.1 - 60));
            rest(500);
            let awake = eyes(middle);
            slide((start.0 + 60, start.1 - 60), on_cat);
            rest(900);
            let over = look(middle - 260, 0, 520, 260);
            // "Keep" is the third place on the card.
            slide(on_cat, (middle + 128, 118));
            rest(600);
            mouse(middle + 128, 118, MOUSEEVENTF_LEFTUP);
            rest(2000);
            unsafe { PostMessageW(FindWindowW(wide("DragTest").as_ptr(), null()), WM_CLOSE, 0, 0) };
            (asleep, awake, over)
        });
        unsafe {
            let _ = OleInitialize(None);
            let mut kind: WNDCLASSW = std::mem::zeroed();
            kind.lpfnWndProc = Some(on_message);
            kind.lpszClassName = class.as_ptr();
            kind.hbrBackground = GetStockObject(WHITE_BRUSH);
            RegisterClassW(&kind);
            let look = WS_OVERLAPPEDWINDOW | WS_VISIBLE;
            let (x, y, none) = (w / 3 - 150, h - 300, null_mut());
            CreateWindowExW(
                0,
                class.as_ptr(),
                title.as_ptr(),
                look,
                x,
                y,
                300,
                180,
                none,
                none,
                none,
                null(),
            );
            let (from, to) = (EVENT_SYSTEM_CAPTURESTART, EVENT_SYSTEM_CAPTURESTART);
            SetWinEventHook(from, to, none, Some(mouse_held), 0, 0, WINEVENT_OUTOFCONTEXT);
            let mut message: MSG = std::mem::zeroed();
            while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                DispatchMessageW(&message);
            }
        }
        let (asleep, awake, over) = hand.join().unwrap();
        fs::write("dragging.png", over.to_png()).unwrap();
        let _ = cat.kill().and_then(|()| cat.wait());

        let ended = ENDED.lock().unwrap().take().unwrap_or("never started".into());
        let folder = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("TaDock");
        let saved = ["tadock.db", "tadock.db-wal"].into_iter().any(|name| {
            let bytes = fs::read(folder.join(name)).unwrap_or_default();
            bytes.windows(FILE.len()).any(|part| part == FILE.as_bytes())
        });
        let how = if saved { "it works, the file is on the shelf" } else { "the file isn't on the shelf" };
        report(&format!(
            "Dragging a file onto the cat, and letting go on Keep: {how}. Windows says: {ended}."
        ));
        let look = if awake * 5 > asleep * 6 { "the cat opens its eyes" } else { "the cat keeps sleeping" };
        let held = HELD.lock().unwrap().join(", ");
        report(&format!("While it's dragged somewhere else: {look} ({asleep}, {awake}). Held by: {held}."));
    }
}
