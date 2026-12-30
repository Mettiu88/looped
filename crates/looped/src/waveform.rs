//! The level of a track over time, split into three bands, to be drawn.

use std::f64::consts::{FRAC_1_SQRT_2, TAU};
use std::ops::Range;

/// Limits between bass and mids, and between mids and treble, in Hz.
const CROSSOVERS_HZ: [f64; 2] = [200.0, 2_500.0];
/// Enough to look continuous at the closest zoom.
const COLUMNS_PER_SECOND: u32 = 300;
/// More than the pixels it is drawn on.
const OVERVIEW_COLUMNS: usize = 1_024;
/// Of the wave in the library.
const WAVE_COLUMNS: usize = 512;

/// Peak of bass, mids and treble, from 0 to 255.
pub type Column = [u8; 3];
/// The whole track, small enough to be kept for every track of the library.
pub type Wave = Vec<Column>;

pub struct Waveform {
    columns: Vec<Column>,
    columns_per_second: f64,
    /// The whole track, in at most `OVERVIEW_COLUMNS`.
    pub overview: Vec<Column>,
}

impl Waveform {
    pub fn new(frames: &[[f32; 2]], sample_rate: u32) -> Self {
        let frames_per_column = (sample_rate / COLUMNS_PER_SECOND).max(1) as usize;
        let mut bands = Bands::new(sample_rate);
        let columns: Vec<Column> = frames
            .chunks(frames_per_column)
            .map(|frames| {
                let mut peaks = [0.0_f32; 3];
                for [left, right] in frames {
                    let levels = bands.split((left + right) * 0.5);
                    for (peak, level) in peaks.iter_mut().zip(levels) {
                        *peak = peak.max(level.abs());
                    }
                }
                peaks.map(|peak| (peak.min(1.0) * 255.0).round() as u8)
            })
            .collect();
        let overview = in_groups(&columns, OVERVIEW_COLUMNS).collect();
        Self {
            columns,
            columns_per_second: f64::from(sample_rate) / frames_per_column as f64,
            overview,
        }
    }

    pub fn wave(&self) -> Wave {
        in_groups(&self.overview, WAVE_COLUMNS).collect()
    }

    /// The part between two times in seconds, in groups no shorter than `shortest`
    /// seconds. Gives the start and the end of each group, and its peaks.
    ///
    /// Groups always begin at the same points of the track, or the waveform would
    /// shimmer while it scrolls.
    pub fn part(
        &self,
        seconds: Range<f64>,
        shortest: f64,
    ) -> impl Iterator<Item = (Range<f64>, Column)> {
        let group = (shortest * self.columns_per_second).ceil().max(1.0) as usize;
        let group_at = |time: f64| (time.max(0.0) * self.columns_per_second) as usize / group;
        let groups = self.columns.chunks(group).enumerate();
        let first = group_at(seconds.start);
        let count = (group_at(seconds.end) + 1).saturating_sub(first);
        groups.skip(first).take(count).map(move |(index, columns)| {
            let start = index * group;
            let time = |column: usize| column as f64 / self.columns_per_second;
            (time(start)..time(start + columns.len()), highest(columns))
        })
    }
}

/// The same columns in `most` groups at most, as long as each other but the last one.
pub fn in_groups(columns: &[Column], most: usize) -> impl Iterator<Item = Column> {
    let group = columns.len().div_ceil(most.max(1)).max(1);
    columns.chunks(group).map(highest)
}

fn highest(columns: &[Column]) -> Column {
    columns.iter().fold([0; 3], |mut highest, column| {
        for (highest, level) in highest.iter_mut().zip(column) {
            *highest = (*highest).max(*level);
        }
        highest
    })
}

/// Splits a sound into bass, mids and treble.
struct Bands {
    bass: Filter,
    above_bass: Filter,
    mids: Filter,
    treble: Filter,
}

impl Bands {
    fn new(sample_rate: u32) -> Self {
        let [low, high] = CROSSOVERS_HZ;
        Self {
            bass: Filter::new(low, sample_rate, false),
            above_bass: Filter::new(low, sample_rate, true),
            mids: Filter::new(high, sample_rate, false),
            treble: Filter::new(high, sample_rate, true),
        }
    }

    fn split(&mut self, sample: f32) -> [f32; 3] {
        let above_bass = self.above_bass.next(sample);
        [
            self.bass.next(sample),
            self.mids.next(above_bass),
            self.treble.next(sample),
        ]
    }
}

/// Second-order Butterworth filter: 12 dB per octave.
pub struct Filter {
    b: [f32; 3],
    a: [f32; 2],
    memory: [f32; 2],
}

impl Filter {
    pub fn new(cutoff_hz: f64, sample_rate: u32, high_pass: bool) -> Self {
        // A cutoff beyond half the rate makes no sense: stay below.
        let cutoff = (cutoff_hz / f64::from(sample_rate)).min(0.49);
        let (sin, cos) = (TAU * cutoff).sin_cos();
        let alpha = sin * FRAC_1_SQRT_2;
        let scale = 1.0 / (1.0 + alpha);
        let (outer, inner) = if high_pass {
            ((1.0 + cos) / 2.0, -(1.0 + cos))
        } else {
            ((1.0 - cos) / 2.0, 1.0 - cos)
        };
        Self {
            b: [outer, inner, outer].map(|b| (b * scale) as f32),
            a: [-2.0 * cos, 1.0 - alpha].map(|a| (a * scale) as f32),
            memory: [0.0; 2],
        }
    }

    pub fn next(&mut self, input: f32) -> f32 {
        let output = self.b[0] * input + self.memory[0];
        self.memory[0] = self.b[1] * input - self.a[0] * output + self.memory[1];
        self.memory[1] = self.b[2] * input - self.a[1] * output;
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tone at half of full scale, silent in the first second.
    fn tone(hz: f64, sample_rate: u32) -> Waveform {
        let frames: Vec<_> = (0..sample_rate * 3)
            .map(|i| f64::from(i) / f64::from(sample_rate))
            .map(|time| match time {
                0.0..1.0 => [0.0; 2],
                _ => [((time * hz * TAU).sin() * 0.5) as f32; 2],
            })
            .collect();
        Waveform::new(&frames, sample_rate)
    }

    #[test]
    fn each_band_takes_its_frequencies_at_every_rate() {
        for rate in [22_050, 44_100, 48_000, 96_000] {
            for (hz, band) in [(50.0, 0), (700.0, 1), (8_000.0, 2)] {
                let peaks = highest(&tone(hz, rate).columns[500..]);
                for (index, peak) in peaks.into_iter().enumerate() {
                    if index == band {
                        assert!((115..=135).contains(&peak), "{hz} Hz: {peaks:?}");
                    } else {
                        assert!(peak < 20, "{hz} Hz: {peaks:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_part_has_the_right_times_and_levels() {
        for rate in [44_100, 48_000] {
            let waveform = tone(700.0, rate);
            for (time, peaks) in waveform.part(0.5..1.5, 0.01) {
                assert!(time.start < 1.51 && time.end > 0.49);
                assert!(time.end - time.start >= 0.0099);
                if time.end < 0.999 {
                    assert_eq!(peaks, [0; 3]);
                } else if time.start > 1.01 {
                    assert!(peaks[1] > 115);
                }
            }
        }
    }

    #[test]
    fn groups_do_not_depend_on_where_the_part_begins() {
        let waveform = tone(700.0, 44_100);
        let starts = |from: f64| -> Vec<f64> {
            let part = waveform.part(from..from + 1.0, 0.05);
            part.map(|(time, _)| time.start).collect()
        };
        let later = starts(0.52);
        assert!(
            starts(0.5)
                .iter()
                .filter(|t| **t > 0.6)
                .all(|t| later.contains(t) || *t > 1.5)
        );
    }

    #[test]
    fn a_part_outside_the_track_is_empty() {
        let waveform = tone(700.0, 44_100);
        assert_eq!(waveform.part(5.0..6.0, 0.01).count(), 0);
        assert!(waveform.part(-2.0..-1.0, 0.01).count() <= 1);
        assert_eq!(Waveform::new(&[], 44_100).part(0.0..1.0, 0.01).count(), 0);
    }

    #[test]
    fn the_overview_covers_the_whole_track() {
        let overview = tone(700.0, 44_100).overview;
        assert!(overview.len() <= OVERVIEW_COLUMNS);
        let third = overview.len() / 3;
        assert_eq!(overview[third / 2], [0; 3]);
        assert!(overview[2 * third][1] > 115 && overview.last().unwrap()[1] > 115);
        let wave = tone(700.0, 44_100).wave();
        assert!((WAVE_COLUMNS / 2..=WAVE_COLUMNS).contains(&wave.len()));
        assert_eq!(wave[wave.len() / 6], [0; 3]);
        assert!(wave[wave.len() * 2 / 3][1] > 115);
    }
}
