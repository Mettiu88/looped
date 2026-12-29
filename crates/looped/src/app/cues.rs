//! Hot cues, loops and beat jump: what the window and the console ask for.

use looped_engine::{Command, DeckId};

use super::App;
use crate::beats::Grid;
use crate::deck::Held;
use crate::pads::{ActiveLoop, JUMPS, LENGTHS, Mode};
use crate::points::{COLOURS, Kind, Point, SLOTS};
use crate::sampler::Hand;

/// The loop button without a loop.
const USUAL_LENGTH: f64 = 4.0;
/// The engine refuses shorter loops, in seconds.
const SHORTEST: f64 = 0.021;
/// How long the Auto Loop button is held to reach the saved loops, in seconds.
const LONG_PRESS: f64 = 0.5;

impl App {
    /// The grid to follow, if Quantise is on.
    fn quantise(&self, deck: DeckId) -> Option<Grid> {
        self.decks[deck as usize].grid().filter(|_| self.quantise)
    }

    /// Where the deck is or, with Quantise, the closest multiple of some beats.
    fn point_here(&self, deck: DeckId, beats: f64) -> f64 {
        self.point_near(deck, self.decks[deck as usize].position, beats)
    }

    fn point_near(&self, deck: DeckId, position: f64, beats: f64) -> f64 {
        self.quantise(deck).map_or(position, |grid| {
            let point = grid.nearest(position, beats);
            if point < 0.0 {
                point + grid.beat() * beats
            } else {
                point
            }
        })
    }

    /// Goes to a point of the track. With Quantise and the music playing, by a whole number
    /// of beats: nobody hears the beat move.
    fn jump(&mut self, deck: DeckId, target: f64) {
        let state = &self.decks[deck as usize];
        let Some(grid) = self.quantise(deck).filter(|_| state.playing) else {
            return self.seek(deck, target);
        };
        let position = state.position;
        let mut distance = grid.nearest(target, 1.0) - grid.nearest(position, 1.0);
        if position + distance < 0.0 {
            distance += grid.beat();
        } else if position + distance >= state.duration() {
            distance -= grid.beat();
        }
        self.leave_loop(deck);
        self.decks[deck as usize].jump_to(position + distance);
        self.send(Command::Move(deck, distance));
    }

    /// Jumps to a hot cue. A paused deck plays from there as long as the pad is held.
    fn hot_cue(&mut self, deck: DeckId, slot: usize, target: f64) {
        let state = &mut self.decks[deck as usize];
        if state.playing && state.preview.is_none() {
            return self.jump(deck, target);
        }
        state.cue_point = target;
        self.seek(deck, target);
        if self.can_play(deck) {
            self.decks[deck as usize].preview = Some(Held::Pad(slot));
            self.set_playing(deck, true);
        }
    }

    /// A pad was pressed or released.
    pub(super) fn pad(&mut self, deck: DeckId, slot: usize, pressed: bool, shift: bool) {
        if slot >= SLOTS {
            return;
        }
        let state = &mut self.decks[deck as usize];
        state.pressed_pads[slot] = pressed;
        if !pressed {
            // Shift, or the mode, may have changed meanwhile.
            if state.roll_pad == Some(slot) {
                self.leave_roll(deck);
            }
            self.end_preview(deck, Held::Pad(slot));
            let stop = self.sampler.release(slot, Hand::Pads(deck));
            self.send_all(stop);
            return;
        }
        if state.pad_mode == Mode::Sampler {
            let command = if shift {
                self.sampler.stop(slot)
            } else if self.output.is_some() {
                self.sampler.press(slot, Hand::Pads(deck))
            } else {
                None
            };
            self.send_all(command);
            return;
        }
        if state.track.is_none() {
            return;
        }
        match (state.pad_mode, shift) {
            (Mode::HotCue | Mode::SavedLoops, true) => {
                let kind = state.pad_mode.kind();
                let place = kind.map(|kind| state.points.slot(kind, slot));
                if place.and_then(Option::take).is_some() {
                    self.save_points(deck);
                }
            }
            (Mode::HotCue, false) => match state.points.get(Kind::HotCue, slot) {
                Some(cue) => {
                    let target = cue.start;
                    self.hot_cue(deck, slot, target);
                }
                None => {
                    let start = self.point_here(deck, 1.0);
                    self.set_point(deck, Kind::HotCue, slot, start, None);
                }
            },
            (Mode::SavedLoops, false) => self.saved_loop(deck, slot),
            (Mode::AutoLoop, false) => self.automatic_loop(deck, LENGTHS[slot]),
            (Mode::AutoLoop, true) | (Mode::Roll, _) => self.roll(deck, slot),
            (Mode::BeatJump, _) => self.beat_jump(deck, JUMPS[slot]),
            // The first is done above, because it does not need a track, the second by the console.
            (Mode::Sampler | Mode::FaderCuts, _) => {}
        }
    }

    fn set_point(&mut self, deck: DeckId, kind: Kind, slot: usize, start: f64, end: Option<f64>) {
        *self.decks[deck as usize].points.slot(kind, slot) = Some(Point {
            start,
            end,
            name: String::new(),
            colour: COLOURS[slot].1,
        });
        self.save_points(deck);
    }

    pub(super) fn save_points(&mut self, deck: DeckId) {
        let state = &self.decks[deck as usize];
        let Some(track) = &state.track else {
            return;
        };
        let (path, points) = (track.path.clone(), state.points.clone());
        let saved = self.database.save_points(&path, &points);
        // The same track may be on more than one deck.
        for other in &mut self.decks {
            if other.track.as_ref().is_some_and(|track| track.path == path) {
                other.points = points.clone();
            }
        }
        if let Err(error) = saved {
            self.fail(format!("{error:#}"));
        }
    }

    /// The cues and loops of the track just loaded: ours, or the first time those of Serato.
    pub(super) fn find_points(&mut self, deck: DeckId) {
        let state = &mut self.decks[deck as usize];
        let Some(track) = &state.track else {
            return;
        };
        match self.database.points(&track.path) {
            Ok(Some(points)) => state.points = points,
            Ok(None) => {
                state.points = track.serato.clone();
                self.save_points(deck);
            }
            Err(error) => {
                state.points = track.serato.clone();
                self.fail(format!("{error:#}"));
            }
        }
    }

    pub(super) fn take_points_of_serato(&mut self, deck: DeckId) {
        let state = &mut self.decks[deck as usize];
        if let Some(track) = &state.track {
            state.points = track.serato.clone();
            self.save_points(deck);
        }
    }

    fn start_loop(&mut self, deck: DeckId, active: ActiveLoop) {
        let state = &mut self.decks[deck as usize];
        // The end of the track is the end of the loop too.
        let end = active.end.min(state.duration());
        if end - active.start < SHORTEST {
            return;
        }
        state.looping = Some(ActiveLoop { end, ..active });
        self.send(Command::SetLoop(deck, active.start, end));
    }

    pub(super) fn leave_loop(&mut self, deck: DeckId) {
        let state = &mut self.decks[deck as usize];
        state.roll_pad = None;
        if state.looping.take().is_some() {
            self.send(Command::LeaveLoop(deck));
        }
    }

    fn leave_roll(&mut self, deck: DeckId) {
        let state = &mut self.decks[deck as usize];
        state.roll_pad = None;
        if state.looping.take().is_some() {
            self.send(Command::LeaveRoll(deck));
        }
    }

    /// The loop button was pressed.
    pub(super) fn toggle_loop(&mut self, deck: DeckId) {
        if self.decks[deck as usize].looping.is_some() {
            self.leave_loop(deck);
        } else {
            self.automatic_loop(deck, USUAL_LENGTH);
        }
    }

    fn automatic_loop(&mut self, deck: DeckId, beats: f64) {
        let looping = self.decks[deck as usize].looping;
        if looping.is_some_and(|active| active.beats == Some(beats) && !active.roll) {
            self.leave_loop(deck);
        } else {
            self.loop_beats(deck, beats, false);
        }
    }

    /// Repeats some beats from here or, if a loop is playing, from its beginning.
    fn loop_beats(&mut self, deck: DeckId, beats: f64, roll: bool) {
        let state = &self.decks[deck as usize];
        let Some(grid) = state.grid() else {
            return;
        };
        let start = match state.looping {
            Some(active) => active.start,
            // Short loops can begin between two beats.
            None => self.point_here(deck, beats.min(1.0)),
        };
        let active = ActiveLoop {
            start,
            end: start + beats * grid.beat(),
            beats: Some(beats),
            saved: None,
            roll,
        };
        self.start_loop(deck, active);
    }

    fn roll(&mut self, deck: DeckId, slot: usize) {
        if self.decks[deck as usize].grid().is_none() {
            return;
        }
        // A loop that was already playing is not part of the roll.
        if self.decks[deck as usize].roll_pad.is_none() {
            self.leave_loop(deck);
        }
        self.loop_beats(deck, LENGTHS[slot], true);
        self.decks[deck as usize].roll_pad = Some(slot);
    }

    /// Makes the loop longer or shorter, from the same beginning.
    pub(super) fn scale_loop(&mut self, deck: DeckId, times: f64) {
        let state = &self.decks[deck as usize];
        let Some(active) = state.looping else {
            return;
        };
        let end = active.start + (active.end - active.start) * times;
        if end > state.duration() {
            return;
        }
        let beats = active.beats.map(|beats| beats * times);
        self.start_loop(
            deck,
            ActiveLoop {
                end,
                beats,
                saved: None,
                ..active
            },
        );
    }

    pub(super) fn loop_in(&mut self, deck: DeckId) {
        if self.decks[deck as usize].track.is_some() {
            self.decks[deck as usize].loop_in = Some(self.point_here(deck, 1.0));
        }
    }

    pub(super) fn loop_out(&mut self, deck: DeckId) {
        let Some(start) = self.decks[deck as usize].loop_in else {
            return;
        };
        // The beats may have been found after In: both ends follow them, or neither.
        let start = self.point_near(deck, start, 1.0);
        let end = self.point_here(deck, 1.0);
        // Too close to the beginning, it waits for a better one.
        if end - start < SHORTEST {
            return;
        }
        let state = &mut self.decks[deck as usize];
        state.loop_in = None;
        state.roll_pad = None;
        let active = ActiveLoop {
            start,
            end,
            beats: None,
            saved: None,
            roll: false,
        };
        self.start_loop(deck, active);
    }

    /// Saves the loop that is playing in an empty place, or starts the one that is there.
    fn saved_loop(&mut self, deck: DeckId, slot: usize) {
        let state = &mut self.decks[deck as usize];
        let saved = state.points.get(Kind::Loop, slot);
        match (saved, state.looping) {
            (Some(_), Some(active)) if active.saved == Some(slot) => self.leave_loop(deck),
            (Some(saved), _) => {
                let start = saved.start;
                let end = saved.end.unwrap_or(start);
                self.leave_loop(deck);
                self.jump(deck, start);
                let active = ActiveLoop {
                    start,
                    end,
                    beats: None,
                    saved: Some(slot),
                    roll: false,
                };
                self.start_loop(deck, active);
            }
            (None, Some(active)) if !active.roll => {
                state.looping = Some(ActiveLoop {
                    saved: Some(slot),
                    ..active
                });
                self.set_point(deck, Kind::Loop, slot, active.start, Some(active.end));
            }
            _ => {}
        }
    }

    /// Moves the track, with its loop, unless it does not reach that far.
    fn beat_jump(&mut self, deck: DeckId, beats: f64) {
        let state = &mut self.decks[deck as usize];
        let Some(grid) = state.grid() else {
            return;
        };
        let distance = beats * grid.beat();
        let target = state.position + distance;
        if !(0.0..state.duration()).contains(&target) {
            return;
        }
        if let Some(active) = &mut state.looping {
            active.start += distance;
            active.end += distance;
            active.saved = None;
        }
        state.jump_to(target);
        self.send(Command::Move(deck, distance));
    }

    /// A button that chooses what the pads do was pressed, or released.
    pub(super) fn pad_mode(&mut self, deck: DeckId, mode: Option<Mode>) {
        let state = &mut self.decks[deck as usize];
        if let Some(mode) = mode {
            state.pad_mode = mode;
        }
        state.mode_held = mode.map(|mode| (mode, self.time));
    }

    /// Holding Auto Loop leads to the saved loops.
    pub(super) fn update_held_modes(&mut self) {
        for state in &mut self.decks {
            if let Some((Mode::AutoLoop, since)) = state.mode_held
                && self.time - since >= LONG_PRESS
            {
                state.pad_mode = Mode::SavedLoops;
                state.mode_held = None;
            }
        }
    }
}
