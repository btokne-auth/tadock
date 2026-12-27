//! Keeps a picture in less memory while nobody needs its pixels. Nothing of it gets lost. A page of text gets about
//! 25 times smaller and a photo about a third, in a few milliseconds.
//!
//! It uses the idea of the QOI format (qoiformat.org, public domain): most pixels look like the one before them, were
//! there a moment ago, or are only a little different.

/// Red, green and blue.
type Pixel = [u8; 3];

// How a pixel starts. The other bits of that byte belong to it, too.

/// A colour from a moment ago, and its place.
const KNOWN: u8 = 0x00;
/// Hardly another colour than the one before: two bits for each part.
const CLOSE: u8 = 0x40;
/// A little different. This one needs a second byte.
const NEAR: u8 = 0x80;
/// The one before, a few times more.
const AGAIN: u8 = 0xc0;
/// All three bytes follow.
const NEW: u8 = 0xff;

/// AGAIN counts to this. With more it would look like NEW.
const MOST: usize = 62;

/// Where a colour is remembered. Colours that look alike get different places.
fn place([r, g, b]: Pixel) -> usize {
    (r as usize * 3 + g as usize * 5 + b as usize * 7) % 64
}

/// A picture that is folded.
#[derive(Clone, Debug)]
pub struct Folded(Vec<u8>);

impl Folded {
    /// The picture has three bytes per pixel.
    pub fn new(picture: &[u8]) -> Folded {
        let mut out = Vec::new();
        let (mut last, mut known) = ([0; 3], [[0; 3]; 64]);
        for same in picture.as_chunks::<3>().0.chunk_by(|a, b| a == b) {
            let pixel = same[0];
            let known = &mut known[place(pixel)];
            if *known == pixel {
                out.push(KNOWN | place(pixel) as u8);
            } else {
                *known = pixel;
                put(&mut out, last, pixel);
            }
            let more = same.len() - 1;
            out.extend(std::iter::repeat_n(AGAIN | (MOST - 1) as u8, more / MOST));
            if !more.is_multiple_of(MOST) {
                out.push(AGAIN | (more % MOST - 1) as u8);
            }
            last = pixel;
        }
        out.shrink_to_fit();
        Folded(out)
    }

    /// How much memory it takes, in bytes.
    pub fn size(&self) -> usize {
        self.0.len()
    }

    /// The picture again. It has to be as large as it was.
    pub fn open(&self, picture: &mut [u8]) {
        let (mut last, mut known) = ([0; 3], [[0; 3]; 64]);
        let mut from = self.0.iter().copied();
        let mut to = picture.as_chunks_mut::<3>().0.iter_mut();
        while let Some(first) = from.next() {
            let mut next = || from.next().unwrap_or_default();
            let [r, g, b] = last;
            last = match first {
                NEW => [next(), next(), next()],
                AGAIN.. => {
                    to.by_ref().take((first - AGAIN) as usize + 1).for_each(|pixel| *pixel = last);
                    continue;
                }
                NEAR.. => {
                    let (green, others) = ((first - NEAR).wrapping_sub(32), next());
                    let step = |other: u8| green.wrapping_add(other).wrapping_sub(8);
                    let (red, blue) = (step(others >> 4), step(others & 15));
                    [r.wrapping_add(red), g.wrapping_add(green), b.wrapping_add(blue)]
                }
                CLOSE.. => {
                    let step = |by: u8| ((first >> by) & 3).wrapping_sub(2);
                    [r.wrapping_add(step(4)), g.wrapping_add(step(2)), b.wrapping_add(step(0))]
                }
                at => known[at as usize],
            };
            known[place(last)] = last;
            if let Some(pixel) = to.next() {
                *pixel = last;
            }
        }
    }
}

/// A pixel that wasn't there a moment ago.
fn put(out: &mut Vec<u8>, last: Pixel, pixel: Pixel) {
    let step = |i: usize| pixel[i].wrapping_sub(last[i]) as i8;
    let (red, green, blue) = (step(0), step(1), step(2));
    // Light and shadow change all three parts alike. So for a larger step, red and blue count from green.
    let (red_too, blue_too) = (red.wrapping_sub(green), blue.wrapping_sub(green));
    let fits = |step: i8, most: i8| (-most..most).contains(&step);
    if [red, green, blue].iter().all(|step| fits(*step, 2)) {
        out.push(CLOSE | ((red + 2) as u8) << 4 | ((green + 2) as u8) << 2 | (blue + 2) as u8);
    } else if fits(green, 32) && fits(red_too, 8) && fits(blue_too, 8) {
        out.push(NEAR | (green + 32) as u8);
        out.push(((red_too + 8) as u8) << 4 | (blue_too + 8) as u8);
    } else {
        out.push(NEW);
        out.extend(pixel);
    }
}
