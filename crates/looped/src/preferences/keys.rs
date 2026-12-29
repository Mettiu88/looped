//! The list where the keys are chosen. See `docs/features/choosing-keys.md`.

use eframe::egui::{self, Align, Key, Label, Layout, Modifiers, RichText, Vec2, vec2};

use crate::keyboard::{Chosen, Keys, PLACES, action_name, can_be_chosen, place_name};
use crate::style::{self, Button, INK, YELLOW};

const ROW_HEIGHT: f32 = 34.0;
const KEY: Vec2 = vec2(110.0, 26.0);
const NAMES_WIDTH: f32 = 300.0;

/// What the user is doing in the list.
#[derive(Default)]
pub enum Choosing {
    #[default]
    Nothing,
    /// The next key is for a place. The last one could not be chosen.
    Waiting {
        place: usize,
        refused: bool,
    },
    /// The key does something else already.
    Taken {
        place: usize,
        chosen: Chosen,
        other: usize,
    },
    Restoring,
}

/// A key that was pressed while one was waited for.
struct Pressed {
    chosen: Chosen,
    is_alone: bool,
}

fn pressed(ui: &egui::Ui) -> Option<Pressed> {
    ui.input(|input| {
        let mut events = input.events.iter();
        let (key, place, modifiers) = events.find_map(|event| match *event {
            egui::Event::Key {
                key,
                physical_key,
                pressed: true,
                repeat: false,
                modifiers,
            } => Some((key, physical_key.unwrap_or(key), modifiers)),
            _ => None,
        })?;
        // What it writes comes next. egui has no names for letters such as Ò.
        let written = match events.next() {
            Some(egui::Event::Text(text)) => text.trim(),
            _ => "",
        };
        let printed = match written.chars().count() {
            1 => written.to_uppercase(),
            _ => key.symbol_or_name().into(),
        };
        Some(Pressed {
            chosen: Chosen {
                key: place,
                printed,
            },
            is_alone: !modifiers.any(),
        })
    })
}

impl Choosing {
    pub fn show(&mut self, ui: &mut egui::Ui, keys: &mut Keys) {
        self.listen(ui, keys);
        self.say(ui, keys);
        for place in (0..PLACES).step_by(2) {
            match place {
                0 => super::section(ui, "Left deck and right deck"),
                20 => super::section(ui, "Crossfader, a key for each hand"),
                _ => {}
            }
            self.row(ui, keys, place);
        }
    }

    /// Takes the key that was waited for.
    fn listen(&mut self, ui: &egui::Ui, keys: &mut Keys) {
        if matches!(self, Self::Nothing) {
            return;
        }
        // Here Esc only goes back by a step: it must not close the window.
        if ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)) {
            *self = Self::Nothing;
            return;
        }
        let Self::Waiting { place, refused } = self else {
            return;
        };
        let place = *place;
        if let Some(Pressed { chosen, is_alone }) = pressed(ui) {
            if is_alone && chosen.key == Key::Delete {
                keys.clear(place);
                *self = Self::Nothing;
            } else if !is_alone || !can_be_chosen(chosen.key) {
                *refused = true;
            } else {
                *self = match keys.place(chosen.key) {
                    Some(other) if other != place => Self::Taken {
                        place,
                        chosen,
                        other,
                    },
                    _ => {
                        keys.set(place, chosen);
                        Self::Nothing
                    }
                };
            }
        } else if ui.input(|input| input.pointer.any_click()) {
            // On another key, it will be waited for that one.
            *self = Self::Nothing;
        }
    }

    /// What to do now, with the buttons to answer.
    fn say(&mut self, ui: &mut egui::Ui, keys: &mut Keys) {
        let (colour, text, buttons): (_, _, &[&str]) = match self {
            Self::Nothing => (INK, "Click a key to change it.".into(), &["Restore keys"]),
            Self::Waiting { place, refused } => {
                let name = place_name(*place);
                if *refused {
                    let text = format!("That key cannot be chosen. Press another for {name}.");
                    (YELLOW, text, &[])
                } else {
                    let text =
                        format!("Press a key for {name}. Esc to leave it, Delete for no key.");
                    (INK, text, &[])
                }
            }
            Self::Taken { chosen, other, .. } => {
                let text = format!("{} is {}.", chosen.printed, place_name(*other));
                (YELLOW, text, &["Cancel", "Swap"])
            }
            Self::Restoring => {
                let text = "Bring back all the usual keys?".into();
                (YELLOW, text, &["Cancel", "Yes, restore"])
            }
        };
        let mut answer = "";
        let size = vec2(ui.available_width(), ROW_HEIGHT);
        ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
            for text in buttons {
                let button = Button {
                    name: (*text).into(),
                    hint: match *text {
                        "Swap" => "each action takes the key of the other",
                        "Cancel" => "nothing changes",
                        _ => "the keys looped had at the beginning",
                    },
                    text,
                    enabled: *text != "Restore keys" || *keys != Keys::default(),
                    size: super::CONTROL,
                    ..Default::default()
                };
                if button.show(ui).clicked() {
                    answer = text;
                }
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(Label::new(RichText::new(text).color(colour)).truncate());
            });
        });
        if answer.is_empty() {
            return;
        }
        let previous = std::mem::take(self);
        match (previous, answer) {
            (_, "Restore keys") => *self = Self::Restoring,
            (Self::Taken { place, chosen, .. }, "Swap") => keys.set(place, chosen),
            (Self::Restoring, "Yes, restore") => *keys = Keys::default(),
            _ => {}
        }
    }

    /// An action with its two keys.
    fn row(&mut self, ui: &mut egui::Ui, keys: &Keys, first: usize) {
        let size = vec2(ui.available_width(), ROW_HEIGHT);
        ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            let name = vec2(NAMES_WIDTH, ROW_HEIGHT);
            let middle = Layout::left_to_right(Align::Center);
            ui.allocate_ui_with_layout(name, middle, |ui| {
                ui.set_min_width(NAMES_WIDTH);
                ui.label(RichText::new(action_name(first)).font(style::bold(13.0)));
            });
            for place in [first, first + 1] {
                let is_waiting =
                    matches!(self, Self::Waiting { place: other, .. } if *other == place);
                let text = match keys.printed(place) {
                    _ if is_waiting => "Press a key",
                    "" => "–",
                    printed => printed,
                };
                let button = Button {
                    name: format!("Key of {}", place_name(place)),
                    hint: "a click to change it",
                    text,
                    selected: is_waiting,
                    size: KEY,
                    ..Default::default()
                };
                if button.show(ui).clicked() {
                    *self = Self::Waiting {
                        place,
                        refused: false,
                    };
                }
            }
        });
    }
}
