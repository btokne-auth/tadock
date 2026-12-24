//! Reads the text in a picture, with the text reader that comes with Windows. Nothing leaves the laptop.
//!
//! That reader takes a lot of memory, and Windows keeps it for as long as the app runs. So TaDock
//! starts a second copy of itself that reads one picture and closes, and the cat stays light.

use std::io::{Read, Write, stdin};
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio, exit};
use std::time::Duration;
use tadock_core::snap::Piece;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::core::Result;
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

/// `TaDock.exe --read` is the second copy.
pub const READ: &str = "--read";
/// It never takes longer than this.
const LONGEST: Duration = Duration::from_secs(20);
/// Windows reads best when words are about this many pixels high.
const GOOD_HEIGHT: f32 = 36.0;
/// Larger pictures than this take too long.
const MOST_PIXELS: f32 = 12_000_000.0;
/// Room around the text. Letters that touch the edge are often skipped.
const MARGIN: usize = 24;

/// A piece of the screen. Every pixel is blue, green, red, and one that isn't used.
pub struct Shot {
    pub w: usize,
    pub h: usize,
    pub pixels: Vec<u8>,
}

/// Rows of words with their place in the picture. None if Windows can't read here.
pub type Words = Option<Vec<Vec<Piece>>>;

/// Lets the second copy read a picture. This waits for the answer, so don't call it from the window.
pub fn ask(shot: &Shot) -> Words {
    let mut helper = Command::new(std::env::current_exe().ok()?)
        .arg(READ)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .ok()?;
    let mut to = helper.stdin.take()?;
    let size = [(shot.w as u32).to_le_bytes(), (shot.h as u32).to_le_bytes()].concat();
    let sent = to.write_all(&size).and_then(|()| to.write_all(&shot.pixels));
    drop(to); // that was everything
    let answer = helper.wait_with_output().ok()?;
    (sent.is_ok() && answer.status.success()).then(|| from_text(&String::from_utf8_lossy(&answer.stdout)))
}

/// What the second copy does: a picture comes in, and the words go out.
pub fn serve() {
    std::thread::spawn(|| {
        std::thread::sleep(LONGEST);
        exit(1);
    });
    let answer = receive().map_err(|e| e.to_string()).and_then(|shot| read(&shot).map_err(|e| e.to_string()));
    match answer {
        Ok(words) => print!("{}", to_text(&words)),
        Err(why) => {
            eprintln!("{why}");
            exit(1);
        }
    }
}

fn receive() -> std::io::Result<Shot> {
    let mut from = stdin().lock();
    let mut number = || {
        let mut bytes = [0; 4];
        from.read_exact(&mut bytes).map(|()| u32::from_le_bytes(bytes) as usize)
    };
    let (w, h) = (number()?, number()?);
    let mut pixels = Vec::new();
    from.read_to_end(&mut pixels)?;
    if w == 0 || h == 0 || Some(pixels.len()) != w.checked_mul(h).and_then(|n| n.checked_mul(4)) {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    Ok(Shot { w, h, pixels })
}

/// One word per line, with its place in front. An empty line after every row.
fn to_text(rows: &[Vec<Piece>]) -> String {
    let word = |p: &Piece| format!("{} {} {} {} {}\n", p.x, p.y, p.w, p.h, p.text);
    rows.iter().map(|row| row.iter().map(word).collect::<String>() + "\n").collect()
}

fn from_text(text: &str) -> Vec<Vec<Piece>> {
    let word = |line: &str| {
        let mut parts = line.splitn(5, ' ');
        let mut number = || parts.next()?.parse::<f32>().ok();
        let (x, y, w, h) = (number()?, number()?, number()?, number()?);
        Some(Piece { text: parts.next()?.into(), x, y, w, h })
    };
    text.split("\n\n")
        .map(|row| row.lines().filter_map(word).collect())
        .filter(|r: &Vec<_>| !r.is_empty())
        .collect()
}

pub fn read(shot: &Shot) -> Result<Vec<Vec<Piece>>> {
    let page = Page::new(shot);
    let engine = engine()?;
    let largest = OcrEngine::MaxImageDimension()? as f32 - 2.0 * MARGIN as f32;
    let most = (largest / shot.w.max(shot.h) as f32).min((MOST_PIXELS / (shot.w * shot.h) as f32).sqrt());

    // Letters on a screen are small for it. Read once at double size, see how high the words
    // really are, and read again if another size is better.
    let zoom = most.min(2.0);
    let first = recognize(&engine, &page, zoom)?;
    let mut heights: Vec<f32> = first.iter().flatten().map(|word| word.h).collect();
    heights.sort_by(f32::total_cmp);
    let Some(usual) = heights.get(heights.len() / 2) else { return Ok(first) };
    let better = (GOOD_HEIGHT / usual.max(1.0)).clamp(0.5, 6.0).min(most);
    if (0.8..1.25).contains(&(better / zoom)) {
        return Ok(first);
    }
    let second = recognize(&engine, &page, better)?;
    let letters =
        |rows: &[Vec<Piece>]| rows.iter().flatten().map(|word| word.text.chars().count()).sum::<usize>();
    Ok(if letters(&second) * 10 >= letters(&first) * 9 { second } else { first })
}

/// English if it's there, because it reads Taglish best. If not, the one for the user's own language.
fn engine() -> Result<OcrEngine> {
    let languages = OcrEngine::AvailableRecognizerLanguages()?;
    let is_english = |tag: Result<windows::core::HSTRING>| tag.is_ok_and(|t| t.to_string().starts_with("en"));
    match languages.into_iter().find(|language| is_english(language.LanguageTag())) {
        Some(english) => OcrEngine::TryCreateFromLanguage(&english),
        None => OcrEngine::TryCreateFromUserProfileLanguages(),
    }
}

fn recognize(engine: &OcrEngine, page: &Page, zoom: f32) -> Result<Vec<Vec<Piece>>> {
    let (pixels, w, h) = page.zoomed(zoom);
    let writer = DataWriter::new()?;
    writer.WriteBytes(&pixels)?;
    let picture = SoftwareBitmap::CreateCopyFromBuffer(
        &writer.DetachBuffer()?,
        BitmapPixelFormat::Bgra8,
        w as i32,
        h as i32,
    )?;
    let mut rows = Vec::new();
    for line in engine.RecognizeAsync(&picture)?.join()?.Lines()? {
        let mut row = Vec::new();
        for word in line.Words()? {
            let place = word.BoundingRect()?;
            row.push(Piece {
                text: word.Text()?.to_string(),
                x: (place.X - MARGIN as f32) / zoom,
                y: (place.Y - MARGIN as f32) / zoom,
                w: place.Width / zoom,
                h: place.Height / zoom,
            });
        }
        rows.push(row);
    }
    Ok(rows)
}

/// The picture in shades of grey, always dark letters on light paper.
struct Page {
    w: usize,
    h: usize,
    grey: Vec<u8>,
    /// The most common shade.
    paper: u8,
}

impl Page {
    fn new(shot: &Shot) -> Page {
        let shade = |p: &[u8]| ((p[0] as u32 * 29 + p[1] as u32 * 150 + p[2] as u32 * 77) >> 8) as u8;
        let mut grey: Vec<u8> = shot.pixels.chunks_exact(4).map(shade).collect();
        let mut count = [0u32; 256];
        grey.iter().for_each(|g| count[*g as usize] += 1);
        let mut paper = (0..=255).max_by_key(|g| count[*g as usize]).unwrap_or(255);
        if paper < 128 {
            grey.iter_mut().for_each(|g| *g = 255 - *g);
            paper = 255 - paper;
        }
        Page { w: shot.w, h: shot.h, grey, paper }
    }

    /// Bigger or smaller, with some paper around it.
    fn zoomed(&self, zoom: f32) -> (Vec<u8>, usize, usize) {
        let size = |side: usize| ((side as f32 * zoom) as usize).max(1);
        let (inner_w, inner_h) = (size(self.w), size(self.h));
        let (w, h) = (inner_w + 2 * MARGIN, inner_h + 2 * MARGIN);
        let mut out = vec![self.paper; w * h * 4];
        // For every new pixel: the two old ones around it, and how far it is between them (0 to 256).
        let between = |new: usize, side: usize| {
            let at = ((new as f32 + 0.5) / zoom - 0.5).clamp(0.0, (side - 1) as f32);
            let first = at as usize;
            (first, (first + 1).min(side - 1), ((at - first as f32) * 256.0) as u32)
        };
        let columns: Vec<_> = (0..inner_w).map(|x| between(x, self.w)).collect();
        for y in 0..inner_h {
            let (above, below, down) = between(y, self.h);
            let (above, below) =
                (&self.grey[above * self.w..][..self.w], &self.grey[below * self.w..][..self.w]);
            let row = &mut out[((y + MARGIN) * w + MARGIN) * 4..][..inner_w * 4];
            for (pixel, (left, right, along)) in row.chunks_exact_mut(4).zip(&columns) {
                let mix = |line: &[u8]| line[*left] as u32 * (256 - along) + line[*right] as u32 * along;
                pixel.fill(((mix(above) * (256 - down) + mix(below) * down) >> 16) as u8);
            }
        }
        out.iter_mut().skip(3).step_by(4).for_each(|see_through| *see_through = 255);
        (out, w, h)
    }
}
