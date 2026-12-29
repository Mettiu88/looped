use std::sync::Arc;

use crate::hand::{self, Hand};
use crate::interpolation::Interpolator;
use crate::ramp::Ramp;
use crate::stretch::{Source, Stretcher};
use crate::track::Track;

/// Where a deck is, for whoever controls it from another thread.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Progress {
    /// In seconds.
    pub position: f64,
    /// Loads, seeks, moves and alignments completed so far. Until it matches those sent, `position` is
    /// still the one before the jump.
    pub jumps: u32,
    /// Times the deck stopped by itself.
    pub stops: u32,
    /// Whether the track follows a hand, or a wheel that was let go and is still turning.
    pub scratching: bool,
}

/// Beats at the same distance from each other, in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beats {
    /// When one of them is. The others go on in both directions.
    pub at: f64,
    pub every: f64,
}

impl Beats {
    pub(crate) fn is_valid(&self) -> bool {
        self.at.is_finite() && self.every.is_finite() && self.every > 0.0
    }
}

/// A part of the track that is repeated, in frames.
#[derive(Clone, Copy)]
struct Loop {
    start: f64,
    end: f64,
}

/// Another point of the track, heard together with the current one to pass from one to the
/// other without clicks.
#[derive(Clone, Copy, Default)]
struct Second {
    /// Distance from the current point, in frames.
    offset: f64,
    /// How much it is heard, from 0 to 1. The current point takes the rest.
    weight: f32,
}

/// How long two points of the track are heard together, in seconds.
const CROSSFADE: f64 = 0.01;
/// How long the track takes to find its speed again after a hand, in seconds.
const RECOVERY: f64 = 0.008;
/// Shorter loops would be all crossfade, in seconds.
const SHORTEST_LOOP: f64 = 2.0 * CROSSFADE;

/// Where a jump goes.
#[derive(Clone, Copy)]
enum Jump {
    /// In frames of the track.
    To(f64),
    /// To the closest point where these beats fall together with those of the other deck.
    InTime { own: Beats, other: Beats },
}

pub struct Deck {
    device_rate: f64,
    track: Option<Arc<Track>>,
    /// In frames of the track.
    position: f64,
    /// Frames of the track for each frame of the device, at the original speed.
    rate_ratio: f64,
    speed: Ramp,
    interpolator: Interpolator,
    key_lock: bool,
    /// How much of the sound has its original pitch, from 0 to 1.
    locked: Ramp,
    /// For the current point of the track and for the second one.
    stretchers: [Stretcher; 2],
    playing: bool,
    /// 1 while playing, 0 while paused.
    gate: Ramp,
    /// Closes before a jump and opens after it.
    jump_fade: Ramp,
    jump_to: Option<Jump>,
    /// The track to jump to, if not the current one.
    next_track: Option<Arc<Track>>,
    /// The previous track, until someone takes it away.
    replaced: Option<Arc<Track>>,
    jumps_requested: u32,
    jumps_done: u32,
    looping: Option<Loop>,
    /// How far the track would be ahead without the loop, in frames.
    skipped: f64,
    second: Second,
    /// How far to move, in frames, as soon as only the current point is heard.
    to_slide: f64,
    hand: Option<Hand>,
    /// What is left of the speed the hand gave, in frames of the track for each of the device.
    pushed: f64,
    stops: u32,
    /// Of the other deck, in seconds.
    other_position: f64,
}

impl Deck {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            device_rate: f64::from(sample_rate),
            track: None,
            position: 0.0,
            rate_ratio: 1.0,
            speed: Ramp::new(1.0, 1.0, sample_rate),
            interpolator: Interpolator::new(),
            key_lock: false,
            locked: Ramp::new(0.0, 1.0, sample_rate),
            stretchers: [(); 2].map(|()| Stretcher::new(sample_rate.into())),
            playing: false,
            gate: Ramp::new(0.0, 1.0, sample_rate),
            jump_fade: Ramp::new(1.0, 1.0, sample_rate),
            jump_to: None,
            next_track: None,
            replaced: None,
            jumps_requested: 0,
            jumps_done: 0,
            looping: None,
            skipped: 0.0,
            second: Second::default(),
            to_slide: 0.0,
            hand: None,
            pushed: 0.0,
            stops: 0,
            other_position: 0.0,
        }
    }

    /// Goes to the beginning of another track, still playing if it was. Returns a track
    /// that was waiting for its turn and will never have it.
    pub fn load(&mut self, track: Arc<Track>) -> Option<Arc<Track>> {
        let overtaken = self.next_track.replace(track);
        // The loop belongs to the track that is leaving.
        self.looping = None;
        self.request_jump(Jump::To(0.0));
        overtaken
    }

    /// The track that was on the deck before the last load took effect.
    pub fn take_replaced(&mut self) -> Option<Arc<Track>> {
        self.replaced.take()
    }

    pub fn seek(&mut self, seconds: f64) {
        let frame = self.coming_track().map_or(0.0, |track| {
            (seconds * f64::from(track.sample_rate())).clamp(0.0, track.len())
        });
        self.request_jump(Jump::To(frame));
    }

    /// Moves by less than half a beat, so that the beats fall together with those of a deck
    /// that is now at `position` seconds. Returns false if it cannot.
    pub fn align(&mut self, own: Beats, other: Beats, position: f64) -> bool {
        if self.jump_to.is_some() {
            // It is about to be elsewhere: there is nothing to put in time yet.
            self.jumps_requested = self.jumps_requested.wrapping_add(1);
            return false;
        }
        self.other_position = position;
        self.request_jump(Jump::InTime { own, other });
        true
    }

    /// Repeats a part of the track, in seconds, from when its end is reached. If the end is
    /// already behind, goes back at once by a whole number of turns.
    pub fn set_loop(&mut self, start: f64, end: f64) {
        let Some(track) = self.coming_track() else {
            return;
        };
        let rate = f64::from(track.sample_rate());
        let (start, end) = (start.max(0.0) * rate, (end * rate).min(track.len()));
        if end - start < SHORTEST_LOOP * rate {
            return;
        }
        if self.looping.is_none() {
            self.skipped = 0.0;
        }
        self.looping = Some(Loop { start, end });
    }

    /// Goes on from where it is or, if asked, from where it would be without the loop.
    pub fn leave_loop(&mut self, catch_up: bool) {
        self.jumps_requested = self.jumps_requested.wrapping_add(1);
        if self.looping.take().is_some() && catch_up {
            self.to_slide += self.skipped;
        }
        self.slide();
    }

    /// Moves at once by some seconds, together with the loop. Does nothing if there is no
    /// track there.
    pub fn move_by(&mut self, seconds: f64) {
        self.jumps_requested = self.jumps_requested.wrapping_add(1);
        if let Some(track) = self.coming_track() {
            let frames = seconds * f64::from(track.sample_rate());
            let length = track.len();
            let from = match self.jump_to {
                Some(Jump::To(frame)) => frame,
                _ => self.position + self.to_slide,
            };
            if (0.0..length).contains(&(from + frames)) {
                if let Some(Loop { start, end }) = &mut self.looping {
                    *start += frames;
                    *end += frames;
                }
                match &mut self.jump_to {
                    Some(Jump::To(frame)) => *frame += frames,
                    _ => self.to_slide += frames,
                }
            }
        }
        self.slide();
    }

    /// Makes the move that was asked, without a gap: for a moment both the old and the new
    /// point are heard. If two are heard already, it has to wait until one is gone.
    fn slide(&mut self) {
        let frames = self.to_slide;
        if frames != 0.0 {
            let is_silent = self.gate.value() == 0.0;
            // At the end of a loop the point where it goes back to can already be heard.
            let is_ready = (self.second.offset - frames).abs() < 1e-3;
            if self.second.weight > 0.0 && !is_ready && !is_silent {
                return;
            }
            let heard = if is_ready { self.second.weight } else { 0.0 };
            self.position += frames;
            if let Some(hand) = &mut self.hand {
                hand.shift(frames);
            }
            self.second = Second {
                offset: -frames,
                // In silence there is nothing to pass from.
                weight: if is_silent { 0.0 } else { 1.0 - heard },
            };
            self.to_slide = 0.0;
        }
        // Unless a jump is still on its way, everything asked so far is done.
        if self.jump_to.is_none() {
            self.jumps_done = self.jumps_requested;
        }
    }

    /// Prepares the end of the loop, and lets go of the point that was left behind.
    fn update_second(&mut self) {
        let step = (1.0 / (CROSSFADE * self.device_rate)) as f32;
        if let Some(Loop { start, end }) = self.looping
            && self.to_slide == 0.0
            && self.hand.is_none()
        {
            let rate = self.rate_ratio * self.device_rate;
            let along = 1.0 - (end - self.position) / (CROSSFADE * rate);
            let offset = start - end;
            if self.second.weight == 0.0 {
                self.second.offset = offset;
            }
            if along > 0.0 && self.second.offset == offset {
                // Faster than needed, in case the loop appeared when its end was close.
                let missing = along.min(1.0) as f32 - self.second.weight;
                self.second.weight += missing.clamp(-step, step * 4.0);
                return;
            }
        }
        self.second.weight = (self.second.weight - step).max(0.0);
    }

    /// The track that commands refer to: the one about to arrive, if any.
    fn coming_track(&self) -> Option<&Arc<Track>> {
        self.next_track.as_ref().or(self.track.as_ref())
    }

    fn request_jump(&mut self, jump: Jump) {
        self.jumps_requested = self.jumps_requested.wrapping_add(1);
        self.jump_to = Some(jump);
        // In silence there is nothing to fade, and no reason to wait.
        if self.gate.value() > 0.0 || !self.jump() {
            self.jump_fade.set(0.0);
        }
    }

    pub fn set_playing(&mut self, playing: bool) {
        let target = match self.jump_to {
            Some(Jump::To(frame)) => frame,
            _ => self.position,
        };
        let can_play = self.coming_track().is_some_and(|t| target < t.len());
        self.playing = playing && can_play;
        if playing && !can_play {
            self.stops = self.stops.wrapping_add(1);
        }
        self.open_or_close();
    }

    fn open_or_close(&mut self) {
        let is_heard = self.playing || self.hand.is_some();
        self.gate.set(if is_heard { 1.0 } else { 0.0 });
    }

    /// A hand was put on the platter, or taken away.
    pub fn hold(&mut self, held: bool) {
        if let Some(hand) = &mut self.hand {
            hand.hold(held);
        } else if held {
            let speed = if self.playing {
                f64::from(self.speed.value()) * self.rate_ratio + self.pushed
            } else {
                0.0
            };
            self.hand = Some(Hand::new(self.position, speed, self.device_rate));
            self.open_or_close();
        }
    }

    /// The wheel was turned by some seconds of track. It only matters under a hand, or until
    /// it slows down after it.
    pub fn turn(&mut self, seconds: f64) {
        self.move_hand(seconds, Hand::turn);
    }

    /// The mouse has moved the track by some seconds, in some time.
    pub fn drag(&mut self, seconds: f64, time: f64) {
        self.move_hand(seconds, |hand, frames| hand.drag(frames, time));
    }

    fn move_hand(&mut self, seconds: f64, how: impl FnOnce(&mut Hand, f64)) {
        let rate = self.track.as_ref().map(|track| track.sample_rate());
        if let (Some(hand), Some(rate)) = (&mut self.hand, rate) {
            how(hand, seconds * f64::from(rate));
        }
    }

    /// How far the track goes in this frame, and how loud it is.
    fn advance(&mut self, speed: f64, length: f64) -> (f64, f32) {
        let speed = speed * self.rate_ratio;
        let own = if self.playing { speed } else { 0.0 };
        if let Some(hand) = &mut self.hand {
            if !hand.is_gone(own, self.rate_ratio) {
                let distance = hand.next(self.position, length);
                return (distance, hand::loudness(distance / self.rate_ratio));
            }
            let pushed = hand.speed() - speed;
            self.hand = None;
            if !self.playing {
                // It is still, and so silent already.
                self.gate.reset(0.0);
                return (0.0, 0.0);
            }
            self.pushed = pushed;
        }
        if self.pushed == 0.0 {
            return (speed, 1.0);
        }
        self.pushed -= self.pushed / (RECOVERY * self.device_rate);
        if self.pushed.abs() < 1e-4 {
            self.pushed = 0.0;
        }
        let distance = speed + self.pushed;
        (distance, hand::loudness(distance / self.rate_ratio))
    }

    pub fn set_speed(&mut self, speed: f32) {
        self.speed.set(speed);
    }

    /// Whether to keep the original pitch at every speed.
    pub fn set_key_lock(&mut self, on: bool) {
        self.key_lock = on;
    }

    /// The sound at the current point and at the second one, as it is in the track.
    fn read(&self, track: &Track) -> [f32; 2] {
        let sound = self.interpolator.at(track.frames(), self.position);
        let Second { offset, weight } = self.second;
        if weight == 0.0 {
            return sound;
        }
        let other = self.position + offset;
        blend(sound, self.interpolator.at(track.frames(), other), weight)
    }

    /// The same, but at the original pitch whatever the speed.
    fn stretch(&mut self, track: &Track, speed: f64) -> [f32; 2] {
        if !self.stretchers[0].is_near(self.position) {
            // The track has moved: the point it has left is now the second one, or the other
            // way round.
            self.stretchers.swap(0, 1);
        }
        let source = Source {
            frames: track.frames(),
            interpolator: &self.interpolator,
            rate_ratio: self.rate_ratio,
        };
        let [current, second] = &mut self.stretchers;
        let sound = current.next(&source, self.position, speed);
        let Second { offset, weight } = self.second;
        if weight == 0.0 {
            return sound;
        }
        blend(
            sound,
            second.next(&source, self.position + offset, speed),
            weight,
        )
    }

    pub fn progress(&self) -> Progress {
        let rate = self.track.as_ref().map_or(1, |track| track.sample_rate());
        Progress {
            position: self.position / f64::from(rate),
            jumps: self.jumps_done,
            stops: self.stops,
            scratching: self.hand.is_some(),
        }
    }

    /// The next stereo frame. The deck it was aligned with is now at `other` seconds.
    pub fn next_frame(&mut self, other: f64) -> [f32; 2] {
        const SILENCE: [f32; 2] = [0.0; 2];
        self.other_position = other;

        let speed = f64::from(self.speed.next());
        let gate = self.gate.next();
        let fade = self.jump_fade.next();
        if (gate == 0.0 || fade == 0.0) && self.jump() {
            return SILENCE;
        }
        if self.to_slide != 0.0 {
            self.slide();
        }
        // At the original speed there is nothing to keep, and a hand wants to hear itself.
        let is_locked = self.key_lock && speed != 1.0 && self.hand.is_none() && self.pushed == 0.0;
        let target = if is_locked { 1.0 } else { 0.0 };
        if gate == 0.0 {
            self.locked.reset(target);
            return SILENCE;
        }
        self.locked.set(target);
        self.update_second();
        // Taken out and put back, to be read while the stretchers change.
        let Some(track) = self.track.take() else {
            return SILENCE;
        };
        let length = track.len();
        let sound = match self.locked.next() {
            0.0 => self.read(&track),
            1.0 => self.stretch(&track, speed),
            weight => blend(self.read(&track), self.stretch(&track, speed), weight),
        };
        self.track = Some(track);
        let (distance, loudness) = self.advance(speed, length);
        let frame = sound.map(|sample| sample * gate * fade * loudness);
        self.position += distance;
        if self.hand.is_some() {
            // Neither loops nor the end of the track stop a hand.
            return frame;
        }
        if let Some(Loop { start, end }) = self.looping
            && self.position >= end
            && self.jump_to.is_none()
            && self.to_slide == 0.0
        {
            let turns = ((self.position - start) / (end - start)).floor();
            self.to_slide = turns * (start - end);
            self.skipped += turns * (end - start);
            self.slide();
        }
        if self.position >= length && self.to_slide != 0.0 {
            // The track is over: there is no time to wait.
            self.second.weight = 0.0;
            self.slide();
        }
        if self.position >= length {
            self.position = length;
            // If it was asked to leave just before the end, it does not count as the end.
            if self.jump_to.is_none() {
                self.stop();
            } else {
                self.jump();
            }
        }
        frame
    }

    /// Makes the requested jump, if any. Only when nothing can be heard.
    fn jump(&mut self) -> bool {
        // The previous track has not been taken away yet: there is no room for another.
        if self.next_track.is_some() && self.replaced.is_some() {
            return false;
        }
        let Some(jump) = self.jump_to.take() else {
            return false;
        };
        let before = self.position;
        let is_new = self.next_track.is_some();
        if let Some(track) = self.next_track.take() {
            self.rate_ratio = f64::from(track.sample_rate()) / self.device_rate;
            self.replaced = self.track.replace(track);
        }
        self.position += std::mem::take(&mut self.to_slide);
        self.position = match jump {
            Jump::To(frame) => frame,
            Jump::InTime { own, other } => self.in_time(own, other),
        };
        self.pushed = 0.0;
        self.stretchers.iter_mut().for_each(Stretcher::forget);
        if is_new && self.hand.is_some() {
            let mut hand = Hand::new(self.position, 0.0, self.device_rate);
            hand.hold(self.hand.as_ref().is_some_and(Hand::is_held));
            self.hand = Some(hand);
        } else if let Some(hand) = &mut self.hand {
            hand.shift(self.position - before);
        }
        self.second = Second::default();
        self.jumps_done = self.jumps_requested;
        self.jump_fade.reset(0.0);
        self.jump_fade.set(1.0);
        true
    }

    /// The closest frame where the beats fall together.
    fn in_time(&self, own: Beats, other: Beats) -> f64 {
        let Some(track) = &self.track else {
            return self.position;
        };
        let rate = f64::from(track.sample_rate());
        let beats = (self.position / rate - own.at) / own.every;
        let wanted = (self.other_position - other.at) / other.every;
        let away = wanted - beats;
        let target = self.position + (away - away.round()) * own.every * rate;
        // Near the two ends of the track the closest one may not exist.
        if target < 0.0 {
            target + own.every * rate
        } else if target >= track.len() {
            target - own.every * rate
        } else {
            target
        }
        .clamp(0.0, track.len())
    }

    fn stop(&mut self) {
        if self.playing {
            self.playing = false;
            self.stops = self.stops.wrapping_add(1);
        }
        self.pushed = 0.0;
        self.gate.reset(0.0);
    }
}

/// Two sounds together, the second one as loud as `weight`.
fn blend(sound: [f32; 2], other: [f32; 2], weight: f32) -> [f32; 2] {
    [0, 1].map(|side| sound[side] + (other[side] - sound[side]) * weight)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 1_000;

    /// One second where every sample tells its own position.
    fn deck() -> Deck {
        let frames = (0..RATE).map(|i| [i as f32 / RATE as f32; 2]).collect();
        let mut deck = Deck::new(RATE as f32);
        assert!(deck.load(Arc::new(Track::new(frames, RATE))).is_none());
        run(&mut deck, 1);
        deck
    }

    fn run(deck: &mut Deck, frames: usize) -> Vec<f32> {
        (0..frames).map(|_| deck.next_frame(0.0)[0]).collect()
    }

    #[test]
    fn pausing_holds_the_position() {
        let mut deck = deck();
        deck.set_playing(true);
        run(&mut deck, 300);
        deck.set_playing(false);
        run(&mut deck, 100);
        let paused_at = deck.progress().position;
        assert!((0.3..0.32).contains(&paused_at), "{paused_at}");
        assert!(run(&mut deck, 100).iter().all(|sample| *sample == 0.0));
        assert_eq!(deck.progress().position, paused_at);
    }

    #[test]
    fn the_speed_changes_how_far_the_track_goes() {
        for speed in [0.5, 0.92, 1.0001, 1.5] {
            let mut deck = deck();
            deck.set_speed(speed);
            // The speed settles in silence, before playing.
            run(&mut deck, 20);
            deck.set_playing(true);
            run(&mut deck, 600);
            let expected = 0.6 * f64::from(speed);
            let position = deck.progress().position;
            assert!((position - expected).abs() < 1e-6, "{position} at {speed}");
        }
    }

    /// 40 seconds at 1,000 frames per second, playing at a speed.
    fn long_deck(speed: f32) -> Deck {
        let mut deck = Deck::new(RATE as f32);
        let frames = (0..40 * RATE).map(|i| [i as f32 / RATE as f32; 2]);
        deck.load(Arc::new(Track::new(frames.collect(), RATE)));
        deck.set_speed(speed);
        run(&mut deck, 20);
        deck.set_playing(true);
        deck
    }

    #[test]
    fn a_loop_is_still_in_time_after_a_hundred_turns() {
        for (speed, length) in [(1.0, 0.123_4), (1.07, 0.3), (0.5, 0.02), (1.9, 0.25)] {
            let mut deck = long_deck(speed);
            deck.set_loop(1.0, 1.0 + length);
            let seconds = 1.0 + length * 101.3;
            let frames = (seconds * f64::from(RATE) / f64::from(speed)).round();
            run(&mut deck, frames as usize);
            let travelled = frames / f64::from(RATE) * f64::from(speed);
            let expected = 1.0 + (travelled - 1.0) % length;
            let position = deck.progress().position;
            assert!(
                (position - expected).abs() < 1e-4,
                "{position}, not {expected}"
            );
            // Leaving it, the track goes on from there.
            deck.leave_loop(false);
            run(&mut deck, 1_000);
            let expected = expected + f64::from(speed);
            assert!((deck.progress().position - expected).abs() < 1e-4);
            assert_eq!(deck.progress().jumps, 2);
        }
    }

    #[test]
    fn a_loop_joins_its_ends_without_a_step() {
        // The end is 0.5 higher than the beginning: the crossfade takes 10 ms.
        let mut deck = long_deck(1.0);
        deck.set_loop(0.5, 1.0);
        let heard = run(&mut deck, 1_700);
        for pair in heard[20..].windows(2) {
            assert!((pair[1] - pair[0]).abs() < 0.06, "{pair:?}");
        }
        assert!((heard[985] - 0.985).abs() < 0.02 && (heard[1_005] - 0.505).abs() < 0.02);
    }

    #[test]
    fn changing_a_loop_halfway_through_its_end_makes_no_step() {
        for change in [0, 1, 2, 3] {
            for after in 990..1_000 {
                let mut deck = long_deck(1.0);
                deck.set_loop(0.5, 1.0);
                let mut heard = run(&mut deck, after);
                match change {
                    0 => deck.leave_loop(false),
                    1 => deck.set_loop(0.5, 0.75),
                    2 => deck.set_loop(0.5, 1.5),
                    _ => deck.move_by(0.4),
                }
                heard.extend(run(&mut deck, 300));
                for pair in heard[20..].windows(2) {
                    assert!(
                        (pair[1] - pair[0]).abs() < 0.12,
                        "{change}, {after}: {pair:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_shorter_loop_that_ends_behind_goes_back_in_time() {
        let mut deck = long_deck(1.0);
        deck.set_loop(1.0, 2.0);
        run(&mut deck, 1_900);
        deck.set_loop(1.0, 1.25);
        run(&mut deck, 10);
        let position = deck.progress().position;
        // 1.9 is three turns and 0.15 after the beginning.
        assert!((position - 1.16).abs() < 0.002, "{position}");
    }

    #[test]
    fn leaving_a_roll_catches_up() {
        let mut deck = long_deck(1.0);
        run(&mut deck, 1_000);
        deck.set_loop(1.0, 1.1);
        run(&mut deck, 777);
        deck.set_loop(1.0, 1.05);
        run(&mut deck, 1_000);
        deck.leave_loop(true);
        let position = deck.progress().position;
        assert!((position - 2.777).abs() < 1e-6, "{position}");
        // A loop left in the other way does not count for the next one.
        deck.set_loop(2.0, 2.1);
        run(&mut deck, 100);
        deck.leave_loop(false);
        let before = deck.progress().position;
        deck.set_loop(before, before + 1.0);
        deck.leave_loop(true);
        assert_eq!(deck.progress().position, before);
    }

    #[test]
    fn a_move_takes_the_loop_along_and_stays_in_the_track() {
        let mut deck = long_deck(1.0);
        deck.set_loop(0.5, 1.0);
        run(&mut deck, 700);
        deck.move_by(2.0);
        assert!((deck.progress().position - 2.7).abs() < 1e-6);
        run(&mut deck, 1_000);
        assert!((deck.progress().position - 2.7).abs() < 1e-6);
        for impossible in [-3.0, 40.0] {
            deck.move_by(impossible);
            assert!((deck.progress().position - 2.7).abs() < 1e-6);
        }
        assert_eq!(deck.progress().jumps, 4);
    }

    #[test]
    fn a_new_track_has_no_loop() {
        let mut deck = long_deck(1.0);
        deck.set_loop(0.1, 0.2);
        run(&mut deck, 150);
        deck.load(Arc::new(Track::new(vec![[0.5; 2]; 5_000], RATE)));
        run(&mut deck, 1_000);
        assert!(deck.progress().position > 0.9);
    }

    #[test]
    fn stops_once_at_the_end() {
        let mut deck = deck();
        deck.set_playing(true);
        run(&mut deck, 1_500);
        let end = Progress {
            position: 1.0,
            jumps: 1,
            stops: 1,
            scratching: false,
        };
        assert_eq!(deck.progress(), end);

        // Nothing left to play: it says so again.
        deck.set_playing(true);
        assert_eq!(run(&mut deck, 10), [0.0; 10]);
        assert_eq!(deck.progress().stops, 2);

        deck.seek(0.0);
        deck.set_playing(true);
        assert!(run(&mut deck, 100)[99] > 0.0);
        assert_eq!(deck.progress().stops, 2);
    }

    #[test]
    fn seeks_at_once_when_paused_and_after_a_fade_when_playing() {
        let mut deck = deck();
        deck.seek(0.5);
        run(&mut deck, 1);
        assert_eq!(
            deck.progress(),
            Progress {
                position: 0.5,
                jumps: 2,
                stops: 0,
                scratching: false,
            }
        );

        deck.set_playing(true);
        run(&mut deck, 50);
        deck.seek(0.1);
        run(&mut deck, 2);
        assert_eq!(deck.progress().jumps, 2);
        run(&mut deck, 48);
        let progress = deck.progress();
        assert_eq!(progress.jumps, 3);
        assert!((0.1..0.15).contains(&progress.position));
    }

    #[test]
    fn play_right_after_a_jump_in_silence_starts_at_once() {
        let mut deck = deck();
        deck.seek(0.5);
        deck.set_playing(true);
        assert!(run(&mut deck, 5)[4] > 0.05);
    }

    #[test]
    fn of_several_seeks_only_the_last_counts() {
        let mut deck = deck();
        deck.set_playing(true);
        run(&mut deck, 50);
        for seconds in [0.9, 0.7, 0.2] {
            deck.seek(seconds);
            run(&mut deck, 1);
        }
        run(&mut deck, 20);
        assert_eq!(deck.progress().jumps, 4);
        assert!((0.2..0.25).contains(&deck.progress().position));
    }

    #[test]
    fn leaving_just_before_the_end_is_not_the_end() {
        let mut deck = deck();
        deck.seek(0.98);
        deck.set_playing(true);
        run(&mut deck, 18);
        deck.seek(0.5);
        run(&mut deck, 50);
        assert_eq!(deck.progress().stops, 0);
        assert!((0.5..0.6).contains(&deck.progress().position));
    }

    #[test]
    fn a_load_while_playing_fades_and_goes_on_with_the_new_track() {
        let mut deck = deck();
        deck.set_playing(true);
        run(&mut deck, 500);
        // Constant after a short attack, and at half the rate: it lasts two seconds.
        let frames = (0..1_000).map(|i| [0.8 * (i as f32 / 10.0).min(1.0); 2]);
        let next = Arc::new(Track::new(frames.collect(), RATE / 2));
        assert!(deck.load(next).is_none());

        let heard = run(&mut deck, 100);
        let jump = heard
            .windows(2)
            .fold(0.0_f32, |max, w| max.max((w[1] - w[0]).abs()));
        assert!(jump < 0.1, "{jump}");
        assert!((heard[99] - 0.8).abs() < 0.001);
        let progress = deck.progress();
        assert_eq!((progress.jumps, progress.stops), (2, 0));
        assert!((0.08..0.1).contains(&progress.position), "{progress:?}");
        assert!((deck.take_replaced().unwrap().seconds() - 1.0).abs() < 0.001);
        assert!(deck.take_replaced().is_none());
    }

    #[test]
    fn a_load_while_paused_stays_paused() {
        let mut deck = deck();
        let next = Arc::new(Track::new(vec![[0.8; 2]; 1_000], RATE));
        deck.load(next);
        assert_eq!(run(&mut deck, 50), [0.0; 50]);
        assert_eq!(deck.progress().position, 0.0);
        deck.set_playing(true);
        assert!((run(&mut deck, 50)[49] - 0.8).abs() < 0.001);
    }

    #[test]
    fn no_track_is_lost_when_loads_come_close_together() {
        let mut deck = deck();
        deck.set_playing(true);
        run(&mut deck, 100);
        let track = |level| Arc::new(Track::new(vec![[level; 2]; 1_000], RATE));
        let (first, second, third) = (track(0.1), track(0.2), track(0.3));

        // The second overtakes the first before the fade is over.
        assert!(deck.load(first.clone()).is_none());
        assert!(Arc::ptr_eq(&deck.load(second.clone()).unwrap(), &first));
        run(&mut deck, 30);
        // Nobody took the original away: the third has to wait.
        deck.load(third);
        run(&mut deck, 30);
        assert!(deck.take_replaced().is_some());
        run(&mut deck, 30);
        assert!(Arc::ptr_eq(&deck.take_replaced().unwrap(), &second));
        assert!((run(&mut deck, 30)[29] - 0.3).abs() < 0.001);
    }

    #[test]
    fn an_empty_deck_does_not_play() {
        let mut deck = Deck::new(RATE as f32);
        deck.seek(3.0);
        deck.set_playing(true);
        assert_eq!(run(&mut deck, 10), [0.0; 10]);
        assert_eq!(
            deck.progress(),
            Progress {
                position: 0.0,
                jumps: 1,
                stops: 1,
                scratching: false,
            }
        );
    }

    /// Turns the wheel at a speed, in groups of 10 ms, and gives the positions of the track.
    fn turn(deck: &mut Deck, speed: f64, blocks: usize) -> Vec<f64> {
        let mut positions = Vec::new();
        for _ in 0..blocks {
            deck.turn(speed * 0.01);
            for _ in 0..RATE / 100 {
                deck.next_frame(0.0);
                positions.push(deck.progress().position);
            }
        }
        positions
    }

    #[test]
    fn the_track_goes_as_far_as_the_wheel() {
        for playing in [false, true] {
            let mut deck = long_deck(1.0);
            deck.seek(10.0);
            run(&mut deck, 20);
            deck.set_playing(playing);
            run(&mut deck, 20);
            deck.hold(true);
            turn(&mut deck, 0.0, 60);
            let start = deck.progress().position;
            for speed in [1.0, -2.0, 0.3, 5.0, -4.3] {
                let moving = turn(&mut deck, speed, 100);
                let steady = (moving[900] - moving[800]) / 0.1;
                assert!((steady - speed).abs() < 0.001, "{steady} at {speed}");
            }
            turn(&mut deck, 0.0, 60);
            let end = deck.progress().position;
            assert!((end - start).abs() < 1e-6, "from {start} to {end}");
        }
    }

    #[test]
    fn a_touch_brakes_without_going_back() {
        let mut deck = long_deck(1.2);
        run(&mut deck, 1_000);
        let start = deck.progress().position;
        deck.hold(true);
        assert!(deck.progress().scratching);
        let braking = turn(&mut deck, 0.0, 50);
        assert!(braking.is_sorted());
        let distance = braking[499] - start;
        assert!((0.0..0.03).contains(&distance), "{distance}");
        // Let go while still, it starts at once.
        deck.hold(false);
        run(&mut deck, 1_000);
        let gone = deck.progress().position - braking[499];
        assert!((1.18..1.2).contains(&gone), "{gone}");
        assert!(!deck.progress().scratching);
    }

    #[test]
    fn a_wheel_let_go_carries_the_track_until_it_slows_down() {
        for start in [-3.0, 3.0] {
            let mut deck = long_deck(1.0);
            deck.seek(20.0);
            run(&mut deck, 50);
            deck.hold(true);
            turn(&mut deck, start, 30);
            deck.hold(false);
            // A second to stop, as recorded from the console.
            let mut taken = None;
            for block in 0..100 {
                let speed = start * (1.0 - block as f64 / 100.0);
                turn(&mut deck, speed, 1);
                if !deck.progress().scratching && taken.is_none() {
                    taken = Some(speed);
                }
            }
            let taken = taken.expect("still following");
            let expected = if start < 0.0 { -0.3 } else { 1.3 };
            assert!((taken - expected).abs() < 0.15, "taken at {taken}");
            // The wheel does not matter any more.
            let playing = turn(&mut deck, 2.0, 20);
            assert!((playing[199] - playing[99] - 0.1).abs() < 1e-6);
        }
    }

    #[test]
    fn a_hand_lost_for_a_moment_is_still_there() {
        let mut deck = long_deck(1.0);
        run(&mut deck, 1_000);
        deck.hold(true);
        turn(&mut deck, 0.5, 50);
        deck.hold(false);
        let lost = turn(&mut deck, 0.5, 7);
        deck.hold(true);
        let back = turn(&mut deck, 0.5, 7);
        assert!((lost[69] - lost[0] - 0.5 * 0.069).abs() < 0.001);
        assert!((back[69] - back[0] - 0.5 * 0.069).abs() < 0.001);
        // For longer, it is gone, even if the wheel still turns slowly.
        deck.hold(false);
        turn(&mut deck, 0.5, 9);
        assert!(!deck.progress().scratching);
    }

    #[test]
    fn a_hand_stays_within_the_track() {
        let mut deck = deck();
        deck.set_playing(true);
        run(&mut deck, 100);
        deck.hold(true);
        turn(&mut deck, -5.0, 100);
        assert_eq!(deck.progress().position, 0.0);
        // It comes back with the hand, not after having made up for the slip.
        let back = turn(&mut deck, 1.0, 10);
        assert!(back[99] > 0.07);
        turn(&mut deck, 5.0, 100);
        assert_eq!(deck.progress().position, 1.0);
        assert_eq!(deck.progress().stops, 0);
        deck.hold(false);
        run(&mut deck, 10);
        assert_eq!(deck.progress().stops, 1);

        // Even when the wheel is back before the track has reached the end.
        let mut deck = self::deck();
        deck.hold(true);
        deck.turn(1.5);
        run(&mut deck, 10);
        assert!(deck.progress().position < 0.9);
        deck.turn(-0.5);
        run(&mut deck, 500);
        assert!((deck.progress().position - 0.5).abs() < 1e-6);
    }

    #[test]
    fn a_paused_track_is_paused_again() {
        let mut deck = long_deck(1.0);
        deck.set_playing(false);
        run(&mut deck, 20);
        // Without a hand the wheel does nothing.
        turn(&mut deck, 1.0, 10);
        let start = deck.progress().position;
        deck.hold(true);
        turn(&mut deck, 1.0, 50);
        deck.hold(false);
        let after = turn(&mut deck, 0.0, 40);
        assert!((after[399] - start - 0.5).abs() < 0.001);
        assert!(!deck.progress().scratching);
        assert!(run(&mut deck, 50).iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn jumps_and_loads_happen_under_the_hand() {
        let mut deck = long_deck(1.0);
        run(&mut deck, 500);
        deck.hold(true);
        turn(&mut deck, 0.0, 50);
        deck.seek(5.0);
        turn(&mut deck, 0.0, 50);
        assert!((deck.progress().position - 5.0).abs() < 1e-6);
        deck.move_by(1.0);
        turn(&mut deck, 1.0, 50);
        turn(&mut deck, 0.0, 50);
        assert!((deck.progress().position - 6.5).abs() < 1e-6);
        let next = (0..4 * RATE).map(|_| [0.5; 2]).collect();
        deck.load(Arc::new(Track::new(next, RATE)));
        turn(&mut deck, 0.0, 50);
        assert_eq!(deck.progress().position, 0.0);
        turn(&mut deck, 1.0, 50);
        turn(&mut deck, 0.0, 50);
        assert!((deck.progress().position - 0.5).abs() < 1e-6);
        deck.hold(false);
        run(&mut deck, 1_000);
        assert!((deck.progress().position - 1.5).abs() < 0.02);
    }

    /// Five seconds of a tone.
    fn tone(hz: f64) -> Arc<Track> {
        let wave = |i: u32| (f64::from(i) / 44_100.0 * hz * std::f64::consts::TAU).sin() as f32;
        let frames = (0..5 * 44_100).map(|i| [wave(i) * 0.5; 2]);
        Arc::new(Track::new(frames.collect(), 44_100))
    }

    /// Plays it at +16% with key lock.
    fn locked_deck(hz: f64) -> Deck {
        let mut deck = Deck::new(44_100.0);
        deck.load(tone(hz));
        deck.set_speed(1.16);
        deck.set_key_lock(true);
        run(&mut deck, 1_000);
        deck.set_playing(true);
        deck
    }

    fn pitch(heard: &[f32]) -> f64 {
        let crossings = heard.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0));
        crossings.count() as f64 / 2.0 / heard.len() as f64 * 44_100.0
    }

    #[test]
    fn loops_and_moves_keep_the_pitch_without_a_step() {
        let mut deck = locked_deck(1_000.0);
        run(&mut deck, 4_410);
        deck.set_loop(0.1, 0.15);
        let mut heard = run(&mut deck, 44_100);
        assert!((pitch(&heard) - 1_000.0).abs() < 3.0, "{}", pitch(&heard));
        deck.leave_loop(true);
        for _ in 0..20 {
            heard.extend(run(&mut deck, 3_333));
            deck.move_by(-0.0333);
        }
        // The steepest point of the tone, and what a crossfade adds.
        let steepest = 0.5 * 1_000.0 * std::f32::consts::TAU / 44_100.0 + 1.0 / 441.0;
        for (index, pair) in heard.windows(2).enumerate() {
            let step = (pair[1] - pair[0]).abs();
            assert!(step < steepest * 1.05, "{step} at {index}");
        }
    }

    #[test]
    fn nothing_of_the_previous_track_is_left_in_a_stretched_one() {
        let mut deck = locked_deck(1_000.0);
        // Paused so soon that it is almost where the new one begins.
        run(&mut deck, 1);
        deck.set_playing(false);
        run(&mut deck, 100);
        deck.load(tone(3_000.0));
        deck.set_playing(true);
        let heard = run(&mut deck, 900);
        assert!((pitch(&heard) - 3_000.0).abs() < 100.0, "{}", pitch(&heard));
    }

    #[test]
    fn a_loop_waits_for_the_hand_to_go() {
        let mut deck = long_deck(1.0);
        run(&mut deck, 1_000);
        deck.set_loop(1.0, 2.0);
        deck.hold(true);
        turn(&mut deck, 1.0, 150);
        turn(&mut deck, 0.0, 50);
        let position = deck.progress().position;
        assert!((2.4..2.6).contains(&position), "{position}");
        deck.hold(false);
        run(&mut deck, 20);
        let position = deck.progress().position;
        assert!((1.4..1.6).contains(&position), "{position}");
    }
}
