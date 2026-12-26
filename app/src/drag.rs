//! Pulls something off the shelf and into another app: a file, a link or a text. It's always a copy, so the
//! original stays where it is.

use crate::clipboard::{FILES, TEXT, block, file_list, letters, number};
use crate::shelf::Load;
use crate::window::pulled_along;
use std::cell::Cell;
use std::mem::ManuallyDrop;
use std::ptr::null_mut;
use windows::Win32::Foundation::{
    DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, DV_E_FORMATETC, E_NOTIMPL, HGLOBAL,
    OLE_E_ADVISENOTSUPPORTED, S_OK,
};
use windows::Win32::System::Com::{
    DATADIR_GET, DVASPECT_CONTENT, FORMATETC, IAdviseSink, IDataObject, IDataObject_Impl, IEnumFORMATETC,
    IEnumSTATDATA, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
};
use windows::Win32::System::Ole::{
    DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE, DoDragDrop, IDropSource, IDropSource_Impl,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MK_RBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::SHCreateStdEnumFmtEtc;
use windows::core::{BOOL, Error, HRESULT, Ref, Result, implement};

thread_local! {
    /// The mouse holds something from TaDock itself.
    static PULLING: Cell<bool> = const { Cell::new(false) };
}

/// Is something from the shelf on its way? Then TaDock doesn't offer to take it.
pub fn is_pulling() -> bool {
    PULLING.get()
}

/// What another app can get: the numbers of Windows for each kind, and the bytes.
#[implement(IDataObject)]
struct Parcel(Vec<(u16, Vec<u8>)>);

fn as_memory(kind: u16) -> FORMATETC {
    FORMATETC {
        cfFormat: kind,
        ptd: null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

impl Parcel {
    fn find(&self, what: *const FORMATETC) -> Option<&[u8]> {
        let what = unsafe { what.as_ref() }?;
        let fits = what.tymed & TYMED_HGLOBAL.0 as u32 != 0 && what.dwAspect == DVASPECT_CONTENT.0;
        let found = self.0.iter().find(|(kind, _)| *kind == what.cfFormat);
        found.filter(|_| fits).map(|(_, bytes)| bytes.as_slice())
    }
}

impl IDataObject_Impl for Parcel_Impl {
    fn GetData(&self, what: *const FORMATETC) -> Result<STGMEDIUM> {
        let bytes = self.find(what).ok_or(DV_E_FORMATETC)?;
        let block = block(bytes).ok_or_else(Error::from_thread)?;
        Ok(STGMEDIUM {
            tymed: TYMED_HGLOBAL.0 as u32,
            u: STGMEDIUM_0 { hGlobal: HGLOBAL(block) },
            pUnkForRelease: ManuallyDrop::new(None), // whoever asked for it gives it back
        })
    }

    fn GetDataHere(&self, _what: *const FORMATETC, _here: *mut STGMEDIUM) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn QueryGetData(&self, what: *const FORMATETC) -> HRESULT {
        if self.find(what).is_some() { S_OK } else { DV_E_FORMATETC }
    }

    fn GetCanonicalFormatEtc(&self, _what: *const FORMATETC, out: *mut FORMATETC) -> HRESULT {
        if let Some(out) = unsafe { out.as_mut() } {
            out.ptd = null_mut();
        }
        E_NOTIMPL
    }

    fn SetData(&self, _what: *const FORMATETC, _new: *const STGMEDIUM, _yours: BOOL) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn EnumFormatEtc(&self, way: u32) -> Result<IEnumFORMATETC> {
        if way != DATADIR_GET.0 as u32 {
            return Err(E_NOTIMPL.into());
        }
        let kinds: Vec<FORMATETC> = self.0.iter().map(|(kind, _)| as_memory(*kind)).collect();
        unsafe { SHCreateStdEnumFmtEtc(&kinds) }
    }

    fn DAdvise(&self, _what: *const FORMATETC, _how: u32, _who: Ref<IAdviseSink>) -> Result<u32> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }

    fn DUnadvise(&self, _which: u32) -> Result<()> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }

    fn EnumDAdvise(&self) -> Result<IEnumSTATDATA> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }
}

/// The hand that holds it, until the mouse button goes up or Esc is pressed.
#[implement(IDropSource)]
struct Hand;

impl IDropSource_Impl for Hand_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        pulled_along();
        if escape.as_bool() || keys.0 & MK_RBUTTON.0 != 0 {
            DRAGDROP_S_CANCEL
        } else if keys.0 & MK_LBUTTON.0 == 0 {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }

    fn GiveFeedback(&self, _effect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// Holds this at the mouse until it's let go. True if another app took it. Nothing else happens in TaDock
/// while it waits, except what Windows tells its windows.
pub fn pull(load: &Load) -> bool {
    let text = |text: &str| (TEXT as u16, letters(&text.replace('\n', "\r\n")));
    let parcel = match load {
        Load::Files(files) => vec![(FILES as u16, file_list(files))],
        // Browsers open it, and everything else gets the address as text.
        Load::Link { address, .. } => {
            vec![(number("UniformResourceLocatorW") as u16, letters(address)), text(address)]
        }
        Load::Text(words) => vec![text(words)],
        Load::Picture { .. } | Load::Pin => return false,
    };
    let (parcel, hand): (IDataObject, IDropSource) = (Parcel(parcel).into(), Hand.into());
    let mut effect = DROPEFFECT_NONE;
    PULLING.set(true);
    // Never "move", because then the original would be gone.
    let ended = unsafe { DoDragDrop(&parcel, &hand, DROPEFFECT_COPY | DROPEFFECT_LINK, &mut effect) };
    PULLING.set(false);
    ended == DRAGDROP_S_DROP && effect != DROPEFFECT_NONE
}
