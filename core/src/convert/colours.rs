//! A GIF has 256 colours at most. This finds the ones that suit a picture best, and gives every pixel one
//! of them.
//!
//! The paper of a page or the grey of a box keeps exactly its own colour, without any dots in it. Only in
//! photos and soft colours do pixels take turns, so they look like the colours in between.

use super::picture::Picture;

/// The colours, and for every pixel the number of its colour.
pub(super) type Few = (Vec<[u8; 4]>, Vec<u8>);

/// Looking at this many pixels is enough to choose the colours.
const LOOK: usize = 4_000_000;
/// If there are more different ones than this, those that are almost the same count as one.
const MANY: usize = 1 << 15;
/// Nobody sees a difference this small, so the pixels around it don't have to make up for it.
const CLOSE: i32 = 2;
/// How well people see a difference in red, green and blue.
const SEEN: [i32; 3] = [2, 3, 2];

/// How different two colours are.
fn far(a: [i32; 3], b: [i32; 3]) -> i32 {
    let (red, green, blue) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    SEEN[0] * red * red + SEEN[1] * green * green + SEEN[2] * blue * blue
}

/// Colours that count as one.
#[derive(Clone, Copy, Default)]
struct Spot {
    /// How many pixels have them.
    count: f64,
    /// Their reds, greens and blues, added up.
    sum: [f64; 3],
    /// The one that most of them have, and how many that are.
    main: [u8; 3],
    most: f64,
}

impl Spot {
    fn new(colour: [u8; 3], count: usize) -> Spot {
        let count = count as f64;
        Spot { count, sum: colour.map(|c| c as f64 * count), main: colour, most: count }
    }

    fn add(&mut self, other: &Spot) {
        self.count += other.count;
        (0..3).for_each(|i| self.sum[i] += other.sum[i]);
        if other.most > self.most {
            (self.main, self.most) = (other.main, other.most);
        }
    }

    fn mix(&self, i: usize) -> f64 {
        self.sum[i] / self.count
    }

    /// The colour that stands for all of them. If most are the same, it's exactly that one.
    fn colour(&self) -> [i32; 3] {
        if self.most * 2.0 >= self.count {
            self.main.map(i32::from)
        } else {
            [0, 1, 2].map(|i| self.mix(i).round() as i32)
        }
    }

    /// The more it has in common, the higher this gets when many of them are added up.
    fn worth(&self) -> f64 {
        (0..3).map(|i| SEEN[i] as f64 * self.sum[i] * self.mix(i)).sum()
    }
}

/// Some of the spots, from the first to the one after the last. They get one colour together.
struct Group {
    from: usize,
    to: usize,
    whole: Spot,
    /// How different they are.
    apart: f64,
}

impl Group {
    fn new(spots: &[Spot], from: usize, to: usize) -> Group {
        let mut whole = Spot::default();
        spots[from..to].iter().for_each(|spot| whole.add(spot));
        let apart = spots[from..to].iter().map(Spot::worth).sum::<f64>() - whole.worth();
        Group { from, to, whole, apart: if to - from > 1 { apart } else { 0.0 } }
    }

    /// Cuts it in two, where the halves have the most in common.
    fn split(self, spots: &mut [Spot]) -> [Group; 2] {
        let part = &mut spots[self.from..self.to];
        let wide = |i: &usize| {
            let middle = self.whole.mix(*i);
            let far = part.iter().map(|spot| spot.count * (spot.mix(*i) - middle).powi(2)).sum::<f64>();
            far * SEEN[*i] as f64
        };
        let side = (0..3).max_by(|a, b| wide(a).total_cmp(&wide(b))).unwrap_or(1);
        part.sort_unstable_by(|a, b| a.mix(side).total_cmp(&b.mix(side)));
        let (mut low, mut best, mut cut) = (Spot::default(), f64::MIN, 1);
        for (i, spot) in part[..part.len() - 1].iter().enumerate() {
            low.add(spot);
            let mut high = self.whole;
            high.count -= low.count;
            (0..3).for_each(|i| high.sum[i] -= low.sum[i]);
            let worth = low.worth() + high.worth();
            if worth > best {
                (best, cut) = (worth, i + 1);
            }
        }
        let cut = self.from + cut;
        [Group::new(spots, self.from, cut), Group::new(spots, cut, self.to)]
    }
}

/// The number of the closest colour, out of the ones with these numbers.
fn closest(colours: &[[i32; 3]], numbers: impl Iterator<Item = u8>, wanted: [i32; 3]) -> u8 {
    let (mut best, mut least) = (0, i32::MAX);
    for number in numbers {
        let far = far(colours[number as usize], wanted);
        if far < least {
            (best, least) = (number, far);
        }
    }
    best
}

/// Finds the closest colour for many pixels. All colours are cut into cubes of 8 by 8 by 8, and for every
/// cube it remembers the few that can be the closest one there.
struct Closest {
    colours: Vec<[i32; 3]>,
    near: Vec<Vec<u8>>,
}

impl Closest {
    fn to(&mut self, wanted: [i32; 3]) -> u8 {
        let [r, g, b] = wanted;
        let cube = &mut self.near[(r >> 3 << 10 | g >> 3 << 5 | b >> 3) as usize];
        if cube.is_empty() {
            *cube = inside(&self.colours, wanted.map(|c| c & !7));
        }
        closest(&self.colours, cube.iter().copied(), wanted)
    }
}

/// The colours that can be the closest one in the cube that starts at `low`.
fn inside(colours: &[[i32; 3]], low: [i32; 3]) -> Vec<u8> {
    // The places in the cube that are closest to a colour, and furthest from it.
    let near = |c: &[i32; 3]| far(*c, std::array::from_fn(|i| c[i].clamp(low[i], low[i] + 7)));
    let most = |c: &[i32; 3]| far(*c, std::array::from_fn(|i| low[i] + 7 * i32::from(c[i] < low[i] + 4)));
    let least = colours.iter().map(most).min().unwrap_or(0);
    colours
        .iter()
        .zip(0..=255)
        .filter(|(colour, _)| near(colour) <= least)
        .map(|(_, number)| number)
        .collect()
}

/// The colours that suit these spots best.
fn choose(spots: &mut [Spot], most: usize) -> Vec<[i32; 3]> {
    let mut groups = vec![Group::new(spots, 0, spots.len())];
    while groups.len() < most {
        let widest = (0..groups.len()).max_by(|a, b| groups[*a].apart.total_cmp(&groups[*b].apart));
        let Some(widest) = widest.filter(|i| groups[*i].apart > 0.0) else { break };
        let halves = groups.swap_remove(widest).split(spots);
        groups.extend(halves);
    }
    // Every spot goes to the colour that is closest now, and the colours move to the middle of their spots.
    let mut best: Vec<Spot> = groups.iter().map(|group| group.whole).collect();
    for _ in 0..3 {
        let colours: Vec<[i32; 3]> = best.iter().map(|spot| spot.colour()).collect();
        best.fill(Spot::default());
        for spot in spots.iter() {
            let mix = [0, 1, 2].map(|i| spot.mix(i).round() as i32);
            best[closest(&colours, (0..=255).take(colours.len()), mix) as usize].add(spot);
        }
        best.retain(|spot| spot.count > 0.0);
    }
    best.iter().map(Spot::colour).collect()
}

/// Every colour in the picture, and how many pixels have it.
fn spots(picture: &Picture) -> Vec<Spot> {
    let pixels = picture.pixels.chunks_exact(4).step_by((picture.w * picture.h).div_ceil(LOOK));
    let mut all: Vec<[u8; 3]> = pixels.filter(|p| p[3] > 0).map(|p| [p[0], p[1], p[2]]).collect();
    all.sort_unstable();
    let mut spots: Vec<Spot> =
        all.chunk_by(|a, b| a == b).map(|same| Spot::new(same[0], same.len())).collect();
    if spots.len() > MANY {
        let mut alike = vec![Spot::default(); 1 << 18];
        for spot in spots {
            let [r, g, b] = spot.main.map(|c| c as usize >> 2);
            alike[r << 12 | g << 6 | b].add(&spot);
        }
        alike.retain(|spot| spot.count > 0.0);
        spots = alike;
    }
    spots
}

impl Picture {
    /// The colours for a GIF, 256 at most, and which of them every pixel gets. Every pixel has to be solid
    /// or see-through, and nothing in between.
    pub fn best_colours(&self) -> Few {
        if let Some(few) = self.few_colours() {
            return few;
        }
        let some_clear = self.pixels.chunks_exact(4).any(|pixel| pixel[3] == 0);
        let colours = choose(&mut spots(self), if some_clear { 255 } else { 256 });
        let clear = colours.len() as u8;
        let mut closest = Closest { colours, near: vec![Vec::new(); 1 << 15] };

        // What a pixel gets too much or too little of goes to the ones beside and below it, in sixteenths.
        // Not all of it, only 13, because that leaves fewer dots. Every other row goes the other way, or
        // the dots would make lines.
        let mut numbers = vec![0; self.w * self.h];
        let mut here = vec![[0i32; 3]; self.w + 2];
        let mut below = here.clone();
        let rows = self.pixels.chunks_exact(self.w * 4).zip(numbers.chunks_exact_mut(self.w));
        for (y, (row, numbers)) in rows.enumerate() {
            std::mem::swap(&mut here, &mut below);
            below.fill([0; 3]);
            let mut next = [0; 3];
            for i in 0..self.w {
                let back = y % 2 == 1;
                let x = if back { self.w - 1 - i } else { i };
                let pixel = &row[x * 4..x * 4 + 4];
                let extra = std::mem::take(&mut next);
                if pixel[3] == 0 {
                    numbers[x] = clear;
                    continue;
                }
                let colour = [pixel[0], pixel[1], pixel[2]].map(i32::from);
                numbers[x] = closest.to(colour);
                if closest.colours[numbers[x] as usize] == colour {
                    continue; // exactly this one
                }
                let extra = std::array::from_fn(|c| (here[x + 1][c] + extra[c] + 8) >> 4);
                let wanted = std::array::from_fn(|c: usize| (colour[c] + extra[c]).clamp(0, 255));
                if extra != [0; 3] {
                    numbers[x] = closest.to(wanted);
                }
                let found = closest.colours[numbers[x] as usize];
                let off: [i32; 3] = std::array::from_fn(|c| wanted[c] - found[c]);
                if off.iter().all(|off| off.abs() <= CLOSE) {
                    continue;
                }
                let (before, after) = if back { (x + 2, x) } else { (x, x + 2) };
                for c in 0..3 {
                    next[c] = off[c] * 6;
                    below[before][c] += off[c] * 2;
                    below[x + 1][c] += off[c] * 4;
                    below[after][c] += off[c];
                }
            }
        }
        let clear = some_clear.then_some([0; 4]);
        let solid = closest.colours.iter().map(|c| [c[0] as u8, c[1] as u8, c[2] as u8, 255]);
        (solid.chain(clear).collect(), numbers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(w: usize, h: usize, pixel: impl Fn(usize, usize) -> [u8; 4]) -> Picture {
        Picture { w, h, pixels: (0..w * h).flat_map(|i| pixel(i % w, i / w)).collect() }
    }

    /// The colour that a pixel gets in the GIF.
    fn new(few: &Few, i: usize) -> [u8; 4] {
        few.0[few.1[i] as usize]
    }

    /// Before Pau's test on Dec 25, a grey box on a page was full of dots.
    #[test]
    fn flat_colours_stay_clean() {
        let (paper, grey) = ([255; 4], [242, 243, 245, 255]);
        let page = picture(300, 200, |x, y| match (x * 7 + y * 13) % 11 {
            0 => [x as u8, y as u8, (x * y) as u8, 255], // many colours, everywhere
            _ if (50..250).contains(&x) && (40..120).contains(&y) => grey,
            _ => paper,
        });
        assert!(page.few_colours().is_none());
        let few = page.best_colours();
        assert_eq!(few.0.len(), 256);
        for (i, pixel) in page.pixels.chunks_exact(4).enumerate() {
            if pixel == paper || pixel == grey {
                assert_eq!(new(&few, i), pixel, "{i}");
            }
        }
    }

    #[test]
    fn soft_colours_look_the_same_from_far_away() {
        let sky = picture(256, 256, |x, y| [x as u8, y as u8, (255 - x / 2 - y / 2) as u8, 255]);
        let few = sky.best_colours();
        let mix = |colour: &dyn Fn(usize) -> u8, x: usize, y: usize| {
            let all = (0..256).map(|i| (y + i / 16) * 256 + x + i % 16);
            all.map(|i| colour(i) as f32).sum::<f32>() / 256.0
        };
        for (x, y) in (0..256).map(|i| (i % 16 * 16, i / 16 * 16)) {
            for c in 0..3 {
                let before = mix(&|i| sky.pixels[i * 4 + c], x, y);
                let after = mix(&|i| new(&few, i)[c], x, y);
                assert!((before - after).abs() < 3.0, "{x} {y}: {before} became {after}");
            }
        }
    }

    #[test]
    fn see_through_stays_see_through() {
        let round = picture(100, 100, |x, y| if x + y < 60 { [0; 4] } else { [x as u8, y as u8, 9, 255] });
        let few = round.best_colours();
        assert_eq!(few.0.len(), 256);
        for (i, pixel) in round.pixels.chunks_exact(4).enumerate() {
            assert_eq!(new(&few, i)[3], pixel[3]);
        }
        // With a few colours, nothing changes at all.
        let few = picture(16, 16, |x, y| [x as u8, y as u8, 0, 255]).best_colours();
        assert!((0..256).all(|i| new(&few, i) == [(i % 16) as u8, (i / 16) as u8, 0, 255]));
    }

    /// It only looks at a few of the colours, so it has to be the right few.
    #[test]
    fn the_closest_one() {
        let colours: Vec<[i32; 3]> = (0..256).map(|i| [i * 37 % 256, i * 91 % 256, i * i % 251]).collect();
        let mut some = Closest { colours: colours.clone(), near: vec![Vec::new(); 1 << 15] };
        for i in 0..20_000 {
            let wanted = [i * 7 % 256, i * 13 % 256, i * 31 % 256];
            let (one, other) = (some.to(wanted), closest(&colours, 0..=255, wanted));
            assert_eq!(
                far(colours[one as usize], wanted),
                far(colours[other as usize], wanted),
                "{wanted:?}"
            );
        }
    }
}
