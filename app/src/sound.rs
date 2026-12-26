//! Plays the sound of a reminder. The user's own can be almost any sound file: a second copy of TaDock
//! turns the part that plays into a WAV file, so it always plays, and wherever the first file goes.

use crate::computer::{folder, text, wide};
use slint::Timer;
use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_void};
use std::fs;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::time::Duration;
use tadock_core::Sound;
use tadock_core::sound::{Form, Listener, Own, Part, READ, at_volume, cut, open, seconds};
use windows::Win32::Media::MediaFoundation::{
    IMFMediaType, IMFSourceReader, MF_MT_AUDIO_BITS_PER_SAMPLE, MF_MT_AUDIO_NUM_CHANNELS,
    MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_SOURCE_READER_ALL_STREAMS,
    MF_SOURCE_READER_FIRST_AUDIO_STREAM, MF_SOURCE_READERF_ENDOFSTREAM, MF_VERSION, MFAudioFormat_PCM,
    MFMediaType_Audio, MFSTARTUP_LITE,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::core::{Error, HRESULT, Interface, Result};
use windows_sys::Win32::Media::Audio::{
    PlaySoundW, SND_ALIAS, SND_ASYNC, SND_MEMORY, SND_NODEFAULT, SND_SYSTEM,
};
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};

/// Windows' own sound for reminders, so it follows the sounds that the user picked there.
const REMINDER: &str = "Notification.Reminder";
/// The user's own, in TaDock's folder. And its name while it's written.
const MINE: &str = "sound.wav";
const NEW: &str = "sound.new";
/// A WAV file that Windows can't read, but we can, is only looked at up to this size.
const LARGEST: u64 = 200 << 20;

thread_local! {
    /// What is playing. Windows reads it from here until the end.
    static PLAYING: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    /// How many played before this one.
    static COUNT: Cell<u32> = const { Cell::new(0) };
}

/// Plays a sound beside everything else. `volume` goes from 0 to 100.
pub fn play(sound: Sound, volume: u32) {
    const HOW: u32 = SND_ASYNC | SND_NODEFAULT | SND_SYSTEM;
    unsafe { PlaySoundW(null(), null_mut(), 0) }; // stops the one before, so it can go
    PLAYING.take();
    if sound == Sound::Windows && volume >= 100 {
        let name = wide(REMINDER);
        unsafe { PlaySoundW(name.as_ptr(), null_mut(), HOW | SND_ALIAS) };
        return;
    }
    let file = match sound {
        // No file means that the user turned this sound off in Windows.
        Sound::Windows => match windows_file() {
            Some(file) => fs::read(file).ok(),
            None => return,
        },
        Sound::Mine => folder().and_then(|folder| fs::read(folder.join(MINE)).ok()),
        ours => ours.wav(),
    };
    // A file that is gone, or damaged, still has to make a sound.
    let quieter = |wav: Option<Vec<u8>>| wav.and_then(|wav| at_volume(wav, volume));
    let Some(wav) = quieter(file).or_else(|| quieter(Sound::Chime.wav())) else { return };
    let long = seconds(&wav).unwrap_or(60.0).min(600.0);
    PLAYING.with_borrow_mut(|playing| {
        *playing = wav;
        unsafe { PlaySoundW(playing.as_ptr().cast(), null_mut(), HOW | SND_MEMORY) };
    });
    // It can be a few MB, so it doesn't stay for longer than it plays.
    let mine = COUNT.get().wrapping_add(1);
    COUNT.set(mine);
    Timer::single_shot(Duration::from_secs_f32(long + 3.0), move || {
        if COUNT.get() == mine {
            unsafe { PlaySoundW(null(), null_mut(), 0) };
            PLAYING.take();
        }
    });
}

/// The file behind Windows' own sound for reminders.
fn windows_file() -> Option<String> {
    let path = text(&format!(r"AppEvents\Schemes\Apps\.Default\{REMINDER}\.Current"), "");
    let path = String::from_utf16_lossy(&path).trim_end_matches('\0').to_string();
    (!path.is_empty()).then_some(path)
}

// In the second copy

/// Reads a sound file, and keeps the part of it that plays for TaDock. Without a part, it's the first
/// seconds of the sound in it. The first None means that Windows can't play it, and the second one that
/// there's nothing to hear.
pub fn take(file: &Path, part: Option<Part>) -> Option<Option<Own>> {
    let own = {
        let mut listener = None;
        read(file, |form, piece| {
            if listener.is_none() {
                listener = Listener::new(form);
            }
            listener.as_mut().is_some_and(|listener: &mut Listener| listener.hear(piece))
        })?;
        listener?.done()
    };
    let Some(own) = own else { return Some(None) };
    let own = match part {
        Some(part) => Own { part: part.inside(own.long), ..own },
        None => own,
    };
    // The second time it only keeps the bytes of that part.
    let (Part { from, to }, mut at, mut form, mut kept) = (own.part, 0, None, Vec::new());
    read(file, |new, piece| {
        form = Some(new);
        let (from, to) = (new.place(from), new.place(to));
        let end = at + piece.len();
        kept.extend_from_slice(&piece[from.clamp(at, end) - at..to.clamp(at, end) - at]);
        at = end;
        at < to
    })?;
    let wav = cut(form?, &kept, from > 0, to < own.long)?;
    // In one step, so a reminder never finds half of it.
    let (new, place) = (folder()?.join(NEW), folder()?.join(MINE));
    fs::write(&new, wav).and_then(|()| fs::rename(&new, place)).ok()?;
    Some(Some(own))
}

/// Gives the sound in a file away piece by piece, until that says false. None if it can't be read.
fn read(file: &Path, mut take: impl FnMut(Form, &[u8]) -> bool) -> Option<()> {
    let mut some = false;
    let windows = unsafe {
        ask_windows(file, |form, piece| {
            some = true;
            take(form, piece)
        })
    };
    if some {
        return windows.ok();
    }
    // Not every Windows can read sound files, but a WAV is simple enough.
    let small = fs::metadata(file).ok()?.len() <= LARGEST;
    let bytes = small.then(|| fs::read(file).ok()).flatten()?;
    let (form, data) = open(&bytes)?;
    take(form, &data[..form.place(READ).min(data.len())]);
    Some(())
}

/// Not every Windows has the part that reads MP3 and the like. So TaDock only looks for it when it's needed,
/// and starts without it.
unsafe fn find<F: Copy>(library: &str, name: &CStr) -> Result<F> {
    const { assert!(size_of::<F>() == size_of::<usize>()) };
    let library = unsafe { LoadLibraryExW(wide(library).as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
    if library.is_null() {
        return Err(Error::from_thread());
    }
    let found = unsafe { GetProcAddress(library, name.as_ptr().cast()) }.ok_or_else(Error::from_thread)?;
    Ok(unsafe { std::mem::transmute_copy(&found) })
}

/// Reads any sound file with the media tools of Windows.
unsafe fn ask_windows(file: &Path, mut take: impl FnMut(Form, &[u8]) -> bool) -> Result<()> {
    type Start = unsafe extern "system" fn(u32, u32) -> HRESULT;
    type Make = unsafe extern "system" fn(*mut *mut c_void) -> HRESULT;
    type Open = unsafe extern "system" fn(*const u16, *mut c_void, *mut *mut c_void) -> HRESULT;
    const SOUND: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
    unsafe {
        let start: Start = find("mfplat.dll", c"MFStartup")?;
        let make: Make = find("mfplat.dll", c"MFCreateMediaType")?;
        let open: Open = find("mfreadwrite.dll", c"MFCreateSourceReaderFromURL")?;
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); // the second time, it's there already
        start(MF_VERSION, MFSTARTUP_LITE).ok()?;

        let mut out = null_mut();
        open(wide(&file.to_string_lossy()).as_ptr(), null_mut(), &mut out).ok()?;
        let reader = IMFSourceReader::from_raw(out);
        // Not the picture on the cover of a song.
        reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
        reader.SetStreamSelection(SOUND, true)?;
        let mut out = null_mut();
        make(&mut out).ok()?;
        let wanted = IMFMediaType::from_raw(out);
        wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        wanted.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
        reader.SetCurrentMediaType(SOUND, None, &wanted)?;
        let kind = reader.GetCurrentMediaType(SOUND)?;
        let bits = kind.GetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE)?;
        let channels = kind.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?;
        let rate = kind.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?;

        let form = Form { bits, channels: channels as u16, rate, points: false };
        loop {
            let (mut flags, mut sample) = (0, None);
            reader.ReadSample(SOUND, 0, None, Some(&mut flags), None, Some(&mut sample))?;
            if let Some(sample) = sample {
                let buffer = sample.ConvertToContiguousBuffer()?;
                let (mut at, mut size) = (null_mut(), 0);
                buffer.Lock(&mut at, None, Some(&mut size))?;
                let more = take(form, std::slice::from_raw_parts(at, size as usize));
                buffer.Unlock()?;
                if !more {
                    return Ok(());
                }
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                return Ok(());
            }
        }
    }
}
