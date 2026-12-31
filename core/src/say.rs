//! Times in words, the way they show on the screen.

use crate::clock::{Day, Moment};
use crate::repeat::Repeat;

const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] =
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// The big time in the list: ("3:00", "PM").
pub fn clock(minute: u32) -> (String, &'static str) {
    let hour = minute / 60 % 24;
    let shown = if hour.is_multiple_of(12) { 12 } else { hour % 12 };
    (format!("{shown}:{:02}", minute % 60), if hour < 12 { "AM" } else { "PM" })
}

/// Short, for buttons: "3 PM" or "3:30 PM".
pub fn time(minute: u32) -> String {
    let (clock, half) = clock(minute);
    format!("{} {half}", clock.trim_end_matches(":00"))
}

/// How long something stays on the shelf: "7 days left", and hours on the last day.
pub fn left(minutes: i64) -> String {
    let (count, unit) = match minutes {
        ..=60 => return "1 hour left".into(),
        61..1440 => ((minutes + 59) / 60, "hour"),
        _ => ((minutes + 1439) / 1440, "day"),
    };
    format!("{count} {unit}{} left", if count == 1 { "" } else { "s" })
}

/// "Fri"
pub fn weekday(day: Day) -> &'static str {
    DAYS[day.weekday() as usize]
}

/// "Feb"
pub fn month(month: u32) -> &'static str {
    MONTHS[month as usize - 1]
}

fn date(day: Day) -> String {
    let (_, month, date) = day.parts();
    format!("{} {date}", MONTHS[month as usize - 1])
}

/// "Fri, Dec 25". Adds the year when it isn't this year.
pub fn full_day(day: Day, today: Day) -> String {
    let year = day.parts().0;
    let year = if year == today.parts().0 { String::new() } else { format!(", {year}") };
    format!("{}, {}{year}", DAYS[day.weekday() as usize], date(day))
}

/// "Fri, Dec 25, 3 PM"
pub fn full(at: Moment, today: Day) -> String {
    format!("{}, {}", full_day(at.day(), today), time(at.minute()))
}

/// The title above the days in the picker: "December 2026", "Nov – Dec 2026" or "Dec 2026 – Jan 2027".
pub fn months(first: Day, last: Day) -> String {
    const WHOLE: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let ((y1, m1, _), (y2, m2, _)) = (first.parts(), last.parts());
    let short = |month: u32| MONTHS[month as usize - 1];
    match (y1 == y2, m1 == m2) {
        (true, true) => format!("{} {y1}", WHOLE[m1 as usize - 1]),
        (true, false) => format!("{} – {} {y1}", short(m1), short(m2)),
        _ => format!("{} {y1} – {} {y2}", short(m1), short(m2)),
    }
}

/// "Dec 27, 2026"
pub fn with_year(day: Day) -> String {
    format!("{}, {}", date(day), day.parts().0)
}

/// How old something is, once that's a month: "5 weeks old", "3 months old" or "1 year old". None before that, and
/// also if it's from tomorrow, because then the clock is wrong.
pub fn old(since: Day, today: Day) -> Option<String> {
    let (count, unit) = match since.until(today) {
        ..30 => return None,
        days @ 30..60 => (days / 7, "week"),
        days @ 60..365 => ((days / 30).min(11), "month"),
        days => (days / 365, "year"),
    };
    Some(format!("{count} {unit}{} old", if count == 1 { "" } else { "s" }))
}

/// Today, Tomorrow, Yesterday, or "Mon, Dec 28". For the picker and the history.
pub fn near_day(day: Day, today: Day) -> String {
    match today.until(day) {
        0 => "Today".into(),
        1 => "Tomorrow".into(),
        -1 => "Yesterday".into(),
        _ => full_day(day, today),
    }
}

/// For the small green button: "Tomorrow, 3 PM", "Mon, 9 AM" or "Jan 12, 9 AM".
pub fn soon(at: Moment, today: Day) -> String {
    format!("{}, {}", soon_day(at.day(), today), time(at.minute()))
}

fn soon_day(day: Day, today: Day) -> String {
    match today.until(day) {
        -1..=1 => near_day(day, today),
        2..=6 => DAYS[day.weekday() as usize].into(),
        _ if day.parts().0 == today.parts().0 || (0..330).contains(&today.until(day)) => date(day),
        _ => format!("{}, {}", date(day), day.parts().0),
    }
}

/// The second line in the list: "in 45 min", "Today", "Fri", "Jan 12" or "Missed Mon, Dec 21".
pub fn row(at: Moment, now: Moment) -> String {
    match now.until(at) {
        i64::MIN..=0 if at.day() == now.day() => "Missed".into(),
        i64::MIN..=0 if at.day().plus(1) == now.day() => "Missed yesterday".into(),
        i64::MIN..=0 => format!("Missed {}", full_day(at.day(), now.day())),
        minutes @ 1..=59 => format!("in {minutes} min"),
        _ => soon_day(at.day(), now.day()),
    }
}

/// How far away: "in 45 min", "in 23 h 45 min" or "in 4 days".
pub fn away(at: Moment, now: Moment) -> String {
    match now.until(at) {
        minutes @ ..=59 => format!("in {} min", minutes.max(0)),
        minutes @ 60..=1439 if minutes % 60 == 0 => format!("in {} h", minutes / 60),
        minutes @ 60..=1439 => format!("in {} h {} min", minutes / 60, minutes % 60),
        // Counted in days on the calendar, so tomorrow is never "in 2 days".
        _ => match now.day().until(at.day()) {
            1 => "in 1 day".into(),
            days => format!("in {days} days"),
        },
    }
}

/// "Once", "Every day", "Weekdays", "Every Fri" or "Every 25th".
pub fn repeats(repeat: Repeat, day: Day, date: u32) -> String {
    match repeat {
        Repeat::Once => "Once".into(),
        Repeat::Daily => "Every day".into(),
        Repeat::Weekdays => "Weekdays".into(),
        Repeat::Weekly => format!("Every {}", DAYS[day.weekday() as usize]),
        Repeat::Monthly => format!("Every {}", ordinal(date)),
    }
}

/// "25th"
pub fn ordinal(n: u32) -> String {
    let end = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{n}{end}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Moment {
        text.parse().unwrap()
    }

    #[test]
    fn in_words() {
        let now = at("2026-12-24 14:15");
        let today = now.day();
        assert_eq!(time(0), "12 AM");
        assert_eq!(time(12 * 60 + 5), "12:05 PM");
        assert_eq!(clock(15 * 60), ("3:00".into(), "PM"));
        for (when, soon_, row_, away_) in [
            ("2026-12-24 15:00", "Today, 3 PM", "in 45 min", "in 45 min"),
            ("2026-12-24 17:30", "Today, 5:30 PM", "Today", "in 3 h 15 min"),
            ("2026-12-25 14:00", "Tomorrow, 2 PM", "Tomorrow", "in 23 h 45 min"),
            ("2026-12-28 09:00", "Mon, 9 AM", "Mon", "in 4 days"),
            ("2027-01-12 09:00", "Jan 12, 9 AM", "Jan 12", "in 19 days"),
            ("2028-01-12 09:00", "Jan 12, 2028, 9 AM", "Jan 12, 2028", "in 384 days"),
            ("2026-12-24 14:15", "Today, 2:15 PM", "Missed", "in 0 min"),
            ("2026-12-23 14:15", "Yesterday, 2:15 PM", "Missed yesterday", "in 0 min"),
            ("2026-12-21 09:00", "Dec 21, 9 AM", "Missed Mon, Dec 21", "in 0 min"),
        ] {
            assert_eq!(
                (soon(at(when), today), row(at(when), now), away(at(when), now)),
                (soon_.into(), row_.into(), away_.into()),
                "{when}"
            );
        }
        assert_eq!(full(at("2026-12-28 16:30"), today), "Mon, Dec 28, 4:30 PM");
        assert_eq!(full(at("2027-02-12 16:30"), today), "Fri, Feb 12, 2027, 4:30 PM");
    }

    #[test]
    fn repeats_in_words() {
        let day = Day::new(2026, 12, 25).unwrap();
        let said = Repeat::ALL.map(|r| repeats(r, day, 25));
        assert_eq!(said, ["Once", "Every day", "Weekdays", "Every Fri", "Every 25th"]);
        let ends: Vec<_> = [1, 2, 3, 4, 11, 12, 13, 21, 22, 23, 31].map(ordinal).into();
        assert_eq!(ends.join(" "), "1st 2nd 3rd 4th 11th 12th 13th 21st 22nd 23rd 31st");
    }

    #[test]
    fn how_old_it_is() {
        let since = Day::new(2026, 12, 27).unwrap();
        for (days, wanted) in [
            (-400, None),
            (-1, None),
            (0, None),
            (29, None),
            (30, Some("4 weeks old")),
            (35, Some("5 weeks old")),
            (59, Some("8 weeks old")),
            (60, Some("2 months old")),
            (364, Some("11 months old")),
            (365, Some("1 year old")),
            (729, Some("1 year old")),
            (730, Some("2 years old")),
        ] {
            assert_eq!(old(since, since.plus(days)).as_deref(), wanted, "{days} days");
        }
        assert_eq!(with_year(since), "Dec 27, 2026");
    }
}
