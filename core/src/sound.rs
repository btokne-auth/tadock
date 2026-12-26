//! TaDock's own sounds, the part of the user's own that plays, and how loud a sound is. What plays is always a
//! WAV file in memory.

use std::f32::consts::TAU;
use std::fmt;
use std::ops::Range;

const RATE: u32 = 44_100;
/// "Cat Meow" by DRAGON-STUDIO, from Pixabay. See `core/sounds/README.md`.
const MEOW: &[u8] = include_bytes!("../sounds/meow.wav");
/// The user's own sound never plays longer than this, in milliseconds.
pub const LONGEST: u32 = 15_000;
/// And not shorter than this, unless there isn't more in the file.
const SHORTEST: u32 = 300;
/// What plays of a new file, until the user picks another part.
const AT_FIRST: u32 = 5_000;
/// The part can be picked from the first ten minutes of a file.
pub const READ: u32 = 10 * 60_000;
/// How many bars the drawing of a sound has, and how high the loudest one is.
pub const BARS: usize = 93;
pub const HIGHEST: u32 = 35;

/// What plays when something is due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// The one that Windows uses for reminders.
    Windows,
    Chime,
    Bell,
    Meow,
    /// A file that the user picked.
    Mine,
}

impl Sound {
    pub const ALL: [Sound; 5] = [Sound::Windows, Sound::Chime, Sound::Bell, Sound::Meow, Sound::Mine];

    /// How it's saved in the settings. "on" is from before there was a choice.
    pub fn word(self) -> &'static str {
        match self {
            Sound::Windows => "on",
            Sound::Chime => "chime",
            Sound::Bell => "bell",
            Sound::Meow => "meow",
            Sound::Mine => "mine",
        }
    }

    pub fn read(word: &str) -> Option<Sound> {
        Sound::ALL.into_iter().find(|sound| sound.word() == word)
    }

    /// One of TaDock's own, as a WAV file.
    pub fn wav(self) -> Option<Vec<u8>> {
        // The second number is its loudest part. One that goes on sounds louder than one that fades.
        let (samples, loud) = match self {
            Sound::Chime => {
                let parts = [(1.0, 1.0), (2.0, 0.25), (3.0, 0.08)];
                (notes(&[(659.3, 0.0), (880.0, 0.16)], &parts, 1.1), 0.75)
            }
            Sound::Bell => {
                // A bell has tones that don't fit together evenly.
                let parts = [(1.0, 1.0), (2.0, 0.6), (2.4, 0.4), (3.0, 0.3), (4.5, 0.2), (5.33, 0.12)];
                (notes(&[(523.3, 0.0)], &parts, 2.0), 0.95)
            }
            Sound::Meow => return Some(MEOW.to_vec()),
            Sound::Windows | Sound::Mine => return None,
        };
        Some(wav(&samples, loud))
    }
}

/// Notes that start loud and fade away. Higher parts of a tone fade sooner.
fn notes(starts: &[(f32, f32)], parts: &[(f32, f32)], fade: f32) -> Vec<f32> {
    let last = starts.iter().map(|(_, at)| *at).fold(0.0, f32::max);
    let count = ((last + fade) * RATE as f32) as usize;
    let sample = |i: usize| {
        let now = i as f32 / RATE as f32;
        let tone = |(pitch, at): &(f32, f32)| {
            let t = now - at;
            if t < 0.0 {
                return 0.0;
            }
            let soft_start = (t / 0.004).min(1.0);
            let part = |(high, loud): &(f32, f32)| {
                loud * (TAU * pitch * high * t).sin() * (-t * 5.0 * high.sqrt() / fade).exp()
            };
            soft_start * parts.iter().map(part).sum::<f32>()
        };
        starts.iter().map(tone).sum()
    };
    (0..count).map(sample).collect()
}

fn wav(samples: &[f32], loud: f32) -> Vec<u8> {
    let most = samples.iter().fold(0.001f32, |most, s| most.max(s.abs()));
    let data: Vec<u8> =
        samples.iter().flat_map(|s| ((s / most * loud * 32767.0) as i16).to_le_bytes()).collect();
    file(&data, 1, RATE)
}

/// How the numbers in a sound are kept: one for every channel in turn, so many times a second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Form {
    pub bits: u32,
    pub channels: u16,
    pub rate: u32,
    /// Numbers with a point, from -1 to 1. If not, they are whole ones.
    pub points: bool,
}

impl Form {
    /// The bytes of one moment. None if this can't be a sound.
    fn moment(self) -> Option<usize> {
        let known = if self.points { self.bits == 32 } else { [8, 16, 24, 32].contains(&self.bits) };
        let right = (1..=8).contains(&self.channels) && (4_000..=400_000).contains(&self.rate);
        (known && right).then(|| self.bits as usize / 8 * self.channels as usize)
    }

    /// Where this many milliseconds are in the bytes.
    pub fn place(self, at: u32) -> usize {
        (at as u64 * self.rate as u64 / 1000) as usize * self.moment().unwrap_or(0)
    }

    /// One number as 16 bits. Nobody hears the smallest part of a larger one.
    fn number(self, b: &[u8]) -> i16 {
        match (self.bits, self.points) {
            (8, _) => (b[0] as i16 - 128) << 8,
            (32, true) => (f32::from_le_bytes([b[0], b[1], b[2], b[3]]) * 32767.0) as i16,
            _ => i16::from_le_bytes([b[b.len() - 2], b[b.len() - 1]]),
        }
    }
}

/// The part of a sound that plays, in milliseconds from its start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub from: u32,
    pub to: u32,
}

/// What of a part the user holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Start,
    /// All of it, so it moves and stays as long as it is.
    Middle,
    End,
}

impl Part {
    /// For a new file: from where the sound begins.
    fn first(begins: u32, long: u32) -> Part {
        Part { from: begins, to: begins.saturating_add(AT_FIRST) }.inside(long)
    }

    /// The same in a file that is this long. Never too long, and never too short to hear.
    pub fn inside(self, long: u32) -> Part {
        let least = SHORTEST.min(long);
        let from = self.from.min(long - least);
        Part { from, to: self.to.clamp(from + least, (from + LONGEST).min(long)) }
    }

    /// Pulled to here. The other end stays, and only comes along when the part would get too long or too short.
    pub fn pulled(self, hold: Hold, to: i64, long: u32) -> Part {
        let least = SHORTEST.min(long);
        let to = |least: u32, most: u32| to.clamp(least as i64, most as i64) as u32;
        match hold {
            Hold::Start => Part { from: to(0, long - least), ..self }.inside(long),
            Hold::End => {
                let to = to(least, long);
                Part { from: self.from.clamp(to.saturating_sub(LONGEST), to - least), to }
            }
            Hold::Middle => {
                let len = (self.to - self.from).min(long);
                let from = to(0, long - len);
                Part { from, to: from + len }
            }
        }
    }

    /// "5 s, from 0:12".
    pub fn say(self, long: u32) -> String {
        let seconds = |ms: u32| match (ms + 50) / 100 {
            tenths if tenths % 10 == 0 => format!("{} s", tenths / 10),
            tenths => format!("{}.{} s", tenths / 10, tenths % 10),
        };
        let len = seconds(self.to - self.from);
        match self.from {
            0 if self.to >= long => format!("All of it, {len}"),
            0..50 => format!("The first {len}"),
            from if long < 60_000 => format!("{len}, from {}", seconds(from)),
            from => format!("{len}, from {}:{:02}", from / 60_000, from / 1000 % 60),
        }
    }
}

/// What TaDock knows about the user's own sound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Own {
    /// How long the file is, in milliseconds. Ten minutes at most.
    pub long: u32,
    pub part: Part,
    /// How loud every piece of it is, for its drawing.
    pub bars: Vec<u32>,
}

impl Own {
    /// The same line that `to_string` makes. None if something is wrong with it.
    pub fn read(line: &str) -> Option<Own> {
        let mut words = line.split(' ');
        let mut next = || words.next()?.parse::<u32>().ok();
        let (long, from, to) = (next()?, next()?, next()?);
        let bars = words.next()?.chars().map(|c| c.to_digit(HIGHEST + 1)).collect::<Option<Vec<u32>>>()?;
        let right = long > 0 && long <= READ && from < to && bars.len() == BARS && words.next().is_none();
        right.then(|| Own { long, part: Part { from, to }.inside(long), bars })
    }
}

impl fmt::Display for Own {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        write!(out, "{} {} {} ", self.long, self.part.from, self.part.to)?;
        self.bars
            .iter()
            .try_for_each(|bar| write!(out, "{}", char::from_digit(*bar, HIGHEST + 1).unwrap_or('0')))
    }
}

/// Listens to a sound while it's read, piece by piece, and remembers how loud it was.
pub struct Listener {
    form: Form,
    moment: usize,
    /// The loudest number in every hundredth of a second.
    loud: Vec<u16>,
    now: u16,
    moments: u64,
    /// A piece can end in the middle of a moment.
    left: Vec<u8>,
}

impl Listener {
    pub fn new(form: Form) -> Option<Listener> {
        let moment = form.moment()?;
        Some(Listener { form, moment, loud: Vec::new(), now: 0, moments: 0, left: Vec::new() })
    }

    /// False if it heard enough.
    pub fn hear(&mut self, piece: &[u8]) -> bool {
        let mut left = std::mem::take(&mut self.left);
        left.extend(piece);
        let each = self.form.bits as usize / 8;
        for moment in left.chunks_exact(self.moment) {
            let loudest = moment.chunks_exact(each).map(|b| self.form.number(b).unsigned_abs()).max();
            self.now = self.now.max(loudest.unwrap_or(0));
            self.moments += 1;
            if self.moments * 100 / self.form.rate as u64 > self.loud.len() as u64 {
                self.loud.push(std::mem::take(&mut self.now));
            }
        }
        self.left = left.split_off(left.len() / self.moment * self.moment);
        self.long() < READ
    }

    fn long(&self) -> u32 {
        (self.moments * 1000 / self.form.rate as u64).min(READ as u64) as u32
    }

    /// None if there was nothing to hear.
    pub fn done(mut self) -> Option<Own> {
        self.loud.push(self.now);
        let (long, most) = (self.long(), *self.loud.iter().max()? as f32);
        if long < 50 || most < 60.0 {
            return None;
        }
        let quiet = self.loud.iter().position(|loud| *loud as f32 > most * 0.03).unwrap_or(0) as u32 * 10;
        // Ears hear a sound that is half as strong as only a little quieter.
        let high = |loud: u16| ((loud as f32 / most).sqrt() * HIGHEST as f32).round() as u32;
        let count = self.loud.len();
        let bar = |i: usize| {
            let from = (i * count / BARS).min(count - 1);
            let to = ((i + 1) * count / BARS).clamp(from + 1, count);
            high(self.loud[from..to].iter().copied().max().unwrap_or(0))
        };
        Some(Own {
            long,
            part: Part::first(quiet.saturating_sub(20), long),
            bars: (0..BARS).map(bar).collect(),
        })
    }
}

/// Makes a WAV file of a part of a sound. Where it was cut, it starts and ends softly.
pub fn cut(form: Form, data: &[u8], cut_start: bool, cut_end: bool) -> Option<Vec<u8>> {
    let moment = form.moment()?;
    let mut numbers: Vec<i16> = data
        .chunks_exact(moment)
        .flat_map(|m| m.chunks_exact(form.bits as usize / 8))
        .map(|b| form.number(b))
        .collect();
    let (channels, count) = (form.channels as usize, numbers.len() / form.channels as usize);
    if count == 0 {
        return None;
    }
    let mut soften = |moments: usize, end: bool| {
        for i in 0..moments {
            let place = if end { count - 1 - i } else { i };
            let loud = i as f32 / moments as f32;
            numbers[place * channels..][..channels].iter_mut().for_each(|n| *n = (*n as f32 * loud) as i16);
        }
    };
    let rate = form.rate as usize;
    if cut_start {
        soften((rate / 100).min(count / 4), false);
    }
    if cut_end {
        soften((rate / 2).min(count / 4), true);
    }
    let bytes: Vec<u8> = numbers.iter().flat_map(|n| n.to_le_bytes()).collect();
    Some(file(&bytes, form.channels, form.rate))
}

fn file(data: &[u8], channels: u16, rate: u32) -> Vec<u8> {
    let (size, step) = (data.len() as u32, 2 * channels);
    let mut out = Vec::with_capacity(44 + data.len());
    out.extend(b"RIFF");
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1, channels].map(u16::to_le_bytes).concat()); // plain numbers
    out.extend([rate, rate * step as u32].map(u32::to_le_bytes).concat());
    out.extend([step, 16].map(u16::to_le_bytes).concat());
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    out.extend(data);
    out
}

/// What is in a WAV file.
struct Wav {
    /// 1 is plain numbers, 3 is numbers with a point.
    kind: u16,
    bits: u16,
    channels: u16,
    rate: u32,
    in_a_second: u32,
    /// Where the sound itself is.
    data: Range<usize>,
}

/// None if this isn't a WAV file.
fn look(wav: &[u8]) -> Option<Wav> {
    if wav.get(..4)? != b"RIFF" || wav.get(8..12)? != b"WAVE" {
        return None;
    }
    let two = |at: usize| Some(u16::from_le_bytes(wav.get(at..at + 2)?.try_into().ok()?));
    let four = |at: usize| Some(u32::from_le_bytes(wav.get(at..at + 4)?.try_into().ok()?));
    let (mut at, mut how) = (12, None);
    loop {
        let (name, size, from) = (wav.get(at..at + 4)?, four(at + 4)? as usize, at + 8);
        if name == b"fmt " {
            let kind = match two(from)? {
                0xFFFE => two(from + 24)?, // the real kind is further down
                kind => kind,
            };
            how = Some((kind, two(from + 14)?, two(from + 2)?, four(from + 4)?, four(from + 8)?));
        } else if name == b"data" {
            let (kind, bits, channels, rate, in_a_second) = how?;
            let data = from..from.saturating_add(size).min(wav.len());
            return Some(Wav { kind, bits, channels, rate, in_a_second, data });
        }
        at = from.checked_add(size)?.checked_add(size % 2)?;
    }
}

/// The sound in a WAV file. None if it isn't one that this can read.
pub fn open(wav: &[u8]) -> Option<(Form, &[u8])> {
    let Wav { kind, bits, channels, rate, data, .. } = look(wav)?;
    let form = Form { bits: bits as u32, channels, rate, points: kind == 3 };
    (matches!(kind, 1 | 3) && form.moment().is_some()).then(|| (form, &wav[data]))
}

/// How long a WAV file plays, in seconds. None if it doesn't say.
pub fn seconds(wav: &[u8]) -> Option<f32> {
    let Wav { in_a_second, data, .. } = look(wav)?;
    (in_a_second > 0).then(|| data.len() as f32 / in_a_second as f32)
}

/// Makes a WAV file quieter: 100 is as it was, 0 is silent. None if it isn't a WAV that this can read.
pub fn at_volume(mut wav: Vec<u8>, volume: u32) -> Option<Vec<u8>> {
    let Wav { kind, bits, data, .. } = look(&wav)?;
    // Ears hear steps like this as even ones.
    let loud = (volume.min(100) as f32 / 100.0).powi(2);
    let data = &mut wav[data];
    match (kind, bits) {
        (1, 8) => data.iter_mut().for_each(|b| *b = (128.0 + (*b as f32 - 128.0) * loud) as u8),
        (1, 16) => data.as_chunks_mut::<2>().0.iter_mut().for_each(|b| {
            *b = ((i16::from_le_bytes(*b) as f32 * loud) as i16).to_le_bytes();
        }),
        (1, 24) => data.as_chunks_mut::<3>().0.iter_mut().for_each(|b| {
            let whole = i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8;
            b.copy_from_slice(&((whole as f32 * loud) as i32).to_le_bytes()[..3]);
        }),
        (1, 32) => data.as_chunks_mut::<4>().0.iter_mut().for_each(|b| {
            *b = ((i32::from_le_bytes(*b) as f64 * loud as f64) as i32).to_le_bytes();
        }),
        (3, 32) => data.as_chunks_mut::<4>().0.iter_mut().for_each(|b| {
            *b = (f32::from_le_bytes(*b) * loud).to_le_bytes();
        }),
        _ => return None,
    }
    Some(wav)
}
