//! Types every row of phrases.md into TaDock and compares the answer.

use tadock_core::{Heard, Moment, read, say};

fn now() -> Moment {
    "2026-12-24 14:15".parse().unwrap()
}

fn when(heard: &Heard) -> String {
    let today = now().day();
    if let Some(what) = &heard.no_such {
        assert_eq!(heard.when(), None);
        return format!("there's no {what}");
    }
    match (heard.when(), heard.passed, heard.day) {
        (Some(at), ..) => say::full(at, today),
        (_, Some(gone), _) => format!("gone {}", say::full(gone, today)),
        (_, _, Some(day)) => format!("asks for {}", say::full_day(day, today)),
        _ => "asks".into(),
    }
}

fn repeats(heard: &Heard) -> String {
    match heard.when() {
        Some(at) if heard.repeat != tadock_core::Repeat::Once => {
            say::repeats(heard.repeat, at.day(), heard.date.unwrap_or(at.day().parts().2))
        }
        _ => String::new(),
    }
}

#[test]
fn every_phrase() {
    let list = include_str!("phrases.md");
    let list = &list[list.find("## Everyday").expect("the phrases start at Everyday")..];
    let (mut rows, mut wrong) = (0, Vec::new());
    for line in
        list.lines().filter(|l| l.starts_with('|') && !l.starts_with("|---") && !l.starts_with("| You type"))
    {
        let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
        let [typed, name, expected, repeat] = cells[..] else { panic!("this row needs 4 cells: {line}") };
        let heard = read(typed, now());
        let got = (heard.name.clone(), when(&heard), repeats(&heard));
        rows += 1;
        if got != (name.to_string(), expected.to_string(), repeat.to_string()) {
            wrong.push(format!(
                "{typed}\n    wanted: {name} | {expected} | {repeat}\n    got:    {} | {} | {}",
                got.0, got.1, got.2
            ));
        }
    }
    assert!(rows > 100, "only {rows} rows were read");
    assert!(wrong.is_empty(), "{} of {rows} phrases are different:\n\n{}\n", wrong.len(), wrong.join("\n"));
}
