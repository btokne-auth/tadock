//! Reads the pictures in a GIF, and writes one. Most moving ones save only what changed since the picture
//! before, so this draws them on top of each other, the way they show.

use super::Trouble;
use super::picture::Picture;
use std::collections::HashMap;

/// Every picture of it is kept in memory at once, so it can't be endlessly large.
const MOST: usize = 60_000_000;

pub struct Gif<'a> {
    rest: &'a [u8],
    colours: &'a [u8],
    now: Picture,
    /// What to do with the last one before the next is drawn.
    after: After,
    count: usize,
}

enum After {
    Stay,
    /// Clear this part: left, top, width and height.
    Clear([usize; 4]),
    /// Go back to how it was before.
    Back(Vec<u8>),
}

/// What comes before a picture.
#[derive(Clone, Copy, Default)]
struct Hint {
    after: u8,
    clear: Option<u8>,
}

/// Takes this many bytes off the front.
fn take<'a>(rest: &mut &'a [u8], long: usize) -> Option<&'a [u8]> {
    let (first, more) = rest.split_at_checked(long)?;
    *rest = more;
    Some(first)
}

fn number(bytes: &[u8], at: usize) -> usize {
    u16::from_le_bytes([bytes[at], bytes[at + 1]]) as usize
}

/// Long parts are cut in pieces of 255 bytes at most. The last one is empty.
fn pieces(rest: &mut &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let long = take(rest, 1)?[0] as usize;
        if long == 0 {
            return Some(out);
        }
        out.extend(take(rest, long)?);
    }
}

/// The list of colours, if this has one: three bytes each.
fn list<'a>(rest: &mut &'a [u8], about: u8) -> Option<&'a [u8]> {
    if about & 0x80 == 0 { Some(&[]) } else { take(rest, 3 << ((about & 7) + 1)) }
}

/// One picture that is still packed.
struct Part<'a> {
    place: [usize; 4],
    colours: &'a [u8],
    /// Its rows are not in order.
    mixed: bool,
    bits: u8,
    packed: Vec<u8>,
    hint: Hint,
}

/// The next picture, or None at the end.
fn next_part<'a>(rest: &mut &'a [u8]) -> Option<Part<'a>> {
    let mut hint = Hint::default();
    loop {
        match take(rest, 1)?[0] {
            0x21 => {
                let kind = take(rest, 1)?[0];
                let about = pieces(rest)?;
                if let (0xF9, [about, _, _, clear, ..]) = (kind, about.as_slice()) {
                    hint = Hint { after: about >> 2 & 7, clear: (about & 1 == 1).then_some(*clear) };
                }
            }
            0x2C => {
                let head = take(rest, 9)?;
                let place = [number(head, 0), number(head, 2), number(head, 4), number(head, 6)];
                let colours = list(rest, head[8])?;
                let bits = take(rest, 1)?[0];
                // The end can be missing. What's there still shows.
                let start = *rest;
                let packed = pieces(rest).unwrap_or_else(|| {
                    *rest = &[];
                    start.to_vec()
                });
                return Some(Part { place, colours, mixed: head[8] & 0x40 != 0, bits, packed, hint });
            }
            0x3B => return None,
            _ => {} // a few extra bytes between two parts
        }
    }
}

impl<'a> Gif<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Gif<'a>, Trouble> {
        let start = |mut rest: &'a [u8]| {
            let head = take(&mut rest, 13).filter(|head| head.starts_with(b"GIF8"))?;
            let colours = list(&mut rest, head[10])?;
            Some((number(head, 6), number(head, 8), colours, rest))
        };
        let (mut w, mut h, colours, rest) = start(bytes).ok_or(Trouble::Damaged)?;
        let (mut look, mut count) = (rest, 0);
        while let Some(part) = next_part(&mut look) {
            if w == 0 || h == 0 {
                (w, h) = (part.place[2], part.place[3]);
            }
            count += 1;
        }
        if count == 0 || w == 0 || h == 0 {
            return Err(Trouble::Damaged);
        }
        if w * h > MOST {
            return Err(Trouble::TooBig);
        }
        let now = Picture { w, h, pixels: vec![0; w * h * 4] };
        Ok(Gif { rest, colours, now, after: After::Stay, count })
    }

    /// How many pictures there are.
    pub fn count(&self) -> usize {
        self.count
    }

    /// The next picture, as it shows.
    pub fn next_picture(&mut self) -> Option<&Picture> {
        let part = next_part(&mut self.rest)?;
        let (wide, high) = (self.now.w, self.now.h);
        match std::mem::replace(&mut self.after, After::Stay) {
            After::Stay => {}
            After::Clear([x, y, w, h]) => {
                for row in y..(y + h).min(high) {
                    let from = (row * wide + x.min(wide)) * 4;
                    let to = (row * wide + (x + w).min(wide)) * 4;
                    self.now.pixels[from..to].fill(0);
                }
            }
            After::Back(before) => self.now.pixels = before,
        }
        self.after = match part.hint.after {
            2 => After::Clear(part.place),
            3 => After::Back(self.now.pixels.clone()),
            _ => After::Stay,
        };
        let [left, top, w, h] = part.place;
        let colours = if part.colours.is_empty() { self.colours } else { part.colours };
        let numbers = unpack(&part.packed, part.bits, w * h);
        for (i, row) in numbers.chunks(w.max(1)).enumerate() {
            let y = top + if part.mixed { unmix(i, h) } else { i };
            if y >= high {
                continue;
            }
            for (x, number) in (left..wide).zip(row) {
                let at = *number as usize * 3;
                if part.hint.clear != Some(*number)
                    && let Some(colour) = colours.get(at..at + 3)
                {
                    let to = (y * wide + x) * 4;
                    self.now.pixels[to..to + 4].copy_from_slice(&[colour[0], colour[1], colour[2], 255]);
                }
            }
        }
        Some(&self.now)
    }
}

/// First every eighth row, then the ones in the middle of those, and so on.
fn unmix(i: usize, h: usize) -> usize {
    let mut i = i;
    for (first, step) in [(0, 8), (4, 8), (2, 4), (1, 2)] {
        let count = h.saturating_sub(first).div_ceil(step);
        if i < count {
            return first + i * step;
        }
        i -= count;
    }
    h
}

/// GIF packs with LZW: a number stands for a row of colours that was there before.
fn unpack(packed: &[u8], bits: u8, most: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(most.min(MOST));
    if !(1..=11).contains(&bits) {
        return out;
    }
    let (clear, end) = (1usize << bits, (1usize << bits) + 1);
    // For every number after the simple ones: where it was written before, and how long it is.
    let mut known: Vec<(usize, usize)> = Vec::new();
    let (mut wide, mut held, mut have) = (bits as u32 + 1, 0u32, 0u32);
    let mut last: Option<(usize, usize)> = None;
    let mut bytes = packed.iter();
    while out.len() < most {
        while have < wide {
            let Some(byte) = bytes.next() else { return out };
            held |= (*byte as u32) << have;
            have += 8;
        }
        let code = (held & ((1 << wide) - 1)) as usize;
        (held, have) = (held >> wide, have - wide);
        if code == clear {
            known.clear();
            (wide, last) = (bits as u32 + 1, None);
            continue;
        }
        if code == end {
            break;
        }
        let at = out.len();
        if code < clear {
            out.push(code as u8);
        } else if let Some((from, long)) = known.get(code - end - 1).copied() {
            (from..from + long).for_each(|i| out.push(out[i]));
        } else if let Some((from, long)) = last.filter(|_| code == end + 1 + known.len()) {
            // This one isn't known yet: the last one, and its first colour again.
            (from..from + long).for_each(|i| out.push(out[i]));
            out.push(out[from]);
        } else {
            break; // damaged
        }
        if let Some((from, long)) = last
            && end + 1 + known.len() < 4096
        {
            // The last one and the first colour of this one, which are right beside each other.
            known.push((from, long + 1));
            if end + 1 + known.len() == 1 << wide && wide < 12 {
                wide += 1;
            }
        }
        last = Some((at, out.len() - at));
    }
    out.truncate(most);
    out
}

/// The start of the file. The list of colours can be empty, if every picture has its own.
fn start(w: usize, h: usize, colours: &[[u8; 4]]) -> Option<Vec<u8>> {
    let mut out = b"GIF89a".to_vec();
    for size in [w, h] {
        out.extend(u16::try_from(size).ok()?.to_le_bytes());
    }
    let about = if colours.is_empty() { 0x70 } else { 0xF0 | (bits(colours) - 1) };
    out.extend([about, 0, 0]);
    out.extend(packed_colours(colours));
    Some(out)
}

/// How many bits a number needs, to stand for any of these colours.
fn bits(colours: &[[u8; 4]]) -> u8 {
    (1..8).find(|bits| colours.len() <= 1 << bits).unwrap_or(8)
}

/// Three bytes for every colour. The list has to be 2, 4, 8, and so on, up to 256 long.
fn packed_colours(colours: &[[u8; 4]]) -> Vec<u8> {
    let long = if colours.is_empty() { 0 } else { 1 << bits(colours) };
    let list = colours.iter().chain(std::iter::repeat(&[0; 4])).take(long);
    list.flat_map(|c| [c[0], c[1], c[2]]).collect()
}

/// One picture. `own` are its colours, if they aren't at the start of the file already.
fn put(out: &mut Vec<u8>, place: [usize; 4], own: &[[u8; 4]], bits: u8, numbers: &[u8]) {
    out.push(0x2C);
    out.extend(place.iter().flat_map(|n| (*n as u16).to_le_bytes()));
    out.push(if own.is_empty() { 0 } else { 0x80 | (bits - 1) });
    out.extend(packed_colours(own));
    out.push(bits.max(2));
    for piece in pack(numbers, bits.max(2)).chunks(255) {
        out.push(piece.len() as u8);
        out.extend(piece);
    }
    out.push(0);
}

/// A GIF with one picture. `numbers` says for every pixel which of the colours it has. There are 256 of
/// them at most, and one can be see-through. None if the picture is too large for a GIF.
pub(super) fn write(w: usize, h: usize, colours: &[[u8; 4]], numbers: &[u8]) -> Option<Vec<u8>> {
    let mut out = start(w, h, colours)?;
    if let Some(clear) = colours.iter().position(|c| c[3] == 0) {
        out.extend([0x21, 0xF9, 4, 1, 0, 0, clear as u8, 0]);
    }
    put(&mut out, [0, 0, w, h], &[], bits(colours), numbers);
    out.push(0x3B);
    Some(out)
}

/// A GIF that moves: it shows one picture after the other, and then starts over.
pub struct Moving {
    out: Vec<u8>,
    wait: u16,
}

impl Moving {
    /// `wait` is how long every picture shows, in hundredths of a second. None if it's too large for a GIF.
    pub fn new(w: usize, h: usize, wait: u16) -> Option<Moving> {
        let mut out = start(w, h, &[])?;
        out.extend(b"\x21\xFF\x0BNETSCAPE2.0\x03\x01\0\0\0"); // over and over
        Some(Moving { out, wait })
    }

    /// The next picture, or the part of it that is different from the one before. `place` is its left
    /// side, its top, its width and its height.
    pub fn add(&mut self, place: [usize; 4], colours: &[[u8; 4]], numbers: &[u8]) {
        let [low, high] = self.wait.to_le_bytes();
        self.out.extend([0x21, 0xF9, 4, 1 << 2, low, high, 0, 0]);
        put(&mut self.out, place, colours, bits(colours), numbers);
    }

    /// How many bytes it has so far.
    pub fn size(&self) -> usize {
        self.out.len()
    }

    pub fn finish(mut self) -> Vec<u8> {
        self.out.push(0x3B);
        self.out
    }
}

fn pack(numbers: &[u8], bits: u8) -> Vec<u8> {
    let (clear, end) = (1u32 << bits, (1u32 << bits) + 1);
    let (mut out, mut held, mut have) = (Vec::new(), 0u32, 0u32);
    let mut put = |code: u32, wide: u32| {
        held |= code << have;
        have += wide;
        while have >= 8 {
            out.push(held as u8);
            held >>= 8;
            have -= 8;
        }
    };
    let start = bits as u32 + 1;
    let (mut wide, mut next) = (start, end + 1);
    let mut known: HashMap<(u32, u8), u32> = HashMap::new();
    let mut before: Option<u32> = None;
    put(clear, wide);
    for number in numbers {
        let Some(row) = before else {
            before = Some(*number as u32);
            continue;
        };
        if let Some(longer) = known.get(&(row, *number)) {
            before = Some(*longer);
            continue;
        }
        put(row, wide);
        if next < 4096 {
            known.insert((row, *number), next);
            wide += u32::from(next == 1 << wide);
            next += 1;
        } else {
            // There's no room for more, so it starts over.
            put(clear, wide);
            known.clear();
            (wide, next) = (start, end + 1);
        }
        before = Some(*number as u32);
    }
    if let Some(row) = before {
        put(row, wide);
        wide += u32::from(next == 1 << wide && wide < 12);
    }
    put(end, wide);
    put(0, 7); // the last few bits
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        // Few colours and many, short and long, so every way of packing gets used.
        for (w, h, count) in [(1, 1, 1), (10, 3, 2), (64, 50, 5), (300, 200, 256), (640, 480, 97)] {
            let colours: Vec<[u8; 4]> =
                (0..count).map(|n| if n == 1 { [0; 4] } else { [n as u8, (n * 7) as u8, 9, 255] }).collect();
            let mut seed = 7u32;
            let mut any = |i: usize| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                // Half of it is noise, and half of it repeats.
                (if i % 4000 < 2000 { seed as usize >> 16 } else { i / 9 }) % count
            };
            let numbers: Vec<u8> = (0..w * h).map(|i| any(i) as u8).collect();
            let gif = write(w, h, &colours, &numbers).unwrap();
            let mut gif = Gif::open(&gif).unwrap_or_else(|why| panic!("{why:?}"));
            let picture = gif.next_picture().unwrap();
            let wanted: Vec<u8> = numbers.iter().flat_map(|n| colours[*n as usize]).collect();
            assert!(picture.pixels == wanted, "{w} x {h}, {count} colours");
        }
        assert!(write(70_000, 1, &[[0; 4]], &[0; 70_000]).is_none());
    }

    #[test]
    fn one_after_the_other() {
        // White, then a red spot, then nothing changes, then a blue one beside it.
        let white = Picture { w: 9, h: 5, pixels: vec![255; 9 * 5 * 4] };
        let spot = |mut picture: Picture, x: usize, y: usize, colour: [u8; 4]| {
            let at = (y * 9 + x) * 4;
            picture.pixels[at..at + 4].copy_from_slice(&colour);
            picture
        };
        let red = spot(spot(white.clone(), 2, 1, [255, 0, 0, 255]), 5, 3, [250, 0, 0, 255]);
        let blue = spot(red.clone(), 3, 1, [0, 0, 255, 255]);
        let all = [white, red.clone(), red, blue];
        let mut gif = Moving::new(9, 5, 50).unwrap();
        let mut places = Vec::new();
        for (i, now) in all.iter().enumerate() {
            let place = if i == 0 { [0, 0, 9, 5] } else { now.changed(&all[i - 1]) };
            let (colours, numbers) = now.part(place).few_colours().unwrap();
            gif.add(place, &colours, &numbers);
            places.push(place);
        }
        assert_eq!(places, [[0, 0, 9, 5], [2, 1, 4, 3], [0, 0, 1, 1], [3, 1, 1, 1]]);
        let bytes = gif.finish();
        // Half a second each, and it starts over at the end.
        assert_eq!(bytes.windows(6).filter(|part| *part == [0x21, 0xF9, 4, 4, 50, 0]).count(), 4);
        assert!(bytes.windows(11).any(|part| part == b"NETSCAPE2.0"));
        let mut gif = Gif::open(&bytes).unwrap_or_else(|why| panic!("{why:?}"));
        assert_eq!(gif.count(), 4);
        for picture in &all {
            assert!(gif.next_picture() == Some(picture));
        }
        assert!(Moving::new(70_000, 5, 1).is_none());
    }

    /// Ten by ten pixels in white, red and blue. This one is used in many explanations of how GIF works.
    const SAMPLE: &[u8] = b"GIF89a\x0A\0\x0A\0\x91\0\0\xFF\xFF\xFF\xFF\0\0\0\0\xFF\0\0\0\x21\xF9\x04\0\0\0\0\0\
        \x2C\0\0\0\0\x0A\0\x0A\0\0\x02\x16\x8C\x2D\x99\x87\x2A\x1C\xDC\x33\xA0\x02\x75\xEC\x95\xFA\xA8\xDE\x60\
        \x8C\x04\x91\x4C\x01\0\x3B";

    #[test]
    fn a_small_one() {
        let mut gif = Gif::open(SAMPLE).unwrap_or_else(|why| panic!("{why:?}"));
        assert_eq!(gif.count(), 1);
        let picture = gif.next_picture().unwrap();
        assert_eq!((picture.w, picture.h), (10, 10));
        let letter = |p: &[u8]| match p {
            [255, 255, 255, 255] => 'w',
            [255, 0, 0, 255] => 'r',
            [0, 0, 255, 255] => 'b',
            _ => '?',
        };
        let row = |y: usize| picture.pixels[y * 40..y * 40 + 40].chunks(4).map(letter).collect::<String>();
        assert_eq!((row(0), row(3), row(9)), ("rrrrrbbbbb".into(), "rrrwwwwbbb".into(), "bbbbbrrrrr".into()));
        assert!(gif.next_picture().is_none());
    }

    #[test]
    fn rows_out_of_order() {
        let order: Vec<usize> = (0..10).map(|i| unmix(i, 10)).collect();
        assert_eq!(order, [0, 8, 4, 2, 6, 1, 3, 5, 7, 9]);
    }

    /// Whatever is in the file, it never stops TaDock.
    #[test]
    fn damaged_ones() {
        for end in 0..SAMPLE.len() {
            for (at, new) in [(end, 0xFFu8), (end, 0), (end, 0x2C)] {
                let mut bytes = SAMPLE.to_vec();
                bytes[at] = new;
                if let Ok(mut gif) = Gif::open(&bytes) {
                    while gif.next_picture().is_some() {}
                }
            }
            if let Ok(mut gif) = Gif::open(&SAMPLE[..end]) {
                gif.next_picture();
            }
        }
    }
}
