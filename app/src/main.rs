// No black console window behind the app.
#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(non_snake_case)]

slint::include_modules!();

#[cfg(windows)]
mod aim;
#[cfg(windows)]
mod book;
#[cfg(windows)]
mod calendar;
#[cfg(windows)]
mod clipboard;
#[cfg(windows)]
mod computer;
#[cfg(windows)]
mod convert;
#[cfg(windows)]
mod drag;
#[cfg(windows)]
mod drawer;
#[cfg(windows)]
mod drop;
#[cfg(windows)]
mod full_screen;
#[cfg(windows)]
mod history;
#[cfg(windows)]
mod keyboard;
#[cfg(windows)]
mod note;
#[cfg(windows)]
mod office;
#[cfg(windows)]
mod pages;
#[cfg(windows)]
mod photos;
#[cfg(windows)]
mod picture;
#[cfg(windows)]
mod pin;
#[cfg(windows)]
mod pinned;
#[cfg(windows)]
mod reader;
#[cfg(windows)]
mod reminders;
#[cfg(windows)]
mod rows;
#[cfg(windows)]
mod saving;
#[cfg(windows)]
mod shelf;
#[cfg(windows)]
mod show;
#[cfg(windows)]
mod sound;
#[cfg(windows)]
mod turned;
#[cfg(windows)]
mod viewer;
#[cfg(windows)]
mod window;
#[cfg(windows)]
mod workshop;

#[cfg(windows)]
fn main() {
    // The work that needs a lot of memory is done by a second copy, which closes right after.
    match std::env::args_os().nth(1).unwrap_or_default().to_string_lossy().as_ref() {
        reader::READ => reader::serve(),
        show::SHOW => show::serve(),
        workshop::CONVERT => workshop::serve(),
        workshop::CHOOSE => workshop::serve_choose(),
        workshop::OPEN => workshop::serve_open(),
        workshop::RECYCLE => workshop::serve_recycle(),
        _ => window::run(),
    }
}

#[cfg(not(windows))]
fn main() {
    println!("TaDock runs on Windows. To see its screens here: cargo run --example pictures");
}
