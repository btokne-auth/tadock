//! The PDF tools that come with Windows. They turn the pages of a PDF into pictures, and with the text
//! reader, a scanned page back into words.

use crate::convert::Why;
use crate::pinned::Pixels;
use crate::reader::{Shot, read as read_shot};
use tadock_core::snap::Piece;
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapEncoder, BitmapPixelFormat, BitmapTransform, ColorManagementMode,
    ExifOrientationMode,
};
use windows::Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream};
use windows::core::{HRESULT, Result};

/// Dots per inch. Sharp enough to print, and good for reading small letters.
const DOTS: f32 = 200.0;
/// How wide a page is asked for once, to see how wide it really gets.
const TRY: f32 = 400.0;
const WRONG_PASSWORD: HRESULT = HRESULT(0x8007_052B_u32 as i32);
/// "Class not registered": this part of Windows isn't there.
const NOT_THERE: HRESULT = HRESULT(0x8004_0154_u32 as i32);

pub struct Pages {
    document: PdfDocument,
    /// Windows makes pages larger on a screen with zoom: at 125%, 1.25 pixels for each one that was asked for.
    zoom: f32,
}

impl Pages {
    pub fn open(bytes: &[u8]) -> std::result::Result<Pages, (Why, String)> {
        let open = || {
            let stream = InMemoryRandomAccessStream::new()?;
            let writer = DataWriter::CreateDataWriter(&stream)?;
            writer.WriteBytes(bytes)?;
            writer.StoreAsync()?.join()?;
            writer.DetachStream()?;
            stream.Seek(0)?;
            PdfDocument::LoadFromStreamAsync(&stream)?.join()
        };
        let document = open().map_err(|why| {
            let kind = match why.code() {
                WRONG_PASSWORD => Why::Locked,
                NOT_THERE => Why::NoPages,
                _ => Why::Damaged,
            };
            (kind, format!("{:08X} {}", why.code().0, why.message()))
        })?;
        let mut pages = Pages { document, zoom: 1.0 };
        // If the first page can't be drawn, the others may get too large. They still work.
        if let Ok(shot) = pages.shot(0, TRY) {
            pages.zoom = (shot.w as f32 / TRY).clamp(0.5, 8.0);
        }
        Ok(pages)
    }

    pub fn count(&self) -> Result<usize> {
        Ok(self.document.PageCount()? as usize)
    }

    /// How large a page is, 96 dots in an inch.
    pub fn size(&self, page: usize) -> Result<(f32, f32)> {
        let size = self.document.GetPage(page as u32)?.Size()?;
        Ok((size.Width.max(1.0), size.Height.max(1.0)))
    }

    /// A page as a PNG picture, or as a BMP one, which is a lot faster.
    fn draw(&self, page: usize, wide: f32, fast: bool) -> Result<InMemoryRandomAccessStream> {
        let page = self.document.GetPage(page as u32)?;
        let options = PdfPageRenderOptions::new()?;
        options.SetDestinationWidth((wide / self.zoom).round().max(1.0) as u32)?;
        if fast {
            options.SetBitmapEncoderId(BitmapEncoder::BmpEncoderId()?)?;
        }
        let stream = InMemoryRandomAccessStream::new()?;
        page.RenderWithOptionsToStreamAsync(&stream, &options)?.join()?;
        Ok(stream)
    }

    /// Large enough to print. A page as large as a poster stays within reason.
    fn print(&self, page: usize) -> Result<InMemoryRandomAccessStream> {
        self.draw(page, (self.size(page)?.0 / 96.0 * DOTS).min(6000.0), false)
    }

    pub fn png(&self, page: usize) -> Result<Vec<u8>> {
        let stream = self.print(page)?;
        let size = stream.Size()? as u32;
        let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        reader.LoadAsync(size)?.join()?;
        let mut bytes = vec![0; size as usize];
        reader.ReadBytes(&mut bytes)?;
        Ok(bytes)
    }

    fn shot(&self, page: usize, wide: f32) -> Result<Shot> {
        let draw = |fast| self.draw(page, wide, fast).and_then(|stream| shot(&stream));
        draw(true).or_else(|_| draw(false))
    }

    /// A page that is this wide, for the screen.
    pub fn pixels(&self, page: usize, wide: f32) -> Result<Pixels> {
        let Shot { w, h, pixels } = self.shot(page, wide)?;
        let mut picture = Pixels::new(w as u32, h as u32);
        for (new, old) in picture.make_mut_slice().iter_mut().zip(pixels.as_chunks::<4>().0) {
            (new.r, new.g, new.b) = (old[2], old[1], old[0]);
        }
        Ok(picture)
    }

    /// The words on a page that is only a picture. The places are in points, 72 in an inch.
    pub fn words(&self, page: usize) -> Result<Vec<Vec<Piece>>> {
        let shot = shot(&self.print(page)?)?;
        let points = self.size(page)?.0 * 0.75 / shot.w.max(1) as f32;
        let mut rows = read_shot(&shot)?;
        for word in rows.iter_mut().flatten() {
            (word.x, word.y) = (word.x * points, word.y * points);
            (word.w, word.h) = (word.w * points, word.h * points);
        }
        Ok(rows)
    }
}

/// The pixels of a picture, blue first.
fn shot(stream: &InMemoryRandomAccessStream) -> Result<Shot> {
    stream.Seek(0)?;
    let picture = BitmapDecoder::CreateAsync(stream)?.join()?;
    let pixels = picture
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Ignore,
            &BitmapTransform::new()?,
            ExifOrientationMode::IgnoreExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )?
        .join()?
        .DetachPixelData()?;
    let (w, h) = (picture.PixelWidth()? as usize, picture.PixelHeight()? as usize);
    Ok(Shot { w, h, pixels: pixels.to_vec() })
}
