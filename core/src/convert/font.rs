//! Reads fonts: which letters they have and how wide those are. Also makes a small font with only the
//! letters that a PDF needs.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

pub struct Font<'a> {
    bytes: Cow<'a, [u8]>,
    tables: HashMap<[u8; 4], Range<usize>>,
    /// How many steps the height of a letter is divided into.
    units: f32,
    /// How many glyphs have a width of their own. The rest is as wide as the last one.
    widths: usize,
    /// Where the list of letters starts.
    letters: Option<usize>,
}

fn u16_at(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?) as usize)
}

fn i16_at(bytes: &[u8], at: usize) -> Option<i32> {
    u16_at(bytes, at).map(|n| n as u16 as i16 as i32)
}

fn u32_at(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize)
}

impl<'a> Font<'a> {
    /// A file can have more than one font. This takes the first.
    pub fn open(bytes: impl Into<Cow<'a, [u8]>>) -> Option<Font<'a>> {
        let bytes = bytes.into();
        let start = if bytes.starts_with(b"ttcf") { u32_at(&bytes, 12)? } else { 0 };
        let mut tables = HashMap::new();
        for i in 0..u16_at(&bytes, start + 4)? {
            let at = start + 12 + i * 16;
            let name: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
            let (from, long) = (u32_at(&bytes, at + 8)?, u32_at(&bytes, at + 12)?);
            if from < bytes.len() {
                tables.insert(name, from..from.saturating_add(long).min(bytes.len()));
            }
        }
        let mut font = Font { bytes, tables, units: 1.0, widths: 0, letters: None };
        font.units = u16_at(font.table(b"head")?, 18)?.max(1) as f32;
        font.widths = font.table(b"hhea").and_then(|t| u16_at(t, 34)).unwrap_or(0);
        font.letters = font.list();
        Some(font)
    }

    fn table(&self, name: &[u8; 4]) -> Option<&[u8]> {
        self.bytes.get(self.tables.get(name)?.clone())
    }

    /// The best list of letters: all of Unicode, or the first part of it.
    fn list(&self) -> Option<usize> {
        let (map, start) = (self.table(b"cmap")?, self.tables.get(b"cmap")?.start);
        let mut best = (0, None);
        for i in 0..u16_at(map, 2)? {
            let (who, how, at) = (u16_at(map, 4 + i * 8)?, u16_at(map, 6 + i * 8)?, u32_at(map, 8 + i * 8)?);
            let good = match (who, how) {
                (3, 10) | (0, 4 | 6) => 4,
                (3, 1) | (0, 0..=3) => 3,
                (3, 0) => 2, // signs
                (1, 0) => 1,
                _ => 0,
            };
            if good > best.0 && at < map.len() {
                best = (good, Some(start + at));
            }
        }
        best.1
    }

    /// Every letter in the list, with its glyph.
    fn each(&self, mut found: impl FnMut(u32, u16)) -> Option<()> {
        let list = self.bytes.get(self.letters?..)?;
        match u16_at(list, 0)? {
            0 => (0..256).for_each(|c| {
                if let Some(glyph) = list.get(6 + c) {
                    found(c as u32, *glyph as u16);
                }
            }),
            4 => {
                let parts = u16_at(list, 6)? / 2;
                for i in 0..parts {
                    let at = |column: usize| 14 + column * parts * 2 + i * 2 + if column > 0 { 2 } else { 0 };
                    let (last, first) = (u16_at(list, at(0))?, u16_at(list, at(1))?);
                    let (move_by, jump) = (u16_at(list, at(2))?, u16_at(list, at(3))?);
                    for c in first..=last.min(0xFFFE) {
                        let glyph = if jump == 0 {
                            (c + move_by) & 0xFFFF
                        } else {
                            match u16_at(list, at(3) + jump + (c - first) * 2) {
                                Some(0) | None => 0,
                                Some(glyph) => (glyph + move_by) & 0xFFFF,
                            }
                        };
                        if glyph != 0 {
                            found(c as u32, glyph as u16);
                        }
                    }
                }
            }
            6 => {
                let first = u16_at(list, 6)?;
                for i in 0..u16_at(list, 8)? {
                    found((first + i) as u32, u16_at(list, 10 + i * 2)? as u16);
                }
            }
            12 => {
                for i in 0..u32_at(list, 12)?.min(100_000) {
                    let at = 16 + i * 12;
                    let (first, last, glyph) =
                        (u32_at(list, at)?, u32_at(list, at + 4)?, u32_at(list, at + 8)?);
                    for c in first..=last.min(first + 0xFFFF) {
                        found(c as u32, (glyph + c - first) as u16);
                    }
                }
            }
            _ => {}
        }
        Some(())
    }

    /// The glyph of every letter. A glyph is the drawing of a letter, and its number in the font.
    pub fn glyphs(&self) -> HashMap<char, u16> {
        let mut out = HashMap::new();
        self.each(|c, glyph| {
            if let Some(c) = char::from_u32(c).filter(|_| glyph != 0) {
                out.insert(c, glyph);
            }
        });
        out
    }

    /// The other way around, for a PDF that only says which drawings it uses.
    pub fn names(&self) -> HashMap<u16, char> {
        let mut out: HashMap<u16, char> = HashMap::new();
        self.each(|c, glyph| {
            // Fonts with signs keep their letters far away from the normal ones.
            let c = if (0xF000..0xF100).contains(&c) { c - 0xF000 } else { c };
            if let Some(c) = char::from_u32(c).filter(|c| glyph != 0 && !c.is_control()) {
                let first = out.entry(glyph).or_insert(c);
                // One drawing can be for more than one letter. The simple one is usually meant.
                if c < *first {
                    *first = c;
                }
            }
        });
        out
    }

    /// How wide it is, in thousandths of the font's size.
    pub fn width(&self, glyph: u16) -> f32 {
        let at = (glyph as usize).min(self.widths.saturating_sub(1)) * 4;
        let width = self.table(b"hmtx").and_then(|t| u16_at(t, at)).unwrap_or(0);
        width as f32 * 1000.0 / self.units
    }

    /// The highest and the lowest point of the letters, in thousandths of the font's size.
    pub fn reach(&self) -> (f32, f32) {
        let at = |i| self.table(b"hhea").and_then(|t| i16_at(t, i)).unwrap_or(0) as f32 * 1000.0 / self.units;
        (at(4), at(6))
    }

    /// Everything stays inside of this: left, bottom, right and top.
    pub fn bounds(&self) -> [f32; 4] {
        [36, 38, 40, 42]
            .map(|i| self.table(b"head").and_then(|t| i16_at(t, i)).unwrap_or(0) as f32 * 1000.0 / self.units)
    }

    /// The drawing itself, as it is in the file.
    fn drawing(&self, glyph: u16) -> Option<&[u8]> {
        let (places, all) = (self.table(b"loca")?, self.table(b"glyf")?);
        let long = u16_at(self.table(b"head")?, 50)? == 1;
        let at = |i: usize| if long { u32_at(places, i * 4) } else { u16_at(places, i * 2).map(|n| n * 2) };
        let (from, to) = (at(glyph as usize)?, at(glyph as usize + 1)?);
        all.get(from..to)
    }

    /// Where a drawing names the other drawings that it's made of, like "n" and "~" in "ñ".
    fn parts(drawing: &[u8]) -> Vec<usize> {
        let mut out = Vec::new();
        if i16_at(drawing, 0).unwrap_or(0) >= 0 {
            return out;
        }
        let mut at = 10;
        while let Some(how) = u16_at(drawing, at) {
            out.push(at + 2);
            at += if how & 1 != 0 { 8 } else { 6 };
            at += match how {
                _ if how & 0x08 != 0 => 2,
                _ if how & 0x40 != 0 => 4,
                _ if how & 0x80 != 0 => 8,
                _ => 0,
            };
            if how & 0x20 == 0 {
                break;
            }
        }
        out
    }

    /// Can this font be put into a PDF like this? Some have their drawings in another way.
    pub fn has_drawings(&self) -> bool {
        [b"glyf", b"loca", b"hhea", b"hmtx", b"maxp"].iter().all(|name| self.tables.contains_key(*name))
    }

    /// A font with only these glyphs. Every glyph gets a new number, and `used` says which one.
    /// Number 0 is the empty box for letters that aren't there.
    pub fn only(&self, used: &mut BTreeMap<u16, u16>) -> Option<Vec<u8>> {
        let mut order = vec![0u16; used.len() + 1];
        for (old, new) in used.iter() {
            *order.get_mut(*new as usize)? = *old;
        }
        let (mut places, mut drawings, mut widths) = (Vec::new(), Vec::new(), Vec::new());
        let mut i = 0;
        while i < order.len() {
            let old = order[i];
            let mut drawing = self.drawing(old).unwrap_or(&[]).to_vec();
            for at in Self::parts(&drawing) {
                let part = u16_at(&drawing, at)? as u16;
                let new = if part == 0 {
                    0
                } else {
                    *used.entry(part).or_insert_with(|| {
                        order.push(part);
                        order.len() as u16 - 1
                    })
                };
                drawing[at..at + 2].copy_from_slice(&new.to_be_bytes());
            }
            places.extend((drawings.len() as u32).to_be_bytes());
            drawings.extend(drawing);
            while drawings.len() % 4 != 0 {
                drawings.push(0);
            }
            let from = (old as usize).min(self.widths.saturating_sub(1)) * 4;
            let table = self.table(b"hmtx")?;
            widths.extend(table.get(from..from + 2)?);
            // The room on the left. Glyphs without a width of their own have it in another place.
            let beside = match (old as usize).checked_sub(self.widths) {
                Some(more) => self.widths * 4 + more * 2,
                None => from + 2,
            };
            widths.extend(table.get(beside..beside + 2).unwrap_or(&[0, 0]));
            i += 1;
        }
        places.extend((drawings.len() as u32).to_be_bytes());
        let count = (order.len() as u16).to_be_bytes();

        let copy = |name: &[u8; 4]| self.table(name).map(|t| t.to_vec());
        let (mut head, mut hhea, mut maxp) = (copy(b"head")?, copy(b"hhea")?, copy(b"maxp")?);
        head.get_mut(8..12)?.fill(0);
        head.get_mut(50..52)?.copy_from_slice(&[0, 1]);
        hhea.get_mut(34..36)?.copy_from_slice(&count);
        maxp.get_mut(4..6)?.copy_from_slice(&count);
        let mut tables = vec![(b"glyf", drawings), (b"head", head), (b"hhea", hhea), (b"hmtx", widths)];
        tables.extend([(b"loca", places), (b"maxp", maxp)]);
        tables.extend([b"cvt ", b"fpgm", b"prep"].into_iter().filter_map(|name| Some((name, copy(name)?))));
        tables.sort_by_key(|(name, _)| **name);
        Some(join(&tables))
    }

    #[cfg(test)]
    fn count(&self) -> usize {
        self.table(b"maxp").and_then(|t| u16_at(t, 4)).unwrap_or(0)
    }
}

/// Puts the tables of a font into one file.
fn join(tables: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let sum = |bytes: &[u8]| {
        let word =
            |part: &[u8]| part.iter().enumerate().fold(0u32, |n, (i, b)| n | (*b as u32) << (24 - 8 * i));
        bytes.chunks(4).fold(0u32, |n, part| n.wrapping_add(word(part)))
    };
    let count = tables.len() as u16;
    let power = count.ilog2() as u16;
    let mut out = vec![0, 1, 0, 0];
    for n in [count, 16 << power, power, count * 16 - (16 << power)] {
        out.extend(n.to_be_bytes());
    }
    let mut at = 12 + tables.len() * 16;
    let mut head = 0;
    for (name, bytes) in tables {
        out.extend(*name);
        out.extend(sum(bytes).to_be_bytes());
        out.extend((at as u32).to_be_bytes());
        out.extend((bytes.len() as u32).to_be_bytes());
        if *name == b"head" {
            head = at;
        }
        at += bytes.len().next_multiple_of(4);
    }
    for (_, bytes) in tables {
        out.extend(bytes);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    let whole = 0xB1B0_AFBAu32.wrapping_sub(sum(&out));
    out[head + 8..head + 12].copy_from_slice(&whole.to_be_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_used_letters() {
        let bytes =
            std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../app/fonts/Geist-Regular.ttf")).unwrap();
        let font = Font::open(&bytes).unwrap();
        let glyphs = font.glyphs();
        assert!(glyphs.len() > 600 && glyphs.contains_key(&'₱') && !glyphs.contains_key(&'中'));
        assert_eq!(font.names()[&glyphs[&'A']], 'A');
        let mut used = BTreeMap::new();
        for (i, c) in "Señor ₱5".chars().enumerate() {
            used.insert(glyphs[&c], i as u16 + 1);
        }
        let small = font.only(&mut used).unwrap();
        assert!(small.len() < 12_000, "{}", small.len());
        let again = Font::open(&small).unwrap();
        // The letters, the empty box, and the parts that ñ is made of.
        assert!((9..=11).contains(&again.count()), "{}", again.count());
        for (old, new) in used {
            assert_eq!(font.width(old), again.width(new));
        }
    }
}
