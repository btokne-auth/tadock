//! A reminder in the user's own calendar.
//!
//! TaDock can't look in there. It only knows what it put in, and that's enough to say what is different now, and which
//! steps make both the same again. Google's calendar gets a link with everything filled in, and any other one a file.

use crate::clock::{Day, Moment};
use crate::repeat::Repeat;
use crate::say;
use crate::store::Reminder;
use crate::zone::{SHORT, Zone, stamp};

/// Which calendar it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum App {
    Google,
    /// Any other one that can open a calendar file, like Outlook.
    Other,
}

impl App {
    pub fn word(self) -> &'static str {
        match self {
            App::Google => "google",
            App::Other => "other",
        }
    }

    pub fn from_word(word: &str) -> Option<App> {
        [App::Google, App::Other].into_iter().find(|app| app.word() == word)
    }
}

/// How long it is in the calendar, because a reminder has no end.
const LONG: i64 = 30;
/// Windows doesn't open a longer address.
const LONGEST_LINK: usize = 2000;
/// A line in a calendar file has this many bytes at most.
const LONGEST_LINE: usize = 75;
/// The question shows this many at most, the newest ones.
const MOST_ROWS: usize = 4;
/// Days that are further apart than this show their month instead of the day of the week, or "Thu 31" and "Sun 31" would
/// look like the same one.
const NEAR: i32 = 14;

/// Something that TaDock put in the calendar, or that it's about to put there.
#[derive(Clone, PartialEq, Debug)]
pub struct Event {
    pub app: App,
    pub name: String,
    /// The first time.
    pub at: Moment,
    pub repeat: Repeat,
    /// The day of the month it was made for, so the 31st stays the 31st.
    pub date: u32,
    /// Only for a file. With the same ID and a higher number, some calendars change what is there already.
    pub id: String,
    pub version: u32,
}

impl Event {
    /// A snooze never goes in the calendar, because that has reminded already.
    pub fn of(reminder: &Reminder, app: App) -> Event {
        Event {
            app,
            name: reminder.name.split_whitespace().collect::<Vec<_>>().join(" "),
            at: reminder.due,
            repeat: reminder.repeat,
            date: reminder.date,
            id: String::new(),
            version: 0,
        }
    }

    /// Is there nothing to change in the calendar? What repeats moves on by itself, so only its pattern counts.
    pub fn same(&self, other: &Event) -> bool {
        self.name == other.name && self.same_time(other)
    }

    fn same_time(&self, other: &Event) -> bool {
        self.repeat == other.repeat
            && self.at.minute() == other.at.minute()
            && match self.repeat {
                Repeat::Once => self.at == other.at,
                Repeat::Daily | Repeat::Weekdays => true,
                Repeat::Weekly => self.at.day().weekday() == other.at.day().weekday(),
                Repeat::Monthly => self.date == other.date,
            }
    }

    /// It has reminded, and that was the only time.
    pub fn is_over(&self, now: Moment) -> bool {
        self.repeat == Repeat::Once && self.at <= now
    }

    /// The next time it comes. If it's over, the time it was.
    pub fn next(&self, now: Moment) -> Moment {
        if self.at > now { self.at } else { self.repeat.next(self.at, self.date, now).unwrap_or(self.at) }
    }

    fn is_on(&self, day: Day) -> bool {
        let first = self.at.day();
        day == first
            || day > first
                && match self.repeat {
                    Repeat::Once => false,
                    Repeat::Daily => true,
                    Repeat::Weekdays => !day.is_weekend(),
                    Repeat::Weekly => day.weekday() == first.weekday(),
                    Repeat::Monthly => day == day.in_months(0, self.date),
                }
    }

    /// Both would be there at the same time of the same day, so nobody could tell which one is which.
    fn covers(&self, other: &Event) -> bool {
        self.at.minute() == other.at.minute() && (self.is_on(other.at.day()) || other.is_on(self.at.day()))
    }

    /// "every Thursday"
    fn often(&self) -> String {
        match self.repeat {
            Repeat::Once => "once".into(),
            Repeat::Daily => "every day".into(),
            Repeat::Weekdays => "weekdays".into(),
            Repeat::Weekly => format!("every {}", say::weekday(self.at.day())),
            Repeat::Monthly => format!("every {}", say::ordinal(self.date)),
        }
    }

    /// How a calendar says it. Every repeat has to come out the same as in TaDock: one on the 31st is on the last day of
    /// a shorter month.
    fn rule(&self) -> Option<String> {
        Some(match self.repeat {
            Repeat::Once => return None,
            Repeat::Daily => "FREQ=DAILY".into(),
            Repeat::Weekdays => "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR".into(),
            Repeat::Weekly => format!("FREQ=WEEKLY;BYDAY={}", SHORT[self.at.day().weekday() as usize]),
            Repeat::Monthly => match (self.date, self.app) {
                (31, _) => "FREQ=MONTHLY;BYMONTHDAY=-1".into(),
                // Outlook takes the last day by itself, and leaves out the whole thing if it doesn't know the rule.
                (date @ 29..=30, App::Google) => {
                    let days = (28..=date).map(|day| day.to_string()).collect::<Vec<_>>().join(",");
                    format!("FREQ=MONTHLY;BYMONTHDAY={days};BYSETPOS=-1")
                }
                (date, _) => format!("FREQ=MONTHLY;BYMONTHDAY={date}"),
            },
        })
    }

    /// The way it's saved: one line for each. The name comes last, because anything can be in it.
    fn line(&self) -> String {
        let Event { app, name, at, repeat, date, id, version } = self;
        format!("{}\t{at}\t{}\t{date}\t{version}\t{id}\t{name}", app.word(), repeat.word())
    }

    fn read(line: &str) -> Option<Event> {
        let mut parts = line.splitn(7, '\t');
        let mut next = || parts.next();
        Some(Event {
            app: App::from_word(next()?)?,
            at: next()?.parse().ok()?,
            repeat: Repeat::from_word(next()?)?,
            date: next()?.parse().ok()?,
            version: next()?.parse().ok()?,
            id: next()?.into(),
            name: next()?.into(),
        })
    }
}

/// What TaDock put in the calendar for one reminder, the way it's saved with it.
pub fn write(events: &[Event]) -> String {
    events.iter().map(Event::line).collect::<Vec<_>>().join("\n")
}

/// Whatever can't be read counts as nothing.
pub fn read(text: &str) -> Vec<Event> {
    text.lines().filter_map(Event::read).collect()
}

/// One thing to do in the calendar.
#[derive(Clone, PartialEq, Debug)]
pub enum Step {
    Add(Event),
    Remove(Event),
}

/// What is left to do there, so that it says the same as TaDock. `now` is None if the reminder is gone. If nothing was ever
/// added, there's nothing to do.
pub fn plan(known: &[Event], now: Option<&Event>) -> Vec<Step> {
    let old: Vec<&Event> = known.iter().filter(|event| now.is_none_or(|now| !event.same(now))).collect();
    let new = now.filter(|_| !known.is_empty() && old.len() == known.len());
    // The new one first, so there's never a moment without one. Only if both would sit on top of each other, the old
    // one goes first.
    let covered = new.is_some_and(|new| old.iter().any(|old| old.covers(new)));
    let mut steps: Vec<Step> = old.into_iter().cloned().map(Step::Remove).collect();
    if let Some(new) = new {
        steps.insert(if covered { steps.len() } else { 0 }, Step::Add(new.clone()));
    }
    steps
}

/// How the calendar compares to the reminder, as far as TaDock knows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stand {
    /// It isn't in there.
    Missing,
    Same,
    /// It has another name, time or repeat in there.
    Differs,
    /// The right one is there, and an old one, too.
    Leftover,
}

pub fn stand(known: &[Event], now: &Event) -> Stand {
    if known.is_empty() {
        Stand::Missing
    } else if !known.iter().any(|event| event.same(now)) {
        Stand::Differs
    } else if known.len() > 1 {
        Stand::Leftover
    } else {
        Stand::Same
    }
}

/// What was added, if that's something else than the reminder: "for 2 PM", "for tomorrow, 2 PM" or "with the old name".
/// This is only what TaDock knows for sure, and not what is in there now.
pub fn added(known: &[Event], now: &Event, today: Day) -> String {
    if known.iter().all(|event| event.same_time(now)) {
        return "with the old name".into();
    }
    if known.iter().all(|event| event.repeat != now.repeat && event.covers(now)) {
        let once = known.iter().all(|event| event.repeat == Repeat::Once);
        let repeats = now.repeat == Repeat::Once;
        if once || repeats {
            return if once { "for one day only" } else { "to repeat" }.into();
        }
    }
    let when = |event: &Event| {
        let time = say::time(event.at.minute());
        match event.repeat {
            Repeat::Once if now.repeat == Repeat::Once && now.at.day() == event.at.day() => time,
            Repeat::Once => match say::near_day(event.at.day(), today) {
                day if day == "Today" || day == "Tomorrow" => format!("{}, {time}", day.to_lowercase()),
                day => format!("{day}, {time}"),
            },
            _ => format!("{}, {time}", event.often()),
        }
    };
    format!("for {}", known.iter().map(when).collect::<Vec<_>>().join(" and "))
}

/// One line of the small calendar in the question.
#[derive(Clone, PartialEq, Debug)]
pub struct Row {
    /// "Thu" and "31", or "Dec" and "31". Empty if it's the same day as the line above.
    pub day: (String, String),
    /// "2:00 PM"
    pub time: String,
    /// "every Thu". Empty if nothing in the picture repeats.
    pub often: String,
    pub name: String,
    /// It's in the calendar now, as far as TaDock knows, and shouldn't be.
    pub old: bool,
    /// That time isn't right anymore.
    pub crossed: bool,
}

/// The small calendar in the question: what is in there, and what happens to it.
#[derive(Clone, PartialEq, Debug)]
pub struct Sketch {
    pub rows: Vec<Row>,
    /// The line with the event that the paw takes, and the line it goes to. The same if it's only taken out.
    pub from: usize,
    pub to: usize,
    /// It goes to another place, and isn't only taken out.
    pub moves: bool,
}

/// None if there's nothing to do.
pub fn sketch(known: &[Event], new: Option<&Event>, now: Moment) -> Option<Sketch> {
    let moves = plan(known, new).iter().any(|step| matches!(step, Step::Add(_)));
    let old = known.iter().filter(|event| new.is_none_or(|new| !event.same(new)));
    let room = MOST_ROWS - usize::from(new.is_some());
    let skip = old.clone().count().saturating_sub(room);
    let mut all: Vec<(Moment, bool, &Event)> =
        old.skip(skip).map(|event| (event.next(now), true, event)).collect();
    if all.is_empty() {
        return None;
    }
    all.extend(new.map(|event| (event.next(now), false, event)));
    all.sort_by_key(|(at, old, _)| (*at, !old));
    let from = all.iter().rposition(|(_, old, _)| *old)?;
    let to = if moves { all.iter().position(|(_, old, _)| !old)? } else { from };
    let repeats = all.iter().any(|(_, _, event)| event.repeat != Repeat::Once);
    let after = new.filter(|_| moves).map(|event| event.next(now));
    let near = all.first()?.0.day().until(all.last()?.0.day()) <= NEAR;
    let mut above = None;
    let rows = all.iter().map(|(at, old, event)| {
        let day = at.day();
        let shown = above.replace(day) != Some(day);
        let name = |text: String| if shown { text } else { String::new() };
        let (time, half) = say::clock(at.minute());
        Row {
            day: (
                name(if near { say::weekday(day) } else { say::month(day.parts().1) }.into()),
                name(day.parts().2.to_string()),
            ),
            time: format!("{time} {half}"),
            often: if repeats { event.often() } else { String::new() },
            name: event.name.clone(),
            old: *old,
            crossed: *old && after.is_some_and(|after| after != *at),
        }
    });
    Some(Sketch { rows: rows.collect(), from, to, moves })
}

/// What it says in the calendar, so nobody waits for it to change by itself.
fn details(today: Day) -> [String; 2] {
    let (_, month, date) = today.parts();
    [
        format!("Added from TaDock on {} {date}.", say::month(month)),
        "Changes in TaDock don’t show up here by themselves.".into(),
    ]
}

/// The page of Google that adds it, with everything filled in.
pub fn google_link(event: &Event, zone: &Zone, today: Day) -> String {
    let utc = |at: Moment| format!("{}Z", stamp(zone.utc(at)));
    let link = |name: &str| {
        let mut page = format!(
            "https://calendar.google.com/calendar/render?action=TEMPLATE&text={}&dates={}/{}",
            encode(name),
            utc(event.at),
            utc(event.at.plus(LONG))
        );
        // Something that comes once is one moment, and Google shows it in the time zone of that calendar. What repeats
        // follows the clock of this place.
        if let Some(rule) = event.rule() {
            page += &format!("&recur={}", encode(&format!("RRULE:{rule}")));
            page += &zone.known_as().map(|name| format!("&ctz={}", encode(name))).unwrap_or_default();
        }
        page += &format!("&details={}", encode(&details(today).join("\n")));
        after_sign_in(&page)
    };
    let whole = link(&event.name);
    if whole.len() <= LONGEST_LINK {
        return whole;
    }
    // A very long name loses its end.
    let mut room = LONGEST_LINK.saturating_sub(link("…").len());
    let fits = event.name.chars().take_while(|letter| {
        let needs = encode(&encode(&letter.to_string())).len();
        let fits = needs <= room;
        room = room.saturating_sub(needs);
        fits
    });
    link(&format!("{}…", fits.collect::<String>().trim_end()))
}

/// Google's calendar on this day.
pub fn google_day(day: Day) -> String {
    let (year, month, date) = day.parts();
    after_sign_in(&format!("https://calendar.google.com/calendar/r/day/{year}/{month}/{date}"))
}

/// Without this, Google forgets the page if nobody is signed in there. If someone is, it goes straight on.
fn after_sign_in(page: &str) -> String {
    format!("https://accounts.google.com/ServiceLogin?service=cl&continue={}", encode(page))
}

/// For a part of a web address, so & and # and ñ and emoji arrive the way they are.
fn encode(text: &str) -> String {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte);
    text.bytes()
        .map(|byte| if plain(byte) { char::from(byte).into() } else { format!("%{byte:02X}") })
        .collect()
}

/// The same as a file, for any other calendar.
pub fn file(event: &Event, zone: &Zone, now: Moment) -> String {
    let mut lines: Vec<String> =
        ["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//TaDock//TaDock//EN", "METHOD:PUBLISH"]
            .map(Into::into)
            .into();
    // Something that comes once is one moment, wherever that is. What repeats follows the clock of this place.
    let time = |name: &str, at: Moment| match event.repeat {
        Repeat::Once => format!("{name}:{}Z", stamp(zone.utc(at))),
        _ => format!("{name};TZID={}:{}", zone.id(), stamp(at)),
    };
    if event.repeat != Repeat::Once {
        lines.extend(zone.lines());
    }
    lines.extend([
        "BEGIN:VEVENT".into(),
        format!("UID:{}@tadock", event.id),
        format!("SEQUENCE:{}", event.version),
        format!("DTSTAMP:{}Z", stamp(zone.utc(now))),
        time("DTSTART", event.at),
        time("DTEND", event.at.plus(LONG)),
    ]);
    lines.extend(event.rule().map(|rule| format!("RRULE:{rule}")));
    let name = escape(&event.name);
    lines.extend([
        format!("SUMMARY:{name}"),
        format!("DESCRIPTION:{}", details(now.day()).map(|line| escape(&line)).join("\\n")),
        "BEGIN:VALARM".into(),
        "ACTION:DISPLAY".into(),
        format!("DESCRIPTION:{name}"),
        "TRIGGER:PT0S".into(),
        "END:VALARM".into(),
        "END:VEVENT".into(),
        "END:VCALENDAR".into(),
    ]);
    lines.iter().map(|line| folded(line)).collect()
}

fn escape(text: &str) -> String {
    let mut out = String::new();
    for letter in text.chars() {
        if matches!(letter, '\\' | ';' | ',') {
            out.push('\\');
        }
        out.push(letter);
    }
    out
}

/// A long line goes on in the next one, after a space. Never in the middle of a letter.
fn folded(line: &str) -> String {
    let mut out = String::new();
    let mut long = 0;
    for letter in line.chars() {
        if long + letter.len_utf8() > LONGEST_LINE {
            out += "\r\n ";
            long = 1;
        }
        out.push(letter);
        long += letter.len_utf8();
    }
    out + "\r\n"
}
