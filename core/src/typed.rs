//! A day or a time that someone types in the name or the note of a reminder that is already open: "Report.pdf in 2 min".
//! Only what they typed counts. A name can have a date of its own, and the text of a snap is full of times.

use crate::clock::Moment;
use crate::reading::{Heard, read};
use crate::repeat::Repeat;

/// The words in `text` that weren't in `before`, as a place in `text`. Always whole words.
fn new_words(before: &str, text: &str) -> (usize, usize) {
    let same = |(a, b): &(char, char)| a == b;
    let start: usize = before.chars().zip(text.chars()).take_while(same).map(|(c, _)| c.len_utf8()).sum();
    let ends = before[start..].chars().rev().zip(text[start..].chars().rev());
    let end = text.len() - ends.take_while(same).map(|(c, _)| c.len_utf8()).sum::<usize>();
    let start = text[..start].rfind(char::is_whitespace).map_or(0, |at| at + space(&text[at..]));
    let end = text[end..].find(char::is_whitespace).map_or(text.len(), |at| end + at);
    // Nothing new, or only spaces. Or some of the text was taken out, and this is what is left of it.
    let new = text[start..end.max(start)].trim();
    if new.is_empty() || before.contains(new) { (start, start) } else { (start, end) }
}

fn space(text: &str) -> usize {
    text.chars().next().map_or(0, char::len_utf8)
}

fn says_when(heard: &Heard) -> bool {
    let any =
        heard.minute.is_some() || heard.said_day || heard.repeat != Repeat::Once || heard.passed.is_some();
    any && !heard.unclear && heard.no_such.is_none()
}

/// What was typed there about when, if anything. `before` is how the name or the note was at first.
pub fn typed(before: &str, text: &str, now: Moment) -> Option<Heard> {
    if text == before {
        return None;
    }
    let (start, end) = new_words(before, text);
    // In a note, only the last line that says something about when.
    text[start..end].lines().rev().map(|line| read(line, now)).find(says_when)
}

/// The name without the words about when, like "Report.pdf". If nothing else was typed, it's the one from before.
pub fn name_without(before: &str, text: &str, now: Moment) -> String {
    let (start, end) = new_words(before, text);
    let new = &text[start..end];
    let heard = read(new, now);
    if text == before || !says_when(&heard) {
        return text.trim().into();
    }
    // "Reminder" is what `read` calls something without a name.
    let nameless = heard.name == "Reminder" && !new.to_lowercase().contains("reminder");
    let mut rest = if nameless { String::new() } else { heard.name };
    // `read` starts every name with a large letter. In the middle of one, it stays the way it was typed.
    let (first, typed) = (text[..start].trim(), new.trim_start().chars().next());
    if !first.is_empty() && typed.is_some_and(char::is_lowercase) {
        let mut letters = rest.chars();
        rest = letters.next().map(char::to_lowercase).into_iter().flatten().chain(letters).collect();
    }
    let parts = [first, rest.as_str(), text[end..].trim()];
    let name = parts.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ");
    if name.is_empty() { before.into() } else { name }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> Moment {
        "2026-12-31 18:24".parse().unwrap()
    }

    fn when(before: &str, text: &str) -> String {
        typed(before, text, now()).and_then(|heard| heard.when()).map_or("-".into(), |at| at.to_string())
    }

    #[test]
    fn only_what_was_typed() {
        for (before, text, wanted, name) in [
            ("Report.pdf", "Report.pdf in 2 min", "2026-12-31 18:26", "Report.pdf"),
            ("Report.pdf", "Report.pdf IN 2 MINS", "2026-12-31 18:26", "Report.pdf"),
            ("Report.pdf", "in 2 mins", "2026-12-31 18:26", "Report.pdf"),
            ("Report.pdf", "Read this bukas 3pm", "2027-01-01 15:00", "Read this"),
            ("Interview", "Interview in 4 pm", "2027-01-01 16:00", "Interview"),
            ("Interview", "tomorrow 4pm Interview", "2027-01-01 16:00", "Interview"),
            ("Interview", "Interview kay Ana sa jan 5 9am", "2027-01-05 09:00", "Interview kay Ana"),
            // Its own date isn't what the user typed.
            ("Dec 28 5pm notes", "Dec 28 5pm notes in 2 min", "2026-12-31 18:26", "Dec 28 5pm notes"),
            ("Dec 28 5pm notes", "Dec 28 5pm notes!", "-", "Dec 28 5pm notes!"),
            ("Interview", "Interview with Leo", "-", "Interview with Leo"),
            ("Interview", "Interview", "-", "Interview"),
            ("Niño’s party", "Niño’s party 📎 bukas 3pm", "2027-01-01 15:00", "Niño’s party 📎"),
            ("", "", "-", ""),
            ("Interview", "", "-", ""),
        ] {
            assert_eq!(
                (when(before, text).as_str(), name_without(before, text, now()).as_str()),
                (wanted, name),
                "{text}"
            );
        }
        let snap = "1:58 PM\nAna\nTeam lunch bukas 12nn sa Ayala ha\nSige, noted";
        assert_eq!(when(snap, &format!("{snap}\nin 2 min")), "2026-12-31 18:26");
        assert_eq!(when(snap, &format!("{snap} ok")), "-");
        assert_eq!(when(snap, "Team lunch bukas 12nn sa Ayala ha"), "-");
        assert_eq!(typed("Vitamins", "Vitamins every day", now()).unwrap().repeat, Repeat::Daily);
        assert!(typed("Call", "Call today 3pm", now()).unwrap().passed.is_some());
        assert!(typed("Call", "Call feb 30", now()).is_none());
    }
}
