// No black console window behind the app.
#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(non_snake_case)]

slint::include_modules!();

#[cfg(windows)]
mod aim;
#[cfg(windows)]
mod clipboard;
#[cfg(windows)]
mod computer;
#[cfg(windows)]
mod drawer;
#[cfg(windows)]
mod full_screen;
#[cfg(windows)]
mod picture;
#[cfg(windows)]
mod pin;
#[cfg(windows)]
mod reader;
#[cfg(windows)]
mod reminders;
#[cfg(windows)]
mod window;

#[cfg(windows)]
fn main() {
    if std::env::args().nth(1).as_deref() == Some(reader::READ) {
        reader::serve();
    } else {
        window::run();
    }
}

#[cfg(not(windows))]
fn main() {
    println!("TaDock runs on Windows. To see its screens here: cargo run --example pictures");
}
