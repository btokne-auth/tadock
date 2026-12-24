//! Copy and paste, text only.

use crate::computer::wide;
use std::ptr::null;
use std::time::Duration;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};

/// Windows' number for plain text on the clipboard.
const TEXT: u32 = 13;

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

pub fn copy(owner: HWND, text: &str) {
    let text = wide(&text.replace("\r\n", "\n").replace('\n', "\r\n"));
    if !open(owner) {
        return;
    }
    unsafe {
        EmptyClipboard();
        let block = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2);
        let spot = GlobalLock(block).cast::<u16>();
        if !spot.is_null() {
            spot.copy_from_nonoverlapping(text.as_ptr(), text.len());
            GlobalUnlock(block);
            SetClipboardData(TEXT, block); // Windows owns the block from here
        }
        CloseClipboard();
    }
}

pub fn paste(owner: HWND) -> Option<String> {
    if !open(owner) {
        return None;
    }
    unsafe {
        let block = GetClipboardData(TEXT);
        let start = if block.is_null() { null() } else { GlobalLock(block).cast::<u16>().cast_const() };
        let text = (!start.is_null()).then(|| {
            let length = (0..).take_while(|i| *start.add(*i) != 0).count();
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(start, length));
            GlobalUnlock(block);
            text.replace("\r\n", "\n")
        });
        CloseClipboard();
        text
    }
}
