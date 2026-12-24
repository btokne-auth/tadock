//! Turns the numbers in a PDF back into letters. A PDF only says which drawing goes where, and every
//! font has its own way of counting them.

use super::font::Font;
use super::pdf_file::{Map, Pdf, Reader, Thing};
use super::pdf_names::{HELVETICA, HELVETICA_BOLD, MAC, STANDARD, SYMBOL, TIMES, TIMES_BOLD, letter};
use super::xml::western;
use std::collections::HashMap;

#[derive(Default)]
pub struct Letters {
    /// Two bytes for every letter instead of one.
    pub wide: bool,
    /// The letters that the PDF itself gives for each number.
    names: HashMap<u32, String>,
    /// What the numbers mean when nothing better is known.
    usual: HashMap<u32, String>,
    /// The number is already the letter.
    direct: bool,
    /// The numbers in this font are not the ones of its drawings.
    drawing: Option<Table>,
    widths: HashMap<u32, f32>,
    width: f32,
    /// Letters drawn by the PDF itself count in their own way.
    pub scale: f32,
    pub bold: bool,
    pub italic: bool,
    pub mono: bool,
}

/// One letter: its number, what it means, and how wide it is.
pub struct Sign {
    pub code: u32,
    pub text: Option<String>,
    pub wide: f32,
}

impl Letters {
    pub fn read(pdf: &Pdf, font: &Map) -> Letters {
        let kind = pdf.get(font, "Subtype");
        let kind = kind.name().unwrap_or("");
        let name = |map: &Map| pdf.get(map, "BaseFont").name().unwrap_or("").to_string();
        let inside = pdf.list(font, "DescendantFonts");
        let inside = match inside.first() {
            Some(Thing::Map(map)) => Some(map.clone()),
            _ => None,
        };
        let main = inside.as_deref().unwrap_or(font);
        let look = pdf.map(main, "FontDescriptor");
        let mut out = Letters { wide: kind == "Type0", width: 1000.0, scale: 0.001, ..Letters::default() };

        let low = name(font).to_lowercase();
        let heavy = look.as_ref().and_then(|l| pdf.get(l, "FontWeight").number()).unwrap_or(0.0);
        out.bold = ["bold", "black", "heavy", "cmbx"].iter().any(|w| low.contains(w)) || heavy >= 600.0;
        let tilt = look.as_ref().and_then(|l| pdf.get(l, "ItalicAngle").number()).unwrap_or(0.0);
        out.italic =
            ["italic", "oblique", "cmti"].iter().any(|w| low.contains(w)) || tilt != 0.0 && tilt.abs() < 45.0;
        out.mono =
            ["mono", "courier", "consolas", "cascadia", "cmtt", "menlo"].iter().any(|w| low.contains(w));

        if let Some(bytes) = pdf.bytes(&pdf.get(font, "ToUnicode")) {
            let table = Table::read(&bytes);
            // Some files say "nothing" for a letter that they do know.
            out.names =
                table.letters.into_iter().filter(|(_, text)| !text.is_empty() && text != "\0").collect();
        }
        if out.wide {
            out.read_wide(pdf, font, main, look.as_deref());
        } else {
            out.read_simple(pdf, font, kind, &low, look.as_deref());
        }
        out.mono |= out.same_width();
        out
    }

    /// Is an "i" as wide as an "m"? Digits alone say nothing, because they are in most fonts.
    fn same_width(&self) -> bool {
        let of = |some: &str| -> Vec<f32> {
            let all = self.names.iter().chain(&self.usual);
            let these = all.filter(|(_, text)| text.chars().count() == 1 && some.contains(text.as_str()));
            these.filter_map(|(n, _)| self.widths.get(n)).copied().filter(|w| *w > 0.0).collect()
        };
        let (thin, thick) = (of("iljtfr.,:;'|!()"), of("mwMWNOQDHGU@%&"));
        let first = thin.first().copied().unwrap_or(0.0);
        !thick.is_empty() && thin.len() > 1 && thin.iter().chain(&thick).all(|w| (w - first).abs() < 2.0)
    }

    fn read_wide(&mut self, pdf: &Pdf, font: &Map, main: &Map, look: Option<&Map>) {
        self.width = pdf.get(main, "DW").number().unwrap_or(1000.0) as f32;
        let list = pdf.list(main, "W");
        let mut at = 0;
        while let Some(first) = list.get(at).and_then(Thing::number) {
            match (list.get(at + 1), list.get(at + 2)) {
                (Some(Thing::List(some)), _) => {
                    for (i, w) in some.iter().enumerate() {
                        if let Some(w) = pdf.see(w).number() {
                            self.widths.insert(first as u32 + i as u32, w as f32);
                        }
                    }
                    at += 2;
                }
                (Some(Thing::Number(last)), Some(Thing::Number(w))) => {
                    for n in first as u32..=(*last as u32).min(first as u32 + 0xFFFF) {
                        self.widths.insert(n, *w as f32);
                    }
                    at += 3;
                }
                _ => break,
            }
        }
        match pdf.get(font, "Encoding") {
            Thing::Name(name) => self.direct = name.contains("UCS2") || name.contains("UTF16"),
            stream @ Thing::Stream(..) => self.drawing = pdf.bytes(&stream).map(|bytes| Table::read(&bytes)),
            _ => {}
        }
        // Without any letters, the font inside the file may still know them.
        if self.names.is_empty()
            && !self.direct
            && let Some(bytes) = look.and_then(|l| pdf.bytes(&pdf.get(l, "FontFile2")))
            && let Some(font) = Font::open(bytes)
        {
            let map = pdf.bytes(&pdf.get(main, "CIDToGIDMap")).unwrap_or_default();
            let names = font.names();
            if map.is_empty() {
                self.usual = names.into_iter().map(|(n, c)| (n as u32, c.into())).collect();
            } else {
                for (n, pair) in map.chunks_exact(2).enumerate() {
                    if let Some(c) = names.get(&u16::from_be_bytes([pair[0], pair[1]])) {
                        self.usual.insert(n as u32, (*c).into());
                    }
                }
            }
        }
    }

    fn read_simple(&mut self, pdf: &Pdf, font: &Map, kind: &str, name: &str, look: Option<&Map>) {
        let has = |word: &str| name.contains(word);
        // Fonts that every program had to know, so older files don't say how wide they are.
        let old = match () {
            _ if self.mono => None,
            _ if (has("times") || has("serif")) && self.bold => Some(&TIMES_BOLD),
            _ if has("times") || has("serif") => Some(&TIMES),
            _ if self.bold => Some(&HELVETICA_BOLD),
            _ => Some(&HELVETICA),
        };
        let first = pdf.get(font, "FirstChar").number().unwrap_or(0.0) as u32;
        let widths = pdf.numbers(font, "Widths");
        self.width = look.and_then(|l| pdf.get(l, "MissingWidth").number()).unwrap_or(0.0) as f32;
        if widths.is_empty() {
            self.width = 556.0;
            for n in 0..95 {
                self.widths.insert(32 + n, old.map_or(600.0, |all| all[n as usize] as f32));
            }
        }
        for (i, w) in widths.iter().enumerate() {
            self.widths.insert(first + i as u32, *w as f32);
        }
        if kind == "Type3" {
            let matrix = pdf.numbers(font, "FontMatrix");
            self.scale = matrix.first().map_or(0.001, |n| n.abs() as f32);
        }

        let encoding = pdf.get(font, "Encoding");
        let (base, changes) = match &encoding {
            Thing::Name(name) => (Some(name.clone()), Vec::new()),
            Thing::Map(map) => {
                (pdf.get(map, "BaseEncoding").name().map(str::to_string), pdf.list(map, "Differences"))
            }
            _ => (None, Vec::new()),
        };
        let signs = matches!(look.and_then(|l| pdf.get(l, "Flags").number()), Some(n) if n as u32 & 4 != 0);
        let mut put = |n: u32, c: char| {
            if c != '\0' && !c.is_control() {
                self.usual.insert(n, c.into());
            }
        };
        match base.as_deref() {
            Some("MacRomanEncoding") => {
                (32..127).for_each(|n| put(n, n as u8 as char));
                MAC.chars().enumerate().for_each(|(i, c)| put(128 + i as u32, c));
            }
            // Numbers that aren't used are dots.
            Some("WinAnsiEncoding") => (32..=255).for_each(|n| {
                let c = western(n as u8);
                put(n, if c.is_control() { '•' } else { c });
            }),
            _ if has("symbol") && !has("segoe") => {
                SYMBOL.chars().enumerate().for_each(|(i, c)| put(32 + i as u32, c))
            }
            _ if kind == "TrueType" && !signs => (32..=255).for_each(|n| put(n, western(n as u8))),
            _ => STANDARD.chars().enumerate().for_each(|(i, c)| put(32 + i as u32, c)),
        }
        if base.is_none() {
            // The font itself says how it counts.
            let file = |key: &str| look.and_then(|l| pdf.bytes(&pdf.get(l, key)));
            if let Some(bytes) = file("FontFile") {
                self.usual.extend(built_in(&bytes));
            }
            if signs && let Some(font) = file("FontFile2").and_then(Font::open) {
                let names: HashMap<u32, String> = font
                    .glyphs()
                    .keys()
                    .map(|c| *c as u32)
                    .filter(|c| (0xF000..0xF100).contains(c))
                    .map(|c| (c - 0xF000, char::from_u32(c).map(String::from).unwrap_or_default()))
                    .collect();
                // Only a font with signs has those. The others are fine as they are.
                if has("wingding") || has("webding") {
                    self.usual = names;
                }
            }
        }
        let mut n = 0;
        for change in &changes {
            match change {
                Thing::Number(start) => n = *start as u32,
                Thing::Name(name) => {
                    match letter(name) {
                        Some(text) => {
                            self.usual.insert(n, text);
                        }
                        // A name like "g12" says nothing, so the letter from before would be wrong.
                        None => {
                            self.usual.remove(&n);
                        }
                    }
                    n += 1;
                }
                _ => {}
            }
        }
    }

    /// The letters in a piece of text.
    pub fn signs(&self, bytes: &[u8]) -> Vec<Sign> {
        let mut out = Vec::new();
        let mut at = 0;
        while at < bytes.len() {
            let long = match &self.drawing {
                Some(table) => table.long(&bytes[at..]),
                None if self.wide => 2,
                None => 1,
            };
            let part = &bytes[at..(at + long).min(bytes.len())];
            let code = part.iter().fold(0u32, |n, b| n << 8 | *b as u32);
            at += long;
            let drawing =
                self.drawing.as_ref().map_or(code, |table| table.numbers.get(&code).copied().unwrap_or(code));
            let direct = || self.direct.then(|| char::from_u32(code).map(String::from)).flatten();
            let text =
                self.names.get(&code).cloned().or_else(direct).or_else(|| self.usual.get(&drawing).cloned());
            out.push(Sign { code, text, wide: self.widths.get(&drawing).copied().unwrap_or(self.width) });
        }
        out
    }
}

/// Older fonts have their list of letters in plain text at the start: "dup 65 /A put".
fn built_in(bytes: &[u8]) -> HashMap<u32, String> {
    let mut out = HashMap::new();
    let end = bytes.windows(5).position(|w| w == b"eexec").unwrap_or(bytes.len().min(20_000));
    let mut r = Reader::new(&bytes[..end], 0);
    while let Some(thing) = r.next() {
        if matches!(&thing, Thing::Word(word) if word == "dup")
            && let (Some(Thing::Number(n)), Some(Thing::Name(name))) = (r.next(), r.next())
            && let Some(text) = letter(&name)
        {
            out.insert(n as u32, text);
        }
    }
    out
}

/// A list of numbers with their letters, or with other numbers.
#[derive(Default)]
struct Table {
    letters: HashMap<u32, String>,
    numbers: HashMap<u32, u32>,
    /// How long a number is, by where it starts and ends.
    spaces: Vec<(Vec<u8>, Vec<u8>)>,
}

impl Table {
    fn read(bytes: &[u8]) -> Table {
        let mut out = Table::default();
        let mut r = Reader::new(bytes, 0);
        let mut row: Vec<Thing> = Vec::new();
        let code = |thing: &Thing| match thing {
            Thing::Text(bytes) => Some(bytes.iter().fold(0u32, |n, b| n << 8 | *b as u32)),
            _ => None,
        };
        let text = |thing: &Thing| match thing {
            Thing::Text(bytes) if bytes.len() == 1 => Some(vec![bytes[0] as u16]),
            Thing::Text(bytes) => {
                Some(bytes.chunks_exact(2).map(|b| u16::from_be_bytes([b[0], b[1]])).collect())
            }
            _ => None,
        };
        while let Some(thing) = r.next() {
            let Thing::Word(word) = &thing else {
                row.push(thing);
                continue;
            };
            match word.as_str() {
                "endcodespacerange" => {
                    for pair in row.chunks_exact(2) {
                        if let [Thing::Text(from), Thing::Text(to)] = pair {
                            out.spaces.push((from.clone(), to.clone()));
                        }
                    }
                }
                "endbfchar" => {
                    for pair in row.chunks_exact(2) {
                        if let (Some(n), Some(text)) = (code(&pair[0]), text(&pair[1])) {
                            out.letters.insert(n, String::from_utf16_lossy(&text));
                        }
                    }
                }
                "endbfrange" => {
                    for three in row.chunks_exact(3) {
                        let (Some(from), Some(to)) = (code(&three[0]), code(&three[1])) else { continue };
                        let to = to.min(from.saturating_add(0xFFFF));
                        match &three[2] {
                            Thing::List(list) => {
                                for (n, one) in (from..=to).zip(list.iter()) {
                                    if let Some(text) = text(one) {
                                        out.letters.insert(n, String::from_utf16_lossy(&text));
                                    }
                                }
                            }
                            first => {
                                let Some(mut text) = text(first) else { continue };
                                for n in from..=to {
                                    out.letters.insert(n, String::from_utf16_lossy(&text));
                                    if let Some(last) = text.last_mut() {
                                        *last = last.wrapping_add(1);
                                    }
                                }
                            }
                        }
                    }
                }
                "endcidchar" => {
                    for pair in row.chunks_exact(2) {
                        if let (Some(n), Some(to)) = (code(&pair[0]), pair[1].number()) {
                            out.numbers.insert(n, to as u32);
                        }
                    }
                }
                "endcidrange" => {
                    for three in row.chunks_exact(3) {
                        let (Some(from), Some(to), Some(first)) =
                            (code(&three[0]), code(&three[1]), three[2].number())
                        else {
                            continue;
                        };
                        for n in from..=to.min(from.saturating_add(0xFFFF)) {
                            out.numbers.insert(n, first as u32 + n - from);
                        }
                    }
                }
                _ => {}
            }
            row.clear();
        }
        out
    }

    /// How many bytes the next number has.
    fn long(&self, bytes: &[u8]) -> usize {
        let fits = |(from, to): &&(Vec<u8>, Vec<u8>)| {
            bytes.len() >= from.len()
                && from.iter().zip(to).zip(bytes).all(|((from, to), b)| (from..=to).contains(&b))
        };
        self.spaces.iter().find(fits).or(self.spaces.first()).map_or(2, |(from, _)| from.len().max(1))
    }
}

/// Letters that are drawn as one, like "ﬁ", and signs from fonts that only have signs.
pub fn simple(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            'ﬀ' => out.push_str("ff"),
            'ﬁ' => out.push_str("fi"),
            'ﬂ' => out.push_str("fl"),
            'ﬃ' => out.push_str("ffi"),
            'ﬄ' => out.push_str("ffl"),
            'ﬅ' | 'ﬆ' => out.push_str("st"),
            '\u{F0B7}' | '\u{F09F}' | '\u{F06C}' | '\u{F0A8}' | '\u{F076}' | '\u{F0D8}' | '\u{F0B2}' => {
                out.push('•')
            }
            '\u{F0A7}' | '\u{F06E}' => out.push('▪'),
            '\u{F0FC}' | '\u{F0FE}' => out.push('✓'),
            '\u{F0E0}' => out.push('→'),
            '\u{F06F}' | '\u{F071}' => out.push('☐'),
            '\u{F020}' | '\u{A0}' | '\u{2002}'..='\u{200A}' => out.push(' '),
            '\u{F021}'..='\u{F07E}' => out.extend(char::from_u32(c as u32 - 0xF000)),
            '\u{200B}'..='\u{200F}' | '\u{FEFF}' | '\0' => {}
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables() {
        let text = b"1 begincodespacerange <00> <7F> <8000> <FFFF> endcodespacerange
            2 beginbfchar <01> <0041> <8001> <D83DDE00> endbfchar
            2 beginbfrange <02> <04> <0061> <05><06>[<00660069> <00F1>] endbfrange";
        let table = Table::read(text);
        assert_eq!(table.letters[&1], "A");
        assert_eq!(table.letters[&0x8001], "😀");
        assert_eq!(table.letters[&4], "c");
        assert_eq!((table.letters[&5].as_str(), table.letters[&6].as_str()), ("fi", "ñ"));
        assert_eq!((table.long(b"\x01"), table.long(b"\x80\x01")), (1, 2));
        assert_eq!(simple("e\u{FB03}cient\u{F0B7}"), "efficient•");
        assert_eq!(
            built_in(b"/Encoding 256 array\ndup 11 /ff put\ndup 65 /A put\nreadonly def eexec dup 1 /x put")
                [&11],
            "ff"
        );
    }
}
