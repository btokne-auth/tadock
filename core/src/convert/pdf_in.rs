//! Reads PDF files. A PDF only knows where every letter is, so this finds the lines, paragraphs,
//! columns, lists and tables that a person sees.

use super::Trouble;
use super::doc::{Block, Mark, Run, Words, add, letters, plain, trim};
use super::pdf_file::Pdf;
use super::pdf_ink::{Dot, Ink, Known, Rule, Sheet, sheet};
use crate::snap::Piece;
use std::collections::{HashMap, HashSet};

/// Reads the text in a picture of a page, for pages that were scanned. The places are in points.
pub type Eyes<'a> = &'a mut dyn FnMut(usize) -> Option<Vec<Vec<Piece>>>;

pub fn read(bytes: &[u8], eyes: Eyes) -> Result<Vec<Block>, Trouble> {
    let pdf = Pdf::open(bytes)?;
    let mut known = Known::default();
    let mut pages = Vec::new();
    for (i, page) in pdf.pages().iter().enumerate() {
        let mut sheet = sheet(&pdf, page, &mut known);
        let good = sheet.ink.iter().filter(|ink| !ink.c.is_whitespace() && ink.c != '\u{FFFD}').count();
        let scanned = good < 12 && sheet.pictures > 0.15;
        let mut seen = false;
        if (scanned || sheet.unknown > good / 4)
            && let Some(rows) = eyes(i)
        {
            sheet.ink = from_eyes(&rows);
            sheet.rules.clear();
            seen = true;
        }
        pages.push(Page::new(sheet, seen));
    }
    without_repeats(&mut pages);
    let look = Usual::new(&pages);
    let mut out: Vec<Block> = Vec::new();
    let mut code = None;
    for page in pages {
        let blocks = page.blocks(&look, &mut code);
        join(&mut out, blocks, &look);
    }
    Ok(out)
}

/// Words that were read from a picture, as if they were on the page.
fn from_eyes(rows: &[Vec<Piece>]) -> Vec<Ink> {
    let mut out = Vec::new();
    for row in rows {
        let mut lows: Vec<f32> = row.iter().map(|word| word.y + word.h).collect();
        lows.sort_by(f32::total_cmp);
        let Some(low) = lows.get(lows.len() / 2) else { continue };
        let size = row.iter().map(|word| word.h).fold(0.0, f32::max);
        for word in row {
            let count = word.text.chars().count().max(1);
            let one = word.w / count as f32;
            for (i, c) in word.text.chars().enumerate() {
                let x = word.x + one * i as f32;
                let look = Ink {
                    c,
                    x,
                    end: x + one,
                    y: *low,
                    size,
                    bold: false,
                    italic: false,
                    mono: false,
                    aside: false,
                    turned: 0,
                    link: 0,
                };
                out.push(look);
            }
            out.push(Ink { c: ' ', ..*out.last().unwrap() });
        }
    }
    out
}

/// Letters next to each other, with no wide gap between them.
#[derive(Clone, Default)]
struct Part {
    x: f32,
    end: f32,
    y: f32,
    size: f32,
    /// The letters, and if there is a space in front of each one.
    ink: Vec<(Ink, bool)>,
    /// There is a gap before it without a space, like between two cells.
    apart: bool,
}

impl Part {
    fn new(ink: Ink) -> Part {
        Part { x: ink.x, end: ink.end, y: ink.y, size: ink.size, ink: vec![(ink, false)], apart: false }
    }

    fn text(&self) -> String {
        let mut out = String::new();
        for (ink, space) in &self.ink {
            if *space {
                out.push(' ');
            }
            out.push(ink.c);
        }
        out
    }

    /// The part is one line, but some of it can be higher and smaller, like in "x²".
    fn takes(&self, y: f32, size: f32) -> bool {
        let away = (self.y - y).abs();
        let (big, small) = (self.size.max(size), self.size.min(size));
        away < big * 0.18 || small < big * 0.82 && away < big * 0.55
    }

    fn append(&mut self, other: Part) {
        if other.size > self.size {
            (self.size, self.y) = (other.size, other.y);
        }
        let gap = other.x - self.end;
        let mut first = true;
        for (ink, space) in other.ink {
            self.ink.push((ink, space || first && gap > self.size * 0.12));
            first = false;
        }
        self.end = self.end.max(other.end);
    }
}

/// Everything at the same height, from left to right. Or a whole table.
#[derive(Clone)]
struct Row {
    y: f32,
    /// How far down it goes. The same as `y`, except for a table.
    low: f32,
    parts: Vec<Part>,
    table: Option<Block>,
    x: f32,
    end: f32,
}

impl Row {
    fn new(mut parts: Vec<Part>) -> Row {
        parts.sort_by(|a, b| a.x.total_cmp(&b.x));
        let big = parts.iter().max_by(|a, b| a.size.total_cmp(&b.size)).unwrap();
        let (y, x) = (big.y, parts[0].x);
        let end = parts.iter().map(|p| p.end).fold(f32::MIN, f32::max);
        Row { y, low: y, parts, table: None, x, end }
    }

    fn size(&self) -> f32 {
        // The size that most of its letters have.
        let mut count: Vec<(f32, usize)> = Vec::new();
        for part in &self.parts {
            for (ink, _) in &part.ink {
                match count.iter_mut().find(|(size, _)| (*size - ink.size).abs() < 0.3) {
                    Some((_, n)) => *n += 1,
                    None => count.push((ink.size, 1)),
                }
            }
        }
        count.iter().max_by_key(|(_, n)| *n).map_or(0.0, |(size, _)| *size)
    }

    fn text(&self) -> String {
        self.parts.iter().map(Part::text).collect::<Vec<_>>().join("  ")
    }

    fn all(&self, what: fn(&Ink) -> bool) -> bool {
        self.parts.iter().all(|part| part.ink.iter().all(|(ink, _)| what(ink)))
    }

    /// Lined up with spaces: every letter is as wide as the others, and so is every gap. This says how
    /// wide that is. In a table, the columns start anywhere.
    fn grid(&self) -> Option<f32> {
        if self.table.is_some() || !self.all(|ink| ink.mono) {
            return None;
        }
        let ink = || self.parts.iter().flat_map(|part| &part.ink).map(|(ink, _)| ink);
        let one = ink().next().map(|ink| ink.end - ink.x)?;
        let fits = |ink: &Ink| {
            let at = (ink.x - self.x) / one;
            (ink.end - ink.x - one).abs() < one * 0.04 && (at - at.round()).abs() < 0.15
        };
        (one > 0.0 && ink().all(fits)).then_some(one)
    }

    /// The row as one part, with wide gaps as tabs.
    fn joined(&self) -> Vec<(Ink, bool)> {
        let mut out: Vec<(Ink, bool)> = Vec::new();
        for (i, part) in self.parts.iter().enumerate() {
            if i > 0 {
                let last = out.last().unwrap().0;
                let gap = part.x - self.parts[i - 1].end;
                if gap > last.size * 2.5 {
                    out.push((Ink { c: '\t', ..last }, false));
                    out.extend(part.ink.iter().copied());
                    continue;
                }
            }
            for (j, (ink, space)) in part.ink.iter().enumerate() {
                out.push((*ink, *space || i > 0 && j == 0));
            }
        }
        out
    }
}

struct Page {
    rows: Vec<Row>,
    /// Text that goes in another direction, like up along the side.
    others: Vec<Vec<Row>>,
    links: Vec<String>,
    high: f32,
    seen: bool,
}

impl Page {
    fn new(mut sheet: Sheet, seen: bool) -> Page {
        let mut ways: Vec<Vec<Ink>> = vec![Vec::new(); 4];
        for ink in std::mem::take(&mut sheet.ink) {
            ways[ink.turned as usize].push(ink);
        }
        let tables = if ways[0].is_empty() { Vec::new() } else { tables(&mut ways[0], &sheet.rules, &sheet) };
        let mut rows: Vec<Vec<Row>> = ways.into_iter().map(rows).collect();
        rows[0].extend(tables);
        rows[0].sort_by(|a, b| a.y.total_cmp(&b.y));
        // The most used direction is the page itself.
        let count = |rows: &Vec<Row>| rows.iter().flat_map(|r| &r.parts).map(|p| p.ink.len()).sum::<usize>();
        for dot in &sheet.dots {
            with_dot(&mut rows[0], dot);
        }
        let has_table = rows[0].iter().any(|row| row.table.is_some());
        let main = if has_table { 0 } else { (0..4).rev().max_by_key(|i| count(&rows[*i])).unwrap_or(0) };
        let high = if main % 2 == 0 { sheet.high } else { sheet.wide };
        let first = rows.remove(main);
        Page { rows: first, others: rows, links: sheet.links, high, seen }
    }

    /// `code` is where the lines of code start, if the page before ended with some. It may go on here.
    fn blocks(self, look: &Usual, code: &mut Option<f32>) -> Vec<Block> {
        let mut out = Vec::new();
        for column in columns(self.rows) {
            Writer { look, links: &self.links, seen: self.seen, out: &mut out, code }.column(&column);
        }
        for rows in self.others.into_iter().filter(|rows| !rows.is_empty()) {
            for column in columns(rows) {
                Writer { look, links: &self.links, seen: true, out: &mut out, code }.column(&column);
            }
        }
        code.take_if(|_| !matches!(out.last(), Some(Block::Code { .. })));
        out
    }
}

/// Finds the rows. Most programs write a line from left to right, but not all of them.
fn rows(ink: Vec<Ink>) -> Vec<Row> {
    // If the spaces between words are there, a gap without one means something.
    let real = ink.iter().filter(|ink| ink.c == ' ').count() * 60 > ink.len();
    let mut parts: Vec<Part> = Vec::new();
    let mut space = false;
    for ink in ink {
        if ink.c.is_whitespace() {
            space = true;
            continue;
        }
        let was_space = std::mem::take(&mut space);
        let Some(last) = parts.last_mut() else {
            parts.push(Part::new(ink));
            continue;
        };
        let gap = ink.x - last.end;
        let big = last.size.max(ink.size);
        let apart = real && !was_space && gap > big * 0.35 && (last.y - ink.y).abs() < big * 0.05;
        if !apart
            && last.takes(ink.y, ink.size)
            && gap > -big * 0.4
            && gap < big * 0.9
            && ink.x > last.x - 0.1
        {
            // Some programs draw a letter twice to make it look bold.
            let (before, _) = last.ink.last().unwrap();
            if before.c == ink.c && (before.x - ink.x).abs() < (ink.end - ink.x) * 0.3 {
                continue;
            }
            let space = was_space && gap > big * 0.02;
            let one = Part { ink: vec![(ink, space)], ..Part::new(ink) };
            last.append(one);
        } else {
            parts.push(Part { apart, ..Part::new(ink) });
        }
    }
    for part in &mut parts {
        spaces(part);
    }

    parts.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    let mut rows: Vec<Vec<Part>> = Vec::new();
    for part in parts {
        let home = rows.iter_mut().rev().take(6).find(|row| {
            let big = row.iter().max_by(|a, b| a.size.total_cmp(&b.size)).unwrap();
            // Not over something else that is already in that row.
            big.takes(part.y, part.size)
                && row.iter().all(|p| p.end < part.x + part.size * 0.4 || part.end < p.x + p.size * 0.4)
        });
        match home {
            Some(row) => row.push(part),
            None => rows.push(vec![part]),
        }
    }
    let one = |mut row: Vec<Part>| {
        row.sort_by(|a, b| a.x.total_cmp(&b.x));
        let mut out: Vec<Part> = Vec::new();
        for part in row {
            match out.last_mut() {
                Some(last) if !part.apart && part.x - last.end < last.size.max(part.size) * 0.9 => {
                    last.append(part)
                }
                _ => out.push(part),
            }
        }
        Row::new(out)
    };
    let mut rows: Vec<Row> = rows.into_iter().map(one).collect();
    rows.sort_by(|a, b| a.y.total_cmp(&b.y));
    rows
}

/// Browsers draw the dots of a list as small circles. This puts a letter there instead.
fn with_dot(rows: &mut [Row], dot: &Dot) {
    let middle = (dot.y + dot.low) / 2.0;
    let fits = |row: &&mut Row| {
        let size = row.size();
        row.table.is_none()
            && (row.y - size * 0.32 - middle).abs() < size * 0.22
            && dot.end - dot.x < size * 0.7
            && row.parts.iter().any(|p| (0.0..size * 2.4).contains(&(p.x - dot.end)))
            && row.parts.iter().all(|p| p.x > dot.end || p.end < dot.x)
    };
    let Some(row) = rows.iter_mut().find(fits) else { return };
    let at = row.parts.iter().position(|p| p.x > dot.end).unwrap_or(0);
    let next = &mut row.parts[at];
    let c = if dot.full { '•' } else { '◦' };
    let ink = Ink { c, x: dot.x, end: dot.end, ..next.ink[0].0 };
    next.ink[0].1 = true;
    next.ink.insert(0, (ink, false));
    next.x = dot.x;
    row.x = row.x.min(dot.x);
}

/// Some files have no spaces, only gaps. In "H E A D" the same gap is only a look.
fn spaces(part: &mut Part) {
    let size = part.size;
    let mut gaps: Vec<f32> = part.ink.windows(2).map(|two| two[1].0.x - two[0].0.end).collect();
    let real = part.ink.iter().filter(|(_, space)| *space).count();
    if gaps.len() < 3 {
        return;
    }
    gaps.sort_by(f32::total_cmp);
    let usual = gaps[gaps.len() / 2];
    if usual > size * 0.08 {
        for i in 1..part.ink.len() {
            let gap = part.ink[i].0.x - part.ink[i - 1].0.end;
            part.ink[i].1 =
                gap > usual + size * 0.15 || real > 0 && real * 3 < part.ink.len() && part.ink[i].1;
        }
    }
}

/// Tables with lines around their cells. Their letters are taken off the page.
fn tables(ink: &mut Vec<Ink>, rules: &[Rule], sheet: &Sheet) -> Vec<Row> {
    let mut lines: Vec<Rule> = Vec::new();
    let mut sorted = rules.to_vec();
    sorted
        .sort_by(|a, b| a.across.cmp(&b.across).then(a.at.total_cmp(&b.at)).then(a.from.total_cmp(&b.from)));
    // Lines are often drawn in pieces, one for every cell.
    for rule in sorted {
        let same = lines.iter_mut().rev().take(400).find(|l| {
            l.across == rule.across
                && (l.at - rule.at).abs() < 1.6
                && rule.from < l.to + 2.5
                && rule.to > l.from - 2.5
        });
        match same {
            Some(line) => (line.from, line.to) = (line.from.min(rule.from), line.to.max(rule.to)),
            None => lines.push(rule),
        }
    }
    let (across, down): (Vec<Rule>, Vec<Rule>) = lines.into_iter().partition(|l| l.across);
    if across.len() < 2 || down.is_empty() || across.len() * down.len() > 4_000_000 {
        return Vec::new();
    }
    // Lines that touch each other are the same table.
    let mut group: Vec<usize> = (0..across.len() + down.len()).collect();
    fn first(group: &mut [usize], mut i: usize) -> usize {
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    }
    for (a, one) in across.iter().enumerate() {
        for (d, two) in down.iter().enumerate() {
            if (one.from - 3.0..one.to + 3.0).contains(&two.at)
                && (two.from - 3.0..two.to + 3.0).contains(&one.at)
            {
                let (a, b) = (first(&mut group, a), first(&mut group, across.len() + d));
                group[a] = b;
            }
        }
    }
    let mut all: HashMap<usize, (Vec<Rule>, Vec<Rule>)> = HashMap::new();
    for i in 0..group.len() {
        let home = all.entry(first(&mut group, i)).or_default();
        match i.checked_sub(across.len()) {
            None => home.0.push(across[i]),
            Some(i) => home.1.push(down[i]),
        }
    }
    let mut all: Vec<_> = all.into_values().collect();
    all.sort_by(|a, b| a.0.first().map_or(0.0, |l| l.at).total_cmp(&b.0.first().map_or(0.0, |l| l.at)));
    all.into_iter().filter_map(|(across, down)| grid(ink, &across, &down, sheet)).collect()
}

fn grid(ink: &mut Vec<Ink>, across: &[Rule], down: &[Rule], sheet: &Sheet) -> Option<Row> {
    if across.len() < 2 || down.is_empty() {
        return None;
    }
    let places = |own: &[Rule], other: &[Rule]| {
        let mut all: Vec<f32> = own.iter().map(|l| l.at).collect();
        // The outer lines are sometimes left out.
        all.push(other.iter().map(|l| l.from).fold(f32::MAX, f32::min));
        all.push(other.iter().map(|l| l.to).fold(f32::MIN, f32::max));
        all.sort_by(f32::total_cmp);
        all.dedup_by(|b, a| *b - *a < 4.0);
        all
    };
    let (xs, ys) = (places(down, across), places(across, down));
    let (wide, high) = (xs.len() - 1, ys.len() - 1);
    if wide < 2 || high < 1 || wide * high > 200_000 || wide * high < 2 {
        return None;
    }
    let between = |lines: &[Rule], at: f32, middle: f32| {
        lines.iter().any(|l| (l.at - at).abs() < 4.0 && (l.from - 1.0..l.to + 1.0).contains(&middle))
    };
    let middle = |all: &[f32], i: usize| (all[i] + all[i + 1]) / 2.0;
    // Without a line between them, two cells are one. The text goes in the first one.
    let mut home = vec![0usize; wide * high];
    for r in 0..high {
        for c in 0..wide {
            home[r * wide + c] = if c > 0 && !between(down, xs[c], middle(&ys, r)) {
                home[r * wide + c - 1]
            } else if r > 0 && !between(across, ys[r], middle(&xs, c)) {
                home[(r - 1) * wide + c]
            } else {
                r * wide + c
            };
        }
    }
    let find = |all: &[f32], at: f32| all.windows(2).position(|two| (two[0]..two[1]).contains(&at));
    let mut cells: Vec<Vec<Ink>> = vec![Vec::new(); wide * high];
    let mut rest = Vec::new();
    for one in ink.iter() {
        match (find(&xs, (one.x + one.end) / 2.0), find(&ys, one.y - one.size * 0.3)) {
            (Some(c), Some(r)) => cells[home[r * wide + c]].push(*one),
            _ => rest.push(*one),
        }
    }
    let count = |cell: &Vec<Ink>| cell.iter().filter(|ink| !ink.c.is_whitespace()).count();
    let real: HashSet<usize> = home.iter().copied().collect();
    let used = real.iter().filter(|i| count(&cells[**i]) > 0).count();
    let largest = cells.iter().map(count).max().unwrap_or(0);
    // A frame around a page or the lines of a drawing aren't a table.
    if used < 2 || used * 10 < real.len() * 3 || largest > 1500 {
        return None;
    }
    *ink = rest;
    let look = Usual::default();
    let mut table: Vec<Vec<Words>> = Vec::new();
    for r in 0..high {
        let mut row = Vec::new();
        for c in 0..wide {
            let i = r * wide + c;
            let cell = if home[i] == i { std::mem::take(&mut cells[i]) } else { Vec::new() };
            let mut words = Words::new();
            let rows = rows(cell);
            let right = xs[c + 1..]
                .iter()
                .zip(c + 1..)
                .find(|(_, c)| *c == wide || home[r * wide + c] != i)
                .map_or(xs[wide], |(x, _)| *x);
            for (n, line) in rows.iter().enumerate() {
                let writer = Writer {
                    look: &look,
                    links: &sheet.links,
                    seen: false,
                    out: &mut Vec::new(),
                    code: &mut None,
                };
                let more = writer.words(&line.joined());
                if n > 0 {
                    // The line was only full, or it was meant to end there.
                    let fits = rows[n - 1].end + first_word(line) + line.size() * 0.3 < right - 5.0;
                    add(&mut words, plain(if fits { "\n" } else { " " }));
                }
                more.into_iter().for_each(|run| add(&mut words, run));
            }
            trim(&mut words);
            row.push(words);
        }
        table.push(row);
    }
    // Rows and columns with nothing in them come from double lines.
    table.retain(|row| row.iter().any(|cell| !cell.is_empty()));
    let full: Vec<bool> = (0..wide).map(|c| table.iter().any(|row| !row[c].is_empty())).collect();
    for row in &mut table {
        let mut keep = full.iter();
        row.retain(|_| *keep.next().unwrap());
    }
    unbold(&mut table);
    let (y, low) = (ys[0], ys[high]);
    let some = Block::Table(table);
    Some(Row { y, low, parts: Vec::new(), table: Some(some), x: xs[0], end: xs[wide] })
}

/// The names of the columns are bold by themselves.
fn unbold(table: &mut [Vec<Words>]) {
    if let Some(row) = table.first_mut()
        && row.iter().flatten().all(|run| run.bold || run.text.trim().is_empty())
    {
        row.iter_mut().flatten().for_each(|run| run.bold = false);
    }
}

/// How wide the first word of a row is.
fn first_word(row: &Row) -> f32 {
    let Some(part) = row.parts.first() else { return 0.0 };
    let end = part.ink.iter().skip(1).position(|(_, space)| *space).map_or(part.ink.len(), |i| i + 1);
    part.ink[end - 1].0.end - part.x
}

/// Leaves out what is on every page, like the number of the page. The first one stays, if it has words.
fn without_repeats(pages: &mut [Page]) {
    if pages.len() < 2 {
        return;
    }
    let edge = |page: &Page, i: usize| {
        let row = &page.rows[i];
        let near = i < 3 && row.y < page.high * 0.16 || i + 3 >= page.rows.len() && row.y > page.high * 0.84;
        row.table.is_none() && (near || row.all(|ink| ink.aside))
    };
    let mut seen: HashMap<String, Vec<(usize, f32)>> = HashMap::new();
    for (p, page) in pages.iter().enumerate() {
        for i in (0..page.rows.len()).filter(|i| edge(page, *i)) {
            for name in without_number(&page.rows[i].text(), p) {
                seen.entry(name).or_default().push((p, page.rows[i].y));
            }
        }
    }
    let least = if pages.len() < 4 { 2 } else { (pages.len() * 2).div_ceil(5).max(3) };
    for (p, page) in pages.iter_mut().enumerate() {
        let gone = |i: usize| {
            let row = &page.rows[i];
            edge(page, i)
                && without_number(&row.text(), p).iter().any(|name| {
                    let same = seen[name].iter().filter(|(_, y)| (y - row.y).abs() < 6.0);
                    let same: Vec<usize> = same.map(|(p, _)| *p).collect();
                    // "Page 2 of 5" has nothing else to say.
                    let words = name.replace("page", "").replace("of", "");
                    let number = name.contains('#') && !words.contains(char::is_alphabetic);
                    same.len() >= if number { 2 } else { least } && (number || same[0] != p)
                })
        };
        let gone: Vec<bool> = (0..page.rows.len()).map(gone).collect();
        let mut gone = gone.iter();
        page.rows.retain(|_| !gone.next().unwrap());
    }
}

/// The text as it is, and once for every number in it, with that number counted from the page. So
/// "Page 2 of 5" on the second page and "Page 3 of 5" on the third give the same.
fn without_number(text: &str, page: usize) -> Vec<String> {
    let text: String = text.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
    let digits = |c: char| c.is_ascii_digit();
    let mut out = vec![text.clone()];
    let mut at = 0;
    while let Some(start) = text[at..].find(digits).map(|i| at + i) {
        let end = text[start..].find(|c| !digits(c)).map_or(text.len(), |i| start + i);
        if let Ok(n) = text[start..end].parse::<i32>() {
            out.push(format!("{}#{}#{}", &text[..start], n - page as i32, &text[end..]));
        }
        at = end;
    }
    out
}

/// What is normal in this document.
#[derive(Default)]
struct Usual {
    /// The size of most letters.
    size: f32,
    /// Larger sizes, the largest first. These are headings.
    larger: Vec<f32>,
    mono: bool,
    /// Words that are somewhere in the document, to see if "exam-ple" was cut at the end of a line.
    words: HashSet<String>,
}

impl Usual {
    fn new(pages: &[Page]) -> Usual {
        let mut sizes: HashMap<i32, usize> = HashMap::new();
        let (mut mono, mut long) = ((0, 0), 0);
        let mut words = HashSet::new();
        for page in pages {
            for row in &page.rows {
                let size = (row.size() * 2.0).round() as i32;
                let count = row.parts.iter().map(|p| p.ink.len()).sum::<usize>();
                if !page.seen || pages.iter().all(|p| p.seen) {
                    *sizes.entry(size).or_default() += count;
                }
                mono.0 += count;
                mono.1 += if row.all(|ink| ink.mono) { count } else { 0 };
                let others = row.parts.iter().flat_map(|p| &p.ink).filter(|(ink, _)| !ink.mono).count();
                long += usize::from(others > 45);
                for word in row.text().split(|c: char| !c.is_alphanumeric() && c != '-') {
                    if word.len() > 3 {
                        words.insert(word.to_lowercase());
                    }
                }
            }
        }
        let size = sizes
            .iter()
            .max_by_key(|(size, count)| (**count, -**size))
            .map_or(11.0, |(size, _)| *size as f32 / 2.0);
        let mut larger: Vec<f32> =
            sizes.keys().map(|s| *s as f32 / 2.0).filter(|s| *s >= size * 1.17).collect();
        larger.sort_by(|a, b| b.total_cmp(a));
        larger.dedup_by(|b, a| *b > *a * 0.93);
        // Typed on a typewriter, or by an old program: then nearly everything looks like code. With a few
        // whole lines of other text, it's a document with code in it.
        let typed = mono.1 * 2 > mono.0 && (long < 3 || mono.1 * 20 > mono.0 * 17);
        Usual { size, larger, mono: typed, words }
    }

    fn level(&self, size: f32) -> u8 {
        let near = |s: &f32| size > s * 0.93;
        self.larger.iter().position(near).map_or(self.larger.len(), |i| i).min(5) as u8 + 1
    }
}

/// Puts the rows in the order that people read them: columns of text one after the other.
fn columns(rows: Vec<Row>) -> Vec<Vec<Row>> {
    let mut out = Vec::new();
    split(rows, &mut out, 0);
    out
}

fn split(rows: Vec<Row>, out: &mut Vec<Vec<Row>>, deep: usize) {
    if rows.is_empty() {
        return;
    }
    let Some((first, last, from, to)) = (if deep < 12 { gutter(&rows) } else { None }) else {
        out.push(rows);
        return;
    };
    let mut above = rows;
    let mut middle = above.split_off(first);
    let below = middle.split_off(last - first + 1);
    let at = (from + to) / 2.0;
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for row in middle {
        if row.table.is_some() {
            if row.x < at {
                left.push(row)
            } else {
                right.push(row)
            }
            continue;
        }
        let (one, two): (Vec<Part>, Vec<Part>) = row.parts.into_iter().partition(|p| p.x < at);
        if !one.is_empty() {
            left.push(Row::new(one));
        }
        if !two.is_empty() {
            right.push(Row::new(two));
        }
    }
    // What is above has its own columns, maybe others than here.
    split(above, out, deep + 1);
    split(left, out, deep + 1);
    split(right, out, deep + 1);
    split(below, out, deep + 1);
}

/// The empty strip between two columns of text: its first and last row, and where it is.
fn gutter(rows: &[Row]) -> Option<(usize, usize, f32, f32)> {
    let mut best: Option<(usize, (usize, usize, f32, f32))> = None;
    let mut tried: Vec<(usize, f32)> = Vec::new();
    // Code is often lined up with spaces, like a name and what it does. That's one text, not two columns.
    let code: Vec<bool> = rows.iter().map(|row| row.grid().is_some()).collect();
    for start in (0..rows.len()).filter(|start| !code[*start]) {
        // Lines in two columns aren't always at the same height, so the next rows count as well.
        let row = &rows[start];
        let mut gaps: Vec<(f32, f32)> = row.parts.windows(2).map(|two| (two[0].end, two[1].x)).collect();
        for next in rows.iter().skip(start + 1).take(2).filter(|next| next.y - row.y < row.size() * 1.5) {
            gaps.push(if next.x > row.end { (row.end, next.x) } else { (next.end, row.x) });
        }
        for (mut from, mut to) in gaps {
            // Part of one that was already looked at.
            if to - from < 7.0 || tried.iter().any(|(last, at)| start <= *last && (from..to).contains(at)) {
                continue;
            }
            let (mut last, mut lefts, mut rights) = (start, 0, 0);
            for (i, row) in rows.iter().enumerate().skip(start) {
                let (mut low, mut top) = (from, to);
                let (mut left, mut right) = (false, false);
                let spans: Vec<(f32, f32)> = if row.table.is_some() {
                    vec![(row.x, row.end)]
                } else {
                    row.parts.iter().map(|p| (p.x, p.end)).collect()
                };
                for (x, end) in spans {
                    // Longer lines make the strip thinner, on one side or on the other.
                    if end <= low || top - end >= x - low {
                        low = low.max(end);
                        left = true;
                    } else {
                        top = top.min(x);
                        right = true;
                    }
                }
                if top - low < 7.0 {
                    break;
                }
                (from, to) = (low, top);
                lefts += usize::from(left && !code[i]);
                rights += usize::from(right && !code[i]);
                last = i;
            }
            tried.push((last, (from + to) / 2.0));
            let both = lefts.min(rights);
            if both >= 3
                && best.as_ref().is_none_or(|(count, _)| both > *count)
                && is_text(&rows[start..=last], (from + to) / 2.0)
            {
                best = Some((both, (start, last, from, to)));
            }
        }
    }
    let (_, (mut start, last, from, to)) = best?;
    // Rows right above that are only on one side belong to it, too.
    while start > 0 {
        let row = &rows[start - 1];
        let near = rows[start].y - row.low < rows[start].size() * 2.2;
        if !near || row.x < to && row.end > from {
            break;
        }
        start -= 1;
    }
    Some((start, last, from, to))
}

/// Two columns of text have long lines, or lines at different heights. In a table, short pieces of
/// text sit next to each other.
fn is_text(rows: &[Row], at: f32) -> bool {
    let side = |left: bool| {
        let mut lines: Vec<(f32, f32, usize)> = Vec::new();
        for row in rows {
            let parts: Vec<&Part> = row.parts.iter().filter(|p| (p.x < at) == left).collect();
            if let (Some(first), Some(last)) = (parts.first(), parts.last()) {
                lines.push((first.x, last.end, parts.iter().map(|p| p.ink.len()).sum()));
            }
        }
        let x = lines.iter().map(|l| l.0).fold(f32::MAX, f32::min);
        let end = lines.iter().map(|l| l.1).fold(f32::MIN, f32::max);
        let count = lines.len().max(1) as f32;
        let full = lines.iter().map(|l| (l.1 - l.0) / (end - x).max(1.0)).sum::<f32>() / count;
        let letters = lines.iter().map(|l| l.2).sum::<usize>() as f32 / count;
        (lines.len(), full, letters)
    };
    let (left, right) = (side(true), side(false));
    let both = rows
        .iter()
        .filter(|row| row.parts.iter().any(|p| p.x < at) && row.parts.iter().any(|p| p.x >= at))
        .count();
    let long = |(lines, full, letters): (usize, f32, f32)| lines >= 3 && full > 0.55 && letters > 18.0;
    let cells = rows.iter().filter(|row| row.parts.len() > 2).count();
    let apart = (both as f32) < 0.6 * left.0.min(right.0) as f32 && cells < 2;
    long(left) && long(right) || apart && left.0 >= 4 && right.0 >= 4 && left.2 + right.2 > 20.0
}

/// Turns the rows of one column into headings, paragraphs, lists and tables.
struct Writer<'a> {
    look: &'a Usual,
    links: &'a [String],
    seen: bool,
    out: &'a mut Vec<Block>,
    code: &'a mut Option<f32>,
}

/// The paragraph or the row of a list that is going on.
struct Now {
    block: Block,
    /// The last row of it.
    x: f32,
    end: f32,
    y: f32,
    size: f32,
    /// Where its words start, after the mark.
    words_at: f32,
}

impl Writer<'_> {
    fn column(&mut self, rows: &[Row]) {
        let right = rows.iter().filter(|r| r.table.is_none()).map(|r| r.end).fold(f32::MIN, f32::max);
        let left = rows.iter().filter(|r| r.table.is_none()).map(|r| r.x).fold(f32::MAX, f32::min);
        let step = self.step(rows);
        let mut now: Option<Now> = None;
        // The lists that are open: where their marks are, and the last number.
        let mut lists: Vec<(f32, u32)> = Vec::new();
        let mut i = 0;
        while i < rows.len() {
            let row = &rows[i];
            if let Some(table) = &row.table {
                self.end(&mut now);
                lists.clear();
                self.out.push(table.clone());
                i += 1;
                continue;
            }
            let size = row.size();
            let one = if self.look.mono { None } else { row.grid() };
            if let Some(one) = one.filter(|_| row.parts.iter().map(|p| p.ink.len()).sum::<usize>() > 1) {
                self.end(&mut now);
                lists.clear();
                let same = |row: &&Row| row.grid().is_some_and(|other| (other - one).abs() < one * 0.04);
                let count = rows[i..].iter().take_while(same).count();
                self.code(&rows[i..i + count]);
                i += count;
                continue;
            }
            let (count, table) = self.aligned(&rows[i..], step);
            if let Some(table) = table {
                self.end(&mut now);
                lists.clear();
                self.out.push(table);
                i += count;
                continue;
            }
            if row.all(|ink| ink.mono)
                && !self.look.mono
                && row.parts.iter().map(|p| p.ink.len()).sum::<usize>() > 1
            {
                self.end(&mut now);
                lists.clear();
                let count =
                    rows[i..].iter().take_while(|r| r.table.is_none() && r.all(|ink| ink.mono)).count();
                self.code(&rows[i..i + count]);
                i += count;
                continue;
            }
            let words = self.words(&row.joined());
            let text = letters(&words);
            let away = now.as_ref().map(|n| row.y - n.y);
            // Farther apart than the lines of a paragraph are.
            let usual = step.max(size * 1.1);
            let gap = away.is_none_or(|away| away > usual * 1.28 + 1.0 || away < -size);
            let large = size >= self.look.size * if self.seen { 1.5 } else { 1.17 };
            let heading = large && text.chars().count() < 200 && text.chars().any(char::is_alphanumeric);
            // The next word would have fit on the last line, so the line ended there on purpose.
            let room = (size * 2.0).min((right - left) * 0.08).max(size * 0.4);
            let ended = now
                .as_ref()
                .is_some_and(|n| n.end + first_word(row) + size * 0.3 < right.min(self.edge(rows, i)) - room);

            if heading {
                let level = self.look.level(size);
                if let Some(Now { block: Block::Heading(last, all), x, end, y, size: old, .. }) = &mut now
                    && *last == level
                    && (*old - size).abs() < 0.6
                    && row.y - *y < size * 1.7
                    && ((*x - row.x).abs() < size * 0.6 || (*x + *end - row.x - row.end).abs() < size)
                {
                    add(all, plain(" "));
                    words.into_iter().for_each(|run| add(all, Run { bold: false, ..run }));
                    (*x, *end, *y) = (row.x, row.end, row.y);
                } else {
                    self.end(&mut now);
                    lists.clear();
                    let words = words.into_iter().map(|run| Run { bold: false, ..run }).collect();
                    now = Some(Now::new(Block::Heading(level, words), row, size, row.x));
                }
                i += 1;
                continue;
            }

            if let Some((mark, rest, words_at)) = self.mark(row, &words) {
                let number = if let Mark::Number(n, _) = &mark { *n } else { 0 };
                let same = lists.iter().rposition(|(x, _)| (x - row.x).abs() < size * 0.6);
                let next = number == 1 || same.is_some_and(|i| lists[i].1 + 1 == number);
                // "2. " could also be how a line in the middle of a sentence starts.
                if number == 0 || gap || ended || next || now.is_none() {
                    while lists.last().is_some_and(|(x, _)| *x > row.x + size * 0.6) {
                        lists.pop();
                    }
                    match lists.last_mut() {
                        Some((x, last)) if (*x - row.x).abs() <= size * 0.6 => *last = number,
                        _ => lists.push((row.x, number)),
                    }
                    let close = !gap
                        && matches!(
                            now,
                            Some(Now { block: Block::Item { .. } | Block::Text { inside: 1.., .. }, .. })
                        );
                    self.end(&mut now);
                    let block = Block::Item { mark, inside: lists.len() - 1, words: rest, close };
                    now = Some(Now::new(block, row, size, words_at));
                    i += 1;
                    continue;
                }
            }

            let next_x = rows.get(i + 1).filter(|r| r.table.is_none()).map(|r| r.x);
            let goes_on = now.as_ref().is_some_and(|n| {
                let same_size = (n.size - size).abs() < size * 0.12;
                let in_list = matches!(n.block, Block::Item { .. } | Block::Text { inside: 1.., .. });
                let place = if in_list {
                    // Under its words, not back at the side.
                    row.x > n.words_at - size * 1.2
                } else {
                    // The first line of a new paragraph can start a bit to the right.
                    let first = row.x > n.x + size * 0.8
                        && row.x < left + size * 5.0
                        && next_x.is_none_or(|x| x < row.x - size * 0.5);
                    !first || matches!(n.block, Block::Text { .. }) && n.x > row.x + size
                };
                same_size
                    && !gap
                    && !ended
                    && place
                    && matches!(n.block, Block::Text { .. } | Block::Item { .. })
            });
            match &mut now {
                Some(n) if goes_on => {
                    let (Block::Text { words: all, .. } | Block::Item { words: all, .. }) = &mut n.block
                    else {
                        unreachable!()
                    };
                    glue(all, words, self.look);
                    (n.x, n.end, n.y) = (row.x, row.end, row.y);
                }
                _ => {
                    let in_list = now.as_ref().is_some_and(|n| {
                        matches!(n.block, Block::Item { .. } | Block::Text { inside: 1.., .. })
                            && row.x > n.words_at - size * 0.5
                            && (row.x - n.words_at).abs() < size * 1.5
                    });
                    let inside = if in_list { lists.len() } else { 0 };
                    if !in_list {
                        lists.clear();
                    }
                    let close = !gap
                        && matches!(now, Some(Now { block: Block::Text { .. } | Block::Item { .. }, .. }));
                    let indent = row.x > left + size * 0.8 && next_x.is_some_and(|x| x < row.x - size * 0.5);
                    self.end(&mut now);
                    let block = Block::Text { words, inside, quote: false, close: close && !indent };
                    now = Some(Now::new(block, row, size, row.x));
                }
            }
            i += 1;
        }
        self.end(&mut now);
    }

    fn end(&mut self, now: &mut Option<Now>) {
        let Some(now) = now.take() else { return };
        self.out.push(now.block);
    }

    /// How far apart the lines of a paragraph are here.
    fn step(&self, rows: &[Row]) -> f32 {
        let mut all: Vec<f32> = rows
            .windows(2)
            .filter(|two| {
                two.iter().all(|r| r.table.is_none()) && (two[0].size() - two[1].size()).abs() < 0.6
            })
            .map(|two| two[1].y - two[0].y)
            .filter(|away| *away > self.look.size * 0.8 && *away < self.look.size * 2.4)
            .collect();
        all.sort_by(f32::total_cmp);
        // Most lines are inside of a paragraph, so the smaller steps are the ones to look at.
        all.get(all.len() * 3 / 10).copied().unwrap_or(self.look.size * 1.25)
    }

    /// Where the lines around this one end, when a paragraph is narrower than the column.
    fn edge(&self, rows: &[Row], at: usize) -> f32 {
        let same = |a: &Row, b: &Row| {
            a.table.is_none()
                && b.table.is_none()
                && (a.size() - b.size()).abs() < 0.6
                && b.y - a.y < a.size() * 1.75
                && (a.x - b.x).abs() < a.size() * 0.6
        };
        let mut first = at;
        while first > 0 && at - first < 40 && same(&rows[first - 1], &rows[first]) {
            first -= 1;
        }
        let mut last = at;
        while last + 1 < rows.len() && last - at < 40 && same(&rows[last], &rows[last + 1]) {
            last += 1;
        }
        let group = &rows[first..=last];
        let end = group.iter().map(|r| r.end).fold(f32::MIN, f32::max);
        let full =
            |two: &[Row]| two[0].end + first_word(&two[1]) + two[0].size() * 0.3 > end - two[0].size() * 0.4;
        let long = group.iter().flat_map(|r| &r.parts).map(|p| p.ink.len()).sum::<usize>() > group.len() * 32;
        // Every line is as full as it can be: that's how a paragraph looks. A list of short lines doesn't.
        if long && group.len() > 3 && group.windows(2).filter(|two| !full(two)).count() * 6 < group.len() {
            end
        } else {
            f32::MAX
        }
    }

    /// Letters with their look, as words.
    fn words(&self, ink: &[(Ink, bool)]) -> Words {
        let mut out = Words::new();
        let (big, base) = ink
            .iter()
            .map(|(ink, _)| (ink.size, ink.y))
            .fold((0.0, 0.0), |a, b| if b.0 > a.0 { b } else { a });
        for (ink, space) in ink {
            let small = ink.size < big * 0.82 && base - ink.y > big * 0.15;
            const ABOVE: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
            let c = match ink.c.to_digit(10).filter(|_| small) {
                Some(n) => ABOVE[n as usize],
                None => ink.c,
            };
            let link = (ink.link > 0).then(|| self.links.get(ink.link as usize - 1).cloned()).flatten();
            let look = Run {
                bold: ink.bold,
                italic: ink.italic,
                code: ink.mono && !self.look.mono,
                link,
                ..Run::default()
            };
            if *space {
                // A space between two looks belongs to both, or to none.
                let same = out.last().is_some_and(|last| Run { text: String::new(), ..last.clone() } == look);
                add(&mut out, if same { Run { text: " ".into(), ..look.clone() } } else { plain(" ") });
            }
            add(&mut out, Run { text: c.into(), ..look });
        }
        out
    }

    /// The mark of a row in a list, the words after it, and where those start.
    fn mark(&self, row: &Row, words: &Words) -> Option<(Mark, Words, f32)> {
        let ink: Vec<(Ink, bool)> = row.joined();
        let end = ink.iter().skip(1).position(|(ink, space)| *space || ink.c == '\t')? + 1;
        let first: String = ink[..end].iter().map(|(ink, _)| ink.c).collect();
        let after = if ink[end].0.c == '\t' { end + 1 } else { end };
        let words_at = ink.get(after)?.0.x;
        let gap = words_at - ink[end - 1].0.end;
        let mark = match first.as_str() {
            "•" | "◦" | "▪" | "‣" | "●" | "○" | "■" | "□" | "➢" | "" | "∙" | "·" | "⁃" | "►" | "▸" | "–"
            | "-" | "*" | "❖" => Mark::Dot,
            "o" if gap > row.size() * 0.6 || ink[0].0.mono => Mark::Dot,
            "☐" => Mark::Tick(false),
            "☑" | "☒" => Mark::Tick(true),
            _ => {
                let inside = first.strip_prefix('(').unwrap_or(&first);
                let inside = inside.strip_suffix(['.', ')'])?;
                let number = match inside.parse::<u32>() {
                    Ok(n) if inside.len() < 4 => n,
                    _ if inside.len() == 1 && inside.as_bytes()[0].is_ascii_alphabetic() => {
                        (inside.as_bytes()[0].to_ascii_lowercase() - b'a') as u32 + 1
                    }
                    _ if inside.len() < 6
                        && !inside.is_empty()
                        && inside.chars().all(|c| "ivxIVX".contains(c)) =>
                    {
                        1
                    }
                    _ => return None,
                };
                // "J. Cruz" is a name.
                if inside.chars().all(char::is_alphabetic) && gap < row.size() * 0.5 && !first.ends_with(')')
                {
                    return None;
                }
                Mark::Number(number, first.clone())
            }
        };
        let mut left = first.chars().count();
        let mut rest: Words = Vec::new();
        for run in words {
            let skip = run.text.chars().take(left).count();
            left -= skip;
            add(&mut rest, Run { text: run.text.chars().skip(skip).collect(), ..run.clone() });
        }
        trim(&mut rest);
        (!rest.is_empty()).then_some((mark, rest, words_at))
    }

    /// Code keeps its spaces, so every letter goes back to its own column.
    fn code(&mut self, rows: &[Row]) {
        let first = rows.iter().map(|r| r.x).fold(f32::MAX, f32::min);
        // On a new page, every line can be one that starts further in.
        let goes_on =
            |before: &f32| self.out.is_empty() && (0.0..rows[0].size() * 20.0).contains(&(first - before));
        let left = self.code.filter(goes_on).unwrap_or(first);
        *self.code = Some(left);
        let mut lines = String::new();
        let mut last: Option<&Row> = None;
        for row in rows {
            if let Some(last) = last {
                lines.push('\n');
                if row.y - last.y > row.size() * 2.0 {
                    lines.push('\n');
                }
            }
            last = Some(row);
            let mut line = String::new();
            let mut at = 0;
            for (ink, space) in row.joined() {
                let one = (ink.end - ink.x).max(ink.size * 0.3);
                let column = ((ink.x - left) / one).round().max(0.0) as usize;
                if ink.c == '\t' {
                    continue;
                }
                // Some letters are wider than the others. Two words never become one.
                if space && column <= at && !line.is_empty() && !line.ends_with(' ') {
                    line.push(' ');
                    at += 1;
                }
                while at < column.min(400) {
                    line.push(' ');
                    at += 1;
                }
                line.push(ink.c);
                at += 1;
            }
            lines.push_str(line.trim_end());
        }
        match self.out.last_mut() {
            Some(Block::Code { text, .. }) => {
                text.push('\n');
                text.push_str(&lines);
            }
            _ => self.out.push(Block::Code { text: lines, inside: 0 }),
        }
    }

    /// A table without lines: rows below each other with pieces of text at the same places.
    /// Also says how many rows it has.
    fn aligned(&self, rows: &[Row], step: f32) -> (usize, Option<Block>) {
        let wide = |row: &Row| {
            let gap = |two: &[Part]| two[1].apart || two[1].x - two[0].end > row.size() * 1.4;
            row.parts.windows(2).any(gap) && row.table.is_none()
        };
        let cells = rows[0].parts.iter().any(|p| p.apart);
        // A mark and its words are a list.
        let list = |row: &Row| {
            row.parts.len() == 2
                && row.parts[0].ink.len() < 5
                && self.mark(row, &self.words(&row.joined())).is_some()
        };
        if !wide(&rows[0]) || rows[0].size() > self.look.size * 1.4 || list(&rows[0]) {
            return (0, None);
        }
        // The columns: where any of the rows has text.
        let mut columns: Vec<(f32, f32)> = rows[0].parts.iter().map(|p| (p.x, p.end)).collect();
        let mut count = 1;
        let mut full = 1;
        while let Some(row) = rows.get(count) {
            if row.table.is_some()
                || row.y - rows[count - 1].y > step.max(row.size() * 1.2) * 2.6
                || list(row)
            {
                break;
            }
            let mut next = columns.clone();
            for part in &row.parts {
                next.push((part.x, part.end));
            }
            next.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut merged: Vec<(f32, f32)> = Vec::new();
            for (x, end) in next {
                match merged.last_mut() {
                    Some(last) if x < last.1 + row.size() * if cells { 0.1 } else { 0.6 } => {
                        last.1 = last.1.max(end)
                    }
                    _ => merged.push((x, end)),
                }
            }
            // A line that goes over more than one column is not a part of it.
            if merged.len() < columns.len().max(2) {
                break;
            }
            columns = merged;
            full += wide(row) as usize;
            count += 1;
        }
        // Rows at the end with only one piece of text are the next paragraph.
        while count > 1 && !wide(&rows[count - 1]) {
            count -= 1;
        }
        let least = if columns.len() > 2 { 2 } else { 3 };
        if full < least || full * 2 < count || columns.len() < 2 {
            return (0, None);
        }
        let mut table: Vec<Vec<Words>> = Vec::new();
        let mut steps: Vec<f32> = rows[..count].windows(2).map(|two| two[1].y - two[0].y).collect();
        steps.sort_by(f32::total_cmp);
        let usual = steps.get(steps.len() / 2).copied().unwrap_or(step);
        let mut last_y = 0.0;
        for row in &rows[..count] {
            let mut cells = vec![Words::new(); columns.len()];
            for part in &row.parts {
                let middle = (part.x + part.end) / 2.0;
                let at =
                    columns.iter().position(|(x, end)| (*x - 1.0..*end + 1.0).contains(&middle)).unwrap_or(0);
                if !cells[at].is_empty() {
                    add(&mut cells[at], plain(" "));
                }
                self.words(&part.ink).into_iter().for_each(|run| add(&mut cells[at], run));
            }
            // The rest of a cell that was too long for one line.
            let used = cells.iter().filter(|c| !c.is_empty()).count();
            let more = cells[0].is_empty() && !table.is_empty() && row.y - last_y < usual * 1.2
                || used == 1 && !table.is_empty() && row.y - last_y < usual * 0.8;
            last_y = row.y;
            match table.last_mut().filter(|_| more) {
                Some(before) => {
                    for (cell, rest) in before.iter_mut().zip(cells).filter(|(_, rest)| !rest.is_empty()) {
                        glue(cell, rest, self.look);
                    }
                }
                None => table.push(cells),
            }
        }
        unbold(&mut table);
        (count, Some(Block::Table(table)))
    }
}

impl Now {
    fn new(block: Block, row: &Row, size: f32, words_at: f32) -> Now {
        Now { block, x: row.x, end: row.end, y: row.y, size, words_at }
    }
}

/// Puts the next line behind the last one, and mends words that were cut in two.
fn glue(all: &mut Words, next: Words, look: &Usual) {
    let (before, after) = (letters(all), letters(&next));
    let last = before.chars().next_back().unwrap_or(' ');
    let first = after.chars().next().unwrap_or(' ');
    let wide =
        |c: char| matches!(c, '\u{2E80}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{FF00}'..='\u{FFEF}');
    let mut gap = !(wide(last) && wide(first));
    if last == '\u{AD}' || matches!(last, '-' | '‐') && first.is_lowercase() {
        let word = |c: char| c.is_alphanumeric() || c == '-';
        let one = before
            .trim_end_matches(['-', '‐', '\u{AD}'])
            .rsplit(|c| !word(c))
            .next()
            .unwrap_or("")
            .to_lowercase();
        let two = after.split(|c| !word(c)).next().unwrap_or("").to_lowercase();
        // "well-known" keeps its "-" if it's written like that anywhere else.
        let kept = last != '\u{AD}'
            && (look.words.contains(&format!("{one}-{two}")) || one.contains('-') || one.len() < 2);
        if !kept && let Some(run) = all.last_mut() {
            run.text.pop();
        }
        gap = false;
    } else if matches!(last, '/' | '–' | '—')
        && !before.ends_with([' ', '\u{A0}'])
        && before.chars().rev().nth(1).is_some_and(|c| c != ' ')
    {
        gap = false;
    }
    if gap {
        let same = |run: &Run, other: &Run| {
            Run { text: String::new(), ..run.clone() } == Run { text: String::new(), ..other.clone() }
        };
        let look = all.last().zip(next.first()).filter(|(a, b)| same(a, b)).map(|(a, _)| a.clone());
        add(all, Run { text: " ".into(), ..look.unwrap_or_default() });
    }
    next.into_iter().for_each(|run| add(all, run));
}

/// Puts the pages together. A sentence can go on from one page to the next.
fn join(out: &mut Vec<Block>, mut next: Vec<Block>, look: &Usual) {
    let goes_on = match (out.last(), next.first()) {
        (
            Some(Block::Text { words: a, inside: i, .. } | Block::Item { words: a, inside: i, .. }),
            Some(Block::Text { words: b, inside: j, .. }),
        ) => {
            let (a, b) = (letters(a), letters(b));
            let open = !a.trim_end().ends_with(['.', '!', '?', ':', ';', '"', '”', ')', '…']);
            open && a.chars().count() > 40
                && b.trim_start().starts_with(char::is_lowercase)
                && i.abs_diff(*j) < 2
        }
        _ => false,
    };
    if goes_on
        && let Block::Text { words, .. } = next.remove(0)
        && let Some(Block::Text { words: all, .. } | Block::Item { words: all, .. }) = out.last_mut()
    {
        glue(all, words, look);
    }
    if let (Some(Block::Table(a)), Some(Block::Table(b))) = (out.last(), next.first())
        && a.first().map(Vec::len) == b.first().map(Vec::len)
        && a.first().map(|row| row.iter().map(|c| letters(c)).collect::<Vec<_>>())
            == b.first().map(|row| row.iter().map(|c| letters(c)).collect())
        && let Block::Table(mut rows) = next.remove(0)
        && let Some(Block::Table(all)) = out.last_mut()
    {
        // The same table, with the names of its columns again.
        rows.remove(0);
        all.extend(rows);
    }
    if let (Some(Block::Code { inside: i, .. }), Some(Block::Code { inside: j, .. })) =
        (out.last(), next.first())
        && i == j
        && let Block::Code { text: more, .. } = next.remove(0)
        && let Some(Block::Code { text, .. }) = out.last_mut()
    {
        text.push('\n');
        text.push_str(&more);
    }
    out.extend(next);
}
