//! Days and times on the laptop's own clock.
//!
//! A reminder for 3 PM should ring at 3 PM wherever the laptop is, so there are no time zones here.

use std::fmt;
use std::str::FromStr;

const DAY: i64 = 24 * 60;

/// One day on the calendar.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Day(i32);

impl Day {
    /// None for a day that doesn't exist, like Feb 30.
    pub fn new(year: i32, month: u32, day: u32) -> Option<Day> {
        if !(1600..=9999).contains(&year)
            || !(1..=12).contains(&month)
            || day == 0
            || day > days_in(year, month)
        {
            return None;
        }
        // The usual way to count days: start the year in March, so the leap day comes last.
        let year = if month <= 2 { year - 1 } else { year };
        let (era, of_era) = (year.div_euclid(400), year.rem_euclid(400));
        let of_year = (153 * ((month as i32 + 9) % 12) + 2) / 5 + day as i32 - 1;
        Some(Day(era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468))
    }

    /// Year, month and day of the month.
    pub fn parts(self) -> (i32, u32, u32) {
        let days = self.0 + 719_468;
        let (era, of_era) = (days.div_euclid(146_097), days.rem_euclid(146_097));
        let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year + year / 4 - year / 100);
        let from_march = (5 * of_year + 2) / 153;
        let day = of_year - (153 * from_march + 2) / 5 + 1;
        let month = if from_march < 10 { from_march + 3 } else { from_march - 9 };
        (year + era * 400 + i32::from(month <= 2), month as u32, day as u32)
    }

    /// 0 is Sunday, 6 is Saturday.
    pub fn weekday(self) -> u32 {
        (self.0 + 4).rem_euclid(7) as u32
    }

    pub fn is_weekend(self) -> bool {
        matches!(self.weekday(), 0 | 6)
    }

    pub fn plus(self, days: i32) -> Day {
        Day(self.0 + days)
    }

    /// How many days from this one until another. Negative if the other one came first.
    pub fn until(self, other: Day) -> i32 {
        other.0 - self.0
    }

    /// The same month plus some more, on a day of the month. Uses the last day if the month is too short.
    pub fn in_months(self, months: i32, day: u32) -> Day {
        let (year, month, _) = self.parts();
        let count = year * 12 + month as i32 - 1 + months;
        let (year, month) = (count.div_euclid(12), count.rem_euclid(12) as u32 + 1);
        Day::new(year, month, day.clamp(1, days_in(year, month))).expect("the day was made to fit")
    }
}

pub fn days_in(year: i32, month: u32) -> u32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// One minute of one day.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Moment(i64);

impl Moment {
    /// `minute` counts from midnight, so 3 PM is 15 * 60.
    pub fn new(day: Day, minute: u32) -> Moment {
        Moment(i64::from(day.0) * DAY + i64::from(minute))
    }

    pub fn day(self) -> Day {
        Day(self.0.div_euclid(DAY) as i32)
    }

    pub fn minute(self) -> u32 {
        self.0.rem_euclid(DAY) as u32
    }

    pub fn plus(self, minutes: i64) -> Moment {
        Moment(self.0 + minutes)
    }

    /// Minutes from this moment until another. Negative if the other one came first.
    pub fn until(self, other: Moment) -> i64 {
        other.0 - self.0
    }
}

/// Saved like "2026-12-25 15:00", so the file is readable and sorts by itself.
impl fmt::Display for Moment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (year, month, day) = self.day().parts();
        write!(f, "{year:04}-{month:02}-{day:02} {:02}:{:02}", self.minute() / 60, self.minute() % 60)
    }
}

impl FromStr for Moment {
    type Err = String;

    fn from_str(text: &str) -> Result<Moment, String> {
        let number = |a: usize, b: usize| text.get(a..b).and_then(|t| t.parse::<u32>().ok());
        let read = || {
            let day = Day::new(number(0, 4)? as i32, number(5, 7)?, number(8, 10)?)?;
            let (hour, minute) = (number(11, 13)?, number(14, 16)?);
            (text.len() == 16 && hour < 24 && minute < 60).then(|| Moment::new(day, hour * 60 + minute))
        };
        read().ok_or_else(|| format!("not a date and time: {text}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_day_for_800_years_goes_there_and_back() {
        let mut day = Day::new(1600, 1, 1).unwrap();
        let mut weekday = day.weekday();
        assert_eq!(weekday, 6); // a Saturday
        for year in 1600..2400 {
            for month in 1..=12 {
                for date in 1..=days_in(year, month) {
                    assert_eq!(Day::new(year, month, date), Some(day));
                    assert_eq!(day.parts(), (year, month, date));
                    assert_eq!(day.weekday(), weekday);
                    day = day.plus(1);
                    weekday = (weekday + 1) % 7;
                }
            }
        }
    }

    #[test]
    fn days_that_do_not_exist() {
        for (y, m, d) in
            [(2026, 2, 29), (2026, 13, 1), (2026, 0, 1), (2026, 4, 31), (2026, 1, 0), (2100, 2, 29)]
        {
            assert_eq!(Day::new(y, m, d), None, "{y}-{m}-{d}");
        }
        assert!(Day::new(2028, 2, 29).is_some());
    }

    #[test]
    fn known_days() {
        let christmas = Day::new(2026, 12, 25).unwrap();
        assert_eq!(christmas.weekday(), 5); // a Friday
        assert_eq!(Day::new(1970, 1, 1).unwrap().weekday(), 4);
        assert_eq!(christmas.in_months(2, 31).parts(), (2027, 2, 28));
        assert_eq!(christmas.in_months(-12, 25).parts(), (2025, 12, 25));
    }

    #[test]
    fn saved_moments() {
        let m = Moment::new(Day::new(2026, 12, 25).unwrap(), 15 * 60);
        assert_eq!(m.to_string(), "2026-12-25 15:00");
        assert_eq!("2026-12-25 15:00".parse(), Ok(m));
        assert_eq!(m.plus(9 * 60).to_string(), "2026-12-26 00:00");
        assert_eq!(m.plus(-15 * 60 - 1).to_string(), "2026-12-24 23:59");
        for wrong in [
            "",
            "2026-12-25",
            "2026-02-30 10:00",
            "2026-12-25 24:00",
            "2026-12-25 15:60",
            "2026-12-25 15:00:00",
        ] {
            assert!(wrong.parse::<Moment>().is_err(), "{wrong}");
        }
    }
}
