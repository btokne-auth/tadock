//! Keeps reminders, the ones already finished, snippets, and what is on the shelf in one file on the laptop.

use crate::calendar::{self, Event};
use crate::clock::{Day, Moment};
use crate::reading::past_day;
use crate::repeat::Repeat;
use crate::say;
use rusqlite::{Connection, Error, ErrorCode, OptionalExtension, Row, ffi, params, params_from_iter};
use std::fs;
use std::path::Path;

pub type Result<T> = rusqlite::Result<T>;

/// One reminder that is still waiting.
#[derive(Clone, PartialEq, Debug)]
pub struct Reminder {
    pub id: i64,
    pub name: String,
    pub note: String,
    /// The time it was made for.
    pub due: Moment,
    /// A later time picked with Snooze. A repeating one still counts its next time from `due`.
    pub snoozed: Option<Moment>,
    pub repeat: Repeat,
    /// The day of the month it was made for, so the 31st stays the 31st.
    pub date: u32,
    /// It has already shown itself as due.
    pub told: bool,
    pub about: Option<About>,
    /// What TaDock put in the user's own calendar for it. More than one if an old one was never taken out.
    pub calendar: Vec<Event>,
}

impl Reminder {
    /// When it rings.
    pub fn when(&self) -> Moment {
        self.snoozed.unwrap_or(self.due)
    }

    /// How it is after this change. If the time stays the same, a snooze stays too.
    pub fn changed(&self, draft: &Draft) -> Reminder {
        let same = draft.due == self.when();
        Reminder {
            name: if draft.name.trim().is_empty() { self.name.clone() } else { draft.name().into() },
            note: draft.note.trim().into(),
            repeat: draft.repeat,
            due: if same { self.due } else { draft.due },
            snoozed: self.snoozed.filter(|_| same),
            date: if same && draft.date.is_none() { self.date } else { draft.date() },
            told: self.told && same,
            ..self.clone()
        }
    }
}

/// What a reminder is about, to look at it when the reminder comes.
#[derive(Clone, PartialEq, Debug)]
pub struct About {
    /// A picture, a file or a link.
    pub what: What,
    /// Where the picture or the file is, or the web address. The picture is a copy of its own, in TaDock's folder.
    pub value: String,
    /// The text that was in the picture.
    pub words: String,
}

impl About {
    pub fn new(what: What, value: &str) -> About {
        About { what, value: value.into(), words: String::new() }
    }

    /// The way it's saved.
    fn parts(about: Option<&About>) -> [&str; 3] {
        about.map_or(["", "", ""], |about| [about.what.word(), &about.value, &about.words])
    }
}

/// What the user filled in, for a new reminder or a change.
#[derive(Clone, Debug)]
pub struct Draft {
    pub name: String,
    pub note: String,
    pub due: Moment,
    pub repeat: Repeat,
    /// The typed day of the month, if it was more than the month has: "every 31st" in February.
    pub date: Option<u32>,
    /// These two are only for a new one. A change keeps what the reminder is about, and what is in the calendar.
    pub about: Option<About>,
    pub calendar: Vec<Event>,
}

impl Draft {
    pub fn new(name: &str, due: Moment) -> Draft {
        Draft {
            name: name.into(),
            note: String::new(),
            due,
            repeat: Repeat::Once,
            date: None,
            about: None,
            calendar: Vec::new(),
        }
    }

    fn name(&self) -> &str {
        match self.name.trim() {
            "" => "Reminder",
            name => name,
        }
    }

    fn date(&self) -> u32 {
        self.date.unwrap_or(self.due.day().parts().2)
    }

    /// How a new reminder will be. It has no number before it's saved.
    pub fn as_new(&self) -> Reminder {
        Reminder {
            id: 0,
            name: self.name().into(),
            note: self.note.trim().into(),
            due: self.due,
            snoozed: None,
            repeat: self.repeat,
            date: self.date(),
            told: false,
            about: self.about.clone(),
            calendar: self.calendar.clone(),
        }
    }
}

/// One finished reminder in the history.
#[derive(Clone, PartialEq, Debug)]
pub struct Finished {
    pub id: i64,
    pub name: String,
    pub note: String,
    /// The time it was for.
    pub due: Moment,
    /// When it was ticked.
    pub at: Moment,
    /// Just removed, but it can still come back.
    pub gone: bool,
    /// Its picture is here for a few days more, see `forget_pictures`.
    pub about: Option<About>,
    /// What is still in the calendar, if it was finished before its time.
    pub calendar: Vec<Event>,
}

/// One row in the history: a day, or something that was finished on it.
#[derive(Clone, PartialEq, Debug)]
pub enum Past {
    /// With how many were finished.
    Day(Day, u32),
    One(Finished),
}

/// A tick, with what is needed to undo it.
#[derive(Clone, PartialEq, Debug)]
pub struct Ticked {
    pub before: Reminder,
    /// The next one, if it repeats.
    pub next: Option<Moment>,
    /// Its number in the history.
    pub history: i64,
}

/// A piece of text to copy again and again.
#[derive(Clone, PartialEq, Debug)]
pub struct Snippet {
    pub id: i64,
    pub name: String,
    pub text: String,
    /// Just deleted, but it can still come back.
    pub gone: bool,
}

/// What kind of thing is on the shelf.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    /// A file or a folder. Only where it is gets saved, so the shelf never holds the file itself.
    File,
    /// A web address.
    Link,
    Text,
    /// A screenshot that is only here, in TaDock's own folder.
    Picture,
}

impl What {
    const WORDS: [(What, &'static str); 4] =
        [(What::File, "file"), (What::Link, "link"), (What::Text, "text"), (What::Picture, "picture")];

    fn word(self) -> &'static str {
        What::WORDS.iter().find(|(what, _)| *what == self).map_or("file", |(_, word)| word)
    }

    fn from_word(word: &str) -> What {
        What::WORDS.iter().find(|(_, other)| *other == word).map_or(What::File, |(what, _)| *what)
    }
}

/// Something on the shelf.
#[derive(Clone, PartialEq, Debug)]
pub struct Shelved {
    pub id: i64,
    pub what: What,
    pub name: String,
    /// Where the file is, the web address, or the text itself.
    pub value: String,
    /// The text in a screenshot.
    pub words: String,
    /// How it looked on the screen: `pinned::Details` for a pin or a snap, and `pinned::Bookmark` for anything
    /// else. Empty if it was never there.
    pub pin: String,
    /// Since when its time is counted.
    pub since: Moment,
    /// It never clears by itself.
    pub kept: bool,
    /// Just taken off, but it can still come back.
    pub gone: bool,
}

/// How opening the file went.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Opened {
    Fine,
    /// The file was damaged or gone. This is the last backup, from today or an earlier day.
    FromBackup,
    /// The file was damaged and there was no backup.
    StartedOver,
}

pub struct Store {
    db: Connection,
}

const FILE: &str = "tadock.db";
const BACKUP: &str = "tadock-backup.db";
/// The file from before the last update, because an older TaDock can't open an updated one.
const BEFORE: &str = "tadock-before-update.db";
const DAMAGED: &str = "tadock-damaged.db";

/// The shape of the file. Later versions add steps to the end and never change the old ones,
/// so a file from any older TaDock still opens.
const STEPS: &[&str] = &[
    "
    CREATE TABLE reminders (
        id      INTEGER PRIMARY KEY AUTOINCREMENT,
        name    TEXT NOT NULL,
        note    TEXT NOT NULL,
        due     TEXT NOT NULL,
        snoozed TEXT,
        repeat  TEXT NOT NULL,
        date    INTEGER NOT NULL,
        told    INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE finished (
        id       INTEGER PRIMARY KEY AUTOINCREMENT,
        reminder INTEGER NOT NULL,
        name     TEXT NOT NULL,
        note     TEXT NOT NULL,
        due      TEXT NOT NULL,
        repeat   TEXT NOT NULL,
        date     INTEGER NOT NULL,
        at       TEXT NOT NULL,
        gone     INTEGER NOT NULL DEFAULT 0
    ) STRICT;
    CREATE INDEX finished_at ON finished (at);
    CREATE TABLE settings (
        name  TEXT PRIMARY KEY,
        value TEXT NOT NULL
    ) STRICT;
",
    "
    CREATE TABLE snippets (
        id   INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL,
        text TEXT NOT NULL,
        gone INTEGER NOT NULL DEFAULT 0
    ) STRICT;
",
    "
    CREATE TABLE shelf (
        id    INTEGER PRIMARY KEY AUTOINCREMENT,
        what  TEXT NOT NULL,
        name  TEXT NOT NULL,
        value TEXT NOT NULL,
        since TEXT NOT NULL,
        kept  INTEGER NOT NULL DEFAULT 0,
        gone  INTEGER NOT NULL DEFAULT 0
    ) STRICT;
",
    "ALTER TABLE shelf ADD COLUMN words TEXT NOT NULL DEFAULT '';",
    "ALTER TABLE shelf ADD COLUMN pin TEXT NOT NULL DEFAULT '';",
    "
    ALTER TABLE reminders ADD COLUMN what TEXT NOT NULL DEFAULT '';
    ALTER TABLE reminders ADD COLUMN value TEXT NOT NULL DEFAULT '';
    ALTER TABLE reminders ADD COLUMN words TEXT NOT NULL DEFAULT '';
    ALTER TABLE finished ADD COLUMN what TEXT NOT NULL DEFAULT '';
    ALTER TABLE finished ADD COLUMN value TEXT NOT NULL DEFAULT '';
    ALTER TABLE finished ADD COLUMN words TEXT NOT NULL DEFAULT '';
",
    "
    ALTER TABLE reminders ADD COLUMN calendar TEXT NOT NULL DEFAULT '';
    ALTER TABLE finished ADD COLUMN calendar TEXT NOT NULL DEFAULT '';
",
];

const REMINDER: &str = "id, name, note, due, snoozed, repeat, date, told, what, value, words, calendar";
const FINISHED: &str = "id, name, note, due, at, gone, what, value, words, calendar";
const SHELVED: &str = "id, what, name, value, words, pin, since, kept, gone";
/// How much of a snippet's text a list needs.
const GLIMPSE: usize = 120;
/// The most letters in a name that is made from the text.
const LONGEST_NAME: usize = 24;

impl Store {
    /// Opens the file in this folder, or makes one. If the file is damaged or gone, the backup takes over.
    ///
    /// Anything else that goes wrong, like a full disk or a file another program is holding, is not
    /// damage. Then this gives the error and doesn't touch the file.
    pub fn open(folder: &Path) -> Result<(Store, Opened)> {
        let (file, backup) = (folder.join(FILE), folder.join(BACKUP));
        let nothing_there = fs::metadata(&file).map_or(true, |m| m.len() == 0);
        if !(nothing_there && backup.exists()) {
            match Store::open_file(&file) {
                Ok(store) => return Ok((store, Opened::Fine)),
                Err(why) if !is_damage(&why) => return Err(why),
                Err(_) => {}
            }
        }
        // Set it aside first. If that doesn't work, stop here instead of writing over it.
        if file.exists() {
            fs::rename(&file, folder.join(DAMAGED)).map_err(from_disk)?;
        }
        if backup.exists() {
            fs::copy(&backup, &file).map_err(from_disk)?;
            match Store::open_file(&file) {
                Ok(store) => return Ok((store, Opened::FromBackup)),
                Err(why) if !is_damage(&why) => return Err(why),
                Err(_) => fs::remove_file(&file).map_err(from_disk)?,
            }
        }
        Store::open_file(&file).map(|store| (store, Opened::StartedOver))
    }

    /// Only in memory, for tests.
    pub fn in_memory() -> Result<Store> {
        Store::prepare(Connection::open_in_memory()?, None)
    }

    fn open_file(file: &Path) -> Result<Store> {
        let store = Store::prepare(Connection::open(file)?, Some(&file.with_file_name(BEFORE)))?;
        let health: String = store.db.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
        if health == "ok" { Ok(store) } else { Err(trouble(ffi::SQLITE_CORRUPT, &health)) }
    }

    /// Gets the file ready for this TaDock. If an older one made it, `before` is where a copy of it goes first.
    fn prepare(db: Connection, before: Option<&Path>) -> Result<Store> {
        // If another program holds the file, wait a second at most. A small cache keeps TaDock light.
        db.execute_batch(
            "PRAGMA busy_timeout = 1000; PRAGMA journal_mode = TRUNCATE; PRAGMA cache_size = -256;",
        )?;
        let done: u32 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let done = done as usize;
        if done > STEPS.len() {
            return Err(trouble(ffi::SQLITE_SCHEMA, "these reminders were saved by a newer TaDock"));
        }
        if let Some(before) = before.filter(|_| (1..STEPS.len()).contains(&done)) {
            copy_to(&db, before)?;
        }
        for (n, step) in STEPS.iter().enumerate().skip(done) {
            db.execute_batch(&format!("BEGIN; {step} PRAGMA user_version = {}; COMMIT;", n + 1))?;
        }
        // Things removed just before TaDock closed, when there was no more time to undo them.
        for table in ["finished", "snippets", "shelf"] {
            db.execute(&format!("DELETE FROM {table} WHERE gone = 1"), [])?;
        }
        Ok(Store { db })
    }

    /// Makes a copy of the file, once a day at most. Call it after starting.
    pub fn back_up(&self, folder: &Path, today: Day) -> Result<bool> {
        let today = Moment::new(today, 0).to_string()[..10].to_string();
        let backup = folder.join(BACKUP);
        if backup.exists() && self.setting("backed up")?.as_deref() == Some(&today) {
            return Ok(false);
        }
        copy_to(&self.db, &backup)?;
        self.set("backed up", &today)?;
        Ok(true)
    }

    // Reminders that are waiting.

    pub fn add(&self, draft: &Draft) -> Result<i64> {
        let [what, value, words] = About::parts(draft.about.as_ref());
        self.db.execute(
            "INSERT INTO reminders (name, note, due, snoozed, repeat, date, told, what, value, words, calendar)
             VALUES (?1, ?2, ?3, NULL, ?4, ?5, 0, ?6, ?7, ?8, ?9)",
            params![
                draft.name(),
                draft.note.trim(),
                draft.due.to_string(),
                draft.repeat.word(),
                draft.date(),
                what,
                value,
                words,
                calendar::write(&draft.calendar)
            ],
        )?;
        Ok(self.db.last_insert_rowid())
    }

    /// Everything that is waiting, the soonest first.
    pub fn waiting(&self) -> Result<Vec<Reminder>> {
        self.reminders("ORDER BY coalesce(snoozed, due), id", [])
    }

    pub fn get(&self, id: i64) -> Result<Option<Reminder>> {
        Ok(self.reminders("WHERE id = ?1", [id])?.pop())
    }

    /// Saves a change. Gives back the reminder as it was, for Undo.
    pub fn change(&self, id: i64, draft: &Draft) -> Result<Option<Reminder>> {
        let Some(before) = self.get(id)? else { return Ok(None) };
        self.put(&before.changed(draft))?;
        Ok(Some(before))
    }

    /// What it's about, once that is known. A picture is only saved after its reminder.
    pub fn set_about(&self, id: i64, about: Option<&About>) -> Result<()> {
        let [what, value, words] = About::parts(about);
        let sql = "UPDATE reminders SET what = ?2, value = ?3, words = ?4 WHERE id = ?1";
        self.db.execute(sql, params![id, what, value, words])?;
        Ok(())
    }

    /// What is in the user's calendar for it now, as far as TaDock knows.
    pub fn set_calendar(&self, id: i64, events: &[Event]) -> Result<()> {
        let sql = "UPDATE reminders SET calendar = ?2 WHERE id = ?1";
        self.db.execute(sql, params![id, calendar::write(events)])?;
        Ok(())
    }

    /// The same for one in the history.
    pub fn set_finished_calendar(&self, id: i64, events: &[Event]) -> Result<()> {
        let sql = "UPDATE finished SET calendar = ?2 WHERE id = ?1";
        self.db.execute(sql, params![id, calendar::write(events)])?;
        Ok(())
    }

    /// An ID for a calendar file, which nothing else in the world has.
    pub fn new_id(&self) -> Result<String> {
        self.db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))
    }

    /// Rings again at a later time. Gives back the reminder as it was, for Undo.
    pub fn snooze(&self, id: i64, until: Moment) -> Result<Option<Reminder>> {
        let Some(before) = self.get(id)? else { return Ok(None) };
        self.put(&Reminder { snoozed: Some(until), told: false, ..before.clone() })?;
        Ok(Some(before))
    }

    /// Takes a reminder away without finishing it. Gives it back, for Undo.
    pub fn remove(&self, id: i64) -> Result<Option<Reminder>> {
        let before = self.get(id)?;
        self.db.execute("DELETE FROM reminders WHERE id = ?1", [id])?;
        Ok(before)
    }

    /// Puts a reminder back exactly as it was. This is Undo for `change`, `snooze` and `remove`.
    pub fn put(&self, r: &Reminder) -> Result<()> {
        let [what, value, words] = About::parts(r.about.as_ref());
        self.db.execute(
            &format!(
                "INSERT OR REPLACE INTO reminders ({REMINDER})
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)"
            ),
            params![
                r.id,
                r.name,
                r.note,
                r.due.to_string(),
                r.snoozed.map(|m| m.to_string()),
                r.repeat.word(),
                r.date,
                r.told,
                what,
                value,
                words,
                calendar::write(&r.calendar)
            ],
        )?;
        Ok(())
    }

    /// Finishes a reminder: it goes to the history, and a repeating one moves to its next time.
    pub fn tick(&self, id: i64, now: Moment) -> Result<Option<Ticked>> {
        let Some(before) = self.get(id)? else { return Ok(None) };
        let next = before.repeat.next(before.due, before.date, now);
        self.together(|| {
            let [what, value, words] = About::parts(before.about.as_ref());
            // The one that repeats goes on, and so does what is in the calendar for it.
            let events: &[Event] = if next.is_none() { &before.calendar } else { &[] };
            self.db.execute(
                "INSERT INTO finished (reminder, name, note, due, repeat, date, at, what, value, words, calendar)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    before.id,
                    before.name,
                    before.note,
                    before.due.to_string(),
                    before.repeat.word(),
                    before.date,
                    now.to_string(),
                    what,
                    value,
                    words,
                    calendar::write(events)
                ],
            )?;
            let history = self.db.last_insert_rowid();
            match next {
                Some(due) => self.put(&Reminder { due, snoozed: None, told: false, ..before.clone() })?,
                None => {
                    self.remove(id)?;
                }
            }
            Ok(Some(Ticked { before, next, history }))
        })
    }

    /// Undoes a tick: the reminder is back as it was, and it leaves the history.
    pub fn untick(&self, ticked: &Ticked) -> Result<()> {
        self.together(|| {
            self.db.execute("DELETE FROM finished WHERE id = ?1", [ticked.history])?;
            self.put(&ticked.before)
        })
    }

    /// The pictures that reminders are about, also the ones that were finished. Nobody needs any other in
    /// TaDock's folder for them.
    pub fn reminder_pictures(&self) -> Result<Vec<String>> {
        let mut ask = self.db.prepare(
            "SELECT value FROM reminders WHERE what = ?1 UNION SELECT value FROM finished WHERE what = ?1",
        )?;
        ask.query_map([What::Picture.word()], |r| r.get(0))?.collect()
    }

    /// Whatever was finished before this moment only keeps its text.
    pub fn forget_pictures(&self, before: Moment) -> Result<()> {
        let sql = "UPDATE finished SET what = '', value = '', words = '' WHERE what = ?1 AND at <= ?2";
        self.db.execute(sql, [What::Picture.word(), &before.to_string()])?;
        Ok(())
    }

    /// TaDock gave a file another name, so the reminders about it follow.
    pub fn file_moved(&self, old: &str, new: &str) -> Result<()> {
        for table in ["reminders", "finished"] {
            // Windows doesn't look at capitals in the name of a file.
            let sql = format!("UPDATE {table} SET value = ?3 WHERE what = ?1 AND value = ?2 COLLATE NOCASE");
            self.db.execute(&sql, [What::File.word(), old, new])?;
        }
        Ok(())
    }

    // What to show, and when to wake up.

    /// The next moment something has to show. There is nothing to check before that.
    pub fn next_ring(&self) -> Result<Option<Moment>> {
        let soonest = "SELECT min(coalesce(snoozed, due)) FROM reminders WHERE told = 0";
        self.db.query_row(soonest, [], |r| moment(r, 0))
    }

    /// Reminders whose time has come and that haven't shown themselves yet, the oldest first.
    pub fn ringing(&self, now: Moment) -> Result<Vec<Reminder>> {
        self.reminders(
            "WHERE told = 0 AND coalesce(snoozed, due) <= ?1 ORDER BY coalesce(snoozed, due), id",
            [now.to_string()],
        )
    }

    /// It has shown itself. It still waits in the list until it's ticked, snoozed or changed.
    pub fn mark_told(&self, id: i64) -> Result<()> {
        self.db.execute("UPDATE reminders SET told = 1 WHERE id = ?1", [id])?;
        Ok(())
    }

    // The history.

    /// Finished reminders, the newest first. Finds by name, note or day ("yesterday", "monday").
    pub fn finished(&self, find: &str, now: Moment) -> Result<Vec<Finished>> {
        let (like, day) = search(find, now.day());
        self.history(&format!("gone = 0 AND {MATCHES} ORDER BY at DESC, id DESC"), params![like, day])
    }

    pub fn count_finished(&self, find: &str, now: Moment) -> Result<u32> {
        let (like, day) = search(find, now.day());
        let sql = format!("SELECT count(*) FROM finished WHERE gone = 0 AND {MATCHES}");
        self.db.query_row(&sql, params![like, day], |r| r.get(0))
    }

    /// The same as rows for the screen: every day comes before what was finished on it. The ones that were
    /// just removed are still in it.
    pub fn past(&self, find: &str, now: Moment, skip: usize, most: usize) -> Result<Vec<Past>> {
        let (like, day) = search(find, now.day());
        let mut ask = self.db.prepare(&format!(
            "WITH found AS (SELECT *, substr(at, 1, 10) AS day FROM finished WHERE {MATCHES})
             SELECT 0 AS kind, 0 AS id, '' AS name, '' AS note, day || ' 00:00' AS due, '' AS at,
                 count(*) - sum(gone) AS gone, '' AS what, '' AS value, '' AS words, '' AS calendar, day
             FROM found GROUP BY day
             UNION ALL SELECT 1, {FINISHED}, day FROM found
             ORDER BY day DESC, kind, at DESC, id DESC LIMIT {most} OFFSET {skip}"
        ))?;
        ask.query_map(params![like, day], |r| match r.get(0)? {
            0 => Ok(Past::Day(needed(moment(r, 4)?)?.day(), r.get(6)?)),
            _ => finished(r, 1).map(Past::One),
        })?
        .collect()
    }

    /// How many rows that makes.
    pub fn count_past(&self, find: &str, now: Moment) -> Result<usize> {
        let (like, day) = search(find, now.day());
        let sql =
            format!("SELECT count(*) + count(DISTINCT substr(at, 1, 10)) FROM finished WHERE {MATCHES}");
        self.db.query_row(&sql, params![like, day], |r| r.get::<_, u32>(0)).map(|n| n as usize)
    }

    /// One of them, with all of its note.
    pub fn one_finished(&self, id: i64) -> Result<Option<Finished>> {
        Ok(self.history("id = ?1", [id])?.pop())
    }

    /// For "3 done today" and "5 done this week". The last day counts too.
    pub fn done_between(&self, first: Day, last: Day) -> Result<u32> {
        let (from, to) = (Moment::new(first, 0).to_string(), Moment::new(last.plus(1), 0).to_string());
        let sql = "SELECT count(*) FROM finished WHERE gone = 0 AND at >= ?1 AND at < ?2";
        self.db.query_row(sql, [from, to], |r| r.get(0))
    }

    /// "Put back" for one ticked by mistake. A repeating one goes back to the time that was ticked.
    pub fn put_back(&self, id: i64) -> Result<Option<Reminder>> {
        let sql = "SELECT reminder, name, note, due, NULL, repeat, date, 0, what, value, words, calendar
            FROM finished WHERE id = ?1 AND gone = 0";
        let Some(old) = self.db.query_row(sql, [id], reminder).optional()? else { return Ok(None) };
        self.together(|| {
            // It may have been renamed since. Then only its time goes back.
            let back = match self.get(old.id)? {
                Some(now) => Reminder { due: old.due, snoozed: None, told: false, ..now },
                None => old,
            };
            self.put(&back)?;
            self.db.execute("DELETE FROM finished WHERE id = ?1", [id])?;
            Ok(Some(back))
        })
    }

    /// Takes one out of the history, or brings it back. Call `forget_finished` when there's no more time to
    /// undo it.
    pub fn remove_finished(&self, id: i64, gone: bool) -> Result<()> {
        self.db.execute("UPDATE finished SET gone = ?2 WHERE id = ?1", params![id, gone])?;
        Ok(())
    }

    pub fn forget_finished(&self, id: i64) -> Result<()> {
        self.db.execute("DELETE FROM finished WHERE id = ?1 AND gone = 1", [id])?;
        Ok(())
    }

    /// Clears the whole history. It can still come back with `undo_clear`.
    pub fn clear_history(&self) -> Result<()> {
        // What was removed before this stays away.
        self.clear_for_good()?;
        self.db.execute("UPDATE finished SET gone = 1", [])?;
        Ok(())
    }

    pub fn undo_clear(&self) -> Result<()> {
        self.db.execute("UPDATE finished SET gone = 0 WHERE gone = 1", [])?;
        Ok(())
    }

    /// Call it when the time for Undo is over.
    pub fn clear_for_good(&self) -> Result<()> {
        self.db.execute("DELETE FROM finished WHERE gone = 1", [])?;
        Ok(())
    }

    /// The last seven days as plain text, ready to paste into a report.
    pub fn copy_week(&self, now: Moment) -> Result<String> {
        self.copy_days(now.day().plus(-6), now.day(), now.day())
    }

    pub fn copy_day(&self, day: Day, now: Moment) -> Result<String> {
        self.copy_days(day, day, now.day())
    }

    /// Only what a search found.
    pub fn copy_found(&self, find: &str, now: Moment) -> Result<String> {
        Ok(as_text(&self.finished(find, now)?, now.day()))
    }

    fn copy_days(&self, from: Day, to: Day, today: Day) -> Result<String> {
        let (from, to) = (Moment::new(from, 0).to_string(), Moment::new(to.plus(1), 0).to_string());
        let days = self.history("gone = 0 AND at >= ?1 AND at < ?2 ORDER BY at DESC, id DESC", [from, to])?;
        Ok(as_text(&days, today))
    }

    // Snippets.

    /// Without a name, it gets the first words of its text.
    pub fn add_snippet(&self, name: &str, text: &str) -> Result<i64> {
        let sql = "INSERT INTO snippets (name, text) VALUES (?1, ?2)";
        self.db.execute(sql, [&snippet_name(name, text), text])?;
        Ok(self.db.last_insert_rowid())
    }

    pub fn change_snippet(&self, id: i64, name: &str, text: &str) -> Result<()> {
        let sql = "UPDATE snippets SET name = ?2, text = ?3 WHERE id = ?1";
        self.db.execute(sql, params![id, snippet_name(name, text), text])?;
        Ok(())
    }

    /// One snippet, with all of its text.
    pub fn snippet(&self, id: i64) -> Result<Option<Snippet>> {
        let sql = "SELECT id, name, text, gone FROM snippets WHERE id = ?1";
        self.db.query_row(sql, [id], snippet).optional()
    }

    /// The newest first. A search finds the ones with every word in them, and a match in the name comes
    /// before one in the text. These only have the start of their text, on one line.
    pub fn snippets(&self, find: &str, skip: usize, most: usize) -> Result<Vec<Snippet>> {
        let (matches, mut values) = snippets_with(find);
        let name = safe(find.trim());
        values.extend([format!("{name}%"), format!("%{name}%")]);
        let n = values.len();
        let sql = format!(
            "SELECT id, name, substr(text, 1, {GLIMPSE}), gone FROM snippets WHERE {matches}
             ORDER BY CASE WHEN name LIKE ?{} ESCAPE '\\' THEN 0 WHEN name LIKE ?{n} ESCAPE '\\' THEN 1 ELSE 2 END,
             id DESC LIMIT {most} OFFSET {skip}",
            n - 1
        );
        let mut ask = self.db.prepare(&sql)?;
        ask.query_map(params_from_iter(values), |r| {
            let found = snippet(r)?;
            Ok(Snippet { text: found.text.split_whitespace().collect::<Vec<_>>().join(" "), ..found })
        })?
        .collect()
    }

    /// How many a search finds. The ones that were just deleted count too, because they still show.
    pub fn count_snippets(&self, find: &str) -> Result<usize> {
        let (matches, values) = snippets_with(find);
        let sql = format!("SELECT count(*) FROM snippets WHERE {matches}");
        self.db.query_row(&sql, params_from_iter(values), |r| r.get::<_, u32>(0)).map(|n| n as usize)
    }

    /// Deletes it, or brings it back. Call `forget_snippet` when there's no more time to undo it.
    pub fn delete_snippet(&self, id: i64, gone: bool) -> Result<()> {
        self.db.execute("UPDATE snippets SET gone = ?2 WHERE id = ?1", params![id, gone])?;
        Ok(())
    }

    pub fn forget_snippet(&self, id: i64) -> Result<()> {
        self.db.execute("DELETE FROM snippets WHERE id = ?1 AND gone = 1", [id])?;
        Ok(())
    }

    // The shelf.

    /// Puts something on top of the shelf. If the same thing is there already, that one moves up, with
    /// its name and text, and stays kept. Gives back its number and how it was before, for Undo.
    pub fn shelve(&self, what: What, name: &str, value: &str, now: Moment) -> Result<(i64, Option<Shelved>)> {
        self.together(|| {
            let before = self.same_on_shelf(what, value)?;
            let new = match &before {
                Some(old) => Shelved { value: value.into(), since: now, ..old.clone() },
                None => Shelved {
                    id: 0,
                    what,
                    name: name.into(),
                    value: value.into(),
                    words: String::new(),
                    pin: String::new(),
                    since: now,
                    kept: false,
                    gone: false,
                },
            };
            Ok((self.put_on_top(before.as_ref(), &new)?, before))
        })
    }

    /// Puts a pinned screenshot on top of the shelf. If it came from there, it takes the place of the old one,
    /// and stays kept. Gives back the same as `shelve`.
    pub fn shelve_pin(&self, old: Option<i64>, new: Shelved) -> Result<(i64, Option<Shelved>)> {
        self.together(|| {
            let before = old.map(|id| self.on_shelf(id)).transpose()?.flatten();
            let kept = before.as_ref().is_some_and(|old| old.kept);
            Ok((self.put_on_top(before.as_ref(), &Shelved { kept, ..new })?, before))
        })
    }

    /// Something from the shelf was on the screen and goes back, on top of the others. It stays what it is. Only
    /// `pin` is new, and maybe its name. The rest may have changed on the shelf meanwhile. If it isn't there
    /// anymore, it's put there again. Gives back the same as `shelve`.
    pub fn shelve_again(
        &self,
        on: &Shelved,
        name: Option<&str>,
        now: Moment,
    ) -> Result<(i64, Option<Shelved>)> {
        self.together(|| {
            let before = self.find_shelved(on.id, on.what, &on.value)?;
            let mut new = before.clone().unwrap_or(Shelved { kept: false, ..on.clone() });
            (new.pin, new.since) = (on.pin.clone(), now);
            if let Some(name) = name {
                new.name = name.into();
            }
            Ok((self.put_on_top(before.as_ref(), &new)?, before))
        })
    }

    /// Where this is on the shelf now. It has another number if it was put there again meanwhile.
    pub fn find_shelved(&self, id: i64, what: What, value: &str) -> Result<Option<Shelved>> {
        Ok(match self.on_shelf(id)? {
            Some(on) => Some(on),
            None => self.same_on_shelf(what, value)?,
        })
    }

    fn same_on_shelf(&self, what: What, value: &str) -> Result<Option<Shelved>> {
        // Windows doesn't look at capitals in the name of a file.
        let same = self.shelf_rows("WHERE what = ?1 AND value = ?2 COLLATE NOCASE", [what.word(), value])?;
        Ok(same.into_iter().find(|on| matches!(what, What::File | What::Picture) || on.value == value))
    }

    /// The highest number is on top.
    fn put_on_top(&self, old: Option<&Shelved>, new: &Shelved) -> Result<i64> {
        if let Some(old) = old {
            self.db.execute("DELETE FROM shelf WHERE id = ?1", [old.id])?;
        }
        self.db.execute(
            "INSERT INTO shelf (what, name, value, words, pin, since, kept) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![new.what.word(), new.name, new.value, new.words, new.pin, new.since.to_string(), new.kept],
        )?;
        Ok(self.db.last_insert_rowid())
    }

    /// Undo for both: it's off the shelf, or back where it was.
    pub fn unshelve(&self, id: i64, before: Option<&Shelved>) -> Result<()> {
        self.together(|| {
            self.db.execute("DELETE FROM shelf WHERE id = ?1", [id])?;
            if let Some(old) = before {
                self.db.execute(
                    &format!("INSERT INTO shelf ({SHELVED}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0)"),
                    params![
                        old.id,
                        old.what.word(),
                        old.name,
                        old.value,
                        old.words,
                        old.pin,
                        old.since.to_string(),
                        old.kept
                    ],
                )?;
            }
            Ok(())
        })
    }

    /// The newest first. A search looks in the names, and in the text of links, texts and screenshots.
    pub fn shelf(&self, find: &str, skip: usize, most: usize) -> Result<Vec<Shelved>> {
        let (matches, values) = shelf_with(find);
        let rest = format!("WHERE {matches} ORDER BY id DESC LIMIT {most} OFFSET {skip}");
        self.shelf_rows(&rest, params_from_iter(values))
    }

    /// The ones that were just taken off count too, because they still show.
    pub fn count_shelf(&self, find: &str) -> Result<usize> {
        let (matches, values) = shelf_with(find);
        let sql = format!("SELECT count(*) FROM shelf WHERE {matches}");
        self.db.query_row(&sql, params_from_iter(values), |r| r.get::<_, u32>(0)).map(|n| n as usize)
    }

    pub fn on_shelf(&self, id: i64) -> Result<Option<Shelved>> {
        Ok(self.shelf_rows("WHERE id = ?1", [id])?.pop())
    }

    /// Every screenshot that is only on the shelf.
    pub fn pictures(&self) -> Result<Vec<Shelved>> {
        self.shelf_rows("WHERE what = ?1", [What::Picture.word()])
    }

    /// Keeps it for good, or lets its time start again.
    pub fn keep(&self, id: i64, kept: bool, now: Moment) -> Result<()> {
        let sql = "UPDATE shelf SET kept = ?2, since = ?3 WHERE id = ?1";
        self.db.execute(sql, params![id, kept, now.to_string()])?;
        Ok(())
    }

    /// Saves another name, place or text. With how it was before, this is also Undo.
    pub fn change_shelved(&self, to: &Shelved) -> Result<()> {
        let sql = "UPDATE shelf SET name = ?2, value = ?3, words = ?4 WHERE id = ?1";
        self.db.execute(sql, params![to.id, to.name, to.value, to.words])?;
        Ok(())
    }

    /// Takes it off, or brings it back. Call `forget_shelved` when there's no more time to undo it.
    pub fn take_off(&self, id: i64, gone: bool) -> Result<()> {
        self.db.execute("UPDATE shelf SET gone = ?2 WHERE id = ?1", params![id, gone])?;
        Ok(())
    }

    pub fn forget_shelved(&self, id: i64) -> Result<()> {
        self.db.execute("DELETE FROM shelf WHERE id = ?1 AND gone = 1", [id])?;
        Ok(())
    }

    /// Clears what was put there before this moment and isn't kept. True if there was something.
    pub fn clear_shelf(&self, before: Moment) -> Result<bool> {
        let sql = "DELETE FROM shelf WHERE kept = 0 AND since <= ?1";
        Ok(self.db.execute(sql, [before.to_string()])? > 0)
    }

    // Settings.

    pub fn setting(&self, name: &str) -> Result<Option<String>> {
        self.db.query_row("SELECT value FROM settings WHERE name = ?1", [name], |r| r.get(0)).optional()
    }

    pub fn set(&self, name: &str, value: &str) -> Result<()> {
        self.db.execute("INSERT OR REPLACE INTO settings (name, value) VALUES (?1, ?2)", [name, value])?;
        Ok(())
    }

    // Small helpers.

    /// Does a few things as one. If any of them fails, none of them happened.
    fn together<T>(&self, work: impl FnOnce() -> Result<T>) -> Result<T> {
        let step = self.db.unchecked_transaction()?;
        let done = work()?;
        step.commit()?;
        Ok(done)
    }

    fn reminders(&self, rest: &str, values: impl rusqlite::Params) -> Result<Vec<Reminder>> {
        let mut ask = self.db.prepare(&format!("SELECT {REMINDER} FROM reminders {rest}"))?;
        ask.query_map(values, reminder)?.collect()
    }

    fn shelf_rows(&self, rest: &str, values: impl rusqlite::Params) -> Result<Vec<Shelved>> {
        let mut ask = self.db.prepare(&format!("SELECT {SHELVED} FROM shelf {rest}"))?;
        ask.query_map(values, |r| {
            Ok(Shelved {
                id: r.get(0)?,
                what: What::from_word(&r.get::<_, String>(1)?),
                name: r.get(2)?,
                value: r.get(3)?,
                words: r.get(4)?,
                pin: r.get(5)?,
                since: needed(moment(r, 6)?)?,
                kept: r.get(7)?,
                gone: r.get(8)?,
            })
        })?
        .collect()
    }

    fn history(&self, rest: &str, values: impl rusqlite::Params) -> Result<Vec<Finished>> {
        let mut ask = self.db.prepare(&format!("SELECT {FINISHED} FROM finished WHERE {rest}"))?;
        ask.query_map(values, |r| finished(r, 0))?.collect()
    }
}

const MATCHES: &str = r"(name LIKE ?1 ESCAPE '\' OR note LIKE ?1 ESCAPE '\' OR substr(at, 1, 10) = ?2)";

/// What to look for: the text itself, and the day it may stand for.
fn search(find: &str, today: Day) -> (String, String) {
    let find = find.trim();
    let day = past_day(find, today).map_or(String::new(), |d| Moment::new(d, 0).to_string()[..10].into());
    (format!("%{}%", safe(find)), day)
}

/// The letters that mean something else in a search become normal letters.
fn safe(find: &str) -> String {
    find.chars().flat_map(|c| if "%_\\".contains(c) { vec!['\\', c] } else { vec![c] }).collect()
}

/// The part of a search that finds the rows with every word in them, and those words.
fn every_word(find: &str, test: impl Fn(usize) -> String) -> (String, Vec<String>) {
    let words: Vec<String> = find.split_whitespace().map(|word| format!("%{}%", safe(word))).collect();
    let tests: Vec<String> = (1..=words.len()).map(test).collect();
    (if words.is_empty() { "1".into() } else { tests.join(" AND ") }, words)
}

fn snippets_with(find: &str) -> (String, Vec<String>) {
    every_word(find, |n| format!(r"(name LIKE ?{n} ESCAPE '\' OR text LIKE ?{n} ESCAPE '\')"))
}

/// Not in the place of a file, or "report" would find everything in a folder with that name.
fn shelf_with(find: &str) -> (String, Vec<String>) {
    every_word(find, |n| {
        format!(
            r"(name LIKE ?{n} ESCAPE '\' OR words LIKE ?{n} ESCAPE '\'
               OR what IN ('link', 'text') AND value LIKE ?{n} ESCAPE '\')"
        )
    })
}

/// The name, or the first words of the text.
fn snippet_name(name: &str, text: &str) -> String {
    let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = words(name);
    if !name.is_empty() {
        return name;
    }
    let text = words(text);
    if text.chars().count() <= LONGEST_NAME {
        return text;
    }
    let start: String = text.chars().take(LONGEST_NAME).collect();
    // Not in the middle of a word, unless it's one very long word like a link.
    let end = start.rfind(' ').filter(|at| *at >= LONGEST_NAME / 2).unwrap_or(start.len());
    format!("{}…", start[..end].trim_end_matches(|c: char| !c.is_alphanumeric()))
}

/// The newest day first, and inside a day in the order things were finished.
fn as_text(newest_first: &[Finished], today: Day) -> String {
    let days: Vec<String> = newest_first
        .chunk_by(|a, b| a.at.day() == b.at.day())
        .map(|day| {
            let lines: Vec<String> = day.iter().rev().map(|f| format!("- {}", f.name)).collect();
            format!("{}\n{}", say::full_day(day[0].at.day(), today), lines.join("\n"))
        })
        .collect();
    days.join("\n\n")
}

/// True only if the file itself is broken.
fn is_damage(why: &Error) -> bool {
    matches!(why.sqlite_error_code(), Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase))
}

fn trouble(code: i32, why: &str) -> Error {
    Error::SqliteFailure(ffi::Error::new(code), Some(why.into()))
}

fn from_disk(why: std::io::Error) -> Error {
    trouble(ffi::SQLITE_IOERR, &why.to_string())
}

/// Copies everything into another file. The one that was there before only goes once the new one is finished.
fn copy_to(db: &Connection, file: &Path) -> Result<()> {
    let fresh = file.with_extension("new");
    let _ = fs::remove_file(&fresh);
    db.execute("VACUUM INTO ?1", [fresh.to_string_lossy()])?;
    fs::rename(&fresh, file).map_err(from_disk)
}

fn moment(r: &Row, at: usize) -> Result<Option<Moment>> {
    let text: Option<String> = r.get(at)?;
    text.map(|t| {
        t.parse().map_err(|why: String| {
            Error::FromSqlConversionFailure(at, rusqlite::types::Type::Text, why.into())
        })
    })
    .transpose()
}

/// It's in this column and the two after it.
fn about(r: &Row, from: usize) -> Result<Option<About>> {
    let what: String = r.get(from)?;
    if what.is_empty() {
        return Ok(None);
    }
    Ok(Some(About { what: What::from_word(&what), value: r.get(from + 1)?, words: r.get(from + 2)? }))
}

fn events(r: &Row, at: usize) -> Result<Vec<Event>> {
    Ok(calendar::read(&r.get::<_, String>(at)?))
}

/// `from` is the first column that is about it.
fn finished(r: &Row, from: usize) -> Result<Finished> {
    Ok(Finished {
        id: r.get(from)?,
        name: r.get(from + 1)?,
        note: r.get(from + 2)?,
        due: needed(moment(r, from + 3)?)?,
        at: needed(moment(r, from + 4)?)?,
        gone: r.get(from + 5)?,
        about: about(r, from + 6)?,
        calendar: events(r, from + 9)?,
    })
}

fn snippet(r: &Row) -> Result<Snippet> {
    Ok(Snippet { id: r.get(0)?, name: r.get(1)?, text: r.get(2)?, gone: r.get(3)? })
}

fn needed<T>(value: Option<T>) -> Result<T> {
    value.ok_or(Error::InvalidQuery)
}

fn reminder(r: &Row) -> Result<Reminder> {
    let repeat: String = r.get(5)?;
    Ok(Reminder {
        id: r.get(0)?,
        name: r.get(1)?,
        note: r.get(2)?,
        due: needed(moment(r, 3)?)?,
        snoozed: moment(r, 4)?,
        // A repeat this version doesn't know is safer once than never.
        repeat: Repeat::from_word(&repeat).unwrap_or_default(),
        date: r.get(6)?,
        told: r.get(7)?,
        about: about(r, 8)?,
        calendar: events(r, 11)?,
    })
}
