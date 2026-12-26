//! Copy and paste: text, pictures, and files the way Explorer copies them.

use crate::computer::wide;
use crate::pinned::Pixels;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::null;
use std::time::Duration;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};

/// Windows' number for plain text on the clipboard, for a picture, and for files.
pub const TEXT: u32 = 13;
const PICTURE: u32 = 8;
pub const FILES: u32 = 15;
/// More letters than this in one go would make typing slow. It's about 40 pages.
pub const MOST_LETTERS: usize = 100_000;

/// There is more text on the clipboard than TaDock takes.
pub struct TooLong;

/// Only one app can use the clipboard at a time, so wait a moment if another one has it.
fn open(owner: HWND) -> bool {
    (0..10).any(|_| {
        let ok = unsafe { OpenClipboard(owner) } != 0;
        if !ok {
            std::thread::sleep(Duration::from_millis(10));
        }
        ok
    })
}

/// False if another app keeps the clipboard to itself.
pub fn copy(owner: HWND, text: &str) -> bool {
    put(owner, &[(TEXT, letters(&text.replace("\r\n", "\n").replace('\n', "\r\n")))])
}

/// Copies a file or a folder itself, so it can be pasted in a folder, an email or a chat.
pub fn copy_file(owner: HWND, path: &Path) -> bool {
    // Pasting makes a copy, and never moves the original.
    let how = number("Preferred DropEffect");
    put(owner, &[(FILES, file_list(&[path.into()])), (how, 1u32.to_le_bytes().to_vec())])
}

/// Copies a picture, so it can be pasted in a chat or a document.
pub fn copy_picture(owner: HWND, picture: &Pixels) -> bool {
    let (w, h) = (picture.width() as usize, picture.height() as usize);
    let row = (w * 3).next_multiple_of(4);
    // How long this part is, the size, one layer with 24 bits per pixel, and nothing special.
    let head = [40, w as u32, h as u32, 1 | 24 << 16, 0, (row * h) as u32, 0, 0, 0, 0];
    let mut bytes: Vec<u8> = head.iter().flat_map(|n: &u32| n.to_le_bytes()).collect();
    bytes.reserve(row * h);
    // The last row comes first, and blue before red.
    for line in picture.as_bytes().chunks_exact(w * 3).rev() {
        bytes.extend(line.chunks_exact(3).flat_map(|p| [p[2], p[1], p[0]]));
        bytes.resize(bytes.len().next_multiple_of(4), 0);
    }
    put(owner, &[(PICTURE, bytes)])
}

/// The way Windows hands files from one app to another.
pub fn file_list(files: &[PathBuf]) -> Vec<u8> {
    // Where the names start, two numbers for a place that isn't used, and that the letters are 16 bits.
    let mut list: Vec<u8> = [20u32, 0, 0, 0, 1].iter().flat_map(|n| n.to_le_bytes()).collect();
    files.iter().for_each(|path| list.extend(letters(&path.to_string_lossy())));
    list.extend([0, 0]); // no more names
    list
}

/// Text the way Windows wants it, with a zero at the end.
pub fn letters(text: &str) -> Vec<u8> {
    wide(text).iter().flat_map(|letter| letter.to_le_bytes()).collect()
}

/// Windows' number for a kind that only has a name.
pub fn number(name: &str) -> u32 {
    unsafe { RegisterClipboardFormatW(wide(name).as_ptr()) }
}

/// A piece of memory that can be given to another app. None if there's no room.
pub fn block(bytes: &[u8]) -> Option<*mut c_void> {
    unsafe {
        let block = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
        let spot = GlobalLock(block).cast::<u8>();
        if spot.is_null() {
            return None;
        }
        spot.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
        GlobalUnlock(block);
        Some(block)
    }
}

/// True if the first one is on the clipboard.
fn put(owner: HWND, what: &[(u32, Vec<u8>)]) -> bool {
    if !open(owner) {
        return false;
    }
    unsafe {
        EmptyClipboard();
        let copied = what.iter().map(|(kind, bytes)| {
            // Windows owns the block from here.
            block(bytes).is_some_and(|block| !SetClipboardData(*kind, block).is_null())
        });
        let copied = copied.collect::<Vec<bool>>()[0];
        CloseClipboard();
        copied
    }
}

/// Password managers mark what they copy, so other apps leave it alone.
pub fn is_secret() -> bool {
    let marked = |name: &str| unsafe { IsClipboardFormatAvailable(number(name)) };
    marked("ExcludeClipboardContentFromMonitorProcessing") != 0 || marked("Clipboard Viewer Ignore") != 0
}

/// The text that was copied last. Empty if there isn't any.
pub fn paste(owner: HWND) -> Result<String, TooLong> {
    if !open(owner) {
        return Ok(String::new());
    }
    unsafe {
        let block = GetClipboardData(TEXT);
        let start = if block.is_null() { null() } else { GlobalLock(block).cast::<u16>().cast_const() };
        let mut text = Ok(String::new());
        if !start.is_null() {
            let room = GlobalSize(block) / 2;
            let letters = std::slice::from_raw_parts(start, room.min(MOST_LETTERS + 1));
            text = match letters.iter().position(|letter| *letter == 0) {
                None if room > MOST_LETTERS => Err(TooLong),
                end => Ok(String::from_utf16_lossy(&letters[..end.unwrap_or(room)]).replace("\r\n", "\n")),
            };
            GlobalUnlock(block);
        }
        CloseClipboard();
        text
    }
}
