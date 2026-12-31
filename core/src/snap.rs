//! Finds a reminder in the text of a screenshot, like a chat message or an announcement.
//!
//! What it understands is listed in tests/snaps.md, and that list is also the test: add a box there
//! to teach it something new.

use crate::clock::{Day, Moment};
use crate::reading::{Heard, read};
use crate::repeat::Repeat;

/// A word or a line that was read from the picture, with its place in pixels.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Piece {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Piece {
    /// How big its letters are. It looks at their height and their width, so CAPITALS don't seem bigger.
    fn size(&self) -> f32 {
        (self.h * self.w / self.text.chars().count().max(1) as f32).sqrt()
    }
}

/// What a screenshot can give.
#[derive(Clone, PartialEq, Debug)]
pub struct Found {
    /// A name for the reminder. "Screenshot" if there was no text.
    pub name: String,
    /// The day and the time. It can also be only a day, or a time that already passed.
    pub time: Option<Heard>,
    /// All the text. Lines that only broke because the space was narrow are joined again.
    pub text: String,
}

/// Finds the best reminder in a picture's text. `lines` are the rows of words, the way they were read.
pub fn find(lines: &[Vec<Piece>], now: Moment) -> Found {
    let page = Page::new(lines);
    let text = page.text();
    let mut parts = Vec::new();
    for (block, words) in page.blocks.iter().enumerate() {
        for lines in words.chunk_by(|_, next| page.goes_on[*next]) {
            let place = Place { block, row: page.rows[lines[0]], size: page.pieces[lines[0]].size() };
            parts.extend(sentences(&page.join(lines)).into_iter().map(|s| Part::new(s, place, now)));
        }
    }
    // Every sentence is a chance. In a chat the newest message is at the bottom, so the last of the
    // best ones wins.
    let mut best: Option<Plan> = None;
    for (at, part) in parts.iter().enumerate().filter(|(_, p)| !p.over) {
        if best.as_mut().is_some_and(|plan| plan.change(part, now)) {
            continue;
        }
        let plan = in_two(&parts, at, now).or_else(|| alone(&parts, at, now));
        if let Some(plan) = plan.filter(|p| best.as_ref().is_none_or(|b| p.score >= b.score)) {
            best = Some(plan);
        }
    }
    match best {
        Some(plan) => Found { name: plan.name, time: Some(plan.heard), text },
        None => Found { name: page.headline(&parts), time: over_already(&parts, now), text },
    }
}

/// Nothing is ahead, but a day before today is in there, with a time: "by Dec 28, 5:00 PM". Then the user should hear
/// that it's over, and not that there's no time.
fn over_already(parts: &[Part], now: Moment) -> Option<Heard> {
    let gone = |at: usize| {
        let p = &parts[at];
        let day = p.heard.passed.filter(|at| at.day() < now.day())?;
        // Under a title in big letters it's when something is, and not when a message was sent.
        let titled = parts[..at].iter().any(|title| title.can_name() && title.bigger_than(p.place.size));
        // "December 20, 2026 | 6:00 PM": the time comes right after the day.
        let after = || parts.get(at + 1).filter(|next| titled && next.bare && next.round())?.minute();
        let minute = if day.minute() > 0 { Some(day.minute()) } else { after() }?;
        let fits = p.knows == Knows::Gone && minute % 15 == 0 && !p.over && (!p.stamp || titled);
        fits.then(|| Heard { passed: Some(Moment::new(day.day(), minute)), ..p.heard.clone() })
    };
    (0..parts.len()).rev().find_map(gone)
}

/// So far apart that two lines don't belong together.
const GAP: f32 = 60.0;

/// The same for a text that was found before. Nobody knows anymore where its lines were, so every line counts as a
/// message of its own. `then` is when it was new: "bukas" is the day after that one.
pub fn find_again(text: &str, then: Moment) -> Found {
    let line = |(i, line): (usize, &str)| {
        let mut at = 0;
        let words = line.split(' ').filter_map(|word| {
            let (x, size) = (at as f32, word.chars().count());
            at += size + 1;
            let piece =
                Piece { text: word.into(), x: x * 8.0, y: i as f32 * GAP, w: size as f32 * 8.0, h: 16.0 };
            (size > 0).then_some(piece)
        });
        words.collect::<Vec<_>>()
    };
    let lines: Vec<_> = text.lines().enumerate().map(line).filter(|words| !words.is_empty()).collect();
    find(&lines, then)
}

/// Only the text. Lines that only broke because the space was narrow are joined again.
pub fn text(lines: &[Vec<Piece>]) -> String {
    Page::new(lines).text()
}

/// A reminder that could be meant.
struct Plan {
    score: u32,
    name: String,
    heard: Heard,
}

impl Plan {
    /// "3pm pala" or "sa Monday na lang" under "Meeting bukas 2pm": the same plan with a new time.
    fn change(&mut self, part: &Part, now: Moment) -> bool {
        let (day, minute) = match part.knows {
            Knows::Time => (self.heard.day, part.heard.minute),
            Knows::Day => (part.heard.day, self.heard.minute),
            _ => return false,
        };
        let ahead = day.zip(minute).is_some_and(|(day, minute)| Moment::new(day, minute) > now);
        let words: Vec<String> = words(&part.text).collect();
        let says_so = words.iter().any(|w| CHANGED.contains(&w.as_str()))
            || words.windows(2).any(|two| two == ["na", "lang"]);
        let changed = ahead && says_so && self.score == 5;
        if changed {
            (self.heard.day, self.heard.minute) = (day, minute);
        }
        changed
    }
}

/// "Meeting bukas" and under it "2pm", or "Date: January 11" and under it "Time: 9:00 AM".
fn in_two(parts: &[Part], at: usize, now: Moment) -> Option<Plan> {
    let part = &parts[at];
    let next = parts[at + 1..].iter().take(3).find(|p| p.knows != Knows::Nothing)?;
    let fit = matches!((part.knows, next.knows), (Knows::Day, Knows::Time) | (Knows::Time, Knows::Day));
    let beside = part.place.row == next.place.row && part.place.block == next.place.block;
    let sent = |a: &Part, b: &Part| a.stamp && !((b.bare || beside) && a.round());
    if !fit || next.over || sent(part, next) || sent(next, part) {
        return None;
    }
    let heard = read(&format!("{} {}", part.text, next.text), now);
    heard.when()?;
    let name = match (part.can_name(), next.can_name()) {
        (true, _) => part.name.clone(),
        (_, true) => next.name.clone(),
        _ => title(parts, at),
    };
    Some(Plan { score: 5, name, heard })
}

/// One sentence with its own time.
fn alone(parts: &[Part], at: usize, now: Moment) -> Option<Plan> {
    let part = &parts[at];
    let near = parts.iter().any(|p| p.place.block == part.place.block && p.can_name());
    // "Today" or "Thursday" between two messages is when they were sent.
    let between = part.bare && !near && !part.labelled;
    let vague = part.heard.date.is_none() || part.heard.day == Some(now.day());
    let earlier_today = part.heard.passed.is_some_and(|at| at.day() == now.day());
    let score = match part.knows {
        _ if part.stamp => return None,
        Knows::Day if between && vague => return None,
        Knows::Both if near => 5,
        Knows::Both => 4,
        Knows::Time => 3,
        Knows::Day => 2,
        Knows::Gone if near && part.round() && earlier_today => 1,
        _ => return None,
    };
    // "January 8, 2:00 PM, Auditorium" under a title in big letters: the title says more than the place.
    let place = part.comes_after_the_time()
        && parts[..at].iter().rev().find(|p| p.can_name()).is_some_and(|p| p.bigger_than(part.place.size));
    let name = if part.can_name() && !place { part.name.clone() } else { title(parts, at) };
    Some(Plan { score, name, heard: part.heard.clone() })
}

/// The name for a line that's only about time: what's beside it in a table, then what's above it, then
/// what's below it. The same block comes first, and "Meralco bill" comes before "Amount: P2,345".
fn title(parts: &[Part], at: usize) -> String {
    let time = &parts[at];
    let near = |i: &usize| parts[*i].can_name() && parts[*i].place.block == time.place.block;
    let (above, below) = (|| (0..at).rev(), || at..parts.len());
    let beside = |i: &usize| {
        let p = &parts[*i];
        p.can_name() && !p.stamp && p.place.row == time.place.row && p.place.block != time.place.block
    };
    // In a notice the title is above, even when it stands apart: "Date: January 11", or big letters.
    let heading = || {
        let over = above().find(|i| parts[*i].can_name());
        over.filter(|i| time.labelled || parts[*i].bigger_than(time.place.size))
    };
    let found = ((0..parts.len()).find(beside))
        .or_else(|| above().filter(near).find(|i| label(&parts[*i].name).is_none()))
        .or_else(|| above().find(near))
        .or_else(heading)
        .or_else(|| below().find(near))
        .or_else(|| above().chain(below()).find(|i| parts[*i].can_name()));
    found.map_or("Reminder".into(), |i| whole_title(parts, i, time.place.size))
}

/// Big letters often run over two or three lines, like "YEAR-END" and under it "PARTY".
fn whole_title(parts: &[Part], at: usize, usual: f32) -> String {
    let (block, size) = (parts[at].place.block, parts[at].place.size);
    let same = |i: &usize| {
        let p = &parts[*i];
        let alike = p.place.size < 1.3 * size && size < 1.3 * p.place.size;
        p.knows == Knows::Nothing && !p.over && p.place.block == block && alike
    };
    let first = (0..at).rev().take_while(same).take(2).last().unwrap_or(at);
    let last = (at + 1..parts.len()).take_while(same).take(2).last().unwrap_or(at);
    if first == last || !same(&at) || !parts[at].bigger_than(usual) {
        return parts[at].name.clone();
    }
    clean(&parts[first..=last].iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join(" "))
}

#[derive(Clone, Copy, PartialEq)]
enum Knows {
    Nothing,
    Time,
    Day,
    Both,
    /// The time already passed.
    Gone,
}

/// Where a sentence is in the picture, and how big its letters are.
#[derive(Clone, Copy)]
struct Place {
    block: usize,
    row: usize,
    size: f32,
}

/// One sentence, and what was understood from it.
struct Part {
    place: Place,
    text: String,
    heard: Heard,
    knows: Knows,
    name: String,
    /// It's only about time, like "January 11".
    bare: bool,
    /// It says so itself, like "Date: January 11".
    labelled: bool,
    /// Something about the plan, like the place. It's never the name.
    aside: bool,
    /// It says it already happened.
    over: bool,
    /// Most likely when a message was sent, like "2:03 PM".
    stamp: bool,
}

impl Part {
    fn new(text: String, place: Place, now: Moment) -> Part {
        let heard = still_this_year(read(&text, now), &text, now);
        let label = label(&text).unwrap_or_default();
        let labelled =
            TIMES.contains(&label.as_str()) || label.ends_with(" date") || label.ends_with(" time");
        let knows = match (heard.when(), heard.said_day) {
            (Some(_), true) => Knows::Both,
            (Some(_), false) => Knows::Time,
            _ if heard.passed.is_some() => Knows::Gone,
            (None, true) if is_score(&text) && !labelled => Knows::Nothing,
            (None, true) if heard.day.is_some() => Knows::Day,
            _ => Knows::Nothing,
        };
        let about_time = |w: String| [TIMES, PAST].iter().any(|list| list.contains(&w.as_str())) || digit(&w);
        let nameless = heard.name == "Reminder" || words(&heard.name).all(about_time);
        let bare = knows != Knows::Nothing && (labelled || nameless);
        // "Weekly sync" alone is a name, not a repeat.
        let name = if knows == Knows::Nothing && heard.repeat != Repeat::Once { &text } else { &heard.name };
        let mut part = Part {
            aside: ASIDE.contains(&label.as_str()),
            over: is_over(&text),
            stamp: false,
            name: clean(name),
            place,
            text,
            heard,
            knows,
            bare,
            labelled,
        };
        // One time with minutes, and not a range or "Time: 2:00 PM".
        let is_clock = |w: &String| w.split_once(':').is_some_and(|(h, m)| digit(h) && digit(m));
        let one = words(&part.text).filter(is_clock).count() == 1 && !part.text.contains(['-', '–']);
        let person = part.name.split(' ').count() < 4 && part.name.split(' ').all(starts_big);
        part.stamp = one
            && !labelled
            && match (bare, part.heard.said_day) {
                (true, false) => true,
                (true, true) => !part.round() && part.heard.date.is_none(),
                (false, _) => !part.round() && (person || part.minute().is_some_and(|m| m % 5 != 0)),
            };
        part
    }

    fn minute(&self) -> Option<u32> {
        self.heard.minute.or(self.heard.passed.map(Moment::minute))
    }

    /// The name starts after a number, like "Auditorium" in "January 8, 2:00 PM, Auditorium".
    fn comes_after_the_time(&self) -> bool {
        let first = self.name.split(' ').next().unwrap_or_default().to_lowercase();
        let text = self.text.to_lowercase();
        text.find(&first).is_some_and(|at| text[..at].contains(|c: char| c.is_ascii_digit()))
    }

    fn bigger_than(&self, size: f32) -> bool {
        self.place.size > 1.2 * size
    }

    /// People plan things at 3:00 or 3:30. Messages are sent at 3:07.
    fn round(&self) -> bool {
        self.minute().is_some_and(|m| m % 15 == 0)
    }

    fn can_name(&self) -> bool {
        // "Due date" and "P2,345.67" are about a reminder, but they don't say what it is.
        let says = |w: &String| {
            let known = [TIMES, PAST, LABELS].iter().any(|list| list.contains(&w.as_str()));
            !known && w.chars().filter(|c| c.is_alphabetic()).count() > 1
        };
        !self.over && self.says_something() && words(&self.name).any(|w| says(&w))
    }

    fn says_something(&self) -> bool {
        !self.bare && !self.aside && !self.name.is_empty()
    }
}

/// The text in the order people read it.
struct Page {
    pieces: Vec<Piece>,
    /// The row each piece is in.
    rows: Vec<usize>,
    /// Pieces that belong together, like the lines of one message.
    blocks: Vec<Vec<usize>>,
    /// The piece continues the one before it in its block. It only broke because the space was narrow.
    goes_on: Vec<bool>,
}

impl Page {
    fn new(lines: &[Vec<Piece>]) -> Page {
        let mut pieces: Vec<Piece> = lines.iter().flat_map(|line| split_wide(line)).collect();
        pieces.sort_by(|a, b| middle(a).total_cmp(&middle(b)));
        // Pieces beside each other are one row.
        let mut rows: Vec<Vec<Piece>> = Vec::new();
        for piece in pieces {
            match rows.last_mut().filter(|row| middle(&piece) - middle(&row[0]) < 0.5 * row[0].h.max(piece.h))
            {
                Some(row) => row.push(piece),
                None => rows.push(vec![piece]),
            }
        }
        let mut page = Page { pieces: vec![], rows: vec![], blocks: vec![], goes_on: vec![] };
        for (number, mut row) in rows.into_iter().enumerate() {
            row.sort_by(|a, b| a.x.total_cmp(&b.x));
            page.rows.extend(row.iter().map(|_| number));
            page.pieces.extend(row);
        }
        page.goes_on = vec![false; page.pieces.len()];
        for new in 0..page.pieces.len() {
            let pieces = &page.pieces;
            match page.blocks.iter_mut().rev().find(|b| together(&pieces[b[b.len() - 1]], &pieces[new])) {
                Some(block) => block.push(new),
                None => page.blocks.push(vec![new]),
            }
        }
        for block in &page.blocks {
            let lines: Vec<&Piece> = block.iter().map(|i| &page.pieces[*i]).collect();
            for (piece, on) in block[1..].iter().zip(continues(&lines)) {
                page.goes_on[*piece] = on;
            }
        }
        page
    }

    /// One block as text.
    fn join(&self, block: &[usize]) -> String {
        let mut text = String::new();
        for piece in block {
            if !text.is_empty() {
                text.push(if self.goes_on[*piece] { ' ' } else { '\n' });
            }
            text += &self.pieces[*piece].text;
        }
        text
    }

    /// Everything, row by row. Things beside each other are split by a tab, so a table can be pasted in Excel.
    fn text(&self) -> String {
        let mut text = String::new();
        for (i, piece) in self.pieces.iter().enumerate() {
            if i > 0 {
                let after = self.blocks.iter().any(|b| b.windows(2).any(|two| two == [i - 1, i]));
                text.push(match self.rows[i - 1] == self.rows[i] {
                    true => '\t',
                    false if after && self.goes_on[i] => ' ',
                    false => '\n',
                });
            }
            text += &piece.text;
        }
        text
    }

    /// A name when there's no time anywhere: the big title, or how the longest message starts.
    fn headline(&self, parts: &[Part]) -> String {
        // How big most of the letters are.
        let mut sizes: Vec<(f32, usize)> =
            self.pieces.iter().map(|p| (p.size(), p.text.chars().count())).collect();
        sizes.sort_by(|a, b| a.0.total_cmp(&b.0));
        let half = sizes.iter().map(|(_, letters)| letters).sum::<usize>() / 2;
        let mut so_far = 0;
        let usual = sizes.iter().find(|(_, letters)| {
            so_far += letters;
            so_far > half
        });
        let usual = usual.map_or(0.0, |(size, _)| *size);
        let size = |block: usize| self.join(&self.blocks[block]).chars().count();
        let good = |i: &usize| {
            let p = &parts[*i];
            p.says_something() && !p.stamp && p.name.split(' ').count() > 1
        };
        let all = || 0..parts.len();
        let title = all().filter(good).find(|i| parts[*i].bigger_than(1.1 * usual));
        let longest = || all().filter(good).rev().max_by_key(|i| size(parts[*i].place.block));
        let start = |i: usize| all().filter(good).find(|j| parts[*j].place.block == parts[i].place.block);
        let found = title
            .or_else(|| longest().and_then(start))
            .or_else(|| all().find(|i| parts[*i].says_something()));
        found.map_or("Screenshot".into(), |i| whole_title(parts, i, usual))
    }
}

fn middle(piece: &Piece) -> f32 {
    piece.y + piece.h / 2.0
}

/// Makes one piece out of a row of words, or more if there's a wide gap, like between a message and its time.
fn split_wide(line: &[Piece]) -> Vec<Piece> {
    let mut heights: Vec<f32> = line.iter().map(|word| word.h).collect();
    heights.sort_by(f32::total_cmp);
    let tall = heights.get(heights.len() / 2).copied().unwrap_or_default();
    let mut pieces: Vec<Piece> = Vec::new();
    for word in line.iter().filter(|w| !w.text.trim().is_empty()) {
        match pieces.last_mut().filter(|p| word.x - (p.x + p.w) < 1.2 * tall) {
            Some(piece) => {
                let bottom = (piece.y + piece.h).max(word.y + word.h);
                piece.y = piece.y.min(word.y);
                piece.h = bottom - piece.y;
                piece.w = word.x + word.w - piece.x;
                piece.text = format!("{} {}", piece.text, word.text.trim());
            }
            None => pieces.push(Piece { text: word.text.trim().into(), ..word.clone() }),
        }
    }
    // A profile picture or an icon is often read as one round letter in front of the text.
    let icon = |a: &Piece, b: &Piece| ICONS.contains(&a.text.as_str()) && b.x - (a.x + a.w) < 4.0 * tall;
    if pieces.len() > 1 && icon(&pieces[0], &pieces[1]) {
        pieces.remove(0);
    }
    for piece in &mut pieces {
        piece.text = fix_times(&piece.text);
    }
    pieces
}

/// Two lines of one block: close under each other, about the same size, and lined up on the left or in the middle.
fn together(above: &Piece, below: &Piece) -> bool {
    let size = above.h.max(below.h);
    let down = middle(below) - middle(above);
    let left = (above.x - below.x).abs() < 1.5 * size;
    let centered = (above.x + above.w / 2.0 - below.x - below.w / 2.0).abs() < size;
    (0.5 * size..2.0 * size).contains(&down) && size < 1.7 * above.h.min(below.h) && (left || centered)
}

/// For each line after the first: is it still the same sentence as the line above it?
fn continues(lines: &[&Piece]) -> Vec<bool> {
    let widest = lines.iter().map(|l| l.w).fold(0.0, f32::max);
    let count = |line: &Piece| line.text.chars().count();
    let last = |line: &Piece| line.text.rsplit(' ').next().unwrap_or_default().to_lowercase();
    // It could be, if the first word of the next line didn't fit on this one anymore.
    let could = |two: &[&Piece]| {
        let (above, below) = (two[0], two[1]);
        let first = below.text.split(' ').next().unwrap_or_default();
        let full =
            above.w + (first.chars().count() + 1) as f32 * above.w / count(above).max(1) as f32 >= widest;
        let number = first.trim_end_matches(['.', ')']);
        let list = first.starts_with(['-', '•', '*', '·', '–', '●', '▪', '○', '□', '☐'])
            || (number.len() < first.len() && number.len() < 3 && number.chars().all(|c| c.is_ascii_digit()));
        let title = shouts(&above.text) && below.text.contains(char::is_lowercase);
        let time = digit(&last(above)) || ["am", "pm", "nn"].contains(&last(above).as_str());
        // Bigger letters are a title. A few letters, like "slides.", are too few to tell.
        let title = title || above.size() > below.size() * if count(below) < 12 { 1.6 } else { 1.25 };
        let apart = list || title || is_link(first) || (time && starts_big(first));
        full && count(above) >= 14 && !apart && label(&below.text).is_none()
    };
    // It is, if the sentence clearly isn't finished yet.
    let sure = |two: &[&Piece]| {
        let end = two[0].text.chars().last().unwrap_or_default();
        let open = end == ','
            || two[1].text.starts_with(char::is_lowercase)
            || (is_month(&last(two[0])) && digit(&two[1].text))
            || JOINS.contains(&last(two[0]).as_str());
        could(two) && open && !['.', '!', '?', ':'].contains(&end)
    };
    // One of those, and the whole block is a paragraph.
    let paragraph = lines.windows(2).any(sure);
    let long = |line: &Piece| {
        let end = last(line);
        let word = end.chars().all(char::is_alphabetic) && !TIMES.contains(&end.as_str());
        count(line) >= 30 && word && label(&line.text).is_none()
    };
    lines.windows(2).map(|two| could(two) && (paragraph || long(two[0]))).collect()
}

/// "Due date" in "Due date: January 4", in small letters.
fn label(text: &str) -> Option<String> {
    let (label, rest) = text.split_once(':')?;
    let fine =
        label.split_whitespace().count() < 4 && !digit(label) && (rest.is_empty() || rest.starts_with(' '));
    fine.then(|| label.trim().to_lowercase())
}

/// "FINAL EXAM"
fn shouts(text: &str) -> bool {
    let letters = || text.chars().filter(|c| c.is_alphabetic());
    letters().count() > 3 && letters().all(char::is_uppercase)
}

/// It starts with a number, like "3" or "5pm".
fn digit(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_digit())
}

/// "January", "Jan" or "Jan."
fn is_month(word: &str) -> bool {
    let word = word.trim_end_matches('.').to_lowercase();
    word.len() > 2 && MONTHS.iter().any(|month| *month == word || month[..3] == word)
}

fn starts_big(word: &str) -> bool {
    word.starts_with(char::is_uppercase)
}

/// The words without the marks around them, in small letters.
fn words(text: &str) -> impl Iterator<Item = String> {
    text.split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
        .filter(|w| !w.is_empty())
}

/// People type "dec 21" for the next one. In a picture it's the one that just passed, like in
/// "December 21 at 9:00 AM" above a post.
fn still_this_year(mut heard: Heard, text: &str, now: Moment) -> Heard {
    if let Some(day) = heard.day.filter(|day| now.day().until(*day) > 300) {
        let (year, month, date) = day.parts();
        if let Some(day) = Day::new(year - 1, month, date).filter(|_| !text.contains(&year.to_string())) {
            heard.passed = Some(Moment::new(day, heard.minute.unwrap_or(0)));
            (heard.day, heard.minute) = (None, None);
        }
    }
    heard
}

/// "Score 7/10" or "open 24/7". It's only a date in "on 7/10" or "by 1/5".
fn is_score(sentence: &str) -> bool {
    let words: Vec<String> = words(sentence).collect();
    let score = |w: &String| {
        w.split_once('/')
            .is_some_and(|(a, b)| [a, b].iter().all(|n| !n.is_empty() && n.parse::<u8>().is_ok()))
    };
    words.iter().position(score).is_some_and(|at| at == 0 || !BEFORE_DATES.contains(&words[at - 1].as_str()))
}

/// "yesterday at 4:05 PM", "kanina", "2 hours ago", "Seen 2:05 PM". Not "yung kahapon, bukas na".
fn is_over(sentence: &str) -> bool {
    let words: Vec<String> = words(sentence).collect();
    let is = |word: &String, list: &[&str]| list.contains(&word.as_str());
    let ahead = words.iter().any(|w| is(w, AHEAD));
    (!ahead && words.iter().any(|w| is(w, OVER)))
        || words.first().is_some_and(|w| is(w, SENT))
        || words.windows(2).any(|two| two[0] == "last" && is(&two[1], PAST))
}

/// Fixes letters that were read wrong inside a time or a date: "3:OO PM", "l2nn", "5prn", "gam" and "Dec 2S".
fn fix_times(text: &str) -> String {
    let mut fixed: Vec<String> = Vec::new();
    for word in text.split(' ').filter(|w| !w.is_empty()) {
        let after_month = fixed.last().is_some_and(|w| is_month(w));
        // In "30 gpm" it's gallons per minute.
        let after_number = fixed.last().is_some_and(|w| w.ends_with(|c: char| c.is_ascii_digit()));
        let inside = word.trim_matches(['(', ')', ',', '.', '!', '?', ';']);
        let at = word.find(inside).unwrap_or_default();
        let new = fix_time(inside, after_month, after_number).unwrap_or_else(|| inside.into());
        fixed.push(format!("{}{new}{}", &word[..at], &word[at + inside.len()..]));
    }
    fixed.join(" ")
}

fn fix_time(word: &str, after_month: bool, after_number: bool) -> Option<String> {
    let low = word.to_ascii_lowercase();
    let halves = [
        ("arn", "am"),
        ("prn", "pm"),
        ("a.m", "a.m"),
        ("p.m", "p.m"),
        ("12m", "12nn"),
        ("12rn", "12nn"),
        ("12rin", "12nn"),
        ("am", "am"),
        ("pm", "pm"),
        ("nn", "nn"),
        ("mn", "mn"),
    ];
    let half = halves.into_iter().find(|(read, _)| low.ends_with(read));
    let (digits, half) = match half {
        Some((read, _)) if read.starts_with("12") => return (low == read).then(|| "12nn".into()),
        Some((read, right)) if right == read => word.split_at(word.len() - read.len()),
        Some((read, right)) => (&word[..word.len() - read.len()], right),
        None => (word, ""),
    };
    // A small g looks just like a 9.
    let nine = ["g", "q"].contains(&digits) && !half.is_empty() && !after_number;
    let like_digits = !digits.is_empty()
        && digits.len() <= 5
        && digits.chars().all(|c| "0123456789OolI|SBgq:.".contains(c))
        && (digits.contains(|c: char| c.is_ascii_digit()) || digits.contains(':') || nine);
    if !like_digits || (half.is_empty() && !digits.contains(':') && !after_month) {
        return None;
    }
    let right = |c| match c {
        'O' | 'o' => '0',
        'l' | 'I' | '|' => '1',
        'S' => '5',
        'B' => '8',
        'g' | 'q' => '9',
        c => c,
    };
    Some(digits.chars().map(right).chain(half.chars()).collect())
}

/// Splits at the end of a line and after . ! ? but not inside "3 p.m. sharp" or "Dr. Cruz".
fn sentences(text: &str) -> Vec<String> {
    let mut all = Vec::new();
    for line in text.lines() {
        let mut sentence = String::new();
        for word in line.split(' ') {
            if ["|", "•", "·", "⋅"].contains(&word) {
                all.push(std::mem::take(&mut sentence));
                continue;
            }
            if !sentence.is_empty() {
                sentence.push(' ');
            }
            sentence += word;
            let short = word.trim_end_matches('.').to_lowercase();
            let ends = match word.chars().last() {
                Some('!' | '?' | ';') => true,
                Some('.') => short.len() > 1 && !short.contains('.') && !SHORT.contains(&short.as_str()),
                _ => false,
            };
            if ends {
                all.push(std::mem::take(&mut sentence));
            }
        }
        all.push(sentence);
    }
    all.retain(|s| words(s).next().is_some());
    all
}

/// Takes the hello, the thank you and the links off a name, and keeps it short.
fn clean(name: &str) -> String {
    let mut name = name.split_whitespace().filter(|w| !is_link(w)).collect::<Vec<_>>().join(" ");
    // "Hi Pau, ..." or "Guys, reminder: ..." or "What: ..."
    while let Some((start, rest)) = name.split_once([',', ':', '!']) {
        let hello: Vec<String> = words(start).collect();
        let is = |i: usize, list: &[&str]| hello.get(i).is_some_and(|w| list.contains(&w.as_str()));
        let greeting = hello.len() < 5 && is(0, &HELLO[..GREETINGS]);
        let label = hello.len() == 1 && is(0, TITLE) && name[start.len()..].starts_with(':');
        let only_hello = !hello.is_empty() && (0..hello.len()).all(|i| is(i, HELLO));
        if !(greeting || label || only_hello) || rest.trim().is_empty() {
            break;
        }
        name = rest.trim().into();
    }
    if words(&name).all(|w| HELLO.contains(&w.as_str()) || LAST.contains(&w.as_str())) {
        return String::new();
    }
    // "Submit your timesheets so payroll can process them": the first part says enough.
    let reason = REASONS.iter().filter_map(|word| name.find(word)).filter(|at| *at > 14).min();
    if let Some(at) = reason.filter(|_| name.chars().count() > LONG) {
        name.truncate(at);
    }
    loop {
        let trimmed = name.trim_end_matches([' ', ',', '.', '!', '?', ';', ':', '-', '–', '~', '|']);
        let (first, last) =
            (trimmed.split(' ').next().unwrap_or(""), trimmed.rsplit(' ').next().unwrap_or(""));
        let is = |word: &str, list: &[&str]| words(word).next().is_some_and(|w| list.contains(&w.as_str()));
        // "Same link as before" and "the day after" are complete.
        let one_before = trimmed.rsplit(' ').nth(1).unwrap_or("");
        let complete = is(last, &["before", "after"]) && is(one_before, COMPLETE);
        let next = match trimmed.contains(' ') {
            true if is(last, LAST) && !complete => &trimmed[..trimmed.len() - last.len()],
            true if is(first, FIRST) => trimmed[first.len()..].trim_start(),
            _ => trimmed,
        };
        if next.len() == name.len() {
            break;
        }
        name = next.into();
    }
    if name.chars().count() > LONGEST {
        let cut: String = name.chars().take(LONGEST).collect();
        name = format!("{}…", cut.rsplit_once(' ').map_or(cut.as_str(), |(words, _)| words));
    }
    let mut letters = name.chars();
    match letters.next() {
        // Not for "iPhone" or "e-GCash".
        Some(first) if !name.split(' ').next().unwrap_or_default().contains(char::is_uppercase) => {
            first.to_uppercase().chain(letters).collect()
        }
        _ => name,
    }
}

fn is_link(word: &str) -> bool {
    word.contains("://") || word.starts_with("www.") || word.contains(".com/")
}

/// Longer names stop at the first of these.
const LONG: usize = 45;
const REASONS: &[&str] = &[
    ", ",
    " so ",
    " because ",
    " since ",
    " before ",
    " if ",
    " and ",
    " kasi ",
    " dahil ",
    " para ",
    " kung ",
];

/// Longer names are cut here. The whole text is still in the note.
const LONGEST: usize = 70;

/// What a profile picture or an icon gets read as.
const ICONS: &[&str] = &["O", "0", "o", "e", "C", "G", "Q", "©", "®", "@", "•", "°", "~", "|", "¢", "€"];

/// How many of the words in HELLO can have a name after them.
const GREETINGS: usize = 11;

/// Words people start a message with. "Hi Pau, " is not part of the reminder.
#[rustfmt::skip]
const HELLO: &[&str] = &[
    "hi", "hello", "hey", "good", "magandang", "ay", "uy", "oy", "hoy", "sorry", "dear",
    "guys", "team", "everyone", "all", "class", "reminder", "paalala", "fyi", "psa", "attention", "announcement",
    "note", "ps", "btw", "update", "wait", "ok", "okay", "sige", "yes", "opo", "oo", "ah", "correction", "mali",
    "again", "ulit", "po", "students",
];

/// Words people end a message with, and what's left behind when the time is taken out.
#[rustfmt::skip]
const LAST: &[&str] = &[
    "ha", "hah", "po", "pls", "plss", "please", "pakiusap", "thanks", "thank", "you", "thankyou", "thx", "ty", "tysm",
    "salamat", "guys", "ay", "sir", "ma'am", "maam", "mam", "ah", "ok", "okay", "okie", "noted", "pala", "is", "are", "be",
    "will", "to", "at", "on", "by", "for", "from", "with", "of", "and", "or", "the", "sa", "ng", "para", "kay",
    "until", "before", "after", "due", "na", "scheduled", "held", "gaganapin", "yung", "ung", "ang", "pst", "pht", "phst", "gmt+8", "utc+8",
];

/// In front of "before" or "after", at the end of a name.
const COMPLETE: &[&str] = &["as", "like", "than", "never", "day", "night", "week", "month"];

/// Words that say nothing at the start of a name.
const FIRST: &[&str] =
    &["please", "pls", "kindly", "pala", "nga", "yung", "ung", "yun", "and", "so", "then", "tapos"];

/// "What: Christmas party": the name comes after it.
const TITLE: &[&str] =
    &["what", "event", "subject", "title", "topic", "activity", "agenda", "ano", "task", "re"];

/// "Venue: Function Hall" is never the name.
#[rustfmt::skip]
const ASIDE: &[&str] = &[
    "where", "venue", "place", "location", "room", "link", "zoom link", "meeting id", "passcode", "who", "from", "to",
    "cc", "bcc", "dress code", "attire", "fee", "contact", "speaker", "speakers", "host", "saan", "sino",
];

/// "Deadline: January 8" and "Time: 9 AM" are only about time.
#[rustfmt::skip]
const TIMES: &[&str] = &[
    "deadline", "due", "when", "date", "time", "day", "schedule", "start", "starts", "starting", "end", "ends",
    "kailan", "petsa", "oras", "araw", "from", "to", "until", "till", "hanggang", "at", "on", "by", "and", "sa", "ng",
    "am", "pm", "nn", "mn", "noon", "midnight", "a.m", "p.m", "pst", "pht",
];

/// Names of numbers.
const LABELS: &[&str] =
    &["amount", "total", "balance", "price", "status", "qty", "id", "ref", "points", "page"];

/// "3pm pala" or "Monday na lang": an earlier plan changed.
#[rustfmt::skip]
const CHANGED: &[&str] = &[
    "pala", "mali", "instead", "rather", "nalang", "resched", "reschedule", "rescheduled", "move", "moved",
    "change", "changed", "correction", "usog", "inusog", "lipat", "nilipat",
];

/// It already happened, so it can't be a reminder.
const OVER: &[&str] = &["yesterday", "kahapon", "kanina", "ago", "noong", "nung", "nakaraang"];

/// It hasn't happened yet, whatever else the sentence says.
const AHEAD: &[&str] = &["bukas", "tomorrow", "mamaya", "mamayang", "makalawa", "next"];

/// What stands in front of a date like 1/5.
const BEFORE_DATES: &[&str] =
    &["on", "by", "sa", "until", "due", "before", "for", "hanggang", "this", "ng", "date", "bago"];

/// "Seen 2:05 PM"
const SENT: &[&str] = &["seen", "sent", "delivered", "edited", "posted", "received", "published", "uploaded"];

/// "last friday"
#[rustfmt::skip]
const PAST: &[&str] = &[
    "night", "week", "month", "year", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday",
    "lunes", "martes", "miyerkules", "huwebes", "biyernes", "sabado", "linggo",
];

/// A line that ends with one of these isn't finished yet.
#[rustfmt::skip]
const JOINS: &[&str] = &[
    "sa", "ng", "ang", "yung", "na", "at", "o", "para", "kay", "nang", "mga", "si", "ni", "the", "a", "an", "of", "on",
    "in", "by", "for", "to", "and", "or", "with", "from", "is", "are", "be", "before", "after", "until", "this", "your",
    "our", "my", "no", "dr.", "mr.", "ms.", "mrs.", "engr.",
];

/// A dot after these doesn't end the sentence.
const SHORT: &[&str] =
    &["mr", "ms", "mrs", "dr", "engr", "atty", "prof", "sr", "jr", "no", "st", "vs", "etc", "sta"];

#[rustfmt::skip]
const MONTHS: &[&str] = &[
    "january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november",
    "december",
];
