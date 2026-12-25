//! Shortcuts that work from any app, like "Ctrl + Alt + Q".

use std::fmt::{Display, Formatter};

/// The keys of one shortcut. `code` is the number that Windows has for the last one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    pub code: u16,
}

/// Keys that are not letters, numbers or F1 to F24. The signs are where they sit on a US keyboard.
const NAMES: [(u16, &str); 26] = [
    (0x20, "Space"),
    (0x21, "Page Up"),
    (0x22, "Page Down"),
    (0x23, "End"),
    (0x24, "Home"),
    (0x25, "Left"),
    (0x26, "Up"),
    (0x27, "Right"),
    (0x28, "Down"),
    (0x2D, "Insert"),
    (0x2E, "Delete"),
    (0x6A, "Num *"),
    (0x6B, "Num +"),
    (0x6D, "Num -"),
    (0x6F, "Num /"),
    (0xBA, ";"),
    (0xBB, "="),
    (0xBC, ","),
    (0xBD, "-"),
    (0xBE, "."),
    (0xBF, "/"),
    (0xC0, "`"),
    (0xDB, "["),
    (0xDC, "\\"),
    (0xDD, "]"),
    (0xDE, "'"),
];

fn name(code: u16) -> Option<String> {
    Some(match code {
        0x30..=0x39 | 0x41..=0x5A => char::from(code as u8).to_string(),
        0x60..=0x69 => format!("Num {}", code - 0x60),
        0x70..=0x87 => format!("F{}", code - 0x6F),
        _ => NAMES.iter().find(|(other, _)| *other == code)?.1.into(),
    })
}

impl Keys {
    /// Reads what `to_string` wrote.
    pub fn read(text: &str) -> Option<Keys> {
        let mut keys = Keys::default();
        let mut rest = text;
        loop {
            let (first, more) = rest.split_once(" + ").unwrap_or((rest, ""));
            match first {
                "Ctrl" => keys.ctrl = true,
                "Alt" => keys.alt = true,
                "Shift" => keys.shift = true,
                "Win" => keys.win = true,
                _ => {
                    keys.code = (0x20..=0xDE).find(|code| name(*code).as_deref() == Some(rest))?;
                    return Some(keys);
                }
            }
            rest = more;
        }
    }

    /// Why this can't be a shortcut, in words for the user. It would stop working in every other app, so
    /// it has to be something that nobody presses by accident.
    pub fn trouble(&self) -> Option<&'static str> {
        let held = [self.ctrl, self.alt, self.shift].into_iter().filter(|held| *held).count();
        let f_key = (0x70..=0x87).contains(&self.code);
        if name(self.code).is_none() {
            Some("Try another key")
        } else if self.code == 0x73 && self.alt && !self.ctrl && !self.win {
            Some("That closes windows")
        } else if self.win || held >= 2 || (f_key && held == 1) {
            None
        } else {
            Some("Hold Ctrl + Alt, too")
        }
    }
}

impl Display for Keys {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        for (held, key) in [(self.win, "Win"), (self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift")]
        {
            if held {
                write!(f, "{key} + ")?;
            }
        }
        f.write_str(&name(self.code).unwrap_or_default())
    }
}
