//! Reads every box in snaps.md the way a screenshot is read, and compares the answer.

use tadock_core::snap::{Found, Piece, find, find_again};
use tadock_core::{Moment, say};

/// Every letter is 8 pixels wide, so more spaces is a wider gap. An empty line is a new bubble, and
/// a line that starts with # has letters that are half as big again.
fn lines(text: &str) -> Vec<Vec<Piece>> {
    let mut lines = Vec::new();
    let mut y = 0.0;
    for row in text.lines() {
        let (row, big) = row.strip_prefix("# ").map_or((row, 1.0), |row| (row, 1.5));
        y += 20.0 * big;
        let letters: Vec<char> = row.chars().collect();
        let mut words = Vec::new();
        let mut at = 0;
        for word in row.split(' ') {
            let size = word.chars().count();
            if size > 0 {
                let (x, w) = (at as f32 * 8.0 * big, size as f32 * 8.0 * big);
                words.push(Piece { text: word.into(), x, y, w, h: 16.0 * big });
            }
            at += size + 1;
        }
        assert!(at >= letters.len());
        if !words.is_empty() {
            lines.push(words);
        }
    }
    lines
}

fn now() -> Moment {
    "2026-12-24 14:15".parse().unwrap()
}

#[test]
fn every_snap() {
    let list = include_str!("snaps.md").replace("\r\n", "\n");
    let (mut boxes, mut wrong) = (0, Vec::new());
    let mut parts = list.split("```\n").skip(1);
    while let (Some(text), Some(rest)) = (parts.next(), parts.next()) {
        let wanted = rest.lines().next().unwrap_or_default().trim();
        let found = find(&lines(text), now());
        let when = match &found.time {
            None => "no time".into(),
            Some(heard) => match (heard.when(), heard.day, heard.passed) {
                (Some(at), ..) => say::full(at, now().day()),
                (_, _, Some(_)) => "gone".into(),
                (_, Some(day), _) => format!("{}, asks", say::full_day(day, now().day())),
                _ => "?".into(),
            },
        };
        let got = format!("{} | {when}", found.name);
        boxes += 1;
        if got != wanted {
            wrong.push(format!("{text}    wanted: {wanted}\n    got:    {got}\n"));
        }
    }
    assert!(boxes > 15, "only {boxes} boxes were read");
    assert!(wrong.is_empty(), "{} of {boxes} snaps are different:\n\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn text_is_joined_only_where_it_wrapped() {
    let text = |picture: &str| find(&lines(picture), now()).text;
    let same = |picture: &str| assert_eq!(text(picture), picture);
    assert_eq!(text("Team lunch bukas 12nn\nsa Ayala ha"), "Team lunch bukas 12nn sa Ayala ha");
    same("Groceries\n- rice and eggs\n- milk");
    same("Name\nPauline Xavier Estira\nCourse\nBSIT");
    same("Paid on time\nBudget 2027");
    assert_eq!(text("Name          Grade\nAna Cruz      1.25"), "Name\tGrade\nAna Cruz\t1.25");
    assert_eq!(
        text("The quick brown fox jumps\nover the lazy dog. Then it\nSleeps for the whole day."),
        "The quick brown fox jumps over the lazy dog. Then it Sleeps for the whole day."
    );
}

/// The text that is kept with a snap has no places anymore, but it still says the same.
#[test]
fn every_snap_is_found_again() {
    let list = include_str!("snaps.md").replace("\r\n", "\n");
    let mut parts = list.split("```\n").skip(1);
    while let (Some(text), Some(_)) = (parts.next(), parts.next()) {
        let first = find(&lines(text), now());
        let again = find_again(&first.text.replace('\t', "   "), now());
        let when = |found: &Found| found.time.as_ref().and_then(|heard| heard.when());
        assert_eq!(when(&first), when(&again), "{}", first.text);
    }
}

/// "Bukas" is the day after the text was new, also when someone reads it days later.
#[test]
fn an_older_text_means_its_own_day() {
    let then = "2026-12-22 10:00".parse().unwrap();
    let when = |text| find_again(text, then).time.and_then(|heard| heard.when()).map(|at| at.to_string());
    assert_eq!(when("Ana\nTeam lunch bukas 12nn\nSige"), Some("2026-12-23 12:00".into()));
    assert_eq!(when("Call Leo in 20 min"), Some("2026-12-22 10:20".into()));
    assert_eq!(when("The code is 1234"), None);
    assert_eq!(when(""), None);
}
