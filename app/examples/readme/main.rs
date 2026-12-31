//! Makes the pictures for README.md. Everything in them is the real TaDock: a mouse and a keyboard use it
//! in front of a simple desktop, and one picture is taken every 40 ms.
//! It needs ffmpeg. Run it with: cargo run --example readme
//! They are saved in docs/pictures, each one in light and in dark. With a name, it only makes that one.

slint::include_modules!();

#[path = "../../src/calendar.rs"]
mod calendar;
#[path = "../../src/convert.rs"]
#[allow(dead_code)]
mod convert;
#[path = "../../src/drawer.rs"]
mod drawer;
mod film;
#[path = "../../src/history.rs"]
mod history;
#[path = "../../src/note.rs"]
#[allow(dead_code)]
mod note;
#[path = "../../src/pinned.rs"]
#[allow(dead_code)]
mod pinned;
#[path = "../pretend/mod.rs"]
mod pretend;
#[path = "../../src/reminders.rs"]
#[allow(dead_code)]
mod reminders;
#[path = "../../src/rows.rs"]
mod rows;
#[path = "../../src/saving.rs"]
mod saving;
#[path = "../../src/shelf.rs"]
#[allow(dead_code)]
mod shelf;
#[path = "../../src/turned.rs"]
mod turned;
#[path = "../../src/viewer.rs"]
mod viewer;

mod stage {
    slint::slint! {
        #[edition = "1.19"]
        export { Behind, Cat, Front, Look, Mood, Place, Plan, Portrait, Says } from "examples/readme/stage.slint";
    }
}

use convert::News;
use film::Film;
use note::Note;
use pinned::Pixels;
use pretend::{Paper, made, newest_view, pass, pictures_come, snap_is, words};
use reminders::Wish;
use shelf::Load;
use slint::platform::{Key, WindowEvent};
use slint::{Model, ModelRc, PhysicalSize, Rgb8Pixel, SharedString, VecModel};
use stage::{Place, Says};
use tadock_core::Moment;
use tadock_core::pinned::Pen;

/// Makes one picture, in light or in dark.
type Scene = fn(bool);

/// Without any loss, or the mouse and the shadows leave traces.
const CLIP: [&str; 8] = ["-c:v", "libwebp_anim", "-lossless", "1", "-compression_level", "6", "-loop", "0"];
/// Where the mouse is when it has nothing to do.
const WAITING: (f32, f32) = (620.0, 372.0);
const LUNCH: [(&str, &str); 3] =
    [("Ana", "Team lunch bukas 12nn sa Ayala ha"), ("Leo", "Go ako diyan!"), ("", "Sige, noted")];

fn names(names: &[&str]) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from_iter(names.iter().map(|name| (*name).into())))
}

/// Messages in the chat. The ones without a name are the user's own.
fn chat(messages: &[(&str, &str)]) -> ModelRc<Says> {
    let says =
        |&(who, text): &(&str, &str)| Says { who: who.into(), text: text.into(), mine: who.is_empty() };
    ModelRc::new(VecModel::from_iter(messages.iter().map(says)))
}

/// The desktop all the clips happen on.
fn desktop(place: Place, dark: bool, clipboard: &'static str) -> Film {
    let film = Film::new((720.0, 432.0), 1.25, dark, clipboard);
    film.behind.set_place(place);
    film.mouse_is_at(WAITING.0, WAITING.1);
    film
}

impl Film {
    /// Opens it with a click, and picks one of the tools at the bottom.
    fn open(&self, tool: Option<usize>) {
        self.go((self.w / 2.0, 20.0), 640);
        self.roll(160);
        self.click();
        self.roll(480);
        if let Some(tool) = tool {
            let y = self.ui.get_canvas_h() - 90.0;
            self.go(self.on_panel(50.0 + 81.0 * tool as f32, y), 480);
            self.click();
            self.roll(560);
        }
    }

    /// Pulls the first file of the folder up to the cat, and lets go on one of the three places.
    fn pull_up(&self, name: &str, zone: usize) {
        self.go((164.0, 246.0), 640);
        self.press(true);
        self.behind.set_lit(0);
        self.roll(240);
        self.front.set_file(name.into());
        self.load.replace(Some(Load::Files(vec![name.into()])));
        self.go((330.0 + 30.0 * zone as f32, 52.0), 960);
        self.roll(240);
        self.go(self.on_panel(66.0 + 127.0 * zone as f32, 118.0), 440);
        self.roll(480);
        self.let_go();
    }

    /// Finishes the reminder that was just typed.
    fn tick(&self, line: &str) {
        let list = self.ui.global::<Reminders>();
        let first = line.split(' ').next().unwrap_or_default().to_lowercase();
        let is_it = |item: &Item| item.name.to_lowercase().starts_with(&first) && !item.done;
        let item = list.get_items().iter().find(is_it).expect("it was just added");
        list.invoke_tick(item.id);
    }

    /// Puts a snap with these lines on the shelf.
    fn keep_snap(&self, lines: &[&str]) {
        self.desk.snap(&words(lines));
        self.ui.global::<Snap>().invoke_keep();
        pass(700);
        self.ui.invoke_card_over();
        pass(1000);
    }

    /// The mouse goes back to where it started, and the cat goes back to sleep.
    fn end(&self) {
        self.go(WAITING, 640);
        match self.ui.get_mode() {
            Mode::Nap | Mode::Rest => {}
            Mode::Said | Mode::Made => self.ui.invoke_card_over(),
            _ => self.ui.invoke_fold(),
        }
        self.roll(1400);
        self.cut();
    }
}

// The clips

/// A message in a chat becomes a reminder.
fn snap(dark: bool) {
    let film = desktop(Place::Chat, dark, "");
    film.behind.set_chat(chat(&LUNCH));
    film.start("snap", &CLIP);
    film.roll(800);
    film.keys(&["Ctrl", "Alt", "W"], || {
        film.ui.set_mode(Mode::Aim);
        film.front.set_cross(true);
        film.frozen.set(Some([0.0; 4]));
    });
    film.go((98.0, 158.0), 640);
    film.draw_box((408.0, 232.0), 880);
    film.ui.global::<Snap>().set_reading(true);
    film.roll(640);
    film.desk.snap(&words(&["Ana", "Team lunch bukas 12nn sa Ayala ha"]));
    film.roll(1200);
    film.go(film.on_panel(324.0, 144.0), 560);
    film.roll(240);
    film.click();
    film.roll(1600);
    film.end();
}

/// An address from a chat stays in sight while it's typed in another app.
fn pin(dark: bool) {
    const PLACE: [f32; 4] = [98.0, 158.0, 330.0, 74.0];
    let film = desktop(Place::Chat, dark, "");
    let messages = chat(&[("Ana", "Room 301, Sample Building, Makati po"), ("Leo", "See you there!")]);
    film.behind.set_chat(messages.clone());
    // The same chat without the mouse and without TaDock, to cut the picture from.
    let screen = desktop(Place::Chat, dark, "");
    screen.behind.set_chat(messages);
    film.start("pin", &CLIP);
    film.roll(600);
    film.keys(&["Ctrl", "Alt", "W"], || {
        film.ui.set_mode(Mode::Aim);
        film.front.set_cross(true);
        film.frozen.set(Some([0.0; 4]));
    });
    film.go((PLACE[0], PLACE[1]), 640);
    film.draw_box((PLACE[0] + PLACE[2], PLACE[1] + PLACE[3]), 800);
    film.ui.global::<Snap>().set_reading(true);
    film.roll(560);
    film.desk.snap(&words(&["Ana", "Room 301, Sample Building, Makati po"]));
    film.roll(880);
    film.go(film.on_panel(42.0, 144.0), 640);
    film.roll(160);
    film.click();
    film.pin(&screen, PLACE, "Room 301");
    film.ui.invoke_card_over();
    film.roll(720);
    film.go((250.0, 172.0), 400);
    film.press(true);
    film.pulls_pin.set(true);
    film.go((470.0, 270.0), 720);
    film.pulls_pin.set(false);
    film.press(false);
    film.roll(320);
    film.behind.set_place(Place::Mail);
    film.behind.set_cursor(true);
    film.go((250.0, 372.0), 480);
    for (i, letter) in "Kita tayo sa Room 301, Sample Building.".chars().enumerate() {
        film.behind.set_typed(format!("{}{letter}", film.behind.get_typed()).into());
        film.roll(if i % 3 == 0 { 80 } else { 40 });
    }
    film.roll(1400);
    film.end();
}

/// A chat about a visit, to cut a pin from.
fn visit(dark: bool, scale: f32) -> Film {
    let screen = Film::new((720.0, 432.0), scale, dark, "");
    screen.behind.set_place(Place::Chat);
    screen
        .behind
        .set_chat(chat(&[("Ana", "Client visit on Monday, 10am"), ("Leo", "Room 204. Bring an ID!")]));
    screen
}
/// Where that is on its screen.
const VISIT: [f32; 4] = [100.0, 160.0, 262.0, 142.0];

/// A pin gets a circle, waits at the side of the screen, and goes on the shelf.
fn pins(dark: bool) {
    let film = desktop(Place::Mail, dark, "");
    film.pin(&visit(dark, 1.25), VISIT, "Client visit");
    film.put_pin(376.0, 214.0);
    film.behind.set_typed("Hi Ana,".into());
    film.mouse_is_at(230.0, 372.0);
    film.start("pins", &CLIP);
    film.roll(600);
    film.go(film.on_pin(1), 640);
    film.roll(160);
    film.click();
    film.change_pin(PinMode::Draw);
    film.roll(240);
    film.circle(Pen::RED, (199.0, 43.0), (27.0, 17.0), 1000);
    film.roll(320);
    film.go(film.on_pin(4), 480);
    film.click();
    film.change_pin(PinMode::Open);
    film.roll(480);
    // Out of the way, but not gone.
    film.go(film.on_pin(2), 440);
    film.roll(160);
    film.click();
    film.change_pin(PinMode::Small);
    film.behind.set_cursor(true);
    film.go((560.0, 400.0), 560);
    for (i, letter) in " see you on".chars().enumerate() {
        film.behind.set_typed(format!("{}{letter}", film.behind.get_typed()).into());
        film.roll(if i % 3 == 0 { 80 } else { 40 });
    }
    film.roll(400);
    film.go((702.0, 274.0), 640);
    film.roll(1000);
    film.click();
    film.change_pin(PinMode::Open);
    film.roll(640);
    film.go((250.0, 372.0), 640);
    for (i, letter) in " Monday at 10!".chars().enumerate() {
        film.behind.set_typed(format!("{}{letter}", film.behind.get_typed()).into());
        film.roll(if i % 3 == 0 { 80 } else { 40 });
    }
    film.roll(480);
    film.go((500.0, 330.0), 560);
    film.front.set_down(true);
    film.pulls_pin.set(true);
    film.roll(160);
    film.go((376.0, 48.0), 960);
    film.roll(720);
    film.feed_pin();
    film.roll(1800);
    film.end();
}

/// Typed today, half in Tagalog. The next day the cat says when it's time.
fn remind(dark: bool) {
    let film = desktop(Place::Chat, dark, "");
    film.behind.set_chat(chat(&[("Leo", "Pa-submit ng report bukas 3pm, salamat!"), ("", "Okay po")]));
    film.start("remind", &CLIP);
    film.roll(600);
    film.open(None);
    film.write("pasa report bukas 3pm");
    film.roll(1000);
    film.key(Key::Return.into());
    film.roll(1400);
    film.go(WAITING, 640);
    film.ui.invoke_fold();
    film.roll(1000);
    // What was planned for today is done by then.
    film.time.set("2026-12-24 17:45".parse::<Moment>().unwrap());
    film.done_with(2);
    film.caption("The next day, 3:00 PM", 1100);
    film.time.set("2026-12-25 15:00".parse::<Moment>().unwrap());
    film.desk.check("While your laptop was off");
    film.roll(1500);
    film.go(film.on_panel(292.0, 52.0 + 162.0 - 30.0), 640);
    film.roll(200);
    film.click();
    film.roll(1500);
    film.end();
}

/// A Word file is pulled up to the cat, and becomes a PDF.
fn convert(dark: bool) {
    let film = desktop(Place::Folder, dark, "");
    film.behind.set_files(names(&["Report.docx", "Budget.xlsx", "Notes.txt"]));
    film.start("convert", &CLIP);
    film.roll(600);
    film.pull_up("Report.docx", 0);
    film.roll(1200);
    film.go(film.on_panel(320.0, 48.0 + 80.0), 560);
    film.roll(240);
    film.click();
    for part in 0..14 {
        film.desk.converted(1, News::Part(part as f32 / 13.0));
        film.roll(80);
    }
    film.desk.converted(1, made("Report.pdf", 1));
    film.behind.set_files(names(&["Report.docx", "Report.pdf", "Budget.xlsx", "Notes.txt"]));
    film.behind.set_lit(1);
    film.roll(1800);
    film.end();
}

/// Text that is used again and again: find it, click it, paste it.
fn snippets(dark: bool) {
    let film = desktop(Place::Mail, dark, "");
    for (name, text) in [
        ("Office address", "2F Sample Building, 123 Rizal St, Makati City 1200"),
        ("Follow up", "Hi, just following up on this. Thank you!"),
        ("Company TIN", "000-123-456-000"),
        ("Out of office", "Hi! I'm away until Monday, Dec 28."),
        ("Sign-off", "Best regards,\nPau"),
        ("Zoom room", "https://example.com/j/123456789"),
        ("Email", "pau@example.com"),
    ] {
        let page = film.ui.global::<Snippets>();
        page.invoke_add();
        page.set_name(name.into());
        page.set_text(text.into());
        page.invoke_save();
    }
    film.ui.invoke_fold();
    pass(4000);
    film.behind.set_typed("Hi Ana, here’s our room: ".into());
    film.behind.set_cursor(true);
    film.start("snippets", &CLIP);
    film.roll(600);
    film.open(Some(2));
    film.write("zo");
    film.roll(480);
    film.go(film.on_panel(120.0, 48.0 + 62.0 + 20.0), 480);
    film.roll(160);
    film.click();
    film.roll(1000);
    film.go(WAITING, 640);
    film.keys(&["Ctrl", "V"], || {
        film.behind.set_typed("Hi Ana, here’s our room: https://example.com/j/123456789".into());
    });
    film.end();
}

/// SHOUTING becomes a normal sentence.
fn case(dark: bool) {
    const LOUD: &str = "MINUTES OF THE SALES MEETING";
    let film = desktop(Place::Mail, dark, LOUD);
    film.behind.set_typed(LOUD.into());
    film.behind.set_marked(true);
    film.start("case", &CLIP);
    film.roll(600);
    film.keys(&["Ctrl", "C"], || {});
    film.open(Some(3));
    film.roll(400);
    let cases = film.ui.get_canvas_h() - 56.0 - 67.0 - 28.0;
    film.go(film.on_panel(172.0, cases), 480);
    film.roll(160);
    film.click();
    film.roll(720);
    film.go(film.on_panel(372.0, cases), 400);
    film.click();
    film.roll(1000);
    film.go(WAITING, 640);
    film.keys(&["Ctrl", "V"], || {
        film.behind.set_marked(false);
        film.behind.set_cursor(true);
        film.behind.set_typed("Minutes of the sales meeting".into());
    });
    film.end();
}

/// A file waits on the shelf until another app needs it.
fn shelf(dark: bool) {
    let film = desktop(Place::Folder, dark, "");
    film.behind.set_files(names(&["Report.docx", "Budget.xlsx", "Notes.txt"]));
    film.start("shelf", &CLIP);
    film.roll(600);
    film.pull_up("Report.docx", 2);
    film.roll(1200);
    film.go(WAITING, 640);
    film.ui.invoke_card_over();
    film.roll(720);
    film.behind.set_place(Place::Mail);
    film.behind.set_typed("Hi Ana, here’s the report.".into());
    film.behind.set_cursor(true);
    film.roll(640);
    film.open(Some(4));
    film.go(film.on_panel(110.0, 48.0 + 62.0 + 20.0), 440);
    film.roll(160);
    film.click();
    film.roll(1000);
    film.go(WAITING, 640);
    film.keys(&["Ctrl", "V"], || film.behind.set_attached("Report.docx".into()));
    film.end();
}

/// The interview is at 4 PM now. The paw shows that, and TaDock says what to press in the calendar.
fn calendar(dark: bool) {
    let film = desktop(Place::Nothing, dark, "");
    film.done_with(2);
    film.ui.global::<Settings>().set_calendars(true);
    film.ui.global::<Settings>().invoke_set_calendar(1);
    // It's in there already, for 2 PM.
    let (list, ask) = (film.ui.global::<Reminders>(), film.ui.global::<Ask>());
    film.ui.invoke_open();
    pass(700);
    list.set_typed("interview monday 2pm".into());
    list.invoke_pick();
    film.ui.global::<Picker>().invoke_use_calendar();
    pass(700);
    ask.invoke_next();
    film.ui.invoke_card_over();
    pass(6000);
    film.start("calendar", &CLIP);
    film.roll(600);
    film.open(None);
    film.go(film.on_panel(364.0, 48.0 + 62.0 + 28.0), 480);
    film.roll(120);
    film.click();
    film.roll(560);
    film.write("mon 4pm");
    film.roll(400);
    film.key(Key::Return.into());
    film.roll(1900);
    let answer = |film: &Film| {
        film.go(film.on_panel(film.ui.get_goal_w() - 97.0, 56.0), 640);
        film.roll(120);
        film.click();
    };
    film.go(film.on_panel(290.0, 52.0 + film.ui.get_goal_h() - 30.0), 560);
    film.roll(240);
    film.click();
    film.roll(320);
    film.behind.set_place(Place::Form);
    film.roll(1100);
    film.go((606.0, 121.0), 720);
    film.roll(200);
    film.click();
    film.behind.set_place(Place::Day);
    film.roll(400);
    answer(&film);
    film.roll(1200);
    film.go((190.0, 206.0), 720);
    film.roll(120);
    film.click();
    film.behind.set_asks(true);
    film.roll(480);
    film.go((330.0 + 236.0 - 104.0 + 42.0, 216.0), 560);
    film.roll(160);
    film.click();
    film.behind.set_asks(false);
    film.behind.set_gone(true);
    film.roll(320);
    answer(&film);
    film.roll(1700);
    film.go(WAITING, 640);
    film.ui.invoke_card_over();
    film.roll(1000);
    film.cut();
}

// The single pictures

/// Only TaDock, on a desktop with nothing else on it.
fn alone(height: f32, dark: bool) -> Film {
    alone_on(520.0, height, dark)
}

fn alone_on(width: f32, height: f32, dark: bool) -> Film {
    let film = Film::new((width, height), 2.0, dark, "");
    film.ui.invoke_open();
    pass(700);
    film
}

fn list(dark: bool) {
    let film = alone(480.0, dark);
    for line in ["pasa report bukas 3pm", "timesheet every friday 5pm", "dentist jan 5 9am"] {
        film.write(line);
        film.key(Key::Return.into());
    }
    pass(4000);
    film.still("list");
}

fn time(dark: bool) {
    let film = alone(480.0, dark);
    film.write("pasa report bukas 3pm");
    film.key(Key::Return.into());
    pass(4000);
    film.draw();
    film.mouse_is_at(film.on_panel(120.0, 0.0).0, 48.0 + 62.0 + 56.0 + 40.0 + 22.0);
    film.click();
    film.key(Key::Tab.into());
    film.write("Ana needs the signed copy, too.");
    film.mouse_is_at(2000.0, 2000.0);
    film.still("time");
}

/// Everything that was finished, by day.
fn finished(dark: bool) {
    let film = alone(480.0, dark);
    let steps = [
        ("2026-12-21 15:00", "reply to HR 3:30pm"),
        ("2026-12-23 09:05", "book the meeting room 10am"),
        ("2026-12-23 16:30", "team update 5pm"),
        ("2026-12-24 10:20", "send the invoice 11am"),
        ("2026-12-24 13:05", "call the supplier 2pm"),
        ("2026-12-24 14:15", "submit form 3pm"),
    ];
    for (when, line) in steps {
        film.time.set(when.parse::<Moment>().unwrap());
        film.ui.invoke_open_list();
        film.write(line);
        film.key(Key::Return.into());
        film.tick(line);
        pass(6000);
    }
    film.ui.global::<History>().invoke_begin();
    film.ui.invoke_open_history();
    film.still("finished");
}

/// The chat about the visit, as the picture of a snap.
fn visit_picture(dark: bool, [x, y, w, h]: [f32; 4]) -> Pixels {
    let screen = visit(dark, 2.0);
    let whole = screen.picture();
    let line = (screen.w * 2.0) as usize;
    let [x, y, w, h] = [x, y, w, h].map(|side| (side * 2.0) as usize);
    let mut part = Pixels::new(w as u32, h as u32);
    for (i, pixel) in part.make_mut_slice().iter_mut().enumerate() {
        let from = 4 * ((y + i / w) * line + x + i % w);
        *pixel = Rgb8Pixel { r: whole[from], g: whole[from + 1], b: whole[from + 2] };
    }
    part
}

/// TaDock alone, with a reminder that was made from a part of that chat, and what it says there.
fn about(height: f32, dark: bool, part: [f32; 4], says: &[&str]) -> Film {
    let film = alone(height, dark);
    film.done_with(2);
    snap_is(Some(visit_picture(dark, part)));
    film.ui.invoke_fold();
    pass(1000);
    film.desk.snap(&words(says));
    film.ui.global::<Snap>().invoke_remind();
    pass(1000);
    film.ui.invoke_card_over();
    pass(1000);
    film
}

/// It's due, and its picture is open.
fn view(dark: bool) {
    let says = ["Ana", "Client visit on Monday, 10am", "Leo", "Room 204. Bring an ID!"];
    let film = about(452.0, dark, VISIT, &says);
    film.time.set("2026-12-28 10:00".parse::<Moment>().unwrap());
    film.desk.check("While your laptop was off");
    pass(700);
    film.ui.global::<Card>().invoke_open();
    pictures_come(&film.desk);
    film.still("view");
}

/// The same one from the list.
fn about_it(dark: bool) {
    let film = about(584.0, dark, [100.0, 160.0, 262.0, 68.0], &["Ana", "Client visit on Monday, 10am"]);
    film.ui.invoke_open();
    pass(700);
    let list = film.ui.global::<Reminders>();
    list.invoke_change(list.get_items().row_data(0).unwrap().id, false);
    pictures_come(&film.desk);
    film.still("about");
}

/// A snap that was kept, opened from the shelf.
fn opened(height: f32, dark: bool) -> Film {
    let film = alone_on(556.0, height, dark);
    snap_is(Some(visit_picture(dark, VISIT)));
    film.ui.invoke_fold();
    pass(1000);
    film.keep_snap(&["Client visit on Monday, 10am", "Room 204. Bring an ID!"]);
    film.ui.global::<Shelf>().invoke_begin();
    film.ui.global::<Shelf>().invoke_open(1);
    pictures_come(&film.desk);
    film
}

fn open(dark: bool) {
    opened(406.0, dark).still("open");
}

fn due(dark: bool) {
    let film = alone(240.0, dark);
    film.done_with(1);
    film.ui.invoke_fold();
    pass(1000);
    film.time.set("2026-12-24 17:30".parse::<Moment>().unwrap());
    film.desk.check("While your laptop was off");
    film.still("due");
}

fn missed(dark: bool) {
    let film = alone(240.0, dark);
    film.write("call the supplier 4pm");
    film.key(Key::Return.into());
    film.ui.invoke_fold();
    pass(1000);
    film.time.set("2026-12-25 08:30".parse::<Moment>().unwrap());
    film.desk.check("While your laptop was off");
    film.still("missed");
}

/// What can become what, before a file was picked.
fn kinds(dark: bool) {
    let film = alone(340.0, dark);
    film.ui.global::<Convert>().invoke_begin();
    film.ui.invoke_open_convert();
    film.still("kinds");
}

fn gif(dark: bool) {
    let film = alone(340.0, dark);
    film.ui.invoke_open_convert();
    film.desk
        .chosen(Wish::Convert, &["Trip 1.jpg", "Trip 2.jpg", "Trip 3.jpg", "Trip 4.jpg"].map(Into::into));
    film.still("gif");
}

/// A link and two files on the shelf, with the mouse on one of them.
fn things(dark: bool) {
    let film = alone(340.0, dark);
    film.ui.invoke_fold();
    let link = Load::Link { address: "https://meet.example.com/abc".into(), name: "Team call".into() };
    film.time.set("2026-12-20 09:30".parse::<Moment>().unwrap());
    film.desk.over(&link);
    film.desk.dropped(&link, 320.0, 50.0);
    pass(6000);
    film.time.set("2026-12-22 09:30".parse::<Moment>().unwrap());
    film.desk.chosen(Wish::Shelf, &["Floor plan.pdf".into()]);
    pass(4000);
    film.ui.invoke_fold();
    pass(1000);
    film.time.set("2026-12-24 14:15".parse::<Moment>().unwrap());
    film.desk.chosen(Wish::Shelf, &["Report.docx".into()]);
    pass(4000);
    film.draw();
    film.mouse_is_at(film.on_panel(90.0, 0.0).0, 48.0 + 62.0 + 64.0);
    film.still("things");
}

/// A pin on an empty desktop, without TaDock.
fn only_a_pin(height: f32, dark: bool) -> Film {
    let film = Film::new((400.0, height), 2.0, dark, "");
    film.aside.set(true);
    film.pin(&visit(dark, 2.0), VISIT, "Client visit");
    film.put_pin(69.0, 66.0);
    film
}

fn crop(dark: bool) {
    let film = only_a_pin(310.0, dark);
    film.crop_pin([0.0, 0.0, 236.0, 68.0]);
    film.change_pin(PinMode::Crop);
    film.mouse_is_at(69.0 + 236.0, 66.0 + 68.0);
    film.still("crop");
}

/// A blue circle, and the colours that the pen can have.
fn colours(dark: bool) {
    let blue = Pen { ink: [37, 99, 235], marker: false };
    let film = only_a_pin(336.0, dark);
    film.put_pin(69.0, 24.0);
    film.change_pin(PinMode::Draw);
    film.circle(blue, (199.0, 43.0), (27.0, 17.0), 1000);
    film.colours(blue);
    film.mouse_is_at(69.0 - 8.0 + 9.0 + 13.0 + 5.0 * 28.0, 24.0 + 142.0 + 42.0 + 22.0);
    film.still("colours");
}

/// Nothing on the desktop but a pinned page, with the mouse on the arrow to the next one.
fn a_page(picture: Pixels, name: &str, (page, pages): (i32, i32), dark: bool) -> Film {
    let film = Film::new((400.0, 284.0), 2.0, dark, "");
    film.aside.set(true);
    let (w, h) = (picture.width() as f32 / 2.0, picture.height() as f32 / 2.0);
    let (x, y) = ((400.0 - w) / 2.0, (284.0 - h - 28.0) / 2.0);
    film.pin_picture(picture, (x.round(), y.round()), name);
    if let Some(pin) = &*film.pin.borrow() {
        pin.ui.set_page(page);
        pin.ui.set_pages(pages);
    }
    film.draw();
    film
}

/// The second page of a plan.
fn page(dark: bool) {
    let plan = stage::Plan::new().unwrap();
    let view = newest_view();
    plan.show().unwrap();
    let mut picture = Pixels::new(600, 392);
    view.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 2.0 });
    view.set_size(PhysicalSize::new(600, 392));
    view.draw_if_needed(|renderer| _ = renderer.render(picture.make_mut_slice(), 600));
    let film = a_page(picture, "Office move", (2, 5), dark);
    film.settle();
    film.mouse_is_at(200.0 + 41.0, 30.0 + 196.0 - 19.0);
    film.still("page");
}

/// A text looks like a note on paper.
fn note(dark: bool) {
    let text =
        "Site visit, Monday 10am\n\nBring:\n  - ID, for the guard\n  - the list of rooms\n  - the camera";
    let note = Note::new(text, newest_view).unwrap();
    let film = a_page(note.draw(0, 2.0), "Site visit", (1, 1), dark);
    film.still("note");
}

/// Small pins at the side, one of them under the mouse.
fn small(dark: bool, paw: bool, name: &str) {
    let film = only_a_pin(150.0, dark);
    film.pin.borrow().as_ref().unwrap().ui.set_paw(paw);
    film.put_pin(0.0, 15.0);
    film.change_pin(PinMode::Small);
    film.settle();
    film.mouse_is_at(382.0, 75.0);
    film.still(name);
}

fn small_cat(dark: bool) {
    small(dark, false, "small-cat");
}

fn small_paw(dark: bool) {
    small(dark, true, "small-paw");
}

/// The page with the sounds, and the part of an own one that plays.
fn sounds(dark: bool) {
    let film = alone(464.0, dark);
    let settings = film.ui.global::<Settings>();
    let line = reminders::PLAYS.to_string() + &pretend::ringtone().to_string();
    film.desk.chosen(Wish::Sound, &["Meow remix.mp3".into(), line.into()]);
    settings.invoke_set_volume(70);
    settings.invoke_pull_part(-1, 0.28);
    settings.invoke_pull_part(1, 0.52);
    film.ui.invoke_open_notices();
    film.still("sounds");
}

/// Its text.
fn text(dark: bool) {
    let film = opened(340.0, dark);
    film.ui.global::<Shelf>().invoke_look(false);
    film.still("text");
}

fn guide(dark: bool) {
    let film = alone(516.0, dark);
    film.ui.invoke_open_tour();
    film.still("guide");
}

fn settings(dark: bool) {
    let film = alone(952.0, dark);
    film.ui.set_screen_h(960.0);
    let settings = film.ui.global::<Settings>();
    settings.invoke_set_cat(Cat::Calico);
    settings.set_cat_name("Mochi".into());
    film.ui.set_mode(Mode::Settings);
    film.still("settings");
}

fn main() {
    slint::platform::set_platform(Box::new(Paper)).unwrap();
    std::fs::create_dir_all("docs/pictures").unwrap();
    let only = std::env::args().nth(1);
    // "calendar" isn't on the page right now, because `Settings.calendars` is off.
    let all: [(&str, Scene); 31] = [
        ("snap", snap),
        ("pin", pin),
        ("pins", pins),
        ("remind", remind),
        ("convert", convert),
        ("snippets", snippets),
        ("case", case),
        ("shelf", shelf),
        ("calendar", calendar),
        ("list", list),
        ("time", time),
        ("finished", finished),
        ("due", due),
        ("view", view),
        ("about", about_it),
        ("missed", missed),
        ("kinds", kinds),
        ("gif", gif),
        ("things", things),
        ("open", open),
        ("text", text),
        ("crop", crop),
        ("colours", colours),
        ("page", page),
        ("note", note),
        ("small-cat", small_cat),
        ("small-paw", small_paw),
        ("sounds", sounds),
        ("guide", guide),
        ("settings", settings),
        ("cats", film::cats),
    ];
    for (name, make) in all {
        if only.as_ref().is_none_or(|only| only == name) {
            make(false);
            make(true);
        }
    }
}
