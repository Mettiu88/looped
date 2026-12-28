//! Tempo and beats of a track. See `docs/technical/beats.md`.

mod analysis;
mod search;
mod tap;
mod view;

use std::ops::Range;

use looped_engine::Beats;

pub use analysis::{Tempo, find_tempo};
pub use search::{Batch, Found, Search};
pub use tap::Taps;
pub use view::{Change, State, show};

/// Doubling and halving stop here.
const BPM: std::ops::RangeInclusive<f64> = 20.0..=400.0;

pub const BEATS_IN_A_BAR: i64 = 4;

/// How to bring a tempo to another one: two beats of one track can go with one of the other, so
/// the smallest change wins. Returns the beats of the first for each one of the second, and the
/// change of speed.
pub fn closest(bpm: f64, other: f64) -> (f64, f64) {
    [1.0, 2.0, 0.5]
        .map(|times| (times, other * times / bpm))
        .into_iter()
        .min_by(|a, b| a.1.ln().abs().total_cmp(&b.1.ln().abs()))
        .unwrap_or((1.0, 1.0))
}

/// Beats at the same distance from each other, for the whole track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub bpm: f64,
    /// The first beat of a bar, in seconds. Beats go on in both directions.
    pub first_beat: f64,
}

impl Grid {
    /// Length of a beat, in seconds.
    pub fn beat(&self) -> f64 {
        60.0 / self.bpm
    }

    pub fn beats(&self) -> Beats {
        Beats {
            at: self.first_beat,
            every: self.beat(),
        }
    }

    /// The closest point at a whole number of times some beats from the first one.
    pub fn nearest(&self, time: f64, beats: f64) -> f64 {
        let step = self.beat() * beats;
        self.first_beat + ((time - self.first_beat) / step).round() * step
    }

    /// The beats between two times, and whether each is the first of a bar.
    pub fn between(&self, seconds: Range<f64>) -> impl Iterator<Item = (f64, bool)> {
        let index = |time: f64| ((time - self.first_beat) / self.beat()).ceil() as i64;
        let grid = *self;
        (index(seconds.start)..index(seconds.end)).map(move |index| {
            let time = grid.first_beat + index as f64 * grid.beat();
            (time, index.rem_euclid(BEATS_IN_A_BAR) == 0)
        })
    }

    /// With another tempo and the same first beat, or unchanged if it makes no sense.
    fn with_bpm(self, bpm: f64) -> Self {
        let bpm = if BPM.contains(&bpm) { bpm } else { self.bpm };
        Self { bpm, ..self }
    }
}

/// What is known of the beats of a track, once it has been analysed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TrackBeats {
    /// By the computer. None if there is no regular beat.
    pub found: Option<Grid>,
    /// By the user, if they had to.
    pub corrected: Option<Grid>,
    /// By the computer, if there is a tempo but not regular enough for a grid.
    pub rough_bpm: Option<f64>,
}

impl TrackBeats {
    pub fn grid(&self) -> Option<Grid> {
        self.corrected.or(self.found)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use looped_engine::Track;
    use std::f64::consts::TAU;

    #[test]
    fn beats_are_listed_in_both_directions_from_the_first() {
        let grid = Grid {
            bpm: 120.0,
            first_beat: 1.0,
        };
        let beats: Vec<_> = grid.between(-0.1..3.1).collect();
        let expected = [
            (0.0, false),
            (0.5, false),
            (1.0, true),
            (1.5, false),
            (2.0, false),
            (2.5, false),
            (3.0, true),
        ];
        assert_eq!(beats, expected);
    }

    #[test]
    fn a_tempo_that_makes_no_sense_is_refused() {
        let grid = Grid {
            bpm: 30.0,
            first_beat: 1.0,
        };
        assert_eq!(grid.with_bpm(15.0), grid);
        assert_eq!(grid.with_bpm(60.0).bpm, 60.0);
    }

    /// A drum machine: kick on every beat, deeper on the first of four, hi-hat halfway.
    pub fn song(sample_rate: u32, bpm: f64, start: f64, seconds: f64) -> Track {
        let beat = 60.0 / bpm;
        let mut noise = 1_u32;
        let frame = |index| {
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = f64::from(noise >> 8) / f64::from(1 << 24) - 0.5;
            let beats = (f64::from(index) / f64::from(sample_rate) - start) / beat;
            let along = beats.rem_euclid(1.0) * beat;
            let halfway = (beats + 0.5).rem_euclid(1.0) * beat;
            let is_first = beats.floor() as i64 % BEATS_IN_A_BAR == 0;
            let level = if is_first { 0.7 } else { 0.4 };
            let kick = (TAU * 60.0 * along).sin() * (-along * 20.0).exp() * level;
            let click = noise * (-along * 200.0).exp() * 0.3;
            let hat = noise * (-halfway * 60.0).exp() * 0.2;
            [(kick + click + hat) as f32; 2]
        };
        let count = (seconds * f64::from(sample_rate)) as u32;
        Track::new((0..count).map(frame).collect(), sample_rate)
    }
}
