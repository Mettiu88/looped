//! Short sounds played over the mix.

use std::sync::Arc;

use crate::interpolation::Interpolator;
use crate::ramp::Ramp;
use crate::track::Track;

/// Sounds that can be ready at the same time.
pub const SAMPLES: usize = 8;

/// This close to the point where a repeated sound begins again, in frames, the interpolator
/// would hear the silence outside of it.
const JOIN: f64 = 16.0;

/// How far the commands of a slot have got, for whoever controls it from another thread.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SampleProgress {
    /// Commands to play and to stop carried out so far.
    pub commands: u32,
    pub playing: bool,
}

/// A sound being played.
struct Voice {
    /// In frames of the sound.
    position: f64,
    /// Whether it begins again at the end.
    looped: bool,
    /// Closes when it is stopped.
    fade: Ramp,
}

struct Slot {
    track: Option<Arc<Track>>,
    /// What takes its place, or nothing, as soon as it is silent.
    next: Option<Option<Arc<Track>>>,
    /// The previous sound, until someone takes it away.
    replaced: Option<Arc<Track>>,
    voice: Option<Voice>,
    /// Asked to play, from the beginning, when the voice is silent.
    waiting: Option<bool>,
    /// The voice that was interrupted by the current one.
    leaving: Option<Voice>,
    volume: Ramp,
    commands: u32,
}

pub struct Sampler {
    sample_rate: f32,
    interpolator: Interpolator,
    slots: [Slot; SAMPLES],
    /// A sound that is tried before it is put in a slot.
    trial: Slot,
    pub volume: Ramp,
    pub cue: Ramp,
}

impl Voice {
    /// The next frame, or None at the end.
    fn next(&mut self, track: &Track, interpolator: &Interpolator, step: f64) -> Option<[f32; 2]> {
        let gain = self.fade.next();
        let length = track.len();
        if gain == 0.0 || length == 0.0 {
            return None;
        }
        if self.position >= length {
            if !self.looped {
                return None;
            }
            self.position %= length;
        }
        let is_at_join = self.position < JOIN || self.position >= length - JOIN;
        let sound = if self.looped && is_at_join {
            // From the last frame straight to the first.
            let frames = track.frames();
            let index = self.position as usize;
            let (from, to) = (frames[index], frames[(index + 1) % frames.len()]);
            let along = self.position.fract() as f32;
            std::array::from_fn(|side| from[side] + (to[side] - from[side]) * along)
        } else {
            interpolator.at(track.frames(), self.position)
        };
        self.position += step;
        Some(sound.map(|sample| sample * gain))
    }
}

impl Slot {
    fn new(sample_rate: f32) -> Self {
        Self {
            track: None,
            next: None,
            replaced: None,
            voice: None,
            waiting: None,
            leaving: None,
            volume: Ramp::new(1.0, 1.0, sample_rate),
            commands: 0,
        }
    }

    /// Returns a sound that was waiting for its turn and will never have it.
    fn load(&mut self, track: Option<Arc<Track>>) -> Option<Arc<Track>> {
        self.stop();
        let overtaken = self.next.replace(track);
        self.change();
        overtaken.flatten()
    }

    fn stop(&mut self) {
        self.waiting = None;
        if let Some(voice) = &mut self.voice {
            voice.fade.set(0.0);
        }
    }

    fn is_playing(&self) -> bool {
        self.waiting.is_some()
            || self.voice.as_ref().is_some_and(|voice| {
                // One that fades out is already over.
                !voice.fade.is_closing()
            })
    }

    /// Puts the new sound in place of the old one, if nobody can hear it any more.
    fn change(&mut self) {
        if self.voice.is_none()
            && self.leaving.is_none()
            && self.replaced.is_none()
            && let Some(next) = self.next.take()
        {
            self.replaced = std::mem::replace(&mut self.track, next);
        }
    }

    fn next(&mut self, interpolator: &Interpolator, sample_rate: f32) -> [f32; 2] {
        let volume = self.volume.next();
        self.change();
        if self.leaving.is_none()
            && self.next.is_none()
            && let Some(looped) = self.waiting.take()
            && self.track.is_some()
        {
            if let Some(mut voice) = self.voice.take() {
                voice.fade.set(0.0);
                self.leaving = Some(voice);
            }
            self.voice = Some(Voice {
                position: 0.0,
                looped,
                // It begins as it is: fading in would take away its attack.
                fade: Ramp::new(1.0, 1.0, sample_rate),
            });
        }
        let mut sum = [0.0; 2];
        if let Some(track) = &self.track {
            let step = f64::from(track.sample_rate()) / f64::from(sample_rate);
            for place in [&mut self.voice, &mut self.leaving] {
                let Some(voice) = place else {
                    continue;
                };
                match voice.next(track, interpolator, step) {
                    Some(frame) => {
                        sum[0] += frame[0] * volume;
                        sum[1] += frame[1] * volume;
                    }
                    None => *place = None,
                }
            }
        }
        sum
    }
}

impl Sampler {
    /// Without sounds, and with every volume at full.
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            interpolator: Interpolator::new(),
            slots: std::array::from_fn(|_| Slot::new(sample_rate)),
            trial: Slot::new(sample_rate),
            volume: Ramp::new(1.0, 1.0, sample_rate),
            cue: Ramp::new(0.0, 1.0, sample_rate),
        }
    }

    /// Returns a sound that was waiting for its turn and will never have it.
    pub fn load(&mut self, slot: usize, track: Option<Arc<Track>>) -> Option<Arc<Track>> {
        match self.slots.get_mut(slot) {
            Some(slot) => slot.load(track),
            None => track,
        }
    }

    /// Plays a sound once, instead of the one that was being tried. With nothing it stops.
    pub fn try_out(&mut self, track: Option<Arc<Track>>) -> Option<Arc<Track>> {
        let overtaken = self.trial.load(track);
        self.trial.waiting = Some(false);
        overtaken
    }

    /// The sound that was in a slot before the last load took effect.
    pub fn take_replaced(&mut self) -> Option<Arc<Track>> {
        let mut slots = self.slots.iter_mut().chain([&mut self.trial]);
        slots.find_map(|slot| slot.replaced.take())
    }

    /// From the beginning, also if it is already playing.
    pub fn play(&mut self, slot: usize, looped: bool) {
        if let Some(slot) = self.slots.get_mut(slot) {
            slot.commands = slot.commands.wrapping_add(1);
            slot.waiting = Some(looped);
        }
    }

    pub fn stop(&mut self, slot: usize) {
        if let Some(slot) = self.slots.get_mut(slot) {
            slot.commands = slot.commands.wrapping_add(1);
            slot.stop();
        }
    }

    pub fn set_volume(&mut self, slot: usize, volume: f32) {
        if let Some(slot) = self.slots.get_mut(slot) {
            slot.volume.set(volume);
        }
    }

    pub fn progress(&self, slot: usize) -> SampleProgress {
        let progress = |slot: &Slot| SampleProgress {
            commands: slot.commands,
            playing: slot.is_playing(),
        };
        self.slots.get(slot).map(progress).unwrap_or_default()
    }

    /// The next frame of all the sounds together, before the volume of the sampler.
    pub fn next_frame(&mut self) -> [f32; 2] {
        let mut sum = [0.0; 2];
        for slot in &mut self.slots {
            let frame = slot.next(&self.interpolator, self.sample_rate);
            sum[0] += frame[0];
            sum[1] += frame[1];
        }
        sum
    }

    /// The next frame of the sound that is being tried.
    pub fn next_trial(&mut self) -> [f32; 2] {
        self.trial.next(&self.interpolator, self.sample_rate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 1_000;

    /// A sound at a constant level.
    fn sound(level: f32, frames: usize) -> Option<Arc<Track>> {
        Some(Arc::new(Track::new(vec![[level; 2]; frames], RATE)))
    }

    fn sampler(track: Option<Arc<Track>>) -> Sampler {
        let mut sampler = Sampler::new(RATE as f32);
        assert!(sampler.load(3, track).is_none());
        sampler
    }

    fn run(sampler: &mut Sampler, frames: usize) -> Vec<f32> {
        (0..frames).map(|_| sampler.next_frame()[0]).collect()
    }

    #[test]
    fn a_sound_plays_once_from_its_first_frame() {
        let mut sampler = sampler(sound(0.5, 100));
        assert_eq!(run(&mut sampler, 10), [0.0; 10]);
        sampler.play(3, false);
        assert!(sampler.progress(3).playing);
        let heard = run(&mut sampler, 150);
        assert!(heard[..100].iter().all(|sample| *sample == 0.5));
        assert!(heard[100..].iter().all(|sample| *sample == 0.0));
        let progress = SampleProgress {
            commands: 1,
            playing: false,
        };
        assert_eq!(sampler.progress(3), progress);
    }

    #[test]
    fn a_repeated_sound_has_no_gap_at_any_rate() {
        for device_rate in [1_000.0, 1_088.0, 930.0] {
            let wave = |i: u32| (i as f32 * 0.02 * std::f32::consts::TAU).sin();
            let frames = (0..200).map(|i| [wave(i); 2]).collect();
            let mut sampler = Sampler::new(device_rate);
            let track = Arc::new(Track::new(frames, RATE));
            assert!(sampler.load(0, Some(track)).is_none());
            sampler.play(0, true);
            let steepest = 0.02 * std::f32::consts::TAU * 1_000.0 / device_rate;
            for pair in run(&mut sampler, 2_000).windows(2) {
                assert!((pair[1] - pair[0]).abs() < steepest * 1.02, "{pair:?}");
            }
            sampler.stop(0);
            assert!(!sampler.progress(0).playing);
            assert_eq!(run(&mut sampler, 20)[15], 0.0);
        }
    }

    #[test]
    fn stopping_and_starting_again_fade_the_old_sound_out() {
        // It rises from silence: only what is interrupted could click.
        let frames = (0..1_000).map(|i| [i as f32 / 1_000.0; 2]).collect();
        let mut sampler = sampler(Some(Arc::new(Track::new(frames, RATE))));
        sampler.play(3, false);
        let mut heard = run(&mut sampler, 800);
        for wait in [3, 5, 500, 700, 1] {
            sampler.play(3, false);
            heard.extend(run(&mut sampler, wait));
        }
        heard.extend(run(&mut sampler, 600));
        sampler.stop(3);
        heard.extend(run(&mut sampler, 50));
        for pair in heard.windows(2) {
            assert!((pair[1] - pair[0]).abs() < 0.1, "{pair:?}");
        }
        assert_eq!(heard.last(), Some(&0.0));
        assert_eq!(sampler.progress(3).commands, 7);
    }

    #[test]
    fn a_new_sound_waits_for_the_old_one_to_fade_out() {
        let (first, second, third) = (sound(0.5, 1_000), sound(0.25, 100), sound(0.1, 100));
        let mut sampler = sampler(first.clone());
        sampler.play(3, false);
        run(&mut sampler, 50);
        assert!(sampler.load(3, second.clone()).is_none());
        assert!(sampler.take_replaced().is_none());
        // It never had its turn.
        let overtaken = sampler.load(3, third).unwrap();
        assert!(Arc::ptr_eq(&overtaken, &second.unwrap()));
        sampler.play(3, false);
        let heard = run(&mut sampler, 60);
        for pair in heard.windows(2) {
            assert!((pair[1] - pair[0]).abs() < 0.11, "{pair:?}");
        }
        assert_eq!(heard.last(), Some(&0.1));
        assert!(Arc::ptr_eq(
            &sampler.take_replaced().unwrap(),
            &first.unwrap()
        ));
        // Emptied, it is silent.
        assert!(sampler.load(3, None).is_none());
        run(&mut sampler, 20);
        assert!(sampler.take_replaced().is_some());
        sampler.play(3, true);
        assert_eq!(run(&mut sampler, 20), [0.0; 20]);
        assert!(!sampler.progress(3).playing);
    }

    #[test]
    fn a_sound_is_tried_apart_from_the_others() {
        let mut sampler = Sampler::new(RATE as f32);
        let heard = |sampler: &mut Sampler| {
            let frames = (0..60).map(|_| (sampler.next_frame()[0], sampler.next_trial()[0]));
            frames.last().unwrap()
        };
        assert!(sampler.try_out(sound(0.5, 1_000)).is_none());
        assert_eq!(heard(&mut sampler), (0.0, 0.5));
        assert!(sampler.try_out(sound(0.2, 1_000)).is_none());
        assert_eq!(heard(&mut sampler), (0.0, 0.2));
        assert!(sampler.take_replaced().is_some());
        assert!(sampler.try_out(None).is_none());
        assert_eq!(heard(&mut sampler), (0.0, 0.0));
        assert!(sampler.take_replaced().is_some());
    }

    #[test]
    fn slots_that_do_not_exist_are_ignored() {
        let mut sampler = sampler(None);
        assert!(sampler.load(SAMPLES, sound(0.5, 10)).is_some());
        sampler.play(SAMPLES, true);
        sampler.stop(SAMPLES);
        sampler.set_volume(SAMPLES, 0.5);
        assert_eq!(run(&mut sampler, 10), [0.0; 10]);
        assert_eq!(sampler.progress(SAMPLES), SampleProgress::default());
    }
}
