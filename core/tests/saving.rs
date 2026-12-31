//! Saves, changes, ticks and undoes reminders, the way the screens will.

use std::fs;
use std::path::{Path, PathBuf};
use tadock_core::calendar::{App, Event};
use tadock_core::store::{About, Draft, Opened, Past, Reminder, Shelved, Store, What};
use tadock_core::{Moment, Repeat, read};

fn at(text: &str) -> Moment {
    text.parse().unwrap()
}

fn now() -> Moment {
    at("2026-12-24 14:15")
}

/// Adds a line the way Quick add will.
fn add(store: &Store, line: &str) -> i64 {
    let heard = read(line, now());
    let draft = Draft {
        repeat: heard.repeat,
        date: heard.date,
        ..Draft::new(&heard.name, heard.when().expect("this line has no time"))
    };
    store.add(&draft).unwrap()
}

fn names(store: &Store) -> Vec<String> {
    store.waiting().unwrap().into_iter().map(|r| r.name).collect()
}

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("tadock-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// Windows doesn't delete a file that is still open, so close it first.
fn clean(folder: PathBuf, store: Store) {
    drop(store);
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_soonest_comes_first() {
    let store = Store::in_memory().unwrap();
    for line in ["pasa report bukas 3pm", "reply to Ana 5:30pm", "submit form 3pm", "dentist jan 5 9am"] {
        add(&store, line);
    }
    assert_eq!(names(&store), ["Submit form", "Reply to Ana", "Pasa report", "Dentist"]);
    assert_eq!(store.next_ring().unwrap(), Some(at("2026-12-24 15:00")));
}

#[test]
fn ticking_and_undoing() {
    let store = Store::in_memory().unwrap();
    let id = add(&store, "submit form 3pm");
    let before = store.get(id).unwrap().unwrap();
    let ticked = store.tick(id, now()).unwrap().unwrap();
    assert_eq!((ticked.next, names(&store).len()), (None, 0));
    assert_eq!(store.done_between(now().day(), now().day()).unwrap(), 1);
    assert_eq!(store.next_ring().unwrap(), None);
    store.untick(&ticked).unwrap();
    assert_eq!(store.get(id).unwrap().unwrap(), before);
    assert_eq!(store.done_between(now().day(), now().day()).unwrap(), 0);
    // Ticking something that isn't there does nothing.
    assert_eq!(store.tick(999, now()).unwrap(), None);
}

#[test]
fn repeating_ones_come_back() {
    let store = Store::in_memory().unwrap();
    let id = add(&store, "timesheet every friday 5pm");
    let ticked = store.tick(id, at("2026-12-25 17:05")).unwrap().unwrap();
    assert_eq!(ticked.next, Some(at("2027-01-01 17:00")));
    assert_eq!(store.get(id).unwrap().unwrap().when(), at("2027-01-01 17:00"));
    store.untick(&ticked).unwrap();
    assert_eq!(store.get(id).unwrap().unwrap().when(), at("2026-12-25 17:00"));
}

#[test]
fn the_31st_stays_the_31st() {
    let store = Store::in_memory().unwrap();
    let id = add(&store, "bayad renta tuwing katapusan 9am");
    let mut days = Vec::new();
    for _ in 0..5 {
        let when = store.get(id).unwrap().unwrap().when();
        days.push(when.to_string()[..10].to_string());
        store.tick(id, when.plus(5)).unwrap();
    }
    assert_eq!(days, ["2026-12-31", "2027-01-31", "2027-02-28", "2027-03-31", "2027-04-30"]);
}

#[test]
fn snoozing_does_not_move_the_schedule() {
    let store = Store::in_memory().unwrap();
    let id = add(&store, "vitamins every day 9am");
    let due = at("2026-12-25 09:00");
    let before = store.snooze(id, due.plus(30)).unwrap().unwrap();
    assert_eq!(store.get(id).unwrap().unwrap().when(), at("2026-12-25 09:30"));
    // Undo
    store.put(&before).unwrap();
    assert_eq!(store.get(id).unwrap().unwrap().when(), due);
    // Snooze again and finish it: tomorrow it's 9:00 again, not 9:30.
    store.snooze(id, due.plus(30)).unwrap();
    store.tick(id, due.plus(31)).unwrap();
    assert_eq!(store.get(id).unwrap().unwrap().when(), at("2026-12-26 09:00"));
}

#[test]
fn ringing_and_missed() {
    let store = Store::in_memory().unwrap();
    let a = add(&store, "water the plants 3pm");
    let b = add(&store, "call Leo 3pm");
    add(&store, "reply to Ana 5:30pm");
    assert!(store.ringing(at("2026-12-24 14:59")).unwrap().is_empty());
    let due: Vec<_> = store.ringing(at("2026-12-24 15:00")).unwrap().into_iter().map(|r| r.id).collect();
    assert_eq!(due, [a, b]);
    store.mark_told(a).unwrap();
    store.mark_told(b).unwrap();
    // They showed once, and still wait in the list.
    assert!(store.ringing(at("2026-12-24 15:10")).unwrap().is_empty());
    assert_eq!(names(&store).len(), 3);
    assert_eq!(store.next_ring().unwrap(), Some(at("2026-12-24 17:30")));
    // A snoozed one rings again.
    store.snooze(a, at("2026-12-24 15:20")).unwrap();
    assert_eq!(store.next_ring().unwrap(), Some(at("2026-12-24 15:20")));
    assert_eq!(store.ringing(at("2026-12-24 15:20")).unwrap()[0].id, a);
}

#[test]
fn changing() {
    let store = Store::in_memory().unwrap();
    let id = add(&store, "vitamins every day 3pm");
    store.snooze(id, at("2026-12-24 15:30")).unwrap();
    let snoozed = store.get(id).unwrap().unwrap();
    // A new name and note. The time in the screen is the snoozed one, and it stays snoozed.
    let mut draft = Draft {
        note: " After lunch ".into(),
        repeat: Repeat::Daily,
        ..Draft::new("Vitamin C", snoozed.when())
    };
    store.change(id, &draft).unwrap();
    let after = store.get(id).unwrap().unwrap();
    assert_eq!((after.name.as_str(), after.note.as_str()), ("Vitamin C", "After lunch"));
    assert_eq!((after.due, after.snoozed), (snoozed.due, snoozed.snoozed));
    // A new time replaces the snooze. An empty name keeps the old one.
    draft.name = "  ".into();
    draft.due = at("2026-12-24 20:00");
    let before = store.change(id, &draft).unwrap().unwrap();
    let after = store.get(id).unwrap().unwrap();
    assert_eq!(
        (after.name.as_str(), after.when(), after.snoozed),
        ("Vitamin C", at("2026-12-24 20:00"), None)
    );
    store.put(&before).unwrap();
    assert_eq!(store.get(id).unwrap().unwrap().when(), at("2026-12-24 15:30"));
    // Taking it away, and back.
    let gone = store.remove(id).unwrap().unwrap();
    assert!(names(&store).is_empty());
    store.put(&gone).unwrap();
    assert_eq!(names(&store), ["Vitamin C"]);
    // Nothing without a name.
    let id = store.add(&Draft::new("   ", at("2026-12-25 09:00"))).unwrap();
    assert_eq!(store.get(id).unwrap().unwrap().name, "Reminder");
}

/// A week of finished work: what, and when it was ticked.
fn with_history() -> Store {
    let store = Store::in_memory().unwrap();
    for (name, note, done) in [
        ("Old thing", "", "2026-12-10 09:00"),
        ("Reply to HR", "", "2026-12-21 10:00"),
        ("Book the meeting room", "3rd floor", "2026-12-23 09:00"),
        ("Team update", "", "2026-12-23 16:00"),
        ("Call the supplier", "100% paid", "2026-12-24 09:10"),
        ("Send the invoice", "", "2026-12-24 11:30"),
    ] {
        let id = store.add(&Draft { note: note.into(), ..Draft::new(name, at(done)) }).unwrap();
        store.tick(id, at(done)).unwrap();
    }
    store
}

#[test]
fn history() {
    let store = with_history();
    let find = |text: &str| -> Vec<String> {
        store.finished(text, now()).unwrap().into_iter().map(|f| f.name).collect()
    };
    assert_eq!(find("").len(), 6);
    assert_eq!(find("")[0], "Send the invoice"); // the newest first
    assert_eq!(find("invoice"), ["Send the invoice"]);
    assert_eq!(find("FLOOR"), ["Book the meeting room"]); // in the note
    assert_eq!(find("yesterday"), ["Team update", "Book the meeting room"]);
    assert_eq!(find("kahapon").len(), 2);
    assert_eq!(find("monday"), ["Reply to HR"]);
    assert_eq!(find("dec 10"), ["Old thing"]);
    assert_eq!(find("100%"), ["Call the supplier"]); // % is just a letter here
    assert!(find("_").is_empty() && find("zzz").is_empty());
    assert_eq!(store.count_finished("", now()).unwrap(), 6);
    assert_eq!(store.count_finished("yesterday", now()).unwrap(), 2);
    assert_eq!(store.done_between(now().day(), now().day()).unwrap(), 2);
    assert_eq!(store.done_between(now().day().plus(-6), now().day()).unwrap(), 5);
}

/// The rows the way the screen shows them.
fn rows(store: &Store, find: &str, skip: usize, most: usize) -> Vec<String> {
    let row = |past| match past {
        Past::Day(day, done) => format!("{} {done}", &Moment::new(day, 0).to_string()[..10]),
        Past::One(one) => format!("{}{}", if one.gone { "gone: " } else { "" }, one.name),
    };
    store.past(find, now(), skip, most).unwrap().into_iter().map(row).collect()
}

#[test]
fn history_by_day() {
    let store = with_history();
    let all = [
        "2026-12-24 2",
        "Send the invoice",
        "Call the supplier",
        "2026-12-23 2",
        "Team update",
        "Book the meeting room",
        "2026-12-21 1",
        "Reply to HR",
        "2026-12-10 1",
        "Old thing",
    ];
    assert_eq!(rows(&store, "", 0, 50), all);
    assert_eq!(store.count_past("", now()).unwrap(), 10);
    assert_eq!(rows(&store, "", 3, 4), all[3..7]);
    assert_eq!(rows(&store, "yesterday", 0, 50), all[3..6]);
    assert_eq!(rows(&store, "floor", 0, 50), ["2026-12-23 1", "Book the meeting room"]);
    assert_eq!((rows(&store, "zzz", 0, 50).len(), store.count_past("zzz", now()).unwrap()), (0, 0));
    // One that was just removed still has its row, but doesn't count anymore.
    let old = store.finished("old", now()).unwrap()[0].id;
    store.remove_finished(old, true).unwrap();
    assert_eq!(rows(&store, "", 8, 9), ["2026-12-10 0", "gone: Old thing"]);
    assert_eq!(store.count_past("", now()).unwrap(), 10);
    assert_eq!(store.count_finished("", now()).unwrap(), 5);
    store.forget_finished(old).unwrap();
    assert_eq!(store.count_past("", now()).unwrap(), 8);
    assert_eq!(store.one_finished(old).unwrap(), None);
}

#[test]
fn a_history_of_years() {
    let store = Store::in_memory().unwrap();
    for n in 0..10_000 {
        let done = now().plus(-n * 173);
        let id = store.add(&Draft::new(&format!("Report {n}"), done)).unwrap();
        store.tick(id, done).unwrap();
    }
    let since = std::time::Instant::now();
    assert_eq!(rows(&store, "", 0, 3)[..2], ["2026-12-24 5", "Report 0"]);
    let count = store.count_past("", now()).unwrap();
    assert_eq!(rows(&store, "", count - 1, 6), ["Report 9999"]);
    assert_eq!(rows(&store, "report 777", 0, 2)[1], "Report 777");
    let took = since.elapsed().as_millis();
    println!("10,000 finished reminders: {took} ms for all of this");
    assert!(took < 2000, "{took} ms");
}

#[test]
fn copying_the_week() {
    let store = with_history();
    let week = "Thu, Dec 24\n- Call the supplier\n- Send the invoice\n\n\
                Wed, Dec 23\n- Book the meeting room\n- Team update\n\n\
                Mon, Dec 21\n- Reply to HR";
    assert_eq!(store.copy_week(now()).unwrap(), week);
    assert_eq!(store.copy_day(now().day().plus(-3), now()).unwrap(), "Mon, Dec 21\n- Reply to HR");
    assert_eq!(store.copy_found("invoice", now()).unwrap(), "Thu, Dec 24\n- Send the invoice");
    assert_eq!(store.copy_day(now().day().plus(1), now()).unwrap(), "");
}

#[test]
fn taking_things_out_of_the_history() {
    let store = with_history();
    let count = || store.count_finished("", now()).unwrap();
    let ids: Vec<i64> = store.finished("", now()).unwrap().iter().map(|one| one.id).collect();
    // Each one has its own Undo.
    store.remove_finished(ids[0], true).unwrap();
    store.remove_finished(ids[1], true).unwrap();
    assert_eq!(count(), 4);
    store.remove_finished(ids[1], false).unwrap();
    assert_eq!(count(), 5);
    store.forget_finished(ids[1]).unwrap(); // it's back, so this does nothing
    assert_eq!(count(), 5);
    // Clearing everything can be undone too, but what was removed before that stays away.
    store.clear_history().unwrap();
    assert_eq!(count(), 0);
    // Something that gets finished in the meantime isn't cleared.
    let id = add(&store, "submit form 3pm");
    store.tick(id, now()).unwrap();
    assert_eq!(count(), 1);
    store.undo_clear().unwrap();
    assert_eq!(count(), 6);
    store.clear_history().unwrap();
    store.clear_for_good().unwrap();
    store.undo_clear().unwrap();
    assert_eq!(count(), 0);
}

#[test]
fn putting_back() {
    let store = Store::in_memory().unwrap();
    // Once: it's back where it was.
    let id = add(&store, "submit form 3pm");
    store.tick(id, now()).unwrap();
    let done = store.finished("", now()).unwrap()[0].id;
    assert_eq!(store.put_back(done).unwrap().unwrap().when(), at("2026-12-24 15:00"));
    assert_eq!((names(&store).len(), store.count_finished("", now()).unwrap()), (1, 0));
    // Repeating and renamed since: only the time goes back, and there is still just one.
    let id = add(&store, "vitamins every day 4pm");
    store.tick(id, now()).unwrap();
    let next = store.get(id).unwrap().unwrap();
    store.change(id, &Draft { repeat: Repeat::Daily, ..Draft::new("Vitamin C", next.due) }).unwrap();
    let done = store.finished("", now()).unwrap()[0].id;
    let back = store.put_back(done).unwrap().unwrap();
    assert_eq!((back.name.as_str(), back.when()), ("Vitamin C", at("2026-12-24 16:00")));
    assert_eq!(names(&store), ["Submit form", "Vitamin C"]);
    assert_eq!(store.put_back(done).unwrap(), None);
}

#[test]
fn it_is_all_still_there_after_closing() {
    let folder = folder("closing");
    {
        let (store, opened) = Store::open(&folder).unwrap();
        assert_eq!(opened, Opened::Fine);
        let id = add(&store, "₱500 para kay Niño bukas 3pm");
        store.snooze(id, at("2026-12-25 15:30")).unwrap();
        let done = add(&store, "submit form 3pm");
        store.tick(done, now()).unwrap();
        store.set("look", "dark").unwrap();
    }
    let (store, opened) = Store::open(&folder).unwrap();
    assert_eq!(opened, Opened::Fine);
    let waiting = store.waiting().unwrap();
    assert_eq!(waiting[0].name, "₱500 para kay Niño");
    assert_eq!(waiting[0].snoozed, Some(at("2026-12-25 15:30")));
    assert_eq!(store.count_finished("", now()).unwrap(), 1);
    assert_eq!(store.setting("look").unwrap().as_deref(), Some("dark"));
    assert_eq!(store.setting("nothing").unwrap(), None);
    clean(folder, store);
}

#[test]
fn a_damaged_file_comes_back_from_the_backup() {
    let folder = folder("damaged");
    let today = now().day();
    {
        let (store, _) = Store::open(&folder).unwrap();
        add(&store, "pasa report bukas 3pm");
        assert!(store.back_up(&folder, today).unwrap());
        assert!(!store.back_up(&folder, today).unwrap()); // once a day is enough
        add(&store, "added after the backup bukas 4pm");
        assert!(store.back_up(&folder, today.plus(1)).unwrap()); // the next day, over the old one
    }
    let damage = || fs::write(folder.join("tadock.db"), vec![7u8; 9000]).unwrap();
    damage();
    {
        let (store, opened) = Store::open(&folder).unwrap();
        assert_eq!(opened, Opened::FromBackup);
        assert_eq!(names(&store), ["Pasa report", "Added after the backup"]);
    }
    assert!(folder.join("tadock-damaged.db").exists()); // set aside, not deleted
    // No backup either: start over, but still work.
    damage();
    fs::remove_file(folder.join("tadock-backup.db")).unwrap();
    let (store, opened) = Store::open(&folder).unwrap();
    assert_eq!(opened, Opened::StartedOver);
    add(&store, "fresh start bukas 3pm");
    assert_eq!(names(&store).len(), 1);
    clean(folder, store);
}

#[test]
fn a_missing_or_empty_file_comes_back_from_the_backup() {
    let folder = folder("missing");
    let (store, _) = Store::open(&folder).unwrap();
    add(&store, "pasa report bukas 3pm");
    store.back_up(&folder, now().day()).unwrap();
    drop(store);
    // A power cut can leave an empty file behind.
    fs::write(folder.join("tadock.db"), "").unwrap();
    let (store, opened) = Store::open(&folder).unwrap();
    assert_eq!((opened, names(&store).len()), (Opened::FromBackup, 1));
    drop(store);
    fs::remove_file(folder.join("tadock.db")).unwrap();
    let (store, opened) = Store::open(&folder).unwrap();
    assert_eq!((opened, names(&store).len()), (Opened::FromBackup, 1));
    clean(folder, store);
}

/// Until 0.1.3, a reminder didn't know what it was about, or what is in the calendar for it.
const UNTIL_0_1_3: &str = "
    ALTER TABLE reminders DROP COLUMN calendar; ALTER TABLE finished DROP COLUMN calendar;
    ALTER TABLE reminders DROP COLUMN what; ALTER TABLE reminders DROP COLUMN value;
    ALTER TABLE reminders DROP COLUMN words; ALTER TABLE finished DROP COLUMN what;
    ALTER TABLE finished DROP COLUMN value; ALTER TABLE finished DROP COLUMN words;
    PRAGMA user_version = 5;";

/// Makes the file in this folder look like an older one.
fn make_older(folder: &Path, how: &str) {
    let file = rusqlite::Connection::open(folder.join("tadock.db")).unwrap();
    file.execute_batch(&format!("{UNTIL_0_1_3} {how}")).unwrap();
}

/// How many steps the file is made of.
fn steps(file: &Path) -> u32 {
    let file = rusqlite::Connection::open(file).unwrap();
    file.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap()
}

#[test]
fn a_file_from_before_snippets_still_opens() {
    let folder = folder("older");
    let (store, _) = Store::open(&folder).unwrap();
    add(&store, "pasa report bukas 3pm");
    drop(store);
    make_older(&folder, "DROP TABLE snippets; DROP TABLE shelf; PRAGMA user_version = 1");
    let (store, opened) = Store::open(&folder).unwrap();
    assert_eq!((opened, names(&store).len()), (Opened::Fine, 1));
    store.add_snippet("Email", "maya@example.com").unwrap();
    store.shelve(What::File, "Report.docx", r"C:\Report.docx", now()).unwrap();
    assert_eq!((store.count_snippets("").unwrap(), store.count_shelf("").unwrap()), (1, 1));
    clean(folder, store);
}

#[test]
fn a_shelf_from_an_older_version_still_opens() {
    // Before screenshots kept their text, and before pins could go on the shelf.
    for older in [
        "ALTER TABLE shelf DROP COLUMN pin; ALTER TABLE shelf DROP COLUMN words; PRAGMA user_version = 3",
        "ALTER TABLE shelf DROP COLUMN pin; PRAGMA user_version = 4",
    ] {
        let folder = folder("older-shelf");
        let (store, _) = Store::open(&folder).unwrap();
        store.shelve(What::Picture, "Team lunch", r"C:\shelf\Team lunch.png", now()).unwrap();
        drop(store);
        make_older(&folder, older);
        let (store, opened) = Store::open(&folder).unwrap();
        let on = store.shelf("", 0, 5).unwrap().remove(0);
        assert_eq!((opened, on.name.as_str()), (Opened::Fine, "Team lunch"));
        assert_eq!((on.words.as_str(), on.pin.as_str()), ("", ""));
        clean(folder, store);
    }
}

#[test]
fn a_copy_is_made_before_the_file_changes() {
    let folder = folder("update");
    let copy = folder.join("tadock-before-update.db");
    let (store, _) = Store::open(&folder).unwrap();
    let id = add(&store, "vitamins every day 7am");
    store.tick(id, now()).unwrap();
    store.back_up(&folder, now().day()).unwrap();
    drop(store);
    // A new one has nothing to copy, and neither has one that is up to date.
    assert!(!copy.exists());
    drop(Store::open(&folder).unwrap());
    assert!(!copy.exists());

    make_older(&folder, "");
    let (store, opened) = Store::open(&folder).unwrap();
    assert_eq!((opened, names(&store).len()), (Opened::Fine, 1));
    // What was saved before isn't about anything, and that also goes for what is finished.
    assert_eq!(store.get(id).unwrap().unwrap().about, None);
    assert_eq!(store.finished("", now()).unwrap()[0].about, None);
    assert!(store.reminder_pictures().unwrap().is_empty());
    // The copy is what it was before, so an older TaDock can still read it.
    assert_eq!((steps(&copy), steps(&folder.join("tadock.db"))), (5, 7));
    assert!(!folder.join("tadock-before-update.new").exists());
    clean(folder, store);
}

#[test]
fn without_a_copy_nothing_changes() {
    let folder = folder("no-copy");
    let (store, _) = Store::open(&folder).unwrap();
    add(&store, "pasa report bukas 3pm");
    drop(store);
    make_older(&folder, "");
    let before = fs::read(folder.join("tadock.db")).unwrap();
    // A folder is in the way, so the copy can't be saved there.
    let in_the_way = folder.join("tadock-before-update.new");
    fs::create_dir(&in_the_way).unwrap();
    let why = Store::open(&folder).err().expect("it should not open").to_string();
    assert!(!why.is_empty());
    assert_eq!(fs::read(folder.join("tadock.db")).unwrap(), before);
    assert!(!folder.join("tadock-damaged.db").exists());
    // And it works as soon as that is gone.
    fs::remove_dir(in_the_way).unwrap();
    let (store, opened) = Store::open(&folder).unwrap();
    assert_eq!((opened, names(&store).len()), (Opened::Fine, 1));
    clean(folder, store);
}

#[test]
fn an_older_backup_also_gets_updated() {
    let folder = folder("older-backup");
    let (store, _) = Store::open(&folder).unwrap();
    add(&store, "pasa report bukas 3pm");
    drop(store);
    make_older(&folder, "");
    fs::rename(folder.join("tadock.db"), folder.join("tadock-backup.db")).unwrap();
    fs::write(folder.join("tadock.db"), b"not a list of reminders at all, just some text").unwrap();
    let (store, opened) = Store::open(&folder).unwrap();
    assert_eq!((opened, names(&store).len()), (Opened::FromBackup, 1));
    assert!(folder.join("tadock-damaged.db").exists());
    clean(folder, store);
}

/// A picture that a snap left, with the text in it.
fn picture(name: &str) -> About {
    let place = format!(r"C:\TaDock\reminders\{name}.png");
    About { words: "Interview\nRoom 204".into(), ..About::new(What::Picture, &place) }
}

#[test]
fn a_reminder_knows_what_it_is_about() {
    let store = Store::in_memory().unwrap();
    let about = |id: i64| store.get(id).unwrap().unwrap().about;
    let report = About::new(What::File, r"C:\Work\Report.pdf");
    let id =
        store.add(&Draft { about: Some(report.clone()), ..Draft::new("Report", at("2026-12-28 09:00")) });
    let id = id.unwrap();
    assert_eq!(about(id), Some(report.clone()));
    // Whatever is changed about it, that stays.
    store.change(id, &Draft::new("Send the report", at("2026-12-28 10:00"))).unwrap();
    store.snooze(id, at("2026-12-28 11:00")).unwrap();
    store.mark_told(id).unwrap();
    assert_eq!(about(id), Some(report.clone()));
    // Undo after a delete, after a tick, and Put back from the history.
    let gone = store.remove(id).unwrap().unwrap();
    store.put(&gone).unwrap();
    assert_eq!(about(id), Some(report.clone()));
    let ticked = store.tick(id, now()).unwrap().unwrap();
    store.untick(&ticked).unwrap();
    assert_eq!(about(id), Some(report.clone()));
    store.tick(id, now()).unwrap();
    let done = store.finished("", now()).unwrap().remove(0);
    assert_eq!(done.about, Some(report.clone()));
    let Past::One(row) = &store.past("", now(), 1, 1).unwrap()[0] else {
        panic!("that should be the reminder")
    };
    assert_eq!(row, &done);
    let back = store.put_back(done.id).unwrap().unwrap();
    assert_eq!((back.about, about(id)), (Some(report.clone()), Some(report.clone())));

    // The file got another name in TaDock. Capitals don't matter for Windows.
    let other = About::new(What::Link, r"C:\Work\Report.pdf");
    let link = store.add(&Draft { about: Some(other.clone()), ..Draft::new("Link", at("2026-12-29 09:00")) });
    store.file_moved(r"c:\work\report.PDF", r"C:\Work\Year report.pdf").unwrap();
    assert_eq!(about(id).unwrap().value, r"C:\Work\Year report.pdf");
    assert_eq!(about(link.unwrap()), Some(other));

    // And it can be about nothing.
    store.set_about(id, None).unwrap();
    assert_eq!(about(id), None);
    let plain = add(&store, "pasa report bukas 3pm");
    assert_eq!(about(plain), None);
}

/// The reminder, the way it is in the calendar.
fn event(store: &Store, id: i64) -> Event {
    Event::of(&store.get(id).unwrap().unwrap(), App::Google)
}

#[test]
fn what_is_in_the_calendar() {
    let store = Store::in_memory().unwrap();
    let id = add(&store, "pasa report bukas 3pm");
    let known = |id| store.get(id).unwrap().unwrap().calendar;
    assert_eq!(known(id), []);
    let first = event(&store, id);
    store.set_calendar(id, std::slice::from_ref(&first)).unwrap();
    assert_eq!(known(id), vec![first.clone()]);
    // A change and a snooze leave it alone, because the calendar still has the old time.
    let later = Draft::new("Pasa report", at("2026-12-25 17:00"));
    let before = store.change(id, &later).unwrap().unwrap();
    assert_eq!((known(id), &before.calendar), (vec![first.clone()], &vec![first.clone()]));
    store.snooze(id, at("2026-12-25 18:00")).unwrap();
    assert_eq!(known(id), vec![first.clone()]);
    // A snooze never goes in the calendar.
    assert_eq!(event(&store, id).at, at("2026-12-25 17:00"));
    let gone = store.remove(id).unwrap().unwrap();
    store.put(&gone).unwrap();
    assert_eq!(known(id), vec![first.clone()]);

    // Finished before its time: it's still in the calendar, and comes back with that.
    let ticked = store.tick(id, now()).unwrap().unwrap();
    assert_eq!(store.finished("", now()).unwrap()[0].calendar, vec![first.clone()]);
    assert_eq!(store.one_finished(ticked.history).unwrap().unwrap().calendar, vec![first.clone()]);
    let back = store.put_back(ticked.history).unwrap().unwrap();
    assert_eq!((back.id, known(id)), (id, vec![first.clone()]));
    let ticked = store.tick(id, now()).unwrap().unwrap();
    store.set_finished_calendar(ticked.history, &[]).unwrap();
    store.put_back(ticked.history).unwrap();
    assert_eq!(known(id), []);

    // One that repeats goes on in both.
    let daily = add(&store, "vitamins every day 7am");
    let series = event(&store, daily);
    store.set_calendar(daily, std::slice::from_ref(&series)).unwrap();
    let ticked = store.tick(daily, now()).unwrap().unwrap();
    assert_eq!(known(daily), vec![series.clone()]);
    assert_eq!(store.one_finished(ticked.history).unwrap().unwrap().calendar, []);
    assert!(series.same(&event(&store, daily)));
    store.untick(&ticked).unwrap();
    assert_eq!(known(daily), vec![series.clone()]);
    // A new one can take along what an old one had, for "Do again".
    let again = store.add(&Draft { calendar: vec![first.clone()], ..later }).unwrap();
    assert_eq!(known(again), [first]);
    let ids: Vec<String> = (0..3).map(|_| store.new_id().unwrap()).collect();
    assert!(ids.iter().all(|id| id.len() == 32 && id.chars().all(|c| c.is_ascii_hexdigit())), "{ids:?}");
    assert!(ids[0] != ids[1] && ids[1] != ids[2]);
}

#[test]
fn a_file_from_before_the_calendar_still_opens() {
    let folder = folder("before-calendar");
    let (store, _) = Store::open(&folder).unwrap();
    let id = add(&store, "pasa report bukas 3pm");
    store.set_about(id, Some(&picture("Pasa report"))).unwrap();
    let done = add(&store, "submit form 3pm");
    store.tick(done, now()).unwrap();
    drop(store);
    let file = rusqlite::Connection::open(folder.join("tadock.db")).unwrap();
    let older = "ALTER TABLE reminders DROP COLUMN calendar; ALTER TABLE finished DROP COLUMN calendar;
        PRAGMA user_version = 6;";
    file.execute_batch(older).unwrap();
    drop(file);
    let (store, opened) = Store::open(&folder).unwrap();
    let old = store.get(id).unwrap().unwrap();
    assert_eq!((opened, old.about, old.calendar), (Opened::Fine, Some(picture("Pasa report")), vec![]));
    assert_eq!(store.finished("", now()).unwrap()[0].calendar, []);
    assert_eq!(steps(&folder.join("tadock-before-update.db")), 6);
    clean(folder, store);
}

#[test]
fn pictures_that_someone_still_needs() {
    let store = Store::in_memory().unwrap();
    let still = || {
        let names = store.reminder_pictures().unwrap();
        names.iter().map(|path| path.rsplit('\\').next().unwrap().to_string()).collect::<Vec<_>>()
    };
    let new = |name: &str, repeat: Repeat| {
        let id = store.add(&Draft { repeat, ..Draft::new(name, at("2026-12-25 09:00")) }).unwrap();
        store.set_about(id, Some(&picture(name))).unwrap();
        id
    };
    let (once, daily) = (new("Interview", Repeat::Once), new("Vitamins", Repeat::Daily));
    let file = Draft { about: Some(About::new(What::File, r"C:\Photo.png")), ..Draft::new("Photo", now()) };
    store.add(&file).unwrap();
    assert_eq!(still(), ["Interview.png", "Vitamins.png"]);
    // Finished ones keep theirs for a while.
    for id in [once, daily] {
        store.tick(id, at("2026-12-25 09:01")).unwrap();
    }
    assert_eq!(still(), ["Interview.png", "Vitamins.png"]);
    store.forget_pictures(at("2026-12-25 09:00")).unwrap();
    assert_eq!(still(), ["Interview.png", "Vitamins.png"]);
    // After that, only the one that still repeats has one. The rest of what was finished stays.
    store.forget_pictures(at("2026-12-25 09:01")).unwrap();
    assert_eq!(still(), ["Vitamins.png"]);
    let done = store.finished("", at("2026-12-25 10:00")).unwrap();
    assert!(done.len() == 2 && done.iter().all(|done| done.about.is_none()));
    let next: Reminder = store.get(daily).unwrap().unwrap();
    assert_eq!((next.about, next.due), (Some(picture("Vitamins")), at("2026-12-26 09:00")));
    store.remove(daily).unwrap();
    assert!(still().is_empty());
}

#[test]
fn a_file_in_use_is_left_alone() {
    let folder = folder("in-use");
    let (store, _) = Store::open(&folder).unwrap();
    add(&store, "pasa report bukas 3pm");
    store.back_up(&folder, now().day()).unwrap();
    add(&store, "added after the backup bukas 4pm");
    drop(store);
    let other = rusqlite::Connection::open(folder.join("tadock.db")).unwrap();
    other.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let why = Store::open(&folder).err().expect("it should not open").to_string();
    assert!(why.contains("locked"), "{why}");
    drop(other);
    let (store, opened) = Store::open(&folder).unwrap();
    assert_eq!((opened, names(&store).len()), (Opened::Fine, 2));
    assert!(!folder.join("tadock-damaged.db").exists());
    clean(folder, store);
}

#[test]
fn a_file_from_a_newer_tadock_is_left_alone() {
    let folder = folder("newer");
    let (store, _) = Store::open(&folder).unwrap();
    add(&store, "pasa report bukas 3pm");
    drop(store);
    let file = folder.join("tadock.db");
    rusqlite::Connection::open(&file).unwrap().execute_batch("PRAGMA user_version = 99").unwrap();
    let before = fs::read(&file).unwrap();
    let why = Store::open(&folder).err().expect("it should not open").to_string();
    assert!(why.contains("newer TaDock"), "{why}");
    assert_eq!(fs::read(&file).unwrap(), before);
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn thousands_of_them_stay_quick() {
    let store = Store::in_memory().unwrap();
    let start = std::time::Instant::now();
    for n in 0..5000 {
        let id = store.add(&Draft::new(&format!("Task {n}"), now().plus(n))).unwrap();
        if n % 2 == 0 {
            store.tick(id, now().plus(-n)).unwrap();
        }
    }
    let filled = start.elapsed();
    let start = std::time::Instant::now();
    assert_eq!(store.waiting().unwrap().len(), 2500);
    assert_eq!(store.past("task 49", now(), 0, 4).unwrap().len(), 4);
    store.next_ring().unwrap();
    let asked = start.elapsed();
    println!("5,000 added in {filled:?}, three questions answered in {asked:?}");
    assert!(asked.as_millis() < 500);
}

fn found(store: &Store, find: &str) -> Vec<String> {
    store.snippets(find, 0, 50).unwrap().into_iter().map(|s| s.name).collect()
}

#[test]
fn snippets() {
    let store = Store::in_memory().unwrap();
    let email = store.add_snippet("Email", "maya@example.com").unwrap();
    let link =
        store.add_snippet("Call link", "Hi! Here's the link to our call:\nmeet.example.com/team").unwrap();
    store.add_snippet("  Out of\n office ", "I'm on leave today.").unwrap();
    // The newest first. The list only shows one line of the text, but all of it is there to copy.
    assert_eq!(found(&store, ""), ["Out of office", "Call link", "Email"]);
    assert_eq!(
        store.snippets("", 1, 1).unwrap()[0].text,
        "Hi! Here's the link to our call: meet.example.com/team"
    );
    assert!(store.snippet(link).unwrap().unwrap().text.contains(":\nmeet"));
    // A change keeps its place.
    store.change_snippet(email, "Work email", "maya@work.example").unwrap();
    assert_eq!(found(&store, ""), ["Out of office", "Call link", "Work email"]);
    assert_eq!(store.snippet(email).unwrap().unwrap().text, "maya@work.example");

    // Finds by name and text, in any order. Names come first.
    store.add_snippet("Bank", "100% paid_in full, see the link").unwrap();
    assert_eq!(found(&store, "link"), ["Call link", "Bank"]);
    assert_eq!(found(&store, "LINK call"), ["Call link"]);
    assert_eq!(found(&store, "l"), ["Call link", "Work email", "Bank", "Out of office"]);
    assert_eq!(found(&store, "100%"), ["Bank"]);
    assert_eq!((found(&store, "0_p").len(), found(&store, "d_i").len()), (0, 1));
    assert_eq!((store.count_snippets("link").unwrap(), store.count_snippets(" ").unwrap()), (2, 4));

    // Deleted, but it still shows until there's no more time to undo it.
    store.delete_snippet(link, true).unwrap();
    let rows = store.snippets("", 0, 9).unwrap();
    assert_eq!(rows.iter().map(|s| s.gone).collect::<Vec<_>>(), [false, false, true, false]);
    store.forget_snippet(email).unwrap(); // only the deleted ones
    store.delete_snippet(link, false).unwrap();
    store.forget_snippet(link).unwrap();
    assert_eq!(store.count_snippets("").unwrap(), 4);
    store.delete_snippet(link, true).unwrap();
    store.forget_snippet(link).unwrap();
    assert_eq!((store.count_snippets("").unwrap(), store.snippet(link).unwrap()), (3, None));
}

#[test]
fn a_snippet_without_a_name() {
    let store = Store::in_memory().unwrap();
    for (text, name) in [
        ("Noted po!", "Noted po!"),
        ("Thank you for\nyour patience today", "Thank you for your…"),
        ("Good day! I'm following up on this.", "Good day! I'm following…"),
        ("https://meet.example.com/abcdefgh", "https://meet.example.com…"),
    ] {
        store.add_snippet(" ", text).unwrap();
        assert_eq!(found(&store, "")[0], name);
    }
}

#[test]
fn deleted_snippets_do_not_come_back_later() {
    let folder = folder("snippets");
    let (store, _) = Store::open(&folder).unwrap();
    let id = store.add_snippet("Email", "maya@example.com").unwrap();
    store.add_snippet("Thank you", "Salamat po!").unwrap();
    store.delete_snippet(id, true).unwrap();
    drop(store); // closed before the five seconds were over
    let (store, _) = Store::open(&folder).unwrap();
    assert_eq!(found(&store, ""), ["Thank you"]);
    clean(folder, store);
}

#[test]
fn a_thousand_snippets_stay_quick() {
    let store = Store::in_memory().unwrap();
    for n in 0..1000 {
        store
            .add_snippet(&format!("Reply {n}"), &format!("Good day, this is reply {n}. ").repeat(40))
            .unwrap();
    }
    let start = std::time::Instant::now();
    assert_eq!(store.count_snippets("reply 99").unwrap(), 19);
    assert_eq!(found(&store, "reply 99")[0], "Reply 999");
    assert_eq!(store.snippets("", 995, 5).unwrap().len(), 5);
    let asked = start.elapsed();
    println!("1,000 snippets, three questions answered in {asked:?}");
    assert!(asked.as_millis() < 300);
}

fn shelf(store: &Store, find: &str) -> Vec<String> {
    store.shelf(find, 0, 50).unwrap().into_iter().map(|on| on.name).collect()
}

#[test]
fn the_shelf() {
    let store = Store::in_memory().unwrap();
    let put = |what, name, value, when| store.shelve(what, name, value, at(when)).unwrap();
    let (report, before) = put(What::File, "Report.docx", r"C:\Work\Report.docx", "2026-12-20 09:00");
    assert_eq!(before, None);
    let (link, _) = put(What::Link, "Team call", "https://meet.example.com/abc", "2026-12-21 09:00");
    put(What::Text, "Good day! I'm following…", "Good day! I'm following up on this.", "2026-12-22 09:00");
    let (shot, _) = put(What::Picture, "Screenshot", r"C:\TaDock\shelf\Screenshot.png", "2026-12-23 09:00");
    assert_eq!(shelf(&store, ""), ["Screenshot", "Good day! I'm following…", "Team call", "Report.docx"]);
    assert_eq!(store.shelf("", 1, 2).unwrap().len(), 2);

    // Finds by name, and by what is in links and texts. Not by the folder a file is in.
    assert_eq!(shelf(&store, "example call"), ["Team call"]);
    assert_eq!(shelf(&store, "UP ON"), ["Good day! I'm following…"]);
    assert_eq!((shelf(&store, "work").len(), store.count_shelf("report").unwrap()), (0, 1));

    // The same file again moves up. Undo puts it back where it was.
    store.keep(report, true, now()).unwrap();
    let renamed = Shelved {
        name: "Final.docx".into(),
        value: r"C:\Work\Final.docx".into(),
        ..store.on_shelf(report).unwrap().unwrap()
    };
    store.change_shelved(&renamed).unwrap();
    let (again, before) = put(What::File, "FINAL.docx", r"c:\work\FINAL.docx", "2026-12-24 09:00");
    assert_eq!(shelf(&store, "")[0], "Final.docx");
    assert_eq!((store.count_shelf("").unwrap(), before.as_ref().unwrap().id), (4, report));
    assert!(store.on_shelf(again).unwrap().unwrap().kept);
    store.unshelve(again, before.as_ref()).unwrap();
    assert_eq!(shelf(&store, "")[3], "Final.docx");
    assert_eq!(store.on_shelf(report).unwrap(), before);
    // Two links are only the same if every letter is.
    put(What::Link, "Other call", "https://meet.example.com/ABC", "2026-12-24 09:00");
    assert_eq!(shelf(&store, "call"), ["Other call", "Team call"]);

    // A screenshot is also found by the text in it. That stays with it, also after Undo.
    let picture = store.on_shelf(shot).unwrap().unwrap();
    store.change_shelved(&Shelved { words: "Team lunch bukas 12nn".into(), ..picture }).unwrap();
    assert_eq!(shelf(&store, "lunch bukas"), ["Screenshot"]);
    let (again, before) = put(What::Picture, "", r"C:\TaDock\shelf\Screenshot.png", "2026-12-24 10:00");
    assert_eq!(store.on_shelf(again).unwrap().unwrap().words, "Team lunch bukas 12nn");
    store.unshelve(again, before.as_ref()).unwrap();
    assert_eq!(store.on_shelf(shot).unwrap().unwrap().words, "Team lunch bukas 12nn");

    // A pin comes with its text, and with what is needed to pin it again.
    let pin = Shelved {
        value: r"C:\TaDock\shelf\Lunch.png".into(),
        name: "Lunch".into(),
        words: "Ayala 12nn".into(),
        pin: "pin 640 360\nwhole ".into(),
        since: now(),
        ..store.on_shelf(shot).unwrap().unwrap()
    };
    let (lunch, before) = store.shelve_pin(None, pin.clone()).unwrap();
    assert_eq!((before, shelf(&store, "ayala")), (None, vec!["Lunch".to_string()]));
    assert_eq!(store.on_shelf(lunch).unwrap().unwrap(), Shelved { id: lunch, ..pin.clone() });
    // The same one again takes the place of the old one, and stays kept.
    store.keep(lunch, true, now()).unwrap();
    let old = store.on_shelf(lunch).unwrap();
    let new = Shelved { name: "Lunch place".into(), pin: "other".into(), ..pin.clone() };
    let (again, before) = store.shelve_pin(Some(lunch), new).unwrap();
    assert_eq!((shelf(&store, "ayala"), &before), (vec!["Lunch place".to_string()], &old));
    assert!(store.on_shelf(again).unwrap().unwrap().kept);
    store.unshelve(again, before.as_ref()).unwrap();
    assert_eq!(store.on_shelf(lunch).unwrap(), old);
    // That one isn't there anymore, so it's a new one.
    store.take_off(lunch, true).unwrap();
    store.forget_shelved(lunch).unwrap();
    let (new, before) = store.shelve_pin(Some(lunch), pin).unwrap();
    assert!(before.is_none() && !store.on_shelf(new).unwrap().unwrap().kept);
    store.unshelve(new, None).unwrap();

    // A file that was on the screen goes back to its row, on top. It's still that file, with the name it has now.
    let on = store.on_shelf(report).unwrap().unwrap();
    let old_name =
        Shelved { name: "Report.docx".into(), kept: false, pin: "pages 3 0 0 500".into(), ..on.clone() };
    let (back, before) = store.shelve_again(&old_name, None, at("2026-12-24 11:00")).unwrap();
    assert_eq!((&before, shelf(&store, "")[0].as_str()), (&Some(on.clone()), "Final.docx"));
    let now_there = store.on_shelf(back).unwrap().unwrap();
    let pin = "pages 3 0 0 500".to_string();
    assert_eq!(
        now_there,
        Shelved { id: back, pin: pin.clone(), since: at("2026-12-24 11:00"), ..on.clone() }
    );
    // It has another number there, and is found by what it is.
    assert_eq!(
        store.find_shelved(report, What::File, r"c:\WORK\final.docx").unwrap(),
        Some(now_there.clone())
    );
    assert_eq!(store.find_shelved(back, What::File, "something else").unwrap(), Some(now_there));
    assert_eq!(store.find_shelved(report, What::File, r"C:\Work\Other.docx").unwrap(), None);
    let (again, before) = store.shelve_again(&old_name, Some("New"), now()).unwrap();
    assert_eq!((before.unwrap().id, store.on_shelf(again).unwrap().unwrap().name.as_str()), (back, "New"));
    store.unshelve(again, Some(&on)).unwrap();
    assert_eq!((store.on_shelf(report).unwrap(), store.count_shelf("").unwrap()), (Some(on), 5));
    // Someone took it off meanwhile, so it's put there again, and isn't kept.
    let gone = Shelved {
        id: 9999,
        value: r"C:\Work\Plan.pdf".into(),
        name: "Plan.pdf".into(),
        kept: true,
        ..old_name
    };
    let (new, before) = store.shelve_again(&gone, None, now()).unwrap();
    let there = store.on_shelf(new).unwrap().unwrap();
    assert_eq!((before, there.kept, there.name.as_str(), there.pin), (None, false, "Plan.pdf", pin));
    store.unshelve(new, None).unwrap();

    // Off the shelf, with a moment to undo it.
    store.take_off(link, true).unwrap();
    assert!(store.on_shelf(link).unwrap().unwrap().gone);
    store.forget_shelved(shot).unwrap(); // only the ones that were taken off
    store.take_off(link, false).unwrap();
    store.forget_shelved(link).unwrap();
    assert_eq!(store.count_shelf("").unwrap(), 5);
    store.take_off(link, true).unwrap();
    store.forget_shelved(link).unwrap();
    assert_eq!(store.count_shelf("").unwrap(), 4);

    // Clearing leaves the kept one alone.
    assert!(!store.clear_shelf(at("2026-12-19 09:00")).unwrap());
    assert!(store.clear_shelf(at("2026-12-23 08:59")).unwrap());
    assert_eq!(shelf(&store, ""), ["Other call", "Screenshot", "Final.docx"]);
    assert_eq!(store.pictures().unwrap()[0].value, r"C:\TaDock\shelf\Screenshot.png");
    // Not kept anymore: its time starts again now.
    store.keep(report, false, now()).unwrap();
    assert_eq!(store.on_shelf(report).unwrap().unwrap().since, now());
}

#[test]
fn five_hundred_things_on_the_shelf_stay_quick() {
    let store = Store::in_memory().unwrap();
    for n in 0..500 {
        let place = format!(r"C:\Users\Ana\Documents\Work\Report {n}.docx");
        store.shelve(What::File, &format!("Report {n}.docx"), &place, now()).unwrap();
    }
    let start = std::time::Instant::now();
    assert_eq!(store.shelf("report 49", 0, 5).unwrap().len(), 5);
    assert_eq!(store.count_shelf("").unwrap(), 500);
    let took = start.elapsed();
    println!("found in {took:?}");
    assert!(took.as_millis() < 100);
}

#[test]
fn time_left() {
    for (minutes, wanted) in [
        (7 * 1440, "7 days left"),
        (6 * 1440 + 1, "7 days left"),
        (6 * 1440, "6 days left"),
        (1440, "1 day left"),
        (1439, "24 hours left"),
        (61, "2 hours left"),
        (60, "1 hour left"),
        (-3, "1 hour left"),
    ] {
        assert_eq!(tadock_core::say::left(minutes), wanted);
    }
}
