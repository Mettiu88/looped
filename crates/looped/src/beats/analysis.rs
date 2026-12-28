//! Finds tempo and beats of a track. How it works is explained in `docs/technical/beats.md`.

use std::f64::consts::TAU;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use looped_engine::Track;

use super::{BEATS_IN_A_BAR, Grid, closest};
use crate::waveform::Filter;

const SLOWEST: f64 = 70.0;
const FASTEST: f64 = 180.0;
/// Attacks are looked for in the bands separated by these frequencies, in Hz.
const CROSSOVERS_HZ: [f64; 3] = [150.0, 800.0, 5_000.0];
const BANDS: usize = CROSSOVERS_HZ.len() + 1;
/// How many times per second the strength of the attacks is measured.
const MOMENTS_PER_SECOND: u32 = 344;
/// Time in which the level of a band forgets an attack, in seconds.
const RELEASE: f64 = 0.06;
/// Among a tempo, its double and its half, the closest to this is the most likely.
const LIKELY_BPM: f64 = 122.0;
/// How quickly the tempos further away become unlikely, in octaves.
const LIKELY_WIDTH: f64 = 1.0;
/// How similar two beats in a row must be to count, or not to count, as the same.
const AS_STRONG: f64 = 0.9;
const MUCH_WEAKER: f64 = 0.4;
/// Below this regularity, from 0 to 1, there is no beat.
const REGULAR: f64 = 0.05;
/// Without a regular beat the track is heard in parts as long as this, in seconds.
const PART: f64 = 20.0;
/// Fewer parts could agree by chance.
const FEWEST_PARTS: usize = 5;
/// The share of the parts that must have the same tempo, and how close it must be.
const AGREEING: f64 = 0.75;
const SAME_TEMPO: f64 = 0.03;

/// What was found of the beats of a track. Nothing if it was cancelled.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tempo {
    /// None if there is no regular beat.
    pub grid: Option<Grid>,
    /// Only without a grid: the tempo of a track played by hand, that moves a little.
    pub rough_bpm: Option<f64>,
}

pub fn find_tempo(track: &Track, cancelled: &AtomicBool) -> Tempo {
    let Some(attacks) = Attacks::new(track, cancelled) else {
        return Tempo::default();
    };
    let grid = attacks.rough_bpm().map(|bpm| {
        let bpm = attacks.precise_bpm(bpm);
        Grid {
            bpm,
            first_beat: attacks.first_beat(bpm),
        }
    });
    let rough_bpm = match grid {
        Some(_) => None,
        None => attacks.bpm_of_parts(cancelled),
    };
    Tempo { grid, rough_bpm }
}

/// The tempo on which most parts of a track agree, double and half included. Of the two, the one
/// found more often.
fn common_bpm(parts: &[f64]) -> Option<f64> {
    if parts.len() < FEWEST_PARTS {
        return None;
    }
    let is_close = |speed: f64| (speed - 1.0).abs() < SAME_TEMPO;
    let agreeing = |centre: f64| -> Vec<f64> {
        let speeds = parts.iter().map(|bpm| closest(*bpm, centre).1);
        let speeds = speeds.filter(|speed| is_close(*speed));
        speeds.map(|speed| centre / speed).collect()
    };
    let as_it_is = |centre: f64| parts.iter().filter(|bpm| is_close(*bpm / centre)).count();
    let known = parts.iter().copied().filter(|bpm| *bpm > 0.0);
    let centre = known.max_by_key(|bpm| (agreeing(*bpm).len(), as_it_is(*bpm)))?;
    let mut agreeing = agreeing(centre);
    agreeing.sort_by(f64::total_cmp);
    let is_enough = agreeing.len() as f64 >= parts.len() as f64 * AGREEING;
    is_enough.then(|| agreeing[agreeing.len() / 2].round())
}

/// How strongly the sound starts at each moment.
struct Attacks {
    per_second: f64,
    bands: [Vec<f32>; BANDS],
    /// All the bands together, with an average of zero.
    all: Vec<f32>,
}

impl Attacks {
    fn new(track: &Track, cancelled: &AtomicBool) -> Option<Self> {
        let rate = track.sample_rate();
        let frames_per_moment = (rate / MOMENTS_PER_SECOND).max(1) as usize;
        let per_second = f64::from(rate) / frames_per_moment as f64;
        let mut low = CROSSOVERS_HZ.map(|hz| Filter::new(hz, rate, false));
        let mut high = CROSSOVERS_HZ.map(|hz| Filter::new(hz, rate, true));
        let forget = (-1.0 / (RELEASE * f64::from(rate))).exp() as f32;

        let mut levels = [0.0_f32; BANDS];
        let mut history: [Vec<f32>; BANDS] = Default::default();
        for frames in track.frames().chunks(frames_per_moment) {
            if cancelled.load(Relaxed) {
                return None;
            }
            for [left, right] in frames {
                let sample = (left + right) * 0.5;
                for (band, level) in levels.iter_mut().enumerate() {
                    let above = band.checked_sub(1);
                    let sound = above.map_or(sample, |filter| high[filter].next(sample));
                    let sound = low.get_mut(band).map_or(sound, |filter| filter.next(sound));
                    *level = (*level * forget).max(sound.abs());
                }
            }
            for (history, level) in history.iter_mut().zip(levels) {
                history.push(level);
            }
        }

        let bands = history.map(|levels| rises(&levels));
        let count = bands[0].len();
        let mut all: Vec<f32> = (0..count)
            .map(|moment| bands.iter().map(|band| band[moment]).sum())
            .collect();
        remove_average(&mut all);
        Some(Self {
            per_second,
            bands,
            all,
        })
    }

    /// How much some attacks look like themselves after a time in seconds, from 0 to 1.
    fn similarity(&self, attacks: &[f32]) -> impl Fn(f64) -> f64 + use<> {
        // Two bars at the slowest tempo.
        let longest = (self.per_second * 60.0 / SLOWEST * 8.0) as usize + 2;
        let at = |delay: usize| -> f64 {
            let later = attacks.get(delay..).unwrap_or_default();
            let sum: f32 = attacks.iter().zip(later).map(|(a, b)| a * b).sum();
            f64::from(sum) / later.len().max(1) as f64
        };
        let itself = at(0).max(1e-9);
        let similarity: Vec<f64> = (0..longest).map(|delay| at(delay) / itself).collect();
        let per_second = self.per_second;
        move |seconds| {
            let delay = seconds * per_second;
            let (index, part) = (delay as usize, delay.fract());
            similarity[index] * (1.0 - part) + similarity[index + 1] * part
        }
    }

    /// Of a track played by hand. None if its parts do not agree.
    fn bpm_of_parts(&self, cancelled: &AtomicBool) -> Option<f64> {
        let length = (PART * self.per_second) as usize;
        let mut parts = Vec::new();
        for part in 0..self.all.len() / length {
            if cancelled.load(Relaxed) {
                return None;
            }
            let moments = part * length..(part + 1) * length;
            let mut all = self.all[moments.clone()].to_vec();
            remove_average(&mut all);
            let part = Self {
                per_second: self.per_second,
                bands: self.bands.each_ref().map(|b| b[moments.clone()].to_vec()),
                all,
            };
            let (bpm, _) = part.most_regular(&part.similarity(&part.all), &part.bass());
            parts.push(bpm);
        }
        common_bpm(&parts)
    }

    /// The similarity of the bass alone.
    fn bass(&self) -> impl Fn(f64) -> f64 + use<> {
        let mut bass = self.bands[0].clone();
        remove_average(&mut bass);
        self.similarity(&bass)
    }

    /// The most likely tempo and its regularity. Both are 0 in silence.
    fn most_regular(&self, all: &impl Fn(f64) -> f64, bass: &impl Fn(f64) -> f64) -> (f64, f64) {
        // The bass counts twice: hi-hats are often as regular as the beats, but halfway.
        let after = |seconds: f64| (all(seconds) + bass(seconds)) / 2.0;
        let score = |bpm: f64| {
            let beat = 60.0 / bpm;
            let similar = [1.0, 2.0, 3.0, 4.0, 8.0].map(|beats| after(beats * beat));
            similar.iter().sum::<f64>() / similar.len() as f64
        };
        let mut best = (0.0, 0.0, 0.0);
        let mut bpm = SLOWEST;
        while bpm <= FASTEST {
            let away = (bpm / LIKELY_BPM).log2() / LIKELY_WIDTH;
            let regularity = score(bpm);
            let likely = regularity * (-0.5 * away * away).exp();
            if likely > best.0 {
                best = (likely, bpm, regularity);
            }
            bpm *= 1.001;
        }
        let (_, bpm, regularity) = best;
        (bpm, regularity)
    }

    /// Within half a percent. None if nothing repeats regularly enough.
    fn rough_bpm(&self) -> Option<f64> {
        let (all, bass) = (self.similarity(&self.all), self.bass());
        let (bpm, regularity) = self.most_regular(&all, &bass);
        if regularity < REGULAR {
            return None;
        }
        let beat = 60.0 / bpm;
        Some(
            if bass(beat / 2.0) > bass(beat) * AS_STRONG && bpm * 2.0 <= FASTEST {
                // Halfway there is a beat like the others.
                bpm * 2.0
            } else if bass(beat) < bass(beat * 2.0) * MUCH_WEAKER && bpm / 2.0 >= SLOWEST {
                // One beat out of two is something else.
                bpm / 2.0
            } else {
                bpm
            },
        )
    }

    /// How much the attacks follow a tempo from the beginning to the end.
    fn strength(&self, bpm: f64) -> f64 {
        let turn = TAU * bpm / 60.0 / self.per_second;
        [1.0, 2.0, 4.0]
            .map(|times| wave(&self.all, turn * times).0)
            .iter()
            .sum()
    }

    fn precise_bpm(&self, rough: f64) -> f64 {
        let seconds = self.all.len() as f64 / self.per_second;
        // Attacks that drift apart by an eighth of a beat over the whole track.
        let step = 60.0 / seconds / 8.0;
        let steps = (rough * 0.007 / step).ceil() as i32;
        let around = |centre: f64, step: f64, steps: i32| {
            let tempos = (-steps..=steps).map(|index| centre + f64::from(index) * step);
            tempos
                .map(|bpm| (self.strength(bpm), bpm))
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap_or_default()
        };
        let (_, bpm) = around(rough, step, steps);
        let (strength, bpm) = around(bpm, step / 10.0, 10);
        // Nearly all music made with a computer has a whole number of beats per minute.
        let whole = bpm.round();
        if (bpm - whole).abs() < step && self.strength(whole) > strength * 0.98 {
            whole
        } else {
            bpm
        }
    }

    /// The first beat of a bar, within the first bar of the track.
    fn first_beat(&self, bpm: f64) -> f64 {
        let beat = 60.0 / bpm * self.per_second;
        let bins = beat.round() as usize;
        // Every beat of the track, one over the other. The bass counts more: hi-hats are
        // often halfway.
        let mut one = vec![0.0_f64; bins];
        for (band, attacks) in self.bands.iter().enumerate() {
            let weight = if band == 0 { 2.0 } else { 1.0 };
            for (moment, attack) in attacks.iter().enumerate() {
                let along = (moment as f64 / beat).fract();
                one[(along * bins as f64) as usize % bins] += f64::from(*attack) * weight;
            }
        }
        let near = |index: usize| -> f64 {
            (0..5)
                .map(|shift| one[(index + bins + shift - 2) % bins])
                .sum()
        };
        let peak = (0..bins)
            .max_by(|a, b| near(*a).total_cmp(&near(*b)))
            .unwrap_or_default();
        // Between a moment and the next.
        let (mut sum, mut weight) = (0.0, 0.0);
        for shift in -2..=2_i32 {
            let level = one[(peak as i32 + shift).rem_euclid(bins as i32) as usize];
            sum += level * f64::from(shift);
            weight += level;
        }
        let phase = (peak as f64 + 0.5 + sum / f64::max(weight, 1e-9)) / bins as f64 * beat;

        // The bar begins on the beat with the strongest bass.
        let mut bar = [0.0_f64; BEATS_IN_A_BAR as usize];
        let count = ((self.all.len() as f64 - phase) / beat) as usize;
        for index in 0..count {
            let moment = (phase + index as f64 * beat) as usize;
            let around = moment.saturating_sub(4)..(moment + 5).min(self.all.len());
            let attack: f32 = self.bands[0][around].iter().sum();
            bar[index % bar.len()] += f64::from(attack);
        }
        let first = (0..bar.len())
            .max_by(|a, b| bar[*a].total_cmp(&bar[*b]).then(b.cmp(a)))
            .unwrap_or_default();
        (phase + first as f64 * beat) / self.per_second
    }
}

fn remove_average(values: &mut [f32]) {
    let average = values.iter().sum::<f32>() / values.len().max(1) as f32;
    values.iter_mut().for_each(|value| *value -= average);
}

/// How much a level rises at each moment, whatever its volume.
fn rises(levels: &[f32]) -> Vec<f32> {
    let average = levels.iter().sum::<f32>() / levels.len().max(1) as f32;
    let loudness = |level: f32| (1.0 + 10.0 * level / average.max(1e-4)).ln();
    let mut previous = loudness(0.0);
    let rise = |level: &f32| {
        let loudness = loudness(*level);
        (loudness - std::mem::replace(&mut previous, loudness)).max(0.0)
    };
    levels.iter().map(rise).collect()
}

/// Strength and phase of a wave inside some values. `turn` is its angle at each one.
fn wave(values: &[f32], turn: f64) -> (f64, f64) {
    let (sin, cos) = turn.sin_cos();
    let (mut x, mut y) = (1.0, 0.0);
    let (mut along, mut across) = (0.0, 0.0);
    for value in values {
        along += f64::from(*value) * x;
        across += f64::from(*value) * y;
        (x, y) = (x * cos - y * sin, x * sin + y * cos);
    }
    (along.hypot(across), across.atan2(along))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::beats::tests::song;

    fn find(track: &Track) -> Option<Grid> {
        let tempo = find_tempo(track, &AtomicBool::new(false));
        assert_eq!(tempo.rough_bpm, None);
        tempo.grid
    }

    #[test]
    fn most_parts_must_agree_on_a_tempo() {
        // Double and half count, the one found more often wins.
        let parts = [128.0, 129.0, 64.5, 127.0, 128.5, 90.0];
        assert_eq!(common_bpm(&parts), Some(129.0));
        assert_eq!(common_bpm(&[85.0, 86.0, 85.5, 171.0, 170.0]), Some(86.0));
        assert_eq!(common_bpm(&[128.0, 129.0, 64.5, 90.0, 150.0]), None);
        assert_eq!(common_bpm(&[128.0; 4]), None);
        assert_eq!(common_bpm(&[0.0; 9]), None);
        assert_eq!(common_bpm(&[]), None);
    }

    /// Distance of a time from the closest beat, in seconds.
    fn error(grid: Grid, time: f64) -> f64 {
        let beats = (time - grid.first_beat) * grid.bpm / 60.0;
        (beats - beats.round()) * 60.0 / grid.bpm
    }

    #[test]
    fn tempo_and_beats_are_found_at_every_tempo_and_rate() {
        let tempos = [
            70.0, 77.7, 85.0, 92.35, 100.0, 113.0, 124.0, 128.43, 140.0, 160.5, 174.0, 180.0,
        ];
        for (index, bpm) in tempos.into_iter().enumerate() {
            let rate = [44_100, 48_000, 22_050][index % 3];
            let start = 0.1 + index as f64 * 0.037;
            let grid = find(&song(rate, bpm, start, 40.0)).expect("no beat");
            assert!(
                (grid.bpm - bpm).abs() < 0.05,
                "{} instead of {bpm}",
                grid.bpm
            );
            for time in [start, start + 60.0 / bpm * 50.0] {
                let error = error(grid, time);
                assert!(error.abs() < 0.01, "{error} s away at {bpm}");
            }
        }
    }

    #[test]
    fn the_bar_begins_on_the_strongest_beat() {
        let grid = find(&song(44_100, 120.0, 0.7, 40.0)).unwrap();
        // The song begins on the first beat of a bar, two seconds long.
        let bars = (grid.first_beat - 0.7) / 2.0;
        assert!((bars - bars.round()).abs() < 0.01, "{}", grid.first_beat);
    }

    #[test]
    fn without_a_regular_beat_there_is_no_grid() {
        let mut seed = 1_u32;
        let mut random = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1 << 24) as f32
        };
        let track = |frames: Vec<f32>| Track::new(frames.iter().map(|s| [*s; 2]).collect(), 44_100);
        let count = 44_100 * 40;
        assert_eq!(find(&track(vec![0.0; count])), None);
        assert_eq!(find(&track(vec![])), None);
        assert_eq!(find(&track(vec![0.5; 100])), None);
        let tone = (0..count).map(|i| (i as f32 * 0.02).sin() * 0.5).collect();
        assert_eq!(find(&track(tone)), None);
        // Long enough to be heard in parts too.
        let count = 44_100 * 130;
        assert_eq!(
            find(&track((0..count).map(|_| random() - 0.5).collect())),
            None
        );
        // Hits, but at random: about two per second.
        let mut level = 0.0;
        let hits = (0..count).map(|_| {
            if random() < 2.0 / 44_100.0 {
                level = 1.0;
            }
            level *= 0.9995;
            level * (random() - 0.5)
        });
        assert_eq!(find(&track(hits.collect())), None);
    }

    #[test]
    fn a_cancelled_search_stops() {
        assert_eq!(
            find_tempo(&song(44_100, 120.0, 0.0, 5.0), &AtomicBool::new(true)),
            Tempo::default()
        );
    }
}
