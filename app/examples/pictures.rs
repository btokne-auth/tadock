//! Draws the notch to picture files, so the design can be checked without Windows.
//! Run it with: cargo run --example pictures
//! The pictures are saved in the folder "pictures".

slint::include_modules!();

use slint::platform::software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType};
use slint::platform::{Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{LogicalPosition, PhysicalSize, PlatformError};
use std::{cell::Cell, rc::Rc, time::Duration};

thread_local!(static NOW: Cell<u64> = const { Cell::new(0) });

struct Paper(Rc<MinimalSoftwareWindow>);
impl Platform for Paper {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.0.clone())
    }
    // The clock only moves when we say so, which lets us stop halfway through an animation.
    fn duration_since_start(&self) -> Duration {
        Duration::from_millis(NOW.get())
    }
}

fn pass(ms: u64) {
    for _ in 0..ms.div_ceil(16) {
        NOW.set(NOW.get() + 16);
        slint::platform::update_timers_and_animations();
    }
}

fn main() {
    let view = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Paper(view.clone()))).unwrap();
    let ui = TaDock::new().unwrap();
    ui.show().unwrap();
    std::fs::create_dir_all("pictures").unwrap();
    let scale: f32 = std::env::args().nth(1).and_then(|x| x.parse().ok()).unwrap_or(2.0);
    view.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });

    ui.set_memory("12.3 MB".into());
    ui.set_cpu("0.0%".into());
    ui.set_system("11 24H2, 125%".into());

    let snap = |name: &str, back: [u8; 3]| {
        let (w, h) = ((ui.get_canvas_w() * scale) as u32, (ui.get_canvas_h() * scale) as u32);
        view.set_size(PhysicalSize::new(w, h));
        view.request_redraw();
        let mut page = vec![PremultipliedRgbaColor::default(); (w * h) as usize];
        view.draw_if_needed(|r| {
            r.render(&mut page, w as usize);
        });
        save(name, &page, w, h, back);
    };
    let light = [201, 214, 218];
    let night = [29, 42, 49];

    snap("nap", light);
    view.dispatch_event(WindowEvent::PointerMoved { position: at(&ui, 48.0, 25.0) });
    pass(500);
    snap("rest", light);
    ui.set_menu(true);
    pass(100);
    snap("menu", light);
    ui.set_menu(false);
    ui.invoke_open();
    pass(96);
    snap("opening", light);
    pass(500);
    snap("open", light);
    let (x, y) = (60.0, 48.0 + 32.0);
    view.dispatch_event(WindowEvent::PointerMoved { position: at(&ui, x, y) });
    for key in "pasa report bukas 3pm".chars() {
        view.dispatch_event(WindowEvent::KeyPressed { text: key.into() });
        view.dispatch_event(WindowEvent::KeyReleased { text: key.into() });
    }
    pass(200);
    snap("typing", light);
    let copy = at(&ui, 212.0, 48.0 + 206.0);
    view.dispatch_event(WindowEvent::PointerMoved { position: copy });
    let button = PointerEventButton::Left;
    view.dispatch_event(WindowEvent::PointerPressed { position: copy, button });
    view.dispatch_event(WindowEvent::PointerReleased { position: copy, button });
    pass(200);
    snap("copied", light);
    pass(2000);
    ui.global::<Look>().set_dark(true);
    snap("open-dark", night);
    ui.invoke_fold();
    pass(600);
    snap("nap-dark", night);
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
