//! How often a reminder comes back.

use crate::clock::Moment;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Repeat {
    #[default]
    Once,
    Daily,
    Weekdays,
    Weekly,
    Monthly,
}

impl Repeat {
    pub const ALL: [Repeat; 5] =
        [Repeat::Once, Repeat::Daily, Repeat::Weekdays, Repeat::Weekly, Repeat::Monthly];

    /// The word saved in the file.
    pub fn word(self) -> &'static str {
        match self {
            Repeat::Once => "once",
            Repeat::Daily => "daily",
            Repeat::Weekdays => "weekdays",
            Repeat::Weekly => "weekly",
            Repeat::Monthly => "monthly",
        }
    }

    pub fn from_word(word: &str) -> Option<Repeat> {
        Repeat::ALL.into_iter().find(|r| r.word() == word)
    }

    /// The next time after `this` one that is still ahead. If a few were missed, it skips them, so the
    /// reminder shows once and not once per day.
    ///
    /// `date` is the day of the month it was made for. Without it, a reminder on the 31st would become
    /// the 28th in February and then stay there.
    pub fn next(self, this: Moment, date: u32, now: Moment) -> Option<Moment> {
        let after = this.max(now);
        let on = |day| Moment::new(day, this.minute());
        // Jump close to today first, so a reminder from years ago doesn't have to walk all the way.
        let behind = this.day().until(after.day()).max(0);
        match self {
            Repeat::Once => None,
            Repeat::Daily | Repeat::Weekdays => (0..)
                .map(|n| this.day().plus(behind + n))
                .filter(|day| self == Repeat::Daily || !day.is_weekend())
                .map(on)
                .find(|m| *m > after),
            Repeat::Weekly => (0..).map(|n| on(this.day().plus(behind / 7 * 7 + n * 7))).find(|m| *m > after),
            Repeat::Monthly => {
                let (y1, m1, _) = this.day().parts();
                let (y2, m2, _) = after.day().parts();
                let behind = (y2 - y1) * 12 + m2 as i32 - m1 as i32;
                (0..).map(|n| on(this.day().in_months(behind + n, date))).find(|m| *m > after)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Moment {
        text.parse().unwrap()
    }

    #[test]
    fn next_ones() {
        // what repeats, the one just finished, its date, the time now, the next one
        for (repeat, this, date, now, next) in [
            (Repeat::Daily, "2026-12-24 09:00", 24, "2026-12-24 09:05", "2026-12-25 09:00"),
            (Repeat::Daily, "2026-12-24 09:00", 24, "2026-12-24 08:00", "2026-12-25 09:00"), // ticked early
            (Repeat::Daily, "2026-12-20 09:00", 20, "2026-12-24 14:00", "2026-12-25 09:00"), // missed four
            (Repeat::Daily, "2026-12-20 16:00", 20, "2026-12-24 14:00", "2026-12-24 16:00"),
            (Repeat::Weekdays, "2026-12-25 09:30", 25, "2026-12-25 10:00", "2026-12-28 09:30"), // over the weekend
            (Repeat::Weekdays, "2026-12-24 09:30", 24, "2026-12-26 10:00", "2026-12-28 09:30"),
            (Repeat::Weekly, "2026-12-25 17:00", 25, "2026-12-25 17:01", "2027-01-01 17:00"),
            (Repeat::Weekly, "2026-12-04 17:00", 4, "2026-12-24 12:00", "2026-12-25 17:00"),
            (Repeat::Monthly, "2026-12-25 08:00", 25, "2026-12-25 09:00", "2027-01-25 08:00"),
            (Repeat::Monthly, "2026-01-31 08:00", 31, "2026-01-31 09:00", "2026-02-28 08:00"), // short month
            (Repeat::Monthly, "2026-02-28 08:00", 31, "2026-02-28 09:00", "2026-03-31 08:00"), // and back again
            (Repeat::Monthly, "2027-12-31 08:00", 31, "2028-02-10 09:00", "2028-02-29 08:00"),
            (Repeat::Monthly, "2020-03-05 08:00", 5, "2026-12-24 09:00", "2027-01-05 08:00"), // years later
        ] {
            assert_eq!(repeat.next(at(this), date, at(now)), Some(at(next)), "{repeat:?} {this} at {now}");
        }
        assert_eq!(Repeat::Once.next(at("2026-12-24 09:00"), 24, at("2026-12-24 09:05")), None);
    }

    #[test]
    fn words_go_there_and_back() {
        for r in Repeat::ALL {
            assert_eq!(Repeat::from_word(r.word()), Some(r));
        }
        assert_eq!(Repeat::from_word("yearly"), None);
    }
}
