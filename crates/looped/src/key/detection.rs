//! From the sound to the key.

use std::f64::consts::TAU;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use looped_engine::Track;
use rustfft::{FftPlanner, num_complex::Complex};

use super::Key;

/// What is listened to, in Hz, split into bass, middle and high notes.
const BANDS: [f64; 4] = [40.0, 200.0, 1_000.0, 4_200.0];
/// Length of the pieces looked at, in seconds, rounded up to a power of two of frames and kept
/// below half a second. Close notes can be told apart, and chords do not run into each other.
const PIECE: f64 = 0.37;
const LONGEST_PIECE: f64 = 0.5;
/// Quieter notes do not count, compared to the loudest one of the same moment.
const QUIETEST: f32 = 0.01;
/// A moment is silent if its loudest note is below this, compared to full scale.
const SILENCE: f32 = 1e-4;
/// Below this pitch notes are too close to tell how the track is tuned, in Hz.
const TUNING_FROM: f64 = 150.0;
/// Further than this from a note, in semitones, a sound belongs to none.
const OUT_OF_TUNE: f64 = 0.35;

/// How much each note is expected in a key, from its first one. Our own, simple on purpose: the
/// notes of the chord, then those of the scale, then the others.
const MAJOR: Notes = [1.0, 0.0, 0.5, 0.0, 0.8, 0.5, 0.0, 0.9, 0.0, 0.5, 0.0, 0.4];
const MINOR: Notes = [1.0, 0.0, 0.5, 0.8, 0.0, 0.5, 0.0, 0.9, 0.4, 0.0, 0.5, 0.2];
/// Dance music is more often minor than major.
const MINOR_ADVANTAGE: f64 = 0.1;
/// The notes must look like those of a key at least this much, from -1 to 1...
const LIKENESS: f64 = 0.6;
/// ...and not be all as strong as each other, as in a noise.
const VARIETY: f64 = 0.1;

/// How much there is of each of the twelve notes, from C.
type Notes = [f64; 12];

/// A sound with a pitch, at one moment.
struct Peak {
    /// In semitones, with C at the multiples of 12.
    pitch: f64,
    hz: f64,
    /// Compared to the loudest one of the same moment.
    level: f64,
}

/// None if there is no clear key, or if it was cancelled.
pub fn find_key(track: &Track, cancelled: &AtomicBool) -> Option<Key> {
    let peaks = peaks(track, cancelled)?;
    let bands = notes(&peaks, tuning(&peaks));
    key(&bands)
}

fn peaks(track: &Track, cancelled: &AtomicBool) -> Option<Vec<Peak>> {
    let rate = f64::from(track.sample_rate());
    let mut length = ((rate * PIECE) as usize).next_power_of_two();
    if length as f64 > rate * LONGEST_PIECE {
        length /= 2;
    }
    let fft = FftPlanner::<f32>::new().plan_fft_forward(length);
    let window: Vec<f32> = (0..length)
        .map(|index| (0.5 - 0.5 * (TAU * index as f64 / length as f64).cos()) as f32)
        .collect();
    let step = rate / length as f64;
    let bins = (BANDS[0] / step).ceil() as usize..(BANDS[3] / step) as usize;
    // A very low rate has nothing up there.
    let bins = bins.start.max(1)..bins.end.min(length / 2 - 1);

    let mut spectrum = vec![Complex::default(); length];
    let mut levels = vec![0.0_f32; bins.end + 1];
    let mut peaks = Vec::new();
    for start in (0..track.frames().len().saturating_sub(length - 1)).step_by(length / 2) {
        if cancelled.load(Relaxed) {
            return None;
        }
        let piece = &track.frames()[start..start + length];
        for ((value, [left, right]), window) in spectrum.iter_mut().zip(piece).zip(&window) {
            *value = Complex::new((left + right) * window, 0.0);
        }
        fft.process(&mut spectrum);
        for (level, value) in levels.iter_mut().zip(&spectrum) {
            *level = value.norm();
        }
        let loudest = levels[bins.clone()].iter().copied().fold(0.0, f32::max);
        if loudest <= SILENCE * length as f32 {
            continue;
        }
        for bin in bins.clone() {
            let [before, here, after] = [levels[bin - 1], levels[bin], levels[bin + 1]];
            if here <= before || here < after || here <= loudest * QUIETEST {
                continue;
            }
            // The top of the curve through the three points is the exact pitch.
            let [before, here, after] = [before, here, after].map(|l| f64::from(l.max(1e-9)).ln());
            let offset = 0.5 * (before - after) / (before - 2.0 * here + after);
            let hz = (bin as f64 + offset) * step;
            peaks.push(Peak {
                pitch: 69.0 + 12.0 * (hz / 440.0).log2(),
                hz,
                level: f64::from(levels[bin] / loudest),
            });
        }
    }
    Some(peaks)
}

/// How far the notes of the track are from the usual ones, in semitones.
fn tuning(peaks: &[Peak]) -> f64 {
    let (mut x, mut y) = (0.0, 0.0);
    for peak in peaks.iter().filter(|peak| peak.hz > TUNING_FROM) {
        let (sin, cos) = (TAU * peak.pitch).sin_cos();
        x += peak.level * cos;
        y += peak.level * sin;
    }
    f64::atan2(y, x) / TAU
}

/// In each band.
fn notes(peaks: &[Peak], tuning: f64) -> [Notes; 3] {
    let mut bands = [[0.0; 12]; 3];
    for peak in peaks {
        let pitch = peak.pitch - tuning;
        let distance = (pitch - pitch.round()).abs();
        if distance < OUT_OF_TUNE {
            let band = BANDS[1..3].partition_point(|end| *end <= peak.hz);
            let note = pitch.round().rem_euclid(12.0) as usize;
            bands[band][note] += peak.level * (1.0 - 2.0 * distance);
        }
    }
    bands
}

/// The key whose notes are most like these.
fn key(bands: &[Notes; 3]) -> Option<Key> {
    // Every band counts the same, however loud it is.
    let mut notes = [0.0; 12];
    for band in bands {
        let most = band.iter().copied().fold(0.0, f64::max);
        if most > 0.0 {
            for (note, level) in notes.iter_mut().zip(band) {
                *note += level / most;
            }
        }
    }
    let mean = notes.iter().sum::<f64>() / 12.0;
    let variance = notes.iter().map(|note| (note - mean).powi(2)).sum::<f64>() / 12.0;
    if mean == 0.0 || variance.sqrt() < VARIETY * mean {
        return None;
    }
    let mut best = (f64::MIN, None);
    for key in Key::all() {
        let (expected, advantage) = if key.minor {
            (&MINOR, MINOR_ADVANTAGE)
        } else {
            (&MAJOR, 0.0)
        };
        let mut from_tonic = notes;
        from_tonic.rotate_left(usize::from(key.tonic));
        let likeness = likeness(&from_tonic, expected);
        if likeness + advantage > best.0 {
            best = (likeness + advantage, (likeness >= LIKENESS).then_some(key));
        }
    }
    best.1
}

/// The correlation, from -1 to 1.
fn likeness(notes: &Notes, expected: &Notes) -> f64 {
    let from_mean = |notes: &Notes| {
        let mean = notes.iter().sum::<f64>() / 12.0;
        notes.map(|note| note - mean)
    };
    let (notes, expected) = (from_mean(notes), from_mean(expected));
    let product = |a: &Notes, b: &Notes| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let size = (product(&notes, &notes) * product(&expected, &expected)).sqrt();
    if size == 0.0 {
        0.0
    } else {
        product(&notes, &expected) / size
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Four chords, each of its notes with some harmonics.
    fn music(tonic: i32, minor: bool, rate: u32, tuning: f64) -> Track {
        let third = if minor { 3 } else { 4 };
        let chords = [0, 5, 7, 0].map(|root| [root - 12, root, root + third, root + 7]);
        let frame = |index| {
            let time = f64::from(index) / f64::from(rate);
            let chord = chords[(time / 1.5) as usize % 4];
            let notes = chord.iter().flat_map(|note| {
                let hz = 440.0 * ((f64::from(tonic - 9 + note) + tuning) / 12.0).exp2();
                (1..5).map(move |harmonic| {
                    let harmonic = f64::from(harmonic);
                    (TAU * hz * harmonic * time).sin() / harmonic * 0.08
                })
            });
            [notes.sum::<f64>() as f32; 2]
        };
        Track::new((0..rate * 12).map(frame).collect(), rate)
    }

    fn found(track: &Track) -> Option<&'static str> {
        find_key(track, &AtomicBool::new(false)).map(Key::name)
    }

    #[test]
    fn simple_music_has_its_key_at_any_rate_and_tuning() {
        assert_eq!(found(&music(0, false, 44_100, 0.0)), Some("C"));
        assert_eq!(found(&music(9, true, 44_100, 0.0)), Some("Am"));
        assert_eq!(found(&music(6, true, 48_000, 0.3)), Some("F#m"));
        assert_eq!(found(&music(3, false, 22_050, -0.3)), Some("Eb"));
        assert_eq!(found(&music(2, true, 8_000, 0.0)), Some("Dm"));
        assert_eq!(found(&music(7, false, 96_000, 0.0)), Some("G"));
    }

    #[test]
    fn silence_noise_single_notes_and_drums_have_none() {
        let mut state = 1_u32;
        let mut noise = move || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f64::from(state >> 8) / f64::from(1 << 24) - 0.5
        };
        let noise = (0..441_000).map(|_| [noise() as f32; 2]).collect();
        let note = |hz: f64| (0..441_000).map(move |i| (TAU * hz * f64::from(i) / 44_100.0).sin());
        let note = note(330.0).map(|sample| [sample as f32 * 0.5; 2]).collect();
        for frames in [
            noise,
            note,
            vec![[0.0; 2]; 441_000],
            vec![[0.5; 2]; 100],
            vec![],
        ] {
            assert_eq!(found(&Track::new(frames, 44_100)), None);
        }
        let drums = crate::beats::tests::song(44_100, 124.0, 0.1, 20.0);
        assert_eq!(found(&drums), None);
    }

    #[test]
    fn it_stops_when_cancelled() {
        let track = music(0, false, 44_100, 0.0);
        assert_eq!(find_key(&track, &AtomicBool::new(true)), None);
    }
}
