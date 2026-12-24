//! The picture in memory that Slint draws into and Windows shows.

use slint::platform::software_renderer::{PremultipliedRgbaColor, TargetPixel};
use std::mem::{size_of, zeroed};
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::Gdi::*;

/// One pixel, in the order Windows wants it.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Pixel {
    b: u8,
    g: u8,
    r: u8,
    a: u8,
}

impl Pixel {
    /// `keep` is how much of the light stays, out of 256.
    pub fn darken(&mut self, keep: u32) {
        let less = |c: u8| ((c as u32 * keep) >> 8) as u8;
        (self.b, self.g, self.r) = (less(self.b), less(self.g), less(self.r));
    }

    pub fn bytes(self) -> [u8; 4] {
        [self.b, self.g, self.r, self.a]
    }
}

impl TargetPixel for Pixel {
    fn blend(&mut self, top: PremultipliedRgbaColor) {
        let keep = 255 - top.alpha as u32;
        let mix = |under: u8, over: u8| ((under as u32 * keep + 127) / 255 + over as u32).min(255) as u8;
        self.b = mix(self.b, top.blue);
        self.g = mix(self.g, top.green);
        self.r = mix(self.r, top.red);
        self.a = mix(self.a, top.alpha);
    }
    fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { b, g, r, a: 255 }
    }
    fn background() -> Self {
        Self::default() // fully see-through
    }
}

pub struct Picture {
    pub dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    pixels: *mut Pixel,
    pub w: i32,
    pub h: i32,
}

impl Picture {
    pub fn new(w: i32, h: i32) -> Self {
        unsafe {
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = w;
            info.bmiHeader.biHeight = -h; // first row on top
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            info.bmiHeader.biCompression = BI_RGB;
            let mut pixels = null_mut();
            let dc = CreateCompatibleDC(null_mut());
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
            assert!(!bitmap.is_null(), "Windows could not make a {w} x {h} picture");
            let before = SelectObject(dc, bitmap);
            Self { dc, bitmap, before, pixels: pixels.cast(), w, h }
        }
    }

    pub fn pixels(&mut self) -> &mut [Pixel] {
        unsafe { std::slice::from_raw_parts_mut(self.pixels, (self.w * self.h) as usize) }
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.before);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
