//! Reads every box in snaps.md the way a screenshot is read, and compares the answer.

use tadock_core::snap::{Piece, find};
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
