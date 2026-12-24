//! Draws a few chats, lets Windows read them the way a snap does, and says how it went.
//! It needs a real Windows, so GitHub runs it after every build:
//! cargo run --release --example reading

#[cfg(windows)]
#[path = "../src/picture.rs"]
#[allow(dead_code)]
mod picture;

#[cfg(windows)]
fn main() {
    chats::read_them();
}

#[cfg(not(windows))]
fn main() {
    println!("This needs the text reader that comes with Windows.");
}

#[cfg(windows)]
mod chats {
    use crate::picture::Picture;
    use std::io::Write;
    use std::process::{Command, Stdio};
    use std::time::Instant;
    use tadock_core::snap::{Piece, find};
    use tadock_core::{Moment, say};
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::*;

    /// Colours are blue, green, red.
    const WHITE: u32 = 0xFFFFFF;
    const BLACK: u32 = 0x1E1C1B;

    /// A message in a bubble, like in a chat.
    struct Chat {
        text: &'static str,
        paper: u32,
        bubble: u32,
        ink: u32,
        /// How high the letters are, in pixels.
        size: i32,
        wanted: &'static str,
    }

    const CHATS: &[Chat] = &[
        Chat {
            text: "Team lunch bukas 12nn sa Ayala ha",
            paper: WHITE,
            bubble: 0xF0F0F0,
            ink: BLACK,
            size: 19,
            wanted: "Team lunch sa Ayala | Fri, Dec 25, 12 PM",
        },
        Chat {
            text: "Meeting tomorrow at 3:00 PM sa Zoom",
            paper: WHITE,
            bubble: 0xE87A0A,
            ink: WHITE,
            size: 15,
            wanted: "Meeting sa Zoom | Fri, Dec 25, 3 PM",
        },
        Chat {
            text: "Hi Pau, pa-submit ng DTR by Friday 5pm. Thank you!",
            paper: 0x211E1C,
            bubble: 0x383330,
            ink: 0xE6E6E6,
            size: 19,
            wanted: "Pa-submit ng DTR | Fri, Dec 25, 5 PM",
        },
        Chat {
            text: "Midterm exam schedule\nDate: January 11, 2027\nTime: 9:00 AM - 12:00 PM",
            paper: WHITE,
            bubble: WHITE,
            ink: BLACK,
            size: 17,
            wanted: "Midterm exam schedule | Mon, Jan 11, 2027, 9 AM",
        },
        Chat {
            text: "Pa-send naman ng updated file, salamat!",
            paper: WHITE,
            bubble: 0xF0F0F0,
            ink: BLACK,
            size: 15,
            wanted: "Pa-send naman ng updated file | no time",
        },
    ];

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    fn draw(chat: &Chat) -> Picture {
        let mut picture = Picture::new(chat.size * 20, chat.size * 7);
        let (w, h) = (picture.w, picture.h);
        unsafe {
            let fill = |area: RECT, colour: u32| {
                let brush = CreateSolidBrush(colour);
                FillRect(picture.dc, &area, brush);
                DeleteObject(brush);
            };
            fill(RECT { left: 0, top: 0, right: w, bottom: h }, chat.paper);
            let side = chat.size;
            fill(RECT { left: side, top: side, right: w - side, bottom: h - side }, chat.bubble);
            let name = wide("Segoe UI");
            let font = CreateFontW(-chat.size, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, name.as_ptr());
            let before = SelectObject(picture.dc, font);
            SetTextColor(picture.dc, chat.ink);
            SetBkMode(picture.dc, TRANSPARENT as i32);
            let mut area = RECT { left: 2 * side, top: side * 3 / 2, right: w - 2 * side, bottom: h - side };
            DrawTextW(picture.dc, wide(chat.text).as_ptr(), -1, &mut area, DT_WORDBREAK | DT_NOPREFIX);
            SelectObject(picture.dc, before);
            DeleteObject(font);
            GdiFlush();
        }
        picture.pixels(); // so the picture is finished before it is read
        picture
    }

    /// Hands the picture to TaDock, like `reader::ask` does.
    fn read(picture: &mut Picture) -> Result<Vec<Vec<Piece>>, String> {
        // target/release/examples/reading.exe, and TaDock.exe is one folder up.
        let me = std::env::current_exe().map_err(|e| e.to_string())?;
        let app = me.ancestors().nth(2).expect("it always runs from a folder").join("TaDock.exe");
        let mut helper = Command::new(app)
            .arg("--read")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut bytes = [picture.w.to_le_bytes(), picture.h.to_le_bytes()].concat();
        picture.pixels().iter().for_each(|pixel| bytes.extend(pixel.bytes()));
        helper.stdin.take().unwrap().write_all(&bytes).map_err(|e| e.to_string())?;
        let answer = helper.wait_with_output().map_err(|e| e.to_string())?;
        if !answer.status.success() {
            return Err(String::from_utf8_lossy(&answer.stderr).trim().to_string());
        }
        let word = |line: &str| {
            let part: Vec<&str> = line.splitn(5, ' ').collect();
            let number = |i: usize| part[i].parse::<f32>().unwrap();
            Piece { text: part[4].into(), x: number(0), y: number(1), w: number(2), h: number(3) }
        };
        let text = String::from_utf8(answer.stdout).unwrap();
        Ok(text.split("\n\n").map(|row| row.lines().map(word).collect()).collect())
    }

    /// Shows up on the page of the build, so it's easy to look at.
    fn report(line: &str) {
        println!("{line}");
        if let Some(page) = std::env::var_os("GITHUB_STEP_SUMMARY") {
            let file = std::fs::OpenOptions::new().append(true).create(true).open(page);
            let _ = file.and_then(|mut file| writeln!(file, "{line}\n"));
        }
    }

    pub fn read_them() {
        let now: Moment = "2026-12-24 14:15".parse().unwrap();
        let mut right = 0;
        for chat in CHATS {
            let start = Instant::now();
            let words = match read(&mut draw(chat)) {
                Ok(words) => words,
                Err(why) => return report(&format!("This Windows can't read pictures: {why}")),
            };
            let took = start.elapsed().as_millis();
            let found = find(&words, now);
            let when = found.time.and_then(|heard| heard.when());
            let when = when.map_or("no time".into(), |at| say::full(at, now.day()));
            let got = format!("{} | {when}", found.name);
            let good = got == chat.wanted;
            right += u32::from(good);
            let mark = if good { "Right" } else { "Different" };
            report(&format!(
                "{mark} ({took} ms): {got}. Windows read: \"{}\"",
                found.text.replace('\n', " / ")
            ));
        }
        report(&format!("Windows read {right} of {} chats right.", CHATS.len()));
    }
}
