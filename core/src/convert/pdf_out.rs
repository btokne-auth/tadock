//! Writes PDF files: the text laid out on pages, with its own fonts inside, so it looks the same everywhere.

use super::Paper;
use super::doc::{Block, Mark, Run, Words, fit, letters};
use super::font::Font;
use super::pack::pack;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;

/// The fonts to use, as the bytes of a font file.
pub struct Fonts<'a> {
    pub normal: &'a [u8],
    pub bold: &'a [u8],
    /// For code. Without it, the program that shows the PDF uses its own Courier.
    pub code: Option<Vec<u8>>,
    /// For letters that the others don't have, like 你 or ✓. Asked for one by one, and only when
    /// they're needed. None when there are no more.
    pub more: &'a dyn Fn(usize) -> Option<Vec<u8>>,
}

const BODY: f32 = 11.0;
/// The size of code. Long lines can make it smaller, but not smaller than the second one.
const CODE: f32 = 9.5;
const SMALLEST_CODE: f32 = 7.0;
const SIDE: f32 = 64.0;
/// How far a list goes in, for every level.
const STEP: f32 = 21.0;
/// The room inside a cell: beside the text, and above and below it.
const CELL: (f32, f32) = (7.0, 5.0);

type Color = [u8; 3];
const INK: Color = [0x1B, 0x1C, 0x1E];
const SOFT: Color = [0x55, 0x58, 0x5E];
const LINK: Color = [0x0B, 0x57, 0xD0];
const THIN: Color = [0xBF, 0xC3, 0xC8];
const SHADE: Color = [0xF2, 0xF3, 0xF5];

pub fn write(blocks: &[Block], title: &str, paper: Paper, fonts: Fonts) -> Vec<u8> {
    let (wide, high) = paper.points();
    let mut out = Pdf {
        faces: Faces::new(fonts),
        pages: vec![Page::default()],
        links: Vec::new(),
        marks: Vec::new(),
        wide,
        high,
        y: SIDE,
        gap: 0.0,
    };
    let mut lists: Vec<f32> = Vec::new();
    for (i, block) in blocks.iter().enumerate() {
        out.block(block, blocks.get(i + 1), &mut lists);
    }
    out.finish(title)
}

/// How a letter looks.
#[derive(Clone, Copy, PartialEq)]
struct Look {
    size: f32,
    color: Color,
    slant: bool,
    struck: bool,
    shade: bool,
    link: Option<usize>,
}

/// Which font: the normal one, the bold one, or the one for code.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Weight {
    Normal,
    Bold,
    Code,
}

#[derive(Clone, Copy)]
struct Letter {
    c: char,
    face: usize,
    glyph: u16,
    wide: f32,
    look: Look,
}

/// A font, and what was used from it.
struct Face<'a> {
    /// None is Courier. Every program that shows PDF files has it.
    font: Option<Font<'a>>,
    glyphs: HashMap<char, u16>,
    /// The number in the font, and the number in the PDF.
    used: BTreeMap<u16, u16>,
    /// What every number in the PDF means, so text can be copied out of it.
    names: BTreeMap<u16, char>,
}

struct Faces<'a> {
    all: Vec<Face<'a>>,
    more: &'a dyn Fn(usize) -> Option<Vec<u8>>,
    asked: usize,
    known: HashMap<(Weight, char), (usize, u16, f32)>,
}

impl<'a> Faces<'a> {
    fn new(fonts: Fonts<'a>) -> Faces<'a> {
        let face = |font: Option<Font<'a>>| Face {
            glyphs: font.as_ref().map(Font::glyphs).unwrap_or_default(),
            font: font.filter(Font::has_drawings),
            used: BTreeMap::new(),
            names: BTreeMap::new(),
        };
        let code = fonts.code.and_then(Font::open);
        let all = vec![face(Font::open(fonts.normal)), face(Font::open(fonts.bold)), face(code)];
        Faces { all, more: fonts.more, asked: 0, known: HashMap::new() }
    }

    /// The first font that has this letter.
    fn find(&mut self, c: char, weight: Weight) -> (usize, u16, f32) {
        if let Some(known) = self.known.get(&(weight, c)) {
            return *known;
        }
        let first: &[usize] = match weight {
            Weight::Normal => &[0],
            Weight::Bold => &[1, 0],
            Weight::Code => &[2, 0],
        };
        let mut found = first.iter().copied().find(|i| self.all[*i].has(c));
        found = found.or_else(|| (3..self.all.len()).find(|i| self.all[*i].has(c)));
        while found.is_none()
            && let Some(bytes) = (self.more)(self.asked)
        {
            self.asked += 1;
            let Some(font) = Font::open(bytes).filter(Font::has_drawings) else { continue };
            let glyphs = font.glyphs();
            self.all.push(Face { font: Some(font), glyphs, used: BTreeMap::new(), names: BTreeMap::new() });
            found = Some(self.all.len() - 1).filter(|i| self.all[*i].has(c));
        }
        let answer = match found {
            Some(i) => {
                let (glyph, width) = self.all[i].take(c);
                (i, glyph, width)
            }
            // Nobody has it. An empty box shows that something is missing.
            None => (0, 0, self.all[0].font.as_ref().map_or(600.0, |font| font.width(0))),
        };
        self.known.insert((weight, c), answer);
        answer
    }
}

impl Face<'_> {
    fn has(&self, c: char) -> bool {
        match self.font {
            Some(_) => self.glyphs.contains_key(&c),
            None => courier(c).is_some(),
        }
    }

    fn take(&mut self, c: char) -> (u16, f32) {
        let Some(font) = &self.font else { return (courier(c).unwrap_or(b'?') as u16, 600.0) };
        let glyph = self.glyphs[&c];
        let next = self.used.len() as u16 + 1;
        let new = *self.used.entry(glyph).or_insert(next);
        self.names.entry(new).or_insert(c);
        (new, font.width(glyph))
    }
}

/// The byte for a letter in Courier.
fn courier(c: char) -> Option<u8> {
    match c {
        ' '..='~' | '\u{A1}'..='\u{FF}' => Some(c as u32 as u8),
        _ => (0x80..=0x9F).find(|b| super::xml::western(*b) == c && !c.is_control()),
    }
}

#[derive(Default)]
struct Page {
    ink: String,
    /// Where a click opens a link: left, bottom, right, top, and which one.
    links: Vec<([f32; 4], usize)>,
}

struct Pdf<'a> {
    faces: Faces<'a>,
    pages: Vec<Page>,
    links: Vec<String>,
    /// The headings, for the list beside the pages: level, words, page, and how far down.
    marks: Vec<(u8, String, usize, f32)>,
    wide: f32,
    high: f32,
    /// How far down the page it is.
    y: f32,
    /// The room below the last block. The next one decides if it's used.
    gap: f32,
}

type Row = Vec<Letter>;

impl Pdf<'_> {
    fn block(&mut self, block: &Block, next: Option<&Block>, lists: &mut Vec<f32>) {
        let full = self.wide - 2.0 * SIDE;
        let look = Look { size: BODY, color: INK, slant: false, struck: false, shade: false, link: None };
        let close = matches!(next, Some(Block::Text { close: true, .. } | Block::Item { close: true, .. }));
        match block {
            Block::Heading(level, words) => {
                let (size, above) = [(22.0, 20.0), (17.0, 18.0), (14.0, 15.0), (12.0, 13.0)]
                    .get(*level as usize - 1)
                    .copied()
                    .unwrap_or((11.0, 12.0));
                let rows = self.rows(words, Look { size, ..look }, Weight::Bold, full);
                self.gap = self.gap.max(above);
                // A heading never stays behind at the bottom of a page.
                self.need(rows.len() as f32 * size * 1.28 + 6.0 + 2.0 * BODY * 1.42);
                self.marks.push((*level, letters(words).replace('\n', " "), self.pages.len() - 1, self.y));
                self.put(&rows, SIDE, size * 1.28);
                self.gap = 6.0;
            }
            Block::Text { words, inside, quote, .. } => {
                let left = lists.iter().take(*inside).sum::<f32>() + if *quote { STEP } else { 0.0 };
                let look = if *quote { Look { color: SOFT, slant: true, ..look } } else { look };
                let rows =
                    self.rows(words, look, Weight::Normal, full - left - if *quote { STEP } else { 0.0 });
                self.need(BODY * 1.42 * rows.len().min(2) as f32);
                self.put(&rows, SIDE + left, BODY * 1.42);
                self.gap = if close { 0.0 } else { 8.0 };
            }
            Block::Item { mark, inside, words, .. } => {
                lists.truncate(*inside);
                let left: f32 = lists.iter().sum();
                let label = match mark {
                    Mark::Dot => ["•", "–"][lists.len() % 2].to_string(),
                    Mark::Number(_, label) => label.clone(),
                    Mark::Tick(_) => String::new(),
                };
                let label = self.rows(&[super::doc::plain(label)], look, Weight::Normal, full);
                let long = label.first().map_or(0.0, |row| row.iter().map(|l| l.wide).sum());
                let step = STEP.max(long + 7.0);
                lists.push(step);
                let rows = self.rows(words, look, Weight::Normal, full - left - step);
                self.need(BODY * 1.42 * rows.len().clamp(1, 2) as f32);
                let y = self.y;
                match mark {
                    Mark::Tick(done) => self.tick(SIDE + left + 1.0, y + 3.0, *done),
                    Mark::Dot => self.draw(&label[0], SIDE + left + 5.0, y, BODY * 1.42),
                    Mark::Number(..) => {
                        if let Some(label) = label.first() {
                            self.draw(label, SIDE + left, y, BODY * 1.42);
                        }
                    }
                }
                self.put(&rows, SIDE + left + step, BODY * 1.42);
                if rows.is_empty() {
                    self.y += BODY * 1.42;
                }
                self.gap = if close { 2.0 } else { 8.0 };
            }
            Block::Code { text, inside } => {
                let left = lists.iter().take(*inside).sum::<f32>();
                let room = full - left - 18.0;
                let lines: Vec<[Run; 1]> = text.split('\n').map(|one| [super::doc::plain(one)]).collect();
                // Long lines get smaller letters, so they stay in one piece. Even longer ones go on below.
                let usual = Look { size: CODE, ..look };
                let mut longest = room;
                for one in &lines {
                    let long: f32 = self.letters(one, usual, Weight::Code).iter().map(|l| l.wide).sum();
                    if long * SMALLEST_CODE / CODE <= room {
                        longest = longest.max(long);
                    }
                }
                let (size, line) = (CODE * room / longest, 13.0 * room / longest);
                let look = Look { size: size * if longest > room { 0.999 } else { 1.0 }, ..look };
                let mut rows = Vec::new();
                for one in &lines {
                    let some = self.rows(one, look, Weight::Code, room);
                    rows.extend(if some.is_empty() { vec![Row::new()] } else { some });
                }
                self.need(line * rows.len().min(3) as f32 + 14.0);
                let mut rest = &rows[..];
                while !rest.is_empty() {
                    let fits = ((self.high - SIDE - self.y - 14.0) / line).max(1.0) as usize;
                    let (now, later) = rest.split_at(fits.min(rest.len()));
                    self.fill(SIDE + left, self.y, full - left, now.len() as f32 * line + 14.0, SHADE);
                    self.y += 7.0;
                    for row in now {
                        self.draw(row, SIDE + left + 9.0, self.y, line);
                        self.y += line;
                    }
                    self.y += 7.0;
                    rest = later;
                    if !rest.is_empty() {
                        self.turn();
                    }
                }
                self.gap = 9.0;
            }
            Block::Table(rows) => {
                self.gap = self.gap.max(4.0);
                self.table(rows, look);
                self.gap = 12.0;
            }
            Block::Line => {
                self.gap = self.gap.max(8.0);
                self.need(1.0);
                self.fill(SIDE, self.y, full, 0.75, THIN);
                self.y += 1.0;
                self.gap = 10.0;
            }
        }
        if !matches!(
            block,
            Block::Item { .. } | Block::Text { inside: 1.., .. } | Block::Code { inside: 1.., .. }
        ) {
            lists.clear();
        }
    }

    /// Goes to the next page if there isn't enough room for this much.
    fn need(&mut self, high: f32) {
        let top = self.y <= SIDE;
        if !top && self.y + self.gap + high > self.high - SIDE {
            self.turn();
        } else if !top {
            self.y += self.gap;
        }
        self.gap = 0.0;
    }

    fn turn(&mut self) {
        self.pages.push(Page::default());
        self.y = SIDE;
        self.gap = 0.0;
    }

    /// Rows below each other. Goes on to the next page by itself.
    fn put(&mut self, rows: &[Row], x: f32, line: f32) {
        for (i, row) in rows.iter().enumerate() {
            if i > 0 && self.y + line > self.high - SIDE {
                self.turn();
            }
            self.draw(row, x, self.y, line);
            self.y += line;
        }
    }

    /// Every letter with its place in a font.
    fn letters(&mut self, words: &[Run], look: Look, weight: Weight) -> Vec<Letter> {
        let mut out = Vec::new();
        for run in words {
            let link = run.link.as_ref().map(|link| {
                self.links.iter().position(|l| l == link).unwrap_or_else(|| {
                    self.links.push(link.clone());
                    self.links.len() - 1
                })
            });
            let weight = match (run.code, run.bold) {
                (true, _) => Weight::Code,
                (_, true) => Weight::Bold,
                _ => weight,
            };
            let look = Look {
                size: if run.code && weight != Weight::Bold { look.size * 0.92 } else { look.size },
                color: if link.is_some() { LINK } else { look.color },
                slant: look.slant != run.italic,
                struck: run.struck,
                shade: run.code,
                link,
            };
            for c in run.text.chars() {
                let shown = match c {
                    // These have no look of their own.
                    '\u{AD}'
                    | '\u{200B}'..='\u{200F}'
                    | '\u{2060}'
                    | '\u{FEFF}'
                    | '\u{FE00}'..='\u{FE0F}' => continue,
                    '\n' | '\t' => ' ',
                    '\u{A0}' | '\u{2007}' | '\u{202F}' => ' ',
                    '\u{2011}' => '-',
                    c if c.is_control() => continue,
                    c => c,
                };
                let (face, glyph, wide) = self.faces.find(shown, weight);
                let times = if c == '\t' { 4.0 } else { 1.0 };
                out.push(Letter { c, face, glyph, wide: wide * look.size / 1000.0 * times, look });
            }
        }
        out
    }

    /// Cuts words into rows that fit, between words when that's possible.
    fn rows(&mut self, words: &[Run], look: Look, weight: Weight, room: f32) -> Vec<Row> {
        let all = self.letters(words, look, weight);
        let mut rows = Vec::new();
        let (mut start, mut long, mut good) = (0, 0.0, None);
        let mut i = 0;
        while i < all.len() {
            let letter = &all[i];
            if letter.c == '\n' {
                rows.push(all[start..i].to_vec());
                (start, long, good) = (i + 1, 0.0, None);
                i += 1;
                continue;
            }
            if long + letter.wide > room && i > start && letter.c != ' ' {
                let cut = good.filter(|cut| *cut > start).unwrap_or(i);
                rows.push(all[start..cut].to_vec());
                (start, long, good) = (cut, 0.0, None);
                i = cut;
                continue;
            }
            long += letter.wide;
            i += 1;
            let next = all.get(i).map_or(' ', |l| l.c);
            let wide = |c: char| matches!(c, '\u{2E80}'..='\u{9FFF}' | '\u{AC00}'..='\u{D7AF}' | '\u{F900}'..='\u{FAFF}');
            if letter.c == ' '
                || letter.c == '\t'
                || matches!(letter.c, '-' | '–' | '—') && next.is_alphabetic()
                || wide(letter.c) && !"、。，．！？）」".contains(next)
            {
                good = Some(i);
            }
        }
        if start < all.len() || (all.last().is_some_and(|l| l.c == '\n')) {
            rows.push(all[start..].to_vec());
        }
        for row in &mut rows {
            while row.last().is_some_and(|l| l.c == ' ') {
                row.pop();
            }
        }
        rows
    }

    /// One row of letters. `y` is its top.
    fn draw(&mut self, row: &[Letter], x: f32, y: f32, line: f32) {
        let page = self.pages.len() - 1;
        // The grey boxes behind code come first, so they never cover the letter beside them.
        let mut at = x;
        for part in row.chunk_by(|a, b| a.look.shade == b.look.shade) {
            let long: f32 = part.iter().map(|l| l.wide).sum();
            if part[0].look.shade && line > 13.5 {
                self.fill(at - 1.5, y + 1.0, long + 3.0, line - 2.0, SHADE);
            }
            at += long;
        }
        let mut x = x;
        let mut rest = row;
        while let Some(first) = rest.first() {
            let same = |l: &&Letter| {
                l.look == first.look && l.face == first.face && (l.c == '\t') == (first.c == '\t')
            };
            let (run, more) = rest.split_at(rest.iter().take_while(same).count());
            rest = more;
            let long: f32 = run.iter().map(|l| l.wide).sum();
            let look = first.look;
            // Geist's letters are 1.3 of their size high, with 1.005 of it above the line they stand on.
            let base = self.high - (y + (line - 1.3 * look.size) / 2.0 + 1.005 * look.size);
            let ink = &mut self.pages[page].ink;
            if first.c != '\t' {
                let [r, g, b] = look.color.map(|c| c as f32 / 255.0);
                let slant = if look.slant { 0.2 } else { 0.0 };
                let _ = write!(
                    ink,
                    "BT /F{} {} Tf {r:.3} {g:.3} {b:.3} rg 1 0 {slant} 1 {x:.2} {base:.2} Tm <",
                    first.face, look.size
                );
                for letter in run {
                    let _ = match self.faces.all[letter.face].font {
                        Some(_) => write!(ink, "{:04X}", letter.glyph),
                        None => write!(ink, "{:02X}", letter.glyph),
                    };
                }
                ink.push_str("> Tj ET\n");
            }
            if look.link.is_some() || look.struck {
                let up = if look.link.is_some() { -0.14 } else { 0.27 } * look.size;
                let thick = look.size / 18.0;
                self.fill(x, self.high - base - up, long, thick, look.color);
            }
            if let Some(link) = look.link {
                let place = [x, self.high - y - line, x + long, self.high - y];
                self.pages[page].links.push((place, link));
            }
            x += long;
        }
    }

    fn fill(&mut self, x: f32, y: f32, wide: f32, high: f32, color: Color) {
        let [r, g, b] = color.map(|c| c as f32 / 255.0);
        let bottom = self.high - y - high;
        let ink = &mut self.pages.last_mut().unwrap().ink;
        let _ = writeln!(ink, "{r:.3} {g:.3} {b:.3} rg {x:.2} {bottom:.2} {wide:.2} {high:.2} re f");
    }

    /// A box, ticked or not.
    fn tick(&mut self, x: f32, y: f32, done: bool) {
        let [r, g, b] = SOFT.map(|c| c as f32 / 255.0);
        let top = self.high - y;
        let ink = &mut self.pages.last_mut().unwrap().ink;
        let _ = writeln!(ink, "{r:.3} {g:.3} {b:.3} RG 0.8 w {x:.2} {:.2} 9 9 re S", top - 9.0);
        if done {
            let _ = writeln!(
                ink,
                "1.2 w {:.2} {:.2} m {:.2} {:.2} l {:.2} {:.2} l S",
                x + 2.0,
                top - 4.8,
                x + 3.9,
                top - 6.8,
                x + 7.2,
                top - 2.4
            );
        }
    }

    fn table(&mut self, rows: &[Vec<Words>], look: Look) {
        let count = rows.iter().map(Vec::len).max().unwrap_or(0);
        if count == 0 {
            return;
        }
        let full = self.wide - 2.0 * SIDE;
        // Many columns need smaller letters.
        let size = if count > 7 { 8.0 } else { 10.0 };
        let (look, line) = (Look { size, ..look }, size * 1.4);
        let weight = |r: usize| if r == 0 && rows.len() > 1 { Weight::Bold } else { Weight::Normal };
        let mut widths = vec![0f32; count];
        let mut least = vec![0f32; count];
        for (r, row) in rows.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                let all = self.letters(cell, look, weight(r));
                let longest = |split: fn(&char) -> bool| {
                    all.split(|l| split(&l.c))
                        .map(|part| part.iter().map(|l| l.wide).sum())
                        .fold(0.0, f32::max)
                };
                widths[c] = widths[c].max(longest(|c| *c == '\n') + 2.0 * CELL.0 + 0.5);
                least[c] =
                    least[c].max(longest(|c| matches!(*c, '\n' | ' ')).min(full / 3.0) + 2.0 * CELL.0 + 0.5);
            }
        }
        // First every column gets room for its longest word. What's left goes where it's needed.
        let needed: f32 = least.iter().sum();
        let widths = if widths.iter().sum::<f32>() <= full {
            widths
        } else if needed < full {
            let more: Vec<f32> = widths.iter().zip(&least).map(|(w, l)| w - l).collect();
            fit(&more, full - needed).iter().zip(&least).map(|(m, l)| m + l).collect()
        } else {
            fit(&widths, full)
        };

        let cells: Vec<Vec<Vec<Row>>> = rows
            .iter()
            .enumerate()
            .map(|(r, row)| {
                let cell = |(c, width): (usize, &f32)| {
                    let words = row.get(c).map_or(&[][..], Vec::as_slice);
                    self.rows(words, look, weight(r), width - 2.0 * CELL.0)
                };
                widths.iter().enumerate().map(cell).collect()
            })
            .collect();
        let high = |row: &[Vec<Row>]| {
            row.iter().map(Vec::len).max().unwrap_or(0).max(1) as f32 * line + 2.0 * CELL.1
        };
        let bottom = self.high - SIDE;
        let first = high(&cells[0]);
        self.need(first + cells.get(1).map_or(0.0, |row| high(row).min(80.0)));
        for (r, row) in cells.iter().enumerate() {
            let tall = high(row);
            if r > 0 && self.y + tall > bottom && tall < (self.high - 2.0 * SIDE - first) * 0.6 {
                self.turn();
                // The names of the columns come back on every page.
                if rows.len() > 1 && first < 120.0 {
                    self.cells(&cells[0], &widths, 0..usize::MAX, line, true);
                }
            }
            let lines = row.iter().map(Vec::len).max().unwrap_or(0).max(1);
            let mut from = 0;
            while from < lines {
                let fits = ((bottom - self.y - 2.0 * CELL.1) / line).max(1.0) as usize;
                let to = (from + fits).min(lines);
                self.cells(row, &widths, from..to, line, r == 0 && rows.len() > 1);
                from = to;
                if from < lines {
                    self.turn();
                }
            }
        }
    }

    /// One row of a table, or the lines of it that fit on this page.
    fn cells(
        &mut self,
        row: &[Vec<Row>],
        widths: &[f32],
        part: std::ops::Range<usize>,
        line: f32,
        names: bool,
    ) {
        let lines = row.iter().map(Vec::len).max().unwrap_or(0).max(1).min(part.end) - part.start;
        let (all, high): (f32, f32) = (widths.iter().sum(), lines as f32 * line + 2.0 * CELL.1);
        let y = self.y;
        if names {
            self.fill(SIDE, y, all, high, SHADE);
        }
        let mut x = SIDE;
        for (cell, width) in row.iter().zip(widths) {
            for (i, one) in cell.iter().skip(part.start).take(lines).enumerate() {
                self.draw(one, x + CELL.0, y + CELL.1 + i as f32 * line, line);
            }
            self.fill(x, y, 0.5, high, THIN);
            x += width;
        }
        self.fill(x, y, 0.5, high + 0.5, THIN);
        self.fill(SIDE, y, all, 0.5, THIN);
        self.fill(SIDE, y + high, all, 0.5, THIN);
        self.y += high;
    }

    /// Everything together in one file.
    fn finish(mut self, title: &str) -> Vec<u8> {
        let mut file = File::default();
        let (about, all) = (file.next(), file.next());
        let mut fonts = String::new();
        for (i, face) in self.faces.all.iter_mut().enumerate() {
            let name = match i {
                0 => "Geist-Regular".to_string(),
                1 => "Geist-SemiBold".into(),
                2 => "Code-Mono".into(),
                _ => format!("More{i}"),
            };
            if let Some(font) =
                face.write(&mut file, &format!("TADOC{}+{name}", (b'A' + i as u8 % 26) as char))
            {
                let _ = write!(fonts, "/F{i} {font} 0 R ");
            }
        }
        let mut pages = Vec::new();
        for page in &self.pages {
            let ink = file.stream("", page.ink.as_bytes());
            let mut places = String::new();
            for (place, link) in &page.links {
                let [left, bottom, right, top] = place;
                let id = file.add(format!(
                    "<</Type/Annot/Subtype/Link/Border[0 0 0]/Rect[{left:.2} {bottom:.2} {right:.2} {top:.2}]\
                     /A<</Type/Action/S/URI/URI{}>>>>",
                    ascii(&self.links[*link])
                ));
                let _ = write!(places, "{id} 0 R ");
            }
            pages.push(file.add(format!(
                "<</Type/Page/Parent {all} 0 R/MediaBox[0 0 {} {}]/Contents {ink} 0 R/Resources<</Font<<{fonts}>>>>\
                 /Annots[{places}]>>",
                self.wide, self.high
            )));
        }
        let list: String = pages.iter().map(|id| format!("{id} 0 R ")).collect();
        file.set(all, format!("<</Type/Pages/Count {}/Kids[{list}]>>", pages.len()));
        let marks = self.contents(&mut file, &pages);
        let main = file.add(format!("<</Type/Catalog/Pages {all} 0 R{marks}>>"));
        file.set(about, format!("<</Title{}/Producer(TaDock)>>", wide(title)));
        file.finish(main, about)
    }

    /// The headings, as the list that PDF programs show beside the pages.
    fn contents(&self, file: &mut File, pages: &[usize]) -> String {
        if self.marks.len() < 2 {
            return String::new();
        }
        let root = file.next();
        let ids: Vec<usize> = self.marks.iter().map(|_| file.next()).collect();
        // Every heading belongs to the last one before it that is larger.
        let parent: Vec<Option<usize>> =
            (0..ids.len()).map(|i| (0..i).rev().find(|j| self.marks[*j].0 < self.marks[i].0)).collect();
        let children =
            |of: Option<usize>| -> Vec<usize> { (0..ids.len()).filter(|i| parent[*i] == of).collect() };
        let ends = |list: &[usize]| match (list.first(), list.last()) {
            (Some(first), Some(last)) => {
                format!("/First {} 0 R/Last {} 0 R/Count {}", ids[*first], ids[*last], list.len())
            }
            _ => String::new(),
        };
        for (i, (_, words, page, y)) in self.marks.iter().enumerate() {
            let beside = children(parent[i]);
            let at = beside.iter().position(|j| *j == i).unwrap_or(0);
            let mut more = String::new();
            if at > 0 {
                let _ = write!(more, "/Prev {} 0 R", ids[beside[at - 1]]);
            }
            if let Some(next) = beside.get(at + 1) {
                let _ = write!(more, "/Next {} 0 R", ids[*next]);
            }
            let up = parent[i].map_or(root, |j| ids[j]);
            file.set(
                ids[i],
                format!(
                    "<</Title{}/Parent {up} 0 R/Dest[{} 0 R/XYZ 0 {:.1} 0]{more}{}>>",
                    wide(words),
                    pages[*page],
                    self.high - y + 8.0,
                    ends(&children(Some(i)))
                ),
            );
        }
        file.set(root, format!("<</Type/Outlines{}>>", ends(&children(None))));
        format!("/Outlines {root} 0 R")
    }
}

impl Face<'_> {
    /// Puts the font in the file, with only the letters that were used.
    fn write(&mut self, file: &mut File, name: &str) -> Option<usize> {
        let Some(font) = &self.font else {
            return Some(
                file.add("<</Type/Font/Subtype/Type1/BaseFont/Courier/Encoding/WinAnsiEncoding>>".into()),
            );
        };
        let small = font.only(&mut self.used)?;
        let bytes = file.stream(&format!("/Length1 {}", small.len()), &small);
        let ((up, down), bounds) = (font.reach(), font.bounds().map(|n| n.round() as i32));
        let look = file.add(format!(
            "<</Type/FontDescriptor/FontName/{name}/Flags 4/FontBBox[{} {} {} {}]/ItalicAngle 0/Ascent {}\
             /Descent {}/CapHeight {}/StemV {}/FontFile2 {bytes} 0 R>>",
            bounds[0],
            bounds[1],
            bounds[2],
            bounds[3],
            up.round(),
            down.round(),
            (up * 0.7).round(),
            if name.contains("Bold") { 120 } else { 80 }
        ));
        let mut widths = vec![font.width(0); self.used.len() + 1];
        self.used.iter().for_each(|(old, new)| widths[*new as usize] = font.width(*old));
        let widths: String = widths.iter().map(|w| format!("{} ", (w * 10.0).round() / 10.0)).collect();
        let inside = file.add(format!(
            "<</Type/Font/Subtype/CIDFontType2/BaseFont/{name}/CIDSystemInfo<</Registry(Adobe)/Ordering(Identity)\
             /Supplement 0>>/FontDescriptor {look} 0 R/CIDToGIDMap/Identity/W[0[{widths}]]>>"
        ));
        let mut names = String::from(
            "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo\n<</Registry (Adobe) \
             /Ordering (UCS) /Supplement 0>> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n\
             1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
        );
        let all: Vec<(u16, char)> =
            [(0, '\u{FFFD}')].into_iter().chain(self.names.iter().map(|(n, c)| (*n, *c))).collect();
        for part in all.chunks(100) {
            let _ = writeln!(names, "{} beginbfchar", part.len());
            for (glyph, c) in part {
                let _ = writeln!(names, "<{glyph:04X}> <{}>", hex(*c));
            }
            names.push_str("endbfchar\n");
        }
        names.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
        let names = file.stream("", names.as_bytes());
        Some(file.add(format!(
            "<</Type/Font/Subtype/Type0/BaseFont/{name}/Encoding/Identity-H/DescendantFonts[{inside} 0 R]/ToUnicode {names} 0 R>>"
        )))
    }
}

fn hex(c: char) -> String {
    c.encode_utf16(&mut [0; 2]).iter().map(|unit| format!("{unit:04X}")).collect()
}

/// Text in a PDF that isn't on a page, like the title.
pub fn wide(text: &str) -> String {
    format!("<FEFF{}>", text.chars().map(hex).collect::<String>())
}

/// A web address.
fn ascii(link: &str) -> String {
    let mut out = String::from("(");
    for b in link.trim().bytes() {
        match b {
            b'(' | b')' | b'\\' => {
                out.push('\\');
                out.push(b as char);
            }
            b'!'..=b'~' => out.push(b as char),
            _ => {
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out + ")"
}

/// The numbered parts that a PDF file is made of.
#[derive(Default)]
pub struct File {
    parts: Vec<Vec<u8>>,
}

impl File {
    /// A number for a part that comes later.
    pub fn next(&mut self) -> usize {
        self.parts.push(Vec::new());
        self.parts.len()
    }

    pub fn set(&mut self, id: usize, text: String) {
        self.parts[id - 1] = text.into_bytes();
    }

    pub fn add(&mut self, text: String) -> usize {
        self.parts.push(text.into_bytes());
        self.parts.len()
    }

    pub fn stream(&mut self, about: &str, bytes: &[u8]) -> usize {
        self.raw(&format!("/Filter/FlateDecode{about}"), &pack(bytes, true))
    }

    /// Bytes that are packed already, like a photo.
    pub fn raw(&mut self, about: &str, bytes: &[u8]) -> usize {
        let mut part = format!("<</Length {}{about}>>stream\n", bytes.len()).into_bytes();
        part.extend(bytes);
        part.extend(b"\nendstream");
        self.parts.push(part);
        self.parts.len()
    }

    pub fn finish(self, main: usize, about: usize) -> Vec<u8> {
        let mut out = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut places = String::new();
        for (i, part) in self.parts.iter().enumerate() {
            let _ = writeln!(places, "{:010} 00000 n ", out.len());
            out.extend(format!("{} 0 obj\n", i + 1).bytes());
            out.extend(part);
            out.extend(b"\nendobj\n");
        }
        let count = self.parts.len() + 1;
        let end = format!(
            "xref\n0 {count}\n0000000000 65535 f \n{places}trailer\n<</Size {count}/Root {main} 0 R/Info {about} 0 R>>\nstartxref\n{}\n%%EOF\n",
            out.len()
        );
        out.extend(end.bytes());
        out
    }
}
