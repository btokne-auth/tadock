use tadock_core::Sound;
use tadock_core::sound::{BARS, Form, Hold, Listener, Own, Part, READ, at_volume, cut, open, seconds};

fn loudest(wav: &[u8]) -> i32 {
    wav[44..].chunks_exact(2).map(|b| (i16::from_le_bytes([b[0], b[1]]) as i32).abs()).max().unwrap()
}

#[test]
fn our_own_sounds() {
    for (sound, loud) in [(Sound::Chime, 24_575), (Sound::Bell, 31_128), (Sound::Meow, 9_137)] {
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
    assert!(long[0] > 1.2 && long[1] == 2.0 && long[2] == 1.0);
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

const PLAIN: Form = Form { bits: 16, channels: 1, rate: 8_000, points: false };

fn at(wav: &[u8], second: f32) -> i16 {
    let i = 44 + (second * 8_000.0) as usize * 2;
    i16::from_le_bytes([wav[i], wav[i + 1]])
}

#[test]
fn a_part_of_a_sound() {
    // Half a second, two channels. All of it stays the way it is.
    let two = Form { channels: 2, rate: 48_000, ..PLAIN };
    let short: Vec<u8> =
        (0..48_000).flat_map(|i| (if i % 2 == 0 { 9_000i16 } else { -9_000 }).to_le_bytes()).collect();
    let wav = cut(two, &short, false, false).unwrap();
    assert_eq!((wav.len(), &wav[44..]), (44 + short.len(), &short[..]));
    assert_eq!((wav[22], u32::from_le_bytes(wav[24..28].try_into().unwrap())), (2, 48_000));
    assert_eq!(open(&wav).unwrap(), (two, &short[..]));
    assert!(loudest(&at_volume(wav, 50).unwrap()) < 2_300);
    // Four seconds out of the middle of a song start softly, and fade out for half a second.
    let song = 20_000i16.to_le_bytes().repeat(8_000 * 60);
    let part = &song[PLAIN.place(12_000)..PLAIN.place(16_000)];
    let wav = cut(PLAIN, part, true, true).unwrap();
    assert_eq!((wav.len(), seconds(&wav)), (44 + 4 * 16_000, Some(4.0)));
    assert_eq!((at(&wav, 0.0), at(&wav, 0.02), at(&wav, 3.4)), (0, 20_000, 20_000));
    assert!((9_900..10_100).contains(&at(&wav, 3.75)) && at(&wav, 3.999) < 100);
    // The very first and the very last part have nothing before or after them.
    let wav = cut(PLAIN, part, false, false).unwrap();
    assert_eq!((at(&wav, 0.0), at(&wav, 3.999)), (20_000, 20_000));
    // Nothing in it, or nonsense.
    for (data, channels, rate) in
        [(vec![], 1, 44_100), (vec![0; 100], 0, 44_100), (vec![0; 100], 2, 0), (vec![0], 1, 8_000)]
    {
        assert_eq!(cut(Form { channels, rate, ..PLAIN }, &data, true, true), None);
        let own = Listener::new(Form { channels, rate, ..PLAIN }).and_then(|mut listener| {
            listener.hear(&data);
            listener.done()
        });
        assert_eq!(own, None);
    }
    // Files with smaller or larger numbers.
    let same = |bits, points, data: &[u8]| {
        cut(Form { bits, points, ..PLAIN }, data, false, false).map(|wav| wav[44..].to_vec())
    };
    let want = Some((-20_480i16).to_le_bytes().to_vec());
    assert_eq!(same(8, false, &[48]), want);
    assert_eq!(same(24, false, &(-20_480i32 << 8).to_le_bytes()[..3]), want);
    assert_eq!(same(32, false, &(-20_480i32 << 16).to_le_bytes()), want);
    assert_eq!(same(32, true, &(-0.62502f32).to_le_bytes()), want);
    assert_eq!(same(12, false, &[1, 2, 3]), None);
    assert_eq!(same(16, true, &[1, 2]), None);
}

#[test]
fn pulling_the_part() {
    let part = Part { from: 60_000, to: 65_000 };
    let long = 200_000;
    let pull = |hold, to| {
        let new = part.pulled(hold, to, long);
        (new.from, new.to)
    };
    // One end moves, and the other one stays.
    assert_eq!(pull(Hold::Start, 61_000), (61_000, 65_000));
    assert_eq!(pull(Hold::Start, 50_000), (50_000, 65_000));
    assert_eq!(pull(Hold::End, 70_000), (60_000, 70_000));
    // It would get longer than 15 seconds, or too short to hear. So the other end comes along.
    assert_eq!(pull(Hold::Start, 20_000), (20_000, 35_000));
    assert_eq!(pull(Hold::Start, 90_000), (90_000, 90_300));
    assert_eq!(pull(Hold::End, 100_000), (85_000, 100_000));
    assert_eq!(pull(Hold::End, 10_000), (9_700, 10_000));
    // Never past the sides.
    assert_eq!(pull(Hold::Start, -500), (0, 15_000));
    assert_eq!(pull(Hold::Start, 900_000), (199_700, 200_000));
    assert_eq!(pull(Hold::End, 900_000), (185_000, 200_000));
    assert_eq!(pull(Hold::End, -1), (0, 300));
    // All of it.
    assert_eq!(pull(Hold::Middle, 100_000), (100_000, 105_000));
    assert_eq!(pull(Hold::Middle, -9), (0, 5_000));
    assert_eq!(pull(Hold::Middle, 199_000), (195_000, 200_000));
    // A file that is shorter than the shortest part.
    for hold in [Hold::Start, Hold::Middle, Hold::End] {
        for to in [-5, 0, 90, 200, 7_000] {
            assert_eq!(Part { from: 0, to: 200 }.pulled(hold, to, 200), Part { from: 0, to: 200 });
        }
    }
    // Whatever is saved, it always fits.
    for (from, to) in [(0, 0), (500_000, 900_000), (199_999, 200_000), (0, 60_000), (5, u32::MAX)] {
        let new = Part { from, to }.inside(long);
        assert!(
            new.from < new.to && new.to <= long && (300..=15_000).contains(&(new.to - new.from)),
            "{new:?}"
        );
    }
    let say = |from, to, long| Part { from, to }.say(long);
    assert_eq!(say(0, 5_000, 30_000), "The first 5 s");
    assert_eq!(say(0, 3_420, 3_420), "All of it, 3.4 s");
    assert_eq!(say(12_300, 17_300, 30_000), "5 s, from 12.3 s");
    assert_eq!(say(72_900, 79_500, 200_000), "6.6 s, from 1:12");
}

#[test]
fn listening_to_a_file() {
    // A second of silence, ten seconds of sound, and nine that are only a quarter as strong.
    let tone = |i: usize, loud: f32| ((i as f32 * 0.3).sin() * loud) as i16;
    let song: Vec<u8> = (0..8_000 * 20)
        .map(|i| match i / 8_000 {
            0 => tone(i, 20.0),
            1..11 => tone(i, 16_000.0),
            _ => tone(i, 4_000.0),
        })
        .flat_map(i16::to_le_bytes)
        .collect();
    let mut listener = Listener::new(PLAIN).unwrap();
    // In pieces that end anywhere.
    for piece in song.chunks(777) {
        assert!(listener.hear(piece));
    }
    let own = listener.done().unwrap();
    assert_eq!((own.long, own.bars.len()), (20_000, BARS));
    assert_eq!(own.part, Part { from: 980, to: 5_980 }); // it starts right before the sound does
    assert_eq!((own.bars[1], own.bars[20], own.bars[60]), (1, 35, 17));
    // What is saved comes back the same.
    let line = own.to_string();
    assert_eq!(Own::read(&line), Some(own));
    // A damaged line doesn't.
    for line in [
        "",
        "5",
        "0 0 0 0",
        &line[..line.len() - 1],
        &line.replace("980 5", "9980 5"),
        &(line.clone() + " 1"),
    ] {
        assert_eq!(Own::read(line), None, "{line}");
    }
    let longer = line.replacen("5980", "99999", 1);
    assert_eq!(Own::read(&longer).unwrap().part, Part { from: 980, to: 15_980 });

    // A very short one plays completely, and silence isn't a sound.
    let listen = |bytes: &[u8]| {
        let mut listener = Listener::new(PLAIN).unwrap();
        listener.hear(bytes);
        listener.done()
    };
    let short = listen(&song[16_000..19_200]).unwrap();
    assert_eq!((short.long, short.part), (200, Part { from: 0, to: 200 }));
    assert_eq!(listen(&song[..16_000]), None);
    assert_eq!(listen(&song[16_000..16_300]), None);
    // It stops after ten minutes.
    let mut listener = Listener::new(PLAIN).unwrap();
    let minute = 9_000i16.to_le_bytes().repeat(8_000 * 60);
    assert_eq!((0..99).take_while(|_| listener.hear(&minute)).count(), 9);
    let own = listener.done().unwrap();
    assert_eq!((own.long, own.part), (READ, Part { from: 0, to: 5_000 }));
}
