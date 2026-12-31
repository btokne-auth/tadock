//! What TaDock knows about the user's own calendar, and the links and files it makes for it.

use tadock_core::calendar::{
    App, Event, Stand, Step, added, file, google_day, google_link, plan, read, sketch, stand, write,
};
use tadock_core::zone::{Change, MANILA, Zone};
use tadock_core::{Day, Moment, Repeat};

fn at(text: &str) -> Moment {
    text.parse().unwrap()
}

fn event(name: &str, when: &str, repeat: Repeat) -> Event {
    let at = at(when);
    let date = at.day().parts().2;
    Event { app: App::Google, name: name.into(), at, repeat, date, id: String::new(), version: 0 }
}

fn once(when: &str) -> Event {
    event("Interview", when, Repeat::Once)
}

fn manila() -> Zone {
    Zone { name: MANILA.0.into(), ahead: 480, summer: None, here: Some(MANILA.1) }
}

/// Turns every %26 back into &.
fn decoded(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.as_bytes();
    while let Some((first, more)) = rest.split_first() {
        if *first == b'%' {
            bytes.push(u8::from_str_radix(std::str::from_utf8(&more[..2]).unwrap(), 16).unwrap());
            rest = &more[2..];
        } else {
            bytes.push(*first);
            rest = more;
        }
    }
    String::from_utf8(bytes).unwrap()
}

/// The page of the calendar that this opens in the end, and what is filled in there.
fn page(link: &str) -> (String, Vec<(String, String)>) {
    let page =
        decoded(link.strip_prefix("https://accounts.google.com/ServiceLogin?service=cl&continue=").unwrap());
    let (page, parts) = page.split_once('?').unwrap_or((&page, ""));
    let parts = parts.split('&').filter_map(|part| part.split_once('='));
    (page.into(), parts.map(|(name, value)| (name.into(), decoded(value))).collect())
}

const TODAY: &str = "2026-12-30 17:20";

/// The steps in short: "+16:00" adds one, and "-14:00" removes one.
fn steps(known: &[Event], now: Option<&Event>) -> String {
    let time = |event: &Event| event.at.to_string()[11..].to_string();
    let step = |step: &Step| match step {
        Step::Add(event) => format!("+{}", time(event)),
        Step::Remove(event) => format!("-{}", time(event)),
    };
    plan(known, now).iter().map(step).collect::<Vec<_>>().join(" ")
}

#[test]
fn what_is_left_to_do() {
    let (two, four, six) = (once("2026-12-31 14:00"), once("2026-12-31 16:00"), once("2026-12-31 18:00"));
    let renamed = event("Interview, Room 205", "2026-12-31 14:00", Repeat::Once);
    let weekly = event("Interview", "2026-12-31 14:00", Repeat::Weekly);
    for (known, now, wanted, what) in [
        (vec![], Some(&two), "", "it was never added"),
        (vec![&two], Some(&two), "", "nothing changed"),
        (vec![&two], Some(&four), "+16:00 -14:00", "another time"),
        (vec![&two], Some(&renamed), "-14:00 +14:00", "another name, so the old one goes first"),
        (vec![&two], Some(&weekly), "-14:00 +14:00", "it repeats now"),
        (vec![&weekly], Some(&two), "-14:00 +14:00", "it doesn't repeat anymore"),
        (vec![&two, &four], Some(&four), "-14:00", "the old one is still there"),
        (vec![&two, &four], Some(&six), "+18:00 -14:00 -16:00", "stopped halfway, and changed again"),
        (vec![&two, &four], Some(&two), "-16:00", "stopped halfway, and changed back"),
        (vec![&two], None, "-14:00", "it's gone"),
        (vec![&two, &four], None, "-14:00 -16:00", "gone after it was only done halfway"),
        (vec![], None, "", "gone, and never added"),
    ] {
        let known: Vec<Event> = known.into_iter().cloned().collect();
        assert_eq!(steps(&known, now), wanted, "{what}");
    }
}

#[test]
fn what_repeats_moves_on_by_itself() {
    // It was ticked every day since, so the reminder is a week further than what was added.
    for repeat in [Repeat::Daily, Repeat::Weekdays, Repeat::Weekly] {
        let (then, now) =
            (event("Vitamins", "2026-12-23 07:00", repeat), event("Vitamins", "2026-12-30 07:00", repeat));
        assert!(then.same(&now), "{repeat:?}");
        assert!(!then.same(&event("Vitamins", "2026-12-30 07:30", repeat)), "{repeat:?}");
        assert!(!then.is_over(at(TODAY)), "{repeat:?}");
    }
    let friday = event("Vitamins", "2027-01-01 07:00", Repeat::Weekly);
    assert!(!event("Vitamins", "2026-12-23 07:00", Repeat::Weekly).same(&friday));
    // The 31st is the 28th in February.
    let rent = Event { date: 31, ..event("Rent", "2027-02-28 08:00", Repeat::Monthly) };
    assert!(event("Rent", "2026-12-31 08:00", Repeat::Monthly).same(&rent));
    assert!(!event("Rent", "2027-01-28 08:00", Repeat::Monthly).same(&rent));
    // What comes once is over after its time.
    assert!(once(TODAY).is_over(at(TODAY)) && !once("2026-12-30 17:21").is_over(at(TODAY)));
}

#[test]
fn the_row_on_the_calendar_screen() {
    let today = at(TODAY).day();
    let (two, four) = (once("2026-12-31 14:00"), once("2026-12-31 16:00"));
    let daily = event("Interview", "2026-12-28 14:00", Repeat::Daily);
    let thursdays = event("Interview", "2026-12-31 14:00", Repeat::Weekly);
    for (known, now, wanted) in [
        (vec![&two], &four, "for 2 PM"),
        (vec![&two], &once("2027-01-04 14:00"), "for tomorrow, 2 PM"),
        (vec![&once("2026-12-30 20:30")], &four, "for today, 8:30 PM"),
        (vec![&once("2027-01-04 14:00")], &four, "for Mon, Jan 4, 2027, 2 PM"),
        (vec![&two], &event("Interview, Room 205", "2026-12-31 14:00", Repeat::Once), "with the old name"),
        (vec![&daily], &event("Vitamins", "2026-12-31 14:00", Repeat::Daily), "with the old name"),
        (vec![&two], &thursdays, "for one day only"),
        (vec![&daily], &two, "to repeat"),
        (vec![&daily], &event("Interview", "2026-12-31 15:00", Repeat::Daily), "for every day, 2 PM"),
        (vec![&thursdays], &daily, "for every Thu, 2 PM"),
        (vec![&two, &four], &once("2026-12-31 18:00"), "for 2 PM and 4 PM"),
        (vec![&event("Interview", "2026-12-31 14:00", Repeat::Monthly)], &four, "for every 31st, 2 PM"),
    ] {
        let known: Vec<Event> = known.into_iter().cloned().collect();
        assert_eq!(added(&known, now, today), wanted);
        assert_eq!(stand(&known, now), Stand::Differs, "{wanted}");
    }
    assert_eq!(stand(&[], &two), Stand::Missing);
    assert_eq!(stand(std::slice::from_ref(&two), &two), Stand::Same);
    assert_eq!(stand(&[two.clone(), four.clone()], &four), Stand::Leftover);
}

#[test]
fn the_small_calendar_in_the_question() {
    let rows = |known: &[&Event], new: Option<&Event>| {
        let known: Vec<Event> = known.iter().map(|event| (*event).clone()).collect();
        let sketch = sketch(&known, new, at(TODAY)).unwrap();
        let row = |row: &tadock_core::calendar::Row| {
            let (day, number) = &row.day;
            let (old, crossed) =
                (if row.old { " old" } else { "" }, if row.crossed { " crossed" } else { "" });
            format!("{day}{number} {} {}{old}{crossed}", row.time, row.often)
        };
        let rows: Vec<String> = sketch.rows.iter().map(row).collect();
        format!("{} | {} to {}, {}", rows.join(", "), sketch.from, sketch.to, sketch.moves)
    };
    let (two, four, nine) = (once("2026-12-31 14:00"), once("2026-12-31 16:00"), once("2026-12-31 09:00"));
    assert_eq!(rows(&[&two], Some(&four)), "Thu31 2:00 PM  old crossed,  4:00 PM  | 0 to 1, true");
    assert_eq!(rows(&[&two], Some(&nine)), "Thu31 9:00 AM ,  2:00 PM  old crossed | 1 to 0, true");
    let friday = once("2027-01-01 14:00");
    assert_eq!(rows(&[&two], Some(&friday)), "Thu31 2:00 PM  old crossed, Fri1 2:00 PM  | 0 to 1, true");
    assert_eq!(rows(&[&two], None), "Thu31 2:00 PM  old | 0 to 0, false");
    // Far away, so it says which month.
    let later = once("2027-01-31 14:00");
    assert_eq!(rows(&[&two], Some(&later)), "Dec31 2:00 PM  old crossed, Jan31 2:00 PM  | 0 to 1, true");
    // The same time, so nothing is crossed out: only the name or the repeat is another one.
    let weekly = event("Interview", "2026-12-31 14:00", Repeat::Weekly);
    assert_eq!(rows(&[&two], Some(&weekly)), "Thu31 2:00 PM once old,  2:00 PM every Thu | 0 to 1, true");
    // The right one is there, and an old one, too. Only that one is taken out.
    assert_eq!(rows(&[&two, &four], Some(&four)), "Thu31 2:00 PM  old,  4:00 PM  | 0 to 0, false");
    // Something that repeats shows the next time it comes, and not the first.
    let daily = event("Vitamins", "2026-12-01 07:00", Repeat::Daily);
    let later = event("Vitamins", "2026-12-31 08:00", Repeat::Daily);
    assert_eq!(
        rows(&[&daily], Some(&later)),
        "Thu31 7:00 AM every day old crossed,  8:00 AM every day | 0 to 1, true"
    );
    // Only the newest ones, or the card would be higher than the screen.
    let many: Vec<Event> = (6..14).map(|hour| once(&format!("2026-12-31 {hour:02}:00"))).collect();
    let many: Vec<&Event> = many.iter().collect();
    assert!(rows(&many, Some(&four)).starts_with("Thu31 11:00 AM"), "{}", rows(&many, Some(&four)));
    assert_eq!(sketch(&[], Some(&two), at(TODAY)), None);
    assert_eq!(sketch(std::slice::from_ref(&two), Some(&two), at(TODAY)), None);
}

#[test]
fn saved_and_read_again() {
    let file = Event { app: App::Other, id: "9f2c".into(), version: 3, ..once("2026-12-31 14:00") };
    let all = [event("Rent & water #2", "2027-01-31 08:00", Repeat::Monthly), file];
    let saved = write(&all);
    assert_eq!(read(&saved), all);
    assert_eq!(saved.lines().next(), Some("google\t2027-01-31 08:00\tmonthly\t31\t0\t\tRent & water #2"));
    assert_eq!(read(""), []);
    // Something from a newer TaDock is left out, and the rest is still there.
    assert_eq!(read(&format!("ours\t2027-01-31 08:00\tonce\t31\t0\t\tRent\nnonsense\n{saved}")), all);
}

#[test]
fn a_link_for_google() {
    let today = at(TODAY).day();
    let link =
        google_link(&event("Interview & Room 204", "2026-12-31 14:00", Repeat::Once), &manila(), today);
    let part = |name: &str, value: &str| (name.to_string(), value.to_string());
    let details = "Added from TaDock on Dec 30.\nChanges in TaDock don’t show up here by themselves.";
    // Pau tried a link with these dates, and it was right (Dec 30).
    let wanted = vec![
        part("action", "TEMPLATE"),
        part("text", "Interview & Room 204"),
        part("dates", "20261231T060000Z/20261231T063000Z"),
        part("details", details),
    ];
    assert_eq!(page(&link), ("https://calendar.google.com/calendar/render".into(), wanted));
    // Whatever is in a name arrives like that, and never becomes another part of the link.
    for name in ["50% off? a=b&c=d #1", "Añejo + niño", "Kape ☕ with 田中", "\"quotes\" <b> \\ / : ;", "%26"]
    {
        let (_, parts) = page(&google_link(&event(name, "2026-12-31 14:00", Repeat::Once), &manila(), today));
        assert_eq!((parts.len(), &parts[1]), (4, &part("text", name)));
    }
    // Windows doesn't open a very long one. The name loses its end, and nothing else.
    for letter in ["a", "ñ", "☕", "🐈"] {
        let long = event(&letter.repeat(3000), "2026-12-31 14:00", Repeat::Daily);
        let link = google_link(&long, &manila(), today);
        let (_, parts) = page(&link);
        assert!((1980..=2000).contains(&link.len()), "{letter}: {}", link.len());
        assert!(parts[1].1.ends_with(&format!("{letter}…")) && parts.len() == 6 && parts[5].1 == details);
    }
    // Only what repeats needs the time zone, because then it follows the clock of this place.
    let daily = event("Interview", "2026-12-31 14:00", Repeat::Daily);
    let (_, parts) = page(&google_link(&daily, &manila(), today));
    assert_eq!(parts[3..5], [part("recur", "RRULE:FREQ=DAILY"), part("ctz", "Asia/Manila")]);
    // One that is too new for the list: the time is still right, because it's in UTC.
    let new = Zone { name: "Mars Standard Time".into(), here: None, ..manila() };
    let (_, parts) = page(&google_link(&daily, &new, today));
    assert!(parts.iter().all(|(name, _)| name != "ctz"));
    assert_eq!(parts[2].1, "20261231T060000Z/20261231T063000Z");
    assert_eq!(
        page(&google_day(Day::new(2027, 1, 4).unwrap())).0,
        "https://calendar.google.com/calendar/r/day/2027/1/4"
    );
}

#[test]
fn every_repeat_has_a_rule() {
    let today = at(TODAY).day();
    let rule = |event: &Event| {
        let (_, parts) = page(&google_link(event, &manila(), today));
        parts.into_iter().find(|(name, _)| name == "recur").map(|(_, rule)| rule)
    };
    for (repeat, when, wanted) in [
        (Repeat::Once, "2026-12-31 14:00", None),
        (Repeat::Daily, "2026-12-31 14:00", Some("RRULE:FREQ=DAILY")),
        (Repeat::Weekdays, "2026-12-31 14:00", Some("RRULE:FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR")),
        (Repeat::Weekly, "2026-12-31 14:00", Some("RRULE:FREQ=WEEKLY;BYDAY=TH")),
        (Repeat::Monthly, "2027-01-15 14:00", Some("RRULE:FREQ=MONTHLY;BYMONTHDAY=15")),
        (Repeat::Monthly, "2027-01-30 14:00", Some("RRULE:FREQ=MONTHLY;BYMONTHDAY=28,29,30;BYSETPOS=-1")),
        (Repeat::Monthly, "2026-12-31 14:00", Some("RRULE:FREQ=MONTHLY;BYMONTHDAY=-1")),
    ] {
        assert_eq!(rule(&event("Rent", when, repeat)).as_deref(), wanted, "{when}");
    }
    let file = |when: &str| {
        file(&Event { app: App::Other, ..event("Rent", when, Repeat::Monthly) }, &manila(), at(TODAY))
    };
    assert!(file("2027-01-30 14:00").contains("RRULE:FREQ=MONTHLY;BYMONTHDAY=30\r\n"));
    assert!(file("2027-01-31 14:00").contains("RRULE:FREQ=MONTHLY;BYMONTHDAY=-1\r\n"));
}

#[test]
fn a_file_for_other_calendars() {
    let interview = Event { app: App::Other, id: "9f2c".into(), version: 1, ..once("2026-12-31 14:00") };
    let wanted = [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "PRODID:-//TaDock//TaDock//EN",
        "METHOD:PUBLISH",
        "BEGIN:VEVENT",
        "UID:9f2c@tadock",
        "SEQUENCE:1",
        "DTSTAMP:20261230T092000Z",
        "DTSTART:20261231T060000Z",
        "DTEND:20261231T063000Z",
        "SUMMARY:Interview",
        "DESCRIPTION:Added from TaDock on Dec 30.\\nChanges in TaDock don’t show up",
        "  here by themselves.",
        "BEGIN:VALARM",
        "ACTION:DISPLAY",
        "DESCRIPTION:Interview",
        "TRIGGER:PT0S",
        "END:VALARM",
        "END:VEVENT",
        "END:VCALENDAR",
        "",
    ];
    assert_eq!(file(&interview, &manila(), at(TODAY)), wanted.join("\r\n"));
    // What repeats follows the clock of this place, also after it changes for summer time.
    let sunday = |month, week, hour: u32| Change { month, week, weekday: 0, minute: hour * 60 };
    let summer = Some((sunday(3, 2, 2), sunday(11, 1, 2), 60));
    let new_york = Zone { name: "Eastern Standard Time".into(), ahead: -300, summer, here: None };
    let daily = Event { repeat: Repeat::Daily, ..interview.clone() };
    let text = file(&daily, &new_york, at(TODAY));
    assert!(text.contains("DTSTART;TZID=America/New_York:20261231T140000\r\n"), "{text}");
    assert!(
        text.contains("BEGIN:VTIMEZONE\r\nTZID:America/New_York\r\n")
            && text.contains("RRULE:FREQ=DAILY\r\n")
    );
    // Long names go on in the next line, and no letter is cut in half.
    let long = Event { name: "Kape, tinapay; at 田中さん \\ 🐈 ".repeat(9).trim().into(), ..interview };
    let text = file(&long, &manila(), at(TODAY));
    assert!(text.lines().all(|line| line.len() <= 75), "{text}");
    let whole = text.replace("\r\n ", "");
    let name = whole.lines().find_map(|line| line.strip_prefix("SUMMARY:")).unwrap();
    let plain = name.replace("\\,", ",").replace("\\;", ";").replace("\\\\", "\\");
    assert_eq!(plain, long.name);
}
