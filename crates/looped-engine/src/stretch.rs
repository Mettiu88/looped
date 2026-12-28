//! Another speed at the original pitch. See `docs/technical/engine.md`.
//!
//! The track is read in windows at the original speed, each around the point where the track
//! has to be, and the windows are added up. So that they do not cancel each other, the phases
//! of each are turned to go on from those of the one before. On a hit they are left as they
//! are, which keeps it sharp.

use std::f64::consts::TAU;
use std::sync::Arc;

use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};

use crate::interpolation::Interpolator;

/// Length of a window, in seconds. Longer separates low notes better, shorter keeps voices
/// steadier and hits closer to their time.
const WINDOW: f64 = 0.07;
/// The frames of a window are a multiple of this, so that spectrums are quick to calculate: 3,072
/// at 44.1 kHz.
const PIECE: usize = 256;
/// Windows that are heard together.
const OVERLAP: usize = 4;
/// A hit is where this much of the spectrum was not there in the window before.
const HIT: f32 = 0.2;
/// How far a note can go from one window to the next without being a new one, as a part of its
/// frequency: voices waver.
const WAVER: f32 = 0.03;
/// How much the frequencies next to each one count in turning its phase: those of the same
/// note have to turn together.
const NEAR: [f32; 5] = [1.0 / 3.0, 2.0 / 3.0, 1.0, 2.0 / 3.0, 1.0 / 3.0];
/// A track that is this many frames away has jumped.
const JUMP: f64 = 16.0;

const ZERO: Complex<f32> = Complex::new(0.0, 0.0);
const ONE: Complex<f32> = Complex::new(1.0, 0.0);

/// What is read, and how.
pub struct Source<'a> {
    pub frames: &'a [[f32; 2]],
    pub interpolator: &'a Interpolator,
    /// Frames of the track for each frame of the device, at the original speed.
    pub rate_ratio: f64,
}

pub struct Stretcher {
    size: usize,
    hop: usize,
    forward: Arc<dyn Fft<f32>>,
    inverse: Arc<dyn Fft<f32>>,
    scratch: Vec<Complex<f32>>,
    window: Vec<f32>,
    /// A window of the track, and the part of the one before that it does not cover.
    read: Vec<[f32; 2]>,
    /// Spectrums, with the left channel as the real part of the sound and the right one as the
    /// imaginary part: of this window, of what comes just before it, and of what was heard.
    now: Vec<Complex<f32>>,
    before: Vec<Complex<f32>>,
    heard: Vec<Complex<f32>>,
    sound: Vec<Complex<f32>>,
    /// By how much each frequency of the last window agrees with the sound so far.
    agreement: Vec<Complex<f32>>,
    /// How strong each frequency is in the last window, and in the one before.
    strength: Vec<f32>,
    last_strength: Vec<f32>,
    /// How much of the spectrum was new in the last window.
    news: f32,
    /// Windows added up. The first `hop` frames are complete.
    output: Vec<[f32; 2]>,
    /// Of them, how many have been heard.
    taken: usize,
    /// Where the track was in the last frame, unless it has to start again.
    position: Option<f64>,
}

impl Stretcher {
    /// Allocates: not for the audio thread.
    pub fn new(sample_rate: f64) -> Self {
        let pieces = (WINDOW * sample_rate / PIECE as f64).round().max(1.0);
        let size = pieces as usize * PIECE;
        let mut planner = FftPlanner::new();
        let forward = planner.plan_fft_forward(size);
        let inverse = planner.plan_fft_inverse(size);
        let scratch = forward
            .get_inplace_scratch_len()
            .max(inverse.get_inplace_scratch_len());
        let turn = |i: usize| (i as f64 / size as f64 * TAU).cos();
        let half = size / 2 + 1;
        Self {
            size,
            hop: size / OVERLAP,
            forward,
            inverse,
            scratch: vec![ZERO; scratch],
            window: (0..size).map(|i| (0.5 - 0.5 * turn(i)) as f32).collect(),
            read: vec![[0.0; 2]; size + size / OVERLAP],
            now: vec![ZERO; size],
            before: vec![ZERO; size],
            heard: vec![ZERO; size],
            sound: vec![ZERO; size],
            agreement: vec![ZERO; half],
            strength: vec![0.0; half],
            last_strength: vec![0.0; half],
            news: 0.0,
            output: vec![[0.0; 2]; size],
            taken: 0,
            position: None,
        }
    }

    /// Starts again at the next frame, wherever it is.
    pub fn forget(&mut self) {
        self.position = None;
    }

    /// Whether the track can go on from a position without starting again.
    pub fn is_near(&self, position: f64) -> bool {
        self.position
            .is_some_and(|last| (position - last).abs() < JUMP)
    }

    /// The sound of a track that is now at a position, and goes `speed` times as fast as the
    /// original.
    pub fn next(&mut self, source: &Source, position: f64, speed: f64) -> [f32; 2] {
        if !self.is_near(position) {
            self.start(source, position, speed);
        } else if self.taken == self.hop {
            self.add_window(source, position, self.size as f64 / 2.0, speed);
        }
        self.position = Some(position);
        self.taken += 1;
        self.output[self.taken - 1]
    }

    /// Prepares all the windows that the first frame belongs to.
    fn start(&mut self, source: &Source, position: f64, speed: f64) {
        self.output.fill([0.0; 2]);
        let hop = self.hop as f64;
        // The one before them only tells whether they begin with a hit.
        let center = -(OVERLAP as f64) / 2.0 * hop;
        self.analyse(source, center.mul_add(speed * source.rate_ratio, position));
        self.agreement.fill(ONE);
        self.synthesise();
        self.output.fill([0.0; 2]);
        for index in 1..=OVERLAP {
            self.add_window(source, position, center + index as f64 * hop, speed);
        }
    }

    /// Adds the window that will be heard with its middle `ahead` frames from now, and makes
    /// room for it.
    fn add_window(&mut self, source: &Source, position: f64, ahead: f64, speed: f64) {
        self.taken = 0;
        self.output.copy_within(self.hop.., 0);
        self.output[self.size - self.hop..].fill([0.0; 2]);

        let middle = position + ahead * speed * source.rate_ratio;
        self.analyse(source, middle);
        if self.is_hit() {
            // It was noticed about a hop after the middle. Inside a window time goes at the
            // original speed: this puts the hit, and not the middle, in its place.
            let late = self.hop as f64 * (speed - 1.0);
            self.analyse(source, middle + late / speed * source.rate_ratio);
            self.agreement.fill(ONE);
        } else {
            self.agree();
        }
        self.synthesise();
    }

    /// Reads the window around a point of the track, and the one a hop before.
    fn analyse(&mut self, source: &Source, middle: f64) {
        let first = -((self.size / 2 + self.hop) as f64);
        if source.rate_ratio == 1.0 {
            // On whole frames there is nothing to calculate.
            let first = (middle.round() + first) as i64;
            for (index, frame) in (first..).zip(&mut self.read) {
                let index = usize::try_from(index).ok();
                *frame = index
                    .and_then(|index| source.frames.get(index))
                    .copied()
                    .unwrap_or_default();
            }
        } else {
            for (index, frame) in self.read.iter_mut().enumerate() {
                let position = middle + (first + index as f64) * source.rate_ratio;
                *frame = source.interpolator.at(source.frames, position);
            }
        }
        for (spectrum, start) in [(&mut self.before, 0), (&mut self.now, self.hop)] {
            let read = self.read[start..].iter().zip(&self.window);
            for (value, (frame, weight)) in spectrum.iter_mut().zip(read) {
                *value = Complex::new(frame[0] * weight, frame[1] * weight);
            }
            self.forward
                .process_with_scratch(spectrum, &mut self.scratch);
        }
    }

    /// Whether much of the last window was not there before, and more than in the last one.
    fn is_hit(&mut self) -> bool {
        std::mem::swap(&mut self.strength, &mut self.last_strength);
        let (mut new, mut all) = (0.0, 1e-9);
        for (index, strength) in self.strength.iter_mut().enumerate().skip(1) {
            let mirrored = self.now[self.size - index];
            *strength = (self.now[index].norm_sqr() + mirrored.norm_sqr()).sqrt();
            let far = 1 + (index as f32 * WAVER) as usize;
            let end = (index + far).min(self.size / 2);
            let around = &self.last_strength[index.saturating_sub(far)..=end];
            let last = around.iter().fold(0.0_f32, |max, last| max.max(*last));
            new += (*strength - last).max(0.0);
            all += *strength;
        }
        let news = new / all;
        let is_hit = news > HIT && news > self.news;
        self.news = news;
        is_hit
    }

    /// Finds how to turn each frequency, so that what comes just before this window would fall
    /// on what was heard.
    fn agree(&mut self) {
        let size = self.size;
        // Both channels together: they turn by the same amount, and stay where they are.
        let both = |index: usize| {
            let mirrored = (size - index) % size;
            self.heard[index] * self.before[index].conj()
                + self.heard[mirrored].conj() * self.before[mirrored]
        };
        let last = size / 2;
        for (index, agreement) in self.agreement.iter_mut().enumerate() {
            let mut sum = ZERO;
            for (near, weight) in (index as isize - 2..).zip(NEAR) {
                let near = near.unsigned_abs();
                if near <= last {
                    sum += both(near) * weight;
                }
            }
            let length = sum.norm();
            *agreement = if length > 1e-12 { sum / length } else { ONE };
        }
    }

    /// Adds the last window to the output, turned.
    fn synthesise(&mut self) {
        let last = self.size / 2;
        for (index, turn) in self.agreement.iter().enumerate() {
            self.heard[index] = self.now[index] * turn;
            if index > 0 && index < last {
                let mirrored = self.size - index;
                self.heard[mirrored] = self.now[mirrored] * turn.conj();
            }
        }
        self.sound.copy_from_slice(&self.heard);
        self.inverse
            .process_with_scratch(&mut self.sound, &mut self.scratch);
        // The squares of the windows that overlap add up to 3/8 for each.
        let scale = 1.0 / (self.size as f32 * OVERLAP as f32 * 0.375);
        let sound = self.sound.iter().zip(&self.window);
        for (frame, (value, weight)) in self.output.iter_mut().zip(sound) {
            frame[0] += value.re * weight * scale;
            frame[1] += value.im * weight * scale;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is heard of a track in one second, one second after its beginning.
    fn stretch(wave: impl Fn(f64) -> f64, rates: [f64; 2], speed: f64) -> Vec<f64> {
        let [track, device] = rates;
        let frames = (0..(track * 5.0) as u32).map(|i| [wave(f64::from(i) / track) as f32; 2]);
        let source = Source {
            frames: &frames.collect::<Vec<_>>(),
            interpolator: &Interpolator::new(),
            rate_ratio: track / device,
        };
        let mut stretcher = Stretcher::new(device);
        let position = |i: u32| track + f64::from(i) * speed * source.rate_ratio;
        (0..device as u32)
            .map(|i| stretcher.next(&source, position(i), speed)[0].into())
            .collect()
    }

    /// Strength of a tone.
    fn level(heard: &[f64], hz: f64, rate: f64) -> f64 {
        let (mut sin, mut cos) = (0.0, 0.0);
        for (index, sample) in heard.iter().enumerate() {
            let angle = TAU * hz * index as f64 / rate;
            sin += sample * angle.sin();
            cos += sample * angle.cos();
        }
        2.0 * sin.hypot(cos) / heard.len() as f64
    }

    #[test]
    fn a_chord_keeps_its_notes_at_every_rate() {
        const NOTES: [f64; 3] = [220.0, 277.0, 330.0];
        let chord =
            |time: f64| -> f64 { NOTES.iter().map(|hz| (TAU * hz * time).sin() * 0.2).sum() };
        for rates in [
            [44_100.0, 44_100.0],
            [44_100.0, 48_000.0],
            [48_000.0, 44_100.0],
            [44_100.0, 96_000.0],
        ] {
            for speed in [0.84, 0.92, 1.000_1, 1.08, 1.16] {
                let heard = stretch(chord, rates, speed);
                // Everything else that is there, compared to the notes.
                let power = heard.iter().map(|s| s * s).sum::<f64>() / heard.len() as f64;
                let notes = NOTES.map(|hz| level(&heard, hz, rates[1]));
                let other = power - notes.iter().map(|level| level * level / 2.0).sum::<f64>();
                assert!(
                    notes.iter().all(|level| (level - 0.2).abs() < 0.004),
                    "{rates:?} at {speed}: {notes:?}"
                );
                // -25 dB. A longer window would do better, but voices would waver.
                assert!(other < power * 0.003, "{rates:?} at {speed}: {other}");
            }
        }
    }

    #[test]
    fn the_sides_keep_their_distance() {
        // The same note, on the right a quarter of a turn ahead.
        let frames = (0..200_000).map(|i| {
            let (sin, cos) = (TAU * 440.0 * f64::from(i) / 44_100.0).sin_cos();
            [sin as f32, cos as f32]
        });
        let source = Source {
            frames: &frames.collect::<Vec<_>>(),
            interpolator: &Interpolator::new(),
            rate_ratio: 1.0,
        };
        for speed in [0.92, 1.08] {
            let mut stretcher = Stretcher::new(44_100.0);
            for i in 0..100_000 {
                let [left, right] = stretcher.next(&source, f64::from(i) * speed, speed);
                let level = left.hypot(right);
                assert!(i < 5_000 || (level - 1.0).abs() < 0.02, "{level} at {i}");
            }
        }
    }

    #[test]
    fn a_trembling_note_goes_on_trembling() {
        // Five times a second, from silence to full, like a very deep tremolo.
        let note = |time: f64| (TAU * 440.0 * time).sin() * (0.5 - 0.5 * (TAU * 5.0 * time).cos());
        for speed in [0.92, 1.08] {
            let heard = stretch(note, [44_100.0; 2], speed);
            let level = |from: f64| {
                let start = ((from / speed) * 44_100.0) as usize;
                let part = &heard[start - 220..start + 220];
                part.iter()
                    .fold(0.0_f64, |max, sample| max.max(sample.abs()))
            };
            for turn in 1..4 {
                let at = f64::from(turn) * 0.2;
                assert!(level(at) < 0.1, "{} at {speed}", level(at));
                assert!(level(at + 0.1) > 0.85, "{} at {speed}", level(at + 0.1));
            }
        }
    }

    #[test]
    fn a_voice_with_vibrato_stays_even() {
        // Half a semitone up and down, six times a second.
        let voice = |time: f64| (TAU * 1_320.0 * time + 6.3 * (TAU * 6.0 * time).sin()).sin();
        for speed in [0.92, 1.08] {
            let heard = stretch(voice, [44_100.0; 2], speed);
            let levels = heard[4_410..].as_chunks::<220>().0.iter().map(|part| {
                part.iter()
                    .fold(0.0_f64, |max, sample| max.max(sample.abs()))
            });
            let lowest = levels.clone().fold(1.0, f64::min);
            let highest = levels.fold(0.0, f64::max);
            assert!(lowest > 0.95 && highest < 1.05, "{lowest} to {highest}");
        }
    }

    #[test]
    fn hits_stay_sharp_and_in_their_place() {
        // Four hits a second, each a tone that fades. In between, silence.
        let hits = |time: f64| {
            let since = time.rem_euclid(0.25);
            (TAU * 700.0 * since).sin() * (-since * 40.0).exp()
        };
        for (speed, rate) in [
            (0.84, 44_100.0),
            (0.92, 44_100.0),
            (1.08, 44_100.0),
            (1.16, 44_100.0),
            (1.08, 96_000.0),
        ] {
            let heard = stretch(hits, [44_100.0, rate], speed);
            let energy = |from: f64, to: f64| -> f64 {
                let [from, to] = [from, to].map(|time| (time * rate) as usize);
                heard[from..to].iter().map(|sample| sample * sample).sum()
            };
            for hit in 1..=3 {
                let at = f64::from(hit) * 0.25 / speed;
                let early = energy(at - 0.03, at - 0.005);
                let whole = energy(at - 0.03, at + 0.1);
                assert!(early < whole * 0.02, "{}", early / whole);
                // Most of it comes at once, as in the track.
                assert!(energy(at - 0.005, at + 0.02) > whole * 0.7);
            }
        }
    }

    #[test]
    fn the_first_frame_is_already_right() {
        for speed in [0.92, 1.08] {
            let heard = stretch(|time| (TAU * 500.0 * time).sin(), [44_100.0; 2], speed);
            let first = level(&heard[..882], 500.0, 44_100.0);
            assert!((first - 1.0).abs() < 0.02, "{first}");
        }
    }

    #[test]
    fn outside_the_track_there_is_silence() {
        let source = Source {
            frames: &[[0.5; 2]; 100],
            interpolator: &Interpolator::new(),
            rate_ratio: 1.0,
        };
        let mut stretcher = Stretcher::new(44_100.0);
        assert_eq!(stretcher.next(&source, 20_000.0, 1.1), [0.0; 2]);
        assert!(stretcher.next(&source, 0.0, 1.1)[0].is_finite());
    }
}
