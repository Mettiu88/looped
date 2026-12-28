//! Keeps the sound within what the device accepts, without cutting it.

use std::collections::VecDeque;

/// How long before a peak the volume starts to go down. The sound is delayed as much.
const LOOK_AHEAD_SECONDS: f32 = 0.002;
/// Time to go back up, by about two thirds.
const RELEASE_SECONDS: f32 = 0.1;

pub struct Limiter {
    /// The sound on its way out, in a circle.
    delay: Vec<[f32; 2]>,
    /// The gains being averaged, in the same circle.
    gains: Vec<f32>,
    next: usize,
    /// Of `gains`. In this precision, adding and removing them leaves no error.
    sum: f64,
    /// The lowest gains needed by the sound on its way out, with their time, from the
    /// lowest to the latest. Never holds more than fits in it at the beginning.
    needed: VecDeque<(u64, f32)>,
    time: u64,
    gain: f32,
    release: f32,
}

impl Limiter {
    pub fn new(sample_rate: f32) -> Self {
        let length = (LOOK_AHEAD_SECONDS * sample_rate).ceil().max(1.0) as usize;
        Self {
            delay: vec![[0.0; 2]; length],
            gains: vec![1.0; length],
            next: 0,
            sum: length as f64,
            needed: VecDeque::with_capacity(length + 2),
            time: 0,
            gain: 1.0,
            release: 1.0 - (-1.0 / (RELEASE_SECONDS * sample_rate)).exp(),
        }
    }

    /// Returns the frame of a moment ago, with its volume lowered if it has to be.
    /// The second value is that volume, 1 if it is untouched.
    pub fn next(&mut self, frame: [f32; 2]) -> ([f32; 2], f32) {
        let needed = 1.0 / frame[0].abs().max(frame[1].abs()).max(1.0);
        while self.needed.back().is_some_and(|(_, gain)| *gain >= needed) {
            self.needed.pop_back();
        }
        self.needed.push_back((self.time, needed));
        let length = self.delay.len();
        if self.needed[0].0 + (length as u64) < self.time {
            self.needed.pop_front();
        }
        self.time += 1;

        // Down at once, up slowly.
        let mut rising = self.gain + (1.0 - self.gain) * self.release;
        // The last hundredth of a decibel would take forever.
        if rising > 0.999 {
            rising = 1.0;
        }
        self.gain = rising.min(self.needed[0].1);

        // The average turns a sudden drop into a slope that ends when the peak comes out.
        let gain_out = std::mem::replace(&mut self.gains[self.next], self.gain);
        self.sum += f64::from(self.gain) - f64::from(gain_out);
        let gain = (self.sum / length as f64) as f32;
        let delayed = std::mem::replace(&mut self.delay[self.next], frame);
        self.next = (self.next + 1) % length;
        // Rounding can exceed the maximum by a hair.
        (delayed.map(|sample| (sample * gain).clamp(-1.0, 1.0)), gain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    const RATE: f32 = 44_100.0;

    fn sine(i: usize, hz: f32) -> f32 {
        ((i as f32 * hz / RATE).fract() * TAU).sin()
    }

    #[test]
    fn a_sound_within_the_maximum_is_only_delayed() {
        let mut limiter = Limiter::new(RATE);
        let input: Vec<_> = (0..5_000).map(|i| [sine(i, 440.0), -0.3]).collect();
        let output: Vec<_> = input.iter().map(|frame| limiter.next(*frame)).collect();
        let delay = limiter.delay.len();
        assert_eq!(delay, 89);
        for (before, (after, gain)) in input.iter().zip(&output[delay..]) {
            assert_eq!((before, *gain), (after, 1.0));
        }
    }

    #[test]
    fn peaks_never_exceed_the_maximum_and_are_not_cut() {
        let mut limiter = Limiter::new(RATE);
        let capacity = limiter.needed.capacity();
        // Peaks of different heights, close together and far apart.
        let input = |i: usize| {
            let level = [0.5, 3.0, 0.9, 1.7, 1.1, 0.2, 1.4][i / 37 % 7];
            sine(i, 997.0) * level
        };
        for i in 0..100_000 {
            let (_, gain) = limiter.next([input(i), 0.0]);
            if i >= limiter.delay.len() {
                let delayed = input(i - limiter.delay.len());
                assert!((delayed * gain).abs() <= 1.0001, "cut at {i}");
            }
        }
        // It must not allocate on the audio thread.
        assert_eq!(limiter.needed.capacity(), capacity);
    }

    #[test]
    fn a_loud_tone_stays_a_tone() {
        let mut limiter = Limiter::new(RATE);
        for i in 0..22_050 {
            limiter.next([sine(i, 441.0) * 2.0; 2]);
        }
        let (mut sin, mut cos, mut power) = (0.0, 0.0, 0.0);
        for i in 22_050..44_100 {
            let sample = f64::from(limiter.next([sine(i, 441.0) * 2.0; 2]).0[0]);
            let angle = i as f64 * 441.0 / f64::from(RATE) * std::f64::consts::TAU;
            sin += sample * angle.sin();
            cos += sample * angle.cos();
            power += sample * sample;
        }
        let tone = 2.0 * (sin * sin + cos * cos) / 22_050.0;
        let distortion = (1.0 - tone / power).max(0.0).sqrt();
        // A cut would add more than 20%.
        assert!(distortion < 0.01, "{distortion}");
    }

    #[test]
    fn the_volume_comes_back_after_a_peak() {
        let mut limiter = Limiter::new(RATE);
        limiter.next([4.0; 2]);
        let gains: Vec<_> = (0..88_200).map(|_| limiter.next([0.5; 2]).1).collect();
        assert!(gains[100] < 0.3);
        assert!(gains[8_820] > 0.8);
        assert_eq!(*gains.last().unwrap(), 1.0);
    }
}
