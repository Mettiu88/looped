//! The menu of a slot: a file, or one of the sounds that come with looped.

use eframe::egui::{self, vec2};

use crate::icons::Icon;
use crate::sounds::{GROUPS, Sound};
use crate::style::{self, Button, TIGHT};

const COLUMN: f32 = 172.0;

pub enum Choice {
    File,
    Take(Sound),
    /// To hear it in the headphones, before choosing.
    Try(Sound),
}

/// Returns what was chosen, and whether the menu is open.
pub fn show(load: &egui::Response, has_headphones: bool) -> (Option<Choice>, bool) {
    let mut choice = None;
    let popup = egui::Popup::menu(load)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(COLUMN * GROUPS.len() as f32)
        .show(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            let file = Button {
                name: "From a file".into(),
                hint: "up to 30 seconds long",
                text: "From a file...",
                icon: Some(Icon::Folder),
                size: vec2(130.0, 26.0),
                ..Default::default()
            };
            if file.show(ui).clicked() {
                choice = Some(Choice::File);
                ui.close();
            }
            ui.horizontal_top(|ui| {
                for (title, sounds) in GROUPS {
                    ui.vertical(|ui| {
                        ui.set_width(COLUMN - 8.0);
                        ui.label(egui::RichText::new(title).font(style::bold(12.5)));
                        for sound in sounds {
                            ui.horizontal(|ui| {
                                show_sound(ui, *sound, has_headphones, &mut choice);
                            });
                        }
                    });
                }
            });
        });
    (choice, popup.is_some())
}

fn show_sound(ui: &mut egui::Ui, sound: Sound, has_headphones: bool, choice: &mut Option<Choice>) {
    let trial = Button {
        name: format!("Try {}", sound.name),
        hint: "in the headphones only",
        icon: Some(Icon::Headphones),
        enabled: has_headphones,
        size: vec2(28.0, 24.0),
        padding: TIGHT,
        ..Default::default()
    };
    if trial.show(ui).clicked() {
        *choice = Some(Choice::Try(sound));
    }
    let take = Button {
        name: sound.name.into(),
        hint: "puts it in this slot",
        text: sound.name,
        size: vec2(128.0, 24.0),
        ..Default::default()
    };
    if take.show(ui).clicked() {
        *choice = Some(Choice::Take(sound));
        ui.close();
    }
}
