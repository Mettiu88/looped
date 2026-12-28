//! How loud a track sounds, to play them all at the same level. See
//! `docs/technical/key-and-loudness.md`.

use std::f64::consts::PI;

/// The loudness of every track, in LUFS.
const TARGET: f64 = -14.0;
/// How much a track can go up, in decibels. What would need more is a recording of almost
/// nothing, and its noise would become deafening.
pub const MOST: f64 = 20.0;
/// The loudness is that of pieces of 0.4 seconds, one every 0.1.
const STEPS_PER_SECOND: u32 = 10;
const STEPS_IN_A_PIECE: usize = 4;
/// Pieces quieter than this do not count, in LUFS...
const SILENCE: f64 = -70.0;
/// ...nor those that are so much quieter than the others, in decibels.
const PAUSE: f64 = -10.0;

/// How much to raise or lower a track to bring it to the common level, in decibels. Its peaks
/// do not go over full scale because of it.
pub fn correction(frames: &[[f32; 2]], sample_rate: u32) -> f32 {
    let Some(loudness) = loudness(frames, sample_rate) else {
        return 0.0;
    };
    let peak = frames.iter().flatten().fold(0.0_f32, |m, s| m.max(s.abs()));
    let room = -20.0 * f64::from(peak).log10();
    let wanted = TARGET - loudness;
    wanted.min(room.clamp(0.0, MOST)) as f32
}

/// The loudest moment of a short sound, in LUFS. None for less than a piece.
pub fn loudest(frames: &[[f32; 2]], sample_rate: u32) -> Option<f64> {
    pieces(frames, sample_rate)
        .into_iter()
        .max_by(f64::total_cmp)
        .map(decibels)
}

/// In LUFS, according to ITU-R BS.1770. None for silence, or for less than a piece.
fn loudness(frames: &[[f32; 2]], sample_rate: u32) -> Option<f64> {
    let pieces = pieces(frames, sample_rate);
    let above = |level: f64| {
        let loud = pieces.iter().filter(|power| decibels(**power) > level);
        let (count, sum) = loud.fold((0, 0.0), |(count, sum), power| (count + 1, sum + power));
        (count > 0).then(|| decibels(sum / f64::from(count)))
    };
    above(above(SILENCE)? + PAUSE)
}

/// The power of each piece, as the ear hears it.
fn pieces(frames: &[[f32; 2]], sample_rate: u32) -> Vec<f64> {
    let mut filters = [Weighting::new(sample_rate.into()); 2];
    let step = (sample_rate / STEPS_PER_SECOND).max(1) as usize;
    let steps = frames.chunks_exact(step).map(|frames| {
        let power = frames.iter().map(|frame| {
            let [left, right] = [0, 1].map(|side| filters[side].next(frame[side].into()));
            left * left + right * right
        });
        power.sum::<f64>() / step as f64
    });
    let steps: Vec<f64> = steps.collect();
    let pieces = steps.windows(STEPS_IN_A_PIECE);
    pieces
        .map(|steps| steps.iter().sum::<f64>() / STEPS_IN_A_PIECE as f64)
        .collect()
}

/// From the power of a weighted sound to LUFS.
fn decibels(power: f64) -> f64 {
    -0.691 + 10.0 * power.log10()
}

/// What the ear hears of a sound: high notes more, the lowest ones less. Two filters of the
/// second order, one after the other.
#[derive(Clone, Copy)]
struct Weighting {
    /// For each filter: three factors for the input, two for the output.
    factors: [[f64; 5]; 2],
    memory: [[f64; 2]; 2],
}

impl Weighting {
    /// The standard gives the factors at 48 kHz only: these are the filters they come from.
    fn new(rate: f64) -> Self {
        let filter = |hz: f64, q: f64| {
            let k = (PI * hz / rate).tan();
            (k, q, 1.0 + k / q + k * k)
        };
        let poles = |(k, q, a): (f64, f64, f64)| {
            let first = 2.0 * (k * k - 1.0) / a;
            (first, (1.0 - k / q + k * k) / a)
        };
        let shelf = filter(1_681.974_450_955_533, 0.707_175_236_955_419_6);
        let (k, q, a) = shelf;
        let high = 10.0_f64.powf(3.999_843_853_973_347 / 20.0);
        let middle = high.powf(0.499_666_774_154_541_6);
        let (first, second) = poles(shelf);
        let shelf = [
            (high + middle * k / q + k * k) / a,
            2.0 * (k * k - high) / a,
            (high - middle * k / q + k * k) / a,
            first,
            second,
        ];
        let (first, second) = poles(filter(38.135_470_876_024_44, 0.500_327_037_323_877_3));
        Self {
            factors: [shelf, [1.0, -2.0, 1.0, first, second]],
            memory: [[0.0; 2]; 2],
        }
    }

    fn next(&mut self, sample: f64) -> f64 {
        let mut sample = sample;
        for ([b0, b1, b2, a1, a2], [first, second]) in self.factors.iter().zip(&mut self.memory) {
            let out = b0 * sample + *first;
            *first = b1 * sample - a1 * out + *second;
            *second = b2 * sample - a2 * out;
            sample = out;
        }
        sample
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    fn tone(rate: u32, hz: f64, level_db: f64, seconds: u32) -> Vec<[f32; 2]> {
        let level = 10.0_f64.powf(level_db / 20.0);
        let frame = |i| (TAU * hz * f64::from(i) / f64::from(rate)).sin() * level;
        let frames = 0..rate * seconds;
        frames.map(|i| [frame(i) as f32; 2]).collect()
    }

    fn assert_close(found: f64, expected: f64) {
        assert!((found - expected).abs() < 0.1, "{found} not {expected}");
    }

    /// The cases of EBU Tech 3341: a tone of 1 kHz on both sides sounds as loud as its level.
    #[test]
    fn loudness_is_that_of_the_standard() {
        for rate in [22_050, 44_100, 48_000, 96_000] {
            let loudness = |frames: &[_]| loudness(frames, rate).unwrap();
            assert_close(loudness(&tone(rate, 1_000.0, -23.0, 20)), -23.0);
            assert_close(loudness(&tone(rate, 1_000.0, -33.0, 20)), -33.0);
            // Quieter parts do not count.
            let parts = [(-36.0, 10), (-23.0, 60), (-36.0, 10)];
            let parts = parts.map(|(level, seconds)| tone(rate, 1_000.0, level, seconds));
            assert_close(loudness(&parts.concat()), -23.0);
        }
    }

    #[test]
    fn high_notes_sound_louder_than_low_ones() {
        let at = |hz| loudness(&tone(48_000, hz, -23.0, 5), 48_000).unwrap();
        assert!(at(30.0) < -26.0);
        assert!(at(5_000.0) > -20.5);
    }

    #[test]
    fn the_correction_leaves_the_peaks_within_full_scale() {
        let correction = |frames: &[_]| f64::from(correction(frames, 44_100));
        assert_close(correction(&tone(44_100, 1_000.0, -20.0, 5)), 6.0);
        assert_close(correction(&tone(44_100, 1_000.0, -4.0, 5)), -10.0);
        let mut quiet = tone(44_100, 1_000.0, -30.0, 5);
        assert_close(correction(&quiet), 16.0);
        quiet[1_000] = [0.5, 0.0];
        assert_close(correction(&quiet), 6.02);
        // Already over: it stays as it is.
        quiet[1_000] = [1.2, 0.0];
        assert_close(correction(&quiet), 0.0);
        assert_close(correction(&tone(44_100, 1_000.0, -60.0, 5)), MOST);
    }

    #[test]
    fn silence_and_very_short_sounds_are_left_alone() {
        assert_eq!(correction(&[[0.0; 2]; 44_100], 44_100), 0.0);
        assert_eq!(correction(&[[0.5; 2]; 100], 44_100), 0.0);
        assert_eq!(correction(&[], 44_100), 0.0);
    }
}
