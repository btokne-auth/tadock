//! Draws every screen to picture files, so the design can be checked without Windows.
//! Run it with: cargo run --example pictures
//! The pictures are saved in the folder "pictures". The clock in them says Dec 24, 2026, 2:15 PM.

slint::include_modules!();

#[path = "../src/calendar.rs"]
mod calendar;
#[path = "../src/convert.rs"]
#[allow(dead_code)]
mod convert;
#[path = "../src/drawer.rs"]
mod drawer;
#[path = "../src/history.rs"]
mod history;
#[path = "../src/note.rs"]
mod note;
#[path = "../src/pinned.rs"]
#[allow(dead_code)]
mod pinned;
mod pretend;
#[path = "../src/reminders.rs"]
#[allow(dead_code)]
mod reminders;
#[path = "../src/rows.rs"]
mod rows;
#[path = "../src/saving.rs"]
mod saving;
#[path = "../src/shelf.rs"]
#[allow(dead_code)]
mod shelf;
#[path = "../src/turned.rs"]
mod turned;
#[path = "../src/viewer.rs"]
mod viewer;

use note::Note;
use pinned::{Fed, Feed, Pixels, Sheet, offer};
use pretend::{Paper, Pretend, made, newest_view, pass, pictures_come, snap_is, too_many_pins, words};
use reminders::Wish;
use shelf::Load;
use slint::platform::software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{
    Image, LogicalPosition, Model, ModelRc, PhysicalSize, Rgb8Pixel, SharedPixelBuffer, SharedString,
    VecModel,
};
use std::path::PathBuf;
use std::{cell::Cell, rc::Rc};
use tadock_core::pinned::{Crop, Pen};
use tadock_core::store::{Draft, Store};
use tadock_core::{Moment, read};
use turned::turned;

fn main() {
    slint::platform::set_platform(Box::new(Paper)).unwrap();
    let ui = TaDock::new().unwrap();
    ui.global::<Turned>().on_path(|path, way, w, h| turned(&path, way, (w, h)).into());
    let view = newest_view();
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
    for (name, note, done) in [
        ("Reply to HR", "", "2026-12-21 15:00"),
        ("Book the meeting room", "3rd floor, for eight people", "2026-12-23 09:05"),
        ("Team update", "", "2026-12-23 09:30"),
    ] {
        let done = done.parse().unwrap();
        let id = store.add(&Draft { note: note.into(), ..Draft::new(name, done) }).unwrap();
        store.tick(id, done).unwrap();
    }
    for line in ["call the supplier 1pm bukas", "send the invoice 3pm"] {
        store.tick(add(&store, line), time.get()).unwrap();
    }
    let clipboard = "submit the report to Ana. thank you!";
    let computer = Pretend { time: time.clone(), clipboard, dark: false };
    let desk = reminders::Desk::new(&ui, store, Rc::new(computer));
    desk.check("While your laptop was off");
    let logical = |side: f32| (side * scale) as u32;
    snap_is(Some(chat(logical(340.0), logical(210.0)))); // every snap in here looks like this

    let count = Cell::new(1);
    let snap = |name: &str| {
        pictures_come(&desk);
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
    let call = |name: &str| ui.global::<Settings>().invoke_name_cat(name.into());
    call("Mochi");
    snap("nothing left, with a name");
    call("Professor Whiskers J");
    snap("nothing left, with a long name");
    call("");
    click(100.0, 48.0);
    snap("open, empty");
    call("Mochi");
    snap("open, empty, with a name");
    call("Professor Whiskers J");
    snap("open, empty, with a long name");
    call("");
    click(360.0, 48.0 + 62.0 + 28.0);
    view.dispatch_event(WindowEvent::PointerExited);
    snap("finished");
    point(200.0, 48.0 + 62.0 + 60.0);
    snap("finished, mouse on one");
    point(200.0, 48.0 + 62.0 + 140.0);
    snap("finished, mouse on a day");
    point(200.0, 48.0 + 62.0 + 220.0);
    click(390.0, 48.0 + 62.0 + 220.0); // Remove
    view.dispatch_event(WindowEvent::PointerExited);
    snap("finished, removed");
    ui.global::<History>().invoke_scroll(9);
    snap("finished, scrolled");
    ui.global::<History>().invoke_clear();
    snap("finished, cleared");
    ui.global::<History>().invoke_clear();
    write("yesterday");
    snap("finished, a search");
    write(" zzz");
    snap("finished, nothing found");
    ui.invoke_escaped();
    ui.global::<Look>().set_dark(true);
    point(200.0, 48.0 + 62.0 + 60.0);
    snap("finished, dark");
    ui.global::<Look>().set_dark(false);
    ui.global::<History>().invoke_copy();
    snap("finished, copied");
    ui.set_aside(false);
    ui.invoke_open_history();
    ui.global::<History>().invoke_scroll(9);
    click(200.0, 48.0 + 62.0 + 100.0);
    snap("finished, do it again");
    ui.global::<Picker>().invoke_back();
    ui.invoke_open_list();
    pass(700);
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
    ui.global::<Reminders>().set_typed("".into());
    write("pay rent feb 30 9am");
    snap("no such day");
    ui.global::<Reminders>().invoke_pick();
    pass(500);
    ui.invoke_start_edit(false);
    write("jun 31");
    snap("edit, no such day");
    ui.global::<Picker>().invoke_back();
    ui.global::<Reminders>().set_typed("call Leo 9am today".into());
    ui.global::<Reminders>().invoke_hear("".into());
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
    ui.global::<Look>().set_cat(Cat::Siamese);
    snap("edit, another cat, dark");
    ui.global::<Look>().set_dark(false);
    ui.global::<Look>().set_cat(Cat::Calico);
    snap("edit, another cat");
    ui.global::<Look>().set_cat(Cat::Black);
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
    ui.set_screen_h(960.0);
    ui.set_mode(Mode::Settings);
    snap("settings");
    // The cats: the picked one, another one under the mouse, and a name.
    ui.global::<Settings>().invoke_set_cat(Cat::Calico);
    call("Mochi");
    ui.global::<Settings>().set_cat_name("Mochi".into());
    let position = at(&ui, 12.0 + 37.0 + 65.0 * 5.0, 48.0 + 150.0);
    view.dispatch_event(WindowEvent::PointerMoved { position });
    snap("settings, another cat");
    view.dispatch_event(WindowEvent::PointerExited);
    ui.global::<Settings>().invoke_set_cat(Cat::Tilapia);
    ui.global::<Look>().set_dark(true);
    snap("settings, another cat, dark");
    // The end of them.
    let check = at(&ui, 100.0, 48.0 + 96.0 + 588.0 + 24.0 + 79.0);
    view.dispatch_event(WindowEvent::PointerMoved { position: check });
    snap("settings, the mouse on the button at the end, dark");
    view.dispatch_event(WindowEvent::PointerExited);
    ui.global::<Settings>().set_age("5 weeks old".into());
    snap("settings, an old version, dark");
    ui.global::<Look>().set_dark(false);
    snap("settings, an old version");
    ui.global::<Settings>().set_age("".into());
    ui.global::<Look>().set_dark(true);
    ui.global::<Settings>().invoke_set_cat(Cat::Black);
    ui.global::<Settings>().set_cat_name("".into());
    call("");
    ui.global::<Look>().set_dark(true);
    ui.set_screen_h(460.0);
    snap("settings, on a small screen, dark");
    let position = at(&ui, 200.0, 48.0 + 160.0);
    view.dispatch_event(WindowEvent::PointerScrolled { position, delta_x: 0.0, delta_y: -120.0 });
    snap("settings, on a small screen, scrolled");
    ui.set_screen_h(800.0);
    ui.global::<Look>().set_dark(true);
    snap("settings, dark");
    let settings = ui.global::<Settings>();
    settings.set_shortcut_note("Used by another app".into());
    settings.set_learning(2);
    snap("settings, new keys, dark");
    settings.set_shortcut_note("Hold Ctrl + Alt, too".into());
    settings.set_learning(1);
    snap("settings, wrong keys, dark");
    settings.set_shortcut_note("".into());
    settings.set_learning(0);
    // Notifications, and the banner under a panel that is in use.
    let due = |name: &str, line: &str| {
        pass(100);
        settings.invoke_try_banner();
        ui.global::<Card>().set_banner_name(name.into());
        ui.global::<Card>().set_banner_line(line.into());
    };
    settings.invoke_set_sound(2);
    settings.invoke_set_volume(60);
    ui.set_mode(Mode::Settings);
    ui.global::<Look>().set_dark(true);
    due("Team lunch", "Due now, 2:15 PM");
    snap("settings, something is due, dark");
    ui.set_screen_h(768.0);
    snap("settings, something is due on a small screen, dark");
    ui.set_screen_h(800.0);
    ui.set_mode(Mode::Notices);
    due("Just a test", "Due now, 2:15 PM");
    snap("notifications, dark");
    ui.global::<Look>().set_dark(false);
    ui.set_mode(Mode::Rest);
    let song = pretend::ringtone();
    let lines = [reminders::PLAYS.to_string() + &song.to_string(), reminders::PLAYS.into()];
    desk.chosen(Wish::Sound, &["C:/Users/ana/Music/ring ring ring.mp3".into(), (&lines[0]).into()]);
    settings.invoke_pull_part(-1, 0.28);
    settings.invoke_pull_part(1, 0.52);
    snap("notifications, a sound of your own");
    ui.global::<Look>().set_dark(true);
    snap("notifications, a sound of your own, dark");
    ui.global::<Look>().set_dark(false);
    settings.set_part_off(true);
    settings.set_part_line("The file isn’t there anymore".into());
    snap("notifications, the file is gone");
    ui.set_mode(Mode::Rest);
    desk.chosen(Wish::Sound, &["the doorbell of our old house in Santa Rosa.mp3".into(), (&lines[0]).into()]);
    settings.set_wave(Default::default());
    settings.set_part_line("Pick the file again to choose".into());
    snap("notifications, a sound from an older TaDock");
    settings.set_sound_note("There’s nothing to hear in it".into());
    snap("notifications, it can't be played");
    settings.set_sound_note("".into());
    settings.invoke_set_sound(0);
    snap("notifications, no sound");
    settings.invoke_set_sound(1);
    settings.invoke_set_volume(100);
    pass(9000);
    // Every page of the tour, at the step that says the most.
    ui.invoke_open_tour();
    snap("how to use");
    ui.global::<Look>().set_calm(true);
    for (topic, pages) in [3, 5, 4, 5, 4, 2, 2, 5, 4].into_iter().enumerate() {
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
    due("Team lunch", "Due now, 2:15 PM");
    snap("snap, something is due");
    pass(9000);
    desk.too_many_pins();
    snap("snap, too many pins");
    pass(5000);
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
    ui.invoke_fold(); // the card of the email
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
    due("Submit the enrolment form before the office closes", "Due now, 2:15 PM, and 2 more");
    snap("add a snippet, something is due");
    ui.global::<Card>().set_banner_said("Again at 2:25 PM".into());
    snap("add a snippet, snoozed");
    ui.global::<Card>().set_banner_said("".into());
    pass(9000);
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
        ui.global::<LetterCase>().invoke_pick(i as i32);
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
    // Where the new file goes.
    let saving = ui.global::<Saving>();
    saving.invoke_open();
    snap("save new files in");
    saving.invoke_back();
    for folder in ["D:/Work/Reports", "C:/Users/Pau/Desktop/school/2026/second term/project papers"] {
        saving.invoke_open();
        saving.invoke_choose();
        desk.chosen(Wish::Folder, &[folder.into()]);
    }
    snap("convert, in a folder of your own");
    saving.invoke_open();
    snap("save new files in, a few folders");
    ui.global::<Look>().set_dark(true);
    let position = at(&ui, 150.0, 48.0 + 54.0 + 48.0 * 2.0 + 20.0);
    view.dispatch_event(WindowEvent::PointerMoved { position });
    snap("save new files in, mouse on one, dark");
    let position = at(&ui, 389.0, 48.0 + 54.0 + 48.0 * 3.0 + 24.0);
    view.dispatch_event(WindowEvent::PointerMoved { position });
    snap("save new files in, mouse on the x, dark");
    saving.invoke_remove(3);
    view.dispatch_event(WindowEvent::PointerExited);
    snap("save new files in, one off the list, dark");
    saving.invoke_undo();
    view.dispatch_event(WindowEvent::PointerExited);
    ui.global::<Look>().set_dark(false);
    saving.invoke_pick(0);
    let choose =
        |names: &[&str]| desk.chosen(Wish::Convert, &names.iter().map(PathBuf::from).collect::<Vec<_>>());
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
        snap(if dark { "a file over the cat, dark" } else { "a file over the cat" });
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
    due("Submit the enrolment form", "Due now, 2:15 PM, and 2 more");
    snap("converting, something is due, dark");
    pass(9000);
    view.dispatch_event(WindowEvent::PointerExited);
    desk.converted(4, made("Scan pages", 12));
    pass(800);
    snap("converted, a folder, dark");
    ui.global::<Look>().set_dark(false);
    ui.invoke_fold();
    desk.over(&file("song.mp3"));
    desk.moved(190.0, 40.0);
    snap("an unknown file over the cat");
    desk.left();
    pass(1000);
    desk.over(&Load::Text("Room 301, ask for Leo".into()));
    desk.moved(60.0, 40.0);
    snap("text over the cat");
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
    desk.chosen(Wish::Shelf, &["Notes.txt".into(), "Old invoice.pdf".into()]);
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
    desk.chosen(Wish::Shelf, &["Budget.xlsx".into()]);
    ui.invoke_fold();
    desk.chosen(Wish::Shelf, &["Report.docx".into()]);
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
    click(170.0, row(0.0));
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
    click(170.0, row(0.0));
    snap("shelf, a new name, dark");
    ui.global::<Look>().set_dark(false);
    ui.invoke_escaped();
    ui.invoke_fold();
    // Text on the shelf.
    pass(1000);
    desk.chosen(Wish::Shelf, &["Notes from the site visit in December, second version.txt".into()]);
    pass(1500);
    snap("shelf, a long name");
    point(200.0, row(0.0));
    snap("shelf, mouse on a text file");
    click(297.0, row(0.0));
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
    let text = "Words from a web page: highlight a sentence, then press on it, hold, and pull it up.";
    let text = Load::Text(text.into());
    desk.over(&text);
    desk.dropped(&text, 320.0, 50.0);
    pass(6000);
    ui.invoke_open();
    pass(400);
    ui.global::<Shelf>().invoke_begin();
    ui.invoke_open_shelf();
    pass(400);
    click(300.0, row(0.0));
    view.dispatch_event(WindowEvent::PointerExited);
    snap("a dropped text");
    ui.global::<Shelf>().set_text("Words from a web page, shorter".into());
    ui.global::<Shelf>().invoke_close_text();
    snap("shelf, a changed text");
    ui.invoke_fold();
    pass(1000);
    desk.snap(&words(&["Team lunch bukas 12nn sa Ayala ha", "Go ako diyan!", "Sige, noted"]));
    ui.global::<Snap>().invoke_keep();
    snap("kept with its text");
    pass(6000);
    ui.invoke_open();
    pass(400);
    tool(4.0);
    point(200.0, row(0.0));
    snap("shelf, mouse on a picture with text");
    click(297.0, row(0.0));
    view.dispatch_event(WindowEvent::PointerExited);
    snap("a snap from the shelf");
    ui.global::<Look>().set_dark(true);
    snap("a snap from the shelf, dark");
    ui.global::<Shelf>().invoke_look(false);
    snap("the text in a picture, dark");
    ui.global::<Look>().set_dark(false);
    snap("the text in a picture");
    ui.global::<Shelf>().set_text("".into());
    snap("the text in a picture, empty");
    ui.global::<Shelf>().invoke_look(true);
    too_many_pins(true);
    ui.global::<Shelf>().invoke_pin_open();
    snap("a snap from the shelf, too many pins");
    too_many_pins(false);
    pass(5000);
    ui.global::<Shelf>().invoke_close_text();
    pass(700);
    snap_is(Some(chat(logical(820.0), logical(150.0))));
    click(297.0, row(0.0));
    view.dispatch_event(WindowEvent::PointerExited);
    snap("a wide snap from the shelf");
    ui.global::<Shelf>().invoke_look(false);
    snap("the text in a wide snap");
    snap_is(Some(chat(logical(340.0), logical(210.0))));
    ui.global::<Shelf>().invoke_close_text();
    let table = Load::Text(
        "Item\tCount\tPrice\nPrinter paper\t2\t1,250.00\nInk\t12\t980.50\nTotal\t\t2,230.50".into(),
    );
    desk.over(&table);
    desk.dropped(&table, 320.0, 50.0);
    ui.invoke_card_over();
    pass(700);
    ui.invoke_open_shelf();
    ui.global::<Shelf>().invoke_begin();
    pass(700);
    click(297.0, row(0.0));
    snap("a table on the shelf");
    ui.invoke_fold();
    pass(700);
    ui.global::<LetterCase>().set_text("Good morning po! Pa-send naman ng updated file".into());
    ui.global::<LetterCase>().invoke_keep();
    snap("kept from case");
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
    desk.chosen(Wish::Shelf, &more);
    pass(1500);
    snap("shelf, a long list");
    ui.invoke_fold();

    pass(1000);

    // A pin that is dragged onto the cat, and then it's on the shelf.
    let middle = || (ui.get_goal_w() / 2.0, 20.0);
    desk.carry(false, || (ui.get_goal_w() / 2.0 + 160.0, 140.0));
    pass(700);
    snap("a pin is dragged");
    desk.carry(false, middle);
    snap("a pin over the cat");
    ui.global::<Look>().set_dark(true);
    snap("a pin over the cat, dark");
    ui.global::<Look>().set_dark(false);
    desk.carry(true, middle);
    snap("a pin from the shelf over the cat");
    assert!(desk.carried(true));
    let details = "pin 640 360 0 0 640 360 10 10 640\nwhole ".into();
    let (name, words, path) =
        ("Lunch place".into(), "Team lunch bukas 12nn".into(), "Lunch place.png".into());
    assert_eq!(desk.feed(Some(&Feed::Pin(Fed { id: None, name, words, path, details }))), Some(true));
    snap("a pin on the shelf");
    pass(6000);
    ui.invoke_open();
    pass(400);
    tool(4.0);
    snap("shelf with a pin");
    point(200.0, row(0.0));
    snap("shelf, mouse on a pin");
    too_many_pins(true);
    click(90.0, row(0.0));
    snap("shelf, too many pins");
    too_many_pins(false);
    pass(5000);
    ui.invoke_fold();
    pass(1000);

    // What a reminder is about.
    let dark = |on: bool| ui.global::<Look>().set_dark(on);
    let picker = ui.global::<Picker>();
    let on_card = ui.global::<Card>();
    let looks = |what: &str| {
        snap(what);
        dark(true);
        snap(&format!("{what}, dark"));
        dark(false);
    };
    let lines = pretend::words(&[
        "Your interview is in Room 204",
        "Use the stairs, the lift is broken",
        "Bring your ID",
    ]);
    let start = |day: &str| {
        time.set(format!("2027-02-{day} 14:15").parse().unwrap());
        ui.invoke_fold();
        view.dispatch_event(WindowEvent::PointerExited);
        pass(1000);
    };
    let remind = || {
        desk.snap(&lines);
        ui.global::<Snap>().invoke_remind();
        pass(400);
    };
    let due = |day: &str| {
        picker.invoke_type("today 3pm".into());
        picker.invoke_save();
        pass(6000);
        time.set(format!("2027-02-{day} 15:00").parse().unwrap());
        desk.check("While your laptop was off");
        pass(400);
    };
    ui.set_screen_w(1536.0);
    ui.set_screen_h(912.0);
    snap_is(Some(chat(logical(340.0), logical(210.0))));
    start("01");
    desk.check("While your laptop was off");
    on_card.invoke_later();
    // The ones from the first part would be in front of the new ones.
    let list = ui.global::<Reminders>();
    let old: Vec<i32> = list.get_items().iter().filter(|item| !item.repeats).map(|item| item.id).collect();
    old.into_iter().for_each(|id| list.invoke_tick(id));
    list.set_typed("".into());
    list.invoke_hear("".into());
    pass(6000);
    remind();
    looks("edit, with a picture");
    point(150.0, 200.0);
    snap("edit, mouse on the picture");
    click(150.0, 200.0);
    view.dispatch_event(WindowEvent::PointerExited);
    looks("the picture, large");
    too_many_pins(true);
    picker.invoke_pin();
    snap("the picture, large, too many pins");
    picker.invoke_leave();
    snap_is(Some(chat(logical(330.0), logical(60.0))));
    ui.invoke_fold();
    remind();
    looks("edit, with a low picture");
    snap_is(Some(chat(logical(340.0), logical(210.0))));
    ui.invoke_fold();
    remind();
    due("01");
    looks("due, with a picture");
    on_card.invoke_open();
    looks("due, looking at the picture");
    on_card.invoke_pin();
    snap("due, too many pins");
    too_many_pins(false);
    on_card.invoke_done();
    // On the small banner, while TaDock is in use.
    start("02");
    remind();
    due("02");
    ui.invoke_open();
    snap("open, something with a picture is due");
    on_card.invoke_banner_open();
    looks("open, looking at the picture on the banner");
    on_card.invoke_banner_done();
    // The picture is gone, or it couldn't be saved.
    start("03");
    remind();
    due("03");
    snap_is(None);
    on_card.invoke_open();
    looks("due, the picture is gone");
    on_card.invoke_until();
    snap("edit, the picture is gone");
    picker.invoke_back();
    on_card.invoke_done();
    on_card.set_said_sorry("Saved, but without its picture. The disk is full.".into());
    looks("saved, without its picture");
    // Files and links.
    let link = Load::Link { address: "https://meet.example.com/team".into(), name: "Team call".into() };
    for (day, name, load) in [
        ("04", "a file", &file("Report.pdf")),
        ("05", "a link", &link),
        ("06", "a lost file", &file("Old invoice.pdf")),
    ] {
        start(day);
        desk.over(load);
        desk.dropped(load, 190.0, 50.0);
        looks(&format!("edit, with {name}"));
        due(day);
        looks(&format!("due, with {name}"));
        on_card.invoke_done();
    }
    start("07");
    for load in [&file("Report.pdf"), &link] {
        desk.over(load);
        desk.dropped(load, 190.0, 50.0);
        picker.invoke_save();
        pass(6000);
    }
    snap_is(Some(chat(logical(340.0), logical(210.0))));
    remind();
    picker.invoke_save();
    pass(6000);
    ui.invoke_open();
    looks("the list, with what everything is about");
    ui.invoke_fold();

    // The user's own calendar.
    time.set("2027-03-30 17:20".parse().unwrap());
    let settings = ui.global::<Settings>();
    let ask = ui.global::<Ask>();
    let list = ui.global::<Reminders>();
    let plan = |line: &str| {
        ui.invoke_open();
        pass(400);
        list.set_typed(line.into());
        list.invoke_pick();
    };
    let change = |name: &str| {
        ui.invoke_open();
        pass(400);
        list.invoke_change(list.get_items().iter().find(|item| item.name == name).unwrap().id, false);
    };
    let next = || {
        pass(600);
        ask.invoke_next();
    };
    settings.set_calendars(true);
    settings.invoke_set_calendar(1);
    plan("interview tomorrow 2pm");
    looks("edit, for the calendar");
    picker.invoke_use_calendar();
    looks("the line, save it there");
    next();
    looks("in the calendar too");
    change("Interview");
    looks("edit, in the calendar");
    write("tomorrow 4pm");
    looks("edit, another time in the calendar");
    picker.invoke_save();
    looks("the question, another time");
    point(100.0, 202.0);
    snap("the question, mouse on not now");
    view.dispatch_event(WindowEvent::PointerExited);
    ask.invoke_answer(false);
    change("Interview");
    picker.invoke_type("apr 1 9am".into());
    picker.set_name("Interview, Room 205".into());
    picker.invoke_save();
    snap("the question, another day and name");
    ask.invoke_answer(true);
    snap("the line, first of two");
    next();
    looks("the line, second of two");
    pass(600);
    ask.invoke_stop();
    change("Interview, Room 205");
    snap("edit, an old one in the calendar");
    picker.invoke_type("apr 2 9am".into());
    picker.invoke_save();
    snap("the question, two old ones");
    ask.invoke_answer(false);
    change("Interview, Room 205");
    picker.invoke_delete();
    looks("the question, two are gone");
    ask.invoke_answer(false);
    plan("call Leo tomorrow 9am");
    picker.invoke_use_calendar();
    change("Call Leo");
    picker.invoke_type("tomorrow 10am".into());
    picker.invoke_save();
    ui.invoke_fold();
    next();
    snap("the question, changed meanwhile");
    pass(600);
    ask.invoke_answer(true);
    next();
    next();
    change("Call Leo");
    picker.invoke_delete();
    looks("the question, deleted");
    ask.invoke_answer(true);
    snap("the line, delete it there");
    next();
    snap("gone in both");
    plan("water the plants every friday 5pm");
    picker.invoke_use_calendar();
    next();
    change("Water the plants");
    picker.invoke_type("every friday 6pm".into());
    picker.invoke_save();
    looks("the question, it repeats");
    ask.invoke_answer(true);
    next();
    looks("the line, it repeats");
    next();
    settings.invoke_set_calendar(2);
    plan("dentist, bring the form from the clinic apr 6 10am");
    snap("edit, for another calendar");
    picker.invoke_use_calendar();
    snap("the line, another calendar");
    next();
    change("Dentist, bring the form from the clinic");
    snap("edit, in another calendar");
    picker.invoke_type("apr 7 10am".into());
    picker.invoke_save();
    snap("the question, another calendar");
    ask.invoke_answer(true);
    next();
    looks("the line, another calendar, second");
    pass(600);
    ask.invoke_stop();
    ui.invoke_open();
    pass(400);
    list.set_typed("send the file at 5:30pm".into());
    list.invoke_add();
    change("Dentist, bring the form from the clinic");
    time.set("2027-03-30 17:30".parse().unwrap());
    desk.check("While your laptop was off");
    picker.invoke_type("apr 7 11am".into());
    picker.invoke_save();
    looks("the question, and something is due");
    ask.invoke_answer(false);
    ui.invoke_fold();
    settings.invoke_set_calendar(0);
    settings.set_calendars(false);

    // Pinned snaps. The picture in them is the card above, because that's at hand.
    pins(scale, card, |name, page, w, h, dark| {
        let name = format!("{:02} {name}", count.replace(count.get() + 1));
        save(&name, &on_wallpaper(page, w, h, dark));
    });
}

/// Every way a pin can look, and its list.
fn pins(scale: f32, card: Pixels, mut done: impl FnMut(&str, &[PremultipliedRgbaColor], u32, u32, bool)) {
    let mut sheet = Sheet::new(card);
    let (w, h) = sheet.whole();
    let whole = Crop::whole((w, h));
    // What someone could do with it: a circle, a line under some words, and a crop.
    let ring = |i: i32| {
        let turn = i as f32 / 30.0 * std::f32::consts::TAU - 0.4;
        (w as f32 * 0.21 + turn.cos() * w as f32 * 0.17, h as f32 * 0.42 + turn.sin() * h as f32 * 0.12)
    };
    let mark = |i: i32| (w as f32 * (0.1 + 0.02 * i as f32), h as f32 * 0.62 + (i % 3) as f32);
    let line = |sheet: &mut Sheet, pen: Pen, at: &dyn Fn(i32) -> (f32, f32), points: i32| {
        sheet.pen_down(pen, pen.wide() * scale, at(0));
        (1..points).for_each(|i| _ = sheet.pen_to(at(i)));
        sheet.pen_up();
    };
    let part = Crop { x: w / 14, y: h / 5, w: w * 3 / 5, h: h / 2 };
    type Set = fn(&Pinned);
    // All of a white picture is still in the box.
    let white: Set = |pin| {
        let mut picture = Pixels::new(pin.get_w() as u32, pin.get_h() as u32);
        picture.make_mut_bytes().fill(255);
        pin.set_picture(Image::from_rgb8(picture));
        pin.set_crop_x(0.0);
        pin.set_crop_y(0.0);
        pin.set_crop_w(pin.get_w());
        pin.set_crop_h(pin.get_h());
    };
    let looks: [(&str, PinMode, f32, bool, Set); 32] = [
        ("pinned", PinMode::Open, 1.0, false, |_| {}),
        ("pinned, dark", PinMode::Open, 1.0, true, |_| {}),
        ("pinned, mouse on it", PinMode::Open, 1.0, false, |pin| pin.set_hot(true)),
        ("pinned, mouse on it, dark", PinMode::Open, 1.0, true, |pin| pin.set_hot(true)),
        ("pinned, made smaller", PinMode::Open, 0.5, false, |pin| {
            pin.set_name("The one from the group chat about lunch".into());
        }),
        ("pinned, made smaller, mouse on it", PinMode::Open, 0.5, false, |pin| {
            pin.set_name("The one from the group chat about lunch".into());
            pin.set_hot(true);
            pin.set_to_left(true);
        }),
        ("pinned, very small", PinMode::Open, 0.15, false, |pin| pin.set_hot(true)),
        ("pinned, a new name", PinMode::Open, 0.5, false, |pin| {
            pin.set_hot(true);
            pin.invoke_type_name();
        }),
        ("pinned, a new name, dark", PinMode::Open, 0.5, true, |pin| pin.invoke_type_name()),
        ("pinned, copied", PinMode::Open, 0.5, false, |pin| {
            pin.set_hot(true);
            pin.set_note("Picture copied".into());
        }),
        ("pinned, page 2", PinMode::Open, 1.0, false, |pin| {
            pin.set_hot(true);
            pin.set_pages(5);
            pin.set_page(2);
        }),
        ("pinned, last page, dark", PinMode::Open, 0.5, true, |pin| {
            pin.set_hot(true);
            pin.set_pages(24);
            pin.set_page(24);
        }),
        ("pinned, very small, pages", PinMode::Open, 0.15, false, |pin| {
            pin.set_hot(true);
            pin.set_pages(3);
        }),
        ("pinned, a note", PinMode::Open, 1.0, false, |pin| {
            let note =
                Note::new("Bring:\n  - ID\n  - the list of rooms\n\nThe guard keeps the keys.", newest_view);
            let picture = note.unwrap().draw(0, 1.25);
            pin.set_w(picture.width() as f32);
            pin.set_h(picture.height() as f32);
            pin.set_picture(Image::from_rgb8(picture));
            pin.set_name("Site visit".into());
        }),
        ("pinned, crop", PinMode::Crop, 1.0, false, |_| {}),
        ("pinned, crop, dark", PinMode::Crop, 1.0, true, |_| {}),
        ("pinned, very small, crop", PinMode::Crop, 0.15, false, |_| {}),
        ("a white one, crop", PinMode::Crop, 0.5, false, white),
        ("a white one, crop, dark", PinMode::Crop, 0.5, true, white),
        ("pinned, draw", PinMode::Draw, 1.0, false, |pin| pin.set_can_undo(true)),
        ("pinned, draw, dark", PinMode::Draw, 1.0, true, |pin| pin.set_pen(3)),
        ("pinned, very small, draw", PinMode::Draw, 0.15, false, |pin| pin.set_pen(2)),
        ("small cat", PinMode::Small, 1.0, false, |_| {}),
        ("small cat, mouse on it", PinMode::Small, 1.0, false, |pin| pin.set_hot(true)),
        ("small cat, on the left", PinMode::Small, 1.0, true, |pin| pin.set_left(true)),
        ("small cat, on the left, mouse on it", PinMode::Small, 1.0, true, |pin| {
            pin.set_left(true);
            pin.set_hot(true);
            pin.set_name("The one from the group chat about lunch".into());
        }),
        ("small paw", PinMode::Small, 1.0, false, |pin| pin.set_paw(true)),
        ("small paw, mouse on it", PinMode::Small, 1.0, false, |pin| {
            pin.set_paw(true);
            pin.set_hot(true);
        }),
        ("small paw, on the left", PinMode::Small, 1.0, true, |pin| {
            pin.set_paw(true);
            pin.set_left(true);
        }),
        ("small paw, on the left, mouse on it", PinMode::Small, 1.0, true, |pin| {
            pin.set_paw(true);
            pin.set_left(true);
            pin.set_hot(true);
        }),
        ("pin in the hand", PinMode::Held, 1.0, false, |_| {}),
        ("pin in the hand, dark", PinMode::Held, 1.0, true, |_| {}),
    ];
    for (name, mode, size, dark, set) in looks {
        if mode == PinMode::Draw && !sheet.can_undo() {
            line(&mut sheet, Pen::RED, &ring, 31);
            line(&mut sheet, Pen::MARKER, &mark, 20);
        }
        let pin = Pinned::new().unwrap();
        let view = newest_view();
        pin.show().unwrap();
        let look = pin.global::<Look>();
        look.set_dark(dark);
        look.set_cat(if dark { Cat::Calico } else { Cat::Tilapia });
        pin.global::<Turned>().on_path(|path, way, w, h| turned(&path, way, (w, h)).into());
        pin.set_name("Team lunch".into());
        view.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });
        view.dispatch_event(WindowEvent::WindowActiveChanged(true));
        let new = |side: i32| ((side as f32 * size) as i32).max(1);
        sheet.set_crop(whole);
        pin.set_picture(sheet.picture(true, (new(w), new(h))));
        pin.set_w(new(w) as f32);
        pin.set_h(new(h) as f32);
        pin.set_crop_x(new(part.x) as f32);
        pin.set_crop_y(new(part.y) as f32);
        pin.set_crop_w(new(part.w) as f32);
        pin.set_crop_h(new(part.h) as f32);
        sheet.set_crop(part);
        let (glimpse, (gw, gh)) = sheet.glimpse(scale);
        pin.set_glimpse(glimpse);
        pin.set_glimpse_w(gw as f32);
        pin.set_glimpse_h(gh as f32);
        pin.set_mode(mode);
        pass(300);
        set(&pin);
        pass(700);
        let size = (pin.get_canvas_w().round() as u32, pin.get_canvas_h().round() as u32);
        let mut page = draw(&view, size);
        let solid = pin.get_solid();
        for p in &mut page {
            let less = |c: u8| (c as f32 * solid) as u8;
            *p = PremultipliedRgbaColor {
                red: less(p.red),
                green: less(p.green),
                blue: less(p.blue),
                alpha: less(p.alpha),
            };
        }
        done(name, &page, size.0, size.1, dark);
    }
    for (name, names, thin, dark) in [
        (
            "pin list",
            [
                "Copy picture",
                "Copy text",
                "Remind me",
                "Crop",
                "Draw",
                "Rename",
                "Make it small",
                "Keep on the shelf",
                "Unpin",
            ]
            .as_slice(),
            6,
            false,
        ),
        (
            "small pin list, dark",
            ["Open", "Copy picture", "Remind me", "Keep on the shelf", "Unpin"].as_slice(),
            3,
            true,
        ),
    ] {
        let list = PinList::new().unwrap();
        let view = newest_view();
        list.show().unwrap();
        list.global::<Look>().set_dark(dark);
        list.set_names(ModelRc::new(VecModel::from_iter(names.iter().map(|name| SharedString::from(*name)))));
        list.set_line(thin);
        view.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });
        let size = ((list.get_canvas_w() * scale) as u32, (list.get_canvas_h() * scale) as u32);
        view.set_size(PhysicalSize::new(size.0, size.1));
        view.dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(60.0, 66.0) });
        done(name, &draw(&view, size), size.0, size.1, dark);
    }
    // Texts from the shelf.
    let list =
        "Bring:\n  - ID\n  - the list of rooms\n\nRooms: 201, 204 and the storage room beside the stairs.";
    let long = "The guard keeps the keys until we're back. Señor Peña has the other set – ask him first. "
        .repeat(24);
    let mixed = "Wi-Fi: guest 5G 🐱\nPassword: sitevisit2026\nПривет, 会議は明日です";
    for (name, text, page) in [
        ("note", list, 0),
        ("note, one word", "Room 204", 0),
        ("note, other letters", mixed, 0),
        ("note, long", &long, 0),
        ("note, last page", &long, 99),
    ] {
        let note = Note::new(text, newest_view).unwrap();
        let picture = note.draw(page.min(note.count() - 1), scale);
        println!("(note) {name}: {} pages, {} x {}", note.count(), picture.width(), picture.height());
        let page: Vec<PremultipliedRgbaColor> = picture
            .as_slice()
            .iter()
            .map(|p| PremultipliedRgbaColor { red: p.r, green: p.g, blue: p.b, alpha: 255 })
            .collect();
        done(name, &page, picture.width(), picture.height(), false);
    }
    let blue = Pen { ink: [37, 99, 235], marker: false };
    let looks = [
        ("pen colours", Pen::RED, false, false),
        ("pen colours, dark", Pen::WHITE, false, true),
        ("marker colours", Pen::MARKER, false, false),
        ("pen colours, any", blue, true, false),
        ("marker colours, any, dark", Pen::MARKER, true, true),
    ];
    for (name, pen, any, dark) in looks {
        let colours = PenColours::new().unwrap();
        let view = newest_view();
        colours.show().unwrap();
        colours.global::<Look>().set_dark(dark);
        view.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });
        offer(&colours, pen, |_| {}, |_| {});
        if any {
            colours.invoke_more();
        }
        let size = ((colours.get_canvas_w() * scale) as u32, (colours.get_canvas_h() * scale) as u32);
        done(name, &draw(&view, size), size.0, size.1, dark);
    }
}

/// The picture of a snap: a chat, but without any words.
fn chat(w: u32, h: u32) -> Pixels {
    let mut chat = Pixels::new(w, h);
    for (i, pixel) in chat.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (i as u32 % w, i as u32 / w);
        let mine = y / 70 % 3 == 2;
        let wide = if mine { w * 2 / 5..w - 16 } else { 16..w * 3 / 4 };
        let on_it = (14..58).contains(&(y % 70)) && wide.contains(&x);
        let [r, g, b] = match (on_it, mine) {
            (false, _) => [255, 255, 255],
            (true, false) => [233, 234, 236],
            (true, true) => [10, 124, 255],
        };
        *pixel = Rgb8Pixel { r, g, b };
    }
    chat
}

fn draw(view: &MinimalSoftwareWindow, (w, h): (u32, u32)) -> Vec<PremultipliedRgbaColor> {
    view.set_size(PhysicalSize::new(w, h));
    view.request_redraw();
    let mut page = vec![PremultipliedRgbaColor::default(); (w * h) as usize];
    view.draw_if_needed(|r| {
        r.render(&mut page, w as usize);
    });
    page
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
