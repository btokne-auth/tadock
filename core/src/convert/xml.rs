//! Reads XML, the kind of text that Word and Excel save everything in.
//!
//! The part in front of a name, like the "w:" in "w:p", is left out. Programs write it differently.

use std::borrow::Cow;

pub enum Bit<'a> {
    Open(Tag<'a>),
    Close(&'a str),
    Text(Cow<'a, str>),
}

#[derive(Clone, Copy, Default)]
pub struct Tag<'a> {
    pub name: &'a str,
    about: &'a str,
}

fn short(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

impl<'a> Tag<'a> {
    /// What it says about itself, like the "a" in `<t name="a">`.
    pub fn get(&self, name: &str) -> Option<Cow<'a, str>> {
        let mut rest = self.about;
        loop {
            let (key, more) = rest.split_once('=')?;
            let more = more.trim_start();
            let quote = more.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            let (value, after) = more[1..].split_once(quote)?;
            if short(key.trim()) == name {
                return Some(plain(value));
            }
            rest = after;
        }
    }

    pub fn number(&self, name: &str) -> Option<i64> {
        self.get(name)?.trim().parse::<f64>().ok().map(|n| n as i64)
    }
}

/// Reads from the start to the end, one bit at a time.
pub struct Xml<'a> {
    rest: &'a str,
    /// `<a/>` opens and closes at once.
    close: Option<&'a str>,
}

impl<'a> Xml<'a> {
    pub fn new(text: &'a str) -> Xml<'a> {
        Xml { rest: text, close: None }
    }

    /// Everything up to the end of this one, which was just opened.
    pub fn leave_out(&mut self) {
        let mut deep = 1;
        while deep > 0 {
            match self.next() {
                Some(Bit::Open(_)) => deep += 1,
                Some(Bit::Close(_)) => deep -= 1,
                Some(_) => {}
                None => return,
            }
        }
    }
}

impl<'a> Iterator for Xml<'a> {
    type Item = Bit<'a>;

    fn next(&mut self) -> Option<Bit<'a>> {
        if let Some(name) = self.close.take() {
            return Some(Bit::Close(name));
        }
        loop {
            let at = self.rest.find('<').unwrap_or(self.rest.len());
            if at > 0 {
                let (text, rest) = self.rest.split_at(at);
                self.rest = rest;
                return Some(Bit::Text(plain(text)));
            }
            let past =
                |end: &str| self.rest.find(end).map(|at| (&self.rest[..at], &self.rest[at + end.len()..]));
            if self.rest.is_empty() {
                return None;
            } else if self.rest.starts_with("<!--") {
                self.rest = past("-->")?.1;
            } else if self.rest.starts_with("<![CDATA[") {
                let (text, rest) = past("]]>")?;
                self.rest = rest;
                return Some(Bit::Text(text[9..].into()));
            } else if self.rest.starts_with("<?") || self.rest.starts_with("<!") {
                self.rest = past(">")?.1;
            } else if self.rest.starts_with("</") {
                let (name, rest) = past(">")?;
                self.rest = rest;
                return Some(Bit::Close(short(name[2..].trim_end())));
            } else {
                // A ">" inside quotes doesn't end it.
                let mut quote = None;
                let end = self.rest.bytes().position(|b| match quote {
                    Some(q) => {
                        if b == q {
                            quote = None;
                        }
                        false
                    }
                    None => {
                        if matches!(b, b'"' | b'\'') {
                            quote = Some(b);
                        }
                        b == b'>'
                    }
                })?;
                let inside = &self.rest[1..end];
                self.rest = &self.rest[end + 1..];
                let whole = inside.strip_suffix('/');
                let inside = whole.unwrap_or(inside);
                let (name, about) =
                    inside.split_once(|c: char| c.is_ascii_whitespace()).unwrap_or((inside, ""));
                let name = short(name);
                self.close = whole.map(|_| name);
                return Some(Bit::Open(Tag { name, about }));
            }
        }
    }
}

/// Turns "&amp;" back into "&", and so on.
fn plain(text: &str) -> Cow<'_, str> {
    if !text.contains('&') {
        return text.into();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.bytes().take(12).position(|b| b == b';');
        let letter = end.and_then(|end| {
            let name = &rest[1..end];
            let number = |digits, base| char::from_u32(u32::from_str_radix(digits, base).ok()?);
            match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => match name.strip_prefix("#x") {
                    Some(digits) => number(digits, 16),
                    None => number(name.strip_prefix('#')?, 10),
                },
            }
        });
        match (letter, end) {
            (Some(letter), Some(end)) => {
                out.push(letter);
                rest = &rest[end + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out.into()
}

/// The other way around, and without the letters that XML doesn't allow.
pub fn safe(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' | '\r' => out.push(c),
            '\0'..'\x20' | '\u{FFFE}' | '\u{FFFF}' => {}
            _ => out.push(c),
        }
    }
    out
}

/// A part with everything inside it.
#[derive(Default)]
pub struct Node<'a> {
    pub tag: Tag<'a>,
    /// Only for text.
    pub text: Cow<'a, str>,
    pub inside: Vec<Node<'a>>,
}

impl<'a> Node<'a> {
    /// The whole file. Parts that aren't closed end where the file ends.
    pub fn read(text: &'a str) -> Node<'a> {
        let mut open = vec![Node::default()];
        for bit in Xml::new(text) {
            match bit {
                Bit::Open(tag) => open.push(Node { tag, ..Node::default() }),
                Bit::Text(text) => open.last_mut().unwrap().inside.push(Node { text, ..Node::default() }),
                Bit::Close(_) => {
                    if open.len() > 1 {
                        let done = open.pop().unwrap();
                        open.last_mut().unwrap().inside.push(done);
                    }
                }
            }
        }
        while open.len() > 1 {
            let done = open.pop().unwrap();
            open.last_mut().unwrap().inside.push(done);
        }
        open.pop().unwrap()
    }

    pub fn name(&self) -> &'a str {
        self.tag.name
    }

    /// The first one with that name, right inside this one.
    pub fn child(&self, name: &str) -> Option<&Node<'a>> {
        self.inside.iter().find(|n| n.name() == name)
    }

    pub fn all<'s>(&'s self, name: &'s str) -> impl Iterator<Item = &'s Node<'a>> {
        self.inside.iter().filter(move |n| n.name() == name)
    }

    /// The first one with that name, however deep it is.
    pub fn find(&self, name: &str) -> Option<&Node<'a>> {
        self.inside.iter().find_map(|n| if n.name() == name { Some(n) } else { n.find(name) })
    }

    pub fn get(&self, name: &str) -> Option<Cow<'a, str>> {
        self.tag.get(name)
    }

    /// `<x><name val="this"/></x>`
    pub fn value(&self, name: &str) -> Option<Cow<'a, str>> {
        self.child(name)?.get("val")
    }

    /// Something that is on or off. It's on if it's there and doesn't say otherwise.
    pub fn on(&self, name: &str) -> Option<bool> {
        let node = self.child(name)?;
        Some(!matches!(node.get("val").as_deref(), Some("0" | "false" | "off" | "none")))
    }
}

/// Text in a file. Most are UTF-8, some old ones aren't.
pub fn text_of(bytes: &[u8]) -> String {
    let wide = |pair: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes[2..].chunks_exact(2).map(|b| pair([b[0], b[1]])).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        [0xFF, 0xFE, ..] => wide(u16::from_le_bytes),
        [0xFE, 0xFF, ..] => wide(u16::from_be_bytes),
        _ => match std::str::from_utf8(bytes) {
            Ok(text) => text.into(),
            // An old Windows text file: one byte for every letter.
            Err(_) => bytes.iter().map(|b| western(*b)).collect(),
        },
    }
}

/// The letters of old Windows files (code page 1252). PDF files use them too.
pub fn western(byte: u8) -> char {
    const ODD: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž', '\u{8F}',
        '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}', 'ž', 'Ÿ',
    ];
    match byte {
        0x80..=0x9F => ODD[byte as usize - 0x80],
        _ => byte as char,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads() {
        let text = r#"<?xml version="1.0"?><!-- hi --><w:a w:x="1 &lt; 2" y='>'><b/>x &amp; &#241;&#x20B1; &no; <![CDATA[<c>]]></w:a>"#;
        let all = Node::read(text);
        let a = all.child("a").unwrap();
        assert_eq!(a.get("x").unwrap(), "1 < 2");
        assert_eq!(a.get("y").unwrap(), ">");
        assert!(a.get("z").is_none());
        assert_eq!(a.inside.iter().map(|n| n.text.as_ref()).collect::<String>(), "x & ñ₱ &no; <c>");
        assert_eq!(a.on("b"), Some(true));
        assert_eq!(safe("a<b> & \"c\"\u{1}"), "a&lt;b&gt; &amp; &quot;c&quot;");
        // Half a file doesn't stop it.
        assert!(Node::read("<a><b>text").child("a").unwrap().child("b").is_some());
        assert!(Node::read("<a b=").inside.is_empty());
    }

    #[test]
    fn old_text() {
        assert_eq!(text_of(b"Se\xF1or \x93ok\x94 \x80"), "Señor “ok” €");
        assert_eq!(text_of(&[0xFF, 0xFE, 0x41, 0, 0xF1, 0]), "Añ");
        assert_eq!(text_of("\u{FEFF}₱5".as_bytes()), "₱5");
    }
}
