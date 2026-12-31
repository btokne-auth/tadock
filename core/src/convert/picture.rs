//! Pictures: writing a PNG, putting a picture in a PDF, and turning a photo the right way up.

use super::colours::Few;
use super::pack::{pack, sum, unpack};
use super::pdf_out::{File, wide};
use super::{Paper, gif};
use crate::resize::resize;
use std::collections::HashMap;

/// A picture in memory. Every pixel is four bytes: red, green, blue, and how solid it is.
#[derive(Clone, PartialEq, Debug)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub pixels: Vec<u8>,
}

/// How many bytes every pixel of a PNG has, if it's a kind that `from_png` reads.
fn each(kind: &[u8]) -> Option<usize> {
    match kind {
        [8, 2, 0, 0, 0] => Some(3),
        [8, 3, 0, 0, 0] => Some(1),
        [8, 6, 0, 0, 0] => Some(4),
        _ => None,
    }
}

/// It isn't larger than any screen can be.
fn fits(w: usize, h: usize) -> bool {
    w > 0 && h > 0 && w <= 1 << 15 && h <= 1 << 15
}

impl Picture {
    /// Nothing gets lost in a PNG. With 256 colours or less, it writes only their numbers, which is
    /// much smaller.
    pub fn to_png(&self) -> Vec<u8> {
        let mut out = b"\x89PNG\r\n\x1A\n".to_vec();
        let mut part = |name: &[u8; 4], bytes: &[u8]| {
            let whole = [name.as_slice(), bytes].concat();
            out.extend((bytes.len() as u32).to_be_bytes());
            out.extend(&whole);
            out.extend(sum(&whole).to_be_bytes());
        };
        let head = |kind: u8| {
            let (w, h) = ((self.w as u32).to_be_bytes(), (self.h as u32).to_be_bytes());
            [w.as_slice(), &h, &[8, kind, 0, 0, 0]].concat()
        };
        if let Some((colours, numbers)) = self.few_colours() {
            part(b"IHDR", &head(3));
            part(b"PLTE", &colours.iter().flat_map(|c| [c[0], c[1], c[2]]).collect::<Vec<u8>>());
            if colours.iter().any(|c| c[3] < 255) {
                part(b"tRNS", &colours.iter().map(|c| c[3]).collect::<Vec<u8>>());
            }
            part(b"IDAT", &pack(&plain_rows(&numbers, self.w), true));
        } else {
            let solid = self.pixels.chunks_exact(4).all(|p| p[3] == 255);
            let (kind, each) = if solid { (2, 3) } else { (6, 4) };
            part(b"IHDR", &head(kind));
            let bytes = if solid { self.on_white() } else { self.pixels.clone() };
            part(b"IDAT", &pack(&rows(&bytes, self.w * each, each), true));
        }
        part(b"IEND", &[]);
        out
    }

    /// How large a PNG is. The first 29 bytes of the file are enough for that. None if it isn't one, or if it's one
    /// that `from_png` can't read.
    pub fn png_size(start: &[u8]) -> Option<(u32, u32)> {
        let head = start.strip_prefix(b"\x89PNG\r\n\x1A\n\0\0\0\x0DIHDR")?;
        let (w, h) = (head.first_chunk::<4>()?, head.get(4..8)?.first_chunk::<4>()?);
        each(head.get(8..13)?)?;
        Some((u32::from_be_bytes(*w), u32::from_be_bytes(*h))).filter(|(w, h)| fits(*w as usize, *h as usize))
    }

    /// Reads a PNG that TaDock wrote, or that a simple app saved again: 8 bits for every number, and all rows
    /// in order. None for anything else, or if a part of it is missing.
    pub fn from_png(png: &[u8]) -> Option<Picture> {
        let mut rest = png.strip_prefix(b"\x89PNG\r\n\x1A\n")?;
        let (mut head, mut colours, mut solid, mut packed) = (&[][..], &[][..], &[][..], Vec::new());
        while let Some((long, after)) = rest.split_first_chunk::<4>() {
            let long = u32::from_be_bytes(*long) as usize;
            let (name, bytes) = after.get(..long.checked_add(4)?)?.split_at(4);
            match name {
                b"IHDR" => head = bytes,
                b"PLTE" => colours = bytes,
                b"tRNS" => solid = bytes,
                b"IDAT" => packed.extend_from_slice(bytes),
                b"IEND" => break,
                _ => {}
            }
            rest = after.get(long + 8..)?;
        }
        let number = |at: usize| Some(u32::from_be_bytes(head.get(at..at + 4)?.try_into().ok()?) as usize);
        let (w, h) = (number(0)?, number(4)?);
        let each = each(head.get(8..13)?)?;
        if !fits(w, h) {
            return None;
        }
        let wide = w * each;
        let rows = unpack(packed.get(2..)?);
        if rows.len() < (wide + 1) * h {
            return None;
        }
        let (mut above, mut pixels) = (vec![0u8; wide], Vec::with_capacity(w * h * 4));
        for row in rows.chunks_exact(wide + 1).take(h) {
            let mut new = row[1..].to_vec();
            for i in 0..wide {
                let (left, corner) = if i >= each { (new[i - each], above[i - each]) } else { (0, 0) };
                new[i] = new[i].wrapping_add(match row[0] {
                    0 => 0,
                    1 => left,
                    2 => above[i],
                    3 => ((left as u16 + above[i] as u16) / 2) as u8,
                    4 => nearest(left, above[i], corner),
                    _ => return None,
                });
            }
            for pixel in new.chunks_exact(each) {
                pixels.extend(match *pixel {
                    [r, g, b] => [r, g, b, 255],
                    [r, g, b, a] => [r, g, b, a],
                    _ => {
                        let at = pixel[0] as usize;
                        let colour = colours.get(at * 3..at * 3 + 3)?;
                        [colour[0], colour[1], colour[2], solid.get(at).copied().unwrap_or(255)]
                    }
                });
            }
            above = new;
        }
        Some(Picture { w, h, pixels })
    }

    /// Every colour once, and the number of its colour for every pixel. None if there are more than 256.
    pub(super) fn few_colours(&self) -> Option<Few> {
        let (mut colours, mut known) = (Vec::new(), HashMap::new());
        let mut numbers = Vec::with_capacity(self.w * self.h);
        let mut last = None;
        for pixel in self.pixels.chunks_exact(4) {
            let colour: [u8; 4] = pixel.try_into().ok()?;
            let number = match last {
                Some((before, number)) if before == colour => number,
                _ => *known.entry(colour).or_insert_with(|| {
                    colours.push(colour);
                    colours.len() - 1
                }),
            };
            last = Some((colour, number));
            numbers.push(u8::try_from(number).ok()?);
        }
        Some((colours, numbers))
    }

    /// Only red, green and blue. What was see-through becomes white, like paper.
    fn on_white(&self) -> Vec<u8> {
        self.pixels.chunks_exact(4).flat_map(Picture::on_paper).collect()
    }

    /// The same for one pixel.
    pub fn on_paper(p: &[u8]) -> [u8; 3] {
        let (colour, solid) = ([p[0], p[1], p[2]], p[3] as u32);
        if solid == 255 {
            return colour;
        }
        colour.map(|c| ((c as u32 * solid + 255 * (255 - solid) + 127) / 255) as u8)
    }

    /// None if it's too large for a GIF.
    pub fn to_gif(self) -> Option<Vec<u8>> {
        let picture = self.there_or_not();
        let (colours, numbers) = picture.best_colours();
        gif::write(picture.w, picture.h, &colours, &numbers)
    }

    /// A pixel in a GIF is there or it isn't. Nothing in between.
    fn there_or_not(mut self) -> Picture {
        let white = self.on_white();
        for (pixel, white) in self.pixels.chunks_exact_mut(4).zip(white.chunks_exact(3)) {
            let new = if pixel[3] < 128 { [0; 4] } else { [white[0], white[1], white[2], 255] };
            pixel.copy_from_slice(&new);
        }
        self
    }

    /// The same, but it stays a picture. For kinds that can't be see-through.
    pub fn solid(self) -> Picture {
        if self.pixels.chunks_exact(4).all(|p| p[3] == 255) {
            return self;
        }
        let pixels = self.on_white().chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
        Picture { pixels, ..self }
    }

    /// Where it looks different from another one of the same size: the left side, the top, the width and
    /// the height. One pixel if nothing is different.
    pub fn changed(&self, before: &Picture) -> [usize; 4] {
        let wide = self.w * 4;
        let other = |y: &usize| self.pixels[y * wide..][..wide] != before.pixels[y * wide..][..wide];
        let (Some(top), Some(low)) = ((0..self.h).find(other), (0..self.h).rfind(other)) else {
            return [0, 0, 1, 1];
        };
        let other = |x: &usize| {
            let pixel = |of: &Picture, y: usize| -> [u8; 4] {
                let at = y * wide + x * 4;
                [of.pixels[at], of.pixels[at + 1], of.pixels[at + 2], of.pixels[at + 3]]
            };
            (top..=low).any(|y| pixel(self, y) != pixel(before, y))
        };
        let left = (0..self.w).find(other).unwrap_or(0);
        let right = (0..self.w).rfind(other).unwrap_or(left);
        [left, top, right + 1 - left, low + 1 - top]
    }

    /// Cuts this part out: the left side, the top, the width and the height.
    pub fn part(&self, [x, y, w, h]: [usize; 4]) -> Picture {
        let rows = self.pixels.chunks_exact(self.w * 4).skip(y).take(h);
        Picture { w, h, pixels: rows.flat_map(|row| &row[x * 4..(x + w) * 4]).copied().collect() }
    }

    /// In the middle of a white sheet of this size. It gets smaller if it has to, but never bigger.
    pub fn on_sheet(&self, w: usize, h: usize) -> Picture {
        let less = (w as f32 / self.w as f32).min(h as f32 / self.h as f32).min(1.0);
        let new = |size: usize, most: usize| ((size as f32 * less).round() as usize).clamp(1, most);
        let (new_w, new_h) = (new(self.w, w), new(self.h, h));
        let small = match (new_w, new_h) == (self.w, self.h) {
            true => self.on_white(),
            false => resize(&self.on_white(), (self.w, self.h), (new_w, new_h)),
        };
        let (left, top) = ((w - new_w) / 2, (h - new_h) / 2);
        let mut pixels = vec![255; w * h * 4];
        for (row, old) in pixels.chunks_exact_mut(w * 4).skip(top).zip(small.chunks_exact(new_w * 3)) {
            for (pixel, old) in row[left * 4..].chunks_exact_mut(4).zip(old.chunks_exact(3)) {
                pixel[..3].copy_from_slice(old);
            }
        }
        Picture { w, h, pixels }
    }

    /// Cameras save a photo the way they were held, and write down how it has to be turned: a number
    /// from 1 to 8.
    pub fn turned(self, how: u8) -> Picture {
        let (w, h) = (self.w, self.h);
        if !(2..=8).contains(&how) {
            return self;
        }
        let (new_w, new_h) = if how >= 5 { (h, w) } else { (w, h) };
        let mut pixels = Vec::with_capacity(self.pixels.len());
        for y in 0..new_h {
            for x in 0..new_w {
                let (u, v) = match how {
                    2 => (w - 1 - x, y),
                    3 => (w - 1 - x, h - 1 - y),
                    4 => (x, h - 1 - y),
                    5 => (y, x),
                    6 => (y, h - 1 - x),
                    7 => (w - 1 - y, h - 1 - x),
                    _ => (w - 1 - y, x),
                };
                let at = (v * w + u) * 4;
                pixels.extend_from_slice(&self.pixels[at..at + 4]);
            }
        }
        Picture { w: new_w, h: new_h, pixels }
    }
}

/// Every row starts with a zero: nothing was done to it.
fn plain_rows(bytes: &[u8], wide: usize) -> Vec<u8> {
    bytes.chunks(wide.max(1)).flat_map(|row| [&[0], row].concat()).collect()
}

/// Neighbours in a picture look alike, so only the difference to the pixel beside or above is written.
/// That packs much better. For every row, it takes the one with the smallest numbers.
fn rows(bytes: &[u8], wide: usize, each: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + bytes.len() / wide.max(1) + 1);
    let nothing = vec![0u8; wide];
    let mut above = nothing.as_slice();
    let mut tries = [const { Vec::new() }; 5];
    for row in bytes.chunks_exact(wide.max(1)) {
        for (way, new) in tries.iter_mut().enumerate() {
            new.clear();
            new.extend(row.iter().enumerate().map(|(i, byte)| {
                let (left, corner) = if i >= each { (row[i - each], above[i - each]) } else { (0, 0) };
                let guess = match way {
                    0 => 0,
                    1 => left,
                    2 => above[i],
                    3 => ((left as u16 + above[i] as u16) / 2) as u8,
                    _ => nearest(left, above[i], corner),
                };
                byte.wrapping_sub(guess)
            }));
        }
        let size = |new: &Vec<u8>| new.iter().map(|b| (*b as i8).unsigned_abs() as u64).sum::<u64>();
        let best = (0..5).min_by_key(|way| size(&tries[*way])).unwrap_or(0);
        out.push(best as u8);
        out.extend(&tries[best]);
        above = row;
    }
    out
}

/// PNG calls it "Paeth": whichever of the three is closest to left + above - corner.
fn nearest(left: u8, above: u8, corner: u8) -> u8 {
    let guess = left as i32 + above as i32 - corner as i32;
    let far = |c: u8| (guess - c as i32).abs();
    if far(left) <= far(above) && far(left) <= far(corner) {
        left
    } else if far(above) <= far(corner) {
        above
    } else {
        corner
    }
}

/// What a JPG says about itself.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Jpg {
    pub w: usize,
    pub h: usize,
    /// How it has to be turned, from 1 to 8.
    pub turned: u8,
    /// 1 is grey, 3 is colour, and 4 is made for printing.
    inks: u8,
    /// Adobe saves the ones for printing the other way around.
    adobe: bool,
    /// What its colours mean exactly.
    profile: Vec<u8>,
    /// Every program that shows a PDF can show it.
    simple: bool,
}

/// None if it isn't a JPG.
pub fn look_at_jpg(bytes: &[u8]) -> Option<Jpg> {
    let mut out = Jpg { turned: 1, ..Jpg::default() };
    let mut rest = bytes.strip_prefix(&[0xFF, 0xD8])?;
    loop {
        let start = rest.iter().position(|b| *b == 0xFF)?;
        rest = &rest[start..];
        let kind = *rest.iter().find(|b| **b != 0xFF)?;
        rest = &rest[rest.iter().position(|b| *b != 0xFF)? + 1..];
        if matches!(kind, 0x00 | 0x01 | 0xD0..=0xD8) {
            continue;
        }
        let long = u16::from_be_bytes([*rest.first()?, *rest.get(1)?]) as usize;
        let part = rest.get(2..long.max(2))?;
        match kind {
            0xC0..=0xCF if !matches!(kind, 0xC4 | 0xC8 | 0xCC) => {
                let number =
                    |at: usize| Some(u16::from_be_bytes([*part.get(at)?, *part.get(at + 1)?]) as usize);
                (out.h, out.w, out.inks) = (number(1)?, number(3)?, *part.get(5)?);
                out.simple = kind <= 0xC2 && part[0] == 8 && matches!(out.inks, 1 | 3 | 4);
                return (out.w > 0 && out.h > 0).then_some(out);
            }
            0xE1 if part.starts_with(b"Exif\0\0") => out.turned = how_turned(&part[6..]).unwrap_or(1),
            0xE2 if part.starts_with(b"ICC_PROFILE\0") && part.len() > 14 => out.profile.extend(&part[14..]),
            0xEE if part.starts_with(b"Adobe") => out.adobe = true,
            0xD9 | 0xDA => return None,
            _ => {}
        }
        rest = &rest[long.max(2)..];
    }
}

/// Finds the number for turning in what the camera wrote down.
fn how_turned(notes: &[u8]) -> Option<u8> {
    let small_first = notes.starts_with(b"II");
    let two = |at: usize| {
        let pair = [*notes.get(at)?, *notes.get(at + 1)?];
        Some(if small_first { u16::from_le_bytes(pair) } else { u16::from_be_bytes(pair) } as usize)
    };
    let four = |at: usize| {
        let (first, second) = (two(at)?, two(at + 2)?);
        Some(if small_first { first | second << 16 } else { first << 16 | second })
    };
    let start = four(4)?;
    let count = two(start)?;
    let place = (0..count).map(|i| start + 2 + i * 12).find(|at| two(*at) == Some(0x0112))?;
    u8::try_from(two(place + 8)?).ok().filter(|how| (1..=8).contains(how))
}

/// What goes on the page. A JPG goes in just as it is, so nothing gets lost and it stays small.
pub enum Inside<'a> {
    Jpg(&'a [u8]),
    Pixels(&'a Picture),
}

/// A PDF with one picture on every page. A page has the shape of its picture, and is as wide as the paper.
pub struct Album {
    file: File,
    paper: Paper,
    /// The part that lists all the pages, and the pages.
    all: usize,
    pages: Vec<usize>,
}

impl Album {
    pub fn new(paper: Paper) -> Album {
        let mut file = File::default();
        let all = file.next();
        Album { file, paper, all, pages: Vec::new() }
    }

    /// Adds a page. False if this JPG can't go in as it is. Then its pixels can.
    pub fn add(&mut self, inside: Inside) -> bool {
        let file = &mut self.file;
        let (picture, (w, h), how) = match inside {
            Inside::Jpg(bytes) => {
                let Some(jpg) = look_at_jpg(bytes).filter(|jpg| jpg.simple) else { return false };
                let colours = file.colours(&jpg);
                let mirror = if jpg.inks == 4 && jpg.adobe { "/Decode[1 0 1 0 1 0 1 0]" } else { "" };
                let about = format!("{}{mirror}/ColorSpace{colours}/Filter/DCTDecode", size(jpg.w, jpg.h));
                let turned = jpg.turned >= 5;
                let shape = if turned { (jpg.h, jpg.w) } else { (jpg.w, jpg.h) };
                (file.raw(&about, bytes), shape, jpg.turned)
            }
            Inside::Pixels(p) => {
                let few = p.clone().solid().few_colours();
                let (colours, bytes, inks) = match few {
                    Some((colours, numbers)) => {
                        let list: String =
                            colours.iter().map(|c| format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2])).collect();
                        let last = colours.len() - 1;
                        (format!("[/Indexed/DeviceRGB {last}<{list}>]"), plain_rows(&numbers, p.w), 1)
                    }
                    None => ("/DeviceRGB".into(), rows(&p.on_white(), p.w * 3, 3), 3),
                };
                let about = format!(
                    "{}/ColorSpace{colours}/Filter/FlateDecode/DecodeParms<</Predictor 15/Colors {inks}/Columns {}>>",
                    size(p.w, p.h),
                    p.w
                );
                (file.raw(&about, &pack(&bytes, true)), (p.w, p.h), 1)
            }
        };
        let (across, down) = page(w as f32, h as f32, self.paper);
        // Where the right side, the top and the bottom left corner of the picture go.
        let place = match how {
            2 => [-across, 0.0, 0.0, down, across, 0.0],
            3 => [-across, 0.0, 0.0, -down, across, down],
            4 => [across, 0.0, 0.0, -down, 0.0, down],
            5 => [0.0, -down, -across, 0.0, across, down],
            6 => [0.0, -down, across, 0.0, 0.0, down],
            7 => [0.0, down, across, 0.0, 0.0, 0.0],
            8 => [0.0, down, -across, 0.0, across, 0.0],
            _ => [across, 0.0, 0.0, down, 0.0, 0.0],
        };
        let place = place.map(|n| format!("{n:.2}")).join(" ");
        let ink = file.stream("", format!("q {place} cm /P Do Q").as_bytes());
        self.pages.push(file.add(format!(
            "<</Type/Page/Parent {} 0 R/MediaBox[0 0 {across:.2} {down:.2}]/Contents {ink} 0 R\
             /Resources<</XObject<</P {picture} 0 R>>>>>>",
            self.all
        )));
        true
    }

    pub fn finish(mut self, title: &str) -> Vec<u8> {
        let pages: String = self.pages.iter().map(|page| format!("{page} 0 R ")).collect();
        let list = format!("<</Type/Pages/Count {}/Kids[{}]>>", self.pages.len(), pages.trim_end());
        self.file.set(self.all, list);
        let main = self.file.add(format!("<</Type/Catalog/Pages {} 0 R>>", self.all));
        let about = self.file.add(format!("<</Title{}/Producer(TaDock)>>", wide(title)));
        self.file.finish(main, about)
    }
}

fn size(w: usize, h: usize) -> String {
    format!("/Type/XObject/Subtype/Image/Width {w}/Height {h}/BitsPerComponent 8")
}

/// The size of the page. A small picture keeps its own size, so it doesn't get blurry. No program shows a
/// page that is longer than 200 inches.
fn page(w: f32, h: f32, paper: Paper) -> (f32, f32) {
    let (short, long) = paper.points();
    let across = (w * 0.75).min(if w > h { long } else { short });
    let down = across * h / w;
    let less = (14_400.0 / down.max(across)).min(1.0);
    ((across * less).max(3.0), (down * less).max(3.0))
}

impl File {
    /// What the numbers in this JPG mean.
    fn colours(&mut self, jpg: &Jpg) -> String {
        let (usual, name): (_, &[u8]) = match jpg.inks {
            1 => ("/DeviceGray", b"GRAY"),
            3 => ("/DeviceRGB", b"RGB "),
            _ => ("/DeviceCMYK", b"CMYK"),
        };
        if jpg.profile.get(16..20) != Some(name) {
            return usual.into();
        }
        let id = self.stream(&format!("/N {}/Alternate{usual}", jpg.inks), &jpg.profile);
        format!("[/ICCBased {id} 0 R]")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red and a half see-through blue, and more than 256 colours if `many`.
    fn sample(many: bool) -> Picture {
        let (w, h) = (31, 20);
        let pixel = |i: usize| match i % 3 {
            0 => [255, 0, 0, 255],
            1 => [0, 0, 255, 128],
            _ if many => [i as u8, (i / 7) as u8, (i * 3) as u8, 255],
            _ => [9, 9, 9, 0],
        };
        Picture { w, h, pixels: (0..w * h).flat_map(pixel).collect() }
    }

    #[test]
    fn on_a_sheet() {
        // Half as large, so there is white above and below.
        let red = Picture { w: 20, h: 10, pixels: [200, 0, 0, 255].repeat(200) };
        let sheet = red.on_sheet(10, 9);
        let pixel = |x: usize, y: usize| &sheet.pixels[(y * 10 + x) * 4..][..4];
        assert_eq!((sheet.w, sheet.h), (10, 9));
        assert_eq!((pixel(0, 1), pixel(0, 2), pixel(9, 6), pixel(9, 7)), {
            let (white, red) = (&[255; 4][..], &[200, 0, 0, 255][..]);
            (white, red, red, white)
        });
        // It never gets bigger, and what was see-through is white.
        let clear = Picture { w: 2, h: 1, pixels: vec![0, 0, 0, 0, 9, 9, 9, 255] };
        assert_eq!(clear.on_sheet(4, 3).part([1, 1, 2, 1]).pixels, [255, 255, 255, 255, 9, 9, 9, 255]);
        assert_eq!(red.on_sheet(20, 10), red);
    }

    #[test]
    fn a_page_for_every_picture() {
        let mut album = Album::new(Paper::A4);
        assert!(album.add(Inside::Pixels(&sample(false))));
        assert!(album.add(Inside::Pixels(&sample(true))));
        assert!(!album.add(Inside::Jpg(b"not a photo")));
        let pdf = String::from_utf8_lossy(&album.finish("Trip")).into_owned();
        assert!(pdf.contains("/Count 2/Kids["));
        assert_eq!(pdf.matches("/Type/Page/").count(), 2);
    }

    #[test]
    fn nothing_gets_lost_in_a_png() {
        for picture in [sample(false), sample(true), sample(true).solid(), sample(false).solid()] {
            let png = picture.to_png();
            let back = Picture::from_png(&png).unwrap();
            assert_eq!((back.w, back.h), (picture.w, picture.h));
            assert_eq!(Picture::png_size(&png[..29]), Some((picture.w as u32, picture.h as u32)));
            assert_eq!(Picture::png_size(&png[..28]), None);
            assert_eq!(Picture::png_size(&png[1..]), None);
            let first = back.pixels.iter().zip(&picture.pixels).position(|(a, b)| a != b);
            assert_eq!((first, back.pixels.len()), (None, picture.pixels.len()));
            // Every part of it is there, and nothing is damaged.
            let mut at = 8;
            while at < png.len() {
                let end = at + 8 + u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize;
                assert_eq!(png[end..end + 4], sum(&png[at + 4..end]).to_be_bytes());
                at = end + 4;
            }
            assert_eq!(at, png.len());
            // One that was cut off, or isn't a PNG at all.
            for end in (0..png.len() - 16).step_by(7) {
                assert_eq!(Picture::from_png(&png[..end]), None);
            }
            for at in 8..png.len().min(400) {
                let mut other = png.clone();
                other[at] ^= 0x55;
                let size = Picture::png_size(&other);
                // It never says no to one that can be read.
                assert!(
                    Picture::from_png(&other).is_none_or(|read| size == Some((read.w as u32, read.h as u32)))
                );
            }
            // 16 bits for every number, only grey, and with its rows in another order.
            for (at, other) in [(24, 16), (25, 0), (28, 1)] {
                let mut png = png.clone();
                png[at] = other;
                assert_eq!((Picture::png_size(&png), Picture::from_png(&png)), (None, None));
            }
        }
        // See-through becomes white.
        assert_eq!(sample(false).solid().pixels[4..12], [127, 127, 255, 255, 255, 255, 255, 255]);
    }

    #[test]
    fn turning() {
        // 1 2 3
        // 4 5 6
        let picture = Picture { w: 3, h: 2, pixels: (1..=6).flat_map(|n| [n, n, n, 255]).collect() };
        for (how, w, wanted) in [
            (1, 3, [1, 2, 3, 4, 5, 6]),
            (2, 3, [3, 2, 1, 6, 5, 4]),
            (3, 3, [6, 5, 4, 3, 2, 1]),
            (4, 3, [4, 5, 6, 1, 2, 3]),
            (5, 2, [1, 4, 2, 5, 3, 6]),
            (6, 2, [4, 1, 5, 2, 6, 3]),
            (7, 2, [6, 3, 5, 2, 4, 1]),
            (8, 2, [3, 6, 2, 5, 1, 4]),
            (9, 3, [1, 2, 3, 4, 5, 6]),
        ] {
            let turned = picture.clone().turned(how);
            assert_eq!(turned.w, w);
            assert_eq!(turned.pixels.iter().step_by(4).copied().collect::<Vec<_>>(), wanted, "{how}");
        }
    }

    #[test]
    fn the_page_is_as_large_as_it_has_to_be() {
        assert_eq!(page(4000.0, 3000.0, Paper::A4), (841.9, 631.425));
        assert_eq!(page(3000.0, 4000.0, Paper::Letter), (612.0, 816.0));
        assert_eq!(page(100.0, 50.0, Paper::A4), (75.0, 37.5)); // small ones stay small
        assert!(page(1000.0, 90_000.0, Paper::A4).1 <= 14_400.0);
    }
}
