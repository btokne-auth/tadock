//! Follows the drawing steps of a PDF page, and writes down where every letter and every line ends up.

use super::pdf_file::{Map, Pdf, Reader, Thing};
use super::pdf_fonts::{Letters, simple};
use std::collections::HashMap;
use std::rc::Rc;

/// One letter on the page.
#[derive(Clone, Copy, Debug)]
pub struct Ink {
    pub c: char,
    /// Where it starts and ends, from the left.
    pub x: f32,
    pub end: f32,
    /// The line it stands on, from the top.
    pub y: f32,
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub mono: bool,
    /// The text on top or at the bottom of every page, if the file says so.
    pub aside: bool,
    /// 0 is normal. 1 goes up, 2 is upside down and 3 goes down.
    pub turned: u8,
    /// Which one of the page's links, counting from 1. 0 is none.
    pub link: u16,
}

/// A thin line, like around a table.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    pub across: bool,
    /// How far down it is, or how far from the left.
    pub at: f32,
    pub from: f32,
    pub to: f32,
}

/// A small circle or square, like in front of a list.
#[derive(Clone, Copy, Debug)]
pub struct Dot {
    pub x: f32,
    pub end: f32,
    pub y: f32,
    pub low: f32,
    /// Filled, or only a line around it.
    pub full: bool,
}

#[derive(Default)]
pub struct Sheet {
    pub wide: f32,
    pub high: f32,
    pub ink: Vec<Ink>,
    pub rules: Vec<Rule>,
    pub dots: Vec<Dot>,
    pub links: Vec<String>,
    /// How much of the page is covered with pictures. 1 is all of it.
    pub pictures: f32,
    /// How many letters nobody knows the meaning of.
    pub unknown: usize,
}

/// Moves, turns and resizes: a b c d e f, like in the PDF book.
type Matrix = [f32; 6];

fn times(m: Matrix, n: Matrix) -> Matrix {
    [
        m[0] * n[0] + m[1] * n[2],
        m[0] * n[1] + m[1] * n[3],
        m[2] * n[0] + m[3] * n[2],
        m[2] * n[1] + m[3] * n[3],
        m[4] * n[0] + m[5] * n[2] + n[4],
        m[4] * n[1] + m[5] * n[3] + n[5],
    ]
}

fn spot(m: Matrix, x: f32, y: f32) -> (f32, f32) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

#[derive(Clone)]
struct State {
    page: Matrix,
    font: Option<Rc<Letters>>,
    size: f32,
    /// More room between letters, and between words.
    gap: f32,
    word_gap: f32,
    stretch: f32,
    line: f32,
    up: f32,
}

/// Fonts that were already read, for all pages.
#[derive(Default)]
pub struct Known(HashMap<u32, Rc<Letters>>);

pub fn sheet(pdf: &Pdf, page: &Map, known: &mut Known) -> Sheet {
    let area = |key: &str| Some(pdf.numbers(page, key)).filter(|b| b.len() == 4);
    let area = area("CropBox").or(area("MediaBox")).unwrap_or(vec![0.0, 0.0, 612.0, 792.0]);
    let side = |a: usize, b: usize| (area[a].min(area[b]) as f32, area[a].max(area[b]) as f32);
    let ((left, right), (bottom, top)) = (side(0, 2), side(1, 3));
    let (wide, high) = (right - left, top - bottom);
    let turn = pdf.get(page, "Rotate").number().unwrap_or(0.0) as i32;
    // From here on, everything counts from the top left corner of the page as it's shown.
    let (matrix, wide, high) = match turn.rem_euclid(360) {
        90 => ([0.0, 1.0, 1.0, 0.0, -bottom, -left], high, wide),
        180 => ([-1.0, 0.0, 0.0, 1.0, right, -bottom], wide, high),
        270 => ([0.0, -1.0, -1.0, 0.0, top, right], high, wide),
        _ => ([1.0, 0.0, 0.0, -1.0, -left, top], wide, high),
    };
    let mut pen = Pen {
        pdf,
        known,
        out: Sheet { wide, high, ..Sheet::default() },
        spans: Vec::new(),
        aside: 0,
        steps: 0,
    };
    let mut steps = Vec::new();
    match pdf.get(page, "Contents") {
        Thing::List(parts) => {
            for part in parts.iter() {
                steps.extend(pdf.bytes(part).unwrap_or_default());
                steps.push(b'\n');
            }
        }
        one => steps = pdf.bytes(&one).unwrap_or_default(),
    }
    let own = pdf.map(page, "Resources").unwrap_or_default();
    let state = State {
        page: matrix,
        font: None,
        size: 1.0,
        gap: 0.0,
        word_gap: 0.0,
        stretch: 1.0,
        line: 0.0,
        up: 0.0,
    };
    pen.follow(&steps, &own, state, 0);
    let mut out = pen.out;

    // Links are rectangles that lie on top of the page.
    for note in pdf.list(page, "Annots") {
        let Thing::Map(note) = note else { continue };
        let link = pdf.map(&note, "A").and_then(|a| match pdf.get(&a, "URI") {
            Thing::Text(text) => Some(words(&text)),
            _ => None,
        });
        let (Some(link), &[a, b, c, d]) = (link, &pdf.numbers(&note, "Rect")[..]) else { continue };
        let (one, two) = (spot(matrix, a as f32, b as f32), spot(matrix, c as f32, d as f32));
        let (x, end) = (one.0.min(two.0), one.0.max(two.0));
        let (y, low) = (one.1.min(two.1), one.1.max(two.1));
        out.links.push(link);
        let number = out.links.len().min(u16::MAX as usize) as u16;
        for ink in out.ink.iter_mut().filter(|ink| ink.turned == 0) {
            let middle = (ink.x + ink.end) / 2.0;
            if (x..end).contains(&middle) && (y..low).contains(&(ink.y - ink.size * 0.3)) {
                ink.link = number;
            }
        }
    }
    out
}

/// Text that isn't on the page itself, like a title or an address.
fn words(bytes: &[u8]) -> String {
    match bytes {
        [0xFE, 0xFF, ..] => super::xml::text_of(bytes),
        _ => bytes.iter().map(|b| super::xml::western(*b)).collect(),
    }
}

struct Pen<'a, 'b> {
    pdf: &'a Pdf<'b>,
    known: &'a mut Known,
    out: Sheet,
    /// Parts of the text that the file has a better text for: where it starts, and that text.
    spans: Vec<(usize, Option<String>, bool)>,
    aside: usize,
    steps: usize,
}

impl Pen<'_, '_> {
    fn follow(&mut self, steps: &[u8], own: &Rc<Map>, start: State, deep: usize) {
        let mut state = start;
        let mut saved: Vec<State> = Vec::new();
        let (mut text, mut line) = ([1.0, 0.0, 0.0, 1.0, 0.0, 0.0], [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        let mut path: Vec<Vec<(f32, f32)>> = Vec::new();
        let mut round = false;
        let mut fonts: HashMap<String, Rc<Letters>> = HashMap::new();
        let mut before: Vec<Thing> = Vec::new();
        let mut r = Reader::new(steps, 0);
        while let Some(thing) = r.next() {
            let Thing::Word(word) = thing else {
                before.push(thing);
                if before.len() > 2000 {
                    before.clear();
                }
                continue;
            };
            self.steps += 1;
            if self.steps > 20_000_000 {
                return;
            }
            let n = |i: usize| before.get(i).and_then(Thing::number).unwrap_or(0.0) as f32;
            let last = |i: usize| before.len().checked_sub(i).and_then(|i| before.get(i));
            match word.as_str() {
                "q" => saved.push(state.clone()),
                "Q" => {
                    if let Some(old) = saved.pop() {
                        state = old;
                    }
                }
                "cm" => state.page = times([n(0), n(1), n(2), n(3), n(4), n(5)], state.page),

                "BT" => {
                    text = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
                    line = text;
                }
                "Tf" => {
                    if let (Some(Thing::Name(name)), Some(size)) =
                        (before.first(), before.get(1).and_then(Thing::number))
                    {
                        state.size = size as f32;
                        state.font = Some(match fonts.get(name) {
                            Some(font) => font.clone(),
                            None => {
                                let font = self.font(own, name);
                                fonts.insert(name.clone(), font.clone());
                                font
                            }
                        });
                    }
                }
                "Tc" => state.gap = n(0),
                "Tw" => state.word_gap = n(0),
                "Tz" => state.stretch = n(0) / 100.0,
                "TL" => state.line = n(0),
                "Ts" => state.up = n(0),
                "Td" | "TD" => {
                    if word == "TD" {
                        state.line = -n(1);
                    }
                    line = times([1.0, 0.0, 0.0, 1.0, n(0), n(1)], line);
                    text = line;
                }
                "Tm" => {
                    line = [n(0), n(1), n(2), n(3), n(4), n(5)];
                    text = line;
                }
                "T*" => {
                    line = times([1.0, 0.0, 0.0, 1.0, 0.0, -state.line], line);
                    text = line;
                }
                "Tj" | "'" | "\"" => {
                    if word != "Tj" {
                        if word == "\"" {
                            (state.word_gap, state.gap) = (n(0), n(1));
                        }
                        line = times([1.0, 0.0, 0.0, 1.0, 0.0, -state.line], line);
                        text = line;
                    }
                    if let Some(Thing::Text(bytes)) = last(1) {
                        self.write(bytes, &state, &mut text);
                    }
                }
                "TJ" => {
                    if let Some(Thing::List(list)) = last(1) {
                        for part in list.iter() {
                            match part {
                                Thing::Text(bytes) => self.write(bytes, &state, &mut text),
                                Thing::Number(back) => {
                                    let step = -*back as f32 / 1000.0 * state.size * state.stretch;
                                    text = times([1.0, 0.0, 0.0, 1.0, step, 0.0], text);
                                }
                                _ => {}
                            }
                        }
                    }
                }

                "BDC" => self.open(before.first(), last(1), own),
                "BMC" => self.open(before.first(), None, own),
                "EMC" => self.close(),

                "m" => path.push(vec![spot(state.page, n(0), n(1))]),
                "l" => match path.last_mut() {
                    Some(part) => part.push(spot(state.page, n(0), n(1))),
                    None => path.push(vec![spot(state.page, n(0), n(1))]),
                },
                "h" => {
                    if let Some(part) = path.last_mut()
                        && let Some(first) = part.first().copied()
                    {
                        part.push(first);
                    }
                }
                "re" => {
                    let (x, y, w, h) = (n(0), n(1), n(2), n(3));
                    let corners = [(x, y), (x + w, y), (x + w, y + h), (x, y + h), (x, y)];
                    path.push(corners.map(|(x, y)| spot(state.page, x, y)).to_vec());
                }
                "c" | "v" | "y" => {
                    round = true;
                    let end = if word == "c" { (n(4), n(5)) } else { (n(2), n(3)) };
                    if let Some(part) = path.last_mut() {
                        part.push(spot(state.page, end.0, end.1));
                    }
                }
                "S" | "s" => self.lines(&path, true, round),
                "f" | "F" | "f*" => self.lines(&path, false, round),
                "B" | "B*" | "b" | "b*" => {
                    self.lines(&path, true, round);
                    self.lines(&path, false, round);
                }
                "Do" => {
                    if let Some(Thing::Name(name)) = before.first()
                        && let Some(all) = self.pdf.map(own, "XObject")
                        && let Some(Thing::Stream(about, _)) = all.get(name).map(|t| self.pdf.see(t))
                    {
                        match self.pdf.get(&about, "Subtype").name() {
                            Some("Form") if deep < 12 => {
                                let matrix = self.pdf.numbers(&about, "Matrix");
                                let mut inner = state.clone();
                                if let [a, b, c, d, e, f] = matrix[..] {
                                    inner.page = times([a, b, c, d, e, f].map(|n| n as f32), state.page);
                                }
                                let steps = self.pdf.bytes(&all[name]).unwrap_or_default();
                                let own = self.pdf.map(&about, "Resources").unwrap_or(own.clone());
                                self.follow(&steps, &own, inner, deep + 1);
                            }
                            Some("Image") => self.picture(state.page),
                            _ => {}
                        }
                    }
                }
                "ID" => {
                    // A small picture, right between the steps. Its bytes could be anything.
                    self.picture(state.page);
                    let mut at = r.at + 1;
                    loop {
                        match steps.get(at..).and_then(|s| s.windows(2).position(|w| w == b"EI")) {
                            Some(found) => at += found + 2,
                            None => {
                                at = steps.len();
                                break;
                            }
                        }
                        let space = |b: Option<&u8>| b.is_none_or(u8::is_ascii_whitespace);
                        let text = steps[at..].iter().take(20).all(|b| (9..127).contains(b));
                        if space(steps.get(at - 3)) && space(steps.get(at)) && text {
                            break;
                        }
                    }
                    r.at = at;
                }
                "gs" => {
                    if let Some(Thing::Name(name)) = before.first()
                        && let Some(look) =
                            self.pdf.map(own, "ExtGState").and_then(|all| self.pdf.map(&all, name))
                        && let [font, size] = &self.pdf.list(&look, "Font")[..]
                        && let (Thing::Map(font), Some(size)) = (font, size.number())
                    {
                        state.font = Some(Rc::new(Letters::read(self.pdf, font)));
                        state.size = size as f32;
                    }
                }
                _ => {}
            }
            if matches!(word.as_str(), "S" | "s" | "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" | "n") {
                path.clear();
                round = false;
            }
            before.clear();
        }
    }

    fn font(&mut self, own: &Map, name: &str) -> Rc<Letters> {
        let Some(all) = self.pdf.map(own, "Font") else { return Rc::default() };
        let Some(thing) = all.get(name) else { return Rc::default() };
        if let Thing::Part(n) = thing
            && let Some(font) = self.known.0.get(n)
        {
            return font.clone();
        }
        let font = match self.pdf.see(thing) {
            Thing::Map(map) => Rc::new(Letters::read(self.pdf, &map)),
            _ => Rc::default(),
        };
        if let Thing::Part(n) = thing {
            self.known.0.insert(*n, font.clone());
        }
        font
    }

    fn write(&mut self, bytes: &[u8], state: &State, text: &mut Matrix) {
        let Some(font) = &state.font else { return };
        for sign in font.signs(bytes) {
            let wide = sign.wide * font.scale * state.size;
            let space = if sign.code == 32 && !font.wide { state.word_gap } else { 0.0 };
            let step = (wide + state.gap + space) * state.stretch;
            let place = times(*text, state.page);
            let (x, y) = spot(place, 0.0, state.up);
            let (across, down) =
                ((place[0].powi(2) + place[1].powi(2)).sqrt(), (place[2].powi(2) + place[3].powi(2)).sqrt());
            *text = times([1.0, 0.0, 0.0, 1.0, step, 0.0], *text);
            // Straight text only. What goes across the page at an angle is a stamp like "DRAFT".
            let turned = match (place[0], place[1]) {
                (a, b) if b.abs() < a.abs() * 0.15 => {
                    if a >= 0.0 {
                        0
                    } else {
                        2
                    }
                }
                (a, b) if a.abs() < b.abs() * 0.15 => {
                    if b < 0.0 {
                        1
                    } else {
                        3
                    }
                }
                _ => continue,
            };
            // Letters can also be slanted by the page itself.
            let slant = turned == 0 && place[3] != 0.0 && (0.12..0.7).contains(&(place[2] / -place[3]));
            let shown = match &sign.text {
                Some(text) => simple(text),
                None => {
                    self.out.unknown += 1;
                    "\u{FFFD}".into()
                }
            };
            let count = shown.chars().count();
            if count == 0 {
                continue;
            }
            // Room that is put after every letter isn't a space.
            let long = (wide + state.gap.clamp(0.0, wide.max(0.0))) * state.stretch.abs() * across;
            let one = long / count as f32;
            // Text that goes up or down gets its own directions, as if the page was turned.
            let (x, y) = match turned {
                0 => (x, y),
                1 => (-y, x),
                2 => (-x, -y),
                _ => (y, -x),
            };
            let size = (state.size * down).abs()
                * if font.scale > 0.0015 || font.scale < 0.0005 { font.scale * 1000.0 } else { 1.0 };
            for (i, c) in shown.chars().enumerate() {
                self.out.ink.push(Ink {
                    c,
                    x: x + one * i as f32,
                    end: x + one * (i + 1) as f32,
                    y,
                    size,
                    bold: font.bold,
                    italic: font.italic || slant,
                    mono: font.mono,
                    aside: self.aside > 0,
                    turned,
                    link: 0,
                });
            }
        }
    }

    /// A part of the page that says what it is.
    fn open(&mut self, kind: Option<&Thing>, about: Option<&Thing>, own: &Map) {
        let about = match about {
            Some(Thing::Name(name)) => {
                self.pdf.map(own, "Properties").and_then(|all| self.pdf.map(&all, name))
            }
            Some(Thing::Map(map)) => Some(map.clone()),
            _ => None,
        };
        let better = about.as_ref().and_then(|a| match self.pdf.get(a, "ActualText") {
            Thing::Text(text) => Some(simple(&words(&text))),
            _ => None,
        });
        let kind = kind.and_then(Thing::name) == Some("Artifact");
        let aside = kind && about.is_some_and(|a| self.pdf.get(&a, "Type").name() == Some("Pagination"));
        self.aside += aside as usize;
        self.spans.push((self.out.ink.len(), better, aside));
    }

    fn close(&mut self) {
        let Some((from, better, aside)) = self.spans.pop() else { return };
        self.aside -= aside as usize;
        let Some(better) = better else { return };
        let old = self.out.ink.split_off(from.min(self.out.ink.len()));
        let (Some(first), Some(last)) = (old.first(), old.last()) else { return };
        if (first.y - last.y).abs() > first.size * 0.5 {
            self.out.ink.extend(old);
            return;
        }
        self.out.unknown -= old.iter().filter(|ink| ink.c == '\u{FFFD}').count().min(self.out.unknown);
        let count = better.chars().count().max(1) as f32;
        let one = (last.end - first.x) / count;
        for (i, c) in better.chars().enumerate() {
            let x = first.x + one * i as f32;
            self.out.ink.push(Ink { c, x, end: x + one, ..*first });
        }
    }

    fn lines(&mut self, path: &[Vec<(f32, f32)>], drawn: bool, round: bool) {
        const THIN: f32 = 2.5;
        for part in path {
            let all = |pick: fn(&(f32, f32)) -> f32| {
                let edge = |start, f: fn(f32, f32) -> f32| part.iter().map(pick).fold(start, f);
                (edge(f32::MAX, f32::min), edge(f32::MIN, f32::max))
            };
            let ((x, end), (y, low)) = (all(|p| p.0), all(|p| p.1));
            let small = |long: f32| (1.5..9.0).contains(&long);
            if part.len() > 3 && small(end - x) && small(low - y) && (end - x - low + y).abs() < 0.8 {
                if self.out.dots.len() < 2000 {
                    self.out.dots.push(Dot { x, end, y, low, full: !drawn });
                }
                continue;
            }
            // A round line is never part of a table.
            if round {
                continue;
            }
            if drawn {
                for two in part.windows(2) {
                    let ((x, y), (end, low)) = (two[0], two[1]);
                    if (y - low).abs() < 0.6 && (x - end).abs() > 3.0 {
                        self.out.rules.push(Rule {
                            across: true,
                            at: (y + low) / 2.0,
                            from: x.min(end),
                            to: x.max(end),
                        });
                    } else if (x - end).abs() < 0.6 && (y - low).abs() > 3.0 {
                        self.out.rules.push(Rule {
                            across: false,
                            at: (x + end) / 2.0,
                            from: y.min(low),
                            to: y.max(low),
                        });
                    }
                }
            } else if part.len() > 2 {
                if low - y < THIN && end - x > 2.0 * THIN {
                    self.out.rules.push(Rule { across: true, at: (y + low) / 2.0, from: x, to: end });
                } else if end - x < THIN && low - y > 2.0 * THIN {
                    self.out.rules.push(Rule { across: false, at: (x + end) / 2.0, from: y, to: low });
                }
            }
        }
        self.out.rules.truncate(50_000);
    }

    fn picture(&mut self, place: Matrix) {
        let area = (place[0] * place[3] - place[1] * place[2]).abs();
        self.out.pictures += area / (self.out.wide * self.out.high).max(1.0);
    }
}
