//! Drags a file onto the cat with the mouse, the way a person does it, then pulls it off the shelf again, and
//! says how it went. It also checks if TaDock can be left out when the screen is shared, and it pins a snap,
//! makes it small and opens it again. Like the other two, it needs a real Windows, so GitHub runs it after
//! every build:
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
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::ptr::{null, null_mut};
    use std::sync::Mutex;
    use std::time::Duration;
    use tadock_core::convert::Picture;
    use tadock_core::store::Store;
    use windows::Win32::Foundation::POINTL;
    use windows::Win32::Foundation::{
        DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, S_OK,
    };
    use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, IDataObject, TYMED_HGLOBAL};
    use windows::Win32::System::Ole::{
        CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, DoDragDrop, IDropSource,
        IDropSource_Impl, IDropTarget, IDropTarget_Impl, OleInitialize, RegisterDragDrop,
    };
    use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
    use windows::core::{
        BOOL, GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface, Ref, Result, implement, interface,
    };
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    use windows_sys::Win32::UI::Shell::{DragQueryFileW, SHCreateItemFromParsingName};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const FILE: &str = "Dragged by the test.txt";
    /// What Windows said when the file was let go, and the windows that held the mouse until then.
    static ENDED: Mutex<Option<String>> = Mutex::new(None);
    static HELD: Mutex<Vec<String>> = Mutex::new(Vec::new());
    /// What was let go on the test's own window, and what TaDock allowed to do with it.
    static CAME: Mutex<Option<String>> = Mutex::new(None);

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

    /// The test's own window takes files, like a folder does.
    #[implement(IDropTarget)]
    struct Taker;

    fn copy_it(effect: *mut DROPEFFECT) {
        unsafe { *effect = DROPEFFECT((*effect).0 & DROPEFFECT_COPY.0) };
    }

    impl IDropTarget_Impl for Taker_Impl {
        fn DragEnter(
            &self,
            _data: Ref<IDataObject>,
            _keys: MODIFIERKEYS_FLAGS,
            _at: &POINTL,
            effect: *mut DROPEFFECT,
        ) -> Result<()> {
            copy_it(effect);
            Ok(())
        }

        fn DragOver(&self, _keys: MODIFIERKEYS_FLAGS, _at: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
            copy_it(effect);
            Ok(())
        }

        fn DragLeave(&self) -> Result<()> {
            Ok(())
        }

        fn Drop(
            &self,
            data: Ref<IDataObject>,
            _keys: MODIFIERKEYS_FLAGS,
            _at: &POINTL,
            effect: *mut DROPEFFECT,
        ) -> Result<()> {
            let what = FORMATETC {
                cfFormat: CF_HDROP.0,
                ptd: null_mut(),
                dwAspect: DVASPECT_CONTENT.0,
                lindex: -1,
                tymed: TYMED_HGLOBAL.0 as u32,
            };
            let list = data.as_ref().and_then(|data| unsafe { data.GetData(&what) }.ok());
            let name = list.map(|list| unsafe {
                let mut name = [0u16; 1024];
                let long = DragQueryFileW(list.u.hGlobal.0, 0, name.as_mut_ptr(), name.len() as u32);
                String::from_utf16_lossy(&name[..long as usize])
            });
            let moves = unsafe { (*effect).0 } & DROPEFFECT_MOVE.0 != 0;
            let name = name.unwrap_or("something else".into());
            *CAME.lock().unwrap() = Some(if moves { format!("{name}, and it could be moved") } else { name });
            copy_it(effect);
            Ok(())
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

    /// Presses a few keys together.
    fn keys(codes: &[VIRTUAL_KEY]) {
        let press = |code: VIRTUAL_KEY, how: KEYBD_EVENT_FLAGS| unsafe {
            let mut one: INPUT = std::mem::zeroed();
            one.r#type = INPUT_KEYBOARD;
            one.Anonymous.ki.wVk = code;
            one.Anonymous.ki.dwFlags = how;
            SendInput(1, &one, size_of::<INPUT>() as i32);
        };
        codes.iter().for_each(|code| press(*code, 0));
        codes.iter().rev().for_each(|code| press(*code, KEYEVENTF_KEYUP));
    }

    fn click(x: i32, y: i32) {
        mouse(x, y, 0);
        rest(150);
        mouse(x, y, MOUSEEVENTF_LEFTDOWN);
        rest(60);
        mouse(x, y, MOUSEEVENTF_LEFTUP);
    }

    /// Opens the shelf, holds on to its first row, and lets go of it on the test's window. Gives back what
    /// was on the screen in between.
    fn pull_out(middle: i32, to: (i32, i32)) -> Picture {
        keys(&[VK_CONTROL, VK_MENU, b'Q' as VIRTUAL_KEY]);
        rest(900);
        // The tools are at the bottom of the panel, with room for the shadow below it.
        let mut place = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe { GetWindowRect(FindWindowW(wide("TaDock").as_ptr(), null()), &mut place) };
        click(middle + 162, place.bottom - 90);
        rest(900);
        let row = (middle - 150, 130); // on its name, and not on a button
        mouse(row.0, row.1, 0);
        rest(300);
        mouse(row.0, row.1, MOUSEEVENTF_LEFTDOWN);
        rest(200);
        slide(row, (row.0 + 30, row.1 + 12));
        rest(300);
        let picked_up = look(middle - 260, 0, 520, 260);
        slide((row.0 + 30, row.1 + 12), to);
        rest(900);
        mouse(to.0, to.1, MOUSEEVENTF_LEFTUP);
        rest(1500);
        picked_up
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
            rest(6000); // until the card says goodbye
            let out = pull_out(middle, start);
            unsafe { PostMessageW(FindWindowW(wide("DragTest").as_ptr(), null()), WM_CLOSE, 0, 0) };
            (asleep, awake, over, out)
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
            let window = CreateWindowExW(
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
            let taker: IDropTarget = Taker.into();
            let _ = RegisterDragDrop(windows::Win32::Foundation::HWND(window), &taker);
            let (from, to) = (EVENT_SYSTEM_CAPTURESTART, EVENT_SYSTEM_CAPTURESTART);
            SetWinEventHook(from, to, none, Some(mouse_held), 0, 0, WINEVENT_OUTOFCONTEXT);
            let mut message: MSG = std::mem::zeroed();
            while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                DispatchMessageW(&message);
            }
        }
        let (asleep, awake, over, out) = hand.join().unwrap();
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
        let came = CAME.lock().unwrap().take();
        // Windows has more than one way to write the same folder.
        let whole = |name: &Path| fs::canonicalize(name).unwrap_or(name.into());
        let how = match &came {
            Some(name) if whole(Path::new(name)) == whole(&file()) => "it works".into(),
            Some(other) => format!("another thing came: {other}"),
            None => "nothing came".to_string(),
        };
        report(&format!("Pulling it off the shelf, and letting go on a window: {how}."));
        hide(w / 2, &folder);
        let pinned = pin(w / 2, h);
        // One above the other: the file on its way in, on its way out, and the small pin.
        let all = Picture {
            w: over.w,
            h: over.h + out.h + pinned.h,
            pixels: [over.pixels, out.pixels, pinned.pixels].concat(),
        };
        fs::write("dragging.png", all.to_png()).unwrap();
    }

    fn name_at(x: i32, y: i32) -> String {
        let mut name = [0u16; 32];
        let long = unsafe { GetClassNameW(WindowFromPoint(POINT { x, y }), name.as_mut_ptr(), 32) };
        String::from_utf16_lossy(&name[..long.max(0) as usize])
    }

    /// Snaps a part of the screen and pins it, makes the pin small, and opens it again. Gives back what the
    /// left side of the screen looked like with the mouse on the small one.
    fn pin(middle: i32, h: i32) -> Picture {
        const PIN: &str = "TaDockPin";
        let app = std::env::current_exe().unwrap().ancestors().nth(2).unwrap().join("TaDock.exe");
        let mut cat = Command::new(app).spawn().unwrap();
        rest(5000);
        let (from, to) = ((middle - 360, h / 2), (middle - 60, h / 2 + 140));
        keys(&[VK_CONTROL, VK_MENU, b'W' as VIRTUAL_KEY]);
        rest(900);
        mouse(from.0, from.1, 0);
        rest(200);
        mouse(from.0, from.1, MOUSEEVENTF_LEFTDOWN);
        slide(from, to);
        mouse(to.0, to.1, MOUSEEVENTF_LEFTUP);
        rest(6000); // until the text is read
        click(middle - 146, 144);
        rest(1000);
        let place = || unsafe {
            let mut place = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetWindowRect(FindWindowW(wide(PIN).as_ptr(), null()), &mut place);
            (place.left, place.top, place.right, place.bottom)
        };
        let open = place();
        // Outside of its shadow the window is see-through, so the mouse is on what is behind it.
        let free = name_at(open.0 + 1, open.1 + 1) != PIN;
        let there = name_at((open.0 + open.2) / 2, (open.1 + open.3) / 2) == PIN;
        // The arrow, the third of its four buttons.
        mouse(open.2 - 76, open.3 - 60, 0);
        rest(400);
        click(open.2 - 76, open.3 - 30);
        mouse(middle, h - 60, 0);
        rest(1200);
        let small = place();
        // On its forehead, between the eyes.
        let (x, y) = (15, (small.1 + small.3) / 2);
        let fur = || look(x, y, 1, 1).pixels[..3].to_vec();
        let asleep = fur();
        mouse(x + 5, y, 0);
        rest(900);
        let (awake, picture) = (fur(), look(0, (y - 130).max(0), 520, 260));
        click(x + 5, y);
        rest(900);
        let again = place() == open;
        let _ = cat.kill().and_then(|()| cat.wait());
        let works = there && small.0 == 0 && small != open && again && asleep != awake;
        let how = if works { "it works" } else { "it doesn't work" };
        report(&format!(
            "Pinning a snap: {how}. On the screen: {there}, and see-through around it: {free}. Small at the \
             side: {}, with fur of {asleep:?} asleep and {awake:?} awake. Open again: {again}.",
            small.0 == 0 && small != open
        ));
        picture
    }

    /// Takes a picture of the cat's place without TaDock, with it, and with it hidden from sharing.
    fn hide(middle: i32, folder: &std::path::Path) {
        let app = std::env::current_exe().unwrap().ancestors().nth(2).unwrap().join("TaDock.exe");
        let set = |how: &str| Store::open(folder).unwrap().0.set("sharing", how).unwrap();
        let shot = |start: bool| {
            let mut cat = start.then(|| Command::new(&app).spawn().unwrap());
            rest(if start { 5000 } else { 500 });
            let there = name_at(middle, 22) == "TaDock";
            let picture = look(middle - 60, 0, 120, 48);
            if let Some(cat) = cat.as_mut() {
                let _ = cat.kill().and_then(|()| cat.wait());
            }
            (there, picture.pixels)
        };
        let (_, empty) = shot(false);
        let (shown_there, shown) = shot(true);
        set("hidden");
        let (hidden_there, hidden) = shot(true);
        set("shown");
        let other = |one: &[u8]| one.chunks(4).zip(empty.chunks(4)).filter(|(a, b)| a != b).count();
        let (shown, hidden) = (other(&shown), other(&hidden));
        let how = if shown > 500 && hidden == 0 && hidden_there { "it works" } else { "it doesn't work" };
        report(&format!(
            "Hiding TaDock from screen sharing: {how}. Its pixels in a screenshot: {shown} before, {hidden} \
             after. On the screen: {shown_there} before, {hidden_there} after."
        ));
    }
}
