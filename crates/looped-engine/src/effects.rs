//! Effects that a deck can be sent into, between its volume and the crossfader.

use std::f32::consts::{PI, TAU};

use crate::filter::Sweep;
use crate::ramp::Ramp;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Takes the lows away, more and more.
    HighPass,
    /// Takes the highs away, more and more.
    LowPass,
    Flanger,
    Echo,
    Reverb,
    Phaser,
}

impl Effect {
    pub const ALL: [Self; 6] = [
        Self::HighPass,
        Self::LowPass,
        Self::Flanger,
        Self::Echo,
        Self::Reverb,
        Self::Phaser,
    ];
}

/// Beats are heard from 30 to 300 times a minute, in seconds.
const BEAT: [f32; 2] = [0.2, 2.0];
/// How far the filters go, on the scale of [`crate::filter_cutoff`].
const SWEEP_END: f32 = 0.85;
/// What is left below this level, -120 dB, is silence.
const SILENCE: f32 = 1e-6;

/// The longest time between echoes, in seconds. Longer ones are halved, to stay in time.
const LONGEST_ECHO: f32 = 8.0;
/// Time to pass from one distance between echoes to another, in seconds.
const ECHO_CHANGE: f32 = 0.02;
const ECHO_LEVEL: f32 = 0.75;
const ECHO_FEEDBACK: f32 = 0.55;

/// Shortest delay of the flanger and the most that its turns add, in seconds.
const FLANGER: [f32; 2] = [0.000_5, 0.005];
/// How fast its delay can change: more would be heard as notes out of tune. Quick turns are
/// therefore shallower.
const FLANGER_BEND: f32 = 0.008;
const FLANGER_FEEDBACK: f32 = 0.15;

/// The middle of the turns of the phaser, in Hz.
const PHASER_MIDDLE: f32 = 1_400.0;
/// The widest turn, as the logarithm of the highest frequency over the lowest: ten times.
const PHASER_WIDTH: f32 = 2.3;
/// How far from their place it can move the notes, in Hz: more would be heard as a distortion.
/// Quick turns are therefore narrower.
const PHASER_BEND: f32 = 3.0;
const PHASER_FEEDBACK: f32 = 0.15;
const PHASER_STAGES: usize = 4;

/// How much of the copy flanger and phaser add at half Wet/Dry. At full it is as loud as the sound.
const COPY: f32 = 0.35;
/// How much louder the copies of flanger and phaser make the music, found on real tracks. If they
/// had nothing in common with it, it would be 1.
const LIKENESS: [f32; 2] = [1.3, 1.8];

/// Lengths of the reflections in the room, in seconds: far from being multiples of each other.
const REFLECTIONS: [f32; 8] = [
    0.029_7, 0.037_1, 0.041_1, 0.043_7, 0.053_3, 0.061_7, 0.067_7, 0.073_1,
];
/// Lengths of the two filters that blur the sound before the room.
const BLUR: [f32; 2] = [0.005_1, 0.007_7];
const BLUR_FEEDBACK: f32 = 0.6;
/// How much of the highs is left after each reflection.
const BRIGHTNESS: f32 = 0.7;

/// What was heard before, up to a certain time.
struct Line<T> {
    values: Vec<T>,
    next: usize,
    /// How many have been written since it was emptied.
    written: usize,
}

impl<T: Copy + Default> Line<T> {
    /// Allocates: not for the audio thread.
    fn new(longest: usize) -> Self {
        Self {
            values: vec![T::default(); longest.max(1)],
            next: 0,
            written: 0,
        }
    }

    fn push(&mut self, value: T) {
        self.values[self.next] = value;
        self.next = (self.next + 1) % self.values.len();
        self.written = (self.written + 1).min(self.values.len());
    }

    /// The value written `ago` times ago: 1 is the last one.
    fn get(&self, ago: usize) -> T {
        if ago == 0 || ago > self.written {
            return T::default();
        }
        let length = self.values.len();
        self.values[(self.next + length - ago) % length]
    }

    fn empty(&mut self) {
        self.written = 0;
    }
}

/// Everything a deck can be sent into.
pub struct Effects {
    rate: f32,
    /// Whether the deck is sent into them.
    send: Ramp,
    chosen: [Ramp; Effect::ALL.len()],
    mix: Ramp,
    /// In seconds.
    beat: f32,
    beats: f32,
    /// How far each filter is along its sweep, from 0 to 1.
    along: [f32; 2],
    sweeps: [Sweep; 2],
    flanger: Flanger,
    phaser: Phaser,
    echo: Echo,
    reverb: Reverb,
}

impl Effects {
    /// Allocates: not for the audio thread.
    pub fn new(rate: f32) -> Self {
        Self {
            rate,
            send: Ramp::new(0.0, 1.0, rate),
            chosen: Effect::ALL.map(|_| Ramp::new(0.0, 1.0, rate)),
            mix: Ramp::new(0.5, 1.0, rate),
            beat: 0.5,
            beats: 1.0,
            along: [0.0; 2],
            sweeps: [Sweep::new(rate), Sweep::new(rate)],
            flanger: Flanger::new(rate),
            phaser: Phaser::default(),
            echo: Echo::new(rate),
            reverb: Reverb::new(rate),
        }
    }

    pub fn send(&mut self, on: bool) {
        self.send.set(if on { 1.0 } else { 0.0 });
    }

    pub fn choose(&mut self, effect: Effect, on: bool) {
        self.chosen[effect as usize].set(if on { 1.0 } else { 0.0 });
    }

    pub fn set_mix(&mut self, mix: f32) {
        self.mix.set(mix);
    }

    pub fn set_beats(&mut self, beats: f32) {
        self.beats = beats;
    }

    pub fn set_beat(&mut self, seconds: f32) {
        self.beat = seconds.clamp(BEAT[0], BEAT[1]);
    }

    pub fn next(&mut self, frame: [f32; 2]) -> [f32; 2] {
        let send = self.send.next();
        let mix = self.mix.next();
        let amounts = self.chosen.each_mut().map(|chosen| chosen.next() * send);
        let amount = |effect: Effect| amounts[effect as usize];
        let seconds = self.beats * self.beat;
        let step = 1.0 / (seconds * self.rate);

        let mut sound = frame;
        for (index, (effect, side)) in [(Effect::HighPass, 1.0), (Effect::LowPass, -1.0)]
            .into_iter()
            .enumerate()
        {
            let (along, sweep) = (&mut self.along[index], &mut self.sweeps[index]);
            if amount(effect) == 0.0 {
                if *along > 0.0 {
                    *along = 0.0;
                    sweep.reset();
                }
                continue;
            }
            *along = (*along + step).min(1.0);
            sweep.set(*along * SWEEP_END * side);
            let filtered = sweep.next(sound.map(f64::from)).map(|sample| sample as f32);
            sound = blend(sound, filtered, amount(effect) * mix);
        }
        if amount(Effect::Flanger) > 0.0 {
            let turning = self.flanger.next(sound, step);
            sound = add_copy(sound, turning, amount(Effect::Flanger) * mix, LIKENESS[0]);
        } else {
            self.flanger.stop();
        }
        if amount(Effect::Phaser) > 0.0 {
            let turning = self.phaser.next(sound, step, self.rate);
            sound = add_copy(sound, turning, amount(Effect::Phaser) * mix, LIKENESS[1]);
        } else {
            self.phaser = Phaser::default();
        }
        // These two go on by themselves. Halfway both the sound and its tail are at full.
        let (dry, wet) = ((2.0 - 2.0 * mix).min(1.0), (2.0 * mix).min(1.0));
        let echo = amount(Effect::Echo);
        if echo > 0.0 || self.echo.is_heard() {
            let tail = self.echo.next(sound.map(|s| s * echo), seconds);
            sound = add_tail(sound, 1.0 - echo * (1.0 - dry), tail, wet);
        }
        let reverb = amount(Effect::Reverb);
        if reverb > 0.0 || self.reverb.is_heard() {
            let tail = self.reverb.next(sound.map(|s| s * reverb), seconds);
            sound = add_tail(sound, 1.0 - reverb * (1.0 - dry), tail, wet);
        }
        sound
    }
}

fn blend(sound: [f32; 2], other: [f32; 2], amount: f32) -> [f32; 2] {
    [0, 1].map(|side| sound[side] + (other[side] - sound[side]) * amount)
}

/// Adds a copy of the sound without changing its volume.
fn add_copy(sound: [f32; 2], copy: [f32; 2], amount: f32, likeness: f32) -> [f32; 2] {
    let much = amount * COPY / (1.0 - amount + amount * COPY);
    let level = 1.0 / (1.0 + likeness * much * much).sqrt();
    [0, 1].map(|side| (sound[side] + copy[side] * much) * level)
}

fn add_tail(sound: [f32; 2], dry: f32, tail: [f32; 2], wet: f32) -> [f32; 2] {
    [0, 1].map(|side| sound[side] * dry + tail[side] * wet)
}

fn is_silent(values: &[f32]) -> bool {
    values.iter().all(|value| value.abs() < SILENCE)
}

/// Where a turn is, from 0 to 1 and back to 0.
fn turn(along: f32) -> f32 {
    0.5 - 0.5 * (TAU * along).cos()
}

/// A copy of the sound, whose delay grows and shrinks.
struct Flanger {
    rate: f32,
    line: Line<[f32; 2]>,
    along: f32,
    /// How much a turn adds to the delay, in seconds.
    depth: f32,
}

impl Flanger {
    fn new(rate: f32) -> Self {
        Self {
            rate,
            line: Line::new((FLANGER.iter().sum::<f32>() * rate) as usize + 4),
            along: 0.0,
            depth: 0.0,
        }
    }

    fn stop(&mut self) {
        self.line.empty();
        self.along = 0.0;
    }

    fn next(&mut self, frame: [f32; 2], step: f32) -> [f32; 2] {
        let wanted = (FLANGER_BEND / (PI * step * self.rate)).min(FLANGER[1]);
        if self.line.written == 0 {
            self.depth = wanted;
        }
        // After a change of beats, without a jump.
        let most = FLANGER_BEND / self.rate;
        self.depth += (wanted - self.depth).clamp(-most, most);
        self.along = (self.along + step).fract();
        let delay = (FLANGER[0] + self.depth * turn(self.along)) * self.rate;
        let (whole, part) = (delay as usize, delay.fract());
        // A curve through the four nearest frames.
        let [a, b, c, d] = [0, 1, 2, 3].map(|index| self.line.get((whole + index).max(2) - 1));
        let copy = [0, 1].map(|side| {
            let (a, b, c, d) = (a[side], b[side], c[side], d[side]);
            let slope = (c - a) / 2.0;
            let bend = a - 2.5 * b + 2.0 * c - 0.5 * d;
            let twist = (d - a) / 2.0 + 1.5 * (b - c);
            ((twist * part + bend) * part + slope) * part + b
        });
        self.line
            .push([0, 1].map(|side| frame[side] + copy[side] * FLANGER_FEEDBACK));
        copy
    }
}

/// A copy of the sound, whose frequencies are late by different amounts.
#[derive(Default)]
struct Phaser {
    memory: [[f32; 2]; PHASER_STAGES],
    last: [f32; 2],
    along: f32,
    /// How wide a turn is, up to `PHASER_WIDTH`. Zero before the first one.
    width: f32,
}

impl Phaser {
    fn next(&mut self, frame: [f32; 2], step: f32, rate: f32) -> [f32; 2] {
        // Each stage delays a note by a radian, at most, when its frequency grows e times.
        let fastest = PHASER_BEND * TAU / PHASER_STAGES as f32 / rate;
        let wanted = (fastest / (PI * step)).min(PHASER_WIDTH);
        if self.width == 0.0 {
            self.width = wanted;
        }
        // After a change of beats, without a jump.
        self.width += (wanted - self.width).clamp(-fastest, fastest);
        self.along = (self.along + step).fract();
        let hz = PHASER_MIDDLE * (self.width * (turn(self.along) - 0.5)).exp();
        let tangent = (PI * hz / rate).tan();
        let gain = (tangent - 1.0) / (tangent + 1.0);
        let mut copy = [0, 1].map(|side| frame[side] + self.last[side] * PHASER_FEEDBACK);
        for memory in &mut self.memory {
            for (sample, memory) in copy.iter_mut().zip(memory) {
                let input = *sample;
                *sample = gain * input + *memory;
                *memory = input - gain * *sample;
            }
        }
        self.last = copy;
        copy
    }
}

/// Repeats the sound, fainter and fainter.
struct Echo {
    rate: f32,
    line: Line<[f32; 2]>,
    /// Frames between one repeat and the next, and what they are about to become.
    delay: usize,
    next_delay: usize,
    /// How far it is from one to the other.
    change: f32,
    /// For how many frames nothing has been written that can be heard.
    quiet: usize,
}

impl Echo {
    fn new(rate: f32) -> Self {
        Self {
            rate,
            line: Line::new((LONGEST_ECHO * rate) as usize),
            delay: 1,
            next_delay: 1,
            change: 0.0,
            quiet: 0,
        }
    }

    fn is_heard(&self) -> bool {
        self.line.written > 0
    }

    fn next(&mut self, frame: [f32; 2], mut seconds: f32) -> [f32; 2] {
        while seconds > LONGEST_ECHO {
            seconds /= 2.0;
        }
        let wanted = (seconds * self.rate).round() as usize;
        if !self.is_heard() {
            (self.delay, self.next_delay, self.change) = (wanted, wanted, 0.0);
            self.quiet = 0;
        }
        let mut tail = self.line.get(self.delay);
        if self.next_delay != self.delay {
            self.change += 1.0 / (ECHO_CHANGE * self.rate);
            tail = blend(tail, self.line.get(self.next_delay), self.change.min(1.0));
            if self.change >= 1.0 {
                (self.delay, self.change) = (self.next_delay, 0.0);
            }
        } else {
            self.next_delay = wanted;
        }
        let written = [0, 1].map(|side| frame[side] * ECHO_LEVEL + tail[side] * ECHO_FEEDBACK);
        self.line.push(written);
        self.quiet = if is_silent(&written) {
            self.quiet + 1
        } else {
            0
        };
        if self.quiet > self.delay.max(self.next_delay) {
            self.line.empty();
        }
        tail
    }
}

/// A room: eight reflections, each of which feeds all the others.
struct Reverb {
    rate: f32,
    blur: [Line<[f32; 2]>; 2],
    lines: [Line<f32>; 8],
    /// What is left of each after the walls have taken away the highs.
    dull: [f32; 8],
    /// How much of each reflection comes back.
    returns: [f32; 8],
    level: f32,
    quiet: usize,
}

impl Reverb {
    fn new(rate: f32) -> Self {
        let frames = |seconds: f32| (seconds * rate).round().max(1.0) as usize;
        Self {
            rate,
            blur: BLUR.map(|seconds| Line::new(frames(seconds))),
            lines: REFLECTIONS.map(|seconds| Line::new(frames(seconds))),
            dull: [0.0; 8],
            returns: [0.0; 8],
            level: 0.0,
            quiet: 0,
        }
    }

    fn is_heard(&self) -> bool {
        self.lines[0].written > 0
    }

    /// `seconds` is how long the tail takes to fall by 60 dB.
    fn next(&mut self, frame: [f32; 2], seconds: f32) -> [f32; 2] {
        // Changes take about 10 ms. From silence there is nothing to change.
        let speed = if self.is_heard() {
            1.0 / (0.01 * self.rate)
        } else {
            self.dull = [0.0; 8];
            self.quiet = 0;
            1.0
        };
        // The longest tails would be the loudest.
        let mut lost = 0.0;
        for (returned, length) in self.returns.iter_mut().zip(REFLECTIONS) {
            let wanted = 10.0_f32.powf(-3.0 * length / seconds);
            *returned += (wanted - *returned) * speed;
            lost += (1.0 - *returned * *returned) / 8.0;
        }
        self.level = lost.sqrt();

        let mut input = frame.map(|sample| sample * self.level);
        for line in &mut self.blur {
            let before = line.get(line.values.len());
            let through = [0, 1].map(|side| input[side] - before[side] * BLUR_FEEDBACK);
            line.push(through);
            input = [0, 1].map(|side| before[side] + through[side] * BLUR_FEEDBACK);
        }
        let mut heard = [0.0; 8];
        for ((heard, dull), line) in heard.iter_mut().zip(&mut self.dull).zip(&self.lines) {
            *dull += (line.get(line.values.len()) - *dull) * BRIGHTNESS;
            *heard = *dull;
        }
        // Each reflection goes everywhere, and nothing is added on the way.
        let mut mixed = heard;
        for distance in [1, 2, 4] {
            for index in (0..8).filter(|index| index & distance == 0) {
                let (a, b) = (mixed[index], mixed[index + distance]);
                (mixed[index], mixed[index + distance]) = (a + b, a - b);
            }
        }
        let mut is_quiet = true;
        for (index, line) in self.lines.iter_mut().enumerate() {
            let back = mixed[index] / 8.0_f32.sqrt() * self.returns[index];
            let written = input[index % 2] + back;
            is_quiet &= is_silent(&[written]);
            line.push(written);
        }
        self.quiet = if is_quiet { self.quiet + 1 } else { 0 };
        if self.quiet > self.lines[7].values.len() {
            self.lines.iter_mut().for_each(Line::empty);
            self.blur.iter_mut().for_each(Line::empty);
        }
        [0, 1].map(|side| (heard[side] + heard[side + 2] - heard[side + 4] - heard[side + 6]) / 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATES: [f32; 3] = [44_100.0, 48_000.0, 96_000.0];

    /// Only the effect is heard, for a number of beats of half a second.
    fn only(effect: Effect, beats: f32, rate: f32) -> Effects {
        let mut effects = Effects::new(rate);
        effects.choose(effect, true);
        effects.set_mix(1.0);
        effects.set_beats(beats);
        effects.send(true);
        for _ in 0..(rate / 50.0) as usize {
            effects.next([0.0; 2]);
        }
        effects
    }

    /// What comes out in some seconds after a single loud frame.
    fn after_a_click(effects: &mut Effects, seconds: f32) -> Vec<[f32; 2]> {
        let frames = (seconds * effects.rate) as usize;
        let click = |i| if i == 0 { [1.0; 2] } else { [0.0; 2] };
        (0..frames).map(|i| effects.next(click(i))).collect()
    }

    fn energy(heard: &[[f32; 2]]) -> f32 {
        heard.iter().flatten().map(|sample| sample * sample).sum()
    }

    #[test]
    fn echoes_come_on_the_beat_at_every_rate() {
        for rate in RATES {
            for (beat, beats, expected) in [
                (0.5, 1.0, 0.5),
                (0.4, 0.25, 0.1),
                (0.5, 8.0, 4.0),
                // Too long to be remembered: half of it is still in time.
                (1.5, 8.0, 6.0),
            ] {
                let mut effects = only(Effect::Echo, beats, rate);
                effects.set_beat(beat);
                let heard = after_a_click(&mut effects, 2.0 * expected + 0.1);
                let found: Vec<_> = (0..heard.len()).filter(|i| heard[*i][0] != 0.0).collect();
                let times = [1.0, 2.0].map(|turn| (expected * turn * rate).round() as usize);
                assert_eq!(found.len(), 2, "{rate} Hz, {expected} s");
                assert!(found.iter().zip(times).all(|(a, b)| a.abs_diff(b) <= 1));
            }
        }
    }

    #[test]
    fn a_room_empties_in_the_time_asked() {
        for rate in RATES {
            for (beats, seconds) in [(1.0, 0.5), (4.0, 2.0), (8.0, 4.0)] {
                let mut effects = only(Effect::Reverb, beats, rate);
                let heard = after_a_click(&mut effects, seconds);
                let part = |from: f32, to: f32| {
                    let [from, to] = [from, to].map(|part| (part * heard.len() as f32) as usize);
                    energy(&heard[from..to])
                };
                // 60 dB in all, so 30 from the first part to the one in the middle. The highs
                // go first, and take a little more away.
                let fall = 10.0 * (part(0.7, 0.9) / part(0.2, 0.4)).log10();
                assert!((-40.0..-28.0).contains(&fall), "{rate} Hz, {beats}: {fall}");
                // Left and right are not the same: there is some room.
                assert!(
                    heard
                        .iter()
                        .any(|[left, right]| (left - right).abs() > 0.001)
                );
            }
        }
    }

    #[test]
    fn what_is_too_faint_to_hear_is_silence() {
        for effect in [Effect::Echo, Effect::Reverb] {
            let mut effects = only(effect, 0.25, 44_100.0);
            assert!(energy(&after_a_click(&mut effects, 0.5)) > 0.0);
            for _ in 0..44_100 * 5 {
                effects.next([0.0; 2]);
            }
            assert_eq!(effects.next([0.0; 2]), [0.0; 2]);
            assert!(!effects.echo.is_heard() || effects.echo.quiet < 44_100);
            effects.send(false);
            for _ in 0..44_100 {
                effects.next([0.0; 2]);
            }
            assert!(!effects.echo.is_heard() && !effects.reverb.is_heard());
        }
    }

    #[test]
    fn effects_do_not_make_a_noise_louder() {
        for rate in RATES {
            for effect in Effect::ALL {
                let mut effects = only(effect, 1.0, rate);
                let mut seed = 1_u32;
                let mut noise = || {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (seed >> 8) as f32 / (1 << 24) as f32 - 0.5
                };
                let (mut before, mut after) = (0.0, 0.0);
                for _ in 0..rate as usize * 3 {
                    let frame = [noise(), noise()];
                    before += energy(&[frame]);
                    after += energy(&[effects.next(frame)]);
                }
                let change = 10.0 * (after / before).log10();
                assert!(change < 1.0, "{effect:?} at {rate} Hz: {change} dB");
                // The filters take almost everything away. The others do not.
                let is_filter = matches!(effect, Effect::HighPass | Effect::LowPass);
                assert!(change > -6.0 || is_filter, "{effect:?}: {change} dB");
            }
        }
    }

    #[test]
    fn flanger_and_phaser_keep_the_volume() {
        for (effect, mix) in [
            (Effect::Flanger, 0.5),
            (Effect::Flanger, 1.0),
            (Effect::Phaser, 0.5),
            (Effect::Phaser, 1.0),
        ] {
            let mut effects = only(effect, 4.0, 44_100.0);
            effects.set_mix(mix);
            let mut seed = 1_u32;
            let (mut before, mut after) = (0.0, 0.0);
            for _ in 0..44_100 * 4 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let frame = [(seed >> 8) as f32 / (1 << 24) as f32 - 0.5; 2];
                before += energy(&[frame]);
                after += energy(&[effects.next(frame)]);
            }
            let change = 10.0 * (after / before).log10();
            assert!(change.abs() < 1.0, "{effect:?} at {mix}: {change} dB");
        }
    }

    /// A voice must not go out of tune, nor become much louder: added to its copy, a note can grow by
    /// 3 dB when everything else keeps its volume.
    #[test]
    fn notes_stay_in_tune() {
        let rate = 44_100.0;
        // The flanger moves high notes the most, the phaser all of them by the same distance.
        for (effect, beats, note, within) in [
            (Effect::Flanger, 0.25, 3_000.0, 45),
            (Effect::Flanger, 1.0, 3_000.0, 45),
            (Effect::Flanger, 4.0, 3_000.0, 45),
            (Effect::Phaser, 1.0, 200.0, 6),
            (Effect::Phaser, 1.0, 1_000.0, 6),
            (Effect::Phaser, 4.0, 1_000.0, 6),
        ] {
            let mut effects = only(effect, beats, rate);
            let tone = |i: usize| (TAU * (note * i as f32 / rate).fract()).sin();
            let heard: Vec<_> = (0..rate as usize * 3)
                .map(|i| effects.next([tone(i); 2])[0])
                .collect();
            let peak = heard
                .iter()
                .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
            assert!(peak < 1.45, "{effect:?}, {beats} beats: {peak}");
            // How much of one second is close to the note, in Hz.
            let heard = &heard[rate as usize * 2..];
            let all: f32 = heard.iter().map(|sample| sample * sample).sum();
            let near: f32 = (-within..=within)
                .map(|away| {
                    let hz = f64::from(note) + f64::from(away);
                    let (mut across, mut up) = (0.0, 0.0);
                    for (i, sample) in heard.iter().enumerate() {
                        let angle = std::f64::consts::TAU * hz * i as f64 / f64::from(rate);
                        across += f64::from(*sample) * angle.cos();
                        up += f64::from(*sample) * angle.sin();
                    }
                    (2.0 * (across * across + up * up) / f64::from(rate)) as f32
                })
                .sum();
            let kept = near / all;
            assert!(kept > 0.98, "{effect:?}, {beats} beats, {note} Hz: {kept}");
        }
    }

    #[test]
    fn wrong_numbers_are_brought_back() {
        let mut effects = only(Effect::Echo, 8.0, 44_100.0);
        for seconds in [0.0, -1.0, 1e9] {
            effects.set_beat(seconds);
            let heard = after_a_click(&mut effects, 0.1);
            assert!(heard.iter().flatten().all(|sample| sample.is_finite()));
        }
    }
}
