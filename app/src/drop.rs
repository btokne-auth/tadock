//! Files, links and text that are dragged over TaDock. Windows asks what would happen here, again and again
//! while the mouse moves, and tells when they are let go.

use crate::clipboard::{MOST_LETTERS, number};
use crate::drag::is_pulling;
use crate::shelf::Load;
use crate::window::{drag_left, drag_moved, drag_over, dropped};
use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::ptr::null_mut;
use tadock_core::convert::Kind;
use windows::Win32::Foundation::{HWND, POINTL};
use windows::Win32::System::Com::{
    DVASPECT_CONTENT, FORMATETC, IDataObject, STGMEDIUM, TYMED_HGLOBAL, TYMED_ISTREAM,
};
use windows::Win32::System::Ole::{
    CF_HDROP, CF_UNICODETEXT, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE, IDropTarget,
    IDropTarget_Impl, OleInitialize, RegisterDragDrop, ReleaseStgMedium,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::core::{Ref, Result, implement};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows_sys::Win32::UI::Shell::DragQueryFileW;

/// A picture on a web page that is larger than this is only kept as its address.
const LARGEST: usize = 100 << 20;

#[implement(IDropTarget)]
struct Target {
    load: RefCell<Option<Load>>,
    /// TaDock takes it.
    welcome: Cell<bool>,
}

/// From now on, things can be dropped on this window.
pub fn listen(window: windows_sys::Win32::Foundation::HWND) {
    let target: IDropTarget = Target { load: RefCell::default(), welcome: Cell::new(false) }.into();
    unsafe {
        if OleInitialize(None).is_ok() {
            let _ = RegisterDragDrop(HWND(window), &target);
        }
    }
}

/// One of the things that are being dragged along, if it's there.
struct Held(STGMEDIUM);

impl Held {
    fn get(data: &IDataObject, kind: u16) -> Option<Held> {
        Held::ask(data, kind, -1, TYMED_HGLOBAL.0)
    }

    /// `which` is the number of the file, if there can be more than one. `how` are the ways it can come.
    fn ask(data: &IDataObject, kind: u16, which: i32, how: i32) -> Option<Held> {
        let what = FORMATETC {
            cfFormat: kind,
            ptd: null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: which,
            tymed: how as u32,
        };
        unsafe { data.GetData(&what) }.ok().map(Held)
    }

    /// Does something with its bytes, if it's a block of memory.
    fn bytes<T: Default>(&self, act: impl FnOnce(&[u8]) -> T) -> T {
        if self.0.tymed != TYMED_HGLOBAL.0 as u32 {
            return T::default();
        }
        unsafe {
            let block = self.0.u.hGlobal.0;
            let start = GlobalLock(block).cast::<u8>().cast_const();
            if start.is_null() {
                return T::default();
            }
            let out = act(std::slice::from_raw_parts(start, GlobalSize(block)));
            GlobalUnlock(block);
            out
        }
    }

    /// Text in it that starts at this byte. Empty if there's too much of it.
    fn text(&self, from: usize) -> String {
        self.bytes(|bytes| {
            let letters = bytes.get(from..).unwrap_or_default().chunks_exact(2);
            let letters = letters.map(|two| u16::from_le_bytes([two[0], two[1]]));
            let text: Vec<u16> = letters.take_while(|letter| *letter != 0).take(MOST_LETTERS + 1).collect();
            if text.len() > MOST_LETTERS { String::new() } else { String::from_utf16_lossy(&text) }
        })
    }

    /// Everything in it. Some apps hand it over in one block, and others piece by piece.
    fn all(&self) -> Vec<u8> {
        if self.0.tymed != TYMED_ISTREAM.0 as u32 {
            return self.bytes(|bytes| if bytes.len() > LARGEST { Vec::new() } else { bytes.to_vec() });
        }
        let (mut out, mut piece) = (Vec::new(), vec![0u8; 1 << 16]);
        while let Some(stream) = unsafe { self.0.u.pstm.as_ref() } {
            let mut read = 0;
            let how = unsafe { stream.Read(piece.as_mut_ptr().cast(), piece.len() as u32, Some(&mut read)) };
            out.extend(&piece[..read as usize]);
            if how.is_err() || out.len() > LARGEST {
                return Vec::new();
            }
            if read == 0 {
                break;
            }
        }
        out
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        unsafe { ReleaseStgMedium(&mut self.0) };
    }
}

/// What is being dragged: files first, then a picture or a link, then text.
fn look(data: &IDataObject) -> Option<Load> {
    if let Some(list) = Held::get(data, CF_HDROP.0) {
        let list = unsafe { list.0.u.hGlobal.0 };
        let name = |i| unsafe {
            let long = DragQueryFileW(list, i, null_mut(), 0) as usize;
            let mut name = vec![0u16; long + 1];
            DragQueryFileW(list, i, name.as_mut_ptr(), name.len() as u32);
            OsString::from_wide(&name[..long]).into()
        };
        let count = unsafe { DragQueryFileW(list, u32::MAX, null_mut(), 0) };
        return Some(Load::Files((0..count.min(10_000)).map(name).collect()));
    }
    let text = || Held::get(data, CF_UNICODETEXT.0).map(|held| held.text(0)).unwrap_or_default();
    let link =
        Held::get(data, number("UniformResourceLocatorW") as u16).map_or_else(text, |held| held.text(0));
    let address = Some(link.trim()).filter(|link| is_link(link)).map(String::from);
    // Browsers also offer it as a file: a picture as "cat.jpg", and a link as "Title of the page.url". The
    // name comes after 76 bytes.
    let name =
        Held::get(data, number("FileGroupDescriptorW") as u16).map(|held| held.text(76)).unwrap_or_default();
    if Kind::of(&name).is_some_and(Kind::is_picture) {
        // It can be large, so the picture itself has to wait until it's let go.
        return Some(Load::Picture { address: address.unwrap_or_default(), name, bytes: Vec::new() });
    }
    if let Some(address) = address {
        return Some(Load::Link { address, name: name.trim_end_matches(".url").into() });
    }
    // A selection often ends with an empty line that nobody meant.
    let text = text().replace("\r\n", "\n").trim_end().to_string();
    Some(text).filter(|text| !text.is_empty()).map(Load::Text)
}

/// One web address, and nothing else.
fn is_link(text: &str) -> bool {
    let start = text.get(..8).unwrap_or(text).to_lowercase();
    (start.starts_with("https://") || start.starts_with("http://")) && !text.contains(char::is_whitespace)
}

/// What the mouse shows. Never "move", because then the original would be gone.
fn answer(yes: bool, effect: *mut DROPEFFECT) {
    unsafe {
        let allowed = (*effect).0;
        let both = [DROPEFFECT_COPY, DROPEFFECT_LINK];
        let best = both.into_iter().find(|one| allowed & one.0 != 0).unwrap_or(DROPEFFECT_NONE);
        *effect = if yes { best } else { DROPEFFECT_NONE };
    }
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        data: Ref<IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        at: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        // Something from the shelf itself. Here it only goes back to where it was.
        if is_pulling() {
            answer(true, effect);
            return Ok(());
        }
        let load = data.as_ref().and_then(look);
        self.welcome.set(load.as_ref().is_some_and(drag_over));
        self.load.replace(load);
        answer(self.welcome.get() && drag_moved(at.x, at.y), effect);
        Ok(())
    }

    fn DragOver(&self, _keys: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        answer(is_pulling() || (self.welcome.get() && drag_moved(at.x, at.y)), effect);
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        self.load.take();
        if self.welcome.take() {
            drag_left();
        }
        Ok(())
    }

    fn Drop(
        &self,
        data: Ref<IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        at: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let load = self.load.take().filter(|_| self.welcome.take());
        let yes = load.is_some_and(|mut load| {
            let here = drag_moved(at.x, at.y);
            if let (Load::Picture { bytes, .. }, Some(data), true) = (&mut load, data.as_ref(), here) {
                let ways = TYMED_HGLOBAL.0 | TYMED_ISTREAM.0;
                let picture = Held::ask(data, number("FileContents") as u16, 0, ways);
                *bytes = picture.map(|held| held.all()).unwrap_or_default();
            }
            dropped(&load, at.x, at.y);
            here
        });
        answer(yes, effect);
        Ok(())
    }
}
