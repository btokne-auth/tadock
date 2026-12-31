//! Reads a line like "pasa report bukas 3pm" and finds the name, the day, the time and the repeat.
//!
//! English and Taglish. Anything that isn't about time stays in the name, and text in quotes is
//! never read as a time. What it understands is listed in tests/phrases.md, and that list is also
//! the test: add a line there to teach it something new.

use crate::clock::{Day, Moment, days_in};
use crate::repeat::Repeat;
use crate::say;

/// What was understood from the text.
#[derive(Clone, PartialEq, Debug)]
pub struct Heard {
    pub name: String,
    /// The day, typed or worked out from the time.
    pub day: Option<Day>,
    /// Minutes from midnight. None if no time was typed.
    pub minute: Option<u32>,
    pub repeat: Repeat,
    /// The day of the month that was typed. "Every 31st" stays 31, even when the month is shorter.
    pub date: Option<u32>,
    /// True if the day was typed, false if it was worked out.
    pub said_day: bool,
    /// The typed time is already gone, so there is nothing to remind.
    pub passed: Option<Moment>,
    /// More than one reminder can hold, like "every 2 hours" or "8am and 8pm". Better to ask than guess.
    pub unclear: bool,
    /// A day or a time that doesn't exist, like "Feb 30" or "25:00". Then there's no day, so it asks.
    pub no_such: Option<String>,
}

impl Heard {
    /// The exact moment, if both the day and the time are known.
    pub fn when(&self) -> Option<Moment> {
        Some(Moment::new(self.day?, self.minute?))
    }

    /// Two good guesses for when no time was typed. They are always still ahead.
    pub fn suggest(&self, now: Moment) -> [Moment; 2] {
        let today = now.day();
        // Only the day was wrong, like in "feb 30 3pm".
        if let (None, Some(minute)) = (self.day, self.minute) {
            return [1, 2].map(|days| Moment::new(today.plus(days), minute));
        }
        let at = |day, hour: u32| Moment::new(day, hour * 60);
        match (self.day.filter(|_| self.said_day), self.passed) {
            (Some(day), _) if day > today => [at(day, 9), at(day, 18)],
            (_, passed) => {
                // At least half an hour away, or it isn't much of a reminder.
                let later = [18, 20, 21].map(|h| at(today, h)).into_iter().find(|m| now.until(*m) >= 30);
                let tomorrow = Moment::new(today.plus(1), passed.map_or(9 * 60, |p| p.minute()));
                match later {
                    Some(tonight) => [tonight, tomorrow],
                    // Late at night only tomorrow is left.
                    None => [tomorrow, at(today.plus(1), if tomorrow.minute() == 9 * 60 { 18 } else { 9 })],
                }
            }
        }
    }
}

/// Reads one line. `now` is the time on the laptop.
pub fn read(text: &str, now: Moment) -> Heard {
    let mut r = Reader::new(text, now);
    r.skip_opening();
    if r.unclear() {
        return Heard {
            name: r.name(),
            day: None,
            minute: None,
            repeat: Repeat::Once,
            date: None,
            said_day: false,
            passed: None,
            unclear: true,
            no_such: None,
        };
    }
    let wrong_day = r.take(Reader::wrong_day);

    let every = r.take(Reader::repeat);
    let mut repeat = every.map_or(Repeat::Once, |e| e.0);
    let span = r.take(Reader::span);
    let clock =
        if span.is_some_and(|s| matches!(s, Span::Minutes(_))) { None } else { r.take(Reader::clock) };
    if clock.is_some_and(|c| c.keep) {
        r.put_back_in_name();
    }

    // The day: "bukas", then "dec 28", then "friday". The one beside the time wins, so
    // "prep for monday meeting sunday 8pm" is for Sunday.
    let (mut said, mut week) = (None, None);
    for beside in [true, false] {
        if (beside && clock.is_none()) || said.is_some() || week.is_some() {
            continue;
        }
        said = r.find(beside, Reader::day_word);
        if said.is_none() {
            said = r.take_date(beside);
        }
        if said.is_none() {
            week = r.find(beside, Reader::weekday);
        }
    }
    // Someone may type two: "friday dec 25". The date says more than the weekday.
    if said.is_some() {
        r.take_beside(Reader::weekday);
    } else if week.is_some() {
        said = r.take_beside(Reader::day_word);
        if said.is_none() {
            said = r.take_date(true);
        }
    }
    if let (None, Some(w)) = (said, week) {
        if w.every {
            repeat = Repeat::Weekly;
        }
        let ahead = clock.is_some_and(|c| c.settle(w.part, true, now).0 > now.minute());
        said = Some(Said { part: w.part, ..Said::on(r.coming(w, ahead)) });
    }
    // "bukas 3" or "every night 10": a bare number right beside it, with nothing after it.
    let each_day = every.is_some_and(|e| matches!(e.0, Repeat::Daily | Repeat::Weekdays));
    let clock = match (clock, span) {
        (None, None) if said.is_some() || each_day => r.take_beside(Reader::bare_hour),
        _ => clock,
    };
    // Only if there's no real time. "Read Isaiah 40:31 8pm" is fine.
    let wrong_time = if clock.is_none() && span.is_none() { r.wrong_time() } else { None };
    let part = said.and_then(|s| s.part).or(every.and_then(|e| e.1)).or_else(|| r.take(Reader::loose_part));

    let today = now.day();
    if clock.is_some() {
        r.drop_in();
    }
    let name = r.name();
    let date = said.and_then(|s| s.date);
    let mut out = Heard {
        name,
        day: None,
        minute: None,
        repeat,
        date,
        said_day: false,
        passed: None,
        unclear: false,
        no_such: wrong_day.map(NoSuch::say).or(wrong_time),
    };
    if wrong_day.is_some() {
        out.minute = clock.map(|c| c.settle(part, false, now).0);
        return out;
    }

    match span {
        Some(Span::Minutes(minutes)) => {
            let at = now.plus(minutes);
            (out.day, out.minute, out.said_day) = (Some(at.day()), Some(at.minute()), true);
            return out;
        }
        Some(Span::Days(days)) => said = Some(Said::on(today.plus(days))),
        Some(Span::Months(months)) => said = Some(Said::on(today.in_months(months, today.parts().2))),
        None => {}
    }

    out.said_day = said.is_some();
    out.day = said.map(|s| s.day);
    let is_today = out.day.is_none_or(|day| day == today);
    match (clock, part) {
        (Some(clock), _) => {
            let (minute, next_day) = clock.settle(part, out.day == Some(today), now);
            out.minute = Some(minute);
            if next_day && out.day.is_some() {
                out.day = out.day.map(|d| d.plus(1)); // "tonight at 12" is already tomorrow
            }
        }
        // "3:75 in the afternoon" isn't just any afternoon.
        (None, Some(part)) if out.no_such.is_none() => {
            out.minute = Some(part.usual());
            if part == Part::Midnight && out.day == Some(today) {
                out.day = Some(today.plus(1));
            }
        }
        _ => {}
    }

    let Some(minute) = out.minute else {
        // Only a day. If it's a past one, say so instead of quietly picking another.
        if let Some(day) = out.day.filter(|d| *d < today) {
            (out.day, out.passed) = (None, Some(Moment::new(day, 0)));
        }
        return out;
    };
    let gone = minute <= now.minute();
    let mut day = out.day.unwrap_or(if gone { today.plus(1) } else { today });

    if repeat != Repeat::Once {
        while repeat == Repeat::Weekdays && day.is_weekend() {
            day = day.plus(1);
        }
        // Already gone this time? Then it starts with the next one.
        let first = Moment::new(day, minute);
        if first <= now {
            day = repeat.next(first, date.unwrap_or(day.parts().2), now).map_or(day, Moment::day);
        }
    } else if day < today || (day == today && gone && is_today) {
        out.passed = Some(Moment::new(day, minute));
        (out.day, out.minute) = (out.day.filter(|d| *d >= today), None);
        return out;
    }
    out.day = Some(day);
    out
}

/// Reads a day that already happened, to look things up: "yesterday", "kahapon", "monday", "dec 21".
pub fn past_day(text: &str, today: Day) -> Option<Day> {
    let r = Reader::new(text, Moment::new(today, 0));
    let whole = |end: usize| r.over(end);
    if r.is(0, &["yesterday", "kahapon"]) && whole(1) {
        return Some(today.plus(-1));
    }
    if r.is(0, &["today", "ngayon"]) && whole(1) {
        return Some(today);
    }
    if let Some((weekday, _)) = r.weekday_name(0).filter(|_| whole(1)) {
        return Some(today.plus(-((today.weekday() + 7 - weekday) as i32 % 7)));
    }
    let (end, day, date) = r.month_first(0).or_else(|| r.day_first(0)).or_else(|| r.slashes(0))?;
    if !whole(end) {
        return None;
    }
    // The rules above look ahead, so step back for a day that already passed.
    let earlier = |years: i32| Day::new(today.parts().0 - years, day.parts().1, date);
    if day <= today { Some(day) } else { (0..=8).filter_map(earlier).find(|d| *d <= today) }
}

/// Reads a bare time typed over another one, like "4", "430" or "4:30p". Morning or afternoon
/// stays the same as before if it isn't typed.
pub fn bare_time(text: &str, before: u32) -> Option<u32> {
    let text: String = text.to_lowercase().chars().filter(|c| !c.is_whitespace() && *c != '.').collect();
    let (digits, half) = text.split_at(text.find(['a', 'p']).unwrap_or(text.len()));
    if !digits.chars().all(|c| c.is_ascii_digit() || c == ':') {
        return None;
    }
    let (hour, minute) = match digits.split_once(':') {
        Some((h, m)) if m.len() == 2 => (h, m),
        None if digits.len() > 2 => digits.split_at(digits.len() - 2),
        None => (digits, "0"),
        _ => return None,
    };
    let (hour, minute): (u32, u32) = (hour.parse().ok()?, minute.parse().ok()?);
    let afternoon = match half {
        "" => before >= 12 * 60,
        "a" | "am" => false,
        "p" | "pm" => true,
        _ => return None,
    };
    match hour {
        _ if minute > 59 => None,
        0 | 13..=23 => Some(hour * 60 + minute),
        1..=12 => Some((hour % 12 + if afternoon { 12 } else { 0 }) * 60 + minute),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Word,
    Number,
    Mark,
}

struct Piece<'a> {
    text: &'a str,
    low: String,
    kind: Kind,
    start: usize,
    /// Nothing between this piece and the one before it, like the "pm" in "3pm".
    glued: bool,
    /// Already understood, so it doesn't go in the name.
    used: bool,
    quoted: bool,
}

/// A part of the day, and the time it usually means when no hour is given.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    Dawn,
    Morning,
    Noon,
    Afternoon,
    Evening,
    Night,
    Midnight,
}

impl Part {
    fn usual(self) -> u32 {
        60 * match self {
            Part::Dawn => 5,
            Part::Morning => 9,
            Part::Noon => 12,
            Part::Afternoon => 15,
            Part::Evening => 19,
            Part::Night => 20,
            Part::Midnight => 0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Half {
    Am,
    Pm,
}

#[derive(Clone, Copy, Debug)]
struct Clock {
    hour: u32,
    minute: u32,
    half: Option<Half>,
    part: Option<Part>,
    /// Typed the 24-hour way: "0600H", "06:30" or "18:30".
    exact: bool,
    /// Part of a range like "3-5pm", so the name keeps it.
    keep: bool,
}

impl Clock {
    fn new(hour: u32, minute: u32, half: Option<Half>, part: Option<Part>) -> Clock {
        Clock { hour, minute, half, part, exact: hour == 0 || hour > 12, keep: false }
    }

    /// Minutes from midnight, and whether it already belongs to the next day.
    fn settle(self, part: Option<Part>, is_today: bool, now: Moment) -> (u32, bool) {
        let part = self.part.or(part);
        let on = |hour: u32| (hour * 60 + self.minute, false);
        let (am, pm) = (self.hour % 12, self.hour % 12 + 12);
        match (self.half, part) {
            _ if self.exact => on(self.hour),
            (Some(Half::Am), Some(Part::Night | Part::Midnight)) => (on(am).0, true),
            (Some(Half::Am), _) => on(am),
            (Some(Half::Pm), _) => on(pm),
            // Late at night: "12 ng gabi" and "1 ng gabi" come after midnight.
            (None, Some(Part::Midnight)) => (on(am).0, true),
            (None, Some(Part::Night)) if am <= 3 => (on(am).0, true),
            (None, Some(Part::Dawn | Part::Morning)) => on(am),
            (None, Some(Part::Noon)) if self.hour == 11 => on(am),
            (None, Some(_)) => on(pm),
            // No hint at all: 1 to 6 is the afternoon, 7 to 11 the morning, 12 is noon.
            (None, None) if self.hour < 7 || self.hour == 12 => on(pm),
            (None, None) if is_today && on(am).0 <= now.minute() => on(pm),
            (None, None) => on(am),
        }
    }
}

/// "in 20 minutes", "in 3 days"
#[derive(Clone, Copy, PartialEq, Debug)]
enum Span {
    Minutes(i64),
    Days(i32),
    Months(i32),
}

/// A day that was typed.
#[derive(Clone, Copy, Debug)]
struct Said {
    day: Day,
    part: Option<Part>,
    /// The day of the month that was typed. "the 31st" stays 31 in a short month.
    date: Option<u32>,
    /// Part of a range like "dec 28-30", so the name keeps it.
    keep: bool,
}

impl Said {
    fn on(day: Day) -> Said {
        Said { day, part: None, date: None, keep: false }
    }
}

/// A day that isn't on any calendar.
#[derive(Clone, Copy, Debug)]
enum NoSuch {
    /// Month, day, and the year if it was typed.
    Date(u32, u32, Option<i32>),
    /// "every 32nd"
    Nth(u32),
}

impl NoSuch {
    fn say(self) -> String {
        match self {
            NoSuch::Date(month, day, None) => format!("{} {day}", say::month(month)),
            NoSuch::Date(month, day, Some(year)) => format!("{} {day}, {year}", say::month(month)),
            NoSuch::Nth(day) => say::ordinal(day),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Which {
    Coming,
    This,
    Next,
}

#[derive(Clone, Copy, Debug)]
struct Week {
    weekday: u32,
    which: Which,
    part: Option<Part>,
    /// "fridays"
    every: bool,
}

/// Something found in the text: how far it goes, and what it means.
type Found<T> = Option<(usize, T)>;

struct Reader<'a> {
    text: &'a str,
    pieces: Vec<Piece<'a>>,
    now: Moment,
    /// Where the last thing was found, to look right beside it.
    last: Option<(usize, usize)>,
}

/// Small words that belong to the time after them: "by friday", "sa lunes".
const LEAD: &[&str] = &[
    "on", "at", "by", "for", "from", "before", "until", "till", "til", "around", "sa", "ng", "nang", "bago",
    "mag", "mga", "bandang", "hanggang",
];

const EVERY: &[&str] = &["every", "each", "tuwing", "kada", "bawat"];

impl<'a> Reader<'a> {
    fn new(text: &'a str, now: Moment) -> Self {
        let mut pieces: Vec<Piece<'a>> = Vec::new();
        let mut chars = text.char_indices().peekable();
        let (mut end, mut quoted) = (usize::MAX, false);
        while let Some((start, c)) = chars.next() {
            if c.is_whitespace() {
                continue;
            }
            let kind = match c {
                _ if c.is_ascii_digit() => Kind::Number,
                _ if c.is_alphabetic() => Kind::Word,
                _ => Kind::Mark,
            };
            let mut stop = start + c.len_utf8();
            while let Some(&(at, next)) = chars.peek() {
                let same = match kind {
                    Kind::Number => next.is_ascii_digit(),
                    Kind::Word if matches!(next, '\'' | '’') => {
                        text[at + next.len_utf8()..].starts_with(|c: char| c.is_alphabetic())
                    }
                    Kind::Word => next.is_alphabetic(),
                    Kind::Mark => false,
                };
                if !same {
                    break;
                }
                stop = at + next.len_utf8();
                chars.next();
            }
            let piece = &text[start..stop];
            let mark = matches!(c, '"' | '“' | '”');
            pieces.push(Piece {
                text: piece,
                low: plain(piece),
                kind,
                start,
                glued: start == end,
                used: false,
                quoted: quoted || mark,
            });
            if mark {
                // An opening quote without a closing one doesn't hide the rest.
                quoted = !quoted && text[stop..].contains(['"', '”']);
            }
            end = stop;
        }
        Reader { text, pieces, now, last: None }
    }

    // Looking at one piece.

    fn at(&self, i: usize) -> Option<&Piece<'a>> {
        self.pieces.get(i).filter(|p| !p.used && !p.quoted)
    }

    fn is(&self, i: usize, words: &[&str]) -> bool {
        self.at(i).is_some_and(|p| p.kind == Kind::Word && words.contains(&p.low.as_str()))
    }

    fn all(&self, i: usize, words: &[&str]) -> bool {
        words.iter().enumerate().all(|(n, word)| self.is(i + n, &[word]))
    }

    fn mark(&self, i: usize, marks: &str) -> bool {
        self.at(i).is_some_and(|p| p.kind == Kind::Mark && marks.contains(p.text))
    }

    fn number(&self, i: usize) -> Option<u32> {
        self.at(i).filter(|p| p.kind == Kind::Number).and_then(|p| p.text.parse().ok())
    }

    fn glued(&self, i: usize) -> bool {
        self.at(i).is_some_and(|p| p.glued)
    }

    /// Steps over a word if it is there.
    fn skip(&self, i: usize, words: &[&str]) -> usize {
        i + usize::from(self.is(i, words))
    }

    fn skip_mark(&self, i: usize, marks: &str) -> usize {
        i + usize::from(self.mark(i, marks))
    }

    /// Nothing but marks and understood pieces from here on.
    fn over(&self, i: usize) -> bool {
        self.pieces[i.min(self.pieces.len())..].iter().all(|p| p.used || (p.kind == Kind::Mark && !p.quoted))
    }

    /// What comes next is also about time, or there is nothing left.
    fn time_next(&self, i: usize) -> bool {
        let j = self.skip_mark(i, ",");
        self.over(i)
            || self.pieces.get(j).is_some_and(|p| p.used)
            || self.clock(j).is_some()
            || self.day_word(j).is_some()
            || self.part_after(j).is_some()
            || (self.is(j, LEAD) && (self.clock(j + 1).is_some() || self.day_word(j + 1).is_some()))
    }

    /// Right after "every" or "tuwing", which was already understood.
    fn after_every(&self, i: usize) -> bool {
        i > 0 && self.pieces[i - 1].used && EVERY.contains(&self.pieces[i - 1].low.as_str())
    }

    fn just_used(&self, i: usize) -> bool {
        i > 0 && self.pieces[i - 1].used
    }

    /// "bago mag-5pm"
    fn after_mag(&self, i: usize) -> bool {
        i > 1 && self.mark(i - 1, "-") && self.is(i - 2, &["mag"])
    }

    /// Time words that don't fit in one reminder: "every 2 hours", "every mon and wed", "8am and 8pm",
    /// "first monday of january".
    fn unclear(&self) -> bool {
        const EVERY_FEW: &[&str] = &[
            "other",
            "hour",
            "hours",
            "minute",
            "minutes",
            "min",
            "mins",
            "oras",
            "minuto",
            "quarter",
            "first",
            "second",
            "third",
            "last",
            "unang",
            "huling",
            "ikalawang",
        ];
        const WHICH: &[&str] =
            &["first", "second", "third", "fourth", "last", "unang", "huling", "ikalawang"];
        let and = |i: usize| {
            let j = self.skip(self.skip_mark(i, ",&/"), &["and", "at"]);
            (j > i).then_some(j)
        };
        let weekday = |i: usize| match self.weekday_name(i) {
            Some((day, _)) => Some(day),
            None => self.is(i, &["sat"]).then_some(6).or(self.is(i, &["sun", "linggo"]).then_some(0)),
        };
        (0..self.pieces.len()).any(|i| {
            if self.is(i, EVERY) {
                let few = self.amount(i + 1).is_some_and(|(j, _)| {
                    self.length(i + 1).is_some() || and(j).is_some_and(|k| self.number(k).is_some())
                });
                return few || self.is(i + 1, EVERY_FEW);
            }
            if weekday(i).is_some() {
                let to =
                    self.skip(self.skip_mark(i + 1, "-–"), &["to", "hanggang", "until", "through", "thru"]);
                let two = and(i + 1).is_some_and(|j| weekday(j).is_some())
                    || (to > i + 1 && weekday(to).is_some() && self.repeat(i).is_none());
                // "1st monday" is two pieces: a number and "st".
                let which = if i > 0 && self.is(i - 1, WHICH) {
                    Some(i - 1)
                } else {
                    let number =
                        i > 1 && self.is(i - 1, &["st", "nd", "rd", "th"]) && self.number(i - 2).is_some();
                    number.then(|| i - 2)
                };
                let not_simple = which.is_some_and(|w| {
                    self.is(i + 1, &["of", "ng", "sa", "in"]) || (w > 0 && self.is(w - 1, EVERY))
                });
                return two || not_simple;
            }
            if self.is(i, &["except", "maliban", "puwera"]) {
                return weekday(self.skip(i + 1, &["sa", "on", "for"])).is_some();
            }
            // School schedules
            if self.is(i, &["mwf", "tth"]) {
                return true;
            }
            // "30 mins before 6pm"
            if let Some((end, Span::Minutes(_))) = self.length(i)
                && self.is(end, &["before", "bago"])
            {
                return self.clock(self.skip(end + 1, &["mag", "ang", "the"])).is_some();
            }
            if let Some((end, _, true)) = self.hour(i) {
                let again = and(end).and_then(|j| self.hour(j));
                return again.is_some_and(|(_, _, sure)| sure);
            }
            false
        })
    }

    // Finding things and taking them out of the name.

    fn take<T: Copy>(&mut self, find: impl Fn(&Self, usize) -> Found<T>) -> Option<T> {
        let (start, end, value) = (0..self.pieces.len())
            .find_map(|i| self.at(i).and_then(|_| find(self, i)).map(|(e, v)| (i, e, v)))?;
        self.use_up(start, end);
        Some(value)
    }

    fn find<T: Copy>(&mut self, beside: bool, find: impl Fn(&Self, usize) -> Found<T>) -> Option<T> {
        if beside { self.take_beside(find) } else { self.take(find) }
    }

    fn take_date(&mut self, beside: bool) -> Option<Said> {
        let said = self.find(beside, Reader::date);
        if said.is_some_and(|s| s.keep) {
            self.put_back_in_name();
        }
        said
    }

    /// Understood, but the name still needs it: "Meeting 3-5pm".
    fn put_back_in_name(&mut self) {
        if let Some((start, end)) = self.last {
            for p in &mut self.pieces[start..end] {
                (p.used, p.quoted) = (false, true);
            }
        }
    }

    /// Only takes something right before or after the last thing found.
    fn take_beside<T: Copy>(&mut self, find: impl Fn(&Self, usize) -> Found<T>) -> Option<T> {
        let (from, to) = self.last?;
        let look = |i: usize| self.at(i).and_then(|_| find(self, i)).map(|(e, v)| (i, e, v));
        // Before it, and touching it: "monday meeting [sunday] 8pm". The longest one wins.
        let before = (from.saturating_sub(8)..from)
            .find_map(|i| look(i).filter(|(_, end, _)| self.skip_mark(*end, ",") == from));
        let (start, end, value) = before.or_else(|| look(self.skip_mark(to, ",")))?;
        self.use_up(start, end);
        Some(value)
    }

    fn use_up(&mut self, start: usize, end: usize) {
        let mut start = start;
        // Take the small word before it too: "by friday". But never the whole text's first word
        // when it is something else, like "For" in "For Ana bukas".
        // "Same link as before bukas" keeps its "before".
        let as_before = |i: usize| i > 0 && self.is(i, &["before"]) && self.is(i - 1, &["as", "like"]);
        while start > 0
            && (self.is(start - 1, LEAD) || self.mark(start - 1, "@") || self.after_mag(start))
            && !as_before(start - 1)
        {
            start -= 1;
        }
        // "on or before friday"
        if start > 1 && self.is(start, &["before"]) && self.all(start - 2, &["on", "or"]) {
            start -= 2;
        }
        for p in &mut self.pieces[start..end] {
            p.used = true;
        }
        self.last = Some((start, end));
    }

    /// Drops "remind me to" and friends from the start.
    fn skip_opening(&mut self) {
        const OPENINGS: &[&[&str]] = &[
            &["remind", "me", "to"],
            &["remind", "me", "na"],
            &["remind", "me"],
            &["reminder", "to"],
            &["reminder", "na"],
            &["reminder"],
            &["ipaalala", "mo", "na"],
            &["ipaalala", "mo"],
            &["ipaalala"],
            &["paalalahanan", "mo", "ako", "na"],
            &["paalalahanan", "mo", "ako"],
            &["paalala", "na"],
            &["paalala"],
            &["paremind"],
            &["don't", "forget", "to"],
            &["dont", "forget", "to"],
            &["huwag", "kalimutang"],
            &["huwag", "kalimutan"],
            &["wag", "kalimutang"],
            &["wag", "kalimutan"],
        ];
        let from = self.skip(0, &["please", "pls", "paki", "hey", "ok"]);
        if let Some(words) = OPENINGS.iter().find(|words| self.all(from, words)) {
            let end = self.skip_mark(from + words.len(), ":,-");
            // Only if a name is left after it.
            if !self.over(end) {
                self.pieces[..end].iter_mut().for_each(|p| p.used = true);
            }
        }
    }

    // What repeats.

    fn repeat(&self, i: usize) -> Found<(Repeat, Option<Part>)> {
        let found = |end, repeat| Some((end, (repeat, None)));
        let twice = |word: &str| {
            let j = self.skip_mark(i + 1, "-");
            (self.is(i, &[word]) && self.is(j, &[word])).then_some(j + 1)
        };
        if let Some(end) = twice("araw") {
            return found(end, Repeat::Daily);
        }
        if let Some(end) = twice("linggo") {
            return found(end, Repeat::Weekly);
        }
        if let Some(end) = twice("buwan") {
            return found(end, Repeat::Monthly);
        }
        for (word, part) in [("gabi", Part::Night), ("umaga", Part::Morning), ("hapon", Part::Afternoon)] {
            if let Some(end) = twice(word) {
                return Some((end, (Repeat::Daily, Some(part))));
            }
        }
        if self.is(i, EVERY) {
            let j = i + 1;
            if self.is(j, &["day", "araw"]) {
                return found(j + 1, Repeat::Daily);
            }
            if self.is(j, &["weekday", "weekdays"]) {
                return found(j + 1, Repeat::Weekdays);
            }
            if self.is(j, &["week"]) {
                return found(j + 1, Repeat::Weekly);
            }
            if self.is(j, &["month", "buwan"]) {
                return found(j + 1, Repeat::Monthly);
            }
            if let Some((end, part)) = self.part(j) {
                return Some((end, (Repeat::Daily, Some(part))));
            }
            // The rest ("friday", "25th") is found later, as a day.
            if self.weekday_name(j).is_some() || self.is(j, &["sat", "sun", "linggo", "weekend", "weekends"])
            {
                return found(j, Repeat::Weekly);
            }
            if self.day_of_month(j, true).is_some() || self.end_of_month(j).is_some() {
                return found(j, Repeat::Monthly);
            }
        }
        // "everyday soap" is a thing to buy, "vitamins everyday" is a repeat.
        if self.is(i, &["everyday"]) && self.time_next(i + 1) {
            return found(i + 1, Repeat::Daily);
        }
        if self.is(i, &["daily", "arawaraw"]) {
            return found(i + 1, Repeat::Daily);
        }
        if self.is(i, &["weekdays"]) {
            return found(i + 1, Repeat::Weekdays);
        }
        if self.is(i, &["weekends"]) {
            return found(i, Repeat::Weekly);
        }
        if self.is(i, &["weekly"]) {
            return found(i + 1, Repeat::Weekly);
        }
        if self.is(i, &["monthly"]) {
            return found(i + 1, Repeat::Monthly);
        }
        // "monday to friday", "mon-fri", "lunes hanggang biyernes"
        if let Some((1, _)) = self.weekday_name(i) {
            let j = if self.is(i + 1, &["to", "hanggang", "through", "thru"]) {
                i + 2
            } else {
                self.skip_mark(i + 1, "-–")
            };
            if j > i + 1 && matches!(self.weekday_name(j), Some((5, _))) {
                return found(j + 1, Repeat::Weekdays);
            }
        }
        None
    }

    // How long from now.

    fn span(&self, i: usize) -> Found<Span> {
        let start = if self.is(i, &["in", "after", "within"]) {
            i + 1
        } else if self.is(i, &["pagkatapos", "makalipas", "pagkaraan", "matapos"]) {
            self.skip(i + 1, &["ng", "ang", "nang"])
        } else if self.all(i, &["sa", "loob", "ng"]) {
            i + 3
        } else {
            // "20 minutes from now"
            let (end, span) = self.length(i)?;
            let end = if self.all(end, &["from", "now"]) || self.all(end, &["mula", "ngayon"]) {
                end + 2
            } else if self.is(end, &["later"]) {
                end + 1
            } else {
                return None;
            };
            return Some((end, span));
        };
        let start = self.skip(start, &["another", "about", "around", "mga"]);
        self.length(start)
    }

    /// "20 min", "1 hr 30 min", "isang oras", "kalahating oras", "3 days"
    fn length(&self, i: usize) -> Found<Span> {
        let (j, amount) = self.amount(i)?;
        let alone = |j: usize, letter: &str| self.is(j, &[letter]) && self.glued(j);
        let minutes = |j| self.is(j, &["min", "mins", "minute", "minutes", "minuto"]) || alone(j, "m");
        let hours = |j| self.is(j, &["hr", "hrs", "hour", "hours", "oras"]) || alone(j, "h");
        if minutes(j) {
            return Some((j + 1, Span::Minutes((amount.round() as i64).max(1))));
        }
        if hours(j) {
            let whole = (amount * 60.0).round() as i64;
            // "1 hr 30 min", "1h30", "isang oras at kalahati"
            let k = self.skip(self.skip_mark(j + 1, ",&"), &["and", "at"]);
            if self.is(k, &["kalahati"]) || self.all(k, &["a", "half"]) {
                let end = if self.is(k, &["kalahati"]) { k + 1 } else { k + 2 };
                return Some((end, Span::Minutes(whole + 30)));
            }
            if let Some((end, more)) = self.amount(k) {
                if minutes(end) {
                    return Some((end + 1, Span::Minutes(whole + more.round() as i64)));
                }
                if self.glued(k) && more < 60.0 {
                    return Some((end, Span::Minutes(whole + more as i64)));
                }
            }
            return Some((j + 1, Span::Minutes(whole.max(1))));
        }
        let count = amount as i32;
        if amount.fract() != 0.0 {
            return None;
        }
        match self.at(j)?.low.as_str() {
            "day" | "days" | "araw" => Some((j + 1, Span::Days(count))),
            "week" | "weeks" | "linggo" => Some((j + 1, Span::Days(count * 7))),
            "month" | "months" | "buwan" => Some((j + 1, Span::Months(count))),
            _ => None,
        }
    }

    fn amount(&self, i: usize) -> Found<f32> {
        if let Some(n) = self.number(i).filter(|n| *n <= 999) {
            let tenths = self.number(i + 2).filter(|t| self.mark(i + 1, ".") && self.glued(i + 2) && *t < 10);
            return match tenths {
                Some(t) => Some((i + 3, n as f32 + t as f32 / 10.0)),
                None => Some((self.skip(i + 1, &["na"]), n as f32)),
            };
        }
        let n = match self.at(i)?.low.as_str() {
            "half" => return Some((self.skip(i + 1, &["a", "an"]), 0.5)),
            "kalahating" => 0.5,
            "a" | "an" | "one" | "isang" => 1.0,
            "two" | "dalawang" => 2.0,
            "three" | "tatlong" => 3.0,
            "four" | "apat" => 4.0,
            "five" | "limang" => 5.0,
            "six" | "anim" => 6.0,
            "seven" | "pitong" => 7.0,
            "eight" | "walong" => 8.0,
            "nine" | "siyam" => 9.0,
            "ten" | "sampung" => 10.0,
            "fifteen" | "kinse" | "labinlimang" => 15.0,
            "twenty" | "bente" | "dalawampung" => 20.0,
            "thirty" | "trenta" | "tatlumpung" => 30.0,
            _ => return None,
        };
        Some((self.skip(i + 1, &["na"]), n))
    }

    // The time.

    fn clock(&self, i: usize) -> Found<Clock> {
        self.alas(i).or_else(|| self.digits(i)).or_else(|| self.spoken(i)).or_else(|| self.time_word(i))
    }

    /// "8" or "eight"
    fn hour_at(&self, i: usize) -> Option<u32> {
        let hour = self.number(i).or_else(|| english(&self.at(i)?.low));
        hour.filter(|hour| (1..=12).contains(hour))
    }

    /// "eight pm", "eight thirty", "at eight", "half past eight", "quarter to 9"
    fn spoken(&self, i: usize) -> Found<Clock> {
        let first = i == 0;
        let led = self.is(i, &["at", "by", "around", "before", "until"]);
        // "one by one"
        let one_by_one = self.is(i, &["by"]) && self.is(i + 1, &["one"]);
        let i = i + usize::from(led);
        // "half past eight"
        let past = match self.at(i)?.low.as_str() {
            "half" => Some(30),
            "quarter" => Some(15),
            word => english_tens(word).filter(|n| *n < 30),
        };
        // Only a quarter: "ten to twelve" is more likely from 10 to 12 than 11:50.
        let to = self.all(i, &["quarter", "to"]);
        if let Some(minute) = past.filter(|_| to || self.is(i + 1, &["past"]))
            && let Some(hour) = self.hour_at(i + 2)
        {
            let (hour, minute) = if to { ((hour + 10) % 12 + 1, 60 - minute) } else { (hour, minute) };
            let half = self.half(i + 3).map(|(end, half, _)| (end, half));
            let (end, half) = half.unwrap_or((i + 3, None));
            return Some(self.finish_clock(end, Clock::new(hour, minute, half, None)));
        }
        // "eight", "eight thirty", "eight forty-five", "eight oh five"
        let hour = english(&self.at(i)?.low).filter(|hour| (1..=12).contains(hour))?;
        let ones = |i: usize| self.at(i).and_then(|p| english(&p.low)).filter(|n| *n < 10);
        let (end, minute) = match self.at(i + 1).and_then(|p| english_tens(&p.low)) {
            Some(tens) => {
                let j = self.skip_mark(i + 2, "-");
                match ones(j).filter(|_| tens >= 20) {
                    Some(one) => (j + 1, tens + one),
                    None => (i + 2, tens),
                }
            }
            None => match ones(i + 2).filter(|_| self.is(i + 1, &["oh", "o"])) {
                Some(one) => (i + 3, one),
                None => (i + 1, 0),
            },
        };
        let clock = |half, part| Clock::new(hour, minute, half, part);
        if let Some((after, half, part)) = self.half(end) {
            return Some(self.finish_clock(after, clock(half, part)));
        }
        if self.is(end, &["o'clock", "oclock", "sharp"]) {
            return Some(self.finish_clock(end + 1, clock(None, None)));
        }
        // Without any of those it needs a hint: "at eight" or "eight ng gabi", but not "table for eight".
        let (after, clock) = self.finish_clock(end, clock(None, None));
        let quarters = matches!(minute, 15 | 30 | 45);
        let hint = (led && !one_by_one) || quarters;
        let sure = clock.part.is_some() || (first && quarters) || (hint && self.at_end_or_time(end));
        sure.then_some((after, clock))
    }

    /// "noon", "midnight", "end of day"
    fn time_word(&self, i: usize) -> Found<Clock> {
        let is = |hour, part| Clock::new(hour, 0, None, part);
        if self.is(i, &["noon", "noontime"]) {
            return Some((i + 1, is(12, Some(Part::Noon))));
        }
        if self.is(i, &["midnight", "hatinggabi"]) {
            return Some((i + 1, is(12, Some(Part::Midnight))));
        }
        if self.is(i, &["eod", "cob"]) {
            return Some((i + 1, is(17, None)));
        }
        if self.all(i, &["end", "of"]) {
            let j = self.skip(i + 2, &["the"]);
            return self.is(j, &["day"]).then(|| (j + 1, is(17, None)));
        }
        if self.all(i, &["close", "of", "business"]) {
            return Some((i + 3, is(17, None)));
        }
        None
    }

    /// "alas tres", "ala-una ng hapon", "alas-8:30", "alas dos y medya"
    fn alas(&self, i: usize) -> Found<Clock> {
        let j = if self.is(i, &["alas", "ala"]) {
            i + 1
        } else if self.is(i, &["a"]) && self.is(self.skip_mark(i + 1, "-"), &["las", "la"]) {
            self.skip_mark(i + 1, "-") + 1
        } else {
            return None;
        };
        let j = self.skip_mark(j, "-");
        let (j, hour, mut minute) = match self.number(j) {
            Some(hour) => match self.number(j + 2).filter(|m| self.mark(j + 1, ":") && *m < 60) {
                Some(minute) => (j + 3, hour, minute),
                None => (j + 1, hour, 0),
            },
            None => (j + 1, spanish(&self.at(j)?.low).or_else(|| english(&self.at(j)?.low))?, 0),
        };
        if !(1..=12).contains(&hour) {
            return None;
        }
        // "y medya", "imedya", "y kinse", "trenta"
        let mut end = j;
        let k = self.skip(self.skip_mark(j, "-"), &["y", "i"]);
        let k = self.skip_mark(k, "-");
        if let Some(word) = self.at(k).filter(|_| minute == 0) {
            let more = match word.low.as_str() {
                "medya" | "media" | "imedya" | "ymedya" => Some(30),
                other => tens(other).filter(|n| *n < 60),
            };
            if let Some(more) = more {
                (end, minute) = (k + 1, more);
                // "kwarenta y singko"
                let one = self.skip(k + 1, &["y", "i"]);
                if one > k + 1
                    && let Some(ones) = self.at(one).and_then(|p| spanish(&p.low)).filter(|n| *n < 10)
                {
                    (end, minute) = (one + 1, more + ones);
                }
            }
        }
        Some(self.finish_clock(end, Clock::new(hour, minute, None, None)))
    }

    /// "3pm", "3:30 PM", "15:00", "12nn", "0900H", "3 ng hapon", "at 3", "3-5pm"
    fn digits(&self, i: usize) -> Found<Clock> {
        if let Some(range) = self.range(i) {
            return Some(range);
        }
        // "at 3" is a time only if nothing else follows it, or something about time does.
        let led = self.is(i, &["at", "by", "around", "ng", "before", "until", "bago", "mag", "mga"])
            || self.mark(i, "@");
        let j = i + usize::from(led);
        let j = if self.after_mag(j + 1) { j + 1 } else { j };
        let (end, clock, sure) = self.hour(j)?;
        let hour_only = self.number(j)? <= 12 && !sure;
        let end_with_part = self.finish_clock(end, clock);
        let sure = sure || (hour_only && end_with_part.1.part.is_some());
        (sure || (led && clock.hour >= 1 && self.at_end_or_time(end))).then_some(end_with_part)
    }

    fn bare_hour(&self, i: usize) -> Found<Clock> {
        let (end, clock, _) = self.hour(i)?;
        let or = i > 0 && self.is(i - 1, &["or", "o", "and"]);
        ((1..=12).contains(&clock.hour) && self.over(end) && !or).then_some((end, clock))
    }

    fn at_end_or_time(&self, i: usize) -> bool {
        let j = self.skip_mark(i, ",");
        self.over(i)
            || self.pieces.get(j).is_some_and(|p| p.used)
            || self.day_word(j).is_some()
            || self.weekday(j).is_some()
            || self.date(j).is_some()
            || (self.is(j, LEAD)
                && (self.day_word(j + 1).is_some()
                    || self.weekday(j).is_some()
                    || self.date(j + 1).is_some()))
    }

    /// The hour itself. The last value says if it can only be a time, like "3pm", and not just a number.
    fn hour(&self, i: usize) -> Option<(usize, Clock, bool)> {
        let hour = self.number(i)?;
        let digits = self.at(i)?.text.len();
        let zero = self.at(i)?.text.starts_with('0');
        let clock = |hour, minute, half: Option<Half>| {
            let c = Clock::new(hour, minute, half, None);
            Clock { exact: c.exact || (zero && half.is_none()), ..c }
        };
        // A bigger number, a price or a date: "1,500", "2.5", "12/28". Or half of a time: "3:3pm".
        let after_number =
            i > 1 && self.mark(i - 1, ":") && self.glued(i - 1) && self.number(i - 2).is_some();
        if i > 0 && self.glued(i) && (self.mark(i - 1, "/.,-$₱#") || after_number) && !self.after_mag(i) {
            return None;
        }
        if digits == 4 && self.is(i + 1, &["h"]) && self.glued(i + 1) {
            let (h, m) = (hour / 100, hour % 100);
            return (h < 24 && m < 60).then(|| (i + 2, Clock { exact: true, ..clock(h, m, None) }, true));
        }
        // "330pm", "1030 am"
        if matches!(digits, 3 | 4)
            && !zero
            && let Some((after, half, part)) = self.half(i + 1)
        {
            let (h, m) = (hour / 100, hour % 100);
            let fine = (1..=12).contains(&h) && m < 60;
            return fine.then(|| (after, Clock { part, ..clock(h, m, half) }, true));
        }
        if digits > 2 || hour > 23 {
            return None;
        }
        // Minutes, "3:30" or "3.30pm"
        let (mut end, mut minute, mut sure) = (i + 1, 0, false);
        if self.glued(i + 1)
            && self.glued(i + 2)
            && self.mark(i + 1, ":.")
            && let Some(m) = self.number(i + 2).filter(|m| *m < 60)
            && self.at(i + 2).is_some_and(|p| p.text.len() == 2)
        {
            let colon = self.mark(i + 1, ":");
            if !colon && self.half(i + 3).is_none() {
                return None;
            }
            (end, minute, sure) = (i + 3, m, colon);
        }
        if let Some((after, half, part)) = self.half(end) {
            // "0:30am" is 12:30 AM.
            let hour = if hour == 0 { 12 } else { hour };
            return Some((after, Clock { part, ..Clock::new(hour, minute, half, None) }, true));
        }
        // "3 o'clock", "8 sharp"
        if self.is(end, &["o'clock", "oclock", "sharp"]) {
            return (1..=12).contains(&hour).then(|| (end + 1, clock(hour, minute, None), true));
        }
        // "3kg" or "3%" is not a time.
        if self.at(end).is_some_and(|p| p.glued && (p.kind == Kind::Word || "%/-+".contains(p.text))) {
            return None;
        }
        Some((end, clock(hour, minute, None), sure))
    }

    /// "25:00", "3:75pm" or "99pm": it looks like a time, but no clock ever shows it. Gives it the way it
    /// was typed.
    fn wrong_time(&self) -> Option<String> {
        (0..self.pieces.len()).find_map(|i| {
            let hour = self.number(i).filter(|_| self.at(i).is_some_and(|p| p.text.len() < 3))?;
            if i > 0 && self.glued(i) {
                return None;
            }
            let minute = self
                .number(i + 2)
                .filter(|_| self.mark(i + 1, ":.") && self.glued(i + 1) && self.glued(i + 2))
                .map(|minute| (minute, self.pieces[i + 2].text.len()));
            let end = if minute.is_some() { i + 3 } else { i + 1 };
            let half = self.half(end).filter(|_| self.is(end, &["am", "pm", "nn", "mn"]));
            let wrong = match minute {
                None => half.is_some() && hour > 23,
                Some((minute, 2)) => (half.is_some() || self.mark(i + 1, ":")) && (hour > 23 || minute > 59),
                Some(_) => half.is_some(),
            };
            // "40:31:10" is something else.
            if !wrong || (self.glued(end) && half.is_none() && !self.over(end)) {
                return None;
            }
            let last = &self.pieces[half.map_or(end, |half| half.0) - 1];
            Some(self.text[self.pieces[i].start..last.start + last.text.len()].into())
        })
    }

    /// am, pm, p.m., nn (noon) and mn (midnight)
    fn half(&self, i: usize) -> Option<(usize, Option<Half>, Option<Part>)> {
        let word = self.at(i).filter(|p| p.kind == Kind::Word)?;
        match word.low.as_str() {
            "am" => Some((i + 1, Some(Half::Am), None)),
            "pm" => Some((i + 1, Some(Half::Pm), None)),
            "nn" | "noon" => Some((i + 1, None, Some(Part::Noon))),
            "mn" | "midnight" => Some((i + 1, None, Some(Part::Midnight))),
            "a" | "p" => {
                let half = Some(if word.low == "a" { Half::Am } else { Half::Pm });
                if self.mark(i + 1, ".") && self.is(i + 2, &["m"]) && self.glued(i + 2) {
                    return Some((self.skip_mark(i + 3, "."), half, None));
                }
                // "3p"
                word.glued.then_some((i + 1, half, None))
            }
            _ => None,
        }
    }

    /// Adds "sharp" and the part of the day after a time: "3 ng hapon", "8 in the evening".
    fn finish_clock(&self, end: usize, clock: Clock) -> (usize, Clock) {
        let end = self.skip(end, &["sharp", "onwards", "onward"]);
        match self.part_after(end) {
            Some((after, part)) if clock.part.is_none() && clock.hour <= 12 => {
                (after, Clock { part: Some(part), ..clock })
            }
            _ => (end, clock),
        }
    }

    /// "3-5pm", "10am to 12nn", "10 or 11am". The reminder is for the start, and the name keeps the rest.
    fn range(&self, i: usize) -> Found<Clock> {
        let (j, first, sure) = self.hour_before_dash(i)?;
        let k = if self.is(j, &["to", "or", "o", "hanggang", "til", "till", "until"]) {
            j + 1
        } else {
            self.skip_mark(j, "-–")
        };
        if k == j {
            return None;
        }
        let (end, last, also_sure) = self.hour_before_dash(k)?;
        if !(sure || also_sure) {
            return None;
        }
        let half_of = |c: Clock| c.settle(None, false, self.now).0;
        let mut start = first;
        if start.half.is_none() && start.part.is_none() {
            // "11-1pm" starts in the morning, "3-5pm" in the afternoon.
            let ends = half_of(last);
            let pm = Clock { half: Some(Half::Pm), ..first };
            start.half = Some(if half_of(pm) < ends { Half::Pm } else { Half::Am });
        }
        Some((end, Clock { keep: true, ..start }))
    }

    fn hour_before_dash(&self, i: usize) -> Option<(usize, Clock, bool)> {
        let hour = self.hour_at(i)?;
        let clock = |minute, half, part| Clock::new(hour, minute, half, part);
        let (end, minute) = match self.number(i + 2).filter(|m| self.mark(i + 1, ":") && *m < 60) {
            Some(minute) => (i + 3, minute),
            None => (i + 1, 0),
        };
        Some(match self.half(end) {
            Some((after, half, part)) => (after, clock(minute, half, part), true),
            // "8:00" is a time, "8" may be anything.
            None => (end, clock(minute, None, None), end > i + 1),
        })
    }

    // Parts of the day.

    fn part(&self, i: usize) -> Found<Part> {
        if self.all(i, &["madaling", "araw"]) {
            return Some((i + 2, Part::Dawn));
        }
        let part = match self.at(i)?.low.as_str() {
            "dawn" => Part::Dawn,
            "morning" | "umaga" => Part::Morning,
            "noon" | "tanghali" | "noontime" => Part::Noon,
            "afternoon" | "hapon" => Part::Afternoon,
            "evening" => Part::Evening,
            "night" | "gabi" => Part::Night,
            "midnight" | "hatinggabi" => Part::Midnight,
            _ => return None,
        };
        Some((i + 1, part))
    }

    /// The part right after a day or a time: "ng umaga", "in the morning", "night"
    fn part_after(&self, i: usize) -> Found<Part> {
        let i = self.skip_mark(i, ",");
        let j = if self.all(i, &["in", "the"]) { i + 2 } else { self.skip(i, &["ng", "nang", "sa", "at"]) };
        self.part(j)
    }

    /// A part with no day: "in the morning", "sa gabi", "at noon"
    fn loose_part(&self, i: usize) -> Found<Part> {
        let j = if self.all(i, &["in", "the"]) { i + 2 } else { self.skip(i, &["sa", "at"]) };
        self.part(j).filter(|_| j > i || self.just_used(i))
    }

    // Days.

    fn day_word(&self, i: usize) -> Found<Said> {
        let today = self.now.day();
        let with_part = |end: usize, day: Day| {
            // "bukas na", "bukas na lang"
            let end = if self.all(end, &["na", "lang"]) { end + 2 } else { self.skip(end, &["na"]) };
            let (end, part) = self.part_after(end).map_or((end, None), |(end, part)| (end, Some(part)));
            Some((end, Said { part, ..Said::on(day) }))
        };
        if let Some((end, weekday)) = self.weekday_next_week(i) {
            return with_part(end, self.next_weeks(weekday));
        }
        // "2day", "2moro" and "2nyt", but not "2day trip"
        if self.number(i) == Some(2) && self.glued(i + 1) {
            return match self.at(i + 1)?.low.as_str() {
                "day" if self.time_or_small_word(i + 2) => with_part(i + 2, today),
                "dey" | "dei" | "dai" => with_part(i + 2, today),
                "moro" | "morow" | "morrow" | "mrow" | "mrw" | "mro" => with_part(i + 2, today.plus(1)),
                "nite" | "night" | "nyt" | "nayt" => {
                    Some((i + 2, Said { part: Some(Part::Night), ..Said::on(today) }))
                }
                _ => None,
            };
        }
        let piece = self.at(i).filter(|p| p.kind == Kind::Word)?;
        match single_end(&piece.low) {
            "today" | "ngayon" | "tday" | "tdy" | "tdey" | "todey" | "tudey" | "ngaun" | "ngayun"
            | "ngyon" => {
                return with_part(i + 1, today);
            }
            "tonight" | "tonite" | "tonyt" => {
                return Some((i + 1, Said { part: Some(Part::Night), ..Said::on(today) }));
            }
            "mamaya" | "mamya" | "mmya" => return with_part(i + 1, today),
            "mamayang" | "ngayong" | "this" => {
                if let Some((end, part)) = self.part(i + 1) {
                    return Some((end, Said { part: Some(part), ..Said::on(today) }));
                }
                if self.is(i, &["ngayong"]) && self.is(i + 1, &["araw"]) {
                    return with_part(i + 2, today);
                }
                if self.is(i + 1, &["weekend"]) {
                    return with_part(i + 2, self.saturday(0));
                }
                return if self.is(i, &["mamayang"]) { with_part(i + 1, today) } else { None };
            }
            // "submit later", "later at 5", but not "see you later alligator"
            "later" => {
                let end = self.skip(i + 1, &["today"]);
                return if end > i + 1 || self.time_after_later(end) { with_part(end, today) } else { None };
            }
            "bukas" | "bkas" | "tomorrow" | "tommorow" | "tommorrow" | "tomorow" | "tmrw" | "tmr" | "tmw"
            | "tmrrw" => {
                return with_part(i + 1, today.plus(1));
            }
            low if almost(low, "tomorrow") => return with_part(i + 1, today.plus(1)),
            // "Tom" with a capital T is a person.
            "tom" if piece.text == "tom" && i > 0 && self.time_after_later(i + 1) => {
                return with_part(i + 1, today.plus(1));
            }
            "makalawa" | "samakalawa" => return with_part(i + 1, today.plus(2)),
            "weekend" if self.just_led(i) || self.after_every(i) => {
                return with_part(i + 1, self.saturday(0));
            }
            "weekends" => return with_part(i + 1, self.saturday(0)),
            _ => {}
        }
        let j = self.skip(i, &["the"]);
        if self.all(j, &["day", "after", "tomorrow"]) {
            return with_part(j + 3, today.plus(2));
        }
        if let Some(end) = self.next_week(i) {
            return with_part(end, today.plus(7));
        }
        let after_next = if self.is(i, &["next"]) {
            i + 1
        } else if self.all(self.skip(i, &["sa"]), &["susunod", "na"]) {
            self.skip(i, &["sa"]) + 2
        } else {
            return None;
        };
        if self.is(after_next, &["month", "buwan"]) {
            return with_part(after_next + 1, today.in_months(1, today.parts().2));
        }
        if self.is(after_next, &["weekend"]) {
            return with_part(after_next + 1, self.saturday(1));
        }
        None
    }

    fn time_or_small_word(&self, i: usize) -> bool {
        const SMALL: &[&str] = &[
            "with", "at", "by", "for", "before", "after", "and", "na", "ng", "sa", "kay", "para", "ha", "po",
        ];
        self.is(i, SMALL) || self.at_end_or_time(i) || self.clock(i).is_some()
    }

    /// "next week", "sa susunod na linggo"
    fn next_week(&self, i: usize) -> Option<usize> {
        let j = self.skip(i, &["sa"]);
        if self.all(j, &["next", "week"]) || self.all(j, &["next", "linggo"]) {
            return Some(j + 2);
        }
        self.all(j, &["susunod", "na", "linggo"]).then_some(j + 3)
    }

    /// "martes next week", "next week sa martes"
    fn weekday_next_week(&self, i: usize) -> Found<u32> {
        let weekday = |i: usize| match self.weekday_name(i) {
            Some((day, _)) => Some(day),
            None => self.is(i, &["sat"]).then_some(6).or(self.is(i, &["sun"]).then_some(0)),
        };
        if let Some(day) = weekday(i) {
            return Some((self.next_week(self.skip(i + 1, &["of"]))?, day));
        }
        let j = self.next_week(i)?;
        let j = self.skip(self.skip_mark(j, ","), &["on", "sa"]);
        Some((j + 1, weekday(j)?))
    }

    /// The day in the week after this one, counted from Monday.
    fn next_weeks(&self, weekday: u32) -> Day {
        let today = self.now.day();
        let monday = today.plus(-((today.weekday() as i32 + 6) % 7));
        monday.plus(7 + (weekday as i32 + 6) % 7)
    }

    fn time_after_later(&self, i: usize) -> bool {
        let j = self.skip_mark(i, ",");
        self.over(i) || self.pieces.get(j).is_some_and(|p| p.used) || self.part_after(j).is_some()
    }

    fn just_led(&self, i: usize) -> bool {
        i > 0 && self.is(i - 1, &["on", "sa", "by", "the", "at"])
    }

    fn saturday(&self, weeks: i32) -> Day {
        let today = self.now.day();
        today.plus((6 - today.weekday() as i32) + weeks * 7)
    }

    fn weekday_name(&self, i: usize) -> Option<(u32, bool)> {
        let piece = self.at(i).filter(|p| p.kind == Kind::Word)?;
        let low = single_end(&piece.low);
        let single = low.strip_suffix('s').filter(|w| w.ends_with("day"));
        let day = match single.unwrap_or(low) {
            "sunday" => 0,
            "monday" | "mon" | "lunes" => 1,
            "tuesday" | "tue" | "tues" | "martes" => 2,
            "wednesday" | "wed" | "weds" | "miyerkules" | "miyerkoles" | "myerkules" | "myerkoles" => 3,
            "thursday" | "thu" | "thur" | "thurs" | "huwebes" | "hwebes" => 4,
            "friday" | "fri" | "biyernes" | "byernes" => 5,
            "saturday" | "sabado" => 6,
            "wensday" | "wendsday" => 3,
            low => {
                const DAYS: [&str; 7] =
                    ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"];
                DAYS.iter().position(|day| almost(low, day))? as u32
            }
        };
        Some((day, single.is_some()))
    }

    fn weekday(&self, i: usize) -> Found<Week> {
        // "this friday", "next friday", "ngayong biyernes", "sa susunod na biyernes"
        let sa = self.skip(i, &["sa"]);
        let (j, which) = if self.is(i, &["next"]) {
            (i + 1, Which::Next)
        } else if self.all(sa, &["susunod", "na"]) {
            (sa + 2, Which::Next)
        } else if self.is(i, &["this"]) {
            (self.skip(i + 1, &["coming"]), Which::This)
        } else if self.is(i, &["ngayong", "itong", "coming"]) {
            (i + 1, Which::This)
        } else if self.all(sa, &["darating", "na"]) {
            (sa + 2, Which::This)
        } else {
            (i, Which::Coming)
        };
        // "isang linggo" is a week, not a Sunday.
        if self.is(j, &["linggo"]) && j > 0 && self.amount(j - 1).is_some_and(|(end, _)| end == j) {
            return None;
        }
        let led = j > i || self.just_led(i) || self.just_used(i);
        let (weekday, every) = match self.weekday_name(j) {
            Some(found) => found,
            // These have other meanings too: "sat down", "sun block", "isang linggo".
            None if self.is(j, &["sat"]) && (led || self.time_beside(j)) => (6, false),
            None if self.is(j, &["sun"]) && (led || self.time_beside(j)) => (0, false),
            None if self.is(j, &["linggo"])
                && (led || self.time_beside(j) || (j > 0 && self.at(j)?.text.starts_with('L'))) =>
            {
                (0, false)
            }
            None => return None,
        };
        let (end, part) = self.part_after(j + 1).map_or((j + 1, None), |(end, part)| (end, Some(part)));
        Some((end, Week { weekday, which, part, every }))
    }

    /// Right after or right before something about time that was already understood.
    fn time_beside(&self, i: usize) -> bool {
        let next = self.skip_mark(i + 1, ",");
        self.just_used(i)
            || self.pieces.get(next).is_some_and(|p| p.used)
            || self.part_after(next).is_some()
            || (i > 0 && self.over(i + 1))
    }

    /// The date for a weekday. `ahead` is true if the typed time is still to come today.
    fn coming(&self, week: Week, ahead: bool) -> Day {
        let today = self.now.day();
        let days = (week.weekday as i32 - today.weekday() as i32).rem_euclid(7);
        match week.which {
            Which::Next => self.next_weeks(week.weekday),
            _ if days > 0 => today.plus(days),
            Which::This => today,
            Which::Coming if ahead => today,
            Which::Coming => today.plus(7),
        }
    }

    // Dates.

    fn date(&self, i: usize) -> Found<Said> {
        let (end, day, date) = self
            .month_first(i)
            .or_else(|| self.day_first(i))
            .or_else(|| self.slashes(i))
            .or_else(|| self.end_of_month(i))
            .or_else(|| self.day_of_month(i, false))?;
        if let Some(end) = self.date_range(end) {
            return Some((end, Said { keep: true, date: Some(date), ..Said::on(day) }));
        }
        let (end, part) = self.part_after(end).map_or((end, None), |(end, part)| (end, Some(part)));
        Some((end, Said { part, date: Some(date), ..Said::on(day) }))
    }

    /// The rest of "dec 28-30" or "dec 28 to jan 2".
    fn date_range(&self, i: usize) -> Option<usize> {
        let j = if self.is(i, &["to", "hanggang", "until"]) { i + 1 } else { self.skip_mark(i, "-–") };
        if j == i {
            return None;
        }
        self.month_first(j).map(|f| f.0).or_else(|| self.day_number(j).map(|f| f.0))
    }

    fn month(&self, i: usize) -> Option<u32> {
        let word = self.at(i).filter(|p| p.kind == Kind::Word)?.low.as_str();
        Some(match word {
            "jan" | "january" | "enero" => 1,
            "feb" | "february" | "pebrero" => 2,
            "mar" | "march" | "marso" => 3,
            "apr" | "april" | "abril" => 4,
            "may" | "mayo" => 5,
            "jun" | "june" | "hunyo" => 6,
            "jul" | "july" | "hulyo" => 7,
            "aug" | "august" | "agosto" => 8,
            "sep" | "sept" | "september" | "setyembre" | "septyembre" => 9,
            "oct" | "october" | "oktubre" => 10,
            "nov" | "november" | "nobyembre" => 11,
            "dec" | "december" | "disyembre" => 12,
            low => {
                const LONG: [(u32, &str); 6] = [
                    (1, "january"),
                    (2, "february"),
                    (9, "september"),
                    (10, "october"),
                    (11, "november"),
                    (12, "december"),
                ];
                LONG.iter().find(|(_, month)| almost(low, month))?.0
            }
        })
    }

    /// The number of a day: "28", "28th". Not "28:30" or "28pm".
    fn day_number(&self, i: usize) -> Found<u32> {
        let day = self.number(i).filter(|d| (1..=31).contains(d))?;
        if self.glued(i + 1) && (self.mark(i + 1, ":/") || self.is(i + 1, &["am", "pm", "nn", "mn"])) {
            return None;
        }
        // "dec 3 pm" is a time too
        if day <= 12 && self.is(i + 1, &["am", "pm", "nn"]) {
            return None;
        }
        let suffix = self.glued(i + 1) && self.is(i + 1, &["st", "nd", "rd", "th"]);
        Some((i + 1 + usize::from(suffix), day))
    }

    fn year(&self, i: usize) -> Found<i32> {
        let j = self.skip_mark(i, ",");
        let year = self.number(j).filter(|y| (2000..2100).contains(y))?;
        // "2030H" and "2030 pcs" are not years after a comma, but this is close enough.
        (!self.glued(j + 1) || self.mark(j + 1, ",.")).then_some((j + 1, year as i32))
    }

    /// "dec 28", "December 28, 2026", "disyembre 28"
    fn month_first(&self, i: usize) -> Option<(usize, Day, u32)> {
        let month = self.month(i)?;
        let (end, day) = self.day_number(self.skip_mark(i + 1, "."))?;
        let (after, year) = self.year(end).map_or((end, None), |(e, y)| (e, Some(y)));
        // "may 5 tao" means "there are 5 people", and "mayo" is also in a sandwich.
        if self.is(i, &["may", "mayo"])
            && year.is_none()
            && !(self.just_led(i) || self.over(after) || self.time_next(after))
            && self.at(i).is_some_and(|p| !p.text.starts_with('M') || i == 0)
        {
            return None;
        }
        Some((after, self.next_date(year, month, day)?, day))
    }

    /// "28 dec", "28th of December", "ika-28 ng Disyembre"
    fn day_first(&self, i: usize) -> Option<(usize, Day, u32)> {
        let ika = if self.is(i, &["ika"]) { self.skip_mark(i + 1, "-") } else { i };
        let (j, day) = self.day_number(ika)?;
        let j = self.skip(j, &["of", "ng"]);
        let month =
            self.month(j).filter(|_| !(self.is(j, &["may", "mayo"]) && j == ika + 1 && !self.over(j + 1)))?;
        let end = self.skip_mark(j + 1, ".");
        let (end, year) = self.year(end).map_or((end, None), |(e, y)| (e, Some(y)));
        Some((end, self.next_date(year, month, day)?, day))
    }

    /// "12/28", "12/28/2026", "2026-12-28"
    fn slashes(&self, i: usize) -> Option<(usize, Day, u32)> {
        if i > 0 && self.glued(i) {
            return None;
        }
        let (a, b) = (self.number(i)?, self.number(i + 2)?);
        if !self.glued(i + 1) || !self.glued(i + 2) {
            return None;
        }
        if self.mark(i + 1, "-") && (2000..2100).contains(&a) && self.mark(i + 3, "-") && self.glued(i + 4) {
            let day = self.number(i + 4)?;
            return Some((i + 5, Day::new(a as i32, b, day)?, day));
        }
        if !self.mark(i + 1, "/") {
            return None;
        }
        let year = self
            .number(i + 4)
            .filter(|y| self.mark(i + 3, "/") && self.glued(i + 4) && (*y < 100 || (2000..2100).contains(y)));
        let end = if year.is_some() { i + 5 } else { i + 3 };
        // Month first, like dates are written here. "28/12" can only be the other way around.
        let (month, day) = if a > 12 { (b, a) } else { (a, b) };
        // "1/2 kilo" is not January 2.
        let sure = year.is_some()
            || day > 12
            || self.just_led(i)
            || (a > 1 && self.time_next(end) && !self.over(end));
        if !sure || self.glued(end) {
            return None;
        }
        let year = year.map(|y| if y < 100 { y as i32 + 2000 } else { y as i32 });
        Some((end, self.next_date(year, month, day)?, day))
    }

    /// "katapusan", "end of the month"
    fn end_of_month(&self, i: usize) -> Option<(usize, Day, u32)> {
        let end = if self.is(i, &["katapusan"]) {
            if self.all(i + 1, &["ng", "buwan"]) { i + 3 } else { i + 1 }
        } else if self.is(i, &["eom"]) {
            i + 1
        } else if self.all(i, &["month", "end"]) {
            i + 2
        } else if self.all(i, &["end", "of"]) {
            let j = self.skip(i + 2, &["the", "this"]);
            if !self.is(j, &["month"]) {
                return None;
            }
            j + 1
        } else {
            return None;
        };
        let today = self.now.day();
        Some((end, today.in_months(0, 31), 31))
    }

    /// "the 28th", "sa ika-28", "a-kinse", "akinse". After "every", a plain "25" is enough.
    fn day_of_month(&self, i: usize, every: bool) -> Option<(usize, Day, u32)> {
        let every = every || self.after_every(i);
        let j = self.skip(i, &["the"]);
        let spanish_day = |j: usize| {
            let word = &self.at(j)?.low;
            tens(word).filter(|n| *n <= 30).or_else(|| spanish(word))
        };
        // "of the month", "ng buwan"
        let of_month = |end: usize| {
            let k = self.skip(self.skip(end, &["of", "ng"]), &["the", "each", "every"]);
            (k > end && self.is(k, &["month", "buwan"])).then_some(k + 1)
        };
        let (end, day) = if self.is(j, &["akinse"]) {
            (j + 1, 15)
        } else if self.is(j, &["a"]) && self.mark(j + 1, "-") {
            (j + 3, spanish_day(j + 2)?)
        } else if self.is(j, &["a"]) && self.is(j + 1, &["kinse", "bente", "trenta"]) {
            (j + 2, spanish_day(j + 1)?)
        } else if self.is(j, &["kinse", "trenta"]) && (self.just_led(j) || every) {
            (j + 1, spanish_day(j)?)
        } else {
            let ika = if self.is(j, &["ika"]) { self.skip_mark(j + 1, "-") } else { j };
            let (end, day) = self.day_number(ika)?;
            let suffix = end > ika + 1;
            let named = suffix || ika > j;
            // "28th birthday" is not a date, and neither is "for the 28th birthday".
            let before = i - usize::from(i > 0 && self.is(i - 1, &["the"]));
            let led = before > 0 && self.is(before - 1, &["on", "sa", "by", "before", "until", "bago"]);
            if !every && !(named && (ika > j || led || of_month(end).is_some() || self.time_next(end))) {
                return None;
            }
            if every && !named && of_month(end).is_none() && !self.time_next(end) {
                return None;
            }
            (end, day)
        };
        let end = of_month(end).unwrap_or(end);
        let today = self.now.day();
        let (year, month, date) = today.parts();
        let this_month = day >= date && day <= days_in(year, month);
        let months = if this_month { 0 } else { 1 };
        Some((end, today.in_months(months, day), day))
    }

    /// "feb 30", "31 june", "2026-02-29" or "every 32nd".
    fn wrong_day(&self, i: usize) -> Found<NoSuch> {
        // Up to two digits, with or without "th".
        let day_at = |i: usize| {
            let day = self.number(i).filter(|_| self.at(i).is_some_and(|p| p.text.len() < 3))?;
            let suffix = self.glued(i + 1) && self.is(i + 1, &["st", "nd", "rd", "th"]);
            let end = i + 1 + usize::from(suffix);
            (!self.glued(end) || self.mark(end, ",.")).then_some((end, day, suffix))
        };
        if let Some((end, day, true)) = day_at(i)
            && self.after_word(i, EVERY)
            && !(1..=31).contains(&day)
            && self.time_next(end)
        {
            return Some((end, NoSuch::Nth(day)));
        }
        if let Some(year) = self.number(i).filter(|year| (2000..2100).contains(year))
            && self.mark(i + 1, "-")
            && self.mark(i + 3, "-")
            && (i + 1..i + 5).all(|i| self.glued(i))
        {
            let (month, day) = (self.number(i + 2)?, self.number(i + 4)?);
            let real = !(1..=12).contains(&month) || Day::new(year as i32, month, day).is_some();
            return (!real).then_some((i + 5, NoSuch::Date(month, day, Some(year as i32))));
        }
        let (end, month, day) = match self.month(i) {
            Some(month) => {
                let (end, day, _) = day_at(self.skip_mark(i + 1, "."))?;
                (end, month, day)
            }
            None => {
                let (end, day, _) = day_at(i)?;
                let j = self.skip(end, &["of", "ng"]);
                (j + 1, self.month(j)?, day)
            }
        };
        let (after, year) = self.year(end).map_or((end, None), |(end, year)| (end, Some(year)));
        let longest = days_in(year.unwrap_or(2028), month);
        if (1..=longest).contains(&day) {
            return None;
        }
        // "may 50 tao" means "there are 50 people", and "Mar 45 min" is about someone called Mar.
        let sure = (29..=31).contains(&day) || (month != 5 && self.time_next(after));
        sure.then_some((after, NoSuch::Date(month, day, year)))
    }

    fn after_word(&self, i: usize, words: &[&str]) -> bool {
        i > 0 && self.is(i - 1, words)
    }

    /// The next time a date comes around, unless a year was typed.
    fn next_date(&self, year: Option<i32>, month: u32, day: u32) -> Option<Day> {
        let today = self.now.day();
        match year {
            Some(year) => Day::new(year, month, day),
            // Eight years is enough for Feb 29.
            None => (0..=8).filter_map(|n| Day::new(today.parts().0 + n, month, day)).find(|d| *d >= today),
        }
    }

    // The name is whatever is left.

    /// "Interview in 4 pm" is at 4 PM. But "time in 8am" is about the time in.
    fn drop_in(&mut self) {
        const WITH_IN: &[&str] =
            &["time", "clock", "log", "check", "sign", "punch", "come", "go", "turn", "hand", "drop", "opt"];
        for i in 0..self.pieces.len().saturating_sub(1) {
            let hour =
                self.pieces[i + 1].used && self.pieces[i + 1].text.starts_with(|c: char| c.is_ascii_digit());
            if hour && self.is(i, &["in"]) && !(i > 0 && self.is(i - 1, WITH_IN)) {
                self.pieces[i].used = true;
            }
        }
    }

    fn name(&self) -> String {
        let mut name = String::new();
        let mut i = 0;
        while i < self.pieces.len() {
            // "Bukas na ang deadline" is just "Deadline".
            let ang =
                name.is_empty() && self.just_used(i) && self.is(i, &["ang"]) && self.pieces[i].text == "ang";
            if self.pieces[i].used || ang {
                i += 1;
                continue;
            }
            let from = self.pieces[i].start;
            while i < self.pieces.len() && !self.pieces[i].used {
                i += 1;
            }
            let last = &self.pieces[i - 1];
            let mut part = &self.text[from..last.start + last.text.len()];
            // "Meeting, dec 28, 3pm, room 5" keeps one comma, and "dec 30, 11am sa bahay" none.
            if part.trim() == "," && i < self.pieces.len() {
                continue;
            }
            if name.is_empty() || name.ends_with(',') {
                part = part.trim_start_matches([',', ' ']);
            }
            if !name.is_empty() && !part.starts_with([',', '.', '!', '?', ')', ';', ':']) {
                name.push(' ');
            }
            name.push_str(part);
        }
        // Tidy the middle, then the ends: "Pasa report ng" or "- Lunch,".
        let mut name =
            name.split_whitespace().collect::<Vec<_>>().join(" ").replace("( )", "").replace("()", "");
        loop {
            let before = name.len();
            name = name
                .replace("  ", " ")
                .trim()
                .trim_matches(|c| ",;:-–—@/&".contains(c))
                .trim()
                .trim_end_matches('(')
                .to_string();
            for word in
                ["ng", "nang", "at", "by", "on", "sa", "for", "from", "every", "tuwing", "kada", "mga"]
            {
                let cut = name.len().saturating_sub(word.len());
                if name.is_char_boundary(cut)
                    && name[cut..].eq_ignore_ascii_case(word)
                    && (cut == 0 || name[..cut].ends_with(' '))
                {
                    name.truncate(cut);
                }
            }
            if name.len() == before {
                break;
            }
        }
        // "iPhone repair" stays the way it was typed.
        let first_word = name.split(' ').next().unwrap_or_default();
        if first_word.chars().any(char::is_uppercase) {
            return name;
        }
        let mut letters = name.chars();
        match letters.next() {
            Some(first) if name.chars().any(char::is_alphanumeric) => {
                first.to_uppercase().chain(letters).collect()
            }
            _ => "Reminder".into(),
        }
    }
}

/// A word in small letters, to compare with. "todayyy" is "today".
fn plain(word: &str) -> String {
    let low = word.to_lowercase().replace('’', "'");
    let letters: Vec<char> = low.chars().collect();
    let mut plain = String::new();
    for same in letters.chunk_by(|a, b| a == b) {
        // "SSS" is a name, and 1000 is a number.
        let stretched = same.len() > 2 && same.len() < letters.len() && same[0].is_alphabetic();
        plain.extend(&same[..if stretched { 1 } else { same.len() }]);
    }
    plain
}

/// "todayy" without the second y. No word for a day ends in a double letter.
fn single_end(word: &str) -> &str {
    let mut letters = word.chars().rev();
    match (letters.next(), letters.next()) {
        (Some(last), Some(before)) if last == before => &word[..word.len() - last.len_utf8()],
        _ => word,
    }
}

/// A small mistake while typing: one letter is wrong, missing or too many, or two of them changed places.
/// The first and the last one have to be right, so "Frida", "Sundar" and "sundae" aren't days.
fn almost(typed: &str, word: &str) -> bool {
    const REAL_WORDS: [&str; 2] = ["sundry", "friary"];
    let (a, b): (Vec<char>, Vec<char>) = (typed.chars().collect(), word.chars().collect());
    let ends = a.first() == b.first() && a.last() == b.last();
    if !ends || a.len() < 5 || a.len().abs_diff(b.len()) > 1 || REAL_WORDS.contains(&typed) {
        return false;
    }
    let same = a.iter().zip(&b).take_while(|(a, b)| a == b).count();
    let (a, b) = (&a[same..], &b[same..]);
    match (a, b) {
        ([], []) => true,
        _ if a.len() > b.len() => a[1..] == *b,
        _ if a.len() < b.len() => *a == b[1..],
        _ => a[1..] == b[1..] || (a.len() > 1 && a[0] == b[1] && a[1] == b[0] && a[2..] == b[2..]),
    }
}

/// Spanish numbers, the way hours are said in Filipino.
fn spanish(word: &str) -> Option<u32> {
    Some(match word {
        "una" | "uno" => 1,
        "dos" => 2,
        "tres" => 3,
        "kuwatro" | "kwatro" | "cuatro" => 4,
        "singko" | "cinco" => 5,
        "sais" | "seis" => 6,
        "siyete" | "syete" | "siete" => 7,
        "otso" | "ocho" => 8,
        "nuwebe" | "nwebe" | "nueve" => 9,
        "diyes" | "dyes" | "dies" | "diez" => 10,
        "onse" | "once" => 11,
        "dose" | "doce" => 12,
        _ => return None,
    })
}

fn english(word: &str) -> Option<u32> {
    const NUMBERS: [&str; 12] =
        ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    NUMBERS.iter().position(|number| *number == word).map(|at| at as u32 + 1)
}

/// The words for minutes, like in "eight thirty".
fn english_tens(word: &str) -> Option<u32> {
    Some(match word {
        "five" => 5,
        "ten" => 10,
        "fifteen" => 15,
        "twenty" => 20,
        "thirty" => 30,
        "forty" | "fourty" => 40,
        "fifty" => 50,
        _ => return None,
    })
}

fn tens(word: &str) -> Option<u32> {
    Some(match word {
        "kinse" | "quince" => 15,
        "bente" | "beinte" => 20,
        "trenta" | "treinta" => 30,
        "kwarenta" | "kuwarenta" => 40,
        "singkwenta" | "singkuwenta" => 50,
        _ => return None,
    })
}
