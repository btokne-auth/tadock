//! Types random lines at odd moments. Nothing may crash, and no reminder may land in the past.

use tadock_core::reading::{bare_time, past_day};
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
    pagkatapos sharp o'clock end eod susunod darating hanggang x ' ’ 999999999999999999999";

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
        }
        let [a, b] = heard.suggest(now);
        assert!(a > now && b > now && a != b, "bad guesses {a} and {b} for {line:?} at {now}");
        past_day(&line, now.day()).inspect(|day| assert!(*day <= now.day(), "{line:?} is not in the past"));
        bare_time(&line, 900);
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
