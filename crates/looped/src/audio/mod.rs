//! Audio output: chooses a device and runs the engine on it.
//!
//! The device itself sits behind [`Backend`]: [`system`] talks to the real sound card,
//! end-to-end tests plug in a fake one and read the samples.

pub mod system;

use std::collections::VecDeque;
use std::sync::atomic::Ordering::{Acquire, Release};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};

use anyhow::Result;
use assert_no_alloc::assert_no_alloc;
use looped_engine::{Command, DECKS, DeckId, Engine, Frame, Levels, SAMPLES, Track};
use rtrb::{Consumer, Producer, PushError, RingBuffer};

/// Identifies the DJ controller's sound card by name.
const CONSOLE_NAME: &str = "mixtrack";

#[derive(Clone, Debug)]
pub struct Device {
    /// Unique, unlike the name.
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

impl Device {
    pub fn is_console(&self) -> bool {
        Self::is_named_like_the_console(&self.name)
    }

    pub fn is_named_like_the_console(name: &str) -> bool {
        name.to_lowercase().contains(CONSOLE_NAME)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Format {
    pub sample_rate: u32,
    pub channels: usize,
}

impl Format {
    /// The headphones are on channels 3-4.
    pub fn has_headphones(&self) -> bool {
        self.channels >= 4
    }
}

/// A source of output devices.
pub trait Backend {
    fn devices(&self) -> Result<Vec<Device>>;

    /// The same without waiting: the answer arrives later.
    fn look(&self) -> Receiver<Result<Vec<Device>>>;

    fn format(&self, device: &Device) -> Result<Format>;

    /// Starts calling `renderer` for samples, until the returned stream is dropped.
    fn start(
        &self,
        device: &Device,
        format: Format,
        renderer: Renderer,
        events: Events,
    ) -> Result<Box<dyn Stream>>;
}

/// Keeps the audio running: dropping it stops the device.
pub trait Stream {}

/// Picks the console if it is there, otherwise the system default, otherwise the first.
pub fn preferred(devices: &[Device]) -> Option<usize> {
    devices
        .iter()
        .enumerate()
        .min_by_key(|(_, device)| (!device.is_console(), !device.is_default))
        .map(|(index, _)| index)
}

/// Commands that can wait for the audio thread. It empties the queue at every block, so
/// this only fills up if the device is stuck.
const COMMAND_QUEUE: usize = 1_024;

/// How long the disk can stand still without losing anything of a recording, in seconds.
const RECORDING_QUEUE: usize = 10;

/// What the audio thread gives to whoever records the master.
pub enum Recorded {
    Frame([f32; 2]),
    /// Frames that did not fit in the queue.
    Missing(u64),
    /// Asked with [`Output::stop_recording`].
    End,
}

/// What the window asks for the recording. After `ENDING` it is the audio thread that goes back
/// to `IDLE`, once it has sent the end: this way there is always one, even if start and stop
/// come before the same block.
const IDLE: u8 = 0;
const RECORDING: u8 = 1;
const ENDING: u8 = 2;

/// Fills the queue of the recording. Lives on the audio thread.
struct Tap {
    queue: Producer<Recorded>,
    missing: u64,
}

impl Tap {
    fn new(queue: Producer<Recorded>) -> Self {
        Self { queue, missing: 0 }
    }

    /// Tells that the recording is over. Returns false if there is still no room to do it.
    fn end(&mut self) -> bool {
        self.tell_missing() && self.queue.push(Recorded::End).is_ok()
    }

    fn record(&mut self, frame: [f32; 2]) {
        if !(self.tell_missing() && self.queue.push(Recorded::Frame(frame)).is_ok()) {
            self.missing += 1;
        }
    }

    /// Returns false if there is still no room.
    fn tell_missing(&mut self) -> bool {
        if self.missing > 0 && self.queue.push(Recorded::Missing(self.missing)).is_ok() {
            self.missing = 0;
        }
        self.missing == 0
    }
}

/// State shared with the audio thread. Atomics only: it must never wait.
#[derive(Default)]
struct Shared {
    frames: AtomicU64,
    dropouts: AtomicU32,
    recording: AtomicU8,
    decks: [SharedDeck; DECKS],
    /// `looped_engine::SampleProgress` of each slot: the lowest bit is whether it is playing,
    /// so that both parts are always written and read together.
    samples: [AtomicU32; SAMPLES],
    /// The same for the prelisten, and its position: an `f64`, as bits, written before.
    prelisten: AtomicU32,
    prelisten_position: AtomicU64,
    master_level: Peak,
    /// Whether the limiter has worked since this was last read.
    limiting: AtomicBool,
}

/// What `looped_engine::Progress` contains, and the level.
#[derive(Default)]
struct SharedDeck {
    /// An `f64`, as bits.
    position: AtomicU64,
    /// Written after the position, read before it.
    jumps: AtomicU32,
    stops: AtomicU32,
    scratching: AtomicBool,
    level: Peak,
}

/// The highest level since it was last read.
#[derive(Default)]
struct Peak(AtomicU32);

impl Peak {
    /// `level` is never negative, so its bits sort like the number itself.
    fn raise(&self, level: f32) {
        self.0.fetch_max(level.to_bits(), Relaxed);
    }

    fn take(&self) -> f32 {
        f32::from_bits(self.0.swap(0, Relaxed))
    }
}

/// Fills the device's buffers. Lives on the audio thread.
pub struct Renderer {
    engine: Engine,
    commands: Consumer<Command>,
    /// Replaced tracks, on their way to be freed.
    replaced: Producer<Arc<Track>>,
    tap: Tap,
    channels: usize,
    shared: Arc<Shared>,
}

impl Renderer {
    /// Writes the master to channels 1-2, the headphones to 3-4 and silence to the others.
    pub fn render(&mut self, samples: &mut [f32]) {
        assert_no_alloc(|| {
            // A command may hand back a track: there must be room for it.
            while self.replaced.slots() > 0
                && let Ok(command) = self.commands.pop()
            {
                if let Some(track) = self.engine.apply(command) {
                    let _ = self.replaced.push(track);
                }
            }
            let request = self.shared.recording.load(Relaxed);
            let is_recording = request == RECORDING;
            if request == ENDING && self.tap.end() {
                // Unless another one has started meanwhile.
                let recording = &self.shared.recording;
                let _ = recording.compare_exchange(ENDING, IDLE, Relaxed, Relaxed);
            }
            for frame in samples.chunks_exact_mut(self.channels) {
                let Frame { master, headphones } = self.engine.next_frame();
                if is_recording {
                    self.tap.record(master);
                }
                frame.fill(0.0);
                for (sample, value) in frame.iter_mut().zip(master.into_iter().chain(headphones)) {
                    *sample = value;
                }
            }
            // What does not fit waits in the engine for the next block.
            while self.replaced.slots() > 0
                && let Some(track) = self.engine.take_replaced()
            {
                let _ = self.replaced.push(track);
            }
            let levels = self.engine.take_levels();
            for deck in DeckId::ALL {
                let shared = &self.shared.decks[deck as usize];
                let progress = self.engine.progress(deck);
                shared.level.raise(levels.decks[deck as usize]);
                shared.position.store(progress.position.to_bits(), Relaxed);
                shared.jumps.store(progress.jumps, Release);
                shared.stops.store(progress.stops, Release);
                shared.scratching.store(progress.scratching, Relaxed);
            }
            for (slot, shared) in self.shared.samples.iter().enumerate() {
                let progress = self.engine.sample_progress(slot);
                shared.store(pack(progress.commands, progress.playing), Relaxed);
            }
            let prelisten = self.engine.prelisten_progress();
            let position = &self.shared.prelisten_position;
            position.store(prelisten.position.to_bits(), Relaxed);
            let progress = pack(prelisten.commands, prelisten.playing);
            self.shared.prelisten.store(progress, Release);
            self.shared.master_level.raise(levels.master);
            self.shared.limiting.fetch_or(levels.limiting, Relaxed);
            let frames = samples.len() / self.channels;
            self.shared.frames.fetch_add(frames as u64, Relaxed);
        });
    }
}

fn pack(commands: u32, playing: bool) -> u32 {
    commands << 1 | u32::from(playing)
}

#[derive(Debug)]
pub struct StreamError {
    pub message: String,
    /// The audio has stopped and the device must be opened again.
    pub fatal: bool,
}

/// How a backend reports what happens while the stream runs. Never waits.
#[derive(Clone)]
pub struct Events {
    shared: Arc<Shared>,
    errors: SyncSender<StreamError>,
}

impl Events {
    /// The device ran out of audio.
    pub fn dropout(&self) {
        self.shared.dropouts.fetch_add(1, Relaxed);
    }

    pub fn error(&self, error: StreamError) {
        // If the queue is full, the earlier errors are enough.
        let _ = self.errors.try_send(error);
    }
}

/// The end of the queue where commands go in. Window and console share it, so that the engine
/// gets them in the order in which things happened. The audio thread does not take this lock.
pub type Sender = Arc<Mutex<Producer<Command>>>;

/// An open device, playing the engine's output.
pub struct Output {
    _stream: Option<Box<dyn Stream>>,
    commands: Sender,
    /// Commands that did not fit in the queue, in order.
    waiting: VecDeque<Command>,
    replaced: Consumer<Arc<Track>>,
    /// Empty, unless someone is recording and has it.
    recorded: Option<Consumer<Recorded>>,
    /// Commands that change the position, sent to each deck.
    jumps: [u32; DECKS],
    /// Commands to play and stop sent to each slot of the sampler.
    samples: [u32; SAMPLES],
    /// The same for the prelisten.
    prelisten: u32,
    /// Stops already told by `stopped`.
    stops: [u32; DECKS],
    shared: Arc<Shared>,
    errors: Receiver<StreamError>,
    pub format: Format,
}

impl Output {
    /// The engine takes `commands` before its first block, all together.
    pub fn open(backend: &dyn Backend, device: &Device, commands: Vec<Command>) -> Result<Self> {
        let format = backend.format(device)?;
        let shared = Arc::new(Shared::default());
        let (sender, errors) = sync_channel(16);
        let (producer, consumer) = RingBuffer::new(COMMAND_QUEUE);
        let (replaced_producer, replaced) = RingBuffer::new(COMMAND_QUEUE);
        let (tap, recorded) = RingBuffer::new(RECORDING_QUEUE * format.sample_rate as usize);
        let renderer = Renderer {
            engine: Engine::new(format.sample_rate),
            commands: consumer,
            replaced: replaced_producer,
            tap: Tap::new(tap),
            channels: format.channels,
            shared: shared.clone(),
        };
        let events = Events {
            shared: shared.clone(),
            errors: sender,
        };
        let mut output = Self {
            _stream: None,
            commands: Arc::new(Mutex::new(producer)),
            waiting: VecDeque::new(),
            replaced,
            recorded: Some(recorded),
            jumps: [0; DECKS],
            samples: [0; SAMPLES],
            prelisten: 0,
            stops: [0; DECKS],
            shared,
            errors,
            format,
        };
        for command in commands {
            output.send(command);
        }
        output._stream = Some(backend.start(device, format, renderer, events)?);
        Ok(output)
    }

    /// The queue of the commands, for the thread of the console.
    pub fn sender(&self) -> Sender {
        self.commands.clone()
    }

    /// From the next block, the master goes into this queue too. None if the previous
    /// recording has not ended yet.
    pub fn start_recording(&mut self) -> Option<Consumer<Recorded>> {
        let queue = self.recorded.take()?;
        self.shared.recording.store(RECORDING, Relaxed);
        Some(queue)
    }

    /// The queue ends with [`Recorded::End`] or, if the output is closed, with what there is.
    pub fn stop_recording(&self) {
        self.shared.recording.store(ENDING, Relaxed);
    }

    /// Takes the queue back, once emptied up to its end.
    pub fn recording_ended(&mut self, queue: Consumer<Recorded>) {
        self.recorded = Some(queue);
    }

    /// Queues a command for the engine. Never waits for the audio: if the queue is full, the command is
    /// kept aside until the next [`Output::update`].
    pub fn send(&mut self, command: Command) {
        if let Command::Load(deck, _)
        | Command::Seek(deck, _)
        | Command::Align(deck, ..)
        | Command::Move(deck, _)
        | Command::LeaveLoop(deck)
        | Command::LeaveRoll(deck) = command
        {
            let jumps = &mut self.jumps[deck as usize];
            *jumps = jumps.wrapping_add(1);
        }
        if let Command::PlaySample(slot, _) | Command::StopSample(slot) = command {
            let commands = &mut self.samples[slot];
            *commands = commands.wrapping_add(1);
        }
        if let Command::Prelisten(..) | Command::SeekPrelisten(_) = command {
            self.prelisten = self.prelisten.wrapping_add(1);
        }
        self.waiting.push_back(command);
        self.flush();
    }

    /// To be called often: sends what was kept aside and frees the replaced tracks.
    pub fn update(&mut self) {
        while self.replaced.pop().is_ok() {}
        self.flush();
    }

    fn flush(&mut self) {
        let mut commands = self.commands.lock().unwrap_or_else(PoisonError::into_inner);
        while let Some(command) = self.waiting.pop_front() {
            if let Err(PushError::Full(command)) = commands.push(command) {
                self.waiting.push_front(command);
                break;
            }
        }
    }

    /// Position of a deck in seconds. None while a load or a seek is still on its way:
    /// the deck is about to be elsewhere.
    pub fn position(&self, deck: DeckId) -> Option<f64> {
        let shared = &self.shared.decks[deck as usize];
        let arrived = shared.jumps.load(Acquire) == self.jumps[deck as usize];
        arrived.then(|| f64::from_bits(shared.position.load(Relaxed)))
    }

    /// Whether a deck follows a hand, or a wheel that was let go and is still turning.
    pub fn is_scratching(&self, deck: DeckId) -> bool {
        let shared = &self.shared.decks[deck as usize];
        shared.scratching.load(Relaxed)
    }

    /// Where the prelisten is, in seconds, or None inside if it is over. None while a command is
    /// on its way.
    pub fn prelisten(&self) -> Option<Option<f64>> {
        let progress = self.shared.prelisten.load(Acquire);
        let position = self.shared.prelisten_position.load(Relaxed);
        let has_arrived = progress >> 1 == pack(self.prelisten, false) >> 1;
        has_arrived.then(|| (progress & 1 == 1).then(|| f64::from_bits(position)))
    }

    /// Whether a sound of the sampler is playing. None while a command is on its way.
    pub fn sample_playing(&self, slot: usize) -> Option<bool> {
        let shared = self.shared.samples[slot].load(Relaxed);
        let arrived = shared >> 1 == self.samples[slot] << 1 >> 1;
        arrived.then_some(shared & 1 == 1)
    }

    /// Whether the deck has stopped by itself since the previous call.
    pub fn stopped(&mut self, deck: DeckId) -> bool {
        let stops = self.shared.decks[deck as usize].stops.load(Acquire);
        std::mem::replace(&mut self.stops[deck as usize], stops) != stops
    }

    /// Highest levels since the previous call.
    pub fn take_levels(&self) -> Levels {
        Levels {
            decks: DeckId::ALL.map(|deck| self.shared.decks[deck as usize].level.take()),
            master: self.shared.master_level.take(),
            limiting: self.shared.limiting.swap(false, Relaxed),
        }
    }

    /// Seconds of audio handed to the device so far.
    pub fn seconds(&self) -> f64 {
        self.shared.frames.load(Relaxed) as f64 / f64::from(self.format.sample_rate)
    }

    /// Times the device ran out of audio so far.
    pub fn dropouts(&self) -> u32 {
        self.shared.dropouts.load(Relaxed)
    }

    /// Logs pending errors and returns the first one that stopped the audio.
    pub fn take_fatal_error(&self) -> Option<StreamError> {
        self.errors.try_iter().find(|error| {
            tracing::warn!("audio stream: {}", error.message);
            error.fatal
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(name: &str, is_default: bool) -> Device {
        Device {
            id: name.into(),
            name: name.into(),
            is_default,
        }
    }

    /// Half a second at a constant level.
    fn track() -> Arc<Track> {
        Arc::new(Track::new(vec![[0.5; 2]; 22_050], 44_100))
    }

    /// Plays deck A.
    fn renderer(channels: usize) -> Renderer {
        let (mut producer, commands) = RingBuffer::new(8);
        for command in [
            Command::SetMaster(1.0),
            Command::Load(DeckId::A, track()),
            Command::SetPlaying(DeckId::A, true),
        ] {
            producer.push(command).unwrap();
        }
        Renderer {
            engine: Engine::new(44_100),
            commands,
            replaced: RingBuffer::new(8).0,
            tap: Tap::new(RingBuffer::new(1).0),
            channels,
            shared: Arc::default(),
        }
    }

    #[test]
    fn a_recording_has_an_end_even_if_it_never_began() {
        let backend = Manual::default();
        let mut output = Output::open(&backend, &device("Manual", true), Vec::new()).unwrap();
        for blocks in [0, 1, 0] {
            let mut queue = output.start_recording().unwrap();
            assert!(output.start_recording().is_none());
            for _ in 0..blocks {
                backend.play();
            }
            output.stop_recording();
            backend.play();
            backend.play();
            let mut frames = 0;
            while !matches!(queue.pop().unwrap(), Recorded::End) {
                frames += 1;
            }
            assert_eq!(frames, blocks * 441);
            assert!(queue.is_empty());
            output.recording_ended(queue);
        }
    }

    /// A backend whose device only plays when told.
    #[derive(Default)]
    struct Manual(std::cell::RefCell<Option<Renderer>>);

    struct ManualStream;

    impl Stream for ManualStream {}

    impl Backend for Manual {
        fn devices(&self) -> Result<Vec<Device>> {
            Ok(vec![device("Manual", true)])
        }

        fn look(&self) -> Receiver<Result<Vec<Device>>> {
            unreachable!("nobody looks for it")
        }

        fn format(&self, _: &Device) -> Result<Format> {
            Ok(Format {
                sample_rate: 44_100,
                channels: 2,
            })
        }

        fn start(&self, _: &Device, _: Format, r: Renderer, _: Events) -> Result<Box<dyn Stream>> {
            *self.0.borrow_mut() = Some(r);
            Ok(Box::new(ManualStream))
        }
    }

    impl Manual {
        fn play(&self) {
            let mut samples = vec![0.0; 2 * 441];
            self.0.borrow_mut().as_mut().unwrap().render(&mut samples);
        }
    }

    #[test]
    fn replaced_tracks_are_freed_by_update_even_if_there_are_many() {
        let backend = Manual::default();
        let mut output = Output::open(&backend, &device("Manual", true), Vec::new()).unwrap();
        let first = track();
        output.send(Command::Load(DeckId::A, first.clone()));
        for _ in 0..3 * COMMAND_QUEUE {
            output.send(Command::Load(DeckId::A, track()));
        }
        assert_eq!(output.position(DeckId::A), None);

        // The audio thread only hands the track back...
        backend.play();
        assert_eq!(Arc::strong_count(&first), 2);
        // ...and here it is freed.
        for _ in 0..10 {
            output.update();
            backend.play();
        }
        assert_eq!(Arc::strong_count(&first), 1);
        assert_eq!(output.position(DeckId::A), Some(0.0));
    }

    #[test]
    fn the_position_waits_for_the_seek() {
        let backend = Manual::default();
        let mut output = Output::open(&backend, &device("Manual", true), Vec::new()).unwrap();
        output.send(Command::Load(DeckId::A, track()));
        backend.play();
        assert_eq!(output.position(DeckId::A), Some(0.0));
        output.send(Command::Seek(DeckId::A, 0.25));
        assert_eq!(output.position(DeckId::A), None);
        backend.play();
        assert_eq!(output.position(DeckId::A), Some(0.25));
    }

    #[test]
    fn a_stop_is_told_once() {
        let backend = Manual::default();
        let mut output = Output::open(&backend, &device("Manual", true), Vec::new()).unwrap();
        output.send(Command::Load(DeckId::A, track()));
        output.send(Command::SetPlaying(DeckId::A, true));
        backend.play();
        assert!(!output.stopped(DeckId::A));
        for _ in 0..60 {
            backend.play();
        }
        assert!(output.stopped(DeckId::A));
        assert!(!output.stopped(DeckId::A));
        assert!(!output.stopped(DeckId::B));
    }

    #[test]
    fn a_sample_is_followed_from_command_to_command() {
        let backend = Manual::default();
        let mut output = Output::open(&backend, &device("Manual", true), Vec::new()).unwrap();
        assert_eq!(output.sample_playing(2), Some(false));
        output.send(Command::LoadSample(2, Some(track())));
        output.send(Command::PlaySample(2, false));
        assert_eq!(output.sample_playing(2), None);
        backend.play();
        assert_eq!(output.sample_playing(2), Some(true));
        output.send(Command::StopSample(2));
        assert_eq!(output.sample_playing(2), None);
        backend.play();
        assert_eq!(output.sample_playing(2), Some(false));
        // To its end.
        output.send(Command::PlaySample(2, false));
        for _ in 0..51 {
            backend.play();
        }
        assert_eq!(output.sample_playing(2), Some(false));
        assert_eq!(output.sample_playing(3), Some(false));
    }

    #[test]
    fn a_peak_keeps_the_highest_level_until_read() {
        let peak = Peak::default();
        for level in [0.1, 0.7, 0.0, 0.3] {
            peak.raise(level);
        }
        assert_eq!(peak.take(), 0.7);
        assert_eq!(peak.take(), 0.0);
    }

    #[test]
    fn prefers_console_then_default_then_first() {
        let speakers = device("Speakers", false);
        let monitor = device("Monitor", true);
        let console = device("Speakers (2- MixTrack Platinum FX)", false);

        let all = [speakers.clone(), monitor.clone(), console];
        assert_eq!(preferred(&all), Some(2));
        assert_eq!(preferred(&[speakers.clone(), monitor]), Some(1));
        assert_eq!(preferred(&[speakers.clone(), speakers]), Some(0));
        assert_eq!(preferred(&[]), None);
    }

    #[test]
    fn master_goes_to_the_first_two_channels_only() {
        let mut renderer = renderer(4);
        let mut samples = vec![1.0; 4 * 441];
        renderer.render(&mut samples);

        assert!(samples.chunks(4).any(|f| f[0] != 0.0));
        for frame in samples.chunks(4) {
            assert_eq!(frame[0], frame[1]);
            assert_eq!(frame[2..], [0.0, 0.0]);
        }
        assert_eq!(renderer.shared.frames.load(Relaxed), 441);
    }

    #[test]
    fn a_mono_device_gets_the_left_channel() {
        let mut samples = vec![0.0; 441];
        renderer(1).render(&mut samples);
        assert!(samples.iter().any(|s| *s != 0.0));
    }
}
