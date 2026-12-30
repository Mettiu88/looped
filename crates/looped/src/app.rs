//! Main window.

mod connections;
mod cues;
mod keys;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui;
use looped_engine::{Beats, Command, DECKS, DeckId, crossfader_gains};

use crate::audio::{self, Backend, Device, Output};
use crate::beats::{self, Batch, Change, Found, TrackBeats};
use crate::console::hands::{self, Hands, Use, Wheels};
use crate::console::{Arrow, Console, DeckLights, Event, Midi, Model, Screen};
use crate::database::Database;
use crate::deck::{Deck, Held};
use crate::desktop::Desktop;
use crate::effects::{self, Effects};
use crate::fader::{self, Colours, Fader};
use crate::icons::Icon;
use crate::jog::{self, Grip};
use crate::key::{self, Key, TrackKey};
use crate::keyboard::{Action, Keyboard};
use crate::knob::{self, Knob};
use crate::library::{Around, Dragged, Library, Places, Playing, Record, Request};
use crate::meter::{Meter, Way};
use crate::pickup;
use crate::points::SLOTS;
use crate::preferences::{self, Preferences};
use crate::prelisten::Prelisten;
use crate::recorder::{Disk, Recorder};
use crate::sampler::{self, Sampler};
use crate::settings::{Card, Settings};
use crate::style::{self, Button, DIM, GREEN, INK, RED, YELLOW};
use crate::tempo;
use crate::updates::{State, Updater, Updates};
use crate::waveform::Wave;
use crate::waveform_view::{self, Zoom};

use connections::Connections;

pub const WINDOW_SIZE: [f32; 2] = [1160.0, 1080.0];
pub const MIN_WINDOW_SIZE: [f32; 2] = [1160.0, 640.0];
/// Of the bar at the top, without its messages.
const BAR_HEIGHT: f32 = 36.0;
/// Of title, times, whole track and pads.
const HEADING_HEIGHT: f32 = 172.0;
/// Height of decks and mixer. The library takes the rest of the window.
const DECKS_HEIGHT: f32 = 340.0;
/// Below this height decks and mixer are lower. See `docs/features/low-windows.md`.
const LOW_WINDOW: f32 = 940.0;
const LOW_HEADING_HEIGHT: f32 = 136.0;
const LOW_DECKS_HEIGHT: f32 = 236.0;
/// The library has room for five tracks before the waveforms get higher.
const LOW_LIBRARY_HEIGHT: f32 = 190.0;
const LOW_WAVEFORMS_HEIGHT: f32 = 94.0;
/// With messages above them, not lower than this.
const LOWEST_WAVEFORMS_HEIGHT: f32 = 64.0;
const LOW_VOLUME_WIDTH: f32 = 64.0;
/// Of title bar and taskbar of Windows.
const SCREEN_BORDERS: f32 = 80.0;
/// Space in the mixer for the knobs of a deck.
const CHANNEL_WIDTH: f32 = knob::WIDTH;
/// And for its volume, with the level beside it.
const VOLUME_WIDTH: f32 = 80.0;
const METER_WIDTH: f32 = 12.0;
/// How far the crossfader and the master go from one end to the other.
const CROSSFADER_LENGTH: f32 = 200.0;
const MASTER_LENGTH: f32 = 90.0;
/// Of all the scrolling waveforms together.
const WAVEFORMS_HEIGHT: f32 = 164.0;
/// In a low window with the sampler open they leave some room for the library, but they never
/// get lower than this.
const MIN_WAVEFORMS_HEIGHT: f32 = 110.0;
const MIN_LIBRARY_HEIGHT: f32 = 118.0;
/// Of what is at the right of the bar: from the master to the preferences.
const SWITCHES_WIDTH: f32 = 628.0;
/// From the top: those of a side are close to each other.
const WAVEFORMS: [DeckId; DECKS] = [DeckId::A, DeckId::C, DeckId::B, DeckId::D];
/// How long the limiter is shown after it has worked, in seconds.
const LIMITING_SECONDS: f32 = 0.5;
/// How often to check whether the console is there, in seconds.
const CONSOLE_CHECK_SECONDS: f64 = 1.0;
/// How often to save what has changed, in seconds.
const SAVE_EVERY: f64 = 2.0;
/// Where eframe keeps the place of the window.
const WINDOW_KEY: &str = "window";
/// How far a step of the edge of the wheel moves a playing track, in seconds.
const PUSH_STEP: f64 = 0.0001;
/// The same for a wheel turned with Shift, playing or not: 30 seconds for each turn.
const TRAVEL_STEP: f64 = 0.03;
const DECK_WIDTH: f32 = 216.0;
/// Below a jog wheel, and the space between them.
const JOG_BUTTON: egui::Vec2 = egui::vec2(84.0, 26.0);
const JOG_SPACE: f32 = 6.0;
/// Around the parts of the mixer when there are wheels, at least and at most.
const JOG_GAPS: (f32, f32) = (9.0, 16.0);
const LOW_JOG_GAP: f32 = 8.0;
/// Of the buttons of a deck, beside its tempo.
const TRANSPORT_WIDTH: f32 = 120.0;
/// Below this level, from 0 to 1, the audience does not notice a deck.
const AUDIBLE: f32 = 0.1;
/// Closer than this, two tempos are the same, in BPM.
const SAME_BPM: f64 = 0.05;

/// Where the parts of a deck begin, and how high they are.
struct Rows {
    choice: (f32, f32),
    play: (f32, f32),
    sync: (f32, f32),
    bend: (f32, f32),
    tempo: (f32, f32),
    range: (f32, f32),
}

const ROWS: Rows = Rows {
    choice: (26.0, 28.0),
    play: (64.0, 152.0),
    sync: (226.0, 28.0),
    bend: (260.0, 26.0),
    tempo: (26.0, 260.0),
    range: (294.0, 24.0),
};

const LOW_ROWS: Rows = Rows {
    choice: (22.0, 26.0),
    play: (54.0, 68.0),
    sync: (128.0, 28.0),
    bend: (162.0, 26.0),
    tempo: (22.0, 168.0),
    range: (200.0, 24.0),
};

pub struct App {
    /// The library is in the place of decks and mixer.
    large_library: bool,
    /// The window was compared with the screen, once.
    fits_screen: bool,
    backend: Box<dyn Backend>,
    desktop: Box<dyn Desktop>,
    midi: Box<dyn Midi>,
    context: egui::Context,
    console: Option<Console>,
    hands: Arc<Hands>,
    wheels: Wheels,
    keyboard: Keyboard,
    /// Why the console does not work, if it is there.
    console_error: Option<String>,
    /// Seconds since the last check of the console.
    console_checked: f64,
    /// Time of the window and of the computer at the last call of `logic`.
    last_update: (f64, Instant),
    /// Seconds between the last two.
    elapsed: f64,
    connections: Connections,
    output: Option<Output>,
    /// Below the output, to be dropped after it: closing the output ends a recording.
    recorder: Recorder,
    decks: [Deck; DECKS],
    /// Whether the mouse holds their large waveforms.
    waveform_held: [bool; DECKS],
    /// The deck that the controls of each side are for, in the window and on the console.
    chosen: [DeckId; 2],
    crossfader: f32,
    /// Where it was before the console began to move it by itself.
    before_cut: Option<f32>,
    master: f32,
    /// From 0, only the decks chosen with Cue, to 1, only the mix.
    cue_mix: f32,
    headphones: f32,
    zoom: Zoom,
    /// Whether cues, loops and jumps keep to the beats.
    quantise: bool,
    /// Whether tracks are brought to the same loudness.
    auto_gain: bool,
    /// How many times a deck was started.
    starts: u64,
    /// Whether the console shows the remaining time, instead of the elapsed one.
    shows_remaining: bool,
    library: Library,
    database: Database,
    /// The analysis of many tracks, if it is going on.
    analysis: Option<Batch>,
    /// Seconds since the program started.
    time: f64,
    sampler: Sampler,
    prelisten: Prelisten,
    effects: Effects,
    /// Whether the panel of the sampler is open.
    shows_sampler: bool,
    preferences: Preferences,
    updater: Updater,
    /// The preferences were opened since a new version was found.
    knows_of_update: bool,
    /// Their window is open, over everything else.
    shows_preferences: bool,
    /// What is open in it.
    preferences_view: preferences::View,
    /// The dialog to choose a folder is open, for the library.
    picking: Option<Receiver<Option<PathBuf>>>,
    /// The same, for the recordings.
    picking_recordings: Option<Receiver<Option<PathBuf>>>,
    /// The dialog to choose a file is open, for a slot of the sampler.
    picking_sample: Option<(usize, Receiver<Option<PathBuf>>)>,
    deck_meters: [Meter; DECKS],
    master_meter: Meter,
    /// Seconds for which it is still to be shown that the limiter works.
    limiting: f32,
    error: Option<String>,
    /// The settings as they were last saved, and seconds since then.
    saved: (Option<Settings>, f64),
    /// The last place of the window when it was not minimised, as eframe writes it.
    window: Option<String>,
}

impl App {
    pub fn new(
        context: &egui::Context,
        backend: Box<dyn Backend>,
        desktop: Box<dyn Desktop>,
        midi: Box<dyn Midi>,
        disk: Arc<dyn Disk>,
        updates: Arc<dyn Updates>,
        places: Places,
    ) -> Self {
        style::apply(context);
        let (database, database_error) = match Database::open(&places.data) {
            Ok(database) => (database, None),
            Err(error) => (
                Database::in_memory().expect("a database in memory needs nothing"),
                Some(format!("Nothing will be saved: {error:#}")),
            ),
        };
        let analysed = database.all_known().unwrap_or_default();
        let mut sampler = Sampler::new(database.samples().unwrap_or_else(|error| {
            tracing::warn!("cannot read the sampler: {error:#}");
            Default::default()
        }));
        let (settings, settings_error) = match database.settings() {
            Ok(settings) => (settings.unwrap_or_default(), None),
            Err(error) => (
                Settings::default(),
                Some(format!(
                    "The settings cannot be read, so they are the usual ones: {error:#}"
                )),
            ),
        };
        sampler.set_volume(settings.sampler_volume);
        if !settings.has_sounds && sampler.is_empty() {
            sampler.fill();
        }
        let (lists, lists_error) = match database.lists() {
            Ok(lists) => (lists, None),
            Err(error) => (
                Default::default(),
                Some(format!("The playlists cannot be read: {error:#}")),
            ),
        };
        let waves = database.waves().unwrap_or_else(|error| {
            // Analyse makes them again.
            tracing::warn!("{error:#}");
            Default::default()
        });
        let mut library = Library::new(places, analysed, waves, lists);
        library.follow_preferences(&settings.preferences);
        library.check_night(desktop.now().seconds);
        library.set_view(&settings.source, settings.order);
        library.columns = settings.columns.clone();
        library.shows_panel = settings.shows_panel;
        let second = |side: usize| settings.second[side];
        let mut app = Self {
            backend,
            desktop,
            midi,
            context: context.clone(),
            console: None,
            hands: Arc::default(),
            wheels: Wheels::default(),
            keyboard: Keyboard::default(),
            console_error: None,
            console_checked: 0.0,
            last_update: (0.0, Instant::now()),
            elapsed: 0.0,
            connections: Connections::new(settings.card.clone()),
            output: None,
            recorder: Recorder::new(disk),
            decks: Default::default(),
            waveform_held: Default::default(),
            chosen: [
                if second(0) { DeckId::C } else { DeckId::A },
                if second(1) { DeckId::D } else { DeckId::B },
            ],
            crossfader: 0.0,
            before_cut: None,
            master: settings.master,
            cue_mix: settings.cue_mix,
            headphones: settings.headphones,
            zoom: Zoom::at(settings.zoom),
            quantise: settings.quantise,
            auto_gain: settings.auto_gain,
            starts: 0,
            shows_remaining: settings.shows_remaining,
            library,
            database,
            analysis: None,
            time: 0.0,
            sampler,
            prelisten: Prelisten::default(),
            effects: Effects::new(settings.effects),
            shows_sampler: settings.shows_sampler,
            preferences: settings.preferences,
            updater: Updater::new(updates),
            knows_of_update: false,
            shows_preferences: false,
            large_library: false,
            fits_screen: false,
            preferences_view: preferences::View::default(),
            picking: None,
            picking_recordings: None,
            picking_sample: None,
            deck_meters: ["Level A", "Level B", "Level C", "Level D"].map(Meter::new),
            master_meter: Meter::new("Mix level"),
            limiting: 0.0,
            error: None,
            saved: (None, 0.0),
            window: None,
        };
        for (deck, settings) in app.decks.iter_mut().zip(settings.decks) {
            deck.restore(settings);
        }
        app.recorder.chosen = app.preferences.recordings.as_ref().map(Into::into);
        if app.preferences.check_updates {
            app.updater.check(true);
        }
        app.refresh_devices();
        if let Some(error) = database_error.or(settings_error).or(lists_error) {
            app.fail(error);
        }
        app
    }

    /// Everything that is found again the next time.
    fn settings(&self) -> Settings {
        let (source, order) = self.library.view();
        Settings {
            card: self.connections.card.clone(),
            decks: self.decks.each_ref().map(Deck::settings),
            second: self
                .chosen
                .map(|deck| matches!(deck, DeckId::C | DeckId::D)),
            master: self.master,
            cue_mix: self.cue_mix,
            headphones: self.headphones,
            effects: self.effects.settings().clone(),
            sampler_volume: self.sampler.volume(),
            shows_sampler: self.shows_sampler,
            has_sounds: true,
            zoom: self.zoom.index(),
            quantise: self.quantise,
            auto_gain: self.auto_gain,
            shows_remaining: self.shows_remaining,
            source,
            order,
            columns: self.library.columns.clone(),
            shows_panel: self.library.shows_panel,
            preferences: self.preferences.clone(),
        }
    }

    /// Something was chosen in the page: from now on it is like that.
    fn follow_preferences(&mut self) {
        let sharp = self.preferences.sharp_crossfader;
        self.send(Command::SetSharpCrossfader(sharp));
        self.recorder.chosen = self.preferences.recordings.as_ref().map(Into::into);
        self.library.follow_preferences(&self.preferences);
        self.library.check_night(self.desktop.now().seconds);
        self.save_settings();
    }

    /// Whether closing now would be noticed.
    fn is_busy(&self) -> bool {
        self.decks.iter().any(|deck| deck.playing)
            || self.sampler.is_playing()
            || self.prelisten.is_on()
            || self.recorder.is_recording()
            || self.recorder.is_saving()
    }

    fn update_version(&mut self) {
        if self.updater.update(self.is_busy()) {
            self.quit();
        }
    }

    /// As if the user had closed the window: everything is saved.
    fn quit(&self) {
        self.context.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn save_settings(&mut self) {
        let settings = Some(self.settings());
        if self.saved.0 != settings {
            let saved = settings
                .iter()
                .try_for_each(|s| self.database.save_settings(s));
            if let Err(error) = saved {
                self.fail(format!("{error:#}"));
            }
            self.saved.0 = settings;
        }
        self.saved.1 = 0.0;
    }

    /// Nobody will release them any more.
    fn release_console_buttons(&mut self) {
        if let Some(position) = self.before_cut.take() {
            self.move_crossfader(position);
        }
        self.wheels = Wheels::default();
        for deck in DeckId::ALL {
            self.release(deck);
            self.decks[deck as usize].forget_controls();
        }
    }

    /// Lets go of everything that is held on a deck.
    fn release(&mut self, deck: DeckId) {
        self.send(Command::Hold(deck, false));
        self.send_into_effects(deck, false);
        for slot in 0..SLOTS {
            self.pad(deck, slot, false, false);
        }
        let state = &mut self.decks[deck as usize];
        state.mode_held = None;
        state.window_pad = None;
        state.cue_button = false;
        state.scrub = None;
        state.jog.lose();
        state.tempo.release();
        if let Some(held) = state.preview {
            self.end_preview(deck, held);
        }
    }

    /// Passes the controls of a side to a deck. The other one goes on as it is.
    fn choose(&mut self, deck: DeckId) {
        let previous = std::mem::replace(&mut self.chosen[deck.side()], deck);
        if previous == deck {
            return;
        }
        self.release(previous);
        self.keyboard.held.retain(|held| held.deck != previous);
        let pair = [deck as usize, previous as usize];
        if let Ok([state, previous]) = self.decks.get_disjoint_mut(pair) {
            state.take_controls(previous);
        }
    }

    /// The deck that SYNC follows: one that is playing, if possible the one in front of this.
    fn leader(&self, deck: DeckId) -> DeckId {
        let opposite = self.chosen[1 - deck.side()];
        let mut candidates = [opposite].into_iter().chain(DeckId::ALL);
        candidates
            .find(|other| *other != deck && self.decks[*other as usize].playing)
            .unwrap_or(opposite)
    }

    /// Does what was asked on the console, and lights it up.
    fn update_console(&mut self, elapsed: f64) {
        self.check_console(elapsed);
        while let Some(event) = self.console.as_mut().and_then(Console::event) {
            self.handle(event);
        }
        self.travel();
        self.update_held_modes();
        let lights = DeckId::ALL.map(|deck| {
            let state = &self.decks[deck as usize];
            DeckLights {
                play: state.playing,
                cue: state.is_at_cue_point(),
                headphones: state.channel.is_cued(),
                looping: state.looping.is_some(),
                scratch: self.hands.can_scratch(deck),
                pad_mode: state.pad_mode,
                pads: std::array::from_fn(|slot| state.is_pad_lit(slot, &self.sampler, self.time)),
                level: self.deck_meters[deck as usize].filled(),
            }
        });
        let screens = DeckId::ALL.map(|deck| self.screen(deck));
        let in_use = self.decks.iter().any(|deck| deck.in_effects);
        let effects = self.effects.lights(in_use, self.time);
        let Some(console) = &mut self.console else {
            return;
        };
        let is_there = console.show(lights, self.chosen, effects).is_ok()
            && console
                .show_screens(screens, self.shows_remaining, elapsed)
                .is_ok();
        if !is_there {
            self.disconnect_console();
        }
    }

    /// What the console shows on the screen of a deck.
    fn screen(&self, deck: DeckId) -> Screen {
        let state = &self.decks[deck as usize];
        let key_lock = state.key_lock;
        if state.track.is_none() {
            return Screen {
                key_lock,
                ..Screen::default()
            };
        }
        let bpm = state.bpm();
        // Not with a rough one: arrows that go off would say that the tempos are the same.
        let other = self.decks[self.leader(deck) as usize].bpm();
        let missing = bpm.zip(other).map(|(bpm, other)| {
            let (_, speed) = beats::closest(bpm, other);
            bpm * (speed - 1.0)
        });
        Screen {
            bpm: bpm.or(state.rough_bpm()).unwrap_or(0.0),
            tempo: state.tempo.speed() - 1.0,
            key_lock,
            position: state.shown_position(),
            duration: state.duration(),
            arrow: match missing {
                Some(missing) if missing > SAME_BPM => Some(Arrow::Faster),
                Some(missing) if missing < -SAME_BPM => Some(Arrow::Slower),
                _ => None,
            },
        }
    }

    fn send_into_effects(&mut self, deck: DeckId, on: bool) {
        self.decks[deck as usize].in_effects = on;
        self.send(Command::SetEffectSend(deck, on));
    }

    fn move_crossfader(&mut self, position: f32) {
        self.crossfader = position;
        self.send(Command::SetCrossfader(position));
    }

    fn handle(&mut self, event: Event) {
        let scratch = |deck| self.hands.can_scratch(deck);
        match self.wheels.take(&event, scratch) {
            Some(Use::Push(deck, steps)) => self.push(deck, steps),
            Some(Use::Travel(deck, steps)) => {
                self.decks[deck as usize].travelling += f64::from(steps) * TRAVEL_STEP;
            }
            // The engine knows already. The console takes the track from the mouse.
            Some(Use::Hold(deck, true)) => self.decks[deck as usize].jog.lose(),
            Some(Use::Hold(..) | Use::Scratch(..)) | None => {}
        }
        match event {
            Event::Play(deck) => {
                let state = &mut self.decks[deck as usize];
                if state.preview.take().is_some() && state.playing {
                    // It is already playing, and now goes on.
                } else if self.can_play(deck) {
                    self.set_playing(deck, !self.decks[deck as usize].playing);
                }
            }
            Event::Sync(deck) => self.sync(deck),
            Event::LeaveSync(deck) => self.decks[deck as usize].tempo.leave_sync(),
            Event::KeyLock(deck) => {
                let state = &mut self.decks[deck as usize];
                state.key_lock = !state.key_lock;
                let command = Command::SetKeyLock(deck, state.key_lock);
                self.send(command);
            }
            Event::Cue(deck, pressed) => self.cue(deck, pressed),
            Event::Loop(deck) => self.toggle_loop(deck),
            Event::HalveLoop(deck) => self.scale_loop(deck, 0.5),
            Event::DoubleLoop(deck) => self.scale_loop(deck, 2.0),
            Event::LoopIn(deck) => self.loop_in(deck),
            Event::LoopOut(deck) => self.loop_out(deck),
            Event::Pad(deck, slot, pressed, shift) => self.pad(deck, slot, pressed, shift),
            Event::PadMode(deck, mode) => self.pad_mode(deck, mode),
            Event::HeadphoneCue(deck) => {
                let command = self.decks[deck as usize].channel.toggle_cue(deck);
                self.send(command);
            }
            Event::Bend(deck, bend) => self.decks[deck as usize].tempo.bend(bend),
            Event::Choose(deck) => self.choose(deck),
            // Done above.
            Event::Shift(..) | Event::Touch(..) | Event::Jog(..) => {}
            Event::ScratchMode(deck) => {
                self.hands.set_scratch(deck, !self.hands.can_scratch(deck));
            }
            Event::Tempo(deck, position) => {
                self.decks[deck as usize].tempo.move_fader(position);
            }
            Event::Knob(deck, knob, position) => {
                let command = self.decks[deck as usize].channel.turn(deck, knob, position);
                self.send_all(command);
            }
            Event::Effect(effect) => {
                let commands = self.effects.choose(effect, self.wheels.is_shift_held());
                self.send_all(commands);
            }
            Event::Lever(side, on) => self.send_into_effects(self.chosen[side], on),
            Event::EffectMix(mix) => {
                let command = self.effects.set_mix(mix);
                self.send(command);
            }
            Event::EffectBeats(steps) => {
                let command = self.effects.change_beats(steps);
                self.send(command);
            }
            Event::Browse(steps) => self.library.browse(steps, self.time),
            Event::BrowsePress => self.library.change_focus(),
            Event::BrowseShiftPress => self.library.queue_selected(),
            Event::Load(deck) => self.load_selected(deck),
            Event::Volume(deck, volume) => {
                let state = &mut self.decks[deck as usize];
                let value = f64::from(state.volume);
                if state
                    .volume_pickup
                    .moved(volume.into(), value, pickup::CLOSE)
                {
                    state.volume = volume;
                    self.send(Command::SetVolume(deck, volume));
                }
            }
            Event::Crossfader(position) => {
                // The engine knows already. An older position must not cover a newer one.
                self.before_cut = None;
                self.keyboard.end_cuts();
                self.crossfader = position;
            }
            Event::Cut(position) => {
                let before = self.keyboard.end_cuts().unwrap_or(self.crossfader);
                self.before_cut.get_or_insert(before);
                self.crossfader = position;
            }
            Event::Master(volume) => {
                self.master = volume;
                self.send(Command::SetMaster(volume));
            }
            Event::CueMix(position) => {
                self.cue_mix = position;
                self.send(Command::SetCueMix(position));
            }
            Event::Headphones(volume) => {
                self.headphones = volume;
                self.send(Command::SetHeadphones(volume));
            }
        }
    }

    fn is_scratching(&self, deck: DeckId) -> bool {
        let output = self.output.as_ref();
        output.is_some_and(|output| output.is_scratching(deck))
    }

    /// The edge of the wheel was turned.
    fn push(&mut self, deck: DeckId, steps: i32) {
        let steps = f64::from(steps);
        self.nudge(deck, steps * PUSH_STEP, steps * hands::STEP);
    }

    /// Moves a playing track by going faster or slower for a moment, or a paused one in silence.
    /// In seconds.
    fn nudge(&mut self, deck: DeckId, playing: f64, paused: f64) {
        if self.is_scratching(deck) {
            // Nobody holds the wheel, but it is still carrying the track.
            return;
        }
        let state = &mut self.decks[deck as usize];
        if state.playing {
            state.tempo.jog(playing);
        } else if state.track.is_some() {
            self.move_track(deck, paused);
        }
    }

    /// Whether the window is wide enough for the jog wheels, and for the panel of the track.
    fn has_jogs(ui: &egui::Ui) -> bool {
        ui.ctx().content_rect().width() >= jog::MIN_WINDOW_WIDTH
    }

    /// Whether the window is so low that decks and mixer have to be lower.
    fn is_low(ui: &egui::Ui) -> bool {
        ui.ctx().content_rect().height() < LOW_WINDOW
    }

    /// Without wheels nothing can hold them. The waveform is still there.
    fn lose_wheels(&mut self) {
        for deck in DeckId::ALL {
            let grip = self.decks[deck as usize].jog.grip;
            if matches!(grip, Some(Grip::Scratch | Grip::Push)) {
                self.lose_jog(deck);
            }
        }
    }

    /// Whether a deck can be scratched, the same as on the console.
    fn show_scratch(&mut self, ui: &mut egui::Ui, deck: DeckId, hint: &str, size: egui::Vec2) {
        let button = Button {
            name: format!("Scratch {deck:?}"),
            hint,
            text: "Scratch",
            selected: self.hands.can_scratch(deck),
            size,
            padding: style::TIGHT,
            ..Default::default()
        };
        if button.show(ui).clicked() {
            self.handle(Event::ScratchMode(deck));
        }
    }

    /// The first time the window may be higher than the screen.
    fn fit_screen(&mut self, ui: &egui::Ui) {
        if self.fits_screen {
            return;
        }
        let (screen, window, is_free) = ui.input(|input| {
            let viewport = input.viewport();
            let is_free = viewport.maximized != Some(true) && viewport.fullscreen != Some(true);
            (viewport.monitor_size, viewport.inner_rect, is_free)
        });
        let (Some(screen), Some(window)) = (screen, window) else {
            return;
        };
        self.fits_screen = true;
        let height = (screen.y - SCREEN_BORDERS).max(MIN_WINDOW_SIZE[1]);
        if is_free && window.height() > height {
            let size = egui::vec2(window.width(), height);
            let context = ui.ctx();
            context.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            let corner = egui::pos2(window.left().max(0.0), 0.0);
            context.send_viewport_cmd(egui::ViewportCommand::OuterPosition(corner));
        }
    }

    /// Follows the wheels that nobody holds, or that nobody can hold any more.
    fn update_jogs(&mut self, is_in_front: bool) {
        for deck in DeckId::ALL {
            if !is_in_front {
                self.lose_jog(deck);
            }
            // When the track has gone on by itself, there is nothing left to carry along.
            if !self.is_scratching(deck) && self.decks[deck as usize].jog.grip.is_none() {
                self.decks[deck as usize].jog.lose();
            }
            if let Some(moved) = self.decks[deck as usize].jog.spin(self.elapsed) {
                self.drag(deck, moved);
            }
        }
    }

    fn lose_jog(&mut self, deck: DeckId) {
        let jog = &mut self.decks[deck as usize].jog;
        let grip = jog.grip;
        jog.lose();
        if matches!(grip, Some(Grip::Scratch | Grip::Waveform)) {
            self.send(Command::Hold(deck, false));
        }
    }

    /// Moves a track held with the mouse by some seconds.
    fn drag(&mut self, deck: DeckId, seconds: f64) {
        self.send(Command::Drag(deck, seconds, self.elapsed as f32));
    }

    /// The mouse holds a track, moves it by some seconds and lets it go, on its wheel or on its
    /// waveform.
    fn scratch(&mut self, deck: DeckId, grip: Grip, held: bool, moved: f64) {
        if self.decks[deck as usize].jog.grip != Some(grip) {
            return;
        }
        self.drag(deck, moved);
        let state = &mut self.decks[deck as usize];
        // The hand may stop and let go within a redraw: that is no reason to forget its speed.
        if held || moved != 0.0 {
            state.jog.measure(moved, self.elapsed);
        }
        if !held {
            let own = if state.playing {
                state.tempo.speed()
            } else {
                0.0
            };
            state.jog.let_go(own);
            self.send(Command::Hold(deck, false));
        }
    }

    /// Takes a track with the mouse to scratch it, unless a hand on the console has it.
    fn take(&mut self, deck: DeckId, grip: Grip) {
        if !self.wheels.is_held(deck) {
            self.decks[deck as usize].jog.take(grip);
            self.send(Command::Hold(deck, true));
        }
    }

    /// The jog wheel of a deck, with its button below.
    fn show_jog(&mut self, ui: &mut egui::Ui, area: egui::Rect, size: f32, deck: DeckId) {
        let place = egui::Vec2::new(size, size + JOG_BUTTON.y + JOG_SPACE);
        let place = egui::Align2::CENTER_CENTER.align_size_within_rect(place, area);
        let (wheel, below) = place.split_top_bottom_at_y(place.top() + size);
        let state = &mut self.decks[deck as usize];
        let position = state.track.is_some().then(|| state.shown_position());
        let touched = state.jog.show(ui, wheel, deck, position);
        let can_scratch = self.hands.can_scratch(deck);
        if touched.pressed {
            if can_scratch {
                self.take(deck, Grip::Scratch);
            } else {
                self.decks[deck as usize].jog.take(Grip::Push);
            }
        }
        self.scratch(deck, Grip::Scratch, touched.held, touched.turns * jog::TURN);
        if self.decks[deck as usize].jog.grip == Some(Grip::Push) {
            let turns = touched.turns;
            if turns != 0.0 {
                self.nudge(deck, turns * jog::PUSH, turns * jog::TURN);
            }
            if !touched.held {
                self.decks[deck as usize].jog.lose();
            }
        }
        if touched.notches != 0 {
            let moved = f64::from(touched.notches) * jog::NOTCH;
            self.nudge(deck, moved, moved);
        }

        let place = egui::Align2::CENTER_BOTTOM.align_size_within_rect(JOG_BUTTON, below);
        let middle = egui::Layout::left_to_right(egui::Align::Center);
        let hint = "on, the wheel scratches; off, it pushes";
        self.show_scratch(&mut child(ui, place, middle), deck, hint, JOG_BUTTON);
    }

    /// Goes where the wheels turned with Shift have brought the tracks.
    fn travel(&mut self) {
        for deck in DeckId::ALL {
            let distance = std::mem::take(&mut self.decks[deck as usize].travelling);
            if distance != 0.0 && self.decks[deck as usize].track.is_some() {
                self.move_track(deck, distance);
            }
        }
    }

    fn can_sync(&self, deck: DeckId) -> bool {
        let has_grid = |deck: DeckId| self.decks[deck as usize].grid().is_some();
        has_grid(deck) && has_grid(self.leader(deck))
    }

    /// Gives a deck the tempo of another one and, if both are playing, its beats.
    fn sync(&mut self, deck: DeckId) {
        let leader = self.leader(deck);
        let master = &self.decks[leader as usize];
        let (Some(own), Some(others)) = (self.decks[deck as usize].grid(), master.grid()) else {
            return;
        };
        let bpm = others.bpm * master.tempo.speed();
        let (times, speed) = beats::closest(own.bpm, bpm);
        let both_playing = master.playing && self.decks[deck as usize].playing;
        self.decks[deck as usize].tempo.sync(speed);
        self.update_speed(deck);
        if both_playing {
            // The same time between beats for both: that of the faster one.
            let faster = |beats: Beats, times: f64| Beats {
                every: beats.every / times.max(1.0),
                ..beats
            };
            let (own, others) = (
                faster(own.beats(), 1.0 / times),
                faster(others.beats(), times),
            );
            self.send(Command::Align(deck, own, leader, others));
        }
    }

    /// Does what was asked in the panel of the grid.
    fn change_beats(&mut self, deck: DeckId, change: Change) {
        let state = &mut self.decks[deck as usize];
        let corrected = match change {
            Change::Tap => match state.taps.add(state.shown_position()) {
                Some(grid) => Some(grid),
                None => return,
            },
            Change::Correct(grid) => grid,
        };
        let (Some(track), Some(beats)) = (&state.track, &mut state.beats) else {
            return;
        };
        beats.corrected = corrected;
        let (beats, path) = (*beats, track.path.clone());
        let saved = self.database.save_corrected(&path, corrected);
        self.beats_changed(&path, beats, saved);
    }

    /// The beats of a track were found or corrected: tells everybody.
    fn beats_changed(&mut self, path: &Path, beats: TrackBeats, saved: anyhow::Result<()>) {
        self.library
            .set_bpm(path, beats.grid().map(|grid| grid.bpm), beats.rough_bpm);
        // The same track may be on more than one deck.
        for deck in &mut self.decks {
            if deck.track.as_ref().is_some_and(|track| track.path == path) {
                deck.beats = Some(beats);
            }
        }
        if let Err(error) = saved {
            self.fail(format!("{error:#}"));
        }
    }

    /// Does what was asked in the list of the keys.
    fn change_key(&mut self, deck: DeckId, corrected: Option<Key>) {
        let state = &self.decks[deck as usize];
        let (Some(track), Some(key)) = (&state.track, state.key) else {
            return;
        };
        let path = track.path.clone();
        let saved = self.database.save_corrected_key(&path, corrected);
        self.key_changed(&path, TrackKey { corrected, ..key });
        if let Err(error) = saved {
            self.fail(format!("{error:#}"));
        }
    }

    /// The key of a track was found or corrected: tells everybody.
    fn key_changed(&mut self, path: &Path, key: TrackKey) {
        self.library.set_key(path, key.key());
        for deck in &mut self.decks {
            if deck.track.as_ref().is_some_and(|track| track.path == path) {
                deck.key = Some(key);
            }
        }
    }

    fn keep_wave(&mut self, path: &Path, wave: &Wave) {
        if self.library.set_wave(path, wave)
            && let Err(error) = self.database.save_wave(path, wave)
        {
            self.fail(format!("{error:#}"));
        }
    }

    /// The end of the analysis of a track, that may have been corrected before.
    fn analysed(&mut self, path: &Path, found: Found) {
        let now = self.desktop.now().seconds;
        self.library.measured(path, found.seconds, now);
        let saved = self.database.save_found(path, &found);
        let key = self.database.key(path).ok().flatten();
        self.key_changed(
            path,
            key.unwrap_or(TrackKey {
                found: found.key,
                corrected: None,
            }),
        );
        let known = self.database.beats(path).ok().flatten();
        let beats = known.unwrap_or(TrackBeats {
            found: found.tempo.grid,
            corrected: None,
            rough_bpm: found.tempo.rough_bpm,
        });
        self.beats_changed(path, beats, saved);
    }

    /// The deck to go on from: the last one started, among those that play. One that is held to
    /// be heard has not started.
    fn going_on(&self) -> Option<Playing> {
        let is_playing = |deck: &DeckId| {
            let state = &self.decks[*deck as usize];
            state.playing && state.preview.is_none()
        };
        let playing = DeckId::ALL.into_iter().filter(is_playing);
        let last = playing.max_by_key(|deck| self.decks[*deck as usize].started)?;
        let state = &self.decks[last as usize];
        Some(Playing {
            deck: last,
            key: state.heard_key(),
            bpm: state.bpm().or(state.rough_bpm()),
        })
    }

    /// Whether the audience hears a deck, and not only who is mixing.
    fn is_heard(&self, deck: DeckId) -> bool {
        let state = &self.decks[deck as usize];
        let sides = crossfader_gains(self.crossfader, self.preferences.sharp_crossfader);
        let level = state.volume * sides[deck.side()];
        state.playing
            && state.preview.is_none()
            && self.output.is_some()
            && self.master > 0.0
            && level >= AUDIBLE
    }

    /// Notes what was played, and follows what is playing.
    fn update_night(&mut self, elapsed: f64) {
        for deck in DeckId::ALL {
            if !self.is_heard(deck) {
                continue;
            }
            let state = &mut self.decks[deck as usize];
            state.heard += elapsed;
            if !state.is_counted
                && state.heard >= f64::from(self.preferences.played_after)
                && let Some(track) = &state.track
            {
                state.is_counted = true;
                let known = self.library.find(&track.path);
                let track = known.unwrap_or_else(|| Record {
                    path: track.path.clone(),
                    title: track.title.clone(),
                    artist: track.artist.clone().unwrap_or_default(),
                    album: String::new(),
                    genre: String::new(),
                    bpm: None,
                    key: None,
                });
                self.library.was_played(track, self.desktop.now());
            }
        }
        self.library.follow(self.going_on(), self.time);
        self.save_lists();
    }

    fn save_lists(&mut self) {
        for change in self.library.take_changes() {
            if let Err(error) = self.database.save_change(&change) {
                self.fail(format!("{error:#}"));
            }
        }
    }

    /// The marks go away, and what is playing now counts again.
    fn new_night(&mut self) {
        self.library.end_night();
        for deck in &mut self.decks {
            deck.heard = 0.0;
            deck.is_counted = false;
        }
    }

    /// Brings the track of a deck to the common loudness, or leaves it as it is.
    fn correct_loudness(&mut self, deck: DeckId) {
        let state = &mut self.decks[deck as usize];
        let track = state.track.as_ref().filter(|_| self.auto_gain);
        let correction = track.map_or(0.0, |track| track.correction);
        let command = state.channel.correct(deck, correction);
        self.send(command);
    }

    /// Takes what was analysed since the last redraw.
    fn update_beats(&mut self) {
        for deck in DeckId::ALL {
            let state = &mut self.decks[deck as usize];
            if let Some(found) = state.take_found()
                && let Some(path) = state.track.as_ref().map(|track| track.path.clone())
            {
                self.analysed(&path, found);
            }
        }
        while let Some((path, found)) = self.analysis.as_mut().and_then(Batch::result) {
            if let Some((found, wave)) = found {
                self.analysed(&path, found);
                self.keep_wave(&path, &wave);
            }
        }
        if let Some(batch) = self.analysis.take_if(|batch| batch.is_finished()) {
            self.library.notice = Some(match batch.unread {
                0 => "Analysis finished".into(),
                1 => "Analysis finished, 1 file could not be read".into(),
                count => format!("Analysis finished, {count} files could not be read"),
            });
        }
    }

    /// Loads the track selected in the library.
    fn load_selected(&mut self, deck: DeckId) {
        if self.is_protected(deck) {
            return;
        }
        let state = &mut self.decks[deck as usize];
        let Some(entry) = self.library.selected() else {
            state.message = Some("Select a track in the library first".into());
            return;
        };
        if entry.exists {
            state.load(entry.path.clone());
        } else {
            state.message = Some(format!("Cannot load {}: file not found", entry.title));
        }
    }

    /// Whether nothing can be loaded on a deck now, and if so it says why.
    fn is_protected(&mut self, deck: DeckId) -> bool {
        let is_protected = self.preferences.protect_playing && self.is_heard(deck);
        if is_protected {
            let text = "Protected: pause it to load";
            self.decks[deck as usize].message = Some(text.into());
        }
        is_protected
    }

    fn can_play(&self, deck: DeckId) -> bool {
        self.output.is_some() && self.decks[deck as usize].track.is_some()
    }

    fn seek(&mut self, deck: DeckId, position: f64) {
        let looping = self.decks[deck as usize].looping;
        if looping.is_some_and(|active| !(active.start..active.end).contains(&position)) {
            self.leave_loop(deck);
        }
        self.decks[deck as usize].jump_to(position);
        self.send(Command::Seek(deck, position));
    }

    /// Moves a track by some seconds.
    fn move_track(&mut self, deck: DeckId, seconds: f64) {
        let state = &self.decks[deck as usize];
        let target = state.position + seconds;
        self.seek(deck, target.clamp(0.0, state.duration()));
    }

    /// The Cue button was pressed or released.
    fn cue(&mut self, deck: DeckId, pressed: bool) {
        if !self.can_play(deck) {
            return;
        }
        let state = &mut self.decks[deck as usize];
        if !pressed {
            self.end_preview(deck, Held::Cue);
        } else if !state.playing {
            // At the end there is nothing to play.
            if !state.is_at_end() {
                state.cue_point = state.position;
                state.preview = Some(Held::Cue);
                self.set_playing(deck, true);
            }
        } else if state.preview.is_none() {
            self.back_to_cue_point(deck);
        }
    }

    /// Something was released: if the deck was playing because of it, it goes back and pauses.
    fn end_preview(&mut self, deck: DeckId, held: Held) {
        let state = &mut self.decks[deck as usize];
        if state.preview == Some(held) {
            state.preview = None;
            self.back_to_cue_point(deck);
        }
    }

    fn back_to_cue_point(&mut self, deck: DeckId) {
        let cue_point = self.decks[deck as usize].cue_point;
        self.set_playing(deck, false);
        self.seek(deck, cue_point);
    }

    /// Tells the engine the speed of a deck, if it has changed.
    fn update_speed(&mut self, deck: DeckId) {
        let state = &mut self.decks[deck as usize];
        let speed = state.tempo.current_speed();
        if speed != state.sent_speed {
            state.sent_speed = speed;
            self.send(Command::SetSpeed(deck, speed as f32));
        }
    }

    fn send_all(&mut self, commands: impl IntoIterator<Item = Command>) {
        for command in commands {
            self.send(command);
        }
    }

    fn send(&mut self, command: Command) {
        if let Some(output) = &mut self.output {
            output.send(command);
        }
    }

    /// Brings a new engine to the position of every control.
    fn everything(&mut self) -> Vec<Command> {
        let mut commands = vec![
            Command::SetMaster(self.master),
            Command::SetCrossfader(self.crossfader),
            Command::SetSharpCrossfader(self.preferences.sharp_crossfader),
            Command::SetCueMix(self.cue_mix),
            Command::SetHeadphones(self.headphones),
        ];
        commands.extend(self.sampler.commands());
        commands.extend(self.effects.commands());
        for deck in DeckId::ALL {
            let state = &mut self.decks[deck as usize];
            state.sent_speed = state.tempo.current_speed();
            commands.extend(state.commands(deck));
        }
        commands
    }

    /// Follows what happened outside the window since the last redraw.
    fn update_decks(&mut self, elapsed: f64) {
        let answer = self.picking.as_ref().map(Receiver::try_recv);
        if !matches!(answer, Some(Err(TryRecvError::Empty))) {
            self.picking = None;
        }
        if let Some(Ok(Some(folder))) = answer {
            self.library.add_folder(folder);
        }
        let answer = self.picking_recordings.as_ref().map(Receiver::try_recv);
        if !matches!(answer, Some(Err(TryRecvError::Empty))) {
            self.picking_recordings = None;
        }
        if let Some(Ok(Some(folder))) = answer {
            let is_usual = folder == self.recorder.usual_folder();
            let folder = folder.to_string_lossy().into_owned();
            self.preferences.recordings = (!is_usual).then_some(folder);
            self.follow_preferences();
        }
        self.library.update(self.desktop.now().seconds);
        self.update_sampler();
        self.update_playback(elapsed);
        self.update_prelisten();
        self.update_beats();
    }

    fn update_sampler(&mut self) {
        if let Some((slot, answer)) = &self.picking_sample {
            match answer.try_recv() {
                Ok(Some(file)) => self.sampler.load(*slot, &file),
                Err(TryRecvError::Empty) => {}
                _ => self.picking_sample = None,
            }
        }
        let touched = self.sampler.update(self.output.as_ref());
        self.sampler_touched(touched);
    }

    fn update_prelisten(&mut self) {
        if self.library.selected_path() != self.prelisten.path() {
            let stop = self.prelisten.stop();
            self.send_all(stop);
        }
        match self.prelisten.update(self.output.as_ref(), self.auto_gain) {
            Ok(commands) => self.send_all(commands),
            Err(message) => self.library.notice = Some(message),
        }
    }

    /// Hears the selected track in the headphones. Without a place it is from the beginning, and
    /// if it was already heard it stops.
    fn prelisten(&mut self, place: Option<f64>) {
        let Some(path) = self.library.selected_path() else {
            return;
        };
        let commands = match place {
            _ if self.prelisten.path() != Some(path) => {
                let path = path.to_owned();
                self.library.notice = None;
                self.prelisten.start(path, place.unwrap_or(0.0))
            }
            Some(place) => self.prelisten.jump(place),
            None => self.prelisten.stop(),
        };
        self.send_all(commands);
    }

    fn sampler_touched(&mut self, touched: sampler::Touched) {
        self.send_all(touched.commands);
        for slot in touched.changed {
            if let Err(error) = self.database.save_sample(slot, self.sampler.sample(slot)) {
                self.fail(format!("{error:#}"));
            }
        }
        if let Some(slot) = touched.choose
            && self.picking_sample.is_none()
        {
            self.picking_sample = Some((slot, self.desktop.pick_file()));
        }
    }

    fn update_levels(&mut self, elapsed: f32) {
        let levels = self.output.as_ref().map(Output::take_levels);
        let levels = levels.unwrap_or_default();
        for (meter, level) in self.deck_meters.iter_mut().zip(levels.decks) {
            meter.update(level, elapsed);
        }
        self.master_meter.update(levels.master, elapsed);
        self.limiting = if levels.limiting {
            LIMITING_SECONDS
        } else {
            self.limiting - elapsed
        };
    }

    fn update_playback(&mut self, elapsed: f64) {
        for deck in DeckId::ALL {
            let state = &mut self.decks[deck as usize];
            if let Some(output) = &mut self.output {
                output.update();
                if output.stopped(deck) {
                    state.playing = false;
                }
                state.follow(output.position(deck), output.is_scratching(deck), elapsed);
            }
            state.tempo.advance(elapsed, state.playing);
            let beat = state.beat();
            if beat != state.sent_beat {
                state.sent_beat = beat;
                self.send(Command::SetBeat(deck, beat as f32));
            }
            let state = &mut self.decks[deck as usize];
            if let Some(audio) = state.take_loaded() {
                if let Some(track) = &state.track {
                    let now = self.desktop.now().seconds;
                    self.library.measured(&track.path, audio.seconds(), now);
                    let known = self.database.beats(&track.path);
                    state.beats = known.unwrap_or_else(|error| {
                        tracing::warn!("{error:#}");
                        None
                    });
                    state.key = self.database.key(&track.path).unwrap_or_default();
                }
                if state.beats.is_none() || state.key.is_none() {
                    state.analyse();
                }
                let position = state.position;
                let track = state.track.as_ref();
                let is_prelistened = track.map(|track| &*track.path) == self.prelisten.path();
                let wave = track.map(|track| (track.path.clone(), track.waveform.wave()));
                if let Some((path, wave)) = wave {
                    self.keep_wave(&path, &wave);
                }
                if is_prelistened {
                    let stop = self.prelisten.stop();
                    self.send_all(stop);
                }
                self.send(Command::Load(deck, audio));
                self.correct_loudness(deck);
                if position > 0.0 {
                    self.send(Command::Seek(deck, position));
                }
                self.forget_playing(deck);
                self.find_points(deck);
            }
        }
    }

    /// A file goes to the deck on the side of the window where it was dropped, unless it was on
    /// a slot of the sampler.
    fn accept_dropped_files(&mut self, ui: &egui::Ui) {
        let dropped = ui.input(|input| {
            let path = input.raw.dropped_files.first()?.path().to_owned();
            // The window does not follow the pointer during a drag: ask the system.
            let window = input.viewport().inner_rect;
            let pointer = self.desktop.pointer().zip(window).map_or_else(
                || input.pointer.latest_pos(),
                |(pointer, window)| {
                    let pointer = pointer / input.pixels_per_point;
                    Some(pointer - window.min.to_vec2())
                },
            );
            Some((path, pointer))
        });
        let Some((path, pointer)) = dropped else {
            return;
        };
        self.drop_at(ui, pointer.unwrap_or_default(), path);
    }

    /// Each half of the window is for the chosen deck of its side.
    fn deck_at(&self, ui: &egui::Ui, point: egui::Pos2) -> DeckId {
        let is_right = point.x >= ui.ctx().content_rect().center().x;
        self.chosen[usize::from(is_right)]
    }

    fn drop_at(&mut self, ui: &egui::Ui, pointer: egui::Pos2, path: PathBuf) {
        match self.sampler.slot_at(pointer) {
            Some(slot) => self.sampler.load(slot, &path),
            None => {
                let deck = self.deck_at(ui, pointer);
                if !self.is_protected(deck) {
                    self.decks[deck as usize].load(path);
                }
            }
        }
    }

    /// Where a track dragged from the library is let go, as for files.
    fn accept_dragged_track(&mut self, ui: &egui::Ui, library: egui::Rect) {
        let context = ui.ctx();
        let Some(pointer) = context.pointer_latest_pos() else {
            return;
        };
        let is_on_a_deck = pointer.y < library.top();
        if ui.input(|input| input.pointer.any_released()) {
            let track = egui::DragAndDrop::take_payload::<Dragged>(context);
            if let Some(track) = track.filter(|_| is_on_a_deck) {
                self.drop_at(ui, pointer, track.to_path_buf());
            }
        } else if egui::DragAndDrop::has_payload_of_type::<Dragged>(context) {
            let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("dragged"));
            let text = if let Some(slot) = self.sampler.slot_at(pointer) {
                format!("Load on sample {}", slot + 1)
            } else if is_on_a_deck {
                format!("Load on deck {:?}", self.deck_at(ui, pointer))
            } else {
                let hint = self.library.drop_hint();
                hint.unwrap_or("Drag to a deck").into()
            };
            context.layer_painter(layer).debug_text(
                pointer + egui::vec2(16.0, 0.0),
                egui::Align2::LEFT_CENTER,
                ui.visuals().strong_text_color(),
                text,
            );
        }
    }

    fn fail(&mut self, message: String) {
        tracing::error!("{message}");
        self.error = Some(message);
    }

    fn device_picker(&mut self, ui: &mut egui::Ui) {
        let mut chosen = None;
        let current = self.connections.current.as_ref();
        let name = current.map_or("No device", |device| &device.name);
        egui::ComboBox::from_id_salt("output-device")
            .width(250.0)
            .truncate()
            .selected_text(name)
            .show_ui(ui, |ui| {
                for (index, device) in self.connections.devices.iter().enumerate() {
                    // Two devices can share a name.
                    ui.push_id(index, |ui| {
                        let selected = current.is_some_and(|current| current.id == device.id);
                        if ui.selectable_label(selected, &device.name).clicked() {
                            chosen = Some(index);
                        }
                    });
                }
            })
            .response
            .on_hover_text("The sound card that plays the mix");
        let refresh = Button {
            name: "Refresh".into(),
            hint: "looks for sound cards and console again",
            icon: Some(Icon::Refresh),
            ..Default::default()
        };
        if refresh.show(ui).clicked() {
            self.refresh_devices();
        } else if let Some(index) = chosen {
            self.choose_card(index);
        }
    }
}

impl App {
    /// The button that records, the time, and a way to find the files.
    fn recording(&mut self, ui: &mut egui::Ui) {
        let is_recording = self.recorder.is_recording();
        let is_saving = self.recorder.is_saving();
        let time = clock(self.recorder.seconds());
        let button = Button {
            name: "Rec".into(),
            hint: "records the mix, or stops",
            icon: Some(Icon::Record),
            text: match (is_recording, is_saving) {
                (true, _) => &format!("Rec {time}"),
                (_, true) => "Saving",
                _ => "Rec",
            },
            selected: is_recording,
            enabled: self.output.is_some() && !is_saving,
            // The same with and without the time.
            size: egui::vec2(100.0, 26.0),
            ..Default::default()
        };
        let shown = ui.scope(|ui| {
            ui.visuals_mut().selection.bg_fill = RED;
            button.show(ui)
        });
        let button = shown.inner;
        if is_recording {
            let text = format!("Recording {time}");
            style::say(ui, button.rect, "recording", &text);
        } else if is_saving {
            style::say(ui, button.rect, "recording", "Saving the recording");
        }
        if let Some(output) = self.output.as_mut().filter(|_| button.clicked()) {
            if is_recording {
                self.recorder.stop(output);
            } else {
                self.recorder.start(output);
            }
        }
        let folder = Button {
            name: "Show recordings".into(),
            hint: "opens their folder",
            icon: Some(Icon::Folder),
            ..Default::default()
        };
        if folder.show(ui).clicked() {
            match self.recorder.ready_folder() {
                Ok(folder) => self.desktop.show_folder(folder),
                Err(error) => self.fail(format!("Cannot show the recordings: {error}")),
            }
        }
    }

    fn gear(&mut self, ui: &mut egui::Ui) {
        let gear = Button {
            name: "Open preferences".into(),
            hint: "what is decided once, version and licences",
            icon: Some(Icon::Gear),
            selected: self.shows_preferences,
            ..Default::default()
        };
        let gear = gear.show(ui);
        if gear.clicked() {
            self.shows_preferences = true;
        }
        if let State::Available(version) | State::Ready(version) = &self.updater.state {
            let corner = gear.rect.right_top() + egui::vec2(-5.0, 5.0);
            ui.painter().circle_filled(corner, 4.0, GREEN);
            let text = format!("Update to {version}");
            style::say(ui, gear.rect, "update", &text);
        }
    }

    fn show_preferences(&mut self, context: &egui::Context) {
        let before = self.preferences.clone();
        self.knows_of_update = matches!(self.updater.state, State::Available(_));
        let is_busy = self.is_busy();
        let asked = preferences::show(
            context,
            &mut self.preferences,
            self.recorder.folder(),
            self.picking_recordings.is_none(),
            &self.updater,
            is_busy,
            &mut self.preferences_view,
        );
        if asked.close {
            self.shows_preferences = false;
            self.preferences_view.keys = None;
        }
        if asked.check {
            self.updater.check(false);
        }
        if asked.install && self.updater.install() {
            self.quit();
        }
        if asked.folder {
            self.picking_recordings = Some(self.desktop.pick_folder());
        }
        if self.preferences != before {
            self.follow_preferences();
        }
    }

    /// Sound card, console, master, sampler, quantise, auto gain, recording and preferences, and
    /// below them what the user should know.
    fn bar(&mut self, ui: &mut egui::Ui) {
        let row = egui::vec2(ui.available_width(), BAR_HEIGHT);
        let middle = egui::Layout::left_to_right(egui::Align::Center);
        ui.allocate_ui_with_layout(row, middle, |ui| {
            self.device_picker(ui);
            ui.add_space(4.0);
            self.status(ui);
            // Everything else ends at the right edge.
            ui.add_space(ui.available_width() - SWITCHES_WIDTH);
            self.master(ui);
            ui.add_space(12.0);
            self.switches(ui);
            self.recording(ui);
            self.gear(ui);
        });
        self.messages(ui);
    }

    /// Whether sound card and console work.
    fn status(&self, ui: &mut egui::Ui) {
        // A short text, that says more under the mouse, and to tests and screen readers.
        let light = |ui: &mut egui::Ui, colour, short: &str, full: &str| {
            let font = egui::FontId::proportional(13.0);
            let text = ui.painter().layout_no_wrap(short.into(), font, DIM);
            let size = text.size() + egui::vec2(16.0, 0.0);
            let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
            let centre = rect.left_center() + egui::vec2(5.0, 0.0);
            ui.painter().circle_filled(centre, 4.0, colour);
            let corner = rect.min + egui::vec2(16.0, 0.0);
            ui.painter().galley(corner, text, DIM);
            style::say(ui, response.rect, short, full);
            response.on_hover_text(full);
            ui.add_space(8.0);
        };
        let connected = self.console.as_ref().map(|console| {
            let model = console.model().name();
            format!("Console controls: connected. It is the {model}.")
        });
        let (colour, short, full) = match &self.console_error {
            _ if let Some(connected) = &connected => (GREEN, "Console", connected.as_str()),
            // The reason is among the messages.
            Some(_) => (RED, "Console", "The controls of the console do not work."),
            None => (style::EDGE, "No console", "Console controls: not found."),
        };
        light(ui, colour, short, full);
        if let Some(output) = &self.output {
            let dropouts = output.dropouts();
            let full = format!(
                "{} Hz, {} channels. Running for {:.0} s, {dropouts} dropouts.",
                output.format.sample_rate,
                output.format.channels,
                output.seconds(),
            );
            let short = match dropouts {
                0 => "Sound",
                1 => "1 dropout",
                count => &format!("{count} dropouts"),
            };
            let colour = if dropouts == 0 { GREEN } else { YELLOW };
            light(ui, colour, short, &full);
        }
    }

    fn switches(&mut self, ui: &mut egui::Ui) {
        let sampler = Button {
            name: "Sampler".into(),
            hint: "opens its panel, or closes it",
            icon: Some(Icon::Pads),
            text: "Sampler",
            selected: self.shows_sampler,
            ..Default::default()
        };
        if sampler.show(ui).clicked() {
            self.shows_sampler = !self.shows_sampler;
            self.sampler.forget_places();
        }
        let quantise = Button {
            name: "Quantise".into(),
            hint: "cues, loops and jumps keep to the beats",
            icon: Some(Icon::Magnet),
            selected: self.quantise,
            ..Default::default()
        };
        if quantise.show(ui).clicked() {
            self.quantise = !self.quantise;
        }
        let auto_gain = Button {
            name: "Auto gain".into(),
            hint: "brings all tracks to the same loudness. The gain knobs add to it",
            icon: Some(Icon::Even),
            selected: self.auto_gain,
            ..Default::default()
        };
        if auto_gain.show(ui).clicked() {
            self.auto_gain = !self.auto_gain;
            // Nothing that is being heard changes by itself.
            for deck in DeckId::ALL {
                if !self.decks[deck as usize].playing {
                    self.correct_loudness(deck);
                }
            }
        }
    }

    /// Errors, warnings and news, only when there are any.
    fn messages(&self, ui: &mut egui::Ui) {
        let mut messages = Vec::new();
        if let Some(error) = &self.error {
            messages.push((RED, format!("Error: {error}")));
        }
        if let Some(error) = self
            .console_error
            .as_ref()
            .filter(|_| self.console.is_none())
        {
            messages.push((YELLOW, format!("Console controls: {error}.")));
        }
        messages.extend(self.connections.message(self.time));
        let update = match &self.updater.state {
            State::Available(version) if !self.knows_of_update => Some(format!(
                "looped {version} is available. It is installed from the preferences, when you want."
            )),
            _ => None,
        };
        let news = [
            self.recorder.message(),
            self.sampler.message.clone(),
            update,
        ];
        messages.extend(news.into_iter().flatten().map(|text| (INK, text)));
        for (colour, text) in messages {
            let text = egui::RichText::new(text).color(colour);
            ui.add(egui::Label::new(text).truncate());
        }
    }

    /// Title, times, whole track and pads of a deck.
    fn track(&mut self, ui: &mut egui::Ui, deck: DeckId) {
        let area = ui.max_rect();
        let top = egui::Rect::from_min_size(area.min, egui::vec2(area.width(), 3.0));
        ui.painter().rect_filled(top, 0.0, style::deck_colour(deck));
        let is_low = Self::is_low(ui);
        let area = area.shrink2(egui::vec2(12.0, if is_low { 6.0 } else { 10.0 }));
        // Where whole track, modes and pads begin, and how high they are.
        let [whole, modes, pads] = if is_low {
            [(45.0, 22.0), (71.0, 24.0), (99.0, 25.0)]
        } else {
            [(48.0, 34.0), (88.0, 24.0), (118.0, 34.0)]
        };
        let middle = egui::Layout::left_to_right(egui::Align::Center);
        let row = |(top, height): (f32, f32)| {
            let corner = egui::pos2(area.left(), area.top() + top);
            egui::Rect::from_min_size(corner, egui::vec2(area.width(), height))
        };
        self.title(ui, row((0.0, 42.0)), deck);
        self.whole_track(&mut child(ui, row(whole), middle), deck);

        let (left, right) = row(modes).split_left_right_at_x(area.right() - 62.0);
        let mut line = child(ui, left, middle);
        line.spacing_mut().item_spacing.x = 4.0;
        if self.decks[deck as usize].asking_for_serato {
            self.ask_for_serato(&mut line, deck);
        } else if self.decks[deck as usize].shows_grid {
            self.grid(&mut line, deck);
        } else {
            let key = self.key_name(deck, Action::Loop);
            for event in self.decks[deck as usize].show_modes(&mut line, deck, &key) {
                self.handle(event);
            }
        }
        let state = &mut self.decks[deck as usize];
        let grid = Button {
            name: format!("Grid {deck:?}"),
            hint: "corrects the beats and the key of the track",
            icon: Some(Icon::Grid),
            text: "Grid",
            selected: state.shows_grid,
            size: right.size(),
            padding: style::TIGHT,
            ..Default::default()
        };
        if grid.show(&mut child(ui, right, middle)).clicked() {
            state.shows_grid = !state.shows_grid;
        }

        let keys = &self.preferences.keys;
        let keys = self.preferences.shortcuts.then_some(keys);
        let touched = state.show_pads(&mut child(ui, row(pads), middle), deck, &self.sampler, keys);
        for event in touched.events {
            self.handle(event);
        }
        if touched.points_changed {
            self.save_points(deck);
        }
    }

    /// The first line of the heading: what is loaded, times, key and BPM.
    fn title(&mut self, ui: &mut egui::Ui, area: egui::Rect, deck: DeckId) {
        const BPM_WIDTH: f32 = 118.0;
        const KEY_WIDTH: f32 = 54.0;
        const TIMES_WIDTH: f32 = 96.0;
        let colour = style::deck_colour(deck);
        let disc = egui::Rect::from_min_size(area.min, egui::Vec2::splat(area.height()));
        let track = self.decks[deck as usize].track.as_ref();
        let cover = track.and_then(|track| self.library.cover(&track.path));
        style::cover(ui.painter(), disc, cover, colour);
        if cover.is_some() {
            style::say(
                ui,
                disc,
                ("deck cover", deck as usize),
                &format!("Cover on deck {deck:?}"),
            );
        }

        let state = &self.decks[deck as usize];
        let bpm = area.with_min_x(area.right() - BPM_WIDTH);
        show_bpm(ui, bpm, deck, state);
        let key = area.with_max_x(bpm.left());
        let key = key.with_min_x(key.right() - KEY_WIDTH);
        show_key(ui, key, deck, state);
        let times = area.with_max_x(key.left());
        let times = times.with_min_x(times.right() - TIMES_WIDTH);
        self.times(ui, times, deck);

        let state = &mut self.decks[deck as usize];
        let written = egui::Rect::from_min_max(
            egui::pos2(disc.right() + 10.0, area.top()),
            egui::pos2(times.left() - 8.0, area.bottom()),
        );
        let (title, below) = written.split_top_bottom_at_y(area.top() + 23.0);
        let middle = egui::Layout::left_to_right(egui::Align::Center);
        let name = state.track.as_ref().map(|track| track.title.as_str());
        let name = egui::RichText::new(name.unwrap_or("No track loaded")).heading();
        child(ui, title, middle).add(egui::Label::new(name).truncate());

        let from_right = egui::Layout::right_to_left(egui::Align::Center);
        let mut ui = child(ui, below, from_right);
        state.show_serato(&mut ui, deck);
        ui.with_layout(middle, |ui| {
            let (colour, text) = if let Some(name) = state.loading_name() {
                (INK, format!("Loading {name}"))
            } else if let Some(message) = &state.message {
                (YELLOW, message.clone())
            } else {
                let artist = state.track.as_ref().and_then(|track| track.artist.clone());
                (DIM, artist.unwrap_or_default())
            };
            if !text.is_empty() {
                let text = egui::RichText::new(text).color(colour);
                ui.add(egui::Label::new(text).truncate());
            }
        });
    }

    /// What is left of a track, large, and below it what has gone by.
    fn times(&mut self, ui: &egui::Ui, area: egui::Rect, deck: DeckId) {
        let state = &self.decks[deck as usize];
        let (position, duration) = (state.shown_position(), state.duration());
        let (left, gone) = area.split_top_bottom_at_y(area.top() + 27.0);
        let remaining = format!("-{}", clock(duration - position));
        let name = format!("Remaining {deck:?}");
        if time(ui, left, &name, &remaining, 25.0, self.shows_remaining) {
            self.shows_remaining = true;
        }
        let name = format!("Elapsed {deck:?}");
        if time(
            ui,
            gone,
            &name,
            &clock(position),
            12.0,
            !self.shows_remaining,
        ) {
            self.shows_remaining = false;
        }
    }

    fn whole_track(&mut self, ui: &mut egui::Ui, deck: DeckId) {
        let state = &mut self.decks[deck as usize];
        let held = waveform_view::whole_track(
            ui,
            &format!("Position {deck:?}"),
            ui.available_size(),
            state.track.as_ref().map(|track| &track.waveform),
            state.marks(state.shown_position()),
            state.duration(),
        );
        // The track jumps when the hand moves, not while it stays still.
        let previous = std::mem::replace(&mut state.scrub, held);
        if let Some(target) = held
            && previous != held
        {
            self.seek(deck, target);
        }
    }

    fn ask_for_serato(&mut self, ui: &mut egui::Ui, deck: DeckId) {
        ui.label("Replace cues and loops with those of Serato?");
        ui.add_space(6.0);
        let replace = ui.button("Replace").clicked();
        if replace {
            self.take_points_of_serato(deck);
        }
        if ui.button("Keep").clicked() || replace {
            self.decks[deck as usize].asking_for_serato = false;
        }
    }

    /// The corrections of the beat grid and of the key.
    fn grid(&mut self, ui: &mut egui::Ui, deck: DeckId) {
        let state = &self.decks[deck as usize];
        let grid = beats::State {
            beats: state.beats,
            position: state.shown_position(),
            playing: state.playing,
        };
        if let Some(change) = beats::show(ui, deck, &grid) {
            self.change_beats(deck, change);
        }
        if let Some(key) = key::choose(ui, deck, self.decks[deck as usize].key) {
            self.change_key(deck, key);
        }
    }

    /// The tracks around the point being played, one above the other: two, or four if the other
    /// decks are used.
    fn waveforms(&mut self, ui: &mut egui::Ui, height: f32) {
        let has_jogs = Self::has_jogs(ui);
        let is_used = |deck: DeckId| self.decks[deck as usize].track.is_some();
        let has_four = is_used(DeckId::C) || is_used(DeckId::D);
        let shown = WAVEFORMS
            .into_iter()
            .filter(|deck| has_four || matches!(deck, DeckId::A | DeckId::B));
        ui.horizontal(|ui| {
            let count = if has_four { 4.0 } else { 2.0 };
            let space = ui.spacing().item_spacing.y * (count - 1.0);
            let height = (height - space) / count;
            let size = egui::vec2(ui.available_width() - 38.0, height);
            let waveforms = ui.vertical(|ui| {
                for deck in shown {
                    let corner = ui.cursor().min;
                    let state = &self.decks[deck as usize];
                    let is_held = state.jog.grip == Some(Grip::Waveform);
                    // A paused track is placed, in silence.
                    let can_scratch = is_held
                        || state.playing
                            && self.chosen.contains(&deck)
                            && self.hands.can_scratch(deck);
                    let position = state.shown_position();
                    let dragged = waveform_view::scrolling(
                        ui,
                        &format!("Waveform {deck:?}"),
                        size,
                        state.track.as_ref().map(|track| &track.waveform),
                        state.marks(position),
                        state.grid(),
                        // The time scale is that of what is heard: at a higher tempo more of
                        // the track goes by. Push and slow down do not change it.
                        self.zoom.seconds() * state.tempo.speed(),
                        state.track.is_some() && (!state.playing || can_scratch),
                    );
                    let is_new = dragged.held && !self.waveform_held[deck as usize];
                    self.waveform_held[deck as usize] = dragged.held;
                    if can_scratch {
                        if is_new {
                            self.take(deck, Grip::Waveform);
                        }
                        self.scratch(deck, Grip::Waveform, dragged.held, dragged.moved);
                    } else if dragged.moved != 0.0 {
                        self.move_track(deck, dragged.moved);
                    }
                    let badge = (height - 2.0).min(22.0);
                    let below = ((height - badge) / 2.0).clamp(1.0, 6.0);
                    let corner = corner + egui::vec2(6.0, below);
                    let letter = egui::Rect::from_min_size(corner, egui::Vec2::splat(badge));
                    style::badge(ui.painter(), letter, deck);
                    if !has_jogs && self.chosen.contains(&deck) {
                        let size = egui::vec2(58.0, badge);
                        let place = letter.right_top() + egui::vec2(6.0, 0.0);
                        let place = egui::Rect::from_min_size(place, size);
                        let middle = egui::Layout::left_to_right(egui::Align::Center);
                        let hint = "on, dragging the waveform of a playing track scratches it";
                        let mut ui = child(ui, place, middle);
                        own(&mut ui, deck, |ui| self.show_scratch(ui, deck, hint, size));
                    }
                }
            });
            if waveforms.response.contains_pointer() {
                self.zoom.follow_wheel(ui);
            }
            ui.vertical(|ui| {
                let button = |name: &str, hint, text, enabled| Button {
                    name: name.into(),
                    hint,
                    text,
                    enabled,
                    size: egui::vec2(26.0, 26.0),
                    padding: style::TIGHT,
                    ..Default::default()
                };
                let hint = "less of the track, larger";
                let zoom_in = button("Zoom in", hint, "+", self.zoom.can_zoom_in());
                if zoom_in.show(ui).clicked() {
                    self.zoom.zoom_in();
                }
                let hint = "more of the track, smaller";
                let zoom_out = button("Zoom out", hint, "−", self.zoom.can_zoom_out());
                if zoom_out.show(ui).clicked() {
                    self.zoom.zoom_out();
                }
                ui.small(format!("{} s", self.zoom.seconds()));
            });
        });
    }

    /// Below everything else, in all the room that the decks leave.
    fn show_library(&mut self, ui: &mut egui::Ui, frame: egui::Frame, decks_height: f32) {
        let height = ui.available_height() - decks_height;
        let library = egui::Panel::bottom("library")
            .frame(frame)
            .exact_size(height)
            .show(ui, |ui| {
                let analysis = self.analysis.as_ref();
                let progress = analysis.map(|batch| (batch.done, batch.total));
                let loaded = self.decks.each_ref().map(|deck| {
                    let track = deck.track.as_ref();
                    track.map(|track| track.path.as_path())
                });
                let is_large = self.large_library;
                let around = Around {
                    can_add: self.picking.is_none(),
                    analysing: progress,
                    loaded,
                    playing: self.going_on(),
                    can_prelisten: self.has_headphones(),
                    heard: self.prelisten.heard(),
                    is_large,
                    is_low: Self::is_low(ui),
                    has_panel: Self::has_jogs(ui),
                    chosen: self.chosen,
                };
                match self.library.show(ui, &around) {
                    Some(Request::AddFolder) => self.picking = Some(self.desktop.pick_folder()),
                    Some(Request::Analyse) => {
                        let files = self.library.to_analyse();
                        self.library.notice =
                            files.is_empty().then(|| "Nothing left to analyse".into());
                        if !files.is_empty() {
                            self.analysis = Some(Batch::start(files));
                        }
                    }
                    Some(Request::StopAnalysing) => self.analysis = None,
                    Some(Request::NewNight) => self.new_night(),
                    Some(Request::Load(deck)) => self.load_selected(deck),
                    Some(Request::Prelisten) => self.prelisten(None),
                    Some(Request::PrelistenFrom(place)) => self.prelisten(Some(place)),
                    Some(Request::Resize) => self.large_library = !is_large,
                    None => {}
                }
            });
        self.accept_dragged_track(ui, library.response.rect);
    }

    /// The controls of the two chosen decks, with the mixer between them.
    fn show_decks(&mut self, ui: &mut egui::Ui, frame: impl Fn(i8, i8) -> egui::Frame) {
        let down = if Self::is_low(ui) { 6 } else { 10 };
        let [left, right] = self.chosen;
        egui::Panel::left("left deck")
            .frame(frame(12, down))
            .exact_size(DECK_WIDTH)
            .show(ui, |ui| own(ui, left, |ui| self.deck(ui, left)));
        egui::Panel::right("right deck")
            .frame(frame(12, down))
            .exact_size(DECK_WIDTH)
            .show(ui, |ui| own(ui, right, |ui| self.deck(ui, right)));
        egui::CentralPanel::default()
            .frame(frame(14, down))
            .show(ui, |ui| self.mixer(ui));
    }

    /// The two decks of a side, to choose one, and what to load on it.
    fn show_choice(&mut self, ui: &mut egui::Ui, deck: DeckId) {
        let size = egui::vec2((TRANSPORT_WIDTH - 12.0) / 3.0, ui.available_height());
        let mut chosen = None;
        ui.spacing_mut().item_spacing.x = 6.0;
        for choice in [deck.min(deck.sibling()), deck.max(deck.sibling())] {
            let button = Button {
                name: format!("Choose deck {choice:?}"),
                hint: "the other one goes on as it is",
                text: &format!("{choice:?}"),
                selected: choice == deck,
                size,
                ..Default::default()
            };
            if button.show(ui).clicked() {
                chosen = Some(choice);
            }
        }
        let load = Button {
            name: format!("Load {deck:?}"),
            hint: "puts here the track selected in the library",
            icon: Some(Icon::Load),
            enabled: self.library.selected().is_some_and(|entry| entry.exists),
            size,
            ..Default::default()
        };
        if load.show(ui).clicked() {
            self.load_selected(deck);
        }
        if let Some(deck) = chosen {
            // Not in `choose`: a console that asked may already have asked for something else.
            self.hands.choose(deck);
            self.choose(deck);
        }
    }

    fn deck(&mut self, ui: &mut egui::Ui, deck: DeckId) {
        let area = ui.max_rect();
        let is_left = deck.side() == 0;
        // The tempo is always on the side of the mixer.
        let (transport, tempo) = if is_left {
            (area.left(), area.right() - tempo::WIDTH)
        } else {
            (area.right() - TRANSPORT_WIDTH, area.left())
        };
        let part = |left: f32, width: f32, top: f32, height: f32| {
            let corner = egui::pos2(left, area.top() + top);
            egui::Rect::from_min_size(corner, egui::vec2(width, height))
        };
        let middle = egui::Layout::left_to_right(egui::Align::Center);
        let centred = egui::Layout::top_down(egui::Align::Center);

        // Its name, and the level of the hidden deck of this side with its letter, or it would
        // seem that of this one.
        let name = egui::RichText::new(format!("Deck {deck:?}"));
        let name = name.font(style::bold(13.0));
        let title = part(area.left(), area.width(), 0.0, 18.0);
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(area));
        let ui = &mut ui;
        let mut line = child(ui, title, middle);
        line.colored_label(style::deck_colour(deck), name);
        let hidden = deck.sibling();
        if self.decks[hidden as usize].track.is_some() {
            let size = egui::vec2(90.0, 6.0);
            let place = egui::Align2::RIGHT_CENTER.align_size_within_rect(size, title);
            let meter = &self.deck_meters[hidden as usize];
            meter.show(&mut child(ui, place, middle), size, Way::Right, false);
            let centre = place.left_center() - egui::vec2(13.0, 0.0);
            let letter = egui::Rect::from_center_size(centre, egui::Vec2::splat(16.0));
            style::badge(ui.painter(), letter, hidden);
            let about = format!("Deck {hidden:?} is out of sight");
            style::say(ui, letter, "hidden", &about);
        }

        let is_low = Self::is_low(ui);
        let rows = if is_low { &LOW_ROWS } else { &ROWS };
        let column = |(top, height)| part(transport, TRANSPORT_WIDTH, top, height);
        let beside = if is_low { middle } else { centred };
        self.show_choice(&mut child(ui, column(rows.choice), middle), deck);
        self.play_and_cue(&mut child(ui, column(rows.play), beside), deck);
        self.sync_and_key_lock(&mut child(ui, column(rows.sync), middle), deck);
        let mut bend = child(ui, column(rows.bend), middle);
        bend.spacing_mut().item_spacing.x = 6.0;
        let tempo_column = child(
            ui,
            part(tempo, tempo::WIDTH, rows.tempo.0, rows.tempo.1),
            centred,
        );
        let range = child(
            ui,
            part(area.left(), area.width(), rows.range.0, rows.range.1),
            middle,
        );
        let bend_keys = [Action::Slower, Action::Faster].map(|action| self.key_name(deck, action));
        let state = &mut self.decks[deck as usize].tempo;
        let size = egui::vec2((TRANSPORT_WIDTH - 6.0) / 2.0, 26.0);
        state.show_bend(&mut bend, deck, size, bend_keys);
        for (mut ui, show) in [
            (
                tempo_column,
                tempo::Tempo::show_fader as fn(&mut _, &mut _, _),
            ),
            (range, tempo::Tempo::show_range),
        ] {
            show(state, &mut ui, deck);
        }
        self.update_speed(deck);
    }

    fn sync_and_key_lock(&mut self, ui: &mut egui::Ui, deck: DeckId) {
        ui.spacing_mut().item_spacing.x = 6.0;
        let sync = Button {
            name: format!("Sync {deck:?}"),
            hint: "takes the tempo and the beats of the other deck",
            key: self.key_name(deck, Action::Sync),
            icon: Some(Icon::Sync),
            text: "SYNC",
            enabled: self.can_sync(deck),
            size: egui::vec2(TRANSPORT_WIDTH - 40.0, 28.0),
            ..Default::default()
        };
        if sync.show(ui).clicked() {
            self.sync(deck);
        }
        let key = Button {
            name: format!("Key lock {deck:?}"),
            hint: "the tempo changes, the pitch does not",
            icon: Some(Icon::Lock),
            selected: self.decks[deck as usize].key_lock,
            size: egui::vec2(34.0, 28.0),
            ..Default::default()
        };
        if key.show(ui).clicked() {
            self.handle(Event::KeyLock(deck));
        }
    }

    fn play_and_cue(&mut self, ui: &mut egui::Ui, deck: DeckId) {
        let colour = style::deck_colour(deck);
        let playing = self.decks[deck as usize].playing;
        let (action, icon) = match playing {
            true => ("Pause", Icon::Pause),
            false => ("Play", Icon::Play),
        };
        let can_play = self.can_play(deck);
        // In a low window they are one beside the other.
        let is_low = Self::is_low(ui);
        let (play_size, cue_size) = if is_low { (68.0, 46.0) } else { (86.0, 56.0) };
        ui.spacing_mut().item_spacing.x = 6.0;
        let play = Button {
            name: format!("{action} {deck:?}"),
            hint: "or the same button of the console",
            key: self.key_name(deck, Action::Play),
            icon: Some(icon),
            selected: playing,
            enabled: can_play,
            size: egui::Vec2::splat(play_size),
            ..Default::default()
        };
        if play.show_round(ui, colour).clicked() {
            self.handle(Event::Play(deck));
        }
        if !is_low {
            ui.add_space(4.0);
        }
        let is_there = self.decks[deck as usize].is_at_cue_point();
        let cue = Button {
            name: format!("Cue point {deck:?}"),
            hint: "goes back there, or plays from there while held",
            key: self.key_name(deck, Action::Cue),
            icon: Some(Icon::CuePoint),
            selected: is_there,
            enabled: can_play,
            size: egui::Vec2::splat(cue_size),
            hold: true,
            ..Default::default()
        };
        let ring = if is_there { colour } else { DIM };
        let held = cue.show_round(ui, ring).is_pointer_button_down_on();
        if held != self.decks[deck as usize].cue_button {
            self.decks[deck as usize].cue_button = held;
            self.cue(deck, held);
        }
    }

    fn set_playing(&mut self, deck: DeckId, playing: bool) {
        self.decks[deck as usize].playing = playing;
        if playing {
            self.starts += 1;
            self.decks[deck as usize].started = self.starts;
        }
        if playing && self.decks[deck as usize].is_at_end() {
            self.seek(deck, 0.0);
        }
        self.send(Command::SetPlaying(deck, playing));
    }

    /// The same on both sides, with the effects in the middle, as on the console.
    fn mixer(&mut self, ui: &mut egui::Ui) {
        let area = ui.max_rect();
        let [left, right] = self.chosen;
        let is_low = Self::is_low(ui);
        let (channel_width, volume_width, jog_gap) = if is_low {
            (knob::SMALL_WIDTH, LOW_VOLUME_WIDTH, LOW_JOG_GAP)
        } else {
            (CHANNEL_WIDTH, VOLUME_WIDTH, JOG_GAPS.0)
        };
        let sides = 2.0 * (channel_width + volume_width);
        let mut gap = (area.width() - sides - effects::WIDTH) / 4.0;
        let window = area;
        let mut area = area;
        if Self::has_jogs(ui) {
            // The wheels take the room, and everything else comes closer to the centre.
            let free = area.width() - sides - effects::WIDTH;
            let size = (free - 6.0 * jog_gap) / 2.0;
            let size = size.min(area.height() - JOG_BUTTON.y - JOG_SPACE);
            gap = ((free - 2.0 * size) / 6.0).min(JOG_GAPS.1);
            let width = sides + effects::WIDTH + 4.0 * gap;
            area = egui::Rect::from_center_size(area.center(), egui::vec2(width, area.height()));
            let left_side = window.with_max_x(area.left() - gap);
            let right_side = window.with_min_x(area.right() + gap);
            for (deck, place) in [(left, left_side), (right, right_side)] {
                own(ui, deck, |ui| self.show_jog(ui, place, size, deck));
            }
        } else {
            self.lose_wheels();
        }
        let column = |left: f32, width: f32| {
            egui::Rect::from_x_y_ranges(left..=left + width, area.y_range())
        };
        let centred = egui::Layout::top_down(egui::Align::Center);
        let volumes = area.left() + channel_width + gap;
        let effects = volumes + volume_width + gap;
        let right_volumes = effects + effects::WIDTH + gap;
        for (deck, knobs, volume) in [
            (left, area.left(), volumes),
            (right, area.right() - channel_width, right_volumes),
        ] {
            let height = if is_low {
                knob::SMALL_HEIGHT
            } else {
                knob::HEIGHT
            };
            let mut ui = child(ui, column(knobs, channel_width), centred);
            ui.spacing_mut().item_spacing.y = (area.height() - 5.0 * height) / 4.0;
            self.channel(&mut ui, deck);
            self.volume(
                ui.new_child(egui::UiBuilder::new().max_rect(column(volume, volume_width))),
                deck,
            );
        }
        let layout = egui::Layout::top_down(egui::Align::Min);
        self.show_effects(&mut child(ui, column(effects, effects::WIDTH), layout));
        let below = column(effects, effects::WIDTH);
        let below = below.with_min_y(area.bottom() - 90.0);
        self.crossfader_and_headphones(&mut child(ui, below, layout));
    }

    fn show_effects(&mut self, ui: &mut egui::Ui) {
        let decks = self.chosen;
        let decks = decks.map(|deck| (deck, self.decks[deck as usize].in_effects));
        let touched = self.effects.show(ui, decks, Self::is_low(ui));
        self.send_all(touched.commands);
        if let Some(deck) = touched.deck {
            self.send_into_effects(deck, !self.decks[deck as usize].in_effects);
        }
    }

    fn has_headphones(&self) -> bool {
        let format = self.output.as_ref().map(|output| output.format);
        format.is_some_and(|format| format.has_headphones())
    }

    fn channel(&mut self, ui: &mut egui::Ui, deck: DeckId) {
        let channel = &mut self.decks[deck as usize].channel;
        let commands = own(ui, deck, |ui| {
            channel.show_knobs(ui, deck, Self::is_low(ui))
        });
        self.send_all(commands);
    }

    /// The crossfader, and below it the two knobs of the headphones, between their buttons.
    fn crossfader_and_headphones(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 4.0);
        let area = ui.max_rect();
        let crossfader = Fader {
            name: "Crossfader",
            travel: CROSSFADER_LENGTH,
            thickness: 34.0,
            vertical: false,
            colours: Colours::Sides(self.chosen.map(style::deck_colour)),
            step: None,
        };
        let length = CROSSFADER_LENGTH + 2.0 * fader::MARGIN;
        let moved = ui.horizontal(|ui| {
            ui.add_space((area.width() - length) / 2.0);
            crossfader.show(ui, &mut self.crossfader, -1.0..=1.0)
        });
        if moved.inner.changed() {
            self.keyboard.end_cuts();
            self.send(Command::SetCrossfader(self.crossfader));
        }
        if self.preferences.shortcuts {
            let [left, right] = [-1.0, 1.0].map(|end| self.preferences.keys.cuts(end));
            let keys: Vec<_> = [left, right]
                .into_iter()
                .filter(|key| !key.is_empty())
                .collect();
            if !keys.is_empty() {
                let keys = keys.join(", ");
                let hint = format!("Crossfader: to an end while a key is held [{keys}]");
                moved.inner.on_hover_text(hint);
            }
        }

        let has_headphones = self.has_headphones();
        let text = if has_headphones {
            "Headphones"
        } else {
            "Headphones need a sound card with 4 channels."
        };
        style::caption(ui, area.width(), text);
        let knob = |name: &str, label: &'static str, place| Knob {
            name: name.into(),
            label,
            range: 0.0..=1.0,
            place,
        };
        let percent = |value: f32| format!("{:.0}%", value * 100.0);
        ui.add_enabled_ui(has_headphones, |ui| {
            ui.horizontal(|ui| {
                let gap = (area.width() - 2.0 * knob::SMALL_WIDTH) / 3.0;
                ui.add_space(gap);
                if knob("Cue/Mix", "Cue/Mix", 0.0).show_small(ui, &mut self.cue_mix, percent) {
                    self.send(Command::SetCueMix(self.cue_mix));
                }
                ui.add_space(gap);
                let phones = knob("Headphones", "Phones", 0.5);
                if phones.show_small(ui, &mut self.headphones, percent) {
                    self.send(Command::SetHeadphones(self.headphones));
                }
            });
        });
    }

    /// Volume and level of a deck, with the button of its headphones below them.
    fn volume(&mut self, mut ui: egui::Ui, deck: DeckId) {
        const CUE_HEIGHT: f32 = 32.0;
        let area = ui.max_rect();
        let has_headphones = self.has_headphones();
        let travel = area.height() - CUE_HEIGHT - 8.0 - 2.0 * fader::MARGIN;
        let name = format!("Volume {deck:?}");
        let fader = Fader {
            name: &name,
            travel,
            thickness: fader::THICKNESS,
            vertical: true,
            colours: Colours::Filled(style::deck_colour(deck)),
            step: None,
        };
        // The level is on the side of the effects.
        let is_left = deck.side() == 0;
        let border = if Self::is_low(&ui) { 4.0 } else { 12.0 };
        let gap = area.width() - fader::THICKNESS - METER_WIDTH - 2.0 * border;
        let left = area.left() + border;
        let (fader_left, meter_left) = if is_left {
            (left, left + fader::THICKNESS + gap)
        } else {
            (left + METER_WIDTH + gap, left)
        };
        let place = |left: f32, width: f32, top: f32, height: f32| {
            let corner = egui::pos2(left, area.top() + top);
            egui::Rect::from_min_size(corner, egui::vec2(width, height))
        };
        let layout = egui::Layout::top_down(egui::Align::Center);
        let meter = &self.deck_meters[deck as usize];
        let size = egui::vec2(METER_WIDTH, travel);
        let meter_ui = place(meter_left, METER_WIDTH, fader::MARGIN, travel);
        meter.show(&mut child(&mut ui, meter_ui, layout), size, Way::Up, false);

        let length = travel + 2.0 * fader::MARGIN;
        let mut fader_ui = child(
            &mut ui,
            place(fader_left, fader::THICKNESS, 0.0, length),
            layout,
        );
        let state = &mut self.decks[deck as usize];
        let (volume, pickup) = (&mut state.volume, &state.volume_pickup);
        let moved = own(&mut fader_ui, deck, |ui| {
            pickup.show(ui, |ui| fader.show(ui, volume, 0.0..=1.0).changed())
        });
        let volume = *volume;
        if moved {
            self.send(Command::SetVolume(deck, volume));
        }
        let size = egui::vec2(area.width(), CUE_HEIGHT);
        let cue = egui::Rect::from_min_max(area.max - size, area.max);
        let channel = &mut self.decks[deck as usize].channel;
        let command = own(&mut child(&mut ui, cue, layout), deck, |ui| {
            channel.show_cue(ui, deck, has_headphones, size)
        });
        self.send_all(command);
    }

    fn master(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("Master").weak());
        let master = Fader {
            name: "Master",
            travel: MASTER_LENGTH,
            thickness: 28.0,
            vertical: false,
            colours: Colours::Filled(INK),
            step: None,
        };
        if master.show(ui, &mut self.master, 0.0..=1.0).changed() {
            self.send(Command::SetMaster(self.master));
        }
        let is_limiting = self.limiting > 0.0;
        let size = egui::vec2(100.0, 10.0);
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(size.x, BAR_HEIGHT), egui::Sense::hover());
        let place = egui::Rect::from_center_size(rect.center(), size);
        let layout = egui::Layout::top_down(egui::Align::Max);
        self.master_meter
            .show(&mut child(ui, place, layout), size, Way::Right, is_limiting);
        if is_limiting {
            let below = rect.with_min_y(place.bottom());
            let text = egui::RichText::new("limiting").small().color(RED);
            child(ui, below, layout).label(text);
        }
    }
}

/// A part of the window with its place.
fn child(ui: &mut egui::Ui, rect: egui::Rect, layout: egui::Layout) -> egui::Ui {
    ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout))
}

/// Keeps what is drawn inside apart from the same thing for another deck: a hand that holds it
/// does not pass to the other one with a change of deck. It also takes the colour of the deck.
fn own<R>(ui: &mut egui::Ui, deck: DeckId, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let shown = ui.push_id(deck as usize, |ui| {
        style::colour_as(ui, deck);
        add(ui)
    });
    shown.inner
}

/// The code of the key as it is heard, large, and below it its name.
fn show_key(ui: &egui::Ui, area: egui::Rect, deck: DeckId, state: &Deck) {
    let painter = ui.painter();
    let end = area.right_top() + egui::vec2(0.0, 27.0);
    if let Some(key) = state.heard_key() {
        let colour = style::deck_colour(deck);
        style::figures(painter, end, &key.code(), 25.0, colour);
        let font = egui::FontId::proportional(11.0);
        let below = egui::Align2::RIGHT_BOTTOM;
        painter.text(area.right_bottom(), below, key.name(), font, DIM);
        style::say(ui, area, "key", &format!("{} {}", key.code(), key.name()));
    } else if state.key.is_some() {
        style::figures(painter, end, "–", 25.0, DIM);
        style::say(ui, area, "key", "No clear key");
    }
}

/// The BPM as they are heard, large, and below them those of the track.
fn show_bpm(ui: &egui::Ui, area: egui::Rect, deck: DeckId, state: &Deck) {
    let painter = ui.painter();
    let below = |text: &str| {
        let font = egui::FontId::proportional(11.0);
        let end = egui::Align2::RIGHT_BOTTOM;
        painter.text(area.right_bottom(), end, text, font, DIM)
    };
    let end = area.right_top() + egui::vec2(0.0, 27.0);
    if let Some((bpm, grid)) = state.bpm().zip(state.grid()) {
        let colour = style::deck_colour(deck);
        let left = style::figures(painter, end, &format!("{bpm:.1}"), 25.0, colour);
        let large = egui::Rect::from_min_max(egui::pos2(left, area.top()), end);
        style::say(ui, large, "bpm", &format!("{bpm:.1} BPM"));
        let own = format!("({:.2})", grid.bpm);
        let place = below(&format!("{own}  BPM"));
        style::say(ui, place, "own bpm", &own);
    } else if let Some(bpm) = state.rough_bpm() {
        // Not in the colour of the deck: it says how fast the track is, not where the beats are.
        let bpm = format!("~{bpm:.0}");
        let left = style::figures(painter, end, &bpm, 25.0, INK);
        let large = egui::Rect::from_min_max(egui::pos2(left, area.top()), end);
        style::say(ui, large, "bpm", &format!("{bpm} BPM"));
        let text = "Not steady, no grid";
        style::say(ui, below(text), "own bpm", text);
    } else if state.track.is_some() {
        style::figures(painter, end, "–", 25.0, DIM);
        let text = match state.beats {
            Some(_) => "No regular beat found",
            None => "Looking for the beat...",
        };
        style::say(ui, below(text), "bpm", text);
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.save_lists();
        self.save_settings();
    }
}

impl eframe::App for App {
    /// eframe has just written where the window is, but a minimised one is nowhere.
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let is_minimised = self.context.input(|input| input.viewport().minimized);
        if is_minimised != Some(true) {
            self.window = storage.get_string(WINDOW_KEY);
        } else if let Some(window) = &self.window {
            storage.set_string(WINDOW_KEY, window.clone());
        }
    }

    fn auto_save_interval(&self) -> Duration {
        Duration::from_secs(5)
    }

    /// Everything else is saved by looped.
    fn persist_egui_memory(&self) -> bool {
        false
    }

    /// Runs before every redraw, and also while the window is minimised: the console must
    /// go on working.
    fn logic(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        // The time of the window stands still while it is hidden.
        let time = context.input(|input| input.time);
        let (last_time, last_instant) =
            std::mem::replace(&mut self.last_update, (time, Instant::now()));
        let is_hidden = time == last_time;
        let elapsed = if is_hidden {
            last_instant.elapsed().as_secs_f64()
        } else {
            time - last_time
        };

        self.time += elapsed;
        self.elapsed = elapsed;
        let is_in_front = context.input(|input| input.focused);
        if !is_in_front {
            self.release_keyboard();
        }
        self.update_jogs(is_in_front);
        self.update_connections(elapsed);
        self.update_decks(elapsed);
        self.update_levels(elapsed as f32);
        self.update_night(elapsed);
        self.update_console(elapsed);
        self.update_version();
        let is_reading_covers = self.library.update_covers(context);
        for deck in DeckId::ALL {
            self.update_speed(deck);
        }
        self.saved.1 += elapsed;
        if self.saved.1 >= SAVE_EVERY {
            self.library.check_night(self.desktop.now().seconds);
            self.save_settings();
        }

        // Waveforms scroll at every refresh of the screen. Without them, smooth while
        // something moves, otherwise often enough to keep the status current.
        let is_playing = self.decks.iter().any(|deck| deck.playing);
        let is_turning = self.decks.iter().any(|deck| deck.jog.is_moving());
        if (is_playing || is_turning) && !is_hidden {
            context.request_repaint();
            return;
        }
        let mut meters = self.deck_meters.iter().chain([&self.master_meter]);
        let is_loading = self.sampler.is_loading()
            || self
                .decks
                .iter()
                .any(|deck| deck.is_loading() || deck.is_searching())
            || self.library.is_reading()
            || is_reading_covers;
        let busy = is_playing
            || is_loading
            || self.sampler.is_playing()
            || self.prelisten.is_on()
            || meters.any(Meter::is_active);
        let refresh = if busy { 16 } else { 100 };
        context.request_repaint_after(Duration::from_millis(refresh));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.follow_keyboard(ui);
        self.accept_dropped_files(ui);
        self.fit_screen(ui);
        let is_low = Self::is_low(ui);
        let frame = |across: i8, down: i8| {
            let margin = egui::Margin::symmetric(across, down);
            egui::Frame::new().fill(style::PANEL).inner_margin(margin)
        };
        let bar = egui::Panel::top("device")
            .frame(frame(8, 3))
            .show(ui, |ui| self.bar(ui));
        let messages = bar.response.rect.height() - BAR_HEIGHT - 6.0;
        let sampler_height = if self.shows_sampler {
            sampler::HEIGHT
        } else {
            0.0
        };
        let (heading_height, decks_height, library_height) = if is_low {
            (LOW_HEADING_HEIGHT, LOW_DECKS_HEIGHT, LOW_LIBRARY_HEIGHT)
        } else {
            (HEADING_HEIGHT, DECKS_HEIGHT, MIN_LIBRARY_HEIGHT)
        };
        // Its button must not change it halfway through.
        let is_large = self.large_library;
        let lowest = if is_low {
            // The messages take their room from here, and not from the library.
            (LOW_WAVEFORMS_HEIGHT - messages.max(0.0)).max(LOWEST_WAVEFORMS_HEIGHT)
        } else {
            MIN_WAVEFORMS_HEIGHT
        };
        let room = ui.available_height() - heading_height - sampler_height - decks_height - 8.0;
        // When not even two tracks would be in sight, the sampler is there instead.
        let has_library =
            is_large || !self.shows_sampler || room - lowest >= MIN_LIBRARY_HEIGHT - 2.0;
        let waveforms_height = if has_library {
            (room - library_height).clamp(lowest, WAVEFORMS_HEIGHT)
        } else {
            room.max(lowest)
        };
        egui::Panel::top("waveforms")
            .frame(frame(4, 4))
            .show(ui, |ui| {
                self.waveforms(ui, waveforms_height);
            });
        egui::Panel::top("tracks")
            .frame(frame(0, 0))
            .exact_size(heading_height)
            .show(ui, |ui| {
                let area = ui.max_rect();
                let (left, right) = area.split_left_right_at_fraction(0.5);
                let line = ui.visuals().widgets.noninteractive.bg_stroke;
                ui.painter().vline(right.left(), area.y_range(), line);
                for (rect, deck) in [left, right].into_iter().zip(self.chosen) {
                    let mut half = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                    own(&mut half, deck, |ui| self.track(ui, deck));
                }
            });
        if self.shows_sampler {
            egui::Panel::top("sampler")
                .frame(frame(12, 8))
                .exact_size(sampler::HEIGHT)
                .show(ui, |ui| {
                    let (can_play, has_headphones) = (self.output.is_some(), self.has_headphones());
                    let touched = self.sampler.show(ui, can_play, has_headphones);
                    self.sampler_touched(touched);
                });
        }
        if has_library {
            let below = if is_large { 0.0 } else { decks_height };
            self.show_library(ui, frame(8, if is_low { 5 } else { 8 }), below);
        }
        if is_large {
            self.lose_wheels();
            // Usually the panels of the decks do it.
            for deck in self.chosen {
                self.update_speed(deck);
            }
        } else {
            self.show_decks(ui, frame);
        }
        if self.shows_preferences {
            self.show_preferences(ui.ctx());
        }
    }
}

/// One of the two times of a deck. Returns whether it was chosen for the console.
fn time(ui: &egui::Ui, area: egui::Rect, name: &str, text: &str, size: f32, chosen: bool) -> bool {
    let response = ui.interact(area, ui.scope_id().with(name), egui::Sense::click());
    let label = format!("{name} {text}");
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::accesskit::Role::Button, true, chosen, &label)
    });
    let colour = match size > 20.0 || response.hovered() {
        true => INK,
        false => DIM,
    };
    let left = style::figures(ui.painter(), area.right_bottom(), text, size, colour);
    if chosen {
        // The one on the console.
        let centre = egui::pos2(left - 7.0, area.bottom() - size * 0.6);
        ui.painter().circle_filled(centre, 2.5, GREEN);
    }
    response
        .on_hover_text("Click to show this time on the console")
        .clicked()
}

/// Minutes and seconds.
fn clock(seconds: f64) -> String {
    let seconds = seconds.max(0.0) as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_shows_minutes_and_seconds() {
        assert_eq!(clock(0.9), "0:00");
        assert_eq!(clock(61.0), "1:01");
        assert_eq!(clock(754.5), "12:34");
        assert_eq!(clock(-0.1), "0:00");
    }
}
