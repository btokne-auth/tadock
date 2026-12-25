//! Plays the sound of a reminder. The user's own can be almost any sound file: a second copy of TaDock
//! turns it into a short WAV file once, so it always plays, and wherever the first file goes.

use crate::computer::{folder, text, wide};
use slint::Timer;
use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_void};
use std::fs;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::time::Duration;
use tadock_core::Sound;
use tadock_core::sound::{at_volume, from_pcm, seconds};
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
/// The user's own, in TaDock's folder.
const MINE: &str = "sound.wav";
/// Enough of a song. The rest is cut anyway.
const ENOUGH: usize = 40 << 20;
/// A WAV file that Windows can't read, but we can, is used as it is up to this size.
const LARGEST: u64 = 6 << 20;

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

/// Reads a sound file, and keeps the first seconds of it for TaDock. False if Windows can't play it.
pub fn take(file: &Path) -> bool {
    let plain = || {
        let small = fs::metadata(file).ok()?.len() <= LARGEST;
        small.then(|| fs::read(file).ok()).flatten().and_then(|bytes| at_volume(bytes, 100))
    };
    let wav = unsafe { read(file) }.ok().flatten().or_else(plain);
    let saved = wav.zip(folder()).map(|(wav, folder)| fs::write(folder.join(MINE), wav));
    matches!(saved, Some(Ok(())))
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

/// Any sound file, as a WAV file. None if there's no sound in it.
unsafe fn read(file: &Path) -> Result<Option<Vec<u8>>> {
    type Start = unsafe extern "system" fn(u32, u32) -> HRESULT;
    type Make = unsafe extern "system" fn(*mut *mut c_void) -> HRESULT;
    type Open = unsafe extern "system" fn(*const u16, *mut c_void, *mut *mut c_void) -> HRESULT;
    const SOUND: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
    unsafe {
        let start: Start = find("mfplat.dll", c"MFStartup")?;
        let make: Make = find("mfplat.dll", c"MFCreateMediaType")?;
        let open: Open = find("mfreadwrite.dll", c"MFCreateSourceReaderFromURL")?;
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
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

        let mut data = Vec::new();
        // A little more than what is kept, so the end can fade out.
        let enough = (rate as usize * channels as usize * bits as usize / 8 * 16).min(ENOUGH);
        while data.len() < enough {
            let (mut flags, mut sample) = (0, None);
            reader.ReadSample(SOUND, 0, None, Some(&mut flags), None, Some(&mut sample))?;
            if let Some(sample) = sample {
                let buffer = sample.ConvertToContiguousBuffer()?;
                let (mut at, mut size) = (null_mut(), 0);
                buffer.Lock(&mut at, None, Some(&mut size))?;
                data.extend_from_slice(std::slice::from_raw_parts(at, size as usize));
                buffer.Unlock()?;
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
        }
        Ok(from_pcm(data, bits, channels as u16, rate))
    }
}
