//! Runs the whole app without a window or a sound card.

use std::cell::{Cell, RefCell};
use std::f64::consts::TAU;
use std::io::{self, Seek, SeekFrom, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use eframe::egui::{self, Color32, Pos2, Rect, Shape, accesskit::Role, pos2};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use looped::app::{App, WINDOW_SIZE};
use looped::audio::{Backend, Device, Events, Format, Renderer, Stream, StreamError};
use looped::console::{Midi, Port, Receive};
use looped::database::Database;
use looped::desktop::{Desktop, Moment};
use looped::library::Places;
use looped::recorder::{Disk, File};
use looped::settings::Settings;
use looped::updates::Updates;
use looped::waveform_view::POSITION_COLOUR;

use crate::files::{AudioFile, new_path};

pub const CONSOLE: &str = "Speakers (2- MixTrack Platinum FX)";
/// Another model, with two decks and no screens.
pub const PRO_FX: &str = "Speakers (2- MixTrack Pro FX)";
pub const MONITOR: &str = "Monitor";
pub const SAMPLE_RATE: u32 = 44_100;
/// About three points of the window, compared to the width of a large waveform.
pub const CLOSE: f32 = 0.0035;

struct Playing {
    device: String,
    renderer: Renderer,
    events: Events,
}

#[derive(Default)]
struct State {
    /// The first one is the system default.
    devices: Vec<String>,
    broken: bool,
    playing: Option<Playing>,
}

/// Sound cards that exist only in memory. Clones share the same state.
#[derive(Clone, Default)]
struct FakeAudio(Rc<RefCell<State>>);

/// Like a real stream, it stops when dropped.
struct FakeStream(FakeAudio);

impl Stream for FakeStream {}

impl Drop for FakeStream {
    fn drop(&mut self) {
        self.0.0.borrow_mut().playing = None;
    }
}

/// The consoles have 4 channels, every other device 2.
fn channels(name: &str) -> usize {
    if [CONSOLE, PRO_FX].contains(&name) {
        4
    } else {
        2
    }
}

impl Backend for FakeAudio {
    fn devices(&self) -> Result<Vec<Device>> {
        let state = self.0.borrow();
        let devices = state
            .devices
            .iter()
            .enumerate()
            .map(|(index, name)| Device {
                id: name.clone(),
                name: name.clone(),
                is_default: index == 0,
            });
        Ok(devices.collect())
    }

    fn look(&self) -> Receiver<Result<Vec<Device>>> {
        let (sender, answer) = channel();
        sender.send(self.devices()).unwrap();
        answer
    }

    fn format(&self, device: &Device) -> Result<Format> {
        Ok(Format {
            sample_rate: SAMPLE_RATE,
            channels: channels(&device.name),
        })
    }

    fn start(
        &self,
        device: &Device,
        _format: Format,
        renderer: Renderer,
        events: Events,
    ) -> Result<Box<dyn Stream>> {
        let mut state = self.0.borrow_mut();
        if state.broken {
            bail!("device busy");
        }
        assert!(state.playing.is_none(), "two streams open at once");
        state.playing = Some(Playing {
            device: device.id.clone(),
            renderer,
            events,
        });
        Ok(Box::new(FakeStream(self.clone())))
    }
}

/// Where the window is on the fake screen.
const WINDOW_CORNER: Pos2 = pos2(300.0, 200.0);

thread_local! {
    /// Minutes since 21:00 of a Monday. Each test has its own, for all its apps.
    static CLOCK: Cell<i64> = const { Cell::new(0) };
}

/// The releases of looped, as the program sees them.
#[derive(Default)]
pub struct FakeUpdates {
    pub is_installed: AtomicBool,
    /// The newer version, if there is one.
    pub version: Mutex<Option<String>>,
    /// There is no network.
    pub is_offline: AtomicBool,
    /// Answers wait until it is not any more.
    pub is_slow: AtomicBool,
    pub checks: AtomicU32,
    pub downloads: AtomicU32,
    pub installs: AtomicU32,
}

impl FakeUpdates {
    fn answer(&self) -> Result<()> {
        while self.is_slow.load(Relaxed) {
            std::thread::sleep(Duration::from_millis(1));
        }
        if self.is_offline.load(Relaxed) {
            bail!("no network");
        }
        Ok(())
    }
}

impl Updates for FakeUpdates {
    fn is_installed(&self) -> bool {
        self.is_installed.load(Relaxed)
    }

    fn check(&self) -> Result<Option<String>> {
        self.checks.fetch_add(1, Relaxed);
        self.answer()?;
        Ok(self.version.lock().unwrap().clone())
    }

    fn download(&self) -> Result<()> {
        self.downloads.fetch_add(1, Relaxed);
        self.answer()
    }

    fn install(&self) -> Result<()> {
        self.installs.fetch_add(1, Relaxed);
        Ok(())
    }
}

/// Those of this test, for all its apps.
pub fn updates() -> Arc<FakeUpdates> {
    thread_local! {
        static UPDATES: Arc<FakeUpdates> = Arc::default();
    }
    UPDATES.with(Arc::clone)
}

/// Moves the clock of the computer forward, but not that of the window.
pub fn pass_minutes(minutes: i64) {
    CLOCK.set(CLOCK.get() + minutes);
}

/// Answers for the user and the operating system.
#[derive(Clone, Default)]
struct FakeDesktop {
    /// What the dialogs to choose a folder or a file return.
    choice: Rc<RefCell<Option<PathBuf>>>,
    pointer: Rc<RefCell<Option<Pos2>>>,
    /// The folders that were opened.
    shown: Rc<RefCell<Vec<PathBuf>>>,
}

impl Desktop for FakeDesktop {
    fn pick_folder(&self) -> Receiver<Option<PathBuf>> {
        let (sender, answer) = channel();
        sender.send(self.choice.borrow().clone()).unwrap();
        answer
    }

    fn pick_file(&self) -> Receiver<Option<PathBuf>> {
        self.pick_folder()
    }

    fn show_folder(&self, folder: &Path) {
        self.shown.borrow_mut().push(folder.into());
    }

    fn pointer(&self) -> Option<Pos2> {
        *self.pointer.borrow()
    }

    fn now(&self) -> Moment {
        let minutes = CLOCK.get();
        let (day, minute) = (
            28 + (minutes + 21 * 60) / 1_440,
            (minutes + 21 * 60) % 1_440,
        );
        Moment {
            seconds: 1_800_000_000 + minutes * 60,
            text: format!("2026-12-{day} {:02}:{:02}", minute / 60, minute % 60),
        }
    }
}

/// Real files in a folder of the test, on a disk with every possible fault. The clock always
/// says the same time.
#[derive(Clone)]
pub struct FakeDisk {
    pub folder: PathBuf,
    pub faults: Arc<Faults>,
}

pub struct Faults {
    /// Writing waits until it is not any more.
    pub is_stuck: AtomicBool,
    /// Bytes that still fit.
    pub room: AtomicU64,
    /// Of a file, in bytes.
    pub largest: AtomicU32,
}

struct FakeFile(std::fs::File, Arc<Faults>);

impl Disk for FakeDisk {
    fn folder(&self) -> &Path {
        &self.folder
    }

    fn now(&self) -> String {
        "2026-12-28 21.30.05".into()
    }

    fn create(&self, path: &Path) -> io::Result<Box<dyn File>> {
        let file = std::fs::File::create_new(path)?;
        Ok(Box::new(FakeFile(file, self.faults.clone())))
    }

    fn largest(&self) -> u32 {
        self.faults.largest.load(Relaxed)
    }
}

impl Write for FakeFile {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        while self.1.is_stuck.load(Relaxed) {
            std::thread::sleep(Duration::from_millis(1));
        }
        // What is already there can be written again.
        if self.0.stream_position()? == self.0.metadata()?.len() {
            let room = self.1.room.load(Relaxed);
            if room == 0 {
                return Err(io::ErrorKind::StorageFull.into());
            }
            let written = self.0.write(&bytes[..bytes.len().min(room as usize)])?;
            self.1.room.fetch_sub(written as u64, Relaxed);
            return Ok(written);
        }
        self.0.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl Seek for FakeFile {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.0.seek(to)
    }
}

impl File for FakeFile {
    fn save(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct ConsoleState {
    present: bool,
    /// The name of its port. None for that of `CONSOLE`.
    name: Option<&'static str>,
    /// Another program is using it.
    busy: bool,
    /// Takes the messages to the app.
    receive: Option<Receive>,
    /// What it answers when asked for its positions.
    positions: Vec<[u8; 3]>,
    received: Vec<Vec<u8>>,
}

impl ConsoleState {
    fn is_there(&self, name: &str) -> bool {
        let own = self.name.unwrap_or(CONSOLE);
        self.present && own.to_lowercase().contains(name)
    }
}

/// The controls of a console that exists only in memory. Clones share the same state.
#[derive(Clone, Default)]
struct FakeMidi(Rc<RefCell<ConsoleState>>);

struct FakePort(FakeMidi);

impl Midi for FakeMidi {
    fn connect(&self, name: &str, receive: Receive) -> Result<Option<Box<dyn Port>>> {
        let mut state = self.0.borrow_mut();
        if !state.is_there(name) {
            return Ok(None);
        }
        if state.busy {
            bail!("port in use");
        }
        assert!(state.receive.is_none(), "connected twice");
        state.receive = Some(receive);
        Ok(Some(Box::new(FakePort(self.clone()))))
    }

    fn is_present(&self, name: &str) -> bool {
        self.0.borrow().is_there(name)
    }
}

impl FakeMidi {
    /// Something happens on the console.
    fn transmit<'a>(&self, messages: impl IntoIterator<Item = &'a [u8]>) {
        let receive = self.0.borrow_mut().receive.take();
        let mut receive = receive.expect("console not connected");
        messages.into_iter().for_each(&mut receive);
        self.0.borrow_mut().receive = Some(receive);
    }
}

impl Port for FakePort {
    /// Like the real one, it may not notice that the console is gone.
    fn send(&mut self, message: &[u8]) -> Result<()> {
        let mut state = self.0.0.borrow_mut();
        state.received.push(message.to_vec());
        if message == [0xF0, 0x00, 0x20, 0x7F, 0x03, 0x01, 0xF7] {
            let positions = state.positions.clone();
            drop(state);
            self.0
                .transmit(positions.iter().map(|message| &message[..]));
        }
        Ok(())
    }
}

impl Drop for FakePort {
    fn drop(&mut self) {
        self.0.0.borrow_mut().receive = None;
    }
}

#[derive(Debug)]
struct DroppedPath(PathBuf);

impl egui::DroppedFile for DroppedPath {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        Err("the application reads files from their path".into())
    }
}

/// The app as a user sees it, plus what comes out of the sound card.
pub struct TestApp {
    window: Harness<'static, App>,
    audio: FakeAudio,
    desktop: FakeDesktop,
    midi: FakeMidi,
    pub disk: FakeDisk,
    /// Deleted with the app, like that of the recordings.
    _data: Option<AudioFile>,
    _recordings: AudioFile,
}

impl TestApp {
    pub fn start(devices: &[&str]) -> Self {
        Self::launch(devices, false, FakeMidi::default(), None)
    }

    /// Every device refuses to open.
    pub fn start_with_broken_devices(devices: &[&str]) -> Self {
        Self::launch(devices, true, FakeMidi::default(), None)
    }

    /// With a console, and the library that is in those places.
    pub fn start_with_library(places: &Places) -> Self {
        let midi = FakeMidi::default();
        midi.0.borrow_mut().present = true;
        let mut app = Self::launch(&[CONSOLE], false, midi, Some(places));
        app.wait_for_library();
        app
    }

    /// With these sound cards and what is remembered in those places. With `positions` there
    /// are the controls of the console too.
    pub fn open(devices: &[&str], places: &Places, positions: Option<&[[u8; 3]]>) -> Self {
        let midi = FakeMidi::default();
        midi.0.borrow_mut().present = positions.is_some();
        midi.0.borrow_mut().positions = positions.unwrap_or_default().to_vec();
        Self::launch(devices, false, midi, Some(places))
    }

    /// Whether the devices refuse to open, from now on.
    pub fn set_broken(&mut self, broken: bool) {
        self.audio.0.borrow_mut().broken = broken;
    }

    /// The whole console is there: its controls and its sound card. When asked for its
    /// positions it answers with `positions`.
    pub fn start_with_console(positions: &[[u8; 3]]) -> Self {
        let midi = FakeMidi::default();
        midi.0.borrow_mut().present = true;
        midi.0.borrow_mut().positions = positions.to_vec();
        Self::launch(&[MONITOR, CONSOLE], false, midi, None)
    }

    /// Only a console with this name, controls and sound card.
    pub fn start_with_model(name: &'static str) -> Self {
        let midi = FakeMidi::default();
        midi.0.borrow_mut().present = true;
        midi.0.borrow_mut().name = Some(name);
        Self::launch(&[name], false, midi, None)
    }

    /// From now on this is the console whose cable is moved by `set_console`.
    pub fn set_model(&mut self, name: &'static str) {
        self.midi.0.borrow_mut().name = Some(name);
    }

    fn launch(devices: &[&str], broken: bool, midi: FakeMidi, places: Option<&Places>) -> Self {
        Self::launch_for(devices, broken, midi, places, false)
    }

    /// With the console, as whoever opens looped for the first time sees it.
    pub fn first_start(places: &Places) -> Self {
        let midi = FakeMidi::default();
        midi.0.borrow_mut().present = true;
        Self::launch_for(&[CONSOLE], false, midi, Some(places), true)
    }

    fn launch_for(
        devices: &[&str],
        broken: bool,
        midi: FakeMidi,
        places: Option<&Places>,
        is_first: bool,
    ) -> Self {
        // Without a library, an empty folder of its own.
        let data = places.is_none().then(|| new_path("data"));
        let places = places.cloned().unwrap_or_else(|| {
            let folder = data.as_deref().unwrap();
            Places {
                serato: folder.join("serato"),
                data: folder.join("looped"),
            }
        });
        if !is_first {
            prepare(&places.data);
        }
        let recordings = new_path("recordings");
        let disk = FakeDisk {
            folder: recordings.to_path_buf(),
            faults: Arc::new(Faults {
                is_stuck: false.into(),
                room: u64::MAX.into(),
                largest: u32::MAX.into(),
            }),
        };
        let audio = FakeAudio::default();
        let desktop = FakeDesktop::default();
        audio.0.borrow_mut().broken = broken;
        let mut app = Self {
            window: {
                let audio = audio.clone();
                let desktop = desktop.clone();
                let midi = midi.clone();
                let disk = Arc::new(disk.clone());
                audio.0.borrow_mut().devices = devices.iter().map(|d| d.to_string()).collect();
                Harness::builder()
                    .with_size(WINDOW_SIZE)
                    .with_step_dt(1.0 / 60.0)
                    .build_eframe(move |creation| {
                        App::new(
                            &creation.egui_ctx,
                            Box::new(audio),
                            Box::new(desktop),
                            Box::new(midi),
                            disk,
                            updates(),
                            places,
                        )
                    })
            },
            audio,
            desktop,
            midi,
            disk,
            _data: data,
            _recordings: recordings,
        };
        let window = egui::Rect::from_min_size(WINDOW_CORNER, WINDOW_SIZE.into());
        let viewport = app
            .window
            .input_mut()
            .viewports
            .entry(egui::ViewportId::ROOT);
        viewport.or_default().inner_rect = Some(window);
        app.update();
        if app._data.is_some() {
            // Tests without data of their own compare the sound with that of their files, so
            // they want them as they are. What it does is in `key_and_loudness.rs`.
            app.click("Auto gain");
        }
        app
    }

    /// Plugs in the controls of the console, or pulls out their cable.
    pub fn set_console(&mut self, present: bool) {
        self.midi.0.borrow_mut().present = present;
    }

    pub fn set_console_busy(&mut self, busy: bool) {
        self.midi.0.borrow_mut().busy = busy;
    }

    /// Something is touched on the console, but the window has not reacted yet.
    pub fn send_from_console(&mut self, messages: &[&[u8]]) {
        self.midi.transmit(messages.iter().copied());
    }

    /// Something is touched on the console.
    pub fn console(&mut self, messages: &[[u8; 3]]) {
        let messages: Vec<&[u8]> = messages.iter().map(|message| &message[..]).collect();
        self.send_from_console(&messages);
        self.update();
    }

    /// Everything sent to the console since the last call.
    pub fn sent_to_console(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.midi.0.borrow_mut().received)
    }

    /// Closes the program, and looks at what it has left on the disk.
    pub fn quit_and<R>(self, look: impl FnOnce() -> R) -> R {
        let Self {
            window,
            _recordings: files,
            ..
        } = self;
        drop(window);
        let seen = look();
        drop(files);
        seen
    }

    /// Closes the program. Returns the last messages sent to the console.
    pub fn quit(self) -> Vec<Vec<u8>> {
        let midi = self.midi.clone();
        midi.0.borrow_mut().received.clear();
        drop(self);
        midi.0.take().received
    }

    /// Lets sound and program go on with the window minimised: nothing is drawn, and its
    /// clock stands still.
    pub fn play_along_minimised(&mut self, seconds: f32) -> Vec<f32> {
        let context = self.window.ctx.clone();
        let mut frame = eframe::Frame::_new_kittest();
        let mut heard = Vec::new();
        let start = Instant::now();
        while start.elapsed().as_secs_f32() < seconds {
            let before = Instant::now();
            std::thread::sleep(Duration::from_millis(5));
            eframe::App::logic(self.window.state_mut(), &context, &mut frame);
            heard.extend(&self.listen_for(before.elapsed().as_secs_f32())[0]);
        }
        heard
    }

    /// Drops a file on a deck, which must be the chosen one of its side, without waiting for it.
    pub fn start_loading(&mut self, deck: &str, file: &Path) {
        let is_left = matches!(deck, "A" | "C");
        self.start_dropping(file, if is_left { 0.25 } else { 0.75 });
    }

    pub fn load(&mut self, deck: &str, file: &Path) {
        self.start_loading(deck, file);
        self.wait_for_loading();
    }

    /// Presses Add folder and chooses one, or changes their mind.
    pub fn add_folder(&mut self, folder: Option<&Path>) {
        *self.desktop.choice.borrow_mut() = folder.map(Into::into);
        self.click("Add folder");
        self.wait_for_library();
    }

    /// Presses a button that asks for a file, and chooses one.
    pub fn choose_file(&mut self, button: &str, file: &Path) {
        *self.desktop.choice.borrow_mut() = Some(file.into());
        self.click(button);
        self.wait_while("Loading...");
    }

    /// Presses a button that asks for a folder, and chooses one or changes their mind.
    pub fn choose_folder(&mut self, button: &str, folder: Option<&Path>) {
        *self.desktop.choice.borrow_mut() = folder.map(Into::into);
        self.click(button);
        self.update();
    }

    /// Whether the program has asked to be closed.
    pub fn is_closing(&self) -> bool {
        let output = self.window.output();
        let commands = output
            .viewport_output
            .values()
            .flat_map(|view| &view.commands);
        commands
            .into_iter()
            .any(|command| *command == egui::ViewportCommand::Close)
    }

    pub fn press_key(&mut self, key: egui::Key) {
        self.window.key_press(key);
        self.update();
    }

    pub fn wait_for_library(&mut self) {
        let start = Instant::now();
        self.update();
        while self.shows("Reading...") {
            assert!(start.elapsed() < Duration::from_secs(30), "still reading");
            std::thread::sleep(Duration::from_millis(1));
            self.update();
        }
    }

    /// Loads a file and waits until its beats are known.
    pub fn load_with_beats(&mut self, deck: &str, file: &Path) {
        self.load(deck, file);
        self.wait_while("Looking for the beat...");
    }

    pub fn wait_until(&mut self, text: &str) {
        let start = Instant::now();
        while !self.shows(text) {
            assert!(start.elapsed() < Duration::from_secs(30), "no {text}");
            std::thread::sleep(Duration::from_millis(1));
            self.update();
        }
    }

    /// What is written in a field.
    pub fn field(&self, name: &str) -> String {
        let field = self.window.get_by_role_and_label(Role::TextInput, name);
        field.value().unwrap_or_default()
    }

    pub fn wait_while(&mut self, text: &str) {
        let start = Instant::now();
        while self.shows(text) {
            assert!(start.elapsed() < Duration::from_secs(60), "still {text}");
            std::thread::sleep(Duration::from_millis(1));
            self.update();
        }
    }

    /// The tracks listed in the library, those in sight.
    pub fn listed(&self) -> Vec<String> {
        let rows = self.window.query_all_by_role(Role::ListItem);
        rows.map(|row| row.accesskit_node().label().unwrap())
            .collect()
    }

    /// The track selected in the library, if it is in sight.
    pub fn selected(&self) -> Option<String> {
        let mut rows = self.window.query_all_by_role(Role::ListItem);
        let row = rows
            .find(|row| row.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True))?;
        row.accesskit_node().label()
    }

    /// The source chosen in the library.
    pub fn source(&self) -> String {
        let mut buttons = self.window.query_all_by_role(Role::Button);
        let is_source = |label: &str| label.ends_with(')') && label.contains(" (");
        let chosen = buttons.find(|button| {
            let node = button.accesskit_node();
            node.label().is_some_and(|label| is_source(&label))
                && node.toggled() == Some(egui::accesskit::Toggled::True)
        });
        chosen.expect("no source").accesskit_node().label().unwrap()
    }

    pub fn press_key_with(&mut self, modifiers: egui::Modifiers, key: egui::Key) {
        self.window.key_press_modifiers(modifiers, key);
        self.update();
    }

    pub fn key_down(&mut self, key: egui::Key) {
        self.window.key_down(key);
        self.update();
    }

    pub fn key_down_with(&mut self, modifiers: egui::Modifiers, key: egui::Key) {
        self.window.key_down_modifiers(modifiers, key);
        self.update();
    }

    pub fn key_up(&mut self, key: egui::Key) {
        self.window.key_up(key);
        self.update();
    }

    /// Presses a key by its place, and writes what is printed on it, both at once as the system
    /// does.
    pub fn key_that_writes(&mut self, place: egui::Key, text: &str) {
        let key = |pressed| egui::Event::Key {
            key: place,
            physical_key: Some(place),
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let events = [key(true), egui::Event::Text(text.into()), key(false)];
        self.window.input_mut().events.extend(events);
        self.update();
    }

    /// Presses a key that says something and is where another one usually is.
    pub fn key_at(&mut self, key: egui::Key, place: egui::Key) {
        for pressed in [true, false] {
            self.window.event(egui::Event::Key {
                key,
                physical_key: Some(place),
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
        self.update();
    }

    /// Writes where the user is writing.
    pub fn write_text(&mut self, text: &str) {
        self.window.event(egui::Event::Text(text.into()));
        self.update();
    }

    /// Waits over something until its hint appears.
    pub fn move_mouse_over(&mut self, label: &str) {
        let point = self.window.get_by_label(label).rect().center();
        self.window.hover_at(point);
        self.wait_seconds(1);
    }

    pub fn search(&mut self, text: &str) {
        let field = self.window.get_by_role_and_label(Role::TextInput, "Search");
        field.focus();
        self.update();
        let everything = egui::Modifiers::COMMAND;
        self.window.key_press_modifiers(everything, egui::Key::A);
        self.window.key_press(egui::Key::Delete);
        self.window.event(egui::Event::Text(text.into()));
        self.update();
    }

    /// Drags a track of the library to a point of the window, from 0 to 1 across, and as
    /// far down as the top of a control.
    pub fn drag_track(&mut self, track: &str, across: f32, beside: &str) {
        let from = self.window.get_by_label(track).rect().center();
        let height = self.window.get_by_label(beside).rect().center().y;
        let to = pos2(WINDOW_SIZE[0] * across, height);
        self.window.hover_at(from);
        self.window.drag_at(from);
        self.update();
        self.window.hover_at(from + (to - from) / 2.0);
        self.update();
        self.window.hover_at(to);
        self.update();
        self.window.drop_at(to);
        self.update();
    }

    /// Drops a file at a point of the window, from 0, left, to 1, right.
    pub fn drop_file(&mut self, file: &Path, across: f32) {
        self.start_dropping(file, across);
        self.wait_for_loading();
    }

    /// Drops a file on a slot of the sampler, and waits for it.
    pub fn drop_on(&mut self, label: &str, file: &Path) {
        let point = self.window.get_by_label(label).rect().center();
        self.drop_at(file, point);
        self.wait_while("Loading...");
    }

    /// Drops a file on a deck where the last one was dropped.
    pub fn drop_there_again(&mut self, file: &Path) {
        let point = self.desktop.pointer.borrow().unwrap() - WINDOW_CORNER;
        self.drop_at(file, point.to_pos2());
        self.wait_for_loading();
    }

    fn start_dropping(&mut self, file: &Path, across: f32) {
        self.drop_at(file, pos2(WINDOW_SIZE[0] * across, 300.0));
    }

    fn drop_at(&mut self, file: &Path, point: Pos2) {
        *self.desktop.pointer.borrow_mut() = Some(WINDOW_CORNER + point.to_vec2());
        let dropped = Arc::new(DroppedPath(file.into()));
        self.window.input_mut().dropped_files.push(dropped);
        self.update();
    }

    pub fn is_loading(&self) -> bool {
        self.shows("Loading ")
    }

    pub fn wait_for_loading(&mut self) {
        let start = Instant::now();
        while self.is_loading() {
            assert!(start.elapsed() < Duration::from_secs(30), "still loading");
            std::thread::sleep(Duration::from_millis(1));
            self.update();
        }
    }

    /// Lets the window react to what happened.
    pub fn update(&mut self) {
        self.window.run_steps(3);
    }

    /// Turns a knob by dragging it up, or down if negative. 200 points go from one end to
    /// the other.
    pub fn turn(&mut self, name: &str, points: f32) {
        let to = self.hold_knob(name, points);
        self.window.drop_at(to);
        self.update();
    }

    /// The same, without letting it go. Returns where the hand is.
    pub fn hold_knob(&mut self, name: &str, points: f32) -> Pos2 {
        let knob = self.window.get_by_role_and_label(Role::Slider, name).rect();
        let (from, to) = (knob.center(), knob.center() - egui::vec2(0.0, points));
        self.window.hover_at(from);
        self.window.drag_at(from);
        self.update();
        // By hand it is never a single movement.
        for step in 1..=10 {
            self.window
                .hover_at(from + (to - from) * step as f32 / 10.0);
            self.window.step();
        }
        self.update();
        to
    }

    /// Lets go of what is held, and goes away.
    pub fn let_go(&mut self) {
        let corner = pos2(1.0, 1.0);
        self.window.hover_at(corner);
        self.window.drop_at(corner);
        self.update();
    }

    pub fn hover_knob(&mut self, name: &str) {
        let knob = self.window.get_by_role_and_label(Role::Slider, name).rect();
        self.window.hover_at(knob.center());
        self.update();
    }

    /// Position of a knob.
    pub fn knob(&self, name: &str) -> f64 {
        let knob = self.window.get_by_role_and_label(Role::Slider, name);
        knob.accesskit_node().numeric_value().unwrap()
    }

    /// What is written beside a knob.
    pub fn knob_text(&self, name: &str) -> String {
        let knob = self.window.get_by_role_and_label(Role::Slider, name);
        knob.value().unwrap()
    }

    /// Two quick clicks in the middle of a fader or a knob.
    pub fn double_click(&mut self, name: &str) {
        // Too close to an earlier one, it would count as a triple click.
        self.wait_seconds(1);
        for _ in 0..2 {
            let control = self.window.get_by_role_and_label(Role::Slider, name);
            let point = control.rect().center();
            self.window.hover_at(point);
            self.window.drag_at(point);
            self.window.step();
            self.window.drop_at(point);
            self.window.step();
        }
        self.update();
    }

    /// Value of the tempo fader, in percent.
    pub fn tempo(&self, deck: &str) -> f64 {
        let name = format!("Tempo {deck}");
        let fader = self.window.get_by_label(&name);
        fader.accesskit_node().numeric_value().unwrap()
    }

    pub fn click(&mut self, label: &str) {
        self.window.get_by_label(label).click();
        self.update();
    }

    /// Whether a control ends before another one begins, from left to right.
    pub fn is_left_of(&self, label: &str, other: &str) -> bool {
        self.place(label).right() < self.place(other).left()
    }

    /// The same, from top to bottom.
    pub fn is_above(&self, label: &str, other: &str) -> bool {
        self.place(label).bottom() <= self.place(other).top()
    }

    /// Of a control or, if there is none with this name, of a text.
    fn place(&self, name: &str) -> Rect {
        let mut nodes: Vec<_> = self.window.query_all_by_label(name).collect();
        if nodes.len() > 1 {
            nodes.retain(|node| node.accesskit_node().role() != Role::Label);
        }
        nodes.first().expect("nothing with this name").rect()
    }

    /// In points.
    pub fn height(&self, label: &str) -> f32 {
        self.window.get_by_label(label).rect().height()
    }

    pub fn right_click(&mut self, label: &str) {
        self.window.get_by_label(label).click_secondary();
        self.update();
    }

    /// Shows columns of the library, or hides those that are there.
    pub fn choose_columns(&mut self, names: &[&str]) {
        self.right_click("Key");
        for name in names {
            let choice = self.window.get_by_role_and_label(Role::CheckBox, name);
            choice.click();
            self.update();
        }
        self.press_key(egui::Key::Escape);
    }

    /// Writes in the field that has a name, after what is there.
    pub fn write(&mut self, field: &str, text: &str) {
        let field = self.window.get_by_role_and_label(Role::TextInput, field);
        field.focus();
        self.update();
        self.window.event(egui::Event::Text(text.into()));
        self.update();
    }

    /// Clicks without letting any time pass.
    pub fn tap(&mut self, label: &str) {
        self.window.get_by_label(label).click();
        self.window.run_steps(1);
    }

    pub fn choose_device(&mut self, name: &str) {
        self.window.get_by_role(Role::ComboBox).click();
        self.update();
        self.window
            .get_by_role_and_label(Role::Button, name)
            .click();
        self.update();
    }

    /// Drags a fader with the mouse: 0 is the bottom or left end, 1 the opposite one.
    pub fn drag(&mut self, name: &str, position: f32) {
        let fader = self.window.get_by_role_and_label(Role::Slider, name).rect();
        let target = self.point_on_fader(name, position);
        self.window.drag_at(fader.center());
        self.update();
        self.window.hover_at(target);
        self.update();
        self.window.drop_at(target);
        self.update();
    }

    /// A single click on a fader, away from its handle.
    pub fn click_fader(&mut self, name: &str, position: f32) {
        let target = self.point_on_fader(name, position);
        self.window.drag_at(target);
        self.update();
        self.window.drop_at(target);
        self.update();
    }

    fn point_on_fader(&self, name: &str, position: f32) -> Pos2 {
        let fader = self.window.get_by_role_and_label(Role::Slider, name).rect();
        if fader.width() > fader.height() {
            pos2(
                past_ends(fader.left(), fader.right(), position),
                fader.center().y,
            )
        } else {
            pos2(
                fader.center().x,
                past_ends(fader.bottom(), fader.top(), position),
            )
        }
    }

    /// Holds the mouse button down on the whole track, from 0, the start, to 1, the end.
    pub fn press(&mut self, name: &str, along: f32) {
        self.window.drag_at(self.point_along(name, along));
        self.update();
    }

    /// Moves the mouse without touching its button.
    pub fn hover(&mut self, name: &str, along: f32) {
        self.window.hover_at(self.point_along(name, along));
        self.update();
    }

    pub fn release(&mut self, name: &str, along: f32) {
        self.window.drop_at(self.point_along(name, along));
        self.update();
    }

    fn point_along(&self, name: &str, along: f32) -> Pos2 {
        let rect = self.window.get_by_label(name).rect();
        rect.left_center() + egui::vec2(rect.width() * along, 0.0)
    }

    /// A point of something round, at some turns clockwise from its top and at a distance from
    /// its centre, which is 1 on its edge.
    pub fn around(&self, name: &str, turns: f64, far: f32) -> Pos2 {
        let rect = self.window.get_by_label(name).rect();
        let (sin, cos) = (turns * std::f64::consts::TAU).sin_cos();
        rect.center() + egui::vec2(sin as f32, -cos as f32) * rect.width() / 2.0 * far
    }

    /// Moves the mouse to a point, and draws the window once.
    pub fn move_mouse(&mut self, point: Pos2) {
        self.window.hover_at(point);
        self.window.step();
    }

    /// Presses the button of the mouse at a point.
    pub fn mouse_down(&mut self, point: Pos2) {
        self.window.hover_at(point);
        self.window.drag_at(point);
        self.window.step();
    }

    pub fn mouse_up(&mut self, point: Pos2) {
        self.window.drop_at(point);
        self.window.step();
    }

    /// Whether another window is in front.
    pub fn set_behind(&mut self, behind: bool) {
        self.window.input_mut().focused = !behind;
        self.update();
    }

    /// Turns the mouse wheel, away from the user if positive.
    pub fn turn_wheel(&mut self, notches: f32) {
        self.window.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, notches),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        });
        self.update();
    }

    /// What is drawn in a waveform.
    pub fn picture(&self, name: &str) -> Picture {
        let rect = self.window.get_by_label(name).rect();
        let mut picture = Picture {
            bars: Vec::new(),
            position: None,
            cue_point: None,
            grid: Vec::new(),
            blocks: Vec::new(),
            texts: Vec::new(),
            has_flat_line: false,
        };
        let shapes = &self.window.output().shapes;
        for shape in shapes.iter().filter(|shape| shape.clip_rect == rect) {
            match &shape.shape {
                Shape::Mesh(mesh) => {
                    for corners in mesh.vertices.chunks(4) {
                        let bar = Rect::from_points(&[corners[0].pos, corners[3].pos]);
                        let left = (bar.left() - rect.left()) / rect.width();
                        let right = (bar.right() - rect.left()) / rect.width();
                        let height = bar.height() / rect.height();
                        picture.bars.push((left..right, height, corners[0].color));
                    }
                }
                Shape::Rect(block) => {
                    let across = [block.rect.left(), block.rect.right()]
                        .map(|x| (x - rect.left()) / rect.width());
                    picture.blocks.push((across[0]..across[1], block.fill));
                }
                Shape::Text(text) => picture.texts.push(text.galley.text().into()),
                Shape::Path(flag) => {
                    let center = flag.visual_bounding_rect().center().x;
                    picture.cue_point = Some((center - rect.left()) / rect.width());
                }
                Shape::LineSegment { points, stroke } if points[0].x == points[1].x => {
                    let along = (points[0].x - rect.left()) / rect.width();
                    if stroke.color == POSITION_COLOUR {
                        picture.position = Some(along);
                    } else {
                        picture.grid.push((along, stroke.color));
                    }
                }
                Shape::LineSegment { points, .. } => {
                    picture.has_flat_line = points[0].y == rect.center().y
                        && points[1].y == rect.center().y
                        && (points[1].x - points[0].x) >= rect.width();
                }
                _ => {}
            }
        }
        picture
    }

    /// Lets sound and window go on together, as in reality.
    pub fn play_along(&mut self, seconds: f32) -> Vec<f32> {
        let mut heard = Vec::new();
        for _ in 0..(seconds * 60.0).round() as usize {
            heard.extend(&self.listen_for(1.0 / 60.0)[0]);
            self.window.step();
        }
        heard
    }

    /// Reading of a level meter in dBFS, or None if it shows silence.
    pub fn meter(&self, name: &str) -> Option<f32> {
        let value = self.window.get_by_role_and_label(Role::Meter, name).value();
        value
            .unwrap()
            .strip_suffix(" dB")
            .map(|db| db.parse().unwrap())
    }

    /// Whether a button is lit.
    pub fn is_selected(&self, button: &str) -> bool {
        let node = self.window.get_by_role_and_label(Role::Button, button);
        node.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
    }

    pub fn is_enabled(&self, button: &str) -> bool {
        let node = self.window.get_by_role_and_label(Role::Button, button);
        !node.accesskit_node().is_disabled()
    }

    /// Lets some time pass without any sound from the device.
    pub fn wait_seconds(&mut self, seconds: usize) {
        self.window.run_steps(seconds * 60);
    }

    /// The computer sleeps, and wakes up after some time.
    pub fn sleep(&mut self, seconds: f64) {
        let now = self.window.ctx.input(|input| input.time);
        self.window.input_mut().time = Some(now + seconds);
        self.window.step();
        // From here on it goes by as usual.
        self.window.input_mut().time = None;
        self.update();
    }

    pub fn shows(&self, text: &str) -> bool {
        self.count(text) > 0
    }

    /// How many things say something, hover texts included.
    pub fn count(&self, text: &str) -> usize {
        self.window.query_all_by_label_contains(text).count()
    }

    /// How many things say exactly something.
    pub fn written(&self, text: &str) -> usize {
        self.window.query_all_by_label(text).count()
    }

    pub fn resize(&mut self, size: [f32; 2]) {
        self.window.set_size(size.into());
        self.update();
    }

    /// Whether two things are on the same line.
    pub fn is_beside(&self, label: &str, other: &str) -> bool {
        let Some(label) = self.window.query_by_label(label) else {
            return false;
        };
        let other = self.window.get_by_label(other).rect();
        other.y_range().contains(label.rect().center().y)
    }

    /// Whether a text is drawn anywhere, also if screen readers are not told.
    pub fn draws(&self, text: &str) -> bool {
        let mut shapes = self.window.output().shapes.iter();
        shapes.any(|shape| match &shape.shape {
            Shape::Text(drawn) => drawn.galley.text() == text,
            _ => false,
        })
    }

    /// Every colour drawn in the place of a control.
    pub fn colours(&self, name: &str) -> Vec<Color32> {
        let rect = self.place(name);
        let mut colours = Vec::new();
        for shape in &self.window.output().shapes {
            let place = shape
                .shape
                .visual_bounding_rect()
                .intersect(shape.clip_rect);
            if place.is_positive() && rect.expand(1.0).contains_rect(place) {
                add_colours(&shape.shape, &mut colours);
            }
        }
        colours
    }

    pub fn button_names(&self) -> Vec<String> {
        let mut nodes = self.nodes();
        nodes.retain(|(role, ..)| *role == Role::Button);
        nodes.into_iter().map(|(_, name, _)| name).collect()
    }

    /// Everything that is only written.
    pub fn labels(&self) -> Vec<String> {
        let mut nodes = self.nodes();
        nodes.retain(|(role, ..)| *role == Role::Label);
        nodes.into_iter().map(|(_, name, _)| name).collect()
    }

    /// Kind and name of everything that can be used, in order of name.
    pub fn controls(&self) -> Vec<String> {
        let mut nodes = self.nodes();
        nodes.retain(|(role, ..)| !matches!(role, Role::Label | Role::Image));
        let mut names: Vec<_> = nodes
            .into_iter()
            .map(|(role, name, _)| format!("{role:?} {name}"))
            .collect();
        names.sort();
        names
    }

    /// A click with the mouse in the middle of a control, if nothing covers it.
    pub fn click_there(&mut self, name: &str) {
        let point = self.around(name, 0.0, 0.0);
        self.mouse_down(point);
        self.mouse_up(point);
        self.update();
    }

    /// The window finds out how large the screen is. Returns the height it asks for, if any.
    pub fn set_screen(&mut self, size: [f32; 2]) -> Option<f32> {
        let viewports = &mut self.window.input_mut().viewports;
        let viewport = viewports.entry(egui::ViewportId::ROOT).or_default();
        viewport.monitor_size = Some(size.into());
        self.window.step();
        let output = &self.window.output().viewport_output[&egui::ViewportId::ROOT];
        output.commands.iter().find_map(|command| match command {
            egui::ViewportCommand::InnerSize(size) => Some(size.y),
            _ => None,
        })
    }

    /// Kind, name and place of everything that can be read or touched.
    fn nodes(&self) -> Vec<(Role, String, Rect)> {
        let roles = [
            Role::Button,
            Role::Slider,
            Role::Meter,
            Role::ComboBox,
            Role::TextInput,
            Role::Image,
            Role::Label,
        ];
        let mut found = Vec::new();
        for role in roles {
            for node in self.window.query_all_by_role(role) {
                let accessible = node.accesskit_node();
                let name = accessible.label().or(accessible.value());
                found.push((role, name.unwrap_or_default(), node.rect()));
            }
        }
        found
    }

    /// Nothing is out of the window or over something else, and no text is cut, except the
    /// titles that end with "…".
    pub fn assert_everything_fits(&mut self) {
        self.assert_fits(&[]);
    }

    /// Opens a window over the others, and checks it without what was there before.
    pub fn assert_window_fits(&mut self, open: &str) {
        self.let_go();
        self.wait_seconds(1);
        let behind = self.nodes();
        self.click(open);
        self.assert_fits(&behind);
    }

    fn assert_fits(&mut self, behind: &[(Role, String, Rect)]) {
        // The hints under the mouse are over everything.
        self.let_go();
        self.wait_seconds(1);
        let window = self.window.ctx.content_rect();
        let mut nodes = self.nodes();
        nodes.retain(|node| !behind.contains(node));
        for (index, (role, name, rect)) in nodes.iter().enumerate() {
            assert!(window.expand(0.5).contains_rect(*rect), "{name}: {rect:?}");
            for (other_role, other, place) in &nodes[index + 1..] {
                // The name of a knob is part of it, and so is the time of a recording.
                let is_part = *other_role == Role::Label
                    && matches!(role, Role::Slider | Role::Button)
                    && rect.expand(0.5).contains_rect(*place);
                // The button to scratch is on the waveform it is for.
                let is_on_its_waveform = [(name, other), (other, name)].iter().any(|(a, b)| {
                    let deck = a.strip_prefix("Scratch ");
                    deck.is_some_and(|deck| **b == format!("Waveform {deck}"))
                });
                let common = rect.shrink(0.5).intersect(place.shrink(0.5));
                assert!(
                    is_part || is_on_its_waveform || !common.is_positive(),
                    "{name} {rect:?} and {other} {place:?}"
                );
            }
        }
        for shape in &self.window.output().shapes {
            if let Shape::Text(text) = &shape.shape
                && !text.galley.text().is_empty()
            {
                let place = text.visual_bounding_rect();
                let is_seen = shape.clip_rect.expand(1.0).contains_rect(place);
                assert!(is_seen, "{:?} is cut", text.galley.text());
            }
        }
    }

    pub fn set_devices(&mut self, devices: &[&str]) {
        self.audio.0.borrow_mut().devices = devices.iter().map(|d| d.to_string()).collect();
    }

    pub fn shown_folders(&self) -> Vec<PathBuf> {
        self.desktop.shown.borrow().clone()
    }

    /// The device in use disappears, as when its cable is pulled out.
    pub fn unplug(&mut self) {
        let mut state = self.audio.0.borrow_mut();
        let playing = state.playing.as_ref().expect("no device in use");
        playing.events.error(StreamError {
            message: "device not available".into(),
            fatal: true,
        });
        let name = playing.device.clone();
        state.devices.retain(|device| *device != name);
        drop(state);
        self.update();
    }

    pub fn report_dropout(&mut self) {
        let state = self.audio.0.borrow();
        state
            .playing
            .as_ref()
            .expect("no device in use")
            .events
            .dropout();
        drop(state);
        self.update();
    }

    /// Name of the device in use.
    pub fn playing_on(&self) -> Option<String> {
        let state = self.audio.0.borrow();
        state.playing.as_ref().map(|playing| playing.device.clone())
    }

    /// The next half second of audio, one list of samples per channel.
    pub fn listen(&mut self) -> Vec<Vec<f32>> {
        self.listen_for(0.5)
    }

    pub fn listen_for(&mut self, seconds: f32) -> Vec<Vec<f32>> {
        let mut state = self.audio.0.borrow_mut();
        let playing = state.playing.as_mut().expect("no device in use");
        let channels = channels(&playing.device);
        let mut samples = vec![0.0; (SAMPLE_RATE as f32 * seconds) as usize * channels];
        // Blocks of 10 ms, like the real device.
        for block in samples.chunks_mut(SAMPLE_RATE as usize / 100 * channels) {
            playing.renderer.render(block);
        }
        (0..channels)
            .map(|channel| {
                samples
                    .iter()
                    .skip(channel)
                    .step_by(channels)
                    .copied()
                    .collect()
            })
            .collect()
    }
}

fn add_colours(shape: &Shape, colours: &mut Vec<Color32>) {
    match shape {
        Shape::Vec(shapes) => shapes.iter().for_each(|shape| add_colours(shape, colours)),
        Shape::Circle(circle) => colours.extend([circle.fill, circle.stroke.color]),
        Shape::Rect(rect) => colours.extend([rect.fill, rect.stroke.color]),
        Shape::LineSegment { stroke, .. } => colours.push(stroke.color),
        Shape::Path(path) => {
            colours.push(path.fill);
            if let egui::epaint::ColorMode::Solid(colour) = path.stroke.color {
                colours.push(colour);
            }
        }
        Shape::Mesh(mesh) => colours.extend(mesh.vertices.iter().map(|vertex| vertex.color)),
        _ => {}
    }
}

/// A waveform as drawn. Horizontal positions go from 0, left, to 1, right.
pub struct Picture {
    bars: Vec<(Range<f32>, f32, Color32)>,
    /// Where the line of the current position is.
    pub position: Option<f32>,
    /// Where the flag of the cue point is.
    pub cue_point: Option<f32>,
    /// Lines of the beats, with their colour.
    pub grid: Vec<(f32, Color32)>,
    blocks: Vec<(Range<f32>, Color32)>,
    /// Numbers and names of the hot cues.
    pub texts: Vec<String>,
    pub has_flat_line: bool,
}

impl Picture {
    /// Where the first block of a colour is, such as a hot cue or the part being repeated.
    pub fn block(&self, colour: [u8; 4]) -> Option<Range<f32>> {
        let [red, green, blue, alpha] = colour;
        let colour = Color32::from_rgba_premultiplied(red, green, blue, alpha);
        let block = self.blocks.iter().find(|(_, drawn)| *drawn == colour);
        block.map(|(across, _)| across.clone())
    }

    pub fn is_flat(&self) -> bool {
        self.has_flat_line && self.bars.is_empty()
    }

    /// Height of a colour at a point, from 0 to 1.
    pub fn height(&self, along: f32, colour: Color32) -> f32 {
        self.highest(along, |drawn| drawn == colour)
    }

    /// Height of the highest bar at a point, whatever its colour.
    pub fn level(&self, along: f32) -> f32 {
        self.highest(along, |_| true)
    }

    fn highest(&self, along: f32, wanted: impl Fn(Color32) -> bool) -> f32 {
        // Rounding leaves invisible gaps between bars: a tenth of a point closes them.
        let touches =
            |across: &Range<f32>| (across.start - 0.0001..across.end + 0.0001).contains(&along);
        self.bars
            .iter()
            .filter(|(across, _, colour)| touches(across) && wanted(*colour))
            .fold(0.0, |highest, (_, height, _)| highest.max(*height))
    }

    /// Where each beat begins: high bars after a stretch without any.
    pub fn beats(&self) -> Vec<f32> {
        let mut high: Vec<_> = self
            .bars
            .iter()
            .filter(|(_, height, _)| *height > 0.2)
            .map(|(across, _, _)| across.clone())
            .collect();
        high.sort_by(|a, b| a.start.total_cmp(&b.start));
        let mut end = f32::NEG_INFINITY;
        let mut beats = Vec::new();
        for bar in high {
            if bar.start > end + 0.005 {
                beats.push(bar.start);
            }
            end = end.max(bar.end);
        }
        beats
    }
}

pub fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |max, s| max.max(s.abs()))
}

/// How much of a sound is not the given tone, from 0 to 1.
pub fn distortion(samples: &[f32], hz: f32) -> f32 {
    let power = samples.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>();
    let tone = f64::from(tone(samples, hz)).powi(2) / 2.0 * samples.len() as f64;
    (1.0 - tone / power).max(0.0).sqrt() as f32
}

/// Level of the tone at a given pitch, ignoring everything else.
pub fn tone(samples: &[f32], hz: f32) -> f32 {
    let (mut sin, mut cos) = (0.0, 0.0);
    for (index, sample) in samples.iter().enumerate() {
        let angle = TAU * f64::from(hz) * index as f64 / f64::from(SAMPLE_RATE);
        sin += f64::from(*sample) * angle.sin();
        cos += f64::from(*sample) * angle.cos();
    }
    (2.0 * sin.hypot(cos) / samples.len() as f64) as f32
}

pub fn assert_no_clicks(samples: &[f32], hz: f32, level: f32) {
    let steepest = level * std::f32::consts::TAU * hz / SAMPLE_RATE as f32;
    let fade = level / (0.01 * SAMPLE_RATE as f32);
    for (index, pair) in samples.windows(2).enumerate() {
        let jump = (pair[1] - pair[0]).abs();
        assert!(jump <= (steepest + fade) * 1.05, "{jump} at sample {index}");
    }
}

/// Compares points of a waveform, such as its beats.
pub fn assert_same_places(found: &[f32], expected: &[f32]) {
    let close = |(a, b): (&f32, &f32)| (a - b).abs() < CLOSE;
    assert!(
        found.len() == expected.len() && found.iter().zip(expected).all(close),
        "{found:?} instead of {expected:?}"
    );
}

/// Goes past the two ends of a fader, like a decisive hand.
fn past_ends(from: f32, to: f32, position: f32) -> f32 {
    match position {
        0.0 => from - (to - from) * 0.1,
        1.0 => to + (to - from) * 0.1,
        _ => from + (to - from) * position,
    }
}

/// Whoever has already used looped has chosen what is in the sampler: here, nothing.
fn prepare(data: &Path) {
    if !data.join("looped.sqlite").exists() {
        let settings = Settings {
            has_sounds: true,
            ..Default::default()
        };
        let database = Database::open(data).unwrap();
        database.save_settings(&settings).unwrap();
    }
}
