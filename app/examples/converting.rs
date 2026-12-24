//! Converts a few files with TaDock itself, and says how it went. Turning PDF pages into pictures, and
//! reading photos and scanned pages, needs a real Windows, so GitHub runs this after every build:
//! cargo run --release --example converting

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
}
