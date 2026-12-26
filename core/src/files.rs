//! Saves new files next to the old ones, and never on top of something that is already there.

use std::cmp::Ordering;
use std::fs::{self, File};
use std::io::{ErrorKind, Result, Write};
use std::path::{Path, PathBuf};

/// "Report.pdf", then "Report (2).pdf", like Windows does it.
fn names(folder: &Path, name: &str, ending: &str) -> impl Iterator<Item = PathBuf> {
    let dot = if ending.is_empty() { "" } else { "." };
    (1..10_000).map(move |n| {
        let more = if n == 1 { String::new() } else { format!(" ({n})") };
        folder.join(format!("{name}{more}{dot}{ending}"))
    })
}

/// The first one that works. Only a name that is taken is a reason to try the next.
fn first<T>(names: impl Iterator<Item = PathBuf>, make: impl Fn(&Path) -> Result<T>) -> Result<(PathBuf, T)> {
    for path in names {
        match make(&path) {
            Ok(made) => return Ok((path, made)),
            Err(why) if why.kind() == ErrorKind::AlreadyExists => {}
            Err(why) => return Err(why),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

/// Saves a new file. If that name is taken, it gets a number. Gives back where it is.
pub fn save(folder: &Path, name: &str, ending: &str, bytes: &[u8]) -> Result<PathBuf> {
    let (path, file) = start(folder, name, ending)?;
    finish(&path, file, bytes).map(|()| path)
}

/// The same in two steps: first an empty file, so its name is taken, and later what goes in it.
pub fn start(folder: &Path, name: &str, ending: &str) -> Result<(PathBuf, File)> {
    first(names(folder, name, ending), |path| File::create_new(path))
}

pub fn finish(path: &Path, mut file: File, bytes: &[u8]) -> Result<()> {
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if written.is_err() {
        // Half a file is worse than none.
        let _ = fs::remove_file(path);
    }
    written
}

pub fn make_folder(inside: &Path, name: &str) -> Result<PathBuf> {
    first(names(inside, name, ""), |path| fs::create_dir(path)).map(|(path, ())| path)
}

/// Why `tidy` gave nothing back, for the user.
pub fn why_not(name: &str) -> &'static str {
    if name.trim().is_empty() { "It needs a name" } else { "Windows can’t use that name" }
}

fn is_refused(c: char) -> bool {
    c.is_control() || r#"<>:"/\|?*"#.contains(c)
}

/// A file name out of some text. What Windows doesn't take becomes a space here, so words never stick together:
/// "https://github.com/ana" gives "github.com ana", and "Lunch 12:30" gives "Lunch 12.30".
pub fn from_text(text: &str) -> Option<String> {
    let mut name = String::new();
    for word in text.split_whitespace() {
        let link = word.split_once("://").map(|(_, rest)| rest.strip_prefix("www.").unwrap_or(rest));
        let letters: Vec<char> = link.unwrap_or(word).chars().collect();
        let digit = |i: usize| letters.get(i).is_some_and(char::is_ascii_digit);
        name.extend(letters.iter().enumerate().map(|(i, c)| match c {
            ':' if i > 0 && digit(i - 1) && digit(i + 1) => '.',
            c if is_refused(*c) => ' ',
            c => *c,
        }));
        name.push(' ');
    }
    tidy(&name.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Makes a typed name into one that Windows takes. None if nothing is left of it.
pub fn tidy(name: &str) -> Option<String> {
    let kept: String = name.chars().filter(|c| !is_refused(*c)).collect();
    // Windows leaves out dots and spaces at the end, so two names would become the same.
    let kept = kept.trim().trim_end_matches(['.', ' ']);
    let first = kept.split('.').next().unwrap_or("").trim_end().to_uppercase();
    let taken = matches!(first.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (first.len() == 4
            && (first.starts_with("COM") || first.starts_with("LPT"))
            && first.ends_with(char::is_numeric));
    let short: String = kept.chars().take(150).collect();
    (!kept.is_empty() && !taken).then_some(short)
}

/// The order of names in a folder: "Photo 2" comes before "Photo 10".
pub fn in_order(a: &str, b: &str) -> Ordering {
    #[derive(PartialEq, Eq, PartialOrd, Ord)]
    enum Bit {
        Number(u128),
        Letter(char),
    }
    // Takes a whole number off the front, or one letter.
    fn next(text: &str) -> Option<(Bit, &str)> {
        let digits = text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if let Ok(number) = text[..digits].parse() {
            return Some((Bit::Number(number), &text[digits..]));
        }
        let first = text.chars().next()?;
        Some((Bit::Letter(first), &text[first.len_utf8()..]))
    }
    let (low_a, low_b) = (a.to_lowercase(), b.to_lowercase());
    let (mut one, mut two) = (low_a.as_str(), low_b.as_str());
    loop {
        match (next(one), next(two)) {
            (Some((x, rest_x)), Some((y, rest_y))) => {
                if x != y {
                    return x.cmp(&y);
                }
                (one, two) = (rest_x, rest_y);
            }
            (x, y) => return x.is_some().cmp(&y.is_some()).then_with(|| a.cmp(b)),
        }
    }
}

/// One name for a few files: what the start of their names has in common, or else the first name.
pub fn together(names: &[String]) -> String {
    let Some(first) = names.first() else { return String::new() };
    let same = |other: &String| first.chars().zip(other.chars()).take_while(|(a, b)| a == b).count();
    let long = names.iter().map(same).min().unwrap_or(0);
    let shared: String = first.chars().take(long).collect();
    // "Photo 1" and "Photo 12" are "Photo", and "Trip (2)" and "Trip (3)" are "Trip".
    let shared = shared.trim_end_matches(|c: char| c.is_ascii_digit() || " -_.,(#".contains(c));
    if shared.chars().count() < 3 { first.clone() } else { shared.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_a_few_files() {
        let mut names = ["Photo 10", "photo 2", "Photo 1", "IMG_0009", "IMG_10", "Photo", "Ana", "Photo 2b"];
        names.sort_by(|a, b| in_order(a, b));
        assert_eq!(
            names,
            ["Ana", "IMG_0009", "IMG_10", "Photo", "Photo 1", "photo 2", "Photo 2b", "Photo 10"]
        );
        assert_eq!(in_order("a", "a"), Ordering::Equal);
        let one = |names: &[&str]| together(&names.iter().map(|name| name.to_string()).collect::<Vec<_>>());
        assert_eq!(one(&["Photo 1", "Photo 12"]), "Photo");
        assert_eq!(one(&["NFS SCREENSHOT", "NFS SCREENSHOT (2)", "NFS SCREENSHOT (3)"]), "NFS SCREENSHOT");
        assert_eq!(one(&["README - to pdf 1", "README - to pdf 2"]), "README - to pdf");
        assert_eq!(one(&["Beach", "Lunch"]), "Beach");
        assert_eq!(one(&["20261224_1", "20261224_2"]), "20261224_1");
        assert_eq!(one(&["Señor", "Señora"]), "Señor");
    }

    #[test]
    fn never_on_top_of_another() {
        let folder = std::env::temp_dir().join(format!("tadock-files-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let named = |path: PathBuf| path.file_name().unwrap().to_str().unwrap().to_string();
        assert_eq!(named(save(&folder, "Report 1.2", "pdf", b"one").unwrap()), "Report 1.2.pdf");
        assert_eq!(named(save(&folder, "Report 1.2", "pdf", b"two").unwrap()), "Report 1.2 (2).pdf");
        assert_eq!(fs::read(folder.join("Report 1.2.pdf")).unwrap(), b"one");
        assert_eq!(named(make_folder(&folder, "Pages").unwrap()), "Pages");
        assert_eq!(named(make_folder(&folder, "Pages").unwrap()), "Pages (2)");
        assert!(save(&folder.join("nowhere"), "a", "txt", b"").is_err());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn names_windows_takes() {
        assert_eq!(tidy(" Report: final? .. ").as_deref(), Some("Report final"));
        assert_eq!(tidy("Señor 1.2").as_deref(), Some("Señor 1.2"));
        assert_eq!(tidy("console").as_deref(), Some("console"));
        for bad in ["", "  ", "???", "...", "con", "NUL.txt", "Com3"] {
            assert_eq!(tidy(bad), None, "{bad}");
            assert_eq!(from_text(bad), None, "{bad}");
        }
    }

    #[test]
    fn names_out_of_text() {
        for (text, name) in [
            ("https://github.com/btokne-auth", "github.com btokne-auth"),
            ("https://www.example.com/a/b/?q=1&page=2#top", "example.com a b q=1&page=2#top"),
            ("Slides: http://example.com/deck.", "Slides example.com deck"),
            ("Lunch 12:30 PM w/ Ana", "Lunch 12.30 PM w Ana"),
            ("AC/DC or \"both\"?", "AC DC or both"),
            ("Good day!  See   you", "Good day! See you"),
            ("a:b 1:", "a b 1"),
        ] {
            assert_eq!(from_text(text).as_deref(), Some(name), "{text}");
        }
    }
}
