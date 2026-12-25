//! TaDock's own sounds, and how loud a sound is. Everything is a WAV file in memory.

use std::f32::consts::TAU;
use std::ops::Range;

const RATE: u32 = 44_100;
/// A sound that the user picked never plays longer than this, in seconds.
const LONGEST: usize = 15;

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
            Sound::Meow => (meow(), 0.35),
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

/// A voice that goes up and down, through a mouth that opens and closes: "mi-a-ow".
fn meow() -> Vec<f32> {
    const LONG: f32 = 0.62;
    let between = |points: &[(f32, f32)], at: f32| {
        let next = points.iter().position(|(x, _)| *x >= at).unwrap_or(points.len() - 1).max(1);
        let ((x0, y0), (x1, y1)) = (points[next - 1], points[next]);
        y0 + (y1 - y0) * ((at - x0) / (x1 - x0)).clamp(0.0, 1.0)
    };
    let mut turn = 0.0f32;
    (0..(LONG * RATE as f32) as usize)
        .map(|i| {
            let at = i as f32 / RATE as f32 / LONG;
            let shake = 1.0 + 0.012 * (TAU * 6.0 * at * LONG).sin();
            let pitch = shake * between(&[(0.0, 480.0), (0.3, 720.0), (0.6, 640.0), (1.0, 400.0)], at);
            turn = (turn + pitch / RATE as f32).fract();
            // Where the mouth makes the voice louder.
            let low = between(&[(0.0, 450.0), (0.35, 1100.0), (0.65, 1000.0), (1.0, 500.0)], at);
            let high = between(&[(0.0, 2600.0), (0.35, 1900.0), (0.65, 1500.0), (1.0, 900.0)], at);
            let loud = between(&[(0.0, 0.0), (0.12, 0.8), (0.4, 1.0), (0.75, 0.7), (1.0, 0.0)], at);
            let voice = |n: f32| {
                let near = |middle: f32, wide: f32| (-((pitch * n - middle) / wide).powi(2)).exp();
                (near(low, 380.0) + 0.5 * near(high, 420.0) + 0.04) / n.sqrt() * (TAU * turn * n).sin()
            };
            loud * (1..=9).map(|n| voice(n as f32)).sum::<f32>()
        })
        .collect()
}

fn wav(samples: &[f32], loud: f32) -> Vec<u8> {
    let most = samples.iter().fold(0.001f32, |most, s| most.max(s.abs()));
    let data: Vec<u8> =
        samples.iter().flat_map(|s| ((s / most * loud * 32767.0) as i16).to_le_bytes()).collect();
    file(&data, 1, RATE)
}

/// Makes a WAV file from what Windows read in a sound file: plain numbers of 8 to 32 bits, one for every
/// channel in turn. A whole song gets cut, and its end fades out.
pub fn from_pcm(mut data: Vec<u8>, bits: u32, channels: u16, rate: u32) -> Option<Vec<u8>> {
    match bits {
        8 => data = data.into_iter().flat_map(|b| ((b as i16 - 128) << 8).to_le_bytes()).collect(),
        16 => {}
        // Nobody hears the smallest part of a larger number.
        24 | 32 => {
            let each = bits as usize / 8;
            data = data.chunks_exact(each).flat_map(|b| [b[each - 2], b[each - 1]]).collect();
        }
        _ => return None,
    }
    let step = 2 * channels as usize;
    if data.len() < step || channels == 0 || channels > 8 || !(4_000..=400_000).contains(&rate) {
        return None;
    }
    let second = rate as usize * step;
    if data.len() > LONGEST * second {
        data.truncate(LONGEST * second);
        let from = (LONGEST - 1) * second;
        for (i, b) in data[from..].as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let left = 1.0 - (i * 2) as f32 / second as f32;
            *b = ((i16::from_le_bytes(*b) as f32 * left) as i16).to_le_bytes();
        }
    }
    data.truncate(data.len() / step * step);
    Some(file(&data, channels, rate))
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
            how = Some((kind, two(from + 14)?, four(from + 8)?));
        } else if name == b"data" {
            let (kind, bits, in_a_second) = how?;
            let data = from..from.saturating_add(size).min(wav.len());
            return Some(Wav { kind, bits, in_a_second, data });
        }
        at = from.checked_add(size)?.checked_add(size % 2)?;
    }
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
