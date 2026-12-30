//! Sound card and console: which ones are used, and what happens when they come and go. See
//! `docs/features/settings.md`.

use super::*;

/// How often to look for what is missing, in seconds.
const LOOK_EVERY: f64 = 1.0;
/// The music goes on by itself if the sound card is back within this time, in seconds.
const GOES_ON_WITHIN: f64 = 30.0;
/// If the program has just stood still for longer than that, because the computer was asleep,
/// a sound card that stops does it because of that. For this long, in seconds.
const WAKING_UP: f64 = 10.0;
const PAUSED: [bool; DECKS] = [false; DECKS];

/// What has to go on when the sound card is back.
pub(super) struct Waiting {
    card: Card,
    /// Why the sound is not there.
    reason: String,
    since: f64,
    /// The decks that were playing.
    playing: [bool; DECKS],
    is_recording: bool,
}

/// State of the connections, besides the sound card and the console themselves.
#[derive(Default)]
pub(super) struct Connections {
    pub(super) devices: Vec<Device>,
    /// The one in use, or that should be.
    pub(super) current: Option<Device>,
    /// Chosen by hand. None to use the console when it is there.
    pub(super) card: Option<Card>,
    waiting: Option<Waiting>,
    /// The answer is on its way.
    looking: Option<Receiver<anyhow::Result<Vec<Device>>>>,
    /// Seconds since the sound cards were last looked for.
    looked: f64,
    /// The identity of a card that did not open: only the user tries again, unless it goes
    /// away and comes back.
    refused: Option<String>,
    /// When the computer woke up.
    woke: Option<f64>,
    /// A recording has to go on in a new file.
    record_again: bool,
}

impl Connections {
    pub(super) fn new(card: Option<Card>) -> Self {
        Self {
            card,
            ..Default::default()
        }
    }

    /// The card that should be used, if it is connected.
    fn wanted(&self) -> Option<usize> {
        match &self.card {
            Some(card) => card.find(&self.devices),
            None => self.devices.iter().position(Device::is_console),
        }
    }

    fn is_wanted_in_use(&self) -> bool {
        let current = self.current.as_ref().map(|device| &device.id);
        let wanted = self.wanted().map(|index| &self.devices[index].id);
        wanted.is_some() && wanted == current
    }

    /// What the user should know about the sound card.
    pub(super) fn message(&self, time: f64) -> Option<(egui::Color32, String)> {
        if let Some(waiting) = &self.waiting {
            let (reason, name) = (&waiting.reason, &waiting.card.name);
            let goes_on = waiting.playing != PAUSED && time - waiting.since <= GOES_ON_WITHIN;
            let then = match goes_on {
                true => ": the music goes on if it is back within 30 seconds",
                false => "",
            };
            let text = format!("Audio stopped: {reason}. Waiting for {name}{then}.");
            return Some((RED, text));
        }
        let name = match &self.card {
            Some(card) => &card.name,
            None => "console",
        };
        match self.wanted() {
            None => Some(format!(
                "Warning: {name} not found. It will be used as soon as it is connected."
            )),
            Some(_) if self.is_wanted_in_use() || self.refused.is_some() => None,
            Some(index) => Some(format!(
                "{} is connected. Press Refresh to move to it, with the decks paused.",
                self.devices[index].name
            )),
        }
        .map(|text| (YELLOW, text))
    }
}

impl App {
    /// Looks for sound card and console now, and uses the best ones.
    pub(super) fn refresh_devices(&mut self) {
        self.close();
        self.error = None;
        let devices = self.backend.devices().unwrap_or_else(|error| {
            self.fail(format!("{error:#}"));
            Vec::new()
        });
        let connections = &mut self.connections;
        connections.devices = devices;
        (connections.waiting, connections.looking) = (None, None);
        connections.current = None;
        let preferred = || audio::preferred(&connections.devices);
        if let Some(index) = connections.wanted().or_else(preferred) {
            self.open(index, PAUSED);
        }
        self.connect_console();
    }

    /// The user has chosen a sound card.
    pub(super) fn choose_card(&mut self, index: usize) {
        let connections = &mut self.connections;
        connections.card = Some((&connections.devices[index]).into());
        (connections.waiting, connections.looking) = (None, None);
        self.open(index, PAUSED);
    }

    /// Opens a sound card, with some decks already playing. The other controls stay put.
    /// Returns whether it worked.
    fn open(&mut self, index: usize, playing: [bool; DECKS]) -> bool {
        self.close();
        self.error = None;
        for (state, playing) in self.decks.iter_mut().zip(playing) {
            state.playing = playing && state.track.is_some() && !state.is_at_end();
        }
        let device = self.connections.devices[index].clone();
        self.connections.current = Some(device.clone());
        self.connections.refused = None;
        let commands = self.everything();
        match Output::open(self.backend.as_ref(), &device, commands) {
            Ok(output) => {
                tracing::info!(
                    "audio output: {}, {} Hz, {} channels",
                    device.name,
                    output.format.sample_rate,
                    output.format.channels
                );
                self.hands.connect(output.sender());
                self.output = Some(output);
                true
            }
            Err(error) => {
                self.close();
                self.connections.refused = Some(device.id);
                self.fail(format!("{error:#}"));
                false
            }
        }
    }

    /// Without a sound card every deck is paused.
    fn close(&mut self) {
        self.output = None;
        self.connections.record_again = false;
        self.recorder.output_closed();
        self.sampler.silence();
        self.prelisten.silence();
        for deck in &mut self.decks {
            deck.playing = false;
            deck.preview = None;
            // A roll without anybody listening has no time to go back to.
            if deck.roll_pad.take().is_some() {
                deck.looping = None;
            }
        }
    }

    /// The sound card has stopped by itself.
    fn sound_stopped(&mut self, reason: String) {
        tracing::error!("audio stopped: {reason}");
        let playing = DeckId::ALL.map(|deck| {
            let state = &mut self.decks[deck as usize];
            // The last block is the same for all of them, so they stay in time.
            if let Some(position) = self.output.as_ref().and_then(|out| out.position(deck)) {
                state.jump_to(position);
            }
            state.playing && state.preview.is_none()
        });
        let is_recording = self.recorder.is_recording();
        self.close();
        let connections = &mut self.connections;
        let is_waking_up = connections
            .woke
            .is_some_and(|woke| self.time - woke < WAKING_UP);
        connections.waiting = connections.current.as_ref().map(|device| Waiting {
            card: device.into(),
            reason,
            since: self.time,
            // Whoever put the computer to sleep does not expect music.
            playing: if is_waking_up { PAUSED } else { playing },
            is_recording,
        });
        connections.looked = LOOK_EVERY;
    }

    /// Another track has been loaded: nobody asked for this one to play.
    pub(super) fn forget_playing(&mut self, deck: DeckId) {
        if let Some(waiting) = &mut self.connections.waiting {
            waiting.playing[deck as usize] = false;
        }
    }

    /// Follows sound cards and console as they come and go.
    pub(super) fn update_connections(&mut self, elapsed: f64) {
        if elapsed > GOES_ON_WITHIN {
            self.connections.woke = Some(self.time);
        }
        if let Some(error) = self.output.as_ref().and_then(Output::take_fatal_error) {
            self.sound_stopped(error.message);
        }
        self.look_for_cards(elapsed);
        self.recorder.update(self.output.as_mut());
        if self.connections.record_again
            && !self.recorder.is_saving()
            && let Some(output) = &mut self.output
        {
            self.connections.record_again = false;
            self.recorder.start(output);
        }
    }

    fn look_for_cards(&mut self, elapsed: f64) {
        let connections = &mut self.connections;
        connections.looked += elapsed;
        if let Some(answer) = &connections.looking {
            let answer = match answer.try_recv() {
                Err(TryRecvError::Empty) => return,
                answer => answer,
            };
            connections.looking = None;
            if let Ok(Ok(devices)) = answer {
                self.found(devices);
            }
            return;
        }
        let is_missing = self.output.is_none() || !connections.is_wanted_in_use();
        if is_missing && connections.looked >= LOOK_EVERY {
            connections.looked = 0.0;
            // On another thread: it takes longer than there is between two redraws.
            connections.looking = Some(self.backend.look());
        }
    }

    /// These are the sound cards connected now.
    fn found(&mut self, devices: Vec<Device>) {
        let connections = &mut self.connections;
        connections.devices = devices;
        let is_there = |id: &String| connections.devices.iter().any(|device| device.id == *id);
        if !connections.refused.as_ref().is_some_and(is_there) {
            connections.refused = None;
        }
        if let Some(waiting) = &connections.waiting {
            if let Some(index) = waiting.card.find(&connections.devices) {
                self.go_on(index);
            }
            return;
        }
        let mut wanted = connections.wanted();
        if self.output.is_none() {
            wanted = wanted.or_else(|| audio::preferred(&connections.devices));
        }
        let is_quiet = !self.decks.iter().any(|deck| deck.playing)
            && !self.sampler.is_playing()
            && !self.recorder.is_recording();
        if let Some(index) = wanted
            && connections.refused.is_none()
            && is_quiet
        {
            self.move_to(index);
        }
    }

    /// Nobody is listening: another sound card takes the place of this one, if it opens.
    fn move_to(&mut self, index: usize) {
        let current = self.connections.current.as_ref();
        let previous = current.filter(|_| self.output.is_some()).cloned();
        if self.open(index, PAUSED) {
            return;
        }
        let failure = (self.error.take(), self.connections.refused.take());
        if let Some(previous) = previous
            && let Some(index) = Card::from(&previous).find(&self.connections.devices)
        {
            self.open(index, PAUSED);
        }
        (self.error, self.connections.refused) = failure;
    }

    /// The sound card is back, and the music starts again from where it stopped.
    fn go_on(&mut self, index: usize) {
        let Some(mut waiting) = self.connections.waiting.take() else {
            return;
        };
        let is_in_time = self.time - waiting.since <= GOES_ON_WITHIN;
        let playing = if is_in_time { waiting.playing } else { PAUSED };
        if !self.open(index, playing) {
            // It may need some more time.
            waiting.reason = self.error.take().unwrap_or_default();
            self.connections.waiting = Some(waiting);
            return;
        }
        let is_playing = self.decks.iter().any(|deck| deck.playing);
        self.connections.record_again = waiting.is_recording && is_playing;
        if self.connections.devices[index].is_console() {
            // Its controls went away with it, even if nobody has noticed.
            self.connect_console();
        }
    }

    fn connect_console(&mut self) {
        // The port must be closed before it is opened again.
        self.console = None;
        self.release_console_buttons();
        self.try_console();
    }

    fn try_console(&mut self) {
        let context = self.context.clone();
        let wake = move || context.request_repaint();
        let console = Console::connect(self.midi.as_ref(), self.hands.clone(), self.chosen, wake);
        self.console_error = console.as_ref().err().map(|error| format!("{error:#}"));
        self.console = console.unwrap_or_default();
        if let Some(console) = &self.console {
            tracing::info!("console controls connected: {}", console.model().name());
        }
    }

    /// Once per second, connects the console or notices that it is gone.
    pub(super) fn check_console(&mut self, elapsed: f64) {
        self.console_checked += elapsed;
        if self.console_checked < CONSOLE_CHECK_SECONDS {
            return;
        }
        self.console_checked = 0.0;
        let midi = self.midi.as_ref();
        match &self.console {
            None if Model::find(midi).is_some() => self.try_console(),
            Some(console) if !console.model().is_present(midi) => self.disconnect_console(),
            _ => {}
        }
    }

    pub(super) fn disconnect_console(&mut self) {
        tracing::warn!("console controls disconnected");
        self.console = None;
        self.console_error = Some("disconnected. They connect again by themselves".into());
        self.release_console_buttons();
    }
}
