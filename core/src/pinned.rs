//! What is pinned on the screen: the part of it that shows, what is drawn on it, where it goes when it's small, and
//! how all of that is saved on the shelf.

use crate::colour::{Rgb, hex, read_hex};
use crate::resize::Side;
use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

/// How many pins there can be at a time, the small ones too. Each one takes about 4 MB for a third of a screen,
/// and TaDock has to stay light.
pub const MOST_PINS: usize = 10;
/// Nobody draws more than this in one go.
const MOST_POINTS: usize = 20_000;
/// The curves of a line are drawn as short straight pieces, about this long.
const PIECE: f32 = 2.0;
/// How light a marker is at least, from 0 to 1.
const LEAST_LIGHT: f32 = 0.62;

/// What it says when someone wants one more.
pub fn too_many_pins() -> String {
    format!("{MOST_PINS} pins already. Unpin one first.")
}

/// The part of a snap that shows, in its own pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Crop {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Crop {
    pub fn whole((w, h): (i32, i32)) -> Crop {
        Crop { x: 0, y: 0, w, h }
    }

    /// One side or corner is pulled this far, or all of it is moved. It always stays inside the snap, and is
    /// never smaller than `least`.
    pub fn pulled(self, side: Side, by: (i32, i32), snap: (i32, i32), least: i32) -> Crop {
        let one = |way: i32, from: i32, len: i32, by: i32, most: i32| {
            let least = least.min(most).min(len);
            match way {
                -1 => {
                    let start = (from + by).clamp(0, from + len - least);
                    (start, from + len - start)
                }
                1 => (from, (len + by).clamp(least, most - from)),
                _ if side == Side::default() => ((from + by).clamp(0, most - len), len),
                _ => (from, len),
            }
        };
        let (x, w) = one(side.0, self.x, self.w, by.0, snap.0);
        let (y, h) = one(side.1, self.y, self.h, by.1, snap.1);
        Crop { x, y, w, h }
    }

    /// It's inside a picture of this size.
    pub fn fits(self, (w, h): (i32, i32)) -> bool {
        let one = |from: i32, len: i32, most: i32| from >= 0 && len > 0 && from <= most - len;
        one(self.x, self.w, w) && one(self.y, self.h, h)
    }

    /// Only this part of a picture with three bytes per pixel.
    pub fn of(self, pixels: &[u8], wide: usize) -> Vec<u8> {
        let row = |y: i32| {
            let start = (y as usize * wide + self.x as usize) * 3;
            &pixels[start..start + self.w as usize * 3]
        };
        (self.y..self.y + self.h).flat_map(row).copied().collect()
    }
}

/// What a line is drawn with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pen {
    pub ink: Rgb,
    /// It's wide, and what is under it still shows.
    pub marker: bool,
}

impl Pen {
    pub const RED: Pen = Pen { ink: [217, 45, 32], marker: false };
    pub const BLACK: Pen = Pen { ink: [27, 28, 30], marker: false };
    pub const WHITE: Pen = Pen { ink: [255, 255, 255], marker: false };
    pub const MARKER: Pen = Pen { ink: [255, 214, 92], marker: true };
    /// The ones that are there until the user picks other colours. The last one always is the marker.
    pub const FIRST: [Pen; 4] = [Pen::RED, Pen::BLACK, Pen::WHITE, Pen::MARKER];
    /// The colours to pick from, the way they show in two rows: strong ones for a pen, and light ones for the
    /// marker, like on real ones.
    const INKS: [&str; 12] = [
        "#d92d20", "#ee7a1a", "#f2c21a", "#2f9e54", "#1497a6", "#2563eb", //
        "#7c3fd6", "#df4f96", "#8a5a3b", "#1b1c1e", "#8b9198", "#ffffff",
    ];
    const LIGHT_INKS: [&str; 12] = [
        "#ff9e94", "#ffb867", "#ffd65c", "#9be28c", "#7fdedb", "#8fc4ff", //
        "#c9aeff", "#ff9fcb", "#d8b48f", "#dcef5f", "#a9afb6", "#d3d7db",
    ];
    /// They have names, so a TaDock from before there were other colours still reads them.
    const NAMES: [&str; 4] = ["red", "black", "white", "marker"];

    /// The ones that this one can become with one click.
    pub fn others(self) -> [Pen; 12] {
        let inks = if self.marker { Pen::LIGHT_INKS } else { Pen::INKS };
        inks.map(|ink| Pen { ink: read_hex(ink).unwrap_or(self.ink), ..self })
    }

    /// How wide its line is on the screen, at 100% zoom.
    pub fn wide(self) -> f32 {
        if self.marker { 16.0 } else { 3.5 }
    }

    /// What it leaves on the picture. A dark marker is as light as a blue one from a shop, or nobody could read
    /// what is under it.
    fn colour(self) -> [f32; 3] {
        let ink = self.ink.map(f32::from);
        let light = (ink[0] * 0.3 + ink[1] * 0.59 + ink[2] * 0.11) / 255.0;
        let white =
            if self.marker && light < LEAST_LIGHT { (LEAST_LIGHT - light) / (1.0 - light) } else { 0.0 };
        ink.map(|part| part + (255.0 - part) * white)
    }
}

impl fmt::Display for Pen {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        match Pen::FIRST.iter().position(|first| first == self) {
            Some(i) => out.write_str(Pen::NAMES[i]),
            None => write!(out, "{}{}", if self.marker { "marker" } else { "" }, hex(self.ink)),
        }
    }
}

impl FromStr for Pen {
    type Err = ();

    fn from_str(text: &str) -> Result<Pen, ()> {
        if let Some(i) = Pen::NAMES.iter().position(|name| *name == text) {
            return Ok(Pen::FIRST[i]);
        }
        let (marker, ink) = text.strip_prefix("marker").map_or((false, text), |ink| (true, ink));
        read_hex(ink).map(|ink| Pen { ink, marker }).ok_or(())
    }
}

/// All four, the way they're saved: "red #2563eb white marker".
pub fn pens_in_words(pens: [Pen; 4]) -> String {
    pens.map(|pen| pen.to_string()).join(" ")
}

/// Whatever isn't right becomes the one from the start.
pub fn read_pens(text: &str) -> [Pen; 4] {
    let mut words = text.split(' ').map(|word| word.parse::<Pen>().ok());
    Pen::FIRST.map(|first| words.next().flatten().filter(|pen| pen.marker == first.marker).unwrap_or(first))
}

type Point = (f32, f32);

/// One line, drawn without lifting the pen. Everything counts in the pixels of the snap.
#[derive(Clone, PartialEq, Debug)]
pub struct Stroke {
    pub pen: Pen,
    pub wide: f32,
    pub points: Vec<Point>,
}

impl Stroke {
    pub fn new(pen: Pen, wide: f32, at: Point) -> Stroke {
        Stroke { pen, wide, points: vec![at] }
    }

    /// The pen moves to here. False if that's too close to change anything.
    pub fn go(&mut self, to: Point) -> bool {
        let far = self.points.last().is_none_or(|at| (at.0 - to.0).abs() + (at.1 - to.1).abs() >= 1.0);
        let more = far && self.points.len() < MOST_POINTS;
        if more {
            self.points.push(to);
        }
        more
    }

    /// The mouse only tells a few places, so this makes a smooth line of them. It goes through the middle
    /// between every two of them, and bends around the places themselves.
    fn smooth(&self) -> Vec<Point> {
        let mid = |a: Point, b: Point| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        let far = |a: Point, b: Point| (a.0 - b.0).hypot(a.1 - b.1);
        let mut line = vec![self.points[0]];
        for three in self.points.windows(3) {
            let (from, bend, to) = (mid(three[0], three[1]), three[1], mid(three[1], three[2]));
            let pieces = ((far(from, bend) + far(bend, to)) / PIECE).ceil().clamp(1.0, 40.0);
            for i in 0..=pieces as i32 {
                let t = i as f32 / pieces;
                let (a, b, c) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t), t * t);
                line.push((a * from.0 + b * bend.0 + c * to.0, a * from.1 + b * bend.1 + c * to.1));
            }
        }
        line.extend(self.points.last().filter(|_| self.points.len() > 1));
        line
    }
}

/// What someone did to a picture: the part that shows, and the lines. Counted in the pixels of that size.
#[derive(Clone, PartialEq, Debug)]
pub struct Marks {
    pub size: (i32, i32),
    pub crop: Crop,
    pub strokes: Vec<Stroke>,
}

impl Marks {
    /// The same on a larger or a smaller picture of the same thing.
    pub fn on(self, (w, h): (i32, i32)) -> Marks {
        if self.size == (w, h) {
            return self;
        }
        let (across, down) = (w as f32 / self.size.0 as f32, h as f32 / self.size.1 as f32);
        // Both ends are rounded, and not how long it is, so it hardly moves when this is done again and again.
        let part = |from: i32, long: i32, by: f32, all: i32| {
            let start = ((from as f32 * by).round() as i32).clamp(0, all - 1);
            (start, (((from + long) as f32 * by).round() as i32).clamp(start + 1, all) - start)
        };
        let (x, wide) = part(self.crop.x, self.crop.w, across, w);
        let (y, tall) = part(self.crop.y, self.crop.h, down, h);
        let mut strokes = self.strokes;
        for stroke in &mut strokes {
            stroke.wide *= across;
            stroke.points.iter_mut().for_each(|at| *at = (at.0 * across, at.1 * down));
        }
        Marks { size: (w, h), crop: Crop { x, y, w: wide, h: tall }, strokes }
    }
}

/// Draws a line on a picture with three bytes per pixel: red, green and blue.
pub fn draw(pixels: &mut [u8], (w, h): (i32, i32), stroke: &Stroke) {
    if stroke.points.is_empty() || w <= 0 || h <= 0 {
        return;
    }
    let (line, thick) = (stroke.smooth(), stroke.wide / 2.0);
    // Only the pixels around the line.
    let ends = |of: fn(&Point) -> f32, most: i32| {
        let (from, to) = line.iter().map(of).fold((f32::MAX, f32::MIN), |(a, b), c| (a.min(c), b.max(c)));
        let inside = |at: f32| at.clamp(0.0, most as f32) as i32;
        (inside(from - thick - 1.0), inside((to + thick + 2.0).ceil()))
    };
    let ((left, right), (top, bottom)) = (ends(|p| p.0, w), ends(|p| p.1, h));
    let wide = (right - left) as usize;
    if right <= left || bottom <= top {
        return;
    }
    // How much of every pixel the line covers. First all of it, because a marker that crosses itself
    // doesn't get darker there.
    let mut cover = vec![0u8; wide * (bottom - top) as usize];
    let pieces = line.windows(2).map(|two| (two[0], two[1]));
    for (a, b) in pieces.chain((line.len() == 1).then_some((line[0], line[0]))) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let long = dx * dx + dy * dy;
        let near = |low: f32, high: f32, from: i32, to: i32| {
            let inside = |at: f32| at.clamp(from as f32, to as f32) as i32;
            inside(low - thick - 1.0)..inside(high + thick + 2.0)
        };
        for y in near(a.1.min(b.1), a.1.max(b.1), top, bottom) {
            for x in near(a.0.min(b.0), a.0.max(b.0), left, right) {
                let (px, py) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
                let t = if long > 0.0 { ((px * dx + py * dy) / long).clamp(0.0, 1.0) } else { 0.0 };
                let away = (px - t * dx).hypot(py - t * dy);
                let part = ((thick + 0.5 - away).clamp(0.0, 1.0) * 255.0) as u8;
                let spot = &mut cover[(y - top) as usize * wide + (x - left) as usize];
                *spot = part.max(*spot);
            }
        }
    }
    let (ink, marker) = (stroke.pen.colour(), stroke.pen.marker);
    let on_dark = marker && is_dark(pixels, (w, h), stroke.points[0]);
    for (i, part) in cover.into_iter().enumerate().filter(|(_, part)| *part > 0) {
        let at = ((top as usize + i / wide) * w as usize + left as usize + i % wide) * 3;
        let part = part as f32 / 255.0;
        for (old, ink) in pixels[at..at + 3].iter_mut().zip(ink) {
            let under = *old as f32;
            let new = match (marker, on_dark) {
                (false, _) => ink,
                // Black letters stay black on white paper, and white ones stay white on a dark screen.
                (_, false) => under * (0.1 + 0.9 * ink / 255.0),
                (_, true) => 255.0 - (255.0 - under) * (1.0 - 0.42 * ink / 255.0),
            };
            *old = (under + (new - under) * part).round() as u8;
        }
    }
}

/// Is it mostly dark around here?
fn is_dark(pixels: &[u8], (w, h): (i32, i32), at: Point) -> bool {
    let around = |at: f32, most: i32| {
        let at = (at as i32).clamp(0, most - 1);
        (at - 12).max(0)..(at + 13).min(most)
    };
    let (mut light, mut count) = (0u32, 0u32);
    for y in around(at.1, h) {
        for x in around(at.0, w) {
            let pixel = &pixels[(y * w + x) as usize * 3..][..3];
            light += (pixel[0] as u32 * 3 + pixel[1] as u32 * 6 + pixel[2] as u32) / 10;
            count += 1;
        }
    }
    light < count * 110
}

/// Where a small pin goes at the side of the screen: as close as possible to where it should be. The ones that
/// are there already don't move. `taken` is where they start, and all of them are this tall.
pub fn free_spot(taken: &[i32], want: i32, tall: i32, (top, bottom): (i32, i32)) -> i32 {
    let last = (bottom - tall).max(top);
    let want = want.clamp(top, last);
    let free = |at: &i32| (top..=last).contains(at) && taken.iter().all(|other| (other - at).abs() >= tall);
    let beside = taken.iter().flat_map(|other| [other - tall, other + tall]);
    // If there's no room at all, two of them share a place.
    [want].into_iter().chain(beside).filter(free).min_by_key(|at| (at - want).abs()).unwrap_or(want)
}

/// Where a new pin goes so that it isn't behind TaDock: below the panel, or beside it, or else in the lower corner of
/// the screen. `size` is the pin with its frame, and the others are left, top, right and bottom.
pub fn beside_panel(panel: [i32; 4], room: [i32; 4], (w, h): (i32, i32), gap: i32) -> (i32, i32) {
    let [left, top, right, bottom] = panel;
    let inside = |x: i32| x.min(room[2] - gap - w).max(room[0] + gap);
    if bottom + 2 * gap + h <= room[3] {
        (inside((left + right - w) / 2), bottom + gap)
    } else if right + 2 * gap + w <= room[2] {
        (right + gap, top)
    } else if left - 2 * gap - w >= room[0] {
        (left - gap - w, top)
    } else {
        (inside(room[2]), (room[3] - gap - h).max(room[1] + gap))
    }
}

/// Everything that is needed to pin a snap again the way it was.
#[derive(Clone, PartialEq, Debug)]
pub struct Details {
    /// It was kept as a picture, and it still looks like one on the shelf. False: it was kept as a pin.
    pub snap: bool,
    /// How large the whole snap is.
    pub size: (i32, i32),
    pub crop: Crop,
    pub strokes: Vec<Stroke>,
    /// Where the top left corner of the part that shows was on the screen, and how wide it was there.
    pub at: (i32, i32),
    pub wide: i32,
    /// The file with the whole snap in it. Empty if nothing was changed, because the picture is the whole one.
    pub whole: String,
}

/// What was done to one page. If only a part of it shows, this is also how wide that was on the screen.
#[derive(Clone, PartialEq, Debug)]
pub struct Leaf {
    pub marks: Marks,
    pub wide: Option<i32>,
}

/// How a file or a text from the shelf looked on the screen, so it comes back with all of its pages and with what
/// was done to them. The file itself never changes.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Bookmark {
    /// The page that was open, from 0.
    pub page: usize,
    /// Where its top left corner was, and how wide a page is if nothing is cut off.
    pub at: (i32, i32),
    pub wide: i32,
    /// What the user called it on the screen. Empty if that's the same as on the shelf.
    pub name: String,
    pub leaves: BTreeMap<usize, Leaf>,
}

/// What `pin` says about something on the shelf, by its first word: it was kept as a pin.
pub fn is_pin(text: &str) -> bool {
    text.starts_with(PIN)
}

/// The same for a pin and for a snap. Everything about them is in TaDock's own folder.
pub fn is_own(text: &str) -> bool {
    !text.is_empty() && !text.starts_with(PAGES)
}

const PIN: &str = "pin ";
const SNAP: &str = "snap ";
const PAGES: &str = "pages ";

impl fmt::Display for Stroke {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        write!(out, "{} {:.1}", self.pen, self.wide)?;
        self.points.iter().try_for_each(|(x, y)| write!(out, " {x:.1} {y:.1}"))
    }
}

impl FromStr for Stroke {
    type Err = ();

    fn from_str(line: &str) -> Result<Stroke, ()> {
        let (pen, numbers) = line.split_once(' ').ok_or(())?;
        let numbers = numbers.split(' ').map(|n| n.parse::<f32>().ok().filter(|n| n.abs() < 1e5));
        let numbers = numbers.collect::<Option<Vec<f32>>>().ok_or(())?;
        let (wide, points) = numbers.split_first().ok_or(())?;
        let points: Vec<Point> = points.as_chunks::<2>().0.iter().map(|p| (p[0], p[1])).collect();
        let right = (0.1..1e3).contains(wide) && (1..=MOST_POINTS).contains(&points.len());
        if right { Ok(Stroke { pen: pen.parse()?, wide: *wide, points }) } else { Err(()) }
    }
}

fn numbers<const N: usize>(line: &str) -> Option<[i32; N]> {
    line.split(' ').map(|n| n.parse().ok()).collect::<Option<Vec<i32>>>()?.try_into().ok()
}

/// How large a picture is, and the part of it that shows.
fn part([w, h, x, y, wide, tall]: [i32; 6]) -> Option<((i32, i32), Crop)> {
    let (size, crop) = ((w, h), Crop { x, y, w: wide, h: tall });
    let fine = (1..1 << 15).contains(&w) && (1..1 << 15).contains(&h) && crop.fits(size);
    fine.then_some((size, crop))
}

impl fmt::Display for Details {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        let (Crop { x, y, w, h }, (left, top)) = (self.crop, self.at);
        out.write_str(if self.snap { SNAP } else { PIN })?;
        writeln!(out, "{} {} {x} {y} {w} {h} {left} {top} {}", self.size.0, self.size.1, self.wide)?;
        self.strokes.iter().try_for_each(|stroke| writeln!(out, "{stroke}"))?;
        write!(out, "whole {}", self.whole)
    }
}

impl FromStr for Details {
    type Err = ();

    /// An error if anything is wrong with it. Then the picture is pinned the way it looks.
    fn from_str(text: &str) -> Result<Details, ()> {
        let (lines, whole) = text.split_once("\nwhole ").ok_or(())?;
        let mut lines = lines.lines();
        let first = lines.next().ok_or(())?;
        let snap = first.starts_with(SNAP);
        let first = first.strip_prefix(if snap { SNAP } else { PIN }).ok_or(())?;
        let [w, h, x, y, cw, ch, left, top, wide] = numbers(first).ok_or(())?;
        let (size, crop) = part([w, h, x, y, cw, ch]).filter(|_| wide > 0).ok_or(())?;
        let strokes = lines.map(str::parse).collect::<Result<Vec<Stroke>, ()>>()?;
        Ok(Details { snap, size, crop, strokes, at: (left, top), wide, whole: whole.into() })
    }
}

impl fmt::Display for Bookmark {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        write!(out, "{PAGES}{} {} {} {}", self.page, self.at.0, self.at.1, self.wide)?;
        if !self.name.is_empty() {
            write!(out, "\nname {}", self.name)?;
        }
        for (page, Leaf { marks, wide }) in &self.leaves {
            let ((w, h), Crop { x, y, w: cw, h: ch }) = (marks.size, marks.crop);
            write!(out, "\npage {page} {w} {h} {x} {y} {cw} {ch} {}", wide.unwrap_or(0))?;
            marks.strokes.iter().try_for_each(|stroke| write!(out, "\n{stroke}"))?;
        }
        Ok(())
    }
}

impl FromStr for Bookmark {
    type Err = ();

    /// An error if anything is wrong with it. Then it opens as if it was never on the screen.
    fn from_str(text: &str) -> Result<Bookmark, ()> {
        let mut lines = text.lines();
        let first = lines.next().and_then(|line| line.strip_prefix(PAGES)).ok_or(())?;
        let [page, left, top, wide] = numbers(first).filter(|n: &[i32; 4]| n[0] >= 0 && n[3] > 0).ok_or(())?;
        let mut mark = Bookmark { page: page as usize, at: (left, top), wide, ..Bookmark::default() };
        for line in lines {
            if let Some(name) = line.strip_prefix("name ") {
                mark.name = name.into();
            } else if let Some(line) = line.strip_prefix("page ") {
                let numbers = numbers(line).filter(|n: &[i32; 8]| n[0] >= 0).ok_or(())?;
                let [page, w, h, x, y, cw, ch, wide] = numbers;
                let (size, crop) = part([w, h, x, y, cw, ch]).ok_or(())?;
                let marks = Marks { size, crop, strokes: Vec::new() };
                mark.leaves.insert(page as usize, Leaf { marks, wide: Some(wide).filter(|wide| *wide > 0) });
            } else {
                // The pages are in order, so this line is on the last one.
                mark.leaves.last_entry().ok_or(())?.get_mut().marks.strokes.push(line.parse()?);
            }
        }
        Ok(mark)
    }
}
