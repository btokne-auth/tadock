//! Makes a picture smaller or bigger. Every new pixel is a mix of the old ones around it, so small
//! text stays readable. Also knows what happens when someone pulls one of its sides.

use std::f32::consts::PI;

/// The shares of all the old pixels in a new one add up to this.
const WHOLE: f32 = 65536.0;
const HALF: u32 = 32768;

/// A side or a corner of a picture. Left and top are -1, right and bottom are 1. (0, 0) is neither.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Side(pub i32, pub i32);

impl Side {
    /// The one that the mouse is on, or right next to. The mouse counts from the top left corner.
    /// `side` and `corner` are how far from the edge still counts.
    pub fn at(mouse: (i32, i32), size: (i32, i32), side: i32, corner: i32) -> Side {
        let near = |reach: i32| {
            let end = |at: i32, size: i32| (at >= size - reach) as i32 - (at < reach) as i32;
            Side(end(mouse.0, size.0), end(mouse.1, size.1))
        };
        match near(corner) {
            Side(0, _) | Side(_, 0) => near(side),
            both => both,
        }
    }

    /// How wide the picture gets when this one is pulled that far. It keeps its shape.
    pub fn pull(self, (w, h): (f32, f32), (x, y): (f32, f32)) -> f32 {
        let (x, y) = (x * self.0 as f32, y * self.1 as f32);
        match self {
            Side(_, 0) => w + x,
            Side(0, _) => w + y * w / h,
            // How far the mouse went along the line from corner to corner.
            _ => w + w * (x * w + y * h) / (w * w + h * h),
        }
    }
}

/// The picture is three bytes per pixel: red, green and blue. Sizes are the width and the height.
pub fn resize(old: &[u8], from: (usize, usize), to: (usize, usize)) -> Vec<u8> {
    // The first time leaves the picture on its side, and the second time puts it back up.
    squeeze(&squeeze(old, from.0, to.0), from.1, to.1)
}

/// Resizes every row, and turns the rows into columns.
fn squeeze(old: &[u8], wide: usize, to: usize) -> Vec<u8> {
    let high = old.len() / 3 / wide;
    let step = wide as f32 / to as f32;
    let reach = step.max(1.0);
    let mut new = Vec::with_capacity(high * to * 3);
    for x in 0..to {
        // The old pixels that go into this new one. The closer to its middle, the more they count.
        // (A Hamming window. An even mix of its neighbours would make small text blurry.)
        let middle = (x as f32 + 0.5) * step - 0.5;
        let first = (middle - reach).ceil().max(0.0) as usize;
        let last = ((middle + reach) as usize).min(wide - 1);
        let share = |i: usize| match PI * (i as f32 - middle).abs() / reach {
            0.0..0.001 => 1.0,
            away => away.sin() / away * (0.54 + 0.46 * away.cos()),
        };
        let whole = WHOLE / (first..=last).map(share).sum::<f32>();
        let shares: Vec<u32> = (first..=last).map(|i| (share(i) * whole).round() as u32).collect();
        for row in old.chunks_exact(wide * 3) {
            let [mut r, mut g, mut b] = [HALF; 3]; // so it rounds to the nearest
            for (share, pixel) in shares.iter().zip(row[first * 3..].chunks_exact(3)) {
                r += share * pixel[0] as u32;
                g += share * pixel[1] as u32;
                b += share * pixel[2] as u32;
            }
            new.extend([r, g, b].map(|sum| (sum >> 16).min(255) as u8));
        }
    }
    new
}
