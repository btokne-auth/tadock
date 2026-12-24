//! Files that are dragged over TaDock. Windows asks what would happen here, again and again while the mouse
//! moves, and tells when the files are let go.

use crate::window::{files_dropped, files_left, files_move, files_over};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::ptr::null_mut;
use windows::Win32::Foundation::{HWND, POINTL};
use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, IDataObject, TYMED_HGLOBAL};
use windows::Win32::System::Ole::{
    CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl,
    OleInitialize, RegisterDragDrop, ReleaseStgMedium,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::core::{Ref, Result, implement};
use windows_sys::Win32::UI::Shell::DragQueryFileW;

#[implement(IDropTarget)]
struct Target {
    files: RefCell<Vec<PathBuf>>,
    /// She takes them.
    welcome: Cell<bool>,
}

/// From now on, files can be dropped on this window.
pub fn listen(window: windows_sys::Win32::Foundation::HWND) {
    let target: IDropTarget = Target { files: RefCell::default(), welcome: Cell::new(false) }.into();
    unsafe {
        if OleInitialize(None).is_ok() {
            let _ = RegisterDragDrop(HWND(window), &target);
        }
    }
}

/// The files that are being dragged. Empty if it's something else, like text.
fn files(data: &IDataObject) -> Vec<PathBuf> {
    let what = FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    let mut out = Vec::new();
    unsafe {
        let Ok(mut held) = data.GetData(&what) else { return out };
        let list = held.u.hGlobal.0;
        let count = DragQueryFileW(list, u32::MAX, null_mut(), 0);
        for i in 0..count.min(10_000) {
            let long = DragQueryFileW(list, i, null_mut(), 0) as usize;
            let mut name = vec![0u16; long + 1];
            DragQueryFileW(list, i, name.as_mut_ptr(), name.len() as u32);
            out.push(PathBuf::from(<std::ffi::OsString as std::os::windows::ffi::OsStringExt>::from_wide(
                &name[..long],
            )));
        }
        ReleaseStgMedium(&mut held);
    }
    out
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
        let files = data.as_ref().map(files).unwrap_or_default();
        self.welcome.set(files_over(&files));
        self.files.replace(files);
        answer(self.welcome.get() && files_move(at.x, at.y), effect);
        Ok(())
    }

    fn DragOver(&self, _keys: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        answer(self.welcome.get() && files_move(at.x, at.y), effect);
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        self.files.take();
        if self.welcome.take() {
            files_left();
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
        let files = self.files.take();
        let yes = self.welcome.take() && {
            let here = files_move(at.x, at.y);
            files_dropped(&files, at.x, at.y);
            here
        };
        answer(yes, effect);
        Ok(())
    }
}
