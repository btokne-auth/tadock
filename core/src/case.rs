//! Changes the case of letters: UPPERCASE, lowercase, Sentence case and Title Case.
//!
//! What it does with a text is listed in `core/tests/cases.md`.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Case {
    Upper,
    Lower,
    Sentence,
    Title,
}

/// Small words stay small in a title, unless they come first or last.
const SMALL: &[&str] = &[
    "a", "an", "and", "as", "at", "but", "by", "for", "from", "if", "in", "nor", "of", "on", "or", "the",
    "to", "vs", "with", // Filipino ones
    "ang", "ay", "kay", "mga", "na", "ng", "ni", "nina", "o", "sa", "si", "sina",
];
/// Names with a capital, however they were typed.
const NAMES: &[&str] = &[
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "january",
    "february",
    "april",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
    "christmas",
];
/// These are only months with a number after them: "dec 28", "may 5".
const MAYBE_MONTHS: &[&str] =
    &["jan", "feb", "mar", "march", "apr", "may", "jun", "jul", "aug", "sep", "sept", "oct", "nov", "dec"];
const INITIALS: &[&str] = &[
    "api", "asap", "ceo", "css", "cv", "dtr", "faq", "fyi", "gif", "hr", "html", "jpg", "nda", "ojt", "pdf",
    "png", "qr", "sql", "tv", "url", "usb",
];
/// Units, when they come after a number: "2.4 MB".
const UNITS: &[&str] = &["kb", "mb", "gb", "tb"];
/// Names with a capital in the middle.
const BRANDS: &[&str] = &[
    "GCash",
    "GitHub",
    "iPad",
    "iPhone",
    "LinkedIn",
    "PowerPoint",
    "TaDock",
    "TikTok",
    "WhatsApp",
    "YouTube",
];
/// The dot after these isn't the end of a sentence.
const SHORT: &[&str] = &[
    "approx", "atty", "bldg", "dept", "dr", "engr", "ext", "jr", "mr", "mrs", "ms", "no", "prof", "rm", "sr",
    "st", "tel", "vs",
];
/// Parts in front of a word that keep the rest small, as in "Pa-send" and "E-mail".
const PREFIXES: &[&str] = &["co", "e", "i", "ka", "mag", "nag", "naka", "non", "pa", "pre", "re"];

/// How a text was typed says which of its capitals mean something.
#[derive(Clone, Copy, PartialEq)]
enum Typed {
    /// In CAPITALS: none of them do.
    Loud,
    /// Like a Title: only the ones inside a word do, like in PDF.
    Titled,
    /// Like a sentence: all of them do, because the rest are names.
    Normal,
}

impl Case {
    pub const ALL: [Case; 4] = [Case::Upper, Case::Lower, Case::Sentence, Case::Title];

    pub fn of(self, text: &str) -> String {
        match self {
            Case::Upper => text.to_uppercase(),
            Case::Lower => text.to_lowercase(),
            Case::Sentence => sentences(text),
            Case::Title => {
                let typed = Typed::of(text);
                text.split_inclusive('\n').map(|line| title(line, typed)).collect()
            }
        }
    }
}

impl Typed {
    fn of(text: &str) -> Typed {
        let count = |test: fn(char) -> bool| text.chars().filter(|c| test(*c)).count();
        let (large, small) = (count(char::is_uppercase), count(char::is_lowercase));
        if large > 1 && large * 10 >= (large + small) * 7 {
            return Typed::Loud;
        }
        let words = text.split_whitespace().map(inside).filter(|word| {
            word.starts_with(char::is_alphabetic) && !SMALL.contains(&word.to_lowercase().as_str())
        });
        let capitals: Vec<bool> = words.map(|word| word.starts_with(char::is_uppercase)).collect();
        if capitals.len() > 1 && capitals.iter().all(|c| *c) { Typed::Titled } else { Typed::Normal }
    }

    /// The word without the capitals that don't mean anything, and with the ones that belong there.
    fn plain(self, word: &str, before: &str, after: &str) -> String {
        let core = inside(word);
        if self != Typed::Loud && (is_address(core) || capital_inside(core)) {
            return word.into();
        }
        let small = core.to_lowercase();
        let known = if is_address(core) { None } else { known(&small, before, after) };
        match known {
            Some(right) => word.replacen(core, &right, 1),
            None if self == Typed::Normal => word.into(),
            None => word.to_lowercase(),
        }
    }
}

fn sentences(text: &str) -> String {
    let typed = Typed::of(text);
    let pieces = pieces(text);
    let mut new = String::with_capacity(text.len());
    let (mut start, mut line) = (true, 0);
    for (i, (word, space)) in pieces.iter().enumerate() {
        let core = inside(word);
        if core.is_empty() {
            new += word; // a dash or a bullet
        } else {
            let plain = typed.plain(word, before(&pieces, i), after(&pieces, i));
            new += &if start && !capital_inside(inside(&plain)) { capital(&plain) } else { plain };
            start = false;
        }
        new += space;
        line += word.chars().count() + 1;
        start |= ends(word);
        if *space == "\n" {
            // Text from an email or a PDF is cut into lines. There, a long line goes on in the next one.
            let goes_on = line > 40 && word.ends_with(|c: char| c.is_alphanumeric() || c == ',');
            start |= !goes_on;
            line = 0;
        }
    }
    new
}

fn title(line: &str, typed: Typed) -> String {
    let pieces = pieces(line);
    let last = pieces.iter().rposition(|(word, _)| !inside(word).is_empty());
    let mut edge = true; // the first word, or the first one after a colon or a full stop
    let mut new = String::with_capacity(line.len());
    for (i, (word, space)) in pieces.iter().enumerate() {
        let core = inside(word);
        let plain = typed.plain(word, before(&pieces, i), after(&pieces, i));
        if core.is_empty() || is_address(core) || capital_inside(inside(&plain)) {
            new += &plain;
        } else if SMALL.contains(&core.to_lowercase().as_str()) && !edge && Some(i) != last {
            new += &word.to_lowercase();
        } else {
            new += &capitals(&plain);
        }
        new += space;
        edge = (edge && core.is_empty()) || ends(word) || word.ends_with(':');
    }
    new
}

/// Every word, with the space after it.
fn pieces(text: &str) -> Vec<(&str, &str)> {
    let split = |piece: &'_ str| piece.trim_end().len();
    text.split_inclusive(char::is_whitespace).map(|piece| piece.split_at(split(piece))).collect()
}

/// The word without the quotes, brackets and commas around it.
fn inside(word: &str) -> &str {
    word.trim_matches(|c: char| !c.is_alphanumeric())
}

fn before<'a>(pieces: &[(&'a str, &str)], i: usize) -> &'a str {
    pieces[..i].iter().rev().map(|(word, _)| *word).find(|word| !word.is_empty()).unwrap_or_default()
}

fn after<'a>(pieces: &[(&'a str, &str)], i: usize) -> &'a str {
    pieces[i + 1..].iter().map(|(word, _)| *word).find(|word| !word.is_empty()).unwrap_or_default()
}

/// Links, email addresses and file names. Also "e.g." and "a.m.".
fn is_address(core: &str) -> bool {
    let dot = core.split('.').collect::<Vec<_>>();
    let inner = dot.len() > 1 && dot.iter().any(|part| part.starts_with(char::is_alphabetic));
    inner || core.contains("://") || core.contains('@')
}

/// PDF, GitHub and iPhone.
fn capital_inside(core: &str) -> bool {
    core.split('-').any(|part| part.chars().skip(1).any(char::is_uppercase))
}

/// The right capitals for a word in small letters, if there is only one right way.
fn known(word: &str, before: &str, after: &str) -> Option<String> {
    let after_number = inside(before).ends_with(|c: char| c.is_ascii_digit());
    let before_number = after.starts_with(|c: char| c.is_ascii_digit());
    let unit = word.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
    match word {
        "i" | "i'm" | "i'll" | "i've" | "i'd" | "i’m" | "i’ll" | "i’ve" | "i’d" => {
            Some(capital(word))
        }
        "am" | "pm" => after_number.then(|| word.to_uppercase()),
        "hr" if after_number => None,
        _ if UNITS.contains(&unit) => (unit != word || after_number).then(|| word.to_uppercase()),
        _ if NAMES.contains(&word) => Some(capital(word)),
        _ if MAYBE_MONTHS.contains(&word) => before_number.then(|| capital(word)),
        _ if INITIALS.contains(&word) => Some(word.to_uppercase()),
        _ => BRANDS.iter().find(|brand| brand.to_lowercase() == word).map(|brand| brand.to_string()),
    }
}

/// True if the next word starts a new sentence.
fn ends(word: &str) -> bool {
    let word = word.trim_end_matches(['"', '\'', '”', '’', ')', ']']);
    let short = || SHORT.contains(&inside(word).to_lowercase().as_str());
    let dot =
        word.ends_with('.') && !word.ends_with("..") && !short() && !is_address(&word[..word.len() - 1]);
    let address = word.contains('@') || word.contains("://");
    dot || word.ends_with(['!', '?']) || (address && word.ends_with('.'))
}

/// A capital at the start. "3pm" and "2nd" stay as they are.
fn capital(word: &str) -> String {
    match word.char_indices().find(|(_, c)| c.is_alphanumeric()) {
        Some((at, c)) => format!("{}{}{}", &word[..at], c.to_uppercase(), &word[at + c.len_utf8()..]),
        None => word.into(),
    }
}

/// The same for every part of "year-end" and "yes/no".
fn capitals(word: &str) -> String {
    let first = word.split(['-', '/']).next().unwrap_or_default();
    if PREFIXES.contains(&inside(first).to_lowercase().as_str()) {
        return capital(word);
    }
    let part = |(i, part): (usize, &str)| {
        if i > 0 && SMALL.contains(&inside(part)) { part.to_string() } else { capital(part) }
    };
    word.split_inclusive(['-', '/']).enumerate().map(part).collect()
}
