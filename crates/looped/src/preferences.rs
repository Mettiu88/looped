//! What is decided once, and not while mixing, and the window where it is chosen. See
//! `docs/features/preferences.md`.

mod keys;

use std::path::Path;

use eframe::egui::{self, Align, Label, Layout, RichText, Vec2, vec2};
use serde::{Deserialize, Serialize};

use crate::keyboard::Keys;
use crate::style::{self, Button, DIM, INK, YELLOW};
use crate::updates::{State, Updater};

/// Saved with the [settings](crate::settings::Settings).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// The crossfader cuts instead of fading.
    pub sharp_crossfader: bool,
    /// Nothing can be loaded on a deck that the audience hears.
    pub protect_playing: bool,
    /// The keyboard works on the decks and on the crossfader.
    pub shortcuts: bool,
    pub keys: Keys,
    /// Folder of the recordings. None for the usual one.
    pub recordings: Option<String>,
    /// A track counts as played once the audience has heard it for as many seconds.
    pub played_after: u32,
    /// A night is over after as many hours without music.
    pub night_ends: u32,
    /// How far from what is playing the BPM of a match can be, in percent.
    pub close_tempo: u32,
    /// Looks for a new version when the program starts.
    pub check_updates: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            sharp_crossfader: false,
            protect_playing: false,
            shortcuts: true,
            keys: Keys::default(),
            recordings: None,
            played_after: 30,
            night_ends: 6,
            close_tempo: 6,
            check_updates: true,
        }
    }
}

/// The lowest and the highest value of a number, and how far apart its values are.
struct Range {
    low: u32,
    high: u32,
    step: u32,
}

const PLAYED_AFTER: Range = Range {
    low: 10,
    high: 120,
    step: 10,
};
const NIGHT_ENDS: Range = Range {
    low: 2,
    high: 12,
    step: 1,
};
const CLOSE_TEMPO: Range = Range {
    low: 2,
    high: 10,
    step: 1,
};

impl Range {
    fn closest(&self, value: u32) -> u32 {
        value.clamp(self.low, self.high) / self.step * self.step
    }
}

impl Preferences {
    /// Whatever is written in the file, only what can be chosen.
    pub fn within_limits(mut self) -> Self {
        self.played_after = PLAYED_AFTER.closest(self.played_after);
        self.night_ends = NIGHT_ENDS.closest(self.night_ends);
        self.close_tempo = CLOSE_TEMPO.closest(self.close_tempo);
        self
    }
}

/// Of the window, inside its margins. It is lower where there is no room.
const SIZE: Vec2 = vec2(660.0, 632.0);
const ROW_HEIGHT: f32 = 38.0;
/// Of the names of the choices, before their controls.
const NAMES_WIDTH: f32 = 240.0;
const CONTROL: Vec2 = vec2(64.0, 26.0);
/// The libraries that are part of looped, by licence. A test keeps it up to date.
const LIBRARIES: &str = include_str!("libraries.txt");

/// What was asked for in the window, besides changing the preferences.
#[derive(Default)]
pub struct Asked {
    /// To choose another folder for the recordings.
    pub folder: bool,
    /// To look for a new version.
    pub check: bool,
    /// To install it.
    pub install: bool,
    pub close: bool,
}

/// What is open in the window, besides the choices.
#[derive(Default)]
pub struct View {
    /// The list of the libraries that looped is made of.
    libraries: bool,
    /// The list of the keys, in place of the choices.
    pub keys: Option<keys::Choosing>,
}

/// The window, over everything else. Nothing behind it can be touched with the mouse, but the
/// music and the console go on.
pub fn show(
    context: &egui::Context,
    chosen: &mut Preferences,
    folder: &Path,
    can_ask: bool,
    updater: &Updater,
    is_busy: bool,
    view: &mut View,
) -> Asked {
    let mut asked = Asked::default();
    let frame = egui::Frame::window(&context.global_style()).inner_margin(18.0);
    let id = egui::Id::unique("preferences");
    let room = context.content_rect().height() - frame.total_margin().sum().y - 16.0;
    let height = SIZE.y.min(room);
    // Without a size of its own it would be lower. An area keeps its size: with another height
    // it is another area.
    let id = id.with(height as u32);
    let size = vec2(SIZE.x, height);
    let area = egui::Modal::default_area(id).default_size(size + frame.total_margin().sum());
    let modal = egui::Modal::new(id).area(area).frame(frame);
    let shown = modal.show(context, |ui| {
        ui.set_width(SIZE.x);
        let from_right = Layout::right_to_left(Align::Center);
        let title = vec2(SIZE.x, CONTROL.y);
        let close = ui.allocate_ui_with_layout(title, from_right, |ui| {
            let close = Button {
                name: "Close preferences".into(),
                hint: "Esc and a click outside do it too",
                text: "Close",
                size: CONTROL,
                ..Default::default()
            };
            let close = close.show(ui).clicked();
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                if view.keys.is_none() {
                    ui.heading("Preferences");
                    return;
                }
                let back = Button {
                    name: "Back to preferences".into(),
                    hint: "the keys are already saved",
                    text: "Back",
                    size: CONTROL,
                    ..Default::default()
                };
                if back.show(ui).clicked() {
                    view.keys = None;
                }
                ui.heading("Keyboard shortcuts");
            });
            close
        });
        ui.add_space(8.0);
        let area = egui::ScrollArea::vertical().auto_shrink(false);
        let area = area.max_height(height - title.y - 8.0);
        area.show(ui, |ui| {
            // The bar goes beside, when there is one.
            ui.set_max_width(SIZE.x - 12.0);
            if let Some(choosing) = &mut view.keys {
                choosing.show(ui, &mut chosen.keys);
                return;
            }
            section(ui, "Mixing");
            asked.folder = mixing(ui, chosen, folder, can_ask, view);
            section(ui, "Night");
            night(ui, chosen);
            section(ui, "Updates");
            updates(ui, chosen, updater, is_busy, &mut asked);
            section(ui, "About");
            about(ui, &mut view.libraries);
        });
        close.inner
    });
    asked.close = shown.should_close() || shown.inner;
    asked
}

fn updates(
    ui: &mut egui::Ui,
    chosen: &mut Preferences,
    updater: &Updater,
    is_busy: bool,
    asked: &mut Asked,
) {
    let on = &mut chosen.check_updates;
    let (name, hint) = ("New versions", "Asks GitHub when looped starts");
    if row(ui, name, hint, !*on, |ui| {
        let button = Button {
            name: "Check at startup".into(),
            hint: "it is the only time looped uses the Internet by itself",
            text: if *on { "On" } else { "Off" },
            selected: *on,
            size: CONTROL,
            ..Default::default()
        };
        if button.show(ui).clicked() {
            *on = !*on;
        }
        let button = Button {
            name: "Check now".into(),
            hint: "looks for a new version",
            text: "Check now",
            enabled: updater.can_check(),
            ..Default::default()
        };
        asked.check = button.show(ui).clicked();
    }) {
        *on = true;
    }
    let (colour, text) = match &updater.state {
        State::Fixed => (
            DIM,
            "This copy was not installed: it does not update itself.".into(),
        ),
        State::Unknown => (DIM, "Not checked yet.".into()),
        State::Checking => (DIM, "Looking for a new version...".into()),
        State::Latest => (DIM, "This is the latest version.".into()),
        State::Available(version) => (INK, format!("looped {version} is available.")),
        State::Downloading(version) => (INK, format!("Downloading looped {version}...")),
        State::Ready(version) => (INK, format!("looped {version} is ready to be installed.")),
        State::Installing => (INK, "Closing to install the update...".into()),
        State::Failed(error) => (YELLOW, error.clone()),
    };
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), CONTROL.y),
        Layout::right_to_left(Align::Center),
        |ui| {
            if matches!(updater.state, State::Available(_) | State::Ready(_)) {
                let button = Button {
                    name: "Install and restart".into(),
                    hint: "possible when nothing plays and nothing is recorded",
                    text: "Install and restart",
                    enabled: !is_busy,
                    ..Default::default()
                };
                asked.install = button.show(ui).clicked();
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(Label::new(RichText::new(text).color(colour)).truncate());
            });
        },
    );
}

fn section(ui: &mut egui::Ui, name: &str) {
    ui.add_space(6.0);
    style::caption(ui, ui.available_width(), name);
}

fn mixing(
    ui: &mut egui::Ui,
    chosen: &mut Preferences,
    folder: &Path,
    can_ask: bool,
    view: &mut View,
) -> bool {
    let sharp = &mut chosen.sharp_crossfader;
    let (name, hint) = ("Crossfader curve", "Smooth to mix, Sharp to scratch");
    if row(ui, name, hint, *sharp, |ui| {
        for (text, name, hint, value) in [
            (
                "Smooth",
                "Smooth crossfader",
                "one side leaves while the other comes in",
                false,
            ),
            (
                "Sharp",
                "Sharp crossfader",
                "both sides at full volume, except at the very ends",
                true,
            ),
        ] {
            let button = Button {
                name: name.into(),
                hint,
                text,
                selected: *sharp == value,
                size: CONTROL,
                ..Default::default()
            };
            if button.show(ui).clicked() {
                *sharp = value;
            }
        }
    }) {
        *sharp = false;
    }

    let protect = &mut chosen.protect_playing;
    let (name, hint) = ("Protect the playing deck", "Nothing can be loaded on it");
    if row(ui, name, hint, *protect, |ui| {
        let button = Button {
            name: "Protection".into(),
            hint: "refuses to load a track on a deck that the audience hears",
            text: if *protect { "On" } else { "Off" },
            selected: *protect,
            size: CONTROL,
            ..Default::default()
        };
        if button.show(ui).clicked() {
            *protect = !*protect;
        }
    }) {
        *protect = false;
    }

    let shortcuts = &mut chosen.shortcuts;
    let (name, hint) = ("Keyboard shortcuts", "For decks and crossfader");
    if row(ui, name, hint, !*shortcuts, |ui| {
        let button = Button {
            name: "Shortcuts".into(),
            hint: "the keys work on the decks and on the crossfader",
            text: if *shortcuts { "On" } else { "Off" },
            selected: *shortcuts,
            size: CONTROL,
            ..Default::default()
        };
        if button.show(ui).clicked() {
            *shortcuts = !*shortcuts;
        }
        let button = Button {
            name: "Choose keys".into(),
            hint: "which key does what",
            text: "Choose keys",
            size: CONTROL,
            ..Default::default()
        };
        if button.show(ui).clicked() {
            view.keys = Some(keys::Choosing::default());
        }
    }) {
        *shortcuts = true;
    }

    let mut asks = false;
    let is_changed = chosen.recordings.is_some();
    let (name, hint) = ("Folder of the recordings", "Used from the next one");
    if row(ui, name, hint, is_changed, |ui| {
        let button = Button {
            name: "Choose folder".into(),
            hint: "where the next recordings go",
            text: "Choose",
            enabled: can_ask,
            size: CONTROL,
            ..Default::default()
        };
        asks = button.show(ui).clicked();
        let folder = folder.display().to_string();
        ui.add(Label::new(folder).truncate());
    }) {
        chosen.recordings = None;
    }
    asks
}

fn night(ui: &mut egui::Ui, chosen: &mut Preferences) {
    let usual = Preferences::default();
    number(
        ui,
        "Counts as played after",
        "Heard by the audience",
        &mut chosen.played_after,
        usual.played_after,
        &PLAYED_AFTER,
        " seconds",
    );
    number(
        ui,
        "A night ends after",
        "Without music",
        &mut chosen.night_ends,
        usual.night_ends,
        &NIGHT_ENDS,
        " hours",
    );
    number(
        ui,
        "Matches accepts a BPM within",
        "Of what is playing",
        &mut chosen.close_tempo,
        usual.close_tempo,
        &CLOSE_TEMPO,
        "%",
    );
}

/// A choice: its name with a hint, its controls and Restore. Returns whether to restore it.
fn row(
    ui: &mut egui::Ui,
    name: &str,
    hint: &str,
    is_changed: bool,
    controls: impl FnOnce(&mut egui::Ui),
) -> bool {
    let size = vec2(ui.available_width(), ROW_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let (names, rest) = rect.split_left_right_at_x(rect.left() + NAMES_WIDTH);
    let part = |rect, layout| egui::UiBuilder::new().max_rect(rect).layout(layout);
    ui.scope_builder(part(names, Layout::top_down(Align::Min)), |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(RichText::new(name).font(style::bold(13.0)));
        ui.add(Label::new(RichText::new(hint).color(DIM)).truncate());
    });
    let from_right = Layout::right_to_left(Align::Center);
    let restore = ui.scope_builder(part(rest, from_right), |ui| {
        let restore = Button {
            name: format!("Restore {}", name.to_lowercase()),
            hint: "goes back to the usual value",
            text: "Restore",
            enabled: is_changed,
            size: CONTROL,
            ..Default::default()
        };
        let restore = restore.show(ui).clicked();
        ui.with_layout(Layout::left_to_right(Align::Center), controls);
        restore
    });
    restore.inner
}

fn number(
    ui: &mut egui::Ui,
    name: &str,
    hint: &str,
    value: &mut u32,
    usual: u32,
    range: &Range,
    unit: &str,
) {
    if row(ui, name, hint, *value != usual, |ui| {
        let step = |ui: &mut egui::Ui, sign: &str, word: &str, enabled: bool| {
            let button = Button {
                name: format!("{word}: {}", name.to_lowercase()),
                hint: "changes it by a step",
                text: sign,
                enabled,
                ..Default::default()
            };
            button.show(ui).clicked()
        };
        if step(ui, "−", "Less", *value > range.low) {
            *value -= range.step;
        }
        // Always as wide, so that the buttons stay under the mouse.
        let (rect, _) = ui.allocate_exact_size(vec2(84.0, CONTROL.y), egui::Sense::hover());
        let text = format!("{value}{unit}");
        let (centre, font) = (egui::Align2::CENTER_CENTER, style::bold(13.0));
        let ink = style::INK;
        let written = ui.painter().text(rect.center(), centre, &text, font, ink);
        style::say(ui, written, name, &text);
        if step(ui, "+", "More", *value < range.high) {
            *value += range.step;
        }
    }) {
        *value = usual;
    }
}

fn about(ui: &mut egui::Ui, shows_libraries: &mut bool) {
    let version = concat!("looped ", env!("CARGO_PKG_VERSION"));
    ui.label(RichText::new(version).font(style::bold(13.0)));
    let licence = env!("CARGO_PKG_LICENSE");
    for text in [
        &format!("Free software, under the licence {licence}."),
        "Font: Inter, by The Inter Project Authors, under the SIL Open Font License 1.1.",
        "Recordings: applause by Sandermotions and cheering by FoolBoyMedia, from Freesound, CC0 1.0.",
    ] {
        ui.add(Label::new(RichText::new(text).color(DIM)).wrap());
    }
    let button = Button {
        name: "Libraries".into(),
        hint: "those that are part of looped, with their licences",
        text: "Libraries",
        selected: *shows_libraries,
        ..Default::default()
    };
    if button.show(ui).clicked() {
        *shows_libraries = !*shows_libraries;
    }
    if *shows_libraries {
        for line in LIBRARIES.lines() {
            ui.add(Label::new(RichText::new(line).color(DIM)).wrap());
        }
        ui.add(Label::new(RichText::new("Their source is on crates.io.").color(DIM)).wrap());
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::process::Command;

    use super::*;

    #[test]
    fn only_what_can_be_chosen_is_read() {
        let read = |played_after, night_ends, close_tempo| {
            let written = Preferences {
                played_after,
                night_ends,
                close_tempo,
                ..Default::default()
            };
            let read = written.within_limits();
            (read.played_after, read.night_ends, read.close_tempo)
        };
        assert_eq!(read(0, 0, 0), (10, 2, 2));
        assert_eq!(read(u32::MAX, 99, 99), (120, 12, 10));
        assert_eq!(read(47, 5, 7), (40, 5, 7));
        let usual = Preferences::default();
        assert_eq!(usual.clone().within_limits(), usual);
    }

    /// Whatever is added to `Cargo.toml`, About says so.
    #[test]
    fn every_library_is_listed_with_its_licence() {
        let output = Command::new(env!("CARGO"))
            .args(["tree", "--offline", "--locked", "--package", "looped"])
            .args(["--edges", "normal,no-proc-macro", "--prefix", "none"])
            .args(["--target", "x86_64-pc-windows-msvc"])
            .args(["--format", "{l}|{p}"])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{error}");
        let mut by_licence: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
        let text = String::from_utf8(output.stdout).unwrap();
        for line in text.lines().filter(|line| !line.is_empty()) {
            let (licence, package) = line.split_once('|').unwrap();
            let name = package.split(' ').next().unwrap();
            if name.starts_with("looped") {
                continue;
            }
            assert!(!licence.is_empty(), "{name} does not say its licence");
            by_licence
                .entry(in_order(licence))
                .or_default()
                .insert(name);
        }
        // Of libsqlite3-sys, which only says its own.
        let mut expected = String::from("Public domain: SQLite\n");
        for (licence, names) in by_licence {
            let names: Vec<_> = names.into_iter().collect();
            expected += &format!("{licence}: {}\n", names.join(", "));
        }
        let written = LIBRARIES.replace("\r\n", "\n");
        assert!(
            written == expected,
            "src/libraries.txt should be:\n{expected}"
        );
    }

    /// The same choice of licences is always written in the same way.
    fn in_order(licence: &str) -> String {
        if licence.contains(" AND ") {
            return licence.into();
        }
        let licence = licence.replace('/', " OR ");
        let choices: BTreeSet<_> = licence.split(" OR ").collect();
        choices.into_iter().collect::<Vec<_>>().join(" OR ")
    }
}
