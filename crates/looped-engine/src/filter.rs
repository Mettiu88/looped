//! Equaliser and filter of a deck. Everything works on stereo frames.

use std::f64::consts::{FRAC_1_SQRT_2, PI, SQRT_2, TAU};

use crate::ramp::Ramp;

/// Limits between low and mid, and between mid and high, in Hz.
const CROSSOVERS_HZ: [f64; 2] = [200.0, 2_500.0];
/// What is left in the filters below this level, -120 dB, is silence.
const SILENCE: f64 = 1e-6;

/// Second-order filter with a fixed frequency.
#[derive(Clone)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    memory: [[f64; 2]; 2],
}

impl Biquad {
    /// `b` gives the numerator from the cosine and the bandwidth of the filter.
    fn new(hz: f64, rate: f64, b: impl Fn(f64, f64) -> [f64; 3]) -> Self {
        let (sin, cos) = (TAU * (hz / rate).min(0.49)).sin_cos();
        let alpha = sin * FRAC_1_SQRT_2;
        let scale = 1.0 / (1.0 + alpha);
        Self {
            b: b(cos, alpha).map(|b| b * scale),
            a: [-2.0 * cos * scale, (1.0 - alpha) * scale],
            memory: [[0.0; 2]; 2],
        }
    }

    fn low_pass(hz: f64, rate: f64) -> Self {
        Self::new(hz, rate, |cos, _| {
            [(1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0]
        })
    }

    fn high_pass(hz: f64, rate: f64) -> Self {
        Self::new(hz, rate, |cos, _| {
            [(1.0 + cos) / 2.0, -1.0 - cos, (1.0 + cos) / 2.0]
        })
    }

    fn all_pass(hz: f64, rate: f64) -> Self {
        Self::new(hz, rate, |cos, alpha| {
            [1.0 - alpha, -2.0 * cos, 1.0 + alpha]
        })
    }

    fn next(&mut self, frame: [f64; 2]) -> [f64; 2] {
        let (b, a) = (self.b, self.a);
        let mut output = frame;
        for (sample, memory) in output.iter_mut().zip(&mut self.memory) {
            let input = *sample;
            *sample = b[0] * input + memory[0];
            memory[0] = b[1] * input - a[0] * *sample + memory[1];
            memory[1] = b[2] * input - a[1] * *sample;
        }
        output
    }

    fn settle(&mut self) {
        settle(&mut self.memory);
    }
}

/// Without this, an echo too faint to hear would go on for ever, and slow down the
/// processor.
fn settle(memory: &mut [[f64; 2]; 2]) {
    if memory.iter().flatten().all(|value| value.abs() < SILENCE) {
        *memory = [[0.0; 2]; 2];
    }
}

/// Splits the sound into three bands and adds them again, each with its own gain.
///
/// Every crossover is a pair of fourth-order filters whose sum has the same level at all
/// frequencies.
pub struct Equaliser {
    /// Applied twice, like the ones below.
    low: [Biquad; 2],
    above_low: [Biquad; 2],
    mid: [Biquad; 2],
    high: [Biquad; 2],
    /// Delays the lows as the second crossover does with the rest.
    low_delay: Biquad,
    gains: [Ramp; 3],
}

impl Equaliser {
    pub fn new(rate: f32) -> Self {
        let twice = |filter: Biquad| [filter.clone(), filter];
        let [low, high] = CROSSOVERS_HZ;
        let hz = f64::from(rate);
        Self {
            low: twice(Biquad::low_pass(low, hz)),
            above_low: twice(Biquad::high_pass(low, hz)),
            mid: twice(Biquad::low_pass(high, hz)),
            high: twice(Biquad::high_pass(high, hz)),
            low_delay: Biquad::all_pass(high, hz),
            gains: [1.0; 3].map(|gain| Ramp::new(gain, 2.0, rate)),
        }
    }

    pub fn set(&mut self, band: usize, gain: f32) {
        self.gains[band].set(gain);
    }

    pub fn next(&mut self, frame: [f64; 2]) -> [f64; 2] {
        let through = |filters: &mut [Biquad; 2], frame| {
            let [first, second] = filters;
            second.next(first.next(frame))
        };
        let low = through(&mut self.low, frame);
        let above_low = through(&mut self.above_low, frame);
        let bands = [
            self.low_delay.next(low),
            through(&mut self.mid, above_low),
            through(&mut self.high, above_low),
        ];
        let mut sum = [0.0; 2];
        for (band, gain) in bands.iter().zip(&mut self.gains) {
            let gain = f64::from(gain.next());
            sum[0] += band[0] * gain;
            sum[1] += band[1] * gain;
        }
        sum
    }

    /// To be called in silence.
    pub fn settle(&mut self) {
        let pairs = [
            &mut self.low,
            &mut self.above_low,
            &mut self.mid,
            &mut self.high,
        ];
        pairs.into_iter().flatten().for_each(Biquad::settle);
        self.low_delay.settle();
    }
}

/// Where the filter cuts, in Hz: what is above it, for a negative position, or what is
/// below. None in the centre, where it does nothing.
pub fn filter_cutoff(position: f32) -> Option<f64> {
    let along = f64::from(position.abs());
    if position < 0.0 {
        Some(20_000.0 * (60.0_f64 / 20_000.0).powf(along))
    } else if position > 0.0 {
        Some(20.0 * (10_000.0_f64 / 20.0).powf(along))
    } else {
        None
    }
}

/// One knob: low-pass to the left, high-pass to the right.
///
/// It can be moved while it works, without noises.
pub struct Sweep {
    rate: f64,
    position: Ramp,
    /// For which position `gain` was computed.
    current: f32,
    /// The cutoff, as the filter needs it.
    gain: f64,
    memory: [[[f64; 2]; 2]; 2],
}

impl Sweep {
    pub fn new(rate: f32) -> Self {
        Self {
            rate: f64::from(rate),
            // From one end to the other in 40 ms: faster, it would thump.
            position: Ramp::new(0.0, 0.5, rate),
            current: 0.0,
            gain: 0.0,
            memory: Default::default(),
        }
    }

    pub fn set(&mut self, position: f32) {
        self.position.set(position);
    }

    pub fn next(&mut self, frame: [f64; 2]) -> [f64; 2] {
        let position = self.position.next();
        if position != self.current {
            if position * self.current <= 0.0 {
                self.memory = Default::default();
            }
            self.current = position;
            if let Some(hz) = filter_cutoff(position) {
                self.gain = (PI * (hz / self.rate).min(0.45)).tan();
            }
        }
        if position == 0.0 {
            return frame;
        }

        let g = self.gain;
        let a1 = 1.0 / (1.0 + g * (g + SQRT_2));
        // Near the centre it comes in gradually.
        let amount = (f64::from(position.abs()) / 0.05).min(1.0);
        let mut output = frame;
        for (side, sample) in output.iter_mut().enumerate() {
            let dry = *sample;
            // Two state variable filters in a row.
            for memory in &mut self.memory {
                let [first, second] = &mut memory[side];
                let v3 = *sample - *second;
                let band = a1 * (*first + g * v3);
                let low = *second + g * band;
                let high = *sample - SQRT_2 * band - low;
                *first = 2.0 * band - *first;
                *second = 2.0 * low - *second;
                *sample = if position < 0.0 { low } else { high };
            }
            *sample = dry + (*sample - dry) * amount;
        }
        output
    }

    /// To be called in silence.
    pub fn settle(&mut self) {
        self.memory.iter_mut().for_each(settle);
    }

    /// Back to the centre at once. Only when it is not heard.
    pub fn reset(&mut self) {
        self.position.reset(0.0);
        self.current = 0.0;
        self.memory = Default::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATES: [f32; 3] = [44_100.0, 48_000.0, 96_000.0];

    /// Level of a tone after a filter, compared to before, in dB.
    fn response(hz: f64, rate: f32, mut next: impl FnMut([f64; 2]) -> [f64; 2]) -> f64 {
        let frames = rate as usize / 2;
        let (mut sin_sum, mut cos_sum) = (0.0, 0.0);
        for i in 0..frames * 2 {
            let (sin, cos) = (i as f64 * hz / f64::from(rate) * TAU).sin_cos();
            let [left, right] = next([sin, -sin]);
            assert!((left + right).abs() < 1e-9);
            // The first half lets the filter settle.
            if i >= frames {
                sin_sum += left * sin;
                cos_sum += left * cos;
            }
        }
        20.0 * (sin_sum.hypot(cos_sum) * 2.0 / frames as f64).log10()
    }

    fn equaliser(rate: f32, gains: [f32; 3]) -> Equaliser {
        let mut equaliser = Equaliser::new(rate);
        for (band, gain) in gains.into_iter().enumerate() {
            equaliser.set(band, gain);
        }
        equaliser
    }

    fn sweep(rate: f32, position: f32) -> Sweep {
        let mut sweep = Sweep::new(rate);
        sweep.set(position);
        sweep
    }

    #[test]
    fn a_flat_equaliser_leaves_every_level_as_it_is() {
        for rate in RATES {
            for hz in [
                30.0, 100.0, 200.0, 400.0, 1_000.0, 2_500.0, 5_000.0, 15_000.0,
            ] {
                let mut flat = equaliser(rate, [1.0; 3]);
                let level = response(hz, rate, |frame| flat.next(frame));
                assert!(level.abs() < 0.01, "{hz} Hz at {rate}: {level:.3} dB");
            }
        }
    }

    #[test]
    fn each_band_can_be_removed_or_raised() {
        let tones = [60.0, 700.0, 8_000.0];
        for rate in RATES {
            for band in 0..3 {
                for (index, hz) in tones.into_iter().enumerate() {
                    let mut gains = [1.0; 3];
                    gains[band] = 0.0;
                    let mut without = equaliser(rate, gains);
                    let level = response(hz, rate, |frame| without.next(frame));
                    gains[band] = 2.0;
                    let mut with_more = equaliser(rate, gains);
                    let raised = response(hz, rate, |frame| with_more.next(frame));
                    if index == band {
                        assert!(level < -35.0, "{hz} Hz: {level:.1} dB");
                        assert!((raised - 6.0).abs() < 0.3, "{hz} Hz: {raised:.1} dB");
                    } else {
                        assert!(level.abs() < 0.3, "{hz} Hz: {level:.1} dB");
                        assert!(raised.abs() < 0.3, "{hz} Hz: {raised:.1} dB");
                    }
                }
            }
        }
    }

    #[test]
    fn the_sweep_cuts_where_it_says() {
        for rate in RATES {
            for position in [-1.0, -0.6, -0.3, 0.3, 0.6, 1.0] {
                let cutoff = filter_cutoff(position).unwrap();
                let level = |hz| {
                    let mut sweep = sweep(rate, position);
                    response(hz, rate, |frame| sweep.next(frame))
                };
                let (kept, removed) = if position < 0.0 {
                    (cutoff / 4.0, cutoff * 4.0)
                } else {
                    (cutoff * 4.0, cutoff / 4.0)
                };
                assert!((level(cutoff) + 6.0).abs() < 0.3, "at {position}");
                if kept < 15_000.0 {
                    assert!(level(kept).abs() < 0.3, "at {position}");
                }
                if (10.0..15_000.0).contains(&removed) {
                    assert!(level(removed) < -40.0, "at {position}");
                }
            }
        }
    }

    #[test]
    fn the_sweep_in_the_centre_is_not_there() {
        let mut sweep = sweep(44_100.0, 0.0);
        assert_eq!(sweep.next([0.123, -0.456]), [0.123, -0.456]);
        assert_eq!(filter_cutoff(0.0), None);
    }

    #[test]
    fn echoes_end_in_true_silence() {
        let mut equaliser = equaliser(44_100.0, [1.0; 3]);
        let mut sweep = sweep(44_100.0, 1.0);
        for _ in 0..4_410 {
            sweep.next(equaliser.next([1.0, 1.0]));
        }
        for _ in 0..44_100 {
            equaliser.settle();
            sweep.settle();
            sweep.next(equaliser.next([0.0; 2]));
        }
        assert_eq!(sweep.next(equaliser.next([0.0; 2])), [0.0; 2]);
    }
}
