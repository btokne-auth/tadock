//! Types random lines at odd moments. Nothing may crash, and no reminder may land in the past.

use tadock_core::case::Case;
use tadock_core::reading::{bare_time, past_day};
use tadock_core::snap::{Piece, find};
use tadock_core::{Moment, read};

/// A tiny dice, so every run tries the same lines.
struct Dice(u64);
impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides as u64) as usize
    }
}

const WORDS: &str = "a the at by on in for of to sa ng na mga this next every each tuwing kada bawat today tonight \
    tomorrow bukas makalawa mamaya mamayang ngayon ngayong later tom monday friday fri sat sun lunes linggo Linggo \
    weekend week month day days hour oras min minuto araw buwan araw-araw linggo-linggo daily weekly monthly \
    weekdays everyday morning umaga gabi hapon tanghali madaling night noon midnight dec Dec may Mayo feb 29 30 31 \
    12/28 1/2 28/12 2026-12-28 2027 dec-28 28th 31st ika-5 a-kinse kinse katapusan alas ala tres dose una medya y \
    half kalahating isang dalawang 3 12 0 00 24 25 99 3pm 12am 12nn 12mn 3:30 23:59 24:00 0600H 2400H 7:5 3-5pm \
    11-1pm at@ @ - – , . : ; ( ) / # ₱500 1,500 2.5 \" “ ” 😺 ñ é report meeting Ana remind me paalala from now after \
    pagkatapos sharp o'clock end eod susunod darating hanggang x ' ’ 999999999999999999999 32nd 0th 330pm \
    1390pm 3:75pm 24:60 99pm 0:30am wensday febuary june 2027-02-29";

#[test]
fn random_lines() {
    let words: Vec<&str> = WORDS.split_whitespace().collect();
    let moments = [
        "2026-12-24 14:15",
        "2026-12-24 00:00",
        "2026-12-24 23:59",
        "2026-12-31 23:59",
        "2027-01-01 00:00",
        "2028-02-28 12:00",
        "2028-02-29 09:00",
        "2027-02-28 18:01",
        "2026-12-26 08:00",
        "2026-12-27 21:45",
        "2026-01-31 07:00",
        "2026-04-30 17:59",
    ];
    let mut dice = Dice(0x7AD0C);
    for n in 0..120_000 {
        let line: Vec<&str> = (0..dice.roll(9)).map(|_| words[dice.roll(words.len())]).collect();
        let line = line.join(if dice.roll(12) == 0 { "" } else { " " });
        let now: Moment = moments[n % moments.len()].parse().unwrap();
        let heard = read(&line, now);
        assert!(!heard.name.trim().is_empty(), "no name for {line:?}");
        if let Some(at) = heard.when() {
            assert!(at > now, "{line:?} at {now} became {at}");
            assert!(heard.passed.is_none(), "{line:?} is both ahead and gone");
            assert!(heard.no_such.is_none(), "{line:?} is both ahead and impossible");
        }
        let [a, b] = heard.suggest(now);
        assert!(a > now && b > now && a != b, "bad guesses {a} and {b} for {line:?} at {now}");
        past_day(&line, now.day()).inspect(|day| assert!(*day <= now.day(), "{line:?} is not in the past"));
        bare_time(&line, 900);
    }
}

#[test]
fn random_letter_case() {
    let words: Vec<&str> =
        WORDS.split_whitespace().chain(["PDF.", "iPhone", "ß", "ŉ", "a.b@c", "x://Y", "-"]).collect();
    let mut dice = Dice(0xCA5E);
    for _ in 0..20_000 {
        let word = |dice: &mut Dice| match (words[dice.roll(words.len())], dice.roll(4)) {
            (word, 0) => word.to_uppercase(),
            (word, _) => word.to_string(),
        };
        let line: Vec<String> = (0..dice.roll(12)).map(|_| word(&mut dice)).collect();
        let line = line.join([" ", " ", "\n", ""][dice.roll(4)]);
        for case in Case::ALL {
            // Only the case changes. No letter, space or line gets lost.
            assert_eq!(case.of(&line).to_uppercase(), line.to_uppercase(), "{line:?}");
        }
    }
}

#[test]
fn random_pictures() {
    const MORE: &str = "What: Date: Time: Venue: Due due: pala mali lang seen Sent ago last | • · 1. 2) l2nn 3:OO \
        5prn (2:07 Ana Cruz İam ǅ Dec 2S ... () https://x.com/a HELLO WORLD Hi, thanks po";
    let words: Vec<&str> = WORDS.split_whitespace().chain(MORE.split_whitespace()).collect();
    let mut dice = Dice(0x5AA9);
    for n in 0..20_000 {
        let now: Moment =
            ["2026-12-24 14:15", "2027-01-01 00:00", "2028-02-29 23:59"][n % 3].parse().unwrap();
        let mut y = 0.0;
        let mut line = || {
            y += [0.0, 14.0, 20.0, 20.0, 20.0, 45.0][dice.roll(6)];
            let mut x = dice.roll(3) as f32 * 40.0;
            let mut word = || {
                let text = words[dice.roll(words.len())];
                let place = Piece {
                    text: text.into(),
                    x,
                    y,
                    w: text.len() as f32 * 8.0,
                    h: 12.0 + dice.roll(9) as f32,
                };
                x += place.w + [6.0, 8.0, 8.0, 60.0][dice.roll(4)];
                place
            };
            (0..n % 7).map(|_| word()).collect::<Vec<_>>()
        };
        let picture: Vec<Vec<Piece>> = (0..n % 9).map(|_| line()).collect();
        let found = find(&picture, now);
        assert!(!found.name.trim().is_empty() && found.name.chars().count() < 75, "{:?}", found.name);
        if let Some(heard) = &found.time {
            let fine = match (heard.when(), heard.day, heard.passed) {
                (Some(at), _, None) => at > now,
                (None, Some(day), None) => day >= now.day(),
                (None, _, Some(passed)) => passed <= now,
                _ => false,
            };
            assert!(fine, "{heard:?} at {now} from {:?}", found.text);
        }
    }
}

#[test]
fn guesses_follow_the_clock() {
    for (typed, now, first, second) in [
        ("buy groceries", "2026-12-24 14:15", "2026-12-24 18:00", "2026-12-25 09:00"),
        ("buy groceries", "2026-12-24 17:45", "2026-12-24 20:00", "2026-12-25 09:00"),
        ("buy groceries", "2026-12-24 22:00", "2026-12-25 09:00", "2026-12-25 18:00"),
        ("buy groceries bukas", "2026-12-24 22:00", "2026-12-25 09:00", "2026-12-25 18:00"),
        ("lunch today 12pm", "2026-12-24 14:15", "2026-12-24 18:00", "2026-12-25 12:00"),
    ] {
        let now: Moment = now.parse().unwrap();
        let got = read(typed, now).suggest(now).map(|m| m.to_string());
        assert_eq!(got, [first.to_string(), second.to_string()], "{typed} at {now}");
    }
}

#[test]
fn bare_times() {
    let (morning, afternoon) = (9 * 60, 15 * 60);
    for (typed, before, minute) in [
        ("4", afternoon, Some(16 * 60)),
        ("4", morning, Some(4 * 60)),
        ("430", afternoon, Some(16 * 60 + 30)),
        ("4:30p", morning, Some(16 * 60 + 30)),
        ("4:30 PM", morning, Some(16 * 60 + 30)),
        ("12", afternoon, Some(12 * 60)),
        ("12am", afternoon, Some(0)),
        ("1630", morning, Some(16 * 60 + 30)),
        ("0:15", morning, Some(15)),
        ("25", morning, None),
        ("4:75", morning, None),
        ("abc", morning, None),
        ("", morning, None),
    ] {
        assert_eq!(bare_time(typed, before), minute, "{typed}");
    }
}

#[test]
fn past_days() {
    let today = "2026-12-24 00:00".parse::<Moment>().unwrap().day();
    for (typed, day) in [
        ("today", Some("2026-12-24")),
        ("yesterday", Some("2026-12-23")),
        ("Kahapon", Some("2026-12-23")),
        ("monday", Some("2026-12-21")),
        ("biyernes", Some("2026-12-18")),
        ("thursday", Some("2026-12-24")),
        ("dec 21", Some("2026-12-21")),
        ("12/21", Some("2026-12-21")),
        ("dec 30", Some("2025-12-30")),
        ("feb 29", Some("2024-02-29")),
        ("mar 3", Some("2026-03-03")),
        ("monday report", None),
        ("invoice", None),
        ("", None),
    ] {
        let got = past_day(typed, today).map(|d| Moment::new(d, 0).to_string()[..10].to_string());
        assert_eq!(got.as_deref(), day, "{typed}");
    }
}
