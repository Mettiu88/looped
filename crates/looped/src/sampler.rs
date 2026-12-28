//! The sampler: short sounds in eight slots, the same for both decks.

mod menu;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::{self, vec2};
use looped_engine::{Command, DeckId, SAMPLES, Track};

use crate::audio::Output;
use crate::icons::Icon;
use crate::knob::Knob;
use crate::loader::{Loading, file_name};
use crate::sounds::{self, Sound};
use crate::style::{self, Button, TIGHT};
use menu::Choice;

/// Longer files are refused, in seconds.
const LONGEST: u64 = 30;
/// Height of the panel when it is open.
pub const HEIGHT: f32 = 114.0;
/// Space for what is common to all of them.
const LEVELS_WIDTH: f32 = 90.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// To the end.
    #[default]
    Once,
    /// As long as the pad is pressed.
    Held,
    /// Again and again, until the pad is pressed again.
    Loop,
}

impl Mode {
    pub const ALL: [Self; 3] = [Self::Once, Self::Held, Self::Loop];

    fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
}

/// What is remembered of a slot.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub path: PathBuf,
    pub name: String,
    /// From 0 to 1.
    pub volume: f32,
    pub mode: Mode,
}

/// Who is pressing a pad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Window,
    /// The pads of a deck.
    Pads(DeckId),
}

#[derive(Default)]
struct Slot {
    sample: Option<Sample>,
    audio: Option<Arc<Track>>,
    loading: Option<(PathBuf, Loading)>,
    playing: bool,
    held: Option<Hand>,
    /// On the window, to know where a file is dropped.
    rect: Option<egui::Rect>,
}

pub struct Sampler {
    slots: [Slot; SAMPLES],
    volume: f32,
    pub cue: bool,
    /// The sound to be tried in the headphones, until it is ready.
    trying: Option<Loading>,
    /// The slot whose menu is open.
    choosing: Option<usize>,
    /// Why the last file was not loaded.
    pub message: Option<String>,
}

/// What the user did in the panel.
#[derive(Default)]
pub struct Touched {
    pub commands: Vec<Command>,
    /// Slots to be saved.
    pub changed: Vec<usize>,
    /// A file is to be chosen for a slot.
    pub choose: Option<usize>,
}

impl Sampler {
    /// Starts reading the files of the slots.
    pub fn new(samples: [Option<Sample>; SAMPLES]) -> Self {
        Self {
            slots: samples.map(|sample| Slot {
                loading: sample.as_ref().map(|sample| load(&sample.path)),
                sample,
                ..Default::default()
            }),
            volume: 1.0,
            cue: false,
            trying: None,
            choosing: None,
            message: None,
        }
    }

    /// Whether no slot has a sound, or had one whose file is missing.
    pub fn is_empty(&self) -> bool {
        self.slots.iter().all(|slot| slot.sample.is_none())
    }

    /// Puts the sounds of looped in the empty slots, leaving out those already there.
    pub fn fill(&mut self) {
        let sounds = self.missing();
        let is_free = |slot: &&mut Slot| slot.sample.is_none() && slot.loading.is_none();
        for (slot, sound) in self.slots.iter_mut().filter(is_free).zip(sounds) {
            slot.loading = Some(load(&sound.path()));
        }
    }

    /// The sounds of the first start that are in no slot.
    fn missing(&self) -> Vec<Sound> {
        let has = |slot: &Slot, path: &Path| {
            let sample = slot.sample.as_ref().map(|sample| &sample.path);
            let loading = slot.loading.as_ref().map(|(path, _)| path);
            sample.into_iter().chain(loading).any(|p| p == path)
        };
        sounds::first()
            .filter(|sound| !self.slots.iter().any(|slot| has(slot, &sound.path())))
            .collect()
    }

    pub fn volume(&self) -> f32 {
        self.volume
    }

    /// To be told to the engine with `commands`.
    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume;
    }

    /// Starts reading a file. Meanwhile the slot goes on with the sound it has.
    pub fn load(&mut self, slot: usize, path: &Path) {
        self.message = None;
        self.slots[slot].loading = Some(load(path));
    }

    pub fn is_loading(&self) -> bool {
        self.trying.is_some() || self.slots.iter().any(|slot| slot.loading.is_some())
    }

    pub fn is_playing(&self) -> bool {
        self.slots.iter().any(|slot| slot.playing)
    }

    /// Whether a slot can be played, and whether it is playing.
    pub fn state(&self, slot: usize) -> (bool, bool) {
        let slot = &self.slots[slot];
        (slot.audio.is_some(), slot.playing)
    }

    pub fn sample(&self, slot: usize) -> Option<&Sample> {
        self.slots[slot].sample.as_ref()
    }

    /// The slot under a point of the window.
    pub fn slot_at(&self, point: egui::Pos2) -> Option<usize> {
        let is_there = |slot: &Slot| slot.rect.is_some_and(|rect| rect.contains(point));
        self.slots.iter().position(is_there)
    }

    /// The panel is closed: nothing can be dropped on it.
    pub fn forget_places(&mut self) {
        for slot in &mut self.slots {
            slot.rect = None;
        }
    }

    /// Takes the files that are ready and follows the engine.
    pub fn update(&mut self, output: Option<&Output>) -> Touched {
        let mut touched = Touched::default();
        if let Some(result) = self.trying.as_ref().and_then(Loading::result) {
            self.trying = None;
            match result {
                Ok(sound) => touched.commands.push(Command::TrySample(Some(sound.audio))),
                Err(error) => self.message = Some(format!("{error:#}")),
            }
        }
        for (index, slot) in self.slots.iter_mut().enumerate() {
            if let Some(playing) = output.and_then(|output| output.sample_playing(index)) {
                slot.playing = playing;
            }
            let result = slot.loading.as_ref().and_then(|(_, file)| file.result());
            let Some(result) = result else {
                continue;
            };
            let Some((path, _)) = slot.loading.take() else {
                continue;
            };
            match result {
                Ok(track) => {
                    // At the start it is the file that was already there.
                    let known = slot.sample.take_if(|sample| sample.path == path);
                    slot.sample = Some(known.unwrap_or_else(|| {
                        touched.changed.push(index);
                        let sound = Sound::at(&path);
                        Sample {
                            name: sound.map_or_else(|| name(&path), |sound| sound.name.into()),
                            path,
                            volume: 1.0,
                            mode: sound.map_or(Mode::default(), |sound| sound.mode),
                        }
                    }));
                    slot.audio = Some(track.audio);
                    slot.playing = false;
                    slot.held = None;
                    touched.commands.extend(slot.commands(index));
                }
                Err(error) => {
                    let name = file_name(&path);
                    tracing::warn!("cannot load {name}: {error:#}");
                    let message = format!("Cannot load {name}: {error:#}");
                    // At the start more than one can fail.
                    self.message = Some(match self.message.take() {
                        Some(before) => format!("{before}. {message}"),
                        None => message,
                    });
                }
            }
        }
        touched
    }

    /// Everything that makes a new engine do what this sampler says.
    pub fn commands(&self) -> Vec<Command> {
        let mut commands = vec![
            Command::SetSamplerVolume(self.volume),
            Command::SetSamplerCue(self.cue),
        ];
        for (index, slot) in self.slots.iter().enumerate() {
            commands.extend(slot.commands(index));
        }
        commands
    }

    /// The device was closed: nothing plays any more.
    pub fn silence(&mut self) {
        for slot in &mut self.slots {
            slot.playing = false;
            slot.held = None;
        }
    }

    pub fn press(&mut self, slot: usize, hand: Hand) -> Option<Command> {
        let index = slot;
        let slot = &mut self.slots[slot];
        let mode = slot.sample.as_ref()?.mode;
        slot.audio.as_ref()?;
        slot.held = Some(hand);
        if mode == Mode::Loop && slot.playing {
            return self.stop(index);
        }
        slot.playing = true;
        Some(Command::PlaySample(index, mode == Mode::Loop))
    }

    /// Whoever pressed the pad let it go. It may no longer do what it did then.
    pub fn release(&mut self, slot: usize, hand: Hand) -> Option<Command> {
        let index = slot;
        let slot = &mut self.slots[slot];
        slot.held.take_if(|holding| *holding == hand)?;
        let mode = slot.sample.as_ref()?.mode;
        (mode == Mode::Held).then(|| self.stop(index)).flatten()
    }

    pub fn stop(&mut self, slot: usize) -> Option<Command> {
        let playing = std::mem::take(&mut self.slots[slot].playing);
        playing.then_some(Command::StopSample(slot))
    }

    /// Volume and headphones, then the slots. `can_play` is false without a device.
    pub fn show(&mut self, ui: &mut egui::Ui, can_play: bool, has_headphones: bool) -> Touched {
        let mut touched = Touched::default();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 5.0);
            ui.allocate_ui(vec2(LEVELS_WIDTH, ui.available_height()), |ui| {
                ui.vertical(|ui| self.show_levels(ui, has_headphones, &mut touched));
            });
            let space = ui.spacing().item_spacing.x * (SAMPLES - 1) as f32;
            let width = (ui.available_width() - space) / SAMPLES as f32;
            for index in 0..SAMPLES {
                let size = vec2(width, ui.available_height());
                let slot = ui.allocate_ui(size, |ui| {
                    ui.set_width(width);
                    ui.vertical(|ui| {
                        self.show_slot(ui, index, can_play, has_headphones, &mut touched);
                    });
                });
                self.slots[index].rect = Some(slot.response.rect);
            }
        });
        touched
    }

    fn show_levels(&mut self, ui: &mut egui::Ui, has_headphones: bool, touched: &mut Touched) {
        ui.set_width(LEVELS_WIDTH);
        ui.label(egui::RichText::new("All samples").font(style::bold(12.5)));
        let knob = Knob {
            name: "Sampler volume".into(),
            label: "Volume",
            range: 0.0..=1.0,
            place: 1.0,
        };
        if knob.show_small(ui, &mut self.volume, percent) {
            touched
                .commands
                .push(Command::SetSamplerVolume(self.volume));
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let cue = Button {
                name: "Cue sampler".into(),
                hint: "to hear the samples in the headphones",
                icon: Some(Icon::Headphones),
                selected: self.cue,
                enabled: has_headphones,
                size: vec2(40.0, 24.0),
                ..Default::default()
            };
            if cue.show(ui).clicked() {
                self.cue = !self.cue;
                touched.commands.push(Command::SetSamplerCue(self.cue));
            }
            let is_free = |slot: &Slot| slot.sample.is_none() && slot.loading.is_none();
            let fill = Button {
                name: "Fill empty slots".into(),
                hint: "with the sounds of looped. The others stay as they are",
                text: "Fill",
                enabled: self.slots.iter().any(is_free) && !self.missing().is_empty(),
                size: vec2(40.0, 24.0),
                padding: TIGHT,
                ..Default::default()
            };
            if fill.show(ui).clicked() {
                self.fill();
            }
        });
    }

    fn show_slot(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        can_play: bool,
        has_headphones: bool,
        touched: &mut Touched,
    ) {
        self.show_sample_pad(ui, index, can_play, touched);
        let number = index + 1;
        let slot = &mut self.slots[index];
        let is_full = slot.sample.is_some();
        let mode = slot
            .sample
            .as_ref()
            .map_or(Mode::Once, |sample| sample.mode);
        let mode_text = format!("{mode:?}");
        let small = |name: &str, hint, text, enabled| Button {
            name: format!("{name} sample {number}"),
            hint,
            text,
            enabled,
            size: vec2(28.0, 24.0),
            padding: TIGHT,
            ..Default::default()
        };
        let mut choice = None;
        let mut is_open = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let hint = "Once, to the end. Held, while pressed. Loop, until pressed again";
            let mode_button = Button {
                size: vec2(44.0, 24.0),
                ..small("Mode", hint, &mode_text, is_full)
            };
            if mode_button.show(ui).clicked()
                && let Some(sample) = &mut slot.sample
            {
                sample.mode = mode.next();
                touched.changed.push(index);
            }
            let more = small("Edit", "its name, or to remove it", "...", is_full).show(ui);
            let mut removed = false;
            egui::Popup::menu(&more)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    let Some(sample) = &mut slot.sample else {
                        return ui.close();
                    };
                    let field = egui::TextEdit::singleline(&mut sample.name)
                        .hint_text("Name")
                        .desired_width(180.0);
                    if style::field(ui, field).accessible_name("Name").changed() {
                        touched.changed.push(index);
                    }
                    if ui.button("Remove").clicked() {
                        removed = true;
                        ui.close();
                    }
                });
            let load = Button {
                icon: Some(Icon::Load),
                ..small(
                    "Load",
                    "a sound or a file. It can be dropped here too",
                    "",
                    true,
                )
            };
            let load = load.show(ui);
            (choice, is_open) = menu::show(&load, has_headphones);
            if removed {
                slot.sample = None;
                slot.audio = None;
                slot.playing = false;
                slot.held = None;
                touched.commands.push(Command::LoadSample(index, None));
                touched.changed.push(index);
            }
        });
        let slot = &mut self.slots[index];
        let mut stop = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let mut volume = slot.sample.as_ref().map_or(1.0, |sample| sample.volume);
            let knob = Knob {
                name: format!("Volume sample {number}"),
                label: "Volume",
                range: 0.0..=1.0,
                place: 1.0,
            };
            ui.add_enabled_ui(is_full, |ui| {
                if knob.show_small(ui, &mut volume, percent)
                    && let Some(sample) = &mut slot.sample
                {
                    sample.volume = volume;
                    touched
                        .commands
                        .push(Command::SetSampleVolume(index, volume));
                    touched.changed.push(index);
                }
            });
            let button = small("Stop", "in the middle", "Stop", slot.playing);
            stop = button.show(ui).clicked();
        });
        if stop {
            touched.commands.extend(self.stop(index));
        }
        match choice {
            Some(Choice::File) => touched.choose = Some(index),
            Some(Choice::Take(sound)) => self.load(index, &sound.path()),
            Some(Choice::Try(sound)) => self.trying = Some(Loading::ready_made(sound)),
            None => {}
        }
        if is_open {
            self.choosing = Some(index);
        } else if self.choosing.take_if(|slot| *slot == index).is_some() {
            // Nobody is choosing any more.
            self.trying = None;
            touched.commands.push(Command::TrySample(None));
        }
    }

    fn show_sample_pad(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        can_play: bool,
        touched: &mut Touched,
    ) {
        let number = index + 1;
        let slot = &self.slots[index];
        let is_ready = slot.audio.is_some() && can_play;
        let text = match (&slot.sample, &slot.loading) {
            (_, Some(_)) => "Loading...".into(),
            (Some(sample), _) => format!("{number} {}", sample.name),
            _ => format!("{number}"),
        };
        let pad = egui::Button::new(text)
            .truncate()
            .selected(slot.playing)
            .min_size(vec2(ui.available_width(), 30.0))
            // A click alone would end by itself after 0.8 seconds.
            .sense(egui::Sense::click_and_drag());
        let pad = ui.add_enabled(is_ready, pad);
        let loading = if slot.loading.is_some() {
            ": Loading..."
        } else {
            ""
        };
        let pad = pad.accessible_name(format!("Sample {number}{loading}"));
        let was_held = slot.held == Some(Hand::Window);
        let held =
            pad.is_pointer_button_down_on() && ui.input(|input| input.pointer.primary_down());
        if held && !was_held {
            touched.commands.extend(self.press(index, Hand::Window));
        } else if was_held && !held {
            touched.commands.extend(self.release(index, Hand::Window));
        }
    }
}

impl Slot {
    fn commands(&self, index: usize) -> Vec<Command> {
        let volume = self.sample.as_ref().map(|sample| sample.volume);
        volume
            .map(|volume| {
                vec![
                    Command::LoadSample(index, self.audio.clone()),
                    Command::SetSampleVolume(index, volume),
                ]
            })
            .unwrap_or_default()
    }
}

fn load(path: &Path) -> (PathBuf, Loading) {
    let loading = match Sound::at(path) {
        Some(sound) => Loading::ready_made(sound),
        None => Loading::start(path.into(), LONGEST),
    };
    (path.into(), loading)
}

/// The name of the file, without its extension.
fn name(path: &Path) -> String {
    let name = path.file_stem().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

fn percent(value: f32) -> String {
    format!("{:.0}%", value * 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sampler whose first slot is ready.
    fn sampler(mode: Mode) -> Sampler {
        let mut sampler = Sampler::new(Default::default());
        sampler.slots[0].sample = Some(Sample {
            path: "horn.wav".into(),
            name: "horn".into(),
            volume: 1.0,
            mode,
        });
        sampler.slots[0].audio = Some(Arc::new(Track::new(vec![[0.0; 2]; 10], 10)));
        sampler
    }

    #[test]
    fn only_who_pressed_a_pad_can_release_it() {
        let mut sampler = sampler(Mode::Held);
        assert!(sampler.press(0, Hand::Pads(DeckId::A)).is_some());
        assert!(sampler.release(0, Hand::Pads(DeckId::B)).is_none());
        assert!(sampler.release(0, Hand::Window).is_none());
        assert_eq!(sampler.state(0), (true, true));
        let command = sampler.release(0, Hand::Pads(DeckId::A));
        assert!(matches!(command, Some(Command::StopSample(0))));
        assert!(sampler.release(0, Hand::Pads(DeckId::A)).is_none());
    }

    #[test]
    fn an_empty_slot_does_nothing() {
        let mut sampler = sampler(Mode::Once);
        assert!(sampler.press(1, Hand::Window).is_none());
        assert!(sampler.release(1, Hand::Window).is_none());
        assert!(sampler.stop(1).is_none());
        assert_eq!(sampler.state(1), (false, false));
    }

    #[test]
    fn the_name_comes_from_the_file() {
        assert_eq!(name(Path::new("D:/sounds/air horn.v2.wav")), "air horn.v2");
    }
}
