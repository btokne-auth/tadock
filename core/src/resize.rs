//! Makes a picture smaller or bigger. Every new pixel is a mix of the old ones around it, so small
//! text stays readable.

use std::f32::consts::PI;

/// The shares of all the old pixels in a new one add up to this.
const WHOLE: f32 = 65536.0;
const HALF: u32 = 32768;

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
