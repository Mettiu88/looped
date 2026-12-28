//! The sounds that come with looped. See `docs/technical/sampler.md`.

mod synth;

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use anyhow::{Context, Result};
use looped_engine::Track;

use crate::loader::decode_recording;
use crate::loudness;
use crate::sampler::Mode;
use synth::{Frames, RATE};

/// Instead of the folder, in the place where a slot has the path of its file. No file can have
/// it in its name.
const PREFIX: &str = "looped:";
/// How loud the loudest moment of a sound is, in LUFS: a little more than the tracks.
const LOUDNESS: f64 = -9.0;
/// No sample goes over it.
const CEILING: f32 = 0.89;

enum Source {
    Computed(fn() -> Frames),
    /// An MP3, how many seconds of it, and in how many it fades out.
    Recorded(&'static [u8], f32, f32),
}

/// A sound that comes with looped.
#[derive(Clone, Copy)]
pub struct Sound {
    /// Also what is saved: it must not change.
    pub name: &'static str,
    pub mode: Mode,
    source: &'static Source,
}

const fn once(name: &'static str, source: &'static Source) -> Sound {
    let mode = Mode::Once;
    Sound { name, mode, source }
}

const fn repeated(name: &'static str, source: &'static Source) -> Sound {
    let mode = Mode::Loop;
    Sound { name, mode, source }
}

use Source::{Computed, Recorded};

/// In the order of the menu.
pub const GROUPS: [(&str, &[Sound]); 4] = [
    (
        "Signals",
        &[
            once("Air horn", &Computed(synth::air_horn)),
            once("Air horn x3", &Computed(synth::air_horn_x3)),
            repeated("Siren", &Computed(synth::siren)),
            repeated("Dub siren", &Computed(synth::dub_siren)),
            once("Whistle", &Computed(synth::whistle)),
            once("Bell", &Computed(synth::bell)),
        ],
    ),
    (
        "Transitions",
        &[
            once("Rewind", &Computed(synth::rewind)),
            once("Riser", &Computed(synth::riser)),
            once("Sub drop", &Computed(synth::sub_drop)),
            once("Impact", &Computed(synth::impact)),
        ],
    ),
    (
        "Effects",
        &[
            once("Laser", &Computed(synth::laser)),
            once("Drum roll", &Computed(synth::drum_roll)),
            once("Claps", &Computed(synth::claps)),
            once("Countdown beeps", &Computed(synth::countdown)),
        ],
    ),
    (
        "Audience",
        &[once("Applause", &APPLAUSE), once("Cheering", &CHEERING)],
    ),
];

// Where they come from is written in `sounds/README.md`.
static APPLAUSE: Source = Recorded(include_bytes!("../sounds/applause.mp3"), 6.6, 0.5);
static CHEERING: Source = Recorded(include_bytes!("../sounds/cheering.mp3"), 7.5, 2.5);

/// Those that fill the slots at the first start.
const FIRST: [&str; looped_engine::SAMPLES] = [
    "Air horn",
    "Siren",
    "Rewind",
    "Applause",
    "Laser",
    "Riser",
    "Impact",
    "Drum roll",
];

pub fn all() -> impl Iterator<Item = Sound> {
    GROUPS.iter().flat_map(|(_, sounds)| *sounds).copied()
}

/// Those of the first start, in order.
pub fn first() -> impl Iterator<Item = Sound> {
    FIRST
        .iter()
        .filter_map(|name| all().find(|sound| sound.name == *name))
}

impl Sound {
    /// What a slot has instead of a file.
    pub fn path(&self) -> PathBuf {
        format!("{PREFIX}{}", self.name).into()
    }

    /// None if it is the path of a file.
    pub fn at(path: &Path) -> Option<Self> {
        let name = path.to_str()?.strip_prefix(PREFIX)?;
        all().find(|sound| sound.name == name)
    }

    /// Takes up to some tenths of a second.
    pub fn track(&self) -> Result<Track> {
        let (mut frames, rate) = match self.source {
            Computed(compute) => (compute(), RATE),
            Recorded(file, seconds, fade) => {
                let (mut frames, rate) = decode_recording(file, &AtomicBool::new(false))
                    .with_context(|| format!("the sound {} is damaged", self.name))?;
                let rate_hz = rate as f32;
                frames.truncate((seconds * rate_hz) as usize);
                let count = frames.len();
                for (index, frame) in frames.iter_mut().enumerate() {
                    let close = (count - index) as f32 / (fade * rate_hz);
                    *frame = frame.map(|sample| sample * close.min(1.0));
                }
                (frames, rate)
            }
        };
        even_out(&mut frames, rate);
        Ok(Track::new(frames, rate))
    }
}

/// Brings a sound to the common loudness, rounding off the peaks that would be too high.
fn even_out(frames: &mut [[f32; 2]], rate: u32) {
    let original = frames.to_vec();
    let mut gain = 0.0;
    // Rounding makes it quieter, so it takes more than one step.
    for _ in 0..6 {
        let Some(loudness) = loudness::loudest(frames, rate) else {
            return;
        };
        gain += (LOUDNESS - loudness) as f32;
        let factor = 10.0_f32.powf(gain.min(40.0) / 20.0);
        for (frame, before) in frames.iter_mut().zip(&original) {
            *frame = before.map(|sample| (sample * factor / CEILING).tanh() * CEILING);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_as_loud_as_the_others_and_ends_in_silence() {
        for sound in all() {
            let track = sound.track().unwrap();
            let (name, frames) = (sound.name, track.frames());
            let loudness = loudness::loudest(frames, track.sample_rate()).unwrap();
            println!("{name}: {:.2} s, {loudness:.1} LUFS", track.seconds());
            assert!((0.5..=8.0).contains(&track.seconds()), "{name}");
            assert!((loudness - LOUDNESS).abs() < 1.5, "{name}: {loudness}");
            let samples = || frames.iter().flatten();
            assert!(samples().all(|sample| sample.abs() <= CEILING), "{name}");
            let average = samples().sum::<f32>() / (frames.len() * 2) as f32;
            assert!(average.abs() < 0.02, "{name}: {average}");
            if sound.mode == Mode::Once {
                for end in [frames[0], frames[frames.len() - 1]] {
                    assert!(end.iter().all(|s| s.abs() < 0.05), "{name}: {end:?}");
                }
            }
        }
    }

    #[test]
    fn sounds_are_found_again_by_their_path() {
        let mut names: Vec<_> = all().map(|sound| sound.name).collect();
        for name in &names {
            let path = PathBuf::from(format!("looped:{name}"));
            assert_eq!(Sound::at(&path).unwrap().path(), path);
        }
        names.sort_unstable();
        names.dedup();
        assert_eq!((names.len(), first().count()), (16, 8));
        assert!(Sound::at(Path::new("D:/Air horn")).is_none());
        assert!(Sound::at(Path::new("looped:Something else")).is_none());
    }
}
