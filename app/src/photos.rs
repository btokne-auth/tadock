//! The picture tools that come with Windows. They open PNG, JPG and most other kinds, write JPG, and find
//! the best colours for a GIF.

use crate::convert::Why;
use std::ptr::null;
use tadock_core::convert::{Picture, look_at_jpg, write_gif};
use windows::Win32::Foundation::HGLOBAL;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::StructuredStorage::{CreateStreamOnHGlobal, PROPBAG2};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, STREAM_SEEK_END,
    STREAM_SEEK_SET,
};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{Error, GUID, Interface, PWSTR, Result, w};

/// A picture with more pixels than this doesn't fit in the memory of an office laptop.
const MOST: usize = 100_000_000;
/// From 0 to 1. Nobody sees the difference to the original, and the file is a lot smaller.
const QUALITY: f32 = 0.92;

type Failed = (Why, String);
/// A few colours, and the number of one for every pixel.
type Few = (Vec<[u8; 4]>, Vec<u8>);

pub struct Tools(IWICImagingFactory);

impl Tools {
    pub fn new() -> std::result::Result<Tools, Failed> {
        let tools = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
        };
        tools.map(Tools).map_err(|why| (Why::Other, why.message()))
    }

    /// The first picture in a file, the right way up.
    pub fn open(&self, bytes: &[u8]) -> std::result::Result<Picture, Failed> {
        // Only photos need to be turned, and only those come with colours that others don't know.
        let jpg = look_at_jpg(bytes);
        let picture = unsafe { self.pixels(bytes, jpg.is_some()) };
        let picture = picture.map_err(cannot_open)?.ok_or((Why::TooBig, String::new()))?;
        Ok(picture.turned(jpg.map_or(1, |jpg| jpg.turned)))
    }

    /// Its width and height, without opening all of it.
    pub fn size(&self, bytes: &[u8]) -> std::result::Result<(usize, usize), Failed> {
        let size = unsafe {
            let (mut w, mut h) = (0, 0);
            self.first(bytes)
                .and_then(|frame| frame.GetSize(&mut w, &mut h))
                .map(|()| (w as usize, h as usize))
        };
        let (w, h) = size.map_err(cannot_open)?;
        let on_its_side = look_at_jpg(bytes).is_some_and(|jpg| jpg.turned >= 5);
        Ok(if on_its_side { (h, w) } else { (w, h) })
    }

    unsafe fn first(&self, bytes: &[u8]) -> Result<IWICBitmapFrameDecode> {
        unsafe {
            let stream = self.0.CreateStream()?;
            stream.InitializeFromMemory(bytes)?;
            self.0.CreateDecoderFromStream(&stream, null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)
        }
    }

    /// None if it's too large.
    unsafe fn pixels(&self, bytes: &[u8], photo: bool) -> Result<Option<Picture>> {
        unsafe {
            let frame = self.first(bytes)?;
            let (mut w, mut h) = (0, 0);
            frame.GetSize(&mut w, &mut h)?;
            let size = w as usize * h as usize;
            if size == 0 || size > MOST {
                return Ok(None);
            }
            let source = photo.then(|| self.usual_colours(&frame).ok()).flatten();
            let source = source.map_or_else(|| frame.cast(), Ok)?;
            let source = self.changed(&source, &GUID_WICPixelFormat32bppRGBA, None)?;
            let mut pixels = vec![0; size * 4];
            source.CopyPixels(null(), w * 4, &mut pixels)?;
            Ok(Some(Picture { w: w as usize, h: h as usize, pixels }))
        }
    }

    /// Newer phones save more colours than most screens show, with a note about what they mean. Without
    /// following that note, the photo would look pale.
    unsafe fn usual_colours(&self, frame: &IWICBitmapFrameDecode) -> Result<IWICBitmapSource> {
        unsafe {
            let mut note = [Some(self.0.CreateColorContext()?)];
            let mut count = 0;
            frame.GetColorContexts(&mut note, &mut count)?;
            if count == 0 {
                return frame.cast();
            }
            let usual = self.0.CreateColorContext()?;
            usual.InitializeFromExifColorSpace(1)?; // sRGB
            let change = self.0.CreateColorTransformer()?;
            change.Initialize(frame, note[0].as_ref(), &usual, &GUID_WICPixelFormat32bppBGRA)?;
            change.cast()
        }
    }

    unsafe fn changed(
        &self,
        source: &IWICBitmapSource,
        to: &GUID,
        colours: Option<&IWICPalette>,
    ) -> Result<IWICFormatConverter> {
        unsafe {
            let change = self.0.CreateFormatConverter()?;
            // Fewer colours look better with some noise, instead of large flat spots.
            let how =
                if colours.is_some() { WICBitmapDitherTypeErrorDiffusion } else { WICBitmapDitherTypeNone };
            change.Initialize(source, to, how, colours, 50.0, WICBitmapPaletteTypeCustom)?;
            Ok(change)
        }
    }

    /// Whatever is see-through becomes white, because a JPG can't have that.
    pub fn jpg(&self, picture: Picture) -> std::result::Result<Vec<u8>, Failed> {
        unsafe { self.packed(&picture.solid()) }.map_err(other)
    }

    pub fn gif(&self, picture: Picture) -> std::result::Result<Vec<u8>, Failed> {
        let picture = picture.there_or_not();
        let (colours, numbers) = self.colours(&picture)?;
        write_gif(picture.w, picture.h, &colours, &numbers).ok_or((Why::TooBig, String::new()))
    }

    /// The colours for a GIF, 256 at most, and which of them every pixel gets.
    pub fn colours(&self, picture: &Picture) -> std::result::Result<Few, Failed> {
        match picture.few_colours() {
            Some(few) => Ok(few),
            None => unsafe { self.fewer_colours(picture) }.map_err(other),
        }
    }

    unsafe fn source(&self, picture: &Picture) -> Result<IWICBitmapSource> {
        let (w, h, kind) = (picture.w as u32, picture.h as u32, &GUID_WICPixelFormat32bppRGBA);
        unsafe { self.0.CreateBitmapFromMemory(w, h, kind, w * 4, &picture.pixels)?.cast() }
    }

    /// The 256 colours that suit it best, and which of them every pixel gets.
    unsafe fn fewer_colours(&self, picture: &Picture) -> Result<Few> {
        let clear = |pixel: &[u8]| pixel[3] == 0;
        let some_clear = picture.pixels.chunks_exact(4).any(clear);
        unsafe {
            let source = self.source(&picture.clone().solid())?;
            let best = self.0.CreatePalette()?;
            best.InitializeFromBitmap(&source, if some_clear { 255 } else { 256 }, false)?;
            let (mut list, mut count) = ([0u32; 256], 0);
            best.GetColors(&mut list, &mut count)?;
            let split = |colour: &u32| {
                let [_, r, g, b] = colour.to_be_bytes();
                [r, g, b, 255]
            };
            let mut colours: Vec<[u8; 4]> = list[..count as usize].iter().map(split).collect();
            let mut numbers = vec![0; picture.w * picture.h];
            let new = self.changed(&source, &GUID_WICPixelFormat8bppIndexed, Some(&best))?;
            new.CopyPixels(null(), picture.w as u32, &mut numbers)?;
            if some_clear {
                let last = colours.len() as u8;
                colours.push([0; 4]);
                let pixels = numbers.iter_mut().zip(picture.pixels.chunks_exact(4));
                pixels.filter(|(_, pixel)| clear(pixel)).for_each(|(number, _)| *number = last);
            }
            Ok((colours, numbers))
        }
    }

    unsafe fn packed(&self, picture: &Picture) -> Result<Vec<u8>> {
        unsafe {
            let out = CreateStreamOnHGlobal(HGLOBAL::default(), true)?;
            let file = self.0.CreateEncoder(&GUID_ContainerFormatJpeg, null())?;
            file.Initialize(&out, WICBitmapEncoderNoCache)?;
            let (mut frame, mut wishes) = (None, None);
            file.CreateNewFrame(&mut frame, &mut wishes)?;
            let frame = frame.expect("Windows always gives one if there was no error");
            if let Some(wishes) = &wishes {
                let name = PWSTR(w!("ImageQuality").0.cast_mut());
                wishes.Write(
                    1,
                    &PROPBAG2 { pstrName: name, ..PROPBAG2::default() },
                    &VARIANT::from(QUALITY),
                )?;
            }
            frame.Initialize(wishes.as_ref())?;
            frame.SetSize(picture.w as u32, picture.h as u32)?;
            let mut kind = GUID_WICPixelFormat24bppBGR;
            frame.SetPixelFormat(&mut kind)?;
            frame.WriteSource(&self.changed(&self.source(picture)?, &kind, None)?, null())?;
            frame.Commit()?;
            file.Commit()?;
            let mut size = 0;
            out.Seek(0, STREAM_SEEK_END, Some(&mut size))?;
            out.Seek(0, STREAM_SEEK_SET, None)?;
            let (mut bytes, mut read) = (vec![0; size as usize], 0);
            out.Read(bytes.as_mut_ptr().cast(), size as u32, Some(&mut read)).ok()?;
            bytes.truncate(read as usize);
            Ok(bytes)
        }
    }
}

fn cannot_open(why: Error) -> Failed {
    (Why::NoPicture, format!("{:08X} {}", why.code().0, why.message()))
}

fn other(why: Error) -> Failed {
    (Why::Other, format!("{:08X} {}", why.code().0, why.message()))
}
