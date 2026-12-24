//! Draws every screen to picture files, so the design can be checked without Windows.
//! Run it with: cargo run --example pictures
//! The pictures are saved in the folder "pictures". The clock in them says Dec 24, 2026, 2:15 PM.

slint::include_modules!();

#[path = "../src/reminders.rs"]
#[allow(dead_code)]
mod reminders;

use slint::platform::software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType};
use slint::platform::{Key, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{LogicalPosition, PhysicalSize, PlatformError};
use std::{cell::Cell, rc::Rc, time::Duration};
use tadock_core::snap::Piece;
use tadock_core::store::{Draft, Store};
use tadock_core::{Moment, read};

thread_local!(static CLOCK: Cell<u64> = const { Cell::new(0) });

struct Paper(Rc<MinimalSoftwareWindow>);
impl Platform for Paper {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.0.clone())
    }
    // The clock only moves when we say so, which lets us stop halfway through an animation.
    fn duration_since_start(&self) -> Duration {
        Duration::from_millis(CLOCK.get())
    }
}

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
    fn copy(&self, text: &str) {
        println!("(copied) {text}");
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
}

fn pass(ms: u64) {
    for _ in 0..ms.div_ceil(16) {
        CLOCK.set(CLOCK.get() + 16);
        slint::platform::update_timers_and_animations();
    }
}

fn main() {
    let view = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Paper(view.clone()))).unwrap();
    let ui = TaDock::new().unwrap();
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
    let desk = reminders::Desk::new(&ui, store, Box::new(Pretend(time.clone())));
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
        let back = if ui.global::<Look>().get_dark() { [29, 42, 49] } else { [201, 214, 218] };
        save(&format!("{:02} {name}", count.replace(count.get() + 1)), &page, w, h, back);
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
    snap("due, with a whole email");
    ui.global::<Look>().set_dark(false);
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

/// Saves a plain BMP picture on top of a wallpaper colour.
fn save(name: &str, page: &[PremultipliedRgbaColor], w: u32, h: u32, back: [u8; 3]) {
    let row = (w * 3).div_ceil(4) * 4;
    let mut out = Vec::from(*b"BM");
    for n in [54 + row * h, 0, 54, 40, w, h, 1 | 24 << 16, 0, row * h, 2835, 2835, 0, 0] {
        out.extend(n.to_le_bytes());
    }
    for y in (0..h).rev() {
        let start = out.len();
        for p in &page[(y * w) as usize..((y + 1) * w) as usize] {
            let mix = |c: u8, b: u8| c + (b as u32 * (255 - p.alpha as u32) / 255) as u8;
            out.extend([mix(p.blue, back[2]), mix(p.green, back[1]), mix(p.red, back[0])]);
        }
        out.resize(start + row as usize, 0);
    }
    std::fs::write(format!("pictures/{name}.bmp"), out).unwrap();
}
