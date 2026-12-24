//! Copy and paste, text only.

use crate::computer::wide;
use std::ptr::null;
use std::time::Duration;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};

/// Windows' number for plain text on the clipboard.
const TEXT: u32 = 13;
/// More letters than this in one go would make typing slow. It's about 40 pages.
const MOST: usize = 100_000;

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
    let text = wide(&text.replace("\r\n", "\n").replace('\n', "\r\n"));
    if !open(owner) {
        return false;
    }
    unsafe {
        EmptyClipboard();
        let block = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2);
        let spot = GlobalLock(block).cast::<u16>();
        let mut copied = false;
        if !spot.is_null() {
            spot.copy_from_nonoverlapping(text.as_ptr(), text.len());
            GlobalUnlock(block);
            copied = !SetClipboardData(TEXT, block).is_null(); // Windows owns the block from here
        }
        CloseClipboard();
        copied
    }
}

/// Password managers mark what they copy, so other apps leave it alone.
pub fn is_secret() -> bool {
    let marked =
        |name: &str| unsafe { IsClipboardFormatAvailable(RegisterClipboardFormatW(wide(name).as_ptr())) };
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
            let letters = std::slice::from_raw_parts(start, room.min(MOST + 1));
            text = match letters.iter().position(|letter| *letter == 0) {
                None if room > MOST => Err(TooLong),
                end => Ok(String::from_utf16_lossy(&letters[..end.unwrap_or(room)]).replace("\r\n", "\n")),
            };
            GlobalUnlock(block);
        }
        CloseClipboard();
        text
    }
}
