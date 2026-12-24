//! Draws every screen to picture files, so the design can be checked without Windows.
//! Run it with: cargo run --example pictures
//! The pictures are saved in the folder "pictures". The clock in them says Dec 24, 2026, 2:15 PM.

slint::include_modules!();

#[path = "../src/convert.rs"]
#[allow(dead_code)]
mod convert;
#[path = "../src/drawer.rs"]
mod drawer;
#[path = "../src/reminders.rs"]
#[allow(dead_code)]
mod reminders;
#[path = "../src/rows.rs"]
mod rows;
#[path = "../src/shelf.rs"]
#[allow(dead_code)]
mod shelf;

use shelf::Load;
use slint::platform::software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType};
use slint::platform::{Key, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{Image, LogicalPosition, PhysicalSize, PlatformError, Rgb8Pixel, SharedPixelBuffer};
use std::path::{Path, PathBuf};
use std::{cell::Cell, rc::Rc, time::Duration};
use tadock_core::convert::{Kind, Way};
use tadock_core::resize::resize;
use tadock_core::snap::Piece;
use tadock_core::store::{Draft, Store};
use tadock_core::{Moment, read};

thread_local!(static CLOCK: Cell<u64> = const { Cell::new(0) });
thread_local!(static VIEW: Cell<Option<Rc<MinimalSoftwareWindow>>> = const { Cell::new(None) });

struct Paper;
impl Platform for Paper {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let view = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        VIEW.set(Some(view.clone()));
        Ok(view)
    }
    // The clock only moves when we say so, which lets us stop halfway through an animation.
    fn duration_since_start(&self) -> Duration {
        Duration::from_millis(CLOCK.get())
    }
}

/// What is in every text file here.
const NOTES: &str = "Site visit, Dec 22\n\nMeet at the front gate at 8. Bring an ID and the list of rooms. The guard \
    keeps the keys until we're back.\n\nRooms: 201, 204 and the storage room beside the stairs.";

/// A computer with its own time.
#[derive(Clone)]
struct Pretend(Rc<Cell<Moment>>);
impl reminders::Computer for Pretend {
    fn now(&self) -> Moment {
        self.0.get()
    }
    fn sound(&self) {
        println!("(sound)");
    }
    fn copy(&self, text: &str) -> bool {
        println!("(copied) {text}");
        true
    }
    fn clipboard(&self) -> Option<String> {
        Some("submit the report to Ana. thank you!".into())
    }
    fn start_with_windows(&self, _on: bool) {}
    fn dark(&self) -> bool {
        false
    }
    fn trouble(&self, why: &str) {
        panic!("{why}");
    }
    fn idle(&self) -> Duration {
        Duration::ZERO
    }
    fn pin_again(&self) {}
    fn choose(&self, _for_shelf: bool) {}
    fn has(&self, _way: Way) -> bool {
        true
    }
    fn convert(&self, _number: u32, _files: &[PathBuf], _to: Kind, _wait: u32) {}
    fn stop_converting(&self) {}
    fn open(&self, _path: &Path) {}
    fn rename(&self, _old: &Path, _new: &Path) -> Result<(), &'static str> {
        Ok(())
    }
    fn open_link(&self, _address: &str) {}
    fn copy_file(&self, _path: &Path) -> bool {
        true
    }
    fn there(&self, path: &Path) -> bool {
        !path.ends_with("Old invoice.pdf")
    }
    fn size(&self, _path: &Path) -> u64 {
        0
    }
    fn save_snap(&self, name: &str) -> Option<PathBuf> {
        Some(format!("{name}.png").into())
    }
    fn save_picture(&self, name: &str, _bytes: &[u8]) -> Option<PathBuf> {
        Some(name.into())
    }
    fn text_in(&self, _path: &Path) -> Result<String, &'static str> {
        Ok(NOTES.into())
    }
    fn clean_up(&self, _except: &[PathBuf]) {}
}

fn pass(ms: u64) {
    for _ in 0..ms.div_ceil(16) {
        CLOCK.set(CLOCK.get() + 16);
        slint::platform::update_timers_and_animations();
    }
}

fn main() {
    slint::platform::set_platform(Box::new(Paper)).unwrap();
    let ui = TaDock::new().unwrap();
    let view = VIEW.take().unwrap();
    ui.show().unwrap();
    let _ = std::fs::remove_dir_all("pictures");
    std::fs::create_dir_all("pictures").unwrap();
    let scale: f32 = std::env::args().nth(1).and_then(|x| x.parse().ok()).unwrap_or(2.0);
    view.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });
    view.dispatch_event(WindowEvent::WindowActiveChanged(true));

    let time = Rc::new(Cell::new("2026-12-24 14:15".parse::<Moment>().unwrap()));
    let store = Store::in_memory().unwrap();
    let add = |store: &Store, line: &str| {
        let heard = read(line, time.get());
        let draft = Draft {
            repeat: heard.repeat,
            date: heard.date,
            ..Draft::new(&heard.name, heard.when().unwrap())
        };
        store.add(&draft).unwrap()
    };
    for line in ["call the supplier 3pm", "send the invoice 3pm"] {
        store.tick(add(&store, line), time.get()).unwrap();
    }
    let desk = reminders::Desk::new(&ui, store, Rc::new(Pretend(time.clone())));
    desk.check("While your laptop was off");

    let count = Cell::new(1);
    let snap = |name: &str| {
        pass(700);
        let (w, h) = ((ui.get_canvas_w() * scale) as u32, (ui.get_canvas_h() * scale) as u32);
        view.set_size(PhysicalSize::new(w, h));
        view.request_redraw();
        let mut page = vec![PremultipliedRgbaColor::default(); (w * h) as usize];
        view.draw_if_needed(|r| {
            r.render(&mut page, w as usize);
        });
        let picture = on_wallpaper(&page, w, h, ui.global::<Look>().get_dark());
        save(&format!("{:02} {name}", count.replace(count.get() + 1)), &picture);
        picture
    };
    let point = |x: f32, y: f32| view.dispatch_event(WindowEvent::PointerMoved { position: at(&ui, x, y) });
    let click = |x: f32, y: f32| {
        let (position, button) = (at(&ui, x, y), PointerEventButton::Left);
        view.dispatch_event(WindowEvent::PointerMoved { position });
        view.dispatch_event(WindowEvent::PointerPressed { position, button });
        view.dispatch_event(WindowEvent::PointerReleased { position, button });
        pass(60);
    };
    let press = |key: slint::SharedString| {
        view.dispatch_event(WindowEvent::KeyPressed { text: key.clone() });
        view.dispatch_event(WindowEvent::KeyReleased { text: key });
    };
    let write = |text: &str| text.chars().for_each(|c| press(c.into()));

    snap("nap");
    point(30.0, 20.0);
    snap("nothing left");
    click(100.0, 48.0);
    snap("open, empty");
    write("pasa report bukas 3pm");
    snap("typing");
    press(Key::Return.into());
    snap("added");
    write("buy groceries");
    snap("no time typed");
    press(Key::Return.into());
    snap("enter without a time");
    click(345.0, 80.0); // the second guess
    write("call Leo 9am today");
    snap("time has passed");
    for _ in 0..18 {
        press(Key::Backspace.into());
    }
    for (line, note) in [
        (
            "submit form 3pm",
            "Attach the signed page. Ana needs it before the 3 PM meeting, so send it early.",
        ),
        ("reply to Ana 5:30pm", ""),
        ("timesheet every friday 5pm", "Hours for the week"),
        ("dentist jan 5 9am", ""),
    ] {
        write(line);
        press(Key::Return.into());
        let _ = note;
    }
    snap("six reminders");
    ui.invoke_open(); // back to the first one
    click(30.0, 48.0 + 62.0 + 28.0);
    snap("ticked");
    click(30.0, 48.0 + 62.0 + 28.0);
    click(120.0, 48.0 + 62.0 + 28.0);
    snap("edit, name");
    press(Key::Tab.into());
    write("Attach the signed page. Ana needs it before the 3 PM meeting, so send it early.");
    snap("edit, long note");
    click(250.0, 48.0 + 300.0);
    snap("edit, a time that is gone");
    click(90.0, 48.0 + 192.0);
    snap("whole month");
    click(90.0, 48.0 + 192.0);
    ui.global::<Look>().set_dark(true);
    snap("edit, dark");
    ui.global::<Look>().set_dark(false);
    click(120.0, 48.0 + 425.0 - 20.0); // Delete
    snap("deleted");
    click(390.0, 48.0 + 62.0 + 28.0); // Undo
    ui.invoke_fold();
    view.dispatch_event(WindowEvent::PointerExited);
    pass(600);
    time.set("2026-12-24 14:50".parse().unwrap());
    desk.check("While your laptop was off");
    snap("due soon");
    time.set("2026-12-24 15:00".parse().unwrap());
    desk.check("While your laptop was off");
    snap("due");
    ui.global::<Look>().set_dark(true);
    snap("due, dark");
    ui.global::<Look>().set_dark(false);
    click(300.0, 52.0 + 162.0 - 30.0);
    snap("done");
    view.dispatch_event(WindowEvent::PointerExited);
    pass(6000);
    snap("back to sleep");
    time.set("2026-12-25 19:00".parse().unwrap());
    desk.check("While your laptop was off");
    snap("missed");
    ui.global::<Card>().invoke_later();
    pass(1000);
    snap("missed, small");
    ui.set_menu(true);
    snap("missed, menu");
    ui.set_menu(false);
    ui.set_mode(Mode::Settings);
    snap("settings");
    // Every page of the tour, at the step that says the most.
    ui.invoke_open_tour();
    snap("how to use");
    ui.global::<Look>().set_calm(true);
    for (topic, pages) in [3, 3, 3, 4, 2, 1, 4].into_iter().enumerate() {
        for page in 0..pages {
            ui.global::<Tour>().set_topic(topic as i32);
            ui.global::<Tour>().set_page(page);
            snap(&format!("how to use, {}.{}", topic + 1, page + 1));
        }
    }
    ui.global::<Look>().set_calm(false);
    ui.global::<Look>().set_dark(true);
    ui.invoke_open();
    snap("late, dark");

    ui.global::<Look>().set_dark(false);
    ui.invoke_fold();
    ui.set_mode(Mode::Aim);
    snap("snap");
    ui.global::<Snap>().set_reading(true);
    snap("snap, reading");
    desk.snap(&words(&["Team lunch bukas 12nn", "sa Ayala ha"]));
    snap("snap with a time");
    ui.global::<Snap>().invoke_copy();
    snap("snap, copied");
    ui.global::<Snap>().invoke_edit();
    snap("snap, edit");
    ui.global::<Picker>().invoke_back();
    ui.global::<Snap>().invoke_remind();
    snap("snap, saved");
    desk.snap(&words(&["Pa-send naman ng updated file, salamat!"]));
    snap("snap without a time");
    ui.global::<Look>().set_dark(true);
    snap("snap, dark");
    ui.global::<Look>().set_dark(false);
    desk.snap(&[]);
    snap("snap without text");

    ui.global::<Look>().set_dark(true);
    let email = words(&[
        "Timesheets before the break",
        "Payroll, payroll@example.com",
        "Dec 23, 2026, 4:12 PM",
        "Hi all,",
        "Please submit your timesheets by Monday, December 28, 5:00 PM",
        "so everyone gets paid on time.",
        "Thank you!",
    ]);
    desk.snap(&email);
    ui.global::<Snap>().invoke_edit();
    snap("snap, all of its text");
    let long: Vec<String> = (1..15).map(|i| format!("{i}. One more thing to bring")).collect();
    ui.global::<Picker>().set_note(long.join("\n").into());
    snap("a very long note");
    let scroll = |delta_y: f32| {
        let position = at(&ui, 200.0, 48.0 + 120.0);
        view.dispatch_event(WindowEvent::PointerScrolled { position, delta_x: 0.0, delta_y });
    };
    scroll(-60.0);
    snap("a very long note, scrolled");
    desk.snap(&email);
    ui.global::<Snap>().invoke_remind();
    snap("saved, a longer name");
    desk.snap(&email);
    ui.global::<Snap>().invoke_edit();
    snap("edit, close to another one");
    write("nov 22 2027 10am");
    press(Key::Tab.into());
    snap("edit, a far day");
    ui.global::<Picker>().set_when("".into());
    ui.invoke_start_edit(false);
    write("no idea");
    snap("edit, no time in that");
    ui.global::<Picker>().invoke_back();
    ui.invoke_fold();
    view.dispatch_event(WindowEvent::PointerExited);
    pass(6000);
    time.set("2026-12-28 17:00".parse().unwrap());
    desk.check("While your laptop was off");
    ui.global::<Card>().invoke_later();
    let card = snap("due, with a whole email");

    // Snippets and letter case.
    ui.global::<Look>().set_dark(false);
    let tool = |i: f32| click(50.0 + 81.0 * i, ui.get_canvas_h() - 90.0);
    let row = |i: f32| 48.0 + 62.0 + 20.0 + 40.0 * i;
    pass(6000);
    ui.invoke_open();
    pass(700);
    tool(2.0);
    snap("snippets, none yet");
    write("Address");
    snap("snippets, a new name");
    press(Key::Return.into());
    snap("add a snippet");
    write("2F Sample Building, 123 Rizal St, Makati City 1200");
    snap("add a snippet, typed");
    ui.global::<Snippets>().invoke_save();
    snap("snippets, the first one");
    for (name, text) in [
        ("Follow up", "Hi, just following up on this. Thank you!"),
        ("Zoom room", "https://example.com/j/123456789"),
        ("Company TIN", "000-123-456-000"),
        ("Out of office", "Hi! I'm away until Monday, Dec 28. For anything urgent, please message Ana."),
        ("Sign-off", "Best regards,\nPau Estira"),
        ("Office number", "+63 2 8123 4567"),
        ("Email", "pau@example.com"),
    ] {
        ui.global::<Snippets>().invoke_add();
        ui.global::<Snippets>().set_name(name.into());
        ui.global::<Snippets>().set_text(text.into());
        ui.global::<Snippets>().invoke_save();
    }
    snap("snippets, eight");
    pass(1500);
    point(200.0, row(1.0));
    snap("snippets, mouse on one");
    write("of");
    snap("snippets, searching");
    ui.invoke_escaped();
    write("wifi");
    snap("snippets, not found");
    ui.invoke_escaped();
    click(200.0, row(0.0));
    snap("snippets, copied");
    ui.invoke_open();
    pass(700);
    tool(2.0);
    pass(700);
    let position = at(&ui, 200.0, row(2.0));
    view.dispatch_event(WindowEvent::PointerScrolled { position, delta_x: 0.0, delta_y: -60.0 });
    snap("snippets, scrolled");
    click(400.0, row(3.0));
    snap("change a snippet");
    click(120.0, ui.get_canvas_h() - 56.0 - 30.0); // Delete
    snap("snippets, deleted");
    tool(3.0);
    snap("case");
    for (i, name) in ["upper", "lower", "sentence", "title"].into_iter().enumerate() {
        click(48.0 + 77.0 * i as f32, ui.get_canvas_h() - 56.0 - 67.0 - 28.0);
        snap(&format!("case, {name}"));
    }
    click(378.0, 48.0 + 32.0); // the x
    snap("case, cleared");
    let list: Vec<String> =
        (1..=20).map(|i| format!("{i}. minutes of the meeting with the sales team")).collect();
    ui.global::<LetterCase>().set_text(list.join("\n").into());
    snap("case, a long list");
    ui.global::<LetterCase>().set_text("Reports\nMinutes of the meeting\nPhotos from the site visit".into());
    ui.global::<Look>().set_dark(true);
    snap("case, dark");
    click(378.0, 48.0 + 32.0);
    snap("case, cleared, dark");
    ui.global::<LetterCase>().invoke_paste();
    ui.global::<LetterCase>().invoke_copy();
    snap("case, copied, dark");
    ui.set_aside(false);
    tool(2.0);
    snap("snippets, dark");
    ui.global::<Snippets>().invoke_add();
    snap("add a snippet, dark");
    ui.global::<Look>().set_dark(false);
    ui.invoke_fold();

    // Converting files.
    pass(6000);
    let file = |name: &str| Load::Files(vec![PathBuf::from(name)]);
    ui.invoke_open();
    pass(700);
    tool(1.0);
    view.dispatch_event(WindowEvent::PointerExited);
    snap("convert, no file yet");
    desk.over(&file("Report.docx"));
    snap("convert, a file over it");
    desk.dropped(&file("Report.docx"), 200.0, 60.0);
    snap("convert, choose a type");
    let choose = |names: &[&str]| desk.files_chosen(&names.iter().map(PathBuf::from).collect::<Vec<_>>());
    choose(&["Minutes of the meeting with the sales team, final version.pdf"]);
    ui.global::<Convert>().invoke_pick(1);
    snap("convert, a long name");
    choose(&["Trip 3.jpg", "Trip 1.jpg", "Trip 2.png", "Trip 10.jpg"]);
    snap("convert, a few pictures");
    ui.global::<Convert>().invoke_pick(1);
    snap("convert, a few pictures as a PDF");
    choose(&["Beach.jpg"]);
    ui.global::<Convert>().invoke_pick(2);
    snap("convert, a picture");
    choose(&["Party.gif"]);
    snap("convert, only one kind");
    choose(&["Report.docx"]);
    ui.global::<Convert>().invoke_start();
    desk.converted(1, convert::News::Part(0.62));
    snap("converting");
    let made = |name: &str, count| convert::News::Made { path: name.into(), count, beside: true };
    desk.converted(1, made("Report.pdf", 1));
    pass(800);
    snap("converted");
    point(90.0, 48.0 + 22.0);
    snap("converted, mouse on the name");
    click(90.0, 48.0 + 22.0);
    write("Report final");
    snap("converted, a new name");
    press(Key::Return.into());
    view.dispatch_event(WindowEvent::PointerExited);
    snap("converted, renamed");
    ui.invoke_fold();
    for (number, dark) in [(2, false), (3, true)] {
        ui.global::<Look>().set_dark(dark);
        choose(&["Report.docx"]);
        if dark {
            snap("convert, choose a type, dark");
        }
        ui.global::<Convert>().invoke_start();
        desk.converted(number, convert::News::Failed(convert::Why::NoWord));
        pass(800);
        snap(if dark { "not converted, dark" } else { "not converted" });
        ui.global::<Convert>().invoke_close();
        pass(1000);
        desk.over(&file("Report.docx"));
        desk.moved(60.0, 40.0);
        snap(if dark { "a file over her, dark" } else { "a file over her" });
        desk.left();
        pass(1000);
    }
    ui.global::<Convert>().invoke_begin();
    ui.invoke_open_convert();
    choose(&["Scan.pdf"]);
    ui.global::<Convert>().invoke_pick(1);
    ui.global::<Convert>().invoke_start();
    desk.converted(4, convert::News::Part(0.3));
    point(280.0, 48.0 + 24.0);
    snap("converting, mouse on it, dark");
    view.dispatch_event(WindowEvent::PointerExited);
    desk.converted(4, made("Scan pages", 12));
    pass(800);
    snap("converted, a folder, dark");
    ui.global::<Look>().set_dark(false);
    ui.invoke_fold();
    desk.over(&file("song.mp3"));
    desk.moved(190.0, 40.0);
    snap("an unknown file over her");
    desk.left();
    pass(1000);
    desk.over(&Load::Text("Room 301, ask for Leo".into()));
    desk.moved(60.0, 40.0);
    snap("text over her");
    desk.left();

    // The shelf.
    pass(1000);
    ui.invoke_open();
    pass(700);
    tool(4.0);
    view.dispatch_event(WindowEvent::PointerExited);
    snap("shelf, empty");
    ui.invoke_fold();
    let day = |day: &str| time.set(format!("2026-12-{day} 09:30").parse().unwrap());
    let link = Load::Link { address: "https://meet.example.com/abc".into(), name: "Team call".into() };
    day("19");
    desk.files_added(&["Notes.txt".into(), "Old invoice.pdf".into()]);
    day("20");
    desk.over(&link);
    desk.dropped(&link, 320.0, 50.0);
    pass(6000);
    day("22");
    desk.snap(&[]);
    ui.global::<Snap>().invoke_keep();
    snap("kept on the shelf");
    pass(6000);
    time.set("2026-12-24 14:15".parse().unwrap());
    desk.files_added(&["Budget.xlsx".into()]);
    ui.invoke_fold();
    desk.files_added(&["Report.docx".into()]);
    snap("shelf, just added");
    pass(1500);
    point(200.0, row(1.0));
    snap("shelf, mouse on one");
    click(385.0, row(1.0));
    view.dispatch_event(WindowEvent::PointerExited);
    snap("shelf, kept");
    point(200.0, row(1.0));
    click(330.0, row(1.0));
    view.dispatch_event(WindowEvent::PointerExited);
    snap("shelf, removed");
    pass(6000);
    point(200.0, row(0.0));
    click(222.0, row(0.0));
    write("Report for Ana");
    snap("shelf, a new name");
    press(Key::Return.into());
    snap("shelf, renamed");
    pass(6000);
    click(100.0, row(0.0));
    snap("shelf, copied");
    ui.invoke_open();
    pass(700);
    tool(4.0);
    write("photo");
    snap("shelf, not found");
    ui.invoke_escaped();
    ui.global::<Look>().set_dark(true);
    point(200.0, row(2.0));
    snap("shelf, dark");
    point(200.0, row(0.0));
    click(222.0, row(0.0));
    snap("shelf, a new name, dark");
    ui.global::<Look>().set_dark(false);
    ui.invoke_escaped();
    ui.invoke_fold();
    // Text on the shelf.
    pass(1000);
    desk.files_added(&["Notes from the site visit in December, second version.txt".into()]);
    pass(1500);
    snap("shelf, a long name");
    point(200.0, row(0.0));
    snap("shelf, mouse on a text file");
    click(280.0, row(0.0));
    view.dispatch_event(WindowEvent::PointerExited);
    snap("a text from the shelf");
    ui.global::<Look>().set_dark(true);
    snap("a text from the shelf, dark");
    ui.global::<Look>().set_dark(false);
    ui.global::<Shelf>().invoke_to_snippets();
    snap("a text becomes a snippet");
    ui.global::<Snippets>().invoke_back();
    ui.invoke_fold();
    pass(1000);
    ui.global::<Settings>().invoke_set_shelf(2);
    ui.invoke_open();
    pass(700);
    tool(4.0);
    point(200.0, row(1.0));
    snap("shelf that never clears");
    ui.global::<Settings>().invoke_set_shelf(1);
    ui.invoke_fold();
    pass(1000);
    let more: Vec<PathBuf> = (1..=20).map(|n| format!("Site visit, photo {n}.jpg").into()).collect();
    desk.files_added(&more);
    pass(1500);
    snap("shelf, a long list");
    ui.invoke_fold();

    // Pinned snaps. The picture in them is the card above, because that's at hand.
    for (name, size, dark) in
        [("pinned", 1.0, false), ("pinned, dark", 1.0, true), ("pinned, made smaller", 0.6, false)]
    {
        let pin = Pinned::new().unwrap();
        let view = VIEW.take().unwrap();
        pin.show().unwrap();
        pin.global::<Look>().set_dark(dark);
        let new = |side: u32| (side as f32 * size) as u32;
        let (w, h) = (new(card.width()), new(card.height()));
        let from = (card.width() as usize, card.height() as usize);
        let mut picture = SharedPixelBuffer::new(w, h);
        picture.make_mut_bytes().copy_from_slice(&resize(card.as_bytes(), from, (w as usize, h as usize)));
        pin.set_picture(Image::from_rgb8(picture));
        pin.set_w(w as f32);
        pin.set_h(h as f32);
        view.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });
        let (w, h) = (pin.get_canvas_w().round() as u32, pin.get_canvas_h().round() as u32);
        view.set_size(PhysicalSize::new(w, h));
        let mut page = vec![PremultipliedRgbaColor::default(); (w * h) as usize];
        view.draw_if_needed(|r| {
            r.render(&mut page, w as usize);
        });
        let name = format!("{:02} {name}", count.replace(count.get() + 1));
        save(&name, &on_wallpaper(&page, w, h, dark));
    }
}

/// Lines the way they are read from a screenshot.
fn words(lines: &[&str]) -> Vec<Vec<Piece>> {
    let place = |(i, line): (usize, &&str)| {
        let (y, w) = (i as f32 * 20.0, line.len() as f32 * 8.0);
        vec![Piece { text: line.to_string(), x: 0.0, y, w, h: 16.0 }]
    };
    lines.iter().enumerate().map(place).collect()
}

/// A spot counted from the top left of the panel's column.
fn at(ui: &TaDock, x: f32, y: f32) -> LogicalPosition {
    LogicalPosition::new((ui.get_canvas_w() - ui.get_goal_w()) / 2.0 + x, y)
}

fn on_wallpaper(page: &[PremultipliedRgbaColor], w: u32, h: u32, dark: bool) -> SharedPixelBuffer<Rgb8Pixel> {
    let [r, g, b] = if dark { [29, 42, 49] } else { [201, 214, 218] };
    let mut picture = SharedPixelBuffer::<Rgb8Pixel>::new(w, h);
    for (new, p) in picture.make_mut_slice().iter_mut().zip(page) {
        let mix = |c: u8, back: u32| c + (back * (255 - p.alpha as u32) / 255) as u8;
        *new = Rgb8Pixel { r: mix(p.red, r), g: mix(p.green, g), b: mix(p.blue, b) };
    }
    picture
}

/// Saves a plain BMP picture.
fn save(name: &str, picture: &SharedPixelBuffer<Rgb8Pixel>) {
    let (w, h) = (picture.width(), picture.height());
    let row = (w * 3).div_ceil(4) * 4;
    let mut out = Vec::from(*b"BM");
    for n in [54 + row * h, 0, 54, 40, w, h, 1 | 24 << 16, 0, row * h, 2835, 2835, 0, 0] {
        out.extend(n.to_le_bytes());
    }
    for line in picture.as_slice().chunks_exact(w as usize).rev() {
        let start = out.len();
        out.extend(line.iter().flat_map(|p| [p.b, p.g, p.r]));
        out.resize(start + row as usize, 0);
    }
    std::fs::write(format!("pictures/{name}.bmp"), out).unwrap();
}
