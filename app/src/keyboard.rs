//! Typing in TaDock's windows: turns the keys of Windows into keys for Slint.

use slint::SharedString;
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{Key, WindowEvent};
use std::cell::Cell;
use windows_sys::Win32::Foundation::{LPARAM, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    WM_CHAR, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

/// The keys that go to one window.
#[derive(Default)]
pub struct Keyboard {
    first_half: Cell<Option<u16>>,
}

impl Keyboard {
    /// A key or a letter from Windows. False if it means nothing here, so Windows does its usual thing.
    pub fn hear(&self, view: &MinimalSoftwareWindow, message: u32, w: WPARAM, l: LPARAM) -> bool {
        let again = l & (1 << 30) != 0;
        // Shortcuts like Ctrl + C.
        let ctrl = |code: u16| {
            let letter = held(VK_CONTROL) && (b'A' as u16..=b'Z' as u16).contains(&code);
            letter.then(|| (code as u8 as char).to_ascii_lowercase())
        };
        match message {
            WM_KEYDOWN | WM_SYSKEYDOWN => match (key(w as u16), ctrl(w as u16)) {
                (Some(key), _) => press(view, key, again),
                (_, Some(letter)) if !held(VK_MENU) => press(view, letter, again),
                _ => return false,
            },
            WM_KEYUP | WM_SYSKEYUP => match (key(w as u16), ctrl(w as u16)) {
                (Some(key), _) => release(view, key),
                (_, Some(letter)) => release(view, letter),
                _ => return false,
            },
            WM_CHAR => self.typed(view, w as u16, again),
            _ => return false,
        }
        true
    }

    /// One typed letter. Letters outside the basic set (like emoji) arrive in two halves.
    fn typed(&self, view: &MinimalSoftwareWindow, half: u16, again: bool) {
        let halves = match (self.first_half.take(), half) {
            (None, 0xD800..=0xDBFF) => return self.first_half.set(Some(half)),
            (Some(first), 0xDC00..=0xDFFF) => vec![first, half],
            _ => vec![half],
        };
        let Some(Ok(letter)) = char::decode_utf16(halves).next() else { return };
        if letter.is_control() {
            return;
        }
        // Some keyboards type letters with Ctrl + Alt. Those are letters, not shortcuts.
        let both = held(VK_CONTROL) && held(VK_MENU);
        if both {
            release(view, Key::Control);
            release(view, Key::Alt);
        }
        press(view, letter, again);
        release(view, letter);
        if both {
            press(view, Key::Control, false);
            press(view, Key::Alt, false);
        }
    }
}

fn press(view: &MinimalSoftwareWindow, text: impl Into<SharedString>, again: bool) {
    let text = text.into();
    view.dispatch_event(if again {
        WindowEvent::KeyPressRepeated { text }
    } else {
        WindowEvent::KeyPressed { text }
    });
}

fn release(view: &MinimalSoftwareWindow, text: impl Into<SharedString>) {
    view.dispatch_event(WindowEvent::KeyReleased { text: text.into() });
}

/// Ctrl, Alt, Shift and the Windows key, which only do something together with another key.
pub fn is_held_key(code: VIRTUAL_KEY) -> bool {
    matches!(code, VK_CONTROL | VK_MENU | VK_SHIFT | VK_LWIN | VK_RWIN)
}

pub fn held(code: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(code as i32) < 0 }
}

/// Keys that are not letters.
fn key(code: VIRTUAL_KEY) -> Option<Key> {
    Some(match code {
        VK_BACK => Key::Backspace,
        VK_TAB => Key::Tab,
        VK_RETURN => Key::Return,
        VK_DELETE => Key::Delete,
        VK_LEFT => Key::LeftArrow,
        VK_RIGHT => Key::RightArrow,
        VK_UP => Key::UpArrow,
        VK_DOWN => Key::DownArrow,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        VK_PRIOR => Key::PageUp,
        VK_NEXT => Key::PageDown,
        VK_SHIFT => Key::Shift,
        VK_CONTROL => Key::Control,
        VK_MENU => Key::Alt,
        _ => return None,
    })
}
