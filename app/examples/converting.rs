//! Converts a few files with TaDock itself, and says how it went. Turning PDF pages into pictures, and
//! reading photos and scanned pages, needs a real Windows, so GitHub runs this after every build:
//! cargo run --release --example converting
//! It also tries sound files of every kind, as if a user picked them for a reminder.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

/// A file from `core/tests/files`, and what to make of it.
const FILES: [(&str, &str); 12] = [
    ("certificate.docx", "txt"),
    ("certificate.docx.md", "pdf"),
    ("budget.xlsx", "md"),
    ("minutes.pdf", "txt"),
    ("minutes.pdf", "png"),
    ("scanned.pdf", "txt"),
    ("notice.jpg", "txt"),
    ("notice.jpg", "png"), // it was taken with the phone on its side, so 560 x 360 is right
    ("notice.jpg", "gif"),
    ("notice.jpg", "pdf"),
    ("moving.gif", "png"),
    ("certificate.docx", "pdf"), // needs Word, which GitHub doesn't have
];

/// The first four are in `app/examples/sounds`. The last ones come with Windows, or can't be played.
const SOUNDS: [&str; 6] = [
    "app/examples/sounds/chime.mp3",
    "app/examples/sounds/chime.m4a",
    "app/examples/sounds/chime.wma",
    "app/examples/sounds/chime.flac",
    r"C:\Windows\Media\Alarm01.wav",
    "core/tests/files/budget.xlsx",
];

/// Shows up on the page of the build, so it's easy to look at.
fn report(line: &str) {
    println!("{line}");
    if let Some(page) = std::env::var_os("GITHUB_STEP_SUMMARY") {
        let file = fs::OpenOptions::new().append(true).create(true).open(page);
        let _ = file.and_then(|mut file| writeln!(file, "{line}\n"));
    }
}

/// The last thing TaDock says about it, like "made 1 beside C:\minutes.pdf".
fn convert(app: &Path, file: &Path, to: &str) -> std::io::Result<String> {
    let mut command = Command::new(app);
    command.arg("--convert").arg(file).arg(to).stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut helper = command.spawn()?;
    let open = helper.stdin.take(); // it stops when this closes
    let answer = helper.wait_with_output()?;
    drop(open);
    Ok(String::from_utf8_lossy(&answer.stdout).trim().lines().last().unwrap_or("nothing").into())
}

/// What is in the new file, in a few words.
fn look(path: &Path) -> String {
    let bytes = fs::read(path).unwrap_or_default();
    let ending = path.extension().unwrap_or_default().to_string_lossy().into_owned();
    match ending.as_str() {
        "png" if bytes.len() > 24 => {
            let number = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap());
            format!("a picture of {} x {}", number(16), number(20))
        }
        "txt" | "md" => {
            let text = String::from_utf8_lossy(&bytes);
            let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
            format!("\"{}\"", lines.join(" / ").chars().take(260).collect::<String>())
        }
        _ => format!("{} KB", bytes.len() / 1024),
    }
}

fn main() {
    if !cfg!(windows) {
        return println!("This needs Windows.");
    }
    // target/release/examples/converting.exe, and TaDock.exe is one folder up.
    let me = std::env::current_exe().unwrap();
    let app = me.ancestors().nth(2).unwrap().join("TaDock.exe");
    let (from, work) = (Path::new("core/tests/files"), app.with_file_name("converting"));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).unwrap();
    for (name, to) in FILES {
        let file = work.join(name);
        fs::copy(from.join(name), &file).unwrap();
        let start = Instant::now();
        let said = convert(&app, &file, to).unwrap_or_else(|why| why.to_string());
        let took = start.elapsed().as_millis();
        let made = said.strip_prefix("made ").and_then(|rest| rest.splitn(3, ' ').nth(2)).map(Path::new);
        let more = match made {
            Some(folder) if folder.is_dir() => {
                let mut pages: Vec<_> =
                    fs::read_dir(folder).unwrap().flatten().map(|page| page.path()).collect();
                pages.sort();
                format!(
                    "{} pages, the first is {}",
                    pages.len(),
                    pages.first().map_or("missing".into(), |p| look(p))
                )
            }
            Some(path) => look(path),
            None => said,
        };
        report(&format!("{name} to {to} ({took} ms): {more}"));
    }

    // TaDock keeps its own copy of a sound, always as a WAV file. This one goes somewhere else, so it never
    // replaces the one that a user picked.
    let copy = work.join(r"TaDock\sound.wav");
    for file in SOUNDS {
        // All of it, or the part from here to there. In thousandths of a second, like TaDock says it.
        let hear = |part: &[&str]| {
            let _ = fs::remove_file(&copy);
            let mut command = Command::new(&app);
            let out =
                command.args(["--choose", "sound", file]).args(part).env("LOCALAPPDATA", &work).output();
            let plays = out.is_ok_and(|out| String::from_utf8_lossy(&out.stdout).lines().count() == 2);
            let wav = fs::read(&copy).ok().filter(|wav| plays && wav.len() > 44)?;
            let four = |at: usize| u32::from_le_bytes(wav[at..at + 4].try_into().unwrap()) as f32;
            let data = wav[44..].as_chunks::<2>().0;
            let loudest = data.iter().map(|b| i16::from_le_bytes(*b).unsigned_abs()).max().unwrap_or(0);
            Some(((wav.len() - 44) as f32 / four(28), four(24), loudest))
        };
        let start = Instant::now();
        let all = hear(&[]);
        let took = start.elapsed().as_millis();
        let more = match (all, hear(&["200", "700"])) {
            (Some((long, rate, loudest)), Some((part, ..))) => {
                format!("{long:.2} s, {rate} Hz, {loudest} at its loudest. Half a second of it: {part:.2} s")
            }
            (Some(_), None) => "it plays, but no part of it can be picked".into(),
            _ => "can't be played".into(),
        };
        report(&format!("{file} as a sound ({took} ms): {more}"));
    }
    // The file behind Windows' own sound, which TaDock needs to play it quieter.
    let path = r"HKCU\AppEvents\Schemes\Apps\.Default\Notification.Reminder\.Current";
    let out = Command::new("reg").args(["query", path, "/ve"]).output();
    let said = out.map(|out| String::from_utf8_lossy(&out.stdout).trim().replace(['\r', '\n'], " "));
    report(&format!("Windows' own sound for reminders: {}", said.unwrap_or_default()));
}
