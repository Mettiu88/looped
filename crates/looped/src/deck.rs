//! What the window knows about a deck.

use std::path::PathBuf;
use std::sync::Arc;

use looped_engine::{Command, DeckId, Track};

use crate::beats::{Found, Grid, Search, Taps, TrackBeats};
use crate::channel::Channel;
use crate::jog::Jog;
use crate::key::{Key, TrackKey};
use crate::loader::{LONGEST_TRACK, LoadedTrack, Loading};
use crate::pads::{ActiveLoop, Mode};
use crate::pickup::{self, Pickup};
use crate::points::{Points, SLOTS};
use crate::settings::{DeckSettings, Place};
use crate::tempo::Tempo;
use crate::waveform_view::Marks;

/// Beyond this distance, in seconds, the drawn position goes straight to the real one.
const MAX_ERROR: f64 = 0.05;
/// Without a grid the effects count at 120 BPM, in seconds.
const DEFAULT_BEAT: f64 = 0.5;

/// What makes a paused deck play as long as it is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    Cue,
    /// The pad of a hot cue.
    Pad(usize),
}

pub struct Deck {
    pub track: Option<LoadedTrack>,
    pub playing: bool,
    /// When it was last started: the highest number is the latest.
    pub started: u64,
    /// How long the audience has heard this track, in seconds.
    pub heard: f64,
    /// Whether that was enough to count as played.
    pub is_counted: bool,
    pub volume: f32,
    /// The volume fader of the console.
    pub volume_pickup: Pickup,
    pub tempo: Tempo,
    /// The pitch stays the same at every tempo.
    pub key_lock: bool,
    /// Of the track. None while they are being looked for.
    pub beats: Option<TrackBeats>,
    /// The same.
    pub key: Option<TrackKey>,
    pub taps: Taps,
    search: Option<Search>,
    /// Hot cues and saved loops of the track.
    pub points: Points,
    /// The user is being asked whether to replace them with those of Serato.
    pub asking_for_serato: bool,
    /// The corrections of the grid are in sight.
    pub shows_grid: bool,
    pub looping: Option<ActiveLoop>,
    /// Where In was pressed, until Out is.
    pub loop_in: Option<f64>,
    /// The pad that is holding a roll, and the one held in the window.
    pub roll_pad: Option<usize>,
    pub window_pad: Option<usize>,
    /// The pads that are being pressed.
    pub pressed_pads: [bool; SLOTS],
    pub pad_mode: Mode,
    /// The mode button held on the console, and since when.
    pub mode_held: Option<(Mode, f64)>,
    pub channel: Channel,
    /// In seconds.
    pub position: f64,
    /// The position as drawn: the real one advances in steps, one for each audio block.
    smooth_position: f64,
    /// Where Cue goes back to, in seconds.
    pub cue_point: f64,
    /// How far the wheel turned with Shift still has to move the track, in seconds.
    pub travelling: f64,
    /// What is being held to hear the track from a point. On release it goes back there.
    pub preview: Option<Held>,
    /// The wheel in the window.
    pub jog: Jog,
    /// Whether Cue is held in the window.
    pub cue_button: bool,
    /// The speed the engine was last told.
    pub sent_speed: f64,
    /// Whether the deck is sent into the effects.
    pub in_effects: bool,
    /// The time between beats the engine was last told, in seconds.
    pub sent_beat: f64,
    /// Where the user is holding the track.
    pub scrub: Option<f64>,
    /// Why the last file was not loaded.
    pub message: Option<String>,
    loading: Option<Loading>,
    /// Where the track being loaded was, if it is found again from the last time.
    returning: Option<Place>,
}

impl Default for Deck {
    fn default() -> Self {
        Self {
            track: None,
            playing: false,
            started: 0,
            heard: 0.0,
            is_counted: false,
            volume: 1.0,
            volume_pickup: Pickup::default(),
            tempo: Tempo::default(),
            key_lock: false,
            beats: None,
            key: None,
            taps: Taps::default(),
            search: None,
            points: Points::default(),
            asking_for_serato: false,
            shows_grid: false,
            looping: None,
            loop_in: None,
            roll_pad: None,
            window_pad: None,
            jog: Jog::default(),
            pressed_pads: [false; SLOTS],
            pad_mode: Mode::default(),
            mode_held: None,
            channel: Channel::default(),
            position: 0.0,
            smooth_position: 0.0,
            cue_point: 0.0,
            travelling: 0.0,
            preview: None,
            cue_button: false,
            sent_speed: 1.0,
            in_effects: false,
            sent_beat: DEFAULT_BEAT,
            scrub: None,
            message: None,
            loading: None,
            returning: None,
        }
    }
}

impl Deck {
    /// Starts loading a file, in place of the one being loaded, if any.
    /// Meanwhile the deck goes on with the track it has.
    pub fn load(&mut self, path: PathBuf) {
        self.message = None;
        self.returning = None;
        self.loading = Some(Loading::start(path, LONGEST_TRACK));
    }

    /// Goes back to how it was, paused.
    pub fn restore(&mut self, settings: DeckSettings) {
        self.key_lock = settings.key_lock;
        self.pad_mode = settings.pad_mode;
        self.tempo.set_range(settings.range);
        if let Some(place) = settings.track {
            self.load((&place.path).into());
            self.returning = Some(place);
        }
    }

    /// To be found again as it is now.
    pub fn settings(&self) -> DeckSettings {
        let now = self.track.as_ref().map(|track| Place {
            path: track.path.to_string_lossy().into_owned(),
            // What is held to be heard goes back there.
            position: match self.preview {
                Some(_) => self.cue_point,
                None => self.position,
            },
            cue_point: self.cue_point,
        });
        DeckSettings {
            // One that is still coming back is not lost if the program is closed meanwhile.
            track: self.returning.clone().or(now),
            key_lock: self.key_lock,
            range: self.tempo.range(),
            pad_mode: self.pad_mode,
        }
    }

    /// The new track, once it is ready.
    pub fn take_loaded(&mut self) -> Option<Arc<Track>> {
        let result = self.loading.as_ref()?.result()?;
        let name = self.loading.take()?.name.clone();
        let returning = self.returning.take();
        match result {
            Ok(track) => {
                let audio = track.audio.clone();
                self.track = Some(track);
                let place = |place: f64| place.max(0.0).min(audio.seconds());
                let (position, cue_point) = returning.map_or((0.0, 0.0), |was| {
                    (place(was.position), place(was.cue_point))
                });
                self.cue_point = cue_point;
                self.beats = None;
                self.key = None;
                self.heard = 0.0;
                self.is_counted = false;
                self.taps = Taps::default();
                self.search = None;
                self.points = Points::default();
                self.asking_for_serato = false;
                self.looping = None;
                self.loop_in = None;
                self.roll_pad = None;
                // It was for the other track.
                self.tempo.leave_sync();
                self.jump_to(position);
                Some(audio)
            }
            Err(error) => {
                tracing::warn!("cannot load {name}: {error:#}");
                self.message = Some(format!("Cannot load {name}: {error:#}"));
                None
            }
        }
    }

    /// Faders and knobs of the console pass here from another deck.
    pub fn take_controls(&mut self, previous: &mut Self) {
        let volume = f64::from(self.volume);
        self.volume_pickup
            .take_from(&mut previous.volume_pickup, volume, pickup::CLOSE);
        self.channel.take_knobs(&mut previous.channel);
        self.tempo.take_fader(&mut previous.tempo);
    }

    /// The console is gone.
    pub fn forget_controls(&mut self) {
        self.volume_pickup.forget();
        self.channel.forget_knobs();
        self.tempo.forget_fader();
    }

    pub fn grid(&self) -> Option<Grid> {
        self.beats?.grid()
    }

    /// The BPM being heard, with the tempo applied.
    pub fn bpm(&self) -> Option<f64> {
        self.grid().map(|grid| grid.bpm * self.tempo.speed())
    }

    /// The same, for a track without a regular beat.
    pub fn rough_bpm(&self) -> Option<f64> {
        let bpm = self.beats.filter(|beats| beats.grid().is_none())?;
        Some(bpm.rough_bpm? * self.tempo.speed())
    }

    /// Time between the beats, as they are heard, in seconds.
    pub fn beat(&self) -> f64 {
        self.bpm().map_or(DEFAULT_BEAT, |bpm| 60.0 / bpm)
    }

    /// The key being heard: without key lock it follows the tempo.
    pub fn heard_key(&self) -> Option<Key> {
        let key = self.key?.key()?;
        Some(if self.key_lock {
            key
        } else {
            key.at_speed(self.tempo.speed())
        })
    }

    /// Looks for the beats and the key of the track.
    pub fn analyse(&mut self) {
        let track = self.track.as_ref();
        self.search = track.map(|track| Search::start(track.audio.clone()));
    }

    /// What was found, once it has been looked for.
    pub fn take_found(&mut self) -> Option<Found> {
        let found = self.search.as_ref()?.result()?;
        self.search = None;
        Some(found)
    }

    pub fn is_searching(&self) -> bool {
        self.search.is_some()
    }

    pub fn loading_name(&self) -> Option<&str> {
        self.loading.as_ref().map(|loading| loading.name.as_str())
    }

    pub fn is_loading(&self) -> bool {
        self.loading.is_some()
    }

    /// In seconds. Zero without a track.
    pub fn duration(&self) -> f64 {
        self.track
            .as_ref()
            .map_or(0.0, |track| track.audio.seconds())
    }

    pub fn shown_position(&self) -> f64 {
        self.scrub.unwrap_or(self.smooth_position)
    }

    /// What the waveforms show, besides the sound.
    pub fn marks(&self, position: f64) -> Marks<'_> {
        Marks {
            position,
            cue_point: self.cue_point,
            points: &self.points,
            looping: self.looping.map(|active| (active.start, active.end)),
            loop_in: self.loop_in,
        }
    }

    pub fn jump_to(&mut self, position: f64) {
        self.position = position;
        self.smooth_position = position;
    }

    /// Follows the engine. `position` is None if it is not known yet, `elapsed` the seconds
    /// since the previous call. Under a hand nobody knows where the track is going.
    pub fn follow(&mut self, position: Option<f64>, scratching: bool, elapsed: f64) {
        self.position = position.unwrap_or(self.position);
        // Advance with the clock, gently pulled towards the real position.
        let expected = self.smooth_position + elapsed * self.tempo.current_speed();
        let error = self.position - expected;
        self.smooth_position = if self.playing && !scratching && error.abs() < MAX_ERROR {
            (expected + error * 0.1).min(self.duration())
        } else {
            self.position
        };
    }

    /// Paused where Cue goes back to, or playing from there while Cue or a hot cue is held.
    pub fn is_at_cue_point(&self) -> bool {
        let at_point = !self.playing && (self.position - self.cue_point).abs() < 0.001;
        self.track.is_some() && (self.preview.is_some() || at_point)
    }

    pub fn is_at_end(&self) -> bool {
        self.position >= self.duration()
    }

    /// Commands that bring an empty deck to this state.
    pub fn commands(&self, deck: DeckId) -> Vec<Command> {
        let mut commands = vec![
            Command::SetVolume(deck, self.volume),
            Command::SetSpeed(deck, self.tempo.current_speed() as f32),
            Command::SetKeyLock(deck, self.key_lock),
            Command::SetEffectSend(deck, self.in_effects),
            Command::SetBeat(deck, self.sent_beat as f32),
        ];
        commands.extend(self.channel.commands(deck));
        if let Some(track) = &self.track {
            commands.push(Command::Load(deck, track.audio.clone()));
            commands.push(Command::Seek(deck, self.position));
            if let Some(active) = self.looping {
                commands.push(Command::SetLoop(deck, active.start, active.end));
            }
            commands.push(Command::SetPlaying(deck, self.playing));
        }
        commands
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::waveform::Waveform;

    /// A deck playing a track of ten seconds.
    fn playing() -> Deck {
        Deck {
            track: Some(LoadedTrack {
                path: PathBuf::new(),
                audio: Arc::new(Track::new(vec![[0.0; 2]; 10_000], 1_000)),
                waveform: Waveform::new(&[], 1_000),
                correction: 0.0,
                title: String::new(),
                artist: None,
                serato: Default::default(),
            }),
            playing: true,
            ..Default::default()
        }
    }

    #[test]
    fn the_drawn_position_is_smooth_and_close_to_the_real_one() {
        for speed in [0.5, 1.0, 1.5] {
            let mut deck = playing();
            deck.tempo = Tempo::at(speed);
            let redraw = 1.0 / 60.0;
            let mut previous = 0.0;
            for index in 1..300 {
                let time = f64::from(index) * redraw;
                // The real position is that of the last audio block, of 10 ms.
                let real = (time * 100.0).floor() / 100.0 * speed;
                deck.follow(Some(real), false, redraw);
                let step = deck.shown_position() - previous;
                previous = deck.shown_position();
                let error = previous - time * speed;
                assert!(error.abs() < 0.012 * speed, "{error} at {time}, {speed}");
                if index > 60 {
                    let uneven = step - redraw * speed;
                    assert!(uneven.abs() < 0.0015 * speed, "step of {step}, {speed}");
                    // Halfway along the audio block, on average.
                    assert!(error.abs() < 0.008 * speed, "{error} at {time}, {speed}");
                }
            }
        }
    }

    #[test]
    fn jumps_and_pauses_are_followed_at_once() {
        let mut deck = playing();
        deck.follow(Some(5.0), false, 0.016);
        assert_eq!(deck.shown_position(), 5.0);
        deck.follow(Some(5.02), false, 0.016);
        deck.playing = false;
        deck.follow(Some(5.03), false, 0.016);
        assert_eq!(deck.shown_position(), 5.03);
    }

    #[test]
    fn the_drawn_position_does_not_go_past_the_end() {
        let mut deck = playing();
        deck.follow(Some(9.99), false, 0.016);
        deck.follow(Some(9.99), false, 0.03);
        assert!(deck.shown_position() <= 10.0);
    }
}
