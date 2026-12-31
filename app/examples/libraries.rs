//! Lists the libraries inside TaDock.exe, with their licences. Most of those ask for it when the app is given
//! to others. Run it again when a library was added or updated: cargo run --example libraries
//! The list is saved as docs/libraries.md.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

/// Only what ends up in the app on Windows, not what helps to build or test it.
const TREE: [&str; 11] = [
    "tree",
    "--package=tadock",
    "--edges=normal,no-proc-macro",
    "--target=x86_64-pc-windows-msvc",
    "--prefix=none",
    "--locked",
    "--offline",
    "--no-dedupe",
    "--color=never",
    "--format",
    "{p}|{l}|{r}",
];

const TOP: &str = "# The libraries inside TaDock

`TaDock.exe` has these libraries in it. Thank you to everyone who made them.

They come with licences that ask for their text to go along with the app, so all of it is below. The list is
made by `cargo run --example libraries`. Three more things are inside: [SQLite](https://sqlite.org), which is in
the public domain, the font [Geist](https://vercel.com/font), with its licence in `app/fonts`, and the names of
the time zones from the [Unicode CLDR](https://cldr.unicode.org), with the same Unicode licence as the icu
libraries.

| Library | Version | Licence |
|---|---|---|
";

/// For the few that name this licence, but don't bring its text along.
const MIT: &str = "Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
associated documentation files (the \"Software\"), to deal in the Software without restriction, including
without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies
of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL
THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF
CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.";

fn main() {
    let cargo = env::var("CARGO").unwrap_or("cargo".into());
    let out = Command::new(cargo).args(TREE).output().expect("cargo tree doesn't work here");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let tree = String::from_utf8(out.stdout).unwrap();
    let mut lines: Vec<&str> = tree.lines().filter(|line| !line.starts_with("tadock")).collect();
    lines.sort();
    lines.dedup();

    let mut list = TOP.to_string();
    // The same text is only in there once, with everyone who uses it.
    let mut texts: BTreeMap<String, (Vec<String>, String)> = BTreeMap::new();
    let mut add = |name: String, text: String| {
        let same = text.split_whitespace().collect::<Vec<_>>().join(" ");
        texts.entry(same).or_insert((vec![], text)).0.push(name);
    };
    add("Rust's own library".into(), format!("Copyright (c) The Rust Project Contributors\n\n{MIT}"));
    for line in lines {
        let [package, licence, home] = line.split('|').collect::<Vec<_>>()[..] else { panic!("{line}") };
        let (name, version) = package.split_once(" v").expect("a version");
        let (name, version) = (name.trim(), version.trim());
        let name_there = if home.is_empty() { name.to_string() } else { format!("[{name}]({home})") };
        let licence = licence.replace("LicenseRef-", "").replace('/', " OR ");
        list += &format!("| {name_there} | {version} | {licence} |\n");
        add(name.into(), text_of(&folder(name, version)));
    }
    let mut texts: Vec<(Vec<String>, String)> = texts.into_values().collect();
    // Two versions of the same library only need its name once.
    texts.iter_mut().for_each(|(names, _)| names.dedup());
    texts.sort_by_key(|(names, _)| (usize::MAX - names.len(), names[0].clone()));
    list += "\n## Their licences\n";
    for (names, text) in &texts {
        list += &format!("\n**{}**\n\n```text\n{}\n```\n", names.join(", "), text.trim());
    }
    fs::write("docs/libraries.md", &list).unwrap();
    println!("{} licences, {} KB", texts.len(), list.len() / 1024);
}

/// Where cargo keeps the library.
fn folder(name: &str, version: &str) -> PathBuf {
    let home = env::var_os("CARGO_HOME").map(PathBuf::from);
    let home = home.or_else(|| Some(env::home_dir()?.join(".cargo"))).expect("cargo's own folder");
    let places = fs::read_dir(home.join("registry/src")).unwrap().flatten().map(|place| place.path());
    let mut found = places.map(|place| place.join(format!("{name}-{version}"))).filter(|path| path.is_dir());
    found.next().unwrap_or_else(|| panic!("{name} {version} isn't here"))
}

/// The licence that TaDock uses it under. If there's a choice, that's the short MIT one.
fn text_of(folder: &Path) -> String {
    let royalty_free = folder.join("LICENSES/LicenseRef-Slint-Royalty-free-2.0.md");
    if let Ok(text) = fs::read_to_string(royalty_free) {
        return text;
    }
    let files = fs::read_dir(folder).unwrap().flatten().map(|file| file.path()).filter(|path| path.is_file());
    let low = |path: &PathBuf| path.file_name().unwrap().to_string_lossy().to_lowercase();
    let mut files: Vec<PathBuf> =
        files.filter(|path| ["licen", "copying"].iter().any(|start| low(path).starts_with(start))).collect();
    files.sort_by_key(|path| (!low(path).contains("mit"), low(path).contains("apache"), low(path)));
    if let Some(file) = files.first() {
        return fs::read_to_string(file).unwrap().replace("\r\n", "\n");
    }
    // Then its makers are only named in here.
    let about = fs::read_to_string(folder.join("Cargo.toml")).unwrap();
    let after = about.split_once("authors = [").map_or("", |(_, rest)| rest);
    let names: Vec<&str> = after[..after.find(']').unwrap_or(0)].split('"').skip(1).step_by(2).collect();
    let name = folder.file_name().unwrap().to_string_lossy();
    let who = if names.is_empty() { format!("the makers of {name}") } else { names.join(", ") };
    format!("Copyright (c) {who}\n\n{MIT}")
}
