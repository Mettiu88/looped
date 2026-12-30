//! Audio files for the tests. MP3, FLAC and M4A are in `tests/fixtures/`, the others are
//! written when needed.

use std::f32::consts::TAU;
use std::fs;
use std::io::ErrorKind;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use crate::support::{TestApp, tone};

pub const TONE_A: f32 = 220.0;
pub const TONE_B: f32 = 330.0;
/// In the band of the mids, for the waveforms.
pub const MIDS_HZ: f32 = 700.0;
/// Pitch of each second of `steps_file`.
pub const STEPS: [f32; 4] = [300.0, 400.0, 500.0, 600.0];

/// A file for a test. Temporary ones are deleted with it.
pub struct AudioFile {
    path: PathBuf,
    temporary: bool,
}

impl Deref for AudioFile {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.path
    }
}

impl Drop for AudioFile {
    fn drop(&mut self) {
        if self.temporary {
            // Fails if a cancelled load is still reading it: `cargo clean` remains.
            let _ = fs::remove_dir_all(self.path.parent().unwrap());
        }
    }
}

pub fn fixture(name: &str) -> AudioFile {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    AudioFile {
        path: folder.join(name),
        temporary: false,
    }
}

/// A path nobody else uses.
pub fn new_path(name: &str) -> AudioFile {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let all = Path::new(env!("CARGO_TARGET_TMPDIR"));
    fs::create_dir_all(all).unwrap();
    let folder = loop {
        let unique = format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Relaxed));
        let folder = all.join(unique);
        match fs::create_dir(&folder) {
            Ok(()) => break folder,
            // Left by an earlier run: Windows uses the numbers of processes again.
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => panic!("{}: {error}", folder.display()),
        }
    };
    AudioFile {
        path: folder.join(name),
        temporary: true,
    }
}

/// 16-bit samples, interleaved.
pub struct Sound {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<i16>,
}

impl Sound {
    /// `wave` gives a sample from -1 to 1 for a channel and a time in seconds.
    pub fn new(
        sample_rate: u32,
        channels: u16,
        seconds: f32,
        wave: impl Fn(u16, f64) -> f32,
    ) -> Self {
        let frames = (sample_rate as f32 * seconds) as u32;
        let samples = (0..frames)
            .flat_map(|frame| (0..channels).map(move |channel| (channel, frame)))
            .map(|(channel, frame)| wave(channel, f64::from(frame) / f64::from(sample_rate)))
            .map(|sample| (sample * f32::from(i16::MAX)).round() as i16)
            .collect();
        Self {
            sample_rate,
            channels,
            samples,
        }
    }

    pub fn write_wav(&self, name: &str) -> AudioFile {
        let frame_bytes = u32::from(self.channels) * 2;
        let data_bytes = self.samples.len() as u32 * 2;
        let mut bytes = Vec::with_capacity(44 + data_bytes as usize);
        bytes.extend(b"RIFF");
        bytes.extend((36 + data_bytes).to_le_bytes());
        bytes.extend(b"WAVEfmt ");
        bytes.extend(16_u32.to_le_bytes());
        bytes.extend(1_u16.to_le_bytes());
        bytes.extend(self.channels.to_le_bytes());
        bytes.extend(self.sample_rate.to_le_bytes());
        bytes.extend((self.sample_rate * frame_bytes).to_le_bytes());
        bytes.extend((frame_bytes as u16).to_le_bytes());
        bytes.extend(16_u16.to_le_bytes());
        bytes.extend(b"data");
        bytes.extend(data_bytes.to_le_bytes());
        bytes.extend(self.samples.iter().flat_map(|sample| sample.to_le_bytes()));
        save(name, &bytes)
    }

    pub fn write_aiff(&self, name: &str) -> AudioFile {
        let data_bytes = self.samples.len() as u32 * 2;
        let frames = self.samples.len() as u32 / u32::from(self.channels);
        let mut bytes = Vec::new();
        bytes.extend(b"FORM");
        bytes.extend((4 + 26 + 16 + data_bytes).to_be_bytes());
        bytes.extend(b"AIFFCOMM");
        bytes.extend(18_u32.to_be_bytes());
        bytes.extend(self.channels.to_be_bytes());
        bytes.extend(frames.to_be_bytes());
        bytes.extend(16_u16.to_be_bytes());
        // The rate is an 80-bit number: exponent, then mantissa with its first bit set.
        let zeros = self.sample_rate.leading_zeros();
        bytes.extend((16_383 + 31 - zeros as u16).to_be_bytes());
        bytes.extend((u64::from(self.sample_rate << zeros) << 32).to_be_bytes());
        bytes.extend(b"SSND");
        bytes.extend((8 + data_bytes).to_be_bytes());
        bytes.extend([0; 8]);
        bytes.extend(self.samples.iter().flat_map(|sample| sample.to_be_bytes()));
        save(name, &bytes)
    }
}

pub fn save(name: &str, bytes: &[u8]) -> AudioFile {
    let path = new_path(name);
    fs::write(&*path, bytes).unwrap();
    path
}

pub fn sine(hz: f32, level: f32, time: f64) -> f32 {
    ((time * f64::from(hz)).fract() as f32 * TAU).sin() * level
}

/// Eight short beats, one every `interval` seconds, the first after `offset` seconds.
pub fn beats_file(sample_rate: u32, offset: f64, interval: f64) -> AudioFile {
    let wave = |_, time: f64| {
        let since_beat = time % interval - offset;
        if (0.0..0.05).contains(&since_beat) {
            sine(MIDS_HZ, 0.8, since_beat)
        } else {
            0.0
        }
    };
    let sound = Sound::new(sample_rate, 1, 8.0 * interval as f32, wave);
    sound.write_wav("beats.wav")
}

/// 30 seconds of a drum machine: a kick on every beat, the first one at `start` seconds and
/// louder every four, and a hi-hat halfway.
pub fn song_file(sample_rate: u32, bpm: f64, start: f64) -> AudioFile {
    let song = Sound::new(sample_rate, 1, 30.0, song(bpm, start));
    song.write_wav(&format!("song {bpm}.wav"))
}

pub fn song(bpm: f64, start: f64) -> impl Fn(u16, f64) -> f32 {
    let beat = 60.0 / bpm;
    move |_, time: f64| {
        let beats = (time - start) / beat;
        let since_kick = beats.rem_euclid(1.0) * beat;
        let since_hat = (beats + 0.5).rem_euclid(1.0) * beat;
        let level = if beats.floor().rem_euclid(4.0) == 0.0 {
            0.7
        } else {
            0.4
        };
        let kick = sine(60.0, level, since_kick) * (-since_kick * 20.0).exp() as f32;
        // Far from any beat, as a noise would be.
        let hiss = sine(7_919.0, 0.2, since_hat) * (-since_hat * 60.0).exp() as f32;
        let click = sine(3_001.0, 0.2, since_kick) * (-since_kick * 200.0).exp() as f32;
        kick + hiss + click
    }
}

/// Two minutes and a half played by hand: a drum around a tempo, that speeds up and slows down,
/// and other hits that follow nothing.
pub fn played_by_hand(bpm: f64) -> AudioFile {
    let mut seed = 5_u32;
    let mut random = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(seed >> 8) / f64::from(1 << 24)
    };
    let seconds = 150.0;
    let (mut drums, mut time) = (Vec::new(), 0.3);
    while time < seconds {
        drums.push(time + (random() - 0.5) * 0.03);
        time += 60.0 / bpm / (1.0 + 0.015 * (time / 8.0).sin());
    }
    let mut others: Vec<f64> = (0..600).map(|_| random() * seconds).collect();
    others.sort_by(f64::total_cmp);
    let since = |hits: &[f64], time: f64| {
        let next = hits.partition_point(|hit| *hit <= time);
        next.checked_sub(1).map_or(9.0, |last| time - hits[last])
    };
    let wave = move |_, time| {
        let (drum, other) = (since(&drums, time), since(&others, time));
        let drum = sine(60.0, 0.5, drum) * (-drum * 20.0).exp() as f32;
        let bass = sine(90.0, 0.5, other) * (-other * 20.0).exp() as f32;
        let click = sine(3_001.0, 0.3, other) * (-other * 60.0).exp() as f32;
        drum + bass + click
    };
    Sound::new(22_050, 1, seconds as f32, wave).write_wav("by hand.wav")
}

/// An entry of the cues of Serato.
pub fn serato_entry(name: &str, data: &[u8]) -> Vec<u8> {
    let length = (data.len() as u32).to_be_bytes();
    [name.as_bytes(), &[0], &length, data].concat()
}

/// A hot cue of Serato, red, at some milliseconds.
pub fn serato_cue(slot: u8, milliseconds: u32, name: &str) -> Vec<u8> {
    let at = milliseconds.to_be_bytes();
    let data = [
        &[0, slot],
        &at[..],
        &[0, 0xCC, 0, 0, 0, 0],
        name.as_bytes(),
        &[0],
    ]
    .concat();
    serato_entry("CUE", &data)
}

/// A loop of Serato, between two points in milliseconds.
pub fn serato_loop(slot: u8, start: u32, end: u32) -> Vec<u8> {
    let (start, end) = (start.to_be_bytes(), end.to_be_bytes());
    let colours = [0xFF, 0xFF, 0xFF, 0xFF, 0, 0x27, 0xAA, 0xE1, 0, 0];
    let data = [&[0, slot], &start[..], &end[..], &colours[..], &[0]].concat();
    serato_entry("LOOP", &data)
}

/// What Serato writes before its entries, and the entries, as text.
pub fn serato_text(entries: &[Vec<u8>]) -> Vec<u8> {
    const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes = [&[1, 1], &entries.concat()[..], &[0]].concat();
    let mut text = Vec::new();
    for group in bytes.chunks(3) {
        let all = group
            .iter()
            .fold(0_u32, |all, byte| all << 8 | u32::from(*byte));
        let all = all << (8 * (3 - group.len()));
        for index in 0..=group.len() {
            text.push(LETTERS[(all >> (18 - 6 * index) & 63) as usize]);
        }
    }
    text
}

/// The MP3 of the fixtures with cues of Serato. With a header, as most files have, a frame
/// without sound comes first: Serato counts it.
pub fn mp3_with_cues(text: &[u8], has_header: bool) -> AudioFile {
    let content = [
        &[0][..],
        b"application/octet-stream\0\0Serato Markers2\0\x01\x01",
        text,
        &[0; 20],
    ]
    .concat();
    let mut header = vec![0; if has_header { 417 } else { 0 }];
    if has_header {
        header[..4].copy_from_slice(&[0xFF, 0xFB, 0x90, 0x44]);
        header[36..40].copy_from_slice(b"Info");
    }
    tagged_mp3(&[(b"TIT2", b"\0Two tones"), (b"GEOB", &content)], &header)
}

/// The MP3 of the fixtures with these fields in its tag, and nothing else.
pub fn mp3_with_tags(fields: &[(&[u8; 4], &[u8])]) -> AudioFile {
    tagged_mp3(fields, &[])
}

/// The same with a title, and with these bytes as its cover.
pub fn mp3_with_cover(title: &str, cover: &[u8]) -> AudioFile {
    let title = [b"\0", title.as_bytes()].concat();
    let cover = [b"\0image/\0\x03\0", cover].concat();
    mp3_with_tags(&[(b"TIT2", &title), (b"APIC", &cover)])
}

/// A picture of one colour, as it is written in a file.
pub fn picture(colour: [u8; 3], side: u32, format: image::ImageFormat) -> Vec<u8> {
    let picture = image::RgbImage::from_pixel(side, side, image::Rgb(colour));
    let mut bytes = std::io::Cursor::new(Vec::new());
    let picture = image::DynamicImage::from(picture);
    picture.write_to(&mut bytes, format).unwrap();
    bytes.into_inner()
}

/// `header` is what comes before the sound.
fn tagged_mp3(fields: &[(&[u8; 4], &[u8])], header: &[u8]) -> AudioFile {
    let mut frames = Vec::new();
    for (name, content) in fields {
        let size = (content.len() as u32).to_be_bytes();
        frames.extend([&name[..], &size, &[0, 0], content].concat());
    }
    let size = [21, 14, 7, 0].map(|bits| (frames.len() >> bits & 0x7F) as u8);
    // The sound comes after the 53 bytes of its own tag.
    let sound = fs::read(&*fixture("tone.mp3")).unwrap();
    let bytes = [b"ID3\x03\0\0", &size[..], &frames, header, &sound[53..]].concat();
    save("prepared.mp3", &bytes)
}

/// 20 seconds of a tone at -12 dBFS.
pub fn tone_file(hz: f32) -> AudioFile {
    let sound = Sound::new(44_100, 1, 20.0, |_, time| sine(hz, 0.25, time));
    sound.write_wav(&format!("tone {hz} Hz.wav"))
}

/// Every second has its own pitch, so one can hear where the track is.
pub fn steps_file() -> AudioFile {
    let wave = |_, time: f64| sine(STEPS[time as usize], 0.25, time);
    Sound::new(44_100, 1, STEPS.len() as f32, wave).write_wav("steps.wav")
}

/// Which second of `steps_file` is being played.
pub fn step(app: &mut TestApp) -> usize {
    let sound = &app.listen_for(0.1)[0];
    let levels = STEPS.map(|hz| tone(sound, hz));
    let loudest = (0..STEPS.len()).max_by(|a, b| levels[*a].total_cmp(&levels[*b]));
    let loudest = loudest.unwrap();
    assert!(levels[loudest] > 0.15, "nothing is playing: {levels:?}");
    loudest
}

/// The same sound as the fixtures: 440 Hz at 0.5 on the left, 660 Hz at 0.25 on the
/// right, for two seconds.
pub fn two_tones() -> Sound {
    Sound::new(44_100, 2, 2.0, |channel, time| match channel {
        0 => sine(440.0, 0.5, time),
        _ => sine(660.0, 0.25, time),
    })
}
