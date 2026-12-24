//! Opens PDF files: finds the numbered parts that the file is made of, and unpacks them.

use super::Trouble;
use super::pack::unpack;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub type Map = HashMap<String, Thing>;

/// Anything that can be in a PDF file.
#[derive(Clone, Debug)]
pub enum Thing {
    Nothing,
    /// Yes or no. TaDock never has to know which.
    Switch,
    Number(f64),
    /// Like "/Page".
    Name(String),
    Text(Vec<u8>),
    List(Rc<Vec<Thing>>),
    Map(Rc<Map>),
    /// What it says about itself, and where its bytes start.
    Stream(Rc<Map>, usize),
    /// Another part, by its number.
    Part(u32),
    /// A word that does something, like "Tj" or "endobj".
    Word(String),
}

impl Thing {
    pub fn number(&self) -> Option<f64> {
        if let Thing::Number(n) = self { Some(*n) } else { None }
    }

    pub fn name(&self) -> Option<&str> {
        if let Thing::Name(name) = self { Some(name) } else { None }
    }
}

fn is_space(b: u8) -> bool {
    matches!(b, 0 | 9 | 10 | 12 | 13 | 32)
}

fn ends_word(b: u8) -> bool {
    is_space(b) || b"()<>[]{}/%".contains(&b)
}

/// Reads things one after the other.
pub struct Reader<'a> {
    pub bytes: &'a [u8],
    pub at: usize,
    deep: usize,
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8], at: usize) -> Reader<'a> {
        Reader { bytes, at, deep: 0 }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    pub fn skip_space(&mut self) {
        while let Some(b) = self.peek() {
            if b == b'%' {
                while self.peek().is_some_and(|b| b != 10 && b != 13) {
                    self.at += 1;
                }
            } else if is_space(b) {
                self.at += 1;
            } else {
                break;
            }
        }
    }

    /// The next thing. None at the end.
    pub fn next(&mut self) -> Option<Thing> {
        self.skip_space();
        let b = self.peek()?;
        Some(match b {
            b'/' => {
                self.at += 1;
                Thing::Name(self.name())
            }
            b'(' => Thing::Text(self.text()),
            b'<' if self.bytes.get(self.at + 1) == Some(&b'<') => {
                self.at += 2;
                self.map()
            }
            b'<' => Thing::Text(self.hex()),
            b'[' => {
                self.at += 1;
                self.list()
            }
            b'+' | b'-' | b'.' | b'0'..=b'9' => self.number_or_part(),
            b']' | b'{' | b'}' | b')' => {
                self.at += 1;
                Thing::Word((b as char).into())
            }
            b'>' => {
                self.at += if self.bytes.get(self.at + 1) == Some(&b'>') { 2 } else { 1 };
                Thing::Word(">>".into())
            }
            _ => {
                let word = self.word();
                match word {
                    b"true" => Thing::Switch,
                    b"false" => Thing::Switch,
                    b"null" => Thing::Nothing,
                    _ => Thing::Word(String::from_utf8_lossy(word).into_owned()),
                }
            }
        })
    }

    fn word(&mut self) -> &'a [u8] {
        let start = self.at;
        while self.peek().is_some_and(|b| !ends_word(b)) {
            self.at += 1;
        }
        // Always goes on, whatever is there.
        self.at = self.at.max(start + 1).min(self.bytes.len());
        &self.bytes[start..self.at]
    }

    fn name(&mut self) -> String {
        let start = self.at;
        while self.peek().is_some_and(|b| !ends_word(b)) {
            self.at += 1;
        }
        let raw = &self.bytes[start..self.at];
        if !raw.contains(&b'#') {
            return String::from_utf8_lossy(raw).into_owned();
        }
        // "#20" is a space.
        let mut out = Vec::new();
        let mut i = 0;
        while i < raw.len() {
            let code = raw.get(i + 1..i + 3).and_then(|d| std::str::from_utf8(d).ok());
            match code.and_then(|d| u8::from_str_radix(d, 16).ok()).filter(|_| raw[i] == b'#') {
                Some(byte) => {
                    out.push(byte);
                    i += 3;
                }
                None => {
                    out.push(raw[i]);
                    i += 1;
                }
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    fn text(&mut self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut deep = 0;
        while let Some(b) = self.peek() {
            self.at += 1;
            match b {
                b'(' => {
                    deep += 1;
                    if deep > 1 {
                        out.push(b);
                    }
                }
                b')' => {
                    deep -= 1;
                    if deep == 0 {
                        break;
                    }
                    out.push(b);
                }
                b'\\' => {
                    let Some(next) = self.peek() else { break };
                    self.at += 1;
                    match next {
                        b'n' => out.push(10),
                        b'r' => out.push(13),
                        b't' => out.push(9),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'0'..=b'7' => {
                            let mut n = (next - b'0') as u32;
                            for _ in 0..2 {
                                match self.peek() {
                                    Some(d @ b'0'..=b'7') => {
                                        n = n * 8 + (d - b'0') as u32;
                                        self.at += 1;
                                    }
                                    _ => break,
                                }
                            }
                            out.push(n as u8);
                        }
                        // The text goes on in the next line.
                        13 => {
                            if self.peek() == Some(10) {
                                self.at += 1;
                            }
                        }
                        10 => {}
                        other => out.push(other),
                    }
                }
                _ => out.push(b),
            }
        }
        out
    }

    fn hex(&mut self) -> Vec<u8> {
        self.at += 1;
        let mut digits = Vec::new();
        while let Some(b) = self.peek() {
            self.at += 1;
            match (b as char).to_digit(16) {
                Some(d) => digits.push(d as u8),
                None if b == b'>' => break,
                None => {}
            }
        }
        digits.chunks(2).map(|d| d[0] << 4 | d.get(1).unwrap_or(&0)).collect()
    }

    fn list(&mut self) -> Thing {
        let mut out = Vec::new();
        self.deep += 1;
        while let Some(thing) = self.next() {
            match thing {
                Thing::Word(word) if word == "]" => break,
                // The end is missing.
                Thing::Word(word) if word == "endobj" || word == ">>" => break,
                _ if self.deep > 60 => break,
                thing => out.push(thing),
            }
        }
        self.deep -= 1;
        Thing::List(Rc::new(out))
    }

    fn map(&mut self) -> Thing {
        let mut out = Map::new();
        self.deep += 1;
        while let Some(key) = self.next() {
            match key {
                Thing::Name(key) => match self.next() {
                    Some(Thing::Word(word)) if word == ">>" => break,
                    Some(value) => {
                        out.insert(key, value);
                    }
                    None => break,
                },
                Thing::Word(word) if word == ">>" || word == "endobj" => break,
                _ if self.deep > 60 => break,
                _ => {}
            }
        }
        self.deep -= 1;
        Thing::Map(Rc::new(out))
    }

    fn number(&mut self) -> Option<f64> {
        let raw = std::str::from_utf8(self.word()).ok()?;
        // Some programs write "--5" or "0.-3".
        let minus = raw.starts_with('-');
        let clean = raw.trim_start_matches(['-', '+']);
        let clean = clean.split('-').next().unwrap_or("");
        clean
            .parse::<f64>()
            .ok()
            .or_else(|| (clean == ".").then_some(0.0))
            .map(|n| if minus { -n } else { n })
    }

    /// "12 0 R" is another part. "12" alone is a number.
    fn number_or_part(&mut self) -> Thing {
        let Some(n) = self.number() else { return Thing::Number(0.0) };
        let start = self.at;
        if n >= 0.0 && n.fract() == 0.0 && n < u32::MAX as f64 {
            self.skip_space();
            if self.peek().is_some_and(|b| b.is_ascii_digit()) && self.word().iter().all(u8::is_ascii_digit) {
                self.skip_space();
                let after = self.bytes.get(self.at + 1).is_none_or(|b| ends_word(*b));
                if self.peek() == Some(b'R') && after {
                    self.at += 1;
                    return Thing::Part(n as u32);
                }
            }
            self.at = start;
        }
        Thing::Number(n)
    }
}

#[derive(Clone, Copy, Debug)]
enum Place {
    At(usize),
    /// Inside of another part: which one, and how many are before it.
    In(u32, usize),
}

/// Other parts inside of one: their numbers and places, and the bytes.
type Pack = (Vec<(u32, usize)>, Vec<u8>);

pub struct Pdf<'a> {
    bytes: &'a [u8],
    /// Where the file really starts. Some have something else in front.
    start: usize,
    places: HashMap<u32, Place>,
    pub about: Map,
    known: RefCell<HashMap<u32, Thing>>,
    /// Parts that hold other parts, unpacked.
    packs: RefCell<HashMap<u32, Rc<Pack>>>,
}

fn find(bytes: &[u8], what: &[u8], from: usize) -> Option<usize> {
    let first = *what.first()?;
    let mut at = from;
    while at + what.len() <= bytes.len() {
        at += bytes[at..].iter().position(|b| *b == first)?;
        if bytes[at..].starts_with(what) {
            return Some(at);
        }
        at += 1;
    }
    None
}

impl<'a> Pdf<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Pdf<'a>, Trouble> {
        let start = find(&bytes[..bytes.len().min(2048)], b"%PDF-", 0).ok_or(Trouble::Damaged)?;
        let mut pdf = Pdf {
            bytes,
            start,
            places: HashMap::new(),
            about: Map::new(),
            known: RefCell::default(),
            packs: RefCell::default(),
        };
        pdf.lists();
        if pdf.pages().is_empty() {
            pdf.search();
        }
        if pdf.about.contains_key("Encrypt") {
            return Err(Trouble::Locked);
        }
        if pdf.pages().is_empty() { Err(Trouble::Damaged) } else { Ok(pdf) }
    }

    /// The end of the file says where the list of parts is. Every change to the file adds a new one.
    fn lists(&mut self) -> Option<()> {
        let tail = self.bytes.len().saturating_sub(2048);
        let mut last = None;
        let mut from = tail;
        while let Some(at) = find(self.bytes, b"startxref", from) {
            last = Some(at);
            from = at + 9;
        }
        let mut next = vec![Reader::new(self.bytes, last? + 9).next()?.number()? as usize];
        let mut seen = Vec::new();
        while let Some(at) = next.pop() {
            if seen.contains(&at) || seen.len() > 1000 {
                continue;
            }
            seen.push(at);
            let Some(about) = self.one_list(at + self.start) else { continue };
            for key in ["Prev", "XRefStm"] {
                next.extend(about.get(key).and_then(Thing::number).map(|n| n as usize));
            }
            for (key, value) in about.iter() {
                self.about.entry(key.clone()).or_insert(value.clone());
            }
        }
        Some(())
    }

    fn one_list(&mut self, at: usize) -> Option<Rc<Map>> {
        let mut r = Reader::new(self.bytes, at);
        r.skip_space();
        if !self.bytes.get(r.at..)?.starts_with(b"xref") {
            return self.packed_list(r.at);
        }
        r.at += 4;
        loop {
            match r.next()? {
                Thing::Number(first) => {
                    let count = r.next()?.number()? as u32;
                    for n in first as u32..(first as u32).checked_add(count)? {
                        let (place, _, kind) = (r.next()?.number()?, r.next()?, r.next()?);
                        if matches!(kind, Thing::Word(k) if k == "n") && place > 0.0 {
                            self.places.entry(n).or_insert(Place::At(place as usize + self.start));
                        }
                    }
                }
                Thing::Word(word) if word == "trailer" => match r.next()? {
                    Thing::Map(about) => return Some(about),
                    _ => return None,
                },
                _ => return None,
            }
        }
    }

    /// Newer files pack that list.
    fn packed_list(&mut self, at: usize) -> Option<Rc<Map>> {
        let Thing::Stream(about, from) = self.part_at(at, None)? else { return None };
        let bytes = self.unpacked(&about, from)?;
        let numbers = |key: &str| -> Vec<usize> {
            match about.get(key) {
                Some(Thing::List(list)) => {
                    list.iter().filter_map(Thing::number).map(|n| n as usize).collect()
                }
                _ => Vec::new(),
            }
        };
        let sizes = numbers("W");
        let [a, b, c] = sizes[..] else { return None };
        let mut parts = numbers("Index");
        if parts.is_empty() {
            parts = vec![0, about.get("Size")?.number()? as usize];
        }
        let numbers = parts.chunks_exact(2).flat_map(|p| p[0]..p[0].saturating_add(p[1].min(10_000_000)));
        for (n, row) in numbers.zip(bytes.chunks_exact((a + b + c).max(1))) {
            let read = |part: &[u8]| part.iter().fold(0usize, |n, b| n << 8 | *b as usize);
            let kind = if a == 0 { 1 } else { read(&row[..a]) };
            let (first, second) = (read(&row[a..a + b]), read(&row[a + b..]));
            let place = match kind {
                1 => Place::At(first + self.start),
                2 => Place::In(first as u32, second),
                _ => continue,
            };
            self.places.entry(n as u32).or_insert(place);
        }
        Some(about)
    }

    /// The list is wrong or missing. Looks for every "12 0 obj" in the file instead.
    fn search(&mut self) {
        self.places.clear();
        self.known.borrow_mut().clear();
        self.packs.borrow_mut().clear();
        let mut from = 0;
        let mut packs = Vec::new();
        while let Some(at) = find(self.bytes, b"obj", from) {
            from = at + 3;
            if at >= 3 && &self.bytes[at - 3..at] == b"end" {
                continue;
            }
            // Goes back over the two numbers in front of it.
            let mut back = at;
            let step = |back: &mut usize, what: fn(u8) -> bool| {
                let end = *back;
                while *back > 0 && what(self.bytes[*back - 1]) {
                    *back -= 1;
                }
                end - *back
            };
            step(&mut back, is_space);
            let one = step(&mut back, |b| b.is_ascii_digit());
            let gap = step(&mut back, is_space);
            let end = back;
            let two = step(&mut back, |b| b.is_ascii_digit());
            if one == 0 || gap == 0 || two == 0 || two > 9 {
                continue;
            }
            let n = std::str::from_utf8(&self.bytes[back..end]).ok().and_then(|s| s.parse().ok());
            let Some(n) = n else { continue };
            self.places.insert(n, Place::At(back));
            match self.part_at(back, None) {
                Some(Thing::Stream(about, start)) => {
                    match about.get("Type").and_then(Thing::name) {
                        Some("ObjStm") => packs.push(n),
                        Some("XRef") => about.iter().for_each(|(key, value)| {
                            self.about.insert(key.clone(), value.clone());
                        }),
                        _ => {}
                    }
                    from = find(self.bytes, b"endstream", start).unwrap_or(from).max(from);
                }
                Some(Thing::Map(about)) if about.get("Type").and_then(Thing::name) == Some("Catalog") => {
                    self.about.insert("Root".into(), Thing::Part(n));
                }
                _ => {}
            }
        }
        for pack in packs {
            let Some(inside) = self.pack(pack) else { continue };
            for (i, (n, _)) in inside.0.iter().enumerate() {
                self.places.entry(*n).or_insert(Place::In(pack, i));
                if let Thing::Map(about) = self.part(*n)
                    && about.get("Type").and_then(Thing::name) == Some("Catalog")
                {
                    self.about.insert("Root".into(), Thing::Part(*n));
                }
            }
        }
        let mut from = 0;
        while let Some(at) = find(self.bytes, b"trailer", from) {
            from = at + 7;
            if let Some(Thing::Map(about)) = Reader::new(self.bytes, from).next() {
                about.iter().for_each(|(key, value)| {
                    if key != "Root" || !matches!(self.see(value), Thing::Nothing) {
                        self.about.insert(key.clone(), value.clone());
                    }
                });
            }
        }
    }

    /// The part that starts here. `wanted` is its number, if that is known.
    fn part_at(&self, at: usize, wanted: Option<u32>) -> Option<Thing> {
        let mut r = Reader::new(self.bytes, at);
        let n = r.next()?.number()?;
        r.next()?.number()?;
        if !matches!(r.next()?, Thing::Word(word) if word == "obj") || wanted.is_some_and(|w| w as f64 != n) {
            return None;
        }
        let thing = r.next()?;
        let Thing::Map(about) = &thing else { return Some(thing) };
        r.skip_space();
        if !self.bytes[r.at..].starts_with(b"stream") {
            return Some(thing);
        }
        let mut start = r.at + 6;
        start += match self.bytes.get(start..) {
            Some([13, 10, ..]) => 2,
            Some([10 | 13, ..]) => 1,
            _ => 0,
        };
        Some(Thing::Stream(about.clone(), start))
    }

    fn pack(&self, n: u32) -> Option<Rc<Pack>> {
        if let Some(known) = self.packs.borrow().get(&n) {
            return Some(known.clone());
        }
        let Some(Place::At(at)) = self.places.get(&n) else { return None };
        let Thing::Stream(about, start) = self.part_at(*at, Some(n))? else { return None };
        let bytes = self.unpacked(&about, start)?;
        let count = self.see(about.get("N")?).number()? as usize;
        let first = self.see(about.get("First")?).number()? as usize;
        let mut r = Reader::new(&bytes, 0);
        let mut list = Vec::new();
        for _ in 0..count.min(100_000) {
            let (Some(Thing::Number(n)), Some(Thing::Number(at))) = (r.next(), r.next()) else { break };
            list.push((n as u32, first + at as usize));
        }
        let pack = Rc::new((list, bytes));
        self.packs.borrow_mut().insert(n, pack.clone());
        Some(pack)
    }

    /// The part with this number.
    pub fn part(&self, n: u32) -> Thing {
        if let Some(known) = self.known.borrow().get(&n) {
            return known.clone();
        }
        // So a part that points to itself doesn't go on forever.
        self.known.borrow_mut().insert(n, Thing::Nothing);
        let found = match self.places.get(&n) {
            Some(Place::At(at)) => self.part_at(*at, Some(n)),
            Some(Place::In(pack, i)) => self.pack(*pack).and_then(|pack| {
                let place = pack
                    .0
                    .get(*i)
                    .filter(|(found, _)| *found == n)
                    .or(pack.0.iter().find(|(f, _)| *f == n))?;
                Reader::new(&pack.1, place.1).next()
            }),
            None => None,
        };
        let found = found.unwrap_or(Thing::Nothing);
        self.known.borrow_mut().insert(n, found.clone());
        found
    }

    /// Goes to the part that this points to, if it does.
    pub fn see(&self, thing: &Thing) -> Thing {
        let mut thing = thing.clone();
        for _ in 0..20 {
            match thing {
                Thing::Part(n) => thing = self.part(n),
                other => return other,
            }
        }
        Thing::Nothing
    }

    pub fn get(&self, map: &Map, key: &str) -> Thing {
        map.get(key).map_or(Thing::Nothing, |thing| self.see(thing))
    }

    pub fn map(&self, map: &Map, key: &str) -> Option<Rc<Map>> {
        match self.get(map, key) {
            Thing::Map(map) | Thing::Stream(map, _) => Some(map),
            _ => None,
        }
    }

    pub fn list(&self, map: &Map, key: &str) -> Vec<Thing> {
        match self.get(map, key) {
            Thing::List(list) => list.iter().map(|t| self.see(t)).collect(),
            _ => Vec::new(),
        }
    }

    pub fn numbers(&self, map: &Map, key: &str) -> Vec<f64> {
        self.list(map, key).iter().filter_map(Thing::number).collect()
    }

    /// The bytes of a stream, unpacked. None if it's a picture or in a way that TaDock doesn't know.
    pub fn bytes(&self, thing: &Thing) -> Option<Vec<u8>> {
        match self.see(thing) {
            Thing::Stream(about, start) => self.unpacked(&about, start),
            _ => None,
        }
    }

    fn unpacked(&self, about: &Map, start: usize) -> Option<Vec<u8>> {
        let rest = self.bytes.get(start..)?;
        let ends = |at: usize| {
            let mut r = Reader::new(rest, at);
            r.skip_space();
            rest.get(r.at..).is_some_and(|t| t.starts_with(b"endstream") || t.starts_with(b"endobj"))
        };
        let long =
            self.get(about, "Length").number().map(|n| n as usize).filter(|n| *n <= rest.len() && ends(*n));
        let long = long.or_else(|| find(rest, b"endstream", 0)).unwrap_or(rest.len());
        let mut bytes = rest[..long].to_vec();
        let one_or_more = |key: &str, short: &str| match (self.get(about, key), self.get(about, short)) {
            (Thing::List(list), _) | (Thing::Nothing, Thing::List(list)) => {
                list.iter().map(|t| self.see(t)).collect()
            }
            (Thing::Nothing, Thing::Nothing) => Vec::new(),
            (Thing::Nothing, one) | (one, _) => vec![one],
        };
        let hints = one_or_more("DecodeParms", "DP");
        for (i, way) in one_or_more("Filter", "F").iter().enumerate() {
            let hint = match hints.get(i) {
                Some(Thing::Map(hint)) => hint.clone(),
                _ => Rc::new(Map::new()),
            };
            bytes = match way.name()? {
                "FlateDecode" | "Fl" => self.predicted(inflate(&bytes), &hint),
                "LZWDecode" | "LZW" => {
                    let early = self.get(&hint, "EarlyChange").number() != Some(0.0);
                    self.predicted(lzw(&bytes, early), &hint)
                }
                "ASCII85Decode" | "A85" => ascii85(&bytes),
                "ASCIIHexDecode" | "AHx" => Reader::new(&[b"<", &bytes[..]].concat(), 0).hex(),
                "RunLengthDecode" | "RL" => run_length(&bytes),
                _ => return None,
            };
        }
        Some(bytes)
    }

    /// Some data is saved as the difference with the row above it.
    fn predicted(&self, bytes: Vec<u8>, hint: &Map) -> Vec<u8> {
        let number =
            |key: &str, usual: usize| self.get(hint, key).number().map_or(usual, |n| n.max(0.0) as usize);
        let way = number("Predictor", 1);
        if way < 2 {
            return bytes;
        }
        let step = (number("Colors", 1) * number("BitsPerComponent", 8)).div_ceil(8).clamp(1, 64);
        let wide = (number("Columns", 1) * number("Colors", 1) * number("BitsPerComponent", 8))
            .div_ceil(8)
            .clamp(1, 1 << 24);
        let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
        if way == 2 {
            for row in bytes.chunks(wide) {
                let start = out.len();
                for (i, b) in row.iter().enumerate() {
                    let left = if i >= step { out[start + i - step] } else { 0 };
                    out.push(b.wrapping_add(left));
                }
            }
            return out;
        }
        let mut above = vec![0u8; wide];
        for row in bytes.chunks(wide + 1) {
            let mut now = vec![0u8; wide];
            for (i, b) in row[1..].iter().enumerate() {
                let left = if i >= step { now[i - step] } else { 0 };
                let (up, corner) = (above[i], if i >= step { above[i - step] } else { 0 });
                now[i] = b.wrapping_add(match row[0] {
                    1 => left,
                    2 => up,
                    3 => ((left as u16 + up as u16) / 2) as u8,
                    4 => {
                        let p = left as i32 + up as i32 - corner as i32;
                        let far = |n: u8| (p - n as i32).abs();
                        if far(left) <= far(up) && far(left) <= far(corner) {
                            left
                        } else if far(up) <= far(corner) {
                            up
                        } else {
                            corner
                        }
                    }
                    _ => 0,
                });
            }
            out.extend(&now[..row.len() - 1]);
            above = now;
        }
        out
    }

    /// Every page, in order. What a page doesn't say itself comes from the group that it's in.
    pub fn pages(&self) -> Vec<Rc<Map>> {
        let Some(root) = self.map(&self.about, "Root") else { return Vec::new() };
        let mut out = Vec::new();
        let mut seen = Vec::new();
        self.under(root.get("Pages").unwrap_or(&Thing::Nothing), &Map::new(), &mut out, &mut seen, 0);
        out
    }

    fn under(&self, thing: &Thing, from: &Map, out: &mut Vec<Rc<Map>>, seen: &mut Vec<u32>, deep: usize) {
        if let Thing::Part(n) = thing {
            if seen.contains(n) {
                return;
            }
            seen.push(*n);
        }
        let Thing::Map(node) = self.see(thing) else { return };
        let mut own = (*node).clone();
        for key in ["Resources", "MediaBox", "CropBox", "Rotate"] {
            if let (None, Some(value)) = (own.get(key), from.get(key)) {
                own.insert(key.into(), value.clone());
            }
        }
        match self.get(&node, "Kids") {
            Thing::List(kids) if deep < 50 => {
                kids.iter().for_each(|kid| self.under(kid, &own, out, seen, deep + 1))
            }
            _ => out.push(Rc::new(own)),
        }
    }
}

fn inflate(bytes: &[u8]) -> Vec<u8> {
    // The first two bytes say how it was packed. Some files leave them out.
    let wrapped =
        matches!(bytes, [a, b, ..] if a & 0xF == 8 && (*a as u16 * 256 + *b as u16).is_multiple_of(31));
    unpack(if wrapped { &bytes[2..] } else { bytes })
}

fn lzw(bytes: &[u8], early: bool) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    // Every entry is a piece of what was already written.
    let mut table: Vec<(usize, usize)> = Vec::new();
    let (mut bits, mut have, mut size) = (0u32, 0, 9);
    let mut last: Option<(usize, usize)> = None;
    for b in bytes {
        bits = bits << 8 | *b as u32;
        have += 8;
        if have < size {
            continue;
        }
        have -= size;
        let code = (bits >> have) as usize & ((1 << size) - 1);
        match code {
            256 => {
                table.clear();
                size = 9;
                last = None;
                continue;
            }
            257 => break,
            _ => {}
        }
        let start = out.len();
        if code < 256 {
            out.push(code as u8);
        } else if let Some((from, long)) = table.get(code - 258).copied() {
            out.extend_from_within(from..from + long);
        } else if let Some((from, long)) = last {
            out.extend_from_within(from..from + long);
            out.push(out[from]);
        } else {
            break;
        }
        if let Some((from, long)) = last {
            table.push((from, long + 1));
        }
        last = Some((start, out.len() - start));
        let next = table.len() + 258 + 1 + early as usize;
        size = match next {
            ..=512 => 9,
            513..=1024 => 10,
            1025..=2048 => 11,
            _ => 12,
        };
    }
    out
}

fn ascii85(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut group = Vec::new();
    let bytes = bytes.strip_prefix(b"<~").unwrap_or(bytes);
    for b in bytes {
        match b {
            b'z' if group.is_empty() => out.extend([0; 4]),
            b'!'..=b'u' => {
                group.push((b - b'!') as u32);
                if group.len() == 5 {
                    let n = group.iter().fold(0u32, |n, d| n.wrapping_mul(85).wrapping_add(*d));
                    out.extend(n.to_be_bytes());
                    group.clear();
                }
            }
            b'~' => break,
            _ => {}
        }
    }
    if group.len() > 1 {
        let long = group.len();
        group.resize(5, 84);
        let n = group.iter().fold(0u32, |n, d| n.wrapping_mul(85).wrapping_add(*d));
        out.extend(&n.to_be_bytes()[..long - 1]);
    }
    out
}

fn run_length(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(n) = bytes.get(at) {
        match n {
            0..=127 => {
                let end = (at + 2 + *n as usize).min(bytes.len());
                out.extend(&bytes[at + 1..end]);
                at = end;
            }
            128 => break,
            129.. => {
                let Some(b) = bytes.get(at + 1) else { break };
                out.extend(std::iter::repeat_n(*b, 257 - *n as usize));
                at += 2;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things() {
        let text = br"<</A 1 0 R/B[1 2 -3.5 (a\(b\)\101\n) <48 65 6C6>]/C#20D/E%note
 /F true>> 12 0 obj";
        let mut r = Reader::new(text, 0);
        let Some(Thing::Map(map)) = r.next() else { panic!() };
        assert!(matches!(map["A"], Thing::Part(1)));
        let Thing::List(list) = &map["B"] else { panic!() };
        assert_eq!(list[2].number(), Some(-3.5));
        assert!(matches!(&list[3], Thing::Text(t) if t == b"a(b)A\n"));
        assert!(matches!(&list[4], Thing::Text(t) if t == b"Hel`"));
        assert_eq!(map["C D"].name(), Some("E"));
        assert!(matches!(map["F"], Thing::Switch));
        assert_eq!(r.next().unwrap().number(), Some(12.0));
        // Never stops for good, whatever is in there.
        let mut r = Reader::new(b") > ] } \xFF <", 0);
        while r.next().is_some() {}
    }

    #[test]
    fn packing() {
        assert_eq!(ascii85(b"87cURD]i,\"Ebo80~>"), b"Hello World!");
        assert_eq!(run_length(&[2, b'a', b'b', b'c', 254, b'x', 128]), b"abcxxx");
        // The example from the PDF book.
        assert_eq!(
            lzw(&[0x80, 0x0B, 0x60, 0x50, 0x22, 0x0C, 0x0C, 0x85, 0x01], true),
            [45, 45, 45, 45, 45, 65, 45, 45, 45, 66]
        );
    }
}
