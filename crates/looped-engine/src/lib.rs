//! Audio engine: takes commands, produces samples. It knows nothing about files,
//! devices or windows.
//!
//! Everything but [`Engine::new`] runs on the audio thread, so it must never allocate,
//! lock, do I/O or log. See `docs/technical/architecture.md`.

#![forbid(unsafe_code)]

mod channel;
mod deck;
mod effects;
mod filter;
mod hand;
mod interpolation;
mod limiter;
mod ramp;
mod sampler;
mod stretch;
mod track;

use std::f32::consts::FRAC_PI_2;
use std::sync::Arc;

use channel::Channel;
use deck::Deck;
pub use deck::{Beats, Progress};
pub use effects::Effect;
use effects::Effects;
pub use filter::filter_cutoff;
use limiter::Limiter;
use ramp::Ramp;
use sampler::Sampler;
pub use sampler::{PrelistenProgress, SAMPLES, SampleProgress};
pub use track::Track;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeckId {
    A,
    B,
    C,
    D,
}

/// How many decks there are.
pub const DECKS: usize = DeckId::ALL.len();

impl DeckId {
    pub const ALL: [Self; 4] = [Self::A, Self::B, Self::C, Self::D];

    /// 0 for A and C, on the left, 1 for B and D, on the right.
    pub fn side(self) -> usize {
        self as usize % 2
    }

    /// The other deck on the same side.
    pub fn sibling(self) -> Self {
        Self::ALL[(self as usize + 2) % DECKS]
    }
}

/// A part of the sound, from the lowest to the highest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    Low,
    Mid,
    High,
}

impl Band {
    pub const ALL: [Self; 3] = [Self::Low, Self::Mid, Self::High];
}

/// Everything the engine can be asked to do. Out of range values are brought back into
/// range, values that are not numbers are ignored.
#[derive(Clone, Debug)]
pub enum Command {
    /// Puts a track on a deck, from the beginning. If the deck is playing, it goes on
    /// with the new track.
    Load(DeckId, Arc<Track>),
    /// Moves to a point of the track, in seconds.
    Seek(DeckId, f64),
    /// Moves a deck by less than half a beat, so that its beats, the first ones, fall
    /// together with those of another deck.
    Align(DeckId, Beats, DeckId, Beats),
    /// Moves by some seconds, backwards if negative, together with the loop. Nothing happens
    /// if the track does not reach that far.
    Move(DeckId, f64),
    /// Repeats the part between two times in seconds, once its end is reached. If a loop is
    /// already playing, takes its place.
    SetLoop(DeckId, f64, f64),
    /// Goes on from where the deck is.
    LeaveLoop(DeckId),
    /// Goes on from where the deck would be if the loop had never been there.
    LeaveRoll(DeckId),
    /// Playing at the end of the track, or without a track, stops at once.
    SetPlaying(DeckId, bool),
    /// 1 is the original speed. From 0.25 to 2.
    SetSpeed(DeckId, f32),
    /// Whether the track keeps its pitch when the speed changes. Not under a hand.
    SetKeyLock(DeckId, bool),
    /// Puts a hand on the platter, or takes it away. Under it the track, playing or not, only
    /// moves with [`Command::Turn`].
    Hold(DeckId, bool),
    /// The wheel was turned by some seconds of track, backwards if negative. Nothing happens
    /// without a hand, unless it has just let go of a wheel that is still turning.
    Turn(DeckId, f64),
    /// The same with the mouse, at each redraw of the window: how far, even if nowhere, and in
    /// how many seconds.
    Drag(DeckId, f64, f32),
    /// Multiplies the level of the deck. From 0 to 40.
    SetGain(DeckId, f32),
    /// Multiplies the level of a band. From 0 to 2.
    SetEqualiser(DeckId, Band, f32),
    /// From -1, only the deepest lows, to 1, only the highest highs. 0 is no filter. See
    /// [`filter_cutoff`].
    SetFilter(DeckId, f32),
    /// From 0 to 1.
    SetVolume(DeckId, f32),
    /// From -1, only decks A and C, to 1, only decks B and D.
    SetCrossfader(f32),
    /// Whether it cuts instead of fading: see [`crossfader_gains`].
    SetSharpCrossfader(bool),
    /// Whether an effect is one of those chosen, for every deck.
    SetEffect(Effect, bool),
    /// From 0, no effects, to 1, only the effects.
    SetEffectMix(f32),
    /// How long the effects last, in beats. From 1/4 to 8.
    SetEffectBeats(f32),
    /// Sends a deck into the chosen effects, or takes it out of them. Echo and reverb die away
    /// by themselves.
    SetEffectSend(DeckId, bool),
    /// Time between the beats of a deck, as they are heard, in seconds. From 0.2 to 2.
    SetBeat(DeckId, f32),
    /// From 0 to 1.
    SetMaster(f32),
    /// Whether a deck is heard in the headphones.
    SetCue(DeckId, bool),
    /// What is heard in the headphones, from 0, only the decks chosen with `SetCue`, to 1,
    /// only the mix.
    SetCueMix(f32),
    /// From 0 to 1.
    SetHeadphones(f32),
    /// Puts a sound in a slot of the sampler, from 0, or empties it. If one is playing there,
    /// it stops.
    LoadSample(usize, Option<Arc<Track>>),
    /// Plays the sound of a slot from the beginning, and whether to repeat it until it is
    /// stopped.
    PlaySample(usize, bool),
    StopSample(usize),
    /// Volume of a slot, from 0 to 1.
    SetSampleVolume(usize, f32),
    /// Plays a sound once in the headphones only, instead of the one that was being tried. With
    /// nothing it stops.
    TrySample(Option<Arc<Track>>),
    /// Plays a whole track in the headphones only, from the beginning and with its level
    /// multiplied, from 0.01 to 40, instead of the one before. With nothing it stops.
    Prelisten(Option<Arc<Track>>, f32),
    /// Moves it to a point, in seconds. Nothing happens if it is over.
    SeekPrelisten(f64),
    /// Volume of the whole sampler, from 0 to 1.
    SetSamplerVolume(f32),
    /// Whether the sampler is heard in the headphones.
    SetSamplerCue(bool),
}

/// Highest absolute sample values over a period.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Levels {
    /// After gain, equaliser and filter, before the volume.
    pub decks: [f32; DECKS],
    /// What is sent to the device.
    pub master: f32,
    /// Whether the master had to be lowered to stay within the maximum.
    pub limiting: bool,
}

/// A stereo frame for each output.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub master: [f32; 2],
    pub headphones: [f32; 2],
}

pub struct Engine {
    decks: [Deck; DECKS],
    /// The deck that each one was last aligned with.
    aligned_with: [DeckId; DECKS],
    channels: [Channel; DECKS],
    effects: [Effects; DECKS],
    sampler: Sampler,
    crossfader: f32,
    is_crossfader_sharp: bool,
    /// What the crossfader lets through of each side.
    sides: [Ramp; 2],
    master: Ramp,
    master_limiter: Limiter,
    cues: [Ramp; DECKS],
    cue_mix: Ramp,
    headphones: Ramp,
    headphones_limiter: Limiter,
    levels: Levels,
}

impl Engine {
    /// `sample_rate` is the output device's rate, in Hz. Decks start empty with their
    /// volumes at full, like the sampler, the crossfader in the centre, master and headphones closed.
    pub fn new(sample_rate: u32) -> Self {
        let sample_rate = sample_rate as f32;
        Self {
            decks: DeckId::ALL.map(|_| Deck::new(sample_rate)),
            aligned_with: DeckId::ALL,
            channels: DeckId::ALL.map(|_| Channel::new(sample_rate)),
            effects: DeckId::ALL.map(|_| Effects::new(sample_rate)),
            sampler: Sampler::new(sample_rate),
            crossfader: 0.0,
            is_crossfader_sharp: false,
            sides: crossfader_gains(0.0, false).map(|gain| Ramp::new(gain, 1.0, sample_rate)),
            master: Ramp::new(0.0, 1.0, sample_rate),
            master_limiter: Limiter::new(sample_rate),
            cues: DeckId::ALL.map(|_| Ramp::new(0.0, 1.0, sample_rate)),
            cue_mix: Ramp::new(0.0, 1.0, sample_rate),
            headphones: Ramp::new(0.0, 1.0, sample_rate),
            headphones_limiter: Limiter::new(sample_rate),
            levels: Levels::default(),
        }
    }

    /// Returns a track that is no longer needed, if any: the caller must free it
    /// elsewhere, not on the audio thread. See also [`Engine::take_replaced`].
    #[must_use]
    pub fn apply(&mut self, command: Command) -> Option<Arc<Track>> {
        match command {
            Command::Load(deck, track) => return self.decks[deck as usize].load(track),
            Command::Seek(deck, seconds) if seconds.is_finite() => {
                self.decks[deck as usize].seek(seconds);
            }
            Command::Align(deck, own, other, others) if own.is_valid() && others.is_valid() => {
                let position = self.decks[other as usize].progress().position;
                if self.decks[deck as usize].align(own, others, position) {
                    self.aligned_with[deck as usize] = other;
                }
            }
            Command::Move(deck, seconds) if seconds.is_finite() => {
                self.decks[deck as usize].move_by(seconds);
            }
            Command::SetLoop(deck, start, end) if start.is_finite() && end.is_finite() => {
                self.decks[deck as usize].set_loop(start, end);
            }
            Command::LeaveLoop(deck) => self.decks[deck as usize].leave_loop(false),
            Command::LeaveRoll(deck) => self.decks[deck as usize].leave_loop(true),
            Command::SetPlaying(deck, playing) => self.decks[deck as usize].set_playing(playing),
            Command::SetSpeed(deck, speed) if speed.is_finite() => {
                self.decks[deck as usize].set_speed(speed.clamp(0.25, 2.0));
            }
            Command::SetKeyLock(deck, on) => self.decks[deck as usize].set_key_lock(on),
            Command::Hold(deck, held) => self.decks[deck as usize].hold(held),
            Command::Drag(deck, seconds, time) if seconds.is_finite() && time.is_finite() => {
                let time = f64::from(time.clamp(0.0, 0.1));
                self.decks[deck as usize].drag(seconds, time);
            }
            Command::Turn(deck, seconds) if seconds.is_finite() => {
                self.decks[deck as usize].turn(seconds);
            }
            Command::SetVolume(deck, volume) if volume.is_finite() => {
                self.channels[deck as usize]
                    .volume
                    .set(volume.clamp(0.0, 1.0));
            }
            Command::SetGain(deck, gain) if gain.is_finite() => {
                self.channels[deck as usize].gain.set(gain.clamp(0.0, 40.0));
            }
            Command::SetEqualiser(deck, band, gain) if gain.is_finite() => {
                let equaliser = &mut self.channels[deck as usize].equaliser;
                equaliser.set(band as usize, gain.clamp(0.0, 2.0));
            }
            Command::SetFilter(deck, position) if position.is_finite() => {
                let filter = &mut self.channels[deck as usize].filter;
                filter.set(position.clamp(-1.0, 1.0));
            }
            Command::SetCue(deck, on) => {
                self.cues[deck as usize].set(if on { 1.0 } else { 0.0 });
            }
            Command::SetCueMix(position) if position.is_finite() => {
                self.cue_mix.set(position.clamp(0.0, 1.0));
            }
            Command::SetHeadphones(volume) if volume.is_finite() => {
                self.headphones.set(volume.clamp(0.0, 1.0));
            }
            Command::SetCrossfader(position) if position.is_finite() => {
                self.crossfader = position.clamp(-1.0, 1.0);
                self.move_sides();
            }
            Command::SetSharpCrossfader(on) => {
                self.is_crossfader_sharp = on;
                self.move_sides();
            }
            Command::SetEffect(effect, on) => {
                for effects in &mut self.effects {
                    effects.choose(effect, on);
                }
            }
            Command::SetEffectMix(mix) if mix.is_finite() => {
                for effects in &mut self.effects {
                    effects.set_mix(mix.clamp(0.0, 1.0));
                }
            }
            Command::SetEffectBeats(beats) if beats.is_finite() => {
                for effects in &mut self.effects {
                    effects.set_beats(beats.clamp(0.25, 8.0));
                }
            }
            Command::SetEffectSend(deck, on) => self.effects[deck as usize].send(on),
            Command::SetBeat(deck, seconds) if seconds.is_finite() => {
                self.effects[deck as usize].set_beat(seconds);
            }
            Command::SetMaster(volume) if volume.is_finite() => {
                self.master.set(volume.clamp(0.0, 1.0));
            }
            Command::LoadSample(slot, track) => return self.sampler.load(slot, track),
            Command::TrySample(track) => return self.sampler.try_out(track),
            Command::Prelisten(track, gain) => {
                let gain = if gain.is_finite() { gain } else { 1.0 };
                return self.sampler.prelisten(track, gain.clamp(0.01, 40.0));
            }
            Command::SeekPrelisten(seconds) if seconds.is_finite() => {
                self.sampler.seek_prelisten(seconds.max(0.0));
            }
            Command::PlaySample(slot, looped) => self.sampler.play(slot, looped),
            Command::StopSample(slot) => self.sampler.stop(slot),
            Command::SetSampleVolume(slot, volume) if volume.is_finite() => {
                self.sampler.set_volume(slot, volume.clamp(0.0, 1.0));
            }
            Command::SetSamplerVolume(volume) if volume.is_finite() => {
                self.sampler.volume.set(volume.clamp(0.0, 1.0));
            }
            Command::SetSamplerCue(on) => {
                self.sampler.cue.set(if on { 1.0 } else { 0.0 });
            }
            _ => {}
        }
        None
    }

    fn move_sides(&mut self) {
        let gains = crossfader_gains(self.crossfader, self.is_crossfader_sharp);
        for (side, gain) in self.sides.iter_mut().zip(gains) {
            side.set(gain);
        }
    }

    /// A track that a load has replaced, if any, to be freed like those from
    /// [`Engine::apply`]. Until it is taken, the next load on that deck, or in that slot of
    /// the sampler, waits.
    pub fn take_replaced(&mut self) -> Option<Arc<Track>> {
        let replaced = self.decks.iter_mut().find_map(Deck::take_replaced);
        replaced.or_else(|| self.sampler.take_replaced())
    }

    pub fn sample_progress(&self, slot: usize) -> SampleProgress {
        self.sampler.progress(slot)
    }

    pub fn prelisten_progress(&self) -> PrelistenProgress {
        self.sampler.prelisten_progress()
    }

    pub fn progress(&self, deck: DeckId) -> Progress {
        self.decks[deck as usize].progress()
    }

    /// Renders the next frame of every output.
    pub fn next_frame(&mut self) -> Frame {
        let sides = self.sides.each_mut().map(Ramp::next);

        let others = self
            .aligned_with
            .map(|other| self.decks[other as usize].progress().position);
        let (mut mix, mut cue) = ([0.0; 2], [0.0; 2]);
        for (index, deck) in self.decks.iter_mut().enumerate() {
            let (before, after) = self.channels[index].next(deck.next_frame(others[index]));
            raise(&mut self.levels.decks[index], before);
            let after = self.effects[index].next(after);
            add(&mut mix, after, sides[DeckId::ALL[index].side()]);
            add(&mut cue, before, self.cues[index].next());
        }
        // The crossfader does not touch it.
        let samples = self.sampler.next_frame();
        add(&mut mix, samples, self.sampler.volume.next());
        add(&mut cue, samples, self.sampler.cue.next());
        add(&mut cue, self.sampler.next_trial(), 1.0);
        add(&mut cue, self.sampler.next_prelisten(), 1.0);

        let master = self.master.next();
        let (master, gain) = self.master_limiter.next(mix.map(|sample| sample * master));
        raise(&mut self.levels.master, master);
        // A tenth of a decibel does not count.
        self.levels.limiting |= gain < 0.99;

        let [cue_gain, mix_gain] = fade_gains(self.cue_mix.next());
        let volume = self.headphones.next();
        let mut headphones = [0.0; 2];
        add(&mut headphones, cue, cue_gain * volume);
        add(&mut headphones, mix, mix_gain * volume);
        Frame {
            master,
            headphones: self.headphones_limiter.next(headphones).0,
        }
    }

    /// Levels since the previous call.
    pub fn take_levels(&mut self) -> Levels {
        std::mem::take(&mut self.levels)
    }
}

fn raise(level: &mut f32, frame: [f32; 2]) {
    *level = level.max(frame[0].abs()).max(frame[1].abs());
}

fn add(sum: &mut [f32; 2], frame: [f32; 2], gain: f32) {
    sum[0] += frame[0] * gain;
    sum[1] += frame[1] * gain;
}

/// Gains to pass from one sound to another, for a position between 0 and 1. The sum of
/// their squares is always 1, so the volume does not dip halfway.
pub fn fade_gains(position: f32) -> [f32; 2] {
    let angle = position * FRAC_PI_2;
    // Rounding can make the cosine slightly negative at the end.
    [angle.cos().max(0.0), angle.sin()]
}

/// Part of the way of a sharp crossfader, at each end, in which a side opens or closes.
const CUT: f32 = 0.05;

/// What the crossfader lets through of the left and of the right side, for a position between
/// -1 and 1. A sharp one leaves both at full volume, except close to the ends.
pub fn crossfader_gains(position: f32, is_sharp: bool) -> [f32; 2] {
    let along = (position + 1.0) / 2.0;
    if is_sharp {
        [1.0 - along, along].map(|way| (way / CUT).clamp(0.0, 1.0))
    } else {
        fade_gains(along)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{FRAC_1_SQRT_2, TAU};

    const RATES: [u32; 3] = [44_100, 48_000, 96_000];
    const LEVEL: f32 = 0.25;

    fn tone(hz: f32, sample_rate: u32) -> Arc<Track> {
        let frames = (0..sample_rate * 3)
            .map(|i| [(i as f32 * hz / sample_rate as f32).fract() * TAU; 2])
            .map(|frame| frame.map(|angle| angle.sin() * LEVEL))
            .collect();
        Arc::new(Track::new(frames, sample_rate))
    }

    /// Deck A holds a 220 Hz tone, deck B a 330 Hz one. The master is at full.
    fn engine(rate: u32, commands: &[Command]) -> Engine {
        let mut engine = Engine::new(rate);
        let setup = [
            Command::SetMaster(1.0),
            Command::Load(DeckId::A, tone(220.0, 44_100)),
            Command::Load(DeckId::B, tone(330.0, 44_100)),
        ];
        for command in setup.iter().chain(commands) {
            assert!(engine.apply(command.clone()).is_none());
        }
        engine
    }

    fn render(engine: &mut Engine, frames: u32) -> Vec<f32> {
        (0..frames)
            .map(|_| {
                let [left, right] = engine.next_frame().master;
                assert_eq!(left, right);
                left
            })
            .collect()
    }

    fn peak(samples: &[f32]) -> f32 {
        samples.iter().fold(0.0, |max, s| max.max(s.abs()))
    }

    #[test]
    fn is_silent_until_a_deck_plays() {
        let mut engine = engine(44_100, &[]);
        assert_eq!(peak(&render(&mut engine, 1_000)), 0.0);
        assert_eq!(engine.take_levels(), Levels::default());
    }

    #[test]
    fn tracks_keep_pitch_and_level_at_every_rate() {
        for rate in RATES {
            for (deck, side, hz) in [(DeckId::A, -1.0, 220), (DeckId::B, 1.0, 330)] {
                let mut engine = engine(
                    rate,
                    &[
                        Command::SetPlaying(deck, true),
                        Command::SetCrossfader(side),
                    ],
                );
                render(&mut engine, rate / 10);
                let second = render(&mut engine, rate);
                let cycles = second
                    .windows(2)
                    .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
                    .count();
                assert!(cycles.abs_diff(hz) <= 1, "{rate} Hz: {cycles} cycles");
                assert!((peak(&second) - LEVEL).abs() < 0.001);
            }
        }
    }

    #[test]
    fn aligned_decks_have_their_beats_together() {
        let beats = |at, every| Beats { at, every };
        for (own, leader, other, start) in [
            (beats(0.1, 0.5), DeckId::B, beats(0.33, 0.4), 1.0),
            (beats(0.45, 0.5), DeckId::B, beats(0.33, 0.4), 0.0),
            (beats(0.0, 0.7), DeckId::B, beats(1.9, 0.56), 2.0),
            (beats(0.1, 0.5), DeckId::C, beats(0.33, 0.4), 1.0),
            (beats(0.1, 0.5), DeckId::D, beats(0.33, 0.4), 1.0),
        ] {
            let speed = own.every / other.every;
            let mut engine = engine(
                48_000,
                &[
                    Command::SetSpeed(DeckId::A, speed as f32),
                    Command::Seek(DeckId::A, start),
                    Command::Load(leader, tone(330.0, 44_100)),
                    Command::Seek(leader, 0.2),
                    Command::SetPlaying(DeckId::A, true),
                    Command::SetPlaying(leader, true),
                ],
            );
            render(&mut engine, 4_800);
            let position = |engine: &Engine, deck| engine.progress(deck).position;
            let before = position(&engine, DeckId::A);
            assert!(
                engine
                    .apply(Command::Align(DeckId::A, own, leader, other))
                    .is_none()
            );
            render(&mut engine, 4_800);
            let after = position(&engine, DeckId::A);
            let moved = after - before - 0.1 * speed;
            assert!(
                moved.abs() <= own.every / 2.0 + 0.001 || start == 0.0,
                "{moved}"
            );
            assert!(after > 0.0);
            let along = |time: f64, beats: Beats| (time - beats.at) / beats.every;
            let away = along(after, own) - along(position(&engine, leader), other);
            assert!((away - away.round()).abs() < 0.0005, "{away} beats away");
        }
    }

    #[test]
    fn each_side_of_the_crossfader_has_two_decks() {
        for (deck, side) in DeckId::ALL.into_iter().zip([-1.0, 1.0, -1.0, 1.0]) {
            for (position, expected) in [(side, LEVEL), (-side, 0.0)] {
                let commands = [
                    Command::Load(deck, tone(440.0, 44_100)),
                    Command::SetPlaying(deck, true),
                    Command::SetCrossfader(position),
                ];
                let mut engine = engine(44_100, &commands);
                render(&mut engine, 4_410);
                let level = peak(&render(&mut engine, 4_410));
                assert!((level - expected).abs() < 0.001, "{deck:?}: {level}");
            }
        }
    }

    #[test]
    fn fade_gains_have_constant_power_and_silent_ends() {
        assert_eq!(fade_gains(0.0), [1.0, 0.0]);
        assert_eq!(fade_gains(1.0), [0.0, 1.0]);
        let [a, b] = fade_gains(0.5);
        assert!((a - FRAC_1_SQRT_2).abs() < 1e-6 && (b - FRAC_1_SQRT_2).abs() < 1e-6);
        for step in 0_i8..=20 {
            let [a, b] = fade_gains(f32::from(step) / 20.0);
            assert!((a * a + b * b - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn a_sharp_crossfader_only_closes_at_the_ends() {
        let gains = |position| crossfader_gains(position, true);
        assert_eq!(gains(-1.0), [1.0, 0.0]);
        assert_eq!(gains(1.0), [0.0, 1.0]);
        for position in [-0.89, -0.5, 0.0, 0.5, 0.89] {
            assert_eq!(gains(position), [1.0, 1.0]);
        }
        // Halfway through the last twentieth.
        let [left, right] = gains(0.95);
        assert!((left - 0.5).abs() < 1e-4 && right == 1.0, "{left}");
        for position in [-1.0, -0.3, 0.0, 1.0] {
            let smooth = crossfader_gains(position, false);
            assert_eq!(smooth, fade_gains((position + 1.0) / 2.0));
        }
    }

    #[test]
    fn no_control_makes_the_sound_jump() {
        use Command::*;
        let both = [SetPlaying(DeckId::A, true), SetPlaying(DeckId::B, true)];
        let moves = [
            SetPlaying(DeckId::A, false),
            SetSpeed(DeckId::A, 1.08),
            SetVolume(DeckId::A, 0.0),
            SetCrossfader(1.0),
            SetCrossfader(-1.0),
            SetMaster(0.0),
            SetGain(DeckId::A, 0.0),
            SetEqualiser(DeckId::A, Band::Low, 0.0),
            SetEqualiser(DeckId::A, Band::Mid, 0.0),
            SetFilter(DeckId::A, -1.0),
            SetFilter(DeckId::A, 1.0),
            Seek(DeckId::A, 1.2345),
            SetSharpCrossfader(true),
            SetSharpCrossfader(false),
        ];
        for (rate, sharp) in RATES
            .into_iter()
            .flat_map(|rate| [(rate, false), (rate, true)])
        {
            for command in &moves {
                let mut engine = engine(rate, &both);
                let _ = engine.apply(SetSharpCrossfader(sharp));
                let mut samples = render(&mut engine, rate / 7);
                assert!(engine.apply(command.clone()).is_none());
                samples.extend(render(&mut engine, rate / 7));

                // Steepest slope of the two tones, plus one step of the slowest ramp
                // (the crossfader's angle covers a quarter turn).
                let tones = LEVEL * TAU * (220.0 + 330.0) / rate as f32;
                let ramp = 2.0 * LEVEL * (TAU / 4.0) / (0.01 * rate as f32);
                let jump = samples
                    .windows(2)
                    .fold(0.0_f32, |max, w| max.max((w[1] - w[0]).abs()));
                assert!(jump <= tones + ramp, "{command:?} at {rate} Hz: {jump}");
            }
        }
    }

    #[test]
    fn deck_levels_ignore_the_volume_and_restart_when_taken() {
        let commands = [
            Command::SetPlaying(DeckId::A, true),
            Command::SetVolume(DeckId::A, 0.0),
        ];
        let mut engine = engine(44_100, &commands);
        render(&mut engine, 4_410);
        engine.take_levels();
        render(&mut engine, 4_410);

        let levels = engine.take_levels();
        assert!((levels.decks[0] - LEVEL).abs() < 0.001);
        assert_eq!((levels.decks[1], levels.master), (0.0, 0.0));
        assert_eq!(engine.take_levels(), Levels::default());
    }

    #[test]
    fn wrong_values_are_brought_into_range_or_ignored() {
        let mut engine = engine(
            44_100,
            &[
                Command::SetPlaying(DeckId::A, true),
                Command::SetCrossfader(-9.0),
                Command::SetVolume(DeckId::A, 9.0),
                Command::SetMaster(9.0),
                Command::SetMaster(f32::NAN),
                Command::SetVolume(DeckId::A, f32::NAN),
                Command::SetSpeed(DeckId::A, 9.0),
                Command::SetSpeed(DeckId::A, f32::NAN),
                Command::SetCrossfader(f32::INFINITY),
                Command::SetGain(DeckId::A, f32::NAN),
                Command::SetEqualiser(DeckId::A, Band::Low, f32::NAN),
                Command::SetFilter(DeckId::A, f32::NAN),
                Command::SetCueMix(f32::NAN),
                Command::SetHeadphones(f32::NAN),
                Command::SetSampleVolume(0, f32::NAN),
                Command::SetSamplerVolume(f32::NAN),
                Command::Seek(DeckId::A, f64::NAN),
                Command::Seek(DeckId::A, -5.0),
            ],
        );
        render(&mut engine, 4_410);
        let level = peak(&render(&mut engine, 4_410));
        assert!((level - LEVEL).abs() < 0.001, "{level}");
        // Twice the speed at most, for 0.2 s.
        let position = engine.progress(DeckId::A).position;
        assert!((position - 0.4).abs() < 0.01, "{position}");
    }

    #[test]
    fn a_replaced_track_is_handed_back() {
        let mut engine = Engine::new(44_100);
        let (first, second) = (tone(220.0, 44_100), tone(330.0, 44_100));
        for track in [first.clone(), second] {
            assert!(engine.apply(Command::Load(DeckId::A, track)).is_none());
        }
        assert!(Arc::ptr_eq(&engine.take_replaced().unwrap(), &first));
    }

    #[test]
    fn the_headphones_have_their_own_mix() {
        use Command::*;
        let commands = [
            SetPlaying(DeckId::A, true),
            SetPlaying(DeckId::B, true),
            SetHeadphones(1.0),
            SetCrossfader(-1.0),
            SetVolume(DeckId::B, 0.0),
        ];
        // Deck A, deck B and the mix, which here is deck A.
        for (cues, mix, expected) in [
            ([false, false], 0.0, 0.0),
            ([true, false], 0.0, LEVEL),
            ([false, true], 0.0, LEVEL),
            ([true, true], 0.0, 2.0 * LEVEL),
            ([false, true], 1.0, LEVEL),
            ([false, false], 1.0, LEVEL),
        ] {
            let mut engine = engine(44_100, &commands);
            for (deck, on) in DeckId::ALL.into_iter().zip(cues) {
                assert!(engine.apply(SetCue(deck, on)).is_none());
            }
            assert!(engine.apply(SetCueMix(mix)).is_none());
            render(&mut engine, 4_410);
            let level = (0..44_100)
                .map(|_| engine.next_frame().headphones[0].abs())
                .fold(0.0, f32::max);
            assert!((level - expected).abs() < 0.01, "{cues:?} {mix}: {level}");
        }
    }

    #[test]
    fn the_sampler_goes_to_the_master_and_to_the_headphones() {
        use Command::*;
        // In the master and in the headphones, with the crossfader on either side.
        for (volume, slot_volume, cue, expected) in [
            (1.0, 1.0, false, [LEVEL, 0.0]),
            (0.5, 1.0, true, [LEVEL / 2.0, LEVEL]),
            (0.0, 1.0, true, [0.0, LEVEL]),
            (1.0, 0.5, true, [LEVEL / 2.0, LEVEL / 2.0]),
        ] {
            for side in [-1.0, 1.0] {
                let mut engine = engine(
                    44_100,
                    &[
                        SetCrossfader(side),
                        SetHeadphones(1.0),
                        LoadSample(7, Some(tone(220.0, 44_100))),
                        SetSampleVolume(7, slot_volume),
                        SetSamplerVolume(volume),
                        SetSamplerCue(cue),
                        PlaySample(7, false),
                    ],
                );
                render(&mut engine, 4_410);
                let mut heard = [0.0_f32; 2];
                for _ in 0..4_410 {
                    let frame = engine.next_frame();
                    heard[0] = heard[0].max(frame.master[0].abs());
                    heard[1] = heard[1].max(frame.headphones[0].abs());
                }
                for (heard, expected) in heard.into_iter().zip(expected) {
                    assert!((heard - expected).abs() < 0.002, "{heard}, {expected}");
                }
            }
        }
    }

    #[test]
    fn a_mix_too_loud_is_limited_and_says_so() {
        let commands = [
            Command::SetPlaying(DeckId::A, true),
            Command::SetCrossfader(-1.0),
        ];
        let mut engine = engine(44_100, &commands);
        render(&mut engine, 4_410);
        assert!(!engine.take_levels().limiting);
        assert!(engine.apply(Command::SetGain(DeckId::A, 9.0)).is_none());
        assert!(
            engine
                .apply(Command::SetEqualiser(DeckId::A, Band::Low, 9.0))
                .is_none()
        );
        let level = peak(&render(&mut engine, 44_100));
        assert!(level > 0.95 && level <= 1.0, "{level}");
        assert!(engine.take_levels().limiting);
    }
}
