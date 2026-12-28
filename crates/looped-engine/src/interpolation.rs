//! The sound between two frames of a track.

use std::f64::consts::PI;

/// Frames that contribute to each point, half on each side.
const TAPS: usize = 32;
/// Points between two frames with weights of their own. In between, they are blended.
const PHASES: usize = 512;
/// Shape of the window: higher is less noise, but duller at the highest frequencies.
const BETA: f64 = 9.0;

/// Weights of a sinc curve inside a Kaiser window, for every phase.
pub struct Interpolator {
    weights: Vec<[f32; TAPS]>,
}

impl Interpolator {
    /// Allocates: not for the audio thread.
    pub fn new() -> Self {
        let half = TAPS as f64 / 2.0;
        let weights = |phase: usize| {
            let fraction = phase as f64 / PHASES as f64;
            std::array::from_fn(|tap| {
                let distance = tap as f64 - (half - 1.0) - fraction;
                let sinc = if distance.abs() < 1e-9 {
                    1.0
                } else {
                    (PI * distance).sin() / (PI * distance)
                };
                let inside = (1.0 - (distance / half).powi(2)).max(0.0);
                (sinc * bessel(BETA * inside.sqrt()) / bessel(BETA)) as f32
            })
        };
        Self {
            weights: (0..=PHASES).map(weights).collect(),
        }
    }

    /// The sound at a position between two frames. On a frame, it is exactly that frame.
    /// Outside the track there is silence.
    pub fn at(&self, frames: &[[f32; 2]], position: f64) -> [f32; 2] {
        if position < 0.0 {
            return [0.0; 2];
        }
        let index = position as usize;
        let fraction = position - index as f64;
        if fraction == 0.0 {
            return frames.get(index).copied().unwrap_or_default();
        }
        let phase = fraction * PHASES as f64;
        let blend = phase.fract() as f32;
        let from = &self.weights[phase as usize];
        let to = &self.weights[phase as usize + 1];

        let mut sum = [0.0; 2];
        let mut add = |tap: usize, frame: &[f32; 2]| {
            let weight = from[tap] + (to[tap] - from[tap]) * blend;
            sum[0] += frame[0] * weight;
            sum[1] += frame[1] * weight;
        };
        // The first frame may fall before the beginning of the track.
        let end = index + TAPS / 2 + 1;
        let missing = TAPS.saturating_sub(end);
        let start = (end + missing - TAPS).min(frames.len());
        for (tap, frame) in (missing..TAPS).zip(&frames[start..]) {
            add(tap, frame);
        }
        sum
    }
}

/// Modified Bessel function of the first kind, order zero.
fn bessel(x: f64) -> f64 {
    let mut term = 1.0;
    let mut sum = 1.0;
    for k in 1..40 {
        term *= (x / 2.0 / f64::from(k)).powi(2);
        sum += term;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    const RATE: f64 = 44_100.0;

    fn tone(hz: f64) -> Vec<[f32; 2]> {
        let sine = |i: u32| (f64::from(i) * hz / RATE * TAU).sin() as f32 * 0.5;
        (0..20_000).map(|i| [sine(i), -sine(i)]).collect()
    }

    /// Noise added to a tone played at another speed, and change of its level, in dB.
    fn distortion(hz: f64, speed: f64) -> (f64, f64) {
        let (interpolator, frames) = (Interpolator::new(), tone(hz));
        let heard: Vec<f64> = (0..10_000)
            .map(|i| interpolator.at(&frames, 100.3 + f64::from(i) * speed)[0].into())
            .collect();
        // The tone that fits best; what remains is noise.
        let wave = |i: usize| (i as f64 * hz * speed / RATE * TAU).sin_cos();
        let (mut ss, mut cc, mut sc, mut hs, mut hc) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (i, sample) in heard.iter().enumerate() {
            let (sin, cos) = wave(i);
            ss += sin * sin;
            cc += cos * cos;
            sc += sin * cos;
            hs += sample * sin;
            hc += sample * cos;
        }
        let scale = ss * cc - sc * sc;
        let (a, b) = ((hs * cc - hc * sc) / scale, (hc * ss - hs * sc) / scale);
        let noise = heard.iter().enumerate().map(|(i, sample)| {
            let (sin, cos) = wave(i);
            (sample - a * sin - b * cos).powi(2)
        });
        let noise = (noise.sum::<f64>() / heard.len() as f64).sqrt();
        let level = a.hypot(b);
        (
            20.0 * (noise * 2.0_f64.sqrt() / level).log10(),
            20.0 * (level / 0.5).log10(),
        )
    }

    #[test]
    fn tones_stay_clean_at_every_speed() {
        for speed in [0.5, 0.92, 0.9999, 1.0235, 1.08, 1.16] {
            for hz in [60.0, 1_000.0, 5_000.0, 10_000.0, 14_000.0, 18_000.0] {
                let (noise, level) = distortion(hz, speed);
                assert!(noise < -85.0, "{hz} Hz at {speed}: noise {noise:.0} dB");
                assert!(level.abs() < 0.01, "{hz} Hz at {speed}: {level:.3} dB");
            }
        }
    }

    #[test]
    fn a_frame_is_exact_and_both_sides_are_independent() {
        let (interpolator, frames) = (Interpolator::new(), tone(1_000.0));
        assert_eq!(interpolator.at(&frames, 500.0), frames[500]);
        let [left, right] = interpolator.at(&frames, 500.4);
        assert!(left != 0.0 && left == -right);
    }

    #[test]
    fn the_edges_of_the_track_are_continuous_and_silence_is_outside() {
        let interpolator = Interpolator::new();
        // A slow tone, that begins and ends near zero.
        let frames: Vec<_> = (0..=100)
            .map(|i| [(f64::from(i) / 100.0 * PI).sin() as f32; 2])
            .collect();
        for step in 0..1_000 {
            let position = f64::from(step) * 0.1;
            let expected = (position / 100.0 * PI).sin() as f32;
            let heard = interpolator.at(&frames, position)[0];
            assert!((heard - expected).abs() < 0.01, "{heard} at {position}");
        }
        assert_eq!(interpolator.at(&frames, 500.5), [0.0; 2]);
        assert_eq!(interpolator.at(&[], 0.5), [0.0; 2]);
        assert!(interpolator.at(&[[1.0; 2]; 4], 1.5)[0].is_finite());
    }
}
