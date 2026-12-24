//! Files, links and text that are dragged over TaDock. Windows asks what would happen here, again and again
//! while the mouse moves, and tells when they are let go.

use crate::computer::wide;
use crate::shelf::Load;
use crate::window::{drag_left, drag_moved, drag_over, dropped};
use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::ptr::null_mut;
use windows::Win32::Foundation::{HWND, POINTL};
use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, IDataObject, STGMEDIUM, TYMED_HGLOBAL};
use windows::Win32::System::Ole::{
    CF_HDROP, CF_UNICODETEXT, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE, IDropTarget,
    IDropTarget_Impl, OleInitialize, RegisterDragDrop, ReleaseStgMedium,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::core::{Ref, Result, implement};
use windows_sys::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows_sys::Win32::UI::Shell::DragQueryFileW;

/// TaDock doesn't take more letters than this. It's the same as for letter case.
const MOST: usize = 100_000;

#[implement(IDropTarget)]
struct Target {
    load: RefCell<Option<Load>>,
    /// She takes it.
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
        let what = FORMATETC {
            cfFormat: kind,
            ptd: null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        };
        unsafe { data.GetData(&what) }.ok().map(Held)
    }

    /// Text in it that starts at this byte. Empty if there's too much of it.
    fn text(&self, from: usize) -> String {
        unsafe {
            let block = self.0.u.hGlobal.0;
            let start = GlobalLock(block).cast::<u8>().cast_const();
            if start.is_null() {
                return String::new();
            }
            let bytes = std::slice::from_raw_parts(start, GlobalSize(block));
            let letters = bytes.get(from..).unwrap_or_default().chunks_exact(2);
            let letters = letters.map(|two| u16::from_le_bytes([two[0], two[1]]));
            let text: Vec<u16> = letters.take_while(|letter| *letter != 0).take(MOST + 1).collect();
            GlobalUnlock(block);
            if text.len() > MOST { String::new() } else { String::from_utf16_lossy(&text) }
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        unsafe { ReleaseStgMedium(&mut self.0) };
    }
}

fn number(name: &str) -> u16 {
    unsafe { RegisterClipboardFormatW(wide(name).as_ptr()) as u16 }
}

/// What is being dragged: files first, then a link, then text.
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
    let link = Held::get(data, number("UniformResourceLocatorW")).map_or_else(text, |held| held.text(0));
    if is_link(link.trim()) {
        // Browsers also offer it as a file called "Title of the page.url". The name comes after 76 bytes.
        let name = Held::get(data, number("FileGroupDescriptorW")).map(|held| held.text(76));
        let name = name.unwrap_or_default().trim_end_matches(".url").into();
        return Some(Load::Link { address: link.trim().into(), name });
    }
    Some(text()).filter(|text| !text.trim().is_empty()).map(|text| Load::Text(text.replace("\r\n", "\n")))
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
        let load = data.as_ref().and_then(look);
        self.welcome.set(load.as_ref().is_some_and(drag_over));
        self.load.replace(load);
        answer(self.welcome.get() && drag_moved(at.x, at.y), effect);
        Ok(())
    }

    fn DragOver(&self, _keys: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        answer(self.welcome.get() && drag_moved(at.x, at.y), effect);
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
        _data: Ref<IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        at: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let load = self.load.take().filter(|_| self.welcome.take());
        let yes = load.is_some_and(|load| {
            let here = drag_moved(at.x, at.y);
            dropped(&load, at.x, at.y);
            here
        });
        answer(yes, effect);
        Ok(())
    }
}
