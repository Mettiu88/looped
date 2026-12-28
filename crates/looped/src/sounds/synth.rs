//! The computed sounds. Each function returns the sound as it comes, at any level.

use std::f32::consts::TAU;

pub const RATE: u32 = 44_100;
const STEP: f32 = 1.0 / RATE as f32;

pub type Frames = Vec<[f32; 2]>;

/// The same at every run.
struct Noise(u32);

impl Noise {
    /// From -1 to 1.
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1 << 23) as f32 - 1.0
    }
}

/// Lets a band through. The frequency can change at every sample.
#[derive(Default)]
struct Band {
    low: f32,
    band: f32,
}

impl Band {
    /// `width` goes from 0, very narrow, to 2.
    fn next(&mut self, sample: f32, hz: f32, width: f32) -> f32 {
        let g = (std::f32::consts::PI * hz.min(18_000.0) * STEP).tan();
        let high = (sample - self.low - (g + width) * self.band) / (1.0 + g * (g + width));
        let band = g * high + self.band;
        let low = g * band + self.low;
        self.band = 2.0 * band - self.band;
        self.low = 2.0 * low - self.low;
        band * width
    }

    fn low(&mut self, sample: f32, hz: f32) -> f32 {
        self.next(sample, hz, 1.4);
        self.low
    }
}

/// A sawtooth without the harmonics that would fold back. `turns` is its phase.
fn saw(turns: f32, hz: f32) -> f32 {
    let harmonics = (14_000.0 / hz).clamp(1.0, 30.0) as u32;
    let harmonic = |number: u32| (turns * number as f32 * TAU).sin() / number as f32;
    (1..=harmonics).map(harmonic).sum::<f32>() * 0.6
}

fn mono(seconds: f32, mut sample: impl FnMut(f32) -> f32) -> Vec<f32> {
    let count = (seconds * RATE as f32) as usize;
    (0..count).map(|i| sample(i as f32 * STEP)).collect()
}

/// Opens and closes a sound without clicks.
fn gate(time: f32, seconds: f32, attack: f32, release: f32) -> f32 {
    let open = (time / attack).clamp(0.0, 1.0);
    open * ((seconds - time) / release).clamp(0.0, 1.0)
}

/// Adds a room around a sound, and the time it takes to die away.
fn in_a_room(dry: &[f32], seconds: f32, amount: f32) -> Frames {
    let count = dry.len() + (seconds * RATE as f32) as usize;
    let wet = [0, 23].map(|spread| {
        let mut sum = vec![0.0; count];
        for delay in [1_116, 1_188, 1_277, 1_356, 1_491, 1_617] {
            let delay = delay + spread;
            // Down by 60 dB at the end.
            let feedback = 0.001_f32.powf(delay as f32 * STEP / seconds);
            let mut line = vec![0.0; count];
            let mut dark = 0.0;
            for index in 0..count {
                let back = index.checked_sub(delay).map_or(0.0, |before| line[before]);
                dark += (back - dark) * 0.7;
                line[index] = dry.get(index).unwrap_or(&0.0) + dark * feedback;
                sum[index] += back / 6.0;
            }
        }
        for delay in [556, 341] {
            let mut line = vec![0.0; count];
            for index in 0..count {
                let back = index.checked_sub(delay).map_or(0.0, |before| line[before]);
                line[index] = sum[index] + back * 0.5;
                sum[index] = back - line[index] * 0.5;
            }
        }
        sum
    });
    let fade = (0.05 * RATE as f32) as usize;
    let frame = |index: usize| {
        let close = ((count - index) as f32 / fade as f32).min(1.0);
        let dry = dry.get(index).unwrap_or(&0.0);
        [0, 1].map(|side| (dry + wet[side][index] * amount) * close)
    };
    (0..count).map(frame).collect()
}

/// Repeats at a distance in time, quieter each time, that go on from the end to the beginning:
/// the sound can be repeated without a gap.
fn echo_around(dry: &[f32], seconds: f32) -> Frames {
    let count = dry.len();
    let delay = (seconds * RATE as f32) as usize;
    let frame = |index: usize| {
        let mut frame = [dry[index]; 2];
        for time in 1..5_usize {
            let before = (index + count * 4 - delay * time) % count;
            // From one side to the other.
            frame[time % 2] += dry[before] * 0.55_f32.powi(time as i32);
        }
        frame
    };
    (0..count).map(frame).collect()
}

/// Several horns blown together.
fn horns(seconds: f32) -> Vec<f32> {
    let mut turns = [0.0_f32; 4];
    let mut band = Band::default();
    mono(seconds, |time| {
        // The air takes a moment to come and to go.
        let bend =
            1.0 - 0.12 * (-time * 45.0).exp() - 0.06 * (1.0 - (seconds - time) * 20.0).max(0.0);
        let mut sum = 0.0;
        for (turns, hz) in turns.iter_mut().zip([311.0, 372.0, 466.0, 469.0]) {
            let hz = hz * bend;
            *turns = (*turns + hz * STEP).fract();
            sum += saw(*turns, hz);
        }
        let sum = (sum * 1.4).tanh();
        let sound = sum * 0.5 + band.next(sum, 1_700.0, 0.9);
        sound * gate(time, seconds, 0.008, 0.05)
    })
}

pub fn air_horn() -> Frames {
    in_a_room(&horns(1.3), 0.7, 0.25)
}

pub fn air_horn_x3() -> Frames {
    let mut all = Vec::new();
    for (blow, pause) in [(0.17, 0.06), (0.17, 0.06), (1.2, 0.0)] {
        all.extend(horns(blow));
        all.extend(mono(pause, |_| 0.0));
    }
    in_a_room(&all, 0.7, 0.25)
}

/// Goes up and down in four seconds. Everything in it repeats a whole number of times, so the
/// end joins the beginning.
pub fn siren() -> Frames {
    const LENGTH: f32 = 4.0;
    let along = |time: f32| time / LENGTH * TAU;
    let dry = mono(LENGTH, |time| {
        let hz = 950.0 - 400.0 * along(time).cos();
        // The sum of the frequencies until now.
        let turns = 950.0 * f64::from(time) - 400.0 * f64::from(LENGTH / TAU * along(time).sin());
        let sound = saw(turns.fract() as f32, hz);
        (sound * 1.6).tanh()
    });
    echo_around(&dry, 0.09)
}

/// A tone that trembles, and its echoes.
pub fn dub_siren() -> Frames {
    const LENGTH: f32 = 2.4;
    const TREMBLES: f32 = 5.0;
    const HELD: f32 = 1.4;
    let dry = mono(LENGTH, |time| {
        let turns = 700.0 * time - 260.0 / (TAU * TREMBLES) * (TAU * TREMBLES * time).cos();
        let hz = 700.0 + 260.0 * (TAU * TREMBLES * time).sin();
        (saw(turns.fract(), hz) * 1.8).tanh() * gate(time, HELD, 0.005, 0.03)
    });
    echo_around(&dry, 0.3)
}

pub fn whistle() -> Frames {
    let mut noise = Noise(3);
    let mut air = Band::default();
    let (mut turns, mut second) = (0.0_f32, 0.0_f32);
    let dry = mono(1.15, |time| {
        // The pea inside turns about 32 times per second.
        let pea = (TAU * 32.0 * time).sin();
        turns = (turns + (2_950.0 + 110.0 * pea) * STEP).fract();
        second = (second + (3_170.0 + 90.0 * pea) * STEP).fract();
        let tone = (turns * TAU).sin() + (second * TAU).sin() * 0.6;
        let breath = air.next(noise.next(), 3_100.0, 0.3) * 0.5;
        let blows = gate(time, 0.2, 0.01, 0.03) + gate(time - 0.3, 0.8, 0.01, 0.06);
        (tone * (0.65 + 0.35 * pea) + breath) * blows
    });
    in_a_room(&dry, 0.6, 0.3)
}

pub fn bell() -> Frames {
    // How a bell sounds: its notes are not multiples of each other. Height, level, decay.
    const NOTES: [(f32, f32, f32); 8] = [
        (0.5, 0.5, 0.9),
        (1.0, 1.0, 1.3),
        (1.19, 0.8, 1.6),
        (1.5, 0.4, 2.2),
        (2.0, 0.9, 2.0),
        (2.74, 0.5, 3.5),
        (3.0, 0.4, 4.0),
        (4.07, 0.35, 6.0),
    ];
    let dry = mono(3.5, |time| {
        let note = |(height, level, decay): (f32, f32, f32)| {
            let beat = 1.0 + 0.15 * (TAU * 1.7 * height * time).sin();
            (TAU * 587.0 * height * time).sin() * level * beat * (-time * decay).exp()
        };
        let sound: f32 = NOTES.into_iter().map(note).sum();
        sound * gate(time, 3.5, 0.001, 0.4)
    });
    in_a_room(&dry, 1.0, 0.2)
}

/// A piece of music for the record that is spun back.
fn record() -> Vec<f32> {
    let mut noise = Noise(11);
    mono(9.0, |time| {
        let beat = time % 0.5;
        let kick = (TAU * (50.0 * beat - 3.0 * (-beat * 40.0).exp())).sin() * (-beat * 9.0).exp();
        let half = (time + 0.25) % 0.5;
        let hat = noise.next() * (-half * 40.0).exp() * 0.5;
        let snare = noise.next() * (-((time + 0.5) % 1.0) * 16.0).exp() * 0.7;
        let root = [110.0, 130.8, 98.0, 146.8][(time / 2.0) as usize % 4];
        let chord = [1.0, 1.5, 2.0, 2.4].map(|times| saw((root * times * time).fract(), 900.0));
        kick + hat + snare + chord.iter().sum::<f32>() * 0.3
    })
}

pub fn rewind() -> Frames {
    const LENGTH: f32 = 1.9;
    let record = record();
    let mut position = record.len() as f32 - 2.0;
    let mut needle = Band::default();
    let mut noise = Noise(5);
    let dry = mono(LENGTH, |time| {
        // A push of the hand, then the plate slows down by itself.
        let speed = 7.5 * (time * 14.0).min(1.0) * (1.0 - time / LENGTH).powf(1.3);
        position = (position - speed).max(0.0);
        let (index, part) = (position as usize, position.fract());
        let sound = record[index] * (1.0 - part) + record[index + 1] * part;
        let hiss = needle.next(noise.next(), 800.0 + 900.0 * speed, 0.8);
        (sound + hiss * 0.12 * speed) * (speed * 1.5).min(1.0) * gate(time, LENGTH, 0.004, 0.05)
    });
    in_a_room(&dry, 0.4, 0.15)
}

pub fn riser() -> Frames {
    const LENGTH: f32 = 4.0;
    let mut noise = Noise(7);
    let (mut wind, mut turns, mut beat) = (Band::default(), [0.0_f32; 3], 0.0_f32);
    let dry = mono(LENGTH, |time| {
        let along = time / LENGTH;
        let hz = 110.0 * 8.0_f32.powf(along);
        let mut tone = 0.0;
        for (turns, detune) in turns.iter_mut().zip([0.994, 1.0, 1.007]) {
            *turns = (*turns + hz * detune * STEP).fract();
            tone += saw(*turns, hz);
        }
        // It trembles faster and faster.
        beat = (beat + (4.0 + 20.0 * along * along) * STEP).fract();
        let tremble = 0.7 + 0.3 * (beat * TAU).cos();
        let wind = wind.next(noise.next(), 250.0 * 36.0_f32.powf(along), 0.5) * 2.5;
        (tone * 0.35 * tremble + wind)
            * (0.15 + 0.85 * along * along)
            * gate(time, LENGTH, 0.05, 0.02)
    });
    in_a_room(&dry, 0.6, 0.35)
}

pub fn sub_drop() -> Frames {
    const LENGTH: f32 = 2.6;
    let mut turns = 0.0_f32;
    let dry = mono(LENGTH, |time| {
        turns = (turns + (30.0 + 95.0 * (-time * 1.9).exp()) * STEP).fract();
        // A little dirt, to be heard by small speakers too.
        ((turns * TAU).sin() * 2.2).tanh() * gate(time, LENGTH, 0.004, 1.2)
    });
    dry.into_iter().map(|sample| [sample; 2]).collect()
}

pub fn impact() -> Frames {
    let mut noise = Noise(9);
    let (mut debris, mut turns) = (Band::default(), 0.0_f32);
    let dry = mono(1.2, |time| {
        turns = (turns + (38.0 + 90.0 * (-time * 18.0).exp()) * STEP).fract();
        let boom = (turns * TAU).sin() * (-time * 3.5).exp();
        let noise = noise.next();
        let crash = debris.low(noise, 300.0 + 6_000.0 * (-time * 9.0).exp()) * (-time * 6.0).exp();
        let hit = noise * (-time * 120.0).exp();
        ((boom * 1.2 + crash + hit * 0.6) * 1.5).tanh() * gate(time, 1.2, 0.0005, 0.2)
    });
    in_a_room(&dry, 2.5, 0.6)
}

pub fn laser() -> Frames {
    let mut turns = 0.0_f32;
    let dry = mono(0.75, |time| {
        // Two shots.
        let shot = if time < 0.25 { time } else { time - 0.25 };
        let hz = 180.0 + 3_600.0 * (-shot * 14.0).exp();
        turns = (turns + hz * STEP).fract();
        let seconds = if time < 0.25 { 0.25 } else { 0.5 };
        saw(turns, hz) * (-shot * 5.0).exp() * gate(shot, seconds, 0.002, 0.03)
    });
    in_a_room(&dry, 0.5, 0.3)
}

pub fn drum_roll() -> Frames {
    const ROLL: f32 = 2.6;
    const HITS: f32 = 24.0;
    let mut noise = Noise(13);
    let (mut skin, mut crash) = (Band::default(), Band::default());
    let mut force = 1.0;
    let mut last = -1.0;
    let dry = mono(ROLL + 1.2, |time| {
        let is_over = time >= ROLL;
        let hit = if is_over { -2.0 } else { (time * HITS).floor() };
        if hit != last {
            // No two hits are the same.
            force = 0.8 + 0.2 * noise.next();
            last = hit;
        }
        let since = if is_over {
            time - ROLL
        } else {
            time - hit / HITS
        };
        let (level, decay) = if is_over {
            (1.8, 9.0)
        } else {
            (force * (0.25 + 0.75 * (time / ROLL).powi(2)), 26.0)
        };
        let snares = skin.next(noise.next(), 3_200.0, 1.6) * 1.6;
        let drum = (TAU * 190.0 * since).sin() * 0.6 * (-since * 30.0).exp();
        let cymbal = if is_over {
            crash.next(noise.next(), 7_000.0, 1.2) * (-since * 3.5).exp()
        } else {
            0.0
        };
        ((snares * (-since * decay).exp() + drum) * level + cymbal)
            * gate(time, ROLL + 1.2, 0.001, 0.2)
    });
    in_a_room(&dry, 0.6, 0.3)
}

pub fn claps() -> Frames {
    const CLAPS: [f32; 5] = [0.0, 0.5, 1.0, 1.25, 1.5];
    let mut noise = Noise(17);
    let mut hands = Band::default();
    let dry = mono(1.9, |time| {
        let last = CLAPS.iter().rev().find(|clap| **clap <= time);
        let since = time - last.unwrap_or(&0.0);
        // More than one pair of hands, never quite together.
        let pairs = [0.0, 0.011, 0.022, 0.031].map(|late| {
            let since = since - late;
            if since < 0.0 {
                0.0
            } else {
                (-since * if late > 0.03 { 28.0 } else { 160.0 }).exp()
            }
        });
        let sound = hands.next(noise.next(), 1_250.0, 0.8);
        sound * pairs.iter().sum::<f32>() * gate(time, 1.9, 0.001, 0.05)
    });
    in_a_room(&dry, 0.5, 0.4)
}

pub fn countdown() -> Frames {
    let dry = mono(4.0, |time| {
        let (since, hz, seconds) = if time < 3.0 {
            (time % 1.0, 880.0, 0.16)
        } else {
            (time - 3.0, 1_318.5, 0.8)
        };
        let tone = (TAU * hz * since).sin() + (TAU * hz * 3.0 * since).sin() * 0.25;
        tone * gate(since, seconds, 0.004, 0.02)
    });
    in_a_room(&dry, 0.3, 0.1)
}
