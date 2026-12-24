//! The PDF tools that come with Windows. They turn the pages of a PDF into pictures, and with the text
//! reader, a scanned page back into words.

use crate::convert::Why;
use crate::reader::{Shot, read as read_shot};
use tadock_core::snap::Piece;
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, BitmapTransform, ColorManagementMode,
    ExifOrientationMode,
};
use windows::Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream};
use windows::core::{HRESULT, Result};

/// Dots per inch. Sharp enough to print, and good for reading small letters.
const DOTS: f32 = 200.0;
const WRONG_PASSWORD: HRESULT = HRESULT(0x8007_052B_u32 as i32);
/// "Class not registered": this part of Windows isn't there.
const NOT_THERE: HRESULT = HRESULT(0x8004_0154_u32 as i32);

pub struct Pages(PdfDocument);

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
        open().map(Pages).map_err(|why| {
            let kind = match why.code() {
                WRONG_PASSWORD => Why::Locked,
                NOT_THERE => Why::NoPages,
                _ => Why::Damaged,
            };
            (kind, format!("{:08X} {}", why.code().0, why.message()))
        })
    }

    pub fn count(&self) -> Result<usize> {
        Ok(self.0.PageCount()? as usize)
    }

    /// A page as a PNG picture.
    fn draw(&self, page: usize) -> Result<InMemoryRandomAccessStream> {
        let page = self.0.GetPage(page as u32)?;
        let options = PdfPageRenderOptions::new()?;
        // Windows counts 96 dots in an inch. A page as large as a poster stays within reason.
        let wide = (page.Size()?.Width / 96.0 * DOTS).clamp(1.0, 6000.0);
        options.SetDestinationWidth(wide as u32)?;
        let stream = InMemoryRandomAccessStream::new()?;
        page.RenderWithOptionsToStreamAsync(&stream, &options)?.join()?;
        Ok(stream)
    }

    pub fn png(&self, page: usize) -> Result<Vec<u8>> {
        let stream = self.draw(page)?;
        let size = stream.Size()? as u32;
        let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        reader.LoadAsync(size)?.join()?;
        let mut bytes = vec![0; size as usize];
        reader.ReadBytes(&mut bytes)?;
        Ok(bytes)
    }

    /// The words on a page that is only a picture. The places are in points, 72 in an inch.
    pub fn words(&self, page: usize) -> Result<Vec<Vec<Piece>>> {
        let stream = self.draw(page)?;
        stream.Seek(0)?;
        let picture = BitmapDecoder::CreateAsync(&stream)?.join()?;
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
        let points = self.0.GetPage(page as u32)?.Size()?.Width * 0.75 / w.max(1) as f32;
        let mut rows = read_shot(&Shot { w, h, pixels: pixels.to_vec() })?;
        for word in rows.iter_mut().flatten() {
            (word.x, word.y) = (word.x * points, word.y * points);
            (word.w, word.h) = (word.w * points, word.h * points);
        }
        Ok(rows)
    }
}
