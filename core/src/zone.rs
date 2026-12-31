//! Where the laptop is: how far its clock is ahead, and when it changes for summer time.
//!
//! A reminder doesn't need this, because it just follows the clock. A calendar does: it also shows on other devices, and
//! those can be somewhere else.

use crate::clock::{Day, Moment, days_in};

/// When a clock changes every year, like "the last Sunday of March at 2:00".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Change {
    pub month: u32,
    /// 1 is the first one in that month, and 5 is always the last.
    pub week: u32,
    /// 0 is Sunday.
    pub weekday: u32,
    pub minute: u32,
}

impl Change {
    fn in_year(self, year: i32) -> Moment {
        let day = |date| Day::new(year, self.month, date).expect("every month has this day");
        let first = 1 + (self.weekday + 7 - day(1).weekday()) % 7;
        let date = first + (self.week.clamp(1, 5) - 1) * 7;
        Moment::new(day(if date > days_in(year, self.month) { date - 7 } else { date }), self.minute)
    }

    /// The way a calendar file says it. -1 is the last one.
    fn rule(self) -> String {
        let week = if self.week >= 5 { "-1".into() } else { self.week.max(1).to_string() };
        format!("FREQ=YEARLY;BYMONTH={};BYDAY={week}{}", self.month, SHORT[self.weekday as usize % 7])
    }
}

/// The days of the week in a calendar file.
pub const SHORT: [&str; 7] = ["SU", "MO", "TU", "WE", "TH", "FR", "SA"];

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Zone {
    /// What Windows calls it: "Singapore Standard Time".
    pub name: String,
    /// So many minutes ahead of UTC, without summer time.
    pub ahead: i32,
    /// When summer time starts, when it's over, and how many minutes it adds. Both are what the clock says right
    /// before it changes.
    pub summer: Option<(Change, Change, i32)>,
    /// What it's called right here, if Windows' name is about another place with the same clock.
    pub here: Option<&'static str>,
}

/// Windows has the Philippines in the time zone of Singapore. A calendar shows the name, and nobody there would know why
/// it says that.
pub const MANILA: (&str, &str) = ("Singapore Standard Time", "Asia/Manila");

impl Zone {
    /// The same moment on the clock of UTC.
    pub fn utc(&self, at: Moment) -> Moment {
        at.plus(-i64::from(self.ahead + self.added(at)))
    }

    fn added(&self, at: Moment) -> i32 {
        let Some((from, until, more)) = self.summer else { return 0 };
        let year = at.day().parts().0;
        let (from, until) = (from.in_year(year), until.in_year(year));
        // South of the equator, summer goes over New Year.
        let summer = if from < until { (from..until).contains(&at) } else { !(until..from).contains(&at) };
        if summer { more } else { 0 }
    }

    /// The name that everyone else uses: "Asia/Singapore". None if this is a new one.
    pub fn known_as(&self) -> Option<&'static str> {
        let name = self.name.strip_suffix(" Standard Time").unwrap_or(&self.name);
        let known =
            || NAMES.split(';').filter_map(|pair| pair.split_once('=')).find(|(ours, _)| *ours == name);
        self.here.or_else(|| known().map(|(_, all)| all))
    }

    /// What it's called in a calendar file, where any name will do.
    pub fn id(&self) -> &str {
        self.known_as().unwrap_or(if self.name.is_empty() { "Local" } else { &self.name })
    }

    /// The lines that explain it in a calendar file, so it's right wherever that is opened.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec!["BEGIN:VTIMEZONE".into(), format!("TZID:{}", self.id())];
        let mut part = |name: &str, change: Option<Change>, before: i32, after: i32| {
            lines.push(format!("BEGIN:{name}"));
            // Any year before the first event will do.
            lines.push(match change {
                Some(change) => format!("DTSTART:{}", stamp(change.in_year(1970))),
                None => "DTSTART:19700101T000000".into(),
            });
            lines.extend(change.map(|change| format!("RRULE:{}", change.rule())));
            lines.push(format!("TZOFFSETFROM:{}", offset(before)));
            lines.push(format!("TZOFFSETTO:{}", offset(after)));
            lines.push(format!("END:{name}"));
        };
        match self.summer {
            Some((from, until, more)) => {
                part("STANDARD", Some(until), self.ahead + more, self.ahead);
                part("DAYLIGHT", Some(from), self.ahead, self.ahead + more);
            }
            None => part("STANDARD", None, self.ahead, self.ahead),
        }
        lines.push("END:VTIMEZONE".into());
        lines
    }
}

/// "20261231T140000"
pub fn stamp(at: Moment) -> String {
    let ((year, month, day), minute) = (at.day().parts(), at.minute());
    format!("{year:04}{month:02}{day:02}T{:02}{:02}00", minute / 60, minute % 60)
}

/// "+0800"
fn offset(minutes: i32) -> String {
    let (sign, minutes) = (if minutes < 0 { '-' } else { '+' }, minutes.abs());
    format!("{sign}{:02}{:02}", minutes / 60, minutes % 60)
}

/// What Windows calls every time zone, without "Standard Time", and what everyone else calls it. From the Unicode CLDR.
const NAMES: &str = "\
    AUS Central=Australia/Darwin;AUS Eastern=Australia/Sydney;Afghanistan=Asia/Kabul;\
    Alaskan=America/Anchorage;Alberta=America/Edmonton;Aleutian=America/Adak;Altai=Asia/Barnaul;\
    Arab=Asia/Riyadh;Arabian=Asia/Dubai;Arabic=Asia/Baghdad;Argentina=America/Buenos_Aires;\
    Astrakhan=Europe/Astrakhan;Atlantic=America/Halifax;Aus Central W.=Australia/Eucla;\
    Azerbaijan=Asia/Baku;Azores=Atlantic/Azores;Bahia=America/Bahia;Bangladesh=Asia/Dhaka;\
    Belarus=Europe/Minsk;Bougainville=Pacific/Bougainville;British Columbia=America/Vancouver;\
    Canada Central=America/Regina;Cape Verde=Atlantic/Cape_Verde;Caucasus=Asia/Yerevan;\
    Cen. Australia=Australia/Adelaide;Central America=America/Guatemala;Central Asia=Asia/Bishkek;\
    Central Brazilian=America/Cuiaba;Central Europe=Europe/Budapest;Central European=Europe/Warsaw;\
    Central Pacific=Pacific/Guadalcanal;Central=America/Chicago;\
    Central Standard Time (Mexico)=America/Mexico_City;Chatham Islands=Pacific/Chatham;\
    China=Asia/Shanghai;Cuba=America/Havana;Dateline=Etc/GMT+12;E. Africa=Africa/Nairobi;\
    E. Australia=Australia/Brisbane;E. Europe=Europe/Chisinau;E. South America=America/Sao_Paulo;\
    Easter Island=Pacific/Easter;Eastern=America/New_York;Eastern Standard Time (Mexico)=America/Cancun;\
    Egypt=Africa/Cairo;Ekaterinburg=Asia/Yekaterinburg;FLE=Europe/Kiev;Fiji=Pacific/Fiji;\
    GMT=Europe/London;GTB=Europe/Bucharest;Georgian=Asia/Tbilisi;Greenland=America/Godthab;\
    Greenwich=Atlantic/Reykjavik;Haiti=America/Port-au-Prince;Hawaiian=Pacific/Honolulu;\
    India=Asia/Calcutta;Iran=Asia/Tehran;Israel=Asia/Jerusalem;Jordan=Asia/Amman;\
    Kaliningrad=Europe/Kaliningrad;Korea=Asia/Seoul;Libya=Africa/Tripoli;\
    Line Islands=Pacific/Kiritimati;Lord Howe=Australia/Lord_Howe;Magadan=Asia/Magadan;\
    Magallanes=America/Punta_Arenas;Manitoba=America/Winnipeg;Marquesas=Pacific/Marquesas;\
    Mauritius=Indian/Mauritius;Middle East=Asia/Beirut;Montevideo=America/Montevideo;\
    Morocco=Africa/Casablanca;Mountain=America/Denver;Mountain Standard Time (Mexico)=America/Mazatlan;\
    Myanmar=Asia/Rangoon;N. Central Asia=Asia/Novosibirsk;Namibia=Africa/Windhoek;Nepal=Asia/Katmandu;\
    New Zealand=Pacific/Auckland;Newfoundland=America/St_Johns;Norfolk=Pacific/Norfolk;\
    North Asia East=Asia/Irkutsk;North Asia=Asia/Krasnoyarsk;North Korea=Asia/Pyongyang;Omsk=Asia/Omsk;\
    Pacific SA=America/Santiago;Pacific=America/Los_Angeles;\
    Pacific Standard Time (Mexico)=America/Tijuana;Pakistan=Asia/Karachi;Paraguay=America/Asuncion;\
    Qyzylorda=Asia/Qyzylorda;Romance=Europe/Paris;Russia Time Zone 10=Asia/Srednekolymsk;\
    Russia Time Zone 11=Asia/Kamchatka;Russia Time Zone 3=Europe/Samara;Russian=Europe/Moscow;\
    SA Eastern=America/Cayenne;SA Pacific=America/Bogota;SA Western=America/La_Paz;SE Asia=Asia/Bangkok;\
    Saint Pierre=America/Miquelon;Sakhalin=Asia/Sakhalin;Samoa=Pacific/Apia;Sao Tome=Africa/Sao_Tome;\
    Saratov=Europe/Saratov;Singapore=Asia/Singapore;South Africa=Africa/Johannesburg;\
    South Sudan=Africa/Juba;Sri Lanka=Asia/Colombo;Sudan=Africa/Khartoum;Syria=Asia/Damascus;\
    Taipei=Asia/Taipei;Tasmania=Australia/Hobart;Tocantins=America/Araguaina;Tokyo=Asia/Tokyo;\
    Tomsk=Asia/Tomsk;Tonga=Pacific/Tongatapu;Transbaikal=Asia/Chita;Turkey=Europe/Istanbul;\
    Turks And Caicos=America/Grand_Turk;US Eastern=America/Indianapolis;US Mountain=America/Phoenix;\
    UTC=Etc/UTC;UTC+12=Etc/GMT-12;UTC+13=Etc/GMT-13;UTC-02=Etc/GMT+2;UTC-08=Etc/GMT+8;UTC-09=Etc/GMT+9;\
    UTC-11=Etc/GMT+11;Ulaanbaatar=Asia/Ulaanbaatar;Venezuela=America/Caracas;\
    Vladivostok=Asia/Vladivostok;Volgograd=Europe/Volgograd;W. Australia=Australia/Perth;\
    W. Central Africa=Africa/Lagos;W. Europe=Europe/Berlin;W. Mongolia=Asia/Hovd;\
    West Asia=Asia/Tashkent;West Bank=Asia/Hebron;West Pacific=Pacific/Port_Moresby;\
    Yakutsk=Asia/Yakutsk;Yukon=America/Whitehorse";

#[cfg(test)]
mod tests {
    use super::*;

    const fn change(month: u32, week: u32, weekday: u32, hour: u32) -> Change {
        Change { month, week, weekday, minute: hour * 60 }
    }

    fn zone(name: &str, ahead: i32, summer: Option<(Change, Change, i32)>) -> Zone {
        Zone { name: name.into(), ahead, summer, here: None }
    }

    #[test]
    fn the_same_moment_in_utc() {
        let manila = zone("Singapore Standard Time", 480, None);
        let new_york =
            zone("Eastern Standard Time", -300, Some((change(3, 2, 0, 2), change(11, 1, 0, 2), 60)));
        let berlin = zone("W. Europe Standard Time", 60, Some((change(3, 5, 0, 2), change(10, 5, 0, 3), 60)));
        let sydney =
            zone("AUS Eastern Standard Time", 600, Some((change(10, 1, 0, 2), change(4, 1, 0, 3), 60)));
        for (zone, here, utc) in [
            (&manila, "2026-12-31 14:00", "2026-12-31 06:00"),
            (&manila, "2027-01-01 07:00", "2026-12-31 23:00"),
            (&new_york, "2026-12-31 14:00", "2026-12-31 19:00"),
            (&new_york, "2027-03-14 01:59", "2027-03-14 06:59"),
            (&new_york, "2027-03-14 03:00", "2027-03-14 07:00"), // an hour is missing that night
            (&new_york, "2027-07-01 14:00", "2027-07-01 18:00"),
            (&new_york, "2027-11-07 02:00", "2027-11-07 07:00"),
            (&berlin, "2027-03-28 03:00", "2027-03-28 01:00"),
            (&berlin, "2027-10-30 12:00", "2027-10-30 10:00"),
            (&berlin, "2027-10-31 12:00", "2027-10-31 11:00"),
            (&sydney, "2026-12-31 14:00", "2026-12-31 03:00"),
            (&sydney, "2027-07-01 14:00", "2027-07-01 04:00"),
            (&sydney, "2027-04-04 12:00", "2027-04-04 02:00"),
        ] {
            assert_eq!(zone.utc(here.parse().unwrap()).to_string(), utc, "{here} in {}", zone.name);
        }
        assert_eq!(manila.known_as(), Some("Asia/Singapore"));
        assert_eq!(Zone { here: Some(MANILA.1), ..manila }.known_as(), Some("Asia/Manila"));
        assert_eq!(zone("Mars Standard Time", 0, None).known_as(), None);
        assert_eq!(zone("Mars Standard Time", 0, None).id(), "Mars Standard Time");
    }

    #[test]
    fn explained_in_a_file() {
        let manila = zone("Singapore Standard Time", 480, None).lines().join("\n");
        assert!(manila.contains("TZID:Asia/Singapore\nBEGIN:STANDARD\nDTSTART:19700101T000000"), "{manila}");
        assert!(manila.contains("TZOFFSETFROM:+0800\nTZOFFSETTO:+0800"), "{manila}");
        let summer = Some((change(3, 5, 0, 2), change(10, 5, 0, 3), 60));
        let berlin = zone("W. Europe Standard Time", 60, summer).lines().join("\n");
        assert!(
            berlin.contains("DTSTART:19701025T030000\nRRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU"),
            "{berlin}"
        );
        assert!(
            berlin.contains("DTSTART:19700329T020000\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU"),
            "{berlin}"
        );
        assert!(zone("Nepal Standard Time", 345, None).lines().contains(&"TZOFFSETTO:+0545".into()));
        assert!(zone("Marquesas Standard Time", -570, None).lines().contains(&"TZOFFSETTO:-0930".into()));
    }

    #[test]
    fn every_name_is_there_once() {
        let names: Vec<_> = NAMES.split(';').map(|pair| pair.split_once('=').expect(pair)).collect();
        assert_eq!(names.len(), 142);
        assert!(
            names.is_sorted_by(|a, b| a.0 != b.0)
                && names.iter().all(|(a, b)| a.trim() == *a && b.contains('/'))
        );
        for (windows, all) in
            [("UTC", "Etc/UTC"), ("Tokyo Standard Time", "Asia/Tokyo"), ("UTC-11", "Etc/GMT+11")]
        {
            assert_eq!(zone(windows, 0, None).known_as(), Some(all));
        }
    }
}
