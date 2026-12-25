use tadock_core::Sound;
use tadock_core::sound::{at_volume, from_pcm, seconds};

fn loudest(wav: &[u8]) -> i32 {
    wav[44..].chunks_exact(2).map(|b| (i16::from_le_bytes([b[0], b[1]]) as i32).abs()).max().unwrap()
}

#[test]
fn our_own_sounds() {
    for (sound, loud) in [(Sound::Chime, 24_575), (Sound::Bell, 31_128), (Sound::Meow, 11_468)] {
        let wav = sound.wav().unwrap();
        assert!((loudest(&wav) - loud).abs() < 5, "{sound:?} {}", loudest(&wav));
        assert!(wav.len() < 250_000);
        // It starts and ends quietly, so nothing clicks.
        let quiet = |at: usize| (i16::from_le_bytes([wav[at], wav[at + 1]]) as i32).abs();
        assert!(quiet(44) < 300 && quiet(wav.len() - 2) < 400, "{sound:?}");
        assert_eq!(at_volume(wav.clone(), 100).unwrap(), wav);
        let half = loudest(&at_volume(wav.clone(), 50).unwrap());
        assert!((half - loud / 4).abs() < 5, "{half}");
        assert_eq!(loudest(&at_volume(wav, 0).unwrap()), 0);
    }
    for sound in Sound::ALL {
        assert_eq!(Sound::read(sound.word()), Some(sound));
    }
    let long = [Sound::Chime, Sound::Bell, Sound::Meow].map(|sound| seconds(&sound.wav().unwrap()).unwrap());
    assert!(long[0] > 1.2 && long[1] == 2.0 && long[2] < 0.7);
    assert_eq!(seconds(b"nothing"), None);
    assert_eq!(Sound::read("off"), None);
}

fn file(kind: u16, bits: u16, data: &[u8]) -> Vec<u8> {
    let mut out = b"RIFF\0\0\0\0WAVELIST\x03\0\0\0abc\0fmt \x10\0\0\0".to_vec();
    out.extend(kind.to_le_bytes());
    out.extend([0; 12]);
    out.extend(bits.to_le_bytes());
    out.extend(b"data");
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    out
}

#[test]
fn every_kind_of_wav() {
    let half = |kind, bits, data: &[u8]| {
        at_volume(file(kind, bits, data), 71).map(|wav| wav[wav.len() - data.len()..].to_vec())
    };
    assert_eq!(half(1, 8, &[228, 28]).unwrap(), [178, 77]);
    let near = |got: i32, want: i32| assert!((got - want).abs() * 100 <= want.abs() * 2, "{got} {want}");
    near(
        i16::from_le_bytes(half(1, 16, &(-20_000i16).to_le_bytes()).unwrap().try_into().unwrap()) as i32,
        -10_000,
    );
    let b = half(1, 24, &(-2_000_000i32).to_le_bytes()[..3]).unwrap();
    near(i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8, -1_000_000);
    near(
        i32::from_le_bytes(half(1, 32, &2_000_000_000i32.to_le_bytes()).unwrap().try_into().unwrap()),
        1_000_000_000,
    );
    let b = half(3, 32, &0.8f32.to_le_bytes()).unwrap();
    assert!((f32::from_le_bytes(b.try_into().unwrap()) - 0.4).abs() < 0.01);
    // An MP3 inside, or no WAV at all, or cut off.
    assert_eq!(half(0x55, 0, &[1, 2]), None);
    assert_eq!(at_volume(b"ID3 not a wav".to_vec(), 50), None);
    let whole = Sound::Chime.wav().unwrap();
    for end in 0..60 {
        at_volume(whole[..end].to_vec(), 50);
    }
}

#[test]
fn a_sound_that_the_user_picked() {
    // Half a second, two channels.
    let short: Vec<u8> =
        (0..48_000).flat_map(|i| (if i % 2 == 0 { 9_000i16 } else { -9_000 }).to_le_bytes()).collect();
    let wav = from_pcm(short.clone(), 16, 2, 48_000).unwrap();
    assert_eq!((wav.len(), &wav[44..]), (44 + short.len(), &short[..]));
    assert_eq!((wav[22], u32::from_le_bytes(wav[24..28].try_into().unwrap())), (2, 48_000));
    assert!(loudest(&at_volume(wav, 50).unwrap()) < 2_300);
    // A song stops after 15 seconds, and fades out before that.
    let song = 20_000i16.to_le_bytes().repeat(8_000 * 60);
    let wav = from_pcm(song, 16, 1, 8_000).unwrap();
    assert_eq!((wav.len(), seconds(&wav)), (44 + 15 * 16_000, Some(15.0)));
    let at = |second: f32| {
        let i = 44 + (second * 8_000.0) as usize * 2;
        i16::from_le_bytes([wav[i], wav[i + 1]])
    };
    assert_eq!((at(0.0), at(13.9)), (20_000, 20_000));
    assert!((9_900..10_100).contains(&at(14.5)) && at(14.99) < 300);
    // Nothing in it, or nonsense.
    for (data, channels, rate) in
        [(vec![], 1, 44_100), (vec![0; 100], 0, 44_100), (vec![0; 100], 2, 0), (vec![0], 1, 8_000)]
    {
        assert_eq!(from_pcm(data, 16, channels, rate), None);
    }
    // Files with smaller or larger numbers.
    let same = |bits, data: &[u8]| from_pcm(data.to_vec(), bits, 1, 8_000).map(|wav| wav[44..].to_vec());
    let want = Some((-20_480i16).to_le_bytes().to_vec());
    assert_eq!(same(8, &[48]), want);
    assert_eq!(same(24, &(-20_480i32 << 8).to_le_bytes()[..3]), want);
    assert_eq!(same(32, &(-20_480i32 << 16).to_le_bytes()), want);
    assert_eq!(same(12, &[1, 2, 3]), None);
}
