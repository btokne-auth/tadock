//! Saves new files next to the old ones, and never on top of something that is already there.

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

/// Makes a typed name into one that Windows takes. None if nothing is left of it.
pub fn tidy(name: &str) -> Option<String> {
    let kept: String = name.chars().filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c)).collect();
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

#[cfg(test)]
mod tests {
    use super::*;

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
        }
    }
}
