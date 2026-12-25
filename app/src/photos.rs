//! The picture tools that come with Windows. They open PNG, JPG and most other kinds, and write JPG.

use crate::convert::Why;
use std::ptr::null;
use tadock_core::convert::{Picture, look_at_jpg};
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
            let source = self.changed(&source, &GUID_WICPixelFormat32bppRGBA)?;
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

    unsafe fn changed(&self, source: &IWICBitmapSource, to: &GUID) -> Result<IWICFormatConverter> {
        unsafe {
            let change = self.0.CreateFormatConverter()?;
            let (how, kind) = (WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom);
            change.Initialize(source, to, how, None, 0.0, kind)?;
            Ok(change)
        }
    }

    /// Whatever is see-through becomes white, because a JPG can't have that.
    pub fn jpg(&self, picture: Picture) -> std::result::Result<Vec<u8>, Failed> {
        unsafe { self.packed(&picture.solid()) }.map_err(other)
    }

    unsafe fn source(&self, picture: &Picture) -> Result<IWICBitmapSource> {
        let (w, h, kind) = (picture.w as u32, picture.h as u32, &GUID_WICPixelFormat32bppRGBA);
        unsafe { self.0.CreateBitmapFromMemory(w, h, kind, w * 4, &picture.pixels)?.cast() }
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
            frame.WriteSource(&self.changed(&self.source(picture)?, &kind)?, null())?;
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
